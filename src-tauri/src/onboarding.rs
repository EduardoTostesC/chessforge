use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use time::{Duration, OffsetDateTime, Weekday};

use crate::{
    coach::{self, CoachProfile},
    intelligence::{aggregator::IntelligenceQuery, generate_report},
    persistence::{connect, db_error},
    tournaments::{self, TournamentInput},
    AppResult,
};

const DAY_SPECS: [(i32, &str, &str); 7] = [
    (0, "mon", "Segunda"),
    (1, "tue", "Terça"),
    (2, "wed", "Quarta"),
    (3, "thu", "Quinta"),
    (4, "fri", "Sexta"),
    (5, "sat", "Sábado"),
    (6, "sun", "Domingo"),
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn today_utc_date() -> time::Date {
    OffsetDateTime::now_utc().date()
}

fn format_date_ymd(date: time::Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

fn weekday_to_index(wd: Weekday) -> i32 {
    match wd {
        Weekday::Monday => 0,
        Weekday::Tuesday => 1,
        Weekday::Wednesday => 2,
        Weekday::Thursday => 3,
        Weekday::Friday => 4,
        Weekday::Saturday => 5,
        Weekday::Sunday => 6,
    }
}

fn parse_ymd(ymd: &str) -> Option<time::Date> {
    let parts: Vec<&str> = ymd.trim().split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let year: i32 = parts[0].parse().ok()?;
    let month_num: u8 = parts[1].parse().ok()?;
    let day: u8 = parts[2].parse().ok()?;
    let month = time::Month::try_from(month_num).ok()?;
    time::Date::from_calendar_date(year, month, day).ok()
}

/// Resolve a chave do perfil ativo (ou primário; 0 quando nenhum perfil nomeado existir ainda).
pub fn resolve_profile_key(conn: &Connection, requested: Option<i64>) -> i64 {
    if let Some(id) = requested.filter(|&v| v >= 0) {
        return id;
    }
    if let Ok(Some(active)) = conn
        .query_row(
            "SELECT active_profile_id FROM application_settings WHERE id = 1",
            [],
            |r| r.get::<_, Option<i64>>(0),
        )
        .optional()
        .map(|opt| opt.flatten())
    {
        if active > 0 {
            return active;
        }
    }
    conn.query_row(
        "SELECT id FROM player_profiles ORDER BY is_primary DESC, id ASC LIMIT 1",
        [],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0)
}

fn default_availability() -> Vec<DayAvailabilityEntry> {
    DAY_SPECS
        .iter()
        .map(|&(dow, code, label)| DayAvailabilityEntry {
            day_of_week: dow,
            day_code: code.to_owned(),
            day_label: label.to_owned(),
            minutes: if dow == 6 { 0 } else { 45 },
            is_rest_day: dow == 6,
            preferred_slot: "flexible".to_owned(),
        })
        .collect()
}

fn valid_platform(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "chesscom" | "chess.com" => "chesscom".into(),
        "lichess" => "lichess".into(),
        "fide" => "fide".into(),
        "cbx" => "cbx".into(),
        "club" | "federation" => "club".into(),
        "chessforge_tactics" => "chessforge_tactics".into(),
        _ => "other".into(),
    }
}

fn valid_modality(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "bullet" => "Bullet".into(),
        "blitz" => "Blitz".into(),
        "rapid" | "rapidas" | "rápidas" => "Rapid".into(),
        "classical" | "pensadas" => "Classical".into(),
        "correspondence" | "correspondencia" => "Correspondence".into(),
        "daily" | "diarias" => "Daily".into(),
        "tactics" | "taticas" | "táticas" => "Tactics".into(),
        _ => "Other".into(),
    }
}

fn valid_experience_level(raw: &str) -> String {
    match raw.trim() {
        "never_played" | "rules_only" | "beginner" | "intermediate" | "advanced"
        | "competitive" | "unknown" => raw.trim().to_owned(),
        _ => "unknown".into(),
    }
}

fn valid_time_of_day(raw: &str) -> String {
    match raw.trim() {
        "morning" | "afternoon" | "evening" | "flexible" => raw.trim().to_owned(),
        _ => "flexible".into(),
    }
}

fn valid_goal_kind(raw: &str) -> String {
    match raw.trim() {
        "rating" | "exercises" | "repertoire" | "book" | "endgames" | "reduce_blunders"
        | "tournament" | "game_analysis" | "custom" => raw.trim().to_owned(),
        _ => "custom".into(),
    }
}

fn valid_horizon(raw: &str) -> String {
    match raw.trim() {
        "short" | "medium" | "long" | "custom" => raw.trim().to_owned(),
        _ => "short".into(),
    }
}

fn evaluate_goal_realism(
    goal_kind: &str,
    baseline_rating: Option<i32>,
    target_rating: Option<i32>,
    horizon_months: i32,
    weekly_minutes: i32,
) -> String {
    if goal_kind != "rating" {
        return "Meta de processo registrada como referência de estudo — sem promessa automática de resultado.".into();
    }
    let (Some(base), Some(target)) = (baseline_rating, target_rating) else {
        return "Use esta meta como direção de aprendizado; ela não garante pontuação futura."
            .into();
    };
    let delta = target - base;
    if delta <= 0 {
        return "Sua meta está igual ou abaixo do rating informado — excelente para consolidação."
            .into();
    }
    let months = horizon_months.max(1) as f64;
    let gain_per_month = delta as f64 / months;
    let weekly_hours = weekly_minutes as f64 / 60.0;

    if gain_per_month > 80.0 || (gain_per_month > 45.0 && weekly_hours < 4.0) {
        let mid_step = base + (delta / 2);
        format!(
            "Meta ambiciosa (+{delta} pontos em {horizon_months} meses com ~{weekly_hours:.1} h/semana). Sugerimos celebrar marcos intermediários — por exemplo, chegar primeiro perto de {mid_step} consolidando tática e redução de erros graves."
        )
    } else if gain_per_month > 35.0 {
        "Meta desafiadora e estimulante. Consistência semanal e revisão das próprias partidas serão essenciais.".into()
    } else {
        "Meta bem calibrada para o prazo e a disponibilidade declarada. Use-a como guia de evolução contínua.".into()
    }
}

