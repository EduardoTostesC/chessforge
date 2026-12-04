import type {
  OpeningAcademyOverview,
  OpeningCourseDetail,
  OpeningCourseSummary,
  OpeningEditorialItem,
} from '../infrastructure/desktop'

const PREVIEW_FAMILIES: Array<[string, string, string, string, string, string[]]> = [
  ['italian', 'Abertura Italiana', 'open', 'C50–C55', '1. e4 e5 2. Nf3 Nc6 3. Bc4', ['Giuoco Piano', 'Giuoco Pianissimo', 'Defesa dos Dois Cavalos', 'Gambito Evans']],
  ['ruy_lopez', 'Abertura Ruy López (Espanhola)', 'open', 'C60–C99', '1. e4 e5 2. Nf3 Nc6 3. Bb5', ['Variante Fechada', 'Variante Aberta', 'Defesa Berlim', 'Ataque Marshall', 'Variante das Trocas']],
  ['scotch', 'Abertura Escocesa', 'open', 'C44–C45', '1. e4 e5 2. Nf3 Nc6 3. d4', ['Escocesa Clássica', 'Escocesa 4...Cf6']],
  ['vienna', 'Abertura Vienense', 'open', 'C25–C29', '1. e4 e5 2. Nc3', ['Gambito Vienense', 'Vienense 2...Cf6']],
  ['four_knights', 'Abertura dos Quatro Cavalos', 'open', 'C47–C49', '1. e4 e5 2. Nf3 Nc6 3. Nc3 Nf6', ['Quatro Cavalos Espanhola', 'Quatro Cavalos Escocesa']],
  ['kings_gambit', 'Gambito do Rei', 'open', 'C30–C39', '1. e4 e5 2. f4', ['Gambito do Rei Aceito', 'Contragambito Falkbeer']],
  ['petrov', 'Defesa Petrov (Russa)', 'open', 'C42–C43', '1. e4 e5 2. Nf3 Nf6', ['Petrov Clássica', 'Ataque Steinitz']],
  ['philidor', 'Defesa Philidor', 'open', 'C41', '1. e4 e5 2. Nf3 d6', ['Ordem Hanham', 'Philidor das Trocas']],
  ['sicilian', 'Defesa Siciliana', 'semi_open', 'B20–B99', '1. e4 c5', ['Najdorf', 'Dragão', 'Dragão Acelerado', 'Clássica', 'Scheveningen', 'Sveshnikov', 'Taimanov', 'Kan', 'Alapin', 'Rossolimo']],
  ['french', 'Defesa Francesa', 'semi_open', 'C00–C19', '1. e4 e6', ['Avançada', 'Trocas', 'Tarrasch', 'Winawer', 'Clássica']],
  ['caro_kann', 'Defesa Caro-Kann', 'semi_open', 'B10–B19', '1. e4 c6', ['Avançada', 'Clássica', 'Trocas', 'Ataque Panov']],
  ['scandinavian', 'Defesa Escandinava', 'semi_open', 'B01', '1. e4 d5', ['Clássica (3...Da5)', 'Moderna (2...Cf6)']],
  ['pirc', 'Defesa Pirc', 'semi_open', 'B07–B09', '1. e4 d6 2. d4 Nf6 3. Nc3 g6', ['Ataque Austríaco', 'Pirc Clássica']],
  ['modern', 'Defesa Moderna', 'semi_open', 'B06', '1. e4 g6', ['Moderna Clássica', 'Averbakh']],
  ['alekhine', 'Defesa Alekhine', 'semi_open', 'B02–B05', '1. e4 Nf6', ['Moderna (4.Cf3)', 'Quatro Peões']],
  ['qga', 'Gambito da Dama Aceito (QGA)', 'closed', 'D20–D29', '1. d4 d5 2. c4 dxc4', ['QGA Clássica', 'QGA 3.e4']],
  ['qgd', 'Gambito da Dama Recusado (QGD)', 'closed', 'D30–D69', '1. d4 d5 2. c4 e6', ['Ortodoxa / Tartakower', 'Trocas (Carlsbad)']],
  ['slav', 'Defesa Eslava', 'closed', 'D10–D19', '1. d4 d5 2. c4 c6', ['Eslava Principal', 'Eslava das Trocas']],
  ['semi_slav', 'Defesa Semieslava', 'closed', 'D43–D49', '1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. Nc3 e6', ['Merano', 'Anti-Merano / Moscou']],
  ['catalan', 'Abertura Catalã', 'closed', 'E01–E09', '1. d4 Nf6 2. c4 e6 3. g3 d5 4. Bg2', ['Catalã Aberta', 'Catalã Fechada']],
  ['london', 'Sistema London', 'closed', 'D02', '1. d4 d5 2. Bf4', ['London Clássico', 'Jobava London']],
  ['colle', 'Sistema Colle', 'closed', 'D04–D05', '1. d4 d5 2. Nf3 Nf6 3. e3 e6 4. Bd3', ['Colle Clássico', 'Colle-Zukertort']],
  ['torre', 'Sistema Torre', 'closed', 'A46 / D03', '1. d4 Nf6 2. Nf3 e6 3. Bg5', ['Torre contra ...e6', 'Torre contra ...g6']],
  ['trompowsky', 'Ataque Trompowsky', 'closed', 'A45', '1. d4 Nf6 2. Bg5', ['Trompowsky 2...Ce4', 'Trompowsky 2...e6']],
  ['kings_indian', 'Defesa Índia do Rei', 'indian', 'E60–E99', '1. d4 Nf6 2. c4 g6 3. Nc3 Bg7', ['Clássica (Mar del Plata)', 'Sämisch']],
  ['queens_indian', 'Defesa Índia da Dama', 'indian', 'E12–E19', '1. d4 Nf6 2. c4 e6 3. Nf3 b6', ['Fianqueto 4.g3', 'Petrosian 4.a3']],
  ['nimzo_indian', 'Defesa Nimzoíndia', 'indian', 'E20–E59', '1. d4 Nf6 2. c4 e6 3. Nc3 Bb4', ['Rubinstein (4.e3)', 'Capablanca (4.Dc2)']],
  ['grunfeld', 'Defesa Grünfeld', 'indian', 'D70–D99', '1. d4 Nf6 2. c4 g6 3. Nc3 d5', ['Variante das Trocas', 'Sistema Russo (Db3)']],
  ['bogo_indian', 'Defesa Bogoíndia', 'indian', 'E11', '1. d4 Nf6 2. c4 e6 3. Nf3 Bb4+', ['4.Bd2', '4.Cbd2']],
  ['benoni', 'Defesa Benoni', 'indian', 'A60–A79', '1. d4 Nf6 2. c4 c5 3. d5 e6', ['Benoni Moderna', 'Ataque dos Quatro Peões']],
  ['benko', 'Gambito Benko (Volga)', 'indian', 'A57–A59', '1. d4 Nf6 2. c4 c5 3. d5 b5', ['Benko Aceito', 'Benko Semiacceito']],
  ['dutch', 'Defesa Holandesa', 'indian', 'A80–A99', '1. d4 f5', ['Leningrado', 'Stonewall']],
  ['english', 'Abertura Inglesa', 'flank', 'A10–A39', '1. c4', ['Siciliana Invertida (1...e5)', 'Inglesa Simétrica (1...c5)']],
  ['reti', 'Abertura Réti', 'flank', 'A04–A09', '1. Nf3 d5 2. c4', ['Réti Fechada (2...d4)', 'Réti Aceita (2...dxc4)']],
  ['kia', 'Ataque Índio do Rei (KIA)', 'flank', 'A07–A08', '1. Nf3 d5 2. g3 Nf6 3. Bg2', ['KIA vs Francesa', 'KIA via 1.Cf3']],
  ['bird', 'Abertura Bird', 'flank', 'A02–A03', '1. f4', ['Bird Clássica', 'Gambito From']],
  ['larsen', 'Abertura Larsen (1.b3)', 'flank', 'A01', '1. b3', ['Larsen vs 1...e5', 'Larsen vs 1...d5']],
]

