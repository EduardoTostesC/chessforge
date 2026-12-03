pub mod catalog_seed;
pub mod editorial;
pub mod notation;
pub mod private_pdf;
pub mod schema;

use std::{collections::HashSet, path::Path};

use cozy_chess::{
    util::{parse_san_move, parse_uci_move},
    Board,
};
use rusqlite::{params, OptionalExtension};

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    persistence::{connect, db_error, fold_search_text},
    AppResult,
};

use catalog_seed::{ensure_library_seeded, verify_and_replay_game_pgn, OPEN_SOURCES_POLICY_NOTE};
use schema::{
    AddLibraryCommentRequest, LibraryAuthorView, LibraryCollectionView, LibraryCommentView,
    LibraryCrossRefView, LibraryDiagramView, LibraryExerciseView, LibraryGameCriticalMoment,
    LibraryGameDetail, LibraryGameSummary, LibraryGameVariation, LibraryGuessMoveRequest,
    LibraryGuessMoveResult, LibraryOverview, LibraryPlayerView, LibraryProvenance,
    LibraryReferenceBookView, LibrarySearchRequest, LibraryStudyProgressView, LibraryStudyView,
    LibraryTournamentView, UpdateLibraryProgressRequest,
};

fn can_export_permission(perm: &str) -> bool {
    matches!(perm, "public_open" | "public_with_attribution")
}

fn load_favorites_set(conn: &rusqlite::Connection) -> AppResult<HashSet<(String, String)>> {
    let mut stmt = conn
        .prepare("SELECT item_kind, item_id FROM library_favorites")
        .map_err(db_error)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(db_error)?;
    let mut set = HashSet::new();
    for r in rows {
        set.insert(r.map_err(db_error)?);
    }
    Ok(set)
}

