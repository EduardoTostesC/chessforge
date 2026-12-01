use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use time::{Date, OffsetDateTime};

use crate::{
    intelligence::{aggregator::IntelligenceQuery, generate_report},
    persistence::{connect, db_error},
    AppResult,
};

pub const COACH_PLAN_VERSION: &str = "cf-coach-v1";
const MS_PER_DAY: i64 = 86_400_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyPreferences {
    #[serde(default = "default_pref")]
    pub tactics: f64,
    #[serde(default = "default_pref")]
    pub calculation: f64,
    #[serde(default = "default_pref")]
    pub opening: f64,
    #[serde(default = "default_pref")]
    pub middlegame: f64,
    #[serde(default = "default_pref")]
    pub endgame: f64,
    #[serde(default = "default_pref")]
    pub review: f64,
}

fn default_pref() -> f64 {
    1.0
}

impl Default for StudyPreferences {
    fn default() -> Self {
        Self {
            tactics: 1.0,
            calculation: 1.0,
            opening: 1.0,
            middlegame: 1.0,
            endgame: 1.0,
            review: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoachProfile {
    pub daily_minutes: i32,
    pub training_days: Vec<String>,
    pub primary_modality: String,
    pub chess_goal: String,
    pub next_tournament_name: String,
    pub next_tournament_date: String,
    pub study_preferences: StudyPreferences,
    pub weekly_exercise_goal: i32,
    pub weekly_review_games_goal: i32,
    pub weekly_srs_goal: i32,
    pub updated_at_ms: i64,
}

impl Default for CoachProfile {
    fn default() -> Self {
        Self {
            daily_minutes: 45,
            training_days: vec![
                "mon".into(),
                "tue".into(),
                "wed".into(),
                "thu".into(),
                "fri".into(),
                "sat".into(),
            ],
            primary_modality: "Rapid".into(),
            chess_goal:
                "Reduzir erros recorrentes, consolidar repertório e melhorar precisão em finais"
                    .into(),
            next_tournament_name: String::new(),
            next_tournament_date: String::new(),
            study_preferences: StudyPreferences::default(),
            weekly_exercise_goal: 35,
            weekly_review_games_goal: 3,
            weekly_srs_goal: 40,
            updated_at_ms: now_ms(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PillarAllocation {
    pub pillar: String,
    pub label: String,
    pub share_pct: f64,
    pub daily_minutes: i32,
    pub weekly_minutes: i32,
    pub diagnostic_signal: f64,
    pub backlog_signal: f64,
    pub tournament_adjustment: f64,
    pub preference_weight: f64,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyRoutineBlock {
    pub order: usize,
    pub pillar: String,
    pub title: String,
    pub minutes: i32,
    pub action_description: String,
    pub target_view: String,
    pub target_category: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyDayPlan {
    pub day_code: String,
    pub day_label: String,
    pub total_minutes: i32,
    pub focus: String,
    pub blocks: Vec<DailyRoutineBlock>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyMilestone {
    pub week_number: usize,
    pub focus_title: String,
    pub objective: String,
    pub measurable_target: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoachSignalsSnapshot {
    pub analyzed_games: usize,
    pub unanalyzed_personal_games: usize,
    pub due_opening_srs: usize,
    pub due_academy_reviews: usize,
    pub recent_attempts_7d: usize,
    pub recent_solve_rate_7d: Option<f64>,
    pub top_weaknesses: Vec<String>,
    pub days_to_tournament: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdaptiveCoachPlan {
    pub id: i64,
    pub plan_version: String,
    pub generated_at_ms: i64,
    pub trigger_reason: String,
    pub daily_minutes: i32,
    pub training_days_count: usize,
    pub primary_modality: String,
    pub days_to_tournament: Option<i64>,
    pub disclaimer: String,
    pub allocations: Vec<PillarAllocation>,
    pub daily_routine: Vec<DailyRoutineBlock>,
    pub weekly_routine: Vec<WeeklyDayPlan>,
    pub monthly_milestones: Vec<MonthlyMilestone>,
    pub rationale: Vec<String>,
    pub signals: CoachSignalsSnapshot,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogCoachSessionRequest {
    pub plan_id: Option<i64>,
    pub date_ymd: Option<String>,
    pub block_pillar: String,
    pub title: String,
    pub planned_minutes: i32,
    pub completed_minutes: i32,
    #[serde(default = "default_true")]
    pub completed: bool,
    #[serde(default)]
    pub notes: String,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoachSessionLogRow {
    pub id: i64,
    pub plan_id: Option<i64>,
    pub date_ymd: String,
    pub block_pillar: String,
    pub title: String,
    pub planned_minutes: i32,
    pub completed_minutes: i32,
    pub completed: bool,
    pub notes: String,
    pub logged_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoachEvolutionReport {
    pub profile: CoachProfile,
    pub active_plan: AdaptiveCoachPlan,
    pub plan_history_count: usize,
    pub adherence_7d_pct: Option<f64>,
    pub planned_minutes_7d: i32,
    pub completed_minutes_7d: i32,
    pub exercises_solved_7d: usize,
    pub srs_reviews_7d: usize,
    pub games_analyzed_7d: usize,
    pub weekly_exercise_progress_pct: f64,
    pub weekly_srs_progress_pct: f64,
    pub weekly_games_progress_pct: f64,
    pub recent_sessions: Vec<CoachSessionLogRow>,
    pub adaptation_notices: Vec<String>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn today_ymd() -> String {
    let dt = OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}",
        dt.year(),
        u8::from(dt.month()),
        dt.day()
    )
}

fn parse_days_to_tournament(date_str: &str) -> Option<i64> {
    let trimmed = date_str.trim();
    if trimmed.len() != 10 {
        return None;
    }
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let year: i32 = parts[0].parse().ok()?;
    let month_u8: u8 = parts[1].parse().ok()?;
    let day: u8 = parts[2].parse().ok()?;
    let month = time::Month::try_from(month_u8).ok()?;
    let target = Date::from_calendar_date(year, month, day).ok()?;
    let today = OffsetDateTime::now_utc().date();
    let diff = (target - today).whole_days();
    if diff >= 0 {
        Some(diff)
    } else {
        None
    }
}

/// Carrega o perfil do Treinador Adaptativo (criando o padrão local caso ainda não exista).
pub fn get_coach_profile(path: &Path) -> AppResult<CoachProfile> {
    let conn = connect(path)?;
    let row = conn
        .query_row(
            "SELECT daily_minutes, training_days_json, primary_modality, chess_goal,
                    next_tournament_name, next_tournament_date, study_preferences_json,
                    weekly_exercise_goal, weekly_review_games_goal, weekly_srs_goal, updated_at_ms
             FROM coach_profiles WHERE id = 1",
            [],
            |r| {
                let days_json: String = r.get(1)?;
                let pref_json: String = r.get(6)?;
                Ok(CoachProfile {
                    daily_minutes: r.get(0)?,
                    training_days: serde_json::from_str(&days_json).unwrap_or_else(|_| {
                        vec![
                            "mon".into(),
                            "tue".into(),
                            "wed".into(),
                            "thu".into(),
                            "fri".into(),
                            "sat".into(),
                        ]
                    }),
                    primary_modality: r.get(2)?,
                    chess_goal: r.get(3)?,
                    next_tournament_name: r.get(4)?,
                    next_tournament_date: r.get(5)?,
                    study_preferences: serde_json::from_str(&pref_json).unwrap_or_default(),
                    weekly_exercise_goal: r.get(7)?,
                    weekly_review_games_goal: r.get(8)?,
                    weekly_srs_goal: r.get(9)?,
                    updated_at_ms: r.get(10)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(row.unwrap_or_default())
}

/// Salva a configuração do Treinador Adaptativo e gera imediatamente um plano atualizado.
pub fn save_coach_profile(path: &Path, mut profile: CoachProfile) -> AppResult<AdaptiveCoachPlan> {
    profile.daily_minutes = profile.daily_minutes.clamp(10, 360);
    profile.weekly_exercise_goal = profile.weekly_exercise_goal.clamp(5, 500);
    profile.weekly_review_games_goal = profile.weekly_review_games_goal.clamp(1, 50);
    profile.weekly_srs_goal = profile.weekly_srs_goal.clamp(5, 500);
    if !matches!(
        profile.primary_modality.as_str(),
        "Classical" | "Rapid" | "Blitz"
    ) {
        profile.primary_modality = "Rapid".into();
    }
    let valid_days = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    profile
        .training_days
        .retain(|d| valid_days.contains(&d.as_str()));
    if profile.training_days.is_empty() {
        profile.training_days = vec!["mon".into(), "wed".into(), "fri".into()];
    }
    let clamp_pref = |v: f64| v.clamp(0.5, 1.5);
    profile.study_preferences = StudyPreferences {
        tactics: clamp_pref(profile.study_preferences.tactics),
        calculation: clamp_pref(profile.study_preferences.calculation),
        opening: clamp_pref(profile.study_preferences.opening),
        middlegame: clamp_pref(profile.study_preferences.middlegame),
        endgame: clamp_pref(profile.study_preferences.endgame),
        review: clamp_pref(profile.study_preferences.review),
    };
    profile.chess_goal = profile.chess_goal.trim().chars().take(240).collect();
    if profile.chess_goal.is_empty() {
        profile.chess_goal = CoachProfile::default().chess_goal;
    }
    profile.next_tournament_name = profile
        .next_tournament_name
        .trim()
        .chars()
        .take(120)
        .collect();
    profile.next_tournament_date = profile
        .next_tournament_date
        .trim()
        .chars()
        .take(10)
        .collect();
    profile.updated_at_ms = now_ms();

    let conn = connect(path)?;
    conn.execute(
        "INSERT INTO coach_profiles (
            id, daily_minutes, training_days_json, primary_modality, chess_goal,
            next_tournament_name, next_tournament_date, study_preferences_json,
            weekly_exercise_goal, weekly_review_games_goal, weekly_srs_goal, updated_at_ms
         ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET
            daily_minutes = excluded.daily_minutes,
            training_days_json = excluded.training_days_json,
            primary_modality = excluded.primary_modality,
            chess_goal = excluded.chess_goal,
            next_tournament_name = excluded.next_tournament_name,
            next_tournament_date = excluded.next_tournament_date,
            study_preferences_json = excluded.study_preferences_json,
            weekly_exercise_goal = excluded.weekly_exercise_goal,
            weekly_review_games_goal = excluded.weekly_review_games_goal,
            weekly_srs_goal = excluded.weekly_srs_goal,
            updated_at_ms = excluded.updated_at_ms",
        params![
            profile.daily_minutes,
            serde_json::to_string(&profile.training_days).unwrap_or_else(|_| "[]".into()),
            profile.primary_modality,
            profile.chess_goal,
            profile.next_tournament_name,
            profile.next_tournament_date,
            serde_json::to_string(&profile.study_preferences).unwrap_or_else(|_| "{}".into()),
            profile.weekly_exercise_goal,
            profile.weekly_review_games_goal,
            profile.weekly_srs_goal,
            profile.updated_at_ms,
        ],
    )
    .map_err(db_error)?;
    drop(conn);

    generate_adaptive_plan(path, "profile_updated")
}

/// Gera e persiste um novo plano adaptativo (`cf-coach-v1`) consumindo evidências reais do
/// Player Intelligence (recorrência, gravidade e confiança), do Opening Intelligence (revisões
/// FSRS-5 atrasadas) e da ChessForge Academy (retenção e histórico de exercícios).
pub fn generate_adaptive_plan(path: &Path, trigger_reason: &str) -> AppResult<AdaptiveCoachPlan> {
    let profile = get_coach_profile(path)?;
    let now = now_ms();
    let since_7d = now - 7 * MS_PER_DAY;
    let days_to_tournament = parse_days_to_tournament(&profile.next_tournament_date);

    // 1) Coleta diagnóstico real do Player Intelligence (filtrado pela modalidade principal quando houver amostra).
    let mut intel_report = generate_report(
        path,
        &IntelligenceQuery {
            modality: Some(profile.primary_modality.clone()),
            ..Default::default()
        },
    )
    .ok();
    if intel_report
        .as_ref()
        .map(|r| r.aggregated.quality.analyzed_games)
        .unwrap_or(0)
        == 0
    {
        intel_report = generate_report(path, &IntelligenceQuery::default()).ok();
    }

    let mut diag_signal: HashMap<&str, f64> = HashMap::from([
        ("tactics", 0.0),
        ("calculation", 0.0),
        ("opening", 0.0),
        ("middlegame", 0.0),
        ("endgame", 0.0),
        ("review", 0.0),
    ]);
    let mut top_weaknesses = Vec::new();
    let mut analyzed_games = 0usize;

    if let Some(ref report) = intel_report {
        analyzed_games = report.aggregated.quality.analyzed_games;
        for w in &report.priorities {
            if top_weaknesses.len() < 4 && w.priority_score >= 15.0 {
                top_weaknesses.push(format!(
                    "{} (prioridade {:.0}/100, conf. {:.0}%)",
                    w.label,
                    w.priority_score,
                    w.avg_confidence * 100.0
                ));
            }
            // Peso ponderado pela prioridade explicável (recorrência+gravidade+atualidade+confiança)
            // e pela confiança direta do detector.
            let weighted =
                ((w.priority_score / 100.0) * (0.5 + 0.5 * w.avg_confidence)).clamp(0.0, 1.0);
            let target_pillar = map_weakness_to_pillar(w.pattern.as_str());
            let entry = diag_signal.entry(target_pillar).or_insert(0.0);
            if weighted > *entry {
                *entry = weighted;
            } else {
                *entry = (*entry + weighted * 0.25).min(1.0);
            }
        }
    }

    // 2) Coleta sinais de backlog de revisões FSRS-5, exercícios atrasados e partidas não analisadas.
    let conn = connect(path)?;
    let unanalyzed_personal_games: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM games WHERE ownership = 'personal' AND analysis_status != 'analyzed'",
            [],
            |r| Ok(r.get::<_, i64>(0)? as usize),
        )
        .map_err(db_error)?;
    let due_opening_srs: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM srs_cards WHERE due_ms <= ?1",
            params![now],
            |r| Ok(r.get::<_, i64>(0)? as usize),
        )
        .map_err(db_error)?;
    let due_academy_reviews: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_exercises WHERE srs_reps > 0 AND srs_due_at_ms <= ?1",
            params![now],
            |r| Ok(r.get::<_, i64>(0)? as usize),
        )
        .map_err(db_error)?;
    let (recent_attempts_7d, recent_solved_7d): (usize, usize) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(solved), 0) FROM academy_attempts WHERE attempted_at_ms >= ?1",
            params![since_7d],
            |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize)),
        )
        .map_err(db_error)?;

    let recent_solve_rate_7d = if recent_attempts_7d > 0 {
        Some(((recent_solved_7d as f64 / recent_attempts_7d as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    // Taxa de acerto recente por categoria na Academy para reforçar pilares com baixa retenção!
    let mut low_accuracy_boost: HashMap<&str, f64> = HashMap::new();
    for (cat, pillar) in [
        ("tactics", "tactics"),
        ("calculation", "calculation"),
        ("endgame", "endgame"),
        ("defense", "middlegame"),
        ("advantage_conversion", "middlegame"),
        ("opening", "opening"),
    ] {
        let (cnt, solved): (usize, usize) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(a.solved), 0)
                 FROM academy_attempts a
                 JOIN academy_exercises e ON e.id = a.exercise_id
                 WHERE e.category = ?1 AND a.attempted_at_ms >= ?2",
                params![cat, since_7d],
                |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize)),
            )
            .map_err(db_error)?;
        if cnt >= 3 {
            let acc = solved as f64 / cnt as f64;
            if acc < 0.70 {
                let penalty = (0.70 - acc).min(0.40);
                let cur = low_accuracy_boost.entry(pillar).or_insert(0.0);
                *cur = (*cur + penalty).min(0.5);
            }
        }
    }

    // 3) Baselines dependentes da modalidade competitiva principal.
    let baselines: [(&str, &str, f64, f64); 6] = match profile.primary_modality.as_str() {
        "Classical" => [
            ("tactics", "Tática", 0.16, profile.study_preferences.tactics),
            (
                "calculation",
                "Cálculo",
                0.22,
                profile.study_preferences.calculation,
            ),
            (
                "opening",
                "Abertura e Repertório",
                0.16,
                profile.study_preferences.opening,
            ),
            (
                "middlegame",
                "Meio-jogo, Defesa e Conversão",
                0.16,
                profile.study_preferences.middlegame,
            ),
            ("endgame", "Finais", 0.16, profile.study_preferences.endgame),
            (
                "review",
                "Revisão de Partidas e SRS",
                0.14,
                profile.study_preferences.review,
            ),
        ],
        "Blitz" => [
            ("tactics", "Tática", 0.26, profile.study_preferences.tactics),
            (
                "calculation",
                "Cálculo",
                0.14,
                profile.study_preferences.calculation,
            ),
            (
                "opening",
                "Abertura e Repertório",
                0.20,
                profile.study_preferences.opening,
            ),
            (
                "middlegame",
                "Meio-jogo, Defesa e Conversão",
                0.14,
                profile.study_preferences.middlegame,
            ),
            ("endgame", "Finais", 0.12, profile.study_preferences.endgame),
            (
                "review",
                "Revisão de Partidas e SRS",
                0.14,
                profile.study_preferences.review,
            ),
        ],
        _ => [
            // Rapid (padrão equilibrado)
            ("tactics", "Tática", 0.22, profile.study_preferences.tactics),
            (
                "calculation",
                "Cálculo",
                0.18,
                profile.study_preferences.calculation,
            ),
            (
                "opening",
                "Abertura e Repertório",
                0.17,
                profile.study_preferences.opening,
            ),
            (
                "middlegame",
                "Meio-jogo, Defesa e Conversão",
                0.15,
                profile.study_preferences.middlegame,
            ),
            ("endgame", "Finais", 0.14, profile.study_preferences.endgame),
            (
                "review",
                "Revisão de Partidas e SRS",
                0.14,
                profile.study_preferences.review,
            ),
        ],
    };

    // 4) Calcula peso normalizado W_k = clamp((b_k + 0.30*D_k + 0.22*B_k + T_k) * P_k, 0.05, 0.45).
    let mut raw_entries: Vec<(&str, &str, f64, f64, f64, f64, f64)> = Vec::with_capacity(6);
    for (pillar, label, base, pref) in baselines {
        let d_k = diag_signal.get(pillar).copied().unwrap_or(0.0);
        let b_k = match pillar {
            "opening" => ((due_opening_srs as f64 / 20.0).min(1.0)
                + low_accuracy_boost.get("opening").copied().unwrap_or(0.0))
            .min(1.0),
            "review" => (((due_academy_reviews + due_opening_srs) as f64 / 30.0).min(0.7)
                + (unanalyzed_personal_games as f64 / 15.0).min(0.3))
            .min(1.0),
            other => low_accuracy_boost.get(other).copied().unwrap_or(0.0),
        };
        let t_k = tournament_adjustment(pillar, days_to_tournament);
        let raw_w = ((base + 0.30 * d_k + 0.22 * b_k + t_k) * pref).clamp(0.05, 0.45);
        raw_entries.push((pillar, label, raw_w, d_k, b_k, t_k, pref));
    }

    let sum_w: f64 = raw_entries.iter().map(|e| e.2).sum();
    let days_count = profile.training_days.len().max(1);
    let mut allocations: Vec<PillarAllocation> = Vec::with_capacity(6);
    let mut allocated_minutes = 0i32;

    for (idx, (pillar, label, raw_w, d_k, b_k, t_k, pref)) in raw_entries.iter().enumerate() {
        let norm = if sum_w > 0.0 {
            raw_w / sum_w
        } else {
            1.0 / 6.0
        };
        let share_pct = (norm * 1000.0).round() / 10.0;
        let mins = if idx + 1 == raw_entries.len() {
            (profile.daily_minutes - allocated_minutes).max(1)
        } else {
            ((f64::from(profile.daily_minutes) * norm).round() as i32).max(1)
        };
        allocated_minutes += mins;

        let reason = build_pillar_reason(
            pillar,
            *d_k,
            *b_k,
            *t_k,
            due_opening_srs,
            due_academy_reviews,
            unanalyzed_personal_games,
        );
        allocations.push(PillarAllocation {
            pillar: (*pillar).to_owned(),
            label: (*label).to_owned(),
            share_pct,
            daily_minutes: mins,
            weekly_minutes: mins * (days_count as i32),
            diagnostic_signal: (*d_k * 100.0).round() / 100.0,
            backlog_signal: (*b_k * 100.0).round() / 100.0,
            tournament_adjustment: (*t_k * 100.0).round() / 100.0,
            preference_weight: (*pref * 100.0).round() / 100.0,
            reason,
        });
    }

    // Ajusta eventual sobra/falta de 1 minuto no maior pilar para soma exata == daily_minutes.
    let total_alloc: i32 = allocations.iter().map(|a| a.daily_minutes).sum();
    let diff = profile.daily_minutes - total_alloc;
    if diff != 0 {
        if let Some(max_p) = allocations.iter_mut().max_by_key(|a| a.daily_minutes) {
            max_p.daily_minutes = (max_p.daily_minutes + diff).max(1);
            max_p.weekly_minutes = max_p.daily_minutes * (days_count as i32);
        }
    }

    // 5) Monta rotina diária, semanal e marcos mensais.
    let daily_routine = build_daily_routine(&allocations, due_opening_srs, due_academy_reviews);
    let weekly_routine = build_weekly_routine(&profile, &allocations);
    let monthly_milestones = build_monthly_milestones(&profile, &allocations, days_to_tournament);

    let mut rationale = vec![format!(
        "Distribuição baseada na modalidade principal {} ({} min/dia em {} dia(s)/semana).",
        profile.primary_modality, profile.daily_minutes, days_count
    )];
    if !top_weaknesses.is_empty() {
        rationale.push(format!(
            "Fraquezas priorizadas pelo Player Intelligence: {}.",
            top_weaknesses.join("; ")
        ));
    } else {
        rationale.push(
            "Ainda há poucas partidas analisadas; o plano usa a distribuição de base e se ajustará automaticamente conforme novas análises forem concluídas.".into(),
        );
    }
    if due_opening_srs > 0 || due_academy_reviews > 0 {
        rationale.push(format!(
            "Backlog ativo de repetição espaçada FSRS-5: {due_opening_srs} cartão(ões) de abertura e {due_academy_reviews} exercício(s) vencidos."
        ));
    }
    if let Some(days) = days_to_tournament {
        if days <= 21 {
            rationale.push(format!(
                "Modo preparação de torneio ({}, em {days} dia(s)): prioridade reforçada em consolidação de repertório, tática afiada e revisão de partidas, evitando mudanças arriscadas de última hora.",
                if profile.next_tournament_name.is_empty() { "próximo evento" } else { &profile.next_tournament_name }
            ));
        } else {
            rationale.push(format!(
                "Próximo torneio ({}, em {days} dia(s)): janela ampla para fortalecer cálculo profundo, finais e correção estrutural.",
                if profile.next_tournament_name.is_empty() { "evento planejado" } else { &profile.next_tournament_name }
            ));
        }
    }

    let signals = CoachSignalsSnapshot {
        analyzed_games,
        unanalyzed_personal_games,
        due_opening_srs,
        due_academy_reviews,
        recent_attempts_7d,
        recent_solve_rate_7d,
        top_weaknesses,
        days_to_tournament,
    };

    let disclaimer = "Compromisso técnico ChessForge: este plano organiza hábitos verificáveis a partir de suas partidas e revisões FSRS-5, sem prometer ganhos específicos de rating.".to_owned();

    conn.execute(
        "INSERT INTO coach_plans (
            plan_version, generated_at_ms, trigger_reason, daily_minutes,
            training_days_count, primary_modality, days_to_tournament,
            allocation_json, daily_routine_json, weekly_routine_json,
            monthly_milestones_json, rationale_json, signals_snapshot_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            COACH_PLAN_VERSION,
            now,
            trigger_reason,
            profile.daily_minutes,
            days_count as i64,
            profile.primary_modality,
            days_to_tournament,
            serde_json::to_string(&allocations).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&daily_routine).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&weekly_routine).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&monthly_milestones).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&rationale).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&signals).unwrap_or_else(|_| "{}".into()),
        ],
    )
    .map_err(db_error)?;
    let plan_id = conn.last_insert_rowid();

    Ok(AdaptiveCoachPlan {
        id: plan_id,
        plan_version: COACH_PLAN_VERSION.to_owned(),
        generated_at_ms: now,
        trigger_reason: trigger_reason.to_owned(),
        daily_minutes: profile.daily_minutes,
        training_days_count: days_count,
        primary_modality: profile.primary_modality,
        days_to_tournament,
        disclaimer,
        allocations,
        daily_routine,
        weekly_routine,
        monthly_milestones,
        rationale,
        signals,
    })
}

/// Registra conclusão/aderência de um bloco de estudo no histórico local do Treinador Adaptativo.
pub fn log_coach_session(
    path: &Path,
    req: LogCoachSessionRequest,
) -> AppResult<CoachSessionLogRow> {
    let conn = connect(path)?;
    let now = now_ms();
    let date_ymd = req
        .date_ymd
        .as_deref()
        .map(str::trim)
        .filter(|s| s.len() == 10)
        .map(str::to_owned)
        .unwrap_or_else(today_ymd);
    let planned = req.planned_minutes.clamp(0, 360);
    let completed_mins = req.completed_minutes.clamp(0, 360);

    conn.execute(
        "INSERT INTO coach_session_logs (
            plan_id, date_ymd, block_pillar, title, planned_minutes,
            completed_minutes, completed, notes, logged_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            req.plan_id,
            date_ymd,
            req.block_pillar.trim(),
            req.title.trim(),
            planned,
            completed_mins,
            i64::from(req.completed),
            req.notes.trim(),
            now,
        ],
    )
    .map_err(db_error)?;

    Ok(CoachSessionLogRow {
        id: conn.last_insert_rowid(),
        plan_id: req.plan_id,
        date_ymd,
        block_pillar: req.block_pillar.trim().to_owned(),
        title: req.title.trim().to_owned(),
        planned_minutes: planned,
        completed_minutes: completed_mins,
        completed: req.completed,
        notes: req.notes.trim().to_owned(),
        logged_at_ms: now,
    })
}

/// Retorna o relatório completo do Treinador Adaptativo: perfil, plano ativo (recalculado
/// automaticamente se novas partidas, erros ou revisões alteraram os sinais), metas semanais,
/// aderência nos últimos 7 dias e histórico de sessões.
pub fn get_coach_report(path: &Path) -> AppResult<CoachEvolutionReport> {
    let profile = get_coach_profile(path)?;
    let conn = connect(path)?;
    let now = now_ms();
    let since_7d = now - 7 * MS_PER_DAY;

    let latest_plan = load_latest_plan(&conn)?;
    let latest_activity_ms: i64 = {
        let last_attempt: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(attempted_at_ms), 0) FROM academy_attempts",
                [],
                |r| r.get(0),
            )
            .map_err(db_error)?;
        let last_srs: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(reviewed_at_ms), 0) FROM srs_review_logs",
                [],
                |r| r.get(0),
            )
            .map_err(db_error)?;
        let last_analysis: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(updated_at_ms), 0) FROM game_analyses",
                [],
                |r| r.get(0),
            )
            .map_err(db_error)?;
        last_attempt
            .max(last_srs)
            .max(last_analysis)
            .max(profile.updated_at_ms)
    };
    drop(conn);

    // Adaptação automática: gera novo plano se não houver nenhum ou se houver novas partidas,
    // análises, exercícios resolvidos ou revisões desde o último plano salvo!
    let mut adaptation_notices = Vec::new();
    let active_plan = match latest_plan {
        Some(plan) if plan.generated_at_ms >= latest_activity_ms => plan,
        Some(_) => {
            adaptation_notices.push(
                "Plano recalculado automaticamente com base em novas partidas analisadas, exercícios resolvidos ou revisões FSRS-5 recentes.".into(),
            );
            generate_adaptive_plan(path, "auto_adapted_new_evidence")?
        }
        None => {
            adaptation_notices.push(
                "Plano inicial gerado com base na sua configuração e evidências locais.".into(),
            );
            generate_adaptive_plan(path, "initial_generation")?
        }
    };

    let conn = connect(path)?;
    let plan_history_count: usize = conn
        .query_row("SELECT COUNT(*) FROM coach_plans", [], |r| {
            Ok(r.get::<_, i64>(0)? as usize)
        })
        .map_err(db_error)?;

    let exercises_solved_7d: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_attempts WHERE solved = 1 AND attempted_at_ms >= ?1",
            params![since_7d],
            |r| Ok(r.get::<_, i64>(0)? as usize),
        )
        .map_err(db_error)?;
    let srs_reviews_7d: usize = conn
        .query_row(
            "SELECT
                (SELECT COUNT(*) FROM srs_review_logs WHERE reviewed_at_ms >= ?1)
              + (SELECT COUNT(*) FROM academy_attempts WHERE attempted_at_ms >= ?1)",
            params![since_7d],
            |r| Ok(r.get::<_, i64>(0)? as usize),
        )
        .map_err(db_error)?;
    let games_analyzed_7d: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM game_analyses WHERE status = 'completed' AND updated_at_ms >= ?1",
            params![since_7d],
            |r| Ok(r.get::<_, i64>(0)? as usize),
        )
        .map_err(db_error)?;

    let (completed_minutes_7d, logged_planned_7d): (i32, i32) = conn
        .query_row(
            "SELECT COALESCE(SUM(completed_minutes), 0), COALESCE(SUM(planned_minutes), 0)
             FROM coach_session_logs WHERE logged_at_ms >= ?1",
            params![since_7d],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(db_error)?;

    let weekly_planned_target = profile.daily_minutes * (profile.training_days.len().max(1) as i32);
    let planned_minutes_7d = logged_planned_7d.max(weekly_planned_target);
    let adherence_7d_pct = if planned_minutes_7d > 0 && completed_minutes_7d > 0 {
        Some(
            ((f64::from(completed_minutes_7d) / f64::from(planned_minutes_7d)) * 1000.0)
                .round()
                .min(1000.0)
                / 10.0,
        )
    } else if completed_minutes_7d == 0 {
        Some(0.0)
    } else {
        None
    };

    let mut recent_sessions = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, plan_id, date_ymd, block_pillar, title, planned_minutes,
                        completed_minutes, completed, notes, logged_at_ms
                 FROM coach_session_logs
                 ORDER BY logged_at_ms DESC LIMIT 20",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(CoachSessionLogRow {
                    id: r.get(0)?,
                    plan_id: r.get(1)?,
                    date_ymd: r.get(2)?,
                    block_pillar: r.get(3)?,
                    title: r.get(4)?,
                    planned_minutes: r.get(5)?,
                    completed_minutes: r.get(6)?,
                    completed: r.get::<_, i64>(7)? != 0,
                    notes: r.get(8)?,
                    logged_at_ms: r.get(9)?,
                })
            })
            .map_err(db_error)?;
        for row in rows {
            recent_sessions.push(row.map_err(db_error)?);
        }
    }

    if active_plan.signals.due_opening_srs + active_plan.signals.due_academy_reviews > 15 {
        adaptation_notices.push(
            "Há revisões FSRS-5 acumuladas — priorize zerar os cartões vencidos antes de adicionar linhas novas.".into(),
        );
    }

    let pct = |done: usize, goal: i32| {
        if goal <= 0 {
            0.0
        } else {
            ((done as f64 / f64::from(goal)) * 1000.0)
                .round()
                .min(1000.0)
                / 10.0
        }
    };

    Ok(CoachEvolutionReport {
        weekly_exercise_progress_pct: pct(exercises_solved_7d, profile.weekly_exercise_goal),
        weekly_srs_progress_pct: pct(srs_reviews_7d, profile.weekly_srs_goal),
        weekly_games_progress_pct: pct(games_analyzed_7d, profile.weekly_review_games_goal),
        profile,
        active_plan,
        plan_history_count,
        adherence_7d_pct,
        planned_minutes_7d,
        completed_minutes_7d,
        exercises_solved_7d,
        srs_reviews_7d,
        games_analyzed_7d,
        recent_sessions,
        adaptation_notices,
    })
}

