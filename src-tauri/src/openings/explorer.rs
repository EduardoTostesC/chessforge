use rusqlite::{params, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{parse_pgn_mainline, STANDARD_START_FEN},
    },
    engine::validate_fen,
    intelligence::aggregator::{wilson_ci_95, RateWithCi},
    normalization::parse_date_filter_ms,
    persistence::{connect, db_error},
    AppResult,
};

use super::book::{opening_book, repertoire_pos_key, OpeningEntry, OPENINGS_INDEX_VERSION};

/// Profundidade máxima (em meios-lances) indexada por partida para o explorador de aberturas.
const MAX_OPENING_INDEX_PLIES: usize = 32;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningExplorerQuery {
    pub fen: String,
    pub repertoire_id: Option<i64>,
    pub profile_id: Option<i64>,
    /// `"personal"`, `"reference"` ou `"all"`.
    pub ownership: Option<String>,
    pub modality: Option<String>,
    pub platform: Option<String>,
    /// `"white"` ou `"black"`.
    pub player_color: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningContinuationStats {
    pub move_uci: String,
    pub move_san: String,
    pub next_pos_key: String,
    pub games: usize,
    pub share_pct: f64,
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    pub score_pct: f64,
    pub score_ci: RateWithCi,
    pub small_sample_warning: Option<String>,
    pub avg_opening_accuracy: Option<f64>,
    pub avg_win_loss: Option<f64>,
    pub avg_cpl: Option<f64>,
    pub avg_opponent_rating: Option<u32>,
    pub opponent_rating_note: Option<String>,
    pub is_in_repertoire: bool,
    pub is_repertoire_preferred: bool,
    pub is_deviation: bool,
    pub recurrent_errors: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerGameMatch {
    pub game_id: i64,
    pub white: String,
    pub black: String,
    pub white_elo: Option<u32>,
    pub black_elo: Option<u32>,
    pub result: String,
    pub played_on: String,
    pub modality: String,
    pub platform: String,
    pub ownership: String,
    pub player_color: Option<String>,
    pub eco: String,
    pub opening_name: String,
    pub move_played_san: String,
    pub ply_reached: usize,
    pub analysis_status: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningModalitySummary {
    pub modality: String,
    pub games: usize,
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    pub score_pct: f64,
    pub avg_opening_accuracy: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyAlternativeAlert {
    pub pos_key: String,
    pub fen: String,
    pub eco: String,
    pub opening_name: String,
    pub games: usize,
    pub error_count: usize,
    pub avg_win_loss: f64,
    pub reason: String,
    pub sample_game_id: i64,
    pub sample_ply: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningExplorerResult {
    pub pos_key: String,
    pub fen: String,
    pub opening: Option<OpeningEntry>,
    pub total_games: usize,
    pub analyzed_games: usize,
    pub small_sample_warning: Option<String>,
    pub cross_platform_warning: Option<String>,
    pub continuations: Vec<OpeningContinuationStats>,
    pub modality_breakdown: Vec<OpeningModalitySummary>,
    pub matching_games: Vec<ExplorerGameMatch>,
    pub reference_games: Vec<ExplorerGameMatch>,
    pub study_alerts: Vec<StudyAlternativeAlert>,
    pub repertoire_preferred_moves: Vec<String>,
}

/// Indexa incrementalmente partidas do catálogo em `game_opening_index` e `game_opening_positions`
/// utilizando `lichess-org/chess-openings` (por sequência e transposição posicional, sem depender
/// exclusivamente de tags `[ECO]` no PGN).
pub fn ensure_games_opening_indexed(path: &Path) -> AppResult<usize> {
    let conn = connect(path)?;
    let pending: Vec<(i64, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT g.id, g.pgn
                 FROM games g
                 LEFT JOIN game_opening_index goi
                   ON goi.game_id = g.id AND goi.openings_version = ?1
                 WHERE goi.game_id IS NULL
                 ORDER BY g.id DESC
                 LIMIT 400",
            )
            .map_err(db_error)?;
        let iter = stmt
            .query_map(params![OPENINGS_INDEX_VERSION], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };
    drop(conn);

    if pending.is_empty() {
        return Ok(0);
    }

    let book = opening_book();
    let now = now_ms();
    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let mut insert_idx = tx
        .prepare(
            "INSERT INTO game_opening_index (
                game_id, eco, opening_name, variation, subvariation, full_name,
                book_ply, matched_by_transposition, openings_version, indexed_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(game_id) DO UPDATE SET
                eco = excluded.eco,
                opening_name = excluded.opening_name,
                variation = excluded.variation,
                subvariation = excluded.subvariation,
                full_name = excluded.full_name,
                book_ply = excluded.book_ply,
                matched_by_transposition = excluded.matched_by_transposition,
                openings_version = excluded.openings_version,
                indexed_at_ms = excluded.indexed_at_ms",
        )
        .map_err(db_error)?;
    let mut delete_pos = tx
        .prepare("DELETE FROM game_opening_positions WHERE game_id = ?1")
        .map_err(db_error)?;
    let mut insert_pos = tx
        .prepare(
            "INSERT OR IGNORE INTO game_opening_positions (game_id, ply, pos_key, move_uci, move_san, next_pos_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .map_err(db_error)?;

    let mut indexed = 0usize;
    for (game_id, pgn) in pending {
        let Ok(parsed) = parse_pgn_mainline(&pgn) else {
            insert_idx
                .execute(params![
                    game_id,
                    "",
                    "",
                    "",
                    "",
                    "",
                    0i64,
                    0i64,
                    OPENINGS_INDEX_VERSION,
                    now
                ])
                .map_err(db_error)?;
            continue;
        };

        let matched = book.identify_from_uci(&parsed.root_fen, &parsed.uci_moves);
        let (eco, name, var, sub, full, book_ply, by_transp) = match matched {
            Some(m) => (
                m.eco,
                m.opening_name,
                m.variation,
                m.subvariation,
                m.full_name,
                m.book_ply as i64,
                i64::from(m.matched_by_transposition),
            ),
            None => (
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                0,
                0,
            ),
        };

        insert_idx
            .execute(params![
                game_id,
                eco,
                name,
                var,
                sub,
                full,
                book_ply,
                by_transp,
                OPENINGS_INDEX_VERSION,
                now
            ])
            .map_err(db_error)?;

        delete_pos.execute(params![game_id]).map_err(db_error)?;
        let mut board = validate_fen(&parsed.root_fen).unwrap_or_default();
        for p in parsed.plies.iter().take(MAX_OPENING_INDEX_PLIES) {
            let pos_key = repertoire_pos_key(&board);
            let Ok(mv) = cozy_chess::util::parse_uci_move(&board, &p.move_uci) else {
                break;
            };
            if !board.is_legal(mv) {
                break;
            }
            board.play_unchecked(mv);
            let next_pos_key = repertoire_pos_key(&board);
            insert_pos
                .execute(params![
                    game_id,
                    p.ply as i64,
                    pos_key,
                    p.move_uci,
                    p.move_san,
                    next_pos_key
                ])
                .map_err(db_error)?;
        }
        indexed += 1;
    }

    drop(insert_idx);
    drop(delete_pos);
    drop(insert_pos);
    tx.commit().map_err(db_error)?;
    Ok(indexed)
}

/// Explora uma posição (com reconhecimento automático de transposições via `repertoire_pos_key`)
/// sobre o banco local de partidas, integrando repertório, análises Stockfish e erros recorrentes.
pub fn explore_opening_position(
    path: &Path,
    query: &OpeningExplorerQuery,
) -> AppResult<OpeningExplorerResult> {
    ensure_games_opening_indexed(path)?;

    let fen = if query.fen.trim().is_empty() {
        STANDARD_START_FEN
    } else {
        query.fen.trim()
    };
    let board = validate_fen(fen)?;
    let pos_key = repertoire_pos_key(&board);
    let side_to_move_str = if board.side_to_move() == cozy_chess::Color::White {
        "white"
    } else {
        "black"
    };

    let book = opening_book();
    let opening = book.lookup_by_pos_key(&pos_key).cloned();

    let conn = connect(path)?;

    // Carrega lances do repertório nesta posição (se um repertório estiver selecionado).
    let mut rep_moves: HashMap<String, bool> = HashMap::new(); // move_uci -> is_preferred
    let mut rep_color: Option<String> = None;
    let mut rep_ref_game_ids: HashSet<i64> = HashSet::new();
    if let Some(rep_id) = query.repertoire_id {
        rep_color = conn
            .query_row(
                "SELECT color FROM repertoires WHERE id = ?1",
                params![rep_id],
                |row| row.get::<_, String>(0),
            )
            .ok();
        let mut stmt = conn
            .prepare(
                "SELECT move_uci, is_preferred FROM repertoire_edges
                 WHERE repertoire_id = ?1 AND parent_pos_key = ?2",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![rep_id, pos_key], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? != 0))
            })
            .map_err(db_error)?;
        for entry in rows {
            let (u, pref) = entry.map_err(db_error)?;
            rep_moves.insert(u, pref);
        }
        let mut rstmt = conn
            .prepare(
                "SELECT game_id FROM repertoire_reference_games
                 WHERE repertoire_id = ?1 AND pos_key = ?2",
            )
            .map_err(db_error)?;
        let rrows = rstmt
            .query_map(params![rep_id, pos_key], |row| row.get::<_, i64>(0))
            .map_err(db_error)?;
        for gid in rrows {
            rep_ref_game_ids.insert(gid.map_err(db_error)?);
        }
    }
    let repertoire_preferred_moves: Vec<String> = rep_moves
        .iter()
        .filter(|(_, &pref)| pref)
        .map(|(u, _)| u.clone())
        .collect();
    let is_repertoire_players_turn = rep_color.as_deref() == Some(side_to_move_str);

    // Consulta todas as ocorrências desta posição no banco local aplicando os filtros.
    let mut sql = String::from(
        "SELECT gop.game_id, gop.ply, gop.move_uci, gop.move_san, gop.next_pos_key,
                g.white, g.black, g.white_elo, g.black_elo, g.result, g.played_on,
                g.normalized_modality, g.ownership, g.player_color, g.analysis_status,
                COALESCE(NULLIF(goi.eco, ''), g.eco),
                COALESCE(NULLIF(goi.full_name, ''), g.opening_name),
                COALESCE((SELECT gs.platform FROM game_sources gs WHERE gs.game_id = g.id LIMIT 1), 'pgn'),
                gma.accuracy, gma.win_pct_loss, gma.cpl,
                (SELECT COUNT(*) FROM move_diagnostic_tags mdt
                 WHERE mdt.game_id = g.id AND mdt.ply = gop.ply)
         FROM game_opening_positions gop
         JOIN games g ON g.id = gop.game_id
         LEFT JOIN game_opening_index goi ON goi.game_id = g.id
         LEFT JOIN game_analyses ga ON ga.game_id = g.id AND ga.status IN ('completed', 'partial')
         LEFT JOIN game_move_analyses gma ON gma.analysis_id = ga.id AND gma.ply = gop.ply AND gma.budget_comparable = 1
         WHERE gop.pos_key = ?1",
    );

    let mut qparams: Vec<rusqlite::types::Value> = vec![pos_key.clone().into()];
    let push_p = |vec: &mut Vec<rusqlite::types::Value>, val: rusqlite::types::Value| -> usize {
        vec.push(val);
        vec.len()
    };

    let ownership = query.ownership.as_deref().unwrap_or("personal");
    if ownership != "all" {
        let p = push_p(&mut qparams, ownership.to_owned().into());
        sql.push_str(&format!(" AND g.ownership = ?{p}"));
    }
    if let Some(pid) = query.profile_id {
        let p = push_p(&mut qparams, pid.into());
        sql.push_str(&format!(" AND g.profile_id = ?{p}"));
    }
    if let Some(modality) = query.modality.as_deref().filter(|s| !s.trim().is_empty()) {
        let p = push_p(&mut qparams, modality.trim().to_owned().into());
        sql.push_str(&format!(" AND g.normalized_modality = ?{p}"));
    }
    if let Some(platform) = query.platform.as_deref().filter(|s| !s.trim().is_empty()) {
        if platform.trim() == "pgn" {
            sql.push_str(" AND NOT EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id)");
        } else {
            let p = push_p(&mut qparams, platform.trim().to_owned().into());
            sql.push_str(&format!(
                " AND EXISTS (SELECT 1 FROM game_sources gs WHERE gs.game_id = g.id AND gs.platform = ?{p})"
            ));
        }
    }
    if let Some(color) = query
        .player_color
        .as_deref()
        .filter(|c| matches!(*c, "white" | "black"))
    {
        let p = push_p(&mut qparams, color.to_owned().into());
        sql.push_str(&format!(" AND g.player_color = ?{p}"));
    }
    if let Some(from_ms) = query
        .date_from
        .as_deref()
        .and_then(|d| parse_date_filter_ms(d, false))
    {
        let p = push_p(&mut qparams, from_ms.into());
        sql.push_str(&format!(" AND g.played_at_ms >= ?{p}"));
    }
    if let Some(to_ms) = query
        .date_to
        .as_deref()
        .and_then(|d| parse_date_filter_ms(d, true))
    {
        let p = push_p(&mut qparams, to_ms.into());
        sql.push_str(&format!(" AND g.played_at_ms <= ?{p}"));
    }

    sql.push_str(" ORDER BY COALESCE(g.played_at_ms, g.id * 1000) DESC, g.id DESC");

    struct RowHit {
        game_id: i64,
        ply: usize,
        move_uci: String,
        move_san: String,
        next_pos_key: String,
        white: String,
        black: String,
        white_elo: Option<u32>,
        black_elo: Option<u32>,
        result: String,
        played_on: String,
        modality: String,
        ownership: String,
        player_color: Option<String>,
        analysis_status: String,
        eco: String,
        opening_name: String,
        platform: String,
        accuracy: Option<f64>,
        win_loss: Option<f64>,
        cpl: Option<f64>,
        diag_errors: usize,
    }

    let mut stmt = conn.prepare(&sql).map_err(db_error)?;
    let hits: Vec<RowHit> = stmt
        .query_map(rusqlite::params_from_iter(qparams.iter()), |row| {
            Ok(RowHit {
                game_id: row.get(0)?,
                ply: row.get::<_, i64>(1)? as usize,
                move_uci: row.get(2)?,
                move_san: row.get(3)?,
                next_pos_key: row.get(4)?,
                white: row.get(5)?,
                black: row.get(6)?,
                white_elo: row.get(7)?,
                black_elo: row.get(8)?,
                result: row.get(9)?,
                played_on: row.get(10)?,
                modality: row.get(11)?,
                ownership: row.get(12)?,
                player_color: row.get(13)?,
                analysis_status: row.get(14)?,
                eco: row.get(15)?,
                opening_name: row.get(16)?,
                platform: row.get(17)?,
                accuracy: row.get(18)?,
                win_loss: row.get(19)?,
                cpl: row.get(20)?,
                diag_errors: row.get::<_, i64>(21)? as usize,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    // Deduplica por game_id caso uma partida volte à mesma posição duas vezes.
    let mut seen_games = HashSet::new();
    let unique_hits: Vec<RowHit> = hits
        .into_iter()
        .filter(|h| seen_games.insert(h.game_id))
        .collect();

    let total_games = unique_hits.len();
    let analyzed_games = unique_hits
        .iter()
        .filter(|h| h.analysis_status == "analyzed")
        .count();

    let platforms_seen: HashSet<&str> = unique_hits.iter().map(|h| h.platform.as_str()).collect();
    let cross_platform_warning = if platforms_seen.contains("chesscom")
        && platforms_seen.contains("lichess")
        && query.platform.as_deref().unwrap_or("").is_empty()
    {
        Some(
            "Partidas de Chess.com e Lichess combinadas: os ratings médios dos adversários não são equivalentes entre plataformas. Filtre por plataforma para comparar força de adversários."
                .into(),
        )
    } else {
        None
    };

    #[derive(Default)]
    struct ContAcc {
        move_san: String,
        next_pos_key: String,
        games: usize,
        wins: usize,
        draws: usize,
        losses: usize,
        sum_acc: f64,
        cnt_acc: usize,
        sum_wl: f64,
        cnt_wl: usize,
        sum_cpl: f64,
        cnt_cpl: usize,
        sum_opp_elo: u64,
        cnt_opp_elo: usize,
        platforms: HashSet<String>,
        recurrent_errors: usize,
    }
    let mut cont_map: BTreeMap<String, ContAcc> = BTreeMap::new();

    #[derive(Default)]
    struct ModAcc {
        games: usize,
        wins: usize,
        draws: usize,
        losses: usize,
        sum_acc: f64,
        cnt_acc: usize,
    }
    let mut mod_map: BTreeMap<String, ModAcc> = BTreeMap::new();

    let mut matching_games = Vec::new();
    let mut reference_games = Vec::new();

    for hit in &unique_hits {
        let perspective_white = hit
            .player_color
            .as_deref()
            .or(query.player_color.as_deref())
            .or(rep_color.as_deref())
            .map(|c| c == "white")
            .unwrap_or(true);

        let (w, d, l) = match hit.result.as_str() {
            "1-0" => {
                if perspective_white {
                    (1, 0, 0)
                } else {
                    (0, 0, 1)
                }
            }
            "0-1" => {
                if perspective_white {
                    (0, 0, 1)
                } else {
                    (1, 0, 0)
                }
            }
            "1/2-1/2" => (0, 1, 0),
            _ => (0, 0, 0),
        };

        let opp_elo = if perspective_white {
            hit.black_elo
        } else {
            hit.white_elo
        };

        let acc = cont_map.entry(hit.move_uci.clone()).or_default();
        if acc.move_san.is_empty() {
            acc.move_san = hit.move_san.clone();
            acc.next_pos_key = hit.next_pos_key.clone();
        }
        acc.games += 1;
        acc.wins += w;
        acc.draws += d;
        acc.losses += l;
        acc.platforms.insert(hit.platform.clone());
        if let Some(a) = hit.accuracy {
            acc.sum_acc += a;
            acc.cnt_acc += 1;
        }
        if let Some(wl) = hit.win_loss {
            acc.sum_wl += wl;
            acc.cnt_wl += 1;
        }
        if let Some(c) = hit.cpl {
            acc.sum_cpl += c;
            acc.cnt_cpl += 1;
        }
        if let Some(elo) = opp_elo {
            acc.sum_opp_elo += u64::from(elo);
            acc.cnt_opp_elo += 1;
        }
        if hit.diag_errors > 0 {
            acc.recurrent_errors += 1;
        }

        let m_acc = mod_map.entry(hit.modality.clone()).or_default();
        m_acc.games += 1;
        m_acc.wins += w;
        m_acc.draws += d;
        m_acc.losses += l;
        if let Some(a) = hit.accuracy {
            m_acc.sum_acc += a;
            m_acc.cnt_acc += 1;
        }

        let summary_row = ExplorerGameMatch {
            game_id: hit.game_id,
            white: hit.white.clone(),
            black: hit.black.clone(),
            white_elo: hit.white_elo,
            black_elo: hit.black_elo,
            result: hit.result.clone(),
            played_on: hit.played_on.clone(),
            modality: hit.modality.clone(),
            platform: hit.platform.clone(),
            ownership: hit.ownership.clone(),
            player_color: hit.player_color.clone(),
            eco: hit.eco.clone(),
            opening_name: hit.opening_name.clone(),
            move_played_san: hit.move_san.clone(),
            ply_reached: hit.ply,
            analysis_status: hit.analysis_status.clone(),
        };
        if (hit.ownership == "reference" || rep_ref_game_ids.contains(&hit.game_id))
            && reference_games.len() < 15
        {
            reference_games.push(summary_row.clone());
        }
        if matching_games.len() < 25 {
            matching_games.push(summary_row);
        }
    }

    let mut continuations: Vec<OpeningContinuationStats> = cont_map
        .into_iter()
        .map(|(move_uci, acc)| {
            let decided = acc.wins + acc.draws + acc.losses;
            let score_points = acc.wins as f64 + 0.5 * acc.draws as f64;
            let score_pct = if decided > 0 {
                round1((score_points / decided as f64) * 100.0)
            } else {
                0.0
            };
            let score_ci = wilson_ci_95(score_points.round() as usize, decided);
            let is_in_repertoire = rep_moves.contains_key(&move_uci);
            let is_repertoire_preferred = rep_moves.get(&move_uci).copied().unwrap_or(false);
            let is_deviation =
                is_repertoire_players_turn && !repertoire_preferred_moves.is_empty() && !is_repertoire_preferred;

            let mixed_platforms =
                acc.platforms.contains("chesscom") && acc.platforms.contains("lichess");
            let avg_opponent_rating = if !mixed_platforms && acc.cnt_opp_elo > 0 {
                Some((acc.sum_opp_elo / acc.cnt_opp_elo as u64) as u32)
            } else {
                None
            };
            let opponent_rating_note = if mixed_platforms {
                Some("Plataformas mistas (filtre por plataforma)".into())
            } else {
                None
            };

            OpeningContinuationStats {
                move_uci,
                move_san: acc.move_san,
                next_pos_key: acc.next_pos_key,
                games: acc.games,
                share_pct: if total_games > 0 {
                    round1((acc.games as f64 / total_games as f64) * 100.0)
                } else {
                    0.0
                },
                wins: acc.wins,
                draws: acc.draws,
                losses: acc.losses,
                score_pct,
                score_ci,
                small_sample_warning: if acc.games < 10 {
                    Some(format!(
                        "Amostra pequena (n={}): não interprete taxa de vitória como superioridade da linha.",
                        acc.games
                    ))
                } else {
                    None
                },
                avg_opening_accuracy: if acc.cnt_acc > 0 {
                    Some(round1(acc.sum_acc / acc.cnt_acc as f64))
                } else {
                    None
                },
                avg_win_loss: if acc.cnt_wl > 0 {
                    Some(round2(acc.sum_wl / acc.cnt_wl as f64))
                } else {
                    None
                },
                avg_cpl: if acc.cnt_cpl > 0 {
                    Some(round1(acc.sum_cpl / acc.cnt_cpl as f64))
                } else {
                    None
                },
                avg_opponent_rating,
                opponent_rating_note,
                is_in_repertoire,
                is_repertoire_preferred,
                is_deviation,
                recurrent_errors: acc.recurrent_errors,
            }
        })
        .collect();
    continuations.sort_by(|a, b| {
        b.games
            .cmp(&a.games)
            .then_with(|| a.move_san.cmp(&b.move_san))
    });

    let modality_breakdown: Vec<OpeningModalitySummary> = mod_map
        .into_iter()
        .map(|(modality, m)| {
            let decided = m.wins + m.draws + m.losses;
            let score_pct = if decided > 0 {
                round1(((m.wins as f64 + 0.5 * m.draws as f64) / decided as f64) * 100.0)
            } else {
                0.0
            };
            OpeningModalitySummary {
                modality,
                games: m.games,
                wins: m.wins,
                draws: m.draws,
                losses: m.losses,
                score_pct,
                avg_opening_accuracy: if m.cnt_acc > 0 {
                    Some(round1(m.sum_acc / m.cnt_acc as f64))
                } else {
                    None
                },
            }
        })
        .collect();

    // Identifica posições de abertura onde o usuário precisa estudar alternativas
    // (erros recorrentes ou severos na fase de abertura).
    let study_alerts =
        find_opening_study_alerts(&conn, query.profile_id, query.player_color.as_deref())?;

    let small_sample_warning = if total_games < 10 {
        Some(format!(
            "Apenas {total_games} {} neste recorte. Considere força dos adversários, período e modalidade antes de concluir sobre a eficácia da abertura.",
            if total_games == 1 { "partida" } else { "partidas" }
        ))
    } else {
        None
    };

    Ok(OpeningExplorerResult {
        pos_key,
        fen: fen.to_owned(),
        opening,
        total_games,
        analyzed_games,
        small_sample_warning,
        cross_platform_warning,
        continuations,
        modality_breakdown,
        matching_games,
        reference_games,
        study_alerts,
        repertoire_preferred_moves,
    })
}

fn find_opening_study_alerts(
    conn: &rusqlite::Connection,
    profile_id: Option<i64>,
    player_color: Option<&str>,
) -> AppResult<Vec<StudyAlternativeAlert>> {
    let mut sql = String::from(
        "SELECT gop.pos_key, gma.fen_before,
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
           AND (g.player_color IS NULL OR mdt.side = g.player_color)",
    );
    let mut params_vec: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(pid) = profile_id {
        params_vec.push(pid.into());
        sql.push_str(&format!(" AND g.profile_id = ?{}", params_vec.len()));
    }
    if let Some(c) = player_color.filter(|c| matches!(*c, "white" | "black")) {
        params_vec.push(c.to_owned().into());
        sql.push_str(&format!(" AND mdt.side = ?{}", params_vec.len()));
    }
    sql.push_str(
        " GROUP BY gop.pos_key
          HAVING err_cnt >= 2 OR avg_wl >= 12.0
          ORDER BY err_cnt DESC, avg_wl DESC
          LIMIT 8",
    );

    let mut stmt = conn.prepare(&sql).map_err(db_error)?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(params_vec.iter()), |row| {
            let pos_key: String = row.get(0)?;
            let fen: String = row.get(1)?;
            let eco: String = row.get(2)?;
            let opening_name: String = row.get(3)?;
            let error_count = row.get::<_, i64>(4)? as usize;
            let avg_win_loss = round1(row.get::<_, f64>(5)?);
            let sample_game_id: i64 = row.get(6)?;
            let sample_ply = row.get::<_, i64>(7)? as usize;
            let reason = if error_count >= 2 {
                format!(
                    "{error_count} erros recorrentes nesta posição de abertura (perda média ΔW {avg_win_loss:.1}%). Recomenda-se revisar alternativas sólidas."
                )
            } else {
                format!(
                    "Erro crítico na abertura (ΔW {avg_win_loss:.1}%). Posição candidata para revisão espaçada."
                )
            };
            Ok(StudyAlternativeAlert {
                pos_key,
                fen,
                eco,
                opening_name,
                games: error_count,
                error_count,
                avg_win_loss,
                reason,
                sample_game_id,
                sample_ply,
            })
        })
        .map_err(db_error)?;

    let mut out = Vec::new();
    for entry in rows {
        out.push(entry.map_err(db_error)?);
    }
    Ok(out)
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