// ============================================================================
// Contratos públicos
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRatingEntry {
    pub id: i64,
    pub profile_key: i64,
    pub platform: String,
    pub modality: String,
    pub rating_value: i32,
    pub source: String,
    pub is_provisional: bool,
    pub reference_date: String,
    pub notes: String,
    pub recorded_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingEntryInput {
    pub profile_key: Option<i64>,
    pub platform: String,
    pub modality: String,
    pub rating_value: i32,
    #[serde(default = "default_manual_source")]
    pub source: String,
    #[serde(default)]
    pub is_provisional: bool,
    #[serde(default)]
    pub reference_date: String,
    #[serde(default)]
    pub notes: String,
}

fn default_manual_source() -> String {
    "manual".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingGoalEntry {
    pub id: i64,
    pub profile_key: i64,
    pub goal_kind: String,
    pub horizon: String,
    pub horizon_months: i32,
    pub title: String,
    pub platform: String,
    pub modality: String,
    pub baseline_rating: Option<i32>,
    pub target_rating: Option<i32>,
    pub target_numeric_value: Option<i32>,
    pub current_numeric_value: i32,
    pub target_date: String,
    pub priority: i32,
    pub status: String,
    pub realism_note: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingGoalInput {
    pub id: Option<i64>,
    pub profile_key: Option<i64>,
    pub goal_kind: String,
    #[serde(default = "default_short_horizon")]
    pub horizon: String,
    #[serde(default = "default_horizon_months")]
    pub horizon_months: i32,
    pub title: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub modality: String,
    pub baseline_rating: Option<i32>,
    pub target_rating: Option<i32>,
    pub target_numeric_value: Option<i32>,
    #[serde(default)]
    pub current_numeric_value: i32,
    #[serde(default)]
    pub target_date: String,
    #[serde(default = "default_priority")]
    pub priority: i32,
    #[serde(default = "default_active_status")]
    pub status: String,
}

fn default_short_horizon() -> String {
    "short".into()
}
fn default_horizon_months() -> i32 {
    3
}
fn default_priority() -> i32 {
    1
}
fn default_active_status() -> String {
    "active".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayAvailabilityEntry {
    pub day_of_week: i32,
    pub day_code: String,
    pub day_label: String,
    pub minutes: i32,
    pub is_rest_day: bool,
    #[serde(default = "default_flexible_slot")]
    pub preferred_slot: String,
}

fn default_flexible_slot() -> String {
    "flexible".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingStateView {
    pub profile_key: i64,
    pub status: String,
    pub current_step: i32,
    pub primary_goal: String,
    pub secondary_goals: Vec<String>,
    pub custom_goal_text: String,
    pub experience_level: String,
    pub priority_modalities: Vec<String>,
    pub study_preferences: Vec<String>,
    pub preferred_time_of_day: String,
    pub max_session_minutes: i32,
    pub prefer_short_sessions: bool,
    pub variable_availability: bool,
    pub draft_json: String,
    pub diagnostic_assessment_id: Option<i64>,
    pub started_at_ms: Option<i64>,
    pub completed_at_ms: Option<i64>,
    pub updated_at_ms: i64,
    pub has_existing_activity: bool,
    pub weekly_total_minutes: i32,
    pub ratings: Vec<PlayerRatingEntry>,
    pub goals: Vec<TrainingGoalEntry>,
    pub availability: Vec<DayAvailabilityEntry>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveOnboardingDraftRequest {
    pub profile_key: Option<i64>,
    pub current_step: i32,
    #[serde(default)]
    pub primary_goal: Option<String>,
    #[serde(default)]
    pub secondary_goals: Option<Vec<String>>,
    #[serde(default)]
    pub custom_goal_text: Option<String>,
    #[serde(default)]
    pub experience_level: Option<String>,
    #[serde(default)]
    pub priority_modalities: Option<Vec<String>>,
    #[serde(default)]
    pub study_preferences: Option<Vec<String>>,
    #[serde(default)]
    pub preferred_time_of_day: Option<String>,
    #[serde(default)]
    pub max_session_minutes: Option<i32>,
    #[serde(default)]
    pub prefer_short_sessions: Option<bool>,
    #[serde(default)]
    pub variable_availability: Option<bool>,
    #[serde(default)]
    pub draft_json: Option<String>,
    #[serde(default)]
    pub diagnostic_assessment_id: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingTournamentInput {
    pub name: String,
    pub start_date: String,
    pub modality: String,
    #[serde(default)]
    pub time_control: String,
    #[serde(default = "default_rounds_i64")]
    pub rounds_count: i64,
    #[serde(default)]
    pub objectives: String,
}

fn default_rounds_i64() -> i64 {
    7
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteOnboardingRequest {
    pub profile_key: Option<i64>,
    pub primary_goal: String,
    #[serde(default)]
    pub secondary_goals: Vec<String>,
    #[serde(default)]
    pub custom_goal_text: String,
    pub experience_level: String,
    #[serde(default)]
    pub priority_modalities: Vec<String>,
    #[serde(default)]
    pub study_preferences: Vec<String>,
    #[serde(default = "default_flexible_slot")]
    pub preferred_time_of_day: String,
    #[serde(default = "default_max_session")]
    pub max_session_minutes: i32,
    #[serde(default)]
    pub prefer_short_sessions: bool,
    #[serde(default)]
    pub variable_availability: bool,
    #[serde(default)]
    pub diagnostic_assessment_id: Option<i64>,
    #[serde(default)]
    pub ratings: Vec<RatingEntryInput>,
    #[serde(default)]
    pub goals: Vec<TrainingGoalInput>,
    #[serde(default)]
    pub availability: Vec<DayAvailabilityEntry>,
    #[serde(default)]
    pub upcoming_tournament: Option<OnboardingTournamentInput>,
}

fn default_max_session() -> i32 {
    45
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyTrainingTaskView {
    pub id: i64,
    pub profile_key: i64,
    pub date_ymd: String,
    pub sort_order: i32,
    pub pillar: String,
    pub title: String,
    pub subtitle: String,
    pub reason: String,
    pub planned_minutes: i32,
    pub actual_minutes: i32,
    pub status: String,
    pub target_view: String,
    pub target_payload_json: String,
    pub started_at_ms: Option<i64>,
    pub completed_at_ms: Option<i64>,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodayWorkoutView {
    pub profile_key: i64,
    pub date_ymd: String,
    pub day_label: String,
    pub is_rest_day: bool,
    pub planned_total_minutes: i32,
    pub completed_minutes: i32,
    pub completed_tasks: usize,
    pub total_tasks: usize,
    pub progress_pct: f64,
    pub missed_yesterday_notice: Option<String>,
    pub adaptation_summary: Option<String>,
    pub tasks: Vec<DailyTrainingTaskView>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDailyTaskRequest {
    pub task_id: i64,
    pub action: String, // start | pause | resume | complete | partial | skip | swap | duration | reorder
    #[serde(default)]
    pub actual_minutes: Option<i32>,
    #[serde(default)]
    pub planned_minutes: Option<i32>,
    #[serde(default)]
    pub new_pillar: Option<String>,
    #[serde(default)]
    pub direction: Option<i32>, // -1 (subir) ou +1 (descer)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingSeriesPoint {
    pub date: String,
    pub value: i32,
    pub source: String,
    pub is_provisional: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingSeriesView {
    pub platform: String,
    pub modality: String,
    pub latest_value: i32,
    pub delta_from_first: i32,
    pub is_provisional: bool,
    pub points: Vec<RatingSeriesPoint>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyDayOverview {
    pub day_of_week: i32,
    pub day_code: String,
    pub day_label: String,
    pub date_ymd: String,
    pub is_today: bool,
    pub is_rest_day: bool,
    pub planned_minutes: i32,
    pub completed_minutes: i32,
    pub focus_areas: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PedagogicalAchievementView {
    pub achievement_key: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub unlocked_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyReviewSummary {
    pub completed_summary: String,
    pub improved_summary: String,
    pub attention_summary: String,
    pub next_adjustment_summary: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvolutionOverviewView {
    pub profile_key: i64,
    pub streak_days: i32,
    pub streak_note: String,
    pub study_minutes_7d: i32,
    pub study_minutes_30d: i32,
    pub weekly_budget_minutes: i32,
    pub weekly_completion_pct: f64,
    pub tasks_completed_7d: usize,
    pub exercises_solved_7d: usize,
    pub avg_accuracy_pct: Option<f64>,
    pub recent_blunders_per_game: Option<f64>,
    pub mastered_lessons_count: usize,
    pub rating_series: Vec<RatingSeriesView>,
    pub goals: Vec<TrainingGoalEntry>,
    pub weekly_days: Vec<WeeklyDayOverview>,
    pub weekly_review: WeeklyReviewSummary,
    pub recent_adjustments: Vec<String>,
    pub achievements: Vec<PedagogicalAchievementView>,
}

// ============================================================================
// Leitura & Persistência de Onboarding, Ratings, Metas e Disponibilidade
// ============================================================================

fn read_availability(conn: &Connection, profile_key: i64) -> AppResult<Vec<DayAvailabilityEntry>> {
    let mut stmt = conn
        .prepare(
            "SELECT day_of_week, day_code, minutes, is_rest_day, preferred_slot
             FROM training_availability
             WHERE profile_key = ?1
             ORDER BY day_of_week ASC",
        )
        .map_err(db_error)?;
    let mut map: HashMap<i32, DayAvailabilityEntry> = HashMap::new();
    let rows = stmt
        .query_map(params![profile_key], |r| {
            let dow: i32 = r.get(0)?;
            let code: String = r.get(1)?;
            let label = DAY_SPECS
                .iter()
                .find(|(idx, _, _)| *idx == dow)
                .map(|(_, _, l)| (*l).to_owned())
                .unwrap_or_else(|| code.clone());
            Ok(DayAvailabilityEntry {
                day_of_week: dow,
                day_code: code,
                day_label: label,
                minutes: r.get(2)?,
                is_rest_day: r.get::<_, i64>(3)? != 0,
                preferred_slot: r.get(4)?,
            })
        })
        .map_err(db_error)?;
    for row in rows {
        let item = row.map_err(db_error)?;
        map.insert(item.day_of_week, item);
    }
    if map.len() < 7 {
        for def in default_availability() {
            map.entry(def.day_of_week).or_insert(def);
        }
    }
    let mut out: Vec<DayAvailabilityEntry> = map.into_values().collect();
    out.sort_by_key(|d| d.day_of_week);
    Ok(out)
}

fn write_availability(
    conn: &Connection,
    profile_key: i64,
    days: &[DayAvailabilityEntry],
) -> AppResult<Vec<DayAvailabilityEntry>> {
    let mut by_dow: HashMap<i32, DayAvailabilityEntry> = default_availability()
        .into_iter()
        .map(|d| (d.day_of_week, d))
        .collect();
    for entry in days {
        if !(0..=6).contains(&entry.day_of_week) {
            continue;
        }
        let (_, code, label) = DAY_SPECS[entry.day_of_week as usize];
        let is_rest = entry.is_rest_day || entry.minutes <= 0;
        let minutes = if is_rest {
            0
        } else {
            entry.minutes.clamp(10, 480)
        };
        by_dow.insert(
            entry.day_of_week,
            DayAvailabilityEntry {
                day_of_week: entry.day_of_week,
                day_code: code.to_owned(),
                day_label: label.to_owned(),
                minutes,
                is_rest_day: is_rest,
                preferred_slot: valid_time_of_day(&entry.preferred_slot),
            },
        );
    }
    let mut stmt = conn
        .prepare(
            "INSERT INTO training_availability (profile_key, day_of_week, day_code, minutes, is_rest_day, preferred_slot)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(profile_key, day_of_week) DO UPDATE SET
                day_code = excluded.day_code,
                minutes = excluded.minutes,
                is_rest_day = excluded.is_rest_day,
                preferred_slot = excluded.preferred_slot",
        )
        .map_err(db_error)?;
    let mut result = Vec::with_capacity(7);
    for dow in 0..7 {
        if let Some(day) = by_dow.get(&dow) {
            stmt.execute(params![
                profile_key,
                day.day_of_week,
                day.day_code,
                day.minutes,
                i64::from(day.is_rest_day),
                day.preferred_slot,
            ])
            .map_err(db_error)?;
            result.push(day.clone());
        }
    }
    Ok(result)
}

fn read_ratings(conn: &Connection, profile_key: i64) -> AppResult<Vec<PlayerRatingEntry>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, profile_key, platform, modality, rating_value, source, is_provisional, reference_date, notes, recorded_at_ms
             FROM player_rating_history
             WHERE profile_key = ?1
             ORDER BY recorded_at_ms ASC, id ASC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![profile_key], |r| {
            Ok(PlayerRatingEntry {
                id: r.get(0)?,
                profile_key: r.get(1)?,
                platform: r.get(2)?,
                modality: r.get(3)?,
                rating_value: r.get(4)?,
                source: r.get(5)?,
                is_provisional: r.get::<_, i64>(6)? != 0,
                reference_date: r.get(7)?,
                notes: r.get(8)?,
                recorded_at_ms: r.get(9)?,
            })
        })
        .map_err(db_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_error)?);
    }
    Ok(out)
}

fn read_goals(conn: &Connection, profile_key: i64) -> AppResult<Vec<TrainingGoalEntry>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, profile_key, goal_kind, horizon, horizon_months, title, platform, modality,
                    baseline_rating, target_rating, target_numeric_value, current_numeric_value,
                    target_date, priority, status, realism_note, created_at_ms, updated_at_ms
             FROM training_goals
             WHERE profile_key = ?1 AND status != 'archived'
             ORDER BY priority ASC, id DESC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![profile_key], |r| {
            Ok(TrainingGoalEntry {
                id: r.get(0)?,
                profile_key: r.get(1)?,
                goal_kind: r.get(2)?,
                horizon: r.get(3)?,
                horizon_months: r.get(4)?,
                title: r.get(5)?,
                platform: r.get(6)?,
                modality: r.get(7)?,
                baseline_rating: r.get(8)?,
                target_rating: r.get(9)?,
                target_numeric_value: r.get(10)?,
                current_numeric_value: r.get(11)?,
                target_date: r.get(12)?,
                priority: r.get(13)?,
                status: r.get(14)?,
                realism_note: r.get(15)?,
                created_at_ms: r.get(16)?,
                updated_at_ms: r.get(17)?,
            })
        })
        .map_err(db_error)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_error)?);
    }
    Ok(out)
}

fn has_existing_user_activity(conn: &Connection) -> bool {
    let games: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM games WHERE ownership = 'personal'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let attempts: i64 = conn
        .query_row("SELECT COUNT(*) FROM academy_attempts", [], |r| r.get(0))
        .unwrap_or(0);
    let sessions: i64 = conn
        .query_row("SELECT COUNT(*) FROM coach_session_logs", [], |r| r.get(0))
        .unwrap_or(0);
    games > 0 || attempts > 0 || sessions > 0
}

pub fn get_onboarding_state(
    path: &Path,
    profile_key: Option<i64>,
) -> AppResult<OnboardingStateView> {
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, profile_key);
    let availability = read_availability(&conn, key)?;
    let weekly_total_minutes: i32 = availability
        .iter()
        .filter(|d| !d.is_rest_day)
        .map(|d| d.minutes)
        .sum();
    let ratings = read_ratings(&conn, key)?;
    let goals = read_goals(&conn, key)?;
    let existing_activity = has_existing_user_activity(&conn);

    let row = conn
        .query_row(
            "SELECT status, current_step, primary_goal, secondary_goals_json, custom_goal_text,
                    experience_level, priority_modalities_json, study_preferences_json,
                    preferred_time_of_day, max_session_minutes, prefer_short_sessions,
                    variable_availability, draft_json, diagnostic_assessment_id,
                    started_at_ms, completed_at_ms, updated_at_ms
             FROM onboarding_profiles WHERE profile_key = ?1",
            params![key],
            |r| {
                let sec_json: String = r.get(3)?;
                let mod_json: String = r.get(6)?;
                let pref_json: String = r.get(7)?;
                Ok(OnboardingStateView {
                    profile_key: key,
                    status: r.get(0)?,
                    current_step: r.get(1)?,
                    primary_goal: r.get(2)?,
                    secondary_goals: serde_json::from_str(&sec_json).unwrap_or_default(),
                    custom_goal_text: r.get(4)?,
                    experience_level: r.get(5)?,
                    priority_modalities: serde_json::from_str(&mod_json)
                        .unwrap_or_else(|_| vec!["Rapid".into()]),
                    study_preferences: serde_json::from_str(&pref_json)
                        .unwrap_or_else(|_| vec!["mixed".into()]),
                    preferred_time_of_day: r.get(8)?,
                    max_session_minutes: r.get(9)?,
                    prefer_short_sessions: r.get::<_, i64>(10)? != 0,
                    variable_availability: r.get::<_, i64>(11)? != 0,
                    draft_json: r.get(12)?,
                    diagnostic_assessment_id: r.get(13)?,
                    started_at_ms: r.get(14)?,
                    completed_at_ms: r.get(15)?,
                    updated_at_ms: r.get(16)?,
                    has_existing_activity: existing_activity,
                    weekly_total_minutes,
                    ratings: ratings.clone(),
                    goals: goals.clone(),
                    availability: availability.clone(),
                })
            },
        )
        .optional()
        .map_err(db_error)?;

    Ok(row.unwrap_or(OnboardingStateView {
        profile_key: key,
        status: "not_started".into(),
        current_step: 1,
        primary_goal: "improve_all".into(),
        secondary_goals: Vec::new(),
        custom_goal_text: String::new(),
        experience_level: "unknown".into(),
        priority_modalities: vec!["Rapid".into()],
        study_preferences: vec!["mixed".into()],
        preferred_time_of_day: "flexible".into(),
        max_session_minutes: 45,
        prefer_short_sessions: false,
        variable_availability: false,
        draft_json: "{}".into(),
        diagnostic_assessment_id: None,
        started_at_ms: None,
        completed_at_ms: None,
        updated_at_ms: 0,
        has_existing_activity: existing_activity,
        weekly_total_minutes,
        ratings,
        goals,
        availability,
    }))
}

pub fn save_onboarding_draft(
    path: &Path,
    req: SaveOnboardingDraftRequest,
) -> AppResult<OnboardingStateView> {
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, req.profile_key);
    let current = get_onboarding_state(path, Some(key))?;
    let now = now_ms();
    let step = req.current_step.clamp(1, 11);
    let next_status = if current.status == "completed" {
        "completed".to_owned()
    } else {
        "in_progress".to_owned()
    };
    let primary_goal = req
        .primary_goal
        .unwrap_or(current.primary_goal)
        .trim()
        .chars()
        .take(64)
        .collect::<String>();
    let secondary_goals = req.secondary_goals.unwrap_or(current.secondary_goals);
    let custom_goal_text = req
        .custom_goal_text
        .unwrap_or(current.custom_goal_text)
        .trim()
        .chars()
        .take(240)
        .collect::<String>();
    let experience_level =
        valid_experience_level(&req.experience_level.unwrap_or(current.experience_level));
    let priority_modalities = req
        .priority_modalities
        .unwrap_or(current.priority_modalities);
    let study_preferences = req.study_preferences.unwrap_or(current.study_preferences);
    let preferred_time_of_day = valid_time_of_day(
        &req.preferred_time_of_day
            .unwrap_or(current.preferred_time_of_day),
    );
    let max_session_minutes = req
        .max_session_minutes
        .unwrap_or(current.max_session_minutes)
        .clamp(10, 240);
    let prefer_short_sessions = req
        .prefer_short_sessions
        .unwrap_or(current.prefer_short_sessions);
    let variable_availability = req
        .variable_availability
        .unwrap_or(current.variable_availability);
    let draft_json = req
        .draft_json
        .unwrap_or(current.draft_json)
        .chars()
        .take(32_000)
        .collect::<String>();
    let diag_id = req
        .diagnostic_assessment_id
        .or(current.diagnostic_assessment_id);
    let started = current.started_at_ms.unwrap_or(now);

    conn.execute(
        "INSERT INTO onboarding_profiles (
            profile_key, status, current_step, primary_goal, secondary_goals_json, custom_goal_text,
            experience_level, priority_modalities_json, study_preferences_json, preferred_time_of_day,
            max_session_minutes, prefer_short_sessions, variable_availability, draft_json,
            diagnostic_assessment_id, started_at_ms, completed_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
         ON CONFLICT(profile_key) DO UPDATE SET
            status = excluded.status,
            current_step = excluded.current_step,
            primary_goal = excluded.primary_goal,
            secondary_goals_json = excluded.secondary_goals_json,
            custom_goal_text = excluded.custom_goal_text,
            experience_level = excluded.experience_level,
            priority_modalities_json = excluded.priority_modalities_json,
            study_preferences_json = excluded.study_preferences_json,
            preferred_time_of_day = excluded.preferred_time_of_day,
            max_session_minutes = excluded.max_session_minutes,
            prefer_short_sessions = excluded.prefer_short_sessions,
            variable_availability = excluded.variable_availability,
            draft_json = excluded.draft_json,
            diagnostic_assessment_id = excluded.diagnostic_assessment_id,
            updated_at_ms = excluded.updated_at_ms",
        params![
            key,
            next_status,
            step,
            primary_goal,
            serde_json::to_string(&secondary_goals).unwrap_or_else(|_| "[]".into()),
            custom_goal_text,
            experience_level,
            serde_json::to_string(&priority_modalities).unwrap_or_else(|_| "[\"Rapid\"]".into()),
            serde_json::to_string(&study_preferences).unwrap_or_else(|_| "[\"mixed\"]".into()),
            preferred_time_of_day,
            max_session_minutes,
            i64::from(prefer_short_sessions),
            i64::from(variable_availability),
            draft_json,
            diag_id,
            started,
            current.completed_at_ms,
            now,
        ],
    )
    .map_err(db_error)?;
    drop(conn);
    get_onboarding_state(path, Some(key))
}

pub fn skip_onboarding(path: &Path, profile_key: Option<i64>) -> AppResult<OnboardingStateView> {
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, profile_key);
    let now = now_ms();
    conn.execute(
        "INSERT INTO onboarding_profiles (profile_key, status, current_step, updated_at_ms)
         VALUES (?1, 'skipped', 1, ?2)
         ON CONFLICT(profile_key) DO UPDATE SET
            status = CASE WHEN status = 'completed' THEN 'completed' ELSE 'skipped' END,
            updated_at_ms = excluded.updated_at_ms",
        params![key, now],
    )
    .map_err(db_error)?;
    drop(conn);
    get_onboarding_state(path, Some(key))
}

pub fn add_rating_entry(path: &Path, input: RatingEntryInput) -> AppResult<PlayerRatingEntry> {
    if !(100..=3500).contains(&input.rating_value) {
        return Err("O rating deve estar entre 100 e 3500.".into());
    }
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, input.profile_key);
    let now = now_ms();
    let platform = valid_platform(&input.platform);
    let modality = valid_modality(&input.modality);
    let source = match input.source.trim() {
        "manual" | "public_import" | "diagnostic" | "system" => input.source.trim().to_owned(),
        _ => "manual".into(),
    };
    let reference_date = if input.reference_date.trim().is_empty() {
        format_date_ymd(today_utc_date())
    } else {
        input.reference_date.trim().chars().take(10).collect()
    };
    let notes: String = input.notes.trim().chars().take(240).collect();

    conn.execute(
        "INSERT INTO player_rating_history (
            profile_key, platform, modality, rating_value, source, is_provisional, reference_date, notes, recorded_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            key,
            platform,
            modality,
            input.rating_value,
            source,
            i64::from(input.is_provisional),
            reference_date,
            notes,
            now,
        ],
    )
    .map_err(db_error)?;
    let id = conn.last_insert_rowid();
    Ok(PlayerRatingEntry {
        id,
        profile_key: key,
        platform,
        modality,
        rating_value: input.rating_value,
        source,
        is_provisional: input.is_provisional,
        reference_date,
        notes,
        recorded_at_ms: now,
    })
}

pub fn list_rating_history(
    path: &Path,
    profile_key: Option<i64>,
) -> AppResult<Vec<PlayerRatingEntry>> {
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, profile_key);
    read_ratings(&conn, key)
}

pub fn save_training_goal(path: &Path, input: TrainingGoalInput) -> AppResult<TrainingGoalEntry> {
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, input.profile_key);
    let now = now_ms();
    let kind = valid_goal_kind(&input.goal_kind);
    let horizon = valid_horizon(&input.horizon);
    let horizon_months = input.horizon_months.clamp(1, 60);
    let title: String = input.title.trim().chars().take(160).collect();
    if title.is_empty() {
        return Err("Informe um título claro para a meta.".into());
    }
    let platform = if input.platform.trim().is_empty() {
        String::new()
    } else {
        valid_platform(&input.platform)
    };
    let modality = if input.modality.trim().is_empty() {
        String::new()
    } else {
        valid_modality(&input.modality)
    };
    let priority = input.priority.clamp(1, 3);
    let status = match input.status.trim() {
        "active" | "achieved" | "paused" | "archived" => input.status.trim().to_owned(),
        _ => "active".into(),
    };
    let target_date = if input.target_date.trim().is_empty() {
        let est = today_utc_date() + Duration::days(i64::from(horizon_months) * 30);
        format_date_ymd(est)
    } else {
        input.target_date.trim().chars().take(10).collect()
    };
    let availability = read_availability(&conn, key)?;
    let weekly_minutes: i32 = availability
        .iter()
        .filter(|d| !d.is_rest_day)
        .map(|d| d.minutes)
        .sum();
    let realism_note = evaluate_goal_realism(
        &kind,
        input.baseline_rating,
        input.target_rating,
        horizon_months,
        weekly_minutes,
    );

    let id = if let Some(existing_id) = input.id {
        conn.execute(
            "UPDATE training_goals
             SET goal_kind = ?1, horizon = ?2, horizon_months = ?3, title = ?4, platform = ?5,
                 modality = ?6, baseline_rating = ?7, target_rating = ?8, target_numeric_value = ?9,
                 current_numeric_value = ?10, target_date = ?11, priority = ?12, status = ?13,
                 realism_note = ?14, updated_at_ms = ?15
             WHERE id = ?16 AND profile_key = ?17",
            params![
                kind,
                horizon,
                horizon_months,
                title,
                platform,
                modality,
                input.baseline_rating,
                input.target_rating,
                input.target_numeric_value,
                input.current_numeric_value,
                target_date,
                priority,
                status,
                realism_note,
                now,
                existing_id,
                key,
            ],
        )
        .map_err(db_error)?;
        existing_id
    } else {
        conn.execute(
            "INSERT INTO training_goals (
                profile_key, goal_kind, horizon, horizon_months, title, platform, modality,
                baseline_rating, target_rating, target_numeric_value, current_numeric_value,
                target_date, priority, status, realism_note, created_at_ms, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?16)",
            params![
                key,
                kind,
                horizon,
                horizon_months,
                title,
                platform,
                modality,
                input.baseline_rating,
                input.target_rating,
                input.target_numeric_value,
                input.current_numeric_value,
                target_date,
                priority,
                status,
                realism_note,
                now,
            ],
        )
        .map_err(db_error)?;
        conn.last_insert_rowid()
    };

    Ok(TrainingGoalEntry {
        id,
        profile_key: key,
        goal_kind: kind,
        horizon,
        horizon_months,
        title,
        platform,
        modality,
        baseline_rating: input.baseline_rating,
        target_rating: input.target_rating,
        target_numeric_value: input.target_numeric_value,
        current_numeric_value: input.current_numeric_value,
        target_date,
        priority,
        status,
        realism_note,
        created_at_ms: now,
        updated_at_ms: now,
    })
}

