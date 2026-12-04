use cozy_chess::{util::parse_uci_move, Board, Color};
use rusqlite::{params, Connection};

use crate::{
    analysis::pgn_parser::{move_to_san, move_to_standard_uci, parse_pgn_mainline},
    persistence::db_error,
    AppResult,
};

use super::schema::{LibraryGameCriticalMoment, LibraryGameVariation};

pub const LIBRARY_SEED_TIMESTAMP_MS: i64 = 1_796_256_000_000; // 2026-12-03T00:00:00Z
pub const CHESSFORGE_EDITORIAL_AUTHOR: &str = "Equipe Editorial ChessForge (comentários originais)";
pub const HISTORICAL_MOVES_LICENSE: &str =
    "Movimentos factuais em domínio público; comentários, planos e exercícios originais ChessForge";
pub const OPEN_SOURCES_POLICY_NOTE: &str = "Fontes abertas prioritárias verificadas: database.lichess.org (CC0-1.0), lichess-org/chess-openings (CC0-1.0), Project Gutenberg #33870 (Chess Fundamentals, domínio público EUA — verifique traduções/edições locais) e #5614 (Chess Strategy, trad. J. du Mont, domínio público EUA — verifique direitos da tradução fora dos EUA). Livros comerciais modernos são catalogados apenas como referências bibliográficas (sem cópia de capítulos, comentários ou diagramas protegidos).";

pub struct SeedPlayer {
    pub slug: &'static str,
    pub full_name: &'static str,
    pub era: &'static str,
    pub nationality: &'static str,
    pub world_champion_years: &'static str,
    pub style_summary: &'static str,
    pub target_games_goal: i64,
    pub priority_rank: i64,
}

pub const PRIORITY_PLAYERS: [SeedPlayer; 12] = [
    SeedPlayer {
        slug: "bobby-fischer",
        full_name: "Bobby Fischer",
        era: "1943–2008",
        nationality: "Estados Unidos",
        world_champion_years: "1972–1975",
        style_summary: "Clareza cristalina, precisão concreta em posições abertas, domínio técnico de finais e preparo teórico rigoroso.",
        target_games_goal: 75,
        priority_rank: 1,
    },
    SeedPlayer {
        slug: "jose-raul-capablanca",
        full_name: "José Raúl Capablanca",
        era: "1888–1942",
        nationality: "Cuba",
        world_champion_years: "1921–1927",
        style_summary: "Harmonia posicional, simplificação precisa, intuição excepcional de finais e economia absoluta de recursos.",
        target_games_goal: 75,
        priority_rank: 2,
    },
    SeedPlayer {
        slug: "mikhail-tal",
        full_name: "Mikhail Tal",
        era: "1936–1992",
        nationality: "Letônia / URSS",
        world_champion_years: "1960–1961",
        style_summary: "Iniciativa dinâmica implacável, sacrifícios intuitivos para desorganizar a coordenação adversária e ataque ao rei.",
        target_games_goal: 75,
        priority_rank: 3,
    },
    SeedPlayer {
        slug: "garry-kasparov",
        full_name: "Garry Kasparov",
        era: "1963–",
        nationality: "Rússia / URSS",
        world_champion_years: "1985–2000",
        style_summary: "Energia dinâmica máxima, abertura profunda voltada à iniciativa, cálculo concreto e pressão incessante.",
        target_games_goal: 80,
        priority_rank: 4,
    },
    SeedPlayer {
        slug: "anatoly-karpov",
        full_name: "Anatoly Karpov",
        era: "1951–",
        nationality: "Rússia / URSS",
        world_champion_years: "1975–1985 (FIDE 1993–1999)",
        style_summary: "Profilaxia suprema, restrição progressiva das peças adversárias e conversão técnica cirúrgica.",
        target_games_goal: 75,
        priority_rank: 5,
    },
    SeedPlayer {
        slug: "magnus-carlsen",
        full_name: "Magnus Carlsen",
        era: "1990–",
        nationality: "Noruega",
        world_champion_years: "2013–2023",
        style_summary: "Universalidade posicional, excelência em finais técnicos de longa duração e pressão prática constante.",
        target_games_goal: 80,
        priority_rank: 6,
    },
    SeedPlayer {
        slug: "paul-morphy",
        full_name: "Paul Morphy",
        era: "1837–1884",
        nationality: "Estados Unidos",
        world_champion_years: "Melhor jogador do mundo (1858–1860)",
        style_summary: "Desenvolvimento rápido, abertura de linhas contra o rei no centro e sacrifícios de tempo clássicos.",
        target_games_goal: 55,
        priority_rank: 7,
    },
    SeedPlayer {
        slug: "tigran-petrosian",
        full_name: "Tigran Petrosian",
        era: "1929–1984",
        nationality: "Armênia / URSS",
        world_champion_years: "1963–1969",
        style_summary: "Mestre absoluto da profilaxia, defesa inexpugnável e sacrifício posicional de qualidade.",
        target_games_goal: 60,
        priority_rank: 8,
    },
    SeedPlayer {
        slug: "akiba-rubinstein",
        full_name: "Akiba Rubinstein",
        era: "1880–1961",
        nationality: "Polônia",
        world_champion_years: "Candidato clássico (1907–1914)",
        style_summary: "Planejamento estratégico unificado da abertura ao final, mestre lendário dos finais de torres e combinações puras.",
        target_games_goal: 60,
        priority_rank: 9,
    },
    SeedPlayer {
        slug: "mikhail-botvinnik",
        full_name: "Mikhail Botvinnik",
        era: "1911–1995",
        nationality: "Rússia / URSS",
        world_champion_years: "1948–1957, 1958–1960, 1961–1963",
        style_summary: "Abordagem científica do xadrez, preparação profunda, estruturas estratégicas sólidas e cálculo metódico.",
        target_games_goal: 65,
        priority_rank: 10,
    },
    SeedPlayer {
        slug: "judit-polgar",
        full_name: "Judit Polgár",
        era: "1976–",
        nationality: "Hungria",
        world_champion_years: "Top 10 mundial absoluta (pico #8)",
        style_summary: "Jogo agressivo de elite, imaginação tática brilhante e excelência em batalhas abertas contra campeões mundiais.",
        target_games_goal: 60,
        priority_rank: 11,
    },
    SeedPlayer {
        slug: "viswanathan-anand",
        full_name: "Viswanathan Anand",
        era: "1969–",
        nationality: "Índia",
        world_champion_years: "2007–2013 (FIDE 2000–2002)",
        style_summary: "Velocidade extraordinária de cálculo, repertório versátil e ataques diretos de altíssima precisão.",
        target_games_goal: 65,
        priority_rank: 12,
    },
];

pub struct SeedBook {
    pub slug: &'static str,
    pub title: &'static str,
    pub author_name: &'static str,
    pub translator_or_editor: &'static str,
    pub first_published_year: &'static str,
    pub edition: &'static str,
    pub isbn_or_ref: &'static str,
    pub open_source_url: &'static str,
    pub copyright_status: &'static str,
    pub license: &'static str,
    pub distribution_permission: &'static str,
    pub jurisdiction_note: &'static str,
    pub themes: &'static [&'static str],
    pub pedagogical_summary: &'static str,
    pub cross_domains: &'static [&'static str],
}

