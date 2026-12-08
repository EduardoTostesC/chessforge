pub mod evaluator;
pub mod integration;
pub mod schema;
pub mod seed;

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::{
    analysis::cache::now_ms,
    persistence::{connect, db_error, fold_search_text},
    AppResult,
};

use evaluator::{
    evaluate_and_record_book_attempt, parse_free_variation_line,
    recompute_and_persist_book_progress,
};
use integration::sync_and_build_player_book_recommendations;
use schema::{
    AddBookAnnotationRequest, BookAnnotationView, BookDetailView, BookEditionView,
    BookExerciseView, BookGameReferenceView, BookImportJobView, BookPageReferenceView,
    BookPositionView, BookProgressView, BookReviewItemView, BookSectionView, BookSourceView,
    BookStudyUnitView, BookSummaryView, BookTrainingMethodView, BooksShelfFilter,
    BooksShelfOverview, ContentPermissionView, ContentValidationView, LinkBookPdfAndPageRequest,
    PackPositionInput, PortableBookPack, SaveBookCheckpointRequest, SubmitBookAttemptRequest,
    SubmitBookAttemptResult, ALL_BOOK_CATEGORIES,
};
use seed::{
    audit_and_validate_book_pack, build_demo_competitive_book_pack, builtin_book_packs,
    compute_book_pack_sha256, ensure_books_seeded, upsert_book_pack_in_db,
    validate_book_position_input,
};