fn load_latest_plan(conn: &rusqlite::Connection) -> AppResult<Option<AdaptiveCoachPlan>> {
    conn.query_row(
        "SELECT id, plan_version, generated_at_ms, trigger_reason, daily_minutes,
                training_days_count, primary_modality, days_to_tournament,
                allocation_json, daily_routine_json, weekly_routine_json,
                monthly_milestones_json, rationale_json, signals_snapshot_json
         FROM coach_plans ORDER BY id DESC LIMIT 1",
        [],
        |r| {
            let alloc_j: String = r.get(8)?;
            let daily_j: String = r.get(9)?;
            let weekly_j: String = r.get(10)?;
            let monthly_j: String = r.get(11)?;
            let rat_j: String = r.get(12)?;
            let sig_j: String = r.get(13)?;
            Ok(AdaptiveCoachPlan {
                id: r.get(0)?,
                plan_version: r.get(1)?,
                generated_at_ms: r.get(2)?,
                trigger_reason: r.get(3)?,
                daily_minutes: r.get(4)?,
                training_days_count: r.get::<_, i64>(5)?.max(1) as usize,
                primary_modality: r.get(6)?,
                days_to_tournament: r.get(7)?,
                disclaimer: "Compromisso técnico ChessForge: este plano organiza hábitos verificáveis a partir de suas partidas e revisões FSRS-5, sem prometer ganhos específicos de rating.".into(),
                allocations: serde_json::from_str(&alloc_j).unwrap_or_default(),
                daily_routine: serde_json::from_str(&daily_j).unwrap_or_default(),
                weekly_routine: serde_json::from_str(&weekly_j).unwrap_or_default(),
                monthly_milestones: serde_json::from_str(&monthly_j).unwrap_or_default(),
                rationale: serde_json::from_str(&rat_j).unwrap_or_default(),
                signals: serde_json::from_str(&sig_j).unwrap_or(CoachSignalsSnapshot {
                    analyzed_games: 0,
                    unanalyzed_personal_games: 0,
                    due_opening_srs: 0,
                    due_academy_reviews: 0,
                    recent_attempts_7d: 0,
                    recent_solve_rate_7d: None,
                    top_weaknesses: Vec::new(),
                    days_to_tournament: None,
                }),
            })
        },
    )
    .optional()
    .map_err(db_error)
}

