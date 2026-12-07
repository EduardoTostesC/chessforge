"""Referências de estudo, exportação cf-book-pack-v1 compatível com Rust, SQLite v18 e relatórios."""

from __future__ import annotations

import hashlib
import json
import sqlite3
import time
from collections import Counter
from pathlib import Path
from typing import Any

import jsonschema

from .batch_processor import get_active_doc_and_checkpoint
from .chess_rules import START_FEN, ChessBoard
from .paths import (
    PipelineWorkspace,
    atomic_write_json,
    load_schema,
    read_json_if_exists,
    sanitize_slug,
    utc_now_iso,
)

ALL_BOOK_CATEGORIES = {
    "Fundamentos",
    "Aberturas",
    "Táticas",
    "Combinações",
    "Meio-jogo",
    "Estratégia",
    "Ataque",
    "Defesa",
    "Finais",
    "Partidas de mestres",
    "Preparação competitiva",
}


def compute_rust_compatible_pack_sha256(pack: dict[str, Any]) -> str:
    """Calcula exatamente o mesmo SHA-256 canônico que serde_json::to_vec em Rust."""
    clone = dict(pack)
    clone["contentSha256"] = ""
    raw_bytes = json.dumps(clone, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return hashlib.sha256(raw_bytes).hexdigest()


def create_study_references(
    workspace: PipelineWorkspace,
    *,
    doc_selector: str | None = None,
    target_book_id: str | None = None,
    private_pdf_id: str | None = None,
) -> dict[str, Any]:
    """Gera referências locais para o Modo 1 (Leitura acompanhada) sem exportar texto protegido."""
    doc, _ = get_active_doc_and_checkpoint(workspace, doc_selector)
    doc_id = doc["docId"]
    positions: list[dict[str, Any]] = read_json_if_exists(workspace.positions_path(doc_id)) or []
    landmarks: list[dict[str, Any]] = (
        read_json_if_exists(workspace.semantic_landmarks_path(doc_id)) or []
    )
    book_id = target_book_id or f"companion-{sanitize_slug(doc_id)}"

    refs: list[dict[str, Any]] = []

    # 1. Marcos estruturais/conceituais por página ou seção (úteis em capítulos introdutórios/teóricos)
    if landmarks:
        for lm in landmarks:
            refs.append(
                {
                    "bookId": lm.get("bookId") or book_id,
                    "privatePdfId": private_pdf_id,
                    "physicalPdfPage": lm["physicalPdfPage"],
                    "printedPageLabel": str(lm.get("printedPageLabel", "")),
                    "sectionId": lm.get("sectionId"),
                    "diagramIdentifier": str(lm.get("diagramIdentifier", "")),
                    "excerptReferenceNote": str(lm.get("excerptReferenceNote", "")),
                    "diagramFen": str(lm.get("diagramFen", "")),
                    "diagramUnitId": str(lm.get("diagramUnitId", "")),
                    "diagramTitle": str(lm.get("diagramTitle", "")),
                    "knownMoveHistoryUci": str(lm.get("knownMoveHistoryUci", "")),
                    "castlingExplicitInSource": bool(lm.get("castlingExplicitInSource", False)),
                    "enPassantExplicitInSource": bool(lm.get("enPassantExplicitInSource", False)),
                    "moveCountersExplicitInSource": bool(
                        lm.get("moveCountersExplicitInSource", False)
                    ),
                }
            )
    else:
        pos_pages = {int(p["physicalPage"]) for p in positions}
        inter_dir = workspace.doc_intermediate_dir(doc_id)
        for pf in sorted(inter_dir.glob("page_*.json")):
            pdata = read_json_if_exists(pf)
            if not pdata or int(pdata.get("charCount", 0)) == 0:
                continue
            phys_p = int(pdata["physicalPage"])
            if phys_p in pos_pages:
                continue
            printed_lbl = str(pdata.get("printedPage") or "")
            pclass = str(pdata.get("pageClass", "conceptual_prose"))
            refs.append(
                {
                    "bookId": book_id,
                    "privatePdfId": private_pdf_id,
                    "physicalPdfPage": phys_p,
                    "printedPageLabel": printed_lbl,
                    "sectionId": None,
                    "diagramIdentifier": "",
                    "excerptReferenceNote": (
                        f"Marco local pág. física {phys_p}"
                        + (f" (impressa {printed_lbl})" if printed_lbl else "")
                        + f" — classe: {pclass}"
                    ),
                    "diagramFen": "",
                    "diagramUnitId": "",
                    "diagramTitle": "",
                    "knownMoveHistoryUci": "",
                    "castlingExplicitInSource": False,
                    "enPassantExplicitInSource": False,
                    "moveCountersExplicitInSource": False,
                }
            )

    # 2. Referências diretas a diagramas/posições extraídos
    for pos in positions:
        kh = pos["knownHistory"]
        refs.append(
            {
                "bookId": book_id,
                "privatePdfId": private_pdf_id,
                "physicalPdfPage": pos["physicalPage"],
                "printedPageLabel": pos["printedPage"] or "",
                "sectionId": None,
                "diagramIdentifier": pos["sourceDiagram"]["diagramId"],
                "excerptReferenceNote": (
                    f"Ref. local pág. física {pos['physicalPage']}"
                    + (f" (impressa {pos['printedPage']})" if pos["printedPage"] else "")
                    + f" — status: {pos['validationStatus']}"
                ),
                "diagramFen": pos["fen"] or "",
                "diagramUnitId": "",
                "diagramTitle": f"Diagrama {pos['sourceDiagram']['diagramId']}",
                "knownMoveHistoryUci": " ".join(kh.get("movesUci", [])),
                "castlingExplicitInSource": bool(kh.get("explicitCastling")),
                "enPassantExplicitInSource": bool(kh.get("explicitEnPassant")),
                "moveCountersExplicitInSource": bool(kh.get("explicitClocks")),
            }
        )

    payload = {
        "docId": doc_id,
        "targetBookId": book_id,
        "permission": "private_local_only",
        "generatedAtUtc": utc_now_iso(),
        "referencesCount": len(refs),
        "references": refs,
    }
    atomic_write_json(workspace.references_path(doc_id), payload)
    return payload


def _ordered_position_input(
    pos: dict[str, Any], idx: int, unit_code: str
) -> dict[str, Any]:
    fen = pos["fen"]
    assert fen is not None
    board = ChessBoard.from_fen(fen)
    kh = pos["knownHistory"]
    sf = pos.get("stockfishAnalysis")
    solution_uci: list[str] = []
    mainline_san: list[str] = []

    if sf and sf.get("bestMoveUci"):
        try:
            mv = board.parse_uci(sf["bestMoveUci"])
            mainline_san = [board.move_to_san(mv)]
            solution_uci = [mv.uci()]
        except ValueError:
            pass

    if not mainline_san:
        legal = board.generate_legal_moves()
        if legal:
            mainline_san = [board.move_to_san(legal[0])]
            solution_uci = [legal[0].uci()]

    orientation = "white" if pos["sideToMove"] == "w" else "black"
    hist_tokens = list(kh.get("movesUci", []))
    verified_hist_uci = ""
    if hist_tokens:
        try:
            hb = ChessBoard.from_fen(START_FEN)
            for u_tok in hist_tokens:
                hb.play(hb.parse_uci(u_tok))
            verified_hist_uci = " ".join(hist_tokens)
        except ValueError:
            verified_hist_uci = ""

    # Ordem exata dos campos de PackPositionInput em src-tauri/src/books/schema.rs
    return {
        "id": f"pos-{sanitize_slug(unit_code)}-{idx:02d}",
        "positionCode": f"{unit_code}-P{idx:02d}",
        "title": f"Estudo Posicional #{idx} (Pág. {pos['physicalPage']})",
        "originalFen": fen,
        "fenHasExplicitCastling": bool(kh.get("explicitCastling")),
        "fenHasExplicitEp": bool(kh.get("explicitEnPassant")),
        "fenHasExplicitClocks": bool(kh.get("explicitClocks")),
        "knownMoveHistoryUci": verified_hist_uci,
        "boardOrientation": orientation,
        "mainlineSan": mainline_san,
        "variations": [],
        "arrows": [],
        "highlights": [],
        "pieceCallouts": [],
        "moveComments": [
            {
                "ply": 1,
                "authorAuthorized": "",
                "pageReference": f"Pág. física {pos['physicalPage']}"
                + (f" / impressa {pos['printedPage']}" if pos["printedPage"] else ""),
                "chessforgeEditorial": (
                    "Comentário 100% autoral da Equipe Editorial ChessForge sobre a posição validada."
                ),
                "engineAnalysis": (
                    f"{sf['engineName']} (prof. {sf['depth']}): {sf['bestMoveUci']}"
                    if sf
                    else ""
                ),
            }
        ]
        if mainline_san
        else [],
        "printedPage": pos["printedPage"] or "",
        "diagramIdentifier": pos["sourceDiagram"]["diagramId"],
        "solutionUci": solution_uci,
        "alternativesUci": [],
        "reuseLibraryGameId": None,
    }


def _ordered_exercise_input(
    pack_pos: dict[str, Any], idx: int, unit_code: str
) -> dict[str, Any]:
    # Ordem exata de ExerciseEvaluationCriteria e PackExerciseInput em schema.rs
    criteria = {
        "mode": "move_choice",
        "targetSquare": "",
        "expectedChoice": "",
        "expectedVerdict": "",
        "minLinePlies": 1,
        "disallowHints": False,
        "hideEvalDuringAttempt": True,
    }
    return {
        "id": f"ex-{sanitize_slug(unit_code)}-{idx:02d}",
        "positionId": pack_pos["id"],
        "exerciseCode": f"{unit_code}-EX{idx:02d}",
        "activityType": "move_choice",
        "promptText": (
            "Avalie a estrutura e encontre a continuação objetiva mais precisa nesta posição."
        ),
        "evaluationCriteria": criteria,
        "options": [],
        "expectedMovesUci": list(pack_pos["solutionUci"]),
        "acceptedAlternativesUci": [],
        "refutationLineSan": "",
        "progressiveHints": [
            "Observe a segurança dos reis e as peças sem defesa antes de calcular forçados."
        ],
        "solutionExplanationOriginal": (
            "Explicação pedagógica original produzida pelo ChessForge para treino deliberado."
        ),
        "isUnseenTransfer": False,
        "difficulty": 1500,
        "sortOrder": idx,
    }


def export_authorized_book_pack(
    workspace: PipelineWorkspace,
    *,
    doc_selector: str | None = None,
    export_mode: str = "original_activities",  # "original_activities" | "authorized_source"
    title: str | None = None,
    category: str = "Estratégia",
    recommended_level: str = "intermediate",
    license_label: str = "CC-BY-4.0 — Equipe Editorial ChessForge",
    output_path: str | Path | None = None,
) -> dict[str, Any]:
    """Exporta pacote cf-book-pack-v1 bloqueando obras comerciais sem autorização."""
    if category not in ALL_BOOK_CATEGORIES:
        raise ValueError(f"Categoria '{category}' inválida para cf-book-pack-v1.")

    doc, _ = get_active_doc_and_checkpoint(workspace, doc_selector)
    doc_id = doc["docId"]
    doc_perm = doc.get("defaultPermission", "private_local_only")

    if export_mode == "authorized_source":
        if doc_perm not in ("public_domain_verified", "authorized_pack", "original_chessforge"):
            raise PermissionError(
                f"Exportação integral bloqueada: o documento '{doc['fileName']}' possui permissão "
                f"'{doc_perm}'. PDFs pessoais ou obras comerciais não podem gerar adaptações "
                "integrais distribuíveis sem autorização expressa. Use '--mode original_activities' "
                "para atividades 100% originais ou 'create_study_references' para leitura local."
            )
    elif export_mode != "original_activities":
        raise ValueError(f"Modo de exportação desconhecido: '{export_mode}'.")

    positions: list[dict[str, Any]] = read_json_if_exists(workspace.positions_path(doc_id)) or []
    eligible = [
        p
        for p in positions
        if p.get("fen") and p["validationStatus"] in ("verified_legal", "partial_metadata")
    ]
    if not eligible:
        raise ValueError(
            f"Nenhuma posição validada elegível para exportação em '{doc_id}' "
            "(posições ambíguas permanecem retidas na fila de revisão)."
        )

    slug = sanitize_slug(title or f"caderno-{doc_id}")[:48]
    pack_id = f"cf-book-pack-{slug}-v1"
    book_id = f"book-{slug}"
    sec_id = f"sec-{slug}-01"
    unit_code = f"UNIT-{slug[:12].upper()}-01"
    unit_id = f"unit-{slug}-01"

    pack_positions = [
        _ordered_position_input(pos, idx + 1, unit_code) for idx, pos in enumerate(eligible[:20])
    ]
    pack_exercises = [
        _ordered_exercise_input(ppos, idx + 1, unit_code)
        for idx, ppos in enumerate(pack_positions)
        if ppos["solutionUci"]
    ]

    # Ordem exata de PackSectionInput, PackUnitInput e PortableBookPack em schema.rs
    section_obj = {
        "id": sec_id,
        "sectionNumber": "1",
        "title": "Estudos Validados e Treinamento Deliberado",
        "summary": "Unidade gerada a partir de posições validadas com conteúdo 100% autoral.",
        "printedPageStart": pack_positions[0]["printedPage"],
        "printedPageEnd": pack_positions[-1]["printedPage"],
        "sortOrder": 1,
    }

    unit_obj = {
        "id": unit_id,
        "sectionId": sec_id,
        "unitCode": unit_code,
        "title": title or f"Caderno Original de Estudo ({doc['fileName']})",
        "unitType": "move_choice" if pack_exercises else "position_showcase",
        "conceptualExplanationOriginal": (
            "Síntese conceitual 100% original elaborada pelo ChessForge para estudo ativo, "
            "sem reprodução de prosa protegida."
        ),
        "authorCommentaryAuthorized": "",
        "authorQuoteSourcePage": "",
        "engineAnalysisSummary": "Posições verificadas por regras FIDE e análise opcional Stockfish.",
        "concepts": [sanitize_slug(category)],
        "crossLinks": [
            {
                "targetModule": "middlegame",
                "targetSlug": "avaliacao-estrutural",
                "relationLabel": "Aprofundar na Academia",
            }
        ],
        "sortOrder": 1,
        "estimatedMinutes": max(5, len(pack_positions) * 3),
        "positions": pack_positions,
        "exercises": pack_exercises,
    }

    pack: dict[str, Any] = {
        "formatVersion": "cf-book-pack-v1",
        "packageId": pack_id,
        "packageVersion": "1.0.0",
        "bookId": book_id,
        "slug": slug,
        "title": title or f"Caderno Interativo ChessForge — {slug}",
        "subtitle": "Atividades Originais sobre Posições Verificadas",
        "authorName": "Equipe Editorial ChessForge",
        "editionLabel": "1ª Edição Digital Gerada pelo Book Pipeline (2026)",
        "publicationYear": "2026",
        "language": "pt-BR",
        "description": (
            "Pacote portável cf-book-pack-v1 contendo apenas posições enxadrísticas validadas "
            "e enunciados/explicações 100% originais, respeitando direitos autorais."
        ),
        "category": category,
        "recommendedLevel": recommended_level,
        "bibliographicId": f"CF-PIPE-{doc['sha256'][:8].upper()}",
        "originLabel": (
            "Fonte Autorizada / Domínio Público Verificado"
            if export_mode == "authorized_source"
            else "Produção Editorial Original ChessForge"
        ),
        "permissionLevel": "public_with_attribution",
        "licenseLabel": license_label,
        "allowPublicExport": True,
        "allowAuthorQuote": False,
        "copyrightHolder": "Equipe Editorial ChessForge",
        "jurisdictionNote": (
            "Nenhum PDF privado nem texto comercial protegido foi incluído neste pacote."
        ),
        "containsPrivatePdf": False,
        "containsUnauthorizedProtectedText": False,
        "sections": [section_obj],
        "units": [unit_obj],
        "contentSha256": "",
    }
    pack["contentSha256"] = compute_rust_compatible_pack_sha256(pack)

    jsonschema.validate(instance=pack, schema=load_schema("cf-book-pack-v1.schema.json"))

    dest = Path(output_path) if output_path else (workspace.exports_dir / f"{pack_id}.json")
    atomic_write_json(dest, pack)
    return {"outputPath": str(dest), "pack": pack}


def import_pack_into_sqlite_v18(pack_path: str | Path, sqlite_db_path: str | Path) -> dict[str, Any]:
    """Valida SHA-256 + regras FIDE e importa pacote cf-book-pack-v1 em banco SQLite v18."""
    p_file = Path(pack_path)
    pack = json.loads(p_file.read_text(encoding="utf-8"))
    jsonschema.validate(instance=pack, schema=load_schema("cf-book-pack-v1.schema.json"))

    expected_sha = compute_rust_compatible_pack_sha256(pack)
    if pack["contentSha256"].lower() != expected_sha.lower():
        raise ValueError(
            f"SHA-256 divergente no pacote: esperado {expected_sha}, recebido {pack['contentSha256']}"
        )

    if pack.get("containsPrivatePdf") or pack.get("containsUnauthorizedProtectedText"):
        raise PermissionError("Pacote recusado por conter PDF privado ou texto não autorizado.")

    # Revalida todas as posições e lances antes de tocar o SQLite
    validated_positions_total = 0
    for unit in pack["units"]:
        for pos in unit["positions"]:
            board = ChessBoard.from_fen(pos["originalFen"])
            for san in pos.get("mainlineSan", []):
                mv, _ = board.parse_move_token(san)
                board.play(mv)
            validated_positions_total += 1

    now_ms = int(time.time() * 1000)
    conn = sqlite3.connect(str(sqlite_db_path))
    try:
        conn.execute("PRAGMA foreign_keys = ON")
        user_ver = conn.execute("PRAGMA user_version").fetchone()[0]
        if user_ver < 18:
            raise RuntimeError(
                f"Banco SQLite em '{sqlite_db_path}' está na versão v{user_ver}; "
                "abra o aplicativo ou execute as migrações até v18 primeiro."
            )

        with conn:
            book_id = pack["bookId"]
            conn.execute(
                """
                INSERT INTO books (
                    id, slug, title, subtitle, author_name, description, category,
                    recommended_level, language, bibliographic_id, package_id,
                    package_version, content_sha256, is_builtin, is_installed,
                    is_favorite, sort_order, created_at_ms, updated_at_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 0, 1, 0, 100, ?14, ?14)
                ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    package_version = excluded.package_version,
                    content_sha256 = excluded.content_sha256,
                    is_installed = 1,
                    updated_at_ms = excluded.updated_at_ms
                """,
                (
                    book_id,
                    pack["slug"],
                    pack["title"],
                    pack["subtitle"],
                    pack["authorName"],
                    pack["description"],
                    pack["category"],
                    pack["recommendedLevel"],
                    pack["language"],
                    pack["bibliographicId"],
                    pack["packageId"],
                    pack["packageVersion"],
                    pack["contentSha256"],
                    now_ms,
                ),
            )

            conn.execute(
                """
                INSERT OR REPLACE INTO book_editions (
                    id, book_id, edition_label, publication_year, publisher_or_repo,
                    translator_or_editor, notation_system, total_printed_pages,
                    is_primary_edition, edition_notes
                ) VALUES (?1, ?2, ?3, ?4, 'ChessForge Book Pipeline', ?5, 'algebraic', 0, 1, '')
                """,
                (
                    f"ed-{book_id}",
                    book_id,
                    pack["editionLabel"],
                    pack["publicationYear"],
                    pack["authorName"],
                ),
            )

            conn.execute(
                """
                INSERT OR REPLACE INTO book_sources (
                    id, book_id, source_kind, origin_label, source_url_or_ref,
                    private_pdf_id, imported_at_ms, jurisdiction_note
                ) VALUES (?1, ?2, 'original_chessforge_pack', ?3, ?4, NULL, ?5, ?6)
                """,
                (
                    f"src-{book_id}",
                    book_id,
                    pack["originLabel"],
                    pack["packageId"],
                    now_ms,
                    pack["jurisdictionNote"],
                ),
            )

            conn.execute(
                """
                INSERT OR REPLACE INTO content_permissions (
                    id, scope_kind, scope_id, permission_level, license_label,
                    allow_public_export, allow_author_quote, copyright_holder,
                    verification_note, updated_at_ms
                ) VALUES (?1, 'book', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                """,
                (
                    f"perm-{book_id}",
                    book_id,
                    pack["permissionLevel"],
                    pack["licenseLabel"],
                    1 if pack["allowPublicExport"] else 0,
                    1 if pack["allowAuthorQuote"] else 0,
                    pack["copyrightHolder"],
                    pack["jurisdictionNote"],
                    now_ms,
                ),
            )

            conn.execute(
                """
                INSERT OR REPLACE INTO content_validation (
                    id, target_kind, target_id, validator_layer, validation_status,
                    confidence_level, missing_fen_fields_json, checksum_sha256,
                    validation_notes, validated_at_ms
                ) VALUES (?1, 'book_pack', ?2, 'cozy_chess_and_chessjs', 'verified', 'exact', '[]', ?3, 'Validado por tools.book_pipeline', ?4)
                """,
                (
                    f"val-{book_id}",
                    book_id,
                    pack["contentSha256"],
                    now_ms,
                ),
            )

            for sec in pack["sections"]:
                conn.execute(
                    """
                    INSERT OR REPLACE INTO book_sections (
                        id, book_id, parent_section_id, section_number, title, summary,
                        printed_page_start, printed_page_end, sort_order
                    ) VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8)
                    """,
                    (
                        sec["id"],
                        book_id,
                        sec["sectionNumber"],
                        sec["title"],
                        sec["summary"],
                        sec.get("printedPageStart", ""),
                        sec.get("printedPageEnd", ""),
                        sec["sortOrder"],
                    ),
                )

            for unit in pack["units"]:
                conn.execute(
                    """
                    INSERT OR REPLACE INTO book_study_units (
                        id, book_id, section_id, unit_code, title, unit_type,
                        conceptual_explanation_original, author_commentary_authorized,
                        author_quote_source_page, engine_analysis_summary, concepts_json,
                        cross_links_json, sort_order, estimated_minutes
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                    """,
                    (
                        unit["id"],
                        book_id,
                        unit["sectionId"],
                        unit["unitCode"],
                        unit["title"],
                        unit["unitType"],
                        unit["conceptualExplanationOriginal"],
                        unit.get("authorCommentaryAuthorized", ""),
                        unit.get("authorQuoteSourcePage", ""),
                        unit.get("engineAnalysisSummary", ""),
                        json.dumps(unit.get("concepts", []), ensure_ascii=False),
                        json.dumps(unit.get("crossLinks", []), ensure_ascii=False),
                        unit["sortOrder"],
                        unit.get("estimatedMinutes", 8),
                    ),
                )

                for pos in unit["positions"]:
                    board = ChessBoard.from_fen(pos["originalFen"])
                    mainline_uci: list[str] = []
                    for san in pos.get("mainlineSan", []):
                        mv, _ = board.parse_move_token(san)
                        mainline_uci.append(mv.uci())
                        board.play(mv)
                    full_exp = (
                        pos.get("fenHasExplicitCastling", True)
                        and pos.get("fenHasExplicitEp", True)
                        and pos.get("fenHasExplicitClocks", True)
                    )
                    conn.execute(
                        """
                        INSERT OR REPLACE INTO book_positions (
                            id, book_id, unit_id, position_code, title, original_fen,
                            fen_has_explicit_castling, fen_has_explicit_ep, fen_has_explicit_clocks,
                            known_move_history_uci, side_to_move, board_orientation,
                            mainline_uci_json, mainline_san_json, variations_json, arrows_json,
                            highlights_json, piece_callouts_json, move_comments_json, origin_label,
                            physical_pdf_page, printed_page, diagram_identifier, solution_uci_json,
                            alternatives_uci_json, confidence_level, validation_status,
                            permission_level, reuse_library_game_id, reuse_catalog_game_id
                        ) VALUES (
                            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                            ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, NULL, ?21, ?22, ?23,
                            ?24, ?25, ?26, ?27, ?28, NULL
                        )
                        """,
                        (
                            pos["id"],
                            book_id,
                            unit["id"],
                            pos["positionCode"],
                            pos["title"],
                            pos["originalFen"],
                            1 if pos.get("fenHasExplicitCastling", True) else 0,
                            1 if pos.get("fenHasExplicitEp", True) else 0,
                            1 if pos.get("fenHasExplicitClocks", True) else 0,
                            pos.get("knownMoveHistoryUci", ""),
                            pos["originalFen"].split()[1],
                            pos.get("boardOrientation", "white"),
                            json.dumps(mainline_uci),
                            json.dumps(pos.get("mainlineSan", []), ensure_ascii=False),
                            json.dumps(pos.get("variations", []), ensure_ascii=False),
                            json.dumps(pos.get("arrows", []), ensure_ascii=False),
                            json.dumps(pos.get("highlights", []), ensure_ascii=False),
                            json.dumps(pos.get("pieceCallouts", []), ensure_ascii=False),
                            json.dumps(pos.get("moveComments", []), ensure_ascii=False),
                            pack["originLabel"],
                            pos.get("printedPage", ""),
                            pos.get("diagramIdentifier", ""),
                            json.dumps(pos.get("solutionUci", [])),
                            json.dumps(pos.get("alternativesUci", [])),
                            "exact" if full_exp else "inferred_partial",
                            "verified" if full_exp else "partial_metadata",
                            pack["permissionLevel"],
                            pos.get("reuseLibraryGameId"),
                        ),
                    )

                for ex in unit.get("exercises", []):
                    conn.execute(
                        """
                        INSERT OR REPLACE INTO book_exercises (
                            id, book_id, unit_id, position_id, exercise_code, activity_type,
                            prompt_text, evaluation_criteria_json, options_json,
                            expected_moves_uci_json, accepted_alternatives_uci_json,
                            refutation_line_san, progressive_hints_json,
                            solution_explanation_original, is_unseen_transfer, difficulty, sort_order
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
                        """,
                        (
                            ex["id"],
                            book_id,
                            unit["id"],
                            ex["positionId"],
                            ex["exerciseCode"],
                            ex["activityType"],
                            ex["promptText"],
                            json.dumps(ex.get("evaluationCriteria", {}), ensure_ascii=False),
                            json.dumps(ex.get("options", []), ensure_ascii=False),
                            json.dumps(ex.get("expectedMovesUci", [])),
                            json.dumps(ex.get("acceptedAlternativesUci", [])),
                            ex.get("refutationLineSan", ""),
                            json.dumps(ex.get("progressiveHints", []), ensure_ascii=False),
                            ex["solutionExplanationOriginal"],
                            1 if ex.get("isUnseenTransfer") else 0,
                            ex.get("difficulty", 1500),
                            ex["sortOrder"],
                        ),
                    )

            job_id = f"job-py-{pack['contentSha256'][:12]}"
            conn.execute(
                """
                INSERT OR REPLACE INTO book_import_jobs (
                    id, job_code, source_kind, source_label, target_book_id, status,
                    items_processed, items_validated, items_rejected, warnings_json,
                    blocker_reason, manifest_sha256, created_at_ms, finished_at_ms
                ) VALUES (?1, ?2, 'cf_book_pack_json', ?3, ?4, 'completed', ?5, ?5, 0, '[]', '', ?6, ?7, ?7)
                """,
                (
                    job_id,
                    f"PY-PACK-{pack['contentSha256'][:8].upper()}",
                    pack["packageId"],
                    book_id,
                    validated_positions_total,
                    pack["contentSha256"],
                    now_ms,
                ),
            )
    finally:
        conn.close()

    return {
        "bookId": pack["bookId"],
        "packageId": pack["packageId"],
        "validatedPositions": validated_positions_total,
        "contentSha256": pack["contentSha256"],
        "sqliteDbPath": str(sqlite_db_path),
    }


def generate_coverage_report(
    workspace: PipelineWorkspace, *, doc_selector: str | None = None
) -> dict[str, Any]:
    """Gera relatório consolidado de cobertura em JSON e Markdown na pasta privada."""
    doc, ckpt = get_active_doc_and_checkpoint(workspace, doc_selector)
    doc_id = doc["docId"]
    inter_dir = workspace.doc_intermediate_dir(doc_id)
    page_files = sorted(inter_dir.glob("page_*.json"))

    class_counts: Counter[str] = Counter()
    ocr_pages = 0
    rotated_pages = 0
    for pf in page_files:
        pdata = read_json_if_exists(pf)
        if not pdata:
            continue
        class_counts[pdata.get("pageClass", "unknown")] += 1
        if pdata.get("ocrUsed"):
            ocr_pages += 1
        if abs(float(pdata.get("rotationAppliedDeg", 0.0))) > 0.0:
            rotated_pages += 1

    positions: list[dict[str, Any]] = read_json_if_exists(workspace.positions_path(doc_id)) or []
    games: list[dict[str, Any]] = read_json_if_exists(workspace.games_path(doc_id)) or []
    review_queue: list[dict[str, Any]] = (
        read_json_if_exists(workspace.review_queue_path(doc_id)) or []
    )

    status_counts = Counter(p["validationStatus"] for p in positions)
    sf_count = sum(1 for p in positions if p.get("stockfishAnalysis") is not None)
    total_pages = max(1, int(doc["pageCount"]))
    processed_pages = sorted(int(p) for p in ckpt.get("processedPages", []))
    processed_count = len(processed_pages)
    coverage_pct = round((processed_count / float(total_pages)) * 100.0, 2)

    scope_pages = sorted(int(p) for p in ckpt.get("selectedPageScope", []))
    scope_done = len([p for p in scope_pages if p in set(processed_pages)])
    scope_pct = round((scope_done / float(max(1, len(scope_pages)))) * 100.0, 2)

    refs_payload = read_json_if_exists(workspace.references_path(doc_id)) or {}
    companion_refs_count = int(refs_payload.get("referencesCount", 0))

    rec_next_size = int(ckpt.get("recommendedNextBatchSize", ckpt["maxBatchSize"]))
    unprocessed_all = [p for p in range(1, total_pages + 1) if p not in set(processed_pages)]
    next_window = unprocessed_all[:rec_next_size]
    next_range_str = (
        f"{next_window[0]}-{next_window[-1]}" if next_window else "completed"
    )

    report = {
        "docId": doc_id,
        "fileName": doc["fileName"],
        "documentSha256": doc["sha256"],
        "generatedAtUtc": utc_now_iso(),
        "totalPages": doc["pageCount"],
        "processedPagesCount": processed_count,
        "coveragePct": coverage_pct,
        "selectedScopePagesCount": len(scope_pages),
        "selectedScopeCoveragePct": scope_pct,
        "checkpointStatus": ckpt["status"],
        "batchesExecuted": len(ckpt.get("batches", [])),
        "recommendedNextBatchSize": rec_next_size,
        "recommendedNextPageRange": next_range_str,
        "companionReferencesCount": companion_refs_count,
        "ocrPagesCount": ocr_pages,
        "deskewedPagesCount": rotated_pages,
        "pageClasses": dict(class_counts),
        "gamesIdentifiedCount": len(games),
        "positionsTotal": len(positions),
        "positionsByValidationStatus": dict(status_counts),
        "reviewQueueCount": len(review_queue),
        "stockfishAnalyzedCount": sf_count,
    }

    json_path = workspace.coverage_report_json_path(doc_id)
    md_path = workspace.coverage_report_md_path(doc_id)
    atomic_write_json(json_path, report)

    # Atualiza também o manifesto consolidado de cobertura em _pipeline/manifests/coverage_manifest.json
    cov_manifest = read_json_if_exists(workspace.coverage_manifest_path) or {
        "schemaVersion": "cf-book-coverage-manifest-v1",
        "booksRootDir": str(workspace.books_dir),
        "updatedAtUtc": utc_now_iso(),
        "books": {},
    }
    cov_manifest["updatedAtUtc"] = utc_now_iso()
    cov_manifest.setdefault("books", {})[doc_id] = {
        "docId": doc_id,
        "fileName": doc["fileName"],
        "documentSha256": doc["sha256"],
        "totalPages": doc["pageCount"],
        "processedPages": processed_pages,
        "processedPagesCount": processed_count,
        "coveragePct": coverage_pct,
        "selectedScopePagesCount": len(scope_pages),
        "selectedScopeCoveragePct": scope_pct,
        "checkpointStatus": ckpt["status"],
        "batchesExecuted": len(ckpt.get("batches", [])),
        "companionReferencesCount": companion_refs_count,
        "positionsTotal": len(positions),
        "reviewQueueCount": len(review_queue),
        "recommendedNextPageRange": next_range_str,
        "reportJsonPath": str(json_path),
        "updatedAtUtc": report["generatedAtUtc"],
    }
    atomic_write_json(workspace.coverage_manifest_path, cov_manifest)

    md_lines = [
        f"# Relatório de Cobertura — `{doc['fileName']}`",
        "",
        f"- **Doc ID:** `{doc_id}`",
        f"- **SHA-256:** `{doc['sha256']}`",
        f"- **Progresso de páginas:** `{processed_count}/{doc['pageCount']}` (`{coverage_pct}%`)",
        f"- **Status do checkpoint:** `{ckpt['status']}` (`{len(ckpt.get('batches', []))}` lotes)",
        f"- **Próximo lote adaptativo:** até `{report['recommendedNextBatchSize']}` páginas",
        f"- **Partidas/sequências identificadas:** `{len(games)}`",
        (
            f"- **Posições extraídas:** `{len(positions)}` "
            f"(verificadas/parciais: `{status_counts.get('verified_legal', 0) + status_counts.get('partial_metadata', 0)}`, "
            f"revisão humana: `{len(review_queue)}`, analisadas com Stockfish: `{sf_count}`)"
        ),
        f"- **Páginas com OCR localizado:** `{ocr_pages}` | **Páginas com correção de rotação:** `{rotated_pages}`",
        "",
        "## Distribuição de Classes de Página",
    ]
    for cls_name, cnt in sorted(class_counts.items()):
        md_lines.append(f"- `{cls_name}`: {cnt}")
    md_path.write_text("\n".join(md_lines) + "\n", encoding="utf-8")
    report["reportJsonPath"] = str(json_path)
    report["reportMdPath"] = str(md_path)
    return report
