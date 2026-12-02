use chessforge::{
    academy::evaluator::{
        evaluate_exercise_attempt, list_academy_exercises, EvaluateAttemptRequest,
    },
    analysis::pgn_parser::parse_pgn_mainline,
    backup::{
        apply_backup_json, export::export_backup_json, schema::BackupMode, ApplyBackupOptions,
    },
    catalog::{self, GameInput, GameQuery},
    coach::generate_adaptive_plan,
    openings::{
        repertoire::{add_repertoire_move, save_repertoire, AddMoveRequest, RepertoireInput},
        training::{
            list_srs_deck, submit_srs_review, sync_repertoire_srs_cards, SubmitSrsReviewRequest,
        },
    },
    opponents::{
        generate_opponent_prep_report, import_opponent_games, save_opponent, OpponentInput,
    },
    persistence::{self, Theme},
    pro_db::{get_pro_index_status, index_pro_database, search_pro_database, ProSearchQuery},
    reports::{generate_competitive_report, ExportReportRequest},
    syzygy::{probe_syzygy_position, SyzygyWdl},
    tournaments::{save_tournament, TournamentInput},
};
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

static COUNTER: AtomicU64 = AtomicU64::new(1);

fn temp_dir(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "chessforge_rc_audit_{name}_{}_{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_game(
    white: &str,
    black: &str,
    event: &str,
    pgn: &str,
    date: &str,
    ownership: &str,
) -> GameInput {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": event,
        "site": "Local",
        "playedOn": date,
        "round": "1",
        "result": "1-0",
        "eco": "",
        "whiteElo": 1900,
        "blackElo": 1880,
        "timeControl": "600+5",
        "ownership": ownership
    }))
    .unwrap()
}

fn db_disk_bytes(db_path: &Path) -> u64 {
    let base = fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);
    let wal = fs::metadata(format!("{}-wal", db_path.display()))
        .map(|m| m.len())
        .unwrap_or(0);
    let shm = fs::metadata(format!("{}-shm", db_path.display()))
        .map(|m| m.len())
        .unwrap_or(0);
    base + wal + shm
}

