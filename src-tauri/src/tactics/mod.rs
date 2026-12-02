pub mod cycles;
pub mod priorities;
pub mod schema;
pub mod tracks;
pub mod validator;

use rusqlite::{params, OptionalExtension, TransactionBehavior};
use std::path::Path;

use crate::{
    academy::{
        curriculum::ensure_original_curriculum_seeded, evaluator::load_exercise_by_id, now_ms,
    },
    openings::fsrs::{
        schedule_review, FsrsCardState, FsrsRating, SrsState, DEFAULT_DESIRED_RETENTION,
    },
    persistence::{connect, db_error},
    AppResult,
};

use self::{
    cycles::list_repetition_sets,
    priorities::compute_tactical_priorities,
    schema::{
        StartTacticalSessionRequest, SubmitTacticalSessionMoveRequest, TacticalAcademyOverview,
        TacticalProfileMetrics, TacticalSessionDetail, TacticalSessionSummary,
        TacticalTrainingMode, TacticalValidationOutcome,
    },
    tracks::{
        build_tracks_with_stats, ensure_tactical_tracks_and_packs_seeded, list_offline_packs,
        sync_tactical_theme_index,
    },
    validator::validate_tactical_move,
};

/// Carrega o perfil tático do usuário separando estritamente reconhecimento de posições
/// já conhecidas vs. capacidade real de resolver posições inéditas.
pub fn load_tactical_profile(db_path: &Path) -> AppResult<TacticalProfileMetrics> {
    let conn = connect(db_path)?;
    let (
        rating,
        rd,
        cur_streak,
        best_streak,
        best_speed,
        k_att,
        k_sol,
        k_ms,
        n_att,
        n_sol,
        n_ms,
    ): (f64, f64, i64, i64, i64, i64, i64, i64, i64, i64, i64) = conn
        .query_row(
            "SELECT tactical_rating, rating_rd, current_no_hint_streak, best_no_hint_streak,
                    best_speed_score, known_attempts, known_solved, known_total_ms,
                    novel_attempts, novel_solved, novel_total_ms
             FROM tactical_user_profile WHERE id = 1",
            [],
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
                ))
            },
        )
        .map_err(db_error)?;

    let known_accuracy_pct = if k_att > 0 {
        Some(((k_sol as f64 / k_att as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };
    let known_avg_sec = if k_att > 0 {
        Some(((k_ms as f64 / 1000.0 / k_att as f64) * 10.0).round() / 10.0)
    } else {
        None
    };
    let novel_accuracy_pct = if n_att > 0 {
        Some(((n_sol as f64 / n_att as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };
    let novel_avg_sec = if n_att > 0 {
        Some(((n_ms as f64 / 1000.0 / n_att as f64) * 10.0).round() / 10.0)
    } else {
        None
    };

    Ok(TacticalProfileMetrics {
        tactical_rating: rating.round(),
        rating_rd: rd.round(),
        current_no_hint_streak: cur_streak,
        best_no_hint_streak: best_streak,
        best_speed_score: best_speed,
        known_attempts: k_att,
        known_solved: k_sol,
        known_accuracy_pct,
        known_avg_sec,
        novel_attempts: n_att,
        novel_solved: n_sol,
        novel_accuracy_pct,
        novel_avg_sec,
        separation_note:
            "Métricas estritamente separadas: ciclos repetidos medem reconhecimento e velocidade em posições conhecidas; provas de domínio e 1ª tentativa medem cálculo real em posições inéditas."
                .into(),
    })
}

/// Atualiza rating tático adaptativo (passo Elo/Glicko-like limitado para posições inéditas)
/// e contadores separados de posições conhecidas vs. inéditas.
pub(crate) fn update_profile_recognition_metrics(
    db_path: &Path,
    is_known_position: bool,
    solved: bool,
    elapsed_ms: i64,
    exercise_rating: Option<i32>,
    hints_used: u32,
) -> AppResult<(f64, f64)> {
    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let (rating, rd, cur_streak, best_streak): (f64, f64, i64, i64) = tx
        .query_row(
            "SELECT tactical_rating, rating_rd, current_no_hint_streak, best_no_hint_streak
             FROM tactical_user_profile WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(db_error)?;

    // Apenas posições inéditas (sem dica) ajustam integralmente o rating tático adaptativo;
    // posições conhecidas têm peso reduzido (0.15x) para não inflar artificialmente o rating!
    let (new_rating, new_rd, delta) = if let Some(ex_r) = exercise_rating {
        let expected = 1.0 / (1.0 + 10.0f64.powf((f64::from(ex_r) - rating) / 400.0));
        let score = if solved && hints_used == 0 {
            1.0
        } else if solved {
            0.55
        } else {
            0.0
        };
        let k_base = (rd / 6.0).clamp(16.0, 42.0);
        let weight = if is_known_position { 0.15 } else { 1.0 };
        let d = (k_base * weight * (score - expected)).clamp(-38.0, 38.0);
        let nr = (rating + d).clamp(600.0, 2900.0);
        let nrd = (rd * 0.985).max(55.0);
        (nr, nrd, (d * 10.0).round() / 10.0)
    } else {
        (rating, rd, 0.0)
    };

    let next_streak = if solved && hints_used == 0 {
        cur_streak + 1
    } else {
        0
    };
    let next_best_streak = best_streak.max(next_streak);
    let ts = now_ms();

    if is_known_position {
        tx.execute(
            "UPDATE tactical_user_profile
             SET tactical_rating = ?1, rating_rd = ?2,
                 current_no_hint_streak = ?3, best_no_hint_streak = ?4,
                 known_attempts = known_attempts + 1,
                 known_solved = known_solved + ?5,
                 known_total_ms = known_total_ms + ?6,
                 updated_at_ms = ?7
             WHERE id = 1",
            params![
                new_rating,
                new_rd,
                next_streak,
                next_best_streak,
                i64::from(solved),
                elapsed_ms.max(0),
                ts,
            ],
        )
        .map_err(db_error)?;
    } else {
        tx.execute(
            "UPDATE tactical_user_profile
             SET tactical_rating = ?1, rating_rd = ?2,
                 current_no_hint_streak = ?3, best_no_hint_streak = ?4,
                 novel_attempts = novel_attempts + 1,
                 novel_solved = novel_solved + ?5,
                 novel_total_ms = novel_total_ms + ?6,
                 updated_at_ms = ?7
             WHERE id = 1",
            params![
                new_rating,
                new_rd,
                next_streak,
                next_best_streak,
                i64::from(solved),
                elapsed_ms.max(0),
                ts,
            ],
        )
        .map_err(db_error)?;
    }
    tx.commit().map_err(db_error)?;
    Ok((new_rating.round(), delta))
}

/// Carrega a visão geral completa da ChessForge Tactical Academy.
pub fn get_tactical_academy_overview(
    db_path: &Path,
    modality_filter: Option<&str>,
) -> AppResult<TacticalAcademyOverview> {
    ensure_original_curriculum_seeded(db_path)?;
    ensure_tactical_tracks_and_packs_seeded(db_path)?;

    let profile = load_tactical_profile(db_path)?;
    let tracks = build_tracks_with_stats(db_path)?;
    let offline_packs = list_offline_packs(db_path)?;
    let priority_themes = compute_tactical_priorities(db_path, modality_filter)?;
    let repetition_sets = list_repetition_sets(db_path)?;
    let active_sessions = list_tactical_sessions(db_path, 8)?;

    let conn = connect(db_path)?;
    let now = now_ms();
    let total_exercises: usize = conn
        .query_row("SELECT COUNT(*) FROM academy_exercises", [], |r| {
            r.get::<_, i64>(0)
        })
        .map_err(db_error)?
        .max(0) as usize;
    let lichess_exercises: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_exercises WHERE source_kind = 'lichess_cc0'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(db_error)?
        .max(0) as usize;
    let own_game_exercises: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_exercises WHERE source_kind = 'own_game'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(db_error)?
        .max(0) as usize;
    let original_exercises: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_exercises WHERE source_kind = 'original_curriculum'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(db_error)?
        .max(0) as usize;
    let indexed_theme_links: usize = conn
        .query_row("SELECT COUNT(*) FROM tactical_theme_index", [], |r| {
            r.get::<_, i64>(0)
        })
        .map_err(db_error)?
        .max(0) as usize;
    let due_reviews_count: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_exercises WHERE srs_reps > 0 AND srs_due_at_ms <= ?1",
            [now],
            |r| r.get::<_, i64>(0),
        )
        .map_err(db_error)?
        .max(0) as usize;
    let unseen_exercises_count: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_exercises WHERE srs_reps = 0",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(db_error)?
        .max(0) as usize;
    let missed_exercises_count: usize = conn
        .query_row(
            "SELECT COUNT(DISTINCT a.exercise_id)
             FROM academy_attempts a
             WHERE a.id = (
                 SELECT MAX(a2.id) FROM academy_attempts a2 WHERE a2.exercise_id = a.exercise_id
             ) AND a.solved = 0",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(db_error)?
        .max(0) as usize;

    Ok(TacticalAcademyOverview {
        profile,
        total_exercises,
        lichess_exercises,
        own_game_exercises,
        original_exercises,
        indexed_theme_links,
        due_reviews_count,
        missed_exercises_count,
        unseen_exercises_count,
        tracks,
        offline_packs,
        priority_themes,
        active_sessions,
        repetition_sets,
        storage_note:
            "Base modular local-first: Windows e Android operam 100% offline com pacotes opcionais compactos ou subconjuntos streaming da base Lichess CC0 — sem exigir armazenamento de milhões de exercícios."
                .into(),
    })
}

/// Inicia uma sessão em qualquer um dos 12 modos oficiais da ChessForge Tactical Academy.
pub fn start_tactical_session(
    db_path: &Path,
    req: StartTacticalSessionRequest,
) -> AppResult<TacticalSessionDetail> {
    ensure_original_curriculum_seeded(db_path)?;
    ensure_tactical_tracks_and_packs_seeded(db_path)?;
    sync_tactical_theme_index(db_path)?;

    let profile = load_tactical_profile(db_path)?;
    let mode = req.mode;
    let target_count = req
        .target_count
        .unwrap_or(match mode {
            TacticalTrainingMode::SpeedChallenge => 25,
            TacticalTrainingMode::MasteryExam => 5,
            TacticalTrainingMode::BlindCalculation => 6,
            _ => 10,
        })
        .clamp(1, 200);

    let time_limit_sec = req.time_limit_sec.unwrap_or(match mode {
        TacticalTrainingMode::TimedSession => 600,
        TacticalTrainingMode::SpeedChallenge => 180,
        _ => 0,
    });
    let lives_limit = req.lives_limit.unwrap_or(match mode {
        TacticalTrainingMode::SpeedChallenge => 3,
        _ => 0,
    });
    let allow_hints = !matches!(
        mode,
        TacticalTrainingMode::NoHintsStreak
            | TacticalTrainingMode::MasteryExam
            | TacticalTrainingMode::SpeedChallenge
    );
    let only_unseen = matches!(mode, TacticalTrainingMode::MasteryExam);
    let theme_slug = req
        .theme_slug
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_ascii_lowercase();

    let conn = connect(db_path)?;
    let now = now_ms();

    let mut ex_ids: Vec<i64> = match mode {
        TacticalTrainingMode::ByTheme => {
            let min_r = req.min_rating.unwrap_or(400);
            let max_r = req.max_rating.unwrap_or(3200);
            let mut st = conn
                .prepare(
                    "SELECT DISTINCT e.id
                     FROM academy_exercises e
                     INNER JOIN tactical_theme_index ti ON ti.exercise_id = e.id
                     WHERE ti.theme_slug = ?1
                       AND e.difficulty_rating BETWEEN ?2 AND ?3
                     ORDER BY e.difficulty_rating ASC, e.popularity DESC
                     LIMIT ?4",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map(
                    params![theme_slug, min_r, max_r, target_count as i64],
                    |r| r.get(0),
                )
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::AdaptiveRandom => {
            let mut st = conn
                .prepare(
                    "SELECT id FROM academy_exercises
                     ORDER BY ABS(difficulty_rating - ?1) ASC, srs_reps ASC, popularity DESC
                     LIMIT ?2",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map(params![profile.tactical_rating, target_count as i64], |r| {
                    r.get(0)
                })
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::TimedSession | TacticalTrainingMode::NoHintsStreak => {
            let mut st = conn
                .prepare(
                    "SELECT id FROM academy_exercises
                     ORDER BY ABS(difficulty_rating - ?1) ASC, id ASC
                     LIMIT ?2",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map(params![profile.tactical_rating, target_count as i64], |r| {
                    r.get(0)
                })
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::SpeedChallenge => {
            let mut st = conn
                .prepare(
                    "SELECT id FROM academy_exercises
                     ORDER BY difficulty_rating ASC, popularity DESC
                     LIMIT ?1",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map([target_count as i64], |r| r.get(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::BlindCalculation => {
            let mut st = conn
                .prepare(
                    "SELECT id FROM academy_exercises
                     ORDER BY CASE WHEN category = 'calculation' THEN 0 ELSE 1 END,
                              LENGTH(solution_uci_json) DESC, difficulty_rating ASC
                     LIMIT ?1",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map([target_count as i64], |r| r.get(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::MissedReview => {
            let mut st = conn
                .prepare(
                    "SELECT DISTINCT e.id
                     FROM academy_exercises e
                     INNER JOIN academy_attempts a ON a.exercise_id = e.id
                     WHERE a.solved = 0 OR e.srs_lapses > 0
                     ORDER BY e.srs_lapses DESC, a.attempted_at_ms DESC
                     LIMIT ?1",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map([target_count as i64], |r| r.get(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::OwnGames => {
            let mut st = conn
                .prepare(
                    "SELECT id FROM academy_exercises
                     WHERE source_kind = 'own_game'
                     ORDER BY priority_score DESC, id DESC
                     LIMIT ?1",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map([target_count as i64], |r| r.get(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::DefenseTraining => {
            let mut st = conn
                .prepare(
                    "SELECT DISTINCT e.id
                     FROM academy_exercises e
                     LEFT JOIN tactical_theme_index ti ON ti.exercise_id = e.id
                     WHERE e.category = 'defense'
                        OR ti.theme_slug IN ('defensive_combination', 'drawing_resource', 'counterplay')
                     ORDER BY e.difficulty_rating ASC
                     LIMIT ?1",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map([target_count as i64], |r| r.get(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::RetentionEval => {
            let mut st = conn
                .prepare(
                    "SELECT id FROM academy_exercises
                     WHERE srs_reps > 0 AND srs_due_at_ms <= ?1
                     ORDER BY srs_due_at_ms ASC
                     LIMIT ?2",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map(params![now, target_count as i64], |r| r.get(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::MasteryExam => {
            let mut st = conn
                .prepare(
                    "SELECT e.id FROM academy_exercises e
                     WHERE e.srs_reps = 0
                       AND NOT EXISTS (SELECT 1 FROM academy_attempts a WHERE a.exercise_id = e.id)
                       AND (?1 = '' OR EXISTS (
                            SELECT 1 FROM tactical_theme_index ti
                            WHERE ti.exercise_id = e.id AND ti.theme_slug = ?1
                       ))
                     ORDER BY ABS(e.difficulty_rating - ?2) ASC, e.id ASC
                     LIMIT ?3",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map(
                    params![theme_slug, profile.tactical_rating, target_count as i64],
                    |r| r.get(0),
                )
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
        TacticalTrainingMode::RepetitionCycles => {
            let mut st = conn
                .prepare(
                    "SELECT id FROM academy_exercises
                     ORDER BY difficulty_rating ASC
                     LIMIT ?1",
                )
                .map_err(db_error)?;
            let rows = st
                .query_map([target_count as i64], |r| r.get(0))
                .map_err(db_error)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        }
    };

    if ex_ids.is_empty() {
        return Err(match mode {
            TacticalTrainingMode::MissedReview => {
                "Nenhum exercício errado encontrado ainda — resolva exercícios primeiro para popular a revisão de erros.".into()
            }
            TacticalTrainingMode::OwnGames => {
                "Nenhum exercício das próprias partidas disponível ainda. Analise suas partidas e clique em 'Gerar exercícios das minhas partidas'.".into()
            }
            TacticalTrainingMode::RetentionEval => {
                "Nenhuma revisão FSRS-5 vencida no momento.".into()
            }
            TacticalTrainingMode::MasteryExam => {
                "Nenhuma posição inédita restante para este filtro. Instale outro pacote offline ou importe um subconjunto Lichess CC0.".into()
            }
            _ => "Nenhum exercício encontrado para este filtro. Instale pacotes offline ou importe puzzles da base Lichess CC0.".into(),
        });
    }

    // Remove eventuais duplicatas preservando ordem
    let mut seen = std::collections::HashSet::new();
    ex_ids.retain(|id| seen.insert(*id));

    let title = if theme_slug.is_empty() {
        mode.label_pt().to_owned()
    } else {
        format!("{} · {}", mode.label_pt(), theme_slug)
    };

    conn.execute(
        "INSERT INTO tactical_sessions (
            mode, title, theme_slug, target_count, time_limit_sec, allow_hints,
            only_unseen, lives_limit, lives_remaining, exercise_ids_json,
            current_index, status, started_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9, 0, 'active', ?10)",
        params![
            mode.as_str(),
            title,
            theme_slug,
            ex_ids.len() as i64,
            time_limit_sec,
            i64::from(allow_hints),
            i64::from(only_unseen),
            lives_limit,
            serde_json::to_string(&ex_ids).unwrap_or_else(|_| "[]".into()),
            now,
        ],
    )
    .map_err(db_error)?;
    let session_id = conn.last_insert_rowid();
    drop(conn);

    get_tactical_session(db_path, session_id)
}

pub fn list_tactical_sessions(
    db_path: &Path,
    limit: usize,
) -> AppResult<Vec<TacticalSessionSummary>> {
    let conn = connect(db_path)?;
    let mut st = conn
        .prepare(
            "SELECT id, mode, title, theme_slug, target_count, time_limit_sec, allow_hints,
                    only_unseen, lives_limit, lives_remaining, current_index, completed_count,
                    solved_count, wrong_count, hints_used, elapsed_ms, status,
                    started_at_ms, finished_at_ms
             FROM tactical_sessions
             ORDER BY started_at_ms DESC
             LIMIT ?1",
        )
        .map_err(db_error)?;
    let rows = st
        .query_map([limit.clamp(1, 50) as i64], |r| {
            let mode_str: String = r.get(1)?;
            let completed = r.get::<_, i64>(11)?.max(0) as usize;
            let solved = r.get::<_, i64>(12)?.max(0) as usize;
            let acc = if completed > 0 {
                ((solved as f64 / completed as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            Ok(TacticalSessionSummary {
                id: r.get(0)?,
                mode_label: TacticalTrainingMode::from_str_lossy(&mode_str)
                    .label_pt()
                    .to_owned(),
                mode: mode_str,
                title: r.get(2)?,
                theme_slug: r.get(3)?,
                target_count: r.get::<_, i64>(4)?.max(0) as usize,
                time_limit_sec: r.get(5)?,
                allow_hints: r.get::<_, i64>(6)? != 0,
                only_unseen: r.get::<_, i64>(7)? != 0,
                lives_limit: r.get(8)?,
                lives_remaining: r.get(9)?,
                current_index: r.get::<_, i64>(10)?.max(0) as usize,
                completed_count: completed,
                solved_count: solved,
                wrong_count: r.get::<_, i64>(13)?.max(0) as usize,
                hints_used: r.get::<_, i64>(14)?.max(0) as usize,
                elapsed_ms: r.get(15)?,
                accuracy_pct: acc,
                status: r.get(16)?,
                started_at_ms: r.get(17)?,
                finished_at_ms: r.get(18)?,
            })
        })
        .map_err(db_error)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
}

pub fn get_tactical_session(db_path: &Path, session_id: i64) -> AppResult<TacticalSessionDetail> {
    let conn = connect(db_path)?;
    let (summary, ex_ids_json): (TacticalSessionSummary, String) = conn
        .query_row(
            "SELECT id, mode, title, theme_slug, target_count, time_limit_sec, allow_hints,
                    only_unseen, lives_limit, lives_remaining, current_index, completed_count,
                    solved_count, wrong_count, hints_used, elapsed_ms, status,
                    started_at_ms, finished_at_ms, exercise_ids_json
             FROM tactical_sessions
             WHERE id = ?1",
            [session_id],
            |r| {
                let mode_str: String = r.get(1)?;
                let completed = r.get::<_, i64>(11)?.max(0) as usize;
                let solved = r.get::<_, i64>(12)?.max(0) as usize;
                let acc = if completed > 0 {
                    ((solved as f64 / completed as f64) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                Ok((
                    TacticalSessionSummary {
                        id: r.get(0)?,
                        mode_label: TacticalTrainingMode::from_str_lossy(&mode_str)
                            .label_pt()
                            .to_owned(),
                        mode: mode_str,
                        title: r.get(2)?,
                        theme_slug: r.get(3)?,
                        target_count: r.get::<_, i64>(4)?.max(0) as usize,
                        time_limit_sec: r.get(5)?,
                        allow_hints: r.get::<_, i64>(6)? != 0,
                        only_unseen: r.get::<_, i64>(7)? != 0,
                        lives_limit: r.get(8)?,
                        lives_remaining: r.get(9)?,
                        current_index: r.get::<_, i64>(10)?.max(0) as usize,
                        completed_count: completed,
                        solved_count: solved,
                        wrong_count: r.get::<_, i64>(13)?.max(0) as usize,
                        hints_used: r.get::<_, i64>(14)?.max(0) as usize,
                        elapsed_ms: r.get(15)?,
                        accuracy_pct: acc,
                        status: r.get(16)?,
                        started_at_ms: r.get(17)?,
                        finished_at_ms: r.get(18)?,
                    },
                    r.get(19)?,
                ))
            },
        )
        .map_err(db_error)?;

    let ex_ids: Vec<i64> = serde_json::from_str(&ex_ids_json).unwrap_or_default();
    let current_exercise = if summary.status == "active" || summary.status == "paused" {
        if let Some(&ex_id) = ex_ids.get(summary.current_index) {
            load_exercise_by_id(&conn, ex_id, now_ms())?
        } else {
            None
        }
    } else {
        None
    };

    let remaining_count = ex_ids.len().saturating_sub(summary.current_index);
    let passed_mastery_exam = if summary.mode == "mastery_exam" && summary.status == "completed" {
        Some(summary.accuracy_pct >= 80.0 && summary.hints_used == 0)
    } else {
        None
    };

    Ok(TacticalSessionDetail {
        session: summary,
        current_exercise,
        remaining_count,
        passed_mastery_exam,
    })
}

/// Avalia a jogada do usuário na sessão tática (com validação multicamada: `cozy-chess`,
/// alternativas equivalentes, mate-em-1 legal e Syzygy), atualiza FSRS-5, rating adaptativo
/// e métricas separadas de posições conhecidas vs. inéditas.
pub fn submit_tactical_session_move(
    db_path: &Path,
    req: SubmitTacticalSessionMoveRequest,
) -> AppResult<TacticalValidationOutcome> {
    let before = get_tactical_session(db_path, req.session_id)?;
    if before.session.status != "active" {
        return Err("Esta sessão não está ativa (pausada, concluída ou cancelada).".into());
    }
    let Some(exercise) = before.current_exercise.clone() else {
        return Err("Nenhum exercício pendente nesta sessão.".into());
    };
    if exercise.id != req.exercise_id {
        return Err("O exercício enviado não corresponde ao exercício atual da sessão.".into());
    }

    let blind_mode = before.session.mode == "blind_calculation";
    let effective_hints = if before.session.allow_hints {
        req.hints_used
    } else {
        0
    };

    let val = validate_tactical_move(
        db_path,
        &exercise,
        &req.played_moves_uci,
        blind_mode,
        req.verify_with_syzygy || exercise.phase == "Endgame",
    )?;

    let ts = now_ms();
    let elapsed_i64 = req.elapsed_ms.min(600_000) as i64;

    let mut conn = connect(db_path)?;
    let prior_attempts: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_attempts WHERE exercise_id = ?1",
            [exercise.id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let was_known = prior_attempts > 0;

    // Atualiza estado FSRS-5 do exercício
    let card = FsrsCardState {
        state: SrsState::from_db(&exercise.srs_state),
        stability: exercise.srs_stability,
        difficulty: if exercise.srs_difficulty > 0.0 {
            exercise.srs_difficulty
        } else {
            5.0
        },
        reps: exercise.srs_reps,
        lapses: exercise.srs_lapses,
    };
    let rating = if !val.solved {
        FsrsRating::Again
    } else if effective_hints > 0 {
        FsrsRating::Hard
    } else if elapsed_i64 < 12_000 && !was_known {
        FsrsRating::Easy
    } else {
        FsrsRating::Good
    };
    let last_review_ms: Option<i64> = conn
        .query_row(
            "SELECT srs_last_review_ms FROM academy_exercises WHERE id = ?1",
            [exercise.id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .flatten();
    let elapsed_days = last_review_ms
        .map(|prev| ((ts - prev).max(0) as f64) / 86_400_000.0)
        .unwrap_or(0.0);
    let fsrs_out = schedule_review(card, rating, elapsed_days, DEFAULT_DESIRED_RETENTION);
    let next_due_ms = ts + (fsrs_out.scheduled_days * 86_400_000.0).round() as i64;

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    tx.execute(
        "UPDATE academy_exercises
         SET srs_state = ?1, srs_stability = ?2, srs_difficulty = ?3,
             srs_reps = ?4, srs_lapses = ?5, srs_due_at_ms = ?6,
             srs_last_review_ms = ?7, srs_scheduled_days = ?8
         WHERE id = ?9",
        params![
            fsrs_out.state.as_str(),
            fsrs_out.stability,
            fsrs_out.difficulty,
            i64::from(fsrs_out.reps),
            i64::from(fsrs_out.lapses),
            next_due_ms,
            ts,
            fsrs_out.scheduled_days,
            exercise.id,
        ],
    )
    .map_err(db_error)?;

    tx.execute(
        "INSERT INTO academy_attempts (
            exercise_id, mode, solved, attempts_count, hints_used, elapsed_ms,
            played_moves_json, used_equivalent_alt, fsrs_rating,
            stability_before, stability_after, difficulty_before, difficulty_after,
            retrievability_before, scheduled_days, attempted_at_ms
         ) VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            exercise.id,
            before.session.mode,
            i64::from(val.solved),
            i64::from(effective_hints),
            elapsed_i64,
            serde_json::to_string(&req.played_moves_uci).unwrap_or_else(|_| "[]".into()),
            i64::from(val.used_equivalent_alt),
            i64::from(rating.as_u8()),
            exercise.srs_stability,
            fsrs_out.stability,
            exercise.srs_difficulty,
            fsrs_out.difficulty,
            fsrs_out.retrievability,
            fsrs_out.scheduled_days,
            ts,
        ],
    )
    .map_err(db_error)?;

    let next_index = before.session.current_index + 1;
    let new_completed = before.session.completed_count + 1;
    let new_solved = before.session.solved_count + usize::from(val.solved);
    let new_wrong = before.session.wrong_count + usize::from(!val.solved);
    let new_hints = before.session.hints_used + effective_hints as usize;
    let new_elapsed = before.session.elapsed_ms + elapsed_i64;
    let new_lives = if before.session.lives_limit > 0 && !val.solved {
        (before.session.lives_remaining - 1).max(0)
    } else {
        before.session.lives_remaining
    };

    let out_of_lives = before.session.lives_limit > 0 && new_lives == 0;
    let out_of_time =
        before.session.time_limit_sec > 0 && new_elapsed >= before.session.time_limit_sec * 1000;
    let done = next_index >= before.session.target_count || out_of_lives || out_of_time;
    let next_status = if done { "completed" } else { "active" };
    let finished_at = if done { Some(ts) } else { None };

    tx.execute(
        "UPDATE tactical_sessions
         SET current_index = ?1, completed_count = ?2, solved_count = ?3,
             wrong_count = ?4, hints_used = ?5, elapsed_ms = ?6,
             lives_remaining = ?7, status = ?8, finished_at_ms = ?9
         WHERE id = ?10",
        params![
            next_index as i64,
            new_completed as i64,
            new_solved as i64,
            new_wrong as i64,
            new_hints as i64,
            new_elapsed,
            new_lives,
            next_status,
            finished_at,
            req.session_id,
        ],
    )
    .map_err(db_error)?;

    if before.session.mode == "speed_challenge" && done {
        tx.execute(
            "UPDATE tactical_user_profile
             SET best_speed_score = MAX(best_speed_score, ?1)
             WHERE id = 1",
            [new_solved as i64],
        )
        .map_err(db_error)?;
    }

    tx.commit().map_err(db_error)?;
    drop(conn);

    let (new_rating, rating_delta) = update_profile_recognition_metrics(
        db_path,
        was_known,
        val.solved,
        elapsed_i64,
        Some(exercise.difficulty_rating),
        effective_hints,
    )?;

    let session_detail = get_tactical_session(db_path, req.session_id)?;
    Ok(TacticalValidationOutcome {
        solved: val.solved,
        used_equivalent_alt: val.used_equivalent_alt,
        validation_source: val.validation_source,
        matched_move_san: val.matched_move_san,
        feedback: val.feedback,
        expected_line_san: exercise.solution_san,
        equivalent_alternatives: exercise.equivalent_first_moves,
        was_known_position: was_known,
        new_tactical_rating: new_rating,
        rating_delta,
        fsrs_scheduled_days: fsrs_out.scheduled_days,
        session_detail,
    })
}

pub fn update_tactical_session_status(
    db_path: &Path,
    session_id: i64,
    next_status: &str,
) -> AppResult<TacticalSessionDetail> {
    if !matches!(next_status, "active" | "paused" | "cancelled") {
        return Err("Status de sessão inválido.".into());
    }
    let ts = now_ms();
    let conn = connect(db_path)?;
    conn.execute(
        "UPDATE tactical_sessions
         SET status = ?1,
             finished_at_ms = CASE WHEN ?1 = 'cancelled' THEN ?2 ELSE finished_at_ms END
         WHERE id = ?3 AND status != 'completed'",
        params![next_status, ts, session_id],
    )
    .map_err(db_error)?;
    drop(conn);
    get_tactical_session(db_path, session_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::validate_fen;
    use cozy_chess::util::parse_uci_move;

    #[test]
    fn all_31_tactical_tracks_and_curated_exercises_are_legally_valid_via_cozy_chess() {
        let tracks = tracks::all_track_blueprints();
        assert_eq!(tracks.len(), 31, "31 trilhas cobrindo todos os 29 temas");

        for t in &tracks {
            let board = validate_fen(t.demo_fen)
                .unwrap_or_else(|e| panic!("Demo FEN inválida em '{}': {e}", t.slug));
            let mv = parse_uci_move(&board, t.demo_move_uci)
                .unwrap_or_else(|_| panic!("Demo move UCI inválido em '{}'", t.slug));
            assert!(
                board.is_legal(mv),
                "Demo move '{}' ilegal em '{}'",
                t.demo_move_uci,
                t.slug
            );
            assert!(t.intro_lesson_md.len() >= 80);
            assert!(!t.checklist.is_empty());
        }

        let exercises = tracks::curated_tactical_exercises();
        assert!(exercises.len() >= 31);
        for ex in &exercises {
            let mut board = validate_fen(ex.fen)
                .unwrap_or_else(|e| panic!("Exercício FEN inválido '{}': {e}", ex.key));
            for uci in ex.solution_uci {
                let mv = parse_uci_move(&board, uci)
                    .unwrap_or_else(|_| panic!("Solução '{}' inválida em '{}'", uci, ex.key));
                assert!(
                    board.is_legal(mv),
                    "Solução '{}' ilegal em '{}'",
                    uci,
                    ex.key
                );
                board.play_unchecked(mv);
            }
            let init = validate_fen(ex.fen).unwrap();
            for alt in ex.equivalent_first_uci {
                let mv = parse_uci_move(&init, alt)
                    .unwrap_or_else(|_| panic!("Alternativa '{}' inválida em '{}'", alt, ex.key));
                assert!(
                    init.is_legal(mv),
                    "Alternativa '{}' ilegal em '{}'",
                    alt,
                    ex.key
                );
            }
        }
    }

    #[test]
    fn adaptive_cycle_targets_accelerate_realistically_without_impractical_jumps() {
        let (d1, s1, _) = cycles::compute_adaptive_cycle_target(1, 100, 25, None);
        assert_eq!(d1, 4);
        assert!(s1 > 0);

        let high_acc = schema::RepetitionCycleSummary {
            id: 1,
            set_id: 1,
            cycle_number: 1,
            target_days: d1,
            target_duration_sec: s1,
            status: "completed".into(),
            current_index: 100,
            total_exercises: 100,
            solved_count: 92,
            wrong_count: 8,
            attempts_total: 100,
            hints_used: 0,
            total_elapsed_ms: 2_000_000,
            accuracy_pct: 92.0,
            avg_sec_per_puzzle: 20.0,
            retention_delta_pct: None,
            adaptation_note: String::new(),
            started_at_ms: 0,
            finished_at_ms: Some(1),
        };
        let (d2_fast, s2_fast, _) =
            cycles::compute_adaptive_cycle_target(2, 100, 25, Some(&high_acc));
        assert!(d2_fast < d1 && d2_fast >= 1);
        assert!(s2_fast < 2_000);

        let low_acc = schema::RepetitionCycleSummary {
            accuracy_pct: 58.0,
            ..high_acc
        };
        let (d2_gentle, s2_gentle, _) =
            cycles::compute_adaptive_cycle_target(2, 100, 25, Some(&low_acc));
        assert!(
            d2_gentle >= d2_fast,
            "precisão baixa não deve impor aceleração agressiva"
        );
        assert!(s2_gentle > s2_fast);
    }
}