fn map_weakness_to_pillar(pattern: &str) -> &'static str {
    match pattern {
        "hanging_piece" | "material_loss" | "fork" | "pin" | "skewer" | "discovered_attack"
        | "unanswered_threat" => "tactics",
        "missed_mate" | "clock_pressure_error" | "time_management" => "calculation",
        "opening_error" => "opening",
        "endgame_error" | "passed_pawn" => "endgame",
        "king_safety"
        | "pawn_structure"
        | "piece_activity"
        | "unfavorable_trade"
        | "advantage_conversion"
        | "inferior_defense" => "middlegame",
        _ => "review",
    }
}

fn tournament_adjustment(pillar: &str, days_to_tournament: Option<i64>) -> f64 {
    let Some(days) = days_to_tournament else {
        return 0.0;
    };
    if days <= 14 {
        match pillar {
            "opening" => 0.06,     // Consolidação final do repertório já treinado
            "tactics" => 0.05,     // Agudeza tática imediata
            "review" => 0.04,      // Zerar revisões pendentes
            "middlegame" => -0.05, // Evita reconstrução pesada às vésperas
            "endgame" => -0.02,
            _ => 0.0,
        }
    } else if days <= 45 {
        match pillar {
            "calculation" | "endgame" => 0.03,
            "opening" => 0.02,
            _ => 0.0,
        }
    } else {
        0.0
    }
}

