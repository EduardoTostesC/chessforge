import { Chess } from 'chess.js'
import type {
  EditorialBatchImportReport,
  EditorialManifestInput,
  LibraryAuthorView,
  LibraryCollectionView,
  LibraryDiagramView,
  LibraryExerciseView,
  LibraryGameDetail,
  LibraryGameSummary,
  LibraryGuessMoveResult,
  LibraryOverview,
  LibraryPlayerView,
  LibraryProvenance,
  LibraryReferenceBookView,
  LibrarySearchRequest,
  LibraryStudyView,
  LibraryTournamentView,
} from '../infrastructure/desktop'
import { validateLibraryPgnWithChessJs } from './libraryNotation'

const EDITORIAL_AUTHOR = 'Equipe Editorial ChessForge (comentários originais)'
const SEED_TS = 1796256000000

const OPEN_POLICY =
  'Fontes abertas prioritárias verificadas: database.lichess.org (CC0-1.0), lichess-org/chess-openings (CC0-1.0), Project Gutenberg #33870 (Chess Fundamentals, domínio público EUA — verifique traduções/edições locais) e #5614 (Chess Strategy, trad. J. du Mont, domínio público EUA — verifique direitos da tradução fora dos EUA). Livros comerciais modernos são catalogados apenas como referências bibliográficas (sem cópia de capítulos, comentários ou diagramas protegidos).'

function prov(
  origin: string,
  author: string,
  edition: string,
  license: string,
  perm: string,
  jurisdictionNote = '',
): LibraryProvenance {
  return {
    origin,
    author,
    edition,
    license,
    importedAtMs: SEED_TS,
    distributionPermission: perm,
    jurisdictionNote,
  }
}

