use reqwest::{
    header::{ACCEPT, ETAG, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED},
    StatusCode, Url,
};
use serde::Deserialize;
use time::OffsetDateTime;

use crate::{
    catalog::SourceGame,
    normalization::{
        classify_modality, extract_pgn_opening_name, extract_pgn_termination, NormalizedModality,
    },
    persistence::{pgn_tag_value, sanitize_eco},
    AppResult,
};

use super::{
    http::{self, Transport},
    storage::{self, Validators},
    Batch, Job, Record, SyncMode,
};

const CHESSCOM: &str = "https://api.chess.com/pub/player";
const LICHESS: &str = "https://lichess.org/api/games/user";
const LICHESS_FIRST: i64 = 1_356_998_400_070;
const OVERLAP_MS: i64 = 7 * 24 * 60 * 60 * 1_000;
const RECONCILE_OVERLAP_MS: i64 = 90 * 24 * 60 * 60 * 1_000;
const MAX_LICHESS_STREAM_BYTES: usize = 128 * 1024 * 1024;
const MAX_LICHESS_STREAM_LINES: usize = 50_000;

#[derive(Deserialize)]
struct Archives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct ChessMonth {
    games: Vec<ChessGame>,
}

#[derive(Deserialize)]
struct ChessGame {
    url: String,
    #[serde(default)]
    pgn: Option<String>,
    rules: String,
    end_time: Option<i64>,
    start_time: Option<i64>,
    white: Option<Rating>,
    black: Option<Rating>,
    time_class: Option<String>,
    time_control: Option<String>,
    rated: Option<bool>,
}

#[derive(Deserialize)]
struct Rating {
    rating: Option<u32>,
}

fn archive_month(input: &str, user: &str) -> AppResult<(String, i32)> {
    let failure = "O Chess.com retornou um endereço mensal inesperado.";
    let url = Url::parse(input).map_err(|_| failure)?;
    if url.scheme() != "https"
        || url.host_str() != Some("api.chess.com")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(failure.into());
    }
    let parts: Vec<_> = url.path_segments().ok_or(failure)?.collect();
    let ["pub", "player", account, "games", year, month] = parts.as_slice() else {
        return Err(failure.into());
    };
    let digits =
        |value: &str, size| value.len() == size && value.bytes().all(|byte| byte.is_ascii_digit());
    if !account.eq_ignore_ascii_case(user) || !digits(year, 4) || !digits(month, 2) {
        return Err(failure.into());
    }
    let y: i32 = year.parse().map_err(|_| failure)?;
    let m: i32 = month.parse().map_err(|_| failure)?;
    if !(1..=12).contains(&m) {
        return Err(failure.into());
    }
    Ok((format!("{year}/{month}"), y * 12 + m))
}

fn chess_id(input: &str) -> Option<String> {
    let url = Url::parse(input).ok()?;
    if !matches!(url.host_str(), Some("www.chess.com" | "chess.com"))
        || !matches!(url.scheme(), "https" | "http")
    {
        return None;
    }
    let parts: Vec<_> = url
        .path_segments()?
        .filter(|segment| !segment.is_empty())
        .collect();
    let (kind, id) = match parts.as_slice() {
        ["game", kind @ ("live" | "daily"), id] => (*kind, *id),
        ["live", "game", id] => ("live", *id),
        ["echess", "game", id] => ("daily", *id),
        _ => return None,
    };
    (!id.is_empty() && id.len() <= 24 && id.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| format!("{kind}/{id}"))
}

fn pgn_eco(pgn: &str) -> Option<String> {
    let raw = pgn_tag_value(pgn, "ECO")?;
    let eco = sanitize_eco(&raw);
    (!eco.is_empty()).then_some(eco)
}

fn parse_month_index(month: &str) -> Option<i32> {
    let (y_str, m_str) = month.split_once('/')?;
    let y: i32 = y_str.parse().ok()?;
    let m: i32 = m_str.parse().ok()?;
    (1..=12).contains(&m).then_some(y * 12 + m)
}

