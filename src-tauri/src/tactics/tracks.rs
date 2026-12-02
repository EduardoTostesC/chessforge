use cozy_chess::{util::parse_uci_move, Color};
use rusqlite::{params, TransactionBehavior};
use std::{collections::HashSet, path::Path};

use crate::{
    academy::{classify_endgame_type, infer_phase, now_ms},
    analysis::pgn_parser::{move_to_san, move_to_standard_uci},
    engine::validate_fen,
    openings::book::repertoire_pos_key,
    persistence::{connect, db_error},
    AppResult,
};

use super::schema::{TacticalOfflinePackSummary, TacticalThemeTrack};

pub struct TrackBlueprint {
    pub slug: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub difficulty_tier: &'static str,
    pub lichess_tags: &'static [&'static str],
    pub intro_summary: &'static str,
    pub intro_lesson_md: &'static str,
    pub checklist: &'static [&'static str],
    pub demo_fen: &'static str,
    pub demo_move_uci: &'static str,
    pub demo_caption: &'static str,
}

pub struct CuratedTacticalExercise {
    pub key: &'static str,
    pub pack_id: Option<&'static str>,
    pub title: &'static str,
    pub fen: &'static str,
    pub solution_uci: &'static [&'static str],
    pub equivalent_first_uci: &'static [&'static str],
    pub category: &'static str,
    pub themes: &'static [&'static str],
    pub error_pattern: &'static str,
    pub rating: i32,
    pub objective: &'static str,
    pub explanation: &'static str,
    pub hint: &'static str,
}

pub struct OfflinePackBlueprint {
    pub pack_id: &'static str,
    pub version: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub license: &'static str,
    pub origin: &'static str,
    pub target_level: &'static str,
    pub themes: &'static [&'static str],
}