pub const REFERENCE_BOOKS: [SeedBook; 14] = [
    SeedBook {
        slug: "my-60-memorable-games",
        title: "My 60 Memorable Games",
        author_name: "Bobby Fischer",
        translator_or_editor: "Introdução de Larry Evans",
        first_published_year: "1969",
        edition: "Edição Batsford / Simon & Schuster (referência bibliográfica)",
        isbn_or_ref: "ISBN 978-1906388300",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra protegida por direitos autorais — apenas ficha bibliográfica e comentários originais ChessForge",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Texto, comentários de Fischer e introduções de Larry Evans são protegidos por direitos autorais; o ChessForge armazena apenas metadados bibliográficos e análises próprias.",
        themes: &["calculo", "partidas-comentadas", "aberturas-abertas", "ataque"],
        pedagogical_summary: "Clássico de referência para estudo de clareza estratégica, cálculo concreto e transparência analítica em partidas de alto nível.",
        cross_domains: &["strategy_academy", "openings", "tactics"],
    },
    SeedBook {
        slug: "the-woodpecker-method",
        title: "The Woodpecker Method",
        author_name: "Axel Smith & Hans Tikkanen",
        translator_or_editor: "Quality Chess",
        first_published_year: "2018",
        edition: "Quality Chess (2018)",
        isbn_or_ref: "ISBN 978-1784830540",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra comercial protegida — apenas referência metodológica/bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Seleção de exercícios e comentários são protegidos; a Tactical Academy do ChessForge utiliza conjuntos originais ou base aberta Lichess CC0-1.0.",
        themes: &["tatica", "reconhecimento-de-padroes", "ciclos-de-repeticao"],
        pedagogical_summary: "Referência pedagógica sobre ciclos de repetição tática focados em reconhecimento de padrões e velocidade de cálculo.",
        cross_domains: &["tactics"],
    },
    SeedBook {
        slug: "fco-fundamental-chess-openings",
        title: "FCO: Fundamental Chess Openings",
        author_name: "Paul van der Sterren",
        translator_or_editor: "Gambit Publications",
        first_published_year: "2009",
        edition: "Gambit Publications (2009)",
        isbn_or_ref: "ISBN 978-1906454135",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra comercial protegida — apenas referência bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Texto integral protegido; a Opening Academy do ChessForge baseia-se em lichess-org/chess-openings (CC0-1.0) e explicações próprias.",
        themes: &["aberturas", "estruturas-centrais", "planos"],
        pedagogical_summary: "Obra panorâmica de referência para compreender ideias e planos por trás das principais famílias de aberturas.",
        cross_domains: &["openings"],
    },
    SeedBook {
        slug: "100-endgames-you-must-know",
        title: "100 Endgames You Must Know",
        author_name: "Jesús de la Villa",
        translator_or_editor: "New In Chess",
        first_published_year: "2008",
        edition: "New In Chess (várias edições)",
        isbn_or_ref: "ISBN 978-9056916176",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra comercial protegida — apenas referência bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Seleção editorial e comentários protegidos; a Endgame Academy usa texto original e posições clássicas verificadas por Syzygy.",
        themes: &["finais-teoricos", "torres", "peoes", "tecnica"],
        pedagogical_summary: "Referência moderna para priorização dos finais teóricos que realmente decidem partidas práticas.",
        cross_domains: &["endgames"],
    },
    SeedBook {
        slug: "chess-structures",
        title: "Chess Structures: A Grandmaster Guide",
        author_name: "Mauricio Flores Ríos",
        translator_or_editor: "Quality Chess",
        first_published_year: "2015",
        edition: "Quality Chess (2015)",
        isbn_or_ref: "ISBN 978-1784830007",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra comercial protegida — apenas referência bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "A estrutura de capítulos e análises do autor são protegidas; a Strategy Academy desenvolve explicações originais sobre estruturas clássicas.",
        themes: &["estruturas-de-peoes", "carlsbad", "iqp", "maroczy", "meio-jogo"],
        pedagogical_summary: "Referência estrutural conectando aberturas típicas aos planos recorrentes de meio-jogo e finais resultantes.",
        cross_domains: &["strategy_academy", "openings"],
    },
    SeedBook {
        slug: "logical-chess-move-by-move",
        title: "Logical Chess: Move by Move",
        author_name: "Irving Chernev",
        translator_or_editor: "Batsford",
        first_published_year: "1957",
        edition: "Batsford (edição algébrica revisada)",
        isbn_or_ref: "ISBN 978-0713484649",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra protegida por direitos autorais — apenas ficha bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Comentários de Irving Chernev (falecido em 1981) permanecem protegidos na maioria das jurisdições (regra vida + 70 anos).",
        themes: &["fundamentos", "desenvolvimento", "ataque-ao-rei", "partidas-comentadas"],
        pedagogical_summary: "Referência didática clássica na explicação lance a lance de princípios de abertura, desenvolvimento e ataque.",
        cross_domains: &["strategy_academy", "openings"],
    },
    SeedBook {
        slug: "chess-tactics-from-scratch",
        title: "Chess Tactics from Scratch",
        author_name: "Martin Weteschnik",
        translator_or_editor: "Quality Chess",
        first_published_year: "2006",
        edition: "Quality Chess (2ª ed. 2012)",
        isbn_or_ref: "ISBN 978-1907982026",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra comercial protegida — apenas referência bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Texto, exemplos e diagramas são protegidos; não há reprodução de material da obra no aplicativo.",
        themes: &["tatica", "cravada", "garfo", "sobrecarga", "motivos-taticos"],
        pedagogical_summary: "Referência didática que decompõe motivos táticos elementares e sua combinação em temas complexos.",
        cross_domains: &["tactics"],
    },
    SeedBook {
        slug: "dvoretskys-endgame-manual",
        title: "Dvoretsky's Endgame Manual",
        author_name: "Mark Dvoretsky",
        translator_or_editor: "Russell Enterprises (5ª ed. rev. Karsten Müller)",
        first_published_year: "2003",
        edition: "Russell Enterprises",
        isbn_or_ref: "ISBN 978-1949859188",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra comercial protegida — apenas referência bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Comentários, seleção de exercícios e análises de Dvoretsky/Müller são integralmente protegidos.",
        themes: &["finais-avancados", "zugzwang", "casas-correspondentes", "fortalezas"],
        pedagogical_summary: "Tratado competitivo de referência para cálculo exato e técnica superior em finais complexos.",
        cross_domains: &["endgames"],
    },
    SeedBook {
        slug: "the-soviet-chess-primer",
        title: "The Soviet Chess Primer",
        author_name: "Ilya Maizelis",
        translator_or_editor: "Trad. John Sugden (Quality Chess)",
        first_published_year: "1960",
        edition: "Quality Chess (2014)",
        isbn_or_ref: "ISBN 978-1907982996",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Edição/tradução comercial protegida — apenas referência bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Tanto a tradução de John Sugden quanto a edição Quality Chess possuem direitos autorais independentes.",
        themes: &["fundamentos", "escola-sovietica", "finais-basicos", "tatica"],
        pedagogical_summary: "Manual clássico de formação progressiva combinando regras, tática elementar, estratégia e finais.",
        cross_domains: &["tactics", "endgames", "strategy_academy"],
    },
    SeedBook {
        slug: "my-system",
        title: "My System (Mein System)",
        author_name: "Aron Nimzowitsch",
        translator_or_editor: "Original alemão 1925; várias traduções em inglês/português",
        first_published_year: "1925",
        edition: "Referência histórica (1925–1927)",
        isbn_or_ref: "Obra histórica clássica (autor falecido em 1935)",
        open_source_url: "",
        copyright_status: "public_domain_us_check_local",
        license: "Texto original em alemão em domínio público na maioria das jurisdições (autor +70 anos); traduções modernas e edições comentadas continuam protegidas!",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Aron Nimzowitsch faleceu em 1935 (texto original > 70 anos post-mortem), mas traduções modernas (ex.: Hays, Quality Chess) e notas editoriais possuem copyright próprio e NÃO são reproduzidas.",
        themes: &["profilaxia", "bloqueio", "postos-avancados", "cadeias-de-peoes", "restricao"],
        pedagogical_summary: "Pilar histórico da estratégia moderna: centro, colunas abertas, bloqueio, superproteção, profilaxia e peões passados.",
        cross_domains: &["strategy_academy"],
    },
    SeedBook {
        slug: "chess-fundamentals",
        title: "Chess Fundamentals",
        author_name: "José Raúl Capablanca",
        translator_or_editor: "Edição original 1921 (Project Gutenberg eBook #33870)",
        first_published_year: "1921",
        edition: "Harcourt, Brace and Company (1921) / Project Gutenberg #33870",
        isbn_or_ref: "Project Gutenberg eBook #33870",
        open_source_url: "https://www.gutenberg.org/ebooks/33870",
        copyright_status: "public_domain_us_check_local",
        license: "Domínio público nos EUA (Project Gutenberg License); Capablanca faleceu em 1942 (> 70 anos post-mortem — domínio público também no Brasil e UE para a edição original de 1921)",
        distribution_permission: "public_with_attribution",
        jurisdiction_note: "Edição original de 1921 em domínio público nos EUA, Brasil (Lei 9.610/98: vida + 70 anos desde 1º/jan/1943 → 2013) e UE. ATENÇÃO: traduções modernas e edições anotadas/algébricas revisadas (ex.: Nick de Firmian) possuem direitos autorais próprios e NÃO devem ser copiadas.",
        themes: &["fundamentos", "finais", "meio-jogo", "simplificacao", "notacao-descritiva"],
        pedagogical_summary: "Tratado clássico de clareza enxadrística cobrindo mates elementares, finais de peões/torres, princípios de meio-jogo e partidas comentadas (edição original em notação descritiva).",
        cross_domains: &["endgames", "strategy_academy"],
    },
    SeedBook {
        slug: "chess-strategy",
        title: "Chess Strategy (Schachstrategie)",
        author_name: "Edward Lasker",
        translator_or_editor: "Trad. J. du Mont (Project Gutenberg eBook #5614, 2ª ed. 1917)",
        first_published_year: "1915",
        edition: "G. Bell & Sons (1915/1917) / Project Gutenberg #5614",
        isbn_or_ref: "Project Gutenberg eBook #5614",
        open_source_url: "https://www.gutenberg.org/ebooks/5614",
        copyright_status: "public_domain_us_check_local",
        license: "Domínio público nos EUA (publicado antes de 1930 / Project Gutenberg License); ATENÇÃO às jurisdições vida+70!",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "AVISO CRÍTICO DE JURISDIÇÃO: embora esteja em domínio público nos EUA (publicação 1915/1917), Edward Lasker faleceu em 1981 (e J. du Mont em 1956). Em países de regra vida+70 (como Brasil e UE), o texto de Edward Lasker permanece protegido até 2052! Por segurança jurídica global, o ChessForge registra metadados, link oficial Gutenberg e exige verificação jurisdicional antes de qualquer redistribuição textual.",
        themes: &["estrategia", "aberturas", "finais", "notacao-descritiva"],
        pedagogical_summary: "Clássico pedagógico focado em princípios gerais de desenvolvimento, estrutura de peões e técnica de finais (originalmente em notação descritiva).",
        cross_domains: &["strategy_academy", "endgames"],
    },
    SeedBook {
        slug: "zurich-1953",
        title: "Zurich International Chess Tournament, 1953",
        author_name: "David Bronstein",
        translator_or_editor: "Trad. Jim Marfia (Dover) / Edição original russa 1956",
        first_published_year: "1956",
        edition: "Dover Publications (referência bibliográfica)",
        isbn_or_ref: "ISBN 978-0486238005",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra protegida por direitos autorais (autor falecido em 2006 + tradução protegida) — apenas ficha bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Os comentários de Bronstein e a tradução de Jim Marfia são protegidos; somente os lances factuais das partidas do torneio são de domínio público.",
        themes: &["torneios-historicos", "india-do-rei", "estrategia", "candidatos"],
        pedagogical_summary: "Um dos livros de torneio mais influentes da história, destacando o auge estratégico da Defesa Índia do Rei e do xadrez posicional.",
        cross_domains: &["strategy_academy", "openings"],
    },
    SeedBook {
        slug: "the-art-of-attack-in-chess",
        title: "The Art of Attack in Chess",
        author_name: "Vladimir Vuković",
        translator_or_editor: "Edição Everyman Chess (rev. John Nunn)",
        first_published_year: "1965",
        edition: "Everyman Chess (referência bibliográfica)",
        isbn_or_ref: "ISBN 978-1857444001",
        open_source_url: "",
        copyright_status: "copyrighted_metadata_only",
        license: "Obra protegida por direitos autorais (autor falecido em 1975 + revisão de John Nunn) — apenas ficha bibliográfica",
        distribution_permission: "reference_metadata_only",
        jurisdiction_note: "Texto, capítulos, diagramas e revisões de John Nunn são protegidos por direitos autorais.",
        themes: &["ataque-ao-rei", "sacrificios", "roque", "iniciativa"],
        pedagogical_summary: "Referência estruturada sobre metodologia de ataque contra o rei roqueado, rei no centro, sacrifício clássico em h7 e coordenação ofensiva.",
        cross_domains: &["strategy_academy", "tactics"],
    },
];

pub struct SeedGame {
    pub id: &'static str,
    pub collection_id: &'static str,
    pub title: &'static str,
    pub white: &'static str,
    pub black: &'static str,
    pub white_slug: Option<&'static str>,
    pub black_slug: Option<&'static str>,
    pub tournament_slug: &'static str,
    pub event: &'static str,
    pub site: &'static str,
    pub date_str: &'static str,
    pub round: &'static str,
    pub result: &'static str,
    pub eco: &'static str,
    pub opening_name: &'static str,
    pub pgn: &'static str,
    pub historical_context: &'static str,
    pub plans: &'static [&'static str],
    pub themes: &'static [&'static str],
    /// (ply 1-based onde o lance crítico é jogado, título, explicação original ChessForge, lances alternativos aceitáveis em UCI)
    pub critical_ply: usize,
    pub critical_title: &'static str,
    pub critical_explanation: &'static str,
    pub critical_acceptable_ucis: &'static [&'static str],
    /// Variante ilustrativa alternativa (at_ply, rótulo, lances SAN, nota original)
    pub alt_at_ply: usize,
    pub alt_label: &'static str,
    pub alt_moves_san: &'static str,
    pub alt_note: &'static str,
    /// Referência cruzada opcional (to_kind, to_id, relation_label)
    pub cross_book_slug: &'static str,
    pub cross_academy_domain: &'static str,
    pub cross_academy_target: &'static str,
}

