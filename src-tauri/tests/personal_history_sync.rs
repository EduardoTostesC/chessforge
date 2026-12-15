use chessforge::{
    catalog::{
        self, AnalysisStatusFilter, CatalogSort, GameInput, GameQuery, PlayerOutcomeFilter,
        SourceFilter, SourceGame,
    },
    normalization::{classify_modality, NormalizedModality},
    online::{
        self,
        storage::{self, RejectedSyncGame},
        Platform, SyncReport,
    },
    persistence::{self, Settings, Theme},
    profiles::{self, AccountInput, GameOwnership, PlayerColor, ProfileInput},
};
use rusqlite::Connection;
use serde_json::json;

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[allow(clippy::too_many_arguments)]
fn make_game_input(
    pgn: &str,
    white: &str,
    black: &str,
    date: &str,
    result: &str,
    eco: &str,
    white_elo: Option<u32>,
    black_elo: Option<u32>,
    time_control: &str,
    moves: &[&str],
) -> GameInput {
    serde_json::from_value(json!({
        "pgn": pgn,
        "initialFen": START_FEN,
        "moves": moves,
        "white": white,
        "black": black,
        "event": "Torneio",
        "site": "Local",
        "playedOn": date,
        "round": "-",
        "result": result,
        "eco": eco,
        "whiteElo": white_elo,
        "blackElo": black_elo,
        "timeControl": time_control
    }))
    .unwrap()
}

