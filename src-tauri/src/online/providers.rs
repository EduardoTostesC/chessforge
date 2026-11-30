use reqwest::{
    header::{ACCEPT, ETAG, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED},
    StatusCode, Url,
};
use serde::Deserialize;
use time::OffsetDateTime;

use crate::{
    catalog::SourceGame,
    persistence::{pgn_tag_value, sanitize_eco},
    AppResult,
};

use super::{
    http::{self, Transport},
    storage::{self, Validators},
    Batch, Job, Record,
};

const CHESSCOM: &str = "https://api.chess.com/pub/player";
const LICHESS: &str = "https://lichess.org/api/games/user";
const LICHESS_FIRST: i64 = 1_356_998_400_070;
const OVERLAP_MS: i64 = 7 * 24 * 60 * 60 * 1_000;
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

pub(super) async fn chesscom(
    job: &mut Job,
    http: &Transport,
    name: &str,
    full: bool,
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

    for (month, index) in months {
        job.check_cancel()?;
        let user = name.to_string();
        let cache_month = month.clone();
        let validators = if full {
            None
        } else {
            job.local(move |path| storage::archive(&path, &user, &cache_month))
                .await?
        };
        if validators.is_some() && index < prior_month {
            job.counts.cached_archives += 1;
            continue;
        }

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
            job.progress()?;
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
        let archive: ChessMonth = http::json(job, response, 64 * 1024 * 1024).await?;
        let mut batch = Batch::default();
        for game in archive.games {
            job.check_cancel()?;
            if game.rules != "chess" || game.end_time.is_none_or(|end| end <= 0) {
                job.counts.skipped += 1;
                continue;
            }
            let (Some(external_id), Some(pgn)) = (chess_id(&game.url), game.pgn) else {
                job.counts.rejected += 1;
                continue;
            };
            let source = SourceGame {
                external_id,
                played_at_ms: game
                    .start_time
                    .filter(|start| *start > 0)
                    .or(game.end_time)
                    .and_then(|time| time.checked_mul(1000)),
                white_rating: game.white.and_then(|player| player.rating),
                black_rating: game.black.and_then(|player| player.rating),
                modality: game.time_class,
                time_control: game.time_control,
                rated: game.rated,
                eco: pgn_eco(&pgn),
            };
            batch.push(job, Record { pgn, source }).await?;
        }
        batch.flush(job).await?;
        job.check_cancel()?;
        let user = name.to_string();
        job.local(move |path| storage::finish_archive(&path, &user, &month, fresh))
            .await?;
    }
    job.progress()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LichessGame {
    id: String,
    variant: String,
    status: String,
    pgn: Option<String>,
    created_at: i64,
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
}

enum LichessRow {
    Game(Record),
    Skipped,
    Rejected,
}

fn lichess_row(line: &[u8]) -> AppResult<LichessRow> {
    let game: LichessGame = serde_json::from_slice(line)
        .map_err(|_| "O Lichess retornou um registro NDJSON inválido.")?;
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
        return Ok(LichessRow::Skipped);
    }
    let Some(pgn) = game.pgn else {
        return Ok(LichessRow::Rejected);
    };
    if game.id.len() != 8
        || !game.id.bytes().all(|byte| byte.is_ascii_alphanumeric())
        || game.created_at <= 0
    {
        return Ok(LichessRow::Rejected);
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
    let source = SourceGame {
        external_id: game.id,
        played_at_ms: Some(game.created_at),
        white_rating: players.white.and_then(|player| player.rating),
        black_rating: players.black.and_then(|player| player.rating),
        modality: game.speed,
        time_control,
        rated: game.rated,
        eco: game.opening.and_then(|opening| opening.eco),
    };
    Ok(LichessRow::Game(Record { pgn, source }))
}

async fn save_line(job: &mut Job, batch: &mut Batch, line: &[u8]) -> AppResult<()> {
    if line.iter().all(u8::is_ascii_whitespace) {
        return Ok(());
    }
    match lichess_row(line)? {
        LichessRow::Game(record) => batch.push(job, record).await?,
        LichessRow::Skipped => job.counts.skipped += 1,
        LichessRow::Rejected => job.counts.rejected += 1,
    }
    Ok(())
}

fn lichess_since(checkpoint: Option<i64>, until: i64) -> Option<i64> {
    checkpoint.map(|date| (date.min(until) - OVERLAP_MS).max(LICHESS_FIRST))
}

pub(super) async fn lichess(
    job: &mut Job,
    http: &Transport,
    name: &str,
    full: bool,
) -> AppResult<()> {
    let until = http::now_ms().max(LICHESS_FIRST);
    let user = name.to_string();
    let checkpoint = if full {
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
    if let Some(since) = lichess_since(checkpoint, until) {
        request = request.query(&[("since", since)]);
    }
    job.status(
        if checkpoint.is_some() {
            "Consultando partidas recentes do Lichess…"
        } else {
            "Baixando o histórico público do Lichess…"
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
                return Err("O fluxo do Lichess contém um registro acima de 1 MiB.".into());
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
                save_line(job, &mut batch, &line).await?;
                line.clear();
            }
        }
    }
    if !line.is_empty() {
        save_line(job, &mut batch, &line).await?;
    }
    batch.flush(job).await?;
    job.check_cancel()?;
    let user = name.to_owned();
    job.local(move |path| storage::finish_lichess(&path, &user, until))
        .await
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
            chess_id("https://www.chess.com/live/game/42").as_deref(),
            Some("live/42")
        );
        assert_eq!(
            chess_id("https://www.chess.com/game/daily/42").as_deref(),
            Some("daily/42")
        );
        assert!(chess_id("https://example.com/game/live/42").is_none());
    }

    #[test]
    fn lichess_filters_ongoing_and_variants_and_normalizes_metadata() {
        let row = |status, variant| {
            format!(
                r#"{{"id":"Ab0123cd","variant":"{variant}","status":"{status}","pgn":"1. e4 1-0","createdAt":1700000000000,"clock":{{"initial":300,"increment":2}},"players":{{"white":{{"rating":1510}}}}}}"#
            )
        };
        let LichessRow::Game(record) = lichess_row(row("mate", "standard").as_bytes()).unwrap()
        else {
            panic!("expected game");
        };
        assert_eq!(record.source.white_rating, Some(1510));
        assert_eq!(record.source.time_control.as_deref(), Some("300+2"));
        assert!(matches!(
            lichess_row(row("started", "standard").as_bytes()).unwrap(),
            LichessRow::Skipped
        ));
        assert!(matches!(
            lichess_row(row("mate", "chess960").as_bytes()).unwrap(),
            LichessRow::Skipped
        ));
        assert!(lichess_row(b"bad json").is_err());
    }

    #[test]
    fn incremental_window_overlaps_for_late_results() {
        assert_eq!(lichess_since(None, LICHESS_FIRST), None);
        assert_eq!(
            lichess_since(Some(LICHESS_FIRST + 10), LICHESS_FIRST + 100),
            Some(LICHESS_FIRST)
        );
        assert_eq!(
            lichess_since(
                Some(LICHESS_FIRST + 2 * OVERLAP_MS),
                LICHESS_FIRST + 3 * OVERLAP_MS
            ),
            Some(LICHESS_FIRST + OVERLAP_MS)
        );
    }
}
