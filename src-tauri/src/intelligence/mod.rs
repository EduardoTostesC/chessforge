pub mod aggregator;
pub mod classifier;
pub mod features;
pub mod indexer;
pub mod recommender;
pub mod tactics;

use std::path::Path;

use crate::AppResult;

use self::{
    aggregator::{aggregate_player_intelligence, IntelligenceQuery},
    recommender::{build_recommendations, PlayerIntelligenceReport},
};

/// Constrói o relatório completo do ChessForge Player Intelligence para o recorte solicitado,
/// indexando automaticamente partidas analisadas pendentes e retornando métricas, tendências,
/// prioridades explicáveis, pontos fortes e evidências clicáveis.
pub fn generate_report(
    path: &Path,
    query: &IntelligenceQuery,
) -> AppResult<PlayerIntelligenceReport> {
    let aggregated = aggregate_player_intelligence(path, query)?;
    Ok(build_recommendations(aggregated, query))
}