/// Primeira coleção histórica curada e 100% real (12 obras-primas verificadas, 1 por GM prioritário),
/// sem nenhuma partida, data, adversário ou lance inventado. Comentários 100% originais ChessForge.
pub const SEED_GAMES: [SeedGame; 12] = [
    SeedGame {
        id: "hist-morphy-opera-1858",
        collection_id: "col-paul-morphy",
        title: "Paul Morphy vs. Duque de Brunswick & Conde Isouard (A Partida da Ópera)",
        white: "Paul Morphy",
        black: "Duque Karl de Brunswick & Conde Isouard",
        white_slug: Some("paul-morphy"),
        black_slug: None,
        tournament_slug: "paris-opera-1858",
        event: "Partida de consulta na Ópera de Paris",
        site: "Paris, França",
        date_str: "1858.??.??",
        round: "-",
        result: "1-0",
        eco: "C41",
        opening_name: "Defesa Philidor",
        pgn: "1. e4 e5 2. Nf3 d6 3. d4 Bg4 4. dxe5 Bxf3 5. Qxf3 dxe5 6. Bc4 Nf6 7. Qb3 Qe7 8. Nc3 c6 9. Bg5 b5 10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O Rd8 13. Rxd7 Rxd7 14. Rd1 Qe6 15. Bxd7+ Nxd7 16. Qb8+ Nxb8 17. Rd8# 1-0",
        historical_context: "Disputada em um camarote da Ópera de Paris durante apresentação de Norma (1858), esta partida tornou-se o modelo universal de desenvolvimento rápido, sacrifício de material por iniciativa e ataque contra o rei retido no centro.",
        plans: &[
            "Brancas: acelerar o desenvolvimento com ganho de tempos, manter o rei preto no centro e explorar a cravada na coluna d.",
            "Pretas: evitar lances passivos de peão (...b5?) que atrasam o desenvolvimento da ala do rei e do roque.",
        ],
        themes: &["desenvolvimento", "ataque-ao-rei", "cravada", "sacrificio-de-dama", "mate-na-8a"],
        critical_ply: 31, // 16. Qb8+!!
        critical_title: "16.Db8+!! — Sacrifício de dama para desvio e mate na 8ª fileira",
        critical_explanation: "Comentário original ChessForge: após 15.Bxd7+ Cxd7, a casa d8 está defendida apenas pelo cavalo em d7. 16.Db8+!! desvia esse defensor e força 16...Cxb8 17.Td8#!",
        critical_acceptable_ucis: &["b3b8"],
        alt_at_ply: 19, // 10. Nxb5!
        alt_label: "10.Cxb5! (sacrifício de peça pelo domínio da coluna d)",
        alt_moves_san: "10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O",
        alt_note: "Comentário original ChessForge: em vez de recuar o bispo de c4, Morphy sacrifica um cavalo para manter o rei preto preso e acelerar O-O-O.",
        cross_book_slug: "logical-chess-move-by-move",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "initiative",
    },
    SeedGame {
        id: "hist-rubinstein-rotlewi-1907",
        collection_id: "col-akiba-rubinstein",
        title: "Gersz Rotlewi vs. Akiba Rubinstein (A Imortal de Rubinstein)",
        white: "Gersz Rotlewi",
        black: "Akiba Rubinstein",
        white_slug: None,
        black_slug: Some("akiba-rubinstein"),
        tournament_slug: "lodz-1907",
        event: "Torneio de Łódź",
        site: "Łódź, Polônia",
        date_str: "1907.12.26",
        round: "-",
        result: "0-1",
        eco: "D32",
        opening_name: "Defesa Tarrasch, Variante Simétrica",
        pgn: "1. d4 d5 2. Nf3 e6 3. e3 c5 4. c4 Nc6 5. Nc3 Nf6 6. dxc5 Bxc5 7. a3 a6 8. b4 Bd6 9. Bb2 O-O 10. Qd2 Qe7 11. Bd3 dxc4 12. Bxc4 b5 13. Bd3 Rd8 14. Qe2 Bb7 15. O-O Ne5 16. Nxe5 Bxe5 17. f4 Bc7 18. e4 Rac8 19. e5 Bb6+ 20. Kh1 Ng4 21. Be4 Qh4 22. g3 Rxc3 23. gxh4 Rd2 24. Qxd2 Bxe4+ 25. Qg2 Rh3 0-1",
        historical_context: "Jogada em Łódź (1907), é considerada uma das combinações mais harmoniosas já produzidas: todas as peças pretas convergem sobre o roque branco culminando no sacrifício simultâneo de dama e torre.",
        plans: &[
            "Pretas: explorar a diagonal a7–g1 e a coluna d/c abertas contra o enfraquecimento f4+e5 das Brancas.",
            "Brancas: evitar 10.Dd2? e 17.f4 que enfraquecem as diagonais claras apontando para o próprio rei.",
        ],
        themes: &["sacrificio-de-dama", "ataque-ao-rei", "diagonais-abertas", "desvio", "par-de-bispos"],
        critical_ply: 44, // 22... Rxc3!!
        critical_title: "22...Txc3!! — Desvio do bispo e4 e sacrifício de dama",
        critical_explanation: "Comentário original ChessForge: deixando a dama em h4 em tomada, 22...Txc3!! elimina o defensor da diagonal a8–h1; após 23.gxh4 Td2!! 24.Dxd2 Bxe4+ 25.Dg2 Th3! o mate em h2 é inevitável.",
        critical_acceptable_ucis: &["c8c3"],
        alt_at_ply: 46, // 23... Rd2!!
        alt_label: "23...Td2!! (a jogada silenciosa letal)",
        alt_moves_san: "23...Rd2 24. Qxd2 Bxe4+ 25. Qg2 Rh3",
        alt_note: "Comentário original ChessForge: o desvio da dama branca de e2 libera a diagonal mortal para o bispo em b7.",
        cross_book_slug: "the-art-of-attack-in-chess",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "king_attacks",
    },
    SeedGame {
        id: "hist-capablanca-fonaroff-1918",
        collection_id: "col-jose-raul-capablanca",
        title: "José Raúl Capablanca vs. Marc Fonaroff (Nova York, 1918)",
        white: "José Raúl Capablanca",
        black: "Marc Fonaroff",
        white_slug: Some("jose-raul-capablanca"),
        black_slug: None,
        tournament_slug: "new-york-1918",
        event: "Partida casual / Clube de Xadrez de Manhattan",
        site: "Nova York, EUA",
        date_str: "1918.06.18",
        round: "-",
        result: "1-0",
        eco: "C66",
        opening_name: "Ruy López, Defesa Steinitz",
        pgn: "1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 4. O-O d6 5. d4 Bd7 6. Nc3 Be7 7. Re1 exd4 8. Nxd4 Nxd4 9. Qxd4 Bxb5 10. Nxb5 O-O 11. Qc3 c6 12. Nd4 Nd7 13. Nf5 Bf6 14. Qg3 Ne5 15. Bf4 Qc7 16. Rad1 Rad8 17. Rxd6 Rxd6 18. Bxe5 Rd1 19. Rxd1 Bxe5 20. Nh6+ Kh8 21. Qxe5 Qxe5 22. Nxf7+ 1-0",
        historical_context: "Partida clássica disputada em Nova York (1918), celebrada pela clareza com que Capablanca converte pressão posicional na coluna d e na casa f5 em um golpe tático de sobrecarga e mate na 8ª fileira.",
        plans: &[
            "Brancas: dominar a coluna d, instalar o cavalo no posto avançado f5 e explorar a sobrecarga dos defensores da 8ª fileira.",
            "Pretas: evitar ceder a coluna d e manter a casa d6 e a 8ª fileira adequadamente protegidas.",
        ],
        themes: &["postos-avancados", "coluna-aberta", "sobrecarga", "mate-na-8a", "garfo"],
        critical_ply: 33, // 17. Rxd6!
        critical_title: "17.Txd6! — Exploração da cravada e sobrecarga na coluna d",
        critical_explanation: "Comentário original ChessForge: 17.Txd6! aproveita a cravada sobre g7 e a fraqueza da 8ª fileira; após 17...Txd6 18.Bxe5 Td1 19.Txd1 Bxe5 20.Ch6+ Rh8 21.Dxe5! Dxe5 22.Cxf7+ ganha a dama de volta com peça limpa a mais (ou mate após ...Txf7 23.Td8+).",
        critical_acceptable_ucis: &["d1d6"],
        alt_at_ply: 41, // 21. Qxe5!
        alt_label: "21.Dxe5! (desvio para o garfo Cxf7+ com ameaça de mate)",
        alt_moves_san: "21. Qxe5 Qxe5 22. Nxf7+",
        alt_note: "Comentário original ChessForge: a dama preta em e5 cai no garfo real porque 22...Txf7 permite 23.Td8+ Tf8 24.Txf8#.",
        cross_book_slug: "chess-fundamentals",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "outposts",
    },
    SeedGame {
        id: "hist-botvinnik-capablanca-avro-1938",
        collection_id: "col-mikhail-botvinnik",
        title: "Mikhail Botvinnik vs. José Raúl Capablanca (AVRO, 1938)",
        white: "Mikhail Botvinnik",
        black: "José Raúl Capablanca",
        white_slug: Some("mikhail-botvinnik"),
        black_slug: Some("jose-raul-capablanca"),
        tournament_slug: "avro-1938",
        event: "Torneio AVRO",
        site: "Roterdã, Países Baixos",
        date_str: "1938.11.22",
        round: "11",
        result: "1-0",
        eco: "E40",
        opening_name: "Defesa Nimzo-Índia",
        pgn: "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. e3 d5 5. a3 Bxc3+ 6. bxc3 c5 7. cxd5 exd5 8. Bd3 O-O 9. Ne2 b6 10. O-O Ba6 11. Bxa6 Nxa6 12. Bb2 Qd7 13. a4 Rfe8 14. Qd3 c4 15. Qc2 Nb8 16. Rae1 Nc6 17. Ng3 Na5 18. f3 Nb3 19. e4 Qxa4 20. e5 Nd7 21. Qf2 g6 22. f4 f5 23. exf6 Nxf6 24. f5 Rxe1 25. Rxe1 Re8 26. Re6 Rxe6 27. fxe6 Kg7 28. Qf4 Qe8 29. Qe5 Qe7 30. Ba3 Qxa3 31. Nh5+ gxh5 32. Qg5+ Kf8 33. Qxf6+ Kg8 34. e7 Qc1+ 35. Kf2 Qc2+ 36. Kg3 Qd3+ 37. Kh4 Qe4+ 38. Kxh5 Qe2+ 39. Kh4 Qe4+ 40. g4 Qe1+ 41. Kh5 1-0",
        historical_context: "Disputada na 11ª rodada do histórico Torneio AVRO (Países Baixos, 1938), que reuniu os oito maiores jogadores do mundo. Botvinnik transforma o centro móvel da Nimzo-Índia Sämisch em uma das combinações mais célebres do século XX.",
        plans: &[
            "Brancas: preparar a massa central f3+e4-e5 e criar peão passado apoiado na coluna e enquanto o cavalo preto fica fora de jogo em b3.",
            "Pretas: conter a expansão central e evitar que peças fiquem presas na ala da dama longe da defesa do rei.",
        ],
        themes: &["peao-passado", "sacrificio-de-desvio", "centro-movel", "nimzo-india", "calculo-profundo"],
        critical_ply: 59, // 30. Ba3!!
        critical_title: "30.Ba3!! — O lendário sacrifício de bispo e cavalo para promoção em e8",
        critical_explanation: "Comentário original ChessForge: 30.Ba3!! desvia a dama preta do bloqueio de e7; após 30...Dxa3 31.Ch5+!! gxh5 32.Dg5+ Rf8 33.Dxf6+ Rg8 34.e7, o peão passado decide após longa fuga precisa do rei branco contra os xeques.",
        critical_acceptable_ucis: &["b2a3"],
        alt_at_ply: 61, // 31. Nh5+!
        alt_label: "31.Ch5+! (segundo sacrifício abrindo o rei preto)",
        alt_moves_san: "31. Nh5+ gxh5 32. Qg5+ Kf8 33. Qxf6+ Kg8 34. e7",
        alt_note: "Comentário original ChessForge: Botvinnik calculou até o lance 41.Rh5 que os xeques da dama preta se esgotam sem perpétuo.",
        cross_book_slug: "chess-structures",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "passed_pawns_middlegame",
    },
    SeedGame {
        id: "hist-botvinnik-tal-wch-1960-g6",
        collection_id: "col-mikhail-tal",
        title: "Mikhail Botvinnik vs. Mikhail Tal (Campeonato Mundial, 1960 — Partida 6)",
        white: "Mikhail Botvinnik",
        black: "Mikhail Tal",
        white_slug: Some("mikhail-botvinnik"),
        black_slug: Some("mikhail-tal"),
        tournament_slug: "wch-moscow-1960",
        event: "Match do Campeonato Mundial 1960",
        site: "Moscou, URSS",
        date_str: "1960.03.26",
        round: "6",
        result: "0-1",
        eco: "E69",
        opening_name: "Defesa Índia do Rei, Fianqueto",
        pgn: "1. c4 Nf6 2. Nf3 g6 3. g3 Bg7 4. Bg2 O-O 5. d4 d6 6. Nc3 Nbd7 7. O-O e5 8. e4 c6 9. h3 Qb6 10. d5 cxd5 11. cxd5 Nc5 12. Ne1 Bd7 13. Nd3 Nxd3 14. Qxd3 Rfc8 15. Rb1 Nh5 16. Be3 Qb4 17. Qe2 Rc4 18. Rfc1 Rac8 19. Kh2 f5 20. exf5 Bxf5 21. Ra1 Nf4 22. gxf4 exf4 23. Bd2 Qxb2 24. Rab1 f3 25. Rxb2 fxe2 26. Rb3 Rd4 27. Be1 Be5+ 28. Kg1 Bf4 29. Nxe2 Rxc1 30. Nxd4 Rxe1+ 31. Bf1 Be4 32. Ne2 Be5 33. f4 Bf6 34. Rxb7 Bxd5 35. Rc7 Bxa2 36. Rxa7 Bc4 37. Ra8+ Kf7 38. Ra7+ Ke6 39. Ra3 d5 40. Kf2 Bh4+ 41. Kg2 Kd6 42. Ng3 Bxg3 43. Bxc4 dxc4 44. Kxg3 Kd5 45. Ra7 c3 46. Rc7 Kd4 47. Rd7+ 0-1",
        historical_context: "Partida 6 do Match do Campeonato Mundial em Moscou (1960), onde Mikhail Tal, aos 23 anos, conquistou o título mundial. O sacrifício intuitivo 21...Cf4! simboliza o dinamismo extremo e a coragem prática de Tal.",
        plans: &[
            "Pretas: usar a ruptura temática ...f5 da Índia do Rei e sacrificar peça por iniciativa, bispos monstros e peão passado avançado.",
            "Brancas: encontrar defesa concreta fria sob intensa pressão prática e de relógio.",
        ],
        themes: &["sacrificio-intuitivo", "india-do-rei", "iniciativa", "par-de-bispos", "complicacao-pratica"],
        critical_ply: 42, // 21... Nf4!
        critical_title: "21...Cf4! — Sacrifício dinâmico desestruturando o centro branco",
        critical_explanation: "Comentário original ChessForge: mesmo que análises modernas com engines mostrem defesas táticas difíceis para as Brancas, 21...Cf4! desencadeou complicações práticas esmagadoras abrindo o bispo em g7 e criando o peão passado em f3–e2.",
        critical_acceptable_ucis: &["h5f4"],
        alt_at_ply: 48, // 24... f3!
        alt_label: "24...f3! (avanço tático decisivo após 24.Tab1?)",
        alt_moves_san: "24...f3 25. Rxb2 fxe2",
        alt_note: "Comentário original ChessForge: a entrada do peão em e2 desarticula completamente a coordenação das torres e bispos brancos.",
        cross_book_slug: "the-art-of-attack-in-chess",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "compensation",
    },
    SeedGame {
        id: "hist-rbyrne-fischer-usch-1963",
        collection_id: "col-bobby-fischer",
        title: "Robert Byrne vs. Bobby Fischer (Campeonato dos EUA, 1963–64)",
        white: "Robert Byrne",
        black: "Bobby Fischer",
        white_slug: None,
        black_slug: Some("bobby-fischer"),
        tournament_slug: "us-championship-1963",
        event: "Campeonato dos Estados Unidos 1963–64",
        site: "Nova York, EUA",
        date_str: "1963.12.18",
        round: "3",
        result: "0-1",
        eco: "E60",
        opening_name: "Defesa Neo-Grünfeld / Índia do Rei",
        pgn: "1. d4 Nf6 2. c4 g6 3. g3 c6 4. Bg2 d5 5. cxd5 cxd5 6. Nc3 Bg7 7. e3 O-O 8. Nge2 Nc6 9. O-O b6 10. b3 Ba6 11. Ba3 Re8 12. Qd2 e5 13. dxe5 Nxe5 14. Rfd1 Nd3 15. Qc2 Nxf2 16. Kxf2 Ng4+ 17. Kg1 Nxe3 18. Qd2 Nxg2 19. Kxg2 d4 20. Nxd4 Bb7+ 21. Kf1 Qd7 0-1",
        historical_context: "Jogada durante a campanha histórica de 11/11 de Bobby Fischer no Campeonato dos EUA (1963–64). Robert Byrne abandonou no lance 21 diante de um ataque de mate imparável nas casas claras — um choque tão grande que os comentaristas da sala de imprensa inicialmente acreditaram que as Pretas estavam perdidas.",
        plans: &[
            "Pretas: golpear o centro com ...e5, infiltrar em d3 e punir a ausência de defensores das casas claras ao redor do rei branco.",
            "Brancas: preservar o controle de d3 e evitar que o bispo fianquetado em g2 seja eliminado deixando o roque exposto.",
        ],
        themes: &["casas-claras", "sacrificio-em-f2", "ataque-ao-rei", "calculo-concreto", "par-de-bispos"],
        critical_ply: 30, // 15... Nxf2!
        critical_title: "15...Cxf2!! — Demolição tática e domínio absoluto das casas claras",
        critical_explanation: "Comentário original ChessForge: após 15...Cxf2!! 16.Rxf2 Cg4+ 17.Rg1 Cxe3 18.Dd2 Cxg2 19.Rxg2 d4!! 20.Cxd4 Bb7+ 21.Rf1 Dd7!, a ameaça ...Dh3+ seguida de ...Te1+ decide imediatamente.",
        critical_acceptable_ucis: &["d3f2"],
        alt_at_ply: 38, // 19... d4!
        alt_label: "19...d4!! (abrindo a grande diagonal a8–h1)",
        alt_moves_san: "19...d4 20. Nxd4 Bb7+ 21. Kf1 Qd7",
        alt_note: "Comentário original ChessForge: com o bispo branco de g2 desaparecido, a entrada de Bb7+ e Dd7–h3+ cria rede de mate imparável.",
        cross_book_slug: "my-60-memorable-games",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "king_attacks",
    },
    SeedGame {
        id: "hist-petrosian-spassky-wch-1966-g10",
        collection_id: "col-tigran-petrosian",
        title: "Tigran Petrosian vs. Boris Spassky (Campeonato Mundial, 1966 — Partida 10)",
        white: "Tigran Petrosian",
        black: "Boris Spassky",
        white_slug: Some("tigran-petrosian"),
        black_slug: None,
        tournament_slug: "wch-moscow-1966",
        event: "Match do Campeonato Mundial 1966",
        site: "Moscou, URSS",
        date_str: "1966.05.02",
        round: "10",
        result: "1-0",
        eco: "E63",
        opening_name: "Defesa Índia do Rei, Fianqueto Panno",
        pgn: "1. Nf3 Nf6 2. g3 g6 3. c4 Bg7 4. Bg2 O-O 5. O-O Nc6 6. Nc3 d6 7. d4 a6 8. d5 Na5 9. Nd2 c5 10. Qc2 e5 11. b3 Ng4 12. e4 f5 13. exf5 gxf5 14. Nd1 b5 15. f3 e4 16. Bb2 exf3 17. Bxf3 Bxb2 18. Qxb2 Ne5 19. Be2 f4 20. gxf4 Bh3 21. Ne3 Bxf1 22. Rxf1 Ng6 23. Bg4 Nxf4 24. Rxf4 Rxf4 25. Be6+ Rf7 26. Ne4 Qh4 27. Nxd6 Qg5+ 28. Kh1 Ra7 29. Bxf7+ Rxf7 30. Qh8+ 1-0",
        historical_context: "Partida 10 do Match do Campeonato Mundial em Moscou (1966), vencida com o prêmio de beleza. Petrosian demonstra que sua fama defensiva escondia profunda maestria em sacrifícios posicionais de qualidade e contra-ataques letais.",
        plans: &[
            "Brancas: sacrificar duas qualidades em f1 e f4 para conquistar domínio absoluto das casas claras e cercar o rei preto com Be6+ e os dois cavalos.",
            "Pretas: conter a infiltração do bispo branco em e6 e manter coordenação entre a torre em a8 e o rei.",
        ],
        themes: &["sacrificio-de-qualidade", "casas-claras", "sacrificio-de-dama", "ataque-ao-rei", "india-do-rei"],
        critical_ply: 59, // 30. Qh8+!!
        critical_title: "30.Dh8+!! — Sacrifício de dama para garfo real vencedor",
        critical_explanation: "Comentário original ChessForge: após os dois sacrifícios de qualidade (21.Ce3 e 24.Txf4!), 30.Dh8+!! obriga 30...Rxh8 31.Cxf7+ Rg7 32.Cxg5, deixando as Brancas com peça inteira a mais e posição ganha.",
        critical_acceptable_ucis: &["b2h8"],
        alt_at_ply: 47, // 24. Rxf4!
        alt_label: "24.Txf4! (segundo sacrifício posicional de qualidade)",
        alt_moves_san: "24. Rxf4 Rxf4 25. Be6+ Rf7 26. Ne4",
        alt_note: "Comentário original ChessForge: eliminando o cavalo de f4, as Brancas conquistam a diagonal a1–h8 e a casa e6 de forma irreversível.",
        cross_book_slug: "the-art-of-attack-in-chess",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "positional_sacrifices",
    },
    SeedGame {
        id: "hist-karpov-unzicker-nice-1974",
        collection_id: "col-anatoly-karpov",
        title: "Anatoly Karpov vs. Wolfgang Unzicker (Olimpíada de Nice, 1974)",
        white: "Anatoly Karpov",
        black: "Wolfgang Unzicker",
        white_slug: Some("anatoly-karpov"),
        black_slug: None,
        tournament_slug: "nice-olympiad-1974",
        event: "21ª Olimpíada de Xadrez (Final A)",
        site: "Nice, França",
        date_str: "1974.06.18",
        round: "4",
        result: "1-0",
        eco: "C98",
        opening_name: "Ruy López, Variante Chigorin",
        pgn: "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Na5 10. Bc2 c5 11. d4 Qc7 12. Nbd2 Nc6 13. d5 Nd8 14. a4 Rb8 15. axb5 axb5 16. b4 Nb7 17. Nf1 Bd7 18. Be3 Ra8 19. Qd2 Rfc8 20. Bd3 g6 21. Ng3 Bf8 22. Ra2 c4 23. Bb1 Qd8 24. Ba7 Ne8 25. Bc2 Nc7 26. Rea1 Qe7 27. Bb1 Be8 28. Ne2 Nd8 29. Nh2 Bg7 30. f4 f6 31. f5 g5 32. Bc2 Bf7 33. Ng3 Nb7 34. Bd1 h6 35. Bh5 Qe8 36. Qd1 Nd8 37. Ra3 Kf8 38. R1a2 Kg8 39. Ng4 Kf8 40. Ne3 Kg8 41. Bxf7+ Nxf7 42. Qh5 Nd8 43. Qg6 Kf8 44. Nh5 1-0",
        historical_context: "Disputada na Olimpíada de Nice (1974), tornou-se o maior monumento da história do xadrez ao conceito de restrição posicional e profilaxia. Com 24.Ba7!!, Karpov bloqueia a única coluna aberta do tabuleiro e transfere o ataque com calma absoluta para a ala do rei.",
        plans: &[
            "Brancas: neutralizar permanentemente a coluna a com 24.Ba7!!, impedir contrajogo preto e abrir a segunda frente na ala do rei (f4-f5, Bh5, Dh5-g6).",
            "Pretas: evitar fechar a ala da dama com ...c4 sem garantir contrajogo real na coluna a.",
        ],
        themes: &["restricao", "profilaxia", "coluna-aberta", "segunda-fraqueza", "ruy-lopez"],
        critical_ply: 47, // 24. Ba7!!
        critical_title: "24.Ba7!! — O bloqueio profilático que paralisa toda a ala da dama preta",
        critical_explanation: "Comentário original ChessForge: 24.Ba7!! fecha a coluna a para as torres pretas antes que possam trocá-las; sem qualquer contrajogo na ala da dama, as Brancas preparam tranquilamente o avanço f4-f5 e a invasão decisiva em g6.",
        critical_acceptable_ucis: &["e3a7"],
        alt_at_ply: 59, // 30. f4!
        alt_label: "30.f4! (abertura da segunda frente após imobilizar o adversário)",
        alt_moves_san: "30. f4 f6 31. f5 g5 32. Bc2",
        alt_note: "Comentário original ChessForge: com o adversário amarrado na ala da dama, Karpov inicia a operação definitiva na ala do rei.",
        cross_book_slug: "my-system",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "restriction",
    },
    SeedGame {
        id: "hist-kasparov-topalov-wijk-1999",
        collection_id: "col-garry-kasparov",
        title: "Garry Kasparov vs. Veselin Topalov (A Imortal de Kasparov — Wijk aan Zee, 1999)",
        white: "Garry Kasparov",
        black: "Veselin Topalov",
        white_slug: Some("garry-kasparov"),
        black_slug: None,
        tournament_slug: "wijk-aan-zee-1999",
        event: "Torneio Hoogovens Grupo A",
        site: "Wijk aan Zee, Países Baixos",
        date_str: "1999.01.20",
        round: "4",
        result: "1-0",
        eco: "B07",
        opening_name: "Defesa Pirc",
        pgn: "1. e4 d6 2. d4 Nf6 3. Nc3 g6 4. Be3 Bg7 5. Qd2 c6 6. f3 b5 7. Nge2 Nbd7 8. Bh6 Bxh6 9. Qxh6 Bb7 10. a3 e5 11. O-O-O Qe7 12. Kb1 a6 13. Nc1 O-O-O 14. Nb3 exd4 15. Rxd4 c5 16. Rd1 Nb6 17. g3 Kb8 18. Na5 Ba8 19. Bh3 d5 20. Qf4+ Ka7 21. Rhe1 d4 22. Nd5 Nbxd5 23. exd5 Qd6 24. Rxd4 cxd4 25. Re7+ Kb6 26. Qxd4+ Kxa5 27. b4+ Ka4 28. Qc3 Qxd5 29. Ra7 Bb7 30. Rxb7 Qc4 31. Qxf6 Kxa3 32. Qxa6+ Kxb4 33. c3+ Kxc3 34. Qa1+ Kd2 35. Qb2+ Kd1 36. Bf1 Rd2 37. Rd7 Rxd7 38. Bxc4 bxc4 39. Qxh8 Rd3 40. Qa8 c3 41. Qa4+ Ke1 42. f4 f5 43. Kc1 Rd2 44. Qa7 1-0",
        historical_context: "Jogada na 4ª rodada do Torneio Hoogovens em Wijk aan Zee (1999), é celebrada como uma das combinações mais profundas da história moderna: Kasparov sacrifica as duas torres para conduzir o rei preto em uma caçada por todo o tabuleiro até d1!",
        plans: &[
            "Brancas: abrir colunas sobre o rei preto em a7 com o duplo sacrifício de torre 24.Txd4! e 25.Te7+!",
            "Pretas: evitar 24...cxd4? (que permite a caçada ao rei) buscando defesa mais resistente com 24...Rb6.",
        ],
        themes: &["cacada-ao-rei", "sacrificio-de-torre", "calculo-profundo", "iniciativa", "defesa-pirc"],
        critical_ply: 47, // 24. Rxd4!!
        critical_title: "24.Txd4!! — Sacrifício de torre iniciando caçada lendária ao rei preto",
        critical_explanation: "Comentário original ChessForge: 24.Txd4!! sacrifica a torre e prepara 25.Te7+!! Rb6 26.Dxd4+ Rxa5 27.b4+ Ra4 28.Dc3!, arrastando o rei preto através de todo o tabuleiro sob ameaças contínuas de mate.",
        critical_acceptable_ucis: &["d1d4"],
        alt_at_ply: 49, // 25. Re7+!!
        alt_label: "25.Te7+!! (a chave tática que expõe o rei em a5/a4)",
        alt_moves_san: "25. Re7+ Kb6 26. Qxd4+ Kxa5 27. b4+ Ka4 28. Qc3",
        alt_note: "Comentário original ChessForge: 25...Dxe7 perderia imediatamente para 26.Dxd4+ Rb8 27.Db6+ Bb7 28.Cc6+!",
        cross_book_slug: "the-art-of-attack-in-chess",
        cross_academy_domain: "tactics",
        cross_academy_target: "king_hunt",
    },
    SeedGame {
        id: "hist-jpolgar-kasparov-moscow-2002",
        collection_id: "col-judit-polgar",
        title: "Judit Polgár vs. Garry Kasparov (Rússia vs. Resto do Mundo, 2002)",
        white: "Judit Polgár",
        black: "Garry Kasparov",
        white_slug: Some("judit-polgar"),
        black_slug: Some("garry-kasparov"),
        tournament_slug: "russia-vs-world-2002",
        event: "Match Rússia vs. Resto do Mundo (Rápido)",
        site: "Moscou, Rússia",
        date_str: "2002.09.09",
        round: "5",
        result: "1-0",
        eco: "C67",
        opening_name: "Ruy López, Defesa Berlim",
        pgn: "1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 4. O-O Nxe4 5. d4 Nd6 6. Bxc6 dxc6 7. dxe5 Nf5 8. Qxd8+ Kxd8 9. Nc3 h6 10. Rd1+ Ke8 11. h3 Be7 12. Ne2 Nh4 13. Nxh4 Bxh4 14. Be3 Bf5 15. Nd4 Bh7 16. g4 Be7 17. Kg2 h5 18. Nf5 Bf8 19. Kf3 Bg6 20. Rd2 hxg4+ 21. hxg4 Rh3+ 22. Kg2 Rh7 23. Kg3 f6 24. Bf4 Bxf5 25. gxf5 fxe5 26. Re1 Bd6 27. Bxe5 Kd7 28. c4 c5 29. Bxd6 cxd6 30. Re6 Rah8 31. Rexd6+ Kc8 32. R2d5 Rh3+ 33. Kg2 Rh2+ 34. Kf3 R2h3+ 35. Ke4 b6 36. Rc6+ Kb8 37. Rd7 Rh2 38. Ke3 Rf8 39. Rcc7 Rxf5 40. Rb7+ Kc8 41. Rdc7+ Kd8 42. Rxg7 Kc8 1-0",
        historical_context: "Marco histórico no Match Rússia vs. Resto do Mundo em Moscou (2002): Judit Polgár tornou-se a primeira mulher na história a derrotar o jogador número 1 do mundo em exercício (Garry Kasparov), executando um domínio exemplar no final da Defesa Berlim.",
        plans: &[
            "Brancas: mobilizar a maioria 4v3 na ala do rei, ativar o rei em direção ao centro e dobrar torres na 7ª fileira.",
            "Pretas: manter coordenação ativa do par de bispos antes de abrir linhas centrais desfavoráveis.",
        ],
        themes: &["defesa-berlim", "final-de-torres", "maioria-de-peoes", "atividade-do-rei", "setima-fileira"],
        critical_ply: 59, // 30. Re6!
        critical_title: "30.Te6! — Invasão decisiva das torres na 6ª e 7ª fileiras",
        critical_explanation: "Comentário original ChessForge: após 29.Bxd6 cxd6, 30.Te6! ataca d6 e prepara a dobra letal na 7ª fileira (36.Tc6+, 37.Td7, 39.Tcc7), convertendo a técnica de torres de forma impecável.",
        critical_acceptable_ucis: &["e1e6"],
        alt_at_ply: 49, // 25. gxf5
        alt_label: "25.gxf5 (abertura de linhas para as torres sobre o rei em e8)",
        alt_moves_san: "25. gxf5 fxe5 26. Re1 Bd6 27. Bxe5",
        alt_note: "Comentário original ChessForge: a abertura da coluna e ativa a torre branca com ganho decisivo de tempo sobre o rei preto.",
        cross_book_slug: "100-endgames-you-must-know",
        cross_academy_domain: "endgames",
        cross_academy_target: "rook_multi_pawn",
    },
    SeedGame {
        id: "hist-aronian-anand-wijk-2013",
        collection_id: "col-viswanathan-anand",
        title: "Levon Aronian vs. Viswanathan Anand (A Imortal de Anand — Wijk aan Zee, 2013)",
        white: "Levon Aronian",
        black: "Viswanathan Anand",
        white_slug: None,
        black_slug: Some("viswanathan-anand"),
        tournament_slug: "tata-steel-2013",
        event: "75º Torneio Tata Steel (Grupo A)",
        site: "Wijk aan Zee, Países Baixos",
        date_str: "2013.01.15",
        round: "4",
        result: "0-1",
        eco: "D47",
        opening_name: "Defesa Semi-Eslava, Variante Meran",
        pgn: "1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. Nc3 e6 5. e3 Nbd7 6. Bd3 dxc4 7. Bxc4 b5 8. Bd3 Bd6 9. O-O O-O 10. Qc2 Bb7 11. a3 Rc8 12. Ng5 c5 13. Nxh7 Ng4 14. f4 cxd4 15. exd4 Bc5 16. Be2 Nde5 17. Bxg4 Bxd4+ 18. Kh1 Nxg4 19. Nxf8 f5 20. Ng6 Qf6 21. h3 Qxg6 22. Qe2 Qh5 23. Qd3 Be3 0-1",
        historical_context: "Jogada na 4ª rodada do Tata Steel 2013 com as peças pretas contra um dos líderes do ranking mundial (2802 Elo), é frequentemente chamada de 'A Imortal de Anand': duas peças em tomada simultaneamente (15...Bc5! e 16...Cde5!!) esmagam o roque branco em apenas 23 lances.",
        plans: &[
            "Pretas: sacrificar o peão h7 e a torre em f8 para abrir todas as diagonais sobre o rei branco com 15...Bc5!, 16...Cde5!! e 19...f5!.",
            "Brancas: respeitar a abertura da diagonal a7–g1 antes de aceitar material na ala do rei.",
        ],
        themes: &["semi-eslava", "ataque-ao-rei", "diagonais-abertas", "sacrificio-de-peca", "calculo-preciso"],
        critical_ply: 32, // 16... Nde5!!
        critical_title: "16...Cde5!! — Golpe tático brilhante mantendo duas peças em tomada",
        critical_explanation: "Comentário original ChessForge: após 15...Bc5! 16.Be2, 16...Cde5!! ignora o ataque ao bispo c5 e abre passagem para ...Bxd4+ e ...Dh4/Df6; o lance final 23...Be3! fecha todas as defesas contra ...Dxh3#.",
        critical_acceptable_ucis: &["d7e5"],
        alt_at_ply: 46, // 23... Be3!
        alt_label: "23...Be3! (interferência final bloqueando a defesa de h3)",
        alt_moves_san: "23...Be3",
        alt_note: "Comentário original ChessForge: ameaçando ...Dxh3#, 23...Be3! impede 24.Tf3 ou 24.Dxe3 sem perder a dama ou sofrer mate.",
        cross_book_slug: "the-art-of-attack-in-chess",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "initiative",
    },
    SeedGame {
        id: "hist-carlsen-karjakin-wch-2016-tb4",
        collection_id: "col-magnus-carlsen",
        title: "Magnus Carlsen vs. Sergey Karjakin (Campeonato Mundial, 2016 — Desempate 4)",
        white: "Magnus Carlsen",
        black: "Sergey Karjakin",
        white_slug: Some("magnus-carlsen"),
        black_slug: None,
        tournament_slug: "wch-new-york-2016",
        event: "Match do Campeonato Mundial 2016 (Desempate Rápido)",
        site: "Nova York, EUA",
        date_str: "2016.11.30",
        round: "4",
        result: "1-0",
        eco: "B54",
        opening_name: "Defesa Siciliana",
        pgn: "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. f3 e5 6. Nb3 Be7 7. c4 a5 8. Be3 a4 9. Nc1 O-O 10. Nc3 Qa5 11. Qd2 Na6 12. Be2 Nc5 13. O-O Bd7 14. Rb1 Rfc8 15. b4 axb3 16. axb3 Qd8 17. Nd3 Ne6 18. Nb4 Bc6 19. Rfd1 h5 20. Bf1 h4 21. Qf2 Nd7 22. g3 Ra3 23. Bh3 Rca8 24. Nc2 R3a6 25. Nb4 Ra5 26. Nc2 b6 27. Rd2 Qc7 28. Rbd1 Bf8 29. gxh4 Nf4 30. Bxf4 exf4 31. Bxd7 Qxd7 32. Nb4 Ra3 33. Nxc6 Qxc6 34. Nb5 Rxb3 35. Nd4 Qxc4 36. Nxb3 Qxb3 37. Qe2 Be7 38. Kg2 Qe6 39. h5 Ra3 40. Rd3 Ra2 41. R3d2 Ra3 42. Rd3 Ra7 43. Rd5 Rc7 44. Qd2 Qf6 45. Rf5 Qh4 46. Rc1 Ra7 47. Qxf4 Ra2+ 48. Kh1 Qf2 49. Rc8+ Kh7 50. Qh6+ 1-0",
        historical_context: "Partida decisiva do desempate rápido do Campeonato Mundial em Nova York (30 de novembro de 2016, dia do 26º aniversário de Magnus Carlsen). Precisando apenas de empate para manter o título, Carlsen encerrou o match com o emblemático sacrifício de dama 50.Dh6+!!.",
        plans: &[
            "Brancas: consolidar a estrutura Maroczy c4/f3, controlar a casa d5, vencer qualidade na tática da ala da dama e encerrar com ataque direto ao roque.",
            "Pretas: buscar atividade dinâmica com as torres na coluna a e contrajogo em f2.",
        ],
        themes: &["maroczy", "sacrificio-de-dama", "mate-forcado", "siciliana", "campeonato-mundial"],
        critical_ply: 99, // 50. Qh6+!!
        critical_title: "50.Dh6+!! — O sacrifício de dama que selou o Campeonato Mundial de 2016",
        critical_explanation: "Comentário original ChessForge: 50.Dh6+!! força mate imediato em duas linhas: 50...Rxh6 51.Th8# ou 50...gxh6 51.Txf7#!",
        critical_acceptable_ucis: &["f4h6"],
        alt_at_ply: 97, // 49. Rc8+!
        alt_label: "49.Tc8+! (lance intermediário forçando o rei para h7 antes de Dh6+)",
        alt_moves_san: "49. Rc8+ Kh7 50. Qh6+",
        alt_note: "Comentário original ChessForge: antes de qualquer defesa contra ...Dg2#, o xeque na 8ª fileira sela a rede de mate forçado.",
        cross_book_slug: "chess-structures",
        cross_academy_domain: "strategy_academy",
        cross_academy_target: "maroczy",
    },
];