const GROUP_LABELS: Record<string, string> = {
  open: 'Aberturas Abertas',
  semi_open: 'Aberturas Semiabertas',
  closed: 'Aberturas Fechadas e Relacionadas',
  indian: 'Defesas Índias e Respostas a 1.d4',
  flank: 'Aberturas de Flanco',
}

export function previewOpeningAcademyOverview(): OpeningAcademyOverview {
  const courses: OpeningCourseSummary[] = PREVIEW_FAMILIES.map(
    ([slug, name, group, ecoRange, initialPgn, subvariantNames]) => ({
      slug,
      name,
      group,
      groupLabel: GROUP_LABELS[group] ?? 'Aberturas',
      ecoRange,
      initialPgn,
      resultingFen: 'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1',
      summary: `Curso estruturado em 4 níveis para ${name} (${ecoRange}) com planos, estruturas, armadilhas e exercícios interativos.`,
      subvariantsCount: subvariantNames.length,
      subvariantNames,
      exercisesCount: subvariantNames.length + 1,
      theoryReviewedOn: '2026-12-02',
      masteryStatus: 'not_started',
      masteryScore: 0,
      userRealGamesCount: 0,
      lichessBookEntriesCount: 45,
    }),
  )

  return {
    totalFamilies: courses.length,
    totalSubvariants: courses.reduce((acc, c) => acc + c.subvariantsCount, 0),
    lichessBookEntries: 3865,
    lichessBookLicense: 'CC0-1.0',
    lichessBookCommit: '48a8c0e733facfdc9a3723fe882e51ec28014074',
    courses,
    dueLineReviewsCount: 0,
    editorialPublishedCount: 0,
    editorialDraftCount: 0,
    curriculumExpansionNote:
      'Modo prévia web: as 37 famílias obrigatórias estão listadas. No app nativo Tauri (Windows/Android), todos os cursos, lacunas, FSRS-5 e pipeline editorial são persistidos localmente em SQLite.',
  }
}

