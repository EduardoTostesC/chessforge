"""Interface de Linha de Comando (CLI) compacta do ChessForge Book Content Processor."""

from __future__ import annotations

import argparse
import json
import sqlite3
import sys
from typing import Any

from .batch_processor import (
    MAX_BATCH_PAGES,
    get_active_doc_and_checkpoint,
    process_next_batch,
    revalidate_extracted_positions,
    select_active_book,
    select_pages_scope,
)
from .inventory import run_inventory
from .paths import DEFAULT_PRIVATE_BOOKS_DIR, PipelineWorkspace
from .study_exporter import (
    create_study_references,
    export_authorized_book_pack,
    generate_coverage_report,
    import_pack_into_sqlite_v18,
)


def _print_compact(payload: dict[str, Any]) -> None:
    """Imprime apenas resumos estruturados enxutos (nunca despeja páginas inteiras no terminal)."""
    sys.stdout.write(json.dumps(payload, indent=2, ensure_ascii=False) + "\n")


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="python -m tools.book_pipeline",
        description=(
            "ChessForge Book Content Processor — pipeline incremental, local-first e "
            "controlado por contexto para livros de xadrez."
        ),
    )
    parser.add_argument(
        "--books-dir",
        default=None,
        help=f"Pasta privada de PDFs (padrão: {DEFAULT_PRIVATE_BOOKS_DIR}).",
    )

    sub = parser.add_subparsers(dest="command", required=True)

    # 1. inventory
    sub.add_parser(
        "inventory",
        help="Inventaria PDFs na pasta privada (SHA-256, integridade, duplicatas, páginas e anti-DRM).",
    )

    # 2. select-book
    p_sel = sub.add_parser(
        "select-book",
        help="Seleciona um único livro ativo para a tarefa semântica atual.",
    )
    p_sel.add_argument("book", help="docId ou nome do arquivo PDF no inventário.")
    p_sel.add_argument(
        "--permission",
        choices=[
            "private_local_only",
            "public_domain_verified",
            "authorized_pack",
            "original_chessforge",
        ],
        default=None,
        help="Permissão documental padrão do livro selecionado.",
    )
    p_sel.add_argument(
        "--max-batch",
        type=int,
        default=MAX_BATCH_PAGES,
        help=f"Tamanho máximo inicial do lote (1..{MAX_BATCH_PAGES}, padrão {MAX_BATCH_PAGES}).",
    )

    # 3. select-pages
    p_pages = sub.add_parser(
        "select-pages",
        help="Define o intervalo ou subconjunto de páginas físicas do livro selecionado (ex.: 1-20).",
    )
    p_pages.add_argument("pages", help="Especificação de páginas (ex.: '1-10' ou '1,4,8-12').")
    p_pages.add_argument("--book", default=None, help="Opcional: docId específico.")

    # 4. process-batch
    p_batch = sub.add_parser(
        "process-batch",
        help="Processa um único lote incremental (<= 10 páginas, com redução adaptativa automática).",
    )
    p_batch.add_argument("--book", default=None, help="Opcional: docId específico.")
    p_batch.add_argument("--pages", default=None, help="Opcional: páginas explícitas (<= 10).")
    p_batch.add_argument(
        "--batch-size",
        type=int,
        default=None,
        help=f"Limite de páginas neste lote (máximo {MAX_BATCH_PAGES}).",
    )
    p_batch.add_argument(
        "--reprocess",
        action="store_true",
        help="Reprocessa páginas mesmo se já houver resultado intermediário salvo.",
    )
    p_batch.add_argument(
        "--with-stockfish",
        action="store_true",
        help="Executa análise UCI externa com Stockfish nas posições validadas do lote.",
    )
    p_batch.add_argument("--stockfish-path", default=None, help="Caminho opcional do Stockfish.")
    p_batch.add_argument("--depth", type=int, default=10, help="Profundidade Stockfish (padrão 10).")
    p_batch.add_argument("--dpi", type=int, default=150, help="DPI de renderização PDFium.")

    # 5. validate-positions
    p_val = sub.add_parser(
        "validate-positions",
        help="Revalida todas as posições extraídas do livro e atualiza a fila de revisão.",
    )
    p_val.add_argument("--book", default=None, help="Opcional: docId específico.")
    p_val.add_argument(
        "--with-stockfish",
        action="store_true",
        help="Anexa análise Stockfish às posições válidas ainda não analisadas.",
    )
    p_val.add_argument("--stockfish-path", default=None, help="Caminho opcional do Stockfish.")
    p_val.add_argument("--depth", type=int, default=10, help="Profundidade Stockfish.")

    # 6. status
    p_stat = sub.add_parser(
        "status",
        help="Consulta progresso, checkpoint atual, páginas pendentes e fila de revisão.",
    )
    p_stat.add_argument("--book", default=None, help="Opcional: docId específico.")

    # 7. resume
    p_res = sub.add_parser(
        "resume",
        help="Retoma tarefa interrompida a partir do último checkpoint sem reler páginas prontas.",
    )
    p_res.add_argument("--book", default=None, help="Opcional: docId específico.")
    p_res.add_argument("--with-stockfish", action="store_true")
    p_res.add_argument("--stockfish-path", default=None)
    p_res.add_argument("--depth", type=int, default=10)

    # 8. export-authorized
    p_exp = sub.add_parser(
        "export-authorized",
        help="Exporta pacote cf-book-pack-v1 autorizado/original ou referências de leitura local.",
    )
    p_exp.add_argument("--book", default=None, help="Opcional: docId específico.")
    p_exp.add_argument(
        "--target",
        choices=["pack", "companion-refs"],
        default="pack",
        help="'pack' gera cf-book-pack-v1; 'companion-refs' gera referências locais Modo 1.",
    )
    p_exp.add_argument(
        "--mode",
        choices=["original_activities", "authorized_source"],
        default="original_activities",
        help="Política de direitos autorais ao gerar pacote cf-book-pack-v1.",
    )
    p_exp.add_argument("--title", default=None, help="Título do caderno/pacote.")
    p_exp.add_argument("--category", default="Estratégia", help="Uma das 11 categorias oficiais.")
    p_exp.add_argument("--level", default="intermediate", help="Nível recomendado.")
    p_exp.add_argument("--output", default=None, help="Caminho opcional do JSON exportado.")

    # 9. import-app
    p_imp = sub.add_parser(
        "import-app",
        help="Valida SHA-256 + regras FIDE e importa um pacote cf-book-pack-v1 no SQLite v18.",
    )
    p_imp.add_argument("pack_path", help="Caminho do arquivo .json (cf-book-pack-v1).")
    p_imp.add_argument("--sqlite-db", required=True, help="Caminho do banco chessforge.sqlite3.")

    # 10. report
    p_rep = sub.add_parser(
        "report",
        help="Gera relatórios consolidados de cobertura (JSON + Markdown) na pasta privada.",
    )
    p_rep.add_argument("--book", default=None, help="Opcional: docId específico.")

    return parser