pub struct SeedStudy {
    pub id: &'static str,
    pub title: &'static str,
    pub composer: &'static str,
    pub year: &'static str,
    pub publication: &'static str,
    pub fen: &'static str,
    pub goal: &'static str,
    pub solution_uci: &'static [&'static str],
    pub commentary_original: &'static str,
    pub themes: &'static [&'static str],
}

pub const SEED_STUDIES: [SeedStudy; 4] = [
    SeedStudy {
        id: "study-saavedra-1895",
        title: "Estudo de Saavedra (Subpromoção a Torre)",
        composer: "Georges Barbier & Fernando Saavedra",
        year: "1895",
        publication: "Glasgow Weekly Citizen (domínio público)",
        fen: "8/8/1KP5/3r4/8/8/8/k7 w - - 0 1",
        goal: "win",
        solution_uci: &[
            "c6c7", "d5d6", "b6b5", "d6d5", "b5b4", "d5d4", "b4b3", "d4d3", "b3c2", "d3d4",
            "c7c8r", "d4a4", "c2b3",
        ],
        commentary_original: "Comentário original ChessForge: após descer em zigue-zague evitando os xeques laterais da torre, a promoção 6.c8=D? empataria por 6...Td4+! 7.Rb3 Tb4+! 8.Rxb4 afogado! A subpromoção 6.c8=T!! ameaça Ta8# e após 6...Ta4 7.Rb3! decide.",
        themes: &["subpromocao", "afogamento", "finais-de-torres", "estudo-classico"],
    },
    SeedStudy {
        id: "study-reti-1921",
        title: "Estudo de Réti (Geometria do Rei em Dois Frontes)",
        composer: "Richard Réti",
        year: "1921",
        publication: "Ostrauer Morgenzeitung (domínio público)",
        fen: "7K/8/k1P5/7p/8/8/8/8 w - - 0 1",
        goal: "draw",
        solution_uci: &["h8g7", "h5h4", "g7f6", "a6b6", "f6e5"],
        commentary_original: "Comentário original ChessForge: na geometria do tabuleiro de xadrez, a diagonal tem a mesma distância que a linha reta! Com 1.Rg7! o rei branco simultaneamente persegue o peão h e ameaça apoiar c6–c7.",
        themes: &["regra-do-quadrado", "finais-de-peoes", "geometria", "estudo-classico"],
    },
    SeedStudy {
        id: "study-lucena-1634",
        title: "Posição de Lucena (Construção da Ponte)",
        composer: "Alessandro Salvio (atribuição clássica a Lucena)",
        year: "1634",
        publication: "Il Puttino / Tratado clássico (domínio público)",
        fen: "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1",
        goal: "win",
        solution_uci: &["c1d1", "d8e7", "d1d4", "a2b2", "b8c7", "b2c2", "c7b6", "c2b2", "b6c6", "b2c2", "c6b5", "c2b2", "d4b4"],
        commentary_original: "Comentário original ChessForge: o método vencedor universal nos finais de torre + peão na 7ª fileira: 1.Td1+ afasta o rei adversário e 2.Td4! prepara a ponte na 4ª fileira contra os xeques verticais.",
        themes: &["lucena", "construcao-da-ponte", "finais-de-torres", "posicao-classica"],
    },
    SeedStudy {
        id: "study-philidor-1777",
        title: "Posição de Philidor (Defesa Passiva na 6ª Fileira + Xeques pela Retaguarda)",
        composer: "François-André Danican Philidor",
        year: "1777",
        publication: "Analyse du jeu des Échecs (domínio público)",
        fen: "4k3/8/4P3/4K3/8/r7/8/5R2 b - - 0 1",
        goal: "draw",
        solution_uci: &["a3a6", "e5f6", "a6b6", "f1a1", "b6b8", "a1a7"],
        commentary_original: "Comentário original ChessForge: a defesa fundamental de Philidor mantém a torre defensora na 3ª/6ª fileira (impedindo a entrada do rei inimigo) e só recua para dar xeques pela retaguarda após o avanço do peão.",
        themes: &["philidor", "defesa-de-finais", "finais-de-torres", "posicao-classica"],
    },
];

