use chessforge::{
    catalog::{self, GameInput, GameQuery, SourceFilter, SourceGame},
    engine::{self, Options, PositionHistory},
    persistence::{self, Settings, Theme, Workspace},
};
use rusqlite::Connection;
use serde_json::json;
use std::{sync::atomic::AtomicBool, thread};

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

fn game_from_ipc_json(value: serde_json::Value) -> GameInput {
    serde_json::from_value(value).expect("payload camelCase compatível com contrato TS -> Rust")
}

fn base_game_json(pgn: &str, round: &str) -> serde_json::Value {
    json!({
        "pgn": pgn,
        "initialFen": START_FEN,
        "moves": ["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6", "h5f7"],
        "white": "Álvaro",
        "black": "José",
        "event": "Live Chess",
        "site": "Chess.com",
        "playedOn": "2026.11.30",
        "round": round,
        "result": "1-0",
        "eco": "C20",
        "whiteElo": 1620,
        "blackElo": 1595,
        "timeControl": "180+0"
    })
}

#[test]
fn end_to_end_ipc_contract_and_persistence_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    // Caminho real com acentos e espaços (comum em perfis Windows pt-BR).
    let db_path = dir.path().join("Estúdio José").join("chessforge.sqlite3");

    let initial = persistence::load(&db_path).unwrap();
    assert_eq!(initial.settings.theme, Theme::Dark);
    assert!(initial.workspace.is_none());

    let settings: Settings = serde_json::from_value(json!({
        "enginePath": null,
        "theme": "light"
    }))
    .unwrap();
    persistence::save_settings(&db_path, &settings).unwrap();

    let workspace: Workspace = serde_json::from_value(json!({
        "pgn": "[Event \"Estudo\"]\n\n1. e4 e5 *",
        "cursor": 2,
        "flipped": true
    }))
    .unwrap();
    persistence::save_workspace(&db_path, &workspace).unwrap();

    // Validação defensiva IPC: rejeita caracteres de controle NUL no workspace.
    let bad_workspace = Workspace {
        pgn: "1. e4 \0 *".into(),
        cursor: 1,
        flipped: false,
    };
    assert!(persistence::save_workspace(&db_path, &bad_workspace).is_err());

    // Validação defensiva IPC: rejeita FEN com contadores inválidos e Elo fora de faixa.
    let mut bad_fen = base_game_json("1. e4 e5 1-0", "1");
    bad_fen["initialFen"] = json!("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - abc 0");
    assert!(catalog::import(&db_path, vec![game_from_ipc_json(bad_fen)]).is_err());

    let mut bad_elo = base_game_json("1. e4 e5 1-0", "1");
    bad_elo["whiteElo"] = json!(9999);
    assert!(catalog::import(&db_path, vec![game_from_ipc_json(bad_elo)]).is_err());

    // Busca com texto acima do limite IPC é rejeitada antes de alocar/processar.
    let oversized_query = GameQuery {
        search: "a".repeat(2048),
        ..Default::default()
    };
    assert!(catalog::list(&db_path, oversized_query).is_err());

    let reloaded = persistence::load(&db_path).unwrap();
    assert_eq!(reloaded.settings.theme, Theme::Light);
    assert_eq!(reloaded.workspace, Some(workspace));
}

