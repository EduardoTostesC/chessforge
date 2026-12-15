use chessforge::{
    academy::evaluator::{
        evaluate_exercise_attempt, list_academy_exercises, EvaluateAttemptRequest,
    },
    analysis::{
        cache::{load_game_analysis, save_game_analysis, AnalysisBudget, SaveGameAnalysisInput},
        metrics::{
            CategoryCounts, EvalSnapshot, GameMetricsSummary, MoveClassification, PlyEvaluation,
        },
        pgn_parser::parse_pgn_mainline,
    },
    backup::{
        apply_backup_file, apply_backup_internal, apply_backup_json,
        crypto::sha256_hex,
        export::{export_backup_json, export_backup_to_file, write_atomic_bytes},
        inspect_backup_file, inspect_backup_json,
        schema::{BackupEnvelope, BackupMode, CURRENT_SCHEMA_VERSION, MIN_COMPATIBLE_SCHEMA},
        ApplyBackupOptions,
    },
    catalog::{self, GameInput, GameQuery},
    coach::{
        generate_adaptive_plan, get_coach_report, log_coach_session, save_coach_profile,
        CoachProfile, LogCoachSessionRequest, StudyPreferences,
    },
    engine::{Options, Score},
    online::Platform,
    openings::{
        repertoire::{
            add_repertoire_move, list_repertoires, load_repertoire_tree, save_repertoire,
            update_repertoire_node, AddMoveRequest, BoardMarking, RepertoireInput,
        },
        training::{
            list_srs_deck, submit_srs_review, sync_repertoire_srs_cards, SubmitSrsReviewRequest,
        },
    },
    persistence::{self, Settings, Theme, Workspace},
    profiles::{self, AccountInput, ProfileInput},
};
use rusqlite::Connection;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static COUNTER: AtomicU64 = AtomicU64::new(1);

fn temp_dir_for(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "chessforge_backup_test_{name}_{}_{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_game(white: &str, black: &str, pgn: &str, date: &str) -> GameInput {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": "Partida Portátil",
        "site": "Local",
        "playedOn": date,
        "round": "1",
        "result": "1-0",
        "eco": "C50",
        "whiteElo": 1700,
        "blackElo": 1680,
        "timeControl": "600+5",
        "ownership": "personal"
    }))
    .unwrap()
}

fn save_sample_analysis(db_path: &std::path::Path, game_id: i64, depth: u8, pgn: &str) {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    let eval_before = EvalSnapshot {
        white_score: Score::Cp(25),
        bound: None,
        depth: depth as u32,
        nodes: Some(25_000),
        wdl_white: Some([360, 520, 120]),
    };
    let eval_after = EvalSnapshot {
        white_score: Score::Cp(-15),
        bound: None,
        depth: depth as u32,
        nodes: Some(26_000),
        wdl_white: Some([340, 520, 140]),
    };

    let ply = PlyEvaluation {
        ply: 1,
        side: "white".into(),
        move_uci: parsed.uci_moves[0].clone(),
        move_san: "e4".into(),
        fen_before: parsed.root_fen.clone(),
        fen_after: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into(),
        eval_before: Some(eval_before),
        eval_after: Some(eval_after),
        depth_before: Some(depth as u32),
        depth_after: Some(depth as u32),
        win_pct_before: Some(52.0),
        win_pct_after: Some(51.2),
        win_pct_loss: Some(0.8),
        wdl_expected_before: Some(0.62),
        wdl_expected_after: Some(0.61),
        cpl: Some(10.0),
        accuracy: Some(96.5),
        classification: MoveClassification::Best,
        best_move_uci: Some(parsed.uci_moves[0].clone()),
        alternatives: vec![],
        reason: "Lance de abertura principal.".into(),
        is_critical: false,
        low_confidence: false,
        budget_comparable: true,
        clock_sec: Some(600.0),
        time_spent_sec: Some(3.0),
    };

    let summary = GameMetricsSummary {
        total_plies: 1,
        evaluated_plies: 1,
        coverage_pct: 100.0,
        low_confidence_plies: 0,
        white_accuracy: Some(96.5),
        black_accuracy: Some(92.0),
        white_acpl: Some(12.0),
        black_acpl: Some(22.0),
        white_acpl_samples: 1,
        black_acpl_samples: 0,
        white_counts: CategoryCounts {
            best: 1,
            ..Default::default()
        },
        black_counts: CategoryCounts::default(),
        critical_plies: vec![],
    };

    let options = Options {
        depth,
        time_ms: 800,
        nodes: None,
        multi_pv: 2,
        threads: 2,
        hash_mb: 64,
    };
    let budget = AnalysisBudget {
        profile_name: "padrao".into(),
        depth,
        time_ms: 800,
        nodes: None,
        multi_pv: 2,
    };
    save_game_analysis(
        db_path,
        &SaveGameAnalysisInput {
            game_id,
            engine_name: "Stockfish 17",
            nnue_network: "nn-test.nnue",
            profile_name: "padrao",
            options,
            budget: &budget,
            status: "completed",
            summary: &summary,
            moves: &[ply],
            elapsed_ms: 420,
            total_nodes: 51_000,
            cache_hits: 0,
            error_message: "",
        },
    )
    .unwrap();
}