fn load_permission_for_book(conn: &Connection, book_id: &str) -> AppResult<ContentPermissionView> {
    let row = conn
        .query_row(
            "SELECT scope_kind, scope_id, permission_level, license_label,
                    allow_public_export, allow_author_quote, copyright_holder, verification_note
             FROM content_permissions
             WHERE scope_kind = 'book' AND scope_id = ?1",
            params![book_id],
            |r| {
                Ok(ContentPermissionView {
                    scope_kind: r.get(0)?,
                    scope_id: r.get(1)?,
                    permission_level: r.get(2)?,
                    license_label: r.get(3)?,
                    allow_public_export: r.get::<_, i64>(4)? != 0,
                    allow_author_quote: r.get::<_, i64>(5)? != 0,
                    copyright_holder: r.get(6)?,
                    verification_note: r.get(7)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(row.unwrap_or(ContentPermissionView {
        scope_kind: "book".into(),
        scope_id: book_id.into(),
        permission_level: "public_with_attribution".into(),
        license_label: "Original ChessForge".into(),
        allow_public_export: true,
        allow_author_quote: false,
        copyright_holder: "Equipe Editorial ChessForge".into(),
        verification_note: String::new(),
    }))
}

fn load_validation_for_target(
    conn: &Connection,
    target_kind: &str,
    target_id: &str,
) -> AppResult<ContentValidationView> {
    let row = conn
        .query_row(
            "SELECT target_kind, target_id, validator_layer, validation_status,
                    confidence_level, missing_fen_fields_json, checksum_sha256,
                    validation_notes, validated_at_ms
             FROM content_validation
             WHERE target_kind = ?1 AND target_id = ?2",
            params![target_kind, target_id],
            |r| {
                let mf_json: String = r.get(5)?;
                Ok(ContentValidationView {
                    target_kind: r.get(0)?,
                    target_id: r.get(1)?,
                    validator_layer: r.get(2)?,
                    validation_status: r.get(3)?,
                    confidence_level: r.get(4)?,
                    missing_fen_fields: serde_json::from_str(&mf_json).unwrap_or_default(),
                    checksum_sha256: r.get(6)?,
                    validation_notes: r.get(7)?,
                    validated_at_ms: r.get(8)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(row.unwrap_or(ContentValidationView {
        target_kind: target_kind.into(),
        target_id: target_id.into(),
        validator_layer: "cozy_chess".into(),
        validation_status: "verified".into(),
        confidence_level: "exact".into(),
        missing_fen_fields: vec![],
        checksum_sha256: String::new(),
        validation_notes: String::new(),
        validated_at_ms: 0,
    }))
}

#[allow(clippy::type_complexity)]
fn load_book_summary(conn: &Connection, book_id: &str) -> AppResult<BookSummaryView> {
    let (
        id,
        slug,
        title,
        subtitle,
        author_name,
        description,
        category,
        recommended_level,
        language,
        bibliographic_id,
        package_id,
        package_version,
        is_builtin,
        is_installed,
        is_favorite,
    ): (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        bool,
        bool,
        bool,
    ) = conn
        .query_row(
            "SELECT id, slug, title, subtitle, author_name, description, category,
                    recommended_level, language, bibliographic_id, package_id, package_version,
                    is_builtin, is_installed, is_favorite
             FROM books WHERE id = ?1",
            params![book_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get::<_, i64>(12)? != 0,
                    r.get::<_, i64>(13)? != 0,
                    r.get::<_, i64>(14)? != 0,
                ))
            },
        )
        .map_err(|_| format!("Livro '{book_id}' não encontrado."))?;

    let edition_label: String = conn
        .query_row(
            "SELECT edition_label FROM book_editions WHERE book_id = ?1 ORDER BY is_primary_edition DESC LIMIT 1",
            params![book_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or_else(|| "1ª Edição".into());

    let (origin_label, linked_private_pdf_id): (String, Option<String>) = conn
        .query_row(
            "SELECT origin_label, private_pdf_id
             FROM book_sources
             WHERE book_id = ?1
             ORDER BY CASE WHEN private_pdf_id IS NOT NULL THEN 0 ELSE 1 END ASC
             LIMIT 1",
            params![book_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or_else(|| ("Original ChessForge".into(), None));

    let sections_count: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM book_sections WHERE book_id = ?1",
            params![book_id],
            |r| Ok(r.get::<_, i64>(0)?.max(0) as usize),
        )
        .map_err(db_error)?;
    let units_count: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM book_study_units WHERE book_id = ?1",
            params![book_id],
            |r| Ok(r.get::<_, i64>(0)?.max(0) as usize),
        )
        .map_err(db_error)?;
    let positions_count: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM book_positions WHERE book_id = ?1",
            params![book_id],
            |r| Ok(r.get::<_, i64>(0)?.max(0) as usize),
        )
        .map_err(db_error)?;

    let permission = load_permission_for_book(conn, book_id)?;
    let validation = load_validation_for_target(conn, "book_pack", book_id)?;
    let progress = recompute_and_persist_book_progress(conn, book_id)?;

    Ok(BookSummaryView {
        id,
        slug,
        title,
        subtitle,
        author_name,
        edition_label,
        language,
        description,
        category,
        recommended_level,
        bibliographic_id,
        origin_label,
        permission,
        validation,
        package_id,
        package_version,
        is_builtin,
        is_installed,
        is_favorite,
        linked_private_pdf_id,
        sections_count,
        units_count,
        positions_count,
        progress,
    })
}

/// Carrega a estante completa da aba independente `Livros` com busca, filtros, ordenação,
/// metodologias, recomendações baseadas nas partidas reais do jogador e revisões pendentes.
pub fn list_books_shelf_overview(
    db_path: &Path,
    filter: BooksShelfFilter,
) -> AppResult<BooksShelfOverview> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    let player_recommendations = sync_and_build_player_book_recommendations(&conn)?;

    let q_folded = fold_search_text(filter.query.trim());
    let cat_filter = filter.category.trim();
    let lvl_filter = filter.level.trim();
    let lang_filter = filter.language.trim();

    let book_ids: Vec<String> = {
        let mut st = conn
            .prepare("SELECT id FROM books ORDER BY sort_order ASC, title ASC")
            .map_err(db_error)?;
        let rows = st
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let mut books = Vec::new();
    let mut due_reviews_total = 0usize;

    for bid in book_ids {
        let summary = load_book_summary(&conn, &bid)?;
        if summary.is_installed {
            due_reviews_total += summary.progress.due_reviews_count;
        }
        if filter.only_installed && !summary.is_installed {
            continue;
        }
        if filter.only_favorites && !summary.is_favorite {
            continue;
        }
        if !cat_filter.is_empty() && cat_filter != "all" && summary.category != cat_filter {
            continue;
        }
        if !lvl_filter.is_empty() && lvl_filter != "all" && summary.recommended_level != lvl_filter
        {
            continue;
        }
        if !lang_filter.is_empty() && lang_filter != "all" && summary.language != lang_filter {
            continue;
        }
        if !q_folded.is_empty() {
            let hay = fold_search_text(&format!(
                "{} {} {} {} {} {}",
                summary.title,
                summary.author_name,
                summary.description,
                summary.category,
                summary.bibliographic_id,
                summary.origin_label
            ));
            if !hay.contains(&q_folded) {
                continue;
            }
        }
        books.push(summary);
    }

    match filter.sort_by.as_str() {
        "title" => books.sort_by(|a, b| a.title.cmp(&b.title)),
        "mastery" => books.sort_by(|a, b| {
            b.progress
                .demonstrated_mastery_pct
                .partial_cmp(&a.progress.demonstrated_mastery_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        "due_reviews" => {
            books.sort_by_key(|a| std::cmp::Reverse(a.progress.due_reviews_count));
        }
        "category" => books.sort_by(|a, b| a.category.cmp(&b.category)),
        "recent" => {
            books.sort_by_key(|a| std::cmp::Reverse(a.progress.last_activity_at_ms));
        }
        _ => {}
    }

    let mut training_methods = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT id, slug, name, description_pt, recommended_modes_json
                 FROM book_training_methods ORDER BY id ASC",
            )
            .map_err(db_error)?;
        for r in st
            .query_map([], |r| {
                let modes_json: String = r.get(4)?;
                Ok(BookTrainingMethodView {
                    id: r.get(0)?,
                    slug: r.get(1)?,
                    name: r.get(2)?,
                    description_pt: r.get(3)?,
                    recommended_modes: serde_json::from_str(&modes_json).unwrap_or_default(),
                })
            })
            .map_err(db_error)?
        {
            training_methods.push(r.map_err(db_error)?);
        }
    }

    let mut import_jobs = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT id, job_code, source_kind, source_label, target_book_id, status,
                        items_processed, items_validated, items_rejected, warnings_json,
                        blocker_reason, manifest_sha256, created_at_ms, finished_at_ms
                 FROM book_import_jobs ORDER BY created_at_ms DESC LIMIT 15",
            )
            .map_err(db_error)?;
        for r in st
            .query_map([], |r| {
                let w_json: String = r.get(9)?;
                Ok(BookImportJobView {
                    id: r.get(0)?,
                    job_code: r.get(1)?,
                    source_kind: r.get(2)?,
                    source_label: r.get(3)?,
                    target_book_id: r.get(4)?,
                    status: r.get(5)?,
                    items_processed: r.get(6)?,
                    items_validated: r.get(7)?,
                    items_rejected: r.get(8)?,
                    warnings: serde_json::from_str(&w_json).unwrap_or_default(),
                    blocker_reason: r.get(10)?,
                    manifest_sha256: r.get(11)?,
                    created_at_ms: r.get(12)?,
                    finished_at_ms: r.get(13)?,
                })
            })
            .map_err(db_error)?
        {
            import_jobs.push(r.map_err(db_error)?);
        }
    }

    Ok(BooksShelfOverview {
        categories: ALL_BOOK_CATEGORIES
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        books,
        training_methods,
        player_recommendations,
        due_reviews_total,
        import_jobs,
    })
}

fn load_position_by_id(conn: &Connection, position_id: &str) -> AppResult<BookPositionView> {
    let val = load_validation_for_target(conn, "position", position_id)?;
    conn.query_row(
        "SELECT id, book_id, unit_id, position_code, title, original_fen,
                fen_has_explicit_castling, fen_has_explicit_ep, fen_has_explicit_clocks,
                known_move_history_uci, side_to_move, board_orientation,
                mainline_uci_json, mainline_san_json, variations_json,
                arrows_json, highlights_json, piece_callouts_json, move_comments_json,
                origin_label, physical_pdf_page, printed_page, diagram_identifier,
                solution_uci_json, alternatives_uci_json, confidence_level,
                validation_status, permission_level, reuse_library_game_id, reuse_catalog_game_id
         FROM book_positions WHERE id = ?1",
        params![position_id],
        |r| {
            let ml_uci: String = r.get(12)?;
            let ml_san: String = r.get(13)?;
            let var_j: String = r.get(14)?;
            let arr_j: String = r.get(15)?;
            let hl_j: String = r.get(16)?;
            let pc_j: String = r.get(17)?;
            let mc_j: String = r.get(18)?;
            let sol_j: String = r.get(23)?;
            let alt_j: String = r.get(24)?;
            Ok(BookPositionView {
                id: r.get(0)?,
                book_id: r.get(1)?,
                unit_id: r.get(2)?,
                position_code: r.get(3)?,
                title: r.get(4)?,
                original_fen: r.get(5)?,
                fen_has_explicit_castling: r.get::<_, i64>(6)? != 0,
                fen_has_explicit_ep: r.get::<_, i64>(7)? != 0,
                fen_has_explicit_clocks: r.get::<_, i64>(8)? != 0,
                known_move_history_uci: r.get(9)?,
                missing_fen_fields: val.missing_fen_fields.clone(),
                side_to_move: r.get(10)?,
                board_orientation: r.get(11)?,
                mainline_uci: serde_json::from_str(&ml_uci).unwrap_or_default(),
                mainline_san: serde_json::from_str(&ml_san).unwrap_or_default(),
                variations: serde_json::from_str(&var_j).unwrap_or_default(),
                arrows: serde_json::from_str(&arr_j).unwrap_or_default(),
                highlights: serde_json::from_str(&hl_j).unwrap_or_default(),
                piece_callouts: serde_json::from_str(&pc_j).unwrap_or_default(),
                move_comments: serde_json::from_str(&mc_j).unwrap_or_default(),
                origin_label: r.get(19)?,
                physical_pdf_page: r.get(20)?,
                printed_page: r.get(21)?,
                diagram_identifier: r.get(22)?,
                solution_uci: serde_json::from_str(&sol_j).unwrap_or_default(),
                alternatives_uci: serde_json::from_str(&alt_j).unwrap_or_default(),
                confidence_level: r.get(25)?,
                validation_status: r.get(26)?,
                permission_level: r.get(27)?,
                reuse_library_game_id: r.get(28)?,
                reuse_catalog_game_id: r.get(29)?,
            })
        },
    )
    .map_err(|_| format!("Posição '{position_id}' não encontrada."))
}

fn load_exercise_by_id(conn: &Connection, exercise_id: &str) -> AppResult<BookExerciseView> {
    conn.query_row(
        "SELECT id, book_id, unit_id, position_id, exercise_code, activity_type,
                prompt_text, evaluation_criteria_json, options_json,
                expected_moves_uci_json, accepted_alternatives_uci_json,
                refutation_line_san, progressive_hints_json,
                solution_explanation_original, is_unseen_transfer, difficulty, sort_order
         FROM book_exercises WHERE id = ?1",
        params![exercise_id],
        |r| {
            let crit_j: String = r.get(7)?;
            let opt_j: String = r.get(8)?;
            let exp_j: String = r.get(9)?;
            let alt_j: String = r.get(10)?;
            let hint_j: String = r.get(12)?;
            Ok(BookExerciseView {
                id: r.get(0)?,
                book_id: r.get(1)?,
                unit_id: r.get(2)?,
                position_id: r.get(3)?,
                exercise_code: r.get(4)?,
                activity_type: r.get(5)?,
                prompt_text: r.get(6)?,
                evaluation_criteria: serde_json::from_str(&crit_j).unwrap_or_default(),
                options: serde_json::from_str(&opt_j).unwrap_or_default(),
                expected_moves_uci: serde_json::from_str(&exp_j).unwrap_or_default(),
                accepted_alternatives_uci: serde_json::from_str(&alt_j).unwrap_or_default(),
                refutation_line_san: r.get(11)?,
                progressive_hints: serde_json::from_str(&hint_j).unwrap_or_default(),
                solution_explanation_original: r.get(13)?,
                is_unseen_transfer: r.get::<_, i64>(14)? != 0,
                difficulty: r.get(15)?,
                sort_order: r.get(16)?,
            })
        },
    )
    .map_err(|_| format!("Exercício '{exercise_id}' não encontrado."))
}

/// Carrega os detalhes integrais de um livro (edições, fontes, seções, unidades, posições,
/// referências de página/partidas, anotações multicamada e fila de revisão FSRS-5).
#[allow(clippy::type_complexity)]
pub fn get_book_detail(db_path: &Path, book_id: &str) -> AppResult<BookDetailView> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    let _ = sync_and_build_player_book_recommendations(&conn)?;

    let summary = load_book_summary(&conn, book_id)?;
    let read_set: std::collections::HashSet<String> =
        summary.progress.read_units.iter().cloned().collect();
    let comp_set: std::collections::HashSet<String> = summary
        .progress
        .completed_unit_ids
        .iter()
        .cloned()
        .collect();

    let mut editions = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT id, book_id, edition_label, publication_year, publisher_or_repo,
                        translator_or_editor, notation_system, total_printed_pages,
                        is_primary_edition, edition_notes
                 FROM book_editions WHERE book_id = ?1 ORDER BY is_primary_edition DESC",
            )
            .map_err(db_error)?;
        for r in st
            .query_map(params![book_id], |r| {
                Ok(BookEditionView {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    edition_label: r.get(2)?,
                    publication_year: r.get(3)?,
                    publisher_or_repo: r.get(4)?,
                    translator_or_editor: r.get(5)?,
                    notation_system: r.get(6)?,
                    total_printed_pages: r.get(7)?,
                    is_primary_edition: r.get::<_, i64>(8)? != 0,
                    edition_notes: r.get(9)?,
                })
            })
            .map_err(db_error)?
        {
            editions.push(r.map_err(db_error)?);
        }
    }

    let mut sources = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT id, book_id, source_kind, origin_label, source_url_or_ref,
                        private_pdf_id, imported_at_ms, jurisdiction_note
                 FROM book_sources WHERE book_id = ?1",
            )
            .map_err(db_error)?;
        for r in st
            .query_map(params![book_id], |r| {
                Ok(BookSourceView {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    source_kind: r.get(2)?,
                    origin_label: r.get(3)?,
                    source_url_or_ref: r.get(4)?,
                    private_pdf_id: r.get(5)?,
                    imported_at_ms: r.get(6)?,
                    jurisdiction_note: r.get(7)?,
                })
            })
            .map_err(db_error)?
        {
            sources.push(r.map_err(db_error)?);
        }
    }

    let mut sections = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT id, book_id, parent_section_id, section_number, title, summary,
                        printed_page_start, printed_page_end, sort_order
                 FROM book_sections WHERE book_id = ?1 ORDER BY sort_order ASC",
            )
            .map_err(db_error)?;
        for r in st
            .query_map(params![book_id], |r| {
                Ok(BookSectionView {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    parent_section_id: r.get(2)?,
                    section_number: r.get(3)?,
                    title: r.get(4)?,
                    summary: r.get(5)?,
                    printed_page_start: r.get(6)?,
                    printed_page_end: r.get(7)?,
                    sort_order: r.get(8)?,
                })
            })
            .map_err(db_error)?
        {
            sections.push(r.map_err(db_error)?);
        }
    }

    let unit_rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        i64,
        i64,
    )> = {
        let mut st = conn
            .prepare(
                "SELECT id, section_id, unit_code, title, unit_type,
                        conceptual_explanation_original, author_commentary_authorized,
                        author_quote_source_page, engine_analysis_summary,
                        concepts_json, cross_links_json, sort_order, estimated_minutes
                 FROM book_study_units WHERE book_id = ?1 ORDER BY sort_order ASC",
            )
            .map_err(db_error)?;
        let rows = st
            .query_map(params![book_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                ))
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let mut units = Vec::with_capacity(unit_rows.len());
    for (
        uid,
        sec_id,
        ucode,
        utitle,
        utype,
        expl,
        quote,
        qpage,
        eng_sum,
        concepts_j,
        links_j,
        sorder,
        est_min,
    ) in unit_rows
    {
        let pos_ids: Vec<String> = {
            let mut st = conn
                .prepare("SELECT id FROM book_positions WHERE unit_id = ?1 ORDER BY rowid ASC")
                .map_err(db_error)?;
            let rows = st
                .query_map(params![uid], |r| r.get::<_, String>(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        };
        let mut positions = Vec::with_capacity(pos_ids.len());
        for pid in pos_ids {
            positions.push(load_position_by_id(&conn, &pid)?);
        }

        let ex_ids: Vec<String> = {
            let mut st = conn
                .prepare("SELECT id FROM book_exercises WHERE unit_id = ?1 ORDER BY sort_order ASC")
                .map_err(db_error)?;
            let rows = st
                .query_map(params![uid], |r| r.get::<_, String>(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        };
        let mut exercises = Vec::with_capacity(ex_ids.len());
        for eid in ex_ids {
            exercises.push(load_exercise_by_id(&conn, &eid)?);
        }

        let mut game_references = Vec::new();
        {
            let mut st = conn
                .prepare(
                    "SELECT gr.id, gr.book_id, gr.unit_id, gr.library_game_id, gr.catalog_game_id,
                            gr.reference_role, gr.critical_ply, gr.note_original,
                            COALESCE(lg.title, 'Partida referenciada')
                     FROM book_game_references gr
                     LEFT JOIN library_games lg ON lg.id = gr.library_game_id
                     WHERE gr.unit_id = ?1",
                )
                .map_err(db_error)?;
            for r in st
                .query_map(params![uid], |r| {
                    Ok(BookGameReferenceView {
                        id: r.get(0)?,
                        book_id: r.get(1)?,
                        unit_id: r.get(2)?,
                        library_game_id: r.get(3)?,
                        catalog_game_id: r.get(4)?,
                        reference_role: r.get(5)?,
                        critical_ply: r.get(6)?,
                        note_original: r.get(7)?,
                        resolved_title: r.get(8)?,
                    })
                })
                .map_err(db_error)?
            {
                game_references.push(r.map_err(db_error)?);
            }
        }

        units.push(BookStudyUnitView {
            is_read: read_set.contains(&uid),
            is_completed: comp_set.contains(&uid),
            id: uid,
            book_id: book_id.to_owned(),
            section_id: sec_id,
            unit_code: ucode,
            title: utitle,
            unit_type: utype,
            conceptual_explanation_original: expl,
            author_commentary_authorized: quote,
            author_quote_source_page: qpage,
            engine_analysis_summary: eng_sum,
            concepts: serde_json::from_str(&concepts_j).unwrap_or_default(),
            cross_links: serde_json::from_str(&links_j).unwrap_or_default(),
            sort_order: sorder,
            estimated_minutes: est_min,
            positions,
            exercises,
            game_references,
        });
    }

    let mut page_references = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT id, book_id, edition_id, private_pdf_id, physical_pdf_page,
                        printed_page_label, section_id, diagram_identifier,
                        excerpt_reference_note, linked_position_id, created_at_ms
                 FROM book_page_references WHERE book_id = ?1
                 ORDER BY COALESCE(physical_pdf_page, 999999) ASC, id ASC",
            )
            .map_err(db_error)?;
        for r in st
            .query_map(params![book_id], |r| {
                Ok(BookPageReferenceView {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    edition_id: r.get(2)?,
                    private_pdf_id: r.get(3)?,
                    physical_pdf_page: r.get(4)?,
                    printed_page_label: r.get(5)?,
                    section_id: r.get(6)?,
                    diagram_identifier: r.get(7)?,
                    excerpt_reference_note: r.get(8)?,
                    linked_position_id: r.get(9)?,
                    created_at_ms: r.get(10)?,
                })
            })
            .map_err(db_error)?
        {
            page_references.push(r.map_err(db_error)?);
        }
    }

    let mut annotations = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT id, book_id, unit_id, position_id, ply, annotation_layer,
                        author_label, body, personal_variation_uci, personal_variation_san,
                        physical_pdf_page, printed_page, created_at_ms, updated_at_ms
                 FROM book_annotations WHERE book_id = ?1 ORDER BY created_at_ms ASC",
            )
            .map_err(db_error)?;
        for r in st
            .query_map(params![book_id], |r| {
                Ok(BookAnnotationView {
                    id: r.get(0)?,
                    book_id: r.get(1)?,
                    unit_id: r.get(2)?,
                    position_id: r.get(3)?,
                    ply: r.get(4)?,
                    annotation_layer: r.get(5)?,
                    author_label: r.get(6)?,
                    body: r.get(7)?,
                    personal_variation_uci: r.get(8)?,
                    personal_variation_san: r.get(9)?,
                    physical_pdf_page: r.get(10)?,
                    printed_page: r.get(11)?,
                    created_at_ms: r.get(12)?,
                    updated_at_ms: r.get(13)?,
                })
            })
            .map_err(db_error)?
        {
            annotations.push(r.map_err(db_error)?);
        }
    }

    let review_queue = list_book_review_queue_conn(&conn, Some(book_id))?;

    Ok(BookDetailView {
        summary,
        editions,
        sources,
        sections,
        units,
        page_references,
        annotations,
        review_queue,
    })
}