fn load_progress(
    conn: &rusqlite::Connection,
    item_kind: &str,
    item_id: &str,
) -> AppResult<LibraryStudyProgressView> {
    let row = conn
        .query_row(
            "SELECT status, progress_pct, last_ply, last_page, guess_attempts, guess_hits, personal_notes, updated_at_ms
             FROM library_study_progress
             WHERE item_kind = ?1 AND item_id = ?2",
            params![item_kind, item_id],
            |r| {
                Ok(LibraryStudyProgressView {
                    item_kind: item_kind.to_owned(),
                    item_id: item_id.to_owned(),
                    status: r.get(0)?,
                    progress_pct: r.get(1)?,
                    last_ply: r.get(2)?,
                    last_page: r.get(3)?,
                    guess_attempts: r.get(4)?,
                    guess_hits: r.get(5)?,
                    personal_notes: r.get(6)?,
                    updated_at_ms: r.get(7)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(row.unwrap_or(LibraryStudyProgressView {
        item_kind: item_kind.to_owned(),
        item_id: item_id.to_owned(),
        status: "not_started".to_owned(),
        progress_pct: 0.0,
        last_ply: 0,
        last_page: 1,
        guess_attempts: 0,
        guess_hits: 0,
        personal_notes: String::new(),
        updated_at_ms: 0,
    }))
}

fn text_matches(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    fold_search_text(haystack).contains(needle)
}

pub fn search_library_overview(
    db_path: &Path,
    req: LibrarySearchRequest,
) -> AppResult<LibraryOverview> {
    let conn = connect(db_path)?;
    ensure_library_seeded(&conn)?;

    let favs = load_favorites_set(&conn)?;
    let q = fold_search_text(req.query.trim());
    let theme_q = fold_search_text(req.theme.trim());
    let player_filter = req.player_slug.trim().to_ascii_lowercase();

    // 1. Coleções
    let mut collections = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT c.id, c.slug, c.title, c.kind, c.description, c.target_games_goal,
                        c.player_slug, c.themes_json, c.origin, c.author, c.edition, c.license,
                        c.imported_at_ms, c.distribution_permission, c.jurisdiction_note,
                        (SELECT COUNT(*) FROM library_games g WHERE g.collection_id = c.id) AS gcount
                 FROM library_collections c
                 ORDER BY c.target_games_goal DESC, c.title ASC",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                let id: String = r.get(0)?;
                let themes_json: String = r.get(7)?;
                Ok(LibraryCollectionView {
                    is_favorite: favs.contains(&("collection".to_owned(), id.clone())),
                    id,
                    slug: r.get(1)?,
                    title: r.get(2)?,
                    kind: r.get(3)?,
                    description: r.get(4)?,
                    target_games_goal: r.get(5)?,
                    player_slug: r.get(6)?,
                    themes: serde_json::from_str(&themes_json).unwrap_or_default(),
                    provenance: LibraryProvenance {
                        origin: r.get(8)?,
                        author: r.get(9)?,
                        edition: r.get(10)?,
                        license: r.get(11)?,
                        imported_at_ms: r.get(12)?,
                        distribution_permission: r.get(13)?,
                        jurisdiction_note: r.get(14)?,
                    },
                    actual_games_count: r.get::<_, i64>(15)?.max(0) as usize,
                })
            })
            .map_err(db_error)?
        {
            let item = r.map_err(db_error)?;
            if req.only_favorites && !item.is_favorite {
                continue;
            }
            if !q.is_empty() && !text_matches(&format!("{} {}", item.title, item.description), &q) {
                continue;
            }
            collections.push(item);
        }
    }

    // 2. Jogadores (12 GMs prioritários)
    let mut players = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT p.slug, p.full_name, p.era, p.nationality, p.peak_title, p.world_champion_years,
                        p.style_summary, p.target_games_goal, p.priority_rank, p.origin, p.license,
                        p.distribution_permission, p.imported_at_ms,
                        (SELECT COUNT(*) FROM library_games g WHERE g.white_slug = p.slug OR g.black_slug = p.slug) AS cnt
                 FROM library_players p
                 ORDER BY p.priority_rank ASC",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                let slug: String = r.get(0)?;
                Ok(LibraryPlayerView {
                    is_favorite: favs.contains(&("player".to_owned(), slug.clone())),
                    slug,
                    full_name: r.get(1)?,
                    era: r.get(2)?,
                    nationality: r.get(3)?,
                    peak_title: r.get(4)?,
                    world_champion_years: r.get(5)?,
                    style_summary: r.get(6)?,
                    target_games_goal: r.get(7)?,
                    priority_rank: r.get(8)?,
                    provenance: LibraryProvenance {
                        origin: r.get(9)?,
                        author: "Equipe Editorial ChessForge".into(),
                        edition: String::new(),
                        license: r.get(10)?,
                        imported_at_ms: r.get(12)?,
                        distribution_permission: r.get(11)?,
                        jurisdiction_note: String::new(),
                    },
                    available_games_count: r.get::<_, i64>(13)?.max(0) as usize,
                })
            })
            .map_err(db_error)?
        {
            let item = r.map_err(db_error)?;
            if req.only_favorites && !item.is_favorite {
                continue;
            }
            if !q.is_empty()
                && !text_matches(
                    &format!(
                        "{} {} {}",
                        item.full_name, item.nationality, item.style_summary
                    ),
                    &q,
                )
            {
                continue;
            }
            players.push(item);
        }
    }

    // 3. Autores
    let mut authors = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT slug, name, role, bio, origin, license, distribution_permission, imported_at_ms
                 FROM library_authors ORDER BY name ASC",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                Ok(LibraryAuthorView {
                    slug: r.get(0)?,
                    name: r.get(1)?,
                    role: r.get(2)?,
                    bio: r.get(3)?,
                    provenance: LibraryProvenance {
                        origin: r.get(4)?,
                        author: r.get::<_, String>(1)?,
                        edition: String::new(),
                        license: r.get(5)?,
                        imported_at_ms: r.get(7)?,
                        distribution_permission: r.get(6)?,
                        jurisdiction_note: String::new(),
                    },
                })
            })
            .map_err(db_error)?
        {
            let item = r.map_err(db_error)?;
            if !q.is_empty() && !text_matches(&format!("{} {}", item.name, item.bio), &q) {
                continue;
            }
            authors.push(item);
        }
    }

    // 4. Torneios
    let mut tournaments = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT t.slug, t.name, t.location, t.year, t.format, t.historical_context,
                        t.origin, t.license, t.distribution_permission, t.imported_at_ms,
                        (SELECT COUNT(*) FROM library_games g WHERE g.tournament_slug = t.slug) AS cnt
                 FROM library_tournaments t
                 ORDER BY t.year ASC, t.name ASC",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                Ok(LibraryTournamentView {
                    slug: r.get(0)?,
                    name: r.get(1)?,
                    location: r.get(2)?,
                    year: r.get(3)?,
                    format: r.get(4)?,
                    historical_context: r.get(5)?,
                    provenance: LibraryProvenance {
                        origin: r.get(6)?,
                        author: "Equipe Editorial ChessForge".into(),
                        edition: String::new(),
                        license: r.get(7)?,
                        imported_at_ms: r.get(9)?,
                        distribution_permission: r.get(8)?,
                        jurisdiction_note: String::new(),
                    },
                    games_count: r.get::<_, i64>(10)?.max(0) as usize,
                })
            })
            .map_err(db_error)?
        {
            let item = r.map_err(db_error)?;
            if !q.is_empty()
                && !text_matches(
                    &format!(
                        "{} {} {} {}",
                        item.name, item.location, item.year, item.historical_context
                    ),
                    &q,
                )
            {
                continue;
            }
            tournaments.push(item);
        }
    }

    // 5. Livros de referência (14 obrigatórios)
    let mut reference_books = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT slug, title, author_name, translator_or_editor, first_published_year,
                        edition, isbn_or_ref, open_source_url, copyright_status, license,
                        distribution_permission, jurisdiction_note, origin, themes_json,
                        pedagogical_summary, cross_academy_domains_json, imported_at_ms
                 FROM library_reference_books
                 ORDER BY title ASC",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                let slug: String = r.get(0)?;
                let themes_json: String = r.get(13)?;
                let domains_json: String = r.get(15)?;
                Ok(LibraryReferenceBookView {
                    is_favorite: favs.contains(&("book".to_owned(), slug.clone())),
                    slug,
                    title: r.get(1)?,
                    author_name: r.get(2)?,
                    translator_or_editor: r.get(3)?,
                    first_published_year: r.get(4)?,
                    edition: r.get(5)?,
                    isbn_or_ref: r.get(6)?,
                    open_source_url: r.get(7)?,
                    copyright_status: r.get(8)?,
                    provenance: LibraryProvenance {
                        origin: r.get(12)?,
                        author: r.get::<_, String>(2)?,
                        edition: r.get::<_, String>(5)?,
                        license: r.get(9)?,
                        imported_at_ms: r.get(16)?,
                        distribution_permission: r.get(10)?,
                        jurisdiction_note: r.get(11)?,
                    },
                    themes: serde_json::from_str(&themes_json).unwrap_or_default(),
                    pedagogical_summary: r.get(14)?,
                    cross_academy_domains: serde_json::from_str(&domains_json).unwrap_or_default(),
                    progress_status: "not_started".into(),
                    personal_notes: String::new(),
                })
            })
            .map_err(db_error)?
        {
            let mut item = r.map_err(db_error)?;
            let prog = load_progress(&conn, "book", &item.slug)?;
            item.progress_status = prog.status;
            item.personal_notes = prog.personal_notes;
            if req.only_favorites && !item.is_favorite {
                continue;
            }
            if !theme_q.is_empty()
                && !item
                    .themes
                    .iter()
                    .any(|t| fold_search_text(t).contains(&theme_q))
            {
                continue;
            }
            if !q.is_empty()
                && !text_matches(
                    &format!(
                        "{} {} {} {}",
                        item.title, item.author_name, item.pedagogical_summary, item.isbn_or_ref
                    ),
                    &q,
                )
            {
                continue;
            }
            reference_books.push(item);
        }
    }

    // 6. Partidas históricas
    let mut games = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, collection_id, title, white, black, white_slug, black_slug,
                        tournament_slug, event, site, date_str, round, result, eco, opening_name,
                        ply_count, commentary_author, themes_json, origin, author, edition,
                        license, imported_at_ms, distribution_permission, jurisdiction_note,
                        editorial_status
                 FROM library_games
                 ORDER BY date_str ASC, title ASC",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                let id: String = r.get(0)?;
                let themes_json: String = r.get(17)?;
                let perm: String = r.get(23)?;
                Ok(LibraryGameSummary {
                    is_favorite: favs.contains(&("game".to_owned(), id.clone())),
                    can_export_pgn: can_export_permission(&perm),
                    id,
                    collection_id: r.get(1)?,
                    title: r.get(2)?,
                    white: r.get(3)?,
                    black: r.get(4)?,
                    white_slug: r.get(5)?,
                    black_slug: r.get(6)?,
                    tournament_slug: r.get(7)?,
                    event: r.get(8)?,
                    site: r.get(9)?,
                    date_str: r.get(10)?,
                    round: r.get(11)?,
                    result: r.get(12)?,
                    eco: r.get(13)?,
                    opening_name: r.get(14)?,
                    ply_count: r.get(15)?,
                    commentary_author: r.get(16)?,
                    themes: serde_json::from_str(&themes_json).unwrap_or_default(),
                    provenance: LibraryProvenance {
                        origin: r.get(18)?,
                        author: r.get(19)?,
                        edition: r.get(20)?,
                        license: r.get(21)?,
                        imported_at_ms: r.get(22)?,
                        distribution_permission: perm,
                        jurisdiction_note: r.get(24)?,
                    },
                    editorial_status: r.get(25)?,
                    progress_pct: 0.0,
                    progress_status: "not_started".into(),
                })
            })
            .map_err(db_error)?
        {
            let mut item = r.map_err(db_error)?;
            let prog = load_progress(&conn, "game", &item.id)?;
            item.progress_pct = prog.progress_pct;
            item.progress_status = prog.status;
            if req.only_favorites && !item.is_favorite {
                continue;
            }
            if !player_filter.is_empty() {
                let mw = item
                    .white_slug
                    .as_deref()
                    .is_some_and(|s| s == player_filter);
                let mb = item
                    .black_slug
                    .as_deref()
                    .is_some_and(|s| s == player_filter);
                if !mw && !mb {
                    continue;
                }
            }
            if !theme_q.is_empty()
                && !item
                    .themes
                    .iter()
                    .any(|t| fold_search_text(t).contains(&theme_q))
            {
                continue;
            }
            if !q.is_empty()
                && !text_matches(
                    &format!(
                        "{} {} {} {} {} {} {}",
                        item.title,
                        item.white,
                        item.black,
                        item.event,
                        item.eco,
                        item.opening_name,
                        item.themes.join(" ")
                    ),
                    &q,
                )
            {
                continue;
            }
            games.push(item);
        }
    }

    // 7. Estudos
    let mut studies = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, collection_id, title, composer, year, publication, fen, goal,
                        solution_uci_json, solution_san_json, commentary_original, themes_json,
                        origin, author, edition, license, imported_at_ms, distribution_permission,
                        jurisdiction_note
                 FROM library_studies
                 ORDER BY year ASC",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                let id: String = r.get(0)?;
                let uci_j: String = r.get(8)?;
                let san_j: String = r.get(9)?;
                let th_j: String = r.get(11)?;
                Ok(LibraryStudyView {
                    is_favorite: favs.contains(&("study".to_owned(), id.clone())),
                    id,
                    collection_id: r.get(1)?,
                    title: r.get(2)?,
                    composer: r.get(3)?,
                    year: r.get(4)?,
                    publication: r.get(5)?,
                    fen: r.get(6)?,
                    goal: r.get(7)?,
                    solution_uci: serde_json::from_str(&uci_j).unwrap_or_default(),
                    solution_san: serde_json::from_str(&san_j).unwrap_or_default(),
                    commentary_original: r.get(10)?,
                    themes: serde_json::from_str(&th_j).unwrap_or_default(),
                    provenance: LibraryProvenance {
                        origin: r.get(12)?,
                        author: r.get(13)?,
                        edition: r.get(14)?,
                        license: r.get(15)?,
                        imported_at_ms: r.get(16)?,
                        distribution_permission: r.get(17)?,
                        jurisdiction_note: r.get(18)?,
                    },
                    progress_status: "not_started".into(),
                })
            })
            .map_err(db_error)?
        {
            let mut item = r.map_err(db_error)?;
            item.progress_status = load_progress(&conn, "study", &item.id)?.status;
            if req.only_favorites && !item.is_favorite {
                continue;
            }
            if !q.is_empty()
                && !text_matches(
                    &format!(
                        "{} {} {}",
                        item.title, item.composer, item.commentary_original
                    ),
                    &q,
                )
            {
                continue;
            }
            studies.push(item);
        }
    }

    // 8. Exercícios derivados
    let mut exercises = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, source_kind, source_id, title, fen, side_to_move, prompt,
                        best_move_uci, best_move_san, acceptable_moves_uci_json, explanation_original,
                        themes_json, origin, author, license, imported_at_ms, distribution_permission
                 FROM library_exercises",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                let id: String = r.get(0)?;
                let acc_j: String = r.get(9)?;
                let th_j: String = r.get(11)?;
                Ok(LibraryExerciseView {
                    is_favorite: favs.contains(&("exercise".to_owned(), id.clone())),
                    id,
                    source_kind: r.get(1)?,
                    source_id: r.get(2)?,
                    title: r.get(3)?,
                    fen: r.get(4)?,
                    side_to_move: r.get(5)?,
                    prompt: r.get(6)?,
                    best_move_uci: r.get(7)?,
                    best_move_san: r.get(8)?,
                    acceptable_moves_uci: serde_json::from_str(&acc_j).unwrap_or_default(),
                    explanation_original: r.get(10)?,
                    themes: serde_json::from_str(&th_j).unwrap_or_default(),
                    provenance: LibraryProvenance {
                        origin: r.get(12)?,
                        author: r.get(13)?,
                        edition: String::new(),
                        license: r.get(14)?,
                        imported_at_ms: r.get(15)?,
                        distribution_permission: r.get(16)?,
                        jurisdiction_note: String::new(),
                    },
                })
            })
            .map_err(db_error)?
        {
            let item = r.map_err(db_error)?;
            if req.only_favorites && !item.is_favorite {
                continue;
            }
            if !q.is_empty() && !text_matches(&format!("{} {}", item.title, item.prompt), &q) {
                continue;
            }
            exercises.push(item);
        }
    }

    // 9. Diagramas verificados
    let mut diagrams = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, source_kind, source_id, title, fen, caption, themes_json,
                        origin, author, edition, license, imported_at_ms, distribution_permission
                 FROM library_diagrams",
            )
            .map_err(db_error)?;
        for r in stmt
            .query_map([], |r| {
                let id: String = r.get(0)?;
                let th_j: String = r.get(6)?;
                Ok(LibraryDiagramView {
                    is_favorite: favs.contains(&("diagram".to_owned(), id.clone())),
                    id,
                    source_kind: r.get(1)?,
                    source_id: r.get(2)?,
                    title: r.get(3)?,
                    fen: r.get(4)?,
                    caption: r.get(5)?,
                    themes: serde_json::from_str(&th_j).unwrap_or_default(),
                    provenance: LibraryProvenance {
                        origin: r.get(7)?,
                        author: r.get(8)?,
                        edition: r.get(9)?,
                        license: r.get(10)?,
                        imported_at_ms: r.get(11)?,
                        distribution_permission: r.get(12)?,
                        jurisdiction_note: String::new(),
                    },
                })
            })
            .map_err(db_error)?
        {
            let item = r.map_err(db_error)?;
            if req.only_favorites && !item.is_favorite {
                continue;
            }
            if !q.is_empty() && !text_matches(&format!("{} {}", item.title, item.caption), &q) {
                continue;
            }
            diagrams.push(item);
        }
    }

    let editorial_goal_games: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(target_games_goal), 0) FROM library_collections WHERE kind = 'gm_historical'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(825);
    let published_historical_games: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM library_games WHERE editorial_status = 'published'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let private_pdfs_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM library_private_pdfs", [], |r| {
            r.get(0)
        })
        .unwrap_or(0);

    Ok(LibraryOverview {
        editorial_goal_games,
        published_historical_games: published_historical_games.max(0) as usize,
        collections_count: collections.len(),
        players_count: players.len(),
        authors_count: authors.len(),
        tournaments_count: tournaments.len(),
        reference_books_count: reference_books.len(),
        studies_count: studies.len(),
        exercises_count: exercises.len(),
        diagrams_count: diagrams.len(),
        private_pdfs_count: private_pdfs_count.max(0) as usize,
        favorites_count: favs.len(),
        collections,
        players,
        authors,
        tournaments,
        reference_books,
        games,
        studies,
        exercises,
        diagrams,
        open_sources_policy_note: OPEN_SOURCES_POLICY_NOTE.to_owned(),
    })
}