#[test]
fn legacy_upgrade_v1_to_v11_preserves_settings_workspace_and_migrates_cleanly() {
    let dir = temp_dir("v1_to_v11");
    let db = dir.join("legacy_v1.sqlite3");

    // Cria um banco v1 autêntico aplicando somente 001_initial.sql
    {
        let conn = Connection::open(&db).unwrap();
        let m1 = include_str!("../migrations/001_initial.sql");
        conn.execute_batch(m1).unwrap();
        conn.pragma_update(None, "user_version", 1i64).unwrap();
        conn.execute(
            "UPDATE application_settings SET engine_path = 'C:\\Legacy\\sf.exe', theme = 'light' WHERE id = 1",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO analysis_workspace (id, pgn, cursor, flipped) VALUES (1, '1. e4 e5 2. Nf3 *', 3, 1)",
            [],
        )
        .unwrap();
    }

    // Abre via persistence::load -> dispara migrações v2..v11 atomicamente!
    let loaded = persistence::load(&db).unwrap();
    assert_eq!(
        loaded.settings.engine_path.as_deref(),
        Some(r"C:\Legacy\sf.exe")
    );
    assert_eq!(loaded.settings.theme, Theme::Light);
    let ws = loaded.workspace.expect("workspace v1 preservado");
    assert_eq!(ws.cursor, 3);
    assert!(ws.flipped);

    // Confirma schema v14 e SQLite FTS5 ativo
    {
        let conn = Connection::open(&db).unwrap();
        let ver: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, 14);
    }
    let idx = get_pro_index_status(&db).unwrap();
    assert!(idx.fts5_enabled);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn offline_full_workflow_and_restore_cleans_stale_fts5_rows() {
    let dir = temp_dir("offline_e2e");
    let db_a = dir.join("device_a.sqlite3");
    let db_b = dir.join("device_b.sqlite3");

    // 1) Fluxo 100% offline completo no dispositivo A
    catalog::import(
        &db_a,
        vec![make_game(
            "UsuarioOffline",
            "RivalOffline",
            "Torneio Offline",
            "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 1-0",
            "2026.11.20",
            "personal",
        )],
    )
    .unwrap();
    let idx = index_pro_database(&db_a, 100).unwrap();
    assert_eq!(idx.newly_indexed_games, 1);

    let rep = save_repertoire(
        &db_a,
        RepertoireInput {
            id: None,
            profile_id: None,
            name: "Repertório Offline".into(),
            color: "white".into(),
            modality_scope: None,
            description: "1.e4".into(),
            root_fen: None,
        },
    )
    .unwrap();
    add_repertoire_move(
        &db_a,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
            move_uci: "e2e4".into(),
            comment: "Principal".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    sync_repertoire_srs_cards(&db_a, rep.id).unwrap();
    let deck = list_srs_deck(&db_a, Some(rep.id), None, true).unwrap();
    submit_srs_review(
        &db_a,
        SubmitSrsReviewRequest {
            card_id: deck.cards[0].id,
            played_move_uci: "e2e4".into(),
            rating: 3,
            response_time_ms: 900,
        },
    )
    .unwrap();

    let exs = list_academy_exercises(&db_a, &Default::default()).unwrap();
    evaluate_exercise_attempt(
        &db_a,
        EvaluateAttemptRequest {
            exercise_id: exs[0].id,
            mode: "tactics".into(),
            played_moves_uci: exs[0].solution_uci.clone(),
            elapsed_ms: 1800,
            hints_used: 0,
            attempts_count: 1,
            explicit_rating: Some(3),
        },
    )
    .unwrap();

    let _plan = generate_adaptive_plan(&db_a, "offline_audit").unwrap();
    let _tourn = save_tournament(
        &db_a,
        TournamentInput {
            id: None,
            name: "Aberto Local".into(),
            start_date: "2027-02-01".into(),
            end_date: String::new(),
            modality: "Classical".into(),
            objectives: "Precisão".into(),
            rounds_count: 5,
            daily_training_minutes: 45,
            status: "upcoming".into(),
            notes: String::new(),
        },
    )
    .unwrap();

    let opp = save_opponent(
        &db_a,
        OpponentInput {
            id: None,
            display_name: "AdversarioIsolado".into(),
            platform: "manual".into(),
            username: "adv_iso".into(),
            notes: String::new(),
        },
    )
    .unwrap();
    import_opponent_games(
        &db_a,
        opp.id,
        vec![make_game(
            "AdversarioIsolado",
            "Terceiro",
            "Evento Externo",
            "1. d4 d5 2. c4 e6 1-0",
            "2026.11.21",
            "opponent",
        )],
    )
    .unwrap();
    let opp_rep = generate_opponent_prep_report(&db_a, opp.id, None).unwrap();
    assert_eq!(opp_rep.total_games, 1);

    let syz = probe_syzygy_position(&db_a, "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1", Some(true)).unwrap();
    assert_eq!(syz.wdl, SyzygyWdl::Win);
    assert_eq!(syz.mate_in_moves, Some(1));

    let comp_rep = generate_competitive_report(
        &db_a,
        ExportReportRequest {
            report_kind: "competitive_performance".into(),
            format: "markdown".into(),
            modality: None,
            date_from: None,
            date_to: None,
            profile_id: None,
            tournament_id: None,
            opponent_id: None,
        },
    )
    .unwrap();
    assert!(comp_rep.content.contains("Cobertura de análise"));

    // 2) Regressão da auditoria: Dispositivo B possui partida antiga indexada no FTS5.
    //    Ao restaurar backup de A em B, o FTS5 antigo DEVE ser limpo sem órfãos!
    catalog::import(
        &db_b,
        vec![make_game(
            "FantasmaAntigo",
            "RivalFantasma",
            "Evento Que Deve Sumir",
            "1. c4 e5 2. Nc3 Nf6 1-0",
            "2025.01.01",
            "personal",
        )],
    )
    .unwrap();
    index_pro_database(&db_b, 100).unwrap();
    assert_eq!(
        search_pro_database(
            &db_b,
            ProSearchQuery {
                text_query: Some("FantasmaAntigo".into()),
                ..Default::default()
            }
        )
        .unwrap()
        .total_matches,
        1
    );

    let (enc_backup, _) = export_backup_json(&db_a, Some("Auditoria-RC1-2026!")).unwrap();
    apply_backup_json(
        &db_b,
        &enc_backup,
        ApplyBackupOptions {
            mode: BackupMode::Restore,
            passphrase: Some("Auditoria-RC1-2026!".into()),
            apply_preferences: true,
            confirmed: true,
        },
    )
    .unwrap();

    // Verifica que o FTS5 não tem mais registros órfãos do banco antigo de B
    let fts_stale = search_pro_database(
        &db_b,
        ProSearchQuery {
            text_query: Some("FantasmaAntigo".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        fts_stale.total_matches, 0,
        "Restore deve limpar completamente entradas obsoletas de games_fts"
    );
    assert_eq!(get_pro_index_status(&db_b).unwrap().fts5_rows, 0);

    // Após reindexação incremental em B, busca FTS5 encontra apenas os dados restaurados de A
    index_pro_database(&db_b, 100).unwrap();
    assert_eq!(
        search_pro_database(
            &db_b,
            ProSearchQuery {
                text_query: Some("UsuarioOffline".into()),
                ..Default::default()
            }
        )
        .unwrap()
        .total_matches,
        1
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "Benchmark real de escala (100, 1.000 e 10.000 partidas) — executar com --release --ignored --nocapture"]
fn benchmark_scale_100_1000_and_10000_games() {
    let templates = [
        "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 1-0",
        "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 6. Be3 e5 7. Nb3 Be6 8. f3 Be7 1-0",
        "1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. Bg5 Be7 5. e3 O-O 6. Nf3 h6 7. Bh4 b6 8. cxd5 Nxd5 1/2-1/2",
        "1. c4 e5 2. Nc3 Nf6 3. Nf3 Nc6 4. g3 d5 5. cxd5 Nxd5 6. Bg2 Nb6 7. O-O Be7 8. d3 O-O 0-1",
    ];
    let najdorf_fen = "rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R w KQkq - 0 6";

    for total_n in [100usize, 1_000usize, 10_000usize] {
        let dir = temp_dir(&format!("bench_{total_n}"));
        let db = dir.join(format!("scale_{total_n}.sqlite3"));

        // 1) Importação via catalog::import em lotes de 40
        let t_import = Instant::now();
        let mut inserted = 0usize;
        while inserted < total_n {
            let chunk_len = (total_n - inserted).min(40);
            let mut batch = Vec::with_capacity(chunk_len);
            for offset in 0..chunk_len {
                let idx = inserted + offset;
                let pgn = templates[idx % templates.len()];
                batch.push(make_game(
                    &format!("Jogador_{idx}"),
                    &format!("Oponente_{idx}"),
                    &format!("Torneio Scale {}", idx % 25),
                    pgn,
                    "2026.11.20",
                    "reference",
                ));
            }
            catalog::import(&db, batch).unwrap();
            inserted += chunk_len;
        }
        let import_ms = t_import.elapsed().as_millis().max(1);
        let import_per_sec = (total_n as f64) / (import_ms as f64 / 1000.0);
        let bytes_after_import = db_disk_bytes(&db);

        // 2) Indexação incremental ProDB (posições + estrutura de peões + sequências + FTS5)
        let t_index = Instant::now();
        loop {
            let rep = index_pro_database(&db, 2000).unwrap();
            if rep.remaining_games == 0 {
                break;
            }
        }
        let index_ms = t_index.elapsed().as_millis().max(1);
        let st = get_pro_index_status(&db).unwrap();
        let index_per_sec = (total_n as f64) / (index_ms as f64 / 1000.0);
        let bytes_after_index = db_disk_bytes(&db);

        // 3) Consultas
        let t_cat = Instant::now();
        let cat_page = catalog::list(&db, GameQuery::default()).unwrap();
        let cat_ms = t_cat.elapsed().as_micros() as f64 / 1000.0;
        assert!(!cat_page.games.is_empty());

        let t_pos = Instant::now();
        let pos_res = search_pro_database(
            &db,
            ProSearchQuery {
                exact_fen: Some(najdorf_fen.into()),
                limit: Some(50),
                ..Default::default()
            },
        )
        .unwrap();
        let pos_ms = t_pos.elapsed().as_micros() as f64 / 1000.0;
        assert_eq!(pos_res.total_matches, (total_n / 4) as i64);

        let t_pawn = Instant::now();
        let pawn_res = search_pro_database(
            &db,
            ProSearchQuery {
                pawn_structure_fen: Some(najdorf_fen.into()),
                limit: Some(50),
                ..Default::default()
            },
        )
        .unwrap();
        let pawn_ms = t_pawn.elapsed().as_micros() as f64 / 1000.0;
        assert_eq!(pawn_res.total_matches, (total_n / 4) as i64);

        let t_seq = Instant::now();
        let seq_res = search_pro_database(
            &db,
            ProSearchQuery {
                move_sequence: Some("1. e4 c5 2. Nf3 d6 3. d4 cxd4".into()),
                limit: Some(50),
                ..Default::default()
            },
        )
        .unwrap();
        let seq_ms = t_seq.elapsed().as_micros() as f64 / 1000.0;
        assert_eq!(seq_res.total_matches, (total_n / 4) as i64);

        let target_player = format!("Jogador_{}", total_n - 1);
        let t_fts = Instant::now();
        let fts_res = search_pro_database(
            &db,
            ProSearchQuery {
                text_query: Some(target_player),
                ..Default::default()
            },
        )
        .unwrap();
        let fts_ms = t_fts.elapsed().as_micros() as f64 / 1000.0;
        assert_eq!(fts_res.total_matches, 1);

        println!(
            "[SCALE N={total_n}] import={import_ms}ms ({import_per_sec:.1} g/s) | index={index_ms}ms ({index_per_sec:.1} g/s, pos={}) | db_import={:.2}MiB -> db_indexed={:.2}MiB | cat={cat_ms:.2}ms | pos={pos_ms:.2}ms | pawn={pawn_ms:.2}ms | seq={seq_ms:.2}ms | fts5={fts_ms:.2}ms",
            st.total_positions_indexed,
            bytes_after_import as f64 / (1024.0 * 1024.0),
            bytes_after_index as f64 / (1024.0 * 1024.0),
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
