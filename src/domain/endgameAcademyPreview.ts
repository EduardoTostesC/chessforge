import type {
  EndgameAcademyOverview,
  EndgameModuleDetail,
  EndgameModuleSummary,
  EndgameReferenceNote,
  EndgameStudyModeDescriptor,
  PlayerEndgameDiagnosticReport,
} from '../infrastructure/desktop'

const LEVEL_LABELS: Record<string, string> = {
  basic: 'Nível Básico',
  intermediate: 'Fundamental e Intermediário',
  advanced: 'Avançado e Competitivo',
  specialist: 'Especialista',
}

const PREVIEW_MODULES: Array<[string, string, string, string, string, string, string, number]> = [
  ['kq_vs_k', 'Mate de rei e dama', 'basic', 'Mates elementares', 'mate', '6k1/8/6K1/8/8/8/8/Q7 w - - 0 1', 'KQvK', 3],
  ['kr_vs_k', 'Mate de rei e torre', 'basic', 'Mates elementares', 'mate', '4k3/8/4K3/8/8/8/8/R7 w - - 0 1', 'KRvK', 3],
  ['krr_vs_k', 'Mate de duas torres', 'basic', 'Mates elementares', 'mate', '4k3/R7/8/8/8/8/8/1R4K1 w - - 0 1', 'KRRvK', 4],
  ['avoid_stalemate', 'Evitar afogamento', 'basic', 'Mates elementares', 'win', '7k/5Q2/6K1/8/8/8/8/8 w - - 0 1', 'KQvK', 3],
  ['opposition', 'Oposição', 'basic', 'Finais de peões', 'win', '4k3/8/4K3/4P3/8/8/8/8 w - - 0 1', 'KPvK', 3],
  ['rule_of_square', 'Regra do quadrado', 'basic', 'Finais de peões', 'win', '8/8/8/P7/8/8/6k1/7K w - - 0 1', 'KPvK', 3],
  ['pawn_promotion', 'Promoção', 'basic', 'Finais de peões', 'win', '5k2/3P4/3K4/8/8/8/8/8 w - - 0 1', 'KPvK', 3],
  ['key_squares', 'Casas-chave', 'basic', 'Finais de peões', 'win', '4k3/8/8/8/3PK3/8/8/8 w - - 0 1', 'KPvK', 3],
  ['kp_vs_k', 'Rei e peão contra rei', 'intermediate', 'Finais de peões', 'draw', '8/8/4k3/8/4P3/4K3/8/8 b - - 0 1', 'KPvK', 3],
  ['passed_pawns', 'Peões passados', 'intermediate', 'Finais de peões', 'win', '8/5ppp/8/5PPP/8/4k3/8/4K3 w - - 0 1', 'KPPPvKPPP', 8],
  ['outside_passed_pawn', 'Peões distantes', 'intermediate', 'Finais de peões', 'win', '8/6pp/8/P3k3/8/4K3/6PP/8 w - - 0 1', 'KPPPvKPP', 7],
  ['rook_pawn_endgame', 'Peão de torre', 'intermediate', 'Finais de peões', 'draw', '8/7k/8/7P/6K1/8/8/8 b - - 0 1', 'KPvK', 3],
  ['zugzwang_endgame', 'Zugzwang', 'intermediate', 'Finais de peões', 'win', '8/8/1p1k4/1P6/2K5/8/8/8 w - - 0 1', 'KPvKP', 4],
  ['triangulation', 'Triangulação', 'intermediate', 'Finais de peões', 'win', '8/2k5/2p5/2P5/3K4/8/8/8 w - - 0 1', 'KPvKP', 4],
  ['corresponding_squares', 'Casas correspondentes', 'intermediate', 'Finais de peões', 'win', '8/2k5/p1p5/P1P5/8/2K5/8/8 w - - 0 1', 'KPPvKPP', 6],
  ['lucena', 'Posição de Lucena', 'intermediate', 'Finais de torres', 'win', '1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1', 'KRPvKR', 5],
  ['philidor', 'Posição de Philidor', 'intermediate', 'Finais de torres', 'draw', '3k4/R7/8/3PK3/8/8/8/2r5 b - - 0 1', 'KRPvKR', 5],
  ['basic_rook_endgames', 'Finais básicos de torres', 'intermediate', 'Finais de torres', 'win', '8/8/8/3P4/3K4/8/2r4k/3R4 w - - 0 1', 'KRPvKR', 5],
  ['bishop_endgames', 'Finais de bispos', 'intermediate', 'Finais de peças menores', 'win', '8/8/1p3k2/1P2b3/4B3/4K3/5P2/8 w - - 0 1', 'KBPPvKBP', 7],
  ['knight_endgames', 'Finais de cavalos', 'intermediate', 'Finais de peças menores', 'win', '8/7k/8/5N2/4K3/8/P7/6n1 w - - 0 1', 'KNPvKN', 5],
  ['vancura', 'Posição de Vancura', 'advanced', 'Finais de torres', 'draw', 'R7/5k2/P7/8/8/8/5K2/1r6 b - - 0 1', 'KRPvKR', 5],
  ['short_side_defense', 'Defesa de lado curto', 'advanced', 'Finais de torres', 'draw', '1R6/8/4k3/4P3/4K3/8/8/r7 b - - 0 1', 'KRPvKR', 5],
  ['rook_multi_pawn', 'Finais de torres com múltiplos peões', 'advanced', 'Finais de torres', 'win', '6k1/5ppp/8/8/8/5P2/4RPPP/6K1 w - - 0 1', 'KRPPPPvKPPP', 10],
  ['same_opposite_bishops', 'Finais de bispos da mesma cor e cores opostas', 'advanced', 'Finais de peças menores', 'draw', '8/4k3/3b4/3P4/4K3/8/4B3/8 b - - 0 1', 'KBPvKB', 5],
  ['bishop_vs_knight', 'Bispo contra cavalo', 'advanced', 'Finais de peças menores', 'win', '8/p4pk1/8/P4P2/4B3/4K3/8/4n3 w - - 0 1', 'KBPPvKNPP', 8],
  ['rook_vs_minor', 'Torre contra peça menor', 'advanced', 'Desequilíbrios materiais', 'draw', '6k1/5p2/5bp1/8/8/5P2/4R1P1/6K1 b - - 0 1', 'KRPPvKBPP', 8],
  ['queen_vs_pawn', 'Dama contra peão', 'advanced', 'Finais de damas', 'win', '8/8/8/8/2Q5/8/4p3/4k2K w - - 0 1', 'KQvKP', 4],
  ['queen_vs_rook', 'Dama contra torre', 'advanced', 'Finais de damas', 'win', '4k3/3r4/4K3/8/8/8/8/Q7 w - - 0 1', 'KQvKR', 4],
  ['queen_endgames', 'Finais de damas', 'advanced', 'Finais de damas', 'win', '6k1/8/6P1/5KQ1/8/8/8/2q5 w - - 0 1', 'KQPvKQ', 5],
  ['fortresses', 'Fortalezas', 'advanced', 'Defesa e técnica', 'draw', '8/8/2k5/1p1p4/1P1P4/2b5/8/1K1Q4 b - - 0 1', 'KQPPvKBPP', 8],
  ['minor_piece_endgames', 'Finais de peças menores', 'advanced', 'Finais de peças menores', 'win', '6k1/5ppp/8/4B3/3B4/8/5PPP/6K1 w - - 0 1', 'KBBPPPvKPPP', 10],
  ['converting_advantage', 'Conversão de vantagem material e posicional', 'advanced', 'Técnica competitiva', 'win', '8/p4pk1/1p4p1/8/2P5/1P3P2/P5PP/6K1 w - - 0 1', 'KPPPPPPvKPPPP', 12],
  ['middlegame_to_endgame', 'Transição do meio-jogo para o final', 'advanced', 'Técnica competitiva', 'win', '3q2k1/5ppp/4p3/3pP3/3P4/4Q3/5PPP/6K1 w - - 0 1', 'KQPPPPPvKQPPPPP', 14],
  ['defending_difficult', 'Defesa de posições difíceis', 'advanced', 'Defesa e técnica', 'draw', '8/8/5pk1/6p1/8/4R1P1/5P1K/r7 b - - 0 1', 'KRPPvKRPP', 8],
  ['kbn_vs_k', 'Mate de bispo e cavalo', 'specialist', 'Técnica especialista', 'mate', '7k/4N3/6K1/8/5B2/8/8/8 w - - 0 1', 'KBNvK', 4],
  ['classic_studies_saavedra_reti', 'Estudos clássicos: Saavedra e Réti', 'specialist', 'Estudos clássicos', 'win', '8/8/1KP5/3r4/8/8/8/k7 w - - 0 1', 'KRvKP', 4],
  ['complex_endgames', 'Finais complexos', 'specialist', 'Técnica especialista', 'win', '3r2k1/5ppp/4b3/8/3N4/8/5PPP/3R2K1 w - - 0 1', 'KRNPPPvKRBPPP', 12],
  ['advanced_defense', 'Técnicas avançadas de defesa', 'specialist', 'Defesa e técnica', 'draw', '8/6R1/8/8/8/6pk/5q2/7K w - - 0 1', 'KQPvrK', 5],
  ['precise_calculation', 'Problemas de cálculo preciso', 'specialist', 'Cálculo no final', 'win', '7k/1p6/8/1P6/8/6p1/6P1/6K1 w - - 0 1', 'KPPvKPP', 6],
  ['gm_critical_endgames', 'Posições críticas de partidas de grandes mestres', 'specialist', 'Clássicos de Mestres', 'win', '8/5pk1/4p1p1/3pP2p/3P1P1P/4K1P1/8/8 w - - 0 1', 'KPPPPvKPPPP', 10],
]