pub fn delete_training_goal(path: &Path, goal_id: i64) -> AppResult<()> {
    let conn = connect(path)?;
    conn.execute(
        "UPDATE training_goals SET status = 'archived', updated_at_ms = ?1 WHERE id = ?2",
        params![now_ms(), goal_id],
    )
    .map_err(db_error)?;
    Ok(())
}

pub fn save_training_availability(
    path: &Path,
    profile_key: Option<i64>,
    days: Vec<DayAvailabilityEntry>,
) -> AppResult<Vec<DayAvailabilityEntry>> {
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, profile_key);
    let saved = write_availability(&conn, key, &days)?;
    // Recalcula as tarefas pendentes de hoje para respeitar o novo orçamento real.
    let today = format_date_ymd(today_utc_date());
    conn.execute(
        "DELETE FROM daily_training_tasks WHERE profile_key = ?1 AND date_ymd = ?2 AND status = 'pending'",
        params![key, today],
    )
    .map_err(db_error)?;
    Ok(saved)
}

fn unlock_achievement(
    conn: &Connection,
    profile_key: i64,
    key: &str,
    title: &str,
    description: &str,
    category: &str,
) {
    let _ = conn.execute(
        "INSERT OR IGNORE INTO pedagogical_achievements (
            profile_key, achievement_key, title, description, category, unlocked_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![profile_key, key, title, description, category, now_ms()],
    );
}

