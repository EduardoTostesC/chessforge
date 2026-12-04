use rusqlite::{params, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    analysis::pgn_parser::parse_pgn_mainline,
    catalog::{self, GameInput},
    intelligence::aggregator::wilson_ci_95,
    openings::book::opening_book,
    persistence::{connect, db_error},
    AppResult,
};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentInput {
    pub id: Option<i64>,
    pub display_name: String,
    #[serde(default = "default_platform")]
    pub platform: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub notes: String,
}

fn default_platform() -> String {
    "manual".into()
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentProfile {
    pub id: i64,
    pub display_name: String,
    pub platform: String,
    pub username: String,
    pub notes: String,
    pub linked_games_count: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentImportReport {
    pub opponent_id: i64,
    pub games_imported_as_opponent: usize,
    pub games_linked: usize,
    pub duplicates_linked: usize,
    pub isolated_from_personal_stats: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentOpeningStat {
    pub eco: String,
    pub opening_name: String,
    pub variation: String,
    pub games: usize,
    pub share_pct: f64,
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    pub score_pct: f64,
    pub score_ci_low: f64,
    pub score_ci_high: f64,
    pub small_sample_warning: Option<String>,
    pub evidence_game_ids: Vec<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentDeviationObservation {
    pub color: String,
    pub eco: String,
    pub opening_name: String,
    pub early_sequence_san: String,
    pub frequency: usize,
    pub share_pct: f64,
    pub note: String,
    pub evidence_game_ids: Vec<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentPatternObservation {
    pub label: String,
    pub category: String,
    pub sample_size: usize,
    pub rate_pct: Option<f64>,
    pub summary: String,
    pub evidence_game_ids: Vec<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentModalityBreakdown {
    pub modality: String,
    pub games: usize,
    pub white_games: usize,
    pub black_games: usize,
    pub score_pct: f64,
    pub avg_ply_count: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentPrepReport {
    pub opponent: OpponentProfile,
    pub modality_filter: String,
    pub total_games: usize,
    pub analyzed_games: usize,
    pub white_games: usize,
    pub black_games: usize,
    pub white_score_pct: f64,
    pub black_score_pct: f64,
    pub avg_ply_count: f64,
    pub endgame_reach_pct: f64,
    pub modalities: Vec<OpponentModalityBreakdown>,
    pub white_repertoire: Vec<OpponentOpeningStat>,
    pub black_repertoire: Vec<OpponentOpeningStat>,
    pub recurrent_deviations: Vec<OpponentDeviationObservation>,
    pub observable_patterns: Vec<OpponentPatternObservation>,
    pub sample_warning: Option<String>,
    pub uncertainty_disclaimer: String,
    pub isolated_from_personal_stats: bool,
}

pub fn list_opponents(db_path: &Path) -> AppResult<Vec<OpponentProfile>> {
    let conn = connect(db_path)?;
    let mut st = conn
        .prepare(
            "SELECT o.id, o.display_name, o.platform, o.username, o.notes, o.updated_at_ms,
                    (SELECT COUNT(*) FROM opponent_game_links l WHERE l.opponent_id = o.id) AS cnt
             FROM opponent_profiles o
             ORDER BY o.updated_at_ms DESC, o.id DESC",
        )
        .map_err(db_error)?;
    let iter = st
        .query_map([], |r| {
            Ok(OpponentProfile {
                id: r.get(0)?,
                display_name: r.get(1)?,
                platform: r.get(2)?,
                username: r.get(3)?,
                notes: r.get(4)?,
                updated_at_ms: r.get(5)?,
                linked_games_count: r.get(6)?,
            })
        })
        .map_err(db_error)?;
    iter.collect::<Result<Vec<_>, _>>().map_err(db_error)
}

pub fn save_opponent(db_path: &Path, input: OpponentInput) -> AppResult<OpponentProfile> {
    let display = input.display_name.trim();
    if display.is_empty() || display.len() > 100 {
        return Err("Informe um nome válido para o adversário.".into());
    }
    let platform = match input.platform.trim().to_lowercase().as_str() {
        "chesscom" => "chesscom",
        "lichess" => "lichess",
        _ => "manual",
    };
    let username = input.username.trim().to_lowercase();
    let ts = now_ms();
    let conn = connect(db_path)?;

    let id = if let Some(existing_id) = input.id {
        conn.execute(
            "UPDATE opponent_profiles
             SET display_name = ?1, platform = ?2, username = ?3, notes = ?4, updated_at_ms = ?5
             WHERE id = ?6",
            params![
                display,
                platform,
                username,
                input.notes.trim(),
                ts,
                existing_id
            ],
        )
        .map_err(db_error)?;
        existing_id
    } else {
        conn.execute(
            "INSERT INTO opponent_profiles (display_name, platform, username, notes, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![display, platform, username, input.notes.trim(), ts],
        )
        .map_err(db_error)?;
        conn.last_insert_rowid()
    };

    list_opponents(db_path)?
        .into_iter()
        .find(|o| o.id == id)
        .ok_or_else(|| "Falha ao recarregar perfil do adversário.".into())
}

pub fn delete_opponent(db_path: &Path, id: i64) -> AppResult<()> {
    let conn = connect(db_path)?;
    conn.execute("DELETE FROM opponent_profiles WHERE id = ?1", [id])
        .map_err(db_error)?;
    Ok(())
}

/// Importa partidas públicas de um adversário garantindo `ownership = 'opponent'`
/// (estritamente separado das estatísticas pessoais do usuário) e vinculando-as ao perfil.
pub fn import_opponent_games(
    db_path: &Path,
    opponent_id: i64,
    mut games: Vec<GameInput>,
) -> AppResult<OpponentImportReport> {
    let opponent = list_opponents(db_path)?
        .into_iter()
        .find(|o| o.id == opponent_id)
        .ok_or_else(|| "Perfil de adversário não encontrado.".to_owned())?;

    // Força propriedade 'opponent' em todas as partidas recebidas — nunca mistura com 'personal'!
    for g in &mut games {
        g.force_opponent_ownership();
    }

    let counts = catalog::import(db_path, games)?;

    // Vincula todas as partidas do catálogo onde o nome/username do adversário aparece
    // e cuja propriedade seja 'opponent' (ou recém-importada), preservando o isolamento de 'personal'.
    let linked = link_matching_opponent_games(db_path, &opponent)?;

    Ok(OpponentImportReport {
        opponent_id,
        games_imported_as_opponent: counts.inserted,
        games_linked: linked,
        duplicates_linked: counts.duplicates,
        isolated_from_personal_stats: true,
    })
}

pub fn link_matching_opponent_games(
    db_path: &Path,
    opponent: &OpponentProfile,
) -> AppResult<usize> {
    let mut conn = connect(db_path)?;
    let needles: Vec<String> = [opponent.username.trim(), opponent.display_name.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect();
    if needles.is_empty() {
        return Ok(0);
    }

    let candidates: Vec<(i64, String, String)> = {
        let mut st = conn
            .prepare(
                "SELECT id, white, black FROM games
                 WHERE ownership = 'opponent'",
            )
            .map_err(db_error)?;
        let rows = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut linked = 0usize;
    for (gid, white, black) in candidates {
        let w = white.trim().to_lowercase();
        let b = black.trim().to_lowercase();
        let matched_color = if needles.iter().any(|n| w == *n || w.contains(n)) {
            Some("white")
        } else if needles.iter().any(|n| b == *n || b.contains(n)) {
            Some("black")
        } else {
            None
        };
        if let Some(color) = matched_color {
            let changed = tx
                .execute(
                    "INSERT OR IGNORE INTO opponent_game_links (opponent_id, game_id, opponent_color)
                     VALUES (?1, ?2, ?3)",
                    params![opponent.id, gid, color],
                )
                .map_err(db_error)?;
            linked += changed;
        }
    }
    tx.commit().map_err(db_error)?;
    Ok(linked)
}

/// Gera relatório estatístico e enxadrístico de preparação contra um adversário específico,
/// mantendo isolamento total das estatísticas pessoais e exibindo tamanho da amostra e incerteza.
pub fn generate_opponent_prep_report(
    db_path: &Path,
    opponent_id: i64,
    modality_filter: Option<&str>,
) -> AppResult<OpponentPrepReport> {
    let opponent = list_opponents(db_path)?
        .into_iter()
        .find(|o| o.id == opponent_id)
        .ok_or_else(|| "Perfil de adversário não encontrado.".to_owned())?;

    let _ = link_matching_opponent_games(db_path, &opponent);
    let conn = connect(db_path)?;
    let mod_clean = modality_filter
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
        .unwrap_or("all");

    struct OppGameRow {
        id: i64,
        opponent_color: String,
        result: String,
        modality: String,
        eco: String,
        opening_name: String,
        ply_count: i64,
        pgn: String,
        analyzed: bool,
    }

    let all_rows: Vec<OppGameRow> = {
        let mut st = conn
            .prepare(
                "SELECT g.id, COALESCE(l.opponent_color, 'white'), g.result, g.normalized_modality,
                        g.eco, g.opening_name, g.ply_count, g.pgn, g.analysis_status
                 FROM opponent_game_links l
                 INNER JOIN games g ON g.id = l.game_id
                 WHERE l.opponent_id = ?1 AND g.ownership = 'opponent'
                 ORDER BY g.id DESC",
            )
            .map_err(db_error)?;
        let iter = st
            .query_map([opponent_id], |r| {
                let status: String = r.get(8)?;
                Ok(OppGameRow {
                    id: r.get(0)?,
                    opponent_color: r.get(1)?,
                    result: r.get(2)?,
                    modality: r.get(3)?,
                    eco: r.get(4)?,
                    opening_name: r.get(5)?,
                    ply_count: r.get(6)?,
                    pgn: r.get(7)?,
                    analyzed: status == "analyzed",
                })
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    // Quebra por modalidade sobre toda a amostra do adversário
    let mut mod_map: HashMap<String, (usize, usize, usize, f64, i64)> = HashMap::new();
    for g in &all_rows {
        let pts = opponent_points(&g.opponent_color, &g.result);
        let entry = mod_map
            .entry(g.modality.clone())
            .or_insert((0, 0, 0, 0.0, 0));
        entry.0 += 1;
        if g.opponent_color == "white" {
            entry.1 += 1;
        } else {
            entry.2 += 1;
        }
        entry.3 += pts;
        entry.4 += g.ply_count;
    }
    let mut modalities: Vec<OpponentModalityBreakdown> = mod_map
        .into_iter()
        .map(|(m, (cnt, wg, bg, pts, plies))| OpponentModalityBreakdown {
            modality: m,
            games: cnt,
            white_games: wg,
            black_games: bg,
            score_pct: if cnt > 0 {
                ((pts / cnt as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            },
            avg_ply_count: if cnt > 0 {
                ((plies as f64 / cnt as f64) * 10.0).round() / 10.0
            } else {
                0.0
            },
        })
        .collect();
    modalities.sort_by(|a, b| {
        b.games
            .cmp(&a.games)
            .then_with(|| a.modality.cmp(&b.modality))
    });

    // Aplica filtro de modalidade para a análise detalhada
    let rows: Vec<&OppGameRow> = all_rows
        .iter()
        .filter(|g| mod_clean == "all" || g.modality.eq_ignore_ascii_case(mod_clean))
        .collect();

    let total_games = rows.len();
    let analyzed_games = rows.iter().filter(|g| g.analyzed).count();
    let mut white_games = 0usize;
    let mut black_games = 0usize;
    let mut white_pts = 0.0f64;
    let mut black_pts = 0.0f64;
    let mut total_plies = 0i64;
    let mut endgame_games = 0usize;

    #[derive(Default)]
    struct OpenBucket {
        eco: String,
        opening_name: String,
        variation: String,
        games: usize,
        wins: usize,
        draws: usize,
        losses: usize,
        game_ids: Vec<i64>,
    }

    let mut white_openings: HashMap<String, OpenBucket> = HashMap::new();
    let mut black_openings: HashMap<String, OpenBucket> = HashMap::new();
    let mut seq_buckets: HashMap<(String, String, String, String), Vec<i64>> = HashMap::new();
    let mut short_games = Vec::new();
    let mut long_games = Vec::new();

    for g in &rows {
        let pts = opponent_points(&g.opponent_color, &g.result);
        total_plies += g.ply_count;
        if g.ply_count >= 70 {
            endgame_games += 1;
            long_games.push(g.id);
        } else if g.ply_count <= 40 {
            short_games.push(g.id);
        }
        if g.opponent_color == "white" {
            white_games += 1;
            white_pts += pts;
        } else {
            black_games += 1;
            black_pts += pts;
        }

        let (eco, open_name, variation, early_seq) =
            classify_game_opening_and_prefix(&g.eco, &g.opening_name, &g.pgn);
        let key = format!("{eco}|{open_name}|{variation}");
        let map = if g.opponent_color == "white" {
            &mut white_openings
        } else {
            &mut black_openings
        };
        let b = map.entry(key).or_insert_with(|| OpenBucket {
            eco: eco.clone(),
            opening_name: open_name.clone(),
            variation: variation.clone(),
            ..Default::default()
        });
        b.games += 1;
        if pts >= 0.99 {
            b.wins += 1;
        } else if pts >= 0.49 {
            b.draws += 1;
        } else {
            b.losses += 1;
        }
        if b.game_ids.len() < 10 {
            b.game_ids.push(g.id);
        }

        if !early_seq.is_empty() {
            seq_buckets
                .entry((g.opponent_color.clone(), eco, open_name, early_seq))
                .or_default()
                .push(g.id);
        }
    }

    let build_rep = |map: HashMap<String, OpenBucket>,
                     color_total: usize|
     -> Vec<OpponentOpeningStat> {
        let mut out: Vec<OpponentOpeningStat> = map
            .into_values()
            .map(|b| {
                let score = (b.wins as f64 + 0.5 * b.draws as f64) / b.games.max(1) as f64;
                let ci = wilson_ci_95((b.wins as f64 + 0.5 * b.draws as f64).round() as usize, b.games);
                let share = if color_total > 0 {
                    (b.games as f64 / color_total as f64) * 100.0
                } else {
                    0.0
                };
                OpponentOpeningStat {
                    eco: b.eco,
                    opening_name: b.opening_name,
                    variation: b.variation,
                    games: b.games,
                    share_pct: (share * 10.0).round() / 10.0,
                    wins: b.wins,
                    draws: b.draws,
                    losses: b.losses,
                    score_pct: (score * 1000.0).round() / 10.0,
                    score_ci_low: ci.ci95_low.unwrap_or(0.0),
                    score_ci_high: ci.ci95_high.unwrap_or(100.0),
                    small_sample_warning: if b.games < 10 {
                        Some(format!(
                            "Amostra pequena (n={}): intervalo de confiança amplo; não concluir superioridade ou hábito fixo.",
                            b.games
                        ))
                    } else {
                        None
                    },
                    evidence_game_ids: b.game_ids,
                }
            })
            .collect();
        out.sort_by(|a, b| b.games.cmp(&a.games).then_with(|| a.eco.cmp(&b.eco)));
        out
    };

    let white_repertoire = build_rep(white_openings, white_games);
    let black_repertoire = build_rep(black_openings, black_games);

    // Desvios recorrentes: linhas secundárias observadas com frequência >= 2 (ou share entre 10% e 45%)
    let mut recurrent_deviations = Vec::new();
    for ((color, eco, open_name, seq), gids) in seq_buckets {
        let color_total = if color == "white" {
            white_games
        } else {
            black_games
        };
        if color_total == 0 {
            continue;
        }
        let share = (gids.len() as f64 / color_total as f64) * 100.0;
        if gids.len() >= 2 && share < 65.0 {
            recurrent_deviations.push(OpponentDeviationObservation {
                color,
                eco,
                opening_name: open_name,
                early_sequence_san: seq,
                frequency: gids.len(),
                share_pct: (share * 10.0).round() / 10.0,
                note: "Alternativa recorrente observada na amostra; preparar resposta concreta sem assumir escolha garantida.".into(),
                evidence_game_ids: gids.into_iter().take(8).collect(),
            });
        }
    }
    recurrent_deviations.sort_by_key(|a| std::cmp::Reverse(a.frequency));
    recurrent_deviations.truncate(12);

    // Padrões enxadrísticos observáveis (estrutura + diagnósticos Stockfish quando disponíveis)
    let mut observable_patterns = Vec::new();
    if total_games > 0 {
        let endgame_pct = (endgame_games as f64 / total_games as f64) * 100.0;
        observable_patterns.push(OpponentPatternObservation {
            label: "Tendência a finais longos (≥ 35 lances)".into(),
            category: "endgame".into(),
            sample_size: total_games,
            rate_pct: Some((endgame_pct * 10.0).round() / 10.0),
            summary: format!(
                "{endgame_games} de {total_games} partidas ({:.1}%) ultrapassaram 70 meios-lances.",
                endgame_pct
            ),
            evidence_game_ids: long_games.into_iter().take(6).collect(),
        });
        let short_pct = (short_games.len() as f64 / total_games as f64) * 100.0;
        observable_patterns.push(OpponentPatternObservation {
            label: "Partidas decididas cedo (≤ 20 lances)".into(),
            category: "tactics".into(),
            sample_size: total_games,
            rate_pct: Some((short_pct * 10.0).round() / 10.0),
            summary: format!(
                "{} de {total_games} partidas ({:.1}%) terminaram em até 40 meios-lances.",
                short_games.len(),
                short_pct
            ),
            evidence_game_ids: short_games.into_iter().take(6).collect(),
        });
    }

    // Se houver partidas do adversário analisadas pelo Stockfish, agrega tags diagnósticas reais
    if analyzed_games > 0 {
        let mut st = conn
            .prepare(
                "SELECT t.pattern, COUNT(*) AS cnt
                 FROM move_diagnostic_tags t
                 INNER JOIN opponent_game_links l ON l.game_id = t.game_id
                 INNER JOIN games g ON g.id = t.game_id
                 WHERE l.opponent_id = ?1 AND g.ownership = 'opponent'
                   AND t.side = COALESCE(l.opponent_color, t.side)
                 GROUP BY t.pattern
                 ORDER BY cnt DESC
                 LIMIT 5",
            )
            .map_err(db_error)?;
        let rows_diag: Vec<(String, i64)> = st
            .query_map([opponent_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(db_error)?
            .filter_map(Result::ok)
            .collect();
        for (pattern, cnt) in rows_diag {
            observable_patterns.push(OpponentPatternObservation {
                label: format!("Padrão diagnosticado (Stockfish): {pattern}"),
                category: "engine_diagnostic".into(),
                sample_size: analyzed_games,
                rate_pct: None,
                summary: format!(
                    "Observado {cnt} vez(es) em {analyzed_games} partida(s) analisada(s) do adversário."
                ),
                evidence_game_ids: vec![],
            });
        }
    }

    let sample_warning = if total_games < 10 {
        Some(format!(
            "Amostra reduzida ({total_games} partida(s)): os números abaixo são apenas descritivos e podem variar significativamente."
        ))
    } else {
        None
    };

    Ok(OpponentPrepReport {
        opponent,
        modality_filter: mod_clean.to_owned(),
        total_games,
        analyzed_games,
        white_games,
        black_games,
        white_score_pct: if white_games > 0 {
            ((white_pts / white_games as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        },
        black_score_pct: if black_games > 0 {
            ((black_pts / black_games as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        },
        avg_ply_count: if total_games > 0 {
            ((total_plies as f64 / total_games as f64) * 10.0).round() / 10.0
        } else {
            0.0
        },
        endgame_reach_pct: if total_games > 0 {
            ((endgame_games as f64 / total_games as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        },
        modalities,
        white_repertoire,
        black_repertoire,
        recurrent_deviations,
        observable_patterns,
        sample_warning,
        uncertainty_disclaimer:
            "Relatório descritivo baseado exclusivamente em partidas históricas públicas importadas com propriedade 'opponent' (isoladas das suas estatísticas pessoais). Frequências passadas não garantem escolhas futuras. Uso restrito à preparação prévia."
                .into(),
        isolated_from_personal_stats: true,
    })
}

fn opponent_points(color: &str, result: &str) -> f64 {
    match (color, result.trim()) {
        ("white", "1-0") | ("black", "0-1") => 1.0,
        (_, "1/2-1/2") => 0.5,
        _ => 0.0,
    }
}

fn classify_game_opening_and_prefix(
    eco: &str,
    opening_name: &str,
    pgn: &str,
) -> (String, String, String, String) {
    if let Ok(parsed) = parse_pgn_mainline(pgn) {
        let prefix = parsed
            .uci_moves
            .iter()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        if let Some(m) = opening_book().identify_from_uci(&parsed.root_fen, &parsed.uci_moves) {
            return (m.eco, m.opening_name, m.variation, prefix);
        }
        return (
            if eco.is_empty() {
                "—".into()
            } else {
                eco.to_owned()
            },
            if opening_name.is_empty() {
                "Abertura não classificada".into()
            } else {
                opening_name.to_owned()
            },
            String::new(),
            prefix,
        );
    }
    (
        if eco.is_empty() {
            "—".into()
        } else {
            eco.to_owned()
        },
        if opening_name.is_empty() {
            "Abertura não classificada".into()
        } else {
            opening_name.to_owned()
        },
        String::new(),
        String::new(),
    )
}