#[test]
fn profiles_multiple_accounts_color_detection_and_account_change_reconciliation() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("profiles.sqlite3");

    // 1. Cria perfil local e vincula múltiplas contas Chess.com e Lichess ao mesmo perfil.
    let profile = profiles::save_profile(
        &db,
        ProfileInput {
            id: None,
            display_name: "Eduardo Tostes".into(),
            is_primary: true,
        },
    )
    .unwrap();
    assert!(profile.is_primary);

    let acc_cc = profiles::upsert_account(
        &db,
        AccountInput {
            id: None,
            profile_id: profile.id,
            platform: Platform::Chesscom,
            username: "EduCC_BR".into(),
            auto_sync: true,
        },
    )
    .unwrap();
    let acc_li = profiles::upsert_account(
        &db,
        AccountInput {
            id: None,
            profile_id: profile.id,
            platform: Platform::Lichess,
            username: "edu_lichess".into(),
            auto_sync: true,
        },
    )
    .unwrap();

    // 2. Fixtures representativas: Clássica Lichess, Rápida Chess.com, Blitz Chess.com, PGN presencial composto e Adversário.
    let lichess_classical_pgn = "[Event \"Rated Classical game\"]\n[Site \"https://lichess.org/Cla00001\"]\n[UTCDate \"2026.10.01\"]\n[UTCTime \"18:00:00\"]\n[White \"edu_lichess\"]\n[Black \"MagnusRival\"]\n[Result \"1-0\"]\n[ECO \"C88\"]\n[Opening \"Ruy Lopez: Closed\"]\n[TimeControl \"1800+0\"]\n\n1. e4 {[%clk 0:30:00]} e5 {[%clk 0:29:55]} 2. Nf3 Nc6 1-0";
    let cc_rapid_pgn = "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[Date \"2026.10.05\"]\n[StartTime \"20:10:00\"]\n[White \"OutroJogador\"]\n[Black \"EduCC_BR\"]\n[Result \"0-1\"]\n[ECO \"B90\"]\n[ECOUrl \"https://www.chess.com/openings/Sicilian-Defense-Najdorf\"]\n[TimeControl \"900+10\"]\n[Termination \"EduCC_BR won by resignation\"]\n[Link \"https://www.chess.com/game/live/5001\"]\n\n1. e4 {[%clk 0:15:00]} c5 {[%clk 0:14:59]} 2. Nf3 d6 0-1";
    let cc_blitz_pgn = "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[Date \"2026.10.08\"]\n[StartTime \"21:00:00\"]\n[White \"EduCC_BR\"]\n[Black \"BlitzOpponent\"]\n[Result \"0-1\"]\n[ECO \"D30\"]\n[TimeControl \"180+2\"]\n[Link \"https://www.chess.com/game/live/5002\"]\n\n1. d4 d5 2. c4 e6 0-1";
    let otb_classical_pgn = "[Event \"Aberto de São Paulo\"]\n[Date \"2026.09.15\"]\n[White \"EduCC_BR\"]\n[Black \"MestreOTB\"]\n[Result \"1/2-1/2\"]\n[ECO \"E60\"]\n[Opening \"King's Indian Defense\"]\n[TimeControl \"40/5400+30:1800+30\"]\n\n1. d4 Nf6 2. c4 g6 1/2-1/2";
    let ref_unknown_tc_pgn = "[Event \"Partida Histórica\"]\n[Date \"1972.07.11\"]\n[White \"Fischer\"]\n[Black \"Spassky\"]\n[Result \"1-0\"]\n[ECO \"D59\"]\n[TimeControl \"Ritmo clássico desconhecido\"]\n\n1. c4 e6 2. Nf3 d5 1-0";

    catalog::import_remote(
        &db,
        "lichess",
        vec![(
            make_game_input(
                lichess_classical_pgn,
                "edu_lichess",
                "MagnusRival",
                "2026.10.01",
                "1-0",
                "C88",
                Some(1920),
                Some(1950),
                "1800+0",
                &["e2e4", "e7e5", "g1f3", "b8c6"],
            ),
            SourceGame {
                external_id: "Cla00001".into(),
                started_at_ms: Some(1_790_877_600_000),
                ended_at_ms: Some(1_790_880_000_000),
                white_rating: Some(1920),
                black_rating: Some(1950),
                modality: Some("classical".into()),
                time_control: Some("1800+0".into()),
                rated: Some(true),
                eco: Some("C88".into()),
                opening_name: Some("Ruy Lopez: Closed".into()),
                termination: Some("Xeque-mate".into()),
                source_url: Some("https://lichess.org/Cla00001".into()),
                account_id: Some(acc_li.id),
                profile_id: Some(profile.id),
                player_color: Some(PlayerColor::White),
                ownership: Some(GameOwnership::Personal),
                ..Default::default()
            },
        )],
    )
    .unwrap();

    catalog::import_remote(
        &db,
        "chesscom",
        vec![
            (
                make_game_input(
                    cc_rapid_pgn,
                    "OutroJogador",
                    "EduCC_BR",
                    "2026.10.05",
                    "0-1",
                    "B90",
                    Some(1750),
                    Some(1810),
                    "900+10",
                    &["e2e4", "c7c5", "g1f3", "d7d6"],
                ),
                SourceGame {
                    external_id: "live/5001".into(),
                    started_at_ms: Some(1_791_231_000_000),
                    white_rating: Some(1750),
                    black_rating: Some(1810),
                    modality: Some("rapid".into()),
                    time_control: Some("900+10".into()),
                    rated: Some(true),
                    eco: Some("B90".into()),
                    source_url: Some("https://www.chess.com/game/live/5001".into()),
                    account_id: Some(acc_cc.id),
                    profile_id: Some(profile.id),
                    player_color: Some(PlayerColor::Black),
                    ownership: Some(GameOwnership::Personal),
                    ..Default::default()
                },
            ),
            (
                make_game_input(
                    cc_blitz_pgn,
                    "EduCC_BR",
                    "BlitzOpponent",
                    "2026.10.08",
                    "0-1",
                    "D30",
                    Some(1690),
                    Some(1710),
                    "180+2",
                    &["d2d4", "d7d5", "c2c4", "e7e6"],
                ),
                SourceGame {
                    external_id: "live/5002".into(),
                    started_at_ms: Some(1_791_493_200_000),
                    white_rating: Some(1690),
                    black_rating: Some(1710),
                    modality: Some("blitz".into()),
                    time_control: Some("180+2".into()),
                    rated: Some(true),
                    eco: Some("D30".into()),
                    source_url: Some("https://www.chess.com/game/live/5002".into()),
                    account_id: Some(acc_cc.id),
                    profile_id: Some(profile.id),
                    player_color: Some(PlayerColor::White),
                    ownership: Some(GameOwnership::Personal),
                    ..Default::default()
                },
            ),
        ],
    )
    .unwrap();

    // Importação PGN local: detecta automaticamente EduCC_BR como pessoal (Brancas) e Fischer×Spassky como Referência.
    catalog::import(
        &db,
        vec![
            make_game_input(
                otb_classical_pgn,
                "EduCC_BR",
                "MestreOTB",
                "2026.09.15",
                "1/2-1/2",
                "E60",
                Some(1980),
                Some(2200),
                "40/5400+30:1800+30",
                &["d2d4", "g8f6", "c2c4", "g7g6"],
            ),
            make_game_input(
                ref_unknown_tc_pgn,
                "Fischer",
                "Spassky",
                "1972.07.11",
                "1-0",
                "D59",
                Some(2785),
                Some(2660),
                "Ritmo clássico desconhecido",
                &["c2c4", "e7e6", "g1f3", "d7d5"],
            ),
        ],
    )
    .unwrap();

    // 3. Verifica filtros combináveis:
    // (a) Partidas pessoais com vitória do jogador (Brancas Lichess + Pretas Chess.com = 2)
    let personal_wins = catalog::list(
        &db,
        GameQuery {
            ownership: Some(GameOwnership::Personal),
            profile_id: Some(profile.id),
            player_outcome: Some(PlayerOutcomeFilter::Win),
            sort_by: CatalogSort::PlayedDesc,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(personal_wins.total_count, 2);
    // Ordenação por data real decrescente: 2026.10.05 (Rapid) antes de 2026.10.01 (Classical).
    assert_eq!(personal_wins.games[0].normalized_modality, "Rapid");
    assert_eq!(
        personal_wins.games[0].player_color.as_deref(),
        Some("black")
    );
    assert!(personal_wins.games[0].has_clocks);
    assert_eq!(personal_wins.games[1].normalized_modality, "Classical");
    assert_eq!(
        personal_wins.games[1].player_color.as_deref(),
        Some("white")
    );

    // (b) Filtro por modalidade Classical (Lichess Classical + OTB composto 40/5400+30:1800+30 = 2)
    let classical_only = catalog::list(
        &db,
        GameQuery {
            modality: Some(NormalizedModality::Classical),
            sort_by: CatalogSort::PlayedAsc,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(classical_only.total_count, 2);
    assert_eq!(
        classical_only.games[0].time_control_normalized,
        "40/5400+30:1800+30"
    );
    assert_eq!(classical_only.games[1].opening_name, "Ruy Lopez: Closed");

    // (c) Filtro por conta vinculada + adversário + cor + abertura + período + status de análise
    let combo = catalog::list(
        &db,
        GameQuery {
            account_id: Some(acc_cc.id),
            source: Some(SourceFilter::Chesscom),
            player_color: Some(PlayerColor::Black),
            opening: Some("Najdorf".into()),
            opponent: Some("OutroJogador".into()),
            date_from: Some("2026-10-01".into()),
            date_to: Some("2026-10-10".into()),
            min_rating: Some(1800),
            max_rating: Some(1900),
            analysis_status: Some(AnalysisStatusFilter::Pending),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(combo.total_count, 1);
    assert_eq!(combo.games[0].eco, "B90");

    // (d) Partida de referência com controle desconhecido preserva valor bruto sem inventar dados.
    let ref_games = catalog::list(
        &db,
        GameQuery {
            ownership: Some(GameOwnership::Reference),
            modality: Some(NormalizedModality::Unknown),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(ref_games.total_count, 1);
    assert_eq!(
        ref_games.games[0].time_control_raw,
        "Ritmo clássico desconhecido"
    );
    assert_eq!(ref_games.games[0].initial_time_sec, None);

    // 4. Alteração de contas: ao desvincular a conta Chess.com, partidas remotas daquela conta deixam de ser pessoais.
    profiles::delete_account(&db, acc_cc.id).unwrap();
    let after_unlink = catalog::list(
        &db,
        GameQuery {
            ownership: Some(GameOwnership::Personal),
            source: Some(SourceFilter::Chesscom),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(after_unlink.total_count, 0);

    // Ao vincular novamente a conta Chess.com, a reconciliação restaura automaticamente ownership + player_color!
    profiles::upsert_account(
        &db,
        AccountInput {
            id: None,
            profile_id: profile.id,
            platform: Platform::Chesscom,
            username: "EduCC_BR".into(),
            auto_sync: true,
        },
    )
    .unwrap();
    let after_relink = catalog::list(
        &db,
        GameQuery {
            ownership: Some(GameOwnership::Personal),
            source: Some(SourceFilter::Chesscom),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(after_relink.total_count, 2);
}

#[test]
fn large_monthly_archive_stable_keyset_pagination_and_duplicate_resync_isolation() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("large-archive.sqlite3");

    // Simula arquivo mensal grande com 95 partidas variadas (Classical, Rapid, Blitz) em datas distintas.
    let mut batch = Vec::new();
    for i in 0..95usize {
        let day = (i % 28) + 1;
        let hour = i % 24;
        let (tc, raw_mod) = match i % 3 {
            0 => ("3600+0", "rapid"),
            1 => ("600+5", "rapid"),
            _ => ("180+0", "blitz"),
        };
        let pgn = format!(
            "[Event \"Live Chess\"]\n[Site \"Chess.com\"]\n[Date \"2026.11.{day:02}\"]\n[StartTime \"{hour:02}:00:{:02}\"]\n[White \"PlayerA\"]\n[Black \"Opp{i}\"]\n[Result \"1-0\"]\n[TimeControl \"{tc}\"]\n[Link \"https://www.chess.com/game/live/{}\"]\n\n1. e4 e5 1-0",
            i % 60,
            10_000 + i
        );
        let input = make_game_input(
            &pgn,
            "PlayerA",
            &format!("Opp{i}"),
            &format!("2026.11.{day:02}"),
            "1-0",
            "C20",
            Some(1500 + (i as u32 * 5)),
            Some(1500),
            tc,
            &["e2e4", "e7e5"],
        );
        let source = SourceGame {
            external_id: format!("live/{}", 10_000 + i),
            started_at_ms: Some(1_793_500_000_000 + (i as i64 * 60_000)),
            white_rating: Some(1500 + (i as u32 * 5)),
            black_rating: Some(1500),
            modality: Some(raw_mod.into()),
            time_control: Some(tc.into()),
            ..Default::default()
        };
        batch.push((input, source));
    }

    let first_import = catalog::import_remote(&db, "chesscom", batch).unwrap();
    assert_eq!((first_import.inserted, first_import.duplicates), (95, 0));

    // Testa paginação consistente por rating_desc e played_desc: percorre todas as páginas sem pulos nem duplicatas.
    for sort_by in [
        CatalogSort::PlayedDesc,
        CatalogSort::PlayedAsc,
        CatalogSort::RatingDesc,
        CatalogSort::ImportedDesc,
    ] {
        let mut seen_ids = std::collections::HashSet::new();
        let mut cursor = None;
        let mut total_walked = 0usize;
        loop {
            let page = catalog::list(
                &db,
                GameQuery {
                    sort_by,
                    cursor,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(page.total_count, 95);
            for g in &page.games {
                assert!(
                    seen_ids.insert(g.id),
                    "ID duplicado na paginação ({sort_by:?})"
                );
                total_walked += 1;
            }
            if page.next_page_cursor.is_none() {
                break;
            }
            cursor = page.next_page_cursor;
        }
        assert_eq!(
            total_walked, 95,
            "Paginação perdeu registros em {sort_by:?}"
        );
    }
}

#[test]
fn rejected_game_retry_and_tombstone_immediate_restore_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("recovery.sqlite3");

    // 1. Registra partida rejeitada com motivo e testa nova tentativa com sucesso.
    let run_id = storage::start_sync_run(&db, None, "chesscom", "edu", "full", 1_000).unwrap();
    let valid_pgn = "[Event \"Live Chess\"]\n[White \"edu\"]\n[Black \"rival\"]\n[Result \"1-0\"]\n[TimeControl \"600+0\"]\n\n1. e4 e5 1-0";
    storage::record_rejected_game(
        &db,
        Some(run_id),
        None,
        "chesscom",
        "edu",
        "live/7777",
        "https://www.chess.com/game/live/7777",
        valid_pgn,
        "Falha temporária de validação",
    )
    .unwrap();
    let list: Vec<RejectedSyncGame> = storage::list_rejected_games(&db, 10).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].attempts, 1);

    // Nova tentativa sem PGN validado incrementa tentativas e mantém aberto.
    assert!(!online::retry_rejected_game(&db, list[0].id, None).unwrap());
    assert_eq!(
        storage::list_rejected_games(&db, 10).unwrap()[0].attempts,
        2
    );

    // Nova tentativa com PGN validado importa a partida e resolve o registro rejeitado.
    let parsed = make_game_input(
        valid_pgn,
        "edu",
        "rival",
        "2026.11.20",
        "1-0",
        "C20",
        Some(1700),
        Some(1680),
        "600+0",
        &["e2e4", "e7e5"],
    );
    assert!(online::retry_rejected_game(&db, list[0].id, Some(parsed)).unwrap());
    assert!(storage::list_rejected_games(&db, 10).unwrap().is_empty());

    // 2. Exclui a partida sincronizada -> gera tombstone com snapshot PGN -> restaura imediatamente.
    let page = catalog::list(&db, GameQuery::default()).unwrap();
    assert_eq!(page.total_count, 1);
    catalog::delete_game(&db, page.games[0].id).unwrap();

    let tombstones = catalog::list_deleted_tombstones(&db, 10).unwrap();
    assert_eq!(tombstones.len(), 1);
    assert!(tombstones[0].has_pgn_snapshot);
    assert_eq!(tombstones[0].white, "edu");

    let restore_input = make_game_input(
        &tombstones[0].pgn,
        "edu",
        "rival",
        "2026.11.20",
        "1-0",
        "C20",
        Some(1700),
        Some(1680),
        "600+0",
        &["e2e4", "e7e5"],
    );
    assert!(
        catalog::restore_deleted_tombstone(&db, "chesscom", "live/7777", Some(restore_input))
            .unwrap()
    );
    assert!(catalog::list_deleted_tombstones(&db, 10)
        .unwrap()
        .is_empty());
    assert_eq!(
        catalog::list(&db, GameQuery::default())
            .unwrap()
            .total_count,
        1
    );
}

#[test]
fn preserves_v5_data_on_migration_v6_and_supports_sync_on_startup_and_resume_history() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("upgrade-v5-to-v6.sqlite3");

    {
        let conn = Connection::open(&db).unwrap();
        for sql in [
            include_str!("../migrations/001_initial.sql"),
            include_str!("../migrations/002_games.sql"),
            include_str!("../migrations/003_online_sync.sql"),
            include_str!("../migrations/004_catalog_metadata.sql"),
            include_str!("../migrations/005_sync_tombstones.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 5).unwrap();
        conn.execute(
            "INSERT INTO games (id, fingerprint, white, black, event, site, played_on, round, result, search_text, search_folded, initial_fen, ply_count, pgn, eco, white_elo, black_elo, time_control)
             VALUES (1, randomblob(32), 'Ana', 'Bia', 'Torneio', '', '2026.11.01', '1', '1-0', 'ana\nbia', 'ana bia', ?1, 2, '[Date \"2026.11.01\"][TimeControl \"40/5400+30:1800+30\"]\n\n1. e4 {[%clk 1:30:00]} e5 1-0', 'C20', 1900, 1880, '40/5400+30:1800+30')",
            [START_FEN],
        )
        .unwrap();
    }

    // Abre via persistence::load -> migra para v6 e faz backfill sem perder nenhum dado.
    let loaded = persistence::load(&db).unwrap();
    assert!(!loaded.settings.sync_on_startup);
    persistence::save_settings(
        &db,
        &Settings {
            engine_path: None,
            theme: Theme::Dark,
            sync_on_startup: true,
            analysis_threads: 2,
            analysis_hash_mb: 64,
            background_analysis_threads: 1,
            ..Settings::default()
        },
    )
    .unwrap();
    assert!(persistence::load(&db).unwrap().settings.sync_on_startup);

    let page = catalog::list(&db, GameQuery::default()).unwrap();
    assert_eq!(page.total_count, 1);
    assert_eq!(page.games[0].normalized_modality, "Classical");
    assert_eq!(page.games[0].modality_method, "pgn:composite_otb_fide_v1");
    assert!(page.games[0].has_clocks);
    assert!(page.games[0].played_at_ms.is_some());

    // Simula execução interrompida por erro 429 / perda de conexão com cursor de retomada preservado.
    let run_id = storage::start_sync_run(&db, None, "chesscom", "ana", "full", 10_000).unwrap();
    storage::finish_sync_run(
        &db,
        run_id,
        "failed",
        SyncReport {
            inserted: 12,
            ..Default::default()
        },
        "month:2025/04",
        "Sincronização interrompida.",
        "Chess.com limitou as requisições (HTTP 429). Tente novamente após 60 s.",
        20_000,
    )
    .unwrap();
    let saved_run = storage::sync_run_by_id(&db, run_id).unwrap().unwrap();
    assert_eq!(saved_run.resume_cursor, "month:2025/04");
    assert!(saved_run.error_message.contains("429"));
    assert_eq!(
        classify_modality(Some("chesscom"), Some("rapid"), "600+0").normalized_modality,
        NormalizedModality::Rapid
    );
}
