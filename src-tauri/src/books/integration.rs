use rusqlite::{params, Connection, OptionalExtension};

use crate::{
    analysis::cache::now_ms, openings::fsrs::FSRS_ALGO_VERSION, persistence::db_error, AppResult,
};

use super::schema::PlayerBookRecommendationView;

/// Analisa o histórico real do jogador (`games.ownership != 'opponent'`, diagnósticos de meio-jogo,
/// finais desperdiçados, erros táticos, desvios de abertura e torneios) e:
/// 1. Enfileira exercícios relevantes nos livros instalados em `book_review_schedule` (`player_game_weakness`);
/// 2. Retorna recomendações explicáveis conectando unidades de livros às 8 áreas do ChessForge.
pub fn sync_and_build_player_book_recommendations(
    conn: &Connection,
) -> AppResult<Vec<PlayerBookRecommendationView>> {
    let mut recs = Vec::new();
    let now = now_ms();

    // 1) Erros em finais (especialmente finais de torre) — isolando estritamente adversários!
    let rook_endgame_errors: i64 = conn
        .query_row(
            "SELECT COUNT(*)
             FROM endgame_personal_exercises e
             JOIN games g ON g.id = e.game_id
             WHERE g.ownership != 'opponent'
               AND (LOWER(e.endgame_class) LIKE '%rook%' OR LOWER(e.endgame_class) LIKE '%torre%' OR LOWER(e.recommended_module_slug) LIKE '%lucena%' OR LOWER(e.recommended_module_slug) LIKE '%philidor%')",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or(0);

    let general_endgame_errors: i64 = conn
        .query_row(
            "SELECT COUNT(*)
             FROM move_diagnostic_tags t
             JOIN game_analyses ga ON ga.id = t.analysis_id
             JOIN games g ON g.id = ga.game_id
             WHERE g.ownership != 'opponent' AND t.phase = 'endgame'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or(0);

    if rook_endgame_errors > 0 || general_endgame_errors > 0 {
        enqueue_weakness_review_if_installed(
            conn,
            "book-finais-torre-essenciais",
            "unit-finais-torre-essenciais-1",
            "ex-finais-torre-essenciais-1",
            "finais_torre",
            now,
        )?;
        enqueue_weakness_review_if_installed(
            conn,
            "book-fundamentos-vivos",
            "unit-fund-04",
            "ex-fund-04",
            "finais_torre_lucena",
            now,
        )?;

        recs.push(PlayerBookRecommendationView {
            book_id: "book-finais-torre-essenciais".into(),
            book_title: "Técnica Prática de Finais de Torre e Peões".into(),
            category: "Finais".into(),
            unit_id: "unit-finais-torre-essenciais-1".into(),
            unit_title: "Estudo Essencial: Técnica Prática de Finais de Torre e Peões (Philidor & Lucena)".into(),
            trigger_source: "endgame_rook_errors".into(),
            diagnostic_summary: format!(
                "Detectados {} erro(s) em finais de torre e {} imprecisão(ões) em finais nas suas próprias partidas: estude a barreira de Philidor e a Ponte de Lucena.",
                rook_endgame_errors, general_endgame_errors
            ),
            target_academy: "endgames".into(),
            priority_score: 95,
        });
    }

    // 2) Derrotas e erros em estruturas de peões / meio-jogo (Carlsbad / IQP / estruturas d4-c4 / e4)
    let structure_losses: i64 = conn
        .query_row(
            "SELECT COUNT(*)
             FROM games g
             WHERE g.ownership != 'opponent'
               AND (
                   (g.player_color = 'white' AND g.result = '0-1')
                   OR (g.player_color = 'black' AND g.result = '1-0')
               )
               AND (g.eco LIKE 'D%' OR g.eco LIKE 'C%' OR g.eco LIKE 'B%' OR g.eco LIKE 'E%' OR g.ply_count >= 24)",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or(0);

    let middlegame_tags: i64 = conn
        .query_row(
            "SELECT COUNT(*)
             FROM move_diagnostic_tags t
             JOIN game_analyses ga ON ga.id = t.analysis_id
             JOIN games g ON g.id = ga.game_id
             WHERE g.ownership != 'opponent' AND t.phase = 'middlegame'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or(0);

    if structure_losses > 0 || middlegame_tags > 0 {
        enqueue_weakness_review_if_installed(
            conn,
            "book-estrategia-estruturas",
            "unit-estrategia-estruturas-peoes-1",
            "ex-estrategia-estruturas-peoes-1",
            "estruturas_peoes",
            now,
        )?;
        recs.push(PlayerBookRecommendationView {
            book_id: "book-estrategia-estruturas".into(),
            book_title: "Estruturas de Peões e Decisões Estratégicas".into(),
            category: "Estratégia".into(),
            unit_id: "unit-estrategia-estruturas-peoes-1".into(),
            unit_title: "Planos Estruturais: Carlsbad, Postos Avançados e Maiorias".into(),
            trigger_source: "pawn_structure_losses".into(),
            diagnostic_summary: format!(
                "Observadas {} derrota(s) estruturais e {} falha(s) estratégicas de meio-jogo no seu histórico pessoal.",
                structure_losses, middlegame_tags
            ),
            target_academy: "middlegame".into(),
            priority_score: 90,
        });
    }

    // 3) Erros táticos / ameaças não respondidas
    let tactical_tags: i64 = conn
        .query_row(
            "SELECT COUNT(*)
             FROM move_diagnostic_tags t
             JOIN game_analyses ga ON ga.id = t.analysis_id
             JOIN games g ON g.id = ga.game_id
             WHERE g.ownership != 'opponent'
               AND (LOWER(t.pattern) LIKE '%tactic%' OR LOWER(t.pattern) LIKE '%hanging%' OR LOWER(t.pattern) LIKE '%threat%' OR LOWER(t.pattern) LIKE '%fork%')",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or(0);

    if tactical_tags > 0 {
        enqueue_weakness_review_if_installed(
            conn,
            "book-taticas-padroes",
            "unit-visao-tatica-padroes-1",
            "ex-visao-tatica-padroes-1",
            "garfo",
            now,
        )?;
        recs.push(PlayerBookRecommendationView {
            book_id: "book-taticas-padroes".into(),
            book_title: "Visão Tática e Reconhecimento de Padrões".into(),
            category: "Táticas".into(),
            unit_id: "unit-visao-tatica-padroes-1".into(),
            unit_title: "Padrões Táticos e Verificação de Ameaças".into(),
            trigger_source: "tactical_blunders".into(),
            diagnostic_summary: format!(
                "{} ocorrência(s) de peças penduradas, ameaças ignoradas ou golpes táticos nas suas partidas analisadas.",
                tactical_tags
            ),
            target_academy: "tactics".into(),
            priority_score: 88,
        });
    }

    // 4) Sempre garante ao menos recomendações integradas ao currículo caso o banco pessoal esteja vazio
    if recs.is_empty() {
        recs.push(PlayerBookRecommendationView {
            book_id: "book-fundamentos-vivos".into(),
            book_title: "Fundamentos Vivos do Xadrez Clássico".into(),
            category: "Fundamentos".into(),
            unit_id: "unit-fund-04".into(),
            unit_title: "4. Demonstração Lance a Lance: A Construção da Ponte de Lucena".into(),
            trigger_source: "curriculum_synergy".into(),
            diagnostic_summary: "Unidade base conectada à Academia de Finais, Treinador Pessoal e Biblioteca de Partidas.".into(),
            target_academy: "endgames".into(),
            priority_score: 75,
        });
    }

    recs.sort_by_key(|a| std::cmp::Reverse(a.priority_score));
    Ok(recs)
}

fn enqueue_weakness_review_if_installed(
    conn: &Connection,
    book_id: &str,
    unit_id: &str,
    exercise_id: &str,
    concept_tag: &str,
    now: i64,
) -> AppResult<()> {
    let installed: Option<i64> = conn
        .query_row(
            "SELECT is_installed FROM books WHERE id = ?1",
            params![book_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    if installed != Some(1) {
        return Ok(());
    }
    let ex_exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM book_exercises WHERE id = ?1 AND book_id = ?2",
            params![exercise_id, book_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    if ex_exists.is_none() {
        return Ok(());
    }

    conn.execute(
        "INSERT INTO book_review_schedule (
            id, book_id, unit_id, exercise_id, concept_tag, source_reason,
            srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
            srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, srs_algo_version, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, 'player_game_weakness', 'new', 0.0, 5.5, 0, 0, ?6, NULL, 0.0, ?7, ?6)
         ON CONFLICT(book_id, exercise_id) DO NOTHING",
        params![
            format!("brs-{book_id}-{exercise_id}"),
            book_id,
            unit_id,
            exercise_id,
            concept_tag,
            now,
            FSRS_ALGO_VERSION
        ],
    )
    .map_err(db_error)?;
    Ok(())
}