pub fn toggle_book_favorite(db_path: &Path, book_id: &str) -> AppResult<bool> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    let current: i64 = conn
        .query_row(
            "SELECT is_favorite FROM books WHERE id = ?1",
            params![book_id],
            |r| r.get(0),
        )
        .map_err(|_| format!("Livro '{book_id}' não encontrado."))?;
    let next = if current == 0 { 1 } else { 0 };
    conn.execute(
        "UPDATE books SET is_favorite = ?1, updated_at_ms = ?2 WHERE id = ?3",
        params![next, now_ms(), book_id],
    )
    .map_err(db_error)?;
    Ok(next != 0)
}

/// Instala ou desinstala um livro/pacote preservando 100% do progresso, notas, tentativas e FSRS-5.
pub fn set_book_installed(
    db_path: &Path,
    book_id: &str,
    installed: bool,
) -> AppResult<BookSummaryView> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    let changed = conn
        .execute(
            "UPDATE books SET is_installed = ?1, updated_at_ms = ?2 WHERE id = ?3",
            params![i64::from(installed), now_ms(), book_id],
        )
        .map_err(db_error)?;
    if changed == 0 {
        return Err(format!("Livro '{book_id}' não encontrado."));
    }
    load_book_summary(&conn, book_id)
}

/// Exporta o pacote demonstrativo original `cf-book-pack-v1` (ou pacote embutido indicado) em JSON.
pub fn export_demo_book_pack_json(book_id: Option<&str>) -> AppResult<String> {
    let target = book_id.unwrap_or("book-preparacao-competitiva-pack");
    let pack = builtin_book_packs()
        .into_iter()
        .find(|(p, _, _)| p.book_id == target)
        .map(|(p, _, _)| p)
        .unwrap_or_else(build_demo_competitive_book_pack);
    serde_json::to_string_pretty(&pack)
        .map_err(|e| format!("Falha ao serializar pacote cf-book-pack-v1: {e}"))
}