fn build_pillar_reason(
    pillar: &str,
    diag: f64,
    backlog: f64,
    tourn: f64,
    due_opening: usize,
    due_academy: usize,
    unanalyzed: usize,
) -> String {
    let mut parts = Vec::new();
    if diag >= 0.35 {
        parts.push(format!(
            "alta prioridade diagnóstica ({:.0}%)",
            diag * 100.0
        ));
    } else if diag >= 0.15 {
        parts.push(format!(
            "ocorrência moderada nos diagnósticos ({:.0}%)",
            diag * 100.0
        ));
    }
    if backlog >= 0.25 {
        match pillar {
            "opening" => parts.push(format!("{due_opening} cartão(ões) de repertório vencidos")),
            "review" => parts.push(format!(
                "{} revisões FSRS-5 e {} partida(s) pendentes",
                due_opening + due_academy,
                unanalyzed
            )),
            _ => parts.push("taxa de acerto recente abaixo de 70% na Academia".into()),
        }
    }
    if tourn > 0.01 {
        parts.push("reforço de preparação para torneio próximo".into());
    } else if tourn < -0.01 {
        parts.push("carga suavizada na reta final pré-torneio".into());
    }
    if parts.is_empty() {
        "Manutenção equilibrada conforme modalidade competitiva e preferência configurada.".into()
    } else {
        format!("Ajustado por: {}.", parts.join("; "))
    }
}