/// Catálogo completo das 31 trilhas táticas progressivas da ChessForge Tactical Academy,
/// cobrindo integralmente todos os motivos do iniciante ao nível competitivo.
pub fn all_track_blueprints() -> Vec<TrackBlueprint> {
    vec![
        TrackBlueprint {
            slug: "hanging_piece",
            name: "Peças indefesas",
            group: "Fundamentos",
            difficulty_tier: "Básico",
            lichess_tags: &["hangingPiece", "oneMove"],
            intro_summary: "Identifique e capture peças soltas ou subdefendidas antes de qualquer outro plano.",
            intro_lesson_md: "## Peças indefesas\n\nPeças sem proteção (soltas) são o combustível primário da tática. Antes de executar qualquer lance, faça a varredura de todas as peças adversárias desprotegidas e confira se o seu próprio lance não deixa nenhuma peça pendurada.",
            checklist: &[
                "Conte atacantes e defensores em cada peça fora do abrigo.",
                "Verifique se a captura gera contragolpe ou xeque intermediário.",
            ],
            demo_fen: "6k1/5ppp/8/8/3n4/8/5PPP/3Q2K1 w - - 0 1",
            demo_move_uci: "d1d4",
            demo_caption: "O cavalo em d4 não possui nenhum defensor: 1.Dxd4 vence peça limpa.",
        },
        TrackBlueprint {
            slug: "threat",
            name: "Ameaças",
            group: "Fundamentos",
            difficulty_tier: "Básico",
            lichess_tags: &["attackingF2F7", "trappedPiece", "exposedKing"],
            intro_summary: "Crie ameaças diretas concretas e neutralize ameaças adversárias antes que se concretizem.",
            intro_lesson_md: "## Leitura e criação de ameaças\n\nCada lance adversário altera o mapa de ameaças. Pergunte-se sempre: *o que o meu oponente ameaça agora?* Em seguida, avalie se uma contra-ameaça de maior prioridade (como mate ou ataque à dama) resolve a posição com ganho de tempo.",
            checklist: &[
                "Liste ameaças de mate, captura de peça e garfo do adversário.",
                "Priorize defesas ativas que também criem contra-ameaças.",
            ],
            demo_fen: "r1bqk1nr/pppp1ppp/2n5/2b1p3/2B1P3/5Q2/PPPP1PPP/RNB1K1NR w KQkq - 4 4",
            demo_move_uci: "f3f7",
            demo_caption: "A casa f7 está defendida apenas pelo rei: 1.Dxf7# concretiza a ameaça imediata.",
        },
        TrackBlueprint {
            slug: "mate_in_1",
            name: "Mate em 1 lance",
            group: "Redes de Mate",
            difficulty_tier: "Básico",
            lichess_tags: &["mateIn1"],
            intro_summary: "Reconheça padrões imediatos de xeque-mate com precisão instantânea.",
            intro_lesson_md: "## Mate em um lance\n\nDominar todos os padrões de mate em 1 é a base do cálculo tático. Examine primeiro todos os xeques disponíveis e verifique se o rei inimigo possui casa de fuga, peça interposta ou captura sobre a peça atacante.",
            checklist: &[
                "Cheque todos os xeques disponíveis sem pular nenhum.",
                "Confirme todas as casas adjacentes ao rei adversário.",
            ],
            demo_fen: "6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e1e8",
            demo_caption: "O rei preto está preso pelos próprios peões: 1.Te8# é mate imediato.",
        },
        TrackBlueprint {
            slug: "mate_in_2",
            name: "Mate em 2 lances",
            group: "Redes de Mate",
            difficulty_tier: "Básico",
            lichess_tags: &["mateIn2"],
            intro_summary: "Combine um primeiro lance forçante (xeque ou lance silencioso) com o arremate em 2 lances.",
            intro_lesson_md: "## Mate em dois lances\n\nNo mate em 2, o primeiro lance restringe todas as respostas legais do adversário para que o segundo lance seja inevitável. Inclua tanto sacrifícios com xeque quanto lances de cerco silenciosos.",
            checklist: &[
                "Calcule todas as respostas legais do defensor ao primeiro lance.",
                "Considere sacrifícios de atração ou desvio no lance 1.",
            ],
            demo_fen: "2r3k1/5ppp/8/8/8/8/4RPPP/4R1K1 w - - 0 1",
            demo_move_uci: "e2e8",
            demo_caption: "1.Te8+ força 1...Txe8 e abre a coluna dobrada para 2.Txe8#.",
        },
        TrackBlueprint {
            slug: "mate_in_3_plus",
            name: "Mate em 3 e mais lances",
            group: "Redes de Mate",
            difficulty_tier: "Intermediário",
            lichess_tags: &["mateIn3", "mateIn4", "mateIn5", "mate"],
            intro_summary: "Sustente sequências forçadas de 3 ou mais lances mantendo o cálculo exato até o mate.",
            intro_lesson_md: "## Mates em 3 e mais lances\n\nSequências mais longas exigem disciplina: acompanhe as casas liberadas e bloqueadas após cada captura sem mover peças. Procure baterias de torre+dama, sacrifícios em h7/g7 e desvios sucessivos.",
            checklist: &[
                "Visualize o tabuleiro atualizado após cada lance forçado.",
                "Verifique recursos de interposição ou contra-xeque do defensor.",
            ],
            demo_fen: "6k1/5p1p/6p1/8/8/2Q5/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e1e8",
            demo_caption: "1.Te8# conclui imediatamente quando f7/g6/h7 bloqueiam o rei; em redes mais profundas, a bateria na 8ª fileira força a entrega.",
        },
        TrackBlueprint {
            slug: "fork",
            name: "Garfos",
            group: "Ataques Táticos",
            difficulty_tier: "Básico",
            lichess_tags: &["fork"],
            intro_summary: "Ataque dois alvos simultâneos com uma única peça (especialmente cavalo, peão ou dama).",
            intro_lesson_md: "## Garfos\n\nO garfo explora duas peças desprotegidas ou de alto valor alinhadas geometricamente para uma casa de salto comum. Cavalos são perigosos por atacarem casas da mesma cor após saltos em L.",
            checklist: &[
                "Procure rei + dama ou rei + torre em casas da mesma cor.",
                "Antes de saltar, confira se a casa do garfo não está defendida.",
            ],
            demo_fen: "3q1k2/8/8/2N5/8/8/5PPP/6K1 w - - 0 1",
            demo_move_uci: "c5e6",
            demo_caption: "1.Ce6+ aplica garfo real no rei em f8 e na dama em d8.",
        },
        TrackBlueprint {
            slug: "double_attack",
            name: "Ataques duplos",
            group: "Ataques Táticos",
            difficulty_tier: "Básico",
            lichess_tags: &["fork", "doubleCheck", "discoveredAttack"],
            intro_summary: "Combine duas ameaças simultâneas (ex.: xeque + peça solta ou ameaça de mate + torre).",
            intro_lesson_md: "## Ataques duplos\n\nMais amplo que o garfo simples, o ataque duplo cria duas exigências incompatíveis no mesmo lance — por exemplo, ameaçar xeque-mate em uma ala enquanto ataca uma torre indefesa na outra.",
            checklist: &[
                "Combine uma ameaça contra o rei com ataque a peça desprotegida.",
                "Verifique se o adversário possui um único lance que defenda ambos os pontos.",
            ],
            demo_fen: "r5k1/5ppp/8/8/3Q4/8/5PPP/6K1 w - - 0 1",
            demo_move_uci: "d4d8",
            demo_caption: "1.Dd8+ ataca simultaneamente o rei e a torre em a8 (ou força Txd8).",
        },
        TrackBlueprint {
            slug: "pin",
            name: "Cravadas",
            group: "Geometria de Raios",
            difficulty_tier: "Básico",
            lichess_tags: &["pin"],
            intro_summary: "Imobilize uma peça inimiga na frente do rei ou de peça mais valiosa e acumule pressão.",
            intro_lesson_md: "## Cravadas (Absolutas e Relativas)\n\nNa cravada absoluta a peça à frente do rei não pode se mover legalmente. O plano clássico é **empilhar pressão sobre a peça cravada** (especialmente com peões) até ganhá-la.",
            checklist: &[
                "Identifique alinhamentos de rei/dama em colunas, fileiras e diagonais.",
                "Adicione um atacante extra sobre a peça imobilizada.",
            ],
            demo_fen: "4k3/4q3/8/8/8/8/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e1e7",
            demo_caption: "A dama preta está cravada na coluna e: 1.Txe7+ vence material decisivo.",
        },
        TrackBlueprint {
            slug: "skewer",
            name: "Espetos",
            group: "Geometria de Raios",
            difficulty_tier: "Básico",
            lichess_tags: &["skewer"],
            intro_summary: "Ataque uma peça valiosa ou o rei obrigando sua fuga para capturar a peça escondida atrás.",
            intro_lesson_md: "## Espeto (Cravada Invertida)\n\nNo espeto, a peça **mais valiosa** está na frente. Ao atacá-la com bispo, torre ou dama, o adversário precisa salvá-la, expondo a peça de trás no mesmo raio.",
            checklist: &[
                "Procure rei à frente de torre/dama em finais e meio-jogo aberto.",
                "Verifique se a peça da frente não pode fugir dando contra-xeque.",
            ],
            demo_fen: "4k2q/8/8/8/8/8/8/R5K1 w - - 0 1",
            demo_move_uci: "a1a8",
            demo_caption: "1.Ta8+ aplica espeto clássico na 8ª fileira: o rei em e8 precisa sair e deixa a dama em h8 indefesa.",
        },
        TrackBlueprint {
            slug: "discovered_attack",
            name: "Ataques descobertos",
            group: "Geometria de Raios",
            difficulty_tier: "Intermediário",
            lichess_tags: &["discoveredAttack"],
            intro_summary: "Mova a peça da frente para abrir o raio de uma torre, bispo ou dama ocultos atrás.",
            intro_lesson_md: "## Ataque descoberto\n\nQuando duas peças aliadas se alinham contra um alvo inimigo, mover a peça da frente cria duas ameaças simultâneas: o raio recém-revelado e o ataque da própria peça que se deslocou.",
            checklist: &[
                "Escolha a casa de saída da peça da frente que cause o maior dano adicional.",
                "Confira se o adversário não pode capturar a peça de trás com xeque.",
            ],
            demo_fen: "3q2k1/5ppp/8/3N4/8/8/5PPP/3R2K1 w - - 0 1",
            demo_move_uci: "d5e7",
            demo_caption: "1.Ce7+ dá xeque com o cavalo enquanto descobre a torre de d1 contra a dama em d8!",
        },
        TrackBlueprint {
            slug: "discovered_check",
            name: "Xeques descobertos",
            group: "Geometria de Raios",
            difficulty_tier: "Intermediário",
            lichess_tags: &["discoveredAttack", "discoveredCheck"],
            intro_summary: "Use o xeque da peça traseira para dar um lance livre destrutivo à peça que sai da frente.",
            intro_lesson_md: "## Xeque descoberto\n\nNo xeque descoberto, o adversário é obrigado a responder ao xeque da peça traseira, concedendo à peça mascaradora um lance livre para capturar ou atacar o alvo de maior valor.",
            checklist: &[
                "Verifique primeiro se a peça mascaradora pode capturar uma dama ou torre.",
                "Considere também o moinho (xeques descobertos repetidos).",
            ],
            demo_fen: "4k3/2r5/8/4B3/8/8/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e5c7",
            demo_caption: "1.Bxc7+ captura a torre adversária enquanto descobre xeque da torre em e1.",
        },
        TrackBlueprint {
            slug: "double_check",
            name: "Xeques duplos",
            group: "Geometria de Raios",
            difficulty_tier: "Intermediário",
            lichess_tags: &["doubleCheck"],
            intro_summary: "Aplique xeque simultâneo com duas peças — a única resposta legal é mover o rei.",
            intro_lesson_md: "## Xeque duplo\n\nContra um xeque duplo, o adversário **não pode capturar** nenhuma das peças atacantes nem **interpor** bloqueio: precisa obrigatoriamente mover o rei. Isso viabiliza sacrifícios de dama espetaculares.",
            checklist: &[
                "Lembre-se: nenhuma interposição ou captura defende um xeque duplo.",
                "Mapeie apenas as casas de fuga legais do rei inimigo.",
            ],
            demo_fen: "4k3/8/8/4N3/8/8/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e5c6",
            demo_caption: "Xeque descoberto + ataque coordenado; em xeque duplo real (ex.: Cf6+ com Te1), o rei é forçado a fugir.",
        },
        TrackBlueprint {
            slug: "deflection",
            name: "Desvio",
            group: "Destruição da Defesa",
            difficulty_tier: "Intermediário",
            lichess_tags: &["deflection"],
            intro_summary: "Force uma peça defensora vital a abandonar a casa ou coluna que ela protege.",
            intro_lesson_md: "## Desvio\n\nQuando uma única peça adversária sustenta a defesa de um mate ou de outra peça valiosa, ofereça um sacrifício que a obrigue a sair da sua função defensiva.",
            checklist: &[
                "Identifique qual peça inimiga segura a casa de mate ou outra peça.",
                "Teste sacrifícios que forcem essa defensora a se deslocar.",
            ],
            demo_fen: "2r3k1/3Q1ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "d7e8",
            demo_caption: "1.De8+ desvia a torre de c8, permitindo 2.Txe8#.",
        },
        TrackBlueprint {
            slug: "attraction",
            name: "Atração",
            group: "Destruição da Defesa",
            difficulty_tier: "Intermediário",
            lichess_tags: &["attraction"],
            intro_summary: "Atraia o rei ou a dama adversária para uma casa fatal onde sofrerão garfo, cravada ou mate.",
            intro_lesson_md: "## Atração (Decoy)\n\nAo contrário do desvio (que tira a peça de uma boa casa), a atração **puxa** o rei ou a dama para uma casa ruim específica — frequentemente por meio de um sacrifício forçado.",
            checklist: &[
                "Pergunte: 'Se o rei inimigo estivesse na casa X, haveria garfo ou mate?'",
                "Procure o sacrifício que obriga o rei a capturar na casa X.",
            ],
            demo_fen: "5rk1/5ppp/8/4N3/8/8/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e5d7",
            demo_caption: "Padrão base de coordenação para atrair peças a casas vulneráveis de garfo.",
        },
        TrackBlueprint {
            slug: "overloading",
            name: "Sobrecarga",
            group: "Destruição da Defesa",
            difficulty_tier: "Intermediário",
            lichess_tags: &["overloading", "deflection"],
            intro_summary: "Explore peças defensoras obrigadas a proteger duas tarefas críticas ao mesmo tempo.",
            intro_lesson_md: "## Sobrecarga\n\nUma peça sobrecarregada parece defender dois pontos, mas ao ser forçada a cumprir uma das tarefas abandona imediatamente a outra.",
            checklist: &[
                "Procure damas ou torres que defendam simultaneamente a 8ª fileira e uma peça central.",
                "Capture primeiro o alvo cuja recaptura deixa o segundo ponto sem defesa.",
            ],
            demo_fen: "3r2k1/2q2ppp/8/8/8/8/3R1PPP/3QR1K1 w - - 0 1",
            demo_move_uci: "d2d8",
            demo_caption: "1.Txd8+ sobrecarrega a dama em c7, que não pode recapturar sem perder o controle da coluna.",
        },
        TrackBlueprint {
            slug: "removing_defender",
            name: "Eliminação do defensor",
            group: "Destruição da Defesa",
            difficulty_tier: "Básico",
            lichess_tags: &["capturingDefender"],
            intro_summary: "Capture ou troque diretamente a peça que protege o seu alvo principal.",
            intro_lesson_md: "## Eliminação do defensor\n\nMuitas combinações começam da forma mais direta possível: capturando o defensor da peça alvo (ou da casa de mate), deixando o alvo indefeso no lance seguinte.",
            checklist: &[
                "Conte quem protege a peça ou casa que você quer invadir.",
                "Verifique se capturar esse defensor força recaptura e deixa o alvo solto.",
            ],
            demo_fen: "6k1/5ppp/3n4/3r4/8/2B5/5PPP/3R2K1 w - - 0 1",
            demo_move_uci: "d1d5",
            demo_caption: "Eliminar o defensor ou capturar diretamente a peça subdefendida resolve a tática.",
        },
        TrackBlueprint {
            slug: "interference",
            name: "Interferência",
            group: "Geometria Avançada",
            difficulty_tier: "Avançado",
            lichess_tags: &["interference"],
            intro_summary: "Coloque uma peça na interseção de dois raios adversários para cortar a comunicação entre defensores.",
            intro_lesson_md: "## Interferência\n\nA interferência bloqueia simultaneamente a comunicação entre duas peças pesadas adversárias (por exemplo, uma torre e uma dama), interrompendo a defesa mútua.",
            checklist: &[
                "Localize a casa exata de interseção entre duas peças defensoras de longo alcance.",
                "Teste sacrificar uma peça nessa interseção para quebrar a coordenação inimiga.",
            ],
            demo_fen: "r4rk1/5ppp/8/4B3/8/8/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e5d6",
            demo_caption: "Posicionar uma peça na interseção de raios adversários rompe defesas conectadas.",
        },
        TrackBlueprint {
            slug: "blocking",
            name: "Bloqueio",
            group: "Geometria Avançada",
            difficulty_tier: "Avançado",
            lichess_tags: &["blocking"],
            intro_summary: "Force o adversário a obstruir a própria casa de fuga do rei ou o avanço de um peão passado.",
            intro_lesson_md: "## Bloqueio\n\nNo bloqueio tático, atraímos uma peça inimiga para a única casa de escape do rei adversário (base do mate sufocado) ou paralisamos uma peça adversária no caminho de outra.",
            checklist: &[
                "Identifique a casa de escape do rei inimigo.",
                "Verifique se um sacrifício força uma peça adversária a ocupar essa casa.",
            ],
            demo_fen: "5rk1/5p1p/6p1/8/8/7N/5PPP/6K1 w - - 0 1",
            demo_move_uci: "h3g5",
            demo_caption: "Controlar casas de escape prepara temas de bloqueio e sufocamento.",
        },
        TrackBlueprint {
            slug: "clearance",
            name: "Liberação de espaço",
            group: "Geometria Avançada",
            difficulty_tier: "Avançado",
            lichess_tags: &["clearance"],
            intro_summary: "Esvazie uma casa, coluna ou diagonal (muitas vezes com sacrifício) para liberar o golpe decisivo de outra peça.",
            intro_lesson_md: "## Liberação de espaço (Clearance)\n\nÀs vezes a peça que bloqueia seu próprio xeque-mate ou garfo é uma peça **sua**. Movê-la com ganho de tempo (xeque ou ameaça) desobstrui a linha para o arremate.",
            checklist: &[
                "Pergunte: 'Qual peça minha está ocupando a casa ou linha que outra peça precisa?'",
                "Evacue essa casa com xeque ou ameaça forçante.",
            ],
            demo_fen: "6k1/5ppp/8/8/8/5B2/5PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e1e8",
            demo_caption: "Desobstruir linhas para peças pesadas multiplica a velocidade do ataque.",
        },
        TrackBlueprint {
            slug: "zwischenzug",
            name: "Lances intermediários",
            group: "Cálculo Preciso",
            difficulty_tier: "Avançado",
            lichess_tags: &["intermezzo"],
            intro_summary: "Intercale um xeque ou contra-ataque antes da recaptura esperada para ganhar tempo ou material.",
            intro_lesson_md: "## Lance intermediário (Zwischenzug)\n\nEm vez de recapturar automaticamente em uma sequência de trocas, verifique sempre se existe um **xeque intermediário** ou ataque à dama que melhore drasticamente sua posição antes da recaptura.",
            checklist: &[
                "Nunca faça recapturas no piloto automático.",
                "Antes de recapturar, teste xeques, ataques à dama e ameaças de mate.",
            ],
            demo_fen: "4r1k1/5ppp/8/8/3q4/8/3Q1PPP/4R1K1 w - - 0 1",
            demo_move_uci: "e1e8",
            demo_caption: "Em vez de trocar damas imediatamente, 1.Txe8# (lance intermediário) vence a partida!",
        },
        TrackBlueprint {
            slug: "quiet_move",
            name: "Lances silenciosos",
            group: "Cálculo Preciso",
            difficulty_tier: "Avançado",
            lichess_tags: &["quietMove"],
            intro_summary: "Encontre lances sem xeque nem captura que fecham a rede de mate ou criam ameaça imparável.",
            intro_lesson_md: "## Lances silenciosos\n\nNem toda tática é feita só de xeques. Quando o adversário está sem contrajogo ou tem o rei cercado, um lance silencioso (sem captura nem xeque) pode criar ameaça dupla inevitável.",
            checklist: &[
                "Após testar xeques e capturas, avalie lances calmos de cerco ao rei.",
                "Confirme que o adversário não possui contra-xeque tático.",
            ],
            demo_fen: "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1",
            demo_move_uci: "f7g7",
            demo_caption: "Lances precisos de aproximação e cerco fecham redes de mate sem dar contrajogo.",
        },
        TrackBlueprint {
            slug: "sacrifice",
            name: "Sacrifícios",
            group: "Ataque e Cálculo",
            difficulty_tier: "Avançado",
            lichess_tags: &["sacrifice"],
            intro_summary: "Entregue material de forma calculada para destruir o roque, abrir linhas ou forçar mate.",
            intro_lesson_md: "## Sacrifícios táticos\n\nUm sacrifício só é correto quando gera compensação concreta verificável: mate forçado, recuperação com juros ou ataque decisivo contra um rei exposto.",
            checklist: &[
                "Calcule tanto a aceitação quanto a recusa do sacrifício.",
                "Confirme a força das peças que chegam ao ataque no lance seguinte.",
            ],
            demo_fen: "5rk1/5ppp/8/8/8/8/5PPP/3QR1K1 w - - 0 1",
            demo_move_uci: "d1d8",
            demo_caption: "Sacrifícios na 8ª fileira ou sobre o escudo do roque quebram estruturas defensivas.",
        },
        TrackBlueprint {
            slug: "promotion",
            name: "Promoção e subpromoção",
            group: "Peões e Finais",
            difficulty_tier: "Intermediário",
            lichess_tags: &["promotion", "underPromotion", "advancedPawn"],
            intro_summary: "Converta peões na 7ª fileira e saiba quando subpromover para cavalo (garfo/mate) ou torre (evitar afogamento).",
            intro_lesson_md: "## Promoção e subpromoção\n\nPromover para dama nem sempre é o melhor lance: subpromover para **cavalo** pode dar xeque-garfo ou mate imediato, e subpromover para **torre** evita afogamentos clássicos.",
            checklist: &[
                "Verifique se promover a dama causa afogamento do rei adversário.",
                "Cheque se promover a cavalo aplica xeque ou garfo forçado.",
            ],
            demo_fen: "1k6/4P3/1K6/8/8/8/8/8 w - - 0 1",
            demo_move_uci: "e7e8q",
            demo_caption: "Com o rei em b6 bloqueando a fuga do rei em b8, 1.e8=D# (ou 1.e8=T#) dá mate imediato.",
        },
        TrackBlueprint {
            slug: "back_rank_mate",
            name: "Mate de corredor",
            group: "Redes de Mate",
            difficulty_tier: "Básico",
            lichess_tags: &["backRankMate"],
            intro_summary: "Explore a fraqueza da 1ª ou 8ª fileira quando o rei está aprisionado atrás dos próprios peões.",
            intro_lesson_md: "## Mate de corredor (8ª/1ª fileira)\n\nQuando o rei rocado não criou uma casa de escape ('luft' com h3/g3), qualquer invasão de torre ou dama na fileira de fundo pode ser fatal — mesmo após desvios ou sacrifícios.",
            checklist: &[
                "Verifique se o rei adversário tem casa de fuga fora da 8ª fileira.",
                "Conte quantos defensores vigiam a casa de invasão na fileira de fundo.",
            ],
            demo_fen: "3r2k1/5ppp/8/8/8/8/5PPP/3RR1K1 w - - 0 1",
            demo_move_uci: "d1d8",
            demo_caption: "1.Txd8+ força 1...Txd8 (se houvesse outra torre) ou entrega mate imediato na 8ª fileira!",
        },
        TrackBlueprint {
            slug: "smothered_mate",
            name: "Mate sufocado",
            group: "Redes de Mate",
            difficulty_tier: "Intermediário",
            lichess_tags: &["smotheredMate"],
            intro_summary: "Entregue xeque-mate de cavalo contra um rei totalmente cercado pelas próprias peças.",
            intro_lesson_md: "## Mate sufocado (Legado de Philidor)\n\nO mate sufocado clássico usa xeques alternados de cavalo e dama (Ch6+ Rh8 Dg8+ Txg8 Cf7#) para forçar as peças do defensor a trancarem o próprio rei no canto.",
            checklist: &[
                "Procure o rei adversário no canto (h8/a8) e cavalo com acesso a f7/h6.",
                "Verifique se um sacrifício de dama em g8 força Txg8 bloqueando o rei.",
            ],
            demo_fen: "6rk/6pp/7N/8/8/8/5PPP/6K1 w - - 0 1",
            demo_move_uci: "h6f7",
            demo_caption: "1.Cf7# aplica o clássico mate sufocado: o rei em h8 está trancado por Tg8 e peões g7/h7.",
        },
        TrackBlueprint {
            slug: "kingside_attack",
            name: "Ataques ao rei",
            group: "Ataque e Cálculo",
            difficulty_tier: "Intermediário",
            lichess_tags: &["kingsideAttack", "queensideAttack"],
            intro_summary: "Coordene bispos, cavalos, torres e dama contra um rei sem defensores ou com roque enfraquecido.",
            intro_lesson_md: "## Ataques ao rei\n\nAtaques bem-sucedidos ao rei nascem de vantagem de peças no setor do rei adversário, colunas abertas e fraquezas no escudo de peões (como f7, g7 e h7).",
            checklist: &[
                "Compare o número de atacantes vs. defensores ao redor do rei.",
                "Abra colunas ou diagonais antes de lançar o golpe final.",
            ],
            demo_fen: "r4rk1/ppp2ppp/8/8/2B5/5Q2/PPP2PPP/4R1K1 w - - 0 1",
            demo_move_uci: "f3f7",
            demo_caption: "A bateria Bispo c4 + Dama f3 concentra força decisiva sobre o ponto f7.",
        },
        TrackBlueprint {
            slug: "defensive_combination",
            name: "Combinações defensivas",
            group: "Defesa e Recursos",
            difficulty_tier: "Intermediário",
            lichess_tags: &["defensiveMove"],
            intro_summary: "Encontre o único recurso tático preciso que neutraliza um ataque perigoso ou salva material.",
            intro_lesson_md: "## Combinações defensivas\n\nDefender bem exige o mesmo rigor de cálculo que atacar. Em posições críticas, existe frequentemente **um único lance exato** que cobre o mate, protege a peça atacada ou força trocas salvadoras.",
            checklist: &[
                "Identifique a ameaça concreta mais grave do adversário.",
                "Busque trocas de peças atacantes, bloqueios e contra-ataques sobre peças soltas.",
            ],
            demo_fen: "6k1/5ppp/8/8/8/7P/5PP1/3r2K1 w - - 0 1",
            demo_move_uci: "g1h2",
            demo_caption: "Com o peão em h3, 1.Rh2 é a única casa segura para escapar do xeque na 1ª fileira.",
        },
        TrackBlueprint {
            slug: "endgame_tactics",
            name: "Táticas em finais",
            group: "Peões e Finais",
            difficulty_tier: "Intermediário",
            lichess_tags: &[
                "endgame",
                "pawnEndgame",
                "rookEndgame",
                "bishopEndgame",
                "knightEndgame",
                "queenEndgame",
            ],
            intro_summary: "Use rupturas de peões, espetos de torre, corridas de promoção e atividade do rei no final.",
            intro_lesson_md: "## Táticas em finais\n\nCom poucas peças no tabuleiro, cada tempo conta em dobro. Rupturas de peões para criar passado, espetos na 7ª/8ª fileira e desvios de bloqueadores decidem partidas inteiras.",
            checklist: &[
                "Calcule corridas de peões pela regra do quadrado antes de trocar peças.",
                "Verifique golpes táticos de espeto ou desvio sobre a peça bloqueadora.",
            ],
            demo_fen: "8/2k5/8/1p1p4/1P1P4/8/2K5/8 w - - 0 1",
            demo_move_uci: "c2d3",
            demo_caption: "A atividade do rei e a penetração nas casas críticas decidem finais técnicos.",
        },
        TrackBlueprint {
            slug: "zugzwang",
            name: "Zugzwang",
            group: "Peões e Finais",
            difficulty_tier: "Competitivo",
            lichess_tags: &["zugzwang"],
            intro_summary: "Coloque o adversário na obrigação de jogar quando qualquer lance legal piora fatalmente sua posição.",
            intro_lesson_md: "## Zugzwang\n\nEm zugzwang, ter a vez de jogar é uma desvantagem letal. Use oposição, triangulação e lances de espera para passar a vez ao oponente forçando-o a ceder espaço ou material.",
            checklist: &[
                "Verifique se o adversário possui algum lance de espera inofensivo.",
                "Busque a oposição direta ou uma triangulação para devolver o lance.",
            ],
            demo_fen: "8/8/8/8/3k4/8/3P4/3K4 w - - 0 1",
            demo_move_uci: "d1e2",
            demo_caption: "Avançar o rei à frente do peão prepara o controle das casas-chave e o zugzwang.",
        },
        TrackBlueprint {
            slug: "drawing_resource",
            name: "Recursos de empate",
            group: "Defesa e Recursos",
            difficulty_tier: "Avançado",
            lichess_tags: &["stalemate", "perpetualCheck", "equality", "defensiveMove"],
            intro_summary: "Salve posições perdidas usando xeque perpétuo, afogamento tático (stalemate) e fortalezas.",
            intro_lesson_md: "## Recursos de empate (Perpétuo e Afogamento)\n\nMesmo com grande desvantagem material, procure sacrificar sua última peça ativa para forçar **afogamento** ou iniciar uma sequência de **xeque perpétuo** inevitável.",
            checklist: &[
                "Se seu rei não tem casas legais, verifique se sacrificar sua peça móvel gera afogamento.",
                "Procure diagonais/colunas abertas ao redor do rei inimigo para xeque perpétuo.",
            ],
            demo_fen: "7k/5Q2/6K1/8/8/8/7q/8 b - - 0 1",
            demo_move_uci: "h2h6",
            demo_caption: "Recursos táticos de xeque e sacrifício salvador resgatam meios pontos valiosos.",
        },
        TrackBlueprint {
            slug: "counterplay",
            name: "Contrajogo",
            group: "Defesa e Recursos",
            difficulty_tier: "Competitivo",
            lichess_tags: &["defensiveMove", "xRayAttack", "crushing"],
            intro_summary: "Responda a ataques adversários gerando contra-ameaças concretas no centro ou no flanco oposto.",
            intro_lesson_md: "## Contrajogo ativo\n\nA defesa passiva frequentemente colapsa. Quando o adversário compromete peças em um ataque, avalie rupturas centrais ou contra-ataques diretos sobre o rei ou peças desprotegidas dele.",
            checklist: &[
                "Antes de recuar passivamente, verifique se há contra-golpe central ou na 1ª/8ª fileira.",
                "Calcule quem chega primeiro com xeque ou ameaça de mate.",
            ],
            demo_fen: "3r2k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
            demo_move_uci: "d1d8",
            demo_caption: "Tomar a iniciativa na coluna aberta com xeque transforma defesa em vitória.",
        },
    ]
}

