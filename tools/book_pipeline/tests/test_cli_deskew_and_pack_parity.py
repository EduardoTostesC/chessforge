"""Testes dedicados de CLI completa, correção de rotação OpenCV e integridade SHA-256 de pacotes."""

from __future__ import annotations

import json
import sqlite3
from pathlib import Path

import cv2
import numpy as np
import pytest

from tools.book_pipeline.cli import main as cli_main
from tools.book_pipeline.paths import REPO_ROOT
from tools.book_pipeline.pdf_pages import (
    detect_visual_diagrams_cv,
    estimate_and_correct_rotation,
)
from tools.book_pipeline.study_exporter import import_pack_into_sqlite_v18

from .synthetic_pdf_factory import create_synthetic_study_pdf, make_chessboard_pil_image


def test_opencv_deskew_and_8x8_diagram_detection() -> None:
    pil_skewed = make_chessboard_pil_image(size_px=640, board_px=340, skew_deg=4.0, two_boards=False)
    bgr = cv2.cvtColor(np.array(pil_skewed), cv2.COLOR_RGB2BGR)
    corrected, applied_deg = estimate_and_correct_rotation(bgr)

    assert abs(applied_deg) >= 1.5
    assert corrected.shape == bgr.shape

    diags = detect_visual_diagrams_cv(corrected, page_text="Diagrama 1", run_ocr_on_captions=False)
    assert len(diags) >= 1
    assert diags[0]["gridConfidence"] >= 0.42
    x0, y0, x1, y1 = diags[0]["bboxNorm"]
    assert 0.0 <= x0 < x1 <= 1.0 and 0.0 <= y0 < y1 <= 1.0