pub fn complete_onboarding(
    path: &Path,
    req: CompleteOnboardingRequest,
) -> AppResult<OnboardingStateView> {
    let mut conn = connect(path)?;
    let key = resolve_profile_key(&conn, req.profile_key);
    let now = now_ms();

    let primary_goal: String = req.primary_goal.trim().chars().take(64).collect();
    let experience_level = valid_experience_level(&req.experience_level);
    let preferred_time_of_day = valid_time_of_day(&req.preferred_time_of_day);
    let max_session_minutes = req.max_session_minutes.clamp(10, 240);
    let modalities = if req.priority_modalities.is_empty() {
        vec!["Rapid".to_owned()]
    } else {
        req.priority_modalities.clone()
    };
    let study_prefs = if req.study_preferences.is_empty() {
        vec!["mixed".to_owned()]
    } else {
        req.study_preferences.clone()
    };

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    tx.execute(
        "INSERT INTO onboarding_profiles (
            profile_key, status, current_step, primary_goal, secondary_goals_json, custom_goal_text,
            experience_level, priority_modalities_json, study_preferences_json, preferred_time_of_day,
            max_session_minutes, prefer_short_sessions, variable_availability, draft_json,
            diagnostic_assessment_id, started_at_ms, completed_at_ms, updated_at_ms
         ) VALUES (?1, 'completed', 11, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, '{}', ?12, ?13, ?13, ?13)
         ON CONFLICT(profile_key) DO UPDATE SET
            status = 'completed',
            current_step = 11,
            primary_goal = excluded.primary_goal,
            secondary_goals_json = excluded.secondary_goals_json,
            custom_goal_text = excluded.custom_goal_text,
            experience_level = excluded.experience_level,
            priority_modalities_json = excluded.priority_modalities_json,
            study_preferences_json = excluded.study_preferences_json,
            preferred_time_of_day = excluded.preferred_time_of_day,
            max_session_minutes = excluded.max_session_minutes,
            prefer_short_sessions = excluded.prefer_short_sessions,
            variable_availability = excluded.variable_availability,
            diagnostic_assessment_id = COALESCE(excluded.diagnostic_assessment_id, onboarding_profiles.diagnostic_assessment_id),
            completed_at_ms = COALESCE(onboarding_profiles.completed_at_ms, excluded.completed_at_ms),
            updated_at_ms = excluded.updated_at_ms",
        params![
            key,
            primary_goal,
            serde_json::to_string(&req.secondary_goals).unwrap_or_else(|_| "[]".into()),
            req.custom_goal_text.trim().chars().take(240).collect::<String>(),
            experience_level,
            serde_json::to_string(&modalities).unwrap_or_else(|_| "[\"Rapid\"]".into()),
            serde_json::to_string(&study_prefs).unwrap_or_else(|_| "[\"mixed\"]".into()),
            preferred_time_of_day,
            max_session_minutes,
            i64::from(req.prefer_short_sessions),
            i64::from(req.variable_availability),
            req.diagnostic_assessment_id,
            now,
        ],
    )
    .map_err(db_error)?;

    let saved_avail = write_availability(&tx, key, &req.availability)?;
    let weekly_minutes: i32 = saved_avail
        .iter()
        .filter(|d| !d.is_rest_day)
        .map(|d| d.minutes)
        .sum();

    for rating in &req.ratings {
        if !(100..=3500).contains(&rating.rating_value) {
            continue;
        }
        let ref_date = if rating.reference_date.trim().is_empty() {
            format_date_ymd(today_utc_date())
        } else {
            rating.reference_date.trim().chars().take(10).collect()
        };
        tx.execute(
            "INSERT INTO player_rating_history (
                profile_key, platform, modality, rating_value, source, is_provisional, reference_date, notes, recorded_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                key,
                valid_platform(&rating.platform),
                valid_modality(&rating.modality),
                rating.rating_value,
                if rating.source.trim().is_empty() { "manual" } else { rating.source.trim() },
                i64::from(rating.is_provisional),
                ref_date,
                rating.notes.trim().chars().take(240).collect::<String>(),
                now,
            ],
        )
        .map_err(db_error)?;
    }

    for goal in &req.goals {
        let title: String = goal.title.trim().chars().take(160).collect();
        if title.is_empty() {
            continue;
        }
        let kind = valid_goal_kind(&goal.goal_kind);
        let horizon = valid_horizon(&goal.horizon);
        let horizon_months = goal.horizon_months.clamp(1, 60);
        let target_date = if goal.target_date.trim().is_empty() {
            format_date_ymd(today_utc_date() + Duration::days(i64::from(horizon_months) * 30))
        } else {
            goal.target_date.trim().chars().take(10).collect()
        };
        let realism = evaluate_goal_realism(
            &kind,
            goal.baseline_rating,
            goal.target_rating,
            horizon_months,
            weekly_minutes,
        );
        tx.execute(
            "INSERT INTO training_goals (
                profile_key, goal_kind, horizon, horizon_months, title, platform, modality,
                baseline_rating, target_rating, target_numeric_value, current_numeric_value,
                target_date, priority, status, realism_note, created_at_ms, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'active', ?14, ?15, ?15)",
            params![
                key,
                kind,
                horizon,
                horizon_months,
                title,
                if goal.platform.trim().is_empty() { String::new() } else { valid_platform(&goal.platform) },
                if goal.modality.trim().is_empty() { String::new() } else { valid_modality(&goal.modality) },
                goal.baseline_rating,
                goal.target_rating,
                goal.target_numeric_value,
                goal.current_numeric_value,
                target_date,
                goal.priority.clamp(1, 3),
                realism,
                now,
            ],
        )
        .map_err(db_error)?;
    }

    // Limpa tarefas pendentes de hoje para gerar rotina personalizada imediatamente.
    let today = format_date_ymd(today_utc_date());
    tx.execute(
        "DELETE FROM daily_training_tasks WHERE profile_key = ?1 AND date_ymd = ?2 AND status = 'pending'",
        params![key, today],
    )
    .map_err(db_error)?;

    unlock_achievement(
        &tx,
        key,
        "onboarding_plan_ready",
        "Plano personalizado criado",
        "Você configurou seus objetivos, disponibilidade e ritmo para receber um treino realista.",
        "jornada",
    );

    tx.commit().map_err(db_error)?;
    drop(conn);

    // Integra diretamente com o Championship Mode existente (sem duplicar tabela!).
    let mut tournament_name = String::new();
    let mut tournament_date = String::new();
    if let Some(tour) = req.upcoming_tournament {
        if !tour.name.trim().is_empty() {
            tournament_name = tour.name.trim().to_owned();
            tournament_date = tour.start_date.trim().to_owned();
            let active_days_count = saved_avail.iter().filter(|d| !d.is_rest_day).count().max(1);
            let avg_daily = (weekly_minutes / active_days_count as i32).clamp(15, 240) as i64;
            let _ = tournaments::save_tournament(
                path,
                TournamentInput {
                    id: None,
                    name: tournament_name.clone(),
                    start_date: if tournament_date.is_empty() {
                        format_date_ymd(today_utc_date() + Duration::days(30))
                    } else {
                        tournament_date.clone()
                    },
                    end_date: String::new(),
                    modality: match tour.modality.as_str() {
                        "Blitz" => "Blitz".into(),
                        "Rapid" => "Rapid".into(),
                        _ => "Classical".into(),
                    },
                    objectives: tour.objectives,
                    rounds_count: tour.rounds_count.clamp(1, 30),
                    daily_training_minutes: avg_daily,
                    status: "upcoming".into(),
                    notes: if tour.time_control.trim().is_empty() {
                        "Cadastrado durante o onboarding personalizado.".into()
                    } else {
                        format!("Controle de tempo: {}", tour.time_control.trim())
                    },
                },
            );
        }
    }

    // Sincroniza o CoachProfile existente para que o Treinador Adaptativo use as mesmas preferências.
    let active_days: Vec<String> = saved_avail
        .iter()
        .filter(|d| !d.is_rest_day)
        .map(|d| d.day_code.clone())
        .collect();
    let avg_daily_min = if active_days.is_empty() {
        30
    } else {
        (weekly_minutes / active_days.len() as i32).clamp(15, 360)
    };
    let primary_mod = modalities
        .iter()
        .find(|m| matches!(m.as_str(), "Classical" | "Rapid" | "Blitz"))
        .cloned()
        .unwrap_or_else(|| "Rapid".into());

    let mut coach_prof = coach::get_coach_profile(path).unwrap_or_else(|_| CoachProfile::default());
    coach_prof.daily_minutes = avg_daily_min;
    if !active_days.is_empty() {
        coach_prof.training_days = active_days;
    }
    coach_prof.primary_modality = primary_mod;
    coach_prof.chess_goal = if !req.custom_goal_text.trim().is_empty() {
        req.custom_goal_text.trim().to_owned()
    } else {
        goal_description(&primary_goal).to_owned()
    };
    if !tournament_name.is_empty() {
        coach_prof.next_tournament_name = tournament_name;
        coach_prof.next_tournament_date = tournament_date;
    }
    let _ = coach::save_coach_profile(path, coach_prof);
    let _ = get_today_workout(path, Some(key), None);

    get_onboarding_state(path, Some(key))
}