pub fn get_library_game_detail(db_path: &Path, game_id: &str) -> AppResult<LibraryGameDetail> {
    let conn = connect(db_path)?;
    ensure_library_seeded(&conn)?;
    let favs = load_favorites_set(&conn)?;

    let row = conn
        .query_row(
            "SELECT id, collection_id, title, white, black, white_slug, black_slug,
                    tournament_slug, event, site, date_str, round, result, eco, opening_name,
                    pgn, ply_count, historical_context, commentary_author, plans_json,
                    critical_moments_json, variations_json, themes_json, origin, author, edition,
                    license, imported_at_ms, distribution_permission, jurisdiction_note,
                    editorial_status
             FROM library_games
             WHERE id = ?1",
            params![game_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, String>(11)?,
                    r.get::<_, String>(12)?,
                    r.get::<_, String>(13)?,
                    r.get::<_, String>(14)?,
                    r.get::<_, String>(15)?,
                    r.get::<_, i64>(16)?,
                    r.get::<_, String>(17)?,
                    r.get::<_, String>(18)?,
                    r.get::<_, String>(19)?,
                    r.get::<_, String>(20)?,
                    r.get::<_, String>(21)?,
                    r.get::<_, String>(22)?,
                    r.get::<_, String>(23)?,
                    r.get::<_, String>(24)?,
                    r.get::<_, String>(25)?,
                    r.get::<_, String>(26)?,
                    r.get::<_, i64>(27)?,
                    r.get::<_, String>(28)?,
                    r.get::<_, String>(29)?,
                    r.get::<_, String>(30)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?
        .ok_or_else(|| format!("Partida '{game_id}' não encontrada na ChessForge Library."))?;

    let (initial_fen, moves_uci, moves_san, fens_by_ply) = verify_and_replay_game_pgn(&row.15)?;
    let progress = load_progress(&conn, "game", game_id)?;

    let summary = LibraryGameSummary {
        id: row.0.clone(),
        collection_id: row.1,
        title: row.2,
        white: row.3,
        black: row.4,
        white_slug: row.5,
        black_slug: row.6,
        tournament_slug: row.7,
        event: row.8,
        site: row.9,
        date_str: row.10,
        round: row.11,
        result: row.12,
        eco: row.13,
        opening_name: row.14,
        ply_count: row.16,
        commentary_author: row.18,
        themes: serde_json::from_str(&row.22).unwrap_or_default(),
        provenance: LibraryProvenance {
            origin: row.23,
            author: row.24,
            edition: row.25,
            license: row.26,
            imported_at_ms: row.27,
            distribution_permission: row.28.clone(),
            jurisdiction_note: row.29,
        },
        editorial_status: row.30,
        is_favorite: favs.contains(&("game".to_owned(), row.0)),
        progress_pct: progress.progress_pct,
        progress_status: progress.status.clone(),
        can_export_pgn: can_export_permission(&row.28),
    };

    // Comentários (editoriais originais ChessForge + comentários pessoais do usuário)
    let mut comments = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, item_kind, item_id, ply, author_label, is_user_comment, body, variation_san, created_at_ms
                 FROM library_comments
                 WHERE item_kind = 'game' AND item_id = ?1
                 ORDER BY ply ASC, id ASC",
            )
            .map_err(db_error)?;
        for c in stmt
            .query_map(params![game_id], |r| {
                Ok(LibraryCommentView {
                    id: r.get(0)?,
                    item_kind: r.get(1)?,
                    item_id: r.get(2)?,
                    ply: r.get(3)?,
                    author_label: r.get(4)?,
                    is_user_comment: r.get::<_, i64>(5)? != 0,
                    body: r.get(6)?,
                    variation_san: r.get(7)?,
                    created_at_ms: r.get(8)?,
                })
            })
            .map_err(db_error)?
        {
            comments.push(c.map_err(db_error)?);
        }
    }

    // Exercícios derivados desta partida
    let mut derived_exercises = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, source_kind, source_id, title, fen, side_to_move, prompt,
                        best_move_uci, best_move_san, acceptable_moves_uci_json, explanation_original,
                        themes_json, origin, author, license, imported_at_ms, distribution_permission
                 FROM library_exercises
                 WHERE source_kind = 'game' AND source_id = ?1",
            )
            .map_err(db_error)?;
        for ex in stmt
            .query_map(params![game_id], |r| {
                let id: String = r.get(0)?;
                let acc_j: String = r.get(9)?;
                let th_j: String = r.get(11)?;
                Ok(LibraryExerciseView {
                    is_favorite: favs.contains(&("exercise".to_owned(), id.clone())),
                    id,
                    source_kind: r.get(1)?,
                    source_id: r.get(2)?,
                    title: r.get(3)?,
                    fen: r.get(4)?,
                    side_to_move: r.get(5)?,
                    prompt: r.get(6)?,
                    best_move_uci: r.get(7)?,
                    best_move_san: r.get(8)?,
                    acceptable_moves_uci: serde_json::from_str(&acc_j).unwrap_or_default(),
                    explanation_original: r.get(10)?,
                    themes: serde_json::from_str(&th_j).unwrap_or_default(),
                    provenance: LibraryProvenance {
                        origin: r.get(12)?,
                        author: r.get(13)?,
                        edition: String::new(),
                        license: r.get(14)?,
                        imported_at_ms: r.get(15)?,
                        distribution_permission: r.get(16)?,
                        jurisdiction_note: String::new(),
                    },
                })
            })
            .map_err(db_error)?
        {
            derived_exercises.push(ex.map_err(db_error)?);
        }
    }

    // Referências cruzadas
    let mut cross_refs = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT from_kind, from_id, to_kind, to_id, relation_label
                 FROM library_cross_refs
                 WHERE from_kind = 'game' AND from_id = ?1",
            )
            .map_err(db_error)?;
        for cr in stmt
            .query_map(params![game_id], |r| {
                Ok(LibraryCrossRefView {
                    from_kind: r.get(0)?,
                    from_id: r.get(1)?,
                    to_kind: r.get(2)?,
                    to_id: r.get(3)?,
                    relation_label: r.get(4)?,
                })
            })
            .map_err(db_error)?
        {
            cross_refs.push(cr.map_err(db_error)?);
        }
    }

    Ok(LibraryGameDetail {
        summary,
        pgn: row.15,
        initial_fen,
        moves_uci,
        moves_san,
        fens_by_ply,
        historical_context: row.17,
        plans: serde_json::from_str(&row.19).unwrap_or_default(),
        critical_moments: serde_json::from_str::<Vec<LibraryGameCriticalMoment>>(&row.20)
            .unwrap_or_default(),
        variations: serde_json::from_str::<Vec<LibraryGameVariation>>(&row.21).unwrap_or_default(),
        comments,
        derived_exercises,
        cross_refs,
        progress,
    })
}