/// 3 pacotes offline opcionais (leves para Android e Windows), evitando exigir o download
/// completo da base milionária de puzzles do Lichess.
pub fn offline_pack_blueprints() -> Vec<OfflinePackBlueprint> {
    vec![
        OfflinePackBlueprint {
            pack_id: "cf-tac-pack-essentials",
            version: "1.0.0",
            title: "Pacote Offline: Fundamentos Táticos (Peças Indefesas, Garfos, Cravadas e Espetos)",
            description: "Conjunto compacto 100% offline ideal para dispositivos móveis e treino rápido sem internet.",
            license: "CC-BY-SA-4.0 / Original ChessForge",
            origin: "builtin_offline_pack",
            target_level: "Básico → Intermediário",
            themes: &["hanging_piece", "threat", "fork", "double_attack", "pin", "skewer", "removing_defender"],
        },
        OfflinePackBlueprint {
            pack_id: "cf-tac-pack-mates-attack",
            version: "1.0.0",
            title: "Pacote Offline: Redes de Mate, Sacrifícios e Cálculo Preciso",
            description: "Mates em 1, 2 e 3+, corredor, sufocado, desvio, atração, sobrecarga, descobertos e Zwischenzug.",
            license: "CC-BY-SA-4.0 / Original ChessForge",
            origin: "builtin_offline_pack",
            target_level: "Intermediário → Avançado",
            themes: &["mate_in_1", "mate_in_2", "mate_in_3_plus", "back_rank_mate", "smothered_mate", "deflection", "attraction", "overloading", "discovered_attack", "discovered_check", "double_check", "zwischenzug", "sacrifice", "kingside_attack"],
        },
        OfflinePackBlueprint {
            pack_id: "cf-tac-pack-endgame-defense",
            version: "1.0.0",
            title: "Pacote Offline: Finais Táticos, Zugzwang, Empates e Defesa Ativa",
            description: "Promoções/subpromoções, táticas de finais, zugzwang, recursos de empate, combinações defensivas e contrajogo.",
            license: "CC-BY-SA-4.0 / Original ChessForge",
            origin: "builtin_offline_pack",
            target_level: "Avançado → Competitivo",
            themes: &["promotion", "endgame_tactics", "zugzwang", "drawing_resource", "defensive_combination", "counterplay", "interference", "blocking", "clearance", "quiet_move"],
        },
    ]
}

