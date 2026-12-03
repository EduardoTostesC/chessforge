use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use crate::{
    openings::catalog_37::find_opening_family,
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    catalog_28::{all_strategy_concepts, find_strategy_concept, group_label_pt},
    schema::{
        StrategyLinkedOpening, StrategyPlayerIntegrationReport, StrategyPlayerRecommendation,
    },
};

fn map_opening_text_to_slug(opening_name: &str, eco: &str) -> Option<&'static str> {
    let low = opening_name.to_ascii_lowercase();
    if low.contains("sicilian") {
        return Some("sicilian");
    }
    if low.contains("french") {
        return Some("french");
    }
    if low.contains("caro-kann") {
        return Some("caro_kann");
    }
    if low.contains("queen's gambit declined") {
        return Some("qgd");
    }
    if low.contains("queen's gambit accepted") {
        return Some("qga");
    }
    if low.contains("slav") {
        return Some("slav");
    }
    if low.contains("catalan") {
        return Some("catalan");
    }
    if low.contains("king's indian") {
        return Some("kings_indian");
    }
    if low.contains("nimzo-indian") {
        return Some("nimzo_indian");
    }
    if low.contains("grünfeld") || low.contains("grunfeld") {
        return Some("grunfeld");
    }
    if low.contains("benoni") {
        return Some("benoni");
    }
    if low.contains("benko") {
        return Some("benko");
    }
    if low.contains("ruy lopez") || low.contains("spanish") {
        return Some("ruy_lopez");
    }
    if low.contains("italian") || low.contains("giuoco") {
        return Some("italian");
    }
    if low.contains("english") {
        return Some("english");
    }
    if low.contains("petrov") || low.contains("russian") {
        return Some("petrov");
    }
    let e = eco.trim().to_ascii_uppercase();
    if e.starts_with("B2") || e.starts_with("B3") || e.starts_with("B7") || e.starts_with("B9") {
        return Some("sicilian");
    }
    if e.starts_with("C0") || e.starts_with("C1") {
        return Some("french");
    }
    if e.starts_with("B1") {
        return Some("caro_kann");
    }
    if e.starts_with("D3") || e.starts_with("D5") || e.starts_with("D6") {
        return Some("qgd");
    }
    None
}

fn map_middlegame_pattern_to_concept(pattern: &str) -> &'static str {
    let low = pattern.to_ascii_lowercase();
    if low.contains("king") || low.contains("mate") {
        return "king_attacks";
    }
    if low.contains("defense") || low.contains("unanswered") || low.contains("threat") {
        return "prophylaxis";
    }
    if low.contains("conversion") || low.contains("advantage") {
        return "endgame_transition";
    }
    if low.contains("exchange") || low.contains("trade") {
        return "strategic_exchanges";
    }
    if low.contains("bishop") {
        return "good_bad_bishops";
    }
    if low.contains("space") || low.contains("pawn") || low.contains("structure") {
        return "pawn_structures";
    }
    if low.contains("activity") || low.contains("mobility") || low.contains("piece") {
        return "mobility";
    }
    if low.contains("counterplay") {
        return "counterplay";
    }
    "positional_evaluation"
}

/// Conta quantas partidas pessoais do usuário ocorrem em cada família de abertura
/// para conectar os conceitos de meio-jogo diretamente às aberturas jogadas pelo usuário.
pub fn user_opening_counts(path: &Path) -> AppResult<HashMap<&'static str, usize>> {
    let conn = connect(path)?;
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(NULLIF(i.eco, ''), g.eco, ''),
                    COALESCE(NULLIF(i.opening_name, ''), g.opening_name, '')
             FROM games g
             LEFT JOIN game_opening_index i ON i.game_id = g.id
             WHERE g.ownership != 'opponent'",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(db_error)?;
    for row in rows {
        let (eco, name) = row.map_err(db_error)?;
        if let Some(slug) = map_opening_text_to_slug(&name, &eco) {
            *counts.entry(slug).or_insert(0) += 1;
        }
    }
    Ok(counts)
}

