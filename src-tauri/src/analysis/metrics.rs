use serde::{Deserialize, Serialize};

use crate::engine::{Analysis, Bound, Line, Score};

use super::pgn_parser::format_pv_san;

/// Versão explícita da metodologia matemática de avaliação e precisão do ChessForge.
/// Qualquer alteração nas fórmulas ou limiares incrementa esta versão e invalida/sinaliza reprocessamento.
pub const ANALYSIS_ALGO_VERSION: &str = "cf-eval-v1";

/// Diferença máxima tolerada entre profundidades antes/depois para considerar a comparação confiável.
pub const MAX_COMPARABLE_DEPTH_GAP: u32 = 4;

/// Profundidade mínima para não marcar um lance não terminal como baixa confiança.
pub const MIN_CONFIDENT_DEPTH: u32 = 8;

/// Limite superior de centipeões usado no cálculo de ACPL (evita distorção extrema em finais ganhos).
pub const ACPL_CAP_CP: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MoveClassification {
    Best,
    Good,
    Inaccuracy,
    Mistake,
    Blunder,
    Incomplete,
}

impl MoveClassification {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Best => "best",
            Self::Good => "good",
            Self::Inaccuracy => "inaccuracy",
            Self::Mistake => "mistake",
            Self::Blunder => "blunder",
            Self::Incomplete => "incomplete",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "best" => Self::Best,
            "good" => Self::Good,
            "inaccuracy" => Self::Inaccuracy,
            "mistake" => Self::Mistake,
            "blunder" => Self::Blunder,
            _ => Self::Incomplete,
        }
    }

    pub fn is_critical(self) -> bool {
        matches!(self, Self::Inaccuracy | Self::Mistake | Self::Blunder)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCounts {
    pub best: u32,
    pub good: u32,
    pub inaccuracy: u32,
    pub mistake: u32,
    pub blunder: u32,
    pub incomplete: u32,
}

impl CategoryCounts {
    pub fn add(&mut self, class: MoveClassification) {
        match class {
            MoveClassification::Best => self.best += 1,
            MoveClassification::Good => self.good += 1,
            MoveClassification::Inaccuracy => self.inaccuracy += 1,
            MoveClassification::Mistake => self.mistake += 1,
            MoveClassification::Blunder => self.blunder += 1,
            MoveClassification::Incomplete => self.incomplete += 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalSnapshot {
    /// Pontuação normalizada na perspectiva das BRANCAS.
    pub white_score: Score,
    pub bound: Option<Bound>,
    pub depth: u32,
    pub nodes: Option<u64>,
    pub wdl_white: Option<[u16; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveAlternative {
    pub rank: u8,
    pub move_uci: String,
    pub move_san: String,
    pub pv_uci: Vec<String>,
    pub pv_san: String,
    pub white_score: Score,
    pub depth: u32,
    pub bound: Option<Bound>,
    pub wdl_white: Option<[u16; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlyEvaluation {
    pub ply: usize,
    pub side: String,
    pub move_uci: String,
    pub move_san: String,
    pub fen_before: String,
    pub fen_after: String,
    pub eval_before: Option<EvalSnapshot>,
    pub eval_after: Option<EvalSnapshot>,
    pub depth_before: Option<u32>,
    pub depth_after: Option<u32>,
    pub win_pct_before: Option<f64>,
    pub win_pct_after: Option<f64>,
    pub win_pct_loss: Option<f64>,
    pub wdl_expected_before: Option<f64>,
    pub wdl_expected_after: Option<f64>,
    pub cpl: Option<f64>,
    pub accuracy: Option<f64>,
    pub classification: MoveClassification,
    pub best_move_uci: Option<String>,
    pub alternatives: Vec<MoveAlternative>,
    pub reason: String,
    pub is_critical: bool,
    pub low_confidence: bool,
    pub budget_comparable: bool,
    pub clock_sec: Option<f64>,
    pub time_spent_sec: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMetricsSummary {
    pub total_plies: usize,
    pub evaluated_plies: usize,
    pub coverage_pct: f64,
    pub low_confidence_plies: usize,
    pub white_accuracy: Option<f64>,
    pub black_accuracy: Option<f64>,
    pub white_acpl: Option<f64>,
    pub black_acpl: Option<f64>,
    pub white_acpl_samples: usize,
    pub black_acpl_samples: usize,
    pub white_counts: CategoryCounts,
    pub black_counts: CategoryCounts,
    pub critical_plies: Vec<usize>,
}

/// Converte um `Score` UCI (na perspectiva do lado a jogar) para a perspectiva das Brancas.
pub fn score_to_white(score: Score, side_to_move_is_white: bool) -> Score {
    if side_to_move_is_white {
        score
    } else {
        match score {
            Score::Cp(v) => Score::Cp(-v),
            Score::Mate(m) => Score::Mate(-m),
        }
    }
}

/// Converte um `Score` na perspectiva das Brancas para a perspectiva do jogador especificado.
pub fn score_for_player(white_score: Score, player_is_white: bool) -> Score {
    if player_is_white {
        white_score
    } else {
        match white_score {
            Score::Cp(v) => Score::Cp(-v),
            Score::Mate(m) => Score::Mate(-m),
        }
    }
}

/// Converte WDL UCI (do lado a jogar) para WDL na perspectiva das Brancas `[win, draw, loss]`.
pub fn wdl_to_white(wdl: [u16; 3], side_to_move_is_white: bool) -> [u16; 3] {
    if side_to_move_is_white {
        wdl
    } else {
        [wdl[2], wdl[1], wdl[0]]
    }
}

/// Calcula probabilidade esperada (0..100%) a partir de um `Score` na perspectiva do jogador.
/// Baseado na curva logística pública do Lichess (`https://lichess.org/page/accuracy`):
/// `W(cp) = 50 + 50 * (2 / (1 + exp(-0.00368208 * cp)) - 1)`.
/// Mates são tratados separadamente (`+Mn => 100.0`, `-Mn => 0.0`).
/// Para `Mate(0)` (xeque-mate já aplicado), `player_is_side_to_move` define quem levou mate (`0.0` se for a vez do jogador; `100.0` se for a vez do adversário).
pub fn win_percent_for_player(player_score: Score, player_is_side_to_move: bool) -> f64 {
    match player_score {
        Score::Mate(0) => {
            if player_is_side_to_move {
                0.0
            } else {
                100.0
            }
        }
        Score::Mate(m) if m > 0 => 100.0,
        Score::Mate(_) => 0.0,
        Score::Cp(cp) => {
            let clamped = (cp as f64).clamp(-1000.0, 1000.0);
            let win_chance = 2.0 / (1.0 + (-0.00368208 * clamped).exp()) - 1.0;
            (50.0 + 50.0 * win_chance).clamp(0.0, 100.0)
        }
    }
}

/// Calcula a expectativa de pontuação WDL (0..100%) na perspectiva do jogador.
pub fn wdl_expected_for_player(wdl_white: [u16; 3], player_is_white: bool) -> f64 {
    let [w, d, l] = if player_is_white {
        wdl_white
    } else {
        [wdl_white[2], wdl_white[1], wdl_white[0]]
    };
    let total = (u32::from(w) + u32::from(d) + u32::from(l)).max(1) as f64;
    ((f64::from(w) + 0.5 * f64::from(d)) / total) * 100.0
}

/// Precisão individual do lance (0..100%) a partir da perda de probabilidade esperada `delta_w`.
/// Fórmula pública de referência do Lichess:
/// `A = clamp(103.1668 * exp(-0.04354 * delta_w) - 3.1669, 0, 100)`.
pub fn move_accuracy_from_win_loss(delta_win_pct: f64) -> f64 {
    let loss = delta_win_pct.max(0.0);
    let raw = 103.1668 * (-0.04354 * loss).exp() - 3.1669;
    raw.clamp(0.0, 100.0)
}

pub fn eval_snapshot_from_analysis(
    analysis: &Analysis,
    side_to_move_is_white: bool,
) -> Option<EvalSnapshot> {
    let main = analysis.lines.first()?;
    Some(eval_snapshot_from_line(main, side_to_move_is_white))
}

pub fn eval_snapshot_from_line(line: &Line, side_to_move_is_white: bool) -> EvalSnapshot {
    let white_score = score_to_white(line.score, side_to_move_is_white);
    let bound = if side_to_move_is_white {
        line.bound
    } else {
        line.bound.map(|b| match b {
            Bound::Upper => Bound::Lower,
            Bound::Lower => Bound::Upper,
        })
    };
    EvalSnapshot {
        white_score,
        bound,
        depth: line.depth,
        nodes: line.nodes,
        wdl_white: line.wdl.map(|w| wdl_to_white(w, side_to_move_is_white)),
    }
}

pub fn build_alternatives(
    fen_before: &str,
    analysis_before: &Analysis,
    side_to_move_is_white: bool,
) -> Vec<MoveAlternative> {
    analysis_before
        .lines
        .iter()
        .filter_map(|line| {
            let first = line.pv.first()?.clone();
            let pv_san = format_pv_san(fen_before, &line.pv, 6);
            let move_san = format_pv_san(fen_before, std::slice::from_ref(&first), 1);
            let snap = eval_snapshot_from_line(line, side_to_move_is_white);
            Some(MoveAlternative {
                rank: line.rank,
                move_uci: first,
                move_san,
                pv_uci: line.pv.iter().take(8).cloned().collect(),
                pv_san,
                white_score: snap.white_score,
                depth: line.depth,
                bound: snap.bound,
                wdl_white: snap.wdl_white,
            })
        })
        .collect()
}

pub struct EvaluatePlyInput<'a> {
    pub ply: usize,
    pub side: &'a str,
    pub move_uci: &'a str,
    pub move_san: &'a str,
    pub fen_before: &'a str,
    pub fen_after: &'a str,
    pub analysis_before: Option<&'a Analysis>,
    pub analysis_after: Option<&'a Analysis>,
    pub clock_sec: Option<f64>,
    pub time_spent_sec: Option<f64>,
}

/// Avalia um único lance comparando a posição antes e depois com guardas explícitos de
/// compatibilidade de orçamento/profundidade, tratamento separado de mates e razões objetivas.
pub fn evaluate_ply(input: EvaluatePlyInput<'_>) -> PlyEvaluation {
    let mover_is_white = input.side == "white";
    let eval_before = input
        .analysis_before
        .and_then(|a| eval_snapshot_from_analysis(a, mover_is_white));
    let eval_after = input
        .analysis_after
        .and_then(|a| eval_snapshot_from_analysis(a, !mover_is_white));

    let best_move_uci = input.analysis_before.and_then(|a| {
        a.best_move
            .clone()
            .or_else(|| a.lines.first().and_then(|l| l.pv.first().cloned()))
    });

    let alternatives = input
        .analysis_before
        .map(|a| build_alternatives(input.fen_before, a, mover_is_white))
        .unwrap_or_default();

    let (Some(before), Some(after)) = (eval_before.clone(), eval_after.clone()) else {
        return PlyEvaluation {
            ply: input.ply,
            side: input.side.to_owned(),
            move_uci: input.move_uci.to_owned(),
            move_san: input.move_san.to_owned(),
            fen_before: input.fen_before.to_owned(),
            fen_after: input.fen_after.to_owned(),
            eval_before,
            eval_after,
            depth_before: input.analysis_before.map(|a| a.depth),
            depth_after: input.analysis_after.map(|a| a.depth),
            win_pct_before: None,
            win_pct_after: None,
            win_pct_loss: None,
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: None,
            accuracy: None,
            classification: MoveClassification::Incomplete,
            best_move_uci,
            alternatives,
            reason: "Avaliação incompleta para este lance.".into(),
            is_critical: false,
            low_confidence: true,
            budget_comparable: false,
            clock_sec: input.clock_sec,
            time_spent_sec: input.time_spent_sec,
        };
    };

    let before_terminal = before.depth == 0;
    let after_terminal = after.depth == 0;
    let depth_gap = before.depth.abs_diff(after.depth);
    let has_bound = before.bound.is_some() || after.bound.is_some();

    // Não compara diretamente profundidades incompatíveis (exceto quando uma posição é terminal mate/empate).
    let budget_comparable = (before_terminal || after_terminal)
        || (depth_gap <= MAX_COMPARABLE_DEPTH_GAP && !has_bound);
    let low_confidence = !budget_comparable
        || (!before_terminal && before.depth < MIN_CONFIDENT_DEPTH)
        || (!after_terminal && after.depth < MIN_CONFIDENT_DEPTH);

    let score_before_mover = score_for_player(before.white_score, mover_is_white);
    let score_after_mover = score_for_player(after.white_score, mover_is_white);

    let win_before = win_percent_for_player(score_before_mover, true);
    let win_after = win_percent_for_player(score_after_mover, false);
    let win_loss = (win_before - win_after).max(0.0);

    let wdl_expected_before = before
        .wdl_white
        .map(|w| wdl_expected_for_player(w, mover_is_white));
    let wdl_expected_after = after
        .wdl_white
        .map(|w| wdl_expected_for_player(w, mover_is_white));

    let played_is_engine_top = best_move_uci
        .as_deref()
        .is_some_and(|best| best.eq_ignore_ascii_case(input.move_uci));

    // CPL é definido exclusivamente para transições centipeão -> centipeão (mates são tratados à parte).
    let cpl = match (score_before_mover, score_after_mover) {
        (Score::Cp(cp_b), Score::Cp(cp_a)) => {
            if played_is_engine_top {
                Some(0.0)
            } else {
                let b = (cp_b as f64).clamp(-ACPL_CAP_CP, ACPL_CAP_CP);
                let a = (cp_a as f64).clamp(-ACPL_CAP_CP, ACPL_CAP_CP);
                Some((b - a).max(0.0))
            }
        }
        _ => None,
    };

    let effective_win_loss = if played_is_engine_top { 0.0 } else { win_loss };
    let accuracy = if budget_comparable {
        Some(move_accuracy_from_win_loss(effective_win_loss))
    } else {
        None
    };

    let alt_text = alternatives
        .first()
        .filter(|alt| !alt.move_uci.eq_ignore_ascii_case(input.move_uci))
        .map(|alt| {
            format!(
                " A alternativa {} mantinha {}.",
                alt.move_san,
                format_white_score_pt(alt.white_score)
            )
        })
        .unwrap_or_default();

    let (classification, reason) = if !budget_comparable {
        (
            MoveClassification::Incomplete,
            format!(
                "Baixa confiança: orçamentos/profundidades incompatíveis (prof. {} vs {}){}.",
                before.depth,
                after.depth,
                if has_bound {
                    " ou limite UCI parcial"
                } else {
                    ""
                }
            ),
        )
    } else {
        classify_move_with_reason(
            score_before_mover,
            score_after_mover,
            before.white_score,
            after.white_score,
            effective_win_loss,
            cpl,
            played_is_engine_top,
            &alt_text,
            low_confidence,
        )
    };

    PlyEvaluation {
        ply: input.ply,
        side: input.side.to_owned(),
        move_uci: input.move_uci.to_owned(),
        move_san: input.move_san.to_owned(),
        fen_before: input.fen_before.to_owned(),
        fen_after: input.fen_after.to_owned(),
        eval_before: Some(before.clone()),
        eval_after: Some(after.clone()),
        depth_before: Some(before.depth),
        depth_after: Some(after.depth),
        win_pct_before: Some(round2(win_before)),
        win_pct_after: Some(round2(win_after)),
        win_pct_loss: Some(round2(effective_win_loss)),
        wdl_expected_before: wdl_expected_before.map(round2),
        wdl_expected_after: wdl_expected_after.map(round2),
        cpl: cpl.map(round1),
        accuracy: accuracy.map(round2),
        classification,
        best_move_uci,
        alternatives,
        reason,
        is_critical: classification.is_critical(),
        low_confidence,
        budget_comparable,
        clock_sec: input.clock_sec,
        time_spent_sec: input.time_spent_sec,
    }
}

#[allow(clippy::too_many_arguments)]
fn classify_move_with_reason(
    before_mover: Score,
    after_mover: Score,
    before_white: Score,
    after_white: Score,
    win_loss: f64,
    cpl: Option<f64>,
    played_is_engine_top: bool,
    alt_text: &str,
    low_confidence: bool,
) -> (MoveClassification, String) {
    let conf_note = if low_confidence {
        " (profundidade baixa — confiança reduzida)"
    } else {
        ""
    };

    // 1. Tratamento dedicado de mates e posições terminais.
    match (before_mover, after_mover) {
        (_, Score::Mate(0)) => {
            return (
                MoveClassification::Best,
                format!(
                    "Xeque-mate aplicado ({}).",
                    format_white_score_pt(after_white)
                ),
            );
        }
        (Score::Mate(mb), Score::Mate(ma)) if mb > 0 && ma > 0 => {
            if played_is_engine_top || ma <= mb {
                return (
                    MoveClassification::Best,
                    format!(
                        "Mantém o mate forçado mais rápido ({}).{conf_note}",
                        format_white_score_pt(after_white)
                    ),
                );
            }
            return (
                MoveClassification::Good,
                format!(
                    "Mantém mate forçado (agora em {} lances), porém mais lento.{alt_text}{conf_note}",
                    ma
                ),
            );
        }
        (Score::Mate(mb), Score::Mate(ma)) if mb > 0 && ma < 0 => {
            return (
                MoveClassification::Blunder,
                format!(
                    "Reverteu mate forçado a favor para mate sofrido em {} lances.{alt_text}{conf_note}",
                    ma.abs()
                ),
            );
        }
        (Score::Mate(mb), Score::Cp(cp_a)) if mb > 0 => {
            if cp_a >= 400 {
                return (
                    MoveClassification::Mistake,
                    format!(
                        "Perdeu mate forçado em {mb} lances, mas mantém vantagem decisiva ({}).{alt_text}{conf_note}",
                        format_white_score_pt(after_white)
                    ),
                );
            }
            return (
                MoveClassification::Blunder,
                format!(
                    "Perdeu mate forçado em {mb} lances; avaliação caiu para {}.{alt_text}{conf_note}",
                    format_white_score_pt(after_white)
                ),
            );
        }
        (Score::Cp(cp_b), Score::Mate(ma)) if ma < 0 && cp_b > -500 => {
            return (
                MoveClassification::Blunder,
                format!(
                    "Permitiu mate forçado em {} lances a partir de posição jogável ({}).{alt_text}{conf_note}",
                    ma.abs(),
                    format_white_score_pt(before_white)
                ),
            );
        }
        (Score::Mate(mb), Score::Mate(ma)) if mb < 0 && ma < 0 => {
            if played_is_engine_top || ma.abs() >= mb.abs() {
                return (
                    MoveClassification::Best,
                    format!("Melhor defesa disponível em posição de mate inevitável.{conf_note}"),
                );
            }
            return (
                MoveClassification::Good,
                format!("Acelera o mate inevitável em posição já perdida.{conf_note}"),
            );
        }
        _ => {}
    }

    // 2. Coincide com a primeira linha da engine: classificado objetivamente como "Melhor" (nunca "Brilhante" automático).
    if played_is_engine_top || win_loss <= 1.5 {
        return (
            MoveClassification::Best,
            format!(
                "Coincide com a melhor linha da engine ({}).{conf_note}",
                format_white_score_pt(after_white)
            ),
        );
    }

    let cpl_fragment = cpl
        .map(|v| format!(" (−{} cp)", v.round() as i64))
        .unwrap_or_default();

    if win_loss <= 5.0 {
        (
            MoveClassification::Good,
            format!(
                "Bom lance: pequena variação de {:.1}% na probabilidade esperada{cpl_fragment}.{alt_text}{conf_note}",
                win_loss
            ),
        )
    } else if win_loss <= 10.0 {
        (
            MoveClassification::Inaccuracy,
            format!(
                "Imprecisão: perda de {:.1}% de probabilidade esperada{cpl_fragment}.{alt_text}{conf_note}",
                win_loss
            ),
        )
    } else if win_loss <= 20.0 {
        (
            MoveClassification::Mistake,
            format!(
                "Erro: perda de {:.1}% de probabilidade esperada{cpl_fragment}.{alt_text}{conf_note}",
                win_loss
            ),
        )
    } else {
        (
            MoveClassification::Blunder,
            format!(
                "Capivarada: queda severa de {:.1}% na probabilidade esperada{cpl_fragment}.{alt_text}{conf_note}",
                win_loss
            ),
        )
    }
}

/// Agrega precisão individual (média ponderada por volatilidade + média harmônica),
/// ACPL com tamanho da amostra, contadores por categoria e cobertura percentual.
pub fn summarize_game_metrics(plies: &[PlyEvaluation]) -> GameMetricsSummary {
    let total_plies = plies.len();
    let evaluated_plies = plies
        .iter()
        .filter(|p| p.classification != MoveClassification::Incomplete && p.accuracy.is_some())
        .count();
    let coverage_pct = if total_plies == 0 {
        0.0
    } else {
        round1((evaluated_plies as f64 / total_plies as f64) * 100.0)
    };
    let low_confidence_plies = plies.iter().filter(|p| p.low_confidence).count();

    let mut white_counts = CategoryCounts::default();
    let mut black_counts = CategoryCounts::default();
    let mut critical_plies = Vec::new();

    let mut white_cpl = Vec::new();
    let mut black_cpl = Vec::new();

    for ply in plies {
        if ply.side == "white" {
            white_counts.add(ply.classification);
            if ply.budget_comparable {
                if let Some(cpl) = ply.cpl {
                    white_cpl.push(cpl);
                }
            }
        } else {
            black_counts.add(ply.classification);
            if ply.budget_comparable {
                if let Some(cpl) = ply.cpl {
                    black_cpl.push(cpl);
                }
            }
        }
        if ply.is_critical {
            critical_plies.push(ply.ply);
        }
    }

    let white_accuracy = aggregate_player_accuracy(plies, "white");
    let black_accuracy = aggregate_player_accuracy(plies, "black");

    let white_acpl = mean_opt(&white_cpl).map(round1);
    let black_acpl = mean_opt(&black_cpl).map(round1);

    GameMetricsSummary {
        total_plies,
        evaluated_plies,
        coverage_pct,
        low_confidence_plies,
        white_accuracy,
        black_accuracy,
        white_acpl,
        black_acpl,
        white_acpl_samples: white_cpl.len(),
        black_acpl_samples: black_cpl.len(),
        white_counts,
        black_counts,
        critical_plies,
    }
}

/// Precisão agregada do jogador (metodologia `cf-eval-v1`, inspirada no Lichess):
/// combina média ponderada por volatilidade em janela deslizante e média harmônica.
fn aggregate_player_accuracy(plies: &[PlyEvaluation], side: &str) -> Option<f64> {
    let valid: Vec<(f64, f64)> = plies
        .iter()
        .filter(|p| p.side == side && p.budget_comparable)
        .filter_map(|p| Some((p.accuracy?, p.win_pct_before?)))
        .collect();
    if valid.is_empty() {
        return None;
    }

    let window = (plies.len() / 10).clamp(2, 8);
    let mut weighted_sum = 0.0;
    let mut total_weight = 0.0;
    let mut harmonic_denom = 0.0;

    for (idx, &(acc, _)) in valid.iter().enumerate() {
        let start = idx.saturating_sub(window / 2);
        let end = (start + window).min(valid.len());
        let slice = &valid[start..end];
        let mean_w = slice.iter().map(|(_, w)| *w).sum::<f64>() / slice.len() as f64;
        let var_w = slice
            .iter()
            .map(|(_, w)| {
                let d = *w - mean_w;
                d * d
            })
            .sum::<f64>()
            / slice.len() as f64;
        let std_dev = var_w.sqrt();
        let weight = std_dev.clamp(0.5, 12.0);
        weighted_sum += acc * weight;
        total_weight += weight;

        // Piso pequeno (1.0) evita divisão por zero quando um lance tem precisão 0.0.
        harmonic_denom += 1.0 / acc.max(1.0);
    }

    let weighted_mean = weighted_sum / total_weight.max(1e-9);
    let harmonic_mean = valid.len() as f64 / harmonic_denom.max(1e-9);
    let combined = ((weighted_mean + harmonic_mean) / 2.0).clamp(0.0, 100.0);
    Some(round1(combined))
}

fn mean_opt(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    Some(values.iter().sum::<f64>() / values.len() as f64)
}

pub fn format_white_score_pt(score: Score) -> String {
    match score {
        Score::Mate(0) => "M0".into(),
        Score::Mate(m) if m > 0 => format!("+M{m}"),
        Score::Mate(m) => format!("−M{}", m.abs()),
        Score::Cp(cp) => {
            let sign = if cp > 0 {
                "+"
            } else if cp < 0 {
                "−"
            } else {
                ""
            };
            let abs = (cp.abs() as f64) / 100.0;
            format!("{sign}{:.2}", abs).replace('.', ",")
        }
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_analysis(score: Score, depth: u32, best: &str, bound: Option<Bound>) -> Analysis {
        Analysis {
            request_id: 1,
            engine: "Stockfish 19".into(),
            nnue_network: Some("nn-test.nnue".into()),
            best_move: Some(best.into()),
            depth,
            seldepth: Some(depth + 4),
            nodes: Some(50_000),
            nps: Some(500_000),
            elapsed_ms: 100,
            lines: vec![Line {
                rank: 1,
                depth,
                seldepth: Some(depth + 4),
                score,
                bound,
                pv: vec![best.into()],
                nodes: Some(50_000),
                nps: Some(500_000),
                time_ms: Some(100),
                wdl: Some([300, 500, 200]),
            }],
        }
    }

    #[test]
    fn inverts_black_perspective_correctly_and_detects_blunder() {
        // Pretas jogam em posição equilibrada (score UCI +10 para pretas => -10 para brancas),
        // e após o lance das pretas as brancas passam a ter +450 cp (score UCI +450 para brancas).
        let before = fake_analysis(Score::Cp(10), 16, "g8f6", None);
        let after = fake_analysis(Score::Cp(450), 16, "d1h5", None);
        let eval = evaluate_ply(EvaluatePlyInput {
            ply: 4,
            side: "black",
            move_uci: "f7f6",
            move_san: "f6",
            fen_before: "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
            fen_after: "rnbqkbnr/pppp2pp/5p2/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 3",
            analysis_before: Some(&before),
            analysis_after: Some(&after),
            clock_sec: Some(300.0),
            time_spent_sec: Some(12.0),
        });
        assert_eq!(eval.classification, MoveClassification::Blunder);
        assert!(eval.win_pct_loss.unwrap() > 30.0);
        assert_eq!(eval.cpl.unwrap(), 460.0);
        assert!(eval.is_critical);
        assert_eq!(eval.eval_before.unwrap().white_score, Score::Cp(-10));
        assert_eq!(eval.eval_after.unwrap().white_score, Score::Cp(450));
    }

    #[test]
    fn flags_incompatible_depth_as_incomplete_instead_of_blunder() {
        let before = fake_analysis(Score::Cp(50), 18, "e2e4", None);
        let after = fake_analysis(Score::Cp(300), 10, "e7e5", None);
        let eval = evaluate_ply(EvaluatePlyInput {
            ply: 1,
            side: "white",
            move_uci: "d2d4",
            move_san: "d4",
            fen_before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            fen_after: "rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq - 0 1",
            analysis_before: Some(&before),
            analysis_after: Some(&after),
            clock_sec: None,
            time_spent_sec: None,
        });
        assert_eq!(eval.classification, MoveClassification::Incomplete);
        assert!(!eval.budget_comparable);
        assert!(eval.low_confidence);
    }

    #[test]
    fn handles_mate_to_mate_without_false_blunder_and_missed_mate_as_blunder() {
        // Mantém mate forçado mais lento: M2 -> M4 (não é capivarada)
        let b1 = fake_analysis(Score::Mate(2), 16, "d1h5", None);
        let a1 = fake_analysis(Score::Mate(-4), 16, "g7g6", None);
        let e1 = evaluate_ply(EvaluatePlyInput {
            ply: 5,
            side: "white",
            move_uci: "f1c4",
            move_san: "Bc4",
            fen_before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            fen_after: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
            analysis_before: Some(&b1),
            analysis_after: Some(&a1),
            clock_sec: None,
            time_spent_sec: None,
        });
        assert_eq!(e1.classification, MoveClassification::Good);

        // Perdeu mate forçado para posição igualada (0 cp) => Blunder
        let b2 = fake_analysis(Score::Mate(2), 16, "d1h5", None);
        let a2 = fake_analysis(Score::Cp(0), 16, "g8f6", None);
        let e2 = evaluate_ply(EvaluatePlyInput {
            ply: 5,
            side: "white",
            move_uci: "a2a3",
            move_san: "a3",
            fen_before: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            fen_after: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1",
            analysis_before: Some(&b2),
            analysis_after: Some(&a2),
            clock_sec: None,
            time_spent_sec: None,
        });
        assert_eq!(e2.classification, MoveClassification::Blunder);
    }
}