const PREVIEW_MODES: EndgameStudyModeDescriptor[] = [
  { id: 'demo_lesson', label: 'Lição demonstrativa', description: 'Navegue lance a lance pela técnica clássica verificada.' },
  { id: 'interactive_explanation', label: 'Explicação interativa', description: 'Checkpoints conceituais sobre casas-chave e planos.' },
  { id: 'move_choice', label: 'Exercício de escolha de lance', description: 'Aceita todos os lances que preservam o resultado (Syzygy/oráculo).' },
  { id: 'vs_engine', label: 'Prática completa contra engine', description: 'Jogue o final completo contra Stockfish ou oponente offline.' },
  { id: 'no_hints_exam', label: 'Avaliação sem dicas', description: 'Prova prática com dicas bloqueadas.' },
  { id: 'defense_inferior', label: 'Defesa de posições inferiores', description: 'Treine Philidor, Vancura, lado curto e fortalezas.' },
  { id: 'convert_winning', label: 'Conversão de posições ganhas', description: 'Converta vantagens sem afogamento ou 50 lances.' },
  { id: 'timed_training', label: 'Treinamento cronometrado', description: 'Precisão competitiva sob relógio.' },
  { id: 'spaced_repetition', label: 'Revisão espaçada (FSRS-5)', description: 'Revisão espaçada das posições de finais.' },
  { id: 'own_games_endgames', label: 'Finais das próprias partidas', description: 'Exercícios extraídos dos seus finais reais.' },
]

