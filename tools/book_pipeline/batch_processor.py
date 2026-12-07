"""Orquestração incremental por lotes (<= 10 páginas), checkpoints atômicos e retomada."""

from __future__ import annotations

import re
import uuid
from pathlib import Path
from typing import Any

import jsonschema
import pypdfium2 as pdfium
from pypdf import PdfReader

from .chess_rules import validate_fen_record
from .inventory import run_inventory
from .paths import (
    PipelineWorkspace,
    atomic_write_json,
    load_schema,
    read_json_if_exists,
    utc_now_iso,
)
from .pdf_pages import extract_single_page
from .stockfish_uci import analyze_fen_with_stockfish

MAX_BATCH_PAGES = 10


def parse_page_selection(spec: str, total_pages: int) -> list[int]:
    """Interpreta especificações como '1-10', '1,3,5-8' respeitando 1..total_pages."""
    pages: set[int] = set()
    for part in spec.split(","):
        tok = part.strip()
        if not tok:
            continue
        if "-" in tok:
            m = re.match(r"^(\d+)\s*-\s*(\d+)$", tok)
            if not m:
                raise ValueError(f"Intervalo de páginas inválido: '{tok}'")
            start_p, end_p = int(m.group(1)), int(m.group(2))
            if start_p > end_p:
                start_p, end_p = end_p, start_p
            for p in range(start_p, end_p + 1):
                if 1 <= p <= total_pages:
                    pages.add(p)
        else:
            p = int(tok)
            if 1 <= p <= total_pages:
                pages.add(p)
    return sorted(pages)


def compute_adaptive_batch_limit(
    requested_max: int, diagrams_in_batch: int, variants_in_batch: int, pages_in_batch: int
) -> int:
    """Reduz automaticamente o tamanho do próximo lote quando há muitos diagramas ou variantes."""
    capped = max(1, min(MAX_BATCH_PAGES, requested_max))
    if pages_in_batch <= 0:
        return capped
    diag_per_page = diagrams_in_batch / float(pages_in_batch)
    if diag_per_page >= 2.0 or diagrams_in_batch >= 8 or variants_in_batch >= 16:
        return min(capped, 3)
    if diag_per_page >= 1.0 or diagrams_in_batch >= 4 or variants_in_batch >= 8:
        return min(capped, 5)
    return capped


def load_or_run_inventory(workspace: PipelineWorkspace) -> dict[str, Any]:
    existing = read_json_if_exists(workspace.inventory_manifest_path)
    if existing is not None:
        return existing
    return run_inventory(workspace)


def resolve_book_record(workspace: PipelineWorkspace, selector: str) -> dict[str, Any]:
    manifest = load_or_run_inventory(workspace)
    sel_lower = selector.strip().lower()
    matches = [
        doc
        for doc in manifest.get("documents", [])
        if doc["docId"].lower() == sel_lower
        or doc["fileName"].lower() == sel_lower
        or doc["docId"].lower().startswith(sel_lower)
    ]
    if not matches:
        raise ValueError(f"Livro '{selector}' não encontrado no inventário privado.")
    if len(matches) > 1:
        ids = [m["docId"] for m in matches]
        raise ValueError(f"Seletor '{selector}' ambíguo; especifique um docId exato: {ids}")
    chosen = matches[0]
    if chosen["integrityStatus"] != "valid_pdf":
        raise ValueError(
            f"Livro '{chosen['docId']}' não pode ser selecionado (status='{chosen['integrityStatus']}')."
        )
    return chosen


