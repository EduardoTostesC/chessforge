use serde::{Deserialize, Serialize};
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};

use crate::persistence::{pgn_tag_value, sanitize_time_control};

const MAX_CLOCK_ENTRIES: usize = 2048;
const MAX_CLOCKS_JSON_BYTES: usize = 32 * 1024;
const MAX_TEXT_FIELD: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum NormalizedModality {
    Classical,
    Rapid,
    Blitz,
    Bullet,
    UltraBullet,
    Correspondence,
    #[default]
    Unknown,
}

impl NormalizedModality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classical => "Classical",
            Self::Rapid => "Rapid",
            Self::Blitz => "Blitz",
            Self::Bullet => "Bullet",
            Self::UltraBullet => "UltraBullet",
            Self::Correspondence => "Correspondence",
            Self::Unknown => "Unknown",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "Classical" => Self::Classical,
            "Rapid" => Self::Rapid,
            "Blitz" => Self::Blitz,
            "Bullet" => Self::Bullet,
            "UltraBullet" => Self::UltraBullet,
            "Correspondence" => Self::Correspondence,
            _ => Self::Unknown,
        }
    }

    /// Prioridade de processamento: Clássicas, Rápidas e Blitz primeiro, mantendo todos os ritmos.
    pub fn sync_priority(self) -> u8 {
        match self {
            Self::Classical => 0,
            Self::Rapid => 1,
            Self::Blitz => 2,
            Self::Correspondence => 3,
            Self::Bullet => 4,
            Self::UltraBullet => 5,
            Self::Unknown => 6,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeControlInfo {
    pub raw: String,
    pub normalized: String,
    pub initial_sec: Option<u32>,
    pub increment_sec: Option<u32>,
    pub origin: String,
    pub is_correspondence: bool,
    pub is_composite: bool,
    /// Estimativa de duração total por jogador (segundos) segundo critério explícito FIDE/OTB (base + 60 * inc ou soma de períodos).
    pub estimated_otb_sec: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModalityClassification {
    pub raw_modality: String,
    pub normalized_modality: NormalizedModality,
    pub method: String,
    pub time_control: TimeControlInfo,
}

/// Faz o parsing de controles de tempo simples (`600`, `180+2`), correspondência (`1/259200`, `3 dias/lance`)
/// e compostos presenciais (`40/5400+30:1800+30`, `40/7200:3600:1800+30`), preservando valores desconhecidos sem inventar dados.
pub fn parse_time_control(raw_input: &str, origin: &str) -> TimeControlInfo {
    let raw = sanitize_time_control(raw_input);
    if raw.is_empty() {
        return TimeControlInfo {
            raw: String::new(),
            normalized: String::new(),
            initial_sec: None,
            increment_sec: None,
            origin: origin.to_owned(),
            is_correspondence: false,
            is_composite: false,
            estimated_otb_sec: None,
        };
    }

    // Formato de correspondência em dias/lance (ex.: "3 dias/lance" ou "1 dia/lance").
    if let Some(days_part) = raw
        .strip_suffix(" dias/lance")
        .or_else(|| raw.strip_suffix(" dia/lance"))
    {
        if let Ok(days) = days_part.trim().parse::<u32>() {
            if (1..=365).contains(&days) {
                let seconds = days.saturating_mul(86_400);
                return TimeControlInfo {
                    raw,
                    normalized: format!("1/{seconds}"),
                    initial_sec: Some(seconds),
                    increment_sec: Some(0),
                    origin: origin.to_owned(),
                    is_correspondence: true,
                    is_composite: false,
                    estimated_otb_sec: None,
                };
            }
        }
    }

    // Controle de tempo composto separado por ':' (padrão PGN OTB, ex.: 40/5400+30:1800+30).
    if raw.contains(':') {
        let segments: Vec<&str> = raw.split(':').map(str::trim).collect();
        let mut parsed_segments = Vec::new();
        let mut first_initial: Option<u32> = None;
        let mut first_inc: Option<u32> = None;
        let mut total_estimated: u64 = 0;
        let mut valid = !segments.is_empty();

        for (idx, segment) in segments.iter().enumerate() {
            if let Some((moves_opt, base, inc)) = parse_single_period(segment) {
                if idx == 0 {
                    first_initial = Some(base);
                    first_inc = Some(inc);
                }
                let formatted = match moves_opt {
                    Some(moves) if inc > 0 => format!("{moves}/{base}+{inc}"),
                    Some(moves) => format!("{moves}/{base}"),
                    None if inc > 0 => format!("{base}+{inc}"),
                    None => format!("{base}"),
                };
                parsed_segments.push(formatted);
                let move_weight = u64::from(moves_opt.unwrap_or(20));
                total_estimated = total_estimated
                    .saturating_add(u64::from(base))
                    .saturating_add(move_weight.saturating_mul(u64::from(inc)));
            } else {
                valid = false;
                break;
            }
        }

        if valid && !parsed_segments.is_empty() {
            return TimeControlInfo {
                raw,
                normalized: parsed_segments.join(":"),
                initial_sec: first_initial,
                increment_sec: first_inc,
                origin: origin.to_owned(),
                is_correspondence: false,
                is_composite: true,
                estimated_otb_sec: Some(total_estimated),
            };
        }
        // Formato composto desconhecido: preserva o bruto sem inventar dados.
        return TimeControlInfo {
            raw,
            normalized: String::new(),
            initial_sec: None,
            increment_sec: None,
            origin: origin.to_owned(),
            is_correspondence: false,
            is_composite: true,
            estimated_otb_sec: None,
        };
    }

    // Período único: `1/259200`, `40/5400+30`, `600+0`, `600`.
    if let Some((moves_opt, base, inc)) = parse_single_period(&raw) {
        if moves_opt == Some(1) && base >= 3_600 {
            return TimeControlInfo {
                raw,
                normalized: format!("1/{base}"),
                initial_sec: Some(base),
                increment_sec: Some(inc),
                origin: origin.to_owned(),
                is_correspondence: true,
                is_composite: false,
                estimated_otb_sec: None,
            };
        }
        let normalized = match moves_opt {
            Some(moves) if inc > 0 => format!("{moves}/{base}+{inc}"),
            Some(moves) => format!("{moves}/{base}"),
            None => format!("{base}+{inc}"),
        };
        let estimated = u64::from(base).saturating_add(60u64.saturating_mul(u64::from(inc)));
        return TimeControlInfo {
            raw,
            normalized,
            initial_sec: Some(base),
            increment_sec: Some(inc),
            origin: origin.to_owned(),
            is_correspondence: false,
            is_composite: moves_opt.is_some(),
            estimated_otb_sec: Some(estimated),
        };
    }

    // Valor bruto desconhecido (ex.: "G/90", "Clássico", "*60"): preserva bruto sem inventar números.
    TimeControlInfo {
        raw,
        normalized: String::new(),
        initial_sec: None,
        increment_sec: None,
        origin: origin.to_owned(),
        is_correspondence: false,
        is_composite: false,
        estimated_otb_sec: None,
    }
}

fn parse_single_period(segment: &str) -> Option<(Option<u32>, u32, u32)> {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (moves_opt, rest) = if let Some((moves_str, after)) = trimmed.split_once('/') {
        let moves = moves_str.trim().parse::<u32>().ok()?;
        if moves == 0 || moves > 500 {
            return None;
        }
        (Some(moves), after.trim())
    } else {
        (None, trimmed)
    };
    let (base_str, inc) = if let Some((b, i)) = rest.split_once('+') {
        let inc_val = i.trim().parse::<u32>().ok()?;
        if inc_val > 86_400 {
            return None;
        }
        (b.trim(), inc_val)
    } else {
        (rest, 0)
    };
    let base = base_str.parse::<u32>().ok()?;
    if base > 31_536_000 {
        return None;
    }
    Some((moves_opt, base, inc))
}

/// Classifica a modalidade preservando o valor bruto da plataforma e documentando explicitamente
/// a metodologia de classificação (sem presumir que Chess.com, Lichess e FIDE usam critérios idênticos).
pub fn classify_modality(
    platform: Option<&str>,
    raw_modality_opt: Option<&str>,
    raw_time_control: &str,
) -> ModalityClassification {
    let raw_modality = sanitize_short_text(raw_modality_opt.unwrap_or(""));
    let origin = match platform {
        Some("chesscom") => "chesscom_api",
        Some("lichess") => "lichess_api",
        _ => "pgn_header",
    };
    let tc = parse_time_control(raw_time_control, origin);

    match platform {
        Some("lichess") => {
            let (norm, method) = match raw_modality.as_str() {
                "ultraBullet" => (NormalizedModality::UltraBullet, "platform:lichess"),
                "bullet" => (NormalizedModality::Bullet, "platform:lichess"),
                "blitz" => (NormalizedModality::Blitz, "platform:lichess"),
                "rapid" => (NormalizedModality::Rapid, "platform:lichess"),
                "classical" => (NormalizedModality::Classical, "platform:lichess"),
                "correspondence" => (NormalizedModality::Correspondence, "platform:lichess"),
                _ => classify_from_time_control(&tc, "lichess:fallback_tc"),
            };
            ModalityClassification {
                raw_modality,
                normalized_modality: norm,
                method: method.to_owned(),
                time_control: tc,
            }
        }
        Some("chesscom") => {
            // Chess.com não possui time_class "classical" na API: partidas longas (ex.: 60+0, 45+30)
            // vêm marcadas como "rapid". Preservamos raw_modality="rapid" e aplicamos limiar FIDE explícito (>= 60 min)
            // para diferenciar Clássicas genuínas de Rápidas sem mascarar a origem.
            let (norm, method) = match raw_modality.as_str() {
                "daily" => (NormalizedModality::Correspondence, "platform:chesscom"),
                "bullet" => (NormalizedModality::Bullet, "platform:chesscom"),
                "blitz" => (NormalizedModality::Blitz, "platform:chesscom"),
                "rapid" => {
                    if tc.estimated_otb_sec.is_some_and(|est| est >= 3_600) {
                        (
                            NormalizedModality::Classical,
                            "platform:chesscom+fide_60m_threshold",
                        )
                    } else {
                        (NormalizedModality::Rapid, "platform:chesscom")
                    }
                }
                _ => classify_from_time_control(&tc, "chesscom:fallback_tc"),
            };
            ModalityClassification {
                raw_modality,
                normalized_modality: norm,
                method: method.to_owned(),
                time_control: tc,
            }
        }
        _ => {
            let (norm, method) = classify_from_time_control(
                &tc,
                if tc.is_composite {
                    "pgn:composite_otb_fide_v1"
                } else {
                    "pgn:simple_otb_fide_v1"
                },
            );
            ModalityClassification {
                raw_modality,
                normalized_modality: norm,
                method: method.to_owned(),
                time_control: tc,
            }
        }
    }
}

fn classify_from_time_control(
    tc: &TimeControlInfo,
    method_label: &'static str,
) -> (NormalizedModality, &'static str) {
    if tc.is_correspondence {
        return (
            NormalizedModality::Correspondence,
            "pgn:correspondence_ratio",
        );
    }
    let Some(est) = tc.estimated_otb_sec else {
        return (
            NormalizedModality::Unknown,
            if tc.raw.is_empty() {
                "unclassified:missing_time_control"
            } else {
                "unclassified:unsupported_format"
            },
        );
    };
    if est == 0 {
        return (NormalizedModality::Unknown, "unclassified:zero_time");
    }
    let modality = if est >= 3_600 {
        NormalizedModality::Classical
    } else if est >= 600 {
        NormalizedModality::Rapid
    } else if est >= 180 {
        NormalizedModality::Blitz
    } else if est >= 30 {
        NormalizedModality::Bullet
    } else {
        NormalizedModality::UltraBullet
    };
    (modality, method_label)
}

pub fn sanitize_short_text(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed == "?"
        || trimmed == "-"
        || trimmed.chars().any(char::is_control)
    {
        return String::new();
    }
    trimmed.chars().take(MAX_TEXT_FIELD).collect()
}

pub fn sanitize_url(input: &str) -> String {
    let trimmed = input.trim();
    if (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        && trimmed.len() <= 512
        && !trimmed.chars().any(char::is_control)
    {
        trimmed.to_owned()
    } else {
        String::new()
    }
}

/// Extrai timestamps UTC em milissegundos a partir de cabeçalhos PGN (`UTCDate`/`Date` + `UTCTime`/`StartTime`/`EndTime`).
pub fn parse_pgn_timestamps_ms(pgn: &str) -> (Option<i64>, Option<i64>) {
    let date_str = pgn_tag_value(pgn, "UTCDate").or_else(|| pgn_tag_value(pgn, "Date"));
    let start_time = pgn_tag_value(pgn, "UTCTime").or_else(|| pgn_tag_value(pgn, "StartTime"));
    let end_date = pgn_tag_value(pgn, "EndDate").or_else(|| date_str.clone());
    let end_time = pgn_tag_value(pgn, "EndTime");

    let started = date_str
        .as_deref()
        .and_then(|d| parse_date_time_ms(d, start_time.as_deref()));
    let ended = end_time.as_deref().and_then(|t| {
        end_date
            .as_deref()
            .and_then(|d| parse_date_time_ms(d, Some(t)))
    });
    (started, ended)
}

pub fn parse_date_filter_ms(input: &str, end_of_day: bool) -> Option<i64> {
    let normalized = input.trim().replace('-', ".");
    parse_date_time_ms(
        &normalized,
        Some(if end_of_day { "23:59:59" } else { "00:00:00" }),
    )
}

pub fn parse_date_time_ms(date_str: &str, time_str: Option<&str>) -> Option<i64> {
    let clean = date_str.trim();
    let mut parts = clean.split(['.', '-']);
    let year: i32 = parts.next()?.parse().ok()?;
    let month_num: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1900..=2100).contains(&year) {
        return None;
    }
    let month = Month::try_from(month_num).ok()?;
    let date = Date::from_calendar_date(year, month, day).ok()?;
    let (h, m, s) = match time_str.map(str::trim) {
        Some(t) if !t.is_empty() && t != "?" => {
            let mut tp = t.split(':');
            let h: u8 = tp.next()?.parse().ok()?;
            let m: u8 = tp.next()?.parse().ok()?;
            let s: u8 = tp
                .next()
                .and_then(|sec| sec.split('.').next())
                .and_then(|sec| sec.parse().ok())
                .unwrap_or(0);
            (h, m, s)
        }
        _ => (0, 0, 0),
    };
    let time = Time::from_hms(h, m, s).ok()?;
    let dt = PrimitiveDateTime::new(date, time).assume_utc();
    Some(dt.unix_timestamp().saturating_mul(1_000))
}

/// Extrai anotações `[%clk ...]` do PGN em ordem de lances, serializando em JSON compacto limitado.
pub fn extract_pgn_clocks(pgn: &str) -> (bool, String) {
    let mut clocks = Vec::new();
    let mut rest = pgn;
    while let Some(pos) = rest.find("[%clk ") {
        let after = &rest[pos + 6..];
        let Some(end) = after.find(']') else {
            break;
        };
        let value = after[..end].trim();
        if !value.is_empty()
            && value.len() <= 16
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b':' | b'.'))
        {
            clocks.push(value.to_owned());
            if clocks.len() >= MAX_CLOCK_ENTRIES {
                break;
            }
        }
        rest = &after[end + 1..];
    }
    if clocks.is_empty() {
        return (false, String::new());
    }
    let json = serde_json::to_string(&clocks).unwrap_or_default();
    if json.len() > MAX_CLOCKS_JSON_BYTES {
        return (true, String::new());
    }
    (true, json)
}

/// Extrai nome da abertura a partir de `[Opening "..."]` ou slug de `[ECOUrl "..."]` (Chess.com).
pub fn extract_pgn_opening_name(pgn: &str) -> String {
    if let Some(opening) = pgn_tag_value(pgn, "Opening") {
        let clean = sanitize_short_text(&opening);
        if !clean.is_empty() {
            return clean;
        }
    }
    if let Some(eco_url) = pgn_tag_value(pgn, "ECOUrl") {
        if let Some(slug) = eco_url.trim().trim_end_matches('/').rsplit('/').next() {
            let readable = slug.replace('-', " ");
            let clean = sanitize_short_text(&readable);
            if !clean.is_empty() && !clean.starts_with("http") {
                return clean;
            }
        }
    }
    String::new()
}

pub fn extract_pgn_termination(pgn: &str) -> String {
    pgn_tag_value(pgn, "Termination")
        .map(|value| sanitize_short_text(&value))
        .unwrap_or_default()
}

pub fn extract_pgn_source_url(pgn: &str) -> String {
    pgn_tag_value(pgn, "Link")
        .or_else(|| pgn_tag_value(pgn, "Site"))
        .map(|value| sanitize_url(&value))
        .unwrap_or_default()
}

pub fn now_utc_ms() -> i64 {
    OffsetDateTime::now_utc()
        .unix_timestamp()
        .saturating_mul(1_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_chesscom_lichess_and_otb_time_controls_explicitly() {
        // Lichess preserva critérios próprios da plataforma.
        let lichess_classical = classify_modality(Some("lichess"), Some("classical"), "1800+0");
        assert_eq!(
            lichess_classical.normalized_modality,
            NormalizedModality::Classical
        );
        assert_eq!(lichess_classical.raw_modality, "classical");
        assert_eq!(lichess_classical.method, "platform:lichess");
        assert_eq!(lichess_classical.time_control.initial_sec, Some(1800));

        // Chess.com 15+10 permanece Rapid pela metodologia Chess.com; 60+0 reclassifica com metodologia explícita.
        let cc_rapid = classify_modality(Some("chesscom"), Some("rapid"), "900+10");
        assert_eq!(cc_rapid.normalized_modality, NormalizedModality::Rapid);
        assert_eq!(cc_rapid.method, "platform:chesscom");

        let cc_classical = classify_modality(Some("chesscom"), Some("rapid"), "3600+0");
        assert_eq!(
            cc_classical.normalized_modality,
            NormalizedModality::Classical
        );
        assert_eq!(cc_classical.raw_modality, "rapid");
        assert_eq!(cc_classical.method, "platform:chesscom+fide_60m_threshold");

        let cc_daily = classify_modality(Some("chesscom"), Some("daily"), "1/259200");
        assert_eq!(
            cc_daily.normalized_modality,
            NormalizedModality::Correspondence
        );
        assert_eq!(cc_daily.time_control.normalized, "1/259200");

        // PGN presencial composto (40 lances em 90 min + 30s + 30 min + 30s).
        let otb_comp = classify_modality(None, None, "40/5400+30:1800+30");
        assert_eq!(otb_comp.normalized_modality, NormalizedModality::Classical);
        assert_eq!(otb_comp.method, "pgn:composite_otb_fide_v1");
        assert_eq!(otb_comp.time_control.normalized, "40/5400+30:1800+30");
        assert_eq!(otb_comp.time_control.initial_sec, Some(5400));
        assert_eq!(otb_comp.time_control.increment_sec, Some(30));

        // Controle desconhecido preserva valor bruto sem inventar números.
        let unknown = classify_modality(None, None, "Ritmo torneio local");
        assert_eq!(unknown.normalized_modality, NormalizedModality::Unknown);
        assert_eq!(unknown.time_control.raw, "Ritmo torneio local");
        assert_eq!(unknown.time_control.initial_sec, None);
        assert_eq!(unknown.method, "unclassified:unsupported_format");
    }

    #[test]
    fn extracts_clocks_timestamps_and_opening_from_pgn() {
        let pgn = "[UTCDate \"2026.10.15\"]\n[UTCTime \"19:30:00\"]\n[EndTime \"19:52:10\"]\n[ECOUrl \"https://www.chess.com/openings/Sicilian-Defense-Najdorf-Variation\"]\n[Termination \"Alice won by checkmate\"]\n\n1. e4 {[%clk 0:10:00]} c5 {[%clk 0:09:58.5]} 2. Nf3 {[%clk 0:09:55]} 1-0";
        let (has_clocks, json) = extract_pgn_clocks(pgn);
        assert!(has_clocks);
        assert_eq!(json, r#"["0:10:00","0:09:58.5","0:09:55"]"#);
        let (start, end) = parse_pgn_timestamps_ms(pgn);
        assert!(start.is_some());
        assert!(end.unwrap() > start.unwrap());
        assert_eq!(
            extract_pgn_opening_name(pgn),
            "Sicilian Defense Najdorf Variation"
        );
        assert_eq!(extract_pgn_termination(pgn), "Alice won by checkmate");
    }
}