const PREVIEW_REFS: EndgameReferenceNote[] = [
  { title: '100 Endgames You Must Know', author: 'Jesús de la Villa', note: 'Referência pedagógica (conteúdo original ChessForge).' },
  { title: "Silman's Complete Endgame Course", author: 'Jeremy Silman', note: 'Referência de progressão por níveis (sem reprodução).' },
  { title: "Dvoretsky's Endgame Manual", author: 'Mark Dvoretsky', note: 'Referência técnica para conceitos competitivos.' },
  { title: 'Chess Fundamentals', author: 'José Raúl Capablanca', note: 'Referência clássica de fundamentos.' },
  { title: 'Endgame Strategy', author: 'Mikhail Shereshevsky', note: 'Referência conceitual sobre duas fraquezas e atividade de rei.' },
]

export function previewEndgameAcademyOverview(): EndgameAcademyOverview {
  const modules: EndgameModuleSummary[] = PREVIEW_MODULES.map(
    ([slug, title, level, category, goal, startFen, materialSignature, pieceCount]) => ({
      slug,
      title,
      level,
      levelLabel: LEVEL_LABELS[level] ?? 'Finais',
      category,
      goal,
      startFen,
      materialSignature,
      pieceCount,
      summary: `Módulo aprofundado de ${title} (${LEVEL_LABELS[level]}) com lição demonstrativa, checkpoint interativo, exercícios Syzygy/Stockfish e prática completa.`,
      demoStepsCount: slug === 'classic_studies_saavedra_reti' ? 13 : 2,
      exercisesCount: slug === 'classic_studies_saavedra_reti' ? 2 : 1,
      syzygyEligible: pieceCount <= 7,
      masteryStatus: 'not_started',
      masteryScore: 0,
      isDueForReview: false,
    }),
  )

  return {
    totalModules: modules.length,
    basicCount: 8,
    intermediateCount: 12,
    advancedCount: 14,
    specialistCount: 6,
    dueReviewsCount: 0,
    personalExercisesCount: 0,
    studyModes: PREVIEW_MODES,
    modules,
    syzygyInventory: {
      settings: { paths: [], probeLimit: 5, fiftyMoveRule: true },
      validWdlFiles: 0,
      validDtzFiles: 0,
      invalidFiles: 0,
      missingDtzCompanions: 0,
      maxPiecesInstalled: 0,
      piecesBreakdown: {},
      totalBytes: 0,
      installedSignatures: [],
      recommendedPacks: [
        {
          id: 'syzygy-3-4',
          label: 'Conjunto Compacto (3–4 peças)',
          maxPieces: 4,
          approxSize: '~70 MB (WDL+DTZ)',
          recommendedFor: 'Android e notebooks com espaço limitado — cobre finais elementares essenciais.',
        },
        {
          id: 'syzygy-3-5',
          label: 'Conjunto Recomendado (3–5 peças)',
          maxPieces: 5,
          approxSize: '~1,0 GiB (WDL+DTZ)',
          recommendedFor: 'Equilíbrio ideal para Windows e Android — cobre torres, bispos, cavalos e peões.',
        },
        {
          id: 'syzygy-6-wdl',
          label: 'Conjunto Avançado (6 peças WDL)',
          maxPieces: 6,
          approxSize: '~68 GiB (WDL) / ~150 GiB (WDL+DTZ)',
          recommendedFor: 'Expansão opcional apenas para desktop Windows com SSD dedicado.',
        },
        {
          id: 'syzygy-7-selective',
          label: 'Subconjuntos Seletivos de 7 peças',
          maxPieces: 7,
          approxSize: 'Seleção sob demanda (>18 TiB completo — nunca exigido)',
          recommendedFor: 'Expansão seletiva para estudos específicos.',
        },
      ],
      licensingNote:
        'Arquivos Syzygy locais (.rtbw/.rtbz) permanecem opcionais e fora do repositório; Android nunca exige bases gigantescas.',
    },
    references: PREVIEW_REFS,
    evaluationMethodologySummary:
      'Validação multicamada: legalidade cozy-chess + regra dos 50 lances + Syzygy (WDL/DTZ/mate) aceitando todos os lances que preservam o resultado exigido + fallback transparente para Stockfish.',
  }
}