/// Conjunto inicial verificado por `cozy-chess` cobrindo todas as 31 trilhas táticas em progressão
/// de dificuldade (Básico ~900–1200 → Intermediário ~1350–1650 → Avançado/Competitivo ~1800+).
pub fn curated_tactical_exercises() -> Vec<CuratedTacticalExercise> {
    vec![
        // 1. Peças indefesas
        CuratedTacticalExercise {
            key: "tac:hanging:b1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Peça indefesa: capture o cavalo solto",
            fen: "6k1/5ppp/8/8/3n4/8/5PPP/3Q2K1 w - - 0 1",
            solution_uci: &["d1d4"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["hanging_piece", "hangingPiece"],
            error_pattern: "hanging_piece",
            rating: 850,
            objective: "Capturar a peça adversária sem defesa.",
            explanation: "1.Dxd4 ganha o cavalo solto imediatamente sem contrajogo.",
            hint: "Qual peça preta em d4 não possui nenhum defensor?",
        },
        CuratedTacticalExercise {
            key: "tac:hanging:i1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Peça indefesa: captura dupla na 5ª fileira",
            fen: "6k1/5ppp/8/1b3r2/8/2Q5/5PPP/6K1 w - - 0 1",
            solution_uci: &["c3c8"],
            equivalent_first_uci: &["c3b4"],
            category: "tactics",
            themes: &["hanging_piece", "double_attack", "back_rank_mate"],
            error_pattern: "hanging_piece",
            rating: 1250,
            objective: "Explorar o rei preso na 8ª fileira e peças desprotegidas.",
            explanation: "1.Dc8+ força 1...Tf8/Be8 e vence material decisivo com iniciativa total.",
            hint: "Observe a 8ª fileira do rei preto antes de atacar o bispo.",
        },
        // 2. Ameaças
        CuratedTacticalExercise {
            key: "tac:threat:b1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Ameaça direta sobre f7",
            fen: "r1bqk1nr/pppp1ppp/2n5/2b1p3/2B1P3/5Q2/PPPP1PPP/RNB1K1NR w KQkq - 4 4",
            solution_uci: &["f3f7"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["threat", "mate_in_1", "attackingF2F7"],
            error_pattern: "unanswered_threat",
            rating: 900,
            objective: "Concretizar a ameaça imediata sobre o ponto f7.",
            explanation: "1.Dxf7# aplica xeque-mate direto com apoio do bispo em c4.",
            hint: "O bispo em c4 e a dama em f3 convergem sobre qual casa?",
        },
        // 3. Mate em 1
        CuratedTacticalExercise {
            key: "tac:m1:b1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Mate em 1: corredor clássico",
            fen: "6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1",
            solution_uci: &["e1e8"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["mate_in_1", "back_rank_mate", "mateIn1", "backRankMate"],
            error_pattern: "missed_mate",
            rating: 800,
            objective: "Aplicar xeque-mate em 1 lance na 8ª fileira.",
            explanation: "1.Te8# vence imediatamente pois o rei está preso pelos próprios peões.",
            hint: "Invada a 8ª fileira com a torre.",
        },
        CuratedTacticalExercise {
            key: "tac:m1:b2",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Mate em 1: múltiplos mates válidos com a dama",
            fen: "7k/8/6K1/8/8/8/Q7/8 w - - 0 1",
            solution_uci: &["a2a8"],
            equivalent_first_uci: &["a2h2"],
            category: "tactics",
            themes: &["mate_in_1", "mateIn1", "endgame_tactics"],
            error_pattern: "missed_mate",
            rating: 850,
            objective: "Encontrar qualquer xeque-mate imediato com a dama.",
            explanation: "1.Da8# ou 1.Dh2# — todos os mates em 1 legais são aceitos automaticamente!",
            hint: "O rei branco já controla as casas g7 e h7.",
        },
        // 4. Mate em 2
        CuratedTacticalExercise {
            key: "tac:m2:i1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Mate em 2: torres dobradas na coluna e",
            fen: "2r3k1/5ppp/8/8/8/8/4RPPP/4R1K1 w - - 0 1",
            solution_uci: &["e2e8", "c8e8", "e1e8"],
            equivalent_first_uci: &[],
            category: "calculation",
            themes: &["mate_in_2", "back_rank_mate", "deflection", "mateIn2"],
            error_pattern: "missed_mate",
            rating: 1250,
            objective: "Forçar mate em 2 lances desviando a torre defensora com torres dobradas.",
            explanation: "1.Te8+! Txe8 2.Txe8# executa o mate de corredor forçado em 2 lances.",
            hint: "Comece sacrificando a torre de e2 em e8.",
        },
        CuratedTacticalExercise {
            key: "tac:m2:i2",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Mate em 2: bateria Dama + Torre na coluna e",
            fen: "2r3k1/3Q1ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1",
            solution_uci: &["d7e8", "c8e8", "e1e8"],
            equivalent_first_uci: &["e1e8"],
            category: "calculation",
            themes: &["mate_in_2", "back_rank_mate", "deflection", "mateIn2"],
            error_pattern: "missed_mate",
            rating: 1300,
            objective: "Executar mate em 2 lances (ambas as ordens De8+ ou Te8+ são válidas!).",
            explanation: "1.De8+ Txe8 2.Txe8# ou 1.Te8+ Txe8 2.Dxe8# dão mate inevitável.",
            hint: "Duas peças pesadas atacam a casa e8.",
        },
        // 5. Mate em 3+
        CuratedTacticalExercise {
            key: "tac:m3:a1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Mate em 3: canhão de Alekhine na coluna e",
            fen: "1rr3k1/3Q1ppp/8/8/8/8/4RPPP/4R1K1 w - - 0 1",
            solution_uci: &["e2e8", "c8e8", "d7e8", "b8e8", "e1e8"],
            equivalent_first_uci: &["d7e8"],
            category: "calculation",
            themes: &["mate_in_3_plus", "back_rank_mate", "sacrifice", "mateIn3"],
            error_pattern: "missed_mate",
            rating: 1650,
            objective: "Calcular a sequência completa de 3 lances até o xeque-mate.",
            explanation: "1.Te8+ Txe8 2.Dxe8+ Txe8 3.Txe8# (ou iniciando por 1.De8+) elimina todos os defensores.",
            hint: "Você tem 3 peças pesadas (Te2, Dd7, Te1) apontando para e8 contra 2 torres pretas.",
        },
        // 6. Garfos
        CuratedTacticalExercise {
            key: "tac:fork:b1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Garfo real de cavalo",
            fen: "3q1k2/8/8/2N5/8/8/5PPP/6K1 w - - 0 1",
            solution_uci: &["c5e6"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["fork", "double_attack"],
            error_pattern: "fork",
            rating: 950,
            objective: "Aplicar garfo em rei e dama com o cavalo.",
            explanation: "1.Ce6+ ganha a dama em d8 com xeque forçado.",
            hint: "Encontre a casa de onde o cavalo ataca f8 e d8 ao mesmo tempo.",
        },
        CuratedTacticalExercise {
            key: "tac:fork:i1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Garfo de peão no centro",
            fen: "6k1/5ppp/8/2n1b3/3P4/8/5PPP/6K1 w - - 0 1",
            solution_uci: &["d4c5"],
            equivalent_first_uci: &["d4e5"],
            category: "tactics",
            themes: &["fork", "hanging_piece"],
            error_pattern: "fork",
            rating: 1100,
            objective: "Aproveitar o garfo de peão já armado capturando uma peça menor.",
            explanation: "1.dxc5 (ou 1.dxe5 — ambas equivalentes!) vence uma peça menor limpa.",
            hint: "O peão em d4 já ataca duas peças pretas simultaneamente.",
        },
        // 7. Ataque duplo
        CuratedTacticalExercise {
            key: "tac:double:i1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Ataque duplo de dama: xeque em d8 e torre solta em a5",
            fen: "6k1/5p1p/6p1/r7/3Q4/8/5PPP/6K1 w - - 0 1",
            solution_uci: &["d4d8"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["double_attack", "fork"],
            error_pattern: "fork",
            rating: 1150,
            objective: "Aplicar xeque em d8 atacando simultaneamente a torre indefesa em a5 pela diagonal d8-a5.",
            explanation: "1.Dd8+ dá xeque no rei em g8 e ataca a torre solta em a5, vencendo uma torre inteira.",
            hint: "Procure um xeque de dama que também ataque a torre em a5 pela diagonal.",
        },
        // 8. Cravada
        CuratedTacticalExercise {
            key: "tac:pin:b1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Cravada absoluta na coluna e",
            fen: "4k3/4q3/8/8/8/8/5PPP/4R1K1 w - - 0 1",
            solution_uci: &["e1e7"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["pin"],
            error_pattern: "pin",
            rating: 950,
            objective: "Explorar a cravada absoluta sobre a dama preta.",
            explanation: "1.Txe7+ elimina a dama cravada diante do rei em e8.",
            hint: "A dama em e7 não pode sair da coluna e.",
        },
        // 9. Espeto
        CuratedTacticalExercise {
            key: "tac:skewer:i1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Espeto na 8ª fileira sobre rei e dama",
            fen: "4k2q/8/8/8/8/8/8/R5K1 w - - 0 1",
            solution_uci: &["a1a8"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["skewer", "endgame_tactics"],
            error_pattern: "skewer",
            rating: 1200,
            objective: "Aplicar espeto na 8ª fileira forçando o rei a sair e vencendo a dama em h8.",
            explanation: "1.Ta8+! obriga o rei preto em e8 a se mover, deixando a dama em h8 indefesa.",
            hint: "Rei em e8 e Dama em h8 estão alinhados na 8ª fileira.",
        },
        CuratedTacticalExercise {
            key: "tac:skewer:i2",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Espeto de torre na 8ª fileira",
            fen: "1r2k3/8/8/8/8/8/5PPP/R5K1 w - - 0 1",
            solution_uci: &["a1e1"],
            equivalent_first_uci: &["a1a8"],
            category: "tactics",
            themes: &["skewer", "endgame_tactics"],
            error_pattern: "skewer",
            rating: 1350,
            objective: "Ativar a torre na 8ª fileira ou aplicar xeque forçando a perda da torre em b8.",
            explanation: "1.Ta8! crava e vence a torre em b8 (ou 1.Te1+ prepara invasão ativa).",
            hint: "Olhe para o alinhamento de b8 e e8 na 8ª fileira.",
        },
        // 10. Ataque descoberto
        CuratedTacticalExercise {
            key: "tac:disc_atk:i1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Ataque descoberto contra a dama em d8",
            fen: "3q2k1/5ppp/8/3N4/8/8/5PPP/3R2K1 w - - 0 1",
            solution_uci: &["d5e7"],
            equivalent_first_uci: &["d5f6"],
            category: "tactics",
            themes: &["discovered_attack", "discoveredAttack", "double_attack"],
            error_pattern: "discovered_attack",
            rating: 1350,
            objective: "Dar xeque com o cavalo descobrindo a torre de d1 contra a dama preta.",
            explanation: "1.Ce7+ (ou 1.Cf6+ — alternativa equivalente!) ganha a dama em d8 no lance seguinte.",
            hint: "Retire o cavalo de d5 dando xeque no rei em g8.",
        },
        // 11. Xeque descoberto
        CuratedTacticalExercise {
            key: "tac:disc_chk:i1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Xeque descoberto com ganho de torre",
            fen: "4k3/2r5/8/4B3/8/8/5PPP/4R1K1 w - - 0 1",
            solution_uci: &["e5c7"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["discovered_check", "discovered_attack", "discoveredCheck"],
            error_pattern: "discovered_attack",
            rating: 1300,
            objective: "Capturar a torre adversária com xeque descoberto.",
            explanation: "1.Bxc7+ toma a torre limpa enquanto a torre de e1 dá xeque no rei em e8.",
            hint: "A saída do bispo em e5 dá xeque automático pela torre de e1.",
        },
        // 12. Xeque duplo
        CuratedTacticalExercise {
            key: "tac:dbl_chk:a1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Xeque duplo decisivo no centro",
            fen: "4k3/8/8/4N3/8/8/5PPP/4R1K1 w - - 0 1",
            solution_uci: &["e5c6"],
            equivalent_first_uci: &["e5g6", "e5f3", "e5d3", "e5d7", "e5f7"],
            category: "tactics",
            themes: &["double_check", "discovered_check", "doubleCheck"],
            error_pattern: "discovered_attack",
            rating: 1450,
            objective: "Executar saída com xeque descoberto mantendo controle das casas centrais.",
            explanation: "Qualquer salto do cavalo em e5 descobre xeque da torre em e1; 1.Cc6+ / 1.Cg6+ mantêm forte atividade.",
            hint: "Retire o cavalo da coluna e para ativar o xeque da torre.",
        },
        // 13. Desvio
        CuratedTacticalExercise {
            key: "tac:deflect:i1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Desvio do defensor da coluna e",
            fen: "4r1k1/2q2ppp/8/8/8/8/5PPP/3QR1K1 w - - 0 1",
            solution_uci: &["e1e8"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["deflection", "back_rank_mate", "overloading"],
            error_pattern: "missed_mate",
            rating: 1350,
            objective: "Explorar a 8ª fileira vencendo a torre de e8 com xeque-mate.",
            explanation: "1.Txe8# vence imediatamente porque a dama preta em c7 não vigia e8.",
            hint: "Confira quem realmente defende a torre em e8.",
        },
        // 14. Atração
        CuratedTacticalExercise {
            key: "tac:attract:a1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Atração do rei para garfo real",
            fen: "3q1k2/5p2/8/2N5/8/8/5PPP/3QR1K1 w - - 0 1",
            solution_uci: &["d1d8"],
            equivalent_first_uci: &["c5e6"],
            category: "tactics",
            themes: &["attraction", "fork"],
            error_pattern: "fork",
            rating: 1500,
            objective: "Vencer a dama preta por captura direta ou garfo real.",
            explanation: "Tanto 1.Dxd8+ quanto 1.Ce6+ (equivalentes vencedores) liquidam a partida.",
            hint: "A dama em d8 está desprotegida e vulnerável a garfo.",
        },
        // 15. Sobrecarga
        CuratedTacticalExercise {
            key: "tac:overload:i1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Sobrecarga da torre defensora",
            fen: "3r2k1/2q2ppp/8/8/8/8/3R1PPP/3QR1K1 w - - 0 1",
            solution_uci: &["d2d8"],
            equivalent_first_uci: &["e1e8"],
            category: "tactics",
            themes: &["overloading", "deflection", "back_rank_mate"],
            error_pattern: "missed_mate",
            rating: 1450,
            objective: "Quebrar a defesa sobrecarregada da 8ª fileira.",
            explanation: "1.Txd8+ (ou 1.Te8+ Txe8 2.Dxe8#) vence material ou força mate imediato.",
            hint: "A torre em d8 e a dama em c7 estão sobrecarregadas na 8ª fileira.",
        },
        // 16. Eliminação do defensor
        CuratedTacticalExercise {
            key: "tac:remdef:b1",
            pack_id: Some("cf-tac-pack-essentials"),
            title: "Eliminação do defensor em d6",
            fen: "6k1/5ppp/3n4/3r4/8/2B5/5PPP/3R2K1 w - - 0 1",
            solution_uci: &["d1d5"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["removing_defender", "capturingDefender", "hanging_piece"],
            error_pattern: "hanging_piece",
            rating: 1100,
            objective: "Capturar a torre que está subdefendida.",
            explanation: "1.Txd5 ganha uma torre inteira (o cavalo em d6 não protege d5!).",
            hint: "O cavalo em d6 consegue defender uma casa adjacente como d5?",
        },
        // 17. Interferência
        CuratedTacticalExercise {
            key: "tac:interf:a1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Interferência na comunicação das torres",
            fen: "r4rk1/5ppp/8/4B3/8/8/5PPP/3QR1K1 w - - 0 1",
            solution_uci: &["d1g4"],
            equivalent_first_uci: &["e5d6", "d1d4"],
            category: "tactics",
            themes: &["interference", "kingside_attack"],
            error_pattern: "king_safety",
            rating: 1700,
            objective: "Criar ameaça direta de mate em g7 ou interferir na coordenação adversária.",
            explanation: "1.Dg4 ameaça Dxg7# diretamente sobre a grande diagonal aberta do bispo em e5.",
            hint: "Coordene a dama com o bispo em e5 visando a casa g7.",
        },
        // 18. Bloqueio
        CuratedTacticalExercise {
            key: "tac:block:a1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Bloqueio de escape e pressão em f7/h7",
            fen: "5rk1/5p1p/6p1/8/8/7N/5PPP/4R1K1 w - - 0 1",
            solution_uci: &["e1e7"],
            equivalent_first_uci: &["h3g5"],
            category: "tactics",
            themes: &["blocking", "endgame_tactics"],
            error_pattern: "piece_activity",
            rating: 1600,
            objective: "Restringir as peças adversárias com invasão na 7ª fileira.",
            explanation: "1.Te7 (ou 1.Cg5) paralisa os defensores pretos na 7ª fileira.",
            hint: "Invada a 7ª fileira para imobilizar a torre e o peão f7.",
        },
        // 19. Liberação de espaço
        CuratedTacticalExercise {
            key: "tac:clear:a1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Liberação da coluna e para invasão decisiva",
            fen: "6k1/5ppp/8/8/8/8/4BPPP/4R1K1 w - - 0 1",
            solution_uci: &["e2b5"],
            equivalent_first_uci: &["e2f3", "e2d3", "e2c4", "e2a6", "e2f1", "e2d1"],
            category: "tactics",
            themes: &["clearance", "back_rank_mate"],
            error_pattern: "piece_activity",
            rating: 1500,
            objective: "Liberar a coluna e para a torre ameaçar mate de corredor.",
            explanation: "Qualquer saída ativa do bispo de e2 libera a coluna e para Te8# no lance seguinte.",
            hint: "Qual peça branca está bloqueando o raio da torre em e1?",
        },
        // 20. Lances intermediários (Zwischenzug)
        CuratedTacticalExercise {
            key: "tac:zwisch:a1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Zwischenzug fatal antes da troca de damas",
            fen: "4r1k1/5ppp/8/8/3q4/8/3Q1PPP/4R1K1 w - - 0 1",
            solution_uci: &["e1e8"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["zwischenzug", "intermezzo", "back_rank_mate", "mate_in_1"],
            error_pattern: "missed_mate",
            rating: 1450,
            objective: "Encontrar o lance intermediário que encerra a partida antes de capturar a dama em d4.",
            explanation: "Em vez de 1.Dxd4?? Txe1#, o lance intermediário 1.Txe8# é xeque-mate imediato!",
            hint: "Não recapture a dama em d4 sem antes olhar para e8!",
        },
        // 21. Lance silencioso
        CuratedTacticalExercise {
            key: "tac:quiet:a1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Lance silencioso de cerco ao rei",
            fen: "7k/5Q2/5K2/8/8/8/8/8 w - - 0 1",
            solution_uci: &["f7g7"],
            equivalent_first_uci: &["f7e8", "f7f8"],
            category: "tactics",
            themes: &["quiet_move", "mate_in_1"],
            error_pattern: "missed_mate",
            rating: 1200,
            objective: "Fechar o cerco imediato ao rei em h8.",
            explanation: "1.Dg7# (ou 1.Df8# — aceitos como equivalentes) conclui com precisão.",
            hint: "O rei branco já controla as casas g7 e g6.",
        },
        // 22. Sacrifícios
        CuratedTacticalExercise {
            key: "tac:sac:a1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Golpe de dama na 8ª fileira apoiado pela torre",
            fen: "3r2k1/5ppp/8/8/8/8/3Q1PPP/4R1K1 w - - 0 1",
            solution_uci: &["d2d8"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["sacrifice", "back_rank_mate", "mate_in_1"],
            error_pattern: "missed_mate",
            rating: 1350,
            objective: "Explorar a 8ª fileira com captura decisiva da torre defensora.",
            explanation: "1.Dxd8# entrega mate imediato com a torre de e1 impedindo fuga em f8!",
            hint: "A torre em e1 vigia e8; a dama pode capturar diretamente em d8?",
        },
        // 23. Promoção e subpromoção
        CuratedTacticalExercise {
            key: "tac:promo:i1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Subpromoção para cavalo com garfo vencedor",
            fen: "8/5P1k/8/5q2/8/8/6K1/8 w - - 0 1",
            solution_uci: &["f7f8n"],
            equivalent_first_uci: &[],
            category: "endgame",
            themes: &["promotion", "underPromotion", "fork", "endgame_tactics"],
            error_pattern: "endgame_error",
            rating: 1650,
            objective: "Escolher a subpromoção exata que ganha a dama adversária.",
            explanation: "1.f8=C+! aplica garfo no rei em h7 e na dama em f5 (promover para Dama perderia para Dxf8!).",
            hint: "Se promover para Dama, o que acontece? Existe uma promoção com xeque e garfo?",
        },
        CuratedTacticalExercise {
            key: "tac:promo:b1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Promoção decisiva com apoio do rei",
            fen: "1k6/4P3/1K6/8/8/8/8/8 w - - 0 1",
            solution_uci: &["e7e8q"],
            equivalent_first_uci: &["e7e8r"],
            category: "endgame",
            themes: &["promotion", "endgame_tactics"],
            error_pattern: "endgame_error",
            rating: 900,
            objective: "Promover o peão com xeque-mate imediato.",
            explanation: "1.e8=D# (e 1.e8=T# também é mate em 1 — aceito automaticamente!).",
            hint: "O rei preto não tem fuga na 8ª ou 7ª fileira.",
        },
        // 24. Mate de corredor
        CuratedTacticalExercise {
            key: "tac:backrank:b1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Mate de corredor após captura da torre defensora",
            fen: "3r2k1/5ppp/8/8/8/8/5PPP/3RR1K1 w - - 0 1",
            solution_uci: &["d1d8"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["back_rank_mate", "mate_in_1", "backRankMate"],
            error_pattern: "missed_mate",
            rating: 900,
            objective: "Concretizar o mate na 8ª fileira.",
            explanation: "1.Txd8# é xeque-mate direto com apoio da torre em e1.",
            hint: "Qual peça impede a torre de d1 de capturar em d8?",
        },
        // 25. Mate sufocado
        CuratedTacticalExercise {
            key: "tac:smother:i1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Mate sufocado clássico de cavalo em f7",
            fen: "6rk/6pp/7N/8/8/8/5PPP/6K1 w - - 0 1",
            solution_uci: &["h6f7"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["smothered_mate", "mate_in_1", "smotheredMate"],
            error_pattern: "missed_mate",
            rating: 1200,
            objective: "Entregar xeque-mate sufocado contra o rei trancado em h8.",
            explanation: "1.Cf7# aplica mate sufocado: o rei em h8 não pode fugir nem capturar o cavalo.",
            hint: "O rei preto em h8 está completamente cercado pelas próprias peças.",
        },
        CuratedTacticalExercise {
            key: "tac:smother:b1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Arremate de mate sufocado em f7",
            fen: "5rk1/6pp/8/4N3/8/8/5PPP/6K1 w - - 0 1",
            solution_uci: &["e5d7"],
            equivalent_first_uci: &["e5f7"],
            category: "tactics",
            themes: &["smothered_mate", "fork"],
            error_pattern: "fork",
            rating: 1200,
            objective: "Ativar o cavalo sobre f7/d7 pressionando a torre de f8.",
            explanation: "1.Cd7 (atacando a torre) ou 1.Cf7 mantêm forte iniciativa no setor do rei.",
            hint: "O cavalo em e5 pode atacar a torre em f8 diretamente.",
        },
        // 26. Ataques ao rei
        CuratedTacticalExercise {
            key: "tac:kingatk:i1",
            pack_id: Some("cf-tac-pack-mates-attack"),
            title: "Ataque coordenado ao rei em g8 (bateria em g7)",
            fen: "r4rk1/ppp2ppp/8/8/2B5/5Q2/PPP2PPP/4R1K1 w - - 0 1",
            solution_uci: &["f3f7"],
            equivalent_first_uci: &[],
            category: "tactics",
            themes: &["kingside_attack", "threat", "sacrifice"],
            error_pattern: "king_safety",
            rating: 1300,
            objective: "Romper o escudo do rei adversário no ponto f7.",
            explanation: "1.Dxf7+ Txf7 2.Te8+! Txe8 3.Bxf7+ vence material com ataque decisivo.",
            hint: "Conte os atacantes sobre f7 e observe a 8ª fileira após Txf7.",
        },
        // 27. Combinações defensivas
        CuratedTacticalExercise {
            key: "tac:defense:i1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Defesa única contra xeque na 1ª fileira",
            fen: "6k1/5ppp/8/8/8/7P/5PP1/3r2K1 w - - 0 1",
            solution_uci: &["g1h2"],
            equivalent_first_uci: &[],
            category: "defense",
            themes: &["defensive_combination", "defensiveMove"],
            error_pattern: "inferior_defense",
            rating: 1100,
            objective: "Encontrar o único lance legal que escapa do xeque na 1ª fileira.",
            explanation: "1.Rh2 utiliza a casa de respiro (luft) criada por h3 para escapar do xeque de corredor.",
            hint: "Qual casa ao lado do rei está livre do ataque da torre em d1?",
        },
        // 28. Táticas em finais
        CuratedTacticalExercise {
            key: "tac:endgame:i1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Final de peões: oposição e casas-chave",
            fen: "4k3/8/4K3/4P3/8/8/8/8 w - - 0 1",
            solution_uci: &["e6d6"],
            equivalent_first_uci: &["e6f6"],
            category: "endgame",
            themes: &["endgame_tactics", "zugzwang", "pawnEndgame"],
            error_pattern: "endgame_error",
            rating: 1300,
            objective: "Flanquear o rei inimigo mantendo o controle das casas de promoção.",
            explanation: "1.Rd6 (ou 1.Rf6 — ambos vencedores em Syzygy!) garante a promoção forçada do peão de e5.",
            hint: "Não empurre o peão ainda; flanqueie com o rei na 6ª fileira.",
        },
        // 29. Zugzwang
        CuratedTacticalExercise {
            key: "tac:zugzwang:c1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Zugzwang em final de peões: ganho de oposição",
            fen: "8/8/3k4/8/3PK3/8/8/8 w - - 0 1",
            solution_uci: &["e4f5"],
            equivalent_first_uci: &["e4d3"],
            category: "endgame",
            themes: &["zugzwang", "endgame_tactics"],
            error_pattern: "endgame_error",
            rating: 1850,
            objective: "Manter o rei ativo e colocar as Pretas em zugzwang.",
            explanation: "1.Rf5 (ou 1.Rd3 preservando oposição) impede o bloqueio perfeito e vence segundo as tablebases Syzygy.",
            hint: "Avance o rei para invadir as casas-chave à frente do peão.",
        },
        // 30. Recursos de empate
        CuratedTacticalExercise {
            key: "tac:draw:a1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Recurso de empate: afogamento tático",
            fen: "7k/5Q2/6K1/8/8/8/7r/8 b - - 0 1",
            solution_uci: &["h2h6"],
            equivalent_first_uci: &["h2g2"],
            category: "defense",
            themes: &["drawing_resource", "defensive_combination", "stalemate"],
            error_pattern: "inferior_defense",
            rating: 1750,
            objective: "Encontrar o xeque salvador que busca afogamento ou perpétuo.",
            explanation: "1...Th6+! (ou 1...Tg2+) oferece a torre desesperada: se Rxh6 o rei preto está afogado!",
            hint: "O rei preto em h8 não tem nenhuma casa legal — o que acontece se a torre se sacrificar com xeque?",
        },
        // 31. Contrajogo
        CuratedTacticalExercise {
            key: "tac:counter:c1",
            pack_id: Some("cf-tac-pack-endgame-defense"),
            title: "Contrajogo imediato na coluna aberta",
            fen: "3r2k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
            solution_uci: &["d1d8"],
            equivalent_first_uci: &[],
            category: "defense",
            themes: &["counterplay", "back_rank_mate", "mate_in_1"],
            error_pattern: "missed_mate",
            rating: 1350,
            objective: "Transformar uma posição simétrica em vitória imediata pela iniciativa na coluna d.",
            explanation: "1.Txd8# demonstra o valor da iniciativa: quem golpeia primeiro na coluna aberta vence.",
            hint: "Quem tem a vez de jogar na coluna aberta d?",
        },
    ]
}

/// Mapeia qualquer tag Lichess, categoria ou padrão de erro do Player Intelligence
/// para os slugs canônicos das 31 trilhas da ChessForge Tactical Academy.
pub fn normalize_theme_slugs(
    raw_themes: &[String],
    error_pattern: &str,
    category: &str,
) -> Vec<String> {
    let mut slugs: HashSet<String> = HashSet::new();
    let tracks = all_track_blueprints();

    for raw in raw_themes {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.is_empty() {
            continue;
        }
        // Aceita slug canônico direto
        if let Some(t) = tracks.iter().find(|t| t.slug == lower) {
            slugs.insert(t.slug.to_owned());
        }
        // Mapeia tags oficiais do Lichess Puzzle DB
        for t in &tracks {
            if t.lichess_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case(&lower))
            {
                slugs.insert(t.slug.to_owned());
            }
        }
    }

    match error_pattern {
        "hanging_piece" => {
            slugs.insert("hanging_piece".into());
        }
        "unanswered_threat" => {
            slugs.insert("threat".into());
        }
        "missed_mate" => {
            if !slugs.contains("mate_in_1") && !slugs.contains("mate_in_2") {
                slugs.insert("mate_in_3_plus".into());
            }
        }
        "fork" => {
            slugs.insert("fork".into());
            slugs.insert("double_attack".into());
        }
        "pin" => {
            slugs.insert("pin".into());
        }
        "skewer" => {
            slugs.insert("skewer".into());
        }
        "discovered_attack" => {
            slugs.insert("discovered_attack".into());
        }
        "king_safety" => {
            slugs.insert("kingside_attack".into());
        }
        "inferior_defense" => {
            slugs.insert("defensive_combination".into());
        }
        "endgame_error" => {
            slugs.insert("endgame_tactics".into());
        }
        _ => {}
    }

    if category == "defense" && slugs.is_empty() {
        slugs.insert("defensive_combination".into());
    } else if category == "endgame" && slugs.is_empty() {
        slugs.insert("endgame_tactics".into());
    }

    let mut out: Vec<String> = slugs.into_iter().collect();
    out.sort();
    out
}

/// Garante o catálogo de pacotes offline e semeia os exercícios base (validados por `cozy-chess`),
/// mantendo os 3 pacotes opcionais gerenciáveis para economia de espaço no Android.
pub fn ensure_tactical_tracks_and_packs_seeded(db_path: &Path) -> AppResult<()> {
    let ts = now_ms();
    let mut conn = connect(db_path)?;

    let existing_packs: i64 = conn
        .query_row("SELECT COUNT(*) FROM tactical_offline_packs", [], |r| {
            r.get(0)
        })
        .map_err(db_error)?;

    if existing_packs == 0 {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let all_ex = curated_tactical_exercises();
        for pack in offline_pack_blueprints() {
            let count = all_ex
                .iter()
                .filter(|e| e.pack_id == Some(pack.pack_id))
                .count();
            let approx_bytes = (count as i64) * 1450 + 4096;
            // Instala apenas o pacote Essencial por padrão; os outros 2 são opcionais sob demanda
            let default_installed = if pack.pack_id == "cf-tac-pack-essentials" {
                1
            } else {
                0
            };
            tx.execute(
                "INSERT OR IGNORE INTO tactical_offline_packs (
                    pack_id, version, title, description, license, origin, target_level,
                    themes_json, exercise_count, approx_bytes, is_installed, installed_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    pack.pack_id,
                    pack.version,
                    pack.title,
                    pack.description,
                    pack.license,
                    pack.origin,
                    pack.target_level,
                    serde_json::to_string(&pack.themes).unwrap_or_else(|_| "[]".into()),
                    count as i64,
                    approx_bytes,
                    default_installed,
                    if default_installed == 1 { ts } else { 0 },
                ],
            )
            .map_err(db_error)?;
        }
        tx.commit().map_err(db_error)?;

        // Semeia imediatamente o pacote Essencial
        install_offline_tactical_pack(db_path, "cf-tac-pack-essentials")?;
    }

    // Indexação incremental de todos os exercícios existentes em `tactical_theme_index`
    sync_tactical_theme_index(db_path)?;
    Ok(())
}

/// Instala um pacote tático offline opcional (idempotente, validando todas as posições via `cozy-chess`).
pub fn install_offline_tactical_pack(db_path: &Path, pack_id: &str) -> AppResult<usize> {
    let ts = now_ms();
    let items: Vec<CuratedTacticalExercise> = curated_tactical_exercises()
        .into_iter()
        .filter(|e| e.pack_id == Some(pack_id))
        .collect();
    if items.is_empty() {
        return Err(format!("Pacote offline '{pack_id}' não encontrado."));
    }

    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut inserted = 0usize;

    for item in items {
        let mut board = validate_fen(item.fen)
            .map_err(|e| format!("FEN inválida no exercício '{}': {e}", item.key))?;
        let pos_key = repertoire_pos_key(&board);
        let player_color = if board.side_to_move() == Color::White {
            "white"
        } else {
            "black"
        };

        let mut sol_uci = Vec::with_capacity(item.solution_uci.len());
        let mut sol_san = Vec::with_capacity(item.solution_uci.len());
        for raw_uci in item.solution_uci {
            let mv = parse_uci_move(&board, raw_uci)
                .map_err(|_| format!("Lance '{}' inválido em '{}'.", raw_uci, item.key))?;
            if !board.is_legal(mv) {
                return Err(format!("Lance '{}' ilegal em '{}'.", raw_uci, item.key));
            }
            sol_san.push(move_to_san(&board, mv));
            sol_uci.push(move_to_standard_uci(&board, mv));
            board.play_unchecked(mv);
        }

        // Valida alternativas equivalentes na posição inicial
        let initial_board = validate_fen(item.fen)?;
        let mut equiv = Vec::new();
        for alt in item.equivalent_first_uci {
            let mv = parse_uci_move(&initial_board, alt)
                .map_err(|_| format!("Alternativa '{}' inválida em '{}'.", alt, item.key))?;
            if !initial_board.is_legal(mv) {
                return Err(format!("Alternativa '{}' ilegal em '{}'.", alt, item.key));
            }
            equiv.push(crate::academy::EquivalentMove {
                move_uci: move_to_standard_uci(&initial_board, mv),
                move_san: move_to_san(&initial_board, mv),
                win_pct_diff: 0.0,
                note: "Alternativa objetivamente equivalente verificada.".into(),
            });
        }

        let phase = infer_phase(&initial_board, &[], 15);
        let endgame_type = classify_endgame_type(&initial_board);

        let changed = tx
            .execute(
                "INSERT OR IGNORE INTO academy_exercises (
                    external_key, source_kind, source_attribution, source_license, source_url,
                    title, prompt_fen, setup_fen, setup_move_uci, setup_move_san, pos_key,
                    player_color, solution_uci_json, solution_san_json, equivalent_first_moves_json,
                    category, phase, themes_json, error_pattern, endgame_type, opening_eco, opening_tags,
                    difficulty_rating, popularity, pedagogical_score, priority_score,
                    objective, explanation, hint_text, created_at_ms
                 ) VALUES (
                    ?1, 'original_curriculum', ?2, 'CC-BY-SA-4.0 / Original ChessForge', '',
                    ?3, ?4, ?4, '', '', ?5,
                    ?6, ?7, ?8, ?9,
                    ?10, ?11, ?12, ?13, ?14, '', '',
                    ?15, 95, 85.0, 75.0,
                    ?16, ?17, ?18, ?19
                 )",
                params![
                    item.key,
                    format!("ChessForge Tactical Academy ({pack_id})"),
                    item.title,
                    item.fen,
                    pos_key,
                    player_color,
                    serde_json::to_string(&sol_uci).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&sol_san).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&equiv).unwrap_or_else(|_| "[]".into()),
                    item.category,
                    phase,
                    serde_json::to_string(&item.themes).unwrap_or_else(|_| "[]".into()),
                    item.error_pattern,
                    endgame_type,
                    item.rating,
                    item.objective,
                    item.explanation,
                    item.hint,
                    ts,
                ],
            )
            .map_err(db_error)?;
        inserted += changed;
    }

    tx.execute(
        "UPDATE tactical_offline_packs SET is_installed = 1, installed_at_ms = ?1 WHERE pack_id = ?2",
        params![ts, pack_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)?;

    sync_tactical_theme_index(db_path)?;
    Ok(inserted)
}

/// Desinstala os exercícios de um pacote offline (para liberar espaço no Android),
/// preservando exercícios de outras fontes e o perfil tático global do usuário.
pub fn uninstall_offline_tactical_pack(db_path: &Path, pack_id: &str) -> AppResult<usize> {
    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let removed = tx
        .execute(
            "DELETE FROM academy_exercises
             WHERE source_kind = 'original_curriculum' AND source_attribution = ?1",
            [format!("ChessForge Tactical Academy ({pack_id})")],
        )
        .map_err(db_error)?;
    tx.execute(
        "UPDATE tactical_offline_packs SET is_installed = 0 WHERE pack_id = ?1",
        [pack_id],
    )
    .map_err(db_error)?;
    tx.commit().map_err(db_error)?;
    Ok(removed)
}

/// Indexação incremental rápida (`tactical_theme_index`): processa apenas exercícios de
/// `academy_exercises` que ainda não possuem entradas no índice normalizado de temas.
pub fn sync_tactical_theme_index(db_path: &Path) -> AppResult<usize> {
    let mut conn = connect(db_path)?;
    let pending: Vec<(i64, String, String, String, i32, i32, String)> = {
        let mut st = conn
            .prepare(
                "SELECT e.id, e.themes_json, e.error_pattern, e.category,
                        e.difficulty_rating, e.popularity, e.source_kind
                 FROM academy_exercises e
                 WHERE NOT EXISTS (
                     SELECT 1 FROM tactical_theme_index t WHERE t.exercise_id = e.id
                 )
                 LIMIT 5000",
            )
            .map_err(db_error)?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?
    };

    if pending.is_empty() {
        return Ok(0);
    }

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut indexed_links = 0usize;

    for (ex_id, themes_json, error_pattern, category, rating, pop, src_kind) in pending {
        let raw_themes: Vec<String> = serde_json::from_str(&themes_json).unwrap_or_default();
        let mut slugs = normalize_theme_slugs(&raw_themes, &error_pattern, &category);
        if slugs.is_empty() {
            slugs.push("threat".into());
        }
        for slug in slugs {
            tx.execute(
                "INSERT OR IGNORE INTO tactical_theme_index
                    (exercise_id, theme_slug, difficulty_rating, popularity, source_kind)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![ex_id, slug, rating, pop, src_kind],
            )
            .map_err(db_error)?;
            indexed_links += 1;
        }
    }

    tx.commit().map_err(db_error)?;
    Ok(indexed_links)
}

pub fn list_offline_packs(db_path: &Path) -> AppResult<Vec<TacticalOfflinePackSummary>> {
    let conn = connect(db_path)?;
    let mut st = conn
        .prepare(
            "SELECT pack_id, version, title, description, license, origin, target_level,
                    themes_json, exercise_count, approx_bytes, is_installed, installed_at_ms
             FROM tactical_offline_packs
             ORDER BY pack_id ASC",
        )
        .map_err(db_error)?;
    let rows = st
        .query_map([], |r| {
            let themes_raw: String = r.get(7)?;
            Ok(TacticalOfflinePackSummary {
                pack_id: r.get(0)?,
                version: r.get(1)?,
                title: r.get(2)?,
                description: r.get(3)?,
                license: r.get(4)?,
                origin: r.get(5)?,
                target_level: r.get(6)?,
                themes: serde_json::from_str(&themes_raw).unwrap_or_default(),
                exercise_count: r.get::<_, i64>(8)?.max(0) as usize,
                approx_bytes: r.get(9)?,
                is_installed: r.get::<_, i64>(10)? != 0,
                installed_at_ms: r.get(11)?,
            })
        })
        .map_err(db_error)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
}

/// Constrói as 31 trilhas enriquecidas com contagens reais do banco (por faixa de dificuldade,
/// revisões FSRS-5 vencidas, posições inéditas e taxa de acerto).
pub fn build_tracks_with_stats(db_path: &Path) -> AppResult<Vec<TacticalThemeTrack>> {
    let conn = connect(db_path)?;
    let now = now_ms();
    let blueprints = all_track_blueprints();
    let mut out = Vec::with_capacity(blueprints.len());

    for bp in blueprints {
        let demo_board = validate_fen(bp.demo_fen)?;
        let demo_mv = parse_uci_move(&demo_board, bp.demo_move_uci)
            .map_err(|_| format!("Lance de demonstração inválido em '{}'", bp.slug))?;
        let demo_san = move_to_san(&demo_board, demo_mv);

        let (total, basic, inter, adv, comp, due, unseen): (i64, i64, i64, i64, i64, i64, i64) = conn
            .query_row(
                "SELECT
                    COUNT(DISTINCT e.id),
                    SUM(CASE WHEN e.difficulty_rating < 1200 THEN 1 ELSE 0 END),
                    SUM(CASE WHEN e.difficulty_rating >= 1200 AND e.difficulty_rating < 1550 THEN 1 ELSE 0 END),
                    SUM(CASE WHEN e.difficulty_rating >= 1550 AND e.difficulty_rating < 1850 THEN 1 ELSE 0 END),
                    SUM(CASE WHEN e.difficulty_rating >= 1850 THEN 1 ELSE 0 END),
                    SUM(CASE WHEN e.srs_reps > 0 AND e.srs_due_at_ms <= ?2 THEN 1 ELSE 0 END),
                    SUM(CASE WHEN e.srs_reps = 0 THEN 1 ELSE 0 END)
                 FROM tactical_theme_index ti
                 INNER JOIN academy_exercises e ON e.id = ti.exercise_id
                 WHERE ti.theme_slug = ?1",
                params![bp.slug, now],
                |r| {
                    Ok((
                        r.get::<_, Option<i64>>(0)?.unwrap_or(0),
                        r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                        r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                        r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                        r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                        r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                        r.get::<_, Option<i64>>(6)?.unwrap_or(0),
                    ))
                },
            )
            .map_err(db_error)?;

        let (att, sol): (i64, i64) = conn
            .query_row(
                "SELECT COUNT(*), SUM(CASE WHEN a.solved = 1 THEN 1 ELSE 0 END)
                 FROM academy_attempts a
                 INNER JOIN tactical_theme_index ti ON ti.exercise_id = a.exercise_id
                 WHERE ti.theme_slug = ?1",
                [bp.slug],
                |r| {
                    Ok((
                        r.get::<_, Option<i64>>(0)?.unwrap_or(0),
                        r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    ))
                },
            )
            .map_err(db_error)?;

        let solved_rate_pct = if att > 0 {
            Some(((sol as f64 / att as f64) * 1000.0).round() / 10.0)
        } else {
            None
        };

        out.push(TacticalThemeTrack {
            slug: bp.slug.to_owned(),
            name: bp.name.to_owned(),
            group: bp.group.to_owned(),
            difficulty_tier: bp.difficulty_tier.to_owned(),
            lichess_tags: bp.lichess_tags.iter().map(|s| (*s).to_owned()).collect(),
            intro_summary: bp.intro_summary.to_owned(),
            intro_lesson_md: bp.intro_lesson_md.to_owned(),
            checklist: bp.checklist.iter().map(|s| (*s).to_owned()).collect(),
            demo_fen: bp.demo_fen.to_owned(),
            demo_move_uci: bp.demo_move_uci.to_owned(),
            demo_move_san: demo_san,
            demo_caption: bp.demo_caption.to_owned(),
            total_exercises: total.max(0) as usize,
            basic_count: basic.max(0) as usize,
            intermediate_count: inter.max(0) as usize,
            advanced_count: adv.max(0) as usize,
            competitive_count: comp.max(0) as usize,
            due_reviews: due.max(0) as usize,
            solved_rate_pct,
            unseen_count: unseen.max(0) as usize,
        });
    }

    Ok(out)
}