def main(argv: list[str] | None = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8")

    parser = build_parser()
    args = parser.parse_args(argv)
    workspace = PipelineWorkspace(args.books_dir)

    try:
        if args.command == "inventory":
            manifest = run_inventory(workspace)
            summary_docs = [
                {
                    "docId": d["docId"],
                    "fileName": d["fileName"],
                    "pageCount": d["pageCount"],
                    "sizeBytes": d["sizeBytes"],
                    "integrityStatus": d["integrityStatus"],
                    "duplicateOfDocId": d["duplicateOfDocId"],
                }
                for d in manifest["documents"]
            ]
            _print_compact(
                {
                    "command": "inventory",
                    "booksRootDir": manifest["booksRootDir"],
                    "manifestPath": str(workspace.inventory_manifest_path),
                    "totalFilesScanned": manifest["totalFilesScanned"],
                    "validPdfCount": manifest["validPdfCount"],
                    "duplicateFilesCount": manifest["duplicateFilesCount"],
                    "encryptedBlockedCount": manifest["encryptedBlockedCount"],
                    "corruptedCount": manifest["corruptedCount"],
                    "documents": summary_docs,
                }
            )
            return 0

        if args.command == "select-book":
            ckpt = select_active_book(
                workspace,
                args.book,
                permission_override=args.permission,
                max_batch_size=args.max_batch,
            )
            _print_compact(
                {
                    "command": "select-book",
                    "activeDocId": ckpt["docId"],
                    "fileName": ckpt["fileName"],
                    "totalPages": ckpt["totalPages"],
                    "status": ckpt["status"],
                    "maxBatchSize": ckpt["maxBatchSize"],
                    "processedPagesCount": len(ckpt["processedPages"]),
                }
            )
            return 0

        if args.command == "select-pages":
            ckpt = select_pages_scope(workspace, args.pages, doc_selector=args.book)
            scope = ckpt["selectedPageScope"]
            _print_compact(
                {
                    "command": "select-pages",
                    "docId": ckpt["docId"],
                    "selectedCount": len(scope),
                    "firstPage": scope[0],
                    "lastPage": scope[-1],
                }
            )
            return 0

        if args.command == "process-batch":
            res = process_next_batch(
                workspace,
                doc_selector=args.book,
                explicit_pages=args.pages,
                batch_size=args.batch_size,
                reprocess=args.reprocess,
                with_stockfish=args.with_stockfish,
                stockfish_path=args.stockfish_path,
                stockfish_depth=args.depth,
                render_dpi=args.dpi,
            )
            _print_compact({"command": "process-batch", **res})
            return 0

        if args.command == "validate-positions":
            res = revalidate_extracted_positions(
                workspace,
                doc_selector=args.book,
                with_stockfish=args.with_stockfish,
                stockfish_path=args.stockfish_path,
                stockfish_depth=args.depth,
            )
            _print_compact({"command": "validate-positions", **res})
            return 0

        if args.command == "status":
            doc, ckpt = get_active_doc_and_checkpoint(workspace, args.book)
            done = set(ckpt["processedPages"])
            scope = ckpt["selectedPageScope"]
            pending = [p for p in scope if p not in done]
            _print_compact(
                {
                    "command": "status",
                    "docId": doc["docId"],
                    "fileName": doc["fileName"],
                    "status": ckpt["status"],
                    "totalPagesInBook": doc["pageCount"],
                    "scopePagesCount": len(scope),
                    "processedPagesCount": len(done),
                    "pendingPagesCount": len(pending),
                    "nextBatchPreview": pending[: ckpt["recommendedNextBatchSize"]],
                    "recommendedNextBatchSize": ckpt["recommendedNextBatchSize"],
                    "batchesCompleted": len(ckpt["batches"]),
                }
            )
            return 0

        if args.command == "resume":
            res = process_next_batch(
                workspace,
                doc_selector=args.book,
                reprocess=False,
                with_stockfish=args.with_stockfish,
                stockfish_path=args.stockfish_path,
                stockfish_depth=args.depth,
            )
            _print_compact({"command": "resume", **res})
            return 0

        if args.command == "export-authorized":
            if args.target == "companion-refs":
                refs = create_study_references(workspace, doc_selector=args.book)
                _print_compact(
                    {
                        "command": "export-authorized",
                        "target": "companion-refs",
                        "docId": refs["docId"],
                        "targetBookId": refs["targetBookId"],
                        "referencesCount": refs["referencesCount"],
                        "savedAt": str(workspace.references_path(refs["docId"])),
                    }
                )
            else:
                out = export_authorized_book_pack(
                    workspace,
                    doc_selector=args.book,
                    export_mode=args.mode,
                    title=args.title,
                    category=args.category,
                    recommended_level=args.level,
                    output_path=args.output,
                )
                pack = out["pack"]
                _print_compact(
                    {
                        "command": "export-authorized",
                        "target": "pack",
                        "outputPath": out["outputPath"],
                        "packageId": pack["packageId"],
                        "bookId": pack["bookId"],
                        "contentSha256": pack["contentSha256"],
                        "unitsCount": len(pack["units"]),
                        "positionsCount": sum(len(u["positions"]) for u in pack["units"]),
                        "exercisesCount": sum(len(u["exercises"]) for u in pack["units"]),
                    }
                )
            return 0

        if args.command == "import-app":
            res = import_pack_into_sqlite_v18(args.pack_path, args.sqlite_db)
            _print_compact({"command": "import-app", **res})
            return 0

        if args.command == "report":
            rep = generate_coverage_report(workspace, doc_selector=args.book)
            _print_compact({"command": "report", **rep})
            return 0

        parser.error(f"Comando desconhecido: {args.command}")
        return 2
    except (
        ValueError,
        PermissionError,
        RuntimeError,
        OSError,
        KeyError,
        sqlite3.Error,
    ) as exc:
        sys.stderr.write(f"[book_pipeline ERRO] {type(exc).__name__}: {exc}\n")
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