/// Importa, audita e instala um pacote `cf-book-pack-v1` em JSON (suportado offline no Windows e Android
/// sem exigir reprocessamento pesado de PDF no dispositivo móvel).
pub fn import_book_pack_json(db_path: &Path, raw_json: &str) -> AppResult<BookImportJobView> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    let now = now_ms();
    let job_id = format!("bjob-{now}");
    let job_code = format!("IMPORT-{now}");

    let mut pack: PortableBookPack = serde_json::from_str(raw_json)
        .map_err(|e| format!("JSON do pacote de livro inválido: {e}"))?;

    let computed_sha = compute_book_pack_sha256(&pack);
    if !pack.content_sha256.trim().is_empty() && pack.content_sha256.trim() != computed_sha {
        let blocker = "Checksum SHA-256 do pacote cf-book-pack-v1 divergente (arquivo adulterado ou corrompido).";
        conn.execute(
            "INSERT INTO book_import_jobs (
                id, job_code, source_kind, source_label, target_book_id, status,
                items_processed, items_validated, items_rejected, warnings_json,
                blocker_reason, manifest_sha256, created_at_ms, finished_at_ms
             ) VALUES (?1, ?2, 'cf_book_pack_json', ?3, ?4, 'blocked', 0, 0, 1, '[]', ?5, ?6, ?7, ?7)",
            params![job_id, job_code, pack.title, pack.book_id, blocker, computed_sha, now],
        )
        .map_err(db_error)?;
        return Err(blocker.into());
    }
    pack.content_sha256 = computed_sha.clone();

    if let Err(blocker) = audit_and_validate_book_pack(&pack) {
        conn.execute(
            "INSERT INTO book_import_jobs (
                id, job_code, source_kind, source_label, target_book_id, status,
                items_processed, items_validated, items_rejected, warnings_json,
                blocker_reason, manifest_sha256, created_at_ms, finished_at_ms
             ) VALUES (?1, ?2, 'cf_book_pack_json', ?3, ?4, 'blocked', ?5, 0, ?5, '[]', ?6, ?7, ?8, ?8)",
            params![
                job_id,
                job_code,
                pack.title,
                pack.book_id,
                pack.units.len() as i64,
                blocker,
                computed_sha,
                now
            ],
        )
        .map_err(db_error)?;
        return Err(blocker);
    }

    upsert_book_pack_in_db(&conn, &pack, false, true, 50)?;
    let count_units = pack.units.len() as i64;
    let finished = now_ms();

    conn.execute(
        "INSERT INTO book_import_jobs (
            id, job_code, source_kind, source_label, target_book_id, status,
            items_processed, items_validated, items_rejected, warnings_json,
            blocker_reason, manifest_sha256, created_at_ms, finished_at_ms
         ) VALUES (?1, ?2, 'cf_book_pack_json', ?3, ?4, 'completed', ?5, ?5, 0, '[]', '', ?6, ?7, ?8)",
        params![
            job_id,
            job_code,
            pack.title,
            pack.book_id,
            count_units,
            computed_sha,
            now,
            finished
        ],
    )
    .map_err(db_error)?;

    Ok(BookImportJobView {
        id: job_id,
        job_code,
        source_kind: "cf_book_pack_json".into(),
        source_label: pack.title,
        target_book_id: pack.book_id,
        status: "completed".into(),
        items_processed: count_units,
        items_validated: count_units,
        items_rejected: 0,
        warnings: vec![],
        blocker_reason: String::new(),
        manifest_sha256: computed_sha,
        created_at_ms: now,
        finished_at_ms: finished,
    })
}

