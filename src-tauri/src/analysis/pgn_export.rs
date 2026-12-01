use crate::{engine::Score, persistence::pgn_tag_value};

use super::{cache::GameAnalysisDetail, metrics::MoveClassification};

/// Exporta um novo PGN anotado com `[%eval ...]`, `[%clk ...]`, NAGs, motivos objetivos e
/// variantes alternativas sem jamais modificar o PGN original armazenado no SQLite.
pub fn export_annotated_pgn(detail: &GameAnalysisDetail) -> String {
    let mut out = String::with_capacity(detail.pgn.len() + detail.moves.len() * 96);

    // Preserva os cabeçalhos originais do PGN.
    for line in detail.pgn.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if !trimmed.starts_with("[Annotator ") {
                out.push_str(trimmed);
                out.push('\n');
            }
        } else if !trimmed.is_empty() {
            break;
        }
    }

    let annotator = match &detail.nnue_network {
        Some(nnue) => format!(
            "ChessForge ({} / {} / {})",
            detail.engine_name, nnue, detail.algo_version
        ),
        None => format!(
            "ChessForge ({} / {})",
            detail.engine_name, detail.algo_version
        ),
    };
    out.push_str(&format!("[Annotator \"{}\"]\n", escape_pgn_tag(&annotator)));
    if let Some(acc) = detail.summary.white_accuracy {
        out.push_str(&format!("[WhiteAccuracy \"{:.1}\"]\n", acc));
    }
    if let Some(acc) = detail.summary.black_accuracy {
        out.push_str(&format!("[BlackAccuracy \"{:.1}\"]\n", acc));
    }
    out.push('\n');

    let mut fullmove = pgn_tag_value(&detail.pgn, "FEN")
        .as_deref()
        .and_then(|fen| fen.split_whitespace().nth(5))
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1);

    for (idx, mv) in detail.moves.iter().enumerate() {
        let is_white = mv.side == "white";
        if is_white {
            out.push_str(&format!("{fullmove}. "));
        } else if idx == 0 {
            out.push_str(&format!("{fullmove}... "));
        }

        out.push_str(&mv.move_san);

        // NAG padrão PGN para imprecisões, erros e capivaradas.
        match mv.classification {
            MoveClassification::Inaccuracy => out.push_str(" $6"),
            MoveClassification::Mistake => out.push_str(" $2"),
            MoveClassification::Blunder => out.push_str(" $4"),
            _ => {}
        }

        let mut comment_parts = Vec::new();
        if let Some(eval_after) = &mv.eval_after {
            comment_parts.push(format!(
                "[%eval {}]",
                format_pgn_eval(eval_after.white_score)
            ));
        }
        if let Some(clk) = mv.clock_sec {
            comment_parts.push(format!("[%clk {}]", format_pgn_clock(clk)));
        }
        if mv.is_critical || mv.classification == MoveClassification::Incomplete {
            let safe_reason = mv.reason.replace(['{', '}'], "");
            comment_parts.push(safe_reason);
        }
        if !comment_parts.is_empty() {
            out.push_str(" { ");
            out.push_str(&comment_parts.join(" "));
            out.push_str(" }");
        }

        // Inclui a melhor variante alternativa como subvariante PGN nos momentos críticos.
        if mv.is_critical {
            if let Some(best_alt) = mv.alternatives.first().filter(|alt| {
                !alt.move_uci.eq_ignore_ascii_case(&mv.move_uci) && !alt.pv_san.is_empty()
            }) {
                out.push_str(&format!(" ( {} )", best_alt.pv_san));
            }
        }

        out.push(' ');
        if !is_white {
            fullmove += 1;
        }
    }

    let result = if detail.result.trim().is_empty() {
        "*"
    } else {
        detail.result.trim()
    };
    out.push_str(result);
    out.push('\n');
    out
}

fn format_pgn_eval(white_score: Score) -> String {
    match white_score {
        Score::Cp(cp) => format!("{:.2}", cp as f64 / 100.0),
        Score::Mate(0) => "#0".into(),
        Score::Mate(m) if m > 0 => format!("#{m}"),
        Score::Mate(m) => format!("#-{m_abs}", m_abs = m.abs()),
    }
}

fn format_pgn_clock(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h}:{m:02}:{s:02}")
}

fn escape_pgn_tag(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}