fn build_daily_routine(
    allocations: &[PillarAllocation],
    due_opening_srs: usize,
    due_academy_reviews: usize,
) -> Vec<DailyRoutineBlock> {
    let mut blocks = Vec::new();
    let order = [
        "review",
        "tactics",
        "calculation",
        "opening",
        "middlegame",
        "endgame",
    ];
    for (idx, pillar_key) in order.iter().enumerate() {
        let Some(alloc) = allocations.iter().find(|a| a.pillar == *pillar_key) else {
            continue;
        };
        if alloc.daily_minutes <= 0 {
            continue;
        }
        let (title, desc, target_view, target_cat) = match *pillar_key {
            "review" => (
                "Aquecimento SRS e revisão de partidas".into(),
                format!(
                    "Resolver revisões vencidas ({due_academy_reviews} na Academia / {due_opening_srs} em Aberturas) e revisar 1 momento crítico de partida própria."
                ),
                "academy".into(),
                Some("own_game_review".into()),
            ),
            "tactics" => (
                "Laboratório de tática dirigida".into(),
                "Resolver exercícios focados nos motivos mais recorrentes sem palpites apressados.".into(),
                "academy".into(),
                Some("tactics".into()),
            ),
            "calculation" => (
                "Laboratório de cálculo sem mover peças".into(),
                "Visualizar linhas forçadas completas antes de submeter a sequência.".into(),
                "academy".into(),
                Some("calculation".into()),
            ),
            "opening" => (
                "Treino ativo de repertório FSRS-5".into(),
                "Praticar desvios reais das suas partidas e revisar linhas preferidas.".into(),
                "openings".into(),
                None,
            ),
            "middlegame" => (
                "Defesa, conversão de vantagem e prática vs. engine".into(),
                "Treinar posições críticas de conversão/defesa e testar planos contra Stockfish.".into(),
                "academy".into(),
                Some("advantage_conversion".into()),
            ),
            _ => (
                "Treino técnico de finais".into(),
                "Praticar finais de peões, torres e peças menores com validação contra engine.".into(),
                "academy".into(),
                Some("endgame".into()),
            ),
        };
        blocks.push(DailyRoutineBlock {
            order: idx + 1,
            pillar: alloc.pillar.clone(),
            title,
            minutes: alloc.daily_minutes,
            action_description: desc,
            target_view,
            target_category: target_cat,
        });
    }
    blocks
}