/// Registra o ponto exato de estudo (modo, unidade, posição, meio-lance, página PDF/impressa e tempo)
/// permitindo retomar exatamente de onde o usuário parou e mantendo o teto de leitura sem domínio.
pub fn save_book_checkpoint(
    db_path: &Path,
    req: SaveBookCheckpointRequest,
) -> AppResult<BookProgressView> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    let now = now_ms();

    let existing: Option<(String, i64)> = conn
        .query_row(
            "SELECT read_units_json, total_study_time_sec FROM book_progress WHERE book_id = ?1",
            params![req.book_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_error)?;

    let (mut read_units, prev_sec) = match existing {
        Some((rj, sec)) => (
            serde_json::from_str::<Vec<String>>(&rj).unwrap_or_default(),
            sec,
        ),
        None => (Vec::new(), 0),
    };

    if req.mark_unit_read && !req.unit_id.trim().is_empty() && !read_units.contains(&req.unit_id) {
        read_units.push(req.unit_id.clone());
    }
    let next_sec = prev_sec + req.added_study_seconds.clamp(0, 14_400);
    let safe_mode = match req.study_mode.as_str() {
        "companion_reading" | "interactive_course" | "training" | "review" => {
            req.study_mode.as_str()
        }
        _ => "interactive_course",
    };

    conn.execute(
        "INSERT INTO book_progress (
            book_id, read_units_json, total_study_time_sec, last_mode, last_unit_id,
            last_position_id, last_ply, last_physical_pdf_page, last_printed_page, last_activity_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(book_id) DO UPDATE SET
            read_units_json = excluded.read_units_json,
            total_study_time_sec = excluded.total_study_time_sec,
            last_mode = excluded.last_mode,
            last_unit_id = CASE WHEN excluded.last_unit_id != '' THEN excluded.last_unit_id ELSE book_progress.last_unit_id END,
            last_position_id = CASE WHEN excluded.last_position_id != '' THEN excluded.last_position_id ELSE book_progress.last_position_id END,
            last_ply = excluded.last_ply,
            last_physical_pdf_page = excluded.last_physical_pdf_page,
            last_printed_page = CASE WHEN excluded.last_printed_page != '' THEN excluded.last_printed_page ELSE book_progress.last_printed_page END,
            last_activity_at_ms = excluded.last_activity_at_ms",
        params![
            req.book_id,
            serde_json::to_string(&read_units).unwrap_or_else(|_| "[]".into()),
            next_sec,
            safe_mode,
            req.unit_id,
            req.position_id,
            req.ply.max(0),
            req.physical_pdf_page.max(1),
            req.printed_page,
            now
        ],
    )
    .map_err(db_error)?;

    recompute_and_persist_book_progress(&conn, &req.book_id)
}

