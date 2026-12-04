use cozy_chess::{util::parse_uci_move, Board, Color, Move, Piece};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{
    analysis::metrics::{score_for_player, MoveClassification, PlyEvaluation},
    engine::validate_fen,
};

use super::{
    features::{
        extract_clock_features, extract_position_features, piece_value_cp, GamePhase,
        PositionFeatures,
    },
    tactics::{detect_tactical_motifs, TacticalMotifKind},
};

/// Versão explícita do algoritmo de diagnóstico e priorização do Player Intelligence.
pub const INTEL_ALGO_VERSION: &str = "cf-intel-v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorPattern {
    OpeningError,
    HangingPiece,
    MaterialLoss,
    Fork,
    Pin,
    Skewer,
    DiscoveredAttack,
    MissedMate,
    UnansweredThreat,
    KingSafety,
    PawnStructure,
    PassedPawn,
    PieceActivity,
    UnfavorableTrade,
    AdvantageConversion,
    InferiorDefense,
    EndgameError,
    TimeManagement,
    ClockPressureError,
}

impl ErrorPattern {
    pub const ALL: [Self; 19] = [
        Self::OpeningError,
        Self::HangingPiece,
        Self::MaterialLoss,
        Self::Fork,
        Self::Pin,
        Self::Skewer,
        Self::DiscoveredAttack,
        Self::MissedMate,
        Self::UnansweredThreat,
        Self::KingSafety,
        Self::PawnStructure,
        Self::PassedPawn,
        Self::PieceActivity,
        Self::UnfavorableTrade,
        Self::AdvantageConversion,
        Self::InferiorDefense,
        Self::EndgameError,
        Self::TimeManagement,
        Self::ClockPressureError,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpeningError => "opening_error",
            Self::HangingPiece => "hanging_piece",
            Self::MaterialLoss => "material_loss",
            Self::Fork => "fork",
            Self::Pin => "pin",
            Self::Skewer => "skewer",
            Self::DiscoveredAttack => "discovered_attack",
            Self::MissedMate => "missed_mate",
            Self::UnansweredThreat => "unanswered_threat",
            Self::KingSafety => "king_safety",
            Self::PawnStructure => "pawn_structure",
            Self::PassedPawn => "passed_pawn",
            Self::PieceActivity => "piece_activity",
            Self::UnfavorableTrade => "unfavorable_trade",
            Self::AdvantageConversion => "advantage_conversion",
            Self::InferiorDefense => "inferior_defense",
            Self::EndgameError => "endgame_error",
            Self::TimeManagement => "time_management",
            Self::ClockPressureError => "clock_pressure_error",
        }
    }

    pub fn from_db(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == value)
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Self::OpeningError => "Erros de abertura",
            Self::HangingPiece => "Peças penduradas",
            Self::MaterialLoss => "Material perdido",
            Self::Fork => "Garfos (permitidos ou perdidos)",
            Self::Pin => "Cravadas",
            Self::Skewer => "Espetos",
            Self::DiscoveredAttack => "Ataques descobertos",
            Self::MissedMate => "Mates perdidos ou permitidos",
            Self::UnansweredThreat => "Ameaças adversárias não respondidas",
            Self::KingSafety => "Segurança do rei",
            Self::PawnStructure => "Estrutura de peões",
            Self::PassedPawn => "Peões passados",
            Self::PieceActivity => "Atividade das peças",
            Self::UnfavorableTrade => "Trocas desfavoráveis",
            Self::AdvantageConversion => "Conversão de vantagem",
            Self::InferiorDefense => "Defesa de posições inferiores",
            Self::EndgameError => "Finais de partida",
            Self::TimeManagement => "Gestão de tempo",
            Self::ClockPressureError => "Erros sob pressão do relógio",
        }
    }

    pub fn action_hint_pt(self) -> &'static str {
        match self {
            Self::OpeningError => "Revise as posições de saída da abertura onde surgiram perdas precoces e consolide ideias de desenvolvimento.",
            Self::HangingPiece => "Antes de confirmar o lance, execute a checagem sistemática de peças soltas e casas atacadas pelo adversário.",
            Self::MaterialLoss => "Calcule a sequência de capturas e recapturas completas antes de entrar em complicações táticas.",
            Self::Fork => "Verifique saltos de cavalo e lances duplos de dama/peão que atacam rei ou peças indefesas simultaneamente.",
            Self::Pin => "Cheque alinhamentos em colunas, fileiras e diagonais contra seu rei ou dama antes de mover peças de suporte.",
            Self::Skewer => "Evite alinhar rei, dama e torres em linhas abertas sujeitas a bispos ou torres adversárias.",
            Self::DiscoveredAttack => "Inspecione deslizantes ocultos atrás de peças adversárias que podem desocupar uma linha com xeque ou ataque.",
            Self::MissedMate => "Em posições de ataque ou defesa crítica do rei, calcule primeiro todos os xeques forçados disponíveis.",
            Self::UnansweredThreat => "Identifique a ameaça imediata do último lance adversário antes de executar seu próprio plano.",
            Self::KingSafety => "Priorize roque, preservação do escudo de peões e controle de colunas abertas próximas ao rei.",
            Self::PawnStructure => "Avalie fraquezas permanentes (peões dobrados ou isolados) antes de aceitar rupturas ou capturas estruturais.",
            Self::PassedPawn => "Bloqueie peões passados adversários imediatamente e apoie o avanço dos seus próprios peões passados.",
            Self::PieceActivity => "Compare a mobilidade das peças na linha jogada com a alternativa ativa sugerida pela engine.",
            Self::UnfavorableTrade => "Avalie quem se beneficia da simplificação (estrutura, atividade e final resultante) antes de trocar peças.",
            Self::AdvantageConversion => "Com vantagem decisiva, neutralize contra-jogo adversário e simplifique apenas quando mantiver o controle.",
            Self::InferiorDefense => "Em posições inferiores, busque recursos práticos de defesa ativa e evite concessões imediatas de material ou mate.",
            Self::EndgameError => "Revise atividade do rei, oposição e cálculo exato de corridas de peões nos finais recorrentes.",
            Self::TimeManagement => "Equilibre o tempo gasto em lances críticos evitando tanto decisões precipitadas com relógio cheio quanto gastos excessivos sem cálculo conclusivo.",
            Self::ClockPressureError => "Reduza a frequência de apuros de tempo otimizando o ritmo nas fases anteriores e treinando decisões rápidas seguras.",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ClassifiedTag {
    pub pattern: ErrorPattern,
    pub confidence: f64,
    pub evidence: String,
}

#[derive(Clone, Debug)]
pub struct ClassifiedPly {
    pub ply: usize,
    pub side: String,
    pub phase: GamePhase,
    pub under_time_pressure: bool,
    pub opportunities: Vec<ErrorPattern>,
    pub tags: Vec<ClassifiedTag>,
}

/// Classifica um lance analisado com múltiplos rótulos verificáveis (quando sustentados por evidência),
/// registrando também quais oportunidades relevantes existiam na posição para o cálculo de
/// "erros por oportunidade relevante".
pub fn classify_ply_diagnostics(
    mv: &PlyEvaluation,
    next_ply_refutation_pv: &[String],
    initial_time_sec: Option<i64>,
    increment_sec: Option<i64>,
) -> Option<ClassifiedPly> {
    if !mv.budget_comparable || mv.classification == MoveClassification::Incomplete {
        return None;
    }

    let board_before = validate_fen(&mv.fen_before).ok()?;
    let board_after = validate_fen(&mv.fen_after).ok()?;
    let mover = if mv.side == "white" {
        Color::White
    } else {
        Color::Black
    };
    let opponent = !mover;

    let features_before = extract_position_features(&board_before, mv.ply);
    let features_after = extract_position_features(&board_after, mv.ply);
    let clock = extract_clock_features(
        mv.clock_sec,
        mv.time_spent_sec,
        initial_time_sec,
        increment_sec,
    );

    let win_before = mv.win_pct_before.unwrap_or(50.0);
    let win_loss = mv.win_pct_loss.unwrap_or(0.0);
    let cpl = mv.cpl.unwrap_or(0.0);

    let score_before_mover = mv
        .eval_before
        .as_ref()
        .map(|s| score_for_player(s.white_score, mover == Color::White));
    let score_after_mover = mv
        .eval_after
        .as_ref()
        .map(|s| score_for_player(s.white_score, mover == Color::White));

    let played_move = parse_uci_move(&board_before, &mv.move_uci).ok();
    let is_trade_capture = is_equal_piece_trade(&board_before, played_move);

    // Mapeia oportunidades relevantes objetivas presentes nesta posição.
    let mut opportunities = Vec::new();
    if features_before.phase == GamePhase::Opening {
        opportunities.push(ErrorPattern::OpeningError);
    }
    if features_before.phase == GamePhase::Endgame {
        opportunities.push(ErrorPattern::EndgameError);
    }
    if !features_before.side(mover).hanging_pieces.is_empty()
        || features_before.side(mover).king_safety.in_check
    {
        opportunities.push(ErrorPattern::UnansweredThreat);
    }
    if win_before >= 75.0 {
        opportunities.push(ErrorPattern::AdvantageConversion);
    }
    if (5.0..=30.0).contains(&win_before) {
        opportunities.push(ErrorPattern::InferiorDefense);
    }
    if clock.under_time_pressure {
        opportunities.push(ErrorPattern::ClockPressureError);
    }
    if clock.has_clock {
        opportunities.push(ErrorPattern::TimeManagement);
    }
    if !features_before.white.pawn_structure.passed_pawns.is_empty()
        || !features_before.black.pawn_structure.passed_pawns.is_empty()
    {
        opportunities.push(ErrorPattern::PassedPawn);
    }
    if is_trade_capture {
        opportunities.push(ErrorPattern::UnfavorableTrade);
    }
    if features_before.side(mover).king_safety.king_ring_attackers >= 2
        || features_before.side(mover).king_safety.open_files_near_king >= 2
    {
        opportunities.push(ErrorPattern::KingSafety);
    }

    // Somente lances com erro real (Imprecisão, Erro ou Capivarada) recebem rótulos de erro.
    let is_error = matches!(
        mv.classification,
        MoveClassification::Inaccuracy | MoveClassification::Mistake | MoveClassification::Blunder
    );
    if !is_error {
        return Some(ClassifiedPly {
            ply: mv.ply,
            side: mv.side.clone(),
            phase: features_before.phase,
            under_time_pressure: clock.under_time_pressure,
            opportunities,
            tags: Vec::new(),
        });
    }

    let best_alt_pv: Vec<String> = mv
        .alternatives
        .first()
        .map(|a| a.pv_uci.clone())
        .unwrap_or_default();

    let mut tag_map: BTreeMap<ErrorPattern, ClassifiedTag> = BTreeMap::new();
    let mut add_tag = |pattern: ErrorPattern, confidence: f64, evidence: String| {
        let clamped_conf = confidence.clamp(0.4, 0.99);
        tag_map
            .entry(pattern)
            .and_modify(|existing| {
                if clamped_conf > existing.confidence {
                    existing.confidence = clamped_conf;
                    existing.evidence = evidence.clone();
                }
            })
            .or_insert(ClassifiedTag {
                pattern,
                confidence: clamped_conf,
                evidence,
            });
    };

    // 1. Motivos táticos verificáveis (`tactics.rs`).
    let tactical = detect_tactical_motifs(
        &board_before,
        &board_after,
        mover,
        &features_before,
        &features_after,
        score_before_mover,
        score_after_mover,
        next_ply_refutation_pv,
        &best_alt_pv,
    );
    for motif in tactical {
        let pat = match motif.kind {
            TacticalMotifKind::HangingPiece => ErrorPattern::HangingPiece,
            TacticalMotifKind::MaterialLoss => ErrorPattern::MaterialLoss,
            TacticalMotifKind::Fork => ErrorPattern::Fork,
            TacticalMotifKind::Pin => ErrorPattern::Pin,
            TacticalMotifKind::Skewer => ErrorPattern::Skewer,
            TacticalMotifKind::DiscoveredAttack => ErrorPattern::DiscoveredAttack,
            TacticalMotifKind::MissedMate => ErrorPattern::MissedMate,
            TacticalMotifKind::UnansweredThreat => ErrorPattern::UnansweredThreat,
        };
        add_tag(pat, motif.confidence, motif.evidence);
    }

    // 2. Fase: Erro de abertura e Erro de final.
    if features_before.phase == GamePhase::Opening && (win_loss >= 7.0 || cpl >= 90.0) {
        add_tag(
            ErrorPattern::OpeningError,
            if win_loss >= 12.0 { 0.88 } else { 0.76 },
            format!(
                "Erro na abertura no lance {} (perda de {:.1}% de probabilidade esperada).",
                mv.move_san, win_loss
            ),
        );
    }
    if features_before.phase == GamePhase::Endgame {
        add_tag(
            ErrorPattern::EndgameError,
            if win_loss >= 10.0 { 0.90 } else { 0.80 },
            format!(
                "Imprecisão/erro em final de partida no lance {} (ΔW {:.1}%).",
                mv.move_san, win_loss
            ),
        );
    }

    // 3. Segurança do rei.
    let ks_before = &features_before.side(mover).king_safety;
    let ks_after = &features_after.side(mover).king_safety;
    if ks_after.pawn_shield_count < ks_before.pawn_shield_count
        || ks_after.open_files_near_king > ks_before.open_files_near_king
        || ks_after.king_ring_attackers > ks_before.king_ring_attackers
            && ks_after.king_ring_attackers >= 2
        || (!ks_after.is_castled_wing
            && features_before.phase == GamePhase::Middlegame
            && ks_after.king_ring_attackers >= 2
            && win_loss >= 10.0)
    {
        add_tag(
            ErrorPattern::KingSafety,
            if ks_after.pawn_shield_count < ks_before.pawn_shield_count {
                0.86
            } else {
                0.76
            },
            format!(
                "Exposição do rei (escudo {} → {}, atacantes no anel do rei: {}).",
                ks_before.pawn_shield_count,
                ks_after.pawn_shield_count,
                ks_after.king_ring_attackers
            ),
        );
    }

    // 4. Estrutura de peões.
    let ps_before = &features_before.side(mover).pawn_structure;
    let ps_after = &features_after.side(mover).pawn_structure;
    if ps_after.doubled_pawns > ps_before.doubled_pawns
        || ps_after.isolated_pawns > ps_before.isolated_pawns
    {
        add_tag(
            ErrorPattern::PawnStructure,
            0.78,
            format!(
                "Deterioração estrutural de peões (dobrados {} → {}, isolados {} → {}).",
                ps_before.doubled_pawns,
                ps_after.doubled_pawns,
                ps_before.isolated_pawns,
                ps_after.isolated_pawns
            ),
        );
    }

    // 5. Peões passados (criação de peão passado adversário ou perda de controle sobre peões passados).
    let opp_passed_before = features_before
        .side(opponent)
        .pawn_structure
        .passed_pawns
        .len();
    let opp_passed_after = features_after
        .side(opponent)
        .pawn_structure
        .passed_pawns
        .len();
    let own_passed_before = ps_before.passed_pawns.len();
    let own_passed_after = ps_after.passed_pawns.len();
    if opp_passed_after > opp_passed_before
        || (opp_passed_before > 0 && win_loss >= 8.0)
        || (own_passed_before > own_passed_after && win_loss >= 8.0)
    {
        add_tag(
            ErrorPattern::PassedPawn,
            if opp_passed_after > opp_passed_before {
                0.85
            } else {
                0.72
            },
            format!(
                "Impacto direto em peões passados (próprios {} → {}, adversários {} → {}).",
                own_passed_before, own_passed_after, opp_passed_before, opp_passed_after
            ),
        );
    }

    // 6. Trocas desfavoráveis (captura de peça de valor equivalente que piora significativamente a avaliação).
    if is_trade_capture && win_loss >= 7.0 {
        add_tag(
            ErrorPattern::UnfavorableTrade,
            0.82,
            format!(
                "Troca em {} reduziu a probabilidade esperada em {:.1}% (alternativa melhor disponível).",
                mv.move_san, win_loss
            ),
        );
    }

    // 7. Atividade das peças (queda acentuada de mobilidade própria ou falta de desenvolvimento com alternativa ativa).
    let mob_before = features_before.side(mover).activity.pseudo_mobility;
    let mob_after = features_after.side(mover).activity.pseudo_mobility;
    if mob_after + 4 <= mob_before
        || (features_before.side(mover).activity.undeveloped_minors >= 2
            && features_after.side(mover).activity.undeveloped_minors
                >= features_before.side(mover).activity.undeveloped_minors
            && win_loss >= 8.0)
    {
        add_tag(
            ErrorPattern::PieceActivity,
            0.72,
            format!(
                "Redução de atividade/mobilidade das peças (mobilidade {} → {}, menores por desenvolver: {}).",
                mob_before, mob_after, features_after.side(mover).activity.undeveloped_minors
            ),
        );
    }

    // 8. Conversão de vantagem (estava claramente ganho e desperdiçou parte relevante da vantagem).
    if win_before >= 75.0 && win_loss >= 10.0 {
        add_tag(
            ErrorPattern::AdvantageConversion,
            if win_loss >= 18.0 { 0.92 } else { 0.84 },
            format!(
                "Erro na conversão de posição vantajosa (probabilidade caiu de {:.1}% para {:.1}%).",
                win_before,
                mv.win_pct_after.unwrap_or(0.0)
            ),
        );
    }

    // 9. Defesa de posições inferiores (posição inferior ainda jogável que colapsa com erro).
    if (5.0..=30.0).contains(&win_before) && win_loss >= 8.0 {
        add_tag(
            ErrorPattern::InferiorDefense,
            0.84,
            format!(
                "Erro defensivo em posição inferior (probabilidade caiu de {:.1}% para {:.1}%).",
                win_before,
                mv.win_pct_after.unwrap_or(0.0)
            ),
        );
    }

    // 10. Relógio: Pressão de tempo e Gestão de tempo (apenas quando há `[%clk]` real).
    if clock.under_time_pressure {
        add_tag(
            ErrorPattern::ClockPressureError,
            0.94,
            format!(
                "Erro cometido com apenas {:.0}s restantes no relógio.",
                clock.clock_sec.unwrap_or(0.0)
            ),
        );
    }
    if matches!(
        mv.classification,
        MoveClassification::Mistake | MoveClassification::Blunder
    ) && (clock.rushed_move || clock.long_think)
    {
        let ev = if clock.rushed_move {
            format!(
                "Lance crítico jogado em {:.1}s com {:.0}s disponíveis no relógio.",
                clock.time_spent_sec.unwrap_or(0.0),
                clock.clock_sec.unwrap_or(0.0)
            )
        } else {
            format!(
                "Consumo elevado de {:.0}s seguido de perda de {:.1}% de probabilidade esperada.",
                clock.time_spent_sec.unwrap_or(0.0),
                win_loss
            )
        };
        add_tag(ErrorPattern::TimeManagement, 0.85, ev);
    }

    Some(ClassifiedPly {
        ply: mv.ply,
        side: mv.side.clone(),
        phase: features_before.phase,
        under_time_pressure: clock.under_time_pressure,
        opportunities,
        tags: tag_map.into_values().collect(),
    })
}

fn is_equal_piece_trade(board_before: &Board, mv: Option<Move>) -> bool {
    let Some(mv) = mv else {
        return false;
    };
    let (Some(mover_piece), Some(captured_piece)) =
        (board_before.piece_on(mv.from), board_before.piece_on(mv.to))
    else {
        return false;
    };
    if mover_piece == Piece::Pawn || captured_piece == Piece::Pawn {
        return false;
    }
    (piece_value_cp(mover_piece) - piece_value_cp(captured_piece)).abs() <= 30
}

/// Resumo de oportunidades por padrão para uma partida/lado.
pub fn count_opportunities_by_pattern(
    classified: &[ClassifiedPly],
    side: &str,
) -> BTreeMap<String, u32> {
    let mut map: BTreeMap<String, u32> = BTreeMap::new();
    for item in classified.iter().filter(|c| c.side == side) {
        for pat in &item.opportunities {
            *map.entry(pat.as_str().to_owned()).or_insert(0) += 1;
        }
    }
    map
}

pub fn count_phase_moves(classified: &[ClassifiedPly], side: &str) -> BTreeMap<GamePhase, u32> {
    let mut map = BTreeMap::new();
    for item in classified.iter().filter(|c| c.side == side) {
        *map.entry(item.phase).or_insert(0) += 1;
    }
    map
}

pub fn has_meaningful_features(f: &PositionFeatures) -> bool {
    f.white.total_material_cp >= 0 && f.black.total_material_cp >= 0
}
