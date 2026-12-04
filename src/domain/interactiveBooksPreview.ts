import { Chess } from 'chess.js'
import type {
  AddBookAnnotationRequest,
  BookAnnotationView,
  BookDetailView,
  BookExerciseView,
  BookImportJobView,
  BookPageReferenceView,
  BookPositionView,
  BookProgressView,
  BookReviewItemView,
  BooksShelfFilter,
  BooksShelfOverview,
  BookStudyUnitView,
  BookSummaryView,
  LinkBookPdfAndPageRequest,
  SaveBookCheckpointRequest,
  SubmitBookAttemptRequest,
  SubmitBookAttemptResult,
} from '../infrastructure/desktop'

export const ALL_BOOK_CATEGORIES = [
  'Fundamentos',
  'Aberturas',
  'Táticas',
  'Combinações',
  'Meio-jogo',
  'Estratégia',
  'Ataque',
  'Defesa',
  'Finais',
  'Partidas de mestres',
  'Preparação competitiva',
] as const

export const UNIT_TYPE_LABELS: Record<string, string> = {
  conceptual_intro: 'Introdução conceitual',
  theoretical_explanation: 'Explicação teórica',
  position_showcase: 'Demonstração de posição',
  step_by_step_demo: 'Demonstração lance a lance',
  full_game_analysis: 'Análise de partida completa',
  variation_exploration: 'Exploração de variantes',
  pattern_recognition: 'Reconhecimento de padrões',
  move_choice: 'Escolha de lance',
  plan_choice: 'Escolha de plano',
  threat_identification: 'Identificação de ameaças',
  blind_calculation: 'Cálculo sem movimentar peças',
  positional_evaluation: 'Avaliação posicional',
  engine_practice: 'Prática contra engine',
  winning_endgame_conversion: 'Conversão de finais ganhos',
  drawn_endgame_defense: 'Defesa de finais empatados',
  unsound_sacrifice_detection: 'Identificação de sacrifícios incorretos',
  guess_master_move: 'Adivinhe o lance do mestre',
  content_review: 'Revisão de conteúdo',
  mastery_assessment: 'Avaliação de domínio',
  unseen_transfer_exercise: 'Exercício inédito de transferência',
}

export const LEVEL_LABELS: Record<string, string> = {
  basic: 'Básico',
  intermediate: 'Intermediário',
  advanced: 'Avançado',
  competitive: 'Competitivo',
  specialist: 'Especialista',
}

export const PERMISSION_DISPLAY: Record<string, string> = {
  public_open: 'Público aberto (CC0 / Domínio público)',
  public_with_attribution: 'Público com atribuição',
  licensed_local_pack: 'Pacote educacional autorizado',
  reference_metadata_only: 'Metadados + curso original',
  private_local_only: 'PDF pessoal privado (100% local)',
  restricted_no_redistribution: 'Restrito (sem redistribuição)',
}

/** Valida e converte uma sequência livre SAN ou UCI usando `chess.js` sem mutar a posição original. */
export function parseFreeVariationChessJs(
  baseFen: string,
  rawLine: string,
): { movesUci: string[]; movesSan: string[]; resultingFen: string } {
  const chess = new Chess(baseFen.trim())
  const movesUci: string[] = []
  const movesSan: string[] = []

  const tokens = rawLine
    .trim()
    .split(/\s+/)
    .filter((t) => t.length > 0 && !/^\d+\.+$/.test(t))

  for (const rawTok of tokens) {
    const clean = rawTok.replace(/[!?]+$/g, '')
    let applied = null
    if (/^[a-h][1-8][a-h][1-8][qrbn]?$/i.test(clean)) {
      const from = clean.slice(0, 2).toLowerCase()
      const to = clean.slice(2, 4).toLowerCase()
      const promotion = clean.length === 5 ? clean[4]!.toLowerCase() : undefined
      applied = chess.move({ from, to, promotion })
    } else {
      const ptMapped = clean
        .replace(/^C(?=[a-h1-8x])/, 'N')
        .replace(/^T(?=[a-h1-8x])/, 'R')
        .replace(/^D(?=[a-h1-8x])/, 'Q')
      try {
        applied = chess.move(clean)
      } catch {
        applied = chess.move(ptMapped)
      }
    }
    if (!applied) {
      throw new Error(`Lance ilegal na sequência: '${rawTok}'`)
    }
    movesUci.push(`${applied.from}${applied.to}${applied.promotion ?? ''}`)
    movesSan.push(applied.san)
  }

  if (movesUci.length === 0) {
    throw new Error('Informe ao menos um lance válido.')
  }
  return { movesUci, movesSan, resultingFen: chess.fen() }
}

/** Valida independentemente via `chess.js` todas as posições, linhas principais, variantes e soluções de um livro. */
export function validateBookUnitsWithChessJs(units: BookStudyUnitView[]): {
  valid: boolean
  checkedPositions: number
  errors: string[]
} {
  const errors: string[] = []
  let checkedPositions = 0
  for (const unit of units) {
    for (const pos of unit.positions) {
      checkedPositions += 1
      try {
        const board = new Chess(pos.originalFen)
        const snapshots: string[] = [board.fen()]
        for (const san of pos.mainlineSan) {
          const mv = board.move(san)
          if (!mv) throw new Error(`SAN ilegal '${san}'`)
          snapshots.push(board.fen())
        }
        for (const v of pos.variations) {
          const anchor = Math.min(Math.max(0, v.anchorPly), snapshots.length - 1)
          const vb = new Chess(snapshots[anchor]!)
          for (const vsan of v.movesSan) {
            if (!vb.move(vsan)) throw new Error(`Variante '${v.label}' ilegal em '${vsan}'`)
          }
        }
        if (pos.solutionUci.length > 0) {
          const sb = new Chess(pos.originalFen)
          for (const u of pos.solutionUci) {
            const mv = sb.move({
              from: u.slice(0, 2),
              to: u.slice(2, 4),
              promotion: u.length === 5 ? u[4] : undefined,
            })
            if (!mv) throw new Error(`Solução UCI ilegal '${u}'`)
          }
        }
      } catch (err) {
        errors.push(`${pos.positionCode}: ${err instanceof Error ? err.message : String(err)}`)
      }
    }
  }
  return { valid: errors.length === 0, checkedPositions, errors }
}

// ============================================================================
// Estado determinístico em memória para preview / navegador / E2E
// ============================================================================

function makeEmptyProgress(bookId: string, exercisesTotal: number): BookProgressView {
  return {
    bookId,
    readUnits: [],
    completedUnitIds: [],
    readPct: 0,
    activitiesCompletedPct: 0,
    demonstratedMasteryPct: 0,
    retentionPct: 0,
    accuracyPct: 0,
    avgSolveMs: 0,
    totalStudyTimeSec: 0,
    exercisesCompleted: 0,
    exercisesTotal,
    dueReviewsCount: 0,
    attemptsCount: 0,
    hintsUsedCount: 0,
    masteredConcepts: [],
    deficientConcepts: [],
    masteryStatus: 'not_started',
    blockingMasteryReasons: [
      'Concluir ao menos 80% das atividades práticas do livro com precisão >= 75%.',
      'Resolver ao menos 75% das atividades aprovadas sem depender de dicas.',
      'Aprovar ao menos 1 exercício inédito de transferência de conhecimento sem dicas.',
      'Confirmar retenção espaçada FSRS-5 ativa (>= 2 recordações estáveis com retenção >= 70%).',
    ],
    lastMode: 'interactive_course',
    lastUnitId: '',
    lastPositionId: '',
    lastPly: 0,
    lastPhysicalPdfPage: 1,
    lastPrintedPage: '',
    lastActivityAtMs: 0,
  }
}