def select_active_book(
    workspace: PipelineWorkspace,
    selector: str,
    *,
    permission_override: str | None = None,
    max_batch_size: int = MAX_BATCH_PAGES,
) -> dict[str, Any]:
    """Fixa um único livro ativo por tarefa semântica e inicializa seu checkpoint."""
    if max_batch_size < 1 or max_batch_size > MAX_BATCH_PAGES:
        raise ValueError(f"O lote inicial deve estar entre 1 e {MAX_BATCH_PAGES} páginas.")

    workspace.ensure_dirs()
    doc = resolve_book_record(workspace, selector)
    if permission_override:
        doc["defaultPermission"] = permission_override

    ckpt_path = workspace.checkpoint_path(doc["docId"])
    ckpt = read_json_if_exists(ckpt_path)
    if ckpt is None:
        ckpt = {
            "schemaVersion": "cf-book-checkpoint-v1",
            "docId": doc["docId"],
            "fileName": doc["fileName"],
            "documentSha256": doc["sha256"],
            "totalPages": doc["pageCount"],
            "status": "selected",
            "maxBatchSize": max_batch_size,
            "recommendedNextBatchSize": max_batch_size,
            "processedPages": [],
            "selectedPageScope": list(range(1, doc["pageCount"] + 1)),
            "updatedAtUtc": utc_now_iso(),
            "batches": [],
        }
    else:
        ckpt["maxBatchSize"] = min(MAX_BATCH_PAGES, max_batch_size)
        ckpt["updatedAtUtc"] = utc_now_iso()

    jsonschema.validate(instance=ckpt, schema=load_schema("batch-checkpoint.schema.json"))
    atomic_write_json(ckpt_path, ckpt)
    atomic_write_json(
        workspace.active_selection_path,
        {
            "activeDocId": doc["docId"],
            "fileName": doc["fileName"],
            "selectedAtUtc": utc_now_iso(),
            "defaultPermission": doc.get("defaultPermission", "private_local_only"),
        },
    )
    return ckpt


def get_active_doc_and_checkpoint(
    workspace: PipelineWorkspace, doc_selector: str | None = None
) -> tuple[dict[str, Any], dict[str, Any]]:
    if doc_selector:
        doc = resolve_book_record(workspace, doc_selector)
    else:
        active = read_json_if_exists(workspace.active_selection_path)
        if not active or not active.get("activeDocId"):
            raise ValueError(
                "Nenhum livro ativo selecionado. Execute 'select-book <docId>' primeiro."
            )
        doc = resolve_book_record(workspace, active["activeDocId"])
        if active.get("defaultPermission"):
            doc["defaultPermission"] = active["defaultPermission"]

    ckpt = read_json_if_exists(workspace.checkpoint_path(doc["docId"]))
    if ckpt is None:
        ckpt = select_active_book(workspace, doc["docId"])
    return doc, ckpt


def select_pages_scope(
    workspace: PipelineWorkspace, pages_spec: str, *, doc_selector: str | None = None
) -> dict[str, Any]:
    doc, ckpt = get_active_doc_and_checkpoint(workspace, doc_selector)
    selected = parse_page_selection(pages_spec, doc["pageCount"])
    if not selected:
        raise ValueError(
            f"Nenhuma página válida em '{pages_spec}' (total={doc['pageCount']})."
        )
    ckpt["selectedPageScope"] = selected
    if ckpt["status"] == "completed":
        ckpt["status"] = "in_progress"
    ckpt["updatedAtUtc"] = utc_now_iso()
    jsonschema.validate(instance=ckpt, schema=load_schema("batch-checkpoint.schema.json"))
    atomic_write_json(workspace.checkpoint_path(doc["docId"]), ckpt)
    return ckpt


def _consolidate_doc_artifacts(workspace: PipelineWorkspace, doc_id: str) -> dict[str, int]:
    """Reúne resultados por página já persistidos em listas consolidadas e fila de revisão."""
    inter_dir = workspace.doc_intermediate_dir(doc_id)
    page_files = sorted(inter_dir.glob("page_*.json"))

    all_positions: list[dict[str, Any]] = []
    all_games: list[dict[str, Any]] = []
    review_queue: list[dict[str, Any]] = []

    pos_schema = load_schema("extracted-position.schema.json")
    for pf in page_files:
        pdata = read_json_if_exists(pf)
        if not pdata:
            continue
        for pos in pdata.get("positions", []):
            jsonschema.validate(instance=pos, schema=pos_schema)
            all_positions.append(pos)
            if pos["validationStatus"] == "needs_human_review" or pos["reviewReasons"]:
                review_queue.append(pos)
        all_games.extend(pdata.get("games", []))

    atomic_write_json(workspace.positions_path(doc_id), all_positions)
    atomic_write_json(workspace.games_path(doc_id), all_games)
    atomic_write_json(workspace.review_queue_path(doc_id), review_queue)
    return {
        "totalPositions": len(all_positions),
        "totalGames": len(all_games),
        "reviewQueueCount": len(review_queue),
    }


