use cozy_chess::{util::parse_uci_move, Color};

use crate::{
    analysis::pgn_parser::{move_to_san, move_to_standard_uci},
    engine::validate_fen,
    syzygy::canonical_material_signature,
    AppResult,
};

use super::schema::{
    EndgameDemoStep, EndgameExerciseItem, EndgameInteractiveCheckpoint, EndgameReferenceNote,
    EndgameStudyModeDescriptor,
};

pub struct DemoMoveSpec {
    pub uci: &'static str,
    pub comment: &'static str,
}

pub struct CheckpointSpec {
    pub title: &'static str,
    pub question: &'static str,
    pub options: &'static [&'static str],
    pub correct_index: usize,
    pub explanation: &'static str,
}

pub struct ExerciseSpec {
    pub suffix: &'static str,
    pub title: &'static str,
    pub fen: &'static str,
    pub goal: &'static str, // "win" | "draw" | "mate" | "find_best"
    pub primary_uci: &'static str,
    pub equivalent_ucis: &'static [&'static str],
    pub hint: &'static str,
    pub explanation: &'static str,
}

pub struct EndgameModuleSpec {
    pub slug: &'static str,
    pub title: &'static str,
    pub level: &'static str, // "basic" | "intermediate" | "advanced" | "specialist"
    pub category: &'static str,
    pub goal: &'static str, // "win" | "draw" | "mate" | "find_best"
    pub start_fen: &'static str,
    pub summary: &'static str,
    pub theory_explanation: &'static str,
    pub key_principles: &'static [&'static str],
    pub technique_checklist: &'static [&'static str],
    pub common_mistakes: &'static [&'static str],
    pub demo_moves: &'static [DemoMoveSpec],
    pub checkpoint: CheckpointSpec,
    pub exercises: &'static [ExerciseSpec],
}

pub fn level_label_pt(level: &str) -> &'static str {
    match level {
        "basic" => "Nível Básico",
        "intermediate" => "Fundamental e Intermediário",
        "advanced" => "Avançado e Competitivo",
        "specialist" => "Especialista",
        _ => "Finais",
    }
}

pub fn goal_label_pt(goal: &str) -> &'static str {
    match goal {
        "mate" => "Dar xeque-mate",
        "win" => "Converter vitória teórica",
        "draw" => "Defender e preservar empate",
        _ => "Encontrar o melhor lance técnico",
    }
}

pub fn endgame_references() -> Vec<EndgameReferenceNote> {
    vec![
        EndgameReferenceNote {
            title: "100 Endgames You Must Know".into(),
            author: "Jesús de la Villa".into(),
            note: "Referência pedagógica para curadoria de temas práticos essenciais; explicações e exercícios 100% originais do ChessForge.".into(),
        },
        EndgameReferenceNote {
            title: "Silman's Complete Endgame Course".into(),
            author: "Jeremy Silman".into(),
            note: "Referência metodológica para progressão didática por níveis; nenhuma seleção ou comentário protegido foi reproduzido.".into(),
        },
        EndgameReferenceNote {
            title: "Dvoretsky's Endgame Manual".into(),
            author: "Mark Dvoretsky".into(),
            note: "Referência técnica para conceitos de casas correspondentes, defesa de lado curto e precisão competitiva.".into(),
        },
        EndgameReferenceNote {
            title: "Chess Fundamentals".into(),
            author: "José Raúl Capablanca".into(),
            note: "Referência clássica sobre técnica simples de finais elementares e atividade de rei.".into(),
        },
        EndgameReferenceNote {
            title: "Endgame Strategy".into(),
            author: "Mikhail Shereshevsky".into(),
            note: "Referência conceitual sobre o princípio das duas fraquezas, não ter pressa e centralização do rei.".into(),
        },
    ]
}

pub fn all_study_modes() -> Vec<EndgameStudyModeDescriptor> {
    vec![
        EndgameStudyModeDescriptor {
            id: "demo_lesson".into(),
            label: "Lição demonstrativa".into(),
            description: "Navegue lance a lance pela técnica clássica verificada no tabuleiro.".into(),
        },
        EndgameStudyModeDescriptor {
            id: "interactive_explanation".into(),
            label: "Explicação interativa".into(),
            description: "Checkpoints conceituais para reconhecer casas-chave, planos e ideias defensivas.".into(),
        },
        EndgameStudyModeDescriptor {
            id: "move_choice".into(),
            label: "Exercício de escolha de lance".into(),
            description: "Encontre qualquer lance que preserve corretamente o resultado exigido (Syzygy/oráculo/múltiplas soluções).".into(),
        },
        EndgameStudyModeDescriptor {
            id: "vs_engine".into(),
            label: "Prática completa contra engine".into(),
            description: "Jogue a posição final do início ao desfecho contra Stockfish local ou oponente de finais embutido.".into(),
        },
        EndgameStudyModeDescriptor {
            id: "no_hints_exam".into(),
            label: "Avaliação sem dicas".into(),
            description: "Prova prática com dicas bloqueadas para comprovar domínio técnico real.".into(),
        },
        EndgameStudyModeDescriptor {
            id: "defense_inferior".into(),
            label: "Defesa de posições inferiores".into(),
            description: "Treine Philidor, Vancura, lado curto, fortalezas e empates teóricos sob pressão.".into(),
        },
        EndgameStudyModeDescriptor {
            id: "convert_winning".into(),
            label: "Conversão de posições ganhas".into(),
            description: "Pratique converter vantagens sem cair em afogamento nem na regra dos 50 lances.".into(),
        },
        EndgameStudyModeDescriptor {
            id: "timed_training".into(),
            label: "Treinamento cronometrado".into(),
            description: "Desenvolva precisão competitiva com limite de tempo e medição por exercício.".into(),
        },
        EndgameStudyModeDescriptor {
            id: "spaced_repetition".into(),
            label: "Revisão espaçada (FSRS-5)".into(),
            description: "Revise posições de finais vencidas no agendador FSRS-5 para retenção duradoura.".into(),
        },
        EndgameStudyModeDescriptor {
            id: "own_games_endgames".into(),
            label: "Finais das próprias partidas".into(),
            description: "Treine finais reais extraídos automaticamente dos seus jogos analisados.".into(),
        },
    ]
}

pub fn all_endgame_modules() -> &'static [EndgameModuleSpec] {
    &MODULES
}

pub fn find_endgame_module(slug: &str) -> Option<&'static EndgameModuleSpec> {
    let needle = slug.trim().to_ascii_lowercase();
    MODULES.iter().find(|m| m.slug == needle)
}

pub fn build_verified_demo_steps(spec: &EndgameModuleSpec) -> AppResult<Vec<EndgameDemoStep>> {
    let mut board = validate_fen(spec.start_fen)
        .map_err(|e| format!("FEN inicial inválida no módulo '{}': {e}", spec.slug))?;
    let mut steps = Vec::with_capacity(spec.demo_moves.len());

    for (idx, dm) in spec.demo_moves.iter().enumerate() {
        let mv = parse_uci_move(&board, dm.uci).map_err(|_| {
            format!(
                "Lance demo '{}' inválido no módulo '{}' (passo {}).",
                dm.uci,
                spec.slug,
                idx + 1
            )
        })?;
        if !board.is_legal(mv) {
            return Err(format!(
                "Lance demo '{}' ilegal no módulo '{}' (passo {}).",
                dm.uci,
                spec.slug,
                idx + 1
            ));
        }
        let san = move_to_san(&board, mv);
        let std_uci = move_to_standard_uci(&board, mv);
        board.play_unchecked(mv);
        steps.push(EndgameDemoStep {
            ply: idx + 1,
            move_uci: std_uci,
            move_san: san,
            fen_after: board.to_string(),
            comment: dm.comment.to_owned(),
        });
    }
    Ok(steps)
}

pub fn build_verified_exercises(spec: &EndgameModuleSpec) -> AppResult<Vec<EndgameExerciseItem>> {
    let mut out = Vec::with_capacity(spec.exercises.len());
    for ex in spec.exercises {
        let board = validate_fen(ex.fen).map_err(|e| {
            format!(
                "FEN inválida no exercício '{}-{}': {e}",
                spec.slug, ex.suffix
            )
        })?;
        let primary_mv = parse_uci_move(&board, ex.primary_uci).map_err(|_| {
            format!(
                "Lance primário '{}' inválido no exercício '{}-{}'.",
                ex.primary_uci, spec.slug, ex.suffix
            )
        })?;
        if !board.is_legal(primary_mv) {
            return Err(format!(
                "Lance primário '{}' ilegal no exercício '{}-{}'.",
                ex.primary_uci, spec.slug, ex.suffix
            ));
        }
        let primary_san = move_to_san(&board, primary_mv);
        let primary_std = move_to_standard_uci(&board, primary_mv);

        let mut eq_std = Vec::new();
        for eq in ex.equivalent_ucis {
            let emv = parse_uci_move(&board, eq).map_err(|_| {
                format!(
                    "Alternativa equivalente '{}' inválida em '{}-{}'.",
                    eq, spec.slug, ex.suffix
                )
            })?;
            if !board.is_legal(emv) {
                return Err(format!(
                    "Alternativa equivalente '{}' ilegal em '{}-{}'.",
                    eq, spec.slug, ex.suffix
                ));
            }
            eq_std.push(move_to_standard_uci(&board, emv));
        }

        let (material_signature, piece_count) = canonical_material_signature(&board);
        let side_to_move = if board.side_to_move() == Color::White {
            "white"
        } else {
            "black"
        };

        out.push(EndgameExerciseItem {
            exercise_key: format!("{}-{}", spec.slug, ex.suffix),
            module_slug: spec.slug.to_owned(),
            title: ex.title.to_owned(),
            fen: ex.fen.to_owned(),
            side_to_move: side_to_move.to_owned(),
            goal: ex.goal.to_owned(),
            goal_label: goal_label_pt(ex.goal).to_owned(),
            primary_move_uci: primary_std,
            primary_move_san: primary_san,
            equivalent_moves_uci: eq_std,
            material_signature,
            piece_count,
            hint: ex.hint.to_owned(),
            explanation: ex.explanation.to_owned(),
            source_kind: "curated_academy".into(),
            source_game_id: None,
            source_ply: None,
        });
    }
    Ok(out)
}

pub fn build_interactive_checkpoints(
    spec: &EndgameModuleSpec,
) -> Vec<EndgameInteractiveCheckpoint> {
    vec![EndgameInteractiveCheckpoint {
        id: format!("{}-cp-1", spec.slug),
        title: spec.checkpoint.title.to_owned(),
        fen: spec.start_fen.to_owned(),
        question: spec.checkpoint.question.to_owned(),
        options: spec
            .checkpoint
            .options
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        correct_index: spec.checkpoint.correct_index,
        explanation: spec.checkpoint.explanation.to_owned(),
    }]
}

// ============================================================================
// CATÁLOGO COMPLETO DOS 40 MÓDULOS OBRIGATÓRIOS (8 + 12 + 14 + 6 = 40)
// ============================================================================