function buildFoundations20Units(): BookStudyUnitView[] {
  const defs: Array<{
    idx: number
    utype: string
    title: string
    expl: string
    quote: string
    qpage: string
    concept: string
    targetMod: string
    fen: string
    explicitMeta: boolean
    orient: 'white' | 'black'
    mainSan: string[]
    solUci: string[]
    altUci: string[]
    exType: string
    mode: string
    prompt: string
    expChoice?: string
    expVerdict?: string
    targetSq?: string
    minPlies?: number
    disallowHints?: boolean
    options?: string[]
    hints?: string[]
    refutation?: string
    solExpl: string
    unseen?: boolean
    reuseGame?: string | null
  }> = [
    {
      idx: 1,
      utype: 'conceptual_intro',
      title: '1. Introdução Conceitual: Tempo, Centro e Segurança do Rei',
      expl: 'Antes de calcular variantes profundas, todo estudo literário começa pela harmonia entre desenvolvimento rápido, controle central e roque oportuno.',
      quote: '"First of all, study simple endings before complex openings." — Capablanca, Chess Fundamentals (1921, ed. original em domínio público).',
      qpage: 'Ed. 1921, Cap. I, p. 3',
      concept: 'desenvolvimento_central',
      targetMod: 'openings',
      fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
      explicitMeta: true,
      orient: 'white',
      mainSan: ['e4', 'e5', 'Nf3', 'Nc6', 'Bc4', 'Bc5', 'O-O'],
      solUci: ['e2e4'],
      altUci: ['d2d4'],
      exType: 'comprehension_question',
      mode: 'choice',
      prompt: 'Qual princípio explica estudar finais simples e coordenação de peças desde o início?',
      expChoice: 'Compreender para onde as peças se dirigem na simplificação e coordenar rei e torres',
      options: [
        'Decorar 25 lances de abertura sem entender planos de final',
        'Compreender para onde as peças se dirigem na simplificação e coordenar rei e torres',
        'Evitar trocas de peças em qualquer circunstância',
      ],
      hints: ['Pense na conexão entre o meio-jogo e o final resultante.'],
      solExpl: 'Entender finais simples orienta quais trocas favorecem sua estrutura desde a abertura.',
    },
    {
      idx: 2,
      utype: 'theoretical_explanation',
      title: '2. Explicação Teórica: Oposição Direta e Casas-Chave',
      expl: 'Quando dois reis se enfrentam separados por uma casa na mesma coluna ou fileira, quem NÃO tem a vez possui a oposição e força o recuo adversário.',
      quote: '"The King becomes a fighting piece in the endgame." — Capablanca, Chess Fundamentals (1921).',
      qpage: 'Ed. 1921, Cap. I, p. 11',
      concept: 'oposicao',
      targetMod: 'endgames',
      fen: '4k3/8/4K3/4P3/8/8/8/8 b - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Kf8', 'Kd7', 'Kf7', 'e6+', 'Kf6', 'e7'],
      solUci: ['e8f8'],
      altUci: ['e8d8'],
      exType: 'comprehension_question',
      mode: 'choice',
      prompt: 'Por que as Brancas vencem com Rei em e6, Peão em e5 e Pretas com Rei em e8 (vez das Pretas)?',
      expChoice: 'Porque as Brancas detêm a oposição direta e flanqueiam para d7 ou f7 assim que o rei preto ceder',
      options: [
        'Porque as Brancas dão xeque imediato com e5-e6+',
        'Porque as Brancas detêm a oposição direta e flanqueiam para d7 ou f7 assim que o rei preto ceder',
        'A posição é empate teórico inevitável',
      ],
      hints: ['Observe quem precisa mover o rei primeiro.'],
      solExpl: 'Com a oposição na 6ª fileira, o rei branco invade d7 ou f7 e controla e8.',
    },
    {
      idx: 3,
      utype: 'position_showcase',
      title: '3. Demonstração de Posição: Posto Avançado em d5 vs. Bispo Mau',
      expl: 'Diagrama clássico de avaliação estática comparando um cavalo inexpugnável em d5 contra um bispo restrito pelos próprios peões.',
      quote: '',
      qpage: 'Diagrama Didático, p. 19',
      concept: 'posto_avancado',
      targetMod: 'middlegame',
      fen: 'r4rk1/pp2ppbp/2np2p1/3N4/2P1P3/6P1/PP3PBP/R4RK1 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Rab1', 'Rab8', 'b4'],
      solUci: ['a1b1'],
      altUci: ['f1d1', 'b2b4'],
      exType: 'move_choice',
      mode: 'exact_or_alt_uci',
      prompt: 'Escolha um lance construtivo para expandir na ala da dama aproveitando d5.',
      hints: ['Prepare o avanço b2-b4 com a torre de a1.'],
      solExpl: '1. Tab1 prepara b2-b4 mantendo o cavalo soberano em d5.',
    },
    {
      idx: 4,
      utype: 'step_by_step_demo',
      title: '4. Demonstração Lance a Lance: A Construção da Ponte de Lucena',
      expl: 'Percorra lance a lance a técnica de usar a própria torre na 4ª fileira como escudo contra xeques.',
      quote: '',
      qpage: 'Cap. Finais de Torre, p. 24',
      concept: 'finais_torre_lucena',
      targetMod: 'endgames',
      fen: '1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Rc4', 'Kd7', 'Rd4+', 'Ke7', 'Kc7', 'Rc2+', 'Kb6', 'Rb2+', 'Kc6', 'Rc2+', 'Kb5', 'Rb2+', 'Rb4'],
      solUci: ['c1c4'],
      altUci: [],
      exType: 'move_choice',
      mode: 'exact_or_alt_uci',
      prompt: 'Execute o primeiro lance preparatório clássico da Ponte de Lucena com a torre branca.',
      hints: ['Suba a torre para a 4ª fileira!'],
      refutation: '1. Rc4!',
      solExpl: '1. Tc4! prepara a interposição em b4 após a saída do rei branco.',
    },
    {
      idx: 5,
      utype: 'full_game_analysis',
      title: '5. Análise de Partida Completa: Capablanca vs. Fonaroff (1918)',
      expl: 'Vínculo direto sem duplicação à partida histórica da ChessForge Library.',
      quote: '',
      qpage: 'Partidas Ilustrativas, p. 31',
      concept: 'coordenacao_ataque',
      targetMod: 'library',
      fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
      explicitMeta: true,
      orient: 'white',
      mainSan: ['e4', 'e5', 'Nf3', 'Nc6', 'Bb5', 'd6', 'd4', 'Bd7', 'Nc3', 'Nf6', 'O-O', 'Be7', 'Re1', 'exd4', 'Nxd4', 'Nxd4', 'Qxd4', 'Bxb5', 'Nxb5', 'O-O'],
      solUci: ['e2e4'],
      altUci: ['d2d4'],
      exType: 'comprehension_question',
      mode: 'choice',
      prompt: 'Qual vantagem estratégica Capablanca obtém após 7...exd4 8.Cxd4?',
      expChoice: 'Vantagem de espaço central e liberdade superior de manobra para dama e peças menores',
      options: [
        'Ganho imediato de uma peça menor no lance 8',
        'Vantagem de espaço central e liberdade superior de manobra para dama e peças menores',
        'Ataque de peões com g2-g4 antes do roque',
      ],
      solExpl: 'As Brancas dominam o centro com espaço e linhas abertas.',
      reuseGame: 'gm-capablanca-fonaroff-1918',
    },
    {
      idx: 6,
      utype: 'variation_exploration',
      title: '6. Exploração de Variantes: Italiana vs. Defesa dos Dois Cavalos',
      expl: 'Compare 3...Bc5 com 3...Cf6 explorando subvariantes sem destruir a linha principal.',
      quote: '',
      qpage: 'Seção Aberturas Clássicas, p. 36',
      concept: 'aberturas_abertas',
      targetMod: 'openings',
      fen: 'r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3',
      explicitMeta: true,
      orient: 'black',
      mainSan: ['Bc5', 'c3', 'Nf6', 'd4', 'exd4', 'cxd4', 'Bb4+'],
      solUci: ['f8c5'],
      altUci: ['g8f6'],
      exType: 'move_choice',
      mode: 'exact_or_alt_uci',
      prompt: 'Jogue uma das duas respostas clássicas principais das Pretas contra 3.Bc4.',
      solExpl: '3...Bc5 e 3...Cf6 são os dois caminhos fundamentais.',
    },
    {
      idx: 7,
      utype: 'pattern_recognition',
      title: '7. Reconhecimento de Padrões: Rede de Mate Sufocado',
      expl: 'Reconheça instantaneamente a geometria do rei bloqueado pelas próprias peças.',
      quote: '',
      qpage: 'Caderno de Padrões, p. 42',
      concept: 'mate_sufocado',
      targetMod: 'tactics',
      fen: '6rk/6pp/7N/8/8/8/5Q2/6K1 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Nf7#'],
      solUci: ['h6f7'],
      altUci: [],
      exType: 'pattern_recognition',
      mode: 'pattern_square_and_move',
      targetSq: 'f7',
      prompt: 'Identifique a casa crítica do mate sufocado e execute o lance.',
      solExpl: '1. Cf7# aplica o mate sufocado.',
    },
    {
      idx: 8,
      utype: 'move_choice',
      title: '8. Escolha de Lance: Garfo Real na Sétima Fileira',
      expl: 'Explore a falta de coordenação entre o rei em g8 e a torre solta em c8.',
      quote: '',
      qpage: 'Tática Essencial, p. 46',
      concept: 'garfo',
      targetMod: 'tactics',
      fen: '2r3k1/5ppp/8/3N4/8/8/5PPP/3R2K1 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Ne7+', 'Kf8', 'Nxc8'],
      solUci: ['d5e7'],
      altUci: [],
      exType: 'move_choice',
      mode: 'exact_or_alt_uci',
      prompt: 'Brancas jogam e ganham material decisivo com ataque duplo.',
      solExpl: '1. Ce7+ captura a torre em c8.',
    },
    {
      idx: 9,
      utype: 'plan_choice',
      title: '9. Escolha de Plano: Ataque da Minoria na Estrutura Carlsbad',
      expl: 'Selecione o plano estratégico correto e execute o lance inicial no tabuleiro.',
      quote: '',
      qpage: 'Estruturas Clássicas, p. 52',
      concept: 'ataque_minoria_carlsbad',
      targetMod: 'middlegame',
      fen: 'r1bq1rk1/pp1nbppp/2p2n2/3p4/3P4/2NBPN2/PP3PPP/R1BQ1RK1 w - - 0 9',
      explicitMeta: true,
      orient: 'white',
      mainSan: ['b4', 'a6', 'Rb1'],
      solUci: ['b2b4'],
      altUci: ['a1b1'],
      exType: 'plan_choice',
      mode: 'plan_and_move',
      prompt: 'Selecione o plano clássico na Carlsbad e jogue b4 ou Tb1.',
      expChoice: 'Avançar a minoria a2-b2 (Tb1 e b4-b5) para criar peão atrasado ou isolado em c6',
      options: [
        'Lançar g2-g4 imediatamente enfraquecendo o próprio roque',
        'Avançar a minoria a2-b2 (Tb1 e b4-b5) para criar peão atrasado ou isolado em c6',
        'Trocar o bispo de d3 por f6 sem preparação',
      ],
      solExpl: 'O ataque da minoria b4-b5 cria debilidade duradoura em c6.',
    },
    {
      idx: 10,
      utype: 'threat_identification',
      title: '10. Identificação de Ameaças: Vigilância da Primeira Fileira',
      expl: 'Identifique o que o oponente ameaçaria se tivesse a vez e neutralize com profilaxia.',
      quote: '',
      qpage: 'Profilaxia Tática, p. 58',
      concept: 'profilaxia_ameacas',
      targetMod: 'tactics',
      fen: '6k1/5ppp/8/8/8/2q5/5PPP/3R2K1 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['h3'],
      solUci: ['h2h3'],
      altUci: ['g2g3', 'f2f3', 'd1f1', 'g1f1'],
      exType: 'threat_identification',
      mode: 'threat_and_defense',
      prompt: 'Selecione a ameaça direta das Pretas e jogue uma defesa profilática legal.',
      expChoice: 'c3e1',
      options: [
        'c3e1 (Qe1# — mate na primeira fileira)',
        'c3c2 (ataque ao peão f2)',
        'g8h8 (profilaxia do rei preto)',
      ],
      solExpl: 'As Pretas ameaçam ...De1#; 1. h3 abre casa de escape.',
    },
    {
      idx: 11,
      utype: 'blind_calculation',
      title: '11. Cálculo sem Movimentar Peças: Sacrifício de Desvio na Oitava',
      expl: 'Com o tabuleiro travado, visualize toda a variante forçada de 3 meios-lances.',
      quote: '',
      qpage: 'Laboratório de Visualização, p. 63',
      concept: 'calculo_forcado',
      targetMod: 'middlegame',
      fen: 'r5k1/5ppp/8/8/8/8/4QPPP/4R1K1 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Qe8+', 'Rxe8', 'Rxe8#'],
      solUci: ['e2e8', 'a8e8', 'e1e8'],
      altUci: [],
      exType: 'blind_calculation',
      mode: 'blind_line',
      minPlies: 3,
      prompt: 'Sem mover peças no tabuleiro, digite a sequência de 3 meios-lances (ex.: Qe8+ Rxe8 Rxe8#).',
      hints: ['Visualize 1. De8+ e a única resposta legal das Pretas.'],
      refutation: '1. Qe8+ Rxe8 2. Rxe8#',
      solExpl: '1. De8+! Txe8 2. Txe8# conclui o mate no corredor.',
    },
    {
      idx: 12,
      utype: 'positional_evaluation',
      title: '12. Avaliação Posicional: Torre Ativa na Sétima vs. Rei Cortado',
      expl: 'Avalie quem está melhor pelo domínio da 7ª fileira e indique continuação.',
      quote: '',
      qpage: 'Avaliação de Finais de Torres, p. 68',
      concept: 'torre_na_setima',
      targetMod: 'middlegame',
      fen: '6k1/1R3ppp/4p3/8/8/4P3/5PPP/6K1 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['g4', 'g5', 'Kg2'],
      solUci: ['g2g4'],
      altUci: ['g1f1', 'h2h3', 'h2h4', 'g2g3'],
      exType: 'positional_evaluation',
      mode: 'verdict_and_move',
      expVerdict: 'white_better',
      prompt: 'Avalie a posição e indique um lance útil para melhorar a posição branca.',
      options: [
        'white_better — Brancas têm clara vantagem pela torre dominante na 7ª cortando o rei preto',
        'equal — Igualdade morta imediata',
        'black_better — Pretas vencem pelo peão central em e6',
      ],
      solExpl: 'A torre na 7ª fileira garante clara vantagem às Brancas.',
    },
    {
      idx: 13,
      utype: 'engine_practice',
      title: '13. Prática contra Engine: Restrição Metódica com Dama e Rei',
      expl: 'Reduza metodicamente a caixa do rei adversário sem afogá-lo.',
      quote: '',
      qpage: 'Finais Elementares, p. 74',
      concept: 'mates_elementares',
      targetMod: 'endgames',
      fen: '8/8/8/4k3/8/8/3QK3/8 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Qe3+', 'Kd5', 'Kd3'],
      solUci: ['d2e3'],
      altUci: ['e2f3', 'e2d3', 'd2d3', 'd2b4', 'd2g5'],
      exType: 'engine_practice',
      mode: 'exact_or_alt_uci',
      prompt: 'Inicie a restrição técnica contra a engine.',
      solExpl: '1. De3+ reduz a caixa do rei preto em cooperação com o rei branco.',
    },
    {
      idx: 14,
      utype: 'winning_endgame_conversion',
      title: '14. Conversão de Final Ganho: Rei na Sexta Fileira à Frente do Peão',
      expl: 'Converta o final ganho controlando a casa de promoção e8.',
      quote: '',
      qpage: 'Conversão Técnica, p. 79',
      concept: 'conversao_finais_peoes',
      targetMod: 'endgames',
      fen: '3k4/8/5K2/4P3/8/8/8/8 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Kf7', 'Kd7', 'e6+', 'Kd8', 'e7+'],
      solUci: ['f6f7'],
      altUci: ['e5e6'],
      exType: 'winning_endgame_conversion',
      mode: 'exact_or_alt_uci',
      prompt: 'Converta este final ganho escolhendo um lance que garanta a coroação.',
      solExpl: '1. Rf7! controla e7 e e8 simultaneamente.',
    },
    {
      idx: 15,
      utype: 'drawn_endgame_defense',
      title: '15. Defesa de Final Empatado: O Corte de Philidor na Terceira Fileira',
      expl: 'Impeça o rei atacante de cruzar para a sexta fileira.',
      quote: '',
      qpage: 'Defesa Técnica em Finais, p. 84',
      concept: 'defesa_philidor',
      targetMod: 'endgames',
      fen: '4k3/R7/8/4K3/4P3/8/8/1r6 b - - 0 1',
      explicitMeta: false,
      orient: 'black',
      mainSan: ['Rb6', 'Kf5', 'Rc6', 'e5', 'Rc1'],
      solUci: ['b1b6'],
      altUci: [],
      exType: 'drawn_endgame_defense',
      mode: 'exact_or_alt_uci',
      prompt: 'Pretas jogam e asseguram o empate teórico de Philidor.',
      solExpl: '1... Tb6! estabelece a barreira na 6ª fileira.',
    },
    {
      idx: 16,
      utype: 'unsound_sacrifice_detection',
      title: '16. Identificação de Sacrifício Incorreto: Refutando Bxf7+ Precipitado',
      expl: 'Avalie a ausência de peças atacantes de apoio e refute capturando o material.',
      quote: '',
      qpage: 'Crítica de Sacrifícios, p. 90',
      concept: 'refutacao_sacrificio',
      targetMod: 'tactics',
      fen: 'r1bq1rk1/pppp1Bpp/2n2n2/4p3/4P3/5N2/PPPP1PPP/RNBQ1RK1 b - - 0 5',
      explicitMeta: true,
      orient: 'black',
      mainSan: ['Rxf7', 'Ng5', 'Rf8'],
      solUci: ['f8f7'],
      altUci: ['g8h8'],
      exType: 'unsound_sacrifice_detection',
      mode: 'unsound_verdict_and_refutation',
      expVerdict: 'unsound',
      prompt: 'Classifique o sacrifício Bxf7+ e execute a refutação correta no tabuleiro!',
      options: [
        'unsound — Sacrifício incorreto: as Pretas capturam em f7 mantendo peça a mais e rei seguro',
        'sound — Sacrifício vencedor para as Brancas',
      ],
      refutation: '5... Rxf7! 6. Ng5 Rf8',
      solExpl: 'Sacrifício incorreto: 5...Txf7! deixa as Pretas com peça limpa a mais.',
    },
    {
      idx: 17,
      utype: 'guess_master_move',
      title: '17. Adivinhe o Lance do Mestre: Ruptura Central de Morphy',
      expl: 'Xadrez Solitário sobre a Partida da Ópera (Paris, 1858).',
      quote: '',
      qpage: 'Xadrez Solitário Clássico, p. 96',
      concept: 'iniciativa_abertura_linhas',
      targetMod: 'library',
      fen: 'rnbqkbnr/ppp2ppp/3p4/4p3/3PP3/5N2/PPP2PPP/RNBQKB1R w KQkq - 0 4',
      explicitMeta: true,
      orient: 'white',
      mainSan: ['Bc4', 'exd4', 'Nxd4'],
      solUci: ['f1c4'],
      altUci: ['b1c3', 'd4e5'],
      exType: 'guess_master_move',
      mode: 'guess_master',
      prompt: 'Adivinhe o lance jogado por Paul Morphy no lance 4 das Brancas!',
      solExpl: 'Morphy jogou 4. Bc4! mirando f7 com ganho de tempo.',
      reuseGame: 'gm-morphy-opera-1858',
    },
    {
      idx: 18,
      utype: 'content_review',
      title: '18. Revisão de Conteúdo: Síntese Ativa de Defesa de Torre',
      expl: 'Consolide para a retenção FSRS-5 a barreira na sexta fileira.',
      quote: '',
      qpage: 'Síntese de Revisão, p. 102',
      concept: 'defesa_philidor',
      targetMod: 'endgames',
      fen: '3k4/R7/8/3K4/3P4/8/8/2r5 b - - 0 1',
      explicitMeta: false,
      orient: 'black',
      mainSan: ['Rc6'],
      solUci: ['c1c6'],
      altUci: [],
      exType: 'content_review',
      mode: 'exact_or_alt_uci',
      prompt: 'Revisão ativa: erga a barreira de Philidor na 6ª fileira.',
      solExpl: '1... Tc6! impede a infiltração do rei branco.',
    },
    {
      idx: 19,
      utype: 'mastery_assessment',
      title: '19. Avaliação de Domínio: Arremate Exato de Torre e Rei',
      expl: 'Exame prático com dicas desativadas e avaliação oculta.',
      quote: '',
      qpage: 'Exame do Capítulo, p. 108',
      concept: 'mates_elementares',
      targetMod: 'endgames',
      fen: '3k4/R7/3K4/8/8/8/8/8 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Ra8#'],
      solUci: ['a7a8'],
      altUci: [],
      exType: 'mastery_assessment',
      mode: 'exact_or_alt_uci',
      disallowHints: true,
      prompt: 'Avaliação de Domínio (sem dicas): dê o xeque-mate em 1 lance.',
      solExpl: '1. Ta8# utiliza a oposição do rei em d6.',
    },
    {
      idx: 20,
      utype: 'unseen_transfer_exercise',
      title: '20. Transferência de Conhecimento (Inédita): Ponte de Lucena no Flanco do Rei',
      expl: 'Posição espelhada inédita para comprovar transferência real de conhecimento sem dicas.',
      quote: '',
      qpage: 'Prova de Transferência, p. 112',
      concept: 'finais_torre_lucena',
      targetMod: 'endgames',
      fen: '8/3k2P1/8/6K1/4R3/8/6r1/8 w - - 0 1',
      explicitMeta: false,
      orient: 'white',
      mainSan: ['Rg4', 'Rxg4+', 'Kxg4', 'Ke7', 'Kg5', 'Kf7', 'Kh6', 'Kg8', 'Kg6'],
      solUci: ['e4g4'],
      altUci: [],
      exType: 'unseen_transfer_exercise',
      mode: 'exact_or_alt_uci',
      disallowHints: true,
      unseen: true,
      prompt: 'Exercício Inédito de Transferência (sem dicas): seu rei em g5 está em xeque por Tg2. Erga a Ponte de Lucena!',
      solExpl: '1. Tg4! intercepta o xeque na 4ª fileira e assegura a coroação de g7.',
    },
  ]

  return defs.map((d) => {
    const b = new Chess(d.fen)
    const mlUci: string[] = []
    for (const s of d.mainSan) {
      const m = b.move(s)
      if (m) mlUci.push(`${m.from}${m.to}${m.promotion ?? ''}`)
    }
    const uid = `unit-fund-${String(d.idx).padStart(2, '0')}`
    const pid = `pos-fund-${String(d.idx).padStart(2, '0')}`
    const eid = `ex-fund-${String(d.idx).padStart(2, '0')}`
    const secId = d.idx <= 7 ? 'sec-fund-1' : d.idx <= 14 ? 'sec-fund-2' : 'sec-fund-3'

    const pos: BookPositionView = {
      id: pid,
      bookId: 'book-fundamentos-vivos',
      unitId: uid,
      positionCode: `D-FUND-${String(d.idx).padStart(2, '0')}`,
      title: d.title,
      originalFen: d.fen,
      fenHasExplicitCastling: d.explicitMeta,
      fenHasExplicitEp: d.explicitMeta,
      fenHasExplicitClocks: d.explicitMeta,
      knownMoveHistoryUci: '',
      missingFenFields: d.explicitMeta
        ? []
        : [
            'castling_rights_not_stated_in_source',
            'en_passant_not_stated_in_source',
            'move_counters_not_stated_in_source',
            'repetition_history_unknown',
          ],
      sideToMove: new Chess(d.fen).turn(),
      boardOrientation: d.orient,
      mainlineUci: mlUci,
      mainlineSan: d.mainSan,
      variations:
        d.idx === 6
          ? [
              {
                id: 'var-two-knights',
                label: '3...Cf6 (Defesa dos Dois Cavalos)',
                anchorPly: 0,
                movesUci: ['g8f6', 'f3g5', 'd7d5', 'e4d5', 'c6a5'],
                movesSan: ['Nf6', 'Ng5', 'd5', 'exd5', 'Na5'],
                explanationOriginal:
                  'Contragolpe dinâmico imediato sobre o peão central e4.',
              },
            ]
          : [],
      arrows:
        d.solUci[0] && d.solUci[0].length >= 4 && d.idx <= 6
          ? [{ from: d.solUci[0].slice(0, 2), to: d.solUci[0].slice(2, 4), label: 'Ideia temática' }]
          : [],
      highlights: d.targetSq ? [d.targetSq] : d.idx === 3 ? ['d5', 'd6'] : [],
      pieceCallouts:
        d.idx === 3
          ? [
              {
                square: 'd5',
                pieceLabel: 'Cavalo em Posto Avançado',
                roleNote: 'Inexpugnável por peões pretos e pressiona e7 e c7.',
              },
            ]
          : [],
      moveComments: d.mainSan[0]
        ? [
            {
              ply: 1,
              authorAuthorized: d.quote,
              pageReference: d.qpage,
              chessforgeEditorial: `Comentário autoral ChessForge sobre ${d.mainSan[0]}: aplica '${d.concept}'.`,
              engineAnalysis: 'Linha principal validada via motor de regras.',
            },
          ]
        : [],
      originLabel: 'Project Gutenberg #33870 (1921) + Original ChessForge',
      physicalPdfPage: null,
      printedPage: String(10 + d.idx * 3),
      diagramIdentifier: `Diag. ${d.idx}`,
      solutionUci: d.solUci,
      alternativesUci: d.altUci,
      confidenceLevel: d.explicitMeta ? 'exact' : 'inferred_partial',
      validationStatus: d.explicitMeta ? 'verified' : 'partial_metadata',
      permissionLevel: 'public_with_attribution',
      reuseLibraryGameId: d.reuseGame ?? null,
      reuseCatalogGameId: null,
    }

    const ex: BookExerciseView = {
      id: eid,
      bookId: 'book-fundamentos-vivos',
      unitId: uid,
      positionId: pid,
      exerciseCode: `EX-FUND-${String(d.idx).padStart(2, '0')}`,
      activityType: d.exType,
      promptText: d.prompt,
      evaluationCriteria: {
        mode: d.mode,
        targetSquare: d.targetSq ?? '',
        expectedChoice: d.expChoice ?? '',
        expectedVerdict: d.expVerdict ?? '',
        minLinePlies: d.minPlies ?? 0,
        disallowHints: Boolean(d.disallowHints),
        hideEvalDuringAttempt: true,
      },
      options: d.options ?? [],
      expectedMovesUci: d.solUci,
      acceptedAlternativesUci: d.altUci,
      refutationLineSan: d.refutation ?? d.mainSan.join(' '),
      progressiveHints: d.hints ?? ['Examine xeques, capturas e casas-chave antes de decidir.'],
      solutionExplanationOriginal: d.solExpl,
      isUnseenTransfer: Boolean(d.unseen),
      difficulty: 1200 + d.idx * 35,
      sortOrder: 1,
    }

    return {
      id: uid,
      bookId: 'book-fundamentos-vivos',
      sectionId: secId,
      unitCode: `FUND-${String(d.idx).padStart(2, '0')}`,
      title: d.title,
      unitType: d.utype,
      conceptualExplanationOriginal: d.expl,
      authorCommentaryAuthorized: d.quote,
      authorQuoteSourcePage: d.qpage,
      engineAnalysisSummary: `Avaliação computacional Stockfish UCI separada da explicação editorial (foco: ${d.concept}).`,
      concepts: [d.concept],
      crossLinks: [
        {
          targetModule: d.targetMod,
          targetSlug: d.concept,
          relationLabel: `Integrar com ${d.targetMod}`,
        },
      ],
      sortOrder: d.idx,
      estimatedMinutes: 7,
      isRead: false,
      isCompleted: false,
      positions: [pos],
      exercises: [ex],
      gameReferences: d.reuseGame
        ? [
            {
              id: `gref-${uid}`,
              bookId: 'book-fundamentos-vivos',
              unitId: uid,
              libraryGameId: d.reuseGame,
              catalogGameId: null,
              referenceRole: 'model_game',
              criticalPly: 8,
              noteOriginal:
                'Vínculo direto à partida histórica verificada da ChessForge Library (zero duplicação no banco).',
              resolvedTitle: 'Partida Histórica Referenciada (ChessForge Library)',
            },
          ]
        : [],
    }
  })
}