/// Adiciona anotação pessoal, referência de página ou variante pessoal separada (validada via `cozy-chess`),
/// sem jamais modificar destrutivamente a linha principal ou atribuir texto gerado ao autor original.
pub fn add_book_annotation(
    db_path: &Path,
    req: AddBookAnnotationRequest,
) -> AppResult<BookAnnotationView> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;

    let layer = match req.annotation_layer.as_str() {
        "personal_note" | "personal_variation" | "page_reference" => req.annotation_layer.as_str(),
        _ => {
            return Err(
                "Camada de anotação de usuário inválida: use 'personal_note', 'personal_variation' ou 'page_reference'."
                    .into(),
            )
        }
    };

    if req.body.trim().is_empty() && req.personal_variation_input.trim().is_empty() {
        return Err("Escreva uma nota ou informe uma variante pessoal.".into());
    }

    let (var_uci, var_san) = if !req.personal_variation_input.trim().is_empty() {
        let base_fen = if !req.base_fen.trim().is_empty() {
            req.base_fen.clone()
        } else if !req.position_id.trim().is_empty() {
            load_position_by_id(&conn, &req.position_id)?.original_fen
        } else {
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_owned()
        };
        let (u, s) = parse_free_variation_line(&base_fen, &req.personal_variation_input)?;
        (u.join(" "), s.join(" "))
    } else {
        (String::new(), String::new())
    };

    let now = now_ms();
    let ann_id = format!("bann-{now}-{}", req.ply.max(0));
    let author_label = "Anotação Pessoal do Usuário".to_owned();
    let body = if req.body.trim().is_empty() {
        format!("Variante pessoal explorada: {var_san}")
    } else {
        req.body.trim().to_owned()
    };

    conn.execute(
        "INSERT INTO book_annotations (
            id, book_id, unit_id, position_id, ply, annotation_layer,
            author_label, body, personal_variation_uci, personal_variation_san,
            physical_pdf_page, printed_page, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
        params![
            ann_id,
            req.book_id,
            req.unit_id,
            req.position_id,
            req.ply.max(0),
            layer,
            author_label,
            body,
            var_uci,
            var_san,
            req.physical_pdf_page,
            req.printed_page,
            now
        ],
    )
    .map_err(db_error)?;

    Ok(BookAnnotationView {
        id: ann_id,
        book_id: req.book_id,
        unit_id: req.unit_id,
        position_id: req.position_id,
        ply: req.ply.max(0),
        annotation_layer: layer.to_owned(),
        author_label,
        body,
        personal_variation_uci: var_uci,
        personal_variation_san: var_san,
        physical_pdf_page: req.physical_pdf_page,
        printed_page: req.printed_page,
        created_at_ms: now,
        updated_at_ms: now,
    })
}

