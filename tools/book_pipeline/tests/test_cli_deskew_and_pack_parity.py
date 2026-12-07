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