function makeSimpleBookDetail(
  id: string,
  slug: string,
  title: string,
  category: string,
  level: string,
  bibId: string,
  installed: boolean,
  description: string,
  fen: string,
  orient: 'white' | 'black',
  mainSan: string[],
  solUci: string,
  prompt: string,
  solExpl: string,
  targetMod: string,
): BookDetailView {
  const b = new Chess(fen)
  const mlUci = mainSan.map((s) => {
    const m = b.move(s)!
    return `${m.from}${m.to}${m.promotion ?? ''}`
  })
  const secId = `sec-${slug}`
  const uid = `unit-${slug}-1`
  const pid = `pos-${slug}-1`
  const pos: BookPositionView = {
    id: pid,
    bookId: id,
    unitId: uid,
    positionCode: 'DIAG-1',
    title,
    originalFen: fen,
    fenHasExplicitCastling: true,
    fenHasExplicitEp: true,
    fenHasExplicitClocks: true,
    knownMoveHistoryUci: '',
    missingFenFields: [],
    sideToMove: new Chess(fen).turn(),
    boardOrientation: orient,
    mainlineUci: mlUci,
    mainlineSan: mainSan,
    variations: [],
    arrows: [],
    highlights: [],
    pieceCallouts: [],
    moveComments: [],
    originLabel: 'Currículo Literário Original ChessForge',
    physicalPdfPage: null,
    printedPage: '5',
    diagramIdentifier: 'Diag. 1',
    solutionUci: [solUci],
    alternativesUci: [],
    confidenceLevel: 'exact',
    validationStatus: 'verified',
    permissionLevel: 'public_with_attribution',
    reuseLibraryGameId: null,
    reuseCatalogGameId: null,
  }
  const ex1: BookExerciseView = {
    id: `ex-${slug}-1`,
    bookId: id,
    unitId: uid,
    positionId: pid,
    exerciseCode: 'EX-1',
    activityType: 'move_choice',
    promptText: prompt,
    evaluationCriteria: {
      mode: 'exact_or_alt_uci',
      targetSquare: '',
      expectedChoice: '',
      expectedVerdict: '',
      minLinePlies: 0,
      disallowHints: false,
      hideEvalDuringAttempt: true,
    },
    options: [],
    expectedMovesUci: [solUci],
    acceptedAlternativesUci: [],
    refutationLineSan: mainSan.join(' '),
    progressiveHints: ['Analise xeques, capturas e ameaças diretas na posição.'],
    solutionExplanationOriginal: solExpl,
    isUnseenTransfer: false,
    difficulty: 1450,
    sortOrder: 1,
  }
  const ex2: BookExerciseView = {
    ...ex1,
    id: `ex-${slug}-transfer`,
    exerciseCode: 'EX-2-TR',
    activityType: 'unseen_transfer_exercise',
    promptText: `Confirmação sem dicas (${category}): ${prompt}`,
    evaluationCriteria: { ...ex1.evaluationCriteria, disallowHints: true },
    progressiveHints: [],
    isUnseenTransfer: true,
    sortOrder: 2,
  }

  const summary: BookSummaryView = {
    id,
    slug,
    title,
    subtitle: `Caderno Interativo ChessForge — ${category}`,
    authorName: 'Equipe Editorial ChessForge',
    editionLabel: 'Edição Interativa Local-First (2026)',
    language: 'pt-BR',
    description,
    category,
    recommendedLevel: level,
    bibliographicId: bibId,
    originLabel: 'Currículo Literário Original ChessForge',
    permission: {
      scopeKind: 'book',
      scopeId: id,
      permissionLevel: 'public_with_attribution',
      licenseLabel: 'CC-BY-4.0 — Equipe Editorial ChessForge',
      allowPublicExport: true,
      allowAuthorQuote: true,
      copyrightHolder: 'Equipe Editorial ChessForge',
      verificationNote: 'Conteúdo 100% autoral produzido para o ChessForge.',
    },
    validation: {
      targetKind: 'book_pack',
      targetId: id,
      validatorLayer: 'cozy_chess_and_chessjs',
      validationStatus: 'verified',
      confidenceLevel: 'exact',
      missingFenFields: [],
      checksumSha256: `sha256-${slug}`,
      validationNotes: 'Posições e variantes verificadas em duas camadas.',
      validatedAtMs: 1796300000000,
    },
    packageId: `cf-book-pack-${slug}-v1`,
    packageVersion: '1.0.0',
    isBuiltin: true,
    isInstalled: installed,
    isFavorite: false,
    linkedPrivatePdfId: null,
    sectionsCount: 1,
    unitsCount: 1,
    positionsCount: 1,
    progress: makeEmptyProgress(id, 2),
  }

  return {
    summary,
    editions: [
      {
        id: `ed-${id}`,
        bookId: id,
        editionLabel: summary.editionLabel,
        publicationYear: '2026',
        publisherOrRepo: summary.originLabel,
        translatorOrEditor: 'Equipe Editorial ChessForge',
        notationSystem: 'algebraic',
        totalPrintedPages: 24,
        isPrimaryEdition: true,
        editionNotes: 'Edição nativa interativa.',
      },
    ],
    sources: [
      {
        id: `src-${id}`,
        bookId: id,
        sourceKind: 'original_chessforge_pack',
        originLabel: summary.originLabel,
        sourceUrlOrRef: bibId,
        privatePdfId: null,
        importedAtMs: 1796300000000,
        jurisdictionNote: 'Obra original ChessForge.',
      },
    ],
    sections: [
      {
        id: secId,
        bookId: id,
        parentSectionId: null,
        sectionNumber: 'Cap. 1',
        title: `Núcleo Prático de ${category}`,
        summary: description,
        printedPageStart: '1',
        printedPageEnd: '24',
        sortOrder: 1,
      },
    ],
    units: [
      {
        id: uid,
        bookId: id,
        sectionId: secId,
        unitCode: 'CAP-1.1',
        title: `Estudo Essencial: ${title}`,
        unitType: 'move_choice',
        conceptualExplanationOriginal: description,
        authorCommentaryAuthorized: '',
        authorQuoteSourcePage: '',
        engineAnalysisSummary: 'Verificado via motor de regras e integrado ao FSRS-5.',
        concepts: [slug],
        crossLinks: [{ targetModule: targetMod, targetSlug: slug, relationLabel: `Abrir ${targetMod}` }],
        sortOrder: 1,
        estimatedMinutes: 8,
        isRead: false,
        isCompleted: false,
        positions: [pos],
        exercises: [ex1, ex2],
        gameReferences: [],
      },
    ],
    pageReferences: [
      {
        id: `pref-${pid}`,
        bookId: id,
        editionId: `ed-${id}`,
        privatePdfId: null,
        physicalPdfPage: null,
        printedPageLabel: '5',
        sectionId: secId,
        diagramIdentifier: 'Diag. 1',
        excerptReferenceNote: 'Referência bibliográfica: p. 5, Diag. 1.',
        linkedPositionId: pid,
        createdAtMs: 1796300000000,
      },
    ],
    annotations: [],
    reviewQueue: [],
  }
}