fn goal_description(code: &str) -> &'static str {
    match code {
        "learn_from_scratch" => "Aprender fundamentos, regras e padrões essenciais do xadrez",
        "increase_rating" => {
            "Aumentar consistência prática e evoluir o rating de forma sustentável"
        }
        "improve_tactics" => "Afiar visão tática, cálculo e reconhecimento de padrões",
        "build_openings" => "Construir um repertório sólido compreendendo planos estratégicos",
        "improve_middlegame" => {
            "Aprimorar avaliação posicional, planejamento e cálculo no meio-jogo"
        }
        "improve_endgames" => "Dominar técnica de finais essenciais e conversão de vantagens",
        "analyze_games" => {
            "Analisar regularmente as próprias partidas e eliminar erros recorrentes"
        }
        "prepare_tournaments" => "Preparar-se de forma estruturada para campeonatos",
        "become_competitive" => "Desenvolver rotina completa de jogador competitivo",
        "play_for_fun" => "Estudar de forma leve, prazerosa e progressiva",
        _ => "Evoluir de forma equilibrada em táticas, aberturas, meio-jogo e finais",
    }
}

// ============================================================================
// Geração inteligente do "Treino de hoje" (com orçamento real e suavização)
// ============================================================================

struct PillarCandidate {
    pillar: &'static str,
    title: &'static str,
    subtitle: &'static str,
    target_view: &'static str,
    weight: f64,
    reason: String,
}

fn build_pillar_candidates(
    state: &OnboardingStateView,
    analyzed_games: usize,
    due_reviews: usize,
    has_tournament: bool,
    weak_endgames: bool,
    weak_tactics: bool,
    weak_openings: bool,
) -> (Vec<PillarCandidate>, Option<String>) {
    let mut candidates = vec![
        PillarCandidate {
            pillar: "tactics",
            title: "Sessão de táticas orientada",
            subtitle: "Reconhecimento de padrões e precisão tática no seu nível",
            target_view: "tactics",
            weight: 1.35,
            reason: "Treino regular de táticas reduz peças indefesas e erros imediatos.".into(),
        },
        PillarCandidate {
            pillar: "reviews",
            title: "Revisões espaçadas do dia",
            subtitle: "Consolide exercícios, aberturas e lições prestes a vencer",
            target_view: "reviews",
            weight: if due_reviews > 0 { 1.3 } else { 0.45 },
            reason: if due_reviews > 0 {
                format!("Você tem {due_reviews} revisão(ões) pronta(s) para consolidar na memória.")
            } else {
                "Revisão leve para manter a retenção em dia.".into()
            },
        },
        PillarCandidate {
            pillar: "openings",
            title: "Estudo de aberturas e planos",
            subtitle: "Pratique ideias principais do seu repertório",
            target_view: "openings",
            weight: 0.95,
            reason:
                "Compreender planos típicos da abertura evita dificuldades já nos primeiros lances."
                    .into(),
        },
        PillarCandidate {
            pillar: "endgames",
            title: "Técnica de finais essenciais",
            subtitle: "Treine posições fundamentais e conversão de vantagem",
            target_view: "endgames",
            weight: 0.90,
            reason: "Finais bem jogados convertem vantagens pequenas e salvam posições difíceis."
                .into(),
        },
        PillarCandidate {
            pillar: "middlegame",
            title: "Estratégia e cálculo de meio-jogo",
            subtitle: "Avalie a posição, compare planos e exercite lances candidatos",
            target_view: "middlegame",
            weight: 0.85,
            reason: "Fortalece a tomada de decisão estratégica quando não há tática imediata."
                .into(),
        },
        PillarCandidate {
            pillar: "books",
            title: "Leitura acompanhada de livro",
            subtitle: "Avance um trecho com tabuleiro interativo e exercícios",
            target_view: "books",
            weight: 0.70,
            reason: "Estudo estruturado aprofunda o raciocínio em capítulos progressivos.".into(),
        },
        PillarCandidate {
            pillar: "game_analysis",
            title: "Revisar uma partida pessoal",
            subtitle: "Identifique momentos críticos e alternativas mais sólidas",
            target_view: "catalog",
            weight: if analyzed_games > 0 { 0.95 } else { 0.55 },
            reason: "Aprender com os próprios erros gera ganho prático imediato.".into(),
        },
    ];

    if has_tournament {
        candidates.push(PillarCandidate {
            pillar: "tournament",
            title: "Preparação para campeonato",
            subtitle: "Avance nas tarefas e simulações do seu próximo torneio",
            target_view: "tournaments",
            weight: 1.15,
            reason: "Mantém seu cronograma competitivo alinhado com a data do campeonato.".into(),
        });
    }

    // Ajustes por objetivo principal
    for c in &mut candidates {
        match state.primary_goal.as_str() {
            "improve_tactics" if c.pillar == "tactics" => c.weight += 0.75,
            "build_openings" if c.pillar == "openings" => c.weight += 0.75,
            "improve_middlegame" if c.pillar == "middlegame" => c.weight += 0.75,
            "improve_endgames" if c.pillar == "endgames" => c.weight += 0.75,
            "analyze_games" if c.pillar == "game_analysis" => c.weight += 0.75,
            "prepare_tournaments" | "become_competitive" if c.pillar == "tournament" => {
                c.weight += 0.65
            }
            "learn_from_scratch" if matches!(c.pillar, "tactics" | "endgames" | "openings") => {
                c.weight += 0.35
            }
            _ => {}
        }

        // Ajustes por modalidade prioritária (Blitz, Rápidas, Pensadas)
        let primary_mod = state
            .priority_modalities
            .first()
            .map(String::as_str)
            .unwrap_or("Rapid");
        match primary_mod {
            "Blitz" => {
                if matches!(c.pillar, "tactics" | "openings") {
                    c.weight += 0.25;
                }
            }
            "Classical" => {
                if matches!(c.pillar, "middlegame" | "endgames" | "game_analysis") {
                    c.weight += 0.25;
                }
            }
            _ => {
                if matches!(c.pillar, "tactics" | "middlegame" | "endgames") {
                    c.weight += 0.15;
                }
            }
        }

        // Preferências de estudo (influenciam sem anular necessidades reais)
        for pref in &state.study_preferences {
            if (pref == "books" && c.pillar == "books")
                || (pref == "puzzles" && c.pillar == "tactics")
                || (pref == "game_analysis" && c.pillar == "game_analysis")
                || (pref == "lessons" && matches!(c.pillar, "openings" | "middlegame" | "endgames"))
                || (pref == "tournaments" && c.pillar == "tournament")
            {
                c.weight += 0.25;
            }
        }
    }

    // Adaptação conservadora baseada em evidências reais (exige amostra mínima >= 3 partidas analisadas!)
    let mut adjustment_note: Option<String> = None;
    if analyzed_games >= 3 {
        if weak_endgames {
            if let Some(c) = candidates.iter_mut().find(|c| c.pillar == "endgames") {
                c.weight += 0.45;
                c.reason =
                    "Aumentamos seu treino de finais esta semana porque encontramos dificuldades recorrentes em finais nas suas partidas analisadas."
                        .into();
                adjustment_note = Some(c.reason.clone());
            }
        } else if weak_tactics {
            if let Some(c) = candidates.iter_mut().find(|c| c.pillar == "tactics") {
                c.weight += 0.40;
                c.reason =
                    "Reforçamos táticas porque suas partidas recentes mostraram oportunidades táticas desperdiçadas ou peças indefesas."
                        .into();
                adjustment_note = Some(c.reason.clone());
            }
        } else if weak_openings {
            if let Some(c) = candidates.iter_mut().find(|c| c.pillar == "openings") {
                c.weight += 0.40;
                c.reason =
                    "Destacamos aberturas porque identificamos dificuldades recorrentes na fase inicial das suas partidas analisadas."
                        .into();
                adjustment_note = Some(c.reason.clone());
            }
        }
    }

    (candidates, adjustment_note)
}