pub type ReplayedGamePgn = (String, Vec<String>, Vec<String>, Vec<String>);

pub fn verify_and_replay_game_pgn(pgn: &str) -> AppResult<ReplayedGamePgn> {
    let parsed =
        parse_pgn_mainline(pgn).map_err(|e| format!("PGN inválido na ChessForge Library: {e}"))?;
    let mut board: Board = parsed
        .root_fen
        .parse()
        .map_err(|_| "FEN inicial inválido no PGN.".to_owned())?;
    let mut fens = Vec::with_capacity(parsed.uci_moves.len() + 1);
    let mut ucis = Vec::with_capacity(parsed.uci_moves.len());
    let mut sans = Vec::with_capacity(parsed.uci_moves.len());
    fens.push(board.to_string());
    for raw in &parsed.uci_moves {
        let mv = parse_uci_move(&board, raw)
            .map_err(|_| format!("Lance UCI '{raw}' inválido no PGN da Library."))?;
        if !board.is_legal(mv) {
            return Err(format!("Lance UCI '{raw}' ilegal no PGN da Library."));
        }
        sans.push(move_to_san(&board, mv));
        ucis.push(move_to_standard_uci(&board, mv));
        board.play_unchecked(mv);
        fens.push(board.to_string());
    }
    Ok((parsed.root_fen, ucis, sans, fens))
}