pub fn toggle_library_favorite(db_path: &Path, item_kind: &str, item_id: &str) -> AppResult<bool> {
    let conn = connect(db_path)?;
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM library_favorites WHERE item_kind = ?1 AND item_id = ?2",
            params![item_kind, item_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if exists > 0 {
        conn.execute(
            "DELETE FROM library_favorites WHERE item_kind = ?1 AND item_id = ?2",
            params![item_kind, item_id],
        )
        .map_err(db_error)?;
        Ok(false)
    } else {
        conn.execute(
            "INSERT INTO library_favorites (item_kind, item_id, created_at_ms) VALUES (?1, ?2, ?3)",
            params![item_kind, item_id, now_ms()],
        )
        .map_err(db_error)?;
        Ok(true)
    }
}

pub fn update_library_progress(
    db_path: &Path,
    req: UpdateLibraryProgressRequest,
) -> AppResult<LibraryStudyProgressView> {
    let status = req.status.trim();
    if !matches!(status, "not_started" | "reading" | "studying" | "completed") {
        return Err("Status de estudo inválido.".into());
    }
    let conn = connect(db_path)?;
    let cur = load_progress(&conn, &req.item_kind, &req.item_id)?;
    let notes = req.personal_notes.unwrap_or(cur.personal_notes);
    let pct = req.progress_pct.clamp(0.0, 100.0);
    let now = now_ms();

    conn.execute(
        "INSERT INTO library_study_progress (
            item_kind, item_id, status, progress_pct, last_ply, last_page,
            guess_attempts, guess_hits, personal_notes, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(item_kind, item_id) DO UPDATE SET
            status = excluded.status,
            progress_pct = excluded.progress_pct,
            last_ply = excluded.last_ply,
            last_page = excluded.last_page,
            personal_notes = excluded.personal_notes,
            updated_at_ms = excluded.updated_at_ms",
        params![
            req.item_kind,
            req.item_id,
            status,
            pct,
            req.last_ply.max(0),
            req.last_page.max(1),
            cur.guess_attempts,
            cur.guess_hits,
            notes.trim(),
            now
        ],
    )
    .map_err(db_error)?;
    load_progress(&conn, &req.item_kind, &req.item_id)
}

pub fn add_library_comment(
    db_path: &Path,
    req: AddLibraryCommentRequest,
) -> AppResult<LibraryCommentView> {
    if !matches!(
        req.item_kind.as_str(),
        "game" | "study" | "book" | "private_pdf"
    ) {
        return Err("Tipo de item inválido para comentário.".into());
    }
    let body = req.body.trim();
    if body.is_empty() {
        return Err("O comentário pessoal não pode estar vazio.".into());
    }
    let conn = connect(db_path)?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO library_comments (item_kind, item_id, ply, author_label, is_user_comment, body, variation_san, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, 'Nota pessoal do usuário', 1, ?4, ?5, ?6, ?6)",
        params![
            req.item_kind,
            req.item_id,
            req.ply,
            body,
            req.variation_san.trim(),
            now
        ],
    )
    .map_err(db_error)?;
    let id = conn.last_insert_rowid();
    Ok(LibraryCommentView {
        id,
        item_kind: req.item_kind,
        item_id: req.item_id,
        ply: req.ply,
        author_label: "Nota pessoal do usuário".into(),
        is_user_comment: true,
        body: body.to_owned(),
        variation_san: req.variation_san.trim().to_owned(),
        created_at_ms: now,
    })
}