fn modality_allowed(filter: Option<&[NormalizedModality]>, modality: NormalizedModality) -> bool {
    filter.is_none_or(|allowed| allowed.is_empty() || allowed.contains(&modality))
}

pub(super) async fn chesscom(
    job: &mut Job,
    http: &Transport,
    name: &str,
    mode: SyncMode,
    resume_cursor: Option<&str>,
) -> AppResult<()> {
    job.status("Consultando os arquivos mensais do Chess.com…".into())?;
    let response = http
        .get(
            job,
            http.client
                .get(format!("{CHESSCOM}/{name}/games/archives"))
                .header(ACCEPT, "application/json"),
        )
        .await?;
    let archives: Archives = http::json(job, response, 1024 * 1024).await?;
    let mut months = archives
        .archives
        .iter()
        .map(|entry| archive_month(entry, name))
        .collect::<AppResult<Vec<_>>>()?;
    months.sort_unstable_by_key(|entry| entry.1);
    months.dedup_by_key(|entry| entry.1);
    let now = OffsetDateTime::now_utc();
    let prior_month = now.year() * 12 + i32::from(u8::from(now.month())) - 1;
    let resume_min_index = resume_cursor
        .and_then(|cursor| cursor.strip_prefix("month:"))
        .and_then(parse_month_index);

    for (month, index) in months {
        job.check_cancel()?;
        if let Some(min_index) = resume_min_index {
            if index < min_index {
                job.counts.cached_archives += 1;
                continue;
            }
        }
        let user = name.to_string();
        let cache_month = month.clone();
        let validators = if mode == SyncMode::Full {
            None
        } else {
            job.local(move |path| storage::archive(&path, &user, &cache_month))
                .await?
        };
        if matches!(mode, SyncMode::Incremental | SyncMode::Startup)
            && validators.is_some()
            && index < prior_month
        {
            job.counts.cached_archives += 1;
            continue;
        }

        let month_cursor = format!("month:{month}");
        job.set_resume_cursor(month_cursor);
        job.status(format!("Chess.com · arquivo de {month}"))?;
        let mut request = http
            .client
            .get(format!("{CHESSCOM}/{name}/games/{month}"))
            .header(ACCEPT, "application/json");
        if let Some(cache) = validators.as_ref() {
            if let Some(etag) = cache.etag.as_ref() {
                request = request.header(IF_NONE_MATCH, etag);
            }
            if let Some(last_modified) = cache.last_modified.as_ref() {
                request = request.header(IF_MODIFIED_SINCE, last_modified);
            }
        }
        let response = http.get(job, request).await?;
        if response.status() == StatusCode::NOT_MODIFIED && validators.is_some() {
            job.counts.cached_archives += 1;
            job.progress().await?;
            continue;
        }
        let header = |key| {
            response
                .headers()
                .get(key)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let fresh = Validators {
            etag: header(ETAG),
            last_modified: header(LAST_MODIFIED),
        };
        let mut archive: ChessMonth = http::json(job, response, 64 * 1024 * 1024).await?;
        // Prioriza Clássicas, Rápidas e Blitz na ordem de importação mantendo todos os ritmos.
        archive.games.sort_by_key(|game| {
            classify_modality(
                Some("chesscom"),
                game.time_class.as_deref(),
                game.time_control.as_deref().unwrap_or(""),
            )
            .normalized_modality
            .sync_priority()
        });

        let mut batch = Batch::default();
        for (idx, game) in archive.games.into_iter().enumerate() {
            job.check_cancel()?;
            if game.rules != "chess" || game.end_time.is_none_or(|end| end <= 0) {
                job.counts.skipped += 1;
                continue;
            }
            let classification = classify_modality(
                Some("chesscom"),
                game.time_class.as_deref(),
                game.time_control.as_deref().unwrap_or(""),
            );
            if !modality_allowed(
                job.modalities.as_deref(),
                classification.normalized_modality,
            ) {
                job.counts.skipped += 1;
                continue;
            }
            let (Some(external_id), Some(pgn)) = (chess_id(&game.url), game.pgn) else {
                let fallback_id =
                    chess_id(&game.url).unwrap_or_else(|| format!("invalid/{month}/{idx}"));
                job.record_rejected(
                    fallback_id,
                    game.url,
                    String::new(),
                    "Partida do Chess.com sem PGN público ou URL válida.".into(),
                )
                .await;
                job.counts.rejected += 1;
                continue;
            };
            let started_at_ms = game
                .start_time
                .filter(|start| *start > 0)
                .or(game.end_time)
                .and_then(|time| time.checked_mul(1000));
            let ended_at_ms = game
                .end_time
                .filter(|end| *end > 0)
                .and_then(|time| time.checked_mul(1000));
            let opening_name = {
                let extracted = extract_pgn_opening_name(&pgn);
                (!extracted.is_empty()).then_some(extracted)
            };
            let termination = {
                let extracted = extract_pgn_termination(&pgn);
                (!extracted.is_empty()).then_some(extracted)
            };
            let source = SourceGame {
                external_id,
                played_at_ms: started_at_ms,
                started_at_ms,
                ended_at_ms,
                white_rating: game.white.and_then(|player| player.rating),
                black_rating: game.black.and_then(|player| player.rating),
                modality: game.time_class,
                time_control: game.time_control,
                rated: game.rated,
                eco: pgn_eco(&pgn),
                opening_name,
                termination,
                source_url: Some(game.url),
                ..Default::default()
            };
            batch.push(job, Record { pgn, source }).await?;
        }
        batch.flush(job).await?;
        job.check_cancel()?;
        // Checkpoint mensal só é gravado após a confirmação da persistência de todos os lotes.
        let user = name.to_string();
        job.local(move |path| storage::finish_archive(&path, &user, &month, fresh))
            .await?;
    }
    job.set_resume_cursor(String::new());
    job.progress().await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LichessGame {
    id: String,
    variant: String,
    status: String,
    pgn: Option<String>,
    created_at: i64,
    last_move_at: Option<i64>,
    speed: Option<String>,
    players: Option<Players>,
    clock: Option<Clock>,
    days_per_turn: Option<u32>,
    rated: Option<bool>,
    opening: Option<Opening>,
}

#[derive(Deserialize)]
struct Players {
    white: Option<Rating>,
    black: Option<Rating>,
}
#[derive(Deserialize)]
struct Clock {
    initial: u32,
    increment: u32,
}
#[derive(Deserialize)]
struct Opening {
    eco: Option<String>,
    name: Option<String>,
}

fn lichess_termination_label(status: &str) -> &str {
    match status {
        "mate" => "Xeque-mate",
        "resign" => "Abandono",
        "stalemate" => "Afogamento",
        "timeout" | "outoftime" => "Tempo esgotado",
        "draw" => "Empate",
        "cheat" => "Encerrada por fair play",
        _ => status,
    }
}

pub(crate) enum LichessRow {
    Game(Record),
    Skipped,
    Rejected {
        external_id: String,
        source_url: String,
        raw_pgn: String,
        reason: String,
    },
}

pub(crate) fn lichess_row(
    line: &[u8],
    line_index: usize,
    modality_filter: Option<&[NormalizedModality]>,
) -> LichessRow {
    let game: LichessGame = match serde_json::from_slice(line) {
        Ok(parsed) => parsed,
        Err(_) => {
            return LichessRow::Rejected {
                external_id: format!("ndjson-invalid-{line_index}"),
                source_url: String::new(),
                raw_pgn: String::new(),
                reason: "Registro NDJSON malformado retornado pelo Lichess.".into(),
            }
        }
    };
    if game.variant != "standard"
        || !matches!(
            game.status.as_str(),
            "mate"
                | "resign"
                | "stalemate"
                | "timeout"
                | "draw"
                | "outoftime"
                | "cheat"
                | "unknownFinish"
                | "variantEnd"
        )
    {
        return LichessRow::Skipped;
    }
    let Some(pgn) = game.pgn else {
        return LichessRow::Rejected {
            external_id: if game.id.is_empty() {
                format!("missing-pgn-{line_index}")
            } else {
                game.id
            },
            source_url: String::new(),
            raw_pgn: String::new(),
            reason: "Registro do Lichess sem PGN.".into(),
        };
    };
    if game.id.len() != 8
        || !game.id.bytes().all(|byte| byte.is_ascii_alphanumeric())
        || game.created_at <= 0
    {
        return LichessRow::Rejected {
            external_id: if game.id.is_empty() {
                format!("bad-id-{line_index}")
            } else {
                game.id
            },
            source_url: String::new(),
            raw_pgn: pgn,
            reason: "Identificador ou data inválidos no registro do Lichess.".into(),
        };
    }
    let players = game.players.unwrap_or(Players {
        white: None,
        black: None,
    });
    let time_control = game
        .clock
        .map(|clock| format!("{}+{}", clock.initial, clock.increment))
        .or_else(|| {
            game.days_per_turn.map(|days| {
                if days == 1 {
                    "1 dia/lance".to_owned()
                } else {
                    format!("{days} dias/lance")
                }
            })
        });
    let classification = classify_modality(
        Some("lichess"),
        game.speed.as_deref(),
        time_control.as_deref().unwrap_or(""),
    );
    if !modality_allowed(modality_filter, classification.normalized_modality) {
        return LichessRow::Skipped;
    }
    let source_url = format!("https://lichess.org/{}", game.id);
    let opening_eco = game.opening.as_ref().and_then(|o| o.eco.clone());
    let opening_name = game
        .opening
        .as_ref()
        .and_then(|o| o.name.clone())
        .filter(|name| !name.trim().is_empty());
    let source = SourceGame {
        external_id: game.id,
        played_at_ms: Some(game.created_at),
        started_at_ms: Some(game.created_at),
        ended_at_ms: game.last_move_at.filter(|ts| *ts > 0),
        white_rating: players.white.and_then(|player| player.rating),
        black_rating: players.black.and_then(|player| player.rating),
        modality: game.speed,
        time_control,
        rated: game.rated,
        eco: opening_eco,
        opening_name,
        termination: Some(lichess_termination_label(&game.status).to_owned()),
        source_url: Some(source_url),
        ..Default::default()
    };
    LichessRow::Game(Record { pgn, source })
}

async fn save_line(
    job: &mut Job,
    batch: &mut Batch,
    line: &[u8],
    line_index: usize,
) -> AppResult<()> {
    if line.iter().all(u8::is_ascii_whitespace) {
        return Ok(());
    }
    match lichess_row(line, line_index, job.modalities.as_deref()) {
        LichessRow::Game(record) => batch.push(job, record).await?,
        LichessRow::Skipped => job.counts.skipped += 1,
        LichessRow::Rejected {
            external_id,
            source_url,
            raw_pgn,
            reason,
        } => {
            job.record_rejected(external_id, source_url, raw_pgn, reason)
                .await;
            job.counts.rejected += 1;
        }
    }
    Ok(())
}

fn lichess_since(
    checkpoint: Option<i64>,
    until: i64,
    mode: SyncMode,
    resume_cursor: Option<&str>,
) -> Option<i64> {
    if let Some(resume_ms) = resume_cursor
        .and_then(|cursor| cursor.strip_prefix("since:"))
        .and_then(|val| val.parse::<i64>().ok())
    {
        return Some(resume_ms.max(LICHESS_FIRST));
    }
    match mode {
        SyncMode::Full => None,
        SyncMode::Reconcile => {
            checkpoint.map(|date| (date.min(until) - RECONCILE_OVERLAP_MS).max(LICHESS_FIRST))
        }
        SyncMode::Incremental | SyncMode::Startup => {
            checkpoint.map(|date| (date.min(until) - OVERLAP_MS).max(LICHESS_FIRST))
        }
    }
}

pub(super) async fn lichess(
    job: &mut Job,
    http: &Transport,
    name: &str,
    mode: SyncMode,
    resume_cursor: Option<&str>,
) -> AppResult<()> {
    let until = http::now_ms().max(LICHESS_FIRST);
    let user = name.to_string();
    let checkpoint = if mode == SyncMode::Full {
        None
    } else {
        job.local(move |path| storage::checkpoint(&path, &user))
            .await?
    };
    let mut request = http
        .client
        .get(format!("{LICHESS}/{name}"))
        .header(ACCEPT, "application/x-ndjson")
        .query(&[
            ("pgnInJson", "true"),
            ("opening", "true"),
            ("clocks", "true"),
            ("ongoing", "false"),
            ("finished", "true"),
            ("sort", "dateAsc"),
        ])
        .query(&[("until", until)]);
    if let Some(since) = lichess_since(checkpoint, until, mode, resume_cursor) {
        request = request.query(&[("since", since)]);
    }
    job.status(
        match mode {
            SyncMode::Full => "Baixando todo o histórico público do Lichess…",
            SyncMode::Reconcile => "Reconciliando partidas anteriores no Lichess…",
            SyncMode::Incremental | SyncMode::Startup => {
                if checkpoint.is_some() {
                    "Consultando partidas recentes do Lichess…"
                } else {
                    "Baixando o histórico público do Lichess…"
                }
            }
        }
        .into(),
    )?;
    let mut response = http.get(job, request).await?;
    if response.status() != StatusCode::OK {
        return Err("Resposta inesperada do Lichess.".into());
    }
    let mut batch = Batch::default();
    let mut line = Vec::new();
    let mut total_bytes: usize = 0;
    let mut total_lines: usize = 0;
    const MAX_LINE: usize = 1024 * 1024;
    while let Some(chunk) = job
        .interrupt(response.chunk())
        .await?
        .map_err(|_| "O fluxo de partidas do Lichess foi interrompido.")?
    {
        total_bytes = total_bytes.saturating_add(chunk.len());
        if total_bytes > MAX_LICHESS_STREAM_BYTES {
            return Err(
                "O fluxo do Lichess excedeu o limite de 128 MiB em uma única sincronização.".into(),
            );
        }
        for part in chunk.split_inclusive(|byte| *byte == b'\n') {
            job.check_cancel()?;
            if line.len() + part.len() > MAX_LINE {
                total_lines += 1;
                job.record_rejected(
                    format!("oversized-line-{total_lines}"),
                    String::new(),
                    String::new(),
                    "Registro NDJSON acima de 1 MiB ignorado no fluxo do Lichess.".into(),
                )
                .await;
                job.counts.rejected += 1;
                line.clear();
                continue;
            }
            line.extend_from_slice(part);
            if part.last() == Some(&b'\n') {
                total_lines += 1;
                if total_lines > MAX_LICHESS_STREAM_LINES {
                    return Err(
                        "O fluxo do Lichess excedeu o limite de 50.000 registros em uma única sincronização."
                            .into(),
                    );
                }
                save_line(job, &mut batch, &line, total_lines).await?;
                line.clear();
            }
        }
    }
    if !line.is_empty() {
        total_lines += 1;
        save_line(job, &mut batch, &line, total_lines).await?;
    }
    batch.flush(job).await?;
    job.check_cancel()?;
    // Checkpoint Lichess só avança após todos os lotes terem sido persistidos com sucesso.
    let user = name.to_owned();
    job.local(move |path| storage::finish_lichess(&path, &user, until))
        .await?;
    job.set_resume_cursor(String::new());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_addresses_are_restricted_and_ids_are_canonical() {
        assert_eq!(
            archive_month(
                "https://api.chess.com/pub/player/ALICE/games/2024/02",
                "alice"
            )
            .unwrap()
            .0,
            "2024/02"
        );
        for address in [
            "https://api.chess.com.example.com/pub/player/alice/games/2024/02",
            "https://api.chess.com/pub/player/alice/games/2024/13",
            "https://api.chess.com/pub/player/bob/games/2024/02",
            "http://api.chess.com/pub/player/alice/games/2024/02",
        ] {
            assert!(archive_month(address, "alice").is_err());
        }
        assert_eq!(
            chess_id("https://www.chess.com/live/game/42/").as_deref(),
            Some("live/42")
        );
        assert_eq!(
            chess_id("https://www.chess.com/game/daily/42").as_deref(),
            Some("daily/42")
        );
        assert!(chess_id("https://example.com/game/live/42").is_none());
    }

    #[test]
    fn lichess_filters_ongoing_and_variants_and_isolates_invalid_ndjson() {
        let row = |status, variant| {
            format!(
                r#"{{"id":"Ab0123cd","variant":"{variant}","status":"{status}","speed":"classical","pgn":"1. e4 1-0","createdAt":1700000000000,"lastMoveAt":1700001800000,"clock":{{"initial":1800,"increment":0}},"opening":{{"eco":"C20","name":"King's Pawn Game"}},"players":{{"white":{{"rating":1510}}}}}}"#
            )
        };
        let LichessRow::Game(record) = lichess_row(row("mate", "standard").as_bytes(), 1, None)
        else {
            panic!("expected game");
        };
        assert_eq!(record.source.white_rating, Some(1510));
        assert_eq!(record.source.time_control.as_deref(), Some("1800+0"));
        assert_eq!(
            record.source.opening_name.as_deref(),
            Some("King's Pawn Game")
        );
        assert_eq!(record.source.termination.as_deref(), Some("Xeque-mate"));
        assert_eq!(
            record.source.source_url.as_deref(),
            Some("https://lichess.org/Ab0123cd")
        );
        assert!(matches!(
            lichess_row(row("started", "standard").as_bytes(), 2, None),
            LichessRow::Skipped
        ));
        assert!(matches!(
            lichess_row(row("mate", "chess960").as_bytes(), 3, None),
            LichessRow::Skipped
        ));
        // Linha NDJSON inválida vira Rejected sem abortar o stream inteiro.
        assert!(matches!(
            lichess_row(b"bad json", 4, None),
            LichessRow::Rejected { .. }
        ));
    }

    #[test]
    fn incremental_reconcile_and_resume_windows_behave_deterministically() {
        assert_eq!(
            lichess_since(None, LICHESS_FIRST, SyncMode::Incremental, None),
            None
        );
        assert_eq!(
            lichess_since(
                Some(LICHESS_FIRST + 2 * OVERLAP_MS),
                LICHESS_FIRST + 3 * OVERLAP_MS,
                SyncMode::Incremental,
                None
            ),
            Some(LICHESS_FIRST + OVERLAP_MS)
        );
        assert_eq!(
            lichess_since(
                Some(LICHESS_FIRST + 2 * RECONCILE_OVERLAP_MS),
                LICHESS_FIRST + 3 * RECONCILE_OVERLAP_MS,
                SyncMode::Reconcile,
                None
            ),
            Some(LICHESS_FIRST + RECONCILE_OVERLAP_MS)
        );
        assert_eq!(
            lichess_since(
                Some(LICHESS_FIRST + 500_000),
                LICHESS_FIRST + 900_000,
                SyncMode::Full,
                Some("since:1700000000000")
            ),
            Some(1_700_000_000_000)
        );
    }
}
