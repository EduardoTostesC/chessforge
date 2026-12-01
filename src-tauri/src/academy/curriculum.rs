use cozy_chess::util::parse_uci_move;
use rusqlite::{params, TransactionBehavior};
use serde::Serialize;
use std::path::Path;

use crate::{
    analysis::pgn_parser::{move_to_san, move_to_standard_uci},
    engine::validate_fen,
    openings::book::repertoire_pos_key,
    persistence::{connect, db_error},
    AppResult,
};

use super::{classify_endgame_type, now_ms, EquivalentMove};

pub const ORIGINAL_ATTRIBUTION: &str = "ChessForge (Conteúdo Didático Original)";
pub const ORIGINAL_LICENSE: &str = "original_chessforge";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DidacticGuide {
    pub slug: String,
    pub pillar: String,
    pub title: String,
    pub summary: String,
    pub checklist: Vec<String>,
    pub attribution: String,
    pub license: String,
}

struct CurriculumSeed {
    slug: &'static str,
    title: &'static str,
    setup_fen: &'static str,
    setup_move_uci: &'static str,
    solution_uci: &'static [&'static str],
    equivalent_first_uci: &'static [(&'static str, &'static str)],
    category: &'static str,
    phase: &'static str,
    themes: &'static [&'static str],
    error_pattern: &'static str,
    difficulty_rating: i32,
    objective: &'static str,
    explanation: &'static str,
    hint_text: &'static str,
}