pub fn submit_library_guess_move(
    db_path: &Path,
    req: LibraryGuessMoveRequest,
) -> AppResult<LibraryGuessMoveResult> {
    let detail = get_library_game_detail(db_path, &req.game_id)?;
    let moment = detail
        .critical_moments
        .iter()
        .find(|m| m.ply == req.critical_ply)
        .or_else(|| detail.critical_moments.first())
        .ok_or_else(|| {
            "Esta partida não possui momento crítico cadastrado para Adivinhe o Lance.".to_owned()
        })?;

    let board: Board = moment
        .fen_before
        .parse()
        .map_err(|_| "FEN do momento crítico inválido.".to_owned())?;
    let raw = req.played_move.trim();
    let mv = parse_uci_move(&board, &raw.to_ascii_lowercase())
        .or_else(|_| parse_san_move(&board, raw))
        .map_err(|_| format!("Lance '{raw}' inválido ou ilegal nesta posição."))?;
    if !board.is_legal(mv) {
        return Err(format!("O lance '{raw}' não é legal nesta posição."));
    }
    let played_uci = move_to_standard_uci(&board, mv);
    let played_san = move_to_san(&board, mv);

    let matched_master = played_uci.eq_ignore_ascii_case(&moment.move_uci);
    let matched_acceptable = moment
        .acceptable_moves_uci
        .iter()
        .any(|u| u.eq_ignore_ascii_case(&played_uci));

    let (verdict, verdict_label, hit) = if matched_master {
        (
            "master_played".to_owned(),
            "Lance jogado pelo mestre!".to_owned(),
            true,
        )
    } else if matched_acceptable {
        (
            "acceptable_alternative".to_owned(),
            "Alternativa aceitável!".to_owned(),
            true,
        )
    } else {
        (
            "inaccurate_or_other".to_owned(),
            "Lance diferente do momento crítico histórico".to_owned(),
            false,
        )
    };

    let conn = connect(db_path)?;
    let cur = load_progress(&conn, "game", &req.game_id)?;
    let now = now_ms();
    let new_attempts = cur.guess_attempts + 1;
    let new_hits = cur.guess_hits + if hit { 1 } else { 0 };
    let next_pct = if hit {
        cur.progress_pct.max(75.0)
    } else {
        cur.progress_pct.max(25.0)
    };
    let next_status = if cur.status == "completed" {
        "completed"
    } else {
        "studying"
    };

    conn.execute(
        "INSERT INTO library_study_progress (
            item_kind, item_id, status, progress_pct, last_ply, last_page,
            guess_attempts, guess_hits, personal_notes, updated_at_ms
         ) VALUES ('game', ?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8)
         ON CONFLICT(item_kind, item_id) DO UPDATE SET
            status = excluded.status,
            progress_pct = excluded.progress_pct,
            last_ply = excluded.last_ply,
            guess_attempts = excluded.guess_attempts,
            guess_hits = excluded.guess_hits,
            updated_at_ms = excluded.updated_at_ms",
        params![
            req.game_id,
            next_status,
            next_pct,
            moment.ply as i64,
            new_attempts,
            new_hits,
            cur.personal_notes,
            now
        ],
    )
    .map_err(db_error)?;
    let progress = load_progress(&conn, "game", &req.game_id)?;

    Ok(LibraryGuessMoveResult {
        played_move_uci: played_uci,
        played_move_san: played_san,
        verdict,
        verdict_label,
        matched_master,
        master_move_san: moment.move_san.clone(),
        explanation_original: moment.explanation_original.clone(),
        progress,
    })
}