export function previewOpeningCourseDetail(slug: string): OpeningCourseDetail {
  const found = PREVIEW_FAMILIES.find((f) => f[0] === slug) ?? PREVIEW_FAMILIES[0]
  const [fSlug, name, group, ecoRange, initialPgn, subs] = found
  return {
    slug: fSlug,
    name,
    group,
    groupLabel: GROUP_LABELS[group] ?? 'Aberturas',
    ecoRange,
    initialPgn,
    resultingFen: 'r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3',
    introAndPurpose: `Estudo pedagógico completo de ${name} (${ecoRange}), cobrindo planos estratégicos, estruturas de peões, táticas típicas e finais recorrentes.`,
    strategicObjectives: [
      'Controlar o centro com coordenação de peças menores e roque seguro.',
      'Compreender as rupturas típicas de peões para ambos os lados.',
    ],
    centerControl: 'Equilíbrio entre ocupação central clássica e pressão de peças sobre casas críticas.',
    development: 'Desenvolvimento harmônico de cavalos e bispos antes de operações táticas prematuras.',
    kingSafety: 'Priorize o roque seguro e atenção às diagonais abertas.',
    pawnStructures: ['Estrutura clássica da família com planos assimétricos'],
    piecePlacement: 'Peças ativas coordenadas com as rupturas centrais.',
    whitePlans: ['Construir pressão central e coordenar torres nas colunas abertas.'],
    blackPlans: ['Neutralizar a iniciativa inicial e ativar contrajogo estrutural.'],
    mainVariants: subs.map((sName, idx) => ({
      slug: `${fSlug}-sub-${idx}`,
      name: sName,
      eco: ecoRange.split('–')[0],
      pgn: initialPgn,
      fen: 'r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3',
      isMainline: true,
      level: idx === 0 ? 'basic' : 'intermediate',
      summary: `Variante principal ${sName} da família ${name}.`,
      evaluationNote: 'Posição rica para ambos os lados; confira novidades críticas no Stockfish.',
    })),
    secondaryVariants: [],
    transpositions: [
      {
        fromOpening: 'Transposição de ordem de lances',
        pgnOrderA: '1. e4 e5 2. Nf3 Nc6 3. Bc4',
        pgnOrderB: '1. e4 e5 2. Bc4 Nc6 3. Nf3',
        sharedPosKey: 'r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq -',
        note: 'Diferentes ordens convergem para a mesma posição canônica.',
      },
    ],
    tacticalMotifs: ['Pressão sobre f7/f2', 'Descobertos centrais'],
    trapsAndRefutations: [
      {
        title: `Armadilha típica · ${name}`,
        trapPgn: '1. e4 e5 2. Nf3 Nc6 3. Bc4',
        refutationUci: 'f1c4',
        refutationSan: 'Bc4',
        explanation: 'Desenvolvimento ativo mantendo o rei protegido.',
      },
    ],
    commonMistakes: ['Negligenciar o desenvolvimento em favor de capturas laterais.'],
    modelGames: [
      {
        title: `Estudo modelo · ${name}`,
        players: 'Partida didática ChessForge',
        year: '2026',
        eco: ecoRange.split('–')[0],
        pgn: `${initialPgn} *`,
        commentary: 'Ilustra os planos típicos de peças e peões da família.',
        provenance: 'Sequência lichess-org/chess-openings (CC0-1.0) com comentário original ChessForge.',
      },
    ],
    typicalEndgames: ['Finais estruturais ligados à formação de peões da abertura.'],
    exercises: [
      {
        exerciseId: `${fSlug}-ex-1`,
        title: `Lance temático · ${name}`,
        level: 'basic',
        prompt: `Execute o lance temático de desenvolvimento para ${name}.`,
        fen: 'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3',
        expectedMoveUci: 'f1c4',
        expectedMoveSan: 'Bc4',
        equivalentMovesUci: [],
        isMasteryExam: true,
        hint: 'Ative o bispo mirando a casa f7.',
        explanation: 'Bc4 estabelece pressão imediata sobre f7 e prepara o roque.',
      },
    ],
    levelGuides: [
      { level: 'basic', label: 'Básico', focus: 'Princípios essenciais e ordem inicial.', keyGoals: ['Memorizar a ordem inicial', 'Evitar armadilhas básicas'] },
      { level: 'intermediate', label: 'Intermediário', focus: 'Estruturas de peões e planos.', keyGoals: ['Dominar planos para Brancas e Pretas'] },
      { level: 'advanced', label: 'Avançado', focus: 'Transposições e nuances táticas.', keyGoals: ['Reconhecer transposições'] },
      { level: 'competitive', label: 'Competitivo', focus: 'Preparação prática e revisão FSRS-5.', keyGoals: ['Auditar novidades no Stockfish'] },
    ],
    theoryReviewedOn: '2026-12-02',
    theoryMethodology: 'Base aberta lichess-org/chess-openings (CC0-1.0) + dupla validação cozy-chess/chess.js.',
    evaluationUncertaintyNote: 'A teoria de aberturas evolui continuamente; nunca trate avaliações históricas como imutáveis sem checagem no Stockfish.',
    references: [
      {
        title: 'FCO: Fundamental Chess Openings',
        author: 'Paul van der Sterren',
        note: 'Referência pedagógica bibliográfica; conteúdo original sem reprodução de obra protegida.',
      },
      {
        title: 'Chess Structures: A Grandmaster Guide',
        author: 'Mauricio Flores Ríos',
        note: 'Referência metodológica para estruturas de peões; explicações inteiramente originais.',
      },
    ],
    progress: {
      openingSlug: fSlug,
      studiedLevels: [],
      completedLessons: 0,
      exercisesAttempted: 0,
      exercisesPassed: 0,
      exercisesNoHintPassed: 0,
      masteryExamPassed: false,
      masteryScore: 0,
      masteryStatus: 'not_started',
      srsState: 'new',
      srsStability: 0,
      srsReps: 0,
      srsScheduledDays: 0,
      isDueForReview: false,
      userNotes: '',
    },
    editorialGoals: {
      openingSlug: fSlug,
      targetLessons: 5,
      currentLessons: 4,
      targetModelGames: 5,
      currentModelGames: subs.length,
      targetExercises: 20,
      currentExercises: subs.length + 1,
      publishedEditorialItems: 0,
      draftEditorialItems: 0,
      qualityNotice:
        'Metas numéricas iniciais (5 lições, 5 partidas modelo e 20 exercícios) orientam a expansão, mas nunca substituem validação técnica nem revisão pedagógica.',
    },
    lichessBookEntriesCount: 45,
  }
}

export function previewEditorialItems(): OpeningEditorialItem[] {
  return []
}
