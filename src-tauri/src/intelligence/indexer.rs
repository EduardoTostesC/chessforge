use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

use crate::{
    analysis::{
        cache::{load_game_analysis, now_ms, GameAnalysisDetail},
        metrics::{score_for_player, MoveClassification},
    },
    engine::Score,
    persistence::{connect, db_error},
    AppResult,
};

use super::classifier::{
    classify_ply_diagnostics, count_opportunities_by_pattern, INTEL_ALGO_VERSION,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameOpportunitiesPayload {
    pub white: BTreeMap<String, u32>,
    pub black: BTreeMap<String, u32>,
    pub white_phase_moves: BTreeMap<String, u32>,
    pub black_phase_moves: BTreeMap<String, u32>,
}

/// Extrai e persiste os diagnósticos verificáveis (`move_diagnostic_tags` e `game_intelligence_index`)
/// para uma partida já analisada.
pub fn index_game_analysis(path: &Path, detail: &GameAnalysisDetail) -> AppResult<()> {
    let mut conn = connect(path)?;
    let (initial_time_sec, increment_sec): (Option<i64>, Option<i64>) = conn
        .query_row(
            "SELECT initial_time_sec, increment_sec FROM games WHERE id = ?1",
            params![detail.game_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or((None, None));

    let mut classified = Vec::with_capacity(detail.moves.len());
    let mut white_reached_winning = false;
    let mut black_reached_winning = false;
    let mut white_reached_inferior = false;
    let mut black_reached_inferior = false;

    for (idx, mv) in detail.moves.iter().enumerate() {
        // Verifica marcos objetivos de vantagem decisiva (>= +250 cp ou >= 80% win%) e inferioridade (<= -250 cp ou <= 20%).
        if mv.budget_comparable && mv.classification != MoveClassification::Incomplete {
            if let Some(ev) = &mv.eval_after {
                let w_score = score_for_player(ev.white_score, true);
                let b_score = score_for_player(ev.white_score, false);
                if is_clear_winning(w_score) {
                    white_reached_winning = true;
                }
                if is_clear_winning(b_score) {
                    black_reached_winning = true;
                }
                if is_clear_inferior(w_score) {
                    white_reached_inferior = true;
                }
                if is_clear_inferior(b_score) {
                    black_reached_inferior = true;
                }
            }
        }

        // A refutação adversária após o lance `mv` está nas alternativas da posição seguinte (`detail.moves[idx + 1]`).
        let refutation_pv: Vec<String> = detail
            .moves
            .get(idx + 1)
            .and_then(|next| {
                next.alternatives
                    .first()
                    .map(|a| a.pv_uci.clone())
                    .or_else(|| next.best_move_uci.as_ref().map(|u| vec![u.clone()]))
            })
            .unwrap_or_default();

        if let Some(c) =
            classify_ply_diagnostics(mv, &refutation_pv, initial_time_sec, increment_sec)
        {
            classified.push((mv, c));
        }
    }

    let only_classified: Vec<_> = classified.iter().map(|(_, c)| c.clone()).collect();
    let mut white_phase_moves = BTreeMap::new();
    let mut black_phase_moves = BTreeMap::new();
    for item in &only_classified {
        let target = if item.side == "white" {
            &mut white_phase_moves
        } else {
            &mut black_phase_moves
        };
        *target.entry(item.phase.as_str().to_owned()).or_insert(0) += 1;
    }

    let opps = GameOpportunitiesPayload {
        white: count_opportunities_by_pattern(&only_classified, "white"),
        black: count_opportunities_by_pattern(&only_classified, "black"),
        white_phase_moves,
        black_phase_moves,
    };
    let opps_json = serde_json::to_string(&opps)
        .map_err(|e| format!("Falha ao serializar oportunidades de diagnóstico: {e}"))?;

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();

    tx.execute(
        "DELETE FROM move_diagnostic_tags WHERE analysis_id = ?1",
        params![detail.id],
    )
    .map_err(db_error)?;
    tx.execute(
        "INSERT INTO game_intelligence_index (
            analysis_id, game_id, intel_version,
            white_reached_winning, black_reached_winning,
            white_reached_inferior, black_reached_inferior,
            opportunities_json, indexed_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(analysis_id) DO UPDATE SET
            intel_version = excluded.intel_version,
            white_reached_winning = excluded.white_reached_winning,
            black_reached_winning = excluded.black_reached_winning,
            white_reached_inferior = excluded.white_reached_inferior,
            black_reached_inferior = excluded.black_reached_inferior,
            opportunities_json = excluded.opportunities_json,
            indexed_at_ms = excluded.indexed_at_ms",
        params![
            detail.id,
            detail.game_id,
            INTEL_ALGO_VERSION,
            i64::from(white_reached_winning),
            i64::from(black_reached_winning),
            i64::from(white_reached_inferior),
            i64::from(black_reached_inferior),
            opps_json,
            now,
        ],
    )
    .map_err(db_error)?;

    {
        let mut stmt = tx
            .prepare(
                "INSERT INTO move_diagnostic_tags (
                    analysis_id, game_id, ply, side, phase, pattern,
                    confidence, win_pct_loss, cpl, evidence, under_time_pressure, intel_version
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )
            .map_err(db_error)?;

        for (mv, item) in &classified {
            for tag in &item.tags {
                stmt.execute(params![
                    detail.id,
                    detail.game_id,
                    mv.ply as i64,
                    item.side,
                    item.phase.as_str(),
                    tag.pattern.as_str(),
                    tag.confidence,
                    mv.win_pct_loss.unwrap_or(0.0),
                    mv.cpl,
                    tag.evidence,
                    i64::from(item.under_time_pressure),
                    INTEL_ALGO_VERSION,
                ])
                .map_err(db_error)?;
            }
        }
    }

    tx.commit().map_err(db_error)?;
    Ok(())
}

/// Garante que todas as partidas analisadas compatíveis (v7+) que ainda não foram indexadas
/// na versão `cf-intel-v1` sejam indexadas automaticamente antes da agregação.
pub fn ensure_all_analyzed_games_indexed(path: &Path) -> AppResult<usize> {
    let conn = connect(path)?;
    let mut stmt = conn
        .prepare(
            "SELECT ga.game_id
             FROM game_analyses ga
             LEFT JOIN game_intelligence_index gi
               ON gi.analysis_id = ga.id AND gi.intel_version = ?1
             WHERE ga.status IN ('completed', 'partial')
               AND gi.analysis_id IS NULL
             ORDER BY ga.updated_at_ms DESC
             LIMIT 250",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![INTEL_ALGO_VERSION], |row| row.get::<_, i64>(0))
        .map_err(db_error)?;
    let mut pending_game_ids = Vec::new();
    for id in rows {
        pending_game_ids.push(id.map_err(db_error)?);
    }
    drop(stmt);
    drop(conn);

    let mut indexed = 0usize;
    for game_id in pending_game_ids {
        if let Some(detail) = load_game_analysis(path, game_id)? {
            index_game_analysis(path, &detail)?;
            indexed += 1;
        }
    }
    Ok(indexed)
}

fn is_clear_winning(score: Score) -> bool {
    match score {
        Score::Mate(m) => m > 0,
        Score::Cp(cp) => cp >= 250,
    }
}

fn is_clear_inferior(score: Score) -> bool {
    match score {
        Score::Mate(m) => m < 0,
        Score::Cp(cp) => cp <= -250,
    }
}