function createInitialPreviewStore(): Record<string, BookDetailView> {
  const foundationsUnits = buildFoundations20Units()
  const foundationsDetail: BookDetailView = {
    summary: {
      id: 'book-fundamentos-vivos',
      slug: 'fundamentos-vivos-xadrez-classico',
      title: 'Fundamentos Vivos do Xadrez Clássico',
      subtitle: 'Curso Interativo Completo ChessForge & Edição Histórica 1921',
      authorName:
        'José Raúl Capablanca (ed. 1921 domínio público) · Curso Interativo Equipe Editorial ChessForge',
      editionLabel:
        'Edição Original 1921 (Gutenberg #33870) + Adaptação Pedagógica Original pt-BR ChessForge',
      language: 'pt-BR',
      description:
        'Jornada interativa completa pelos fundamentos atemporais do xadrez: 20 unidades cobrindo todos os tipos pedagógicos.',
      category: 'Fundamentos',
      recommendedLevel: 'basic',
      bibliographicId: 'PG-33870 / CF-BOOK-FUND-01',
      originLabel: 'Project Gutenberg #33870 (Domínio Público 1921) + Explicações Originais ChessForge',
      permission: {
        scopeKind: 'book',
        scopeId: 'book-fundamentos-vivos',
        permissionLevel: 'public_with_attribution',
        licenseLabel: 'Domínio Público (obra original 1921) + Original ChessForge (curso pt-BR)',
        allowPublicExport: true,
        allowAuthorQuote: true,
        copyrightHolder: 'Domínio Público / Equipe Editorial ChessForge',
        verificationNote:
          'Edição original inglesa de 1921 em domínio público. Explicações pt-BR 100% autorais ChessForge.',
      },
      validation: {
        targetKind: 'book_pack',
        targetId: 'book-fundamentos-vivos',
        validatorLayer: 'cozy_chess_and_chessjs',
        validationStatus: 'verified',
        confidenceLevel: 'exact',
        missingFenFields: [],
        checksumSha256: 'sha256-fundamentos-vivos-v1',
        validationNotes: '3 seções e 20 unidades verificadas.',
        validatedAtMs: 1796300000000,
      },
      packageId: 'cf-book-pack-fundamentos-vivos-v1',
      packageVersion: '1.0.0',
      isBuiltin: true,
      isInstalled: true,
      isFavorite: false,
      linkedPrivatePdfId: null,
      sectionsCount: 3,
      unitsCount: foundationsUnits.length,
      positionsCount: foundationsUnits.length,
      progress: makeEmptyProgress('book-fundamentos-vivos', foundationsUnits.length),
    },
    editions: [
      {
        id: 'ed-book-fundamentos-vivos',
        bookId: 'book-fundamentos-vivos',
        editionLabel: 'Edição Original 1921 + Curso Original ChessForge',
        publicationYear: '1921 / 2026',
        publisherOrRepo: 'Project Gutenberg #33870 / ChessForge',
        translatorOrEditor: 'Equipe Editorial ChessForge',
        notationSystem: 'algebraic',
        totalPrintedPages: 120,
        isPrimaryEdition: true,
        editionNotes: 'Sem uso de traduções modernas protegidas.',
      },
    ],
    sources: [
      {
        id: 'src-book-fundamentos-vivos',
        bookId: 'book-fundamentos-vivos',
        sourceKind: 'public_domain_verified',
        originLabel: 'Project Gutenberg #33870 + Original ChessForge',
        sourceUrlOrRef: 'PG-33870',
        privatePdfId: null,
        importedAtMs: 1796300000000,
        jurisdictionNote: 'Capablanca faleceu em 1942 (> 70 anos).',
      },
    ],
    sections: [
      {
        id: 'sec-fund-1',
        bookId: 'book-fundamentos-vivos',
        parentSectionId: null,
        sectionNumber: 'Parte I',
        title: 'Princípios Fundamentais, Padrões e Demonstrações',
        summary: 'Unidades 1 a 7.',
        printedPageStart: '1',
        printedPageEnd: '44',
        sortOrder: 1,
      },
      {
        id: 'sec-fund-2',
        bookId: 'book-fundamentos-vivos',
        parentSectionId: null,
        sectionNumber: 'Parte II',
        title: 'Decisão Prática, Planos, Ameaças e Cálculo Deliberado',
        summary: 'Unidades 8 a 14.',
        printedPageStart: '45',
        printedPageEnd: '82',
        sortOrder: 2,
      },
      {
        id: 'sec-fund-3',
        bookId: 'book-fundamentos-vivos',
        parentSectionId: null,
        sectionNumber: 'Parte III',
        title: 'Defesa Técnica, Crítica de Sacrifícios, Mestre e Domínio',
        summary: 'Unidades 15 a 20.',
        printedPageStart: '83',
        printedPageEnd: '115',
        sortOrder: 3,
      },
    ],
    units: foundationsUnits,
    pageReferences: foundationsUnits.map((u) => ({
      id: `pref-${u.positions[0]!.id}`,
      bookId: 'book-fundamentos-vivos',
      editionId: 'ed-book-fundamentos-vivos',
      privatePdfId: null,
      physicalPdfPage: null,
      printedPageLabel: u.positions[0]!.printedPage,
      sectionId: u.sectionId,
      diagramIdentifier: u.positions[0]!.diagramIdentifier,
      excerptReferenceNote: `Página impressa ${u.positions[0]!.printedPage} (${u.positions[0]!.diagramIdentifier})`,
      linkedPositionId: u.positions[0]!.id,
      createdAtMs: 1796300000000,
    })),
    annotations: [],
    reviewQueue: [],
  }

  const others: BookDetailView[] = [
    makeSimpleBookDetail(
      'book-finais-torre-essenciais',
      'finais-torre-essenciais',
      'Técnica Prática de Finais de Torre e Peões',
      'Finais',
      'intermediate',
      'CF-BOOK-END-01',
      true,
      'Domínio sistemático de Lucena, Philidor, corte lateral do rei e conversão técnica.',
      '4k3/R7/8/4K3/4P3/8/8/1r6 b - - 0 1',
      'black',
      ['Rb6', 'Kf5', 'Rc6'],
      'b1b6',
      'Estabeleça a barreira defensiva de Philidor na sexta fileira com a torre preta.',
      '1... Tb6! impede a infiltração do rei branco.',
      'endgames',
    ),
    makeSimpleBookDetail(
      'book-estrategia-estruturas',
      'estrategia-estruturas-peoes',
      'Estruturas de Peões e Decisões Estratégicas',
      'Estratégia',
      'advanced',
      'CF-BOOK-STR-01',
      true,
      'Planos típicos para IQP, estrutura Carlsbad, peões pendentes e maiorias.',
      'r1bq1rk1/pp1nbppp/2p2n2/3p4/3P4/2NBPN2/PP3PPP/R1BQ1RK1 w - - 0 9',
      'white',
      ['b4', 'a6', 'Rb1'],
      'b2b4',
      'Inicie o ataque da minoria na ala da dama.',
      '9. b4! prepara a ruptura b4-b5.',
      'middlegame',
    ),
    makeSimpleBookDetail(
      'book-taticas-padroes',
      'visao-tatica-padroes',
      'Visão Tática e Reconhecimento de Padrões',
      'Táticas',
      'basic',
      'CF-BOOK-TAC-01',
      true,
      'Garfos, cravadas, espetos, ataques descobertos e eliminação do defensor.',
      '2r3k1/5ppp/8/3N4/8/8/5PPP/3R2K1 w - - 0 1',
      'white',
      ['Ne7+', 'Kf8', 'Nxc8'],
      'd5e7',
      'Execute o garfo real com o cavalo branco.',
      '1. Ce7+ ganha a torre em c8.',
      'tactics',
    ),
    makeSimpleBookDetail(
      'book-combinacoes-sacrificios',
      'combinacoes-critica-sacrificios',
      'Combinações Clássicas e Crítica de Sacrifícios',
      'Combinações',
      'advanced',
      'CF-BOOK-COMB-01',
      true,
      'Como distinguir sacrifícios temáticos corretos de especulações incorretas.',
      'r5k1/5ppp/8/8/8/8/4QPPP/4R1K1 w - - 0 1',
      'white',
      ['Qe8+', 'Rxe8', 'Rxe8#'],
      'e2e8',
      'Inicie o sacrifício de desvio na oitava fileira.',
      '1. De8+! Txe8 2. Txe8#.',
      'tactics',
    ),
    makeSimpleBookDetail(
      'book-aberturas-principios-planos',
      'planos-nas-aberturas',
      'Compreendendo Planos nas Aberturas Clássicas e Semiabertas',
      'Aberturas',
      'intermediate',
      'CF-BOOK-OPN-01',
      false,
      'Conexões entre ordens de lances, transposições e estruturas.',
      'r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3',
      'black',
      ['Bc5', 'c3', 'Nf6'],
      'f8c5',
      'Desenvolva o bispo para a casa clássica da Italiana.',
      '3... Bc5 desenvolve com atividade.',
      'openings',
    ),
    makeSimpleBookDetail(
      'book-meio-jogo-dinamica',
      'coordenacao-pecas-meio-jogo',
      'Coordenação de Peças e Transições no Meio-Jogo',
      'Meio-jogo',
      'intermediate',
      'CF-BOOK-MID-01',
      false,
      'Melhoria da pior peça, domínio de colunas abertas e transição ao final.',
      '6k1/1R3ppp/4p3/8/8/4P3/5PPP/6K1 w - - 0 1',
      'white',
      ['Kf1', 'Kf8', 'Ke2'],
      'g1f1',
      'Ative o rei branco rumo ao centro.',
      '1. Rf1! ativa a última peça inativa.',
      'middlegame',
    ),
    makeSimpleBookDetail(
      'book-ataque-rei',
      'anatomia-ataque-ao-rei',
      'Anatomia do Ataque Direto ao Rei',
      'Ataque',
      'advanced',
      'CF-BOOK-ATK-01',
      false,
      'Convergência de forças, abertura de colunas e remates geométricos.',
      '6rk/6pp/7N/8/8/8/5Q2/6K1 w - - 0 1',
      'white',
      ['Nf7#'],
      'h6f7',
      'Execute o mate sufocado imediato.',
      '1. Cf7#.',
      'middlegame',
    ),
    makeSimpleBookDetail(
      'book-defesa-profilaxia',
      'recursos-defensivos-profilaxia',
      'Recursos Defensivos, Profilaxia e Contra-Ataque',
      'Defesa',
      'advanced',
      'CF-BOOK-DEF-01',
      false,
      'Antecipação de ameaças adversárias e lances profiláticos.',
      '6k1/5ppp/8/8/8/2q5/5PPP/3R2K1 w - - 0 1',
      'white',
      ['h3', 'g6', 'Kh2'],
      'h2h3',
      'Neutralize a ameaça na primeira fileira.',
      '1. h3 abre escape seguro.',
      'middlegame',
    ),
    makeSimpleBookDetail(
      'book-partidas-mestres-comentadas',
      'antologia-obras-primas-comentadas',
      'Antologia Interativa de Obras-Primas Clássicas',
      'Partidas de mestres',
      'intermediate',
      'CF-BOOK-GM-01',
      false,
      'Leitura guiada conectada às partidas dos Grandes Mestres na Biblioteca.',
      'rnbqkbnr/ppp2ppp/3p4/4p3/3PP3/5N2/PPP2PPP/RNBQKB1R w KQkq - 0 4',
      'white',
      ['Bc4', 'exd4', 'Nxd4'],
      'f1c4',
      'Jogue o lance clássico de Morphy.',
      '4. Bc4!.',
      'library',
    ),
    makeSimpleBookDetail(
      'book-preparacao-competitiva-pack',
      'caderno-competitivo-decisoes-relogio',
      'Caderno Competitivo: Cálculo, Relógio e Transições',
      'Preparação competitiva',
      'competitive',
      'CF-BOOK-2026-COMP-01',
      false,
      'Pacote demonstrativo original cf-book-pack-v1 para blitz, rápidas e pensadas.',
      '3r1k2/8/4KP2/8/8/8/8/3R4 w - - 0 1',
      'white',
      ['Rxd8#'],
      'd1d8',
      'Brancas jogam e arrematam imediatamente na 8ª fileira.',
      '1. Txd8#.',
      'tournaments',
    ),
  ]

  const store: Record<string, BookDetailView> = {
    [foundationsDetail.summary.id]: foundationsDetail,
  }
  for (const d of others) {
    store[d.summary.id] = d
  }
  return store
}

