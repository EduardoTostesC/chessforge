use cozy_chess::{util::parse_uci_move, Color};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

use crate::{
    analysis::{
        cache::now_ms,
        metrics::{score_for_player, win_percent_for_player, MoveAlternative},
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    engine::validate_fen,
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    book::opening_book,
    fsrs::{
        preview_intervals, schedule_review, FsrsCardState, FsrsIntervalPreview, FsrsRating,
        FsrsScheduleOutcome, SrsState, DEFAULT_DESIRED_RETENTION, FSRS_ALGO_VERSION,
    },
    repertoire::load_repertoire_tree,
};

const MS_PER_DAY: f64 = 86_400_000.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedMoveOption {
    pub move_uci: String,
    pub move_san: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SrsCard {
    pub id: i64,
    pub repertoire_id: Option<i64>,
    pub pos_key: String,
    pub fen: String,
    pub color: String,
    pub expected_moves: Vec<ExpectedMoveOption>,
    pub explanation: String,
    pub source_kind: String, // "repertoire" | "opening_error"
    pub source_game_id: Option<i64>,
    pub source_ply: Option<usize>,
    pub eco: String,
    pub opening_name: String,
    pub algo_version: String,
    pub state: SrsState,
    pub stability: f64,
    pub difficulty: f64,
    pub elapsed_days: f64,
    pub scheduled_days: f64,
    pub reps: u32,
    pub lapses: u32,
    pub last_review_ms: Option<i64>,
    pub due_ms: i64,
    pub is_due: bool,
    pub interval_preview: FsrsIntervalPreview,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SrsDeckSummary {
    pub total_cards: usize,
    pub due_now: usize,
    pub new_cards: usize,
    pub learning_cards: usize,
    pub review_cards: usize,
    pub opening_error_cards: usize,
    pub reviewed_today: usize,
    pub retention_rate_pct: Option<f64>,
    pub algo_version: String,
    pub cards: Vec<SrsCard>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitSrsReviewRequest {
    pub card_id: i64,
    pub played_move_uci: String,
    /// Classificação FSRS (1=Novamente, 2=Difícil, 3=Bom, 4=Fácil).
    pub rating: u8,
    #[serde(default)]
    pub response_time_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitSrsReviewResult {
    pub card_id: i64,
    pub correct: bool,
    pub matched_move_san: Option<String>,
    pub expected_moves: Vec<ExpectedMoveOption>,
    pub explanation: String,
    pub schedule: FsrsScheduleOutcome,
    pub next_due_ms: i64,
    pub algo_version: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SrsSyncCounts {
    pub repertoire_cards_synced: usize,
    pub opening_error_cards_synced: usize,
}

/// Sincroniza cartões FSRS-5 a partir de um repertório persistido:
/// para cada nó onde é a vez da cor do repertório, agrupa TODOS os lances preferidos/alternativos
/// equivalentes em `expected_moves_json`, preservando histórico FSRS já existente.
pub fn sync_repertoire_srs_cards(path: &Path, repertoire_id: i64) -> AppResult<usize> {
    let tree = load_repertoire_tree(path, repertoire_id)?;
    let target_color = if tree.repertoire.color == "white" {
        Color::White
    } else {
        Color::Black
    };
    let nodes_by_key: BTreeMap<&str, _> =
        tree.nodes.iter().map(|n| (n.pos_key.as_str(), n)).collect();

    let mut edges_by_parent: BTreeMap<&str, Vec<_>> = BTreeMap::new();
    for edge in &tree.edges {
        edges_by_parent
            .entry(edge.parent_pos_key.as_str())
            .or_default()
            .push(edge);
    }

    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();
    let book = opening_book();
    let mut synced = 0usize;

    for (parent_key, edges) in edges_by_parent {
        let Some(node) = nodes_by_key.get(parent_key) else {
            continue;
        };
        let Ok(board) = validate_fen(&node.fen) else {
            continue;
        };
        if board.side_to_move() != target_color {
            continue;
        }
        // Usa lances marcados como preferidos; se nenhum estiver marcado, aceita a linha principal.
        let mut chosen: Vec<_> = edges.iter().filter(|e| e.is_preferred).copied().collect();
        if chosen.is_empty() {
            if let Some(main) = edges.first() {
                chosen.push(*main);
            }
        }
        if chosen.is_empty() {
            continue;
        }

        let expected: Vec<ExpectedMoveOption> = chosen
            .iter()
            .map(|e| ExpectedMoveOption {
                move_uci: e.move_uci.clone(),
                move_san: e.move_san.clone(),
                note: e.comment.clone(),
            })
            .collect();
        let expected_json = serde_json::to_string(&expected)
            .map_err(|e| format!("Falha ao serializar lances esperados: {e}"))?;

        let opening_entry = book.lookup_by_pos_key(parent_key);
        let eco = if !node.eco.is_empty() {
            node.eco.clone()
        } else {
            opening_entry.map(|e| e.eco.clone()).unwrap_or_default()
        };
        let opening_name = if !node.opening_name.is_empty() {
            node.opening_name.clone()
        } else {
            opening_entry
                .map(|e| e.full_name.clone())
                .unwrap_or_else(|| tree.repertoire.name.clone())
        };

        let explanation = if !node.comment.is_empty() {
            node.comment.clone()
        } else if let Some(first_comment) = chosen.iter().find(|e| !e.comment.is_empty()) {
            first_comment.comment.clone()
        } else {
            let moves_list = expected
                .iter()
                .map(|m| m.move_san.as_str())
                .collect::<Vec<_>>()
                .join(" ou ");
            format!(
                "Linha do repertório \"{}\": responda com {moves_list}.",
                tree.repertoire.name
            )
        };

        tx.execute(
            "INSERT INTO srs_cards (
                repertoire_id, pos_key, fen, color, expected_moves_json, explanation,
                source_kind, source_game_id, source_ply, eco, opening_name,
                algo_version, state, stability, difficulty, elapsed_days, scheduled_days,
                reps, lapses, last_review_ms, due_ms, created_at_ms, updated_at_ms
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                'repertoire', NULL, NULL, ?7, ?8,
                ?9, 'new', 0.0, 0.0, 0.0, 0.0,
                0, 0, NULL, ?10, ?10, ?10
             )
             ON CONFLICT(source_kind, repertoire_id, pos_key, color) DO UPDATE SET
                fen = excluded.fen,
                expected_moves_json = excluded.expected_moves_json,
                explanation = excluded.explanation,
                eco = excluded.eco,
                opening_name = excluded.opening_name,
                updated_at_ms = excluded.updated_at_ms",
            params![
                repertoire_id,
                parent_key,
                node.fen,
                tree.repertoire.color,
                expected_json,
                explanation,
                eco,
                opening_name,
                FSRS_ALGO_VERSION,
                now,
            ],
        )
        .map_err(db_error)?;
        synced += 1;
    }

    tx.commit().map_err(db_error)?;
    Ok(synced)
}

/// Integra erros reais de abertura detectados nas partidas do jogador diretamente à fila FSRS-5.
/// Aceita alternativas equivalentes da engine (dentro de 1,5% de perda de probabilidade esperada).
pub fn sync_opening_error_srs_cards(path: &Path, profile_id: Option<i64>) -> AppResult<usize> {
    let mut conn = connect(path)?;
    let mut sql = String::from(
        "SELECT gop.pos_key, gma.fen_before, mdt.side, gma.move_san,
                gma.best_move_uci, gma.alternatives_json,
                COALESCE(NULLIF(goi.eco, ''), g.eco),
                COALESCE(NULLIF(goi.full_name, ''), g.opening_name),
                COUNT(*) AS err_cnt,
                AVG(COALESCE(gma.win_pct_loss, 0.0)) AS avg_wl,
                MAX(g.id) AS sample_gid,
                MAX(gma.ply) AS sample_ply
         FROM move_diagnostic_tags mdt
         JOIN games g ON g.id = mdt.game_id
         JOIN game_analyses ga ON ga.id = mdt.analysis_id
         JOIN game_move_analyses gma ON gma.analysis_id = ga.id AND gma.ply = mdt.ply
         JOIN game_opening_positions gop ON gop.game_id = g.id AND gop.ply = mdt.ply
         LEFT JOIN game_opening_index goi ON goi.game_id = g.id
         WHERE (mdt.phase = 'opening' OR mdt.pattern = 'opening_error')
           AND g.ownership = 'personal'
           AND gma.budget_comparable = 1
           AND (g.player_color IS NULL OR mdt.side = g.player_color)",
    );
    let mut qparams: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(pid) = profile_id {
        qparams.push(pid.into());
        sql.push_str(&format!(" AND g.profile_id = ?{}", qparams.len()));
    }
    sql.push_str(
        " GROUP BY gop.pos_key, mdt.side
          HAVING err_cnt >= 1 AND avg_wl >= 10.0
          ORDER BY err_cnt DESC, avg_wl DESC
          LIMIT 40",
    );

    struct ErrorCandidate {
        pos_key: String,
        fen_before: String,
        side: String,
        played_san: String,
        best_move_uci: Option<String>,
        alternatives_json: String,
        eco: String,
        opening_name: String,
        err_cnt: usize,
        avg_wl: f64,
        sample_gid: i64,
        sample_ply: usize,
    }

    let candidates: Vec<ErrorCandidate> = {
        let mut stmt = conn.prepare(&sql).map_err(db_error)?;
        let iter = stmt
            .query_map(rusqlite::params_from_iter(qparams.iter()), |row| {
                Ok(ErrorCandidate {
                    pos_key: row.get(0)?,
                    fen_before: row.get(1)?,
                    side: row.get(2)?,
                    played_san: row.get(3)?,
                    best_move_uci: row.get(4)?,
                    alternatives_json: row.get(5)?,
                    eco: row.get(6)?,
                    opening_name: row.get(7)?,
                    err_cnt: row.get::<_, i64>(8)? as usize,
                    avg_wl: row.get(9)?,
                    sample_gid: row.get(10)?,
                    sample_ply: row.get::<_, i64>(11)? as usize,
                })
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    if candidates.is_empty() {
        return Ok(0);
    }

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();
    let mut synced = 0usize;

    for cand in candidates {
        let Ok(board) = validate_fen(&cand.fen_before) else {
            continue;
        };
        let mover_is_white = cand.side == "white";
        let alts: Vec<MoveAlternative> =
            serde_json::from_str(&cand.alternatives_json).unwrap_or_default();

        // Coleta a melhor jogada + alternativas equivalentes dentro de 1.5% de probabilidade esperada.
        let mut expected = Vec::new();
        if let Some(top) = alts.first() {
            let top_win =
                win_percent_for_player(score_for_player(top.white_score, mover_is_white), true);
            for alt in &alts {
                let alt_win =
                    win_percent_for_player(score_for_player(alt.white_score, mover_is_white), true);
                if (top_win - alt_win).max(0.0) <= 1.5 {
                    if let Ok(mv) = parse_uci_move(&board, &alt.move_uci) {
                        if board.is_legal(mv) {
                            let canonical_uci = move_to_standard_uci(&board, mv);
                            let san = move_to_san(&board, mv);
                            if !expected
                                .iter()
                                .any(|e: &ExpectedMoveOption| e.move_uci == canonical_uci)
                            {
                                expected.push(ExpectedMoveOption {
                                    move_uci: canonical_uci,
                                    move_san: san,
                                    note: alt.pv_san.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }
        if expected.is_empty() {
            if let Some(best_uci) = &cand.best_move_uci {
                if let Ok(mv) = parse_uci_move(&board, best_uci) {
                    if board.is_legal(mv) {
                        expected.push(ExpectedMoveOption {
                            move_uci: move_to_standard_uci(&board, mv),
                            move_san: move_to_san(&board, mv),
                            note: String::new(),
                        });
                    }
                }
            }
        }
        if expected.is_empty() {
            continue;
        }

        let expected_json = serde_json::to_string(&expected)
            .map_err(|e| format!("Falha ao serializar alternativas equivalentes: {e}"))?;
        let alt_names = expected
            .iter()
            .map(|m| m.move_san.as_str())
            .collect::<Vec<_>>()
            .join(" ou ");
        let opening_label = if !cand.opening_name.is_empty() {
            format!("{} ({})", cand.opening_name, cand.eco)
        } else {
            "abertura".into()
        };
        let explanation = format!(
            "Erro real em {opening_label} ({} {}, perda média {:.1}%): o lance {} apresentou falha. Alternativas recomendadas: {alt_names}.",
            cand.err_cnt,
            if cand.err_cnt == 1 { "ocorrência" } else { "ocorrências" },
            cand.avg_wl,
            cand.played_san
        );

        let existing_id: Option<i64> = tx
            .query_row(
                "SELECT id FROM srs_cards
                 WHERE source_kind = 'opening_error' AND pos_key = ?1 AND color = ?2",
                params![cand.pos_key, cand.side],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;

        if let Some(card_id) = existing_id {
            tx.execute(
                "UPDATE srs_cards
                 SET expected_moves_json = ?1, explanation = ?2, eco = ?3, opening_name = ?4,
                     source_game_id = ?5, source_ply = ?6, updated_at_ms = ?7
                 WHERE id = ?8",
                params![
                    expected_json,
                    explanation,
                    cand.eco,
                    cand.opening_name,
                    cand.sample_gid,
                    cand.sample_ply as i64,
                    now,
                    card_id,
                ],
            )
            .map_err(db_error)?;
        } else {
            tx.execute(
                "INSERT INTO srs_cards (
                    repertoire_id, pos_key, fen, color, expected_moves_json, explanation,
                    source_kind, source_game_id, source_ply, eco, opening_name,
                    algo_version, state, stability, difficulty, elapsed_days, scheduled_days,
                    reps, lapses, last_review_ms, due_ms, created_at_ms, updated_at_ms
                 ) VALUES (
                    NULL, ?1, ?2, ?3, ?4, ?5,
                    'opening_error', ?6, ?7, ?8, ?9,
                    ?10, 'new', 0.0, 0.0, 0.0, 0.0,
                    0, 0, NULL, ?11, ?11, ?11
                 )",
                params![
                    cand.pos_key,
                    cand.fen_before,
                    cand.side,
                    expected_json,
                    explanation,
                    cand.sample_gid,
                    cand.sample_ply as i64,
                    cand.eco,
                    cand.opening_name,
                    FSRS_ALGO_VERSION,
                    now,
                ],
            )
            .map_err(db_error)?;
        }
        synced += 1;
    }

    tx.commit().map_err(db_error)?;
    Ok(synced)
}

pub fn list_srs_deck(
    path: &Path,
    repertoire_id: Option<i64>,
    source_kind: Option<&str>,
    include_upcoming: bool,
) -> AppResult<SrsDeckSummary> {
    let conn = connect(path)?;
    let now = now_ms();

    let mut sql = String::from(
        "SELECT id, repertoire_id, pos_key, fen, color, expected_moves_json, explanation,
                source_kind, source_game_id, source_ply, eco, opening_name,
                algo_version, state, stability, difficulty, elapsed_days, scheduled_days,
                reps, lapses, last_review_ms, due_ms
         FROM srs_cards
         WHERE 1 = 1",
    );
    let mut qparams: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(rid) = repertoire_id {
        qparams.push(rid.into());
        sql.push_str(&format!(
            " AND (repertoire_id = ?{} OR source_kind = 'opening_error')",
            qparams.len()
        ));
    }
    if let Some(kind) = source_kind.filter(|k| matches!(*k, "repertoire" | "opening_error")) {
        qparams.push(kind.to_owned().into());
        sql.push_str(&format!(" AND source_kind = ?{}", qparams.len()));
    }
    sql.push_str(" ORDER BY due_ms ASC, id ASC");

    let mut stmt = conn.prepare(&sql).map_err(db_error)?;
    let all_cards: Vec<SrsCard> = stmt
        .query_map(rusqlite::params_from_iter(qparams.iter()), |row| {
            let expected_json: String = row.get(5)?;
            let state_str: String = row.get(13)?;
            let state = SrsState::from_db(&state_str);
            let stability: f64 = row.get(14)?;
            let difficulty: f64 = row.get(15)?;
            let reps = row.get::<_, i64>(18)? as u32;
            let lapses = row.get::<_, i64>(19)? as u32;
            let last_review_ms: Option<i64> = row.get(20)?;
            let due_ms: i64 = row.get(21)?;
            let elapsed_now = last_review_ms
                .map(|last| ((now - last).max(0) as f64) / MS_PER_DAY)
                .unwrap_or(0.0);
            let preview = preview_intervals(
                FsrsCardState {
                    state,
                    stability,
                    difficulty,
                    reps,
                    lapses,
                },
                elapsed_now,
            );
            Ok(SrsCard {
                id: row.get(0)?,
                repertoire_id: row.get(1)?,
                pos_key: row.get(2)?,
                fen: row.get(3)?,
                color: row.get(4)?,
                expected_moves: serde_json::from_str(&expected_json).unwrap_or_default(),
                explanation: row.get(6)?,
                source_kind: row.get(7)?,
                source_game_id: row.get(8)?,
                source_ply: row.get::<_, Option<i64>>(9)?.map(|v| v as usize),
                eco: row.get(10)?,
                opening_name: row.get(11)?,
                algo_version: row.get(12)?,
                state,
                stability,
                difficulty,
                elapsed_days: row.get(16)?,
                scheduled_days: row.get(17)?,
                reps,
                lapses,
                last_review_ms,
                due_ms,
                is_due: due_ms <= now,
                interval_preview: preview,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let total_cards = all_cards.len();
    let due_now = all_cards.iter().filter(|c| c.is_due).count();
    let new_cards = all_cards
        .iter()
        .filter(|c| c.state == SrsState::New)
        .count();
    let learning_cards = all_cards
        .iter()
        .filter(|c| matches!(c.state, SrsState::Learning | SrsState::Relearning))
        .count();
    let review_cards = all_cards
        .iter()
        .filter(|c| c.state == SrsState::Review)
        .count();
    let opening_error_cards = all_cards
        .iter()
        .filter(|c| c.source_kind == "opening_error")
        .count();

    let day_ago = now - (MS_PER_DAY as i64);
    let reviewed_today: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM srs_review_logs WHERE reviewed_at_ms >= ?1",
            params![day_ago],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize;
    let (total_logs, correct_logs): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(correct), 0) FROM srs_review_logs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap_or((0, 0));
    let retention_rate_pct = if total_logs > 0 {
        Some(((correct_logs as f64 / total_logs as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    let cards = if include_upcoming {
        all_cards.into_iter().take(60).collect()
    } else {
        all_cards
            .into_iter()
            .filter(|c| c.is_due)
            .take(60)
            .collect()
    };

    Ok(SrsDeckSummary {
        total_cards,
        due_now,
        new_cards,
        learning_cards,
        review_cards,
        opening_error_cards,
        reviewed_today,
        retention_rate_pct,
        algo_version: FSRS_ALGO_VERSION.to_owned(),
        cards,
    })
}

/// Valida o lance do usuário contra as alternativas previstas/equivalentes do cartão,
/// aplica o agendamento FSRS-5 e persiste o log completo em `srs_review_logs`.
pub fn submit_srs_review(
    path: &Path,
    req: SubmitSrsReviewRequest,
) -> AppResult<SubmitSrsReviewResult> {
    let rating = FsrsRating::from_u8(req.rating)
        .ok_or("Classificação FSRS inválida (use 1=Novamente, 2=Difícil, 3=Bom, 4=Fácil).")?;

    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let row: (
        String,
        String,
        String,
        String,
        f64,
        f64,
        i64,
        i64,
        Option<i64>,
    ) = tx
        .query_row(
            "SELECT fen, expected_moves_json, explanation, state, stability, difficulty, reps, lapses, last_review_ms
             FROM srs_cards WHERE id = ?1",
            params![req.card_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?
        .ok_or("Cartão de revisão não encontrado.")?;

    let (fen, expected_json, explanation, state_str, stability, difficulty, reps, lapses, last_rev) =
        row;
    let board = validate_fen(&fen)?;
    let played_mv = parse_uci_move(&board, req.played_move_uci.trim())
        .map_err(|_| "Lance UCI inválido na revisão ativa.")?;
    if !board.is_legal(played_mv) {
        return Err("O lance informado é ilegal nesta posição.".into());
    }
    let canonical_played = move_to_standard_uci(&board, played_mv);

    let expected_moves: Vec<ExpectedMoveOption> =
        serde_json::from_str(&expected_json).unwrap_or_default();
    let matched = expected_moves
        .iter()
        .find(|m| m.move_uci.eq_ignore_ascii_case(&canonical_played));
    let correct = matched.is_some();

    // Se o usuário errou o lance, o agendamento FSRS aplica no máximo `Again` (1) para reforço real.
    let effective_rating = if correct { rating } else { FsrsRating::Again };

    let now = now_ms();
    let elapsed_days = last_rev
        .map(|last| ((now - last).max(0) as f64) / MS_PER_DAY)
        .unwrap_or(0.0);
    let state_before = SrsState::from_db(&state_str);
    let schedule = schedule_review(
        FsrsCardState {
            state: state_before,
            stability,
            difficulty,
            reps: reps as u32,
            lapses: lapses as u32,
        },
        effective_rating,
        elapsed_days,
        DEFAULT_DESIRED_RETENTION,
    );
    let next_due_ms = now + (schedule.scheduled_days * MS_PER_DAY).round() as i64;

    tx.execute(
        "UPDATE srs_cards
         SET state = ?1, stability = ?2, difficulty = ?3, elapsed_days = ?4,
             scheduled_days = ?5, reps = ?6, lapses = ?7, last_review_ms = ?8,
             due_ms = ?9, algo_version = ?10, updated_at_ms = ?8
         WHERE id = ?11",
        params![
            schedule.state.as_str(),
            schedule.stability,
            schedule.difficulty,
            elapsed_days,
            schedule.scheduled_days,
            i64::from(schedule.reps),
            i64::from(schedule.lapses),
            now,
            next_due_ms,
            FSRS_ALGO_VERSION,
            req.card_id,
        ],
    )
    .map_err(db_error)?;

    tx.execute(
        "INSERT INTO srs_review_logs (
            card_id, rating, played_move_uci, correct, response_time_ms,
            state_before, stability_before, difficulty_before,
            stability_after, difficulty_after, scheduled_days, algo_version, reviewed_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            req.card_id,
            i64::from(effective_rating.as_u8()),
            canonical_played,
            i64::from(correct),
            req.response_time_ms as i64,
            state_before.as_str(),
            stability,
            difficulty,
            schedule.stability,
            schedule.difficulty,
            schedule.scheduled_days,
            FSRS_ALGO_VERSION,
            now,
        ],
    )
    .map_err(db_error)?;

    tx.commit().map_err(db_error)?;

    Ok(SubmitSrsReviewResult {
        card_id: req.card_id,
        correct,
        matched_move_san: matched.map(|m| m.move_san.clone()),
        expected_moves,
        explanation,
        schedule,
        next_due_ms,
        algo_version: FSRS_ALGO_VERSION.to_owned(),
    })
}