/// Exercícios didáticos autorais do ChessForge (100% originais, sem cópia de cursos comerciais)
/// para garantir funcionamento offline imediato nos laboratórios antes mesmo da importação Lichess CC0.
const ORIGINAL_SEEDS: &[CurriculumSeed] = &[
    CurriculumSeed {
        slug: "fork-knight-king-queen",
        title: "Garfo de cavalo sobre Rei e Dama",
        setup_fen: "5k2/4q3/8/2N5/8/8/5PPP/6K1 b - - 0 1",
        setup_move_uci: "e7d8",
        solution_uci: &["c5e6", "f8e7", "e6d8"],
        equivalent_first_uci: &[],
        category: "tactics",
        phase: "Middlegame",
        themes: &["fork", "knightFork", "crushing", "short"],
        error_pattern: "fork",
        difficulty_rating: 1150,
        objective: "Aplicar um garfo de cavalo com xeque para ganhar a dama adversária.",
        explanation: "Após 1...Dd8, o rei em f8 e a dama em d8 ficam simultaneamente vulneráveis à casa e6. O lance 1.Ce6+ aplica xeque e força o rei a sair, permitindo 2.Cxd8.",
        hint_text: "Procure uma casa de xeque com o cavalo que também ataque a dama em d8.",
    },
    CurriculumSeed {
        slug: "calculation-back-rank-deflection",
        title: "Cálculo sem mover peças: mate de corredor em 2 lances",
        setup_fen: "2r1r1k1/3Q1ppp/1q6/8/8/8/5PPP/4R1K1 b - - 0 1",
        setup_move_uci: "b6a5",
        solution_uci: &["d7e8", "c8e8", "e1e8"],
        equivalent_first_uci: &[("e1e8", "Txe8+ também força mate em 2 lances após Txe8 Dxe8#.")],
        category: "calculation",
        phase: "Middlegame",
        themes: &["mate", "mateIn2", "backRankMate", "sacrifice", "deflection"],
        error_pattern: "missed_mate",
        difficulty_rating: 1350,
        objective: "Calcular a sequência forçada de xeque-mate em 2 lances sem mover as peças no tabuleiro.",
        explanation: "As pretas jogaram 1...Da5 atacando a torre em e1, mas deixaram a oitava fileira sobrecarregada. Tanto 1.Dxe8+ Txe8 2.Txe8# quanto 1.Txe8+ Txe8 2.Dxe8# dão mate forçado.",
        hint_text: "Verifique a sobrecarga da torre em c8 na oitava fileira com um lance de captura forçada em e8.",
    },
    CurriculumSeed {
        slug: "endgame-pawn-opposition-key-square",
        title: "Final de peões: casas-chave e erro típico de afogamento",
        setup_fen: "4k3/8/4P3/3K4/8/8/8/8 b - - 0 1",
        setup_move_uci: "e8d8",
        solution_uci: &["d5d6", "d8e8", "e6e7", "e8f7", "d6d7"],
        equivalent_first_uci: &[],
        category: "endgame",
        phase: "Endgame",
        themes: &["endgame", "pawnEndgame", "opposition", "zugzwang"],
        error_pattern: "endgame_error",
        difficulty_rating: 1280,
        objective: "Evitar o afogamento imediato e conquistar a casa-chave para promover o peão.",
        explanation: "Avançar imediatamente 1.e7+? Re8 2.Re6 resulta em empate por afogamento. O método correto é avançar primeiro o rei com 1.Rd6! Re8 2.e7 Rf7 3.Rd7, controlando a casa de promoção e8.",
        hint_text: "Antes de empurrar o peão para a sétima fileira, avance o rei para controlar a casa de promoção.",
    },
    CurriculumSeed {
        slug: "endgame-rook-philidor-third-rank",
        title: "Final de torres: bloqueio defensivo de Philidor na 3ª fileira",
        setup_fen: "R7/8/8/8/3pk3/8/7r/4K3 b - - 0 1",
        setup_move_uci: "h2b2",
        solution_uci: &["a8a3"],
        equivalent_first_uci: &[],
        category: "endgame",
        phase: "Endgame",
        themes: &["endgame", "rookEndgame", "defensiveMove", "quietMove"],
        error_pattern: "endgame_error",
        difficulty_rating: 1520,
        objective: "Estabelecer a defesa de Philidor cortando o avanço do rei adversário pela 3ª fileira.",
        explanation: "Com 1.Ta3!, a torre impede que o rei preto ocupe a terceira fileira (e3/d3). Assim que as pretas avançarem o peão para d3, o rei perde abrigo e as brancas passam a dar xeques pela retaguarda.",
        hint_text: "Posicione a torre na terceira fileira para impedir a infiltração do rei preto.",
    },
    CurriculumSeed {
        slug: "defense-counter-trade-and-luft",
        title: "Defesa precisa: neutralizar ataque duplo na primeira fileira",
        setup_fen: "2r3k1/5pp1/7p/8/2q5/7P/1R1Q1PP1/6K1 b - - 0 1",
        setup_move_uci: "c4c1",
        solution_uci: &["d2c1", "c8c1", "g1h2"],
        equivalent_first_uci: &[],
        category: "defense",
        phase: "Middlegame",
        themes: &["defensiveMove", "backRankMate", "equality"],
        error_pattern: "inferior_defense",
        difficulty_rating: 1320,
        objective: "Neutralizar o xeque 1...Dc1+ sem perder a dama nem a torre em b2.",
        explanation: "Fugir com 1.Rh2? perde a dama em d2, e 1.Dd1? entrega a torre em b2. A única defesa correta é 1.Dxc1! Txc1+ 2.Rh2, aproveitando o respiro em h3 para manter igualdade material.",
        hint_text: "A casa h2 está disponível graças ao peão em h3 — avalie eliminar primeiro a peça atacante.",
    },
    CurriculumSeed {
        slug: "conversion-simplify-into-winning-pawn-endgame",
        title: "Conversão de vantagem: simplificar para final de peões ganho",
        setup_fen: "8/3rkp2/8/3RPP2/5K2/8/8/8 b - - 0 1",
        setup_move_uci: "d7d8",
        solution_uci: &["d5d8", "e7d8", "f4g5"],
        equivalent_first_uci: &[
            (
                "f5f6",
                "1.f6+ também preserva vantagem decisiva ao expulsar o rei preto da defesa.",
            ),
            (
                "f4e4",
                "1.Re4 mantém a tensão vencedora com dois peões passados ligados.",
            ),
        ],
        category: "advantage_conversion",
        phase: "Endgame",
        themes: &["advantageConversion", "simplification", "endgame", "passedPawn"],
        error_pattern: "advantage_conversion",
        difficulty_rating: 1400,
        objective: "Converter a vantagem de peões passados ligados eliminando o contrajogo de torres.",
        explanation: "Quando você possui vantagem material decisiva e peões passados ligados, eliminar a torre ativa do adversário com 1.Txd8! Rxd8 2.Rg5 remove qualquer chance prática de contrajogo e encaminha a vitória limpa.",
        hint_text: "Considere trocar as torres para entrar em um final de peões sem contrajogo adversário.",
    },
];