def process_next_batch(
    workspace: PipelineWorkspace,
    *,
    doc_selector: str | None = None,
    explicit_pages: str | None = None,
    batch_size: int | None = None,
    reprocess: bool = False,
    with_stockfish: bool = False,
    stockfish_path: str | Path | None = None,
    stockfish_depth: int = 10,
    render_dpi: int = 150,
) -> dict[str, Any]:
    """Processa um único lote (<= 10 páginas) persistindo cada página e o checkpoint."""
    doc, ckpt = get_active_doc_and_checkpoint(workspace, doc_selector)
    doc_id = doc["docId"]
    pdf_path = workspace.books_dir / doc["relativePath"]

    already_done = set(ckpt.get("processedPages", []))
    if explicit_pages:
        candidates = parse_page_selection(explicit_pages, doc["pageCount"])
    else:
        scope = ckpt.get("selectedPageScope") or list(range(1, doc["pageCount"] + 1))
        candidates = list(scope)

    if not reprocess:
        pending = [
            p
            for p in candidates
            if p not in already_done or not workspace.page_result_path(doc_id, p).is_file()
        ]
    else:
        pending = list(candidates)

    effective_limit = batch_size or ckpt.get("recommendedNextBatchSize") or ckpt["maxBatchSize"]
    if effective_limit > MAX_BATCH_PAGES:
        raise ValueError(
            f"Tamanho de lote ({effective_limit}) excede o máximo obrigatório de {MAX_BATCH_PAGES} páginas."
        )
    effective_limit = max(1, effective_limit)
    batch_pages = pending[:effective_limit]

    if not batch_pages:
        ckpt["status"] = "completed"
        ckpt["updatedAtUtc"] = utc_now_iso()
        atomic_write_json(workspace.checkpoint_path(doc_id), ckpt)
        totals = _consolidate_doc_artifacts(workspace, doc_id)
        return {
            "docId": doc_id,
            "status": "no_pending_pages",
            "pagesProcessedNow": [],
            "skippedCachedPages": len(candidates),
            **totals,
        }

    # Marca em andamento antes da leitura para suportar retomada limpa em caso de interrupção
    ckpt["status"] = "interrupted"
    ckpt["updatedAtUtc"] = utc_now_iso()
    atomic_write_json(workspace.checkpoint_path(doc_id), ckpt)

    reader = PdfReader(str(pdf_path), strict=False)
    pdfium_doc = pdfium.PdfDocument(str(pdf_path))

    diagrams_batch = 0
    variants_batch = 0
    games_batch = 0
    validated_batch = 0
    review_batch = 0
    page_summaries: list[dict[str, Any]] = []

    pos_schema = load_schema("extracted-position.schema.json")
    try:
        for page_num in batch_pages:
            page_res = extract_single_page(
                pdf_path,
                reader,
                pdfium_doc,
                doc_record=doc,
                physical_page=page_num,
                render_dpi=render_dpi,
            )

            if with_stockfish:
                for pos in page_res["positions"]:
                    if pos["fen"] and pos["validationStatus"] in (
                        "verified_legal",
                        "partial_metadata",
                    ):
                        pos["stockfishAnalysis"] = analyze_fen_with_stockfish(
                            pos["fen"],
                            stockfish_path=stockfish_path,
                            depth=stockfish_depth,
                        )

            for pos in page_res["positions"]:
                jsonschema.validate(instance=pos, schema=pos_schema)
                if pos["validationStatus"] in ("verified_legal", "partial_metadata"):
                    validated_batch += 1
                else:
                    review_batch += 1

            atomic_write_json(workspace.page_result_path(doc_id, page_num), page_res)
            already_done.add(page_num)

            diag_count = max(page_res["visualDiagramsCount"], page_res["fenMatchesCount"])
            diagrams_batch += diag_count
            variants_batch += int(page_res["variantsDetected"])
            games_batch += len(page_res["games"])
            page_summaries.append(
                {
                    "physicalPage": page_num,
                    "printedPage": page_res["printedPage"],
                    "pageClass": page_res["pageClass"],
                    "positions": len(page_res["positions"]),
                    "games": len(page_res["games"]),
                }
            )
    finally:
        pdfium_doc.close()

    next_limit = compute_adaptive_batch_limit(
        ckpt["maxBatchSize"], diagrams_batch, variants_batch, len(batch_pages)
    )
    scope_set = set(ckpt.get("selectedPageScope") or range(1, doc["pageCount"] + 1))
    all_scope_done = scope_set.issubset(already_done)

    batch_entry = {
        "batchId": f"batch-{len(ckpt['batches']) + 1:03d}-{uuid.uuid4().hex[:6]}",
        "pages": batch_pages,
        "diagramsDetected": diagrams_batch,
        "variantsDetected": variants_batch,
        "gamesDetected": games_batch,
        "positionsValidated": validated_batch,
        "positionsNeedsReview": review_batch,
        "adaptiveLimitNext": next_limit,
        "completedAtUtc": utc_now_iso(),
    }

    ckpt["processedPages"] = sorted(already_done)
    ckpt["recommendedNextBatchSize"] = next_limit
    ckpt["status"] = "completed" if all_scope_done else "in_progress"
    ckpt["updatedAtUtc"] = utc_now_iso()
    ckpt["batches"].append(batch_entry)

    jsonschema.validate(instance=ckpt, schema=load_schema("batch-checkpoint.schema.json"))
    atomic_write_json(workspace.checkpoint_path(doc_id), ckpt)
    totals = _consolidate_doc_artifacts(workspace, doc_id)

    return {
        "docId": doc_id,
        "fileName": doc["fileName"],
        "batchId": batch_entry["batchId"],
        "status": ckpt["status"],
        "pagesProcessedNow": batch_pages,
        "pageSummaries": page_summaries,
        "diagramsInBatch": diagrams_batch,
        "variantsInBatch": variants_batch,
        "adaptiveNextBatchSize": next_limit,
        "processedTotal": len(ckpt["processedPages"]),
        "scopeTotal": len(scope_set),
        **totals,
    }


