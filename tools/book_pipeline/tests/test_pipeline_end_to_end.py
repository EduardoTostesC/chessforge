"""Testes de ponta a ponta do pipeline incremental, controle de contexto, CLI e SQLite v18."""

from __future__ import annotations

import json
import shutil
import sqlite3
from pathlib import Path

import pytest

from tools.book_pipeline.batch_processor import process_next_batch, select_active_book
from tools.book_pipeline.cli import main as cli_main
from tools.book_pipeline.inventory import run_inventory
from tools.book_pipeline.paths import REPO_ROOT, PipelineWorkspace, read_json_if_exists
from tools.book_pipeline.stockfish_uci import discover_stockfish_binary
from tools.book_pipeline.study_exporter import (
    create_study_references,
    export_authorized_book_pack,
    generate_coverage_report,
    import_pack_into_sqlite_v18,
)

from .synthetic_pdf_factory import create_encrypted_drm_pdf, create_synthetic_study_pdf


def _init_migrated_sqlite_v18(db_path: Path) -> Path:
    mig_dir = REPO_ROOT / "src-tauri" / "migrations"
    sql_files = sorted(mig_dir.glob("*.sql"))
    assert len(sql_files) >= 18
    conn = sqlite3.connect(str(db_path))
    try:
        conn.execute("PRAGMA foreign_keys = ON")
        for idx, sql_file in enumerate(sql_files, start=1):
            conn.executescript(sql_file.read_text(encoding="utf-8"))
            conn.execute(f"PRAGMA user_version = {idx}")
        conn.commit()
    finally:
        conn.close()
    return db_path


def test_inventory_integrity_duplicates_and_anti_drm(tmp_path: Path) -> None:
    books_dir = tmp_path / "PrivateBooks"
    study_pdf = create_synthetic_study_pdf(books_dir / "estudo_autoral.pdf", total_pages=12)
    # Cópia idêntica para testar detecção de duplicata por SHA-256
    shutil.copyfile(study_pdf, books_dir / "estudo_autoral_copia.pdf")
    # PDF criptografado /Encrypt (deve ser bloqueado sem contorno de DRM)
    create_encrypted_drm_pdf(books_dir / "protegido_drm.pdf")
    # Arquivo corrompido
    (books_dir / "corrompido.pdf").write_bytes(b"NOT_A_VALID_PDF_HEADER")

    ws = PipelineWorkspace(books_dir)
    manifest = run_inventory(ws)

    assert manifest["totalFilesScanned"] == 4
    assert manifest["validPdfCount"] == 2
    assert manifest["duplicateFilesCount"] == 1
    assert manifest["encryptedBlockedCount"] == 1
    assert manifest["corruptedCount"] == 1

    by_name = {d["fileName"]: d for d in manifest["documents"]}
    assert by_name["estudo_autoral.pdf"]["pageCount"] == 12
    assert (
        by_name["estudo_autoral_copia.pdf"]["duplicateOfDocId"]
        == by_name["estudo_autoral.pdf"]["docId"]
    )
    assert by_name["protegido_drm.pdf"]["integrityStatus"] == "encrypted_drm_blocked"
    assert by_name["protegido_drm.pdf"]["isEncryptedDrm"] is True
    assert by_name["corrompido.pdf"]["integrityStatus"] == "corrupted_pdf"