/// Garante o seed idempotente da coleção inicial verificada da ChessForge Library.
/// Nunca sobrescreve favoritos, comentários do usuário, PDFs privados ou pacotes editoriais importados.
pub fn ensure_library_seeded(conn: &Connection) -> AppResult<()> {
    let existing_books: i64 = conn
        .query_row("SELECT COUNT(*) FROM library_reference_books", [], |r| {
            r.get(0)
        })
        .unwrap_or(0);
    if existing_books >= 14 {
        return Ok(());
    }

    let ts = LIBRARY_SEED_TIMESTAMP_MS;

    // 1. Autores institucionais e históricos
    let authors = [
        (
            "chessforge-editorial",
            CHESSFORGE_EDITORIAL_AUTHOR,
            "chessforge_editorial",
            "Equipe editorial do ChessForge responsável pelos comentários, planos estratégicos, exercícios e verificações originais em português brasileiro.",
            "Original ChessForge",
            "Original ChessForge",
            "public_open",
        ),
        (
            "jose-raul-capablanca-author",
            "José Raúl Capablanca",
            "historical_author",
            "Campeão Mundial (1921–1927) e autor de Chess Fundamentals (1921).",
            "Project Gutenberg #33870 / Registro Histórico",
            "Domínio público (obra de 1921)",
            "public_with_attribution",
        ),
        (
            "edward-lasker-author",
            "Edward Lasker",
            "historical_author",
            "Mestre internacional e autor de Chess Strategy (1915).",
            "Project Gutenberg #5614 / Registro Histórico",
            "Domínio público EUA (verificar vida+70 local)",
            "reference_metadata_only",
        ),
        (
            "j-du-mont-translator",
            "Julius du Mont",
            "translator",
            "Tradutor da edição inglesa de Chess Strategy (1915/1917).",
            "Project Gutenberg #5614 / Registro Histórico",
            "Domínio público EUA (verificar direitos de tradução local)",
            "reference_metadata_only",
        ),
        (
            "aron-nimzowitsch-author",
            "Aron Nimzowitsch",
            "historical_author",
            "Grande Mestre e teórico pioneiro do hipermodernismo, autor de Mein System (1925).",
            "Registro Bibliográfico Histórico",
            "Original alemão em domínio público; traduções protegidas",
            "reference_metadata_only",
        ),
    ];
    for (slug, name, role, bio, origin, lic, perm) in authors {
        conn.execute(
            "INSERT OR IGNORE INTO library_authors (slug, name, role, bio, origin, license, distribution_permission, imported_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![slug, name, role, bio, origin, lic, perm, ts],
        )
        .map_err(db_error)?;
    }

    // 2. Os 12 Grandes Mestres prioritários + coleções históricas (meta editorial total = 825 partidas)
    for p in &PRIORITY_PLAYERS {
        conn.execute(
            "INSERT OR IGNORE INTO library_players (
                slug, full_name, era, nationality, peak_title, world_champion_years,
                style_summary, target_games_goal, priority_rank, origin, license,
                distribution_permission, imported_at_ms
             ) VALUES (?1, ?2, ?3, ?4, 'GM', ?5, ?6, ?7, ?8, 'Registro biográfico factual ChessForge', 'Original ChessForge', 'public_open', ?9)",
            params![
                p.slug,
                p.full_name,
                p.era,
                p.nationality,
                p.world_champion_years,
                p.style_summary,
                p.target_games_goal,
                p.priority_rank,
                ts
            ],
        )
        .map_err(db_error)?;

        let col_id = format!("col-{}", p.slug);
        let col_title = format!("Coleção Histórica — {}", p.full_name);
        let col_desc = format!(
            "Seleção curada de partidas verificadas de {} (meta editorial de expansão: {} partidas autorizadas; comentários 100% originais ChessForge).",
            p.full_name, p.target_games_goal
        );
        conn.execute(
            "INSERT OR IGNORE INTO library_collections (
                id, slug, title, kind, description, target_games_goal, player_slug,
                themes_json, origin, author, edition, license, imported_at_ms,
                distribution_permission, jurisdiction_note, manifest_sha256
             ) VALUES (?1, ?2, ?3, 'gm_historical', ?4, ?5, ?6, '[\"historico\",\"grandes-mestres\"]', 'Curadoria ChessForge (fontes públicas verificadas)', ?7, 'Edição Inicial v1', ?8, ?9, 'public_with_attribution', 'Movimentos factuais em domínio público global; comentários 100% originais ChessForge.', '')",
            params![
                col_id,
                p.slug,
                col_title,
                col_desc,
                p.target_games_goal,
                p.slug,
                CHESSFORGE_EDITORIAL_AUTHOR,
                HISTORICAL_MOVES_LICENSE,
                ts
            ],
        )
        .map_err(db_error)?;
    }

    // Coleção de Estudos & Posições Clássicas
    conn.execute(
        "INSERT OR IGNORE INTO library_collections (
            id, slug, title, kind, description, target_games_goal, player_slug,
            themes_json, origin, author, edition, license, imported_at_ms,
            distribution_permission, jurisdiction_note, manifest_sha256
         ) VALUES ('col-classical-studies', 'classical-studies', 'Estudos & Posições Clássicas', 'studies', 'Estudos compostos históricos e posições teóricas verificadas (Saavedra, Réti, Lucena, Philidor) com comentários originais ChessForge.', 0, NULL, '[\"estudos\",\"finais\",\"classicos\"]', 'Acervo clássico em domínio público + comentários originais ChessForge', ?1, 'Edição v1', 'Domínio público (composições clássicas) + Original ChessForge (comentários)', ?2, 'public_open', 'Composições publicadas entre 1634 e 1921 em domínio público.', '')",
        params![CHESSFORGE_EDITORIAL_AUTHOR, ts],
    )
    .map_err(db_error)?;

    // 3. Torneios históricos verificados
    let tournaments = [
        ("paris-opera-1858", "Partida na Ópera de Paris (1858)", "Paris, França", "1858", "Partida de consulta", "Disputada em camarote da Ópera de Paris entre Paul Morphy e os aliados Duque de Brunswick e Conde Isouard."),
        ("lodz-1907", "Torneio de Łódź (1907)", "Łódź, Polônia", "1907", "Torneio magistral", "Evento em que Akiba Rubinstein produziu sua famosa vitória imortal contra Gersz Rotlewi."),
        ("new-york-1918", "Nova York / Manhattan Chess Club (1918)", "Nova York, EUA", "1918", "Partidas clássicas de clube", "Período de domínio de José Raúl Capablanca em Nova York antes do Campeonato Mundial de 1921."),
        ("avro-1938", "Torneio AVRO (1938)", "Países Baixos (várias cidades)", "1938", "Duplo todos-contra-todos (8 jogadores)", "Reuniu os oito melhores jogadores do mundo (Alekhine, Capablanca, Euwe, Botvinnik, Keres, Fine, Reshevsky, Flohr)."),
        ("wch-moscow-1960", "Campeonato Mundial de Xadrez (1960)", "Moscou, URSS", "1960", "Match de 24 partidas", "Match em que Mikhail Tal derrotou Mikhail Botvinnik por 12,5–8,5 tornando-se o 8º Campeão Mundial."),
        ("us-championship-1963", "Campeonato dos EUA (1963–64)", "Nova York, EUA", "1963", "Todos-contra-todos (12 jogadores)", "Campanha histórica de Bobby Fischer com pontuação perfeita de 11 vitórias em 11 partidas."),
        ("wch-moscow-1966", "Campeonato Mundial de Xadrez (1966)", "Moscou, URSS", "1966", "Match de 24 partidas", "Defesa de título bem-sucedida de Tigran Petrosian contra Boris Spassky (12,5–11,5)."),
        ("nice-olympiad-1974", "21ª Olimpíada de Xadrez (1974)", "Nice, França", "1974", "Olimpíada por equipes", "Ouro da URSS com Anatoly Karpov no tabuleiro 1, palco da célebre vitória sobre Unzicker."),
        ("wijk-aan-zee-1999", "Torneio Hoogovens (1999)", "Wijk aan Zee, Países Baixos", "1999", "Super-torneio (14 jogadores)", "Vencido por Garry Kasparov com 10/13, incluindo sua Imortal contra Veselin Topalov."),
        ("russia-vs-world-2002", "Match Rússia vs. Resto do Mundo (2002)", "Moscou, Rússia", "2002", "Match rápido por equipes", "Vitória do Resto do Mundo (52–48), marcado pelo triunfo de Judit Polgár sobre Garry Kasparov."),
        ("tata-steel-2013", "75º Torneio Tata Steel (2013)", "Wijk aan Zee, Países Baixos", "2013", "Super-torneio (14 jogadores)", "Edição memorável onde Viswanathan Anand produziu sua vitória imortal sobre Levon Aronian."),
        ("wch-new-york-2016", "Campeonato Mundial de Xadrez (2016)", "Nova York, EUA", "2016", "Match clássico (12) + desempate rápido (4)", "Magnus Carlsen manteve o título mundial contra Sergey Karjakin encerrando o desempate com 50.Dh6+!."),
    ];
    for (slug, name, loc, year, fmt, ctx) in tournaments {
        conn.execute(
            "INSERT OR IGNORE INTO library_tournaments (slug, name, location, year, format, historical_context, origin, license, distribution_permission, imported_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'Registro histórico factual verificado', 'Domínio público (fatos históricos) + síntese original ChessForge', 'public_open', ?7)",
            params![slug, name, loc, year, fmt, ctx, ts],
        )
        .map_err(db_error)?;
    }

    // 4. Os 14 Livros de Referência Obrigatórios (respeitando estritamente direitos autorais e jurisdições)
    for b in &REFERENCE_BOOKS {
        let themes_json = serde_json::to_string(b.themes).unwrap_or_else(|_| "[]".into());
        let domains_json = serde_json::to_string(b.cross_domains).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT OR IGNORE INTO library_reference_books (
                slug, title, author_name, translator_or_editor, first_published_year, edition,
                isbn_or_ref, open_source_url, copyright_status, license, distribution_permission,
                jurisdiction_note, origin, themes_json, pedagogical_summary,
                cross_academy_domains_json, imported_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'Catálogo Bibliográfico ChessForge', ?13, ?14, ?15, ?16)",
            params![
                b.slug,
                b.title,
                b.author_name,
                b.translator_or_editor,
                b.first_published_year,
                b.edition,
                b.isbn_or_ref,
                b.open_source_url,
                b.copyright_status,
                b.license,
                b.distribution_permission,
                b.jurisdiction_note,
                themes_json,
                b.pedagogical_summary,
                domains_json,
                ts
            ],
        )
        .map_err(db_error)?;
    }

    // 5. As 12 partidas históricas verificadas (1 por GM prioritário), comentários 100% originais ChessForge,
    //    exercícios derivados, diagramas e referências cruzadas.
    for g in &SEED_GAMES {
        let (init_fen, ucis, sans, fens) = verify_and_replay_game_pgn(g.pgn)?;
        let crit_idx = g.critical_ply.saturating_sub(1);
        if crit_idx >= ucis.len() {
            return Err(format!(
                "critical_ply {} fora do alcance da partida {}",
                g.critical_ply, g.id
            ));
        }
        let crit_fen_before = fens[crit_idx].clone();
        let crit_move_uci = ucis[crit_idx].clone();
        let crit_move_san = sans[crit_idx].clone();

        // Verifica legalidade dos lances aceitáveis no momento crítico
        let crit_board: Board = crit_fen_before
            .parse()
            .map_err(|_| format!("FEN crítico inválido em {}", g.id))?;
        let side_str = if crit_board.side_to_move() == Color::White {
            "white"
        } else {
            "black"
        };
        let mut acceptable_ucis = Vec::new();
        for u in g.critical_acceptable_ucis {
            let mv = parse_uci_move(&crit_board, u)
                .map_err(|_| format!("Lance crítico '{u}' inválido em {}", g.id))?;
            if !crit_board.is_legal(mv) {
                return Err(format!("Lance crítico '{u}' ilegal em {}", g.id));
            }
            acceptable_ucis.push(move_to_standard_uci(&crit_board, mv));
        }
        if !acceptable_ucis
            .iter()
            .any(|u| u.eq_ignore_ascii_case(&crit_move_uci))
        {
            acceptable_ucis.insert(0, crit_move_uci.clone());
        }

        let critical_moments = vec![LibraryGameCriticalMoment {
            ply: g.critical_ply,
            move_san: crit_move_san.clone(),
            move_uci: crit_move_uci.clone(),
            fen_before: crit_fen_before.clone(),
            title: g.critical_title.to_owned(),
            explanation_original: g.critical_explanation.to_owned(),
            acceptable_moves_uci: acceptable_ucis.clone(),
        }];
        let variations = vec![LibraryGameVariation {
            at_ply: g.alt_at_ply,
            label: g.alt_label.to_owned(),
            moves_san: g.alt_moves_san.to_owned(),
            note_original: g.alt_note.to_owned(),
        }];

        let moves_uci_json = serde_json::to_string(&ucis).unwrap_or_else(|_| "[]".into());
        let plans_json = serde_json::to_string(g.plans).unwrap_or_else(|_| "[]".into());
        let crit_json = serde_json::to_string(&critical_moments).unwrap_or_else(|_| "[]".into());
        let var_json = serde_json::to_string(&variations).unwrap_or_else(|_| "[]".into());
        let themes_json = serde_json::to_string(g.themes).unwrap_or_else(|_| "[]".into());

        conn.execute(
            "INSERT OR IGNORE INTO library_games (
                id, collection_id, title, white, black, white_slug, black_slug, tournament_slug,
                event, site, date_str, round, result, eco, opening_name,
                pgn, initial_fen, moves_uci_json, ply_count,
                historical_context, commentary_author, plans_json, critical_moments_json,
                variations_json, themes_json,
                origin, author, edition, license, imported_at_ms, distribution_permission,
                jurisdiction_note, editorial_status
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                ?16, ?17, ?18, ?19,
                ?20, ?21, ?22, ?23,
                ?24, ?25,
                'Acervo Histórico Verificado (fatos em domínio público) + Editorial ChessForge',
                ?21, 'Coleção Curada v1', ?26, ?27, 'public_with_attribution',
                'Sequência factual de lances históricos em domínio público; comentários, planos e exercícios 100% originais ChessForge (não atribuídos aos jogadores históricos).',
                'published'
             )",
            params![
                g.id,
                g.collection_id,
                g.title,
                g.white,
                g.black,
                g.white_slug,
                g.black_slug,
                g.tournament_slug,
                g.event,
                g.site,
                g.date_str,
                g.round,
                g.result,
                g.eco,
                g.opening_name,
                g.pgn,
                init_fen,
                moves_uci_json,
                ucis.len() as i64,
                g.historical_context,
                CHESSFORGE_EDITORIAL_AUTHOR,
                plans_json,
                crit_json,
                var_json,
                themes_json,
                HISTORICAL_MOVES_LICENSE,
                ts
            ],
        )
        .map_err(db_error)?;

        // Comentário editorial original no lance crítico (explicitamente atribuído ao ChessForge, nunca ao GM!)
        let has_editorial_comment: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM library_comments WHERE item_kind = 'game' AND item_id = ?1 AND is_user_comment = 0",
                params![g.id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if has_editorial_comment == 0 {
            conn.execute(
                "INSERT INTO library_comments (item_kind, item_id, ply, author_label, is_user_comment, body, variation_san, created_at_ms, updated_at_ms)
                 VALUES ('game', ?1, ?2, ?3, 0, ?4, ?5, ?6, ?6)",
                params![
                    g.id,
                    g.critical_ply as i64,
                    CHESSFORGE_EDITORIAL_AUTHOR,
                    g.critical_explanation,
                    g.alt_moves_san,
                    ts
                ],
            )
            .map_err(db_error)?;
        }

        // Exercício derivado do momento crítico
        let ex_id = format!("ex-{}", g.id);
        let ex_prompt = format!(
            "Momento crítico de {} ({}): encontre o lance decisivo jogado na partida!",
            g.title, g.date_str
        );
        let acc_json = serde_json::to_string(&acceptable_ucis).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT OR IGNORE INTO library_exercises (
                id, source_kind, source_id, title, fen, side_to_move, prompt,
                best_move_uci, best_move_san, acceptable_moves_uci_json, explanation_original,
                themes_json, origin, author, license, imported_at_ms, distribution_permission
             ) VALUES (?1, 'game', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'Derivado de partida histórica verificada', ?12, ?13, ?14, 'public_with_attribution')",
            params![
                ex_id,
                g.id,
                g.critical_title,
                crit_fen_before,
                side_str,
                ex_prompt,
                crit_move_uci,
                crit_move_san,
                acc_json,
                g.critical_explanation,
                themes_json,
                CHESSFORGE_EDITORIAL_AUTHOR,
                HISTORICAL_MOVES_LICENSE,
                ts
            ],
        )
        .map_err(db_error)?;

        // Diagrama verificado do momento crítico
        let diag_id = format!("diag-{}", g.id);
        conn.execute(
            "INSERT OR IGNORE INTO library_diagrams (
                id, source_kind, source_id, title, fen, caption, themes_json,
                origin, author, edition, license, imported_at_ms, distribution_permission
             ) VALUES (?1, 'game', ?2, ?3, ?4, ?5, ?6, 'Posição histórica verificada', ?7, 'Coleção v1', ?8, ?9, 'public_with_attribution')",
            params![
                diag_id,
                g.id,
                g.critical_title,
                crit_fen_before,
                g.critical_explanation,
                themes_json,
                CHESSFORGE_EDITORIAL_AUTHOR,
                HISTORICAL_MOVES_LICENSE,
                ts
            ],
        )
        .map_err(db_error)?;

        // Referências cruzadas (partida -> livro de referência e partida -> academia)
        conn.execute(
            "INSERT OR IGNORE INTO library_cross_refs (from_kind, from_id, to_kind, to_id, relation_label)
             VALUES ('game', ?1, 'book', ?2, 'Obra de referência relacionada')",
            params![g.id, g.cross_book_slug],
        )
        .map_err(db_error)?;
        conn.execute(
            "INSERT OR IGNORE INTO library_cross_refs (from_kind, from_id, to_kind, to_id, relation_label)
             VALUES ('game', ?1, ?2, ?3, 'Conceito conectado nas Academias ChessForge')",
            params![g.id, g.cross_academy_domain, g.cross_academy_target],
        )
        .map_err(db_error)?;
    }

    // 6. Os 4 estudos compostos / posições clássicas verificadas via cozy-chess
    for st in &SEED_STUDIES {
        let mut b: Board = st
            .fen
            .parse()
            .map_err(|_| format!("FEN inválido no estudo {}", st.id))?;
        let mut sol_uci = Vec::new();
        let mut sol_san = Vec::new();
        for u in st.solution_uci {
            let mv = parse_uci_move(&b, u)
                .map_err(|_| format!("Lance '{u}' inválido no estudo {}", st.id))?;
            if !b.is_legal(mv) {
                return Err(format!("Lance '{u}' ilegal no estudo {}", st.id));
            }
            sol_san.push(move_to_san(&b, mv));
            sol_uci.push(move_to_standard_uci(&b, mv));
            b.play_unchecked(mv);
        }
        let uci_json = serde_json::to_string(&sol_uci).unwrap_or_else(|_| "[]".into());
        let san_json = serde_json::to_string(&sol_san).unwrap_or_else(|_| "[]".into());
        let themes_json = serde_json::to_string(st.themes).unwrap_or_else(|_| "[]".into());

        conn.execute(
            "INSERT OR IGNORE INTO library_studies (
                id, collection_id, title, composer, year, publication, fen, goal,
                solution_uci_json, solution_san_json, commentary_original, themes_json,
                origin, author, edition, license, imported_at_ms, distribution_permission,
                jurisdiction_note
             ) VALUES (?1, 'col-classical-studies', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?5, ?12, 'Clássico verificado', 'Domínio público (posição clássica) + Comentário original ChessForge', ?13, 'public_open', 'Estudo/posição clássica publicada antes de 1922 em domínio público.')",
            params![
                st.id,
                st.title,
                st.composer,
                st.year,
                st.publication,
                st.fen,
                st.goal,
                uci_json,
                san_json,
                st.commentary_original,
                themes_json,
                CHESSFORGE_EDITORIAL_AUTHOR,
                ts
            ],
        )
        .map_err(db_error)?;
    }

    Ok(())
}