/// Analisa as partidas reais do usuário (isolando estritamente `ownership != 'opponent'`),
/// cruza suas aberturas mais frequentes + erros posicionais recorrentes no meio-jogo
/// (`move_diagnostic_tags` com `phase = 'middlegame'` e `game_move_analyses`) e recomenda
/// as lições exatas da ChessForge Strategy Academy.
pub fn analyze_player_strategy_integration(
    path: &Path,
) -> AppResult<StrategyPlayerIntegrationReport> {
    let conn = connect(path)?;
    let opening_counts = user_opening_counts(path)?;

    let total_personal_games_analyzed: i64 = conn
        .query_row(
            "SELECT COUNT(*)
             FROM games g
             INNER JOIN game_analyses a ON a.game_id = g.id
             WHERE g.ownership != 'opponent'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let recent_calculation_logs_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM strategy_calculation_logs", [], |r| {
            r.get(0)
        })
        .unwrap_or(0);

    // 1. Erros posicionais recorrentes detectados em move_diagnostic_tags (phase = 'middlegame')
    let mut middlegame_errors_detected = 0usize;
    // concept_slug -> (count, pattern_name, reasons, sample_game_ids)
    #[allow(clippy::type_complexity)]
    let mut rec_map: HashMap<&'static str, (usize, String, Vec<String>, Vec<i64>)> = HashMap::new();

    let mut tag_stmt = conn
        .prepare(
            "SELECT t.game_id, t.ply, t.pattern, t.evidence
             FROM move_diagnostic_tags t
             INNER JOIN games g ON g.id = t.game_id
             WHERE t.phase = 'middlegame' AND g.ownership != 'opponent'
             ORDER BY t.win_pct_loss DESC
             LIMIT 120",
        )
        .map_err(db_error)?;
    for row in tag_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(db_error)?
    {
        let (gid, ply, pattern, evidence) = row.map_err(db_error)?;
        middlegame_errors_detected += 1;
        let slug = map_middlegame_pattern_to_concept(&pattern);
        let entry = rec_map
            .entry(slug)
            .or_insert_with(|| (0, pattern.clone(), Vec::new(), Vec::new()));
        entry.0 += 1;
        if entry.2.len() < 3 {
            entry
                .2
                .push(format!("Partida #{gid} (lance {ply}): {evidence}"));
        }
        if entry.3.len() < 5 && !entry.3.contains(&gid) {
            entry.3.push(gid);
        }
    }

    // 2. Complementa com recomendações estruturais ligadas às aberturas reais jogadas pelo usuário
    let mut top_openings: Vec<StrategyLinkedOpening> = opening_counts
        .iter()
        .map(|(&slug, &cnt)| StrategyLinkedOpening {
            opening_slug: slug.to_owned(),
            opening_name: find_opening_family(slug)
                .map(|f| f.name.to_owned())
                .unwrap_or_else(|| slug.to_owned()),
            user_games_count: cnt,
        })
        .collect();
    top_openings.sort_by_key(|o| std::cmp::Reverse(o.user_games_count));

    let played_slugs: HashSet<&str> = opening_counts.keys().copied().collect();
    for spec in all_strategy_concepts() {
        let overlap: usize = spec
            .related_openings
            .iter()
            .filter(|o| played_slugs.contains(**o))
            .map(|o| opening_counts.get(*o).copied().unwrap_or(0))
            .sum();
        if overlap > 0 && !rec_map.contains_key(spec.slug) {
            rec_map.insert(
                spec.slug,
                (
                    overlap,
                    "Estrutura ligada às suas aberturas".into(),
                    vec![format!(
                        "Conceito diretamente ligado a {overlap} partida(s) nas suas aberturas habituais."
                    )],
                    Vec::new(),
                ),
            );
        }
    }

    let mut recommendations: Vec<StrategyPlayerRecommendation> = rec_map
        .into_iter()
        .filter_map(|(slug, (cnt, pattern, reasons, gids))| {
            let spec = find_strategy_concept(slug)?;
            Some(StrategyPlayerRecommendation {
                concept_slug: slug.to_owned(),
                concept_title: spec.title.to_owned(),
                group_label: group_label_pt(spec.group).to_owned(),
                reason: reasons.join(" | "),
                recurring_pattern: pattern,
                evidence_count: cnt,
                sample_game_ids: gids,
                related_openings: spec
                    .related_openings
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
                related_endgames: spec
                    .related_endgames
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
            })
        })
        .collect();
    recommendations.sort_by_key(|r| std::cmp::Reverse(r.evidence_count));

    Ok(StrategyPlayerIntegrationReport {
        total_personal_games_analyzed: total_personal_games_analyzed.max(0) as usize,
        middlegame_errors_detected,
        top_user_openings_linked: top_openings,
        recommendations,
        recent_calculation_logs_count: recent_calculation_logs_count.max(0) as usize,
        methodology_note: "Conecta erros posicionais recorrentes do meio-jogo (move_diagnostic_tags phase='middlegame', excluindo adversários) e estruturas das aberturas reais do usuário diretamente às 28 lições de meio-jogo e aos finais resultantes na Endgame Academy.".into(),
    })
}