const PREVIEW_PLAYERS: LibraryPlayerView[] = [
  { slug: 'bobby-fischer', fullName: 'Bobby Fischer', era: '1943–2008', nationality: 'Estados Unidos', peakTitle: 'GM', worldChampionYears: '1972–1975', styleSummary: 'Clareza cristalina, precisão concreta em posições abertas e domínio técnico de finais.', targetGamesGoal: 75, availableGamesCount: 1, priorityRank: 1, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'jose-raul-capablanca', fullName: 'José Raúl Capablanca', era: '1888–1942', nationality: 'Cuba', peakTitle: 'GM', worldChampionYears: '1921–1927', styleSummary: 'Harmonia posicional, simplificação precisa e intuição excepcional de finais.', targetGamesGoal: 75, availableGamesCount: 2, priorityRank: 2, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'mikhail-tal', fullName: 'Mikhail Tal', era: '1936–1992', nationality: 'Letônia / URSS', peakTitle: 'GM', worldChampionYears: '1960–1961', styleSummary: 'Iniciativa dinâmica implacável e sacrifícios intuitivos sobre o rei.', targetGamesGoal: 75, availableGamesCount: 1, priorityRank: 3, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'garry-kasparov', fullName: 'Garry Kasparov', era: '1963–', nationality: 'Rússia / URSS', peakTitle: 'GM', worldChampionYears: '1985–2000', styleSummary: 'Energia dinâmica máxima, abertura profunda e cálculo concreto.', targetGamesGoal: 80, availableGamesCount: 2, priorityRank: 4, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'anatoly-karpov', fullName: 'Anatoly Karpov', era: '1951–', nationality: 'Rússia / URSS', peakTitle: 'GM', worldChampionYears: '1975–1985', styleSummary: 'Profilaxia suprema, restrição progressiva e conversão técnica.', targetGamesGoal: 75, availableGamesCount: 1, priorityRank: 5, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'magnus-carlsen', fullName: 'Magnus Carlsen', era: '1990–', nationality: 'Noruega', peakTitle: 'GM', worldChampionYears: '2013–2023', styleSummary: 'Universalidade posicional, excelência em finais técnicos e pressão prática.', targetGamesGoal: 80, availableGamesCount: 1, priorityRank: 6, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'paul-morphy', fullName: 'Paul Morphy', era: '1837–1884', nationality: 'Estados Unidos', peakTitle: 'GM', worldChampionYears: 'Melhor do mundo (1858–1860)', styleSummary: 'Desenvolvimento rápido e abertura de linhas contra o rei no centro.', targetGamesGoal: 55, availableGamesCount: 1, priorityRank: 7, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'tigran-petrosian', fullName: 'Tigran Petrosian', era: '1929–1984', nationality: 'Armênia / URSS', peakTitle: 'GM', worldChampionYears: '1963–1969', styleSummary: 'Mestre da profilaxia, defesa inexpugnável e sacrifício posicional de qualidade.', targetGamesGoal: 60, availableGamesCount: 1, priorityRank: 8, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'akiba-rubinstein', fullName: 'Akiba Rubinstein', era: '1880–1961', nationality: 'Polônia', peakTitle: 'GM', worldChampionYears: 'Candidato clássico (1907–1914)', styleSummary: 'Planejamento unificado da abertura ao final e combinações puras.', targetGamesGoal: 60, availableGamesCount: 1, priorityRank: 9, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'mikhail-botvinnik', fullName: 'Mikhail Botvinnik', era: '1911–1995', nationality: 'Rússia / URSS', peakTitle: 'GM', worldChampionYears: '1948–1963', styleSummary: 'Abordagem científica, estruturas sólidas e cálculo metódico.', targetGamesGoal: 65, availableGamesCount: 2, priorityRank: 10, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'judit-polgar', fullName: 'Judit Polgár', era: '1976–', nationality: 'Hungria', peakTitle: 'GM', worldChampionYears: 'Top 10 mundial absoluta', styleSummary: 'Jogo agressivo de elite e imaginação tática brilhante.', targetGamesGoal: 60, availableGamesCount: 1, priorityRank: 11, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
  { slug: 'viswanathan-anand', fullName: 'Viswanathan Anand', era: '1969–', nationality: 'Índia', peakTitle: 'GM', worldChampionYears: '2007–2013', styleSummary: 'Velocidade extraordinária de cálculo e ataques diretos precisos.', targetGamesGoal: 65, availableGamesCount: 1, priorityRank: 12, provenance: prov('Registro biográfico factual', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open'), isFavorite: false },
]

const PREVIEW_BOOKS: LibraryReferenceBookView[] = [
  { slug: 'my-60-memorable-games', title: 'My 60 Memorable Games', authorName: 'Bobby Fischer', translatorOrEditor: 'Introdução de Larry Evans', firstPublishedYear: '1969', edition: 'Batsford / Simon & Schuster', isbnOrRef: 'ISBN 978-1906388300', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['calculo', 'partidas-comentadas'], pedagogicalSummary: 'Clássico de referência para estudo de clareza estratégica e cálculo concreto.', crossAcademyDomains: ['strategy_academy', 'openings', 'tactics'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Bobby Fischer', 'Batsford', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Comentários de Fischer e Larry Evans são protegidos por direitos autorais.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'the-woodpecker-method', title: 'The Woodpecker Method', authorName: 'Axel Smith & Hans Tikkanen', translatorOrEditor: 'Quality Chess', firstPublishedYear: '2018', edition: 'Quality Chess (2018)', isbnOrRef: 'ISBN 978-1784830540', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['tatica', 'ciclos-de-repeticao'], pedagogicalSummary: 'Referência metodológica para ciclos de repetição tática e reconhecimento de padrões.', crossAcademyDomains: ['tactics'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Axel Smith & Hans Tikkanen', 'Quality Chess', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Seleção de exercícios e comentários são protegidos.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'fco-fundamental-chess-openings', title: 'FCO: Fundamental Chess Openings', authorName: 'Paul van der Sterren', translatorOrEditor: 'Gambit Publications', firstPublishedYear: '2009', edition: 'Gambit Publications', isbnOrRef: 'ISBN 978-1906454135', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['aberturas', 'planos'], pedagogicalSummary: 'Referência panorâmica para planos e ideias das principais famílias de aberturas.', crossAcademyDomains: ['openings'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Paul van der Sterren', 'Gambit', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Texto integral protegido.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: '100-endgames-you-must-know', title: '100 Endgames You Must Know', authorName: 'Jesús de la Villa', translatorOrEditor: 'New In Chess', firstPublishedYear: '2008', edition: 'New In Chess', isbnOrRef: 'ISBN 978-9056916176', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['finais-teoricos', 'tecnica'], pedagogicalSummary: 'Referência moderna de finais teóricos essenciais na prática competitiva.', crossAcademyDomains: ['endgames'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Jesús de la Villa', 'New In Chess', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Seleção editorial e comentários protegidos.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'chess-structures', title: 'Chess Structures: A Grandmaster Guide', authorName: 'Mauricio Flores Ríos', translatorOrEditor: 'Quality Chess', firstPublishedYear: '2015', edition: 'Quality Chess', isbnOrRef: 'ISBN 978-1784830007', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['estruturas-de-peoes', 'carlsbad', 'iqp'], pedagogicalSummary: 'Referência estrutural conectando aberturas típicas a planos de meio-jogo e finais.', crossAcademyDomains: ['strategy_academy', 'openings'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Mauricio Flores Ríos', 'Quality Chess', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Capítulos e análises protegidos.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'logical-chess-move-by-move', title: 'Logical Chess: Move by Move', authorName: 'Irving Chernev', translatorOrEditor: 'Batsford', firstPublishedYear: '1957', edition: 'Batsford', isbnOrRef: 'ISBN 978-0713484649', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['fundamentos', 'ataque-ao-rei'], pedagogicalSummary: 'Referência didática clássica na explicação lance a lance de princípios fundamentais.', crossAcademyDomains: ['strategy_academy', 'openings'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Irving Chernev', 'Batsford', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Comentários de Irving Chernev protegidos (vida + 70 anos).'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'chess-tactics-from-scratch', title: 'Chess Tactics from Scratch', authorName: 'Martin Weteschnik', translatorOrEditor: 'Quality Chess', firstPublishedYear: '2006', edition: 'Quality Chess', isbnOrRef: 'ISBN 978-1907982026', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['tatica', 'motivos-taticos'], pedagogicalSummary: 'Referência didática de decomposição de motivos táticos elementares.', crossAcademyDomains: ['tactics'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Martin Weteschnik', 'Quality Chess', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Texto e diagramas protegidos.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'dvoretskys-endgame-manual', title: "Dvoretsky's Endgame Manual", authorName: 'Mark Dvoretsky', translatorOrEditor: 'Russell Enterprises (rev. Karsten Müller)', firstPublishedYear: '2003', edition: 'Russell Enterprises', isbnOrRef: 'ISBN 978-1949859188', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['finais-avancados', 'zugzwang'], pedagogicalSummary: 'Tratado competitivo de referência para finais complexos e cálculo técnico.', crossAcademyDomains: ['endgames'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Mark Dvoretsky', 'Russell Enterprises', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Análises e exercícios integralmente protegidos.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'the-soviet-chess-primer', title: 'The Soviet Chess Primer', authorName: 'Ilya Maizelis', translatorOrEditor: 'Trad. John Sugden (Quality Chess)', firstPublishedYear: '1960', edition: 'Quality Chess (2014)', isbnOrRef: 'ISBN 978-1907982996', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['fundamentos', 'escola-sovietica'], pedagogicalSummary: 'Manual clássico de formação progressiva integrando regras, tática, estratégia e finais.', crossAcademyDomains: ['tactics', 'endgames', 'strategy_academy'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Ilya Maizelis', 'Quality Chess', 'Tradução e edição protegidas — apenas metadados bibliográficos', 'reference_metadata_only', 'Tradução de John Sugden e edição Quality Chess possuem direitos autorais próprios.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'my-system', title: 'My System (Mein System)', authorName: 'Aron Nimzowitsch', translatorOrEditor: 'Original alemão 1925 (traduções modernas protegidas)', firstPublishedYear: '1925', edition: 'Referência histórica (1925)', isbnOrRef: 'Obra histórica clássica', openSourceUrl: '', copyrightStatus: 'public_domain_us_check_local', themes: ['profilaxia', 'bloqueio', 'restricao'], pedagogicalSummary: 'Pilar histórico da estratégia moderna: centro, bloqueio, superproteção e profilaxia.', crossAcademyDomains: ['strategy_academy'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Aron Nimzowitsch', '1925', 'Original alemão em domínio público; traduções modernas protegidas', 'reference_metadata_only', 'Autor falecido em 1935; traduções modernas possuem copyright próprio e não são reproduzidas.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'chess-fundamentals', title: 'Chess Fundamentals', authorName: 'José Raúl Capablanca', translatorOrEditor: 'Project Gutenberg eBook #33870 (edição original 1921)', firstPublishedYear: '1921', edition: 'Harcourt, Brace and Company (1921)', isbnOrRef: 'Project Gutenberg #33870', openSourceUrl: 'https://www.gutenberg.org/ebooks/33870', copyrightStatus: 'public_domain_us_check_local', themes: ['fundamentos', 'finais', 'notacao-descritiva'], pedagogicalSummary: 'Tratado clássico de clareza enxadrística (edição original em notação descritiva).', crossAcademyDomains: ['endgames', 'strategy_academy'], provenance: prov('Project Gutenberg #33870', 'José Raúl Capablanca', '1921', 'Domínio público (EUA/Brasil/UE para edição original 1921)', 'public_with_attribution', 'Capablanca faleceu em 1942 (>70 anos). Traduções e edições anotadas modernas continuam protegidas.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'chess-strategy', title: 'Chess Strategy (Schachstrategie)', authorName: 'Edward Lasker', translatorOrEditor: 'Trad. J. du Mont — Project Gutenberg eBook #5614 (1917)', firstPublishedYear: '1915', edition: 'G. Bell & Sons (1915/1917)', isbnOrRef: 'Project Gutenberg #5614', openSourceUrl: 'https://www.gutenberg.org/ebooks/5614', copyrightStatus: 'public_domain_us_check_local', themes: ['estrategia', 'finais', 'notacao-descritiva'], pedagogicalSummary: 'Clássico pedagógico focado em princípios gerais de desenvolvimento, estrutura e finais.', crossAcademyDomains: ['strategy_academy', 'endgames'], provenance: prov('Project Gutenberg #5614', 'Edward Lasker', '1915/1917', 'Domínio público EUA (ATENÇÃO: verificar vida+70 fora dos EUA!)', 'reference_metadata_only', 'AVISO: Edward Lasker faleceu em 1981 (J. du Mont em 1956); em jurisdições vida+70 como Brasil e UE, o texto permanece protegido até 2052.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'zurich-1953', title: 'Zurich International Chess Tournament, 1953', authorName: 'David Bronstein', translatorOrEditor: 'Trad. Jim Marfia (Dover)', firstPublishedYear: '1956', edition: 'Dover Publications', isbnOrRef: 'ISBN 978-0486238005', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['torneios-historicos', 'india-do-rei'], pedagogicalSummary: 'Um dos livros de torneio mais influentes da história do xadrez.', crossAcademyDomains: ['strategy_academy', 'openings'], provenance: prov('Catálogo Bibliográfico ChessForge', 'David Bronstein', 'Dover', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Comentários de Bronstein e tradução de Jim Marfia são protegidos.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
  { slug: 'the-art-of-attack-in-chess', title: 'The Art of Attack in Chess', authorName: 'Vladimir Vuković', translatorOrEditor: 'Everyman Chess (rev. John Nunn)', firstPublishedYear: '1965', edition: 'Everyman Chess', isbnOrRef: 'ISBN 978-1857444001', openSourceUrl: '', copyrightStatus: 'copyrighted_metadata_only', themes: ['ataque-ao-rei', 'sacrificios'], pedagogicalSummary: 'Referência metodológica clássica sobre ataques ao rei roqueado e no centro.', crossAcademyDomains: ['strategy_academy', 'tactics'], provenance: prov('Catálogo Bibliográfico ChessForge', 'Vladimir Vuković', 'Everyman Chess', 'Obra protegida — apenas metadados bibliográficos', 'reference_metadata_only', 'Texto e revisões de John Nunn protegidos por direitos autorais.'), isFavorite: false, progressStatus: 'not_started', personalNotes: '' },
]

type PreviewGameSeed = {
  id: string
  collectionId: string
  title: string
  white: string
  black: string
  whiteSlug: string | null
  blackSlug: string | null
  tournamentSlug: string
  event: string
  site: string
  dateStr: string
  round: string
  result: string
  eco: string
  openingName: string
  pgn: string
  historicalContext: string
  plans: string[]
  themes: string[]
  criticalPly: number
  criticalTitle: string
  criticalExplanation: string
  altAtPly: number
  altLabel: string
  altMovesSan: string
  altNote: string
  crossBookSlug: string
}

const PREVIEW_GAME_SEEDS: PreviewGameSeed[] = [
  {
    id: 'hist-morphy-opera-1858',
    collectionId: 'col-paul-morphy',
    title: 'Paul Morphy vs. Duque de Brunswick & Conde Isouard (A Partida da Ópera)',
    white: 'Paul Morphy',
    black: 'Duque Karl de Brunswick & Conde Isouard',
    whiteSlug: 'paul-morphy',
    blackSlug: null,
    tournamentSlug: 'paris-opera-1858',
    event: 'Partida de consulta na Ópera de Paris',
    site: 'Paris, França',
    dateStr: '1858.??.??',
    round: '-',
    result: '1-0',
    eco: 'C41',
    openingName: 'Defesa Philidor',
    pgn: '1. e4 e5 2. Nf3 d6 3. d4 Bg4 4. dxe5 Bxf3 5. Qxf3 dxe5 6. Bc4 Nf6 7. Qb3 Qe7 8. Nc3 c6 9. Bg5 b5 10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O Rd8 13. Rxd7 Rxd7 14. Rd1 Qe6 15. Bxd7+ Nxd7 16. Qb8+ Nxb8 17. Rd8# 1-0',
    historicalContext: 'Disputada na Ópera de Paris (1858), modelo universal de desenvolvimento rápido, sacrifício de material por iniciativa e ataque ao rei no centro.',
    plans: ['Brancas: acelerar desenvolvimento e explorar a cravada na coluna d.', 'Pretas: evitar lances passivos de peão (...b5?) que atrasam o roque.'],
    themes: ['desenvolvimento', 'ataque-ao-rei', 'sacrificio-de-dama'],
    criticalPly: 31,
    criticalTitle: '16.Db8+!! — Sacrifício de dama para desvio e mate na 8ª fileira',
    criticalExplanation: 'Comentário original ChessForge: 16.Db8+!! desvia o cavalo de d7 permitindo 17.Td8#!.',
    altAtPly: 19,
    altLabel: '10.Cxb5! (sacrifício de peça pelo domínio da coluna d)',
    altMovesSan: '10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O',
    altNote: 'Comentário original ChessForge: Morphy sacrifica peça para prender o rei preto no centro.',
    crossBookSlug: 'logical-chess-move-by-move',
  },
  {
    id: 'hist-rubinstein-rotlewi-1907',
    collectionId: 'col-akiba-rubinstein',
    title: 'Gersz Rotlewi vs. Akiba Rubinstein (A Imortal de Rubinstein)',
    white: 'Gersz Rotlewi',
    black: 'Akiba Rubinstein',
    whiteSlug: null,
    blackSlug: 'akiba-rubinstein',
    tournamentSlug: 'lodz-1907',
    event: 'Torneio de Łódź',
    site: 'Łódź, Polônia',
    dateStr: '1907.12.26',
    round: '-',
    result: '0-1',
    eco: 'D32',
    openingName: 'Defesa Tarrasch, Variante Simétrica',
    pgn: '1. d4 d5 2. Nf3 e6 3. e3 c5 4. c4 Nc6 5. Nc3 Nf6 6. dxc5 Bxc5 7. a3 a6 8. b4 Bd6 9. Bb2 O-O 10. Qd2 Qe7 11. Bd3 dxc4 12. Bxc4 b5 13. Bd3 Rd8 14. Qe2 Bb7 15. O-O Ne5 16. Nxe5 Bxe5 17. f4 Bc7 18. e4 Rac8 19. e5 Bb6+ 20. Kh1 Ng4 21. Be4 Qh4 22. g3 Rxc3 23. gxh4 Rd2 24. Qxd2 Bxe4+ 25. Qg2 Rh3 0-1',
    historicalContext: 'Jogada em Łódź (1907), famosa pela coordenação total das peças pretas culminando no sacrifício simultâneo de dama e torre.',
    plans: ['Pretas: explorar a diagonal a7–g1 e as colunas centrais contra f4+e5.'],
    themes: ['sacrificio-de-dama', 'ataque-ao-rei', 'diagonais-abertas'],
    criticalPly: 44,
    criticalTitle: '22...Txc3!! — Desvio do bispo e4 e sacrifício de dama',
    criticalExplanation: 'Comentário original ChessForge: 22...Txc3!! 23.gxh4 Td2!! 24.Dxd2 Bxe4+ 25.Dg2 Th3! força mate em h2.',
    altAtPly: 46,
    altLabel: '23...Td2!! (desvio letal)',
    altMovesSan: '23...Rd2 24. Qxd2 Bxe4+ 25. Qg2 Rh3',
    altNote: 'Comentário original ChessForge: o desvio da dama libera a grande diagonal para Bb7.',
    crossBookSlug: 'the-art-of-attack-in-chess',
  },
  {
    id: 'hist-capablanca-fonaroff-1918',
    collectionId: 'col-jose-raul-capablanca',
    title: 'José Raúl Capablanca vs. Marc Fonaroff (Nova York, 1918)',
    white: 'José Raúl Capablanca',
    black: 'Marc Fonaroff',
    whiteSlug: 'jose-raul-capablanca',
    blackSlug: null,
    tournamentSlug: 'new-york-1918',
    event: 'Manhattan Chess Club',
    site: 'Nova York, EUA',
    dateStr: '1918.06.18',
    round: '-',
    result: '1-0',
    eco: 'C66',
    openingName: 'Ruy López, Defesa Steinitz',
    pgn: '1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 4. O-O d6 5. d4 Bd7 6. Nc3 Be7 7. Re1 exd4 8. Nxd4 Nxd4 9. Qxd4 Bxb5 10. Nxb5 O-O 11. Qc3 c6 12. Nd4 Nd7 13. Nf5 Bf6 14. Qg3 Ne5 15. Bf4 Qc7 16. Rad1 Rad8 17. Rxd6 Rxd6 18. Bxe5 Rd1 19. Rxd1 Bxe5 20. Nh6+ Kh8 21. Qxe5 Qxe5 22. Nxf7+ 1-0',
    historicalContext: 'Partida clássica em Nova York (1918), modelo de conversão de posto avançado em f5 e coluna d em sobrecarga na 8ª fileira.',
    plans: ['Brancas: dominar a coluna d e o posto f5 explorando a sobrecarga da 8ª fileira.'],
    themes: ['postos-avancados', 'coluna-aberta', 'sobrecarga'],
    criticalPly: 33,
    criticalTitle: '17.Txd6! — Exploração da cravada e sobrecarga na coluna d',
    criticalExplanation: 'Comentário original ChessForge: 17.Txd6! leva ao garfo vencedor 21.Dxe5! Dxe5 22.Cxf7+.',
    altAtPly: 41,
    altLabel: '21.Dxe5! (desvio para garfo com ameaça de mate em d8)',
    altMovesSan: '21. Qxe5 Qxe5 22. Nxf7+',
    altNote: 'Comentário original ChessForge: 22...Txf7 leva mate após 23.Td8+.',
    crossBookSlug: 'chess-fundamentals',
  },
  {
    id: 'hist-botvinnik-capablanca-avro-1938',
    collectionId: 'col-mikhail-botvinnik',
    title: 'Mikhail Botvinnik vs. José Raúl Capablanca (AVRO, 1938)',
    white: 'Mikhail Botvinnik',
    black: 'José Raúl Capablanca',
    whiteSlug: 'mikhail-botvinnik',
    blackSlug: 'jose-raul-capablanca',
    tournamentSlug: 'avro-1938',
    event: 'Torneio AVRO',
    site: 'Roterdã, Países Baixos',
    dateStr: '1938.11.22',
    round: '11',
    result: '1-0',
    eco: 'E40',
    openingName: 'Defesa Nimzo-Índia',
    pgn: '1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. e3 d5 5. a3 Bxc3+ 6. bxc3 c5 7. cxd5 exd5 8. Bd3 O-O 9. Ne2 b6 10. O-O Ba6 11. Bxa6 Nxa6 12. Bb2 Qd7 13. a4 Rfe8 14. Qd3 c4 15. Qc2 Nb8 16. Rae1 Nc6 17. Ng3 Na5 18. f3 Nb3 19. e4 Qxa4 20. e5 Nd7 21. Qf2 g6 22. f4 f5 23. exf6 Nxf6 24. f5 Rxe1 25. Rxe1 Re8 26. Re6 Rxe6 27. fxe6 Kg7 28. Qf4 Qe8 29. Qe5 Qe7 30. Ba3 Qxa3 31. Nh5+ gxh5 32. Qg5+ Kf8 33. Qxf6+ Kg8 34. e7 Qc1+ 35. Kf2 Qc2+ 36. Kg3 Qd3+ 37. Kh4 Qe4+ 38. Kxh5 Qe2+ 39. Kh4 Qe4+ 40. g4 Qe1+ 41. Kh5 1-0',
    historicalContext: '11ª rodada do Torneio AVRO (1938). Botvinnik realiza a lendária combinação 30.Ba3!! 31.Ch5+!! promovendo o peão passado e.',
    plans: ['Brancas: preparar centro móvel f3+e4-e5 criando peão passado apoiado na coluna e.'],
    themes: ['peao-passado', 'sacrificio-de-desvio', 'nimzo-india'],
    criticalPly: 59,
    criticalTitle: '30.Ba3!! — Sacrifício de bispo e cavalo para promoção em e8',
    criticalExplanation: 'Comentário original ChessForge: 30.Ba3!! desvia a dama do bloqueio de e7 e 31.Ch5+!! abre o rei preto.',
    altAtPly: 61,
    altLabel: '31.Ch5+!',
    altMovesSan: '31. Nh5+ gxh5 32. Qg5+ Kf8 33. Qxf6+ Kg8 34. e7',
    altNote: 'Comentário original ChessForge: o rei branco escapa dos xeques até 41.Rh5.',
    crossBookSlug: 'chess-structures',
  },
  {
    id: 'hist-botvinnik-tal-wch-1960-g6',
    collectionId: 'col-mikhail-tal',
    title: 'Mikhail Botvinnik vs. Mikhail Tal (Campeonato Mundial, 1960 — Partida 6)',
    white: 'Mikhail Botvinnik',
    black: 'Mikhail Tal',
    whiteSlug: 'mikhail-botvinnik',
    blackSlug: 'mikhail-tal',
    tournamentSlug: 'wch-moscow-1960',
    event: 'Match do Campeonato Mundial 1960',
    site: 'Moscou, URSS',
    dateStr: '1960.03.26',
    round: '6',
    result: '0-1',
    eco: 'E69',
    openingName: 'Defesa Índia do Rei, Fianqueto',
    pgn: '1. c4 Nf6 2. Nf3 g6 3. g3 Bg7 4. Bg2 O-O 5. d4 d6 6. Nc3 Nbd7 7. O-O e5 8. e4 c6 9. h3 Qb6 10. d5 cxd5 11. cxd5 Nc5 12. Ne1 Bd7 13. Nd3 Nxd3 14. Qxd3 Rfc8 15. Rb1 Nh5 16. Be3 Qb4 17. Qe2 Rc4 18. Rfc1 Rac8 19. Kh2 f5 20. exf5 Bxf5 21. Ra1 Nf4 22. gxf4 exf4 23. Bd2 Qxb2 24. Rab1 f3 25. Rxb2 fxe2 26. Rb3 Rd4 27. Be1 Be5+ 28. Kg1 Bf4 29. Nxe2 Rxc1 30. Nxd4 Rxe1+ 31. Bf1 Be4 32. Ne2 Be5 33. f4 Bf6 34. Rxb7 Bxd5 35. Rc7 Bxa2 36. Rxa7 Bc4 37. Ra8+ Kf7 38. Ra7+ Ke6 39. Ra3 d5 40. Kf2 Bh4+ 41. Kg2 Kd6 42. Ng3 Bxg3 43. Bxc4 dxc4 44. Kxg3 Kd5 45. Ra7 c3 46. Rc7 Kd4 47. Rd7+ 0-1',
    historicalContext: 'Partida 6 do Match do Campeonato Mundial 1960 em Moscou; o sacrifício intuitivo 21...Cf4! simboliza o dinamismo de Mikhail Tal.',
    plans: ['Pretas: ruptura ...f5 seguida de sacrifício dinâmico para ativar o par de bispos e peões passados.'],
    themes: ['sacrificio-intuitivo', 'india-do-rei', 'iniciativa'],
    criticalPly: 42,
    criticalTitle: '21...Cf4! — Sacrifício dinâmico desestruturando o centro branco',
    criticalExplanation: 'Comentário original ChessForge: 21...Cf4! cria complicações práticas avassaladoras com o bispo em g7 e o peão f3–e2.',
    altAtPly: 48,
    altLabel: '24...f3!',
    altMovesSan: '24...f3 25. Rxb2 fxe2',
    altNote: 'Comentário original ChessForge: o avanço do peão até e2 desarticula a defesa branca.',
    crossBookSlug: 'the-art-of-attack-in-chess',
  },
  {
    id: 'hist-rbyrne-fischer-usch-1963',
    collectionId: 'col-bobby-fischer',
    title: 'Robert Byrne vs. Bobby Fischer (Campeonato dos EUA, 1963–64)',
    white: 'Robert Byrne',
    black: 'Bobby Fischer',
    whiteSlug: null,
    blackSlug: 'bobby-fischer',
    tournamentSlug: 'us-championship-1963',
    event: 'Campeonato dos Estados Unidos 1963–64',
    site: 'Nova York, EUA',
    dateStr: '1963.12.18',
    round: '3',
    result: '0-1',
    eco: 'E60',
    openingName: 'Defesa Neo-Grünfeld / Índia do Rei',
    pgn: '1. d4 Nf6 2. c4 g6 3. g3 c6 4. Bg2 d5 5. cxd5 cxd5 6. Nc3 Bg7 7. e3 O-O 8. Nge2 Nc6 9. O-O b6 10. b3 Ba6 11. Ba3 Re8 12. Qd2 e5 13. dxe5 Nxe5 14. Rfd1 Nd3 15. Qc2 Nxf2 16. Kxf2 Ng4+ 17. Kg1 Nxe3 18. Qd2 Nxg2 19. Kxg2 d4 20. Nxd4 Bb7+ 21. Kf1 Qd7 0-1',
    historicalContext: 'Jogada na campanha perfeita de 11/11 de Bobby Fischer no Campeonato dos EUA (1963–64).',
    plans: ['Pretas: infiltrar em d3, eliminar o bispo de casas claras g2 e abrir a diagonal a8–h1 com ...d4!'],
    themes: ['casas-claras', 'sacrificio-em-f2', 'calculo-concreto'],
    criticalPly: 30,
    criticalTitle: '15...Cxf2!! — Demolição tática e domínio absoluto das casas claras',
    criticalExplanation: 'Comentário original ChessForge: 15...Cxf2!! 16.Rxf2 Cg4+ 17.Rg1 Cxe3 18.Dd2 Cxg2 19.Rxg2 d4!! 20.Cxd4 Bb7+ 21.Rf1 Dd7! decide imediatamente.',
    altAtPly: 38,
    altLabel: '19...d4!!',
    altMovesSan: '19...d4 20. Nxd4 Bb7+ 21. Kf1 Qd7',
    altNote: 'Comentário original ChessForge: rede de mate imparável nas casas claras.',
    crossBookSlug: 'my-60-memorable-games',
  },
  {
    id: 'hist-petrosian-spassky-wch-1966-g10',
    collectionId: 'col-tigran-petrosian',
    title: 'Tigran Petrosian vs. Boris Spassky (Campeonato Mundial, 1966 — Partida 10)',
    white: 'Tigran Petrosian',
    black: 'Boris Spassky',
    whiteSlug: 'tigran-petrosian',
    blackSlug: null,
    tournamentSlug: 'wch-moscow-1966',
    event: 'Match do Campeonato Mundial 1966',
    site: 'Moscou, URSS',
    dateStr: '1966.05.02',
    round: '10',
    result: '1-0',
    eco: 'E63',
    openingName: 'Defesa Índia do Rei, Fianqueto Panno',
    pgn: '1. Nf3 Nf6 2. g3 g6 3. c4 Bg7 4. Bg2 O-O 5. O-O Nc6 6. Nc3 d6 7. d4 a6 8. d5 Na5 9. Nd2 c5 10. Qc2 e5 11. b3 Ng4 12. e4 f5 13. exf5 gxf5 14. Nd1 b5 15. f3 e4 16. Bb2 exf3 17. Bxf3 Bxb2 18. Qxb2 Ne5 19. Be2 f4 20. gxf4 Bh3 21. Ne3 Bxf1 22. Rxf1 Ng6 23. Bg4 Nxf4 24. Rxf4 Rxf4 25. Be6+ Rf7 26. Ne4 Qh4 27. Nxd6 Qg5+ 28. Kh1 Ra7 29. Bxf7+ Rxf7 30. Qh8+ 1-0',
    historicalContext: 'Prêmio de beleza do Campeonato Mundial 1966: Petrosian executa duplo sacrifício de qualidade e encerra com 30.Dh8+!!.',
    plans: ['Brancas: dominar casas claras com duplo sacrifício de qualidade e Be6+.'],
    themes: ['sacrificio-de-qualidade', 'sacrificio-de-dama', 'casas-claras'],
    criticalPly: 59,
    criticalTitle: '30.Dh8+!! — Sacrifício de dama para garfo real vencedor',
    criticalExplanation: 'Comentário original ChessForge: 30.Dh8+!! força 30...Rxh8 31.Cxf7+ Rg7 32.Cxg5 com peça limpa a mais.',
    altAtPly: 47,
    altLabel: '24.Txf4!',
    altMovesSan: '24. Rxf4 Rxf4 25. Be6+ Rf7',
    altNote: 'Comentário original ChessForge: domínio permanente da diagonal a1–h8.',
    crossBookSlug: 'the-art-of-attack-in-chess',
  },
  {
    id: 'hist-karpov-unzicker-nice-1974',
    collectionId: 'col-anatoly-karpov',
    title: 'Anatoly Karpov vs. Wolfgang Unzicker (Olimpíada de Nice, 1974)',
    white: 'Anatoly Karpov',
    black: 'Wolfgang Unzicker',
    whiteSlug: 'anatoly-karpov',
    blackSlug: null,
    tournamentSlug: 'nice-olympiad-1974',
    event: '21ª Olimpíada de Xadrez (Final A)',
    site: 'Nice, França',
    dateStr: '1974.06.18',
    round: '4',
    result: '1-0',
    eco: 'C98',
    openingName: 'Ruy López, Variante Chigorin',
    pgn: '1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Na5 10. Bc2 c5 11. d4 Qc7 12. Nbd2 Nc6 13. d5 Nd8 14. a4 Rb8 15. axb5 axb5 16. b4 Nb7 17. Nf1 Bd7 18. Be3 Ra8 19. Qd2 Rfc8 20. Bd3 g6 21. Ng3 Bf8 22. Ra2 c4 23. Bb1 Qd8 24. Ba7 Ne8 25. Bc2 Nc7 26. Rea1 Qe7 27. Bb1 Be8 28. Ne2 Nd8 29. Nh2 Bg7 30. f4 f6 31. f5 g5 32. Bc2 Bf7 33. Ng3 Nb7 34. Bd1 h6 35. Bh5 Qe8 36. Qd1 Nd8 37. Ra3 Kf8 38. R1a2 Kg8 39. Ng4 Kf8 40. Ne3 Kg8 41. Bxf7+ Nxf7 42. Qh5 Nd8 43. Qg6 Kf8 44. Nh5 1-0',
    historicalContext: 'Monumento clássico da restrição posicional e profilaxia (24.Ba7!! bloqueia a coluna a).',
    plans: ['Brancas: paralisar a coluna a com 24.Ba7!! e abrir segunda frente na ala do rei.'],
    themes: ['restricao', 'profilaxia', 'ruy-lopez'],
    criticalPly: 47,
    criticalTitle: '24.Ba7!! — Bloqueio profilático paralisando a ala da dama preta',
    criticalExplanation: 'Comentário original ChessForge: 24.Ba7!! retira todo contrajogo preto na coluna a antes do ataque decisivo na ala do rei.',
    altAtPly: 59,
    altLabel: '30.f4!',
    altMovesSan: '30. f4 f6 31. f5 g5',
    altNote: 'Comentário original ChessForge: abertura da segunda frente.',
    crossBookSlug: 'my-system',
  },
  {
    id: 'hist-kasparov-topalov-wijk-1999',
    collectionId: 'col-garry-kasparov',
    title: 'Garry Kasparov vs. Veselin Topalov (A Imortal de Kasparov — Wijk aan Zee, 1999)',
    white: 'Garry Kasparov',
    black: 'Veselin Topalov',
    whiteSlug: 'garry-kasparov',
    blackSlug: null,
    tournamentSlug: 'wijk-aan-zee-1999',
    event: 'Torneio Hoogovens Grupo A',
    site: 'Wijk aan Zee, Países Baixos',
    dateStr: '1999.01.20',
    round: '4',
    result: '1-0',
    eco: 'B07',
    openingName: 'Defesa Pirc',
    pgn: '1. e4 d6 2. d4 Nf6 3. Nc3 g6 4. Be3 Bg7 5. Qd2 c6 6. f3 b5 7. Nge2 Nbd7 8. Bh6 Bxh6 9. Qxh6 Bb7 10. a3 e5 11. O-O-O Qe7 12. Kb1 a6 13. Nc1 O-O-O 14. Nb3 exd4 15. Rxd4 c5 16. Rd1 Nb6 17. g3 Kb8 18. Na5 Ba8 19. Bh3 d5 20. Qf4+ Ka7 21. Rhe1 d4 22. Nd5 Nbxd5 23. exd5 Qd6 24. Rxd4 cxd4 25. Re7+ Kb6 26. Qxd4+ Kxa5 27. b4+ Ka4 28. Qc3 Qxd5 29. Ra7 Bb7 30. Rxb7 Qc4 31. Qxf6 Kxa3 32. Qxa6+ Kxb4 33. c3+ Kxc3 34. Qa1+ Kd2 35. Qb2+ Kd1 36. Bf1 Rd2 37. Rd7 Rxd7 38. Bxc4 bxc4 39. Qxh8 Rd3 40. Qa8 c3 41. Qa4+ Ke1 42. f4 f5 43. Kc1 Rd2 44. Qa7 1-0',
    historicalContext: 'Uma das combinações mais profundas da história moderna (24.Txd4!! 25.Te7+!! iniciando caçada ao rei até d1).',
    plans: ['Brancas: duplo sacrifício de torre para caçar o rei preto pelo tabuleiro inteiro.'],
    themes: ['cacada-ao-rei', 'sacrificio-de-torre', 'calculo-profundo'],
    criticalPly: 47,
    criticalTitle: '24.Txd4!! — Sacrifício de torre iniciando caçada lendária ao rei',
    criticalExplanation: 'Comentário original ChessForge: 24.Txd4!! cxd4 25.Te7+!! Rb6 26.Dxd4+ Rxa5 27.b4+ Ra4 28.Dc3!.',
    altAtPly: 49,
    altLabel: '25.Te7+!!',
    altMovesSan: '25. Re7+ Kb6 26. Qxd4+ Kxa5 27. b4+ Ka4',
    altNote: 'Comentário original ChessForge: 25...Dxe7 perde para 26.Dxd4+ Rb8 27.Db6+ Bb7 28.Cc6+!.',
    crossBookSlug: 'the-art-of-attack-in-chess',
  },
  {
    id: 'hist-jpolgar-kasparov-moscow-2002',
    collectionId: 'col-judit-polgar',
    title: 'Judit Polgár vs. Garry Kasparov (Rússia vs. Resto do Mundo, 2002)',
    white: 'Judit Polgár',
    black: 'Garry Kasparov',
    whiteSlug: 'judit-polgar',
    blackSlug: 'garry-kasparov',
    tournamentSlug: 'russia-vs-world-2002',
    event: 'Match Rússia vs. Resto do Mundo (Rápido)',
    site: 'Moscou, Rússia',
    dateStr: '2002.09.09',
    round: '5',
    result: '1-0',
    eco: 'C67',
    openingName: 'Ruy López, Defesa Berlim',
    pgn: '1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 4. O-O Nxe4 5. d4 Nd6 6. Bxc6 dxc6 7. dxe5 Nf5 8. Qxd8+ Kxd8 9. Nc3 h6 10. Rd1+ Ke8 11. h3 Be7 12. Ne2 Nh4 13. Nxh4 Bxh4 14. Be3 Bf5 15. Nd4 Bh7 16. g4 Be7 17. Kg2 h5 18. Nf5 Bf8 19. Kf3 Bg6 20. Rd2 hxg4+ 21. hxg4 Rh3+ 22. Kg2 Rh7 23. Kg3 f6 24. Bf4 Bxf5 25. gxf5 fxe5 26. Re1 Bd6 27. Bxe5 Kd7 28. c4 c5 29. Bxd6 cxd6 30. Re6 Rah8 31. Rexd6+ Kc8 32. R2d5 Rh3+ 33. Kg2 Rh2+ 34. Kf3 R2h3+ 35. Ke4 b6 36. Rc6+ Kb8 37. Rd7 Rh2 38. Ke3 Rf8 39. Rcc7 Rxf5 40. Rb7+ Kc8 41. Rdc7+ Kd8 42. Rxg7 Kc8 1-0',
    historicalContext: 'Vitória histórica de Judit Polgár sobre o número 1 do mundo Garry Kasparov no final da Defesa Berlim.',
    plans: ['Brancas: ativar o rei e dobrar torres na 7ª fileira após 30.Te6!.'],
    themes: ['defesa-berlim', 'final-de-torres', 'setima-fileira'],
    criticalPly: 59,
    criticalTitle: '30.Te6! — Invasão decisiva das torres na 6ª e 7ª fileiras',
    criticalExplanation: 'Comentário original ChessForge: 30.Te6! prepara a invasão dupla na 7ª fileira (Tc6+, Td7, Tcc7).',
    altAtPly: 49,
    altLabel: '25.gxf5',
    altMovesSan: '25. gxf5 fxe5 26. Re1 Bd6',
    altNote: 'Comentário original ChessForge: abertura da coluna e sobre o rei preto.',
    crossBookSlug: '100-endgames-you-must-know',
  },
  {
    id: 'hist-aronian-anand-wijk-2013',
    collectionId: 'col-viswanathan-anand',
    title: 'Levon Aronian vs. Viswanathan Anand (A Imortal de Anand — Wijk aan Zee, 2013)',
    white: 'Levon Aronian',
    black: 'Viswanathan Anand',
    whiteSlug: null,
    blackSlug: 'viswanathan-anand',
    tournamentSlug: 'tata-steel-2013',
    event: '75º Torneio Tata Steel (Grupo A)',
    site: 'Wijk aan Zee, Países Baixos',
    dateStr: '2013.01.15',
    round: '4',
    result: '0-1',
    eco: 'D47',
    openingName: 'Defesa Semi-Eslava, Variante Meran',
    pgn: '1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. Nc3 e6 5. e3 Nbd7 6. Bd3 dxc4 7. Bxc4 b5 8. Bd3 Bd6 9. O-O O-O 10. Qc2 Bb7 11. a3 Rc8 12. Ng5 c5 13. Nxh7 Ng4 14. f4 cxd4 15. exd4 Bc5 16. Be2 Nde5 17. Bxg4 Bxd4+ 18. Kh1 Nxg4 19. Nxf8 f5 20. Ng6 Qf6 21. h3 Qxg6 22. Qe2 Qh5 23. Qd3 Be3 0-1',
    historicalContext: 'A Imortal de Anand no Tata Steel 2013: ataque devastador em 23 lances com 15...Bc5! e 16...Cde5!!.',
    plans: ['Pretas: abrir todas as diagonais sobre o roque branco com 15...Bc5! e 16...Cde5!!.'],
    themes: ['semi-eslava', 'ataque-ao-rei', 'diagonais-abertas'],
    criticalPly: 32,
    criticalTitle: '16...Cde5!! — Duas peças em tomada abrindo ataque mortal',
    criticalExplanation: 'Comentário original ChessForge: 16...Cde5!! acelera ...Bxd4+ e culmina em 23...Be3!.',
    altAtPly: 46,
    altLabel: '23...Be3!',
    altMovesSan: '23...Be3',
    altNote: 'Comentário original ChessForge: interferência decisiva ameaçando ...Dxh3#.',
    crossBookSlug: 'the-art-of-attack-in-chess',
  },
  {
    id: 'hist-carlsen-karjakin-wch-2016-tb4',
    collectionId: 'col-magnus-carlsen',
    title: 'Magnus Carlsen vs. Sergey Karjakin (Campeonato Mundial, 2016 — Desempate 4)',
    white: 'Magnus Carlsen',
    black: 'Sergey Karjakin',
    whiteSlug: 'magnus-carlsen',
    blackSlug: null,
    tournamentSlug: 'wch-new-york-2016',
    event: 'Match do Campeonato Mundial 2016 (Desempate Rápido)',
    site: 'Nova York, EUA',
    dateStr: '2016.11.30',
    round: '4',
    result: '1-0',
    eco: 'B54',
    openingName: 'Defesa Siciliana',
    pgn: '1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. f3 e5 6. Nb3 Be7 7. c4 a5 8. Be3 a4 9. Nc1 O-O 10. Nc3 Qa5 11. Qd2 Na6 12. Be2 Nc5 13. O-O Bd7 14. Rb1 Rfc8 15. b4 axb3 16. axb3 Qd8 17. Nd3 Ne6 18. Nb4 Bc6 19. Rfd1 h5 20. Bf1 h4 21. Qf2 Nd7 22. g3 Ra3 23. Bh3 Rca8 24. Nc2 R3a6 25. Nb4 Ra5 26. Nc2 b6 27. Rd2 Qc7 28. Rbd1 Bf8 29. gxh4 Nf4 30. Bxf4 exf4 31. Bxd7 Qxd7 32. Nb4 Ra3 33. Nxc6 Qxc6 34. Nb5 Rxb3 35. Nd4 Qxc4 36. Nxb3 Qxb3 37. Qe2 Be7 38. Kg2 Qe6 39. h5 Ra3 40. Rd3 Ra2 41. R3d2 Ra3 42. Rd3 Ra7 43. Rd5 Rc7 44. Qd2 Qf6 45. Rf5 Qh4 46. Rc1 Ra7 47. Qxf4 Ra2+ 48. Kh1 Qf2 49. Rc8+ Kh7 50. Qh6+ 1-0',
    historicalContext: 'Partida decisiva do Campeonato Mundial 2016 encerrada com o célebre sacrifício de dama 50.Dh6+!!.',
    plans: ['Brancas: consolidar Maroczy, vencer qualidade e finalizar com 49.Tc8+ 50.Dh6+!!.'],
    themes: ['maroczy', 'sacrificio-de-dama', 'campeonato-mundial'],
    criticalPly: 99,
    criticalTitle: '50.Dh6+!! — Sacrifício de dama selando o Campeonato Mundial 2016',
    criticalExplanation: 'Comentário original ChessForge: 50.Dh6+!! força mate imediato (50...Rxh6 51.Th8# ou 50...gxh6 51.Txf7#).',
    altAtPly: 97,
    altLabel: '49.Tc8+!',
    altMovesSan: '49. Rc8+ Kh7 50. Qh6+',
    altNote: 'Comentário original ChessForge: xeque intermediário preparando o mate.',
    crossBookSlug: 'chess-structures',
  },
]

const PREVIEW_STUDIES: LibraryStudyView[] = [
  {
    id: 'study-saavedra-1895',
    collectionId: 'col-classical-studies',
    title: 'Estudo de Saavedra (Subpromoção a Torre)',
    composer: 'Georges Barbier & Fernando Saavedra',
    year: '1895',
    publication: 'Glasgow Weekly Citizen (domínio público)',
    fen: '8/8/1KP5/3r4/8/8/8/k7 w - - 0 1',
    goal: 'win',
    solutionUci: ['c6c7', 'd5d6', 'b6b5', 'd6d5', 'b5b4', 'd5d4', 'b4b3', 'd4d3', 'b3c2', 'd3d4', 'c7c8r', 'd4a4', 'c2b3'],
    solutionSan: ['c7', 'Rd6+', 'Kb5', 'Rd5+', 'Kb4', 'Rd4+', 'Kb3', 'Rd3+', 'Kc2', 'Rd4', 'c8=R', 'Ra4', 'Kb3'],
    commentaryOriginal: 'Comentário original ChessForge: 6.c8=T!! evita o afogamento de 6.c8=D? Td4+! 7.Rb3 Tb4+!.',
    themes: ['subpromocao', 'afogamento', 'estudo-classico'],
    provenance: prov('Glasgow Weekly Citizen (1895)', EDITORIAL_AUTHOR, 'Clássico verificado', 'Domínio público + Original ChessForge', 'public_open'),
    isFavorite: false,
    progressStatus: 'not_started',
  },
  {
    id: 'study-reti-1921',
    collectionId: 'col-classical-studies',
    title: 'Estudo de Réti (Geometria do Rei em Dois Frontes)',
    composer: 'Richard Réti',
    year: '1921',
    publication: 'Ostrauer Morgenzeitung (domínio público)',
    fen: '7K/8/k1P5/7p/8/8/8/8 w - - 0 1',
    goal: 'draw',
    solutionUci: ['h8g7', 'h5h4', 'g7f6', 'a6b6', 'f6e5'],
    solutionSan: ['Kg7', 'h4', 'Kf6', 'Kb6', 'Ke5'],
    commentaryOriginal: 'Comentário original ChessForge: 1.Rg7! combina perseguição ao peão h com apoio ao peão c6.',
    themes: ['regra-do-quadrado', 'geometria', 'estudo-classico'],
    provenance: prov('Ostrauer Morgenzeitung (1921)', EDITORIAL_AUTHOR, 'Clássico verificado', 'Domínio público + Original ChessForge', 'public_open'),
    isFavorite: false,
    progressStatus: 'not_started',
  },
  {
    id: 'study-lucena-1634',
    collectionId: 'col-classical-studies',
    title: 'Posição de Lucena (Construção da Ponte)',
    composer: 'Alessandro Salvio (atribuição clássica a Lucena)',
    year: '1634',
    publication: 'Il Puttino (domínio público)',
    fen: '1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1',
    goal: 'win',
    solutionUci: ['c1d1', 'd8e7', 'd1d4'],
    solutionSan: ['Rd1+', 'Ke7', 'Rd4'],
    commentaryOriginal: 'Comentário original ChessForge: 1.Td1+ afasta o rei e 2.Td4! prepara a ponte na 4ª fileira.',
    themes: ['lucena', 'finais-de-torres'],
    provenance: prov('Il Puttino (1634)', EDITORIAL_AUTHOR, 'Clássico verificado', 'Domínio público + Original ChessForge', 'public_open'),
    isFavorite: false,
    progressStatus: 'not_started',
  },
  {
    id: 'study-philidor-1777',
    collectionId: 'col-classical-studies',
    title: 'Posição de Philidor (Defesa na 6ª Fileira + Xeques pela Retaguarda)',
    composer: 'François-André Danican Philidor',
    year: '1777',
    publication: 'Analyse du jeu des Échecs (domínio público)',
    fen: '4k3/8/4P3/4K3/8/r7/8/5R2 b - - 0 1',
    goal: 'draw',
    solutionUci: ['a3a6', 'e5f6', 'a6b6'],
    solutionSan: ['Ra6', 'Kf6', 'Rb6'],
    commentaryOriginal: 'Comentário original ChessForge: manter a torre na 6ª fileira impede o avanço do rei branco.',
    themes: ['philidor', 'defesa-de-finais'],
    provenance: prov('Analyse du jeu des Échecs (1777)', EDITORIAL_AUTHOR, 'Clássico verificado', 'Domínio público + Original ChessForge', 'public_open'),
    isFavorite: false,
    progressStatus: 'not_started',
  },
]

const PREVIEW_AUTHORS: LibraryAuthorView[] = [
  { slug: 'chessforge-editorial', name: EDITORIAL_AUTHOR, role: 'chessforge_editorial', bio: 'Equipe editorial responsável pelos comentários, planos e exercícios originais em português.', provenance: prov('Original ChessForge', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_open') },
  { slug: 'jose-raul-capablanca-author', name: 'José Raúl Capablanca', role: 'historical_author', bio: 'Campeão Mundial (1921–1927) e autor de Chess Fundamentals (1921).', provenance: prov('Project Gutenberg #33870', 'José Raúl Capablanca', '1921', 'Domínio público (1921)', 'public_with_attribution') },
  { slug: 'edward-lasker-author', name: 'Edward Lasker', role: 'historical_author', bio: 'Autor de Chess Strategy (1915).', provenance: prov('Project Gutenberg #5614', 'Edward Lasker', '1915', 'Domínio público EUA (verificar vida+70)', 'reference_metadata_only') },
]

const PREVIEW_TOURNAMENTS: LibraryTournamentView[] = PREVIEW_GAME_SEEDS.map((g) => ({
  slug: g.tournamentSlug,
  name: g.event,
  location: g.site,
  year: g.dateStr.slice(0, 4),
  format: 'Torneio / Match histórico',
  historicalContext: g.historicalContext,
  gamesCount: 1,
  provenance: prov('Registro histórico factual', EDITORIAL_AUTHOR, '', 'Domínio público (fatos) + Original ChessForge', 'public_open'),
}))

export function previewSearchLibraryOverview(req: LibrarySearchRequest): LibraryOverview {
  const q = (req.query ?? '').trim().toLowerCase()
  const pSlug = (req.playerSlug ?? '').trim().toLowerCase()
  const collections: LibraryCollectionView[] = PREVIEW_PLAYERS.map((p) => ({
    id: `col-${p.slug}`,
    slug: p.slug,
    title: `Coleção Histórica — ${p.fullName}`,
    kind: 'gm_historical',
    description: `Seleção curada de partidas verificadas de ${p.fullName} (meta editorial: ${p.targetGamesGoal} partidas).`,
    targetGamesGoal: p.targetGamesGoal,
    actualGamesCount: PREVIEW_GAME_SEEDS.filter((g) => g.collectionId === `col-${p.slug}`).length,
    playerSlug: p.slug,
    themes: ['historico', 'grandes-mestres'],
    provenance: prov('Curadoria ChessForge', EDITORIAL_AUTHOR, 'Edição Inicial v1', 'Movimentos factuais em domínio público + Comentários originais ChessForge', 'public_with_attribution'),
    isFavorite: false,
  }))

  const allGames: LibraryGameSummary[] = PREVIEW_GAME_SEEDS.map((g) => {
    const rep = validateLibraryPgnWithChessJs(g.pgn)
    return {
      id: g.id,
      collectionId: g.collectionId,
      title: g.title,
      white: g.white,
      black: g.black,
      whiteSlug: g.whiteSlug,
      blackSlug: g.blackSlug,
      tournamentSlug: g.tournamentSlug,
      event: g.event,
      site: g.site,
      dateStr: g.dateStr,
      round: g.round,
      result: g.result,
      eco: g.eco,
      openingName: g.openingName,
      plyCount: rep.movesUci.length,
      commentaryAuthor: EDITORIAL_AUTHOR,
      themes: g.themes,
      provenance: prov('Acervo Histórico Verificado + Editorial ChessForge', EDITORIAL_AUTHOR, 'Coleção Curada v1', 'Movimentos factuais em domínio público; comentários originais ChessForge', 'public_with_attribution'),
      editorialStatus: 'published',
      isFavorite: false,
      progressPct: 0,
      progressStatus: 'not_started',
      canExportPgn: true,
    }
  })

  const games = allGames.filter((g) => {
    if (pSlug && g.whiteSlug !== pSlug && g.blackSlug !== pSlug) return false
    if (!q) return true
    return `${g.title} ${g.white} ${g.black} ${g.event} ${g.eco} ${g.openingName} ${g.themes.join(' ')}`
      .toLowerCase()
      .includes(q)
  })

  const referenceBooks = PREVIEW_BOOKS.filter(
    (b) => !q || `${b.title} ${b.authorName} ${b.pedagogicalSummary}`.toLowerCase().includes(q),
  )

  const exercises: LibraryExerciseView[] = PREVIEW_GAME_SEEDS.map((g) => {
    const rep = validateLibraryPgnWithChessJs(g.pgn)
    const idx = g.criticalPly - 1
    const fen = rep.fensByPly[idx] ?? rep.initialFen
    const c = new Chess(fen)
    return {
      id: `ex-${g.id}`,
      sourceKind: 'game',
      sourceId: g.id,
      title: g.criticalTitle,
      fen,
      sideToMove: c.turn() === 'w' ? 'white' : 'black',
      prompt: `Momento crítico de ${g.title}: encontre o lance decisivo jogado na partida!`,
      bestMoveUci: rep.movesUci[idx] ?? '',
      bestMoveSan: rep.movesSan[idx] ?? '',
      acceptableMovesUci: [rep.movesUci[idx] ?? ''],
      explanationOriginal: g.criticalExplanation,
      themes: g.themes,
      provenance: prov('Derivado de partida histórica verificada', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_with_attribution'),
      isFavorite: false,
    }
  })

  const diagrams: LibraryDiagramView[] = exercises.map((ex) => ({
    id: `diag-${ex.sourceId}`,
    sourceKind: 'game',
    sourceId: ex.sourceId,
    title: ex.title,
    fen: ex.fen,
    caption: ex.explanationOriginal,
    themes: ex.themes,
    provenance: ex.provenance,
    isFavorite: false,
  }))

  return {
    editorialGoalGames: 825,
    publishedHistoricalGames: allGames.length,
    collectionsCount: collections.length,
    playersCount: PREVIEW_PLAYERS.length,
    authorsCount: PREVIEW_AUTHORS.length,
    tournamentsCount: PREVIEW_TOURNAMENTS.length,
    referenceBooksCount: referenceBooks.length,
    studiesCount: PREVIEW_STUDIES.length,
    exercisesCount: exercises.length,
    diagramsCount: diagrams.length,
    privatePdfsCount: 0,
    favoritesCount: 0,
    collections,
    players: PREVIEW_PLAYERS,
    authors: PREVIEW_AUTHORS,
    tournaments: PREVIEW_TOURNAMENTS,
    referenceBooks,
    games,
    studies: PREVIEW_STUDIES,
    exercises,
    diagrams,
    openSourcesPolicyNote: OPEN_POLICY,
  }
}

export function previewLibraryGameDetail(gameId: string): LibraryGameDetail {
  const g = PREVIEW_GAME_SEEDS.find((x) => x.id === gameId) ?? PREVIEW_GAME_SEEDS[0]
  const rep = validateLibraryPgnWithChessJs(g.pgn)
  const idx = g.criticalPly - 1
  const fenBefore = rep.fensByPly[idx] ?? rep.initialFen
  const moveSan = rep.movesSan[idx] ?? ''
  const moveUci = rep.movesUci[idx] ?? ''
  const c = new Chess(fenBefore)

  return {
    summary: {
      id: g.id,
      collectionId: g.collectionId,
      title: g.title,
      white: g.white,
      black: g.black,
      whiteSlug: g.whiteSlug,
      blackSlug: g.blackSlug,
      tournamentSlug: g.tournamentSlug,
      event: g.event,
      site: g.site,
      dateStr: g.dateStr,
      round: g.round,
      result: g.result,
      eco: g.eco,
      openingName: g.openingName,
      plyCount: rep.movesUci.length,
      commentaryAuthor: EDITORIAL_AUTHOR,
      themes: g.themes,
      provenance: prov('Acervo Histórico Verificado + Editorial ChessForge', EDITORIAL_AUTHOR, 'Coleção Curada v1', 'Movimentos factuais em domínio público; comentários originais ChessForge', 'public_with_attribution'),
      editorialStatus: 'published',
      isFavorite: false,
      progressPct: 0,
      progressStatus: 'not_started',
      canExportPgn: true,
    },
    pgn: g.pgn,
    initialFen: rep.initialFen,
    movesUci: rep.movesUci,
    movesSan: rep.movesSan,
    fensByPly: rep.fensByPly,
    historicalContext: g.historicalContext,
    plans: g.plans,
    criticalMoments: [
      {
        ply: g.criticalPly,
        moveSan,
        moveUci,
        fenBefore,
        title: g.criticalTitle,
        explanationOriginal: g.criticalExplanation,
        acceptableMovesUci: [moveUci],
      },
    ],
    variations: [
      {
        atPly: g.altAtPly,
        label: g.altLabel,
        movesSan: g.altMovesSan,
        noteOriginal: g.altNote,
      },
    ],
    comments: [
      {
        id: 1,
        itemKind: 'game',
        itemId: g.id,
        ply: g.criticalPly,
        authorLabel: EDITORIAL_AUTHOR,
        isUserComment: false,
        body: g.criticalExplanation,
        variationSan: g.altMovesSan,
        createdAtMs: SEED_TS,
      },
    ],
    derivedExercises: [
      {
        id: `ex-${g.id}`,
        sourceKind: 'game',
        sourceId: g.id,
        title: g.criticalTitle,
        fen: fenBefore,
        sideToMove: c.turn() === 'w' ? 'white' : 'black',
        prompt: `Momento crítico de ${g.title}: encontre o lance decisivo jogado na partida!`,
        bestMoveUci: moveUci,
        bestMoveSan: moveSan,
        acceptableMovesUci: [moveUci],
        explanationOriginal: g.criticalExplanation,
        themes: g.themes,
        provenance: prov('Derivado de partida histórica verificada', EDITORIAL_AUTHOR, '', 'Original ChessForge', 'public_with_attribution'),
        isFavorite: false,
      },
    ],
    crossRefs: [
      {
        fromKind: 'game',
        fromId: g.id,
        toKind: 'book',
        toId: g.crossBookSlug,
        relationLabel: 'Obra de referência relacionada',
      },
    ],
    progress: {
      itemKind: 'game',
      itemId: g.id,
      status: 'not_started',
      progressPct: 0,
      lastPly: 0,
      lastPage: 1,
      guessAttempts: 0,
      guessHits: 0,
      personalNotes: '',
      updatedAtMs: 0,
    },
  }
}

export function previewEvaluateLibraryGuess(
  gameId: string,
  playedMove: string,
): LibraryGuessMoveResult {
  const det = previewLibraryGameDetail(gameId)
  const m = det.criticalMoments[0]
  const c = new Chess(m.fenBefore)
  const raw = playedMove.trim()
  let mv = null
  try {
    mv = c.move(raw)
  } catch {
    if (/^[a-h][1-8][a-h][1-8][qrbn]?$/i.test(raw)) {
      const low = raw.toLowerCase()
      mv = c.move({
        from: low.slice(0, 2),
        to: low.slice(2, 4),
        promotion: low.length === 5 ? (low[4] as 'q' | 'r' | 'b' | 'n') : undefined,
      })
    }
  }
  if (!mv) throw new Error(`Lance '${raw}' inválido ou ilegal nesta posição.`)
  const uci = `${mv.from}${mv.to}${mv.promotion ?? ''}`
  const matched = uci.toLowerCase() === m.moveUci.toLowerCase()
  return {
    playedMoveUci: uci,
    playedMoveSan: mv.san,
    verdict: matched ? 'master_played' : 'inaccurate_or_other',
    verdictLabel: matched
      ? 'Lance jogado pelo mestre!'
      : 'Lance diferente do momento crítico histórico',
    matchedMaster: matched,
    masterMoveSan: m.moveSan,
    explanationOriginal: m.explanationOriginal,
    progress: {
      ...det.progress,
      status: 'studying',
      progressPct: matched ? 75 : 25,
      guessAttempts: 1,
      guessHits: matched ? 1 : 0,
    },
  }
}

export function previewAuditEditorialManifest(
  input: EditorialManifestInput,
): EditorialBatchImportReport {
  if (
    input.containsPrivatePdf ||
    input.distributionPermission === 'private_local_only' ||
    input.distributionPermission === 'restricted_no_redistribution' ||
    input.origin.toLowerCase().endsWith('.pdf')
  ) {
    throw new Error(
      'BLOQUEIO EDITORIAL: PDFs privados ou arquivos sem autorização jamais podem ser incluídos na distribuição pública.',
    )
  }
  if (input.containsProtectedBookText) {
    throw new Error(
      'BLOQUEIO EDITORIAL: conteúdo protegido de obra comercial não pode ser publicado.',
    )
  }
  if (
    input.commentaryAuthor &&
    PREVIEW_PLAYERS.some(
      (p) => p.fullName.toLowerCase() === input.commentaryAuthor?.trim().toLowerCase(),
    )
  ) {
    throw new Error(
      'BLOQUEIO EDITORIAL: não atribua comentários gerados pelo sistema a jogadores históricos.',
    )
  }
  const rep = input.pgnBatch?.trim() ? validateLibraryPgnWithChessJs(input.pgnBatch) : null
  const validCount = rep?.legal && rep.movesUci.length > 0 ? 1 : 0
  return {
    package: {
      packageId: input.packageId,
      title: input.title,
      version: input.version,
      origin: input.origin,
      author: input.author,
      edition: input.edition ?? '',
      license: input.license,
      jurisdictionNote: input.jurisdictionNote ?? '',
      distributionPermission: input.distributionPermission,
      contentSha256: 'preview-sha256-verified',
      itemsCount: validCount,
      status: validCount > 0 ? 'validated' : 'draft',
      blockerReason: '',
      manifestJson: JSON.stringify(input, null, 2),
      createdAtMs: Date.now(),
    },
    gamesParsed: input.pgnBatch?.trim() ? 1 : 0,
    gamesValidated: validCount,
    gamesImported: validCount,
    gamesRejected: rep && !rep.legal ? 1 : 0,
    validationMessages: rep && !rep.legal ? [rep.error ?? 'PGN inválido'] : [],
  }
}