#[test]
fn deduplication_distinguishes_same_day_identical_move_rematches_and_preserves_game_sources() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rematches.sqlite3");

    // Cenário 1: duas revanches blitz no mesmo dia no Chess.com com sequência idêntica e StartTime/Link distintos.
    let pgn_one = "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[Date \"2026.11.30\"]\n[StartTime \"14:01:10\"]\n[Link \"https://www.chess.com/game/live/1001\"]\n\n1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0";
    let pgn_two = "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[Date \"2026.11.30\"]\n[StartTime \"14:04:55\"]\n[Link \"https://www.chess.com/game/live/1002\"]\n\n1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0";

    let source_one = SourceGame {
        external_id: "live/1001".into(),
        white_rating: Some(1620),
        black_rating: Some(1595),
        modality: Some("blitz".into()),
        time_control: Some("180".into()),
        eco: Some("C20".into()),
        ..Default::default()
    };
    let source_two = SourceGame {
        external_id: "live/1002".into(),
        white_rating: Some(1628),
        black_rating: Some(1587),
        modality: Some("blitz".into()),
        time_control: Some("180".into()),
        eco: Some("C20".into()),
        ..Default::default()
    };

    let report = catalog::import_remote(
        &db_path,
        "chesscom",
        vec![
            (game_from_ipc_json(base_game_json(pgn_one, "-")), source_one),
            (game_from_ipc_json(base_game_json(pgn_two, "-")), source_two),
        ],
    )
    .unwrap();
    assert_eq!(
        (
            report.inserted,
            report.duplicates,
            report.skipped,
            report.rejected
        ),
        (2, 0, 0, 0)
    );

    // Cenário 2: mesmo sem StartTime/Link nos cabeçalhos, dois external_ids distintos da mesma
    // plataforma nunca podem colapsar no mesmo game_id.
    let stripped_a = "1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0";
    let stripped_b = "1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# {revanche} 1-0";
    let report_stripped = catalog::import_remote(
        &db_path,
        "chesscom",
        vec![
            (
                game_from_ipc_json(base_game_json(stripped_a, "-")),
                SourceGame {
                    external_id: "live/2001".into(),
                    ..Default::default()
                },
            ),
            (
                game_from_ipc_json(base_game_json(stripped_b, "-")),
                SourceGame {
                    external_id: "live/2002".into(),
                    ..Default::default()
                },
            ),
        ],
    )
    .unwrap();
    assert_eq!(report_stripped.inserted, 2);

    let overview = catalog::overview(&db_path).unwrap();
    assert_eq!(overview.total_games, 4);
    assert_eq!(overview.chesscom_games, 4);

    // Verifica integridade relacional: cada (platform, external_id) aponta para um game_id distinto.
    let conn = Connection::open(&db_path).unwrap();
    let distinct_games: i64 = conn
        .query_row(
            "SELECT count(DISTINCT game_id) FROM game_sources WHERE platform = 'chesscom'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(distinct_games, 4);
}