const previewStore: Record<string, BookDetailView> = createInitialPreviewStore()
const previewJobs: BookImportJobView[] = []

export function getPreviewAllBooks(): BookDetailView[] {
  return Object.values(previewStore)
}

export function previewListBooksShelfOverview(filter: BooksShelfFilter = {}): BooksShelfOverview {
  const q = (filter.query ?? '').trim().toLowerCase()
  const cat = (filter.category ?? '').trim()
  const lvl = (filter.level ?? '').trim()

  let books = Object.values(previewStore)
    .map((d) => d.summary)
    .filter((b) => {
      if (filter.onlyInstalled && !b.isInstalled) return false
      if (filter.onlyFavorites && !b.isFavorite) return false
      if (cat && cat !== 'all' && b.category !== cat) return false
      if (lvl && lvl !== 'all' && b.recommendedLevel !== lvl) return false
      if (
        q &&
        !`${b.title} ${b.authorName} ${b.description} ${b.category} ${b.bibliographicId}`
          .toLowerCase()
          .includes(q)
      ) {
        return false
      }
      return true
    })

  if (filter.sortBy === 'title') {
    books = [...books].sort((a, b) => a.title.localeCompare(b.title))
  } else if (filter.sortBy === 'mastery') {
    books = [...books].sort(
      (a, b) => b.progress.demonstratedMasteryPct - a.progress.demonstratedMasteryPct,
    )
  }

  const dueReviewsTotal = Object.values(previewStore)
    .filter((d) => d.summary.isInstalled)
    .reduce((acc, d) => acc + d.summary.progress.dueReviewsCount, 0)

  return {
    categories: [...ALL_BOOK_CATEGORIES],
    books,
    trainingMethods: [
      {
        id: 'method-companion-reading',
        slug: 'guided_companion_reading',
        name: 'Leitura Acompanhada Ativa',
        descriptionPt:
          'Sincroniza a página física/impressa do seu PDF pessoal com o tabuleiro interativo.',
        recommendedModes: ['companion_reading', 'interactive_course'],
      },
      {
        id: 'method-deliberate-calc',
        slug: 'deliberate_calculation_protocol',
        name: 'Protocolo de Cálculo Deliberado (Sem Mover Peças)',
        descriptionPt: 'Formula candidatos e avaliação final com o tabuleiro imóvel.',
        recommendedModes: ['training', 'interactive_course'],
      },
      {
        id: 'method-solitaire-chess',
        slug: 'solitaire_guess_the_move',
        name: 'Xadrez Solitário (Adivinhe o Lance do Mestre)',
        descriptionPt: 'Oculta o lance seguinte nas partidas modelo.',
        recommendedModes: ['interactive_course', 'training'],
      },
      {
        id: 'method-spaced-transfer',
        slug: 'spaced_transfer_synthesis',
        name: 'Síntese Espaçada FSRS-5 + Transferência Inédita',
        descriptionPt: 'Combina revisão espaçada com posições espelhadas inéditas.',
        recommendedModes: ['review', 'training'],
      },
    ],
    playerRecommendations: [
      {
        bookId: 'book-finais-torre-essenciais',
        bookTitle: 'Técnica Prática de Finais de Torre e Peões',
        category: 'Finais',
        unitId: 'unit-finais-torre-essenciais-1',
        unitTitle: 'Philidor & Lucena: Conversão e Defesa em Finais de Torre',
        triggerSource: 'endgame_rook_errors',
        diagnosticSummary:
          'Integração ativa com Finais de Torre, Academia de Finais e revisão espaçada FSRS-5.',
        targetAcademy: 'endgames',
        priorityScore: 95,
      },
      {
        bookId: 'book-estrategia-estruturas',
        bookTitle: 'Estruturas de Peões e Decisões Estratégicas',
        category: 'Estratégia',
        unitId: 'unit-estrategia-estruturas-peoes-1',
        unitTitle: 'Planos Estruturais: Carlsbad, IQP e Postos Avançados',
        triggerSource: 'pawn_structure_losses',
        diagnosticSummary:
          'Conectado às estruturas de peões estudadas na Academia de Meio-jogo e Aberturas.',
        targetAcademy: 'middlegame',
        priorityScore: 90,
      },
    ],
    dueReviewsTotal,
    importJobs: previewJobs,
  }
}