/// Conteúdo didático original do ChessForge em português brasileiro (autoria própria).
pub fn list_original_guides() -> Vec<DidacticGuide> {
    vec![
        DidacticGuide {
            slug: "guia-tatica-verificacao".into(),
            pillar: "tactics".into(),
            title: "Protocolo de 3 passos contra peças penduradas e táticas".into(),
            summary: "Rotina objetiva antes de executar cada lance em partidas rápidas e clássicas.".into(),
            checklist: vec![
                "1. Liste todos os xeques, capturas e ameaças diretas disponíveis para o adversário após o seu lance candidato.".into(),
                "2. Confirme se alguma peça própria ficou indefesa ou defendida por número insuficiente de peças.".into(),
                "3. Verifique alinhamentos geométricos (Rei-Dama, Rei-Torre e casas de garfo de cavalo) antes de soltar a peça.".into(),
            ],
            attribution: ORIGINAL_ATTRIBUTION.into(),
            license: ORIGINAL_LICENSE.into(),
        },
        DidacticGuide {
            slug: "guia-calculo-sem-mover".into(),
            pillar: "calculation".into(),
            title: "Cálculo limpo sem mover peças (árvore enxuta)".into(),
            summary: "Como visualizar sequências forçadas sem confundir a posição final no tabuleiro.".into(),
            checklist: vec![
                "1. Selecione no máximo 2 ou 3 lances candidatos iniciando pelos mais forçados (xeques, capturas, ameaças de mate).".into(),
                "2. Calcule primeiro a resposta mais resistente do adversário — nunca assuma que ele cooperará.".into(),
                "3. Reconstrua mentalmente onde ficaram as peças no fim da linha (peças que saíram, casas liberadas e defesas cortadas) antes de concluir.".into(),
            ],
            attribution: ORIGINAL_ATTRIBUTION.into(),
            license: ORIGINAL_LICENSE.into(),
        },
        DidacticGuide {
            slug: "guia-finais-essenciais".into(),
            pillar: "endgame".into(),
            title: "Princípios verificáveis de finais práticos".into(),
            summary: "Fundamentos que resolvem a maioria dos finais de peões, torres e peças menores.".into(),
            checklist: vec![
                "1. Ative o rei imediatamente: no final, o rei centralizado equivale em valor prático a uma peça menor.".into(),
                "2. Em finais de peões, identifique oposição e casas-chave antes de avançar o peão para a 6ª ou 7ª fileira.".into(),
                "3. Em finais de torres, mantenha a torre ativa (atrás do peão passado ou cortando o rei adversário) em vez de defesa passiva.".into(),
            ],
            attribution: ORIGINAL_ATTRIBUTION.into(),
            license: ORIGINAL_LICENSE.into(),
        },
        DidacticGuide {
            slug: "guia-defesa-e-conversao".into(),
            pillar: "middlegame".into(),
            title: "Conversão técnica e defesa tenaz sob pressão".into(),
            summary: "Critérios práticos para fechar partidas ganhas e resistir em posições inferiores.".into(),
            checklist: vec![
                "1. Em vantagem clara (+2,5 ou mais), priorize profilaxia: pergunte qual é a última fonte de contrajogo adversário e neutralize-a antes de atacar.".into(),
                "2. Simplifique apenas quando a troca melhorar seu controle ou encaminhar um final claramente ganho.".into(),
                "3. Em posição inferior defensável, procure trocas de peões (reduzindo potencial vencedor), ativação de peças e recursos de xeque perpétuo ou bloqueio.".into(),
            ],
            attribution: ORIGINAL_ATTRIBUTION.into(),
            license: ORIGINAL_LICENSE.into(),
        },
    ]
}