/// Exporta o PGN da partida histórica conforme permissões de distribuição explícitas,
/// anexando metadados de procedência, licença e autoria editorial sem falsas atribuições.
pub fn export_library_game_pgn(db_path: &Path, game_id: &str) -> AppResult<String> {
    let detail = get_library_game_detail(db_path, game_id)?;
    let perm = detail.summary.provenance.distribution_permission.as_str();
    if !can_export_permission(perm) {
        return Err(format!(
            "Exportação PGN bloqueada pelas permissões deste item ('{perm}')."
        ));
    }

    let mut out = String::new();
    out.push_str(&format!("[Event \"{}\"]\n", detail.summary.event));
    out.push_str(&format!("[Site \"{}\"]\n", detail.summary.site));
    out.push_str(&format!("[Date \"{}\"]\n", detail.summary.date_str));
    out.push_str(&format!("[Round \"{}\"]\n", detail.summary.round));
    out.push_str(&format!("[White \"{}\"]\n", detail.summary.white));
    out.push_str(&format!("[Black \"{}\"]\n", detail.summary.black));
    out.push_str(&format!("[Result \"{}\"]\n", detail.summary.result));
    if !detail.summary.eco.is_empty() {
        out.push_str(&format!("[ECO \"{}\"]\n", detail.summary.eco));
    }
    if !detail.summary.opening_name.is_empty() {
        out.push_str(&format!("[Opening \"{}\"]\n", detail.summary.opening_name));
    }
    out.push_str(&format!(
        "[Annotator \"{}\"]\n",
        detail.summary.commentary_author
    ));
    out.push_str(&format!(
        "[Source \"{}\"]\n",
        detail.summary.provenance.origin
    ));
    out.push_str(&format!(
        "[License \"{}\"]\n\n",
        detail.summary.provenance.license
    ));

    // Constrói corpo PGN com comentários originais ChessForge por lance
    for (idx, san) in detail.moves_san.iter().enumerate() {
        if idx.is_multiple_of(2) {
            out.push_str(&format!("{}. ", (idx / 2) + 1));
        }
        out.push_str(san);
        out.push(' ');
        let ply1 = (idx + 1) as i64;
        for c in detail.comments.iter().filter(|c| c.ply == ply1) {
            let safe = c.body.replace(['{', '}'], "");
            out.push_str(&format!("{{[{}] {safe}}} ", c.author_label));
        }
    }
    out.push_str(&detail.summary.result);
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{
        catalog_seed::{
            verify_and_replay_game_pgn, PRIORITY_PLAYERS, REFERENCE_BOOKS, SEED_GAMES, SEED_STUDIES,
        },
        editorial::audit_editorial_manifest,
        notation::convert_chess_notation,
        private_pdf::inspect_pdf_bytes_and_drm,
        schema::{ConvertChessNotationRequest, EditorialManifestInput},
    };
    use cozy_chess::{util::parse_uci_move, Board};
    use tempfile::tempdir;

    #[test]
    fn all_12_gm_games_4_studies_and_14_books_are_100_percent_legally_valid_via_cozy_chess() {
        assert_eq!(PRIORITY_PLAYERS.len(), 12);
        let goal_sum: i64 = PRIORITY_PLAYERS.iter().map(|p| p.target_games_goal).sum();
        assert_eq!(
            goal_sum, 825,
            "Meta editorial histórica deve totalizar 825 partidas"
        );
        assert_eq!(REFERENCE_BOOKS.len(), 14);
        assert_eq!(SEED_GAMES.len(), 12);
        assert_eq!(SEED_STUDIES.len(), 4);

        for g in &SEED_GAMES {
            let (_fen, ucis, _sans, fens) = verify_and_replay_game_pgn(g.pgn)
                .unwrap_or_else(|e| panic!("Falha PGN na partida {}: {e}", g.id));
            assert!(
                g.critical_ply >= 1 && g.critical_ply <= ucis.len(),
                "critical_ply fora de alcance em {}",
                g.id
            );
            let crit_board: Board = fens[g.critical_ply - 1].parse().unwrap();
            for u in g.critical_acceptable_ucis {
                let mv = parse_uci_move(&crit_board, u)
                    .unwrap_or_else(|_| panic!("UCI crítico '{u}' inválido em {}", g.id));
                assert!(
                    crit_board.is_legal(mv),
                    "UCI crítico '{u}' ilegal em {}",
                    g.id
                );
            }
        }

        for st in &SEED_STUDIES {
            let mut b: Board = st.fen.parse().unwrap();
            for u in st.solution_uci {
                let mv = parse_uci_move(&b, u)
                    .unwrap_or_else(|_| panic!("Estudo {} lance '{u}' inválido", st.id));
                assert!(b.is_legal(mv), "Estudo {} lance '{u}' ilegal", st.id);
                b.play_unchecked(mv);
            }
        }
    }

    #[test]
    fn descriptive_and_algebraic_notation_converter_resolves_historical_moves_accurately() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("notation.sqlite");

        // Notação descritiva inglesa clássica (estilo Capablanca / Edward Lasker Gutenberg)
        let res_en = convert_chess_notation(
            &db,
            ConvertChessNotationRequest {
                raw_input: "1. P-K4 P-K4 2. Kt-KB3 Kt-QB3 3. B-B4 B-B4 4. O-O".into(),
                source_notation_kind: "descriptive_english".into(),
                start_fen: None,
                pdf_id: None,
                page_number: None,
                persist: false,
            },
        )
        .unwrap();
        assert_eq!(
            res_en.moves_san,
            vec!["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5", "O-O"]
        );
        assert!(res_en.requires_human_review);

        // Notação descritiva em português histórico
        let res_pt = convert_chess_notation(
            &db,
            ConvertChessNotationRequest {
                raw_input: "1. P-4R P-4R 2. C-3BR C-3BD 3. B-4BD".into(),
                source_notation_kind: "descriptive_portuguese".into(),
                start_fen: None,
                pdf_id: None,
                page_number: None,
                persist: false,
            },
        )
        .unwrap();
        assert_eq!(res_pt.moves_san, vec!["e4", "e5", "Nf3", "Nc6", "Bc4"]);

        // Notação algébrica com figurinhas Unicode e letras em português
        let res_fig = convert_chess_notation(
            &db,
            ConvertChessNotationRequest {
                raw_input: "1. e4 c5 2. ♘f3 d6 3. d4 cxd4 4. Cxd4 {Abertura Siciliana}".into(),
                source_notation_kind: "algebraic_pgn".into(),
                start_fen: None,
                pdf_id: None,
                page_number: None,
                persist: false,
            },
        )
        .unwrap();
        assert_eq!(
            res_fig.moves_san,
            vec!["e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4"]
        );
        assert!(res_fig.converted_pgn.contains("{Abertura Siciliana}"));
    }

    #[test]
    fn drm_pdf_and_private_editorial_leaks_are_strictly_blocked() {
        let encrypted_pdf = b"%PDF-1.7\n1 0 obj << /Encrypt 2 0 R >> endobj\n%%EOF";
        let (has_drm, _) = inspect_pdf_bytes_and_drm(encrypted_pdf).unwrap();
        assert!(has_drm, "PDF com /Encrypt deve ser bloqueado");

        let leak_manifest = EditorialManifestInput {
            package_id: "pkg-leak".into(),
            title: "Tentativa privada".into(),
            version: "1.0.0".into(),
            origin: "meu_livro.pdf".into(),
            author: "Usuário".into(),
            edition: "".into(),
            license: "Privado".into(),
            jurisdiction_note: "".into(),
            distribution_permission: "private_local_only".into(),
            target_collection_id: "col-bobby-fischer".into(),
            commentary_author: "".into(),
            pgn_batch: "".into(),
            contains_private_pdf: true,
            contains_protected_book_text: false,
        };
        assert!(audit_editorial_manifest(&leak_manifest).is_err());

        // Bloqueia atribuição falsa de comentários a jogador histórico
        let false_attr = EditorialManifestInput {
            package_id: "pkg-false-attr".into(),
            title: "Partidas Fischer".into(),
            version: "1.0.0".into(),
            origin: "Lichess CC0".into(),
            author: "Editorial".into(),
            edition: "".into(),
            license: "CC0-1.0".into(),
            jurisdiction_note: "".into(),
            distribution_permission: "public_open".into(),
            target_collection_id: "col-bobby-fischer".into(),
            commentary_author: "Bobby Fischer".into(),
            pgn_batch: "".into(),
            contains_private_pdf: false,
            contains_protected_book_text: false,
        };
        assert!(audit_editorial_manifest(&false_attr).is_err());
    }
}
