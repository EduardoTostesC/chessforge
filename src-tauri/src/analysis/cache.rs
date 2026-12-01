use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    engine::{Analysis, Line, Options},
    persistence::{connect, db_error},
    AppResult,
};

use super::metrics::{
    CategoryCounts, EvalSnapshot, GameMetricsSummary, MoveAlternative, MoveClassification,
    PlyEvaluation, ANALYSIS_ALGO_VERSION,
};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisBudget {
    pub profile_name: String,
    pub depth: u8,
    pub time_ms: u32,
    #[serde(default)]
    pub nodes: Option<u64>,
    pub multi_pv: u8,
}

impl AnalysisBudget {
    pub fn from_options(profile_name: &str, options: Options) -> Self {
        Self {
            profile_name: profile_name.to_owned(),
            depth: options.depth,
            time_ms: options.time_ms,
            nodes: options.nodes,
            multi_pv: options.multi_pv,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CacheKeyInput<'a> {
    pub position_fen: &'a str,
    pub halfmove_clock: u32,
    pub history_fingerprint: &'a str,
    pub engine_name: &'a str,
    pub nnue_network: &'a str,
    pub options: Options,
    pub budget: &'a AnalysisBudget,
    pub algo_version: &'a str,
}

/// Gera chave SHA-256 determinística considerando posição, relógio de 50 lances,
/// histórico relevante de repetição, versão da engine, rede NNUE, opções, orçamento e algoritmo.
pub fn compute_cache_key(input: &CacheKeyInput<'_>) -> (String, String, String) {
    let options_json = serde_json::json!({
        "multiPv": input.options.multi_pv,
        "threads": input.options.effective_threads(),
        "hashMb": input.options.hash_mb,
        "uciShowWdl": true,
    })
    .to_string();
    let budget_json = serde_json::json!({
        "depth": input.budget.depth,
        "timeMs": input.budget.time_ms,
        "nodes": input.budget.nodes,
        "multiPv": input.budget.multi_pv,
    })
    .to_string();

    let mut hasher = Sha256::new();
    hasher.update(input.position_fen.as_bytes());
    hasher.update(b"|hm:");
    hasher.update(input.halfmove_clock.to_string().as_bytes());
    hasher.update(b"|hist:");
    hasher.update(input.history_fingerprint.as_bytes());
    hasher.update(b"|eng:");
    hasher.update(input.engine_name.as_bytes());
    hasher.update(b"|nnue:");
    hasher.update(input.nnue_network.as_bytes());
    hasher.update(b"|opt:");
    hasher.update(options_json.as_bytes());
    hasher.update(b"|bud:");
    hasher.update(budget_json.as_bytes());
    hasher.update(b"|algo:");
    hasher.update(input.algo_version.as_bytes());

    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    (hex, options_json, budget_json)
}

struct CachedEvalRow {
    engine_name: String,
    nnue_network: String,
    best_move: Option<String>,
    depth: i64,
    nodes: Option<i64>,
    nps: Option<i64>,
    time_ms: Option<i64>,
    lines_json: String,
}

/// Busca uma avaliação persistida. Uma entrada corrompida (JSON inválido) é tratada como
/// ausência de cache e removida, para que a posição seja reavaliada em vez de abortar a partida.
pub fn lookup_cached_eval(path: &Path, cache_key: &str) -> AppResult<Option<Analysis>> {
    let conn = connect(path)?;
    let row = conn
        .query_row(
            "SELECT engine_name, nnue_network, best_move, depth, nodes, nps, time_ms, lines_json
             FROM position_eval_cache
             WHERE cache_key = ?1",
            params![cache_key],
            |row| {
                Ok(CachedEvalRow {
                    engine_name: row.get(0)?,
                    nnue_network: row.get(1)?,
                    best_move: row.get(2)?,
                    depth: row.get(3)?,
                    nodes: row.get(4)?,
                    nps: row.get(5)?,
                    time_ms: row.get(6)?,
                    lines_json: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;

    let Some(row) = row else {
        return Ok(None);
    };
    let Ok(lines) = serde_json::from_str::<Vec<Line>>(&row.lines_json) else {
        let _ = conn.execute(
            "DELETE FROM position_eval_cache WHERE cache_key = ?1",
            params![cache_key],
        );
        return Ok(None);
    };
    let _ = conn.execute(
        "UPDATE position_eval_cache
         SET last_hit_at_ms = ?1, hit_count = hit_count + 1
         WHERE cache_key = ?2",
        params![now_ms(), cache_key],
    );
    Ok(Some(Analysis {
        request_id: 0,
        engine: row.engine_name,
        nnue_network: if row.nnue_network.is_empty() {
            None
        } else {
            Some(row.nnue_network)
        },
        best_move: row.best_move,
        depth: row.depth.max(0) as u32,
        seldepth: lines.first().and_then(|l| l.seldepth),
        nodes: row.nodes.map(|v| v.max(0) as u64),
        nps: row.nps.map(|v| v.max(0) as u64),
        elapsed_ms: row.time_ms.unwrap_or(0).max(0) as u64,
        lines,
    }))
}

pub fn store_cached_eval(
    path: &Path,
    input: &CacheKeyInput<'_>,
    analysis: &Analysis,
) -> AppResult<String> {
    let (cache_key, options_json, budget_json) = compute_cache_key(input);
    let lines_json = serde_json::to_string(&analysis.lines)
        .map_err(|e| format!("Falha ao serializar avaliação para cache: {e}"))?;
    let now = now_ms();
    let conn = connect(path)?;
    conn.execute(
        "INSERT INTO position_eval_cache (
            cache_key, position_fen, halfmove_clock, history_fingerprint,
            engine_name, nnue_network, options_json, budget_json, algo_version,
            best_move, depth, nodes, nps, time_ms, lines_json,
            created_at_ms, last_hit_at_ms, hit_count
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?16, 0)
         ON CONFLICT(cache_key) DO UPDATE SET
            best_move = excluded.best_move,
            depth = excluded.depth,
            nodes = excluded.nodes,
            nps = excluded.nps,
            time_ms = excluded.time_ms,
            lines_json = excluded.lines_json,
            last_hit_at_ms = excluded.last_hit_at_ms",
        params![
            cache_key,
            input.position_fen,
            i64::from(input.halfmove_clock),
            input.history_fingerprint,
            input.engine_name,
            input.nnue_network,
            options_json,
            budget_json,
            input.algo_version,
            analysis.best_move,
            i64::from(analysis.depth),
            analysis.nodes.map(|v| v as i64),
            analysis.nps.map(|v| v as i64),
            analysis.elapsed_ms as i64,
            lines_json,
            now,
        ],
    )
    .map_err(db_error)?;
    Ok(cache_key)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameAnalysisDetail {
    pub id: i64,
    pub game_id: i64,
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub result: String,
    pub played_on: String,
    pub opening_name: String,
    pub eco: String,
    pub time_control_raw: String,
    pub pgn: String,
    pub engine_name: String,
    pub nnue_network: Option<String>,
    pub algo_version: String,
    pub profile_name: String,
    pub budget: AnalysisBudget,
    pub status: String,
    pub summary: GameMetricsSummary,
    pub elapsed_ms: u64,
    pub total_nodes: u64,
    pub cache_hits: u32,
    pub error_message: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub moves: Vec<PlyEvaluation>,
}

pub struct SaveGameAnalysisInput<'a> {
    pub game_id: i64,
    pub engine_name: &'a str,
    pub nnue_network: &'a str,
    pub profile_name: &'a str,
    pub options: Options,
    pub budget: &'a AnalysisBudget,
    pub status: &'a str,
    pub summary: &'a GameMetricsSummary,
    pub moves: &'a [PlyEvaluation],
    pub elapsed_ms: u64,
    pub total_nodes: u64,
    pub cache_hits: u32,
    pub error_message: &'a str,
}

pub fn save_game_analysis(path: &Path, input: &SaveGameAnalysisInput<'_>) -> AppResult<i64> {
    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();
    let options_json = serde_json::to_string(&input.options)
        .map_err(|e| format!("Falha ao serializar opções: {e}"))?;
    let budget_json = serde_json::to_string(input.budget)
        .map_err(|e| format!("Falha ao serializar orçamento: {e}"))?;
    let white_counts_json = serde_json::to_string(&input.summary.white_counts)
        .map_err(|e| format!("Falha ao serializar contagem brancas: {e}"))?;
    let black_counts_json = serde_json::to_string(&input.summary.black_counts)
        .map_err(|e| format!("Falha ao serializar contagem pretas: {e}"))?;
    let critical_plies_json = serde_json::to_string(&input.summary.critical_plies)
        .map_err(|e| format!("Falha ao serializar lances críticos: {e}"))?;

    // Substitui análise anterior da mesma partida mantendo transação atômica.
    tx.execute(
        "DELETE FROM game_analyses WHERE game_id = ?1",
        params![input.game_id],
    )
    .map_err(db_error)?;

    tx.execute(
        "INSERT INTO game_analyses (
            game_id, engine_name, nnue_network, algo_version, profile_name,
            options_json, budget_json, status, total_plies, evaluated_plies,
            coverage_pct, low_confidence_plies, white_accuracy, black_accuracy,
            white_acpl, black_acpl, white_acpl_samples, black_acpl_samples,
            white_counts_json, black_counts_json, critical_plies_json,
            elapsed_ms, total_nodes, cache_hits, error_message, created_at_ms, updated_at_ms
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5,
            ?6, ?7, ?8, ?9, ?10,
            ?11, ?12, ?13, ?14,
            ?15, ?16, ?17, ?18,
            ?19, ?20, ?21,
            ?22, ?23, ?24, ?25, ?26, ?26
         )",
        params![
            input.game_id,
            input.engine_name,
            input.nnue_network,
            ANALYSIS_ALGO_VERSION,
            input.profile_name,
            options_json,
            budget_json,
            input.status,
            input.summary.total_plies as i64,
            input.summary.evaluated_plies as i64,
            input.summary.coverage_pct,
            input.summary.low_confidence_plies as i64,
            input.summary.white_accuracy,
            input.summary.black_accuracy,
            input.summary.white_acpl,
            input.summary.black_acpl,
            input.summary.white_acpl_samples as i64,
            input.summary.black_acpl_samples as i64,
            white_counts_json,
            black_counts_json,
            critical_plies_json,
            input.elapsed_ms as i64,
            input.total_nodes as i64,
            i64::from(input.cache_hits),
            input.error_message,
            now,
        ],
    )
    .map_err(db_error)?;
    let analysis_id = tx.last_insert_rowid();

    {
        let mut stmt = tx
            .prepare(
                "INSERT INTO game_move_analyses (
                    analysis_id, ply, side, move_uci, move_san, fen_before, fen_after,
                    eval_before_json, eval_after_json, depth_before, depth_after,
                    win_pct_before, win_pct_after, win_pct_loss,
                    wdl_expected_before, wdl_expected_after,
                    cpl, accuracy, classification, best_move_uci, alternatives_json,
                    reason, is_critical, low_confidence, budget_comparable,
                    clock_sec, time_spent_sec
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                    ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14,
                    ?15, ?16,
                    ?17, ?18, ?19, ?20, ?21,
                    ?22, ?23, ?24, ?25,
                    ?26, ?27
                 )",
            )
            .map_err(db_error)?;

        for mv in input.moves {
            let eval_before_json = mv
                .eval_before
                .as_ref()
                .map(serde_json::to_string)
                .transpose()
                .map_err(|e| format!("Falha ao serializar eval_before: {e}"))?;
            let eval_after_json = mv
                .eval_after
                .as_ref()
                .map(serde_json::to_string)
                .transpose()
                .map_err(|e| format!("Falha ao serializar eval_after: {e}"))?;
            let alternatives_json = serde_json::to_string(&mv.alternatives)
                .map_err(|e| format!("Falha ao serializar alternativas: {e}"))?;

            stmt.execute(params![
                analysis_id,
                mv.ply as i64,
                mv.side,
                mv.move_uci,
                mv.move_san,
                mv.fen_before,
                mv.fen_after,
                eval_before_json,
                eval_after_json,
                mv.depth_before.map(i64::from),
                mv.depth_after.map(i64::from),
                mv.win_pct_before,
                mv.win_pct_after,
                mv.win_pct_loss,
                mv.wdl_expected_before,
                mv.wdl_expected_after,
                mv.cpl,
                mv.accuracy,
                mv.classification.as_str(),
                mv.best_move_uci,
                alternatives_json,
                mv.reason,
                i64::from(mv.is_critical),
                i64::from(mv.low_confidence),
                i64::from(mv.budget_comparable),
                mv.clock_sec,
                mv.time_spent_sec,
            ])
            .map_err(db_error)?;
        }
    }

    if input.status == "completed" {
        tx.execute(
            "UPDATE games SET analysis_status = 'analyzed' WHERE id = ?1",
            params![input.game_id],
        )
        .map_err(db_error)?;
    }

    tx.commit().map_err(db_error)?;
    Ok(analysis_id)
}

/// Verifica se a partida já possui análise concluída para a mesma engine, rede NNUE, orçamento e versão da métrica.
pub fn has_matching_completed_analysis(
    path: &Path,
    game_id: i64,
    engine_name: &str,
    nnue_network: &str,
    budget: &AnalysisBudget,
) -> AppResult<bool> {
    let conn = connect(path)?;
    let budget_json =
        serde_json::to_string(budget).map_err(|e| format!("Falha ao serializar orçamento: {e}"))?;
    let found: Option<i64> = conn
        .query_row(
            "SELECT id FROM game_analyses
             WHERE game_id = ?1
               AND status = 'completed'
               AND engine_name = ?2
               AND nnue_network = ?3
               AND algo_version = ?4
               AND budget_json = ?5",
            params![
                game_id,
                engine_name,
                nnue_network,
                ANALYSIS_ALGO_VERSION,
                budget_json,
            ],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    Ok(found.is_some())
}

pub fn load_game_analysis(path: &Path, game_id: i64) -> AppResult<Option<GameAnalysisDetail>> {
    let conn = connect(path)?;
    let header_row = conn
        .query_row(
            "SELECT ga.id, ga.game_id, g.white, g.black, g.white_elo, g.black_elo,
                    g.result, g.played_on, g.opening_name, g.eco, g.time_control_raw, g.pgn,
                    ga.engine_name, ga.nnue_network, ga.algo_version, ga.profile_name,
                    ga.budget_json, ga.status, ga.total_plies, ga.evaluated_plies,
                    ga.coverage_pct, ga.low_confidence_plies, ga.white_accuracy, ga.black_accuracy,
                    ga.white_acpl, ga.black_acpl, ga.white_acpl_samples, ga.black_acpl_samples,
                    ga.white_counts_json, ga.black_counts_json, ga.critical_plies_json,
                    ga.elapsed_ms, ga.total_nodes, ga.cache_hits, ga.error_message,
                    ga.created_at_ms, ga.updated_at_ms
             FROM game_analyses ga
             JOIN games g ON g.id = ga.game_id
             WHERE ga.game_id = ?1",
            params![game_id],
            |row| {
                let budget_json: String = row.get(16)?;
                let white_counts_json: String = row.get(28)?;
                let black_counts_json: String = row.get(29)?;
                let critical_json: String = row.get(30)?;
                let nnue: String = row.get(13)?;
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<u32>>(4)?,
                    row.get::<_, Option<u32>>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                    if nnue.is_empty() { None } else { Some(nnue) },
                    row.get::<_, String>(14)?,
                    row.get::<_, String>(15)?,
                    budget_json,
                    row.get::<_, String>(17)?,
                    row.get::<_, i64>(18)? as usize,
                    row.get::<_, i64>(19)? as usize,
                    row.get::<_, f64>(20)?,
                    row.get::<_, i64>(21)? as usize,
                    row.get::<_, Option<f64>>(22)?,
                    row.get::<_, Option<f64>>(23)?,
                    row.get::<_, Option<f64>>(24)?,
                    row.get::<_, Option<f64>>(25)?,
                    row.get::<_, i64>(26)? as usize,
                    row.get::<_, i64>(27)? as usize,
                    white_counts_json,
                    black_counts_json,
                    critical_json,
                    row.get::<_, i64>(31)? as u64,
                    row.get::<_, i64>(32)? as u64,
                    row.get::<_, i64>(33)? as u32,
                    row.get::<_, String>(34)?,
                    row.get::<_, i64>(35)?,
                    row.get::<_, i64>(36)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?;

    let Some(h) = header_row else {
        return Ok(None);
    };
    let analysis_id = h.0;

    let mut stmt = conn
        .prepare(
            "SELECT ply, side, move_uci, move_san, fen_before, fen_after,
                    eval_before_json, eval_after_json, depth_before, depth_after,
                    win_pct_before, win_pct_after, win_pct_loss,
                    wdl_expected_before, wdl_expected_after,
                    cpl, accuracy, classification, best_move_uci, alternatives_json,
                    reason, is_critical, low_confidence, budget_comparable,
                    clock_sec, time_spent_sec
             FROM game_move_analyses
             WHERE analysis_id = ?1
             ORDER BY ply ASC",
        )
        .map_err(db_error)?;

    let move_rows = stmt
        .query_map(params![analysis_id], |row| {
            let eval_before_json: Option<String> = row.get(6)?;
            let eval_after_json: Option<String> = row.get(7)?;
            let class_str: String = row.get(17)?;
            let alts_json: String = row.get(19)?;
            Ok(PlyEvaluation {
                ply: row.get::<_, i64>(0)? as usize,
                side: row.get(1)?,
                move_uci: row.get(2)?,
                move_san: row.get(3)?,
                fen_before: row.get(4)?,
                fen_after: row.get(5)?,
                eval_before: eval_before_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<EvalSnapshot>(s).ok()),
                eval_after: eval_after_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<EvalSnapshot>(s).ok()),
                depth_before: row.get::<_, Option<i64>>(8)?.map(|v| v as u32),
                depth_after: row.get::<_, Option<i64>>(9)?.map(|v| v as u32),
                win_pct_before: row.get(10)?,
                win_pct_after: row.get(11)?,
                win_pct_loss: row.get(12)?,
                wdl_expected_before: row.get(13)?,
                wdl_expected_after: row.get(14)?,
                cpl: row.get(15)?,
                accuracy: row.get(16)?,
                classification: MoveClassification::from_db(&class_str),
                best_move_uci: row.get(18)?,
                alternatives: serde_json::from_str::<Vec<MoveAlternative>>(&alts_json)
                    .unwrap_or_default(),
                reason: row.get(20)?,
                is_critical: row.get::<_, i64>(21)? != 0,
                low_confidence: row.get::<_, i64>(22)? != 0,
                budget_comparable: row.get::<_, i64>(23)? != 0,
                clock_sec: row.get(24)?,
                time_spent_sec: row.get(25)?,
            })
        })
        .map_err(db_error)?;

    let mut moves = Vec::new();
    for entry in move_rows {
        moves.push(entry.map_err(db_error)?);
    }

    let budget: AnalysisBudget = serde_json::from_str(&h.16).unwrap_or(AnalysisBudget {
        profile_name: h.15.clone(),
        depth: 16,
        time_ms: 4000,
        nodes: None,
        multi_pv: 3,
    });
    let white_counts: CategoryCounts = serde_json::from_str(&h.28).unwrap_or_default();
    let black_counts: CategoryCounts = serde_json::from_str(&h.29).unwrap_or_default();
    let critical_plies: Vec<usize> = serde_json::from_str(&h.30).unwrap_or_default();

    Ok(Some(GameAnalysisDetail {
        id: h.0,
        game_id: h.1,
        white: h.2,
        black: h.3,
        white_elo: h.4,
        black_elo: h.5,
        result: h.6,
        played_on: h.7,
        opening_name: h.8,
        eco: h.9,
        time_control_raw: h.10,
        pgn: h.11,
        engine_name: h.12,
        nnue_network: h.13,
        algo_version: h.14,
        profile_name: h.15,
        budget,
        status: h.17,
        summary: GameMetricsSummary {
            total_plies: h.18,
            evaluated_plies: h.19,
            coverage_pct: h.20,
            low_confidence_plies: h.21,
            white_accuracy: h.22,
            black_accuracy: h.23,
            white_acpl: h.24,
            black_acpl: h.25,
            white_acpl_samples: h.26,
            black_acpl_samples: h.27,
            white_counts,
            black_counts,
            critical_plies,
        },
        elapsed_ms: h.31,
        total_nodes: h.32,
        cache_hits: h.33,
        error_message: h.34,
        created_at_ms: h.35,
        updated_at_ms: h.36,
        moves,
    }))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisQueueJob {
    pub id: i64,
    pub game_id: i64,
    pub white: String,
    pub black: String,
    pub played_on: String,
    pub profile_name: String,
    pub options: Options,
    pub priority_score: i64,
    pub status: String,
    pub current_ply: usize,
    pub total_plies: usize,
    pub force_reprocess: bool,
    pub error_message: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub entries: i64,
    pub total_hits: i64,
    pub analyzed_games: i64,
}

pub fn cache_stats(path: &Path) -> AppResult<CacheStats> {
    let conn = connect(path)?;
    let (entries, total_hits): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(hit_count), 0) FROM position_eval_cache",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(db_error)?;
    let analyzed_games: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM game_analyses WHERE status = 'completed'",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    Ok(CacheStats {
        entries,
        total_hits,
        analyzed_games,
    })
}

pub fn clear_eval_cache(path: &Path) -> AppResult<u64> {
    let conn = connect(path)?;
    let removed = conn
        .execute("DELETE FROM position_eval_cache", [])
        .map_err(db_error)?;
    Ok(removed as u64)
}

/// Ao reiniciar o aplicativo, jobs que estavam marcados como `running` voltam para `queued`
/// para que a fila persistida possa ser retomada sem corrupção nem perda de progresso.
pub fn recover_interrupted_jobs(path: &Path) -> AppResult<usize> {
    let conn = connect(path)?;
    let updated = conn
        .execute(
            "UPDATE analysis_queue_jobs
             SET status = 'queued', updated_at_ms = ?1
             WHERE status = 'running'",
            params![now_ms()],
        )
        .map_err(db_error)?;
    Ok(updated)
}

pub fn enqueue_games(
    path: &Path,
    game_ids: &[i64],
    profile_name: &str,
    options: Options,
    force_reprocess: bool,
    priority_boost: i64,
) -> AppResult<usize> {
    if game_ids.is_empty() {
        return Ok(0);
    }
    let options_json = serde_json::to_string(&options)
        .map_err(|e| format!("Falha ao serializar opções da fila: {e}"))?;
    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();
    let mut enqueued = 0usize;

    for &game_id in game_ids {
        // Evita duplicar job ativo na fila para a mesma partida.
        let active_exists: Option<i64> = tx
            .query_row(
                "SELECT id FROM analysis_queue_jobs
                 WHERE game_id = ?1 AND status IN ('queued', 'running', 'paused')
                 LIMIT 1",
                params![game_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if active_exists.is_some() {
            continue;
        }
        let meta: Option<(Option<i64>, i64, String)> = tx
            .query_row(
                "SELECT played_at_ms, ply_count, analysis_status FROM games WHERE id = ?1",
                params![game_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(db_error)?;
        let Some((played_at_ms, ply_count, analysis_status)) = meta else {
            continue;
        };
        if !force_reprocess && analysis_status == "analyzed" {
            // Ainda permite enfileirar se a versão do algoritmo for diferente da atual.
            let same_algo: Option<i64> = tx
                .query_row(
                    "SELECT id FROM game_analyses
                     WHERE game_id = ?1 AND status = 'completed' AND algo_version = ?2 AND profile_name = ?3",
                    params![game_id, ANALYSIS_ALGO_VERSION, profile_name],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?;
            if same_algo.is_some() {
                continue;
            }
        }
        // Prioriza partidas mais recentes (`played_at_ms` mais alto) somado a eventual boost manual.
        let recency = played_at_ms.unwrap_or(game_id * 1000) / 1000;
        let priority_score = recency.saturating_add(priority_boost);

        tx.execute(
            "INSERT INTO analysis_queue_jobs (
                game_id, profile_name, options_json, priority_score, status,
                current_ply, total_plies, force_reprocess, error_message, created_at_ms, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, 'queued', 0, ?5, ?6, '', ?7, ?7)",
            params![
                game_id,
                profile_name,
                options_json,
                priority_score,
                ply_count,
                i64::from(force_reprocess),
                now,
            ],
        )
        .map_err(db_error)?;
        enqueued += 1;
    }

    tx.commit().map_err(db_error)?;
    Ok(enqueued)
}

pub fn enqueue_unanalyzed_games(
    path: &Path,
    profile_name: &str,
    options: Options,
    limit: usize,
) -> AppResult<usize> {
    let conn = connect(path)?;
    let capped = limit.clamp(1, 500) as i64;
    let mut stmt = conn
        .prepare(
            "SELECT g.id
             FROM games g
             LEFT JOIN game_analyses ga ON ga.game_id = g.id AND ga.status = 'completed' AND ga.algo_version = ?1
             WHERE ga.id IS NULL
             ORDER BY COALESCE(g.played_at_ms, 0) DESC, g.id DESC
             LIMIT ?2",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![ANALYSIS_ALGO_VERSION, capped], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(db_error)?;
    let mut ids = Vec::new();
    for id in rows {
        ids.push(id.map_err(db_error)?);
    }
    drop(stmt);
    drop(conn);
    enqueue_games(path, &ids, profile_name, options, false, 0)
}

pub fn list_queue_jobs(path: &Path, limit: usize) -> AppResult<Vec<AnalysisQueueJob>> {
    let conn = connect(path)?;
    let mut stmt = conn
        .prepare(
            "SELECT q.id, q.game_id, g.white, g.black, g.played_on, q.profile_name,
                    q.options_json, q.priority_score, q.status, q.current_ply, q.total_plies,
                    q.force_reprocess, q.error_message, q.created_at_ms, q.updated_at_ms
             FROM analysis_queue_jobs q
             JOIN games g ON g.id = q.game_id
             ORDER BY
               CASE q.status
                 WHEN 'running' THEN 0
                 WHEN 'queued' THEN 1
                 WHEN 'paused' THEN 2
                 ELSE 3
               END ASC,
               q.priority_score DESC,
               q.id DESC
             LIMIT ?1",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![limit.clamp(1, 200) as i64], |row| {
            let options_json: String = row.get(6)?;
            let options: Options = serde_json::from_str(&options_json).unwrap_or(Options {
                depth: 16,
                time_ms: 4000,
                nodes: None,
                multi_pv: 3,
                threads: 1,
                hash_mb: 64,
            });
            Ok(AnalysisQueueJob {
                id: row.get(0)?,
                game_id: row.get(1)?,
                white: row.get(2)?,
                black: row.get(3)?,
                played_on: row.get(4)?,
                profile_name: row.get(5)?,
                options,
                priority_score: row.get(7)?,
                status: row.get(8)?,
                current_ply: row.get::<_, i64>(9)? as usize,
                total_plies: row.get::<_, i64>(10)? as usize,
                force_reprocess: row.get::<_, i64>(11)? != 0,
                error_message: row.get(12)?,
                created_at_ms: row.get(13)?,
                updated_at_ms: row.get(14)?,
            })
        })
        .map_err(db_error)?;
    let mut out = Vec::new();
    for entry in rows {
        out.push(entry.map_err(db_error)?);
    }
    Ok(out)
}

pub fn claim_next_queued_job(path: &Path) -> AppResult<Option<AnalysisQueueJob>> {
    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let next_id: Option<i64> = tx
        .query_row(
            "SELECT id FROM analysis_queue_jobs
             WHERE status = 'queued'
             ORDER BY priority_score DESC, id ASC
             LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let Some(job_id) = next_id else {
        return Ok(None);
    };
    tx.execute(
        "UPDATE analysis_queue_jobs SET status = 'running', updated_at_ms = ?1 WHERE id = ?2",
        params![now_ms(), job_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)?;

    let jobs = list_queue_jobs(path, 200)?;
    Ok(jobs.into_iter().find(|j| j.id == job_id))
}

pub fn update_job_progress(
    path: &Path,
    job_id: i64,
    current_ply: usize,
    total_plies: usize,
) -> AppResult<()> {
    connect(path)?
        .execute(
            "UPDATE analysis_queue_jobs
             SET current_ply = ?1, total_plies = ?2, updated_at_ms = ?3
             WHERE id = ?4",
            params![current_ply as i64, total_plies as i64, now_ms(), job_id],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn set_job_status(
    path: &Path,
    job_id: i64,
    status: &str,
    error_message: &str,
) -> AppResult<()> {
    connect(path)?
        .execute(
            "UPDATE analysis_queue_jobs
             SET status = ?1, error_message = ?2, updated_at_ms = ?3
             WHERE id = ?4",
            params![status, error_message, now_ms(), job_id],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn pause_active_jobs(path: &Path) -> AppResult<usize> {
    let count = connect(path)?
        .execute(
            "UPDATE analysis_queue_jobs
             SET status = 'paused', updated_at_ms = ?1
             WHERE status IN ('queued', 'running')",
            params![now_ms()],
        )
        .map_err(db_error)?;
    Ok(count)
}

pub fn resume_paused_jobs(path: &Path) -> AppResult<usize> {
    let count = connect(path)?
        .execute(
            "UPDATE analysis_queue_jobs
             SET status = 'queued', updated_at_ms = ?1
             WHERE status = 'paused'",
            params![now_ms()],
        )
        .map_err(db_error)?;
    Ok(count)
}

pub fn cancel_job(path: &Path, job_id: i64) -> AppResult<()> {
    connect(path)?
        .execute(
            "UPDATE analysis_queue_jobs
             SET status = 'cancelled', updated_at_ms = ?1
             WHERE id = ?2 AND status IN ('queued', 'running', 'paused')",
            params![now_ms(), job_id],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn cancel_all_pending_jobs(path: &Path) -> AppResult<usize> {
    let count = connect(path)?
        .execute(
            "UPDATE analysis_queue_jobs
             SET status = 'cancelled', updated_at_ms = ?1
             WHERE status IN ('queued', 'running', 'paused')",
            params![now_ms()],
        )
        .map_err(db_error)?;
    Ok(count)
}

pub fn clear_finished_jobs(path: &Path) -> AppResult<usize> {
    let count = connect(path)?
        .execute(
            "DELETE FROM analysis_queue_jobs
             WHERE status IN ('completed', 'cancelled', 'failed')",
            [],
        )
        .map_err(db_error)?;
    Ok(count)
}

pub fn load_game_pgn_for_analysis(path: &Path, game_id: i64) -> AppResult<String> {
    connect(path)?
        .query_row(
            "SELECT pgn FROM games WHERE id = ?1",
            params![game_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| "Partida não encontrada no banco local.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_key_changes_with_history_halfmove_engine_nnue_and_budget() {
        let base_opts = Options {
            depth: 16,
            time_ms: 4000,
            nodes: None,
            multi_pv: 3,
            threads: 2,
            hash_mb: 64,
        };
        let base_budget = AnalysisBudget::from_options("Padrão", base_opts);
        let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -";

        let (k1, _, _) = compute_cache_key(&CacheKeyInput {
            position_fen: fen,
            halfmove_clock: 0,
            history_fingerprint: "fp_a",
            engine_name: "Stockfish 19",
            nnue_network: "nn-1.nnue",
            options: base_opts,
            budget: &base_budget,
            algo_version: ANALYSIS_ALGO_VERSION,
        });
        let (k_halfmove, _, _) = compute_cache_key(&CacheKeyInput {
            position_fen: fen,
            halfmove_clock: 48,
            history_fingerprint: "fp_a",
            engine_name: "Stockfish 19",
            nnue_network: "nn-1.nnue",
            options: base_opts,
            budget: &base_budget,
            algo_version: ANALYSIS_ALGO_VERSION,
        });
        let (k_hist, _, _) = compute_cache_key(&CacheKeyInput {
            position_fen: fen,
            halfmove_clock: 0,
            history_fingerprint: "fp_b",
            engine_name: "Stockfish 19",
            nnue_network: "nn-1.nnue",
            options: base_opts,
            budget: &base_budget,
            algo_version: ANALYSIS_ALGO_VERSION,
        });
        let (k_nnue, _, _) = compute_cache_key(&CacheKeyInput {
            position_fen: fen,
            halfmove_clock: 0,
            history_fingerprint: "fp_a",
            engine_name: "Stockfish 19",
            nnue_network: "nn-2.nnue",
            options: base_opts,
            budget: &base_budget,
            algo_version: ANALYSIS_ALGO_VERSION,
        });
        let (k_algo, _, _) = compute_cache_key(&CacheKeyInput {
            position_fen: fen,
            halfmove_clock: 0,
            history_fingerprint: "fp_a",
            engine_name: "Stockfish 19",
            nnue_network: "nn-1.nnue",
            options: base_opts,
            budget: &base_budget,
            algo_version: "cf-eval-v2",
        });

        assert_ne!(k1, k_halfmove);
        assert_ne!(k1, k_hist);
        assert_ne!(k1, k_nnue);
        assert_ne!(k1, k_algo);
    }
}