/// Garante de forma idempotente que o currículo didático original do ChessForge esteja
/// populado em `academy_exercises`, validando cada posição e lance com `cozy-chess`.
pub fn ensure_original_curriculum_seeded(path: &Path) -> AppResult<usize> {
    let mut conn = connect(path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();
    let mut inserted = 0usize;

    for seed in ORIGINAL_SEEDS {
        let external_key = format!("curriculum:{}", seed.slug);
        let mut board = validate_fen(seed.setup_fen)?;
        let setup_mv = parse_uci_move(&board, seed.setup_move_uci)
            .map_err(|_| format!("Setup UCI inválido no currículo: {}", seed.slug))?;
        if !board.is_legal(setup_mv) {
            return Err(format!("Setup ilegal no currículo: {}", seed.slug));
        }
        let setup_move_uci = move_to_standard_uci(&board, setup_mv);
        let setup_move_san = move_to_san(&board, setup_mv);
        board.play_unchecked(setup_mv);

        let prompt_fen = board.to_string();
        let pos_key = repertoire_pos_key(&board);
        let player_color = match board.side_to_move() {
            cozy_chess::Color::White => "white",
            cozy_chess::Color::Black => "black",
        };
        let endgame_type = classify_endgame_type(&board);

        // Valida alternativas equivalentes no tabuleiro da posição apresentada ao usuário.
        let mut equivalents = Vec::new();
        for (alt_uci, note) in seed.equivalent_first_uci {
            let alt_mv = parse_uci_move(&board, alt_uci)
                .map_err(|_| format!("Alternativa inválida no currículo: {}", seed.slug))?;
            if !board.is_legal(alt_mv) {
                return Err(format!("Alternativa ilegal no currículo: {}", seed.slug));
            }
            equivalents.push(EquivalentMove {
                move_uci: move_to_standard_uci(&board, alt_mv),
                move_san: move_to_san(&board, alt_mv),
                win_pct_diff: 0.0,
                note: (*note).to_owned(),
            });
        }

        // Valida toda a linha de solução.
        let mut replay = board.clone();
        let mut sol_uci = Vec::with_capacity(seed.solution_uci.len());
        let mut sol_san = Vec::with_capacity(seed.solution_uci.len());
        for raw_uci in seed.solution_uci {
            let mv = parse_uci_move(&replay, raw_uci)
                .map_err(|_| format!("Solução inválida no currículo: {}", seed.slug))?;
            if !replay.is_legal(mv) {
                return Err(format!("Solução ilegal no currículo: {}", seed.slug));
            }
            sol_uci.push(move_to_standard_uci(&replay, mv));
            sol_san.push(move_to_san(&replay, mv));
            replay.play_unchecked(mv);
        }

        let themes_json = serde_json::to_string(&seed.themes).unwrap_or_else(|_| "[]".into());
        let sol_uci_json = serde_json::to_string(&sol_uci).unwrap_or_else(|_| "[]".into());
        let sol_san_json = serde_json::to_string(&sol_san).unwrap_or_else(|_| "[]".into());
        let eq_json = serde_json::to_string(&equivalents).unwrap_or_else(|_| "[]".into());

        let changed = tx
            .execute(
                "INSERT OR IGNORE INTO academy_exercises (
                    external_key, source_kind, source_attribution, source_license, source_url,
                    title, prompt_fen, setup_fen, setup_move_uci, setup_move_san, pos_key,
                    player_color, solution_uci_json, solution_san_json, equivalent_first_moves_json,
                    category, phase, themes_json, error_pattern, endgame_type,
                    opening_eco, opening_tags, difficulty_rating, popularity,
                    pedagogical_score, priority_score, objective, explanation, hint_text,
                    created_at_ms, srs_due_at_ms
                 ) VALUES (
                    ?1, 'original_curriculum', ?2, ?3, '',
                    ?4, ?5, ?6, ?7, ?8, ?9,
                    ?10, ?11, ?12, ?13,
                    ?14, ?15, ?16, ?17, ?18,
                    '', '', ?19, 100,
                    92.0, 60.0, ?20, ?21, ?22,
                    ?23, ?23
                 )",
                params![
                    external_key,
                    ORIGINAL_ATTRIBUTION,
                    ORIGINAL_LICENSE,
                    seed.title,
                    prompt_fen,
                    seed.setup_fen,
                    setup_move_uci,
                    setup_move_san,
                    pos_key,
                    player_color,
                    sol_uci_json,
                    sol_san_json,
                    eq_json,
                    seed.category,
                    seed.phase,
                    themes_json,
                    seed.error_pattern,
                    endgame_type,
                    seed.difficulty_rating,
                    seed.objective,
                    seed.explanation,
                    seed.hint_text,
                    now,
                ],
            )
            .map_err(db_error)?;
        if changed > 0 {
            inserted += 1;
        }
    }

    tx.commit().map_err(db_error)?;
    Ok(inserted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_original_curriculum_seeds_are_legally_valid_with_cozy_chess() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("curriculum.sqlite3");
        let inserted = ensure_original_curriculum_seeded(&db).unwrap();
        assert_eq!(inserted, ORIGINAL_SEEDS.len());
        // Idempotente na segunda execução:
        let again = ensure_original_curriculum_seeded(&db).unwrap();
        assert_eq!(again, 0);
    }
}