fn day_label(code: &str) -> &str {
    match code {
        "mon" => "Segunda-feira",
        "tue" => "Terça-feira",
        "wed" => "Quarta-feira",
        "thu" => "Quinta-feira",
        "fri" => "Sexta-feira",
        "sat" => "Sábado",
        "sun" => "Domingo",
        _ => code,
    }
}

fn build_weekly_routine(
    profile: &CoachProfile,
    allocations: &[PillarAllocation],
) -> Vec<WeeklyDayPlan> {
    let daily_base = build_daily_routine(allocations, 0, 0);
    let mut ranked: Vec<&PillarAllocation> = allocations.iter().collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.daily_minutes));

    profile
        .training_days
        .iter()
        .enumerate()
        .map(|(i, code)| {
            let focus = match i % 3 {
                0 => format!(
                    "Ênfase em {}",
                    ranked.first().map(|a| a.label.as_str()).unwrap_or("Tática")
                ),
                1 => format!(
                    "Consolidação de {}",
                    ranked
                        .get(1)
                        .map(|a| a.label.as_str())
                        .unwrap_or("Cálculo e Aberturas")
                ),
                _ => "Revisão profunda de partidas próprias, Finais e FSRS-5".into(),
            };
            WeeklyDayPlan {
                day_code: code.clone(),
                day_label: day_label(code).to_owned(),
                total_minutes: profile.daily_minutes,
                focus,
                blocks: daily_base.clone(),
            }
        })
        .collect()
}