#[test]
fn deleting_synced_game_creates_tombstone_preventing_resurrection_while_allowing_manual_pgn() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("tombstones.sqlite3");

    let pgn = "[Event \"Rated Blitz\"]\n[Site \"https://lichess.org/Ab1234Cd\"]\n\n1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0";
    let inserted = catalog::import_remote(
        &db_path,
        "lichess",
        vec![(
            game_from_ipc_json(base_game_json(pgn, "-")),
            SourceGame {
                external_id: "Ab1234Cd".into(),
                modality: Some("blitz".into()),
                ..Default::default()
            },
        )],
    )
    .unwrap();
    assert_eq!(inserted.inserted, 1);

    let page = catalog::list(
        &db_path,
        GameQuery {
            source: Some(SourceFilter::Lichess),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(page.total_count, 1);
    let game_id = page.games[0].id;

    // Exclui a partida sincronizada: deve registrar tombstone em deleted_game_sources.
    catalog::delete_game(&db_path, game_id).unwrap();

    let known = catalog::existing_source_ids(&db_path, "lichess", &["Ab1234Cd".into()]).unwrap();
    assert!(known.active.is_empty());
    assert!(known.deleted.contains("Ab1234Cd"));

    // Nova sincronização (inclusive histórico completo) não ressuscita a partida excluída.
    let resync = catalog::import_remote(
        &db_path,
        "lichess",
        vec![(
            game_from_ipc_json(base_game_json(pgn, "-")),
            SourceGame {
                external_id: "Ab1234Cd".into(),
                modality: Some("blitz".into()),
                ..Default::default()
            },
        )],
    )
    .unwrap();
    assert_eq!(
        (
            resync.inserted,
            resync.duplicates,
            resync.skipped,
            resync.rejected
        ),
        (0, 0, 1, 0)
    );
    assert_eq!(catalog::overview(&db_path).unwrap().total_games, 0);

    // Importação manual explícita via PGN local continua permitida pelo usuário.
    let manual =
        catalog::import(&db_path, vec![game_from_ipc_json(base_game_json(pgn, "-"))]).unwrap();
    assert_eq!(manual.inserted, 1);
    assert_eq!(catalog::overview(&db_path).unwrap().local_pgn_games, 1);
}

#[test]
fn upgrades_legacy_v3_database_with_single_line_multi_tags_to_v5() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("legacy-v3.sqlite3");

    {
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(include_str!("../migrations/001_initial.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/002_games.sql"))
            .unwrap();
        conn.execute_batch(include_str!("../migrations/003_online_sync.sql"))
            .unwrap();
        conn.pragma_update(None, "user_version", 3).unwrap();
        conn.execute(
            "INSERT INTO games (id, fingerprint, white, black, event, site, played_on, round, result, search_text, initial_fen, ply_count, pgn)
             VALUES (10, randomblob(32), 'Sträßer', 'Ștefan', 'Torneio', '', '2026.05.01', '1', '1-0', 'sträßer\nștefan\ntorneio', ?1, 2, ?2)",
            rusqlite::params![
                START_FEN,
                "[White \"Sträßer\"][Black \"Ștefan\"][ECO \"C88\"][WhiteElo \"2150\"][BlackElo \"2080\"][TimeControl \"900+10\"]\n\n1. e4 e5 1-0"
            ],
        )
        .unwrap();
    }

    // Abre via persistence::load -> aplica v4 (backfill multi-tag) + v5 (tombstones).
    persistence::load(&db_path).unwrap();

    let page = catalog::list(
        &db_path,
        GameQuery {
            search: "strasser stefan c88".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(page.total_count, 1);
    assert_eq!(page.games[0].eco, "C88");
    assert_eq!(page.games[0].white_rating, Some(2150));
    assert_eq!(page.games[0].black_rating, Some(2080));
    assert_eq!(page.games[0].time_control, "900+10");
}

#[test]
fn concurrent_sqlite_wal_reads_and_writes_succeed() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("concurrent.sqlite3");
    persistence::load(&db_path).unwrap();

    let mut handles = Vec::new();
    for worker in 0..4usize {
        let path = db_path.clone();
        handles.push(thread::spawn(move || {
            for round in 1..=5usize {
                let id = worker * 10 + round;
                let pgn = format!("[Event \"Concorrência\"]\n[Round \"{id}\"]\n\n1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0");
                let input = game_from_ipc_json(base_game_json(&pgn, &id.to_string()));
                catalog::import(&path, vec![input]).unwrap();
                let _ = catalog::overview(&path).unwrap();
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }

    assert_eq!(catalog::overview(&db_path).unwrap().total_games, 20);
}

#[test]
#[ignore = "requer CHESSFORGE_TEST_STOCKFISH apontando para o executável oficial instalado"]
fn native_stockfish_workspace_and_analysis_integration() {
    let executable = std::env::var("CHESSFORGE_TEST_STOCKFISH").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("native-stockfish.sqlite3");

    engine::check_executable(&executable).unwrap();
    persistence::save_settings(
        &db_path,
        &Settings {
            engine_path: Some(executable.clone()),
            theme: Theme::Dark,
            sync_on_startup: false,
            analysis_threads: 2,
            analysis_hash_mb: 64,
            background_analysis_threads: 1,
            ..Settings::default()
        },
    )
    .unwrap();

    let options: Options = serde_json::from_value(json!({
        "depth": 8,
        "timeMs": 1200,
        "multiPv": 2,
        "threads": 1,
        "hashMb": 16
    }))
    .unwrap();

    let stored = persistence::settings(&db_path).unwrap();
    let engine_path = stored.engine_path.unwrap();
    let ruy = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3";
    let history = PositionHistory {
        root_fen: START_FEN.into(),
        moves: vec!["e2e4".into(), "e7e5".into(), "g1f3".into(), "b8c6".into()],
    };

    let analysis = engine::analyze(
        &engine_path,
        ruy,
        options,
        Some(&history),
        &AtomicBool::new(false),
    )
    .unwrap();
    let serialized = serde_json::to_value(&analysis).unwrap();
    assert!(serialized["engine"]
        .as_str()
        .is_some_and(|name| name.starts_with("Stockfish")));
    assert_eq!(serialized["lines"].as_array().map(Vec::len), Some(2));
    assert!(serialized["bestMove"].as_str().is_some());
}

#[test]
fn bundled_stockfish_auto_discovery_populates_settings_without_manual_config() {
    let dir =
        std::env::temp_dir().join(format!("chessforge_bundled_sf_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let sf_dir = dir.join("stockfish");
    std::fs::create_dir_all(&sf_dir).unwrap();
    let fake_bin = if cfg!(windows) {
        sf_dir.join("stockfish-windows-x86-64.exe")
    } else {
        sf_dir.join("stockfish")
    };
    std::fs::write(&fake_bin, b"dummy").unwrap();

    engine::register_bundled_resource_dir(Some(dir.clone()));
    let detected = engine::detect_bundled_stockfish();
    assert_eq!(
        detected.as_deref(),
        Some(fake_bin.to_string_lossy().as_ref())
    );

    let db = dir.join("fresh.sqlite3");
    let loaded = persistence::settings(&db).unwrap();
    assert_eq!(
        loaded.engine_path.as_deref(),
        Some(fake_bin.to_string_lossy().as_ref())
    );

    // Restaura estado limpo para não interferir em testes paralelos
    engine::register_bundled_resource_dir(None);
    let _ = std::fs::remove_dir_all(&dir);
}