def revalidate_extracted_positions(
    workspace: PipelineWorkspace,
    *,
    doc_selector: str | None = None,
    with_stockfish: bool = False,
    stockfish_path: str | Path | None = None,
    stockfish_depth: int = 10,
) -> dict[str, Any]:
    """Revalida todas as posições persistidas de um livro e opcionalmente anexa análise Stockfish."""
    doc, _ = get_active_doc_and_checkpoint(workspace, doc_selector)
    doc_id = doc["docId"]
    inter_dir = workspace.doc_intermediate_dir(doc_id)
    page_files = sorted(inter_dir.glob("page_*.json"))

    verified_count = 0
    partial_count = 0
    review_count = 0
    rejected_count = 0
    stockfish_analyzed = 0

    for pf in page_files:
        pdata = read_json_if_exists(pf)
        if not pdata:
            continue
        changed = False
        for pos in pdata.get("positions", []):
            if pos.get("fen"):
                kh = pos["knownHistory"]
                check = validate_fen_record(
                    pos["fen"],
                    explicit_turn=pos["sideToMove"] in ("w", "b"),
                    explicit_castling=bool(kh.get("explicitCastling")),
                    explicit_ep=bool(kh.get("explicitEnPassant")),
                    explicit_clocks=bool(kh.get("explicitClocks")),
                )
                # Preserva revisão obrigatória quando veio de notação descritiva ou ambiguidade
                if pos["validationStatus"] != "needs_human_review":
                    pos["validationStatus"] = check["validationStatus"]
                    changed = True
                if with_stockfish and pos["stockfishAnalysis"] is None and check["fen"]:
                    sf = analyze_fen_with_stockfish(
                        check["fen"],
                        stockfish_path=stockfish_path,
                        depth=stockfish_depth,
                    )
                    if sf is not None:
                        pos["stockfishAnalysis"] = sf
                        stockfish_analyzed += 1
                        changed = True

            st = pos["validationStatus"]
            if st == "verified_legal":
                verified_count += 1
            elif st == "partial_metadata":
                partial_count += 1
            elif st == "needs_human_review":
                review_count += 1
            else:
                rejected_count += 1

        if changed:
            atomic_write_json(pf, pdata)

    totals = _consolidate_doc_artifacts(workspace, doc_id)
    return {
        "docId": doc_id,
        "verifiedLegal": verified_count,
        "partialMetadata": partial_count,
        "needsHumanReview": review_count,
        "rejectedIllegal": rejected_count,
        "stockfishAnalyzedNow": stockfish_analyzed,
        **totals,
    }