export function previewGetBookDetail(bookId: string): BookDetailView {
  const found = previewStore[bookId]
  if (!found) throw new Error(`Livro '${bookId}' não encontrado.`)
  return structuredClone(found)
}

export function previewToggleBookFavorite(bookId: string): boolean {
  const b = previewStore[bookId]
  if (!b) throw new Error(`Livro '${bookId}' não encontrado.`)
  b.summary.isFavorite = !b.summary.isFavorite
  return b.summary.isFavorite
}

export function previewSetBookInstalled(bookId: string, installed: boolean): BookSummaryView {
  const b = previewStore[bookId]
  if (!b) throw new Error(`Livro '${bookId}' não encontrado.`)
  b.summary.isInstalled = installed
  return structuredClone(b.summary)
}

export function previewExportDemoBookPackJson(): string {
  return JSON.stringify(
    {
      formatVersion: 'cf-book-pack-v1',
      packageId: 'cf-book-pack-competitive-prep-v1',
      packageVersion: '1.0.0',
      bookId: 'book-preparacao-competitiva-pack',
      slug: 'caderno-competitivo-decisoes-relogio',
      title: 'Caderno Competitivo: Cálculo, Relógio e Transições',
      subtitle: 'Pacote Demonstrativo Original ChessForge',
      authorName: 'Equipe Editorial ChessForge',
      editionLabel: '1ª Edição Digital Interativa (2026)',
      publicationYear: '2026',
      language: 'pt-BR',
      description: 'Pacote demonstrativo original portável Windows e Android.',
      category: 'Preparação competitiva',
      recommendedLevel: 'competitive',
      bibliographicId: 'CF-BOOK-2026-COMP-01',
      originLabel: 'Produção Editorial Original ChessForge',
      permissionLevel: 'public_with_attribution',
      licenseLabel: 'CC-BY-4.0 — Equipe Editorial ChessForge',
      allowPublicExport: true,
      allowAuthorQuote: true,
      copyrightHolder: 'Equipe Editorial ChessForge',
      jurisdictionNote: '100% autoral ChessForge.',
      containsPrivatePdf: false,
      containsUnauthorizedProtectedText: false,
      sections: previewStore['book-preparacao-competitiva-pack']!.sections,
      units: previewStore['book-preparacao-competitiva-pack']!.units,
    },
    null,
    2,
  )
}