/// Modo 1 — Leitura acompanhada: vincula um PDF pessoal legítimo a um livro e registra referência de
/// página física/impressa + diagrama opcional no tabuleiro (sem inventar roque, en passant, contadores ou histórico!).
pub fn link_book_pdf_and_page(
    db_path: &Path,
    req: LinkBookPdfAndPageRequest,
) -> AppResult<BookPageReferenceView> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    let now = now_ms();

    if let Some(pdf_id) = req
        .private_pdf_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        // Confirma existência na tabela privada sem duplicar o arquivo binário
        let exists: Option<String> = conn
            .query_row(
                "SELECT title FROM library_private_pdfs WHERE id = ?1 AND is_private = 1",
                params![pdf_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        let Some(pdf_title) = exists else {
            return Err(format!("PDF privado '{pdf_id}' não encontrado."));
        };

        let src_id = format!("src-pdf-{}-{}", req.book_id, pdf_id);
        conn.execute(
            "INSERT INTO book_sources (
                id, book_id, source_kind, origin_label, source_url_or_ref,
                private_pdf_id, imported_at_ms, jurisdiction_note
             ) VALUES (?1, ?2, 'private_user_pdf', ?3, 'private_local_only', ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET private_pdf_id = excluded.private_pdf_id",
            params![
                src_id,
                req.book_id,
                format!("PDF Pessoal Local: {pdf_title}"),
                pdf_id,
                now,
                "Exemplar privado do usuário (100% local, bloqueado para exportação pública)."
            ],
        )
        .map_err(db_error)?;
    }

    let mut linked_pos_id: Option<String> = None;
    if !req.diagram_fen.trim().is_empty() {
        let target_unit_id = if !req.diagram_unit_id.trim().is_empty() {
            req.diagram_unit_id.clone()
        } else {
            conn.query_row(
                "SELECT id FROM book_study_units WHERE book_id = ?1 ORDER BY sort_order ASC LIMIT 1",
                params![req.book_id],
                |r| r.get::<_, String>(0),
            )
            .map_err(|_| "Nenhuma unidade encontrada no livro para associar o diagrama.")?
        };

        let pos_id = format!("pos-companion-{now}");
        let pos_input = PackPositionInput {
            id: pos_id.clone(),
            position_code: if req.diagram_identifier.trim().is_empty() {
                format!("PDF-P{}", req.physical_pdf_page.unwrap_or(1))
            } else {
                req.diagram_identifier.clone()
            },
            title: if req.diagram_title.trim().is_empty() {
                format!("Diagrama da página {}", req.printed_page_label)
            } else {
                req.diagram_title.clone()
            },
            original_fen: req.diagram_fen.trim().to_owned(),
            fen_has_explicit_castling: req.castling_explicit_in_source,
            fen_has_explicit_ep: req.en_passant_explicit_in_source,
            fen_has_explicit_clocks: req.move_counters_explicit_in_source,
            known_move_history_uci: req.known_move_history_uci.trim().to_owned(),
            board_orientation: "white".into(),
            mainline_san: vec![],
            variations: vec![],
            arrows: vec![],
            highlights: vec![],
            piece_callouts: vec![],
            move_comments: vec![],
            printed_page: req.printed_page_label.clone(),
            diagram_identifier: req.diagram_identifier.clone(),
            solution_uci: vec![],
            alternatives_uci: vec![],
            reuse_library_game_id: None,
        };

        let (_b, side_str, _ml, missing, val_status, conf_level) =
            validate_book_position_input(&pos_input)?;

        conn.execute(
            "INSERT INTO book_positions (
                id, book_id, unit_id, position_code, title, original_fen,
                fen_has_explicit_castling, fen_has_explicit_ep, fen_has_explicit_clocks,
                known_move_history_uci, side_to_move, board_orientation,
                origin_label, physical_pdf_page, printed_page, diagram_identifier,
                confidence_level, validation_status, permission_level
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'white',
                       'Leitura Acompanhada (PDF Pessoal)', ?12, ?13, ?14, ?15, ?16, 'private_local_only')",
            params![
                pos_id,
                req.book_id,
                target_unit_id,
                pos_input.position_code,
                pos_input.title,
                pos_input.original_fen,
                i64::from(pos_input.fen_has_explicit_castling),
                i64::from(pos_input.fen_has_explicit_ep),
                i64::from(pos_input.fen_has_explicit_clocks),
                pos_input.known_move_history_uci,
                side_str,
                req.physical_pdf_page,
                req.printed_page_label,
                req.diagram_identifier,
                conf_level,
                val_status
            ],
        )
        .map_err(db_error)?;

        conn.execute(
            "INSERT INTO content_validation (
                id, target_kind, target_id, validator_layer, validation_status,
                confidence_level, missing_fen_fields_json, checksum_sha256, validation_notes, validated_at_ms
             ) VALUES (?1, 'position', ?2, 'cozy_chess', ?3, ?4, ?5, '', ?6, ?7)",
            params![
                format!("val-pos-{pos_id}"),
                pos_id,
                val_status,
                conf_level,
                serde_json::to_string(&missing).unwrap_or_else(|_| "[]".into()),
                "Posição vinculada na Leitura Acompanhada sem invenção de metadados ausentes.",
                now
            ],
        )
        .map_err(db_error)?;

        conn.execute(
            "INSERT INTO content_permissions (
                id, scope_kind, scope_id, permission_level, license_label,
                allow_public_export, allow_author_quote, copyright_holder, verification_note, updated_at_ms
             ) VALUES (?1, 'position', ?2, 'private_local_only', 'Uso Privado Local', 0, 0, 'Usuário Local', 'Vinculado a PDF pessoal.', ?3)",
            params![format!("perm-pos-{pos_id}"), pos_id, now],
        )
        .map_err(db_error)?;

        linked_pos_id = Some(pos_id);
    }

    let pref_id = format!("pref-custom-{now}");
    conn.execute(
        "INSERT INTO book_page_references (
            id, book_id, edition_id, private_pdf_id, physical_pdf_page,
            printed_page_label, section_id, diagram_identifier,
            excerpt_reference_note, linked_position_id, created_at_ms
         ) VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            pref_id,
            req.book_id,
            req.private_pdf_id,
            req.physical_pdf_page,
            req.printed_page_label,
            req.section_id,
            req.diagram_identifier,
            req.excerpt_reference_note,
            linked_pos_id,
            now
        ],
    )
    .map_err(db_error)?;

    Ok(BookPageReferenceView {
        id: pref_id,
        book_id: req.book_id,
        edition_id: None,
        private_pdf_id: req.private_pdf_id,
        physical_pdf_page: req.physical_pdf_page,
        printed_page_label: req.printed_page_label,
        section_id: req.section_id,
        diagram_identifier: req.diagram_identifier,
        excerpt_reference_note: req.excerpt_reference_note,
        linked_position_id: linked_pos_id,
        created_at_ms: now,
    })
}

pub fn submit_book_attempt(
    db_path: &Path,
    req: SubmitBookAttemptRequest,
) -> AppResult<SubmitBookAttemptResult> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    evaluate_and_record_book_attempt(&conn, req)
}

