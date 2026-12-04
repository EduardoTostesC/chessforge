use serde::Serialize;

use super::{
    aggregator::{AggregatedIntelligence, EvidenceItem, IntelligenceQuery, PatternStats},
    classifier::ErrorPattern,
};

/// Constante de encolhimento bayesiano (`n / (n + SHRINKAGE_K0)`) que impede amostras
/// pequenas (1–3 ocorrências) de receberem pontuação definitiva de prioridade.
pub const PRIORITY_SHRINKAGE_K0: f64 = 5.0;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriorityBreakdown {
    pub recurrence: f64,
    pub severity: f64,
    pub recency: f64,
    pub confidence: f64,
    pub improvement_opportunity: f64,
    pub sample_shrinkage: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriorityDiagnostic {
    pub pattern: ErrorPattern,
    pub label: String,
    pub priority_score: f64,
    pub reliability_label: String,
    pub occurrences: usize,
    pub relevant_opportunities: usize,
    pub errors_per_100_moves: f64,
    pub errors_per_opportunity: Option<f64>,
    pub avg_win_loss: f64,
    pub avg_cpl: Option<f64>,
    pub avg_confidence: f64,
    pub breakdown: PriorityBreakdown,
    pub narrative: String,
    pub action_hint: String,
    pub evidences: Vec<EvidenceItem>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StrengthItem {
    pub area: String,
    pub metric_summary: String,
    pub sample_size: usize,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerIntelligenceReport {
    pub aggregated: AggregatedIntelligence,
    pub priorities: Vec<PriorityDiagnostic>,
    pub strengths: Vec<StrengthItem>,
}

/// Calcula a pontuação explicável de prioridade de treinamento (`0..=100`, metodologia `cf-intel-v1`)
/// combinando recorrência, gravidade, atualidade, confiança e oportunidade de melhoria,
/// ponderada por encolhimento de amostra `n / (n + 5)` para evitar conclusões em amostras pequenas.
pub fn compute_priority_score(
    stat: &PatternStats,
    analyzed_games: usize,
) -> (f64, PriorityBreakdown) {
    let n = stat.occurrences as f64;
    if n <= 0.0 || analyzed_games == 0 {
        return (
            0.0,
            PriorityBreakdown {
                recurrence: 0.0,
                severity: 0.0,
                recency: 0.0,
                confidence: 0.0,
                improvement_opportunity: 0.0,
                sample_shrinkage: 0.0,
            },
        );
    }

    let err_100_norm = (stat.errors_per_100_moves / 6.0).clamp(0.0, 1.0);
    let err_opp_norm = stat
        .errors_per_opportunity
        .map(|rate| (rate / 0.35).clamp(0.0, 1.0))
        .unwrap_or(err_100_norm);
    let recurrence = 0.5 * err_100_norm + 0.5 * err_opp_norm;

    let severity = (stat.avg_win_loss / 25.0).clamp(0.0, 1.0);

    let total_window_occ = stat.recent_occurrences + stat.previous_occurrences;
    let recency = if analyzed_games < 4 || total_window_occ == 0 {
        0.5
    } else {
        (stat.recent_occurrences as f64 / total_window_occ as f64).clamp(0.0, 1.0)
    };

    let confidence = stat.avg_confidence.clamp(0.0, 1.0);

    // Pontos percentuais de vitória potencialmente recuperáveis por partida.
    let improvement_opportunity =
        (stat.total_win_loss / (analyzed_games as f64 * 15.0)).clamp(0.0, 1.0);

    let sample_shrinkage = n / (n + PRIORITY_SHRINKAGE_K0);

    let raw = 0.28 * recurrence
        + 0.26 * severity
        + 0.16 * recency
        + 0.14 * confidence
        + 0.16 * improvement_opportunity;
    let score = (100.0 * sample_shrinkage * raw).clamp(0.0, 100.0);

    (
        round1(score),
        PriorityBreakdown {
            recurrence: round2(recurrence),
            severity: round2(severity),
            recency: round2(recency),
            confidence: round2(confidence),
            improvement_opportunity: round2(improvement_opportunity),
            sample_shrinkage: round2(sample_shrinkage),
        },
    )
}

pub fn build_recommendations(
    aggregated: AggregatedIntelligence,
    query: &IntelligenceQuery,
) -> PlayerIntelligenceReport {
    let analyzed = aggregated.quality.analyzed_games;
    let scope_desc = format_scope_label(query, analyzed);

    let mut priorities: Vec<PriorityDiagnostic> = aggregated
        .patterns
        .iter()
        .filter(|p| p.occurrences > 0)
        .map(|stat| {
            let (priority_score, breakdown) = compute_priority_score(stat, analyzed);
            let reliability_label = if stat.occurrences < 3 || analyzed < 5 {
                "Amostra preliminar (alta incerteza)".to_owned()
            } else if stat.occurrences < 8 || analyzed < 15 {
                "Evidência moderada".to_owned()
            } else {
                "Padrão recorrente consistente".to_owned()
            };

            let opp_fragment = stat
                .errors_per_opportunity
                .filter(|_| stat.relevant_opportunities < aggregated.quality.evaluated_comparable_plies)
                .map(|rate| {
                    format!(
                        ", equivalente a {:.1}% das {} oportunidades relevantes",
                        rate * 100.0,
                        stat.relevant_opportunities
                    )
                })
                .unwrap_or_default();

            let narrative = format!(
                "{scope_desc}, foram identificados {} casos de {} ({:.2} erros por 100 lances{opp_fragment}; perda média de {:.1}% de probabilidade esperada). Consulte as {} posições associadas para revisão.",
                stat.occurrences,
                stat.label.to_lowercase(),
                stat.errors_per_100_moves,
                stat.avg_win_loss,
                stat.evidences.len()
            );

            PriorityDiagnostic {
                pattern: stat.pattern,
                label: stat.label.clone(),
                priority_score,
                reliability_label,
                occurrences: stat.occurrences,
                relevant_opportunities: stat.relevant_opportunities,
                errors_per_100_moves: stat.errors_per_100_moves,
                errors_per_opportunity: stat.errors_per_opportunity,
                avg_win_loss: stat.avg_win_loss,
                avg_cpl: stat.avg_cpl,
                avg_confidence: stat.avg_confidence,
                breakdown,
                narrative,
                action_hint: stat.action_hint.clone(),
                evidences: stat.evidences.clone(),
            }
        })
        .collect();

    priorities.sort_by(|a, b| {
        b.priority_score
            .partial_cmp(&a.priority_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.occurrences.cmp(&a.occurrences))
    });

    let strengths = identify_strengths(&aggregated);

    PlayerIntelligenceReport {
        aggregated,
        priorities,
        strengths,
    }
}

fn identify_strengths(agg: &AggregatedIntelligence) -> Vec<StrengthItem> {
    let mut out = Vec::new();
    // Fases com amostra suficiente (>= 20 lances) e alta precisão ou baixa taxa de erro.
    for phase in &agg.phase_performance {
        if phase.plies >= 20 {
            if let Some(acc) = phase.avg_accuracy {
                if acc >= 86.0 && phase.errors_per_100_moves <= 8.0 {
                    out.push(StrengthItem {
                        area: format!("Consistência em {}", phase.label),
                        metric_summary: format!(
                            "Precisão {:.1}% · {:.1} erros/100 lances",
                            acc, phase.errors_per_100_moves
                        ),
                        sample_size: phase.plies,
                        detail: format!(
                            "Em {} lances avaliados de {}, a perda média foi de apenas {:.2}% de probabilidade esperada.",
                            phase.plies,
                            phase.label.to_lowercase(),
                            phase.avg_win_loss
                        ),
                    });
                }
            }
        }
    }

    // Conversão sólida de vantagem com amostra mínima (>= 4 oportunidades).
    if agg.advantage_conversion.opportunities >= 4 {
        if let Some(rate) = agg.advantage_conversion.rate_pct {
            if rate >= 75.0 {
                out.push(StrengthItem {
                    area: "Conversão de posições vantajosas".into(),
                    metric_summary: format!(
                        "{rate:.1}% ({}/{})",
                        agg.advantage_conversion.successes, agg.advantage_conversion.opportunities
                    ),
                    sample_size: agg.advantage_conversion.opportunities,
                    detail: format!(
                        "Converteu {} de {} partidas em que atingiu vantagem clara (≥ +2,50). IC 95%: {:.1}%–{:.1}%.",
                        agg.advantage_conversion.successes,
                        agg.advantage_conversion.opportunities,
                        agg.advantage_conversion.ci95_low.unwrap_or(0.0),
                        agg.advantage_conversion.ci95_high.unwrap_or(100.0)
                    ),
                });
            }
        }
    }

    // Resiliência defensiva em posições inferiores (>= 4 oportunidades).
    if agg.recovery_rate.opportunities >= 4 {
        if let Some(rate) = agg.recovery_rate.rate_pct {
            if rate >= 35.0 {
                out.push(StrengthItem {
                    area: "Defesa e recuperação em posições inferiores".into(),
                    metric_summary: format!(
                        "{rate:.1}% ({}/{})",
                        agg.recovery_rate.successes, agg.recovery_rate.opportunities
                    ),
                    sample_size: agg.recovery_rate.opportunities,
                    detail: format!(
                        "Salvou (empate ou virada) {} de {} partidas após ficar em desvantagem clara (≤ −2,50).",
                        agg.recovery_rate.successes, agg.recovery_rate.opportunities
                    ),
                });
            }
        }
    }

    out
}

fn format_scope_label(query: &IntelligenceQuery, analyzed_games: usize) -> String {
    let mod_part = query
        .modality
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(|m| format!(" de {m}"))
        .unwrap_or_default();
    if analyzed_games == 1 {
        format!("Na partida analisada{mod_part}")
    } else {
        format!("Nas últimas {analyzed_games} partidas analisadas{mod_part}")
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