export function previewImportBookPackJson(rawJson: string): BookImportJobView {
  const parsed = JSON.parse(rawJson) as Record<string, unknown>
  const now = Date.now()
  if (parsed.containsPrivatePdf || parsed.permissionLevel === 'private_local_only') {
    const blocker =
      "BLOQUEIO DE CONTEÚDO: PDFs pessoais privados ('private_local_only') não podem ser empacotados como pacotes distribuíveis."
    previewJobs.unshift({
      id: `bjob-${now}`,
      jobCode: `BLOCKED-${now}`,
      sourceKind: 'cf_book_pack_json',
      sourceLabel: String(parsed.title ?? 'Pacote bloqueado'),
      targetBookId: String(parsed.bookId ?? ''),
      status: 'blocked',
      itemsProcessed: 1,
      itemsValidated: 0,
      itemsRejected: 1,
      warnings: [],
      blockerReason: blocker,
      manifestSha256: 'blocked',
      createdAtMs: now,
      finishedAtMs: now,
    })
    throw new Error(blocker)
  }
  const bookId = String(parsed.bookId || 'book-preparacao-competitiva-pack')
  if (previewStore[bookId]) {
    previewStore[bookId]!.summary.isInstalled = true
  }
  const job: BookImportJobView = {
    id: `bjob-${now}`,
    jobCode: `IMPORT-${now}`,
    sourceKind: 'cf_book_pack_json',
    sourceLabel: String(parsed.title ?? 'Pacote importado'),
    targetBookId: bookId,
    status: 'completed',
    itemsProcessed: 1,
    itemsValidated: 1,
    itemsRejected: 0,
    warnings: [],
    blockerReason: '',
    manifestSha256: 'sha256-verified-preview',
    createdAtMs: now,
    finishedAtMs: now,
  }
  previewJobs.unshift(job)
  return job
}

export function previewSaveBookCheckpoint(req: SaveBookCheckpointRequest): BookProgressView {
  const b = previewStore[req.bookId]
  if (!b) throw new Error(`Livro '${req.bookId}' não encontrado.`)
  const p = b.summary.progress
  if (req.markUnitRead && req.unitId && !p.readUnits.includes(req.unitId)) {
    p.readUnits.push(req.unitId)
    const u = b.units.find((x) => x.id === req.unitId)
    if (u) u.isRead = true
  }
  p.readPct = Math.round((p.readUnits.length / Math.max(1, b.units.length)) * 1000) / 10
  p.totalStudyTimeSec += Math.max(0, req.addedStudySeconds ?? 0)
  p.lastMode = req.studyMode
  if (req.unitId) p.lastUnitId = req.unitId
  if (req.positionId) p.lastPositionId = req.positionId
  p.lastPly = Math.max(0, req.ply)
  p.lastPhysicalPdfPage = Math.max(1, req.physicalPdfPage)
  if (req.printedPage) p.lastPrintedPage = req.printedPage
  p.lastActivityAtMs = Date.now()

  // REGRA PEDAGÓGICA: leitura isolada nunca concede domínio (teto estrito 15%)!
  if (p.attemptsCount === 0 && p.readUnits.length > 0) {
    p.masteryStatus = 'reading'
    p.demonstratedMasteryPct = Math.min(15, Math.round(p.readPct * 0.15 * 10) / 10)
  }
  return structuredClone(p)
}

export function previewAddBookAnnotation(req: AddBookAnnotationRequest): BookAnnotationView {
  const b = previewStore[req.bookId]
  if (!b) throw new Error(`Livro '${req.bookId}' não encontrado.`)
  let varUci = ''
  let varSan = ''
  if (req.personalVariationInput?.trim()) {
    const baseFen =
      req.baseFen?.trim() ||
      b.units[0]?.positions[0]?.originalFen ||
      'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1'
    const parsed = parseFreeVariationChessJs(baseFen, req.personalVariationInput)
    varUci = parsed.movesUci.join(' ')
    varSan = parsed.movesSan.join(' ')
  }
  const now = Date.now()
  const ann: BookAnnotationView = {
    id: `bann-${now}`,
    bookId: req.bookId,
    unitId: req.unitId ?? '',
    positionId: req.positionId ?? '',
    ply: req.ply ?? 0,
    annotationLayer: req.annotationLayer,
    authorLabel: 'Anotação Pessoal do Usuário',
    body: req.body.trim() || `Variante pessoal explorada: ${varSan}`,
    personalVariationUci: varUci,
    personalVariationSan: varSan,
    physicalPdfPage: req.physicalPdfPage ?? null,
    printedPage: req.printedPage ?? '',
    createdAtMs: now,
    updatedAtMs: now,
  }
  b.annotations.push(ann)
  return structuredClone(ann)
}