fn populate_rich_source_db(db_path: &std::path::Path) -> (i64, i64) {
    // 1. Configurações locais (inclui enginePath específico do Windows que NÃO pode vazar!)
    persistence::save_settings(
        db_path,
        &Settings {
            engine_path: Some(r"C:\SecretLocalTools\stockfish-windows-x86-64-avx2.exe".into()),
            theme: Theme::Light,
            sync_on_startup: true,
            analysis_threads: 4,
            analysis_hash_mb: 128,
            background_analysis_threads: 2,
            ..Settings::default()
        },
    )
    .unwrap();

    // 2. Workspace de estudo
    persistence::save_workspace(
        db_path,
        &Workspace {
            pgn: "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 *".into(),
            cursor: 4,
            flipped: true,
        },
    )
    .unwrap();

    // 3. Perfis locais + contas vinculadas
    let profile = profiles::save_profile(
        db_path,
        ProfileInput {
            id: None,
            display_name: "Eduardo Principal".into(),
            is_primary: true,
        },
    )
    .unwrap();
    profiles::upsert_account(
        db_path,
        AccountInput {
            id: None,
            profile_id: profile.id,
            platform: Platform::Lichess,
            username: "eduardo_cf".into(),
            auto_sync: true,
        },
    )
    .unwrap();

    // 4. Partidas + PGNs + origens + análises
    let pgn1 = "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 1-0";
    let pgn2 = "1. d4 d5 2. c4 e6 3. Nc3 Nf6 1-0";
    catalog::import(
        db_path,
        vec![
            make_game("eduardo_cf", "Adversario1", pgn1, "2026.11.20"),
            make_game("eduardo_cf", "Adversario2", pgn2, "2026.11.22"),
        ],
    )
    .unwrap();

    let page = catalog::list(db_path, GameQuery::default()).unwrap();
    assert_eq!(page.games.len(), 2);
    let g1_id = page
        .games
        .iter()
        .find(|g| g.black == "Adversario1")
        .unwrap()
        .id;
    let g2_id = page
        .games
        .iter()
        .find(|g| g.black == "Adversario2")
        .unwrap()
        .id;

    // Marca origem externa e tombstone para testar transferência integral
    {
        let conn = Connection::open(db_path).unwrap();
        conn.execute(
            "INSERT INTO game_sources (platform, external_id, game_id, source_url)
             VALUES ('lichess', 'LICH-9991', ?1, 'https://lichess.org/LICH-9991')",
            [g1_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO deleted_game_sources (platform, external_id, white, black, played_on, source_url, pgn)
             VALUES ('chesscom', 'CC-DELETED-1', 'eduardo_cf', 'RivalRemovido', '2026.11.01', 'https://chess.com/game/1', '1. e4 e5 1-0')",
            [],
        )
        .unwrap();
    }

    // 5. Análise Stockfish + orçamento
    save_sample_analysis(db_path, g1_id, 20, pgn1);

    // 6. Repertório + nós + anotações + marcações gráficas + cartão/revisão FSRS-5
    let rep = save_repertoire(
        db_path,
        RepertoireInput {
            id: None,
            profile_id: Some(profile.id),
            name: "Repertório Brancas e4".into(),
            color: "white".into(),
            modality_scope: None,
            description: "Italiana e Ruy Lopez".into(),
            root_fen: None,
        },
    )
    .unwrap();
    add_repertoire_move(
        db_path,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
            move_uci: "e2e4".into(),
            comment: "Lance principal sólido".into(),
            nag: "!".into(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    update_repertoire_node(
        db_path,
        rep.id,
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -",
        "Controlar o centro imediatamente.",
        &[BoardMarking {
            kind: "arrow".into(),
            from: "e2".into(),
            to: Some("e4".into()),
            color: "green".into(),
        }],
    )
    .unwrap();
    sync_repertoire_srs_cards(db_path, rep.id).unwrap();
    let deck = list_srs_deck(db_path, Some(rep.id), None, true).unwrap();
    assert!(!deck.cards.is_empty());
    submit_srs_review(
        db_path,
        SubmitSrsReviewRequest {
            card_id: deck.cards[0].id,
            played_move_uci: "e2e4".into(),
            rating: 3,
            response_time_ms: 1450,
        },
    )
    .unwrap();

    // 7. Academia (exercícios + tentativas)
    let exercises = list_academy_exercises(db_path, &Default::default()).unwrap();
    assert!(!exercises.is_empty());
    let first_ex = &exercises[0];
    evaluate_exercise_attempt(
        db_path,
        EvaluateAttemptRequest {
            exercise_id: first_ex.id,
            mode: "tactics".into(),
            played_moves_uci: first_ex.solution_uci.clone(),
            elapsed_ms: 3200,
            hints_used: 0,
            attempts_count: 1,
            explicit_rating: Some(3),
        },
    )
    .unwrap();

    // 8. Treinador Adaptativo (perfil + plano + sessão)
    save_coach_profile(
        db_path,
        CoachProfile {
            daily_minutes: 50,
            training_days: vec!["mon".into(), "wed".into(), "fri".into()],
            primary_modality: "Rapid".into(),
            chess_goal: "Alcançar 1900 FIDE/Lichess".into(),
            next_tournament_name: "Aberto Regional".into(),
            next_tournament_date: "2027-02-15".into(),
            study_preferences: StudyPreferences::default(),
            weekly_exercise_goal: 40,
            weekly_review_games_goal: 4,
            weekly_srs_goal: 30,
            updated_at_ms: 0,
        },
    )
    .unwrap();
    let plan = generate_adaptive_plan(db_path, "backup_test_init").unwrap();
    log_coach_session(
        db_path,
        LogCoachSessionRequest {
            plan_id: Some(plan.id),
            date_ymd: Some("2026-11-30".into()),
            block_pillar: "tactics".into(),
            title: "Bloco de cálculo".into(),
            planned_minutes: 25,
            completed_minutes: 25,
            completed: true,
            notes: "Sessão concluída no Windows".into(),
        },
    )
    .unwrap();

    (g1_id, g2_id)
}

#[test]
fn roundtrip_all_12_domains_windows_to_android_unencrypted_and_encrypted() {
    let dir = temp_dir_for("roundtrip");
    let win_db = dir.join("windows.sqlite3");
    let android_db = dir.join("android.sqlite3");
    let backup_file = dir.join("windows-export.cfbackup");

    populate_rich_source_db(&win_db);

    // Mantém conexão WAL ativa aberta na origem para provar que a API Online Backup do SQLite
    // captura snapshot consistente sem corrupção e sem copiar arquivo WAL aberto diretamente!
    let _active_wal_conn = Connection::open(&win_db).unwrap();

    // 1) Exportação NÃO criptografada para arquivo
    let export_plain = export_backup_to_file(&win_db, &backup_file, None).unwrap();
    assert!(!export_plain.encrypted);
    assert_eq!(export_plain.record_counts.games, 2);
    assert_eq!(export_plain.record_counts.analyses, 1);
    assert_eq!(export_plain.record_counts.repertoires, 1);
    assert_eq!(export_plain.record_counts.srs_review_logs, 1);
    assert!(export_plain.record_counts.academy_attempts >= 1);
    assert!(export_plain.record_counts.coach_plans >= 1);
    assert!(export_plain.record_counts.coach_sessions >= 1);

    // Verifica que o caminho local da engine NUNCA vazou no arquivo `.cfbackup`
    let raw_plain = fs::read_to_string(&backup_file).unwrap();
    assert!(!raw_plain.contains("SecretLocalTools"));
    assert!(!raw_plain.contains("stockfish-windows"));

    // 2) Exportação CRIPTOGRAFADA (Argon2id + XChaCha20-Poly1305)
    let pass = "SenhaForte-ChessForge-2026!";
    let (encrypted_json, export_enc) = export_backup_json(&win_db, Some(pass)).unwrap();
    assert!(export_enc.encrypted);
    assert!(!encrypted_json.contains("eduardo_cf")); // Payload real está cifrado!
    assert!(!encrypted_json.contains("SecretLocalTools"));

    // Pré-configura dispositivo "Android" com sua própria engine local embarcada
    persistence::save_settings(
        &android_db,
        &Settings {
            engine_path: Some("/data/app/com.chessforge/lib/arm64/libstockfish.so".into()),
            theme: Theme::Dark,
            sync_on_startup: false,
            analysis_threads: 1,
            analysis_hash_mb: 32,
            background_analysis_threads: 1,
            ..Settings::default()
        },
    )
    .unwrap();

    // 3) Inspeção sem senha informa que senha é necessária
    let locked_preview = inspect_backup_json(&android_db, &encrypted_json, None).unwrap();
    assert!(locked_preview.requires_passphrase);
    assert!(!locked_preview.checksum_verified);

    // 4) Inspeção com senha correta valida SHA-256 e contagem de registros novos
    let unlocked_preview = inspect_backup_json(&android_db, &encrypted_json, Some(pass)).unwrap();
    assert!(!unlocked_preview.requires_passphrase);
    assert!(unlocked_preview.checksum_verified);
    assert!(unlocked_preview.schema_compatible);
    assert_eq!(unlocked_preview.new_games, 2);
    assert_eq!(unlocked_preview.new_repertoires, 1);

    // 5) Restaura backup criptografado no "Android"
    let apply_rep = apply_backup_json(
        &android_db,
        &encrypted_json,
        ApplyBackupOptions {
            mode: BackupMode::Restore,
            passphrase: Some(pass.into()),
            apply_preferences: true,
            confirmed: true,
        },
    )
    .unwrap();
    assert!(apply_rep.safety_snapshot_created);
    assert!(apply_rep.engine_path_preserved);
    assert!(apply_rep.preferences_applied);
    assert_eq!(apply_rep.games_added, 2);
    assert_eq!(apply_rep.analyses_applied, 1);
    assert_eq!(apply_rep.repertoires_applied, 1);
    assert_eq!(apply_rep.srs_logs_added, 1);
    assert!(apply_rep.attempts_added >= 1);
    assert!(apply_rep.coach_items_applied >= 2);

    // Após commit bem-sucedido, o snapshot temporário pré-restauração é limpo automaticamente
    let pre_restore_path = PathBuf::from(format!("{}.pre-restore.bak", android_db.display()));
    assert!(!pre_restore_path.exists());

    // 6) Valida TODOS os domínios restaurados + preservação absoluta do engine_path local!
    let loaded = persistence::load(&android_db).unwrap();
    assert_eq!(
        loaded.settings.engine_path.as_deref(),
        Some("/data/app/com.chessforge/lib/arm64/libstockfish.so")
    );
    assert_eq!(loaded.settings.theme, Theme::Light);
    assert!(loaded.settings.sync_on_startup);
    let ws = loaded.workspace.expect("workspace restaurado");
    assert_eq!(ws.cursor, 4);
    assert!(ws.flipped);
    assert!(ws.pgn.contains("Bb5"));

    let restored_profiles = profiles::list_profiles(&android_db).unwrap();
    assert_eq!(restored_profiles.len(), 1);
    assert_eq!(restored_profiles[0].display_name, "Eduardo Principal");
    assert_eq!(restored_profiles[0].accounts.len(), 1);
    assert_eq!(restored_profiles[0].accounts[0].username, "eduardo_cf");

    let restored_games = catalog::list(&android_db, GameQuery::default()).unwrap();
    assert_eq!(restored_games.games.len(), 2);
    let restored_g1 = restored_games
        .games
        .iter()
        .find(|g| g.black == "Adversario1")
        .unwrap();
    let restored_analysis = load_game_analysis(&android_db, restored_g1.id)
        .unwrap()
        .expect("análise restaurada");
    assert_eq!(restored_analysis.engine_name, "Stockfish 17");
    assert_eq!(
        restored_analysis.moves[0]
            .eval_before
            .as_ref()
            .unwrap()
            .depth,
        20
    );

    let restored_reps = list_repertoires(&android_db).unwrap();
    assert_eq!(restored_reps.len(), 1);
    let tree = load_repertoire_tree(&android_db, restored_reps[0].id).unwrap();
    assert!(!tree.edges.is_empty());
    let root_node = tree
        .nodes
        .iter()
        .find(|n| n.comment.contains("Controlar o centro"))
        .expect("anotação do nó preservada");
    assert_eq!(root_node.markings.len(), 1);

    let coach_report = get_coach_report(&android_db).unwrap();
    assert_eq!(coach_report.profile.daily_minutes, 50);
    assert_eq!(coach_report.profile.next_tournament_name, "Aberto Regional");
    assert!(!coach_report.recent_sessions.is_empty());

    // Também valida inspect direto por arquivo `.cfbackup` não criptografado
    let file_preview = inspect_backup_file(&android_db, &backup_file, None).unwrap();
    assert!(file_preview.checksum_verified);
    assert_eq!(file_preview.duplicate_games, 2);
    assert_eq!(file_preview.new_games, 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn import_vs_merge_deduplication_conflict_resolution_and_tombstones() {
    let dir = temp_dir_for("merge_conflicts");
    let dev_a = dir.join("device_a.sqlite3");
    let dev_b = dir.join("device_b.sqlite3");

    let shared_pgn = "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 1-0";
    let only_a_pgn = "1. c4 e5 2. Nc3 Nf6 1-0";
    let only_b_pgn = "1. f4 d5 2. Nf3 Nf6 1-0";

    // Device A: partida compartilhada com análise PROFUNDA (depth 24) + partida exclusiva A
    catalog::import(
        &dev_a,
        vec![
            make_game("Jogador", "RivalShared", shared_pgn, "2026.11.10"),
            make_game("Jogador", "RivalA", only_a_pgn, "2026.11.11"),
        ],
    )
    .unwrap();
    let g_shared_a = catalog::list(&dev_a, GameQuery::default())
        .unwrap()
        .games
        .into_iter()
        .find(|g| g.black == "RivalShared")
        .unwrap();
    save_sample_analysis(&dev_a, g_shared_a.id, 24, shared_pgn);

    // Repertório compartilhado em A com 1 lance (e4) e 1 revisão FSRS-5
    let rep_a = save_repertoire(
        &dev_a,
        RepertoireInput {
            id: None,
            profile_id: None,
            name: "Siciliana".into(),
            color: "white".into(),
            modality_scope: None,
            description: "Base A".into(),
            root_fen: None,
        },
    )
    .unwrap();
    add_repertoire_move(
        &dev_a,
        AddMoveRequest {
            repertoire_id: rep_a.id,
            parent_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
            move_uci: "e2e4".into(),
            comment: "Linha A".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    sync_repertoire_srs_cards(&dev_a, rep_a.id).unwrap();
    let deck_a = list_srs_deck(&dev_a, Some(rep_a.id), None, true).unwrap();
    submit_srs_review(
        &dev_a,
        SubmitSrsReviewRequest {
            card_id: deck_a.cards[0].id,
            played_move_uci: "e2e4".into(),
            rating: 3,
            response_time_ms: 1200,
        },
    )
    .unwrap();

    // Device B: mesma partida compartilhada com análise MAIS RASA (depth 14) + partida exclusiva B
    catalog::import(
        &dev_b,
        vec![
            make_game("Jogador", "RivalShared", shared_pgn, "2026.11.10"),
            make_game("Jogador", "RivalB", only_b_pgn, "2026.11.12"),
        ],
    )
    .unwrap();
    let g_shared_b = catalog::list(&dev_b, GameQuery::default())
        .unwrap()
        .games
        .into_iter()
        .find(|g| g.black == "RivalShared")
        .unwrap();
    save_sample_analysis(&dev_b, g_shared_b.id, 14, shared_pgn);

    // Em Device B, o mesmo repertório tem e4 + d4 (linha adicional) e 3 revisões FSRS-5 (mais avançado!)
    let rep_b = save_repertoire(
        &dev_b,
        RepertoireInput {
            id: None,
            profile_id: None,
            name: "Siciliana".into(),
            color: "white".into(),
            modality_scope: None,
            description: "Base B atualizada".into(),
            root_fen: None,
        },
    )
    .unwrap();
    add_repertoire_move(
        &dev_b,
        AddMoveRequest {
            repertoire_id: rep_b.id,
            parent_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
            move_uci: "e2e4".into(),
            comment: "Linha A enriquecida em B".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    add_repertoire_move(
        &dev_b,
        AddMoveRequest {
            repertoire_id: rep_b.id,
            parent_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into(),
            move_uci: "d2d4".into(),
            comment: "Alternativa B".into(),
            nag: String::new(),
            is_preferred: Some(false),
        },
    )
    .unwrap();
    sync_repertoire_srs_cards(&dev_b, rep_b.id).unwrap();
    let deck_b = list_srs_deck(&dev_b, Some(rep_b.id), None, true).unwrap();
    let card_b_e4 = deck_b
        .cards
        .iter()
        .find(|c| c.expected_moves.iter().any(|m| m.move_uci == "e2e4"))
        .unwrap();
    for _ in 0..3 {
        submit_srs_review(
            &dev_b,
            SubmitSrsReviewRequest {
                card_id: card_b_e4.id,
                played_move_uci: "e2e4".into(),
                rating: 4,
                response_time_ms: 900,
            },
        )
        .unwrap();
    }

    let (backup_b_json, _) = export_backup_json(&dev_b, None).unwrap();

    // 1) Modo IMPORT em A: adiciona RivalB, pula RivalShared sem alterar análise nem cartão FSRS de A
    let dev_a_import_copy = dir.join("device_a_import.sqlite3");
    chessforge::backup::export::snapshot_sqlite_to_file(&dev_a, &dev_a_import_copy).unwrap();
    let rep_import = apply_backup_json(
        &dev_a_import_copy,
        &backup_b_json,
        ApplyBackupOptions {
            mode: BackupMode::Import,
            passphrase: None,
            apply_preferences: false,
            confirmed: true,
        },
    )
    .unwrap();
    assert_eq!(rep_import.games_added, 1);
    assert_eq!(rep_import.games_skipped_duplicate, 1);
    let import_games = catalog::list(&dev_a_import_copy, GameQuery::default()).unwrap();
    assert_eq!(import_games.games.len(), 3); // Shared + A + B (zero duplicatas)

    // 2) Modo MERGE em A:
    //    - mantém todas as 3 partidas sem duplicatas
    //    - NÃO regride análise depth 24 -> depth 14!
    //    - une a aresta `d2d4` ao repertório "Siciliana"
    //    - promove estado FSRS-5 do cartão `e2e4` (reps=3 de B > reps=1 de A) e acumula review logs sem duplicar!
    let rep_merge = apply_backup_json(
        &dev_a,
        &backup_b_json,
        ApplyBackupOptions {
            mode: BackupMode::Merge,
            passphrase: None,
            apply_preferences: false,
            confirmed: true,
        },
    )
    .unwrap();
    assert_eq!(rep_merge.games_added, 1);
    assert_eq!(rep_merge.games_merged, 1);
    assert!(rep_merge.conflicts_resolved >= 1);

    let merged_games = catalog::list(&dev_a, GameQuery::default()).unwrap();
    assert_eq!(merged_games.games.len(), 3);

    let shared_after = merged_games
        .games
        .iter()
        .find(|g| g.black == "RivalShared")
        .unwrap();
    let analysis_after = load_game_analysis(&dev_a, shared_after.id)
        .unwrap()
        .expect("análise preservada");
    assert_eq!(
        analysis_after.moves[0].eval_before.as_ref().unwrap().depth,
        24,
        "Merge nunca deve regredir análise mais profunda (depth 24) para análise mais rasa (depth 14)"
    );

    let reps_after = list_repertoires(&dev_a).unwrap();
    assert_eq!(reps_after.len(), 1);
    let tree_after = load_repertoire_tree(&dev_a, reps_after[0].id).unwrap();
    let move_ucis: Vec<&str> = tree_after
        .edges
        .iter()
        .map(|e| e.move_uci.as_str())
        .collect();
    assert!(move_ucis.contains(&"e2e4"));
    assert!(move_ucis.contains(&"d2d4"));

    let deck_after = list_srs_deck(&dev_a, Some(reps_after[0].id), None, true).unwrap();
    let e4_card = deck_after
        .cards
        .iter()
        .find(|c| c.expected_moves.iter().any(|m| m.move_uci == "e2e4"))
        .unwrap();
    assert!(
        e4_card.reps >= 3,
        "Merge deve preservar o progresso FSRS-5 mais avançado (reps={})",
        e4_card.reps
    );

    // Re-aplicar o mesmo merge é idempotente (zero novas partidas ou duplicatas)
    let rep_merge_again = apply_backup_json(
        &dev_a,
        &backup_b_json,
        ApplyBackupOptions {
            mode: BackupMode::Merge,
            passphrase: None,
            apply_preferences: false,
            confirmed: true,
        },
    )
    .unwrap();
    assert_eq!(rep_merge_again.games_added, 0);
    assert_eq!(
        catalog::list(&dev_a, GameQuery::default())
            .unwrap()
            .games
            .len(),
        3
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn schema_version_compatibility_old_schema_and_future_schema_rejection() {
    let dir = temp_dir_for("schema_compat");
    let src_db = dir.join("src.sqlite3");
    let dst_db = dir.join("dst.sqlite3");

    catalog::import(
        &src_db,
        vec![make_game(
            "Brancas",
            "Pretas",
            "1. e4 e5 2. Nf3 Nc6 1-0",
            "2026.10.01",
        )],
    )
    .unwrap();

    let (raw, _) = export_backup_json(&src_db, None).unwrap();
    let mut env: BackupEnvelope = serde_json::from_str(&raw).unwrap();

    // 1) Schema mais antigo compatível (v6 — anterior a Academy/Coach/Openings)
    env.manifest.schema_version = MIN_COMPATIBLE_SCHEMA;
    if let Some(ref mut payload) = env.payload {
        payload.repertoires.clear();
        payload.academy_exercises.clear();
        payload.coach_plans.clear();
        payload.coach_profile = None;
        let canonical = serde_json::to_vec(payload).unwrap();
        env.manifest.payload_sha256 = sha256_hex(&canonical);
        env.manifest.payload_bytes = canonical.len();
    }
    let old_schema_json = serde_json::to_string(&env).unwrap();

    let preview_old = inspect_backup_json(&dst_db, &old_schema_json, None).unwrap();
    assert!(preview_old.schema_compatible);
    assert!(preview_old.checksum_verified);
    assert!(preview_old
        .warnings
        .iter()
        .any(|w| w.contains("schema mais antigo")));

    let apply_old = apply_backup_json(
        &dst_db,
        &old_schema_json,
        ApplyBackupOptions {
            mode: BackupMode::Import,
            passphrase: None,
            apply_preferences: false,
            confirmed: true,
        },
    )
    .unwrap();
    assert_eq!(apply_old.games_added, 1);

    // 2) Schema mais novo incompatível (ex: v99) deve ser rejeitado explicitamente
    env.manifest.schema_version = CURRENT_SCHEMA_VERSION + 89;
    let future_json = serde_json::to_string(&env).unwrap();
    let err_future = inspect_backup_json(&dst_db, &future_json, None).unwrap_err();
    assert!(err_future.contains("versão mais nova"));

    // 3) Schema abaixo do mínimo compatível (ex: v5) deve ser rejeitado
    env.manifest.schema_version = MIN_COMPATIBLE_SCHEMA - 1;
    let too_old_json = serde_json::to_string(&env).unwrap();
    let err_too_old = inspect_backup_json(&dst_db, &too_old_json, None).unwrap_err();
    assert!(err_too_old.contains("anterior ao mínimo compatível"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupted_tampered_wrong_passphrase_truncated_and_invalid_fen_rejected() {
    let dir = temp_dir_for("tamper");
    let src_db = dir.join("src.sqlite3");
    let dst_db = dir.join("dst.sqlite3");

    catalog::import(
        &src_db,
        vec![make_game(
            "Autor",
            "Oponente",
            "1. e4 e5 2. Nf3 Nc6 1-0",
            "2026.11.01",
        )],
    )
    .unwrap();

    let (plain_json, _) = export_backup_json(&src_db, None).unwrap();
    let (enc_json, _) = export_backup_json(&src_db, Some("segredo-correto-2026")).unwrap();

    // 1) Arquivo truncado/incompleto
    let truncated = &plain_json[..plain_json.len() / 2];
    assert!(inspect_backup_json(&dst_db, truncated, None).is_err());

    // 2) Payload adulterado sem atualizar SHA-256 -> falha de integridade
    let tampered_plain = plain_json.replace("Oponente", "Adulterado");
    let err_sha = inspect_backup_json(&dst_db, &tampered_plain, None).unwrap_err();
    assert!(err_sha.contains("SHA-256"));

    // 3) Senha errada no backup criptografado -> rejeitado
    let err_wrong_pass =
        inspect_backup_json(&dst_db, &enc_json, Some("senha-errada-123")).unwrap_err();
    assert!(
        err_wrong_pass.contains("Senha incorreta")
            || err_wrong_pass.contains("corrompido")
            || err_wrong_pass.contains("adulterado")
    );

    // 4) Adulteração de metadado do manifesto (AAD binding) no backup criptografado -> rejeitado
    let mut enc_env: BackupEnvelope = serde_json::from_str(&enc_json).unwrap();
    enc_env.manifest.source_platform = "spoofed-os".into();
    let tampered_aad_json = serde_json::to_string(&enc_env).unwrap();
    assert!(
        inspect_backup_json(&dst_db, &tampered_aad_json, Some("segredo-correto-2026")).is_err()
    );

    // 5) FEN inválida dentro de um payload com SHA-256 recalculado -> rejeitado pelo validador enxadrístico!
    let mut bad_fen_env: BackupEnvelope = serde_json::from_str(&plain_json).unwrap();
    if let Some(ref mut payload) = bad_fen_env.payload {
        payload.games[0].initial_fen = "invalid-fen-not-chess".into();
        let bytes = serde_json::to_vec(payload).unwrap();
        bad_fen_env.manifest.payload_sha256 = sha256_hex(&bytes);
        bad_fen_env.manifest.payload_bytes = bytes.len();
    }
    let bad_fen_json = serde_json::to_string(&bad_fen_env).unwrap();
    let err_fen = inspect_backup_json(&dst_db, &bad_fen_json, None).unwrap_err();
    assert!(err_fen.contains("FEN"));

    // Confirma que nenhum desses testes corrompeu ou inseriu dados em `dst_db`
    assert_eq!(
        catalog::list(&dst_db, GameQuery::default())
            .unwrap()
            .games
            .len(),
        0
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn insufficient_disk_space_atomic_write_leaves_no_partial_file() {
    let dir = temp_dir_for("disk_full");
    let target = dir.join("out.cfbackup");
    let payload = vec![b'X'; 4096];

    let err = write_atomic_bytes(&target, &payload, Some(512)).unwrap_err();
    assert!(err.contains("Espaço insuficiente"));
    assert!(
        !target.exists(),
        "Arquivo parcial não pode existir após falha"
    );
    assert!(
        !target.with_extension("cfbackup.tmp").exists(),
        "Arquivo temporário não pode sobrar após falha"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn interrupted_restore_rolls_back_atomically_and_preserves_safety_snapshot() {
    let dir = temp_dir_for("interrupted_restore");
    let dst_db = dir.join("destination.sqlite3");
    let src_db = dir.join("source.sqlite3");

    // Estado inicial do dispositivo destino
    persistence::save_settings(
        &dst_db,
        &Settings {
            engine_path: Some(r"C:\Local\stockfish.exe".into()),
            theme: Theme::Dark,
            sync_on_startup: false,
            analysis_threads: 2,
            analysis_hash_mb: 64,
            background_analysis_threads: 1,
            ..Settings::default()
        },
    )
    .unwrap();
    catalog::import(
        &dst_db,
        vec![make_game(
            "LocalOriginal",
            "AdversarioOriginal",
            "1. d4 d5 2. c4 e6 1-0",
            "2026.11.05",
        )],
    )
    .unwrap();

    // Backup diferente vindo de outro dispositivo
    catalog::import(
        &src_db,
        vec![make_game(
            "BackupRemoto",
            "AdversarioRemoto",
            "1. e4 e5 2. Nf3 Nc6 1-0",
            "2026.11.29",
        )],
    )
    .unwrap();
    let (backup_json, _) = export_backup_json(&src_db, None).unwrap();

    // Simula interrupção/falha imediatamente antes do COMMIT durante uma restauração completa!
    let err = apply_backup_internal(
        &dst_db,
        &backup_json,
        ApplyBackupOptions {
            mode: BackupMode::Restore,
            passphrase: None,
            apply_preferences: true,
            confirmed: true,
        },
        true,
    )
    .unwrap_err();
    assert!(err.contains("Interrupção") || err.contains("revertida"));

    // Banco de destino DEVE estar 100% intacto (rollback atômico)
    let games_after = catalog::list(&dst_db, GameQuery::default()).unwrap();
    assert_eq!(games_after.games.len(), 1);
    assert_eq!(games_after.games[0].white, "LocalOriginal");
    assert_eq!(
        persistence::load(&dst_db)
            .unwrap()
            .settings
            .engine_path
            .as_deref(),
        Some(r"C:\Local\stockfish.exe")
    );

    // E o snapshot de segurança `.pre-restore.bak` DEVE existir e ser um banco SQLite legível com os dados originais!
    let safety_path = PathBuf::from(format!("{}.pre-restore.bak", dst_db.display()));
    assert!(safety_path.exists());
    let safety_games = catalog::list(&safety_path, GameQuery::default()).unwrap();
    assert_eq!(safety_games.games.len(), 1);
    assert_eq!(safety_games.games[0].white, "LocalOriginal");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn confirmation_required_before_modifying_database() {
    let dir = temp_dir_for("confirm_gate");
    let src_db = dir.join("src.sqlite3");
    let dst_db = dir.join("dst.sqlite3");

    catalog::import(
        &src_db,
        vec![make_game(
            "Brancas",
            "Pretas",
            "1. e4 e5 2. Nf3 Nc6 1-0",
            "2026.11.15",
        )],
    )
    .unwrap();
    let backup_path = dir.join("pack.cfbackup");
    export_backup_to_file(&src_db, &backup_path, None).unwrap();

    let err = apply_backup_file(
        &dst_db,
        &backup_path,
        ApplyBackupOptions {
            mode: BackupMode::Restore,
            passphrase: None,
            apply_preferences: true,
            confirmed: false,
        },
    )
    .unwrap_err();
    assert!(err.contains("Confirmação explícita"));
    assert_eq!(
        catalog::list(&dst_db, GameQuery::default())
            .unwrap()
            .games
            .len(),
        0
    );

    let _ = fs::remove_dir_all(&dir);
}