export function previewEndgameModuleDetail(slug: string): EndgameModuleDetail {
  const row = PREVIEW_MODULES.find((m) => m[0] === slug) ?? PREVIEW_MODULES[0]
  const [mSlug, title, level, category, goal, startFen, materialSignature, pieceCount] = row
  const isSaavedra = mSlug === 'classic_studies_saavedra_reti'
  const demoSteps = isSaavedra
    ? [
        { ply: 1, moveUci: 'c6c7', moveSan: 'c7', fenAfter: '8/2P5/1K6/3r4/8/8/8/k7 b - - 0 1', comment: '1.c7! inicia o célebre Estudo de Saavedra (1895).' },
        { ply: 2, moveUci: 'd5d6', moveSan: 'Rd6+', fenAfter: '8/2P5/1K1r4/8/8/8/8/k7 w - - 1 2', comment: '1...Td6+ tenta impedir a promoção.' },
      ]
    : [
        {
          ply: 1,
          moveUci: mSlug === 'kq_vs_k' ? 'a1a8' : 'e6d6',
          moveSan: mSlug === 'kq_vs_k' ? 'Qa8#' : 'Kd6',
          fenAfter: mSlug === 'kq_vs_k' ? 'Q5k1/8/6K1/8/8/8/8/8 b - - 1 1' : startFen,
          comment: `Demonstração guiada da técnica principal de ${title}.`,
        },
      ]

  return {
    slug: mSlug,
    title,
    level,
    levelLabel: LEVEL_LABELS[level] ?? 'Finais',
    category,
    goal,
    goalLabel: goal === 'draw' ? 'Defender e preservar empate' : goal === 'mate' ? 'Dar xeque-mate' : 'Converter vitória teórica',
    startFen,
    materialSignature,
    pieceCount,
    syzygyEligible: pieceCount <= 7,
    theoryExplanation: `Estudo aprofundado original de ${title} (${LEVEL_LABELS[level]}), abordando teoria, reconhecimento de padrões, técnica de conversão/defesa e precisão competitiva.`,
    keyPrinciples: [
      'Aplique os princípios geométricos e a coordenação exata do rei no final.',
      'Verifique afogamento, casas-chave e regra dos 50 lances antes de cada simplificação.',
    ],
    techniqueChecklist: ['Confirmar objetivo teórico (vitória ou empate).', 'Validar variantes críticas com Syzygy ou Stockfish.'],
    commonMistakes: ['Simplificar prematuramente para um final empatado ou permitir afogamento.'],
    demoSteps,
    interactiveCheckpoints: [
      {
        id: `${mSlug}-cp-1`,
        title: `Checkpoint conceitual · ${title}`,
        fen: startFen,
        question: `Qual é o foco técnico prioritário no módulo "${title}"?`,
        options: [
          'Jogar rápido sem verificar casas-chave nem regra dos 50 lances',
          'Coordenar o rei, controlar casas críticas e preservar exatamente o resultado teórico',
          'Trocar todas as peças sem avaliar o final de peões resultante',
        ],
        correctIndex: 1,
        explanation: 'A precisão em finais une atividade de rei, reconhecimento teórico e cálculo concreto.',
      },
    ],
    exercises: isSaavedra
      ? [
          {
            exerciseKey: 'classic_studies_saavedra_reti-saavedra_underpromo',
            moduleSlug: mSlug,
            title: 'Estudo de Saavedra (1895): o golpe de subpromoção',
            fen: '8/2P5/8/8/3r4/8/2K5/k7 w - - 0 1',
            sideToMove: 'white',
            goal: 'win',
            goalLabel: 'Converter vitória teórica',
            primaryMoveUci: 'c7c8r',
            primaryMoveSan: 'c8=R',
            equivalentMovesUci: [],
            materialSignature: 'KRvKP',
            pieceCount: 4,
            hint: 'Se promover a Dama, 1...Tc4+ força afogamento. Escolha a subpromoção a Torre!',
            explanation: '1.c8=T!! ameaça Ta8# e evita o afogamento após 1...Tc4+ 2.Txc4.',
            sourceKind: 'curated_academy',
            sourceGameId: null,
            sourcePly: null,
          },
          {
            exerciseKey: 'classic_studies_saavedra_reti-reti_1921',
            moduleSlug: mSlug,
            title: 'Estudo de Réti (1921): empate pela geometria diagonal',
            fen: '7K/8/k1P5/7p/8/8/8/8 w - - 0 1',
            sideToMove: 'white',
            goal: 'draw',
            goalLabel: 'Defender e preservar empate',
            primaryMoveUci: 'h8g7',
            primaryMoveSan: 'Kg7',
            equivalentMovesUci: [],
            materialSignature: 'KPvKP',
            pieceCount: 4,
            hint: 'Caminhe na diagonal perseguindo o peão h5 e o apoio a c6 ao mesmo tempo.',
            explanation: '1.Rg7! (Estudo de Réti, 1921) empata pela geometria diagonal.',
            sourceKind: 'curated_academy',
            sourceGameId: null,
            sourcePly: null,
          },
        ]
      : [
          {
            exerciseKey: `${mSlug}-ex-1`,
            moduleSlug: mSlug,
            title: `Exercício técnico · ${title}`,
            fen: '6k1/8/6K1/8/8/8/8/Q7 w - - 0 1',
            sideToMove: 'white',
            goal: 'mate',
            goalLabel: 'Dar xeque-mate',
            primaryMoveUci: 'a1a8',
            primaryMoveSan: 'Qa8#',
            equivalentMovesUci: ['a1g7'],
            materialSignature: 'KQvK',
            pieceCount: 3,
            hint: 'Execute o mate imediato sem afogar o rei adversário.',
            explanation: 'Tanto Da8# quanto Dg7# aplicam xeque-mate imediato.',
            sourceKind: 'curated_academy',
            sourceGameId: null,
            sourcePly: null,
          },
        ],
    references: PREVIEW_REFS,
    syzygyProbe: {
      fen: startFen,
      materialSignature,
      pieceCount,
      castlingRightsPresent: false,
      halfmoveClock: 0,
      fiftyMoveRuleEnabled: true,
      fiftyMoveRuleApplies: false,
      wdl: pieceCount <= 3 ? 'win' : 'unknown',
      dtz: pieceCount <= 3 ? 1 : null,
      mateInMoves: mSlug === 'kq_vs_k' ? 1 : null,
      localTableAvailable: pieceCount <= 3,
      probeSource: pieceCount <= 3 ? 'elementary_exact_oracle' : 'not_installed',
      tbHits: null,
      bestMoves: [],
      explanation:
        pieceCount <= 3
          ? 'Oráculo elementar exato: distinção explícita WDL / DTZ / Mate e regra dos 50 lances.'
          : 'Tablebase Syzygy local opcional não instalada nesta prévia; fallback para gabarito curatorial/Stockfish.',
    },
    progress: {
      moduleSlug: mSlug,
      demoCompleted: false,
      interactiveCompleted: false,
      exercisesAttempted: 0,
      exercisesPassed: 0,
      noHintPassed: 0,
      defensePassed: 0,
      conversionPassed: 0,
      vsEngineCompleted: 0,
      masteryScore: 0,
      masteryStatus: 'not_started',
      srsState: 'new',
      srsStability: 0,
      srsReps: 0,
      srsScheduledDays: 0,
      isDueForReview: false,
      userNotes: '',
    },
  }
}

export function previewPlayerEndgameReport(): PlayerEndgameDiagnosticReport {
  return {
    totalAnalyzedPersonalGames: 0,
    gamesReachingEndgame: 0,
    wastedTheoreticalWins: 0,
    unpreservedDraws: 0,
    recurringEndgameErrors: 0,
    classStats: [],
    recommendations: [],
    personalExercises: [],
    generatedNewExercises: 0,
    methodologyNote:
      'Modo prévia web: importe e analise suas partidas no aplicativo desktop/Android para detectar vitórias desperdiçadas, empates perdidos e converter finais reais em exercícios.',
  }
}