export function previewLinkBookPdfAndPage(req: LinkBookPdfAndPageRequest): BookPageReferenceView {
  const b = previewStore[req.bookId]
  if (!b) throw new Error(`Livro '${req.bookId}' não encontrado.`)
  if (req.privatePdfId) {
    b.summary.linkedPrivatePdfId = req.privatePdfId
  }
  let linkedPosId: string | null = null
  if (req.diagramFen?.trim()) {
    // Valida via chess.js sem inventar metadados ausentes
    const board = new Chess(req.diagramFen.trim())
    const targetUnit = b.units.find((u) => u.id === req.diagramUnitId) ?? b.units[0]!
    linkedPosId = `pos-companion-${Date.now()}`
    const missing: string[] = []
    if (!req.castlingExplicitInSource) missing.push('castling_rights_not_stated_in_source')
    if (!req.enPassantExplicitInSource) missing.push('en_passant_not_stated_in_source')
    if (!req.moveCountersExplicitInSource) missing.push('move_counters_not_stated_in_source')
    targetUnit.positions.push({
      id: linkedPosId,
      bookId: req.bookId,
      unitId: targetUnit.id,
      positionCode: req.diagramIdentifier || `PDF-P${req.physicalPdfPage ?? 1}`,
      title: req.diagramTitle || `Diagrama p. ${req.printedPageLabel || req.physicalPdfPage || 1}`,
      originalFen: req.diagramFen.trim(),
      fenHasExplicitCastling: Boolean(req.castlingExplicitInSource),
      fenHasExplicitEp: Boolean(req.enPassantExplicitInSource),
      fenHasExplicitClocks: Boolean(req.moveCountersExplicitInSource),
      knownMoveHistoryUci: req.knownMoveHistoryUci ?? '',
      missingFenFields: missing,
      sideToMove: board.turn(),
      boardOrientation: 'white',
      mainlineUci: [],
      mainlineSan: [],
      variations: [],
      arrows: [],
      highlights: [],
      pieceCallouts: [],
      moveComments: [],
      originLabel: 'Leitura Acompanhada (PDF Pessoal)',
      physicalPdfPage: req.physicalPdfPage ?? null,
      printedPage: req.printedPageLabel ?? '',
      diagramIdentifier: req.diagramIdentifier ?? '',
      solutionUci: [],
      alternativesUci: [],
      confidenceLevel: missing.length > 0 ? 'inferred_partial' : 'exact',
      validationStatus: missing.length > 0 ? 'partial_metadata' : 'verified',
      permissionLevel: 'private_local_only',
      reuseLibraryGameId: null,
      reuseCatalogGameId: null,
    })
  }
  const pref: BookPageReferenceView = {
    id: `pref-${Date.now()}`,
    bookId: req.bookId,
    editionId: null,
    privatePdfId: req.privatePdfId ?? null,
    physicalPdfPage: req.physicalPdfPage ?? null,
    printedPageLabel: req.printedPageLabel ?? '',
    sectionId: req.sectionId ?? null,
    diagramIdentifier: req.diagramIdentifier ?? '',
    excerptReferenceNote: req.excerptReferenceNote ?? '',
    linkedPositionId: linkedPosId,
    createdAtMs: Date.now(),
  }
  b.pageReferences.push(pref)
  return structuredClone(pref)
}

export function previewSubmitBookAttempt(req: SubmitBookAttemptRequest): SubmitBookAttemptResult {
  const b = previewStore[req.bookId]
  if (!b) throw new Error(`Livro '${req.bookId}' não encontrado.`)
  const unit = b.units.find((u) => u.id === req.unitId) ?? b.units[0]!
  const ex = unit.exercises.find((e) => e.id === req.exerciseId) ?? unit.exercises[0]!
  const pos = unit.positions.find((p) => p.id === ex.positionId) ?? unit.positions[0]!

  if ((ex.evaluationCriteria.disallowHints || ex.isUnseenTransfer) && (req.hintsUsed ?? 0) > 0) {
    throw new Error(
      'Esta avaliação de domínio / exercício inédito de transferência não permite uso de dicas.',
    )
  }

  let passed = false
  let scorePct = 0
  let verdictCode = 'incorrect_move'
  let verdictLabel = 'Resposta incorreta'

  const mode = ex.evaluationCriteria.mode
  if (mode === 'choice') {
    passed = (req.submittedChoice ?? '').trim() === ex.evaluationCriteria.expectedChoice.trim()
    scorePct = passed ? 100 : 0
    verdictCode = passed ? 'correct_comprehension' : 'incorrect_comprehension'
    verdictLabel = passed
      ? 'Compreensão conceitual verificada'
      : 'Conceito incorreto — revise a unidade'
  } else if (mode === 'blind_line') {
    const parsed = parseFreeVariationChessJs(pos.originalFen, req.submittedLine ?? '')
    const reqLen = Math.max(1, ex.evaluationCriteria.minLinePlies)
    passed =
      parsed.movesUci.length >= reqLen &&
      ex.expectedMovesUci.slice(0, reqLen).every((u, i) => parsed.movesUci[i] === u)
    scorePct = passed ? 100 : 0
    verdictCode = passed ? 'blind_calculation_exact' : 'blind_calculation_incomplete'
    verdictLabel = passed
      ? 'Cálculo sem mover peças exato!'
      : 'Variante calculada diverge da sequência forçada'
  } else {
    const parsed = parseFreeVariationChessJs(pos.originalFen, req.submittedMove ?? '')
    const moveUci = parsed.movesUci[0]!
    const moveOk =
      ex.expectedMovesUci[0] === moveUci || ex.acceptedAlternativesUci.includes(moveUci)
    if (mode === 'unsound_verdict_and_refutation' || mode === 'verdict_and_move') {
      const vSrc = (req.submittedVerdict || req.submittedChoice || '').toLowerCase()
      passed = vSrc.startsWith(ex.evaluationCriteria.expectedVerdict.toLowerCase()) && moveOk
    } else if (mode === 'plan_and_move') {
      passed =
        (req.submittedChoice ?? '').trim() === ex.evaluationCriteria.expectedChoice.trim() && moveOk
    } else if (mode === 'threat_and_defense') {
      passed =
        (req.submittedChoice ?? '')
          .toLowerCase()
          .includes(ex.evaluationCriteria.expectedChoice.toLowerCase()) && moveOk
    } else {
      passed = moveOk
    }
    scorePct = passed ? 100 : 0
    verdictCode = passed ? 'primary_solution' : 'incorrect_move'
    verdictLabel = passed ? 'Solução correta verificada!' : 'Lance não atende ao critério da posição'
  }

  const p = b.summary.progress
  p.attemptsCount += 1
  p.hintsUsedCount += Math.max(0, req.hintsUsed ?? 0)
  p.lastActivityAtMs = Date.now()
  if (passed) {
    if (!p.completedUnitIds.includes(unit.id)) {
      p.completedUnitIds.push(unit.id)
      unit.isCompleted = true
    }
    p.exercisesCompleted = Math.min(p.exercisesTotal, p.exercisesCompleted + 1)
    unit.concepts.forEach((c) => {
      if (!p.masteredConcepts.includes(c) && (req.hintsUsed ?? 0) === 0) {
        p.masteredConcepts.push(c)
      }
    })
  } else {
    unit.concepts.forEach((c) => {
      if (!p.deficientConcepts.includes(c)) p.deficientConcepts.push(c)
    })
  }

  p.activitiesCompletedPct =
    Math.round((p.exercisesCompleted / Math.max(1, p.exercisesTotal)) * 1000) / 10
  p.accuracyPct = passed
    ? Math.round(((p.accuracyPct * (p.attemptsCount - 1) + 100) / p.attemptsCount) * 10) / 10
    : Math.round(((p.accuracyPct * (p.attemptsCount - 1)) / p.attemptsCount) * 10) / 10
  p.retentionPct = passed ? Math.max(p.retentionPct, 90) : Math.max(35, p.retentionPct - 20)
  p.masteryStatus =
    p.activitiesCompletedPct >= 80 && ex.isUnseenTransfer && passed ? 'mastered' : 'practicing'
  p.demonstratedMasteryPct =
    p.masteryStatus === 'mastered' ? 92 : Math.min(74.9, Math.max(25, p.activitiesCompletedPct))

  const dueAt = passed ? Date.now() + 3 * 86_400_000 : Date.now()
  const existingIdx = b.reviewQueue.findIndex((r) => r.exercise.id === ex.id)
  const revItem: BookReviewItemView = {
    scheduleId: `brs-${req.bookId}-${ex.id}`,
    bookId: req.bookId,
    bookTitle: b.summary.title,
    unitId: unit.id,
    unitTitle: unit.title,
    exercise: structuredClone(ex),
    position: structuredClone(pos),
    conceptTag: unit.concepts[0] ?? '',
    sourceReason: passed ? 'forgotten_exercise' : 'previous_error',
    srsState: passed ? 'review' : 'relearning',
    srsStability: passed ? 3.2 : 0.4,
    srsDifficulty: passed ? 4.8 : 6.5,
    srsReps: 1,
    srsLapses: passed ? 0 : 1,
    srsDueAtMs: dueAt,
    isDueNow: !passed,
  }
  if (existingIdx >= 0) b.reviewQueue[existingIdx] = revItem
  else b.reviewQueue.push(revItem)

  p.dueReviewsCount = b.reviewQueue.filter((r) => r.isDueNow).length

  return {
    passed,
    scorePct,
    verdictCode,
    verdictLabel,
    explanationOriginal: ex.solutionExplanationOriginal,
    refutationOrMainlineSan: ex.refutationLineSan,
    srsState: revItem.srsState,
    srsStability: revItem.srsStability,
    srsScheduledDays: passed ? 3 : 0.01,
    updatedProgress: structuredClone(p),
  }
}

export function previewListBookReviewQueue(bookId?: string | null): BookReviewItemView[] {
  const targets = bookId
    ? [previewStore[bookId]].filter(Boolean)
    : Object.values(previewStore).filter((b) => b.summary.isInstalled)
  return targets.flatMap((b) => (b ? structuredClone(b.reviewQueue) : []))
}
