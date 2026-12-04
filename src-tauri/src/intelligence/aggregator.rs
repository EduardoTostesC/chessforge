use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

use crate::{
    analysis::metrics::ANALYSIS_ALGO_VERSION,
    normalization::parse_date_filter_ms,
    persistence::{connect, db_error, fold_search_text},
    AppResult,
};

use super::{
    classifier::{ErrorPattern, INTEL_ALGO_VERSION},
    features::GamePhase,
    indexer::{ensure_all_analyzed_games_indexed, GameOpportunitiesPayload},
};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntelligenceQuery {
    pub profile_id: Option<i64>,
    /// `"personal"` (padrão recomendado para diagnóstico do jogador) ou `"all"`.
    pub ownership: Option<String>,
    pub modality: Option<String>,
    /// `"chesscom"`, `"lichess"` ou `"pgn"`.
    pub platform: Option<String>,
    /// `"white"` ou `"black"`.
    pub player_color: Option<String>,
    pub min_rating: Option<u32>,
    pub max_rating: Option<u32>,
    pub opponent: Option<String>,
    pub opening: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    /// `"opening"`, `"middlegame"` ou `"endgame"`.
    pub phase: Option<String>,
    /// `"all"`, `"with_clocks"`, `"without_clocks"`.
    pub clock_availability: Option<String>,
    /// Limita aos últimos N jogos analisados (ex.: 30, 60, 100) se informado.
    pub recent_games_limit: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataQualitySummary {
    pub total_matching_games: usize,
    pub analyzed_games: usize,
    pub compatible_games: usize,
    pub partial_analyses: usize,
    pub outdated_analyses: usize,
    pub analysis_coverage_pct: f64,
    pub games_with_clocks: usize,
    pub clock_coverage_pct: f64,
    pub total_player_plies: usize,
    pub evaluated_comparable_plies: usize,
    pub excluded_low_confidence_plies: usize,
    pub uncertainty_level: String,
    pub uncertainty_note: String,
    pub cross_platform_rating_warning: Option<String>,
    pub algo_version: String,
    pub eval_version: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceItem {
    pub game_id: i64,
    pub ply: usize,
    pub side: String,
    pub phase: String,
    pub move_san: String,
    pub white: String,
    pub black: String,
    pub played_on: String,
    pub modality: String,
    pub platform: String,
    pub win_pct_loss: f64,
    pub cpl: Option<f64>,
    pub confidence: f64,
    pub evidence: String,
    pub fen_before: String,
    pub under_time_pressure: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternStats {
    pub pattern: ErrorPattern,
    pub label: String,
    pub action_hint: String,
    pub occurrences: usize,
    pub relevant_opportunities: usize,
    pub errors_per_100_moves: f64,
    pub errors_per_opportunity: Option<f64>,
    pub share_of_errors_pct: f64,
    pub avg_win_loss: f64,
    pub avg_cpl: Option<f64>,
    pub total_win_loss: f64,
    pub blunder_count: usize,
    pub avg_confidence: f64,
    pub recent_occurrences: usize,
    pub previous_occurrences: usize,
    pub evidences: Vec<EvidenceItem>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhasePerformance {
    pub phase: String,
    pub label: String,
    pub plies: usize,
    pub errors: usize,
    pub blunders: usize,
    pub errors_per_100_moves: f64,
    pub avg_accuracy: Option<f64>,
    pub avg_win_loss: f64,
    pub avg_cpl: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateWithCi {
    pub successes: usize,
    pub opportunities: usize,
    pub rate_pct: Option<f64>,
    pub ci95_low: Option<f64>,
    pub ci95_high: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LongitudinalWindow {
    pub label: String,
    pub date_range: String,
    pub games: usize,
    pub plies: usize,
    pub avg_accuracy: Option<f64>,
    pub errors_per_100_moves: f64,
    pub avg_cpl: Option<f64>,
    pub avg_win_loss: f64,
    pub conversion_rate_pct: Option<f64>,
    pub recovery_rate_pct: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfComparison {
    pub available: bool,
    pub recent_games: usize,
    pub previous_games: usize,
    pub accuracy_delta: Option<f64>,
    pub errors_per_100_delta: Option<f64>,
    pub acpl_delta: Option<f64>,
    pub conversion_delta: Option<f64>,
    pub recovery_delta: Option<f64>,
    pub summary: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModalityBreakdown {
    pub modality: String,
    pub games: usize,
    pub plies: usize,
    pub avg_accuracy: Option<f64>,
    pub errors_per_100_moves: f64,
    pub avg_win_loss: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformBreakdown {
    pub platform: String,
    pub games: usize,
    pub plies: usize,
    pub avg_accuracy: Option<f64>,
    pub errors_per_100_moves: f64,
    /// Rating médio mantido estritamente separado por plataforma (nunca misturado entre Chess.com e Lichess).
    pub avg_player_rating: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregatedIntelligence {
    pub quality: DataQualitySummary,
    pub total_errors: usize,
    pub total_blunders: usize,
    pub errors_per_100_moves: f64,
    pub avg_accuracy: Option<f64>,
    pub avg_win_loss_all_moves: f64,
    pub avg_cpl_all_moves: Option<f64>,
    pub advantage_conversion: RateWithCi,
    pub recovery_rate: RateWithCi,
    pub phase_performance: Vec<PhasePerformance>,
    pub patterns: Vec<PatternStats>,
    pub longitudinal_windows: Vec<LongitudinalWindow>,
    pub self_comparison: SelfComparison,
    pub modality_breakdown: Vec<ModalityBreakdown>,
    pub platform_breakdown: Vec<PlatformBreakdown>,
}

struct MatchedGameRow {
    game_id: i64,
    analysis_id: Option<i64>,
    analysis_status: Option<String>,
    analysis_algo: Option<String>,
    white: String,
    black: String,
    white_elo: Option<u32>,
    black_elo: Option<u32>,
    result: String,
    played_on: String,
    played_at_ms: i64,
    modality: String,
    platform: String,
    player_color: Option<String>,
    has_clocks: bool,
    white_reached_winning: bool,
    black_reached_winning: bool,
    white_reached_inferior: bool,
    black_reached_inferior: bool,
    opportunities: GameOpportunitiesPayload,
}

struct MoveRow {
    ply: usize,
    side: String,
    move_san: String,
    fen_before: String,
    win_pct_loss: Option<f64>,
    cpl: Option<f64>,
    accuracy: Option<f64>,
    classification: String,
    budget_comparable: bool,
}

struct TagRow {
    ply: usize,
    side: String,
    phase: String,
    pattern: String,
    confidence: f64,
    win_pct_loss: f64,
    cpl: Option<f64>,
    evidence: String,
    under_time_pressure: bool,
}

struct GameSummaryPoint {
    played_on: String,
    plies: usize,
    errors: usize,
    sum_acc: f64,
    count_acc: usize,
    sum_cpl: f64,
    count_cpl: usize,
    sum_win_loss: f64,
    conv_opp: usize,
    conv_win: usize,
    rec_opp: usize,
    rec_save: usize,
}

/// Calcula intervalo de confiança de Wilson (95%, z = 1.96) para proporções `k / n`,
/// evitando conclusões excessivamente confiantes em amostras pequenas.
pub fn wilson_ci_95(successes: usize, total: usize) -> RateWithCi {
    if total == 0 {
        return RateWithCi {
            successes: 0,
            opportunities: 0,
            rate_pct: None,
            ci95_low: None,
            ci95_high: None,
        };
    }
    let n = total as f64;
    let p = (successes as f64) / n;
    let z = 1.96_f64;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let margin = (z / denom) * ((p * (1.0 - p) / n) + (z2 / (4.0 * n * n))).sqrt();
    RateWithCi {
        successes,
        opportunities: total,
        rate_pct: Some(round1(p * 100.0)),
        ci95_low: Some(round1(((center - margin).max(0.0)) * 100.0)),
        ci95_high: Some(round1(((center + margin).min(1.0)) * 100.0)),
    }
}

pub fn aggregate_player_intelligence(
    path: &Path,
    query: &IntelligenceQuery,
) -> AppResult<AggregatedIntelligence> {
    // Indexa automaticamente quaisquer partidas analisadas v7+ ainda sem tags `cf-intel-v1`.
    ensure_all_analyzed_games_indexed(path)?;

    let conn = connect(path)?;

    // Constrói filtros SQL seguros.
    let mut sql = String::from(
        "SELECT g.id, ga.id, ga.status, ga.algo_version,
                g.white, g.black, g.white_elo, g.black_elo,
                g.result, g.played_on, COALESCE(g.played_at_ms, g.id * 1000),
                g.normalized_modality,
                COALESCE((SELECT gs.platform FROM game_sources gs WHERE gs.game_id = g.id LIMIT 1), 'pgn'),
                g.player_color, g.has_clocks,
                COALESCE(gi.white_reached_winning, 0),
                COALESCE(gi.black_reached_winning, 0),
                COALESCE(gi.white_reached_inferior, 0),
                COALESCE(gi.black_reached_inferior, 0),
                COALESCE(gi.opportunities_json, '')
         FROM games g
         LEFT JOIN game_analyses ga ON ga.game_id = g.id
         LEFT JOIN game_intelligence_index gi ON gi.analysis_id = ga.id AND gi.intel_version = ?1
         WHERE 1 = 1",
    );

    let mut owned_params: Vec<rusqlite::types::Value> = vec![INTEL_ALGO_VERSION.to_owned().into()];
    let push_param =
        |params_vec: &mut Vec<rusqlite::types::Value>, val: rusqlite::types::Value| -> usize {
            params_vec.push(val);
            params_vec.len()
        };

    let ownership = query.ownership.as_deref().unwrap_or("personal");
    if ownership != "all" {
        let p = push_param(&mut owned_params, ownership.to_owned().into());
        sql.push_str(&format!(" AND g.ownership = ?{p}"));
    }
    if let Some(profile_id) = query.profile_id {
        let p = push_param(&mut owned_params, profile_id.into());
        sql.push_str(&format!(" AND g.profile_id = ?{p}"));
    }
    if let Some(modality) = query.modality.as_deref().filter(|v| !v.trim().is_empty()) {
        let p = push_param(&mut owned_params, modality.trim().to_owned().into());
        sql.push_str(&format!(" AND g.normalized_modality = ?{p}"));
    }
    if let Some(platform) = query.platform.as_deref().filter(|v| !v.trim().is_empty()) {
        match platform.trim() {
            "pgn" => {
                sql.push_str(
                    " AND NOT EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id)",
                );
            }
            other => {
                let p = push_param(&mut owned_params, other.to_owned().into());
                sql.push_str(&format!(
                    " AND EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id AND gs.platform = ?{p})"
                ));
            }
        }
    }
    if let Some(color) = query
        .player_color
        .as_deref()
        .filter(|v| matches!(*v, "white" | "black"))
    {
        let p = push_param(&mut owned_params, color.to_owned().into());
        sql.push_str(&format!(" AND g.player_color = ?{p}"));
    }
    if let Some(date_from) = query
        .date_from
        .as_deref()
        .and_then(|d| parse_date_filter_ms(d, false))
    {
        let p = push_param(&mut owned_params, date_from.into());
        sql.push_str(&format!(" AND g.played_at_ms >= ?{p}"));
    }
    if let Some(date_to) = query
        .date_to
        .as_deref()
        .and_then(|d| parse_date_filter_ms(d, true))
    {
        let p = push_param(&mut owned_params, date_to.into());
        sql.push_str(&format!(" AND g.played_at_ms <= ?{p}"));
    }
    if let Some(opening) = query.opening.as_deref().filter(|v| !v.trim().is_empty()) {
        let folded = format!("%{}%", fold_search_text(opening));
        let p = push_param(&mut owned_params, folded.into());
        sql.push_str(&format!(
            " AND (LOWER(g.eco) LIKE ?{p} OR g.search_folded LIKE ?{p})"
        ));
    }
    if let Some(opponent) = query.opponent.as_deref().filter(|v| !v.trim().is_empty()) {
        let folded = format!("%{}%", fold_search_text(opponent));
        let p = push_param(&mut owned_params, folded.into());
        sql.push_str(&format!(" AND g.search_folded LIKE ?{p}"));
    }
    match query.clock_availability.as_deref() {
        Some("with_clocks") => sql.push_str(" AND g.has_clocks = 1"),
        Some("without_clocks") => sql.push_str(" AND g.has_clocks = 0"),
        _ => {}
    }

    sql.push_str(" ORDER BY COALESCE(g.played_at_ms, g.id * 1000) DESC, g.id DESC");

    let mut stmt = conn.prepare(&sql).map_err(db_error)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(owned_params.iter()), |row| {
            let opp_json: String = row.get(19)?;
            Ok(MatchedGameRow {
                game_id: row.get(0)?,
                analysis_id: row.get(1)?,
                analysis_status: row.get(2)?,
                analysis_algo: row.get(3)?,
                white: row.get(4)?,
                black: row.get(5)?,
                white_elo: row.get(6)?,
                black_elo: row.get(7)?,
                result: row.get(8)?,
                played_on: row.get(9)?,
                played_at_ms: row.get(10)?,
                modality: row.get(11)?,
                platform: row.get(12)?,
                player_color: row.get(13)?,
                has_clocks: row.get::<_, i64>(14)? != 0,
                white_reached_winning: row.get::<_, i64>(15)? != 0,
                black_reached_winning: row.get::<_, i64>(16)? != 0,
                white_reached_inferior: row.get::<_, i64>(17)? != 0,
                black_reached_inferior: row.get::<_, i64>(18)? != 0,
                opportunities: if opp_json.is_empty() {
                    GameOpportunitiesPayload::default()
                } else {
                    serde_json::from_str(&opp_json).unwrap_or_default()
                },
            })
        })
        .map_err(db_error)?;

    let mut matched = Vec::new();
    for entry in rows {
        let g = entry.map_err(db_error)?;
        // Filtro por faixa de rating do jogador (respeitando a cor do jogador quando conhecida).
        if query.min_rating.is_some() || query.max_rating.is_some() {
            let rating = player_rating_for_game(&g);
            let Some(r) = rating else { continue };
            if query.min_rating.is_some_and(|min| r < min)
                || query.max_rating.is_some_and(|max| r > max)
            {
                continue;
            }
        }
        matched.push(g);
    }

    // Detecta uso de filtro de rating combinando Chess.com e Lichess sem especificar plataforma.
    let platforms_present: std::collections::BTreeSet<&str> =
        matched.iter().map(|g| g.platform.as_str()).collect();
    let cross_platform_rating_warning = if (query.min_rating.is_some()
        || query.max_rating.is_some())
        && query.platform.as_deref().unwrap_or("").is_empty()
        && platforms_present.contains("chesscom")
        && platforms_present.contains("lichess")
    {
        Some(
            "Ratings brutos de Chess.com e Lichess usam escalas diferentes (Glicko-1 vs Glicko-2) e não são equivalentes. Selecione uma plataforma específica ao filtrar por faixa de rating."
                .into(),
        )
    } else if platforms_present.contains("chesscom") && platforms_present.contains("lichess") {
        Some(
            "Suas partidas combinam Chess.com e Lichess: os ratings médios são apresentados separadamente por plataforma por não serem equivalentes."
                .into(),
        )
    } else {
        None
    };

    let total_matching_games = matched.len();
    let mut analyzed_games_vec: Vec<&MatchedGameRow> = matched
        .iter()
        .filter(|g| {
            g.analysis_id.is_some()
                && matches!(
                    g.analysis_status.as_deref(),
                    Some("completed") | Some("partial")
                )
        })
        .collect();

    if let Some(limit) = query.recent_games_limit.filter(|&l| l > 0) {
        analyzed_games_vec.truncate(limit);
    }

    // Ordena cronologicamente (mais antiga -> mais recente) para janelas longitudinais.
    analyzed_games_vec.sort_by_key(|g| (g.played_at_ms, g.game_id));

    let analyzed_games = analyzed_games_vec.len();
    let compatible_games = analyzed_games_vec
        .iter()
        .filter(|g| g.analysis_algo.as_deref() == Some(ANALYSIS_ALGO_VERSION))
        .count();
    let outdated_analyses = analyzed_games.saturating_sub(compatible_games);
    let partial_analyses = analyzed_games_vec
        .iter()
        .filter(|g| g.analysis_status.as_deref() == Some("partial"))
        .count();
    let games_with_clocks = analyzed_games_vec.iter().filter(|g| g.has_clocks).count();

    let split_idx = analyzed_games / 2;

    // Acumuladores globais e por dimensão.
    let mut total_player_plies = 0usize;
    let mut evaluated_comparable_plies = 0usize;
    let mut excluded_low_confidence_plies = 0usize;
    let mut total_errors = 0usize;
    let mut total_blunders = 0usize;
    let mut sum_acc = 0.0;
    let mut count_acc = 0usize;
    let mut sum_win_loss_all = 0.0;
    let mut sum_cpl_all = 0.0;
    let mut count_cpl_all = 0usize;

    let mut conv_opps = 0usize;
    let mut conv_wins = 0usize;
    let mut rec_opps = 0usize;
    let mut rec_saves = 0usize;

    let phase_filter = query
        .phase
        .as_deref()
        .filter(|v| matches!(*v, "opening" | "middlegame" | "endgame"));

    #[derive(Default)]
    struct PhaseAcc {
        plies: usize,
        errors: usize,
        blunders: usize,
        sum_acc: f64,
        count_acc: usize,
        sum_win_loss: f64,
        sum_cpl: f64,
        count_cpl: usize,
    }
    let mut phase_accs: BTreeMap<&'static str, PhaseAcc> = BTreeMap::new();
    for p in ["opening", "middlegame", "endgame"] {
        phase_accs.insert(p, PhaseAcc::default());
    }

    #[derive(Default)]
    struct PatternAcc {
        occurrences: usize,
        opportunities: usize,
        sum_win_loss: f64,
        sum_cpl: f64,
        count_cpl: usize,
        blunders: usize,
        sum_conf: f64,
        recent_occurrences: usize,
        previous_occurrences: usize,
        evidences: Vec<EvidenceItem>,
    }
    let mut pattern_accs: BTreeMap<ErrorPattern, PatternAcc> = BTreeMap::new();
    for pat in ErrorPattern::ALL {
        pattern_accs.insert(pat, PatternAcc::default());
    }

    #[derive(Default)]
    struct DimAcc {
        games: usize,
        plies: usize,
        errors: usize,
        sum_acc: f64,
        count_acc: usize,
        sum_win_loss: f64,
        sum_rating: u64,
        count_rating: usize,
    }
    let mut modality_accs: BTreeMap<String, DimAcc> = BTreeMap::new();
    let mut platform_accs: BTreeMap<String, DimAcc> = BTreeMap::new();
    let mut game_points: Vec<GameSummaryPoint> = Vec::with_capacity(analyzed_games);

    let mut moves_stmt = conn
        .prepare(
            "SELECT ply, side, move_san, fen_before, win_pct_loss, cpl, accuracy, classification, budget_comparable
             FROM game_move_analyses
             WHERE analysis_id = ?1
             ORDER BY ply ASC",
        )
        .map_err(db_error)?;
    let mut tags_stmt = conn
        .prepare(
            "SELECT ply, side, phase, pattern, confidence, win_pct_loss, cpl, evidence, under_time_pressure
             FROM move_diagnostic_tags
             WHERE analysis_id = ?1 AND intel_version = ?2
             ORDER BY ply ASC",
        )
        .map_err(db_error)?;

    for (game_idx, game) in analyzed_games_vec.iter().enumerate() {
        let Some(analysis_id) = game.analysis_id else {
            continue;
        };
        let is_recent_half = analyzed_games >= 2 && game_idx >= split_idx;

        // Lado analisado nesta partida: cor real do jogador (ou filtro explícito; ou ambos se referência).
        let target_side: Option<&str> = query
            .player_color
            .as_deref()
            .filter(|v| matches!(*v, "white" | "black"))
            .or(game.player_color.as_deref());

        let side_matches = |s: &str| target_side.is_none_or(|ts| ts == s);

        // Oportunidades por padrão acumuladas a partir do índice da partida.
        for side_key in ["white", "black"] {
            if !side_matches(side_key) {
                continue;
            }
            let opp_map = if side_key == "white" {
                &game.opportunities.white
            } else {
                &game.opportunities.black
            };
            for (pat_str, &cnt) in opp_map {
                if let Some(pat) = ErrorPattern::from_db(pat_str) {
                    if let Some(acc) = pattern_accs.get_mut(&pat) {
                        acc.opportunities += cnt as usize;
                    }
                }
            }
        }

        // Conversão de vantagem e recuperação por partida (quando a cor do jogador é conhecida).
        let mut g_conv_opp = 0usize;
        let mut g_conv_win = 0usize;
        let mut g_rec_opp = 0usize;
        let mut g_rec_save = 0usize;
        if let Some(side) = target_side {
            let reached_win = if side == "white" {
                game.white_reached_winning
            } else {
                game.black_reached_winning
            };
            let reached_inf = if side == "white" {
                game.white_reached_inferior
            } else {
                game.black_reached_inferior
            };
            let player_won = (side == "white" && game.result == "1-0")
                || (side == "black" && game.result == "0-1");
            let player_saved = player_won || game.result == "1/2-1/2";
            if reached_win && game.result != "*" {
                g_conv_opp = 1;
                conv_opps += 1;
                if player_won {
                    g_conv_win = 1;
                    conv_wins += 1;
                }
            }
            if reached_inf && game.result != "*" {
                g_rec_opp = 1;
                rec_opps += 1;
                if player_saved {
                    g_rec_save = 1;
                    rec_saves += 1;
                }
            }
        }

        // Carrega lances e tags da partida.
        let moves: Vec<MoveRow> = moves_stmt
            .query_map(params![analysis_id], |row| {
                Ok(MoveRow {
                    ply: row.get::<_, i64>(0)? as usize,
                    side: row.get(1)?,
                    move_san: row.get(2)?,
                    fen_before: row.get(3)?,
                    win_pct_loss: row.get(4)?,
                    cpl: row.get(5)?,
                    accuracy: row.get(6)?,
                    classification: row.get(7)?,
                    budget_comparable: row.get::<_, i64>(8)? != 0,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;

        let tags: Vec<TagRow> = tags_stmt
            .query_map(params![analysis_id, INTEL_ALGO_VERSION], |row| {
                Ok(TagRow {
                    ply: row.get::<_, i64>(0)? as usize,
                    side: row.get(1)?,
                    phase: row.get(2)?,
                    pattern: row.get(3)?,
                    confidence: row.get(4)?,
                    win_pct_loss: row.get(5)?,
                    cpl: row.get(6)?,
                    evidence: row.get(7)?,
                    under_time_pressure: row.get::<_, i64>(8)? != 0,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;

        let mut move_by_ply: BTreeMap<usize, &MoveRow> = BTreeMap::new();
        for mv in &moves {
            move_by_ply.insert(mv.ply, mv);
        }

        let mut phase_by_ply: BTreeMap<usize, String> = BTreeMap::new();
        for tag in &tags {
            phase_by_ply
                .entry(tag.ply)
                .or_insert_with(|| tag.phase.clone());
        }

        let mut g_plies = 0usize;
        let mut g_errors = 0usize;
        let mut g_sum_acc = 0.0;
        let mut g_count_acc = 0usize;
        let mut g_sum_cpl = 0.0;
        let mut g_count_cpl = 0usize;
        let mut g_sum_win_loss = 0.0;

        for mv in &moves {
            if !side_matches(&mv.side) {
                continue;
            }
            total_player_plies += 1;
            if !mv.budget_comparable || mv.classification == "incomplete" {
                excluded_low_confidence_plies += 1;
                continue;
            }
            let ply_phase = phase_by_ply
                .get(&mv.ply)
                .map(String::as_str)
                .unwrap_or_else(|| infer_phase_from_fen_ply(&mv.fen_before, mv.ply));

            if phase_filter.is_some_and(|pf| pf != ply_phase) {
                continue;
            }

            evaluated_comparable_plies += 1;
            g_plies += 1;

            let wl = mv.win_pct_loss.unwrap_or(0.0);
            sum_win_loss_all += wl;
            g_sum_win_loss += wl;

            if let Some(acc) = mv.accuracy {
                sum_acc += acc;
                count_acc += 1;
                g_sum_acc += acc;
                g_count_acc += 1;
            }
            if let Some(cpl) = mv.cpl {
                sum_cpl_all += cpl;
                count_cpl_all += 1;
                g_sum_cpl += cpl;
                g_count_cpl += 1;
            }

            let is_err = matches!(
                mv.classification.as_str(),
                "inaccuracy" | "mistake" | "blunder"
            );
            let is_blunder = mv.classification == "blunder";
            if is_err {
                total_errors += 1;
                g_errors += 1;
            }
            if is_blunder {
                total_blunders += 1;
            }

            if let Some(pa) = phase_accs.get_mut(ply_phase) {
                pa.plies += 1;
                pa.sum_win_loss += wl;
                if let Some(acc) = mv.accuracy {
                    pa.sum_acc += acc;
                    pa.count_acc += 1;
                }
                if let Some(cpl) = mv.cpl {
                    pa.sum_cpl += cpl;
                    pa.count_cpl += 1;
                }
                if is_err {
                    pa.errors += 1;
                }
                if is_blunder {
                    pa.blunders += 1;
                }
            }
        }

        for tag in &tags {
            if !side_matches(&tag.side) {
                continue;
            }
            if phase_filter.is_some_and(|pf| pf != tag.phase.as_str()) {
                continue;
            }
            let Some(pattern) = ErrorPattern::from_db(&tag.pattern) else {
                continue;
            };
            let Some(acc) = pattern_accs.get_mut(&pattern) else {
                continue;
            };
            let mv_info = move_by_ply.get(&tag.ply);
            acc.occurrences += 1;
            acc.sum_win_loss += tag.win_pct_loss;
            acc.sum_conf += tag.confidence;
            if let Some(c) = tag.cpl {
                acc.sum_cpl += c;
                acc.count_cpl += 1;
            }
            if mv_info.is_some_and(|m| m.classification == "blunder") {
                acc.blunders += 1;
            }
            if is_recent_half {
                acc.recent_occurrences += 1;
            } else {
                acc.previous_occurrences += 1;
            }
            acc.evidences.push(EvidenceItem {
                game_id: game.game_id,
                ply: tag.ply,
                side: tag.side.clone(),
                phase: tag.phase.clone(),
                move_san: mv_info.map(|m| m.move_san.clone()).unwrap_or_default(),
                white: game.white.clone(),
                black: game.black.clone(),
                played_on: game.played_on.clone(),
                modality: game.modality.clone(),
                platform: game.platform.clone(),
                win_pct_loss: round1(tag.win_pct_loss),
                cpl: tag.cpl.map(round1),
                confidence: round2(tag.confidence),
                evidence: tag.evidence.clone(),
                fen_before: mv_info.map(|m| m.fen_before.clone()).unwrap_or_default(),
                under_time_pressure: tag.under_time_pressure,
            });
        }

        // Acumuladores por modalidade e plataforma.
        let mod_entry = modality_accs.entry(game.modality.clone()).or_default();
        mod_entry.games += 1;
        mod_entry.plies += g_plies;
        mod_entry.errors += g_errors;
        mod_entry.sum_acc += g_sum_acc;
        mod_entry.count_acc += g_count_acc;
        mod_entry.sum_win_loss += g_sum_win_loss;

        let plat_entry = platform_accs.entry(game.platform.clone()).or_default();
        plat_entry.games += 1;
        plat_entry.plies += g_plies;
        plat_entry.errors += g_errors;
        plat_entry.sum_acc += g_sum_acc;
        plat_entry.count_acc += g_count_acc;
        plat_entry.sum_win_loss += g_sum_win_loss;
        if let Some(r) = player_rating_for_game(game) {
            plat_entry.sum_rating += u64::from(r);
            plat_entry.count_rating += 1;
        }

        game_points.push(GameSummaryPoint {
            played_on: game.played_on.clone(),
            plies: g_plies,
            errors: g_errors,
            sum_acc: g_sum_acc,
            count_acc: g_count_acc,
            sum_cpl: g_sum_cpl,
            count_cpl: g_count_cpl,
            sum_win_loss: g_sum_win_loss,
            conv_opp: g_conv_opp,
            conv_win: g_conv_win,
            rec_opp: g_rec_opp,
            rec_save: g_rec_save,
        });
    }

    // Cobertura e incerteza da amostra.
    let analysis_coverage_pct = if total_matching_games == 0 {
        0.0
    } else {
        round1((analyzed_games as f64 / total_matching_games as f64) * 100.0)
    };
    let clock_coverage_pct = if analyzed_games == 0 {
        0.0
    } else {
        round1((games_with_clocks as f64 / analyzed_games as f64) * 100.0)
    };

    let (uncertainty_level, uncertainty_note) = if analyzed_games < 5
        || evaluated_comparable_plies < 40
    {
        (
            "high".to_owned(),
            format!(
                "Amostra preliminar ({analyzed_games} partidas analisadas, {evaluated_comparable_plies} lances comparáveis). Os padrões devem ser tratados como hipóteses iniciais."
            ),
        )
    } else if analyzed_games < 15 || evaluated_comparable_plies < 150 {
        (
            "medium".to_owned(),
            format!(
                "Amostra moderada ({analyzed_games} partidas analisadas, {evaluated_comparable_plies} lances). Prioridades indicativas com margem moderada de incerteza."
            ),
        )
    } else {
        (
            "low".to_owned(),
            format!(
                "Amostra consistente ({analyzed_games} partidas analisadas, {evaluated_comparable_plies} lances comparáveis)."
            ),
        )
    };

    let errors_per_100_moves = per_100(total_errors, evaluated_comparable_plies);
    let avg_accuracy = if count_acc > 0 {
        Some(round1(sum_acc / count_acc as f64))
    } else {
        None
    };
    let avg_win_loss_all_moves = if evaluated_comparable_plies > 0 {
        round2(sum_win_loss_all / evaluated_comparable_plies as f64)
    } else {
        0.0
    };
    let avg_cpl_all_moves = if count_cpl_all > 0 {
        Some(round1(sum_cpl_all / count_cpl_all as f64))
    } else {
        None
    };

    let phase_performance = [
        ("opening", "Abertura"),
        ("middlegame", "Meio-jogo"),
        ("endgame", "Final"),
    ]
    .into_iter()
    .map(|(key, label)| {
        let pa = &phase_accs[key];
        PhasePerformance {
            phase: key.to_owned(),
            label: label.to_owned(),
            plies: pa.plies,
            errors: pa.errors,
            blunders: pa.blunders,
            errors_per_100_moves: per_100(pa.errors, pa.plies),
            avg_accuracy: if pa.count_acc > 0 {
                Some(round1(pa.sum_acc / pa.count_acc as f64))
            } else {
                None
            },
            avg_win_loss: if pa.plies > 0 {
                round2(pa.sum_win_loss / pa.plies as f64)
            } else {
                0.0
            },
            avg_cpl: if pa.count_cpl > 0 {
                Some(round1(pa.sum_cpl / pa.count_cpl as f64))
            } else {
                None
            },
        }
    })
    .collect();

    let mut patterns: Vec<PatternStats> = pattern_accs
        .into_iter()
        .map(|(pattern, mut acc)| {
            // Ordena evidências da mais severa e recente para facilitar a revisão prática.
            acc.evidences.sort_by(|a, b| {
                b.win_pct_loss
                    .partial_cmp(&a.win_pct_loss)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.game_id.cmp(&a.game_id))
            });
            acc.evidences.truncate(25);

            // Para padrões sem oportunidade específica (ex: garfo, cravada), o denominador relevante é o total de lances avaliados.
            let effective_opps = if acc.opportunities > 0 {
                acc.opportunities.max(acc.occurrences)
            } else {
                evaluated_comparable_plies
            };
            let errors_per_opportunity = if effective_opps > 0 {
                Some(round3(acc.occurrences as f64 / effective_opps as f64))
            } else {
                None
            };
            PatternStats {
                pattern,
                label: pattern.label_pt().to_owned(),
                action_hint: pattern.action_hint_pt().to_owned(),
                occurrences: acc.occurrences,
                relevant_opportunities: effective_opps,
                errors_per_100_moves: per_100(acc.occurrences, evaluated_comparable_plies),
                errors_per_opportunity,
                share_of_errors_pct: if total_errors > 0 {
                    round1((acc.occurrences as f64 / total_errors as f64) * 100.0)
                } else {
                    0.0
                },
                avg_win_loss: if acc.occurrences > 0 {
                    round1(acc.sum_win_loss / acc.occurrences as f64)
                } else {
                    0.0
                },
                avg_cpl: if acc.count_cpl > 0 {
                    Some(round1(acc.sum_cpl / acc.count_cpl as f64))
                } else {
                    None
                },
                total_win_loss: round1(acc.sum_win_loss),
                blunder_count: acc.blunders,
                avg_confidence: if acc.occurrences > 0 {
                    round2(acc.sum_conf / acc.occurrences as f64)
                } else {
                    0.0
                },
                recent_occurrences: acc.recent_occurrences,
                previous_occurrences: acc.previous_occurrences,
                evidences: acc.evidences,
            }
        })
        .collect();
    patterns.sort_by(|a, b| {
        b.occurrences.cmp(&a.occurrences).then_with(|| {
            b.total_win_loss
                .partial_cmp(&a.total_win_loss)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    // Janelas longitudinais (até 4 blocos cronológicos equilibrados).
    let longitudinal_windows = build_longitudinal_windows(&game_points);
    let self_comparison = build_self_comparison(&game_points);

    let modality_breakdown = modality_accs
        .into_iter()
        .map(|(modality, d)| ModalityBreakdown {
            modality,
            games: d.games,
            plies: d.plies,
            avg_accuracy: if d.count_acc > 0 {
                Some(round1(d.sum_acc / d.count_acc as f64))
            } else {
                None
            },
            errors_per_100_moves: per_100(d.errors, d.plies),
            avg_win_loss: if d.plies > 0 {
                round2(d.sum_win_loss / d.plies as f64)
            } else {
                0.0
            },
        })
        .collect();

    let platform_breakdown = platform_accs
        .into_iter()
        .map(|(platform, d)| PlatformBreakdown {
            platform,
            games: d.games,
            plies: d.plies,
            avg_accuracy: if d.count_acc > 0 {
                Some(round1(d.sum_acc / d.count_acc as f64))
            } else {
                None
            },
            errors_per_100_moves: per_100(d.errors, d.plies),
            avg_player_rating: if d.count_rating > 0 {
                Some((d.sum_rating / d.count_rating as u64) as u32)
            } else {
                None
            },
        })
        .collect();

    Ok(AggregatedIntelligence {
        quality: DataQualitySummary {
            total_matching_games,
            analyzed_games,
            compatible_games,
            partial_analyses,
            outdated_analyses,
            analysis_coverage_pct,
            games_with_clocks,
            clock_coverage_pct,
            total_player_plies,
            evaluated_comparable_plies,
            excluded_low_confidence_plies,
            uncertainty_level,
            uncertainty_note,
            cross_platform_rating_warning,
            algo_version: INTEL_ALGO_VERSION.to_owned(),
            eval_version: ANALYSIS_ALGO_VERSION.to_owned(),
        },
        total_errors,
        total_blunders,
        errors_per_100_moves,
        avg_accuracy,
        avg_win_loss_all_moves,
        avg_cpl_all_moves,
        advantage_conversion: wilson_ci_95(conv_wins, conv_opps),
        recovery_rate: wilson_ci_95(rec_saves, rec_opps),
        phase_performance,
        patterns,
        longitudinal_windows,
        self_comparison,
        modality_breakdown,
        platform_breakdown,
    })
}

fn build_longitudinal_windows(points: &[GameSummaryPoint]) -> Vec<LongitudinalWindow> {
    if points.is_empty() {
        return Vec::new();
    }
    let num_windows = if points.len() >= 12 {
        4
    } else if points.len() >= 6 {
        3
    } else if points.len() >= 2 {
        2
    } else {
        1
    };
    let mut windows = Vec::with_capacity(num_windows);
    for idx in 0..num_windows {
        let start = idx * points.len() / num_windows;
        let end = (idx + 1) * points.len() / num_windows;
        if start >= end {
            continue;
        }
        let slice = &points[start..end];
        let plies: usize = slice.iter().map(|g| g.plies).sum();
        let errors: usize = slice.iter().map(|g| g.errors).sum();
        let sum_acc: f64 = slice.iter().map(|g| g.sum_acc).sum();
        let count_acc: usize = slice.iter().map(|g| g.count_acc).sum();
        let sum_cpl: f64 = slice.iter().map(|g| g.sum_cpl).sum();
        let count_cpl: usize = slice.iter().map(|g| g.count_cpl).sum();
        let sum_wl: f64 = slice.iter().map(|g| g.sum_win_loss).sum();
        let conv_opp: usize = slice.iter().map(|g| g.conv_opp).sum();
        let conv_win: usize = slice.iter().map(|g| g.conv_win).sum();
        let rec_opp: usize = slice.iter().map(|g| g.rec_opp).sum();
        let rec_save: usize = slice.iter().map(|g| g.rec_save).sum();

        let first_date = slice.first().map(|g| g.played_on.as_str()).unwrap_or("");
        let last_date = slice.last().map(|g| g.played_on.as_str()).unwrap_or("");
        let date_range =
            if !first_date.is_empty() && !last_date.is_empty() && first_date != last_date {
                format!("{first_date} – {last_date}")
            } else if !first_date.is_empty() {
                first_date.to_owned()
            } else {
                format!("Jogos {}–{}", start + 1, end)
            };

        windows.push(LongitudinalWindow {
            label: format!("Janela {}", idx + 1),
            date_range,
            games: slice.len(),
            plies,
            avg_accuracy: if count_acc > 0 {
                Some(round1(sum_acc / count_acc as f64))
            } else {
                None
            },
            errors_per_100_moves: per_100(errors, plies),
            avg_cpl: if count_cpl > 0 {
                Some(round1(sum_cpl / count_cpl as f64))
            } else {
                None
            },
            avg_win_loss: if plies > 0 {
                round2(sum_wl / plies as f64)
            } else {
                0.0
            },
            conversion_rate_pct: if conv_opp > 0 {
                Some(round1((conv_win as f64 / conv_opp as f64) * 100.0))
            } else {
                None
            },
            recovery_rate_pct: if rec_opp > 0 {
                Some(round1((rec_save as f64 / rec_opp as f64) * 100.0))
            } else {
                None
            },
        });
    }
    windows
}

fn build_self_comparison(points: &[GameSummaryPoint]) -> SelfComparison {
    if points.len() < 4 {
        return SelfComparison {
            available: false,
            recent_games: points.len(),
            previous_games: 0,
            accuracy_delta: None,
            errors_per_100_delta: None,
            acpl_delta: None,
            conversion_delta: None,
            recovery_delta: None,
            summary: "São necessárias pelo menos 4 partidas analisadas no recorte para comparar janelas do próprio histórico.".into(),
        };
    }
    let mid = points.len() / 2;
    let prev = &points[..mid];
    let recent = &points[mid..];

    let agg = |slice: &[GameSummaryPoint]| {
        let plies: usize = slice.iter().map(|g| g.plies).sum();
        let errors: usize = slice.iter().map(|g| g.errors).sum();
        let acc = {
            let s: f64 = slice.iter().map(|g| g.sum_acc).sum();
            let c: usize = slice.iter().map(|g| g.count_acc).sum();
            (c > 0).then(|| s / c as f64)
        };
        let cpl = {
            let s: f64 = slice.iter().map(|g| g.sum_cpl).sum();
            let c: usize = slice.iter().map(|g| g.count_cpl).sum();
            (c > 0).then(|| s / c as f64)
        };
        let conv = {
            let o: usize = slice.iter().map(|g| g.conv_opp).sum();
            let w: usize = slice.iter().map(|g| g.conv_win).sum();
            (o > 0).then(|| (w as f64 / o as f64) * 100.0)
        };
        let rec = {
            let o: usize = slice.iter().map(|g| g.rec_opp).sum();
            let s: usize = slice.iter().map(|g| g.rec_save).sum();
            (o > 0).then(|| (s as f64 / o as f64) * 100.0)
        };
        (per_100(errors, plies), acc, cpl, conv, rec)
    };

    let (p_err, p_acc, p_cpl, p_conv, p_rec) = agg(prev);
    let (r_err, r_acc, r_cpl, r_conv, r_rec) = agg(recent);

    let accuracy_delta = match (r_acc, p_acc) {
        (Some(r), Some(p)) => Some(round1(r - p)),
        _ => None,
    };
    let errors_per_100_delta = Some(round2(r_err - p_err));
    let acpl_delta = match (r_cpl, p_cpl) {
        (Some(r), Some(p)) => Some(round1(r - p)),
        _ => None,
    };
    let conversion_delta = match (r_conv, p_conv) {
        (Some(r), Some(p)) => Some(round1(r - p)),
        _ => None,
    };
    let recovery_delta = match (r_rec, p_rec) {
        (Some(r), Some(p)) => Some(round1(r - p)),
        _ => None,
    };

    let trend_text = match accuracy_delta {
        Some(d) if d >= 1.5 => format!(
            "Melhora de +{d:.1} pp na precisão média nas últimas {} partidas frente às {} anteriores.",
            recent.len(),
            prev.len()
        ),
        Some(d) if d <= -1.5 => format!(
            "Queda de {:.1} pp na precisão média nas últimas {} partidas frente às {} anteriores.",
            d.abs(),
            recent.len(),
            prev.len()
        ),
        _ => format!(
            "Desempenho estável entre as últimas {} partidas e as {} anteriores.",
            recent.len(),
            prev.len()
        ),
    };

    SelfComparison {
        available: true,
        recent_games: recent.len(),
        previous_games: prev.len(),
        accuracy_delta,
        errors_per_100_delta,
        acpl_delta,
        conversion_delta,
        recovery_delta,
        summary: trend_text,
    }
}

fn player_rating_for_game(game: &MatchedGameRow) -> Option<u32> {
    match game.player_color.as_deref() {
        Some("white") => game.white_elo,
        Some("black") => game.black_elo,
        _ => game.white_elo.or(game.black_elo),
    }
}

fn infer_phase_from_fen_ply(fen: &str, ply: usize) -> &'static str {
    if let Ok(board) = crate::engine::validate_fen(fen) {
        let features = super::features::extract_position_features(&board, ply);
        return match features.phase {
            GamePhase::Opening => "opening",
            GamePhase::Middlegame => "middlegame",
            GamePhase::Endgame => "endgame",
        };
    }
    if ply <= 18 {
        "opening"
    } else if ply >= 60 {
        "endgame"
    } else {
        "middlegame"
    }
}

fn per_100(count: usize, total_plies: usize) -> f64 {
    if total_plies == 0 {
        0.0
    } else {
        round2((count as f64 / total_plies as f64) * 100.0)
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