fn build_monthly_milestones(
    profile: &CoachProfile,
    allocations: &[PillarAllocation],
    days_to_tournament: Option<i64>,
) -> Vec<MonthlyMilestone> {
    let mut ranked: Vec<&PillarAllocation> = allocations.iter().collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.daily_minutes));
    let top1 = ranked.first().map(|a| a.label.as_str()).unwrap_or("Tática");
    let top2 = ranked.get(1).map(|a| a.label.as_str()).unwrap_or("Cálculo");

    vec![
        MonthlyMilestone {
            week_number: 1,
            focus_title: format!("Diagnóstico ativo e ataque a {top1}"),
            objective:
                "Reduzir erros imediatos gerando e resolvendo exercícios das próprias partidas."
                    .into(),
            measurable_target: format!(
                "Concluir {} exercícios e revisar {} partida(s) analisada(s).",
                profile.weekly_exercise_goal, profile.weekly_review_games_goal
            ),
        },
        MonthlyMilestone {
            week_number: 2,
            focus_title: format!("Aprofundamento em {top2} e retenção FSRS-5"),
            objective: "Elevar precisão sem pressa no cálculo e estabilizar o deck de revisões."
                .into(),
            measurable_target: format!(
                "Completar {} revisões FSRS-5 com foco em retenção ≥ 85%.",
                profile.weekly_srs_goal
            ),
        },
        MonthlyMilestone {
            week_number: 3,
            focus_title: "Finais práticos, defesa e conversão contra Stockfish".into(),
            objective:
                "Consolidar técnica de conversão em posições ganhas e resistência defensiva.".into(),
            measurable_target: "Executar ao menos 4 posições práticas completas contra a engine."
                .into(),
        },
        MonthlyMilestone {
            week_number: 4,
            focus_title: if days_to_tournament.is_some_and(|d| d <= 30) {
                "Simulação competitiva e revisão final pré-torneio".into()
            } else {
                "Reavaliação longitudinal e recalibração do próximo ciclo".into()
            },
            objective:
                "Comparar indicadores recentes no Player Intelligence contra o início do mês."
                    .into(),
            measurable_target:
                "Manter aderência semanal ≥ 75% e recalibrar plano com novas partidas.".into(),
        },
    ]
}
