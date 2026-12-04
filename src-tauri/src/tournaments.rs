use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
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
pub struct TournamentInput {
    pub id: Option<i64>,
    pub name: String,
    pub start_date: String,
    #[serde(default)]
    pub end_date: String,
    #[serde(default = "default_modality")]
    pub modality: String,
    #[serde(default)]
    pub objectives: String,
    #[serde(default = "default_rounds")]
    pub rounds_count: i64,
    #[serde(default = "default_daily_minutes")]
    pub daily_training_minutes: i64,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default)]
    pub notes: String,
}

fn default_modality() -> String {
    "Classical".into()
}
fn default_rounds() -> i64 {
    7
}
fn default_daily_minutes() -> i64 {
    60
}
fn default_status() -> String {
    "upcoming".into()
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentSummary {
    pub id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub modality: String,
    pub objectives: String,
    pub rounds_count: i64,
    pub daily_training_minutes: i64,
    pub status: String,
    pub notes: String,
    pub prep_total_items: i64,
    pub prep_completed_items: i64,
    pub prep_completion_pct: f64,
    pub reviewed_rounds: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentPrepItem {
    pub id: i64,
    pub tournament_id: i64,
    pub category: String,
    pub title: String,
    pub description: String,
    pub target_minutes: i64,
    pub completed_minutes: i64,
    pub completed: bool,
    pub priority: i64,
    pub evidence_note: String,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentRound {
    pub id: i64,
    pub tournament_id: i64,
    pub round_number: i64,
    pub opponent_name: String,
    pub opponent_rating: Option<i64>,
    pub player_color: String,
    pub result: String,
    pub game_id: Option<i64>,
    pub time_management_note: String,
    pub post_round_review: String,
    pub key_takeaways: String,
    pub reviewed: bool,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentDetail {
    pub tournament: TournamentSummary,
    pub prep_items: Vec<TournamentPrepItem>,
    pub rounds: Vec<TournamentRound>,
    pub target_minutes_total: i64,
    pub completed_minutes_total: i64,
    pub study_only_disclaimer: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePrepItemRequest {
    pub id: i64,
    pub completed: bool,
    pub completed_minutes: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentRoundInput {
    pub tournament_id: i64,
    pub round_number: i64,
    #[serde(default)]
    pub opponent_name: String,
    pub opponent_rating: Option<i64>,
    #[serde(default = "default_color")]
    pub player_color: String,
    #[serde(default = "default_result")]
    pub result: String,
    pub game_id: Option<i64>,
    #[serde(default)]
    pub time_management_note: String,
    #[serde(default)]
    pub post_round_review: String,
    #[serde(default)]
    pub key_takeaways: String,
    #[serde(default)]
    pub reviewed: bool,
}

fn default_color() -> String {
    "white".into()
}
fn default_result() -> String {
    "*".into()
}

pub fn list_tournaments(db_path: &Path) -> AppResult<Vec<TournamentSummary>> {
    let conn = connect(db_path)?;
    let mut st = conn
        .prepare(
            "SELECT t.id, t.name, t.start_date, t.end_date, t.modality, t.objectives,
                    t.rounds_count, t.daily_training_minutes, t.status, t.notes, t.updated_at_ms,
                    (SELECT COUNT(*) FROM tournament_prep_items i WHERE i.tournament_id = t.id) AS total_items,
                    (SELECT COUNT(*) FROM tournament_prep_items i WHERE i.tournament_id = t.id AND i.completed = 1) AS done_items,
                    (SELECT COUNT(*) FROM tournament_rounds r WHERE r.tournament_id = t.id AND r.reviewed = 1) AS reviewed_rounds
             FROM tournaments t
             ORDER BY t.start_date ASC, t.id DESC",
        )
        .map_err(db_error)?;
    let iter = st
        .query_map([], |r| {
            let total_items: i64 = r.get(11)?;
            let done_items: i64 = r.get(12)?;
            let pct = if total_items > 0 {
                (done_items as f64 / total_items as f64) * 100.0
            } else {
                0.0
            };
            Ok(TournamentSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                start_date: r.get(2)?,
                end_date: r.get(3)?,
                modality: r.get(4)?,
                objectives: r.get(5)?,
                rounds_count: r.get(6)?,
                daily_training_minutes: r.get(7)?,
                status: r.get(8)?,
                notes: r.get(9)?,
                updated_at_ms: r.get(10)?,
                prep_total_items: total_items,
                prep_completed_items: done_items,
                prep_completion_pct: (pct * 10.0).round() / 10.0,
                reviewed_rounds: r.get(13)?,
            })
        })
        .map_err(db_error)?;
    iter.collect::<Result<Vec<_>, _>>().map_err(db_error)
}

pub fn save_tournament(db_path: &Path, input: TournamentInput) -> AppResult<TournamentDetail> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 120 {
        return Err("Informe um nome válido para o torneio (1 a 120 caracteres).".into());
    }
    let start_date = input.start_date.trim();
    if start_date.len() < 8 || start_date.len() > 16 {
        return Err("Informe a data de início do torneio no formato YYYY-MM-DD.".into());
    }
    let rounds_count = input.rounds_count.clamp(1, 30);
    let daily_minutes = input.daily_training_minutes.clamp(10, 480);
    let status = match input.status.trim().to_lowercase().as_str() {
        "active" => "active",
        "completed" => "completed",
        _ => "upcoming",
    };
    let modality = match input.modality.trim() {
        "Classical" | "Rapid" | "Blitz" | "Bullet" | "Correspondence" => input.modality.trim(),
        _ => "Classical",
    };

    let ts = now_ms();
    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let tournament_id = if let Some(id) = input.id {
        let updated = tx
            .execute(
                "UPDATE tournaments
                 SET name = ?1, start_date = ?2, end_date = ?3, modality = ?4, objectives = ?5,
                     rounds_count = ?6, daily_training_minutes = ?7, status = ?8, notes = ?9, updated_at_ms = ?10
                 WHERE id = ?11",
                params![
                    name,
                    start_date,
                    input.end_date.trim(),
                    modality,
                    input.objectives.trim(),
                    rounds_count,
                    daily_minutes,
                    status,
                    input.notes.trim(),
                    ts,
                    id,
                ],
            )
            .map_err(db_error)?;
        if updated == 0 {
            return Err("Torneio não encontrado para atualização.".into());
        }
        id
    } else {
        tx.execute(
            "INSERT INTO tournaments
                (name, start_date, end_date, modality, objectives, rounds_count, daily_training_minutes, status, notes, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
            params![
                name,
                start_date,
                input.end_date.trim(),
                modality,
                input.objectives.trim(),
                rounds_count,
                daily_minutes,
                status,
                input.notes.trim(),
                ts,
            ],
        )
        .map_err(db_error)?;
        tx.last_insert_rowid()
    };

    // Garante slots de rodadas 1..=rounds_count para revisão pós-rodada
    for r in 1..=rounds_count {
        tx.execute(
            "INSERT OR IGNORE INTO tournament_rounds
                (tournament_id, round_number, opponent_name, player_color, result, updated_at_ms)
             VALUES (?1, ?2, '', ?3, '*', ?4)",
            params![
                tournament_id,
                r,
                if r % 2 == 1 { "white" } else { "black" },
                ts,
            ],
        )
        .map_err(db_error)?;
    }

    let existing_items: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM tournament_prep_items WHERE tournament_id = ?1",
            [tournament_id],
            |r| r.get(0),
        )
        .map_err(db_error)?;

    if existing_items == 0 {
        populate_evidence_based_prep_items(
            &tx,
            tournament_id,
            modality,
            daily_minutes,
            rounds_count,
            ts,
        )?;
    }

    tx.commit().map_err(db_error)?;
    get_tournament_detail(db_path, tournament_id)
}

pub fn regenerate_tournament_prep_plan(
    db_path: &Path,
    tournament_id: i64,
) -> AppResult<TournamentDetail> {
    let ts = now_ms();
    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let row: Option<(String, i64, i64)> = tx
        .query_row(
            "SELECT modality, daily_training_minutes, rounds_count FROM tournaments WHERE id = ?1",
            [tournament_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    let Some((modality, daily_minutes, rounds_count)) = row else {
        return Err("Torneio não encontrado.".into());
    };

    tx.execute(
        "DELETE FROM tournament_prep_items WHERE tournament_id = ?1 AND completed = 0",
        [tournament_id],
    )
    .map_err(db_error)?;

    populate_evidence_based_prep_items(
        &tx,
        tournament_id,
        &modality,
        daily_minutes,
        rounds_count,
        ts,
    )?;
    tx.commit().map_err(db_error)?;
    get_tournament_detail(db_path, tournament_id)
}

fn populate_evidence_based_prep_items(
    tx: &rusqlite::Transaction<'_>,
    tournament_id: i64,
    modality: &str,
    daily_minutes: i64,
    rounds_count: i64,
    ts: i64,
) -> AppResult<()> {
    // Coleta sinais reais do banco local para embasar o plano pré-torneio
    let rep_count: i64 = tx
        .query_row("SELECT COUNT(*) FROM repertoires", [], |r| r.get(0))
        .unwrap_or(0);
    let due_srs: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM srs_cards WHERE due_ms <= ?1",
            [ts],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let top_patterns: Vec<(String, i64)> = {
        let mut st = tx
            .prepare(
                "SELECT t.pattern, COUNT(*) AS cnt
                 FROM move_diagnostic_tags t
                 INNER JOIN games g ON g.id = t.game_id
                 WHERE g.ownership = 'personal'
                 GROUP BY t.pattern
                 ORDER BY cnt DESC
                 LIMIT 3",
            )
            .map_err(db_error)?;
        let rows = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(db_error)?;
        rows.filter_map(Result::ok).collect()
    };

    let clock_errors: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM move_diagnostic_tags t
             INNER JOIN games g ON g.id = t.game_id
             WHERE g.ownership = 'personal' AND t.under_time_pressure = 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let calc_share = ((daily_minutes as f64) * 0.25).round().max(15.0) as i64;
    let rep_share = ((daily_minutes as f64) * 0.25).round().max(15.0) as i64;
    let err_share = ((daily_minutes as f64) * 0.20).round().max(15.0) as i64;
    let end_share = ((daily_minutes as f64) * 0.20).round().max(15.0) as i64;
    let time_share = ((daily_minutes as f64) * 0.10).round().max(10.0) as i64;

    let pattern_summary = if top_patterns.is_empty() {
        "Nenhuma partida pessoal analisada ainda — analise partidas recentes no modo Revisão para personalizar.".to_owned()
    } else {
        top_patterns
            .iter()
            .map(|(p, c)| format!("{p} ({c}x)"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let items = [
        (
            "repertoire",
            "Revisão de repertório ativo (Brancas e Pretas)",
            "Revisar linhas principais e desvios críticos nos repertórios cadastrados via treino FSRS-5 antes do início do torneio.",
            rep_share * 3,
            1i64,
            format!("{rep_count} repertório(s) cadastrado(s), {due_srs} cartão(ões) FSRS-5 vencido(s)."),
        ),
        (
            "recurrent_errors",
            "Correção dos erros mais recorrentes do Player Intelligence",
            "Revisar as posições evidenciadas nas próprias partidas analisadas e resolver exercícios derivados desses padrões.",
            err_share * 3,
            2,
            format!("Padrões predominantes observados: {pattern_summary}"),
        ),
        (
            "calculation",
            "Treinamento de cálculo sem mover peças",
            "Executar sessões no Laboratório de Cálculo da Academia visualizando variações forçadas completas até o fim da linha.",
            calc_share * 3,
            3,
            format!("Calibrado para modalidade {modality} com orçamento diário de {daily_minutes} min."),
        ),
        (
            "endgame",
            "Treinamento técnico de finais práticos",
            "Treinar finais de peões, torres e peças menores na Academia e conferir posições críticas com tablebases Syzygy locais.",
            end_share * 3,
            4,
            if modality == "Classical" {
                "Prioridade elevada em torneios Clássicos pela maior frequência de finais longos.".to_owned()
            } else {
                format!("Foco em técnica prática de conversão e defesa sob ritmo {modality}.")
            },
        ),
        (
            "time_management",
            "Protocolo de gestão de tempo e controle de relógio",
            "Definir marcos de tempo por fase (abertura, lance 20, lance 35) e revisar partidas com queda de precisão em apuro de tempo.",
            time_share * 2,
            5,
            format!("{clock_errors} erro(s) sob pressão de relógio detectado(s) nas partidas pessoais analisadas."),
        ),
        (
            "post_round_review",
            "Rotina estruturada de revisão pós-rodada",
            "Após cada rodada concluída, registrar PGN, anotar decisões de tempo e revisar os momentos críticos sem assistência durante o jogo.",
            20 * rounds_count,
            6,
            format!("{rounds_count} rodada(s) planejada(s) para acompanhamento pós-rodada."),
        ),
    ];

    for (cat, title, desc, mins, prio, ev) in items {
        tx.execute(
            "INSERT INTO tournament_prep_items
                (tournament_id, category, title, description, target_minutes, completed_minutes, completed, priority, evidence_note, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, ?6, ?7, ?8)",
            params![tournament_id, cat, title, desc, mins, prio, ev, ts],
        )
        .map_err(db_error)?;
    }
    Ok(())
}

pub fn get_tournament_detail(db_path: &Path, tournament_id: i64) -> AppResult<TournamentDetail> {
    let conn = connect(db_path)?;
    let all = list_tournaments(db_path)?;
    let tournament = all
        .into_iter()
        .find(|t| t.id == tournament_id)
        .ok_or_else(|| "Torneio não encontrado.".to_owned())?;

    let prep_items: Vec<TournamentPrepItem> = {
        let mut st = conn
            .prepare(
                "SELECT id, tournament_id, category, title, description, target_minutes,
                        completed_minutes, completed, priority, evidence_note, updated_at_ms
                 FROM tournament_prep_items
                 WHERE tournament_id = ?1
                 ORDER BY priority ASC, id ASC",
            )
            .map_err(db_error)?;
        let iter = st
            .query_map([tournament_id], |r| {
                Ok(TournamentPrepItem {
                    id: r.get(0)?,
                    tournament_id: r.get(1)?,
                    category: r.get(2)?,
                    title: r.get(3)?,
                    description: r.get(4)?,
                    target_minutes: r.get(5)?,
                    completed_minutes: r.get(6)?,
                    completed: r.get::<_, i64>(7)? != 0,
                    priority: r.get(8)?,
                    evidence_note: r.get(9)?,
                    updated_at_ms: r.get(10)?,
                })
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let rounds: Vec<TournamentRound> = {
        let mut st = conn
            .prepare(
                "SELECT id, tournament_id, round_number, opponent_name, opponent_rating,
                        player_color, result, game_id, time_management_note, post_round_review,
                        key_takeaways, reviewed, updated_at_ms
                 FROM tournament_rounds
                 WHERE tournament_id = ?1
                 ORDER BY round_number ASC",
            )
            .map_err(db_error)?;
        let iter = st
            .query_map([tournament_id], |r| {
                Ok(TournamentRound {
                    id: r.get(0)?,
                    tournament_id: r.get(1)?,
                    round_number: r.get(2)?,
                    opponent_name: r.get(3)?,
                    opponent_rating: r.get(4)?,
                    player_color: r.get(5)?,
                    result: r.get(6)?,
                    game_id: r.get(7)?,
                    time_management_note: r.get(8)?,
                    post_round_review: r.get(9)?,
                    key_takeaways: r.get(10)?,
                    reviewed: r.get::<_, i64>(11)? != 0,
                    updated_at_ms: r.get(12)?,
                })
            })
            .map_err(db_error)?;
        iter.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    let target_minutes_total = prep_items.iter().map(|i| i.target_minutes).sum();
    let completed_minutes_total = prep_items.iter().map(|i| i.completed_minutes).sum();

    Ok(TournamentDetail {
        tournament,
        prep_items,
        rounds,
        target_minutes_total,
        completed_minutes_total,
        study_only_disclaimer:
            "Ferramenta destinada exclusivamente ao estudo prévio e revisão pós-rodada. Nunca utilize engines ou recomendações durante partidas competitivas em andamento."
                .into(),
    })
}

pub fn update_tournament_prep_item(
    db_path: &Path,
    req: UpdatePrepItemRequest,
) -> AppResult<TournamentDetail> {
    let conn = connect(db_path)?;
    let row: Option<(i64, i64)> = conn
        .query_row(
            "SELECT tournament_id, target_minutes FROM tournament_prep_items WHERE id = ?1",
            [req.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_error)?;
    let Some((tournament_id, target_minutes)) = row else {
        return Err("Item de preparação não encontrado.".into());
    };
    let minutes = req
        .completed_minutes
        .unwrap_or(if req.completed { target_minutes } else { 0 })
        .max(0);
    conn.execute(
        "UPDATE tournament_prep_items
         SET completed = ?1, completed_minutes = ?2, updated_at_ms = ?3
         WHERE id = ?4",
        params![i64::from(req.completed), minutes, now_ms(), req.id],
    )
    .map_err(db_error)?;
    get_tournament_detail(db_path, tournament_id)
}

pub fn save_tournament_round(
    db_path: &Path,
    input: TournamentRoundInput,
) -> AppResult<TournamentDetail> {
    let color = if input.player_color.eq_ignore_ascii_case("black") {
        "black"
    } else {
        "white"
    };
    let result = match input.result.trim() {
        "1-0" | "0-1" | "1/2-1/2" | "*" => input.result.trim(),
        _ => "*",
    };
    let conn = connect(db_path)?;
    conn.execute(
        "INSERT INTO tournament_rounds
            (tournament_id, round_number, opponent_name, opponent_rating, player_color, result,
             game_id, time_management_note, post_round_review, key_takeaways, reviewed, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT(tournament_id, round_number) DO UPDATE SET
            opponent_name = excluded.opponent_name,
            opponent_rating = excluded.opponent_rating,
            player_color = excluded.player_color,
            result = excluded.result,
            game_id = excluded.game_id,
            time_management_note = excluded.time_management_note,
            post_round_review = excluded.post_round_review,
            key_takeaways = excluded.key_takeaways,
            reviewed = excluded.reviewed,
            updated_at_ms = excluded.updated_at_ms",
        params![
            input.tournament_id,
            input.round_number.max(1),
            input.opponent_name.trim(),
            input.opponent_rating,
            color,
            result,
            input.game_id,
            input.time_management_note.trim(),
            input.post_round_review.trim(),
            input.key_takeaways.trim(),
            i64::from(input.reviewed),
            now_ms(),
        ],
    )
    .map_err(db_error)?;
    get_tournament_detail(db_path, input.tournament_id)
}

pub fn delete_tournament(db_path: &Path, id: i64) -> AppResult<()> {
    let conn = connect(db_path)?;
    conn.execute("DELETE FROM tournaments WHERE id = ?1", [id])
        .map_err(db_error)?;
    Ok(())
}