/// Distribui exatamente o orçamento diário em blocos realistas, garantindo que
/// a soma de `planned_minutes` NUNCA ultrapasse `budget_minutes`.
fn allocate_daily_blocks(
    mut candidates: Vec<PillarCandidate>,
    budget_minutes: i32,
    prefer_short_sessions: bool,
    day_of_week: i32,
) -> Vec<(PillarCandidate, i32)> {
    if budget_minutes <= 0 {
        return Vec::new();
    }
    // Rotação semanal leve para variar áreas secundárias sem perder o foco principal
    for (idx, c) in candidates.iter_mut().enumerate() {
        if ((idx as i32 + day_of_week) % 3) == 0 {
            c.weight += 0.12;
        }
    }
    candidates.sort_by(|a, b| {
        b.weight
            .partial_cmp(&a.weight)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let max_blocks = if budget_minutes <= 20 {
        1
    } else if budget_minutes <= 40 {
        2
    } else if budget_minutes <= 75 {
        if prefer_short_sessions {
            4
        } else {
            3
        }
    } else if budget_minutes <= 120 {
        4
    } else {
        5
    };

    let selected: Vec<PillarCandidate> = candidates.into_iter().take(max_blocks).collect();
    if selected.is_empty() {
        return Vec::new();
    }

    let total_weight: f64 = selected.iter().map(|c| c.weight.max(0.1)).sum();
    let mut allocated: Vec<i32> = Vec::with_capacity(selected.len());
    let mut remaining = budget_minutes;

    for (idx, cand) in selected.iter().enumerate() {
        if idx + 1 == selected.len() {
            allocated.push(remaining.max(1));
            remaining = 0;
        } else {
            let raw = ((budget_minutes as f64) * (cand.weight / total_weight)).round() as i32;
            // Arredonda em múltiplos de 5 quando orçamento permite, sem jamais estourar
            let rounded = if budget_minutes >= 25 {
                ((raw + 2) / 5 * 5).max(5)
            } else {
                raw.max(5)
            };
            let min_reserve_for_rest = ((selected.len() - idx - 1) as i32) * 5;
            let capped = rounded
                .min((remaining - min_reserve_for_rest).max(1))
                .max(1);
            allocated.push(capped);
            remaining -= capped;
        }
    }

    // Garantia explícita de invariante: soma <= budget_minutes
    let sum: i32 = allocated.iter().sum();
    if sum > budget_minutes {
        let mut excess = sum - budget_minutes;
        for mins in allocated.iter_mut().rev() {
            if excess <= 0 {
                break;
            }
            let reducible = (*mins - 1).max(0).min(excess);
            *mins -= reducible;
            excess -= reducible;
        }
    }

    selected.into_iter().zip(allocated).collect()
}

pub fn get_today_workout(
    path: &Path,
    profile_key: Option<i64>,
    date_ymd_override: Option<String>,
) -> AppResult<TodayWorkoutView> {
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, profile_key);
    let target_date = date_ymd_override
        .as_deref()
        .and_then(parse_ymd)
        .unwrap_or_else(today_utc_date);
    let date_ymd = format_date_ymd(target_date);
    let dow = weekday_to_index(target_date.weekday());
    let day_label = DAY_SPECS[dow as usize].2.to_owned();

    let state = get_onboarding_state(path, Some(key))?;
    let day_avail = state
        .availability
        .iter()
        .find(|d| d.day_of_week == dow)
        .cloned()
        .unwrap_or_else(|| default_availability()[dow as usize].clone());

    // Verifica se ontem teve dia de treino não concluído (redistribuição realista SEM sobrecarregar!)
    let yesterday = target_date - Duration::days(1);
    let yesterday_ymd = format_date_ymd(yesterday);
    let missed_yesterday_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM daily_training_tasks
             WHERE profile_key = ?1 AND date_ymd = ?2 AND status IN ('pending', 'paused')",
            params![key, yesterday_ymd],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let missed_yesterday_notice = if missed_yesterday_count > 0 && !day_avail.is_rest_day {
        Some("Sem problema por ter pausado ontem — mantivemos sua carga de hoje dentro do seu tempo real, sem acumular tarefas atrasadas.".into())
    } else {
        None
    };

    let existing_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM daily_training_tasks WHERE profile_key = ?1 AND date_ymd = ?2",
            params![key, date_ymd],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let mut adaptation_summary: Option<String> = conn
        .query_row(
            "SELECT summary FROM coach_plan_adjustments WHERE profile_key = ?1 ORDER BY created_at_ms DESC LIMIT 1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;

    if existing_count == 0 && !day_avail.is_rest_day && day_avail.minutes > 0 {
        let now = now_ms();
        let due_reviews: usize = conn
            .query_row(
                "SELECT
                    (SELECT COUNT(*) FROM academy_exercises WHERE srs_due_at_ms > 0 AND srs_due_at_ms <= ?1) +
                    (SELECT COUNT(*) FROM book_review_items WHERE due_at_ms <= ?1)",
                params![now],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0) as usize;
        let has_tournament: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM tournaments WHERE status IN ('upcoming', 'active')",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            > 0;

        let intel = generate_report(path, &IntelligenceQuery::default()).ok();
        let analyzed_games = intel
            .as_ref()
            .map(|r| r.aggregated.quality.analyzed_games)
            .unwrap_or(0);
        let mut weak_endgames = false;
        let mut weak_tactics = false;
        let mut weak_openings = false;
        if let Some(ref rep) = intel {
            for p in &rep.priorities {
                if p.priority_score >= 30.0 && p.avg_confidence >= 0.45 {
                    let pat = p.pattern.as_str();
                    if pat.contains("endgame") {
                        weak_endgames = true;
                    } else if pat.contains("tactic")
                        || pat.contains("hanging")
                        || pat.contains("blunder")
                    {
                        weak_tactics = true;
                    } else if pat.contains("opening") {
                        weak_openings = true;
                    }
                }
            }
        }

        let (candidates, adj_note) = build_pillar_candidates(
            &state,
            analyzed_games,
            due_reviews,
            has_tournament,
            weak_endgames,
            weak_tactics,
            weak_openings,
        );
        if let Some(ref note) = adj_note {
            let _ = conn.execute(
                "INSERT INTO coach_plan_adjustments (profile_key, date_ymd, summary, evidence_json, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    key,
                    date_ymd,
                    note,
                    format!("{{\"analyzedGames\":{analyzed_games}}}"),
                    now
                ],
            );
            adaptation_summary = Some(note.clone());
        }

        let blocks = allocate_daily_blocks(
            candidates,
            day_avail.minutes,
            state.prefer_short_sessions,
            dow,
        );

        let mut insert = conn
            .prepare(
                "INSERT INTO daily_training_tasks (
                    profile_key, date_ymd, sort_order, pillar, title, subtitle, reason,
                    planned_minutes, actual_minutes, status, target_view, target_payload_json, updated_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 'pending', ?9, '{}', ?10)",
            )
            .map_err(db_error)?;
        for (idx, (cand, mins)) in blocks.into_iter().enumerate() {
            insert
                .execute(params![
                    key,
                    date_ymd,
                    idx as i32,
                    cand.pillar,
                    cand.title,
                    cand.subtitle,
                    cand.reason,
                    mins,
                    cand.target_view,
                    now,
                ])
                .map_err(db_error)?;
        }
    }

    let mut stmt = conn
        .prepare(
            "SELECT id, profile_key, date_ymd, sort_order, pillar, title, subtitle, reason,
                    planned_minutes, actual_minutes, status, target_view, target_payload_json,
                    started_at_ms, completed_at_ms, updated_at_ms
             FROM daily_training_tasks
             WHERE profile_key = ?1 AND date_ymd = ?2
             ORDER BY sort_order ASC, id ASC",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![key, date_ymd], |r| {
            Ok(DailyTrainingTaskView {
                id: r.get(0)?,
                profile_key: r.get(1)?,
                date_ymd: r.get(2)?,
                sort_order: r.get(3)?,
                pillar: r.get(4)?,
                title: r.get(5)?,
                subtitle: r.get(6)?,
                reason: r.get(7)?,
                planned_minutes: r.get(8)?,
                actual_minutes: r.get(9)?,
                status: r.get(10)?,
                target_view: r.get(11)?,
                target_payload_json: r.get(12)?,
                started_at_ms: r.get(13)?,
                completed_at_ms: r.get(14)?,
                updated_at_ms: r.get(15)?,
            })
        })
        .map_err(db_error)?;
    let mut tasks = Vec::new();
    for r in rows {
        tasks.push(r.map_err(db_error)?);
    }

    let planned_total: i32 = tasks
        .iter()
        .filter(|t| t.status != "skipped")
        .map(|t| t.planned_minutes)
        .sum();
    let completed_minutes: i32 = tasks.iter().map(|t| t.actual_minutes).sum();
    let completed_tasks = tasks.iter().filter(|t| t.status == "completed").count();
    let active_tasks = tasks.iter().filter(|t| t.status != "skipped").count();
    let progress_pct = if planned_total > 0 {
        ((completed_minutes as f64 / planned_total as f64) * 100.0).clamp(0.0, 100.0)
    } else if active_tasks > 0 {
        ((completed_tasks as f64 / active_tasks as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    Ok(TodayWorkoutView {
        profile_key: key,
        date_ymd,
        day_label,
        is_rest_day: day_avail.is_rest_day,
        planned_total_minutes: planned_total,
        completed_minutes,
        completed_tasks,
        total_tasks: tasks.len(),
        progress_pct: (progress_pct * 10.0).round() / 10.0,
        missed_yesterday_notice,
        adaptation_summary,
        tasks,
    })
}

struct TaskUpdateMeta {
    profile_key: i64,
    date_ymd: String,
    sort_order: i32,
    pillar: String,
    title: String,
    planned_min: i32,
    actual_min: i32,
    prev_status: String,
}

pub fn update_daily_task(path: &Path, req: UpdateDailyTaskRequest) -> AppResult<TodayWorkoutView> {
    let conn = connect(path)?;
    let now = now_ms();
    let row: Option<TaskUpdateMeta> = conn
        .query_row(
            "SELECT profile_key, date_ymd, sort_order, pillar, title, planned_minutes, actual_minutes, status
             FROM daily_training_tasks WHERE id = ?1",
            params![req.task_id],
            |r| {
                Ok(TaskUpdateMeta {
                    profile_key: r.get(0)?,
                    date_ymd: r.get(1)?,
                    sort_order: r.get(2)?,
                    pillar: r.get(3)?,
                    title: r.get(4)?,
                    planned_min: r.get(5)?,
                    actual_min: r.get(6)?,
                    prev_status: r.get(7)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    let Some(TaskUpdateMeta {
        profile_key,
        date_ymd,
        sort_order,
        pillar,
        title,
        planned_min,
        actual_min,
        prev_status,
    }) = row
    else {
        return Err("Atividade diária não encontrada.".into());
    };

    match req.action.as_str() {
        "start" | "resume" => {
            conn.execute(
                "UPDATE daily_training_tasks
                 SET status = 'in_progress', started_at_ms = COALESCE(started_at_ms, ?1), updated_at_ms = ?1
                 WHERE id = ?2",
                params![now, req.task_id],
            )
            .map_err(db_error)?;
        }
        "pause" => {
            let mins = req.actual_minutes.unwrap_or(actual_min).clamp(0, 480);
            conn.execute(
                "UPDATE daily_training_tasks
                 SET status = 'paused', actual_minutes = ?1, updated_at_ms = ?2
                 WHERE id = ?3",
                params![mins, now, req.task_id],
            )
            .map_err(db_error)?;
        }
        "partial" => {
            let mins = req
                .actual_minutes
                .unwrap_or((planned_min / 2).max(1))
                .clamp(1, 480);
            conn.execute(
                "UPDATE daily_training_tasks
                 SET status = 'partial', actual_minutes = ?1, updated_at_ms = ?2
                 WHERE id = ?3",
                params![mins, now, req.task_id],
            )
            .map_err(db_error)?;
            if prev_status != "completed" && prev_status != "partial" {
                let _ = conn.execute(
                    "INSERT INTO coach_session_logs (plan_id, date_ymd, block_pillar, title, planned_minutes, completed_minutes, completed, notes, logged_at_ms)
                     VALUES (NULL, ?1, ?2, ?3, ?4, ?5, 0, 'Conclusão parcial registrada no Treino de hoje.', ?6)",
                    params![date_ymd, pillar, title, planned_min, mins, now],
                );
            }
        }
        "complete" => {
            // Nunca registra minutos fictícios quando actual_minutes = 0 se o usuário forneceu tempo real;
            // quando o usuário marca concluída diretamente sem cronômetro, usa o tempo informado ou o planejado.
            let mins = req
                .actual_minutes
                .filter(|&m| m > 0)
                .unwrap_or(planned_min)
                .clamp(1, 480);
            conn.execute(
                "UPDATE daily_training_tasks
                 SET status = 'completed', actual_minutes = ?1, completed_at_ms = ?2, updated_at_ms = ?2
                 WHERE id = ?3",
                params![mins, now, req.task_id],
            )
            .map_err(db_error)?;
            if prev_status != "completed" {
                let _ = conn.execute(
                    "INSERT INTO coach_session_logs (plan_id, date_ymd, block_pillar, title, planned_minutes, completed_minutes, completed, notes, logged_at_ms)
                     VALUES (NULL, ?1, ?2, ?3, ?4, ?5, 1, 'Atividade concluída no Treino de hoje.', ?6)",
                    params![date_ymd, pillar, title, planned_min, mins, now],
                );
                unlock_achievement(
                    &conn,
                    profile_key,
                    "first_daily_task_completed",
                    "Primeiro passo concluído",
                    "Você concluiu sua primeira atividade do Treino de hoje.",
                    "consistencia",
                );
            }
        }
        "skip" => {
            conn.execute(
                "UPDATE daily_training_tasks SET status = 'skipped', updated_at_ms = ?1 WHERE id = ?2",
                params![now, req.task_id],
            )
            .map_err(db_error)?;
        }
        "duration" => {
            let new_planned = req.planned_minutes.unwrap_or(planned_min).clamp(5, 240);
            conn.execute(
                "UPDATE daily_training_tasks SET planned_minutes = ?1, updated_at_ms = ?2 WHERE id = ?3",
                params![new_planned, now, req.task_id],
            )
            .map_err(db_error)?;
        }
        "swap" => {
            let next_pillar = req.new_pillar.as_deref().unwrap_or("tactics");
            let (p, t, sub, view) = match next_pillar {
                "openings" => (
                    "openings",
                    "Estudo de aberturas e planos",
                    "Pratique ideias principais do seu repertório",
                    "openings",
                ),
                "middlegame" => (
                    "middlegame",
                    "Estratégia e cálculo de meio-jogo",
                    "Avalie a posição e exercite lances candidatos",
                    "middlegame",
                ),
                "endgames" => (
                    "endgames",
                    "Técnica de finais essenciais",
                    "Pratique finais fundamentais e conversão",
                    "endgames",
                ),
                "books" => (
                    "books",
                    "Leitura acompanhada de livro",
                    "Avance um trecho com tabuleiro interativo",
                    "books",
                ),
                "reviews" => (
                    "reviews",
                    "Revisões espaçadas do dia",
                    "Consolide conteúdos pendentes na memória",
                    "reviews",
                ),
                "game_analysis" => (
                    "game_analysis",
                    "Revisar uma partida pessoal",
                    "Analise erros críticos e alternativas",
                    "catalog",
                ),
                _ => (
                    "tactics",
                    "Sessão de táticas orientada",
                    "Reconhecimento de padrões e precisão tática",
                    "tactics",
                ),
            };
            conn.execute(
                "UPDATE daily_training_tasks
                 SET pillar = ?1, title = ?2, subtitle = ?3, target_view = ?4, status = 'pending', updated_at_ms = ?5
                 WHERE id = ?6",
                params![p, t, sub, view, now, req.task_id],
            )
            .map_err(db_error)?;
        }
        "reorder" => {
            let delta = req.direction.unwrap_or(-1);
            let target_order = (sort_order + delta).max(0);
            if let Ok(Some(neighbor_id)) = conn
                .query_row(
                    "SELECT id FROM daily_training_tasks
                     WHERE profile_key = ?1 AND date_ymd = ?2 AND sort_order = ?3 LIMIT 1",
                    params![profile_key, date_ymd, target_order],
                    |r| r.get::<_, i64>(0),
                )
                .optional()
            {
                let _ = conn.execute(
                    "UPDATE daily_training_tasks SET sort_order = ?1, updated_at_ms = ?2 WHERE id = ?3",
                    params![sort_order, now, neighbor_id],
                );
                let _ = conn.execute(
                    "UPDATE daily_training_tasks SET sort_order = ?1, updated_at_ms = ?2 WHERE id = ?3",
                    params![target_order, now, req.task_id],
                );
            }
        }
        _ => return Err("Ação de tarefa diária não reconhecida.".into()),
    }

    drop(conn);
    get_today_workout(path, Some(profile_key), Some(date_ymd))
}

// ============================================================================
// Rotina Semanal & "Minha evolução" (separando plataformas e respeitando descanso)
// ============================================================================

/// Calcula a sequência de dias consistentes respeitando explicitamente os dias de descanso
/// configurados pelo jogador (um dia de descanso planejado NÃO quebra a sequência!).
fn compute_streak_respecting_rest_days(
    today: time::Date,
    active_dates: &HashSet<String>,
    rest_weekdays: &HashSet<i32>,
) -> i32 {
    let mut streak = 0i32;
    for offset in 0..90 {
        let day = today - Duration::days(offset);
        let ymd = format_date_ymd(day);
        let dow = weekday_to_index(day.weekday());
        if active_dates.contains(&ymd) {
            streak += 1;
        } else if rest_weekdays.contains(&dow) {
            // Dia de descanso planejado preserva a sequência sem inflar artificialmente.
            continue;
        } else if offset == 0 {
            // Hoje ainda está em andamento: não zera a sequência até o dia terminar.
            continue;
        } else {
            break;
        }
    }
    streak
}

pub fn get_evolution_overview(
    path: &Path,
    profile_key: Option<i64>,
) -> AppResult<EvolutionOverviewView> {
    let conn = connect(path)?;
    let key = resolve_profile_key(&conn, profile_key);
    let today = today_utc_date();
    let now = now_ms();
    let since_7d_ymd = format_date_ymd(today - Duration::days(6));
    let since_30d_ymd = format_date_ymd(today - Duration::days(29));
    let since_7d_ms = now - 7 * 86_400_000;

    let availability = read_availability(&conn, key)?;
    let weekly_budget_minutes: i32 = availability
        .iter()
        .filter(|d| !d.is_rest_day)
        .map(|d| d.minutes)
        .sum();
    let rest_weekdays: HashSet<i32> = availability
        .iter()
        .filter(|d| d.is_rest_day)
        .map(|d| d.day_of_week)
        .collect();

    // Datas com atividade real (tarefas concluídas/parciais ou sessões registradas)
    let mut active_dates: HashSet<String> = HashSet::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT date_ymd FROM daily_training_tasks
                 WHERE profile_key = ?1 AND status IN ('completed', 'partial') AND actual_minutes > 0",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map(params![key], |r| r.get::<_, String>(0))
            .map_err(db_error)?;
        for d in rows.flatten() {
            active_dates.insert(d);
        }
    }
    let streak_days = compute_streak_respecting_rest_days(today, &active_dates, &rest_weekdays);
    let streak_note = if rest_weekdays.is_empty() {
        "Dias consecutivos com estudo registrado.".into()
    } else {
        "Seus dias de descanso planejados são respeitados e não quebram sua sequência.".into()
    };

    let study_minutes_7d: i32 = conn
        .query_row(
            "SELECT COALESCE(SUM(actual_minutes), 0) FROM daily_training_tasks
             WHERE profile_key = ?1 AND date_ymd >= ?2",
            params![key, since_7d_ymd],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let study_minutes_30d: i32 = conn
        .query_row(
            "SELECT COALESCE(SUM(actual_minutes), 0) FROM daily_training_tasks
             WHERE profile_key = ?1 AND date_ymd >= ?2",
            params![key, since_30d_ymd],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let tasks_completed_7d: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM daily_training_tasks
             WHERE profile_key = ?1 AND date_ymd >= ?2 AND status = 'completed'",
            params![key, since_7d_ymd],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize;
    let exercises_solved_7d: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM academy_attempts WHERE solved = 1 AND attempted_at_ms >= ?1",
            params![since_7d_ms],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize;

    let avg_accuracy_pct: Option<f64> = conn
        .query_row(
            "SELECT AVG(CASE
                WHEN g.player_color='white' THEN a.white_accuracy
                WHEN g.player_color='black' THEN a.black_accuracy
                ELSE (a.white_accuracy + a.black_accuracy) / 2.0
             END)
             FROM game_analyses a
             JOIN games g ON g.id = a.game_id",
            [],
            |r| r.get(0),
        )
        .ok()
        .flatten()
        .map(|v: f64| (v * 10.0).round() / 10.0);

    let recent_blunders_per_game: Option<f64> = conn
        .query_row(
            "SELECT AVG(CAST(
                CASE WHEN g.player_color='white' THEN a.white_blunders
                     WHEN g.player_color='black' THEN a.black_blunders
                     ELSE a.white_blunders + a.black_blunders END AS REAL))
             FROM game_analyses a
             JOIN games g ON g.id = a.game_id",
            [],
            |r| r.get(0),
        )
        .ok()
        .flatten()
        .map(|v: f64| (v * 10.0).round() / 10.0);

    let mastered_lessons_count: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM edu_lesson_progress WHERE mastery_status = 'mastered'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize;

    // Séries de rating ESTRITAMENTE separadas por (plataforma, modalidade)
    let raw_ratings = read_ratings(&conn, key)?;
    let mut grouped: HashMap<(String, String), Vec<RatingSeriesPoint>> = HashMap::new();
    for entry in raw_ratings {
        grouped
            .entry((entry.platform, entry.modality))
            .or_default()
            .push(RatingSeriesPoint {
                date: entry.reference_date,
                value: entry.rating_value,
                source: entry.source,
                is_provisional: entry.is_provisional,
            });
    }
    let mut rating_series: Vec<RatingSeriesView> = grouped
        .into_iter()
        .filter_map(|((platform, modality), points)| {
            let first = points.first()?;
            let last = points.last()?;
            Some(RatingSeriesView {
                platform,
                modality,
                latest_value: last.value,
                delta_from_first: last.value - first.value,
                is_provisional: last.is_provisional,
                points,
            })
        })
        .collect();
    rating_series.sort_by(|a, b| {
        a.platform
            .cmp(&b.platform)
            .then(a.modality.cmp(&b.modality))
    });

    // Semana atual (Segunda a Domingo)
    let today_dow = weekday_to_index(today.weekday());
    let monday = today - Duration::days(i64::from(today_dow));
    let mut weekly_days = Vec::with_capacity(7);
    for day_avail in &availability {
        let day_date = monday + Duration::days(i64::from(day_avail.day_of_week));
        let ymd = format_date_ymd(day_date);
        let done_min: i32 = conn
            .query_row(
                "SELECT COALESCE(SUM(actual_minutes), 0) FROM daily_training_tasks
                 WHERE profile_key = ?1 AND date_ymd = ?2",
                params![key, ymd],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let focus_areas = if day_avail.is_rest_day {
            vec!["Descanso planejado".into()]
        } else {
            match day_avail.day_of_week {
                0 => vec!["Táticas".into(), "Revisões".into()],
                1 => vec!["Aberturas".into(), "Táticas".into()],
                2 => vec!["Meio-jogo".into(), "Partidas".into()],
                3 => vec!["Finais".into(), "Revisões".into()],
                4 => vec!["Táticas".into(), "Livros".into()],
                5 => vec!["Revisão de partidas".into(), "Finais".into()],
                _ => vec!["Estudo leve".into(), "Revisões".into()],
            }
        };
        weekly_days.push(WeeklyDayOverview {
            day_of_week: day_avail.day_of_week,
            day_code: day_avail.day_code.clone(),
            day_label: day_avail.day_label.clone(),
            date_ymd: ymd,
            is_today: day_avail.day_of_week == today_dow,
            is_rest_day: day_avail.is_rest_day,
            planned_minutes: day_avail.minutes,
            completed_minutes: done_min,
            focus_areas,
        });
    }

    let weekly_completion_pct = if weekly_budget_minutes > 0 {
        ((study_minutes_7d as f64 / weekly_budget_minutes as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    if streak_days >= 3 {
        unlock_achievement(
            &conn,
            key,
            "streak_3_days",
            "Ritmo constante (3 dias)",
            "Você manteve sua rotina ativa por 3 dias de estudo respeitando seus descansos.",
            "consistencia",
        );
    }

    let goals = read_goals(&conn, key)?;
    let mut adj_stmt = conn
        .prepare(
            "SELECT summary FROM coach_plan_adjustments WHERE profile_key = ?1 ORDER BY created_at_ms DESC LIMIT 5",
        )
        .map_err(db_error)?;
    let recent_adjustments: Vec<String> = adj_stmt
        .query_map(params![key], |r| r.get(0))
        .map_err(db_error)?
        .flatten()
        .collect();

    let mut ach_stmt = conn
        .prepare(
            "SELECT achievement_key, title, description, category, unlocked_at_ms
             FROM pedagogical_achievements
             WHERE profile_key = ?1
             ORDER BY unlocked_at_ms DESC",
        )
        .map_err(db_error)?;
    let achievements: Vec<PedagogicalAchievementView> = ach_stmt
        .query_map(params![key], |r| {
            Ok(PedagogicalAchievementView {
                achievement_key: r.get(0)?,
                title: r.get(1)?,
                description: r.get(2)?,
                category: r.get(3)?,
                unlocked_at_ms: r.get(4)?,
            })
        })
        .map_err(db_error)?
        .flatten()
        .collect();

    let weekly_review = WeeklyReviewSummary {
        completed_summary: format!(
            "{study_minutes_7d} min estudados nos últimos 7 dias ({tasks_completed_7d} atividade(s) concluída(s), {exercises_solved_7d} exercício(s) resolvido(s))."
        ),
        improved_summary: if let Some(acc) = avg_accuracy_pct {
            format!("Precisão média das partidas analisadas: {acc:.1}%.")
        } else {
            "Conclua exercícios e analise algumas partidas para destravar tendências de melhoria."
                .into()
        },
        attention_summary: if let Some(b) = recent_blunders_per_game {
            format!("Média recente de erros graves por partida: {b:.1}. Revisar posições críticas ajuda a reduzir este índice.")
        } else {
            "Ainda há poucas partidas analisadas — o plano mantém recomendações equilibradas e conservadoras.".into()
        },
        next_adjustment_summary: recent_adjustments.first().cloned().unwrap_or_else(|| {
            "O treinador ajustará automaticamente os blocos quando acumular novas amostras de treino e partidas."
                .into()
        }),
    };

    Ok(EvolutionOverviewView {
        profile_key: key,
        streak_days,
        streak_note,
        study_minutes_7d,
        study_minutes_30d,
        weekly_budget_minutes,
        weekly_completion_pct: (weekly_completion_pct * 10.0).round() / 10.0,
        tasks_completed_7d,
        exercises_solved_7d,
        avg_accuracy_pct,
        recent_blunders_per_game,
        mastered_lessons_count,
        rating_series,
        goals,
        weekly_days,
        weekly_review,
        recent_adjustments,
        achievements,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onboarding_draft_resume_and_per_profile_isolation() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("onboarding_test.sqlite3");

        // Rascunho do perfil 1
        let draft1 = save_onboarding_draft(
            &db,
            SaveOnboardingDraftRequest {
                profile_key: Some(1),
                current_step: 4,
                primary_goal: Some("improve_endgames".into()),
                secondary_goals: Some(vec!["improve_tactics".into()]),
                custom_goal_text: None,
                experience_level: Some("intermediate".into()),
                priority_modalities: Some(vec!["Classical".into()]),
                study_preferences: None,
                preferred_time_of_day: Some("evening".into()),
                max_session_minutes: Some(60),
                prefer_short_sessions: Some(false),
                variable_availability: Some(true),
                draft_json: Some("{\"step4\":\"saved\"}".into()),
                diagnostic_assessment_id: None,
            },
        )
        .unwrap();
        assert_eq!(draft1.status, "in_progress");
        assert_eq!(draft1.current_step, 4);
        assert_eq!(draft1.primary_goal, "improve_endgames");

        // Perfil 2 deve permanecer isolado (não enxerga rascunho nem metas do perfil 1)
        let state2 = get_onboarding_state(&db, Some(2)).unwrap();
        assert_eq!(state2.status, "not_started");
        assert_eq!(state2.current_step, 1);
        assert_eq!(state2.primary_goal, "improve_all");
    }

    #[test]
    fn separates_ratings_by_platform_and_evaluates_goal_realism() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("ratings_goals.sqlite3");

        add_rating_entry(
            &db,
            RatingEntryInput {
                profile_key: Some(10),
                platform: "chesscom".into(),
                modality: "Blitz".into(),
                rating_value: 1180,
                source: "manual".into(),
                is_provisional: false,
                reference_date: "2026-12-01".into(),
                notes: "".into(),
            },
        )
        .unwrap();
        add_rating_entry(
            &db,
            RatingEntryInput {
                profile_key: Some(10),
                platform: "lichess".into(),
                modality: "Rapid".into(),
                rating_value: 1520,
                source: "manual".into(),
                is_provisional: false,
                reference_date: "2026-12-01".into(),
                notes: "".into(),
            },
        )
        .unwrap();

        let goal = save_training_goal(
            &db,
            TrainingGoalInput {
                id: None,
                profile_key: Some(10),
                goal_kind: "rating".into(),
                horizon: "short".into(),
                horizon_months: 3,
                title: "Chegar a 1600 no Blitz Chess.com".into(),
                platform: "chesscom".into(),
                modality: "Blitz".into(),
                baseline_rating: Some(1180),
                target_rating: Some(1600),
                target_numeric_value: None,
                current_numeric_value: 0,
                target_date: "2027-03-01".into(),
                priority: 1,
                status: "active".into(),
            },
        )
        .unwrap();
        assert!(goal.realism_note.contains("Meta ambiciosa"));

        let evo = get_evolution_overview(&db, Some(10)).unwrap();
        assert_eq!(evo.rating_series.len(), 2);
        assert!(evo
            .rating_series
            .iter()
            .any(|s| s.platform == "chesscom" && s.modality == "Blitz" && s.latest_value == 1180));
        assert!(evo
            .rating_series
            .iter()
            .any(|s| s.platform == "lichess" && s.modality == "Rapid" && s.latest_value == 1520));
    }

    #[test]
    fn daily_workout_strictly_respects_budget_and_rest_days() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("budget_test.sqlite3");

        // Orçamento curto (15 min na segunda) e descanso na quarta
        let custom_days = vec![
            DayAvailabilityEntry {
                day_of_week: 0,
                day_code: "mon".into(),
                day_label: "Segunda".into(),
                minutes: 15,
                is_rest_day: false,
                preferred_slot: "morning".into(),
            },
            DayAvailabilityEntry {
                day_of_week: 2,
                day_code: "wed".into(),
                day_label: "Quarta".into(),
                minutes: 0,
                is_rest_day: true,
                preferred_slot: "flexible".into(),
            },
            DayAvailabilityEntry {
                day_of_week: 5,
                day_code: "sat".into(),
                day_label: "Sábado".into(),
                minutes: 180,
                is_rest_day: false,
                preferred_slot: "afternoon".into(),
            },
        ];
        save_training_availability(&db, Some(5), custom_days).unwrap();

        // 2026-12-14 é segunda-feira
        let monday_workout = get_today_workout(&db, Some(5), Some("2026-12-14".into())).unwrap();
        assert!(!monday_workout.is_rest_day);
        assert!(monday_workout.planned_total_minutes <= 15);
        assert!(!monday_workout.tasks.is_empty());

        // 2026-12-16 é quarta-feira (dia de descanso!)
        let wed_workout = get_today_workout(&db, Some(5), Some("2026-12-16".into())).unwrap();
        assert!(wed_workout.is_rest_day);
        assert_eq!(wed_workout.tasks.len(), 0);

        // 2026-12-19 é sábado (180 min)
        let sat_workout = get_today_workout(&db, Some(5), Some("2026-12-19".into())).unwrap();
        assert!(!sat_workout.is_rest_day);
        assert!(sat_workout.planned_total_minutes <= 180);
        assert!(sat_workout.tasks.len() >= 3);
    }

    #[test]
    fn streak_respects_planned_rest_days_without_breaking() {
        let today = parse_ymd("2026-12-17").unwrap(); // quinta
        let active: HashSet<String> = HashSet::from([
            "2026-12-17".into(), // qui
            "2026-12-15".into(), // ter
            "2026-12-14".into(), // seg
        ]);
        let rest: HashSet<i32> = HashSet::from([2]); // quarta é descanso planejado
        assert_eq!(
            compute_streak_respecting_rest_days(today, &active, &rest),
            3
        );
    }
}
