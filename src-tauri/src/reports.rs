use serde::{Deserialize, Serialize};
use std::path::Path;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::{
    backup::export::write_atomic_bytes,
    coach::get_coach_report,
    intelligence::{self, aggregator::IntelligenceQuery},
    openings::repertoire::list_repertoires,
    opponents::generate_opponent_prep_report,
    persistence::{connect, db_error},
    tournaments::get_tournament_detail,
    AppResult,
};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReportRequest {
    /// `"competitive_performance"`, `"openings"`, `"evolution"`, `"weaknesses"`,
    /// `"study_plan"`, `"tournament_prep"`, `"opponent_prep"`
    pub report_kind: String,
    /// `"markdown"` (padrão), `"html"` ou `"json"`
    #[serde(default = "default_format")]
    pub format: String,
    pub modality: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub profile_id: Option<i64>,
    pub tournament_id: Option<i64>,
    pub opponent_id: Option<i64>,
}

fn default_format() -> String {
    "markdown".into()
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportMetadata {
    pub report_kind: String,
    pub title: String,
    pub generated_at_iso: String,
    pub filters_summary: String,
    pub total_games_in_scope: usize,
    pub analyzed_games_in_scope: usize,
    pub analysis_coverage_pct: f64,
    pub methodology: String,
    pub data_source: String,
    pub fair_play_notice: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedReport {
    pub metadata: ReportMetadata,
    pub format: String,
    pub suggested_filename: String,
    pub mime_type: String,
    pub content: String,
}

fn current_iso_timestamp() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "2026-01-01T00:00:00Z".into())
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Gera relatório competitivo completo em Markdown, HTML imprimível ou JSON,
/// sempre acompanhado de data, filtros, cobertura de análise, metodologia e procedência dos dados.
pub fn generate_competitive_report(
    db_path: &Path,
    req: ExportReportRequest,
) -> AppResult<GeneratedReport> {
    let generated_at_iso = current_iso_timestamp();
    let date_slug = &generated_at_iso[..10.min(generated_at_iso.len())];
    let kind = req.report_kind.trim().to_lowercase();
    let format = match req.format.trim().to_lowercase().as_str() {
        "html" => "html",
        "json" => "json",
        _ => "markdown",
    };

    let mut filter_parts = Vec::new();
    if let Some(ref m) = req.modality {
        if !m.trim().is_empty() && !m.eq_ignore_ascii_case("all") {
            filter_parts.push(format!("Modalidade={}", m.trim()));
        }
    }
    if let Some(ref df) = req.date_from {
        if !df.trim().is_empty() {
            filter_parts.push(format!("De={}", df.trim()));
        }
    }
    if let Some(ref dt) = req.date_to {
        if !dt.trim().is_empty() {
            filter_parts.push(format!("Até={}", dt.trim()));
        }
    }
    if let Some(pid) = req.profile_id {
        filter_parts.push(format!("Perfil=#{pid}"));
    }
    if let Some(tid) = req.tournament_id {
        filter_parts.push(format!("Torneio=#{tid}"));
    }
    if let Some(oid) = req.opponent_id {
        filter_parts.push(format!("Adversário=#{oid}"));
    }
    let filters_summary = if filter_parts.is_empty() {
        "Todos os registros aplicáveis (sem restrição adicional)".into()
    } else {
        filter_parts.join(" · ")
    };

    let intel_query = IntelligenceQuery {
        profile_id: req.profile_id,
        modality: req.modality.clone(),
        date_from: req.date_from.clone(),
        date_to: req.date_to.clone(),
        ..Default::default()
    };
    let intel = intelligence::generate_report(db_path, &intel_query)?;
    let q_total = intel.aggregated.quality.total_matching_games;
    let q_analyzed = intel.aggregated.quality.analyzed_games;

    let (title, total_games, analyzed_games, methodology, data_source, sections_md) = match kind
        .as_str()
    {
        "competitive_performance" => {
            let mut body = String::new();
            body.push_str("## Resumo de Desempenho Competitivo\n\n");
            body.push_str(&format!(
                "- **Partidas pessoais no recorte:** {}\n- **Partidas analisadas (Stockfish):** {} ({:.1}%)\n- **Lances do usuário avaliados:** {}\n",
                q_total,
                q_analyzed,
                intel.aggregated.quality.analysis_coverage_pct,
                intel.aggregated.quality.total_player_plies,
            ));
            if let Some(acc) = intel.aggregated.avg_accuracy {
                body.push_str(&format!(
                    "- **Precisão média (`cf-eval-v1`):** {:.1}%\n",
                    acc
                ));
            }
            if let Some(acpl) = intel.aggregated.avg_cpl_all_moves {
                body.push_str(&format!("- **ACPL médio:** {:.1}\n", acpl));
            }
            if !intel.aggregated.platform_breakdown.is_empty() {
                body.push_str(
                    "\n### Ratings Separados por Plataforma (sem mistura entre escalas)\n\n",
                );
                for pr in &intel.aggregated.platform_breakdown {
                    let rating_txt = pr
                        .avg_player_rating
                        .map(|r| r.to_string())
                        .unwrap_or_else(|| "—".into());
                    body.push_str(&format!(
                        "- **{}**: rating médio {} · {} partida(s) · {:.1} erros/100 lances\n",
                        pr.platform, rating_txt, pr.games, pr.errors_per_100_moves
                    ));
                }
            }
            if !intel.strengths.is_empty() {
                body.push_str("\n### Pontos Fortes Observados\n\n");
                for s in &intel.strengths {
                    body.push_str(&format!(
                        "- **{}**: {} (amostra n={}) — {}\n",
                        s.area, s.metric_summary, s.sample_size, s.detail
                    ));
                }
            }
            (
                "Relatório de Desempenho Competitivo".to_owned(),
                q_total,
                q_analyzed,
                "cf-eval-v1 (precisão logística / ACPL) + cf-intel-v1 (IC 95% de Wilson e separação estrita de escalas de rating por plataforma).".to_owned(),
                "Banco local SQLite (chessforge.sqlite3, ownership='personal') e análises Stockfish UCI locais.".to_owned(),
                body,
            )
        }
        "openings" => {
            let reps = list_repertoires(db_path)?;
            let conn = connect(db_path)?;
            let mut top_openings = Vec::new();
            {
                let mut st = conn
                    .prepare(
                        "SELECT COALESCE(NULLIF(eco, ''), '—'), COALESCE(NULLIF(opening_name, ''), 'Sem classificação'),
                                COUNT(*) AS cnt
                         FROM games
                         WHERE ownership = 'personal'
                         GROUP BY 1, 2
                         ORDER BY cnt DESC
                         LIMIT 12",
                    )
                    .map_err(db_error)?;
                let rows = st
                    .query_map([], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, i64>(2)?,
                        ))
                    })
                    .map_err(db_error)?;
                for r in rows.flatten() {
                    top_openings.push(r);
                }
            }
            let mut body = String::new();
            body.push_str("## Repertórios Cadastrados\n\n");
            if reps.is_empty() {
                body.push_str("Nenhum repertório cadastrado ainda.\n\n");
            } else {
                for r in &reps {
                    body.push_str(&format!(
                        "- **{}** ({}) — {} nó(s), {} lance(s)\n",
                        r.name, r.color, r.node_count, r.edge_count
                    ));
                }
                body.push('\n');
            }
            body.push_str("## Aberturas Mais Frequentes (Partidas Pessoais)\n\n");
            for (eco, name, cnt) in top_openings {
                body.push_str(&format!("- `{eco}` **{name}** — {cnt} partida(s)\n"));
            }
            (
                "Relatório de Aberturas e Repertório".to_owned(),
                q_total,
                q_analyzed,
                "Identificação por sequência de lances e transposições sobre a base aberta CC0 lichess-org/chess-openings + grafo de repertório e FSRS-5.".to_owned(),
                "Banco local SQLite (games, repertoires, srs_cards) + base embutida CC0 lichess-org/chess-openings.".to_owned(),
                body,
            )
        }
        "evolution" => {
            let mut body = String::new();
            body.push_str("## Evolução Longitudinal\n\n");
            if intel.aggregated.longitudinal_windows.is_empty() {
                body.push_str(
                    "Ainda não há janelas temporais suficientes com partidas analisadas.\n",
                );
            } else {
                body.push_str("| Janela | Período | Partidas analisadas | Precisão média | Erros / 100 lances |\n|---|---|---:|---:|---:|\n");
                for pt in &intel.aggregated.longitudinal_windows {
                    body.push_str(&format!(
                        "| {} | {} | {} | {} | {:.1} |\n",
                        pt.label,
                        pt.date_range,
                        pt.games,
                        pt.avg_accuracy
                            .map(|a| format!("{a:.1}%"))
                            .unwrap_or_else(|| "—".into()),
                        pt.errors_per_100_moves
                    ));
                }
            }
            (
                "Relatório de Evolução Longitudinal".to_owned(),
                q_total,
                q_analyzed,
                "Agregação longitudinal por período sobre partidas pessoais analisadas (`cf-eval-v1` + `cf-intel-v1`).".to_owned(),
                "Banco local SQLite (games, game_analyses, move_diagnostic_tags — ownership='personal').".to_owned(),
                body,
            )
        }
        "weaknesses" => {
            let mut body = String::new();
            body.push_str("## Prioridades de Estudo e Fraquezas Recorrentes\n\n");
            if intel.priorities.is_empty() {
                body.push_str("Nenhuma fraqueza recorrente identificada no recorte atual.\n");
            } else {
                for (i, p) in intel.priorities.iter().enumerate() {
                    body.push_str(&format!(
                        "### {}. {} (Prioridade {:.0}/100 · Confiança média {:.0}%)\n",
                        i + 1,
                        p.label,
                        p.priority_score,
                        p.avg_confidence * 100.0
                    ));
                    body.push_str(&format!(
                        "- **Ocorrências:** {} ({:.1} / 100 lances) · **Perda média ΔW:** {:.1}%\n",
                        p.occurrences, p.errors_per_100_moves, p.avg_win_loss
                    ));
                    body.push_str(&format!("- **Diagnóstico:** {}\n", p.narrative));
                    body.push_str(&format!("- **Ação recomendada:** {}\n\n", p.action_hint));
                }
            }
            (
                "Relatório de Fraquezas e Diagnóstico".to_owned(),
                q_total,
                q_analyzed,
                "Classificação multi-rótulo verificável em 19 padrões enxadrísticos (`cf-intel-v1`) com encolhimento de amostra pequena n/(n+5).".to_owned(),
                "Banco local SQLite (move_diagnostic_tags, game_analyses — ownership='personal').".to_owned(),
                body,
            )
        }
        "study_plan" => {
            let report = get_coach_report(db_path)?;
            let mut body = String::new();
            body.push_str("## Plano de Estudo Adaptativo (`cf-coach-v1`)\n\n");
            body.push_str(&format!(
                "- **Tempo diário:** {} min · **Modalidade foco:** {}\n- **Objetivo:** {}\n- **Aderência 7 dias:** {}\n\n",
                report.profile.daily_minutes,
                report.profile.primary_modality,
                report.profile.chess_goal,
                report
                    .adherence_7d_pct
                    .map(|p| format!("{p:.1}%"))
                    .unwrap_or_else(|| "Sem sessões registradas nos últimos 7 dias".into())
            ));
            body.push_str("### Distribuição por Pilar\n\n");
            for alloc in &report.active_plan.allocations {
                body.push_str(&format!(
                    "- **{}**: {:.0}% ({} min/dia) — {}\n",
                    alloc.label, alloc.share_pct, alloc.daily_minutes, alloc.reason
                ));
            }
            body.push_str(&format!("\n> {}\n", report.active_plan.disclaimer));
            (
                "Relatório de Plano de Estudo Adaptativo".to_owned(),
                q_total,
                q_analyzed,
                "Alocação adaptativa determinística `cf-coach-v1` baseada em recorrência/gravidade do Player Intelligence, fila FSRS-5 e proximidade de torneio (sem promessas de rating).".to_owned(),
                "Banco local SQLite (coach_profiles, coach_plans, coach_session_logs, srs_cards, move_diagnostic_tags).".to_owned(),
                body,
            )
        }
        "tournament_prep" => {
            let tid = req.tournament_id.ok_or_else(|| {
                "Informe 'tournamentId' para gerar o relatório de preparação de torneio.".to_owned()
            })?;
            let detail = get_tournament_detail(db_path, tid)?;
            let mut body = String::new();
            body.push_str(&format!(
                "## Torneio: {} ({})\n\n",
                detail.tournament.name, detail.tournament.modality
            ));
            body.push_str(&format!(
                "- **Início:** {} · **Rodadas:** {} · **Treino diário:** {} min\n- **Objetivos:** {}\n- **Progresso do plano:** {}/{} itens ({:.1}% · {}/{} min)\n\n",
                detail.tournament.start_date,
                detail.tournament.rounds_count,
                detail.tournament.daily_training_minutes,
                if detail.tournament.objectives.is_empty() {
                    "—"
                } else {
                    &detail.tournament.objectives
                },
                detail.tournament.prep_completed_items,
                detail.tournament.prep_total_items,
                detail.tournament.prep_completion_pct,
                detail.completed_minutes_total,
                detail.target_minutes_total,
            ));
            body.push_str("### Blocos Pré-Torneio\n\n");
            for item in &detail.prep_items {
                let mark = if item.completed { "x" } else { " " };
                body.push_str(&format!(
                    "- [{}] **[{}]** {} ({}/{} min) — {}\n",
                    mark,
                    item.category,
                    item.title,
                    item.completed_minutes,
                    item.target_minutes,
                    item.evidence_note
                ));
            }
            body.push_str("\n### Acompanhamento e Revisão Pós-Rodada\n\n");
            for r in &detail.rounds {
                body.push_str(&format!(
                    "- **Rodada {}** ({} vs {}): resultado `{}` · revisada: {}\n",
                    r.round_number,
                    r.player_color,
                    if r.opponent_name.is_empty() {
                        "A definir"
                    } else {
                        &r.opponent_name
                    },
                    r.result,
                    if r.reviewed { "Sim" } else { "Pendente" }
                ));
            }
            (
                format!("Relatório de Preparação de Torneio — {}", detail.tournament.name),
                q_total,
                q_analyzed,
                "Planejamento pré-torneio baseado em sinais reais do Player Intelligence, repertórios FSRS-5 e revisão pós-rodada.".to_owned(),
                "Banco local SQLite (tournaments, tournament_prep_items, tournament_rounds, move_diagnostic_tags, srs_cards).".to_owned(),
                body,
            )
        }
        "opponent_prep" => {
            let oid = req.opponent_id.ok_or_else(|| {
                "Informe 'opponentId' para gerar o relatório de preparação contra adversário."
                    .to_owned()
            })?;
            let prep = generate_opponent_prep_report(db_path, oid, req.modality.as_deref())?;
            let mut body = String::new();
            body.push_str(&format!(
                "## Preparação contra Adversário: {}\n\n",
                prep.opponent.display_name
            ));
            body.push_str(&format!(
                "- **Amostra isolada (`ownership='opponent'`):** {} partida(s) ({} analisadas) · Brancas: {} ({:.1}%) · Pretas: {} ({:.1}%)\n",
                prep.total_games,
                prep.analyzed_games,
                prep.white_games,
                prep.white_score_pct,
                prep.black_games,
                prep.black_score_pct
            ));
            if let Some(ref w) = prep.sample_warning {
                body.push_str(&format!("\n> **Aviso de amostra:** {w}\n"));
            }
            body.push_str("\n### Repertório Observado de Brancas\n\n");
            for o in prep.white_repertoire.iter().take(8) {
                body.push_str(&format!(
                    "- `{}` **{}** {} — {} partida(s) ({:.1}%), score {:.1}% (IC95%: {:.1}%–{:.1}%)\n",
                    o.eco, o.opening_name, o.variation, o.games, o.share_pct, o.score_pct, o.score_ci_low, o.score_ci_high
                ));
            }
            body.push_str("\n### Repertório Observado de Pretas\n\n");
            for o in prep.black_repertoire.iter().take(8) {
                body.push_str(&format!(
                    "- `{}` **{}** {} — {} partida(s) ({:.1}%), score {:.1}% (IC95%: {:.1}%–{:.1}%)\n",
                    o.eco, o.opening_name, o.variation, o.games, o.share_pct, o.score_pct, o.score_ci_low, o.score_ci_high
                ));
            }
            if !prep.observable_patterns.is_empty() {
                body.push_str("\n### Padrões Enxadrísticos Observáveis\n\n");
                for p in &prep.observable_patterns {
                    body.push_str(&format!(
                        "- **{}** (n={}): {}\n",
                        p.label, p.sample_size, p.summary
                    ));
                }
            }
            body.push_str(&format!("\n> {}\n", prep.uncertainty_disclaimer));
            (
                format!("Relatório de Preparação — {}", prep.opponent.display_name),
                prep.total_games,
                prep.analyzed_games,
                "Estatística descritiva com IC 95% de Wilson sobre base CC0 lichess-org/chess-openings e diagnóstico opcional Stockfish. Frequências históricas não são apresentadas como certezas.".to_owned(),
                format!(
                    "Banco local SQLite (ownership='opponent', isolado de estatísticas pessoais; origem: {}).",
                    prep.opponent.platform
                ),
                body,
            )
        }
        other => {
            return Err(format!("Tipo de relatório não suportado: '{other}'."));
        }
    };

    let coverage_pct = if total_games > 0 {
        ((analyzed_games as f64 / total_games as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };

    let metadata = ReportMetadata {
        report_kind: kind.clone(),
        title: title.clone(),
        generated_at_iso: generated_at_iso.clone(),
        filters_summary: filters_summary.clone(),
        total_games_in_scope: total_games,
        analyzed_games_in_scope: analyzed_games,
        analysis_coverage_pct: coverage_pct,
        methodology: methodology.clone(),
        data_source: data_source.clone(),
        fair_play_notice:
            "Assistência estritamente restrita ao estudo offline e preparação prévia; o ChessForge não oferece sugestões durante partidas competitivas em andamento."
                .into(),
    };

    let full_md = format!(
        "# {title}\n\n\
         | Metadado | Valor |\n\
         |---|---|\n\
         | **Data de geração (UTC)** | `{generated_at_iso}` |\n\
         | **Filtros aplicados** | {filters_summary} |\n\
         | **Cobertura de análise** | {analyzed_games}/{total_games} partidas ({coverage_pct:.1}%) |\n\
         | **Metodologia** | {methodology} |\n\
         | **Fonte dos dados** | {data_source} |\n\
         | **Política de jogo limpo** | {} |\n\n\
         ---\n\n\
         {sections_md}",
        metadata.fair_play_notice
    );

    let (content, ext, mime_type) = match format {
        "json" => {
            let json_body = serde_json::to_string_pretty(&serde_json::json!({
                "metadata": &metadata,
                "markdownBody": &sections_md,
            }))
            .map_err(|e| format!("Falha ao serializar relatório JSON: {e}"))?;
            (json_body, "json", "application/json")
        }
        "html" => {
            let html_body = format!(
                "<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n<meta charset=\"utf-8\" />\n<title>{}</title>\n\
                 <style>body{{font-family:system-ui,sans-serif;max-width:860px;margin:2rem auto;padding:0 1rem;line-height:1.55;color:#111}}table{{border-collapse:collapse;width:100%;margin:1rem 0}}th,td{{border:1px solid #ccc;padding:.45rem .6rem;text-align:left}}pre{{white-space:pre-wrap;background:#f5f5f5;padding:1rem;border-radius:8px}}</style>\n\
                 </head>\n<body>\n<h1>{}</h1>\n\
                 <table>\
                 <tr><th>Data (UTC)</th><td>{}</td></tr>\
                 <tr><th>Filtros</th><td>{}</td></tr>\
                 <tr><th>Cobertura de análise</th><td>{}/{} ({:.1}%)</td></tr>\
                 <tr><th>Metodologia</th><td>{}</td></tr>\
                 <tr><th>Fonte dos dados</th><td>{}</td></tr>\
                 <tr><th>Uso permitido</th><td>{}</td></tr>\
                 </table>\n\
                 <pre>{}</pre>\n</body>\n</html>\n",
                escape_html(&title),
                escape_html(&title),
                escape_html(&generated_at_iso),
                escape_html(&filters_summary),
                analyzed_games,
                total_games,
                coverage_pct,
                escape_html(&methodology),
                escape_html(&data_source),
                escape_html(&metadata.fair_play_notice),
                escape_html(&sections_md)
            );
            (html_body, "html", "text/html")
        }
        _ => (full_md, "md", "text/markdown"),
    };

    Ok(GeneratedReport {
        metadata,
        format: format.to_owned(),
        suggested_filename: format!("chessforge-relatorio-{kind}-{date_slug}.{ext}"),
        mime_type: mime_type.to_owned(),
        content,
    })
}

pub fn save_report_to_file(
    db_path: &Path,
    req: ExportReportRequest,
    output_path: &Path,
) -> AppResult<GeneratedReport> {
    let report = generate_competitive_report(db_path, req)?;
    write_atomic_bytes(output_path, report.content.as_bytes(), None)?;
    Ok(report)
}