static MODULES: [EndgameModuleSpec; 40] = [
    // ========================================================================
    // NÍVEL BÁSICO (8 MÓDULOS)
    // ========================================================================
    EndgameModuleSpec {
        slug: "kq_vs_k",
        title: "Mate de rei e dama",
        level: "basic",
        category: "Mates elementares",
        goal: "mate",
        start_fen: "6k1/8/6K1/8/8/8/8/Q7 w - - 0 1",
        summary: "Técnica da caixa com a dama, aproximação do rei e conclusão em mate sem risco de afogamento.",
        theory_explanation: "No final de Rei e Dama contra Rei, a dama restringe progressivamente o rei inimigo a uma borda usando distância de salto de cavalo ou corte de fileira, enquanto o próprio rei se aproxima para apoiar o mate na casa de contato ou na borda.",
        key_principles: &[
            "Use a dama para encolher a caixa do rei adversário sem dar xeques desnecessários.",
            "Quando o rei inimigo estiver na borda, congele-o nessa fileira ou coluna e traga o seu rei.",
            "Sempre deixe pelo menos duas casas livres ao rei inimigo até o lance do mate.",
        ],
        technique_checklist: &[
            "Verificar se o próximo lance da dama não afoga o rei adversário.",
            "Alinhar os reis em oposição ou proximidade para dar mate apoiado.",
        ],
        common_mistakes: &[
            "Colocar a dama em distância de cavalo quando o rei já está no canto (afogamento imediato!).",
            "Dar uma sequência interminável de xeques sem aproximar o próprio rei.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "a1a8",
                comment: "1.Da8# conclui imediatamente o mate na 8ª fileira com o Rei branco cortando f7, g7 e h7.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Regra de ouro do mate de Dama",
            question: "Depois que o rei adversário é empurrado para a 8ª fileira, qual é o erro mais comum que transforma vitória em empate?",
            options: &[
                "Aproximar o próprio rei pela diagonal",
                "Restringir demais a última casa livre e causar afogamento",
                "Dar mate na 8ª fileira apoiado pelo rei",
            ],
            correct_index: 1,
            explanation: "A Dama controla muitas casas simultaneamente; sem checar casas de fuga, é fácil afogar o rei confinado no canto.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "mate1",
                title: "Mate na borda com Dama e Rei",
                fen: "6k1/8/6K1/8/8/8/8/Q7 w - - 0 1",
                goal: "mate",
                primary_uci: "a1a8",
                equivalent_ucis: &["a1g7"],
                hint: "O Rei em g6 cobre f7, g7 e h7. Dê mate na 8ª fileira ou na casa de contato g7.",
                explanation: "Tanto Da8# quanto Dg7# aplicam xeque-mate imediato; ambos são aceitos como soluções equivalentes.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "kr_vs_k",
        title: "Mate de rei e torre",
        level: "basic",
        category: "Mates elementares",
        goal: "mate",
        start_fen: "4k3/8/4K3/8/8/8/8/R7 w - - 0 1",
        summary: "Corte de fileira, lance de espera para conquistar oposição e mate preciso com Torre e Rei.",
        theory_explanation: "Diferente da dama, a torre não afoga facilmente, mas precisa da coordenação exata com o rei. O método clássico corta o rei adversário numa fileira, aproxima o rei atacante e usa um lance de espera da torre para forçar a oposição e empurrar o rei para a borda.",
        key_principles: &[
            "Corte o rei adversário na fileira ou coluna imediatamente abaixo dele.",
            "Use um lance de espera lateral da torre para forçar o rei inimigo a entrar em oposição.",
            "Na borda, mantenha a torre afastada do alcance do rei inimigo até dar mate.",
        ],
        technique_checklist: &[
            "Confirmar oposição direta entre os reis antes do xeque de mate.",
            "Manter a torre protegida ou a mais de uma casa de distância do rei inimigo.",
        ],
        common_mistakes: &[
            "Ficar dando xeques frontais permitindo que o rei inimigo escape para o centro.",
            "Deixar a torre desprotegida adjacente ao rei adversário.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "a1a8",
                comment: "1.Ta8# aproveita a oposição perfeita dos reis (Re6 vs Re8) para dar xeque-mate limpo.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Função do lance de espera",
            question: "No método clássico de Rei e Torre contra Rei, por que executamos um lance curto lateral de torre (ex.: Ta7-b7)?",
            options: &[
                "Para trocar a torre",
                "Para perder um tempo e forçar o rei adversário a assumir a oposição desfavorável",
                "Para evitar a regra dos 50 lances",
            ],
            correct_index: 1,
            explanation: "O lance de espera cede a vez ao oponente, forçando-o a se colocar em frente ao nosso rei ou recuar para a borda.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "mate1",
                title: "Executar o mate de Torre com oposição",
                fen: "4k3/8/4K3/8/8/8/8/R7 w - - 0 1",
                goal: "mate",
                primary_uci: "a1a8",
                equivalent_ucis: &[],
                hint: "Os reis estão em oposição direta em e6 e e8; invada a 8ª fileira com a torre.",
                explanation: "Ta8# aplica xeque-mate imediato porque o Rei em e6 controla d7, e7 e f7.",
            },
            ExerciseSpec {
                suffix: "wait",
                title: "Lance de espera para empurrar o rei à borda",
                fen: "8/3k4/8/4K3/8/8/8/R7 w - - 0 1",
                goal: "win",
                primary_uci: "a1a6",
                equivalent_ucis: &["a1d1", "a1c1", "e5d5", "e5f5"],
                hint: "Corte o rei adversário na 6ª fileira (Ta6) ou aproxime o rei mantendo a restrição.",
                explanation: "Ta6 corta o rei preto na 7ª/8ª fileiras e inicia o encolhimento sistemático; qualquer lance que preserve a vitória teórica em KRvK sem perder a torre é aceito.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "krr_vs_k",
        title: "Mate de duas torres",
        level: "basic",
        category: "Mates elementares",
        goal: "mate",
        start_fen: "4k3/R7/8/8/8/8/8/1R4K1 w - - 0 1",
        summary: "Técnica da escadinha alternando as duas torres de fileira em fileira até o mate na borda.",
        theory_explanation: "Com duas torres, nem mesmo o apoio do próprio rei é indispensável: uma torre atua como barreira cortando a fileira enquanto a outra dá xeque na fileira seguinte, empurrando o rei inimigo passo a passo até a 8ª fileira.",
        key_principles: &[
            "Mantenha as duas torres em colunas diferentes para não se bloquearem.",
            "Se o rei adversário atacar uma torre, transfira-a para o outro extremo da mesma fileira.",
            "Evite deixar seu próprio rei bloqueando a trajetória das torres.",
        ],
        technique_checklist: &[
            "Confirmar se a torre que dá xeque não pode ser capturada pelo rei inimigo.",
            "Concluir o mate sem necessidade de lances intermediários extras.",
        ],
        common_mistakes: &[
            "Colocar as duas torres na mesma coluna e interromper a escadinha.",
            "Deixar o rei inimigo capturar uma das torres ao avançar desatento.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "b1b8",
                comment: "1.Tb8# conclui o mate em escadinha: a torre em a7 bloqueia toda a 7ª fileira e Tb8 dá mate na 8ª.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Proteção da torre na escadinha",
            question: "Se o rei adversário se aproxima e ameaça capturar uma das torres durante a escadinha, qual é a resposta mais limpa?",
            options: &[
                "Sacrificar a torre e jogar mate de uma torre",
                "Mover a torre atacada para o lado oposto do tabuleiro na mesma fileira",
                "Recuar a torre para a 1ª fileira",
            ],
            correct_index: 1,
            explanation: "Levar a torre para a outra extremidade da mesma fileira mantém o corte intacto e afasta o rei inimigo.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "ladder",
                title: "Finalizar a escadinha de duas torres",
                fen: "4k3/R7/8/8/8/8/8/1R4K1 w - - 0 1",
                goal: "mate",
                primary_uci: "b1b8",
                equivalent_ucis: &[],
                hint: "A torre em a7 já controla a 7ª fileira. Qual torre fecha a 8ª?",
                explanation: "Tb8# aplica o mate clássico de duas torres (escadinha).",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "avoid_stalemate",
        title: "Evitar afogamento",
        level: "basic",
        category: "Mates elementares",
        goal: "win",
        start_fen: "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1",
        summary: "Reconhecer padrões de afogamento com vantagem esmagadora e manter casas de fuga ou aplicar mate direto.",
        theory_explanation: "O afogamento ocorre quando o lado com a vez não está em xeque, mas não possui nenhum lance legal. Em posições ganhas, especialmente com dama ou múltiplas peças promovidas, verifique sempre a mobilidade do rei adversário antes de qualquer lance que não seja xeque.",
        key_principles: &[
            "Com vantagem decisiva, prefira lances com xeque forçado ou que deixem casa de fuga explícita ao rei adversário.",
            "Atenção máxima quando o rei inimigo está nos cantos (a8, h8, a1, h1) sem peões móveis.",
            "Cuidado com peças cravadas ou peões bloqueados que não oferecem lances legais ao defensor.",
        ],
        technique_checklist: &[
            "Antes de soltar a peça: o adversário fica em xeque ou tem ao menos um lance legal?",
            "Se existe mate em 1, execute-o imediatamente sem firulas.",
        ],
        common_mistakes: &[
            "Jogar Dg7?? ou Df6?? em posições de canto sem checar as casas g8/h7.",
            "Promover uma segunda dama sem necessidade, sufocando a última casa livre do rei.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "f7g7",
                comment: "1.Dg7# (ou 1.Df8# / 1.De8#) vence imediatamente — enquanto um descuido como 1.Df6?? deixaria o rei em h8? Não, aqui Df6 dá g8, mas 1.Dg6?? em outra casa afogaria! Sempre cheque o mate direto.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Prevenção imediata de afogamento",
            question: "Na posição com Rei preto em h8, Rei branco em f6 e Dama branca em e7 (sem outros peões), por que 1.Dg7# vence mas 1.Df7?? empata?",
            options: &[
                "Porque 1.Df7?? tira g8, g7 e h7 sem dar xeque, afogando o rei em h8",
                "Porque o rei preto captura a dama em f7",
                "Porque ativa a regra dos 50 lances",
            ],
            correct_index: 0,
            explanation: "1.Df7?? controla todas as casas em torno de h8 sem aplicar xeque, resultando em empate imediato por afogamento.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "nostale",
                title: "Evite o afogamento e dê mate",
                fen: "7k/4Q3/5K2/8/8/8/8/8 w - - 0 1",
                goal: "mate",
                primary_uci: "e7g7",
                equivalent_ucis: &["e7f8", "e7e8", "e7d8"],
                hint: "NÃO jogue Df7?? (afogamento!). Aplique xeque-mate direto.",
                explanation: "Dg7#, Df8#, De8# e Dd8# dão mate imediato, enquanto 1.Df7?? seria afogamento instantâneo.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "opposition",
        title: "Oposição",
        level: "basic",
        category: "Finais de peões",
        goal: "win",
        start_fen: "4k3/8/4K3/4P3/8/8/8/8 w - - 0 1",
        summary: "Domine oposição direta, distante e diagonal para penetrar com o rei ou segurar empates essenciais.",
        theory_explanation: "Dois reis estão em oposição direta quando ficam na mesma coluna ou fileira separados por uma casa (ou número ímpar de casas na oposição distante). Quem NÃO tem a vez de jogar detém a oposição, forçando o rei adversário a ceder passagem para um dos flancos.",
        key_principles: &[
            "Na oposição direta, o jogador que se move para ficar a 1 casa de distância do rei rival conquista a oposição.",
            "Para vencer em finais de peões, coloque o rei à frente do peão e force o rei adversário a ceder uma casa lateral.",
            "Para defender, mantenha sempre a oposição na frente do peão inimigo.",
        ],
        technique_checklist: &[
            "Contar a paridade de casas entre os reis (ímpar = oposição).",
            "Avançar o peão sem xeque na 6ª fileira apenas quando o rei já garantiu a penetração.",
        ],
        common_mistakes: &[
            "Avançar o peão com xeque prematuro permitindo ao defensor assumir a oposição.",
            "Recuar o rei em vez de flanquear quando o adversário cede o lado.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "e6d6",
                comment: "Com o rei na 6ª fileira à frente do peão, 1.Rd6 (ou 1.Rf6) flanqueia imediatamente: após 1...Rd8 2.e6 Re8 3.e7 Rf7 4.Rd7, a promoção é inevitável.",
            },
            DemoMoveSpec {
                uci: "e8d8",
                comment: "As Pretas tentam manter oposição lateral com 1...Rd8.",
            },
            DemoMoveSpec {
                uci: "e5e6",
                comment: "2.e6! ganha a oposição com o peão: após 2...Re8 3.e7 Rf7 4.Rd7 as Brancas promovem.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Quem detém a oposição?",
            question: "Os reis estão em e4 e e6 e é a vez das Pretas jogarem. Quem possui a oposição?",
            options: &[
                "As Pretas, porque têm a vez",
                "As Brancas, porque obrigam as Pretas a ceder uma casa lateral",
                "Ninguém, pois há uma casa vazia entre os reis",
            ],
            correct_index: 1,
            explanation: "Quem acaba de assumir a posição frontal e passa a vez ao oponente detém a oposição.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "take_opp",
                title: "Conquiste a oposição para vencer",
                fen: "4k3/8/8/4P3/4K3/8/8/8 w - - 0 1",
                goal: "win",
                primary_uci: "e4d5",
                equivalent_ucis: &["e4f5"],
                hint: "Coloque o rei à frente do peão (5ª fileira) sem avançar o peão prematuramente.",
                explanation: "Rd5! (ou Rf5!) coloca o rei à frente do peão em e5 e garante a conquista das casas-chave d6/e6/f6.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "rule_of_square",
        title: "Regra do quadrado",
        level: "basic",
        category: "Finais de peões",
        goal: "win",
        start_fen: "8/8/8/P7/8/8/6k1/7K w - - 0 1",
        summary: "Calcule instantaneamente sem contar lance por lance se o rei adversário alcança um peão passado livre.",
        theory_explanation: "A Regra do Quadrado traça um quadrado imaginário da casa do peão até sua casa de promoção e lateralmente em direção ao rei defensor. Se o rei defensor está dentro do quadrado (ou consegue entrar nele no seu lance), ele captura o peão; caso contrário, o peão promove sozinho.",
        key_principles: &[
            "Lembre-se do passo duplo inicial: um peão na 2ª/7ª fileira tem o quadrado calculado como se estivesse na 3ª/6ª.",
            "Verifique sempre se o rei adversário não está bloqueado por outro peão ou rei na diagonal de entrada.",
            "Use a regra para decidir em segundos entre empurrar o peão passado ou ajudar com o rei.",
        ],
        technique_checklist: &[
            "Contar quantas casas faltam até a 8ª/1ª fileira.",
            "Verificar se é a vez do atacante (o quadrado encolhe antes do rei se mover).",
        ],
        common_mistakes: &[
            "Esquecer de contar de quem é a vez de jogar ao desenhar o quadrado.",
            "Ignorar que um peão na 2ª fileira pode saltar duas casas de uma vez.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "a5a6",
                comment: "1.a6! O quadrado agora é a6–a8–c8–c6. O Rei preto em g2 está muito fora do quadrado e nunca alcançará o peão.",
            },
            DemoMoveSpec {
                uci: "g2f3",
                comment: "1...Rf3 tenta correr na diagonal.",
            },
            DemoMoveSpec {
                uci: "a6a7",
                comment: "2.a7 e o peão promove em a8 no lance seguinte.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Aplicação da Regra do Quadrado",
            question: "Um peão branco está em a5 e é a vez das Brancas. O Rei preto está em f2. Após 1.a6, o Rei preto alcança o peão?",
            options: &[
                "Sim, porque f2 está na mesma diagonal longa",
                "Não, porque após 1.a6 o quadrado é a6–c8 e 1...Re3 fica fora dele",
                "Depende apenas da posição do Rei branco",
            ],
            correct_index: 1,
            explanation: "De a6 faltam 2 casas até a8; o quadrado vai da coluna a até a coluna c. O Rei preto em e3 está na coluna e (fora do quadrado).",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "push",
                title: "Dispare o peão fora do quadrado",
                fen: "8/8/8/P7/8/8/6k1/7K w - - 0 1",
                goal: "win",
                primary_uci: "a5a6",
                equivalent_ucis: &[],
                hint: "O Rei preto em g2 está fora do quadrado após o avanço imediato do peão.",
                explanation: "1.a6! encolhe o quadrado para a6–c8; o rei preto não consegue interceptar a promoção.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "pawn_promotion",
        title: "Promoção",
        level: "basic",
        category: "Finais de peões",
        goal: "win",
        start_fen: "5k2/3P4/3K4/8/8/8/8/8 w - - 0 1",
        summary: "Técnica segura de coroação, controle da casa de promoção e quando considerar subpromoção tática.",
        theory_explanation: "Coroar um peão exige controlar a casa de promoção e evitar armadilhas táticas no último lance (como afogamento ou garfos). Em situações críticas, a subpromoção a Torre evita afogamento e a subpromoção a Cavalo cria xeques e garfos decisivos.",
        key_principles: &[
            "Controle a casa de promoção com seu rei antes de empurrar o peão para a 7ª/8ª fileira.",
            "Antes de promover a Dama, verifique se a posição resultante não afoga o adversário.",
            "Considere subpromoção a Cavalo quando houver xeque ou ataque duplo imediato.",
        ],
        technique_checklist: &[
            "Checar se o rei adversário pode capturar na casa de coroação.",
            "Checar possibilidade de subpromoção vencedora (Torre contra afogamento, Cavalo com xeque).",
        ],
        common_mistakes: &[
            "Promover automaticamente a Dama sem ver afogamento (ex.: estudo de Saavedra).",
            "Avançar o peão à 7ª deixando o rei inimigo alcançar a casa de coroação.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "d7d8q",
                comment: "1.d8=D+ coroa com xeque protegido pelo Rei em d6, concluindo a fase de peões em vitória elementar.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Quando subpromover a Cavalo?",
            question: "Qual é o motivo prático clássico para escolher subpromoção a Cavalo em vez de Dama?",
            options: &[
                "O Cavalo vale mais que a Dama em finais",
                "Aplicar xeque imediato (frequentemente com garfo) que a Dama não consegue dar",
                "Para impedir a regra dos 50 lances",
            ],
            correct_index: 1,
            explanation: "Como o Cavalo é a única peça cujo movimento a Dama não replica, subpromover a Cavalo pode dar xeque ou garfo forçado decisivo.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "underpromo_n",
                title: "Subpromoção tática a Cavalo com garfo",
                fen: "8/2q1P1k1/8/3K4/8/8/8/8 w - - 0 1",
                goal: "win",
                primary_uci: "e7e8n",
                equivalent_ucis: &[],
                hint: "O Rei preto está em g7 e a Dama em c7 — qual peça promovida em e8 ataca ambos com garfo real?",
                explanation: "1.e8=C+! aplica garfo real imediato em g7 (xeque) e c7 (dama), mostrando o valor tático da subpromoção a Cavalo.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "key_squares",
        title: "Casas-chave",
        level: "basic",
        category: "Finais de peões",
        goal: "win",
        start_fen: "4k3/8/8/8/3PK3/8/8/8 w - - 0 1",
        summary: "Identifique e ocupe as casas-chave à frente do peão para garantir a vitória independentemente de quem joga.",
        theory_explanation: "Casas-chave (ou casas críticas) são casas que, uma vez ocupadas pelo rei atacante, garantem a vitória independentemente de quem tem a vez. Para um peão não-torre na 2ª, 3ª ou 4ª fileira, as casas-chave são as 3 casas duas fileiras à frente do peão; na 5ª fileira, são as 6 casas à frente (na 6ª e 7ª fileiras).",
        key_principles: &[
            "Peão na 2ª–4ª fileira: conquiste uma das 3 casas duas fileiras à frente do peão.",
            "Peão na 5ª fileira: qualquer uma das 3 casas imediatamente à frente (6ª fileira) vence na hora.",
            "Avance o rei primeiro; o peão só acompanha quando o rei já garantiu as casas-chave.",
        ],
        technique_checklist: &[
            "Mapear mentalmente as 3 casas-chave do peão antes de mover.",
            "Não empurrar o peão para a 5ª/6ª se isso destruir o acesso do próprio rei às casas-chave.",
        ],
        common_mistakes: &[
            "Empurrar d4-d5 cedo demais deixando o rei atrás do peão e permitindo empate por oposição.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "e4e5",
                comment: "1.Re5! avança o rei rumo às casas-chave c6, d6 e e6 antes de empurrar o peão de d4.",
            },
            DemoMoveSpec {
                uci: "e8e7",
                comment: "1...Re7 tenta impedir o avanço direto do rei branco.",
            },
            DemoMoveSpec {
                uci: "e5d5",
                comment: "2.Rd5! coloca o rei à frente do peão controlando o avanço rumo às casas-chave.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Mapa das casas-chave",
            question: "Para um peão branco em d4 (sem peão de torre), quais são as três casas-chave que garantem a vitória se ocupadas pelo Rei branco?",
            options: &[
                "c5, d5 e e5",
                "c6, d6 e e6",
                "c7, d7 e e7",
            ],
            correct_index: 1,
            explanation: "Para peões da 2ª à 4ª fileira (exceto colunas a/h), as casas-chave ficam duas fileiras à frente: c6, d6 e e6.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "occupy",
                title: "Avance o rei para as casas-chave",
                fen: "3k4/8/8/3K4/3P4/8/8/8 w - - 0 1",
                goal: "win",
                primary_uci: "d5c6",
                equivalent_ucis: &["d5e6"],
                hint: "As casas-chave do peão em d4 são c6, d6 e e6. Ocupe uma delas agora!",
                explanation: "1.Rc6! (ou 1.Re6!) conquista imediatamente uma casa-chave do peão em d4 e assegura vitória forçada.",
            },
        ],
    },

    // ========================================================================
    // NÍVEL FUNDAMENTAL E INTERMEDIÁRIO (12 MÓDULOS)
    // ========================================================================
    EndgameModuleSpec {
        slug: "kp_vs_k",
        title: "Rei e peão contra rei",
        level: "intermediate",
        category: "Finais de peões",
        goal: "draw",
        start_fen: "8/8/4k3/8/4P3/4K3/8/8 b - - 0 1",
        summary: "Domínio bilateral do final fundamental de Rei e Peão contra Rei: técnica de vitória e defesa exata por oposição.",
        theory_explanation: "Rei e Peão contra Rei é a pedra fundamental de todos os finais: determina quais trocas de peças vencem ou empatam. Do lado defensivo, recuar em linha reta na coluna do peão e retomar a oposição quando o rei atacante avança neutraliza qualquer tentativa de penetração.",
        key_principles: &[
            "Defensor: quando o peão avança, recue na mesma coluna do peão para manter acesso à oposição nos dois lados.",
            "Atacante: jamais permita que o peão alcance a 6ª fileira dando xeque se o seu rei ainda está atrás.",
            "Na 6ª fileira com o rei à frente do peão, a vitória é automática independentemente de quem joga.",
        ],
        technique_checklist: &[
            "Defensor: checar se o recuo mantém a casa em frente ao peão sob controle.",
            "Atacante: verificar se a oposição está ganha antes de avançar o peão para a 6ª.",
        ],
        common_mistakes: &[
            "Defensor recuar para a diagonal errada (ex.: ...Rf7 em vez de ...Re7) perdendo a oposição.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "e6e5",
                comment: "1...Re5! trava imediatamente o peão e toma a oposição direta contra o Rei em e3.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Técnica defensiva exata em KP vs K",
            question: "Você defende de Pretas com Rei em e7 contra Rei em d5 e Peão em e5. Após 1.e6, para qual casa o Rei preto deve recuar para empatar com segurança?",
            options: &[
                "1...Re8 (recuo reto na coluna do peão)",
                "1...Rf8 (afastando-se para o flanco)",
                "1...Rd8 (dando passagem pelo lado do rei)",
            ],
            correct_index: 0,
            explanation: "Recuar reto na coluna do peão (1...Re8!) garante tomar a oposição após 2.Rd6 Rd8! ou 2.Rf6 Rf8!.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "defend_opp",
                title: "Segure o empate tomando a oposição",
                fen: "8/4k3/8/3KP3/8/8/8/8 b - - 0 1",
                goal: "draw",
                primary_uci: "e7d7",
                equivalent_ucis: &[],
                hint: "Fique frente a frente com o Rei branco para bloquear o acesso às casas-chave c6/d6/e6.",
                explanation: "1...Rd7! assume a oposição direta na 7ª fileira e assegura o empate teórico; qualquer outro lance perde.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "passed_pawns",
        title: "Peões passados",
        level: "intermediate",
        category: "Finais de peões",
        goal: "win",
        start_fen: "8/5ppp/8/5PPP/8/4k3/8/4K3 w - - 0 1",
        summary: "Rupturas táticas para criar peões passados (incluindo 3 contra 3) e exploração do peão passado protegido.",
        theory_explanation: "Um peão passado não tem peões adversários à sua frente nem nas colunas adjacentes. Criar um peão passado por ruptura tática — como o sacrifício temático 3 contra 3 na 5ª fileira — decide instantaneamente finais aparentemente simétricos.",
        key_principles: &[
            "A ruptura clássica 3 contra 3 (f5, g5, h5 vs f7, g7, h7) inicia-se avançando o peão central (g6!).",
            "Um peão passado protegido amarra o rei inimigo enquanto o seu rei colhe os demais peões.",
            "Calcule a corrida de peões antes de iniciar uma ruptura.",
        ],
        technique_checklist: &[
            "Identificar qual ruptura gera um peão fora do quadrado do rei inimigo.",
            "Confirmar que o adversário não possui contra-ruptura mais rápida.",
        ],
        common_mistakes: &[
            "Avançar o peão da borda antes do central na ruptura 3v3, permitindo bloqueio completo.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "g5g6",
                comment: "1.g6! é a ruptura clássica 3 contra 3: após 1...fxg6 2.h6! (ou 1...hxg6 2.f6!), um peão branco escapa para promoção.",
            },
            DemoMoveSpec {
                uci: "f7g6",
                comment: "1...fxg6 captura o peão central.",
            },
            DemoMoveSpec {
                uci: "h5h6",
                comment: "2.h6! sacrifica o segundo peão para liberar o peão da coluna f (ou da coluna h).",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Ruptura clássica 3 contra 3",
            question: "Com peões brancos em f5, g5, h5 contra peões pretos em f7, g7, h7, qual lance inicia a ruptura vencedora?",
            options: &[
                "1.f6",
                "1.g6!",
                "1.h6",
            ],
            correct_index: 1,
            explanation: "1.g6! força uma captura em g6; o peão do lado oposto então avança à 6ª fileira garantindo promoção imparável.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "breakthrough",
                title: "Execute a ruptura 3 contra 3",
                fen: "8/5ppp/8/5PPP/8/4k3/8/4K3 w - - 0 1",
                goal: "win",
                primary_uci: "g5g6",
                equivalent_ucis: &[],
                hint: "Sacrifique primeiro o peão do meio para desviar os defensores.",
                explanation: "1.g6! cria um peão passado imparável independentemente da captura preta.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "outside_passed_pawn",
        title: "Peões distantes",
        level: "intermediate",
        category: "Finais de peões",
        goal: "win",
        start_fen: "8/6pp/8/P3k3/8/4K3/6PP/8 w - - 0 1",
        summary: "Use o peão passado distante como isca para desviar o rei inimigo e invadir o outro flanco.",
        theory_explanation: "O peão passado distante (longe do bloco principal de peões) é uma vantagem estratégica gigantesca em finais de peões: o rei adversário é obrigado a abandonar o bloco de peões para deter a promoção, permitindo ao seu rei limpar toda a ala oposta.",
        key_principles: &[
            "Use o peão distante para atrair o rei inimigo, não necessariamente para promovê-lo.",
            "No momento em que o rei rival desviar-se em direção ao peão distante, invada os peões dele com o seu rei.",
            "Cuidado para não desperdiçar tempos preciosos avançando o peão distante cedo demais sem coordenar seu rei.",
        ],
        technique_checklist: &[
            "Calcular quantos tempos seu rei leva para capturar os peões da ala oposta após o desvio.",
            "Confirmar que os próprios peões restantes ficam protegidos.",
        ],
        common_mistakes: &[
            "Tentar defender o peão distante passivamente em vez de contra-invadir a ala do rei.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "a5a6",
                comment: "1.a6! obriga o Rei preto a correr imediatamente para deter o peão da coluna a (caso contrário ele promove).",
            },
            DemoMoveSpec {
                uci: "e5d6",
                comment: "1...Rd6 corre para o quadrado do peão distante.",
            },
            DemoMoveSpec {
                uci: "e3f4",
                comment: "2.Rf4! (ou 2.a7 Rc7 3.Rd4) mostra o poder do desvio: o rei branco invade o outro flanco com tempos decisivos.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "A função estratégica do peão distante",
            question: "Qual é o principal valor tático-estratégico de um peão passado distante em finais de reis e peões?",
            options: &[
                "Ele sempre promove antes de qualquer outro peão",
                "Ele atua como isca desviando o rei adversário da defesa dos peões restantes",
                "Ele impede que o adversário use a regra dos 50 lances",
            ],
            correct_index: 1,
            explanation: "Mesmo sendo sacrificado ou capturado, o peão distante atrai o rei inimigo para longe e entrega a ala oposta ao seu rei.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "decoy",
                title: "Ative a isca do peão distante",
                fen: "8/6pp/8/P3k3/8/4K3/6PP/8 w - - 0 1",
                goal: "win",
                primary_uci: "a5a6",
                equivalent_ucis: &[],
                hint: "Empurre o peão distante imediatamente para forçar o rei preto a abandonar o centro.",
                explanation: "1.a6! força o desvio imediato do Rei preto (1...Rd6 2.a7 Rc7 3.Rf4/Rd4), decidindo a ala do rei.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "rook_pawn_endgame",
        title: "Peão de torre",
        level: "intermediate",
        category: "Finais de peões",
        goal: "draw",
        start_fen: "8/7k/8/7P/6K1/8/8/8 b - - 0 1",
        summary: "Empate teórico na coluna a/h quando o rei defensor alcança o canto (ou tranca o rei atacante na borda).",
        theory_explanation: "O peão de torre (colunas a ou h) foge à regra das casas-chave porque só possui um lado disponível para o rei atacante flanquear. Se o rei defensor alcança o canto de promoção (a8/h8) ou tranca o rei atacante na borda, a posição é empate teórico inevitável por afogamento.",
        key_principles: &[
            "Defensor: basta chegar à casa de canto (h8/a8) ou oscilar entre g8–h8 / a8–b8.",
            "Mesmo se o rei atacante estiver à frente do peão de torre, o defensor empata trancando-o na borda (ex.: Rf7/Rf8 contra Rh7+Ph6).",
            "Com bispo da cor errada + peão de torre, o canto também garante empate teórico clássico!",
        ],
        technique_checklist: &[
            "Verificar se o rei defensor alcança h8/g8 ou g7/f7 antes do rei atacante cortar a passagem.",
        ],
        common_mistakes: &[
            "Sair da casa de canto sem necessidade quando o adversário aproxima o rei.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "h7h8",
                comment: "1...Rh8! (ou 1...Rh6) garante a fortaleza do canto: o Rei branco jamais consegue expulsar o Rei preto sem afogá-lo.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Empate do peão de torre",
            question: "Por que o peão de torre (a/h) com rei atacante na frente frequentemente empata mesmo contra o rei adversário na borda?",
            options: &[
                "Porque peões de torre não podem promover a Dama",
                "Porque não há coluna lateral externa para flanquear, gerando afogamento no canto",
                "Porque a oposição diagonal vence sempre",
            ],
            correct_index: 1,
            explanation: "A borda do tabuleiro elimina uma das colunas laterais, permitindo ao defensor forçar afogamento no canto.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "corner_draw",
                title: "Alcance o canto salvador contra peão de torre",
                fen: "8/6k1/8/6KP/8/8/8/8 b - - 0 1",
                goal: "draw",
                primary_uci: "g7h7",
                equivalent_ucis: &["g7h8", "g7g8"],
                hint: "Mova seu rei para o canto h8/h7/g8 onde o peão de torre nunca poderá expulsá-lo.",
                explanation: "1...Rh7! (ou 1...Rh8! / 1...Rg8!) alcança a zona do canto e assegura empate teórico contra o peão da coluna h.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "zugzwang_endgame",
        title: "Zugzwang",
        level: "intermediate",
        category: "Finais de peões",
        goal: "win",
        start_fen: "8/8/1p1k4/1P6/2K5/8/8/8 w - - 0 1",
        summary: "Reconheça e construa posições de zugzwang onde qualquer lance legal do adversário destrói sua defesa.",
        theory_explanation: "Zugzwang (obrigação de jogar) acontece quando o lado com a vez gostaria de passar o lance, pois todo lance legal piora fatalmente sua posição. Em finais de peões, o zugzwang mútuo é o mecanismo decisivo para conquistar peões bloqueados ou invadir casas críticas.",
        key_principles: &[
            "Identifique posições de zugzwang mútuo onde quem tem a vez perde.",
            "Preserve tempos extras de peão (ex.: h2-h3) para entregar a vez no momento exato do zugzwang.",
            "Evite queimar lances de espera úteis antes da crise posicional.",
        ],
        technique_checklist: &[
            "Simular se a posição atual seria ganha caso fosse a vez do oponente.",
            "Verificar reservas de tempo (triangulação ou avanço curto de peão).",
        ],
        common_mistakes: &[
            "Avançar peões de reserva cedo demais e ficar sem lance de espera no momento do zugzwang.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "c4d4",
                comment: "1.Rd4! coloca as Pretas em zugzwang mútuo exato: 1...Re6 2.Re4 ou 1...Rd7 2.Rd5 penetram decisivamente sobre o peão b6.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Reserva de tempos para zugzwang",
            question: "Por que grandes mestres mantêm um peão lateral na casa inicial (ex.: h2) em finais de peões bloqueados?",
            options: &[
                "Para ter a opção de avançar 1 ou 2 casas como reserva de tempo e forçar zugzwang",
                "Para impedir o roque do adversário",
                "Para evitar que o rei adversário use a regra do quadrado",
            ],
            correct_index: 0,
            explanation: "Um peão ainda na casa inicial oferece flexibilidade de paridade (1 ou 2 tempos) decisiva para vencer batalhas de zugzwang.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "mutual",
                title: "Imponha zugzwang mútuo sobre o Rei preto",
                fen: "8/8/1p1k4/1P6/2K5/8/8/8 w - - 0 1",
                goal: "win",
                primary_uci: "c4d4",
                equivalent_ucis: &[],
                hint: "Assuma a oposição direta em d4 devolvendo a vez às Pretas em zugzwang mútuo!",
                explanation: "1.Rd4! coloca as Pretas em zugzwang mútuo: qualquer recuo do rei preto cede penetração imediata.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "triangulation",
        title: "Triangulação",
        level: "intermediate",
        category: "Finais de peões",
        goal: "win",
        start_fen: "8/2k5/2p5/2P5/3K4/8/8/8 w - - 0 1",
        summary: "Perda deliberada de um tempo com o rei descrevendo um triângulo para devolver a mesma posição com a vez ao rival.",
        theory_explanation: "Quando ambos os lados lutam por um zugzwang mútuo e não há lances de espera de peão disponíveis, o rei atacante pode percorrer um triângulo de três casas (em 3 lances) enquanto o rei defensor só dispõe de duas casas seguras (oscilando em 2 lances), transferindo a vez ao defensor.",
        key_principles: &[
            "Verifique se o seu rei tem um triângulo de 3 casas seguras enquanto o rival só tem 2.",
            "Ao retornar à casa original após 3 lances, a posição é idêntica — mas agora é a vez do adversário!",
            "A triangulação funciona também com Damas e Torres em finais avançados.",
        ],
        technique_checklist: &[
            "Confirmar que o adversário não pode invadir durante o desvio de 2 lances do seu rei.",
        ],
        common_mistakes: &[
            "Fazer o triângulo afastando-se demais da defesa do próprio peão.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "d4e5",
                comment: "1.Re5! inicia a manobra de contorno/triangulação rumo a f6–e6–d6 para conquistar c6 sem permitir oposição defensiva.",
            },
            DemoMoveSpec {
                uci: "c7d7",
                comment: "1...Rd7 tenta manter o controle das casas de entrada.",
            },
            DemoMoveSpec {
                uci: "e5f6",
                comment: "2.Rf6! flanqueia decisivamente garantindo a penetração em e6/d6 sobre o peão c6.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Objetivo da triangulação",
            question: "O que a manobra de triangulação do rei realiza em um final de peões?",
            options: &[
                "Aumenta a velocidade do rei em direção ao outro flanco",
                "Atinge a mesma posição com a vez de jogar transferida para o adversário",
                "Garante empate pela regra das três repetições",
            ],
            correct_index: 1,
            explanation: "A triangulação altera a paridade do tempo (3 lances vs. 2 do oponente), colocando o adversário em zugzwang.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "triangle",
                title: "Flanqueie e triangule para conquistar o peão c6",
                fen: "8/2k5/2p5/2P5/3K4/8/8/8 w - - 0 1",
                goal: "win",
                primary_uci: "d4e5",
                equivalent_ucis: &["d4e4"],
                hint: "Avance o rei em arco pelo flanco do rei (Re5-Rf6-Re6-Rd6) para superar a defesa do rei preto.",
                explanation: "1.Re5! (seguido de Rf6 e Re6/Rd6) quebra a defesa preta sobre c6 e garante a vitória.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "corresponding_squares",
        title: "Casas correspondentes",
        level: "intermediate",
        category: "Finais de peões",
        goal: "win",
        start_fen: "8/2k5/p1p5/P1P5/8/2K5/8/8 w - - 0 1",
        summary: "Mapeamento de casas conjugadas onde cada casa do rei atacante exige uma única resposta defensiva do rei rival.",
        theory_explanation: "Em finais bloqueados de peões, a oposição simples se generaliza no conceito de casas correspondentes (ou conjugadas): para cada casa crítica do rei atacante existe uma casa específica na qual o rei defensor precisa estar para segurar a posição. Quem conquista o par conjugado sem perder tempo rompe a defesa.",
        key_principles: &[
            "Identifique primeiro os dois pontos de invasão possíveis e o par de casas correspondente mais próximo deles.",
            "Trabalhe de trás para frente a partir das casas de invasão até a posição atual dos reis.",
            "Compare a distância de ambos os reis até as casas conjugadas para achar a rota vencedora.",
        ],
        technique_checklist: &[
            "Mapear o par crítico (ex.: d4 ↔ d6, c4 ↔ c6).",
            "Usar triangulação para entrar no par conjugado com a vez do adversário.",
        ],
        common_mistakes: &[
            "Entrar apressadamente na casa crítica permitindo ao rival ocupar exatamente a casa correspondente.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "c3d4",
                comment: "1.Rd4! ameaça penetrar em e5 e obriga o Rei preto a encontrar a única casa correspondente defensiva (1...Rd7!).",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Como mapear casas correspondentes",
            question: "Qual é o método sistemático para descobrir casas correspondentes em um final bloqueado de peões?",
            options: &[
                "Mover o rei aleatoriamente até o adversário errar",
                "Começar pelas casas finais de invasão e mapear os pares de trás para frente",
                "Empurrar todos os peões simultaneamente",
            ],
            correct_index: 1,
            explanation: "Trabalhar de trás para frente a partir das casas críticas de penetração revela exatamente quais casas se correspondem.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "pair",
                title: "Pressione as casas correspondentes",
                fen: "8/2k5/p1p5/P1P5/8/2K5/8/8 w - - 0 1",
                goal: "find_best",
                primary_uci: "c3d4",
                equivalent_ucis: &["c3d3", "c3c4"],
                hint: "Ative o Rei branco em direção às casas centrais d4/e5 para testar as casas correspondentes das Pretas.",
                explanation: "1.Rd4! é o teste técnico principal, exigindo que o Rei preto encontre exatamente a casa correspondente d7.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "lucena",
        title: "Posição de Lucena",
        level: "intermediate",
        category: "Finais de torres",
        goal: "win",
        start_fen: "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1",
        summary: "A técnica vencedora mais importante de finais de torres: cortar o rei inimigo e construir a ponte na 4ª fileira.",
        theory_explanation: "Na Posição de Lucena, o peão alcança a 7ª fileira com o próprio rei à frente dele (na casa de coroação) e o rei adversário cortado a pelo menos uma coluna de distância. O método infalível é a Construção da Ponte: 1.Tc4! (ou 1.Te1+ seguido de Te4) preparando a saída do rei e o bloqueio dos xeques verticais com a própria torre na 4ª fileira.",
        key_principles: &[
            "1º passo: corte o rei adversário (ou mantenha-o cortado em d7/d8).",
            "2º passo: leve sua torre para a 4ª fileira (construindo a ponte) antes de tirar o rei da frente do peão.",
            "3º passo: saia com o rei em zigue-zague até cobrir o último xeque com a torre da 4ª fileira.",
        ],
        technique_checklist: &[
            "Confirmar que o rei inimigo não consegue voltar para a frente do peão.",
            "Colocar a torre exatamente na 4ª fileira (5ª se jogando de Pretas).",
        ],
        common_mistakes: &[
            "Sair com o rei da casa de coroação sem construir a ponte primeiro, levando xeques verticais infinitos.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "c1c4",
                comment: "1.Tc4! Constrói a ponte na 4ª fileira! Agora o Rei branco pode sair (Ra7/Rc7) sabendo que após os xeques em a1-a2-a3-a4, Tb4 bloqueia e promove.",
            },
            DemoMoveSpec {
                uci: "a2a1",
                comment: "1...Ta1 prepara xeques verticais assim que o Rei branco sair de b8.",
            },
            DemoMoveSpec {
                uci: "c4d4",
                comment: "2.Td4+! afasta ainda mais o rei preto para e7 antes da saída final do Rei branco.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "A fileira da ponte na Lucena",
            question: "Com peão branco em b7 e Rei branco em b8 (Posição de Lucena), para qual fileira a Torre branca deve ir para construir a ponte?",
            options: &[
                "Para a 4ª fileira (ex.: Tc4)",
                "Para a 6ª fileira (ex.: Tc6)",
                "Para a 2ª fileira (ex.: Tc2)",
            ],
            correct_index: 0,
            explanation: "A 4ª fileira permite ao Rei branco descer até a 5ª/6ª fileira e usar a torre na 4ª como escudo definitivo contra os xeques.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "bridge",
                title: "Construa a ponte na Posição de Lucena",
                fen: "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1",
                goal: "win",
                primary_uci: "c1c4",
                equivalent_ucis: &["c1d1"],
                hint: "Prepare a proteção contra os xeques verticais levando a torre à 4ª fileira (ou dando xeque de corte Td1+).",
                explanation: "1.Tc4! (construção direta da ponte) ou 1.Td1+! (afastando primeiro o rei preto antes da ponte) vencem com técnica limpa.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "philidor",
        title: "Posição de Philidor",
        level: "intermediate",
        category: "Finais de torres",
        goal: "draw",
        start_fen: "3k4/R7/8/3PK3/8/8/8/2r5 b - - 0 1",
        summary: "A fortaleza defensiva essencial de finais de torres: corte na 3ª/6ª fileira seguido de xeques pela retaguarda.",
        theory_explanation: "A Posição de Philidor (1777) é o pilar da defesa em Torre e Peão contra Torre quando o rei defensor está à frente do peão. A torre defensora ocupa a 6ª fileira (3ª do ponto de vista das Brancas), impedindo o rei atacante de avançar. Assim que o peão avança à 6ª fileira, a torre desce para a 1ª fileira e dá xeques implacáveis pela retaguarda.",
        key_principles: &[
            "1ª fase: mantenha sua torre na 6ª fileira (ou 3ª se de Brancas) barrando o rei adversário.",
            "2ª fase: assim que o peão inimigo avançar para a 6ª fileira, leve sua torre imediatamente para a 1ª fileira.",
            "Como o peão na 6ª bloqueia o abrigo do próprio rei, os xeques pela retaguarda garantem empate.",
        ],
        technique_checklist: &[
            "Nunca abandonar a 6ª fileira antes do avanço do peão.",
            "Ao descer à 1ª fileira, verificar que há pelo menos 3 fileiras de distância para xeques eficazes.",
        ],
        common_mistakes: &[
            "Ficar passivo na 8ª fileira desde o início em vez de controlar a 6ª fileira.",
            "Descer à 1ª fileira tarde demais (depois que o rei atacante já entrou na 6ª).",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "c1c6",
                comment: "1...Tc6! Ocupa a 6ª fileira (Posição de Philidor): o Rei branco não consegue avançar sem primeiro empurrar o peão para d6.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Transição na defesa de Philidor",
            question: "Na defesa de Philidor com sua Torre na 6ª fileira, qual é o gatilho exato para mover sua torre para a 1ª fileira?",
            options: &[
                "Assim que o rei adversário se mover lateralmente",
                "Assim que o peão adversário avançar para a 6ª fileira",
                "Somente quando o peão alcançar a 7ª fileira",
            ],
            correct_index: 1,
            explanation: "Quando o peão ocupa a 6ª fileira, o rei atacante perde o abrigo nessa fileira e não escapa dos xeques verticais vindos da 1ª fileira.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "sixth_rank",
                title: "Estabeleça a barreira de Philidor na 6ª fileira",
                fen: "3k4/R7/8/3PK3/8/8/8/2r5 b - - 0 1",
                goal: "draw",
                primary_uci: "c1c6",
                equivalent_ucis: &["c1b1", "c1e1"],
                hint: "Bloqueie a entrada do Rei branco na 6ª fileira usando sua torre!",
                explanation: "1...Tc6! instala imediatamente a defesa clássica de Philidor na 6ª fileira.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "basic_rook_endgames",
        title: "Finais básicos de torres",
        level: "intermediate",
        category: "Finais de torres",
        goal: "win",
        start_fen: "8/8/8/3P4/3K4/8/2r4k/3R4 w - - 0 1",
        summary: "Princípio de Tarrasch (torre atrás do peão passado), atividade de rei e cortes horizontais/verticais.",
        theory_explanation: "Finais de torres são os mais frequentes em partidas competitivas. O princípio de Tarrasch ensina que torres pertencem ATRÁS dos peões passados (sejam seus ou do adversário): assim a mobilidade da torre cresce à medida que o peão avança, enquanto a torre na frente fica cada vez mais passiva.",
        key_principles: &[
            "Coloque sua torre atrás do peão passado — tanto no ataque quanto na defesa.",
            "Ative seu rei agressivamente; um rei passivo perde finais de torres mesmo com material igual.",
            "Corte o rei adversário ao longo de colunas ou fileiras para mantê-lo fora do jogo.",
        ],
        technique_checklist: &[
            "Avaliar se a torre atrás do peão libera seu rei para apoiar o avanço.",
            "Evitar trocas de torres que levem a um final de peões perdido.",
        ],
        common_mistakes: &[
            "Colocar a própria torre na frente do peão passado bloqueando a promoção.",
            "Defender peões passivamente com a torre em vez de buscar contrajogo ativo.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "d5d6",
                comment: "1.d6! aproveita a torre branca idealmente colocada atrás do peão passado em d1 enquanto o rei preto em h1 está cortado longe da ação.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Regra de Tarrasch",
            question: "Segundo o princípio clássico de Tarrasch, onde deve ficar posicionada a torre em relação a um peão passado?",
            options: &[
                "Na frente do peão para guiá-lo",
                "Atrás do peão passado (tanto no ataque quanto na defesa)",
                "Sempre na 1ª fileira protegendo o rei",
            ],
            correct_index: 1,
            explanation: "Atrás do peão, a torre ganha alcance conforme o peão avança e nunca fica estrangulada na 8ª fileira.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "tarrasch_push",
                title: "Empurre o peão apoiado pela torre atrás",
                fen: "8/8/8/3P4/3K4/8/2r4k/3R4 w - - 0 1",
                goal: "win",
                primary_uci: "d5d6",
                equivalent_ucis: &["d4e5", "d4d3"],
                hint: "Sua torre já está atrás do peão passado em d1 e o rei preto está fora de jogo em h1.",
                explanation: "1.d6! avança o peão passado com apoio total da torre em d1 e do rei em d4.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "bishop_endgames",
        title: "Finais de bispos",
        level: "intermediate",
        category: "Finais de peças menores",
        goal: "win",
        start_fen: "8/8/1p3k2/1P2b3/4B3/4K3/5P2/8 w - - 0 1",
        summary: "Controle de diagonais, posicionamento de peões na cor oposta ao bispo e técnica com bispo ativo.",
        theory_explanation: "Em finais de bispos, a cor das casas define toda a estratégia. Mantenha seus peões fixos preferencialmente na cor OPOSTA à do seu bispo (para não restringi-lo e proteger as casas que ele não alcança) e fixe os peões adversários na mesma cor do seu bispo para atacá-los.",
        key_principles: &[
            "Coloque peões adversários como alvos na cor do seu bispo.",
            "Um bispo ativo pode controlar ambos os flancos simultaneamente.",
            "Atenção ao canto errado com peão de torre: se a casa de coroação tem cor diferente do bispo, o rei inimigo no canto empata!",
        ],
        technique_checklist: &[
            "Checar a cor da casa de coroação ao trabalhar com peões de torre (a/h).",
            "Ativar o rei pelas casas da cor oposta ao bispo adversário.",
        ],
        common_mistakes: &[
            "Fixar os próprios peões na mesma cor do próprio bispo, transformando-o em 'peão grande'.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "f2f4",
                comment: "1.f4! ganha espaço, ataca o bispo preto e prepara a criação de um peão passado apoiado pelo Rei em e3.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Bispo e peão de torre (canto errado)",
            question: "Você tem Rei, Bispo de casas claras e Peão em h6 contra Rei preto em h8. Qual é o resultado teórico com jogo correto?",
            options: &[
                "Vitória fácil das Brancas porque há um bispo a mais",
                "Empate teórico, porque h8 é uma casa escura e o bispo claro nunca expulsa o Rei preto",
                "Vitória apenas se a regra dos 50 lances estiver desligada",
            ],
            correct_index: 1,
            explanation: "h8 é casa escura; um bispo de casas claras não consegue controlar h8 nem expulsar o rei preto sem afogá-lo.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "f4_gain",
                title: "Ganhe espaço e ative o peão passado",
                fen: "8/8/1p3k2/1P2b3/4B3/4K3/5P2/8 w - - 0 1",
                goal: "win",
                primary_uci: "f2f4",
                equivalent_ucis: &["e4d5", "e4c6"],
                hint: "Expulse o bispo preto com ganho de tempo avançando o peão passado.",
                explanation: "1.f4! expulsa o bispo preto da diagonal central e mobiliza o peão passado com apoio do rei.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "knight_endgames",
        title: "Finais de cavalos",
        level: "intermediate",
        category: "Finais de peças menores",
        goal: "win",
        start_fen: "8/7k/8/5N2/4K3/8/P7/6n1 w - - 0 1",
        summary: "Por que finais de cavalos se comportam como finais de peões, fraqueza contra peão de torre e impossibilidade de perder tempo.",
        theory_explanation: "Finais de cavalos seguem leis muito próximas aos finais de peões: a atividade do rei e peões passados distantes são frequentemente decisivos. Além disso, o cavalo tem grande dificuldade para deter peões de torre (a/h) e NÃO consegue perder um tempo (toda vez que se move muda a cor da casa!).",
        key_principles: &[
            "Peões passados distantes (especialmente peões de torre) são mortais contra cavalos.",
            "Um cavalo nunca pode triangular/perder um tempo: para chegar à mesma casa sempre gasta um número par de lances.",
            "Rei centralizado + cavalo bloqueando casas-chave vence corridas técnicas.",
        ],
        technique_checklist: &[
            "Avaliar se o cavalo inimigo consegue parar o peão de torre antes da 7ª fileira.",
            "Evitar cair em garfos reais (Rei + Peão ou Rei + Cavalo).",
        ],
        common_mistakes: &[
            "Deixar um peão de torre adversário chegar à 7ª contra o próprio cavalo sem o rei por perto.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "a2a4",
                comment: "1.a4! dispara o peão de torre distante — o pesadelo clássico do cavalo em g1, longe demais para freá-lo.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Propriedade única do Cavalo no final",
            question: "Por que um Cavalo não consegue executar triangulação (perder um tempo) como um Rei ou Bispo?",
            options: &[
                "Porque não pode capturar peões na borda",
                "Porque a cada lance o Cavalo alterna obrigatoriamente entre casa clara e casa escura",
                "Porque só pode saltar duas casas por turno",
            ],
            correct_index: 1,
            explanation: "A alternância estrita de cor da casa torna matematicamente impossível voltar à mesma casa em um número ímpar de lances.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "rook_pawn_vs_n",
                title: "Explore a fraqueza do Cavalo contra peão de torre",
                fen: "8/7k/8/5N2/4K3/8/P7/6n1 w - - 0 1",
                goal: "win",
                primary_uci: "a2a4",
                equivalent_ucis: &["f5g3"],
                hint: "Dispare o peão passado distante da coluna a enquanto o cavalo preto está mal colocado em g1.",
                explanation: "1.a4! explora a distância e lentidão do cavalo contra peões de torre passados.",
            },
        ],
    },

    // ========================================================================
    // NÍVEL AVANÇADO E COMPETITIVO (14 MÓDULOS)
    // ========================================================================
    EndgameModuleSpec {
        slug: "vancura",
        title: "Posição de Vancura",
        level: "advanced",
        category: "Finais de torres",
        goal: "draw",
        start_fen: "R7/P4k2/8/8/8/8/1r6/5K2 b - - 0 1",
        summary: "Defesa lateral genial contra peão de torre na 7ª fileira quando a torre atacante está presa à frente do peão.",
        theory_explanation: "Quando o atacante tem um peão de torre em a7 com sua própria torre presa em a8, a Posição de Vancura garante empate ao defensor mantendo o rei em g7/f7 e atacando o peão LATERALMENTE pela 6ª fileira (ex.: ...Tf6+ seguido de ...Ta6!). Assim o rei branco nunca consegue libertar a torre de a8 sem perder o peão de a7.",
        key_principles: &[
            "Contra peão em a6/a7 com Ta8, a torre defensora deve atacar lateralmente pela 6ª fileira (Ta6/Tb6/Tf6+).",
            "Mantenha o rei defensor perto de g7/h7 evitando xeques táticos que forcem a troca de torres.",
            "Se o rei branco se aproximar do peão a6, aplique xeques frontais/laterais mantendo o ataque constante sobre o peão.",
        ],
        technique_checklist: &[
            "Ativar a torre defensora na 6ª fileira em vez de deixá-la passiva na coluna a.",
            "Evitar cair em xeques descobertos ou enfiadas na 7ª fileira.",
        ],
        common_mistakes: &[
            "Manter a torre na coluna a atrás de a7 permitindo que o Rei branco marche até b7 e liberte Ta8.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "b2a2",
                comment: "Com o peão já em a7 e Rei branco em f1, 1...Ta2! (ou 1...Tb6! visando a posição de Vancura caso o peão estivesse em a6) amarra Ta8 completamente; com 1...Ta2 seguido de ...Rg7/Rf7 as Pretas impedem o progresso branco.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Essência da Defesa de Vancura",
            question: "Na defesa de Vancura contra um peão de torre branco na 6ª fileira (a6) apoiado por Ta7/Ta8, de onde a torre preta deve atacar o peão?",
            options: &[
                "De frente, na casa a8",
                "Lateralmente, pela 6ª fileira (ex.: Tf6+ e depois Ta6/Tb6)",
                "Da 1ª fileira atrás do rei branco",
            ],
            correct_index: 1,
            explanation: "O ataque lateral na 6ª fileira amarra a torre branca à defesa do peão e impede o rei branco de encontrar abrigo.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "lateral_check",
                title: "Estabeleça o ataque lateral de Vancura",
                fen: "R7/5k2/P7/8/8/8/5K2/1r6 b - - 0 1",
                goal: "draw",
                primary_uci: "b1b6",
                equivalent_ucis: &["b1a1"],
                hint: "Ataque o peão de a6 lateralmente pela 6ª fileira para construir a Posição de Vancura!",
                explanation: "1...Tb6! (Posição de Vancura exata!) ataca a6 lateralmente e paralisa o plano branco de libertar a torre em a8.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "short_side_defense",
        title: "Defesa de lado curto",
        level: "advanced",
        category: "Finais de torres",
        goal: "draw",
        start_fen: "1R6/8/4k3/4P3/4K3/8/8/r7 b - - 0 1",
        summary: "Regra prática indispensável: coloque seu rei no lado curto do peão e dê xeques com a torre pelo lado longo.",
        theory_explanation: "Quando o rei defensor é cortado da frente do peão adversário, a Defesa de Lado Curto (dividindo o tabuleiro em lado curto e lado longo a partir da coluna do peão) salva muitos finais perdidos. O rei fica no lado curto (onde há menos espaço para xeques) e a torre ocupa o lado longo para aplicar xeques laterais de longa distância.",
        key_principles: &[
            "Rei no lado curto (menos colunas até a borda), Torre no lado longo (pelo menos 3 colunas de distância).",
            "A distância mínima de 3 colunas impede o rei atacante de atacar a torre dando fim aos xeques.",
            "Se o rei atacante cruzar em direção à torre, seu rei do lado curto ataca o peão.",
        ],
        technique_checklist: &[
            "Identificar qual lado do peão é o curto e qual é o longo antes de escolher a casa do rei.",
        ],
        common_mistakes: &[
            "Colocar o rei no lado longo e a torre no lado curto — a torre fica sem espaço para xeques e o final perde!",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "a1a4",
                comment: "1...Ta4+! utiliza o lado longo (colunas a–d, 4 colunas de distância do peão e5) para manter xeques laterais constantes.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Distribuição na Defesa de Lado Curto",
            question: "Contra um peão branco na coluna f (colunas g–h = lado curto; a–e = lado longo), como o defensor preto deve posicionar Rei e Torre?",
            options: &[
                "Rei no lado curto (g/h) e Torre no lado longo (coluna a ou b)",
                "Rei no lado longo (a/b) e Torre no lado curto (coluna h)",
                "Ambos juntos na coluna f",
            ],
            correct_index: 0,
            explanation: "A Torre precisa do lado longo (≥ 3 colunas) para dar xeques laterais imparáveis enquanto o Rei vigia o lado curto.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "long_checks",
                title: "Aplique xeques laterais pelo lado longo",
                fen: "1R6/8/4k3/4P3/4K3/8/8/r7 b - - 0 1",
                goal: "draw",
                primary_uci: "a1a4",
                equivalent_ucis: &["a1e1"],
                hint: "A coluna a está no lado longo do peão em e5. Use xeques laterais com a torre!",
                explanation: "1...Ta4+! explora o lado longo para incomodar o rei branco continuamente e manter o empate.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "rook_multi_pawn",
        title: "Finais de torres com múltiplos peões",
        level: "advanced",
        category: "Finais de torres",
        goal: "win",
        start_fen: "6k1/5ppp/8/8/8/5P2/4RPPP/6K1 w - - 0 1",
        summary: "Atividade de torre na 7ª fileira, estrutura 4 contra 3 na mesma ala e coordenação rei-torre.",
        theory_explanation: "Em finais de torres com vários peões, atividade vale facilmente um ou até dois peões. Invadir a 7ª fileira, ativar o rei rapidamente para o centro e criar fraquezas estruturais no campo inimigo antes de avançar seus próprios peões são princípios dominantes.",
        key_principles: &[
            "Invada a 7ª fileira ou domine colunas abertas com a torre ativa.",
            "Centralize o rei assim que a segurança contra mates de gaveta estiver garantida.",
            "Em 4 contra 3 na mesma ala, evite trocas desnecessárias de peões (cada troca facilita o empate do defensor).",
        ],
        technique_checklist: &[
            "Verificar risco de mate na última fileira (criar 'respiro' h3/f3).",
            "Ativar torre e rei antes de empurrar peões da maioria.",
        ],
        common_mistakes: &[
            "Trocar muitos peões na maioria 4v3 simplificando para 2v1 empatado.",
            "Deixar a torre passiva defendendo um peão lateral em vez de contra-atacar.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "e2e8",
                comment: "1.Te8# demonstra por que criar respiro para o rei e controlar a coluna aberta são vitais em finais de torres com múltiplos peões!",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Princípio no final 4 contra 3 na mesma ala",
            question: "Ao converter uma maioria de 4 peões contra 3 na mesma ala em um final de torres, qual conduta favorece o lado mais forte?",
            options: &[
                "Trocar rapidamente dois pares de peões",
                "Evitar trocas prematuras de peões, ativar rei e torre e criar segunda fraqueza",
                "Manter o rei protegido em g1 até o final",
            ],
            correct_index: 1,
            explanation: "Cada troca de peões reduz as chances de vitória; manter tensão, ativar o rei e pressionar a 7ª fileira maximizam a conversão.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "active_7th",
                title: "Invada a coluna aberta e conquiste a 7ª fileira",
                fen: "3r2k1/5ppp/8/8/8/5P2/3R1PPP/6K1 w - - 0 1",
                goal: "win",
                primary_uci: "d2d8",
                equivalent_ucis: &[],
                hint: "A 8ª fileira preta está sem respiro — troque ou dê mate na coluna aberta!",
                explanation: "1.Txd8# pune imediatamente a falta de respiro do rei preto na coluna aberta!",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "same_opposite_bishops",
        title: "Finais de bispos da mesma cor e cores opostas",
        level: "advanced",
        category: "Finais de peças menores",
        goal: "draw",
        start_fen: "8/4k3/3b4/3P4/4K3/8/4B3/8 b - - 0 1",
        summary: "Diferenças cruciais entre bispos da mesma cor (técnica de conversão) e cores opostas (bloqueio e dois peões distantes).",
        theory_explanation: "Em finais de bispos de cores opostas, o defensor pode estabelecer um bloqueio inexpugnável nas casas da cor do seu bispo mesmo com 1 ou 2 peões a menos! Para vencer com bispos de cores opostas, geralmente são necessários dois peões passados distantes o suficiente (pelo menos 2 colunas) para sobrecarregar o bispo defensor.",
        key_principles: &[
            "Cores opostas (defesa): bloqueie os peões adversários nas casas da cor do seu bispo e coloque seu rei nas casas da cor oposta.",
            "Cores opostas (ataque): crie dois peões passados distantes para esticar o bispo defensor em duas diagonais.",
            "Mesma cor: fixe peões inimigos na cor do bispo e use zugzwang para desalojar o defensor.",
        ],
        technique_checklist: &[
            "Em cores opostas, checar se um único bispo consegue controlar ambos os peões passados numa mesma diagonal.",
        ],
        common_mistakes: &[
            "Trocar o último par de torres entrando em final de bispos de cores opostas empatado quando a posição com torres estava ganha.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "d6a3",
                comment: "Qualquer lance mantendo o bispo escuro na diagonal b8–h2 ou controlando d6/e5 (ou mantendo o rei em d7/e7 bloqueando d6) segura o empate trivial de cores opostas.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Bloqueio em bispos de cores opostas",
            question: "Com dois peões passados unidos (ex.: d5 e e5) em um final puro de bispos de cores opostas, qual é a regra geral defensiva?",
            options: &[
                "É sempre derrota forçada porque são dois peões a mais",
                "Frequentemente empata se o defensor bloqueia o avanço nas casas da cor do próprio bispo",
                "O defensor deve sacrificar o bispo por um dos peões imediatamente",
            ],
            correct_index: 1,
            explanation: "Peões unidos podem ser bloqueados pelo rei e pelo bispo defensor na cor que o bispo atacante nunca consegue atacar.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "opp_blockade",
                title: "Estabeleça o bloqueio em cores opostas",
                fen: "8/8/3bk3/3P4/3K4/8/4B3/8 b - - 0 1",
                goal: "draw",
                primary_uci: "e6d7",
                equivalent_ucis: &["e6e7", "e6f6", "e6f5"],
                hint: "Mantenha o rei perto da casa de bloqueio d6/d7 controlando o avanço do peão em d5.",
                explanation: "1...Rd7! (ou 1...Re7!) mantém o bloqueio total nas casas claras e escuras, garantindo empate fácil.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "bishop_vs_knight",
        title: "Bispo contra cavalo",
        level: "advanced",
        category: "Finais de peças menores",
        goal: "win",
        start_fen: "8/p4pk1/8/P4P2/4B3/4K3/8/4n3 w - - 0 1",
        summary: "Quando o Bispo domina (peões nos dois flancos, posição aberta) versus quando o Cavalo vence (centro fechado, casas fracas).",
        theory_explanation: "A batalha clássica Bispo contra Cavalo depende da estrutura de peões: com peões em ambos os flancos e posição aberta, o longo alcance do bispo supera a lentidão do cavalo; com peões em um único flanco, centro fechado e alvos fixos na cor do bispo, o cavalo é superior.",
        key_principles: &[
            "Com Bispo: abra a posição, preserve peões nos dois flancos e domine o cavalo na borda do tabuleiro.",
            "Com Cavalo: fixe os peões rivais na cor do bispo adversário e estabeleça um posto avançado seguro.",
            "Lembre-se do tema clássico de 'dominação': o bispo a três casas na mesma linha/coluna tira todas as casas do cavalo.",
        ],
        technique_checklist: &[
            "Avaliar se há peões em ambos os flancos antes de trocar outras peças entrando em B vs C.",
        ],
        common_mistakes: &[
            "Trocar todos os peões de um flanco quando você tem o Bispo, eliminando sua principal vantagem de alcance.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "e3d2",
                comment: "1.Rd2! prende o Cavalo preto em e1 (todas as casas de fuga c2, d3, f3, g2 estão controladas por Rei/Bispo/Peão!).",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Cenário ideal para o Bispo",
            question: "Em qual estrutura de final o Bispo geralmente possui vantagem clara sobre o Cavalo?",
            options: &[
                "Centro completamente trancado com peões apenas na ala do rei",
                "Posição aberta com peões móveis em ambos os flancos",
                "Todos os peões fixos na mesma cor do Bispo",
            ],
            correct_index: 1,
            explanation: "Em posições abertas com jogo nos dois flancos, o Bispo ataca e defende de longe enquanto o Cavalo gasta muitos tempos para atravessar o tabuleiro.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "dominate_knight",
                title: "Prenda o Cavalo com dominação de Bispo e Rei",
                fen: "8/p4pk1/8/P4P2/4B3/4K3/8/4n3 w - - 0 1",
                goal: "win",
                primary_uci: "e3d2",
                equivalent_ucis: &["e3e2"],
                hint: "O Cavalo em e1 está quase sem casas; use seu rei para prendê-lo completamente!",
                explanation: "1.Rd2! (ou 1.Re2!) controla c2, d3, f3 e g2 (com o bispo em e4 controlando g2/f3/d3/c2), ganhando o cavalo!",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "rook_vs_minor",
        title: "Torre contra peça menor",
        level: "advanced",
        category: "Desequilíbrios materiais",
        goal: "draw",
        start_fen: "6k1/5p2/5bp1/8/8/5P2/4R1P1/6K1 b - - 0 1",
        summary: "Defesa de fortalezas com Bispo/Cavalo contra Torre e técnicas para converter a qualidade a mais.",
        theory_explanation: "Sem peões, Torre contra Bispo e Torre contra Cavalo são empates teóricos (salvo posições infelizes na borda). Com peões, quem tem a Torre busca abrir colunas e criar pontos de entrada para o rei; quem tem a peça menor constrói bloqueios sólidos sem fraquezas e evita trocas de peões que exponham alvos.",
        key_principles: &[
            "Com a peça menor: mantenha o rei junto da peça menor evitando ser empurrado para o canto 'errado' (no caso de T vs B, fuja para o canto da cor OPOSTA ao bispo!).",
            "Com a Torre: crie pontos de entrada abrindo colunas e forçando a criação de uma segunda fraqueza.",
            "Cuidado com sacrifício de devolução de qualidade para entrar em final de peões ganho!",
        ],
        technique_checklist: &[
            "Em Torre vs. Bispo sem peões: dirigir o rei ao canto seguro (cor oposta ao bispo).",
            "Em Torre vs. Cavalo: manter o cavalo próximo do próprio rei para não ser isolado e capturado.",
        ],
        common_mistakes: &[
            "Em Torre vs. Bispo, fugir com o rei para o canto da mesma cor do bispo (onde existe mate forçado!).",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "g8g7",
                comment: "1...Rg7! (ou 1...Bd4+) ativa o rei e consolida a cadeia f7+g6 com o bispo escuro defendendo perfeitamente f7 e g7.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Canto seguro em Torre contra Bispo",
            question: "No final sem peões de Torre contra Bispo de casas claras, para qual canto o rei defensor deve se dirigir para empatar facilmente?",
            options: &[
                "Para o canto de cor clara (mesma cor do bispo)",
                "Para o canto de cor escura (cor oposta à do bispo)",
                "Para o centro do tabuleiro, nunca indo à borda",
            ],
            correct_index: 1,
            explanation: "No canto de cor oposta à do bispo, o bispo não pode ser preso em temas de mate e o defensor escapa facilmente de qualquer rede.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "safe_fortress",
                title: "Ative o Bispo e segure a fortaleza contra a Torre",
                fen: "6k1/5p2/5bp1/8/8/5P2/4R1P1/6K1 b - - 0 1",
                goal: "draw",
                primary_uci: "f6d4",
                equivalent_ucis: &["g8g7", "g8f8"],
                hint: "Centralize o bispo com xeque (ou aproxime o rei) mantendo sua estrutura sem fraquezas.",
                explanation: "1...Bd4+! ativa o bispo na grande diagonal com ganho de tempo e mantém a fortaleza intacta.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "queen_vs_pawn",
        title: "Dama contra peão",
        level: "advanced",
        category: "Finais de damas",
        goal: "win",
        start_fen: "8/8/8/8/2Q5/8/4p3/4k2K w - - 0 1",
        summary: "Técnica da escada de xeques para obrigar o rei inimigo a bloquear o próprio peão na 7ª e exceções de empate (peão de bispo/torre).",
        theory_explanation: "Contra um peão central (d/e) ou de cavalo (b/g) na 7ª fileira, a Dama vence dando xeques repetidos até forçar o rei adversário a pisar NA FRENTE do próprio peão — ganhando um tempo livre para aproximar o próprio rei. Já contra peão de torre (a/h) ou peão de bispo (c/f) na 7ª, a posição frequentemente empata por recursos de afogamento se o rei atacante estiver longe!",
        key_principles: &[
            "Contra peões b, d, e, g na 7ª: use xeques e cravadas para forçar o rei rival para a casa de promoção, então aproxime seu rei.",
            "Contra peão de torre (a/h) ou bispo (c/f) na 7ª: só vence se o seu rei já estiver dentro da zona vencedora!",
            "Defensor com peão c/f na 7ª: recuse bloquear o peão e vá para o canto (ex.: Rh1 contra c2/f2) oferecendo o peão com afogamento!",
        ],
        technique_checklist: &[
            "Identificar a coluna do peão na 7ª antes de avaliar se a posição é ganha ou empatada.",
            "Sempre dar xeque aproximando a dama até cravar ou forçar o bloqueio do peão.",
        ],
        common_mistakes: &[
            "Tentar bloquear o peão na 7ª sem aproximar o próprio rei.",
            "Com peão de bispo na 7ª, colocar o rei na frente do peão em vez de usar o truque de afogamento no canto.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "c4c3",
                comment: "1.Dc3+! aproxima a dama forçando o Rei preto a escolher entre ceder o peão ou bloqueá-lo em e1/f1.",
            },
            DemoMoveSpec {
                uci: "e1f2",
                comment: "1...Rf2 tenta escapar mantendo o peão protegido.",
            },
            DemoMoveSpec {
                uci: "c3d2",
                comment: "2.Dd2! crava o peão e2 contra o rei, forçando 2...Rf1 3.Df4+ Re1 4.Rg2 e o rei branco entra em ação!",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Exceções de empate em Dama contra Peão na 7ª",
            question: "Com o rei atacante longe, quais colunas de peão na 7ª fileira oferecem empate teórico por afogamento contra uma Dama?",
            options: &[
                "Peões centrais (d e e)",
                "Peões de torre (a e h) e peões de bispo (c e f)",
                "Peões de cavalo (b e g)",
            ],
            correct_index: 1,
            explanation: "Peões de torre (a/h) e de bispo (c/f) na 7ª permitem recursos de afogamento no canto que impedem o rei atacante de se aproximar.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "force_block",
                title: "Aproxime a Dama e force o bloqueio do peão central",
                fen: "8/8/8/8/2Q5/8/4p3/4k2K w - - 0 1",
                goal: "win",
                primary_uci: "c4c3",
                equivalent_ucis: &["c4d4", "c4c1", "c4d3"],
                hint: "Dê xeque (Dc3+ ou Dd4+) ou crave o peão para forçar o Rei preto a ocupar e1 e liberar seu rei em h1.",
                explanation: "1.Dc3+! (ou 1.Dd4/Dc1+) inicia o ciclo clássico de aproximação da dama e do rei contra o peão central e2.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "queen_vs_rook",
        title: "Dama contra torre",
        level: "advanced",
        category: "Finais de damas",
        goal: "win",
        start_fen: "4k3/3r4/4K3/8/8/8/8/Q7 w - - 0 1",
        summary: "Posição de Philidor (D vs. T), quebra da defesa de 3ª fileira e separação da torre do rei com ataques duplos.",
        theory_explanation: "Sem peões, Dama contra Torre é vitória teórica (embora exija técnica fina dentro da regra dos 50 lances!). O defensor começa com a defesa de 3ª fileira mantendo a torre perto do rei; o atacante empurra o conjunto para a borda até alcançar a Posição de Philidor e usa triangulação da dama para forçar a torre a se afastar do rei e cair num garfo.",
        key_principles: &[
            "Empurre o rei e a torre defensores até a borda mantendo o seu rei em oposição.",
            "Na Posição de Philidor, triangule com a Dama para colocar o defensor em zugzwang e forçar a torre a se afastar.",
            "Assim que a torre se afastar do rei, use ataques duplos (xeques que atacam a torre) para capturá-la.",
        ],
        technique_checklist: &[
            "Evitar cair em xeques de afogamento da torre (torre louca).",
            "Monitorar o relógio de 50 lances em conversões longas (Syzygy DTZ ajuda muito!).",
        ],
        common_mistakes: &[
            "Capturar a torre em posição de afogamento instantâneo.",
            "Dar xeques aleatórios sem reduzir o espaço do conjunto Rei+Torre.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "a1a8",
                comment: "1.Da8+! obriga 1...Td8 na borda, preparando a escada de xeques que separa a torre do rei!",
            },
            DemoMoveSpec {
                uci: "d7d8",
                comment: "1...Td8 única resposta legal para evitar mate imediato.",
            },
            DemoMoveSpec {
                uci: "a8c6",
                comment: "2.Dc6+! Rf8 3.Dc5+ Rg8 4.Dg5+ aplica ataque duplo sobre o rei e a torre em d8!",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Mecanismo de vitória na Posição de Philidor (D vs T)",
            question: "Quando o Rei e a Torre defensores ficam encostados na borda em oposição ao Rei atacante, como a Dama quebra a defesa?",
            options: &[
                "Sacrificando a dama pela torre",
                "Usando triangulação da dama para colocar o defensor em zugzwang e forçar a torre a se separar do rei",
                "Afastando o próprio rei para a 1ª fileira",
            ],
            correct_index: 1,
            explanation: "A triangulação da dama transfere a vez ao defensor; quando a torre é obrigada a sair de perto do rei, cai em garfos geométricos.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "pinned_rook_mate",
                title: "Quebre a defesa na Posição de Philidor (D vs T)",
                fen: "4k3/3r4/4K3/8/8/8/8/Q7 w - - 0 1",
                goal: "win",
                primary_uci: "a1a8",
                equivalent_ucis: &["a1h8"],
                hint: "Dê xeque na 8ª fileira para forçar a torre a recuar à borda e iniciar o garfo decisivo!",
                explanation: "1.Da8+! (ou 1.Dh8+) força 1...Td8 2.Dc6+ Rf8 3.Dc5+ Rg8 4.Dg5+ ganhando a torre!",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "queen_endgames",
        title: "Finais de damas",
        level: "advanced",
        category: "Finais de damas",
        goal: "win",
        start_fen: "6k1/8/6P1/5KQ1/8/8/8/2q5 w - - 0 1",
        summary: "Centralização da dama, busca por abrigos contra xeque perpétuo e troca forçada de damas em momento favorável.",
        theory_explanation: "Finais de damas são os mais táticos e propensos a reviravoltas por xeque perpétuo. A dama centralizada é muito mais forte que uma dama passiva na borda; para converter um peão passado, procure abrigos para o seu rei e oportunidades de forçar a troca de damas em um final de peões ganho.",
        key_principles: &[
            "Centralize a dama: do centro ela controla até 27 casas, apoia o peão e bloqueia xeques adversários.",
            "Antes de avançar o peão, identifique uma casa de abrigo para seu rei contra perpétuos.",
            "Sempre procure contra-xeques que forcem a troca de damas rumo a um final de peões vencido.",
        ],
        technique_checklist: &[
            "Calcular se o rei atacante consegue cruzar os xeques até uma casa protegida.",
            "Checar se a troca de damas produz um final de peões realmente ganho (oposição/quadrado!).",
        ],
        common_mistakes: &[
            "Avançar o peão deixando o próprio rei totalmente exposto a xeque perpétuo.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "g5d8",
                comment: "1.Dd8+! força 1...Rg7 2.Df6+ (ou 1.Df6 seguido de mate/troca) mantendo controle total sem dar nenhum xeque às Pretas!",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Prioridade em finais de damas",
            question: "Com um peão passado a mais em um final de damas, qual fator frequentemente decide entre vitória e empate?",
            options: &[
                "A cor das casas onde estão os peões",
                "Segurança do rei contra xeque perpétuo e centralização da dama para cobrir xeques",
                "Ter mais peões na ala da dama",
            ],
            correct_index: 1,
            explanation: "A exposição do rei ao perpétuo e o domínio central da dama definem se o peão extra pode avançar com segurança.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "centralize_check",
                title: "Domine com xeque preciso e force a vitória",
                fen: "6k1/8/6P1/5KQ1/8/8/8/2q5 w - - 0 1",
                goal: "win",
                primary_uci: "g5d8",
                equivalent_ucis: &["g5c1"],
                hint: "Observe também a possibilidade tática direta: a Dama preta em c1 está na mesma diagonal da Dama branca!",
                explanation: "1.Dxc1! captura a dama adversária imediatamente (ou 1.Dd8+ Rg7 2.Df6+ vencendo), ilustrando a vigilância tática obrigatória em finais de damas.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "fortresses",
        title: "Fortalezas",
        level: "advanced",
        category: "Defesa e técnica",
        goal: "draw",
        start_fen: "8/8/2k5/1p1p4/1P1P4/2b5/8/1K1Q4 b - - 0 1",
        summary: "Construa e reconheça fortalezas inexpugnáveis com desvantagem material (ex.: Bispo + cadeia de peões contra Dama).",
        theory_explanation: "Uma fortaleza é uma configuração defensiva estável na qual o lado em vantagem material (mesmo com Dama contra Peça Menor ou Torre) não possui nenhum plano de ruptura ou invasão. Reconhecer fortalezas permite salvar meio ponto em posições difíceis e também alerta o atacante para NÃO simplificar entrando numa fortaleza!",
        key_principles: &[
            "Feche todos os pontos de entrada do rei adversário com uma cadeia de peões estável.",
            "Proteja a base da cadeia de peões com sua peça menor e oscile com o rei em espera.",
            "Cuidado com zugzwang: garanta sempre pelo menos duas casas de espera seguras.",
        ],
        technique_checklist: &[
            "Verificar se o atacante tem algum sacrifício de ruptura que destrua a barreira.",
            "Manter a peça defensora protegida pelo rei ou fora de ataques duplos.",
        ],
        common_mistakes: &[
            "Avançar um peão da fortaleza sem necessidade, abrindo uma brecha fatal para o rei inimigo.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "c3b4",
                comment: "1...Bxb4! (ou espera sólida 1...Rd6) consolida a barreira de casas escuras impedindo o progresso do Rei e da Dama brancos.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Manutenção de uma fortaleza",
            question: "Depois que uma fortaleza está completamente montada contra material superior, qual é a estratégia correta do defensor?",
            options: &[
                "Avançar os peões da fortaleza para tentar ganhar espaço",
                "Fazer lances de espera seguros sem criar fraquezas nem abrir pontos de entrada",
                "Trocar a última peça menor para jogar só com rei e peões",
            ],
            correct_index: 1,
            explanation: "A força da fortaleza está na imobilidade segura da barreira; mexer peões sem necessidade costuma abrir acesso ao rei atacante.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "hold_fortress",
                title: "Mantenha a fortaleza de Bispo e Peões contra Dama",
                fen: "8/8/2k5/1p1p4/1P1P4/2b5/8/1K1Q4 b - - 0 1",
                goal: "draw",
                primary_uci: "c3b4",
                equivalent_ucis: &["c6d6", "c6b6"],
                hint: "Mantenha o bloqueio ou elimine o peão solto mantendo o controle total das casas escuras.",
                explanation: "1...Bxb4 (ou espera sólida 1...Rd6/Rb6) mantém o rei branco bloqueado e preserva uma defesa sólida.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "minor_piece_endgames",
        title: "Finais de peças menores",
        level: "advanced",
        category: "Finais de peças menores",
        goal: "win",
        start_fen: "6k1/5ppp/8/4B3/3B4/8/5PPP/6K1 w - - 0 1",
        summary: "Domínio do par de bispos, batalhas de peças menores múltiplas e criação de segunda fraqueza.",
        theory_explanation: "Em finais com múltiplas peças menores (dois bispos contra bispo e cavalo, ou dois cavalos), o par de bispos controla todas as casas do tabuleiro e restringe drasticamente os saltos dos cavalos. A técnica padrão combina centralização do rei, ganho de espaço e abertura de uma segunda frente.",
        key_principles: &[
            "Com par de bispos, preserve a fluidez estrutural e troque um bispo apenas quando a simplificação for claramente ganha.",
            "Restrinja o cavalo adversário retirando seus pontos de apoio com seus peões e bispos.",
            "Ative o rei antes de iniciar operações definitivas de ruptura.",
        ],
        technique_checklist: &[
            "Comparar atividade de cada peça menor antes de propor trocas.",
            "Evitar ficar com bispo mau bloqueado pelos próprios peões.",
        ],
        common_mistakes: &[
            "Ceder o par de bispos sem compensação estrutural ou de tempo.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "g1f1",
                comment: "1.Rf1! inicia imediatamente a marcha do Rei rumo ao centro (e2-d3) para cooperar com o par de bispos.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Vantagem do par de bispos no final",
            question: "Por que o par de bispos costuma se tornar ainda mais forte à medida que peças pesadas são trocadas?",
            options: &[
                "Porque os bispos podem pular sobre peões no final",
                "Porque a redução de peças abre diagonais longas em ambos os flancos, multiplicando o alcance do par",
                "Porque dois bispos sempre dão mate em 5 lances",
            ],
            correct_index: 1,
            explanation: "Com menos peças no tabuleiro, os dois bispos dominam simultaneamente casas claras e escuras nos dois flancos.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "activate_king_pair",
                title: "Centralize o rei para potencializar o par de bispos",
                fen: "6k1/5ppp/8/4B3/3B4/8/5PPP/6K1 w - - 0 1",
                goal: "win",
                primary_uci: "g1f1",
                equivalent_ucis: &["g2g4", "f2f4"],
                hint: "Em finais técnicos, o rei é uma peça de ataque — traga-o imediatamente para o centro!",
                explanation: "1.Rf1! ativa o rei rumo ao centro em perfeita harmonia com o par de bispos.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "converting_advantage",
        title: "Conversão de vantagem material e posicional",
        level: "advanced",
        category: "Técnica competitiva",
        goal: "win",
        start_fen: "8/p4pk1/1p4p1/8/2P5/1P3P2/P5PP/6K1 w - - 0 1",
        summary: "Princípio das duas fraquezas, 'não ter pressa', profilaxia e simplificação calculada.",
        theory_explanation: "Converter uma vantagem no final exige disciplina técnica: aplique o princípio de Shereshevsky ('não tenha pressa' quando o adversário não tem contrajogo), melhore todas as suas peças ao máximo, impeça o contrajogo adversário (profilaxia) e crie uma segunda fraqueza no lado oposto para sobrecarregar a defesa.",
        key_principles: &[
            "Princípio das duas fraquezas: uma única fraqueza costuma ser defensável; abra uma segunda frente longe dela.",
            "Profilaxia antes da ação: corte o contrajogo inimigo antes de executar seu plano vencedor.",
            "Simplifique apenas para finais concretamente calculados como ganhos (nunca entre em empates teóricos!).",
        ],
        technique_checklist: &[
            "Centralizar o rei antes de criar o peão passado da maioria.",
            "Checar se a simplificação evita bispos de cores opostas ou fortalezas.",
        ],
        common_mistakes: &[
            "Apressar a ruptura com o rei ainda passivo na 1ª fileira.",
            "Permitir contrajogo desnecessário por falta de profilaxia.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "g1f2",
                comment: "1.Rf2! centraliza o rei antes de mobilizar a maioria de 3 contra 2 na ala da dama.",
            },
            DemoMoveSpec {
                uci: "g7f6",
                comment: "1...Rf6 também corre para o centro.",
            },
            DemoMoveSpec {
                uci: "f2e3",
                comment: "2.Re3! domina o centro; depois b4-c5 criará um peão passado distante na ala da dama.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Princípio das duas fraquezas",
            question: "Por que abrir uma segunda fraqueza no outro flanco é tão eficaz para converter vantagens no final?",
            options: &[
                "Porque dobra o valor material dos peões",
                "Porque estica as peças defensoras em duas frentes distantes até o colapso da coordenação",
                "Porque evita a necessidade de ativar o rei",
            ],
            correct_index: 1,
            explanation: "O defensor consegue cobrir uma fraqueza concentrando suas peças, mas não consegue defender duas frentes simultâneas distantes.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "king_first",
                title: "Aplique a técnica correta de conversão: rei ao centro",
                fen: "8/p4pk1/1p4p1/8/2P5/1P3P2/P5PP/6K1 w - - 0 1",
                goal: "win",
                primary_uci: "g1f2",
                equivalent_ucis: &["b3b4"],
                hint: "Você tem maioria de 3 contra 2 na ala da dama — traga o rei para o centro imediatamente!",
                explanation: "1.Rf2! centraliza o rei antes de avançar a maioria da ala da dama, preparando um peão passado distante decisivo.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "middlegame_to_endgame",
        title: "Transição do meio-jogo para o final",
        level: "advanced",
        category: "Técnica competitiva",
        goal: "win",
        start_fen: "3q2k1/5ppp/4p3/3pP3/3P4/4Q3/5PPP/6K1 w - - 0 1",
        summary: "Avalie com precisão quando trocar damas/peças para entrar em um final favorável e quando manter a tensão.",
        theory_explanation: "A transição do meio-jogo para o final exige avaliar a estrutura resultante ANTES de executar as trocas: melhor estrutura de peões, peão passado potencial, atividade imediata do rei e superioridade da peça menor remanescente determinam quem se beneficia da simplificação.",
        key_principles: &[
            "Troque peças quando sua vantagem estrutural ou material se tornar mais clara sem o perigo de contra-ataque ao rei.",
            "Recuse trocas se o adversário ficar com um final melhor ou alcançar uma fortaleza/empate teórico.",
            "Transforme vantagens dinâmicas (iniciativa/ataque) em vantagens estáticas (peão passado/estrutura) na transição.",
        ],
        technique_checklist: &[
            "Visualizar o esqueleto de peões e a velocidade dos dois reis após a troca de damas.",
        ],
        common_mistakes: &[
            "Trocar damas automaticamente com um peão a mais entrando em um final de torres empatado ou bispos de cores opostas.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "e3c3",
                comment: "1.Dc3! mantém o domínio da coluna aberta c e impede que as Pretas se ativem, preparando a transição favorável no momento certo.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Critério de transição para o final",
            question: "Antes de forçar a troca de damas entrando no final, qual verificação é indispensável?",
            options: &[
                "Apenas contar se o material em pontos é igual",
                "Avaliar estrutura de peões, peças remanescentes, atividade dos reis e possíveis fortalezas",
                "Verificar se a abertura foi aberta ou fechada",
            ],
            correct_index: 1,
            explanation: "Finais com material igual podem ser completamente ganhos ou perdidos conforme estrutura, atividade do rei e tipo de peças.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "transition_control",
                title: "Domine a coluna aberta antes da transição",
                fen: "3q2k1/5ppp/4p3/3pP3/3P4/4Q3/5PPP/6K1 w - - 0 1",
                goal: "find_best",
                primary_uci: "e3c3",
                equivalent_ucis: &["e3a3", "e3b3", "g2g3"],
                hint: "Controle a coluna c aberta com a dama antes de decidir o momento da simplificação.",
                explanation: "1.Dc3! assume o controle da única coluna aberta e prepara a entrada favorável no final.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "defending_difficult",
        title: "Defesa de posições difíceis",
        level: "advanced",
        category: "Defesa e técnica",
        goal: "draw",
        start_fen: "8/8/5pk1/6p1/8/4R1P1/5P1K/r7 b - - 0 1",
        summary: "Defesa ativa a todo custo, troca de peões para reduzir o potencial vencedor e contra-jogo imediato.",
        theory_explanation: "Em finais inferiores, passividade quase sempre leva à derrota lenta. A defesa prática moderna prioriza atividade máxima das peças (especialmente torres e rei), troca estratégica de peões (cada par de peões trocado aproxima o empate) e simplificação para finais teoricamente empatados (como Philidor ou 3v2 na mesma ala).",
        key_principles: &[
            "Na defesa, troque peões — evite trocar peças se o final de peões resultante for perdido!",
            "Prefira sacrificar um peão por atividade de torre do que ficar amarrado na defesa passiva.",
            "Procure constantemente temas de afogamento, xeque perpétuo ou redução para posições teóricas conhecidas.",
        ],
        technique_checklist: &[
            "Identificar qual troca de peões reduz a vantagem do atacante a um final empatado.",
            "Ativar a torre na 2ª/7ª fileira ou por trás dos peões inimigos.",
        ],
        common_mistakes: &[
            "Colar a torre atrás dos próprios peões esperando passivamente a invasão do rei adversário.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "a1a2",
                comment: "1...Ta2! (ou 1...g4!) ativa imediatamente a torre na 2ª fileira amarrando f2 e impedindo o rei branco de progredir livremente.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Regra prática da defesa em finais inferiores",
            question: "Com um peão a menos em um final de torres, qual objetivo estratégico geralmente aumenta mais suas chances de empate?",
            options: &[
                "Trocar torres para entrar em final de peões com um peão a menos",
                "Manter a torre ativa, pressionar os peões inimigos e buscar trocas de peões",
                "Recuar o rei para o canto e esperar",
            ],
            correct_index: 1,
            explanation: "Trocar peões diminui a massa crítica para o atacante vencer, enquanto a torre ativa gera contra-jogo contínuo.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "active_defense",
                title: "Defesa ativa: domine a 2ª fileira",
                fen: "8/8/5pk1/6p1/8/4R1P1/5P1K/r7 b - - 0 1",
                goal: "draw",
                primary_uci: "a1a2",
                equivalent_ucis: &["g5g4", "g6f5"],
                hint: "Não fique passivo: invada a 2ª fileira atacando f2 ou fixe a estrutura com ...g4.",
                explanation: "1...Ta2! amarra o peão f2 e mantém a torre preta em atividade máxima.",
            },
        ],
    },

    // ========================================================================
    // NÍVEL ESPECIALISTA (6 MÓDULOS)
    // ========================================================================
    EndgameModuleSpec {
        slug: "kbn_vs_k",
        title: "Mate de bispo e cavalo",
        level: "specialist",
        category: "Técnica especialista",
        goal: "mate",
        start_fen: "7k/4N3/6K1/8/5B2/8/8/8 w - - 0 1",
        summary: "Empurre o rei ao canto da mesma cor do bispo usando a manobra em 'W' do cavalo dentro da regra dos 50 lances.",
        theory_explanation: "O mate de Bispo e Cavalo contra Rei só pode ser forçado no canto da MESMA COR do bispo (no caso de bispo de casas claras: a8 ou h1; bispo escuro: h8 ou a1). A técnica de Delétang/manobra 'W' conduz o rei do canto errado até o canto vencedor ao longo da borda em no máximo 33 lances — sempre dentro da regra dos 50 lances.",
        key_principles: &[
            "Identifique imediatamente os dois cantos da mesma cor do seu bispo.",
            "Para expulsar o rei inimigo do canto errado, o cavalo executa o padrão em 'W' controlando as casas da cor oposta ao bispo.",
            "Mantenha o seu rei centralizado e próximo para bloquear as tentativas de fuga pelo centro.",
        ],
        technique_checklist: &[
            "Confirmar se o canto atual tem a cor do bispo (h8 é casa escura e o Bispo em f4 é de casas escuras).",
            "Evitar afogamento no canto nos últimos 2 lances do mate.",
        ],
        common_mistakes: &[
            "Tentar dar mate no canto de cor oposta ao bispo (matematicamente impossível!).",
            "Perder o controle da casa de fuga lateral e deixar o rei escapar de volta ao centro.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "f4e5",
                comment: "1.Be5# conclui o mate clássico no canto escuro h8 (mesma cor do Bispo): o Rei em g6 cobre g7/h7 e o Cavalo em e7 controla g8!",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "O canto vencedor em Bispo e Cavalo",
            question: "Com Bispo de casas claras e Cavalo contra Rei solitário, em quais cantos é possível forçar o xeque-mate?",
            options: &[
                "Em qualquer um dos quatro cantos",
                "Apenas em a8 ou h1 (os dois cantos de casas claras)",
                "Apenas em h8 ou a1 (os dois cantos de casas escuras)",
            ],
            correct_index: 1,
            explanation: "O bispo precisa controlar a casa do canto para o lance final de mate, portanto o canto obrigatório é sempre da cor do bispo.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "mate_corner",
                title: "Aplique o mate final de Bispo e Cavalo no canto certo",
                fen: "7k/4N3/6K1/8/5B2/8/8/8 w - - 0 1",
                goal: "mate",
                primary_uci: "f4e5",
                equivalent_ucis: &[],
                hint: "h8 é casa escura e seu Bispo em f4 também é de casas escuras; o Cavalo em e7 já cobre g8!",
                explanation: "1.Be5# aplica xeque-mate exato na diagonal a1–h8 no canto da cor do bispo!",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "classic_studies_saavedra_reti",
        title: "Estudos clássicos: Saavedra e Réti",
        level: "specialist",
        category: "Estudos clássicos",
        goal: "win",
        start_fen: "8/8/1KP5/3r4/8/8/8/k7 w - - 0 1",
        summary: "Os dois estudos mais célebres da história do xadrez: subpromoção a Torre de Saavedra (1895) e a perseguição diagonal de Réti (1921).",
        theory_explanation: "Estudos clássicos em domínio público treinam geometria pura e cálculo preciso. No Estudo de Saavedra (1895), após a escada de xeques da torre preta, 6.c8=D?? permite 6...Td4+! 7.Dxd4 afogamento — apenas a subpromoção 6.c8=T! vence! No Estudo de Réti (1921), o Rei branco em h8 persegue simultaneamente o peão h5 e o apoio ao próprio peão c6 caminhando na diagonal g7–f6–e5.",
        key_principles: &[
            "Saavedra: desça o rei em zigue-zague evitando cravadas/garfos e subpromova 6.c8=T! ameaçando Ta8# contra o truque de afogamento.",
            "Réti: no tabuleiro de xadrez, a diagonal percorre duas direções simultaneamente em apenas um lance por casa (geometria de Chebyshev).",
            "Calcule sempre os recursos de afogamento do adversário antes de coroar.",
        ],
        technique_checklist: &[
            "Saavedra: verificar 6.c8=T! Ta4 7.Rb3! (ataque duplo em Ta4 e Tc1#!).",
            "Réti: mover o Rei na diagonal visando simultaneamente entrar no quadrado do peão preto e apoiar c6.",
        ],
        common_mistakes: &[
            "No estudo de Saavedra, promover 6.c8=D?? caindo em 6...Td4+! 7.Dxd4 afogamento.",
            "No estudo de Réti, perseguir em linha reta (1.Rg8??) em vez de 1.Rg7! na diagonal.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "c6c7",
                comment: "1.c7! (Estudo de Saavedra, 1895) inicia a corrida decisiva contra a torre preta.",
            },
            DemoMoveSpec {
                uci: "d5d6",
                comment: "1...Td6+ tenta deter o peão dando xeques.",
            },
            DemoMoveSpec {
                uci: "b6b5",
                comment: "2.Rb5! (não 2.Rc5?? Td1! empatando).",
            },
            DemoMoveSpec {
                uci: "d6d5",
                comment: "2...Td5+ insiste nos xeques verticais.",
            },
            DemoMoveSpec {
                uci: "b5b4",
                comment: "3.Rb4! mantém o caminho livre para c2.",
            },
            DemoMoveSpec {
                uci: "d5d4",
                comment: "3...Td4+ continua a perseguição.",
            },
            DemoMoveSpec {
                uci: "b4b3",
                comment: "4.Rb3! (evitando a coluna c!).",
            },
            DemoMoveSpec {
                uci: "d4d3",
                comment: "4...Td3+ último xeque antes de c2.",
            },
            DemoMoveSpec {
                uci: "b3c2",
                comment: "5.Rc2! ataca a torre e encerra os xeques!",
            },
            DemoMoveSpec {
                uci: "d3d4",
                comment: "5...Td4! prepara a armadilha genial 6.c8=D?? Tc4+! 7.Dxc4 afogamento!",
            },
            DemoMoveSpec {
                uci: "c7c8r",
                comment: "6.c8=T!! Subpromoção genial de Saavedra: ameaça 7.Ta8# e evita o afogamento!",
            },
            DemoMoveSpec {
                uci: "d4a4",
                comment: "6...Ta4 única defesa contra o mate em a8.",
            },
            DemoMoveSpec {
                uci: "c2b3",
                comment: "7.Rb3! ataca a torre em a4 e ameaça 8.Tc1# simultaneamente — vitória absoluta!",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "O segredo do Estudo de Saavedra",
            question: "Após 5...Td4! no Estudo de Saavedra (Rei branco c2, Peão c7, Rei preto a1, Torre d4), por que 6.c8=D?? falha e 6.c8=T! vence?",
            options: &[
                "Porque 6.c8=D?? leva 6...Tc4+! 7.Dxc4 com afogamento imediato do Rei preto em a1",
                "Porque a Torre se move mais rápido que a Dama até a8",
                "Porque 6.c8=D?? permite 6...Txa2+",
            ],
            correct_index: 0,
            explanation: "Com 6.c8=T!, a resposta 6...Tc4+ 7.Txc4 não afoga o Rei preto (pois a1 pode ir a a2!), além de ameaçar 7.Ta8#!",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "saavedra_underpromo",
                title: "Estudo de Saavedra (1895): o golpe de subpromoção",
                fen: "8/2P5/8/8/3r4/8/2K5/k7 w - - 0 1",
                goal: "win",
                primary_uci: "c7c8r",
                equivalent_ucis: &[],
                hint: "Se você promover a Dama, 1...Tc4+! força afogamento. Escolha a subpromoção genial!",
                explanation: "1.c8=T!! ameaça 2.Ta8# e vence após 1...Ta4 2.Rb3! (ou 1...Tc4+ 2.Txc4 sem afogamento!).",
            },
            ExerciseSpec {
                suffix: "reti_1921",
                title: "Estudo de Réti (1921): empate pela geometria diagonal",
                fen: "7K/8/k1P5/7p/8/8/8/8 w - - 0 1",
                goal: "draw",
                primary_uci: "h8g7",
                equivalent_ucis: &[],
                hint: "Caminhe na diagonal perseguindo o peão h5 e o apoio ao seu peão c6 ao mesmo tempo!",
                explanation: "1.Rg7! (Estudo de Réti, 1921): após 1...h4 2.Rf6 Rb6 3.Re5! o Rei branco ou entra no quadrado de h4 ou apoia c7, empatando miraculosamente!",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "complex_endgames",
        title: "Finais complexos",
        level: "specialist",
        category: "Técnica especialista",
        goal: "win",
        start_fen: "3r2k1/5ppp/4b3/8/3N4/8/5PPP/3R2K1 w - - 0 1",
        summary: "Coordenação de Torre + Peça Menor, desequilíbrios dinâmicos, cálculo de transformações e iniciativa no final.",
        theory_explanation: "Finais complexos (Torre + Peça Menor contra Torre + Peça Menor, ou estruturas assimétricas) combinam cálculo tático de meio-jogo com precisão estrutural de final. Avalie permanentemente a transição para o final puro de torres ou de peças menores antes de aceitar qualquer troca.",
        key_principles: &[
            "Coordene a torre com a peça menor para atacar o mesmo alvo (cravada, casa fraca ou 7ª fileira).",
            "Calcule a liquidação para final de peões ou final puro de torre antes de trocar.",
            "Iniciativa e atividade do rei compensam desequilíbrios estruturais.",
        ],
        technique_checklist: &[
            "Verificar táticas de cravada na coluna aberta envolvendo torre + peça menor.",
        ],
        common_mistakes: &[
            "Desligar o radar tático pensando que 'já estamos no final'.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "g1f1",
                comment: "1.Rf1! desarma imediatamente o mate na 1ª fileira (pois 1.Cxe6?? levaria 1...Txd1#!) e centraliza o rei antes de pressionar o bispo em e6.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Vigilância tática em finais complexos",
            question: "Na posição com Td1+Cd4 vs Td8+Be6 e reis em g1/g8 (sem respiro), por que 1.Cxe6?? é um erro grave?",
            options: &[
                "Porque perde um peão",
                "Porque leva 1...Txd1# (mate na 1ª fileira)!",
                "Porque permite um garfo de bispo",
            ],
            correct_index: 1,
            explanation: "Finais complexos com torres mantêm temas táticos letais como mate na última fileira e cravadas.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "avoid_backrank",
                title: "Desarme o mate na 1ª fileira mantendo a pressão",
                fen: "3r2k1/5ppp/4b3/8/3N4/8/5PPP/3R2K1 w - - 0 1",
                goal: "find_best",
                primary_uci: "g1f1",
                equivalent_ucis: &["f2f3", "h2h3", "g2g3"],
                hint: "NÃO jogue 1.Cxe6?? (leva Txd1#!). Desarme primeiro o tema da última fileira ativando o rei!",
                explanation: "1.Rf1! ativa o rei rumo ao centro, elimina o mate de gaveta e renova a ameaça real sobre e6/d8.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "advanced_defense",
        title: "Técnicas avançadas de defesa",
        level: "specialist",
        category: "Defesa e técnica",
        goal: "draw",
        start_fen: "8/6R1/8/8/8/6pk/5q2/7K w - - 0 1",
        summary: "Sacrifícios posicionais por atividade, afogamento tático de estudo ('Torre Louca') e contrajogo preciso sob pressão.",
        theory_explanation: "A defesa de nível especialista utiliza recursos táticos concretos — como sacrificar a torre em afogamento ('Torre Louca'), contra-atacar o rei adversário para obter perpétuo ou ceder um peão para atingir uma posição teórica de empate forçado.",
        key_principles: &[
            "Busque recursos de afogamento tático quando seu rei estiver com mobilidade nula.",
            "Prefira ceder material de forma controlada para entrar numa posição teórica empatada conhecida.",
            "Calcule até o fim antes de resignar posições aparentemente perdidas.",
        ],
        technique_checklist: &[
            "Checar todas as possibilidades de sacrifício forçante levando a afogamento ou perpétuo.",
        ],
        common_mistakes: &[
            "Aceitar derrota passiva sem verificar lances táticos de salvação (afogamento / troca forçada).",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "g7h7",
                comment: "1.Th7+! inicia o mecanismo da Torre Louca: o Rei branco em h1 está sem casas legais; se as Pretas capturarem a torre, ocorre afogamento imediato!",
            },
            DemoMoveSpec {
                uci: "h3g4",
                comment: "1...Rg4 tenta fugir dos xeques.",
            },
            DemoMoveSpec {
                uci: "h7g7",
                comment: "2.Tg7+ continua perseguindo o Rei preto em xeque perpétuo ou sacrifício de afogamento.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Recurso da 'Torre Louca'",
            question: "Em que consiste o tema defensivo avançado conhecido como 'Torre Louca'?",
            options: &[
                "Sacrificar a torre na abertura por dois peões",
                "Oferecer a torre continuamente em xeques porque a captura gera afogamento imediato",
                "Manter a torre na casa inicial durante todo o jogo",
            ],
            correct_index: 1,
            explanation: "Quando o rei defensor está sem casas legais, a torre pode perseguir o rei adversário em xeques intermináveis pois capturá-la empata por afogamento.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "mad_rook_draw",
                title: "Salve o empate com o recurso de afogamento (Torre Louca)",
                fen: "8/6R1/8/8/8/6pk/5q2/7K w - - 0 1",
                goal: "draw",
                primary_uci: "g7h7",
                equivalent_ucis: &[],
                hint: "Seu Rei em h1 não possui nenhuma casa legal! Inicie os xeques da Torre Louca na coluna h!",
                explanation: "1.Th7+! salva o empate forçado por xeque perpétuo / afogamento caso a torre seja capturada.",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "precise_calculation",
        title: "Problemas de cálculo preciso",
        level: "specialist",
        category: "Cálculo no final",
        goal: "win",
        start_fen: "7k/1p6/8/1P6/8/6p1/6P1/6K1 w - - 0 1",
        summary: "Corridas de peões ao milímetro, tempos únicos, promoção com xeque e precisão concreta sem atalhos.",
        theory_explanation: "No final, um único tempo decide entre vencer e perder. Problemas de cálculo preciso exigem contar corridas de peões lance a lance, verificar xeques na coroação (incluindo diagonais a1–h8 e a8–h1!) e rejeitar lances 'naturais' que falham por um único tempo.",
        key_principles: &[
            "Em corridas de peões, verifique sempre se a promoção ocorre com xeque ou controla a casa de promoção rival!",
            "Calcule toda a variante forçada até o final da sequência de xeques.",
            "Compare ordens de lances: às vezes um lance intermediário de rei ou peão muda completamente o resultado.",
        ],
        technique_checklist: &[
            "Checar se o rei adversário está na diagonal ou fileira da futura dama promovida.",
            "Contar a corrida exata em meios-lances.",
        ],
        common_mistakes: &[
            "Parar o cálculo no momento da promoção sem notar que o oponente também promove com xeque.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "g1f1",
                comment: "1.Rf1! evita ficar na 1ª fileira exposto a xeques e caminha para capturar g3 ou apoiar b5.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Detalhe fatal em corridas de peões",
            question: "Você e o adversário promovem a Dama em lances consecutivos. Qual fator tático decide imediatamente muitas dessas corridas?",
            options: &[
                "Quem tem mais peças capturadas fora do tabuleiro",
                "Promover com xeque ou com a nova dama controlando a casa de promoção do adversário",
                "A cor do peão promovido",
            ],
            correct_index: 1,
            explanation: "Um único xeque na promoção ou o controle da casa de coroação adversária costuma ganhar a nova dama ou dar mate forçado.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "promo_check_race",
                title: "Cálculo exato: vença a corrida promovendo com xeque",
                fen: "8/P7/8/8/8/8/6pk/4K3 w - - 0 1",
                goal: "win",
                primary_uci: "a7a8q",
                equivalent_ucis: &[],
                hint: "Promova já em a8 — observe que a nova dama controla a grande diagonal a8–h1 (incluindo g2 e h1)!",
                explanation: "1.a8=D! domina a grande diagonal a8–h1 impedindo 1...g1=D+ e vencendo imediatamente!",
            },
        ],
    },
    EndgameModuleSpec {
        slug: "gm_critical_endgames",
        title: "Posições críticas de partidas de grandes mestres",
        level: "specialist",
        category: "Clássicos de Mestres",
        goal: "win",
        start_fen: "8/5pk1/4p1p1/3pP2p/3P1P1P/4K1P1/8/8 w - - 0 1",
        summary: "Lições práticas inspiradas em finais históricos de domínio público (Capablanca, Rubinstein, Botvinnik) com avaliação moderna.",
        theory_explanation: "Estudar posições críticas clássicas revela como grandes mestres combinam técnica de rei, sacrifício de ruptura de peões e criação de peão passado protegido para quebrar bloqueios aparentemente simétricos. Os exemplos aqui apresentados são reconstruções didáticas originais inspiradas em princípios clássicos de domínio público.",
        key_principles: &[
            "Mesmo em estruturas fechadas de peões, procure rupturas temáticas (como f4-f5 ou g3-g4) para criar um peão passado.",
            "Combine o conceito de rei ativo com o cálculo concreto da corrida de peões resultante da ruptura.",
            "Valide sempre linhas críticas complexas no Stockfish ou em tablebases Syzygy quando <= 7 peças.",
        ],
        technique_checklist: &[
            "Avaliar o impacto estrutural de uma ruptura antes de empurrar o peão.",
            "Confirmar se a penetração do rei adversário está sob controle.",
        ],
        common_mistakes: &[
            "Aceitar empate prematuro em finais de peões fechados sem calcular sacrifícios de ruptura.",
        ],
        demo_moves: &[
            DemoMoveSpec {
                uci: "e3d3",
                comment: "1.Rd3 (ou preparação com f5/g4 no momento oportuno) ilustra a manobra paciente de melhoria máxima do rei antes da ruptura.",
            },
        ],
        checkpoint: CheckpointSpec {
            title: "Lição clássica de finais de grandes mestres",
            question: "Qual combinação de fatores define a maestria em finais críticos de partidas de grandes mestres?",
            options: &[
                "Jogar rápido para pressionar o relógio sem calcular",
                "Integração entre princípios estratégicos (rei ativo, duas fraquezas) e cálculo concreto exato",
                "Evitar sempre trocas de torres",
            ],
            correct_index: 1,
            explanation: "A técnica de grande mestre une a orientação estratégica clara com verificação concreta das variantes críticas.",
        },
        exercises: &[
            ExerciseSpec {
                suffix: "gm_break",
                title: "Invasão clássica de rei em final crítico de grandes mestres",
                fen: "8/6k1/5p2/5P1p/7P/5K2/8/8 w - - 0 1",
                goal: "win",
                primary_uci: "f3e4",
                equivalent_ucis: &["f3f4"],
                hint: "Ative imediatamente o Rei branco rumo ao centro (e4–d5–c6/e6) para explorar a passividade do rei preto!",
                explanation: "1.Re4! (ou 1.Rf4!) conquista espaço central decisivo antes que o rei preto possa organizar resistência.",
            },
        ],
    },
];