def test_full_cli_workflow_and_tamper_rejection(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    books_dir = tmp_path / "CliBooks"
    create_synthetic_study_pdf(books_dir / "manual_publico_teste.pdf", total_pages=6)

    # 1. inventory
    assert cli_main(["--books-dir", str(books_dir), "inventory"]) == 0
    inv = json.loads(capsys.readouterr().out)
    assert inv["validPdfCount"] == 1
    doc_id = inv["documents"][0]["docId"]

    # 2. select-book (com permissão de domínio público verificado)
    assert (
        cli_main(
            [
                "--books-dir",
                str(books_dir),
                "select-book",
                doc_id,
                "--permission",
                "public_domain_verified",
                "--max-batch",
                "4",
            ]
        )
        == 0
    )
    capsys.readouterr()

    # 3. select-pages
    assert cli_main(["--books-dir", str(books_dir), "select-pages", "1-5"]) == 0
    sel = json.loads(capsys.readouterr().out)
    assert sel["selectedCount"] == 5

    # 4. process-batch (processará 1..4 porque max-batch=4)
    assert cli_main(["--books-dir", str(books_dir), "process-batch", "--dpi", "110"]) == 0
    b1 = json.loads(capsys.readouterr().out)
    assert b1["pagesProcessedNow"] == [1, 2, 3, 4]

    # 5. status
    assert cli_main(["--books-dir", str(books_dir), "status"]) == 0
    st = json.loads(capsys.readouterr().out)
    assert st["processedPagesCount"] == 4
    assert st["pendingPagesCount"] == 1

    # 6. resume (processa apenas a página 5 restante!)
    assert cli_main(["--books-dir", str(books_dir), "resume"]) == 0
    res = json.loads(capsys.readouterr().out)
    assert res["pagesProcessedNow"] == [5]
    assert res["status"] == "completed"

    # 7. validate-positions
    assert cli_main(["--books-dir", str(books_dir), "validate-positions"]) == 0
    val = json.loads(capsys.readouterr().out)
    assert val["verifiedLegal"] >= 2

    # 8. export-authorized (authorized_source permitido pois public_domain_verified)
    out_pack = tmp_path / "exported_pack.json"
    assert (
        cli_main(
            [
                "--books-dir",
                str(books_dir),
                "export-authorized",
                "--target",
                "pack",
                "--mode",
                "authorized_source",
                "--title",
                "Obra Classica Dominio Publico",
                "--category",
                "Partidas de mestres",
                "--output",
                str(out_pack),
            ]
        )
        == 0
    )
    capsys.readouterr()
    assert out_pack.is_file()

    # 9. Verifica rejeição de pacote adulterado (SHA-256 inválido)
    tampered = json.loads(out_pack.read_text(encoding="utf-8"))
    tampered["title"] = "Titulo Adulterado Sem Recalcular Hash"
    tampered_path = tmp_path / "tampered_pack.json"
    tampered_path.write_text(json.dumps(tampered), encoding="utf-8")

    db_path = tmp_path / "cli_app.sqlite3"
    conn = sqlite3.connect(str(db_path))
    for idx, sql_f in enumerate(sorted((REPO_ROOT / "src-tauri" / "migrations").glob("*.sql")), 1):
        conn.executescript(sql_f.read_text(encoding="utf-8"))
        conn.execute(f"PRAGMA user_version = {idx}")
    conn.commit()
    conn.close()

    with pytest.raises(ValueError, match="SHA-256"):
        import_pack_into_sqlite_v18(tampered_path, db_path)

    # 10. import-app válido + report
    assert cli_main(["import-app", str(out_pack), "--sqlite-db", str(db_path)]) == 0
    capsys.readouterr()
    assert cli_main(["--books-dir", str(books_dir), "report"]) == 0
    rep = json.loads(capsys.readouterr().out)
    assert rep["processedPagesCount"] == 5
    assert (books_dir / "_pipeline" / "manifests" / "coverage_manifest.json").is_file()


def test_tactical_foundations_original_pack_and_companion_landmarks(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    pack_path = (
        REPO_ROOT
        / "docs"
        / "books"
        / "packs"
        / "cf-book-pack-fundamentos-reconhecimento-tatico-v1.json"
    )
    assert pack_path.is_file()

    db_path = tmp_path / "tac_pack.sqlite3"
    conn = sqlite3.connect(str(db_path))
    for idx, sql_f in enumerate(sorted((REPO_ROOT / "src-tauri" / "migrations").glob("*.sql")), 1):
        conn.executescript(sql_f.read_text(encoding="utf-8"))
        conn.execute(f"PRAGMA user_version = {idx}")
    conn.commit()
    conn.close()

    res = import_pack_into_sqlite_v18(pack_path, db_path)
    assert res["bookId"] == "book-fundamentos-reconhecimento-tatico"
    assert res["validatedPositions"] == 6

    # Verifica geração de referências locais Modo 1 em páginas puramente conceituais
    books_dir = tmp_path / "ProseBooks"
    create_synthetic_study_pdf(books_dir / "conceitos_puros.pdf", total_pages=4)
    assert cli_main(["--books-dir", str(books_dir), "inventory"]) == 0
    inv = json.loads(capsys.readouterr().out)
    doc_id = inv["documents"][0]["docId"]
    assert cli_main(["--books-dir", str(books_dir), "select-book", doc_id]) == 0
    capsys.readouterr()
    assert cli_main(["--books-dir", str(books_dir), "process-batch", "--pages", "1"]) == 0
    capsys.readouterr()
    assert (
        cli_main(
            [
                "--books-dir",
                str(books_dir),
                "export-authorized",
                "--target",
                "companion-refs",
            ]
        )
        == 0
    )
    refs_summary = json.loads(capsys.readouterr().out)
    assert refs_summary["referencesCount"] >= 1


def test_tactical_pack_ii_imports_and_side_to_move_phrases(tmp_path: Path) -> None:
    from tools.book_pipeline.pdf_pages import infer_side_to_move_from_context

    assert infer_side_to_move_from_context("Diagrama 20. Jogam as pretas") == "b"
    assert infer_side_to_move_from_context("TESTE 4. Jogam as brancas. Seu Bispo") == "w"
    assert infer_side_to_move_from_context("Estou com as pretas e é minha vez de jogar") == "b"
    # Enunciado sem lado explícito nunca é inventado
    assert infer_side_to_move_from_context("É minha vez de jogar e estou dois peões à frente") == "unknown"

    pack_path = (
        REPO_ROOT / "docs" / "books" / "packs" / "cf-book-pack-descobertos-duplos-garfos-v1.json"
    )
    db_path = tmp_path / "tac_pack_ii.sqlite3"
    conn = sqlite3.connect(str(db_path))
    for idx, sql_f in enumerate(sorted((REPO_ROOT / "src-tauri" / "migrations").glob("*.sql")), 1):
        conn.executescript(sql_f.read_text(encoding="utf-8"))
        conn.execute(f"PRAGMA user_version = {idx}")
    conn.commit()
    conn.close()
    res = import_pack_into_sqlite_v18(pack_path, db_path)
    assert res["bookId"] == "book-descobertos-duplos-garfos"
    assert res["validatedPositions"] == 6