def test_incremental_batches_adaptive_reduction_resume_and_exports(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    books_dir = tmp_path / "PrivateBooks"
    create_synthetic_study_pdf(books_dir / "caderno_12_paginas.pdf", total_pages=12)
    ws = PipelineWorkspace(books_dir)
    manifest = run_inventory(ws)
    doc_id = manifest["documents"][0]["docId"]

    # Regra obrigatória: rejeita lotes maiores que 10 páginas
    with pytest.raises(ValueError, match="10"):
        select_active_book(ws, doc_id, max_batch_size=11)

    ckpt = select_active_book(ws, doc_id, max_batch_size=10)
    assert ckpt["maxBatchSize"] == 10

    # Lote 1: páginas explícitas 1-8 (contém múltiplos diagramas 8x8 nas págs. 6-8 -> reduz lote seguinte!)
    has_sf = discover_stockfish_binary() is not None
    batch1 = process_next_batch(
        ws,
        explicit_pages="1-8",
        with_stockfish=has_sf,
        stockfish_depth=6,
        render_dpi=120,
    )
    assert batch1["pagesProcessedNow"] == [1, 2, 3, 4, 5, 6, 7, 8]
    assert batch1["status"] == "in_progress"
    # Como o lote teve >= 4 diagramas visuais/FEN, o próximo lote deve ser reduzido adaptativamente!
    assert batch1["adaptiveNextBatchSize"] <= 5

    # Verifica que posições ambíguas (FEN sem turno na pág. 5 e diagramas visuais sem FEN nas págs. 6-8)
    # foram encaminhadas para a fila de revisão sem inventar FEN!
    review_items = read_json_if_exists(ws.review_queue_path(doc_id))
    assert review_items is not None and len(review_items) >= 2
    assert any("side_to_move" in item["knownHistory"]["missingFenFields"] for item in review_items)

    # Verifica que Saavedra (pág. 4) e Morphy (pág. 3) foram validados legalmente
    all_positions = read_json_if_exists(ws.positions_path(doc_id))
    verified = [p for p in all_positions if p["validationStatus"] == "verified_legal"]
    assert len(verified) >= 2
    if has_sf:
        assert any(p["stockfishAnalysis"] is not None for p in verified)

    # Simula interrupção e retomada via CLI ('resume'): NÃO deve reler páginas 1..8!
    rc_resume = cli_main(["--books-dir", str(books_dir), "resume"])
    assert rc_resume == 0
    out_resume = json.loads(capsys.readouterr().out)
    assert all(p >= 9 for p in out_resume["pagesProcessedNow"])

    # Se restou alguma página após o lote reduzido, mais um resume conclui 12/12
    if out_resume["status"] != "completed":
        assert cli_main(["--books-dir", str(books_dir), "resume"]) == 0
        out_resume2 = json.loads(capsys.readouterr().out)
        assert out_resume2["status"] == "completed"

    # Proteção de direitos autorais: documento 'private_local_only' bloqueia exportação 'authorized_source'
    with pytest.raises(PermissionError):
        export_authorized_book_pack(ws, export_mode="authorized_source")

    # Permite referências locais de Leitura Acompanhada (Modo 1)
    refs = create_study_references(ws)
    assert refs["permission"] == "private_local_only"
    assert refs["referencesCount"] >= 4

    # Permite gerar pacote 100% original ('original_activities') apenas sobre posições verificadas
    exported = export_authorized_book_pack(
        ws,
        export_mode="original_activities",
        title="Treino Tatico e de Finais Autoral",
        category="Finais",
    )
    pack_path = Path(exported["outputPath"])
    assert pack_path.is_file()
    assert exported["pack"]["containsPrivatePdf"] is False
    assert exported["pack"]["allowAuthorQuote"] is False

    # Importa o pacote gerado em um banco SQLite v18 real e verifica persistência
    sqlite_path = _init_migrated_sqlite_v18(tmp_path / "chessforge_test.sqlite3")
    imp_res = import_pack_into_sqlite_v18(pack_path, sqlite_path)
    assert imp_res["validatedPositions"] >= 2

    conn = sqlite3.connect(str(sqlite_path))
    try:
        row = conn.execute(
            "SELECT title, category, is_installed FROM books WHERE id = ?1",
            (imp_res["bookId"],),
        ).fetchone()
        assert row == ("Treino Tatico e de Finais Autoral", "Finais", 1)
    finally:
        conn.close()

    # Relatório final de cobertura (JSON + Markdown compacto)
    rep = generate_coverage_report(ws)
    assert rep["coveragePct"] == 100.0
    assert Path(rep["reportJsonPath"]).is_file()
    assert Path(rep["reportMdPath"]).is_file()