#[allow(clippy::type_complexity)]
fn list_book_review_queue_conn(
    conn: &Connection,
    book_id: Option<&str>,
) -> AppResult<Vec<BookReviewItemView>> {
    let now = now_ms();
    let sql = if book_id.is_some() {
        "SELECT rs.id, rs.book_id, b.title, rs.unit_id, u.title, rs.exercise_id,
                rs.concept_tag, rs.source_reason, rs.srs_state, rs.srs_stability,
                rs.srs_difficulty, rs.srs_reps, rs.srs_lapses, rs.srs_due_at_ms
         FROM book_review_schedule rs
         JOIN books b ON b.id = rs.book_id
         JOIN book_study_units u ON u.id = rs.unit_id
         WHERE rs.book_id = ?1 AND b.is_installed = 1
         ORDER BY CASE WHEN rs.srs_due_at_ms <= ?2 THEN 0 ELSE 1 END ASC, rs.srs_due_at_ms ASC"
    } else {
        "SELECT rs.id, rs.book_id, b.title, rs.unit_id, u.title, rs.exercise_id,
                rs.concept_tag, rs.source_reason, rs.srs_state, rs.srs_stability,
                rs.srs_difficulty, rs.srs_reps, rs.srs_lapses, rs.srs_due_at_ms
         FROM book_review_schedule rs
         JOIN books b ON b.id = rs.book_id
         JOIN book_study_units u ON u.id = rs.unit_id
         WHERE b.is_installed = 1
         ORDER BY CASE WHEN rs.srs_due_at_ms <= ?1 THEN 0 ELSE 1 END ASC, rs.srs_due_at_ms ASC"
    };

    let rows_raw: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        f64,
        f64,
        i64,
        i64,
        i64,
    )> = if let Some(bid) = book_id {
        let mut st = conn.prepare(sql).map_err(db_error)?;
        let iter = st
            .query_map(params![bid, now], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                    r.get(13)?,
                ))
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    } else {
        let mut st = conn.prepare(sql).map_err(db_error)?;
        let iter = st
            .query_map(params![now], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                    r.get(13)?,
                ))
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let mut out = Vec::with_capacity(rows_raw.len());
    for (
        sched_id,
        bid,
        btitle,
        uid,
        utitle,
        ex_id,
        ctag,
        reason,
        state,
        stab,
        diff,
        reps,
        lapses,
        due_ms,
    ) in rows_raw
    {
        let exercise = load_exercise_by_id(conn, &ex_id)?;
        let position = load_position_by_id(conn, &exercise.position_id)?;
        out.push(BookReviewItemView {
            schedule_id: sched_id,
            book_id: bid,
            book_title: btitle,
            unit_id: uid,
            unit_title: utitle,
            exercise,
            position,
            concept_tag: ctag,
            source_reason: reason,
            srs_state: state,
            srs_stability: stab,
            srs_difficulty: diff,
            srs_reps: reps,
            srs_lapses: lapses,
            srs_due_at_ms: due_ms,
            is_due_now: due_ms <= now,
        });
    }
    Ok(out)
}

pub fn list_book_review_queue(
    db_path: &Path,
    book_id: Option<&str>,
) -> AppResult<Vec<BookReviewItemView>> {
    let conn = connect(db_path)?;
    ensure_books_seeded(&conn)?;
    let _ = sync_and_build_player_book_recommendations(&conn)?;
    list_book_review_queue_conn(&conn, book_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_11_categories_and_all_20_unit_types_are_legally_valid_via_cozy_chess() {
        let packs = builtin_book_packs();
        assert_eq!(
            packs.len(),
            13,
            "Deve haver 13 livros embutidos (11 base + 2 cadernos táticos pré-instalados) cobrindo as 11 categorias"
        );

        let mut seen_cats = HashSet::new();
        let mut seen_unit_types = HashSet::new();

        for (pack, _, _) in &packs {
            audit_and_validate_book_pack(pack)
                .unwrap_or_else(|e| panic!("Falha na validação do livro '{}': {e}", pack.title));
            seen_cats.insert(pack.category.as_str());
            for u in &pack.units {
                seen_unit_types.insert(u.unit_type.as_str());
            }
        }

        for expected_cat in ALL_BOOK_CATEGORIES {
            assert!(
                seen_cats.contains(expected_cat),
                "Categoria obrigatória ausente: {expected_cat}"
            );
        }
        for expected_ut in schema::ALL_BOOK_UNIT_TYPES {
            assert!(
                seen_unit_types.contains(expected_ut),
                "Tipo de unidade pedagógica obrigatório ausente: {expected_ut}"
            );
        }
    }

    #[test]
    fn blocks_unquoted_author_attribution_private_pdfs_and_records_missing_fen_fields() {
        let mut bad_pack = build_demo_competitive_book_pack();
        bad_pack.contains_private_pdf = true;
        assert!(audit_and_validate_book_pack(&bad_pack).is_err());

        let mut unauthorized_quote = build_demo_competitive_book_pack();
        unauthorized_quote.allow_author_quote = false;
        assert!(
            audit_and_validate_book_pack(&unauthorized_quote).is_err(),
            "Deve bloquear citação na camada do autor quando allow_author_quote = false"
        );

        let diagram_pos = PackPositionInput {
            id: "pos-test-partial".into(),
            position_code: "D-PARTIAL".into(),
            title: "Diagrama sem metadados de histórico".into(),
            original_fen: "4k3/8/4K3/4P3/8/8/8/8 b - - 0 1".into(),
            fen_has_explicit_castling: false,
            fen_has_explicit_ep: false,
            fen_has_explicit_clocks: false,
            known_move_history_uci: String::new(),
            board_orientation: "white".into(),
            mainline_san: vec!["Kf8".into()],
            variations: vec![],
            arrows: vec![],
            highlights: vec![],
            piece_callouts: vec![],
            move_comments: vec![],
            printed_page: "12".into(),
            diagram_identifier: "Diag. 2".into(),
            solution_uci: vec!["e8f8".into()],
            alternatives_uci: vec![],
            reuse_library_game_id: None,
        };
        let (_b, _s, _ml, missing, status, conf) =
            validate_book_position_input(&diagram_pos).unwrap();
        assert_eq!(status, "partial_metadata");
        assert_eq!(conf, "inferred_partial");
        assert!(missing.iter().any(|m| m.contains("castling")));
        assert!(missing.iter().any(|m| m.contains("en_passant")));
        assert!(missing
            .iter()
            .any(|m| m.contains("repetition_history_unknown")));
    }
}
