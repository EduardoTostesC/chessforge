use std::{
    fs,
    io::{BufReader, Cursor},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use chessforge::{
    academy::{
        evaluator::load_exercise_by_id,
        lichess_import::{import_from_reader_cancelable, LichessImportFilter},
    },
    tactics::{
        cycles::{
            create_repetition_set, get_repetition_cycle_detail, start_next_repetition_cycle,
            submit_repetition_cycle_attempt,
        },
        get_tactical_academy_overview, load_tactical_profile,
        priorities::compute_tactical_priorities,
        schema::{
            CreateRepetitionSetRequest, StartTacticalSessionRequest,
            SubmitRepetitionCycleAttemptRequest, SubmitTacticalSessionMoveRequest,
            TacticalTrainingMode,
        },
        start_tactical_session, submit_tactical_session_move,
        tracks::{
            install_offline_tactical_pack, sync_tactical_theme_index,
            uninstall_offline_tactical_pack,
        },
        update_tactical_session_status,
        validator::validate_tactical_move,
    },
};
use rusqlite::Connection;

fn temp_db(label: &str) -> (PathBuf, PathBuf) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("chessforge_tac_{label}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    let db = dir.join("tactical_academy.sqlite3");
    (dir, db)
}

#[test]
fn lichess_streaming_import_applies_first_move_indexes_themes_and_honors_cancellation() {
    let (dir, db) = temp_db("lichess_cancelable");

    // 1) Formato oficial Lichess CC0: Moves[0] (g8h8 ou c7c6) deve ser aplicado ao FEN antes de exibir!
    let csv = concat!(
        "PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags\n",
        "lic001,6k1/5ppp/8/8/8/2Q5/5PPP/4R1K1 b - - 0 1,g8h8 e1e8,1120,75,96,5400,backRankMate mateIn1,https://lichess.org/abc123#40,Italian_Game\n",
        "lic002,3q2k1/5ppp/8/2N5/8/8/5PPP/6K1 b - - 0 1,g8f8 c5e6,1280,80,92,4100,fork short,https://lichess.org/def456#32,Sicilian_Defense\n",
    );
    let filter = LichessImportFilter {
        max_puzzles: 50,
        max_scan_rows: 1000,
        ..Default::default()
    };

    let rep = import_from_reader_cancelable(
        &db,
        BufReader::new(Cursor::new(csv.as_bytes())),
        "local_file",
        "fixture.csv",
        "test-cc0",
        &filter,
        None,
    )
    .unwrap();
    assert_eq!(rep.status, "completed");
    assert_eq!(rep.imported_rows, 2);
    assert_eq!(rep.license, "CC0-1.0");

    // Indexa incrementalmente os temas importados nas 31 trilhas
    let links = sync_tactical_theme_index(&db).unwrap();
    assert!(links >= 2);

    // Confirma que Moves[0] (g8h8) foi aplicado ao prompt_fen (rei preto agora em h8, vez das Brancas!)
    let conn = Connection::open(&db).unwrap();
    let (prompt_fen, setup_move, sol_json, source_url, license): (
        String,
        String,
        String,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT prompt_fen, setup_move_uci, solution_uci_json, source_url, source_license
             FROM academy_exercises WHERE external_key = 'lichess:lic001'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    assert_eq!(setup_move, "g8h8");
    assert!(
        prompt_fen.starts_with("7k/"),
        "FEN após Moves[0] deve ter rei em h8: {prompt_fen}"
    );
    assert!(
        prompt_fen.contains(" w "),
        "Após lance preto g8h8, deve ser vez das Brancas"
    );
    assert!(sol_json.contains("e1e8"));
    assert_eq!(source_url, "https://lichess.org/abc123#40");
    assert_eq!(license, "CC0-1.0");
    drop(conn);

    // 2) Cancelamento imediato respeitado sem erro e registrado como `partial`
    let cancel_flag = Arc::new(AtomicBool::new(true));
    cancel_flag.store(true, Ordering::SeqCst);
    let cancelled_rep = import_from_reader_cancelable(
        &db,
        BufReader::new(Cursor::new(csv.as_bytes())),
        "local_file",
        "fixture_cancelled.csv",
        "test-cc0",
        &filter,
        Some(cancel_flag.as_ref()),
    )
    .unwrap();
    assert_eq!(cancelled_rep.status, "partial");
    assert_eq!(cancelled_rep.imported_rows, 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn offline_packs_and_validation_accept_equivalent_mates_and_syzygy_endgame_alternatives() {
    let (dir, db) = temp_db("packs_and_validator");

    let ov0 = get_tactical_academy_overview(&db, None).unwrap();
    assert_eq!(
        ov0.tracks.len(),
        31,
        "todas as 31 trilhas táticas presentes"
    );
    assert_eq!(ov0.offline_packs.len(), 3);

    // Instala pacotes opcionais de Mates e Finais/Defesa (modelo modular para Android)
    let added_mates = install_offline_tactical_pack(&db, "cf-tac-pack-mates-attack").unwrap();
    let added_end = install_offline_tactical_pack(&db, "cf-tac-pack-endgame-defense").unwrap();
    assert!(added_mates > 0);
    assert!(added_end > 0);

    // 1) Validação de múltiplos mates em 1: tac:m1:b2 tem solução principal a2a8, mas a2h2 também é mate-em-1!
    let conn = Connection::open(&db).unwrap();
    let mate_id: i64 = conn
        .query_row(
            "SELECT id FROM academy_exercises WHERE external_key = 'tac:m1:b2'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mate_ex = load_exercise_by_id(&conn, mate_id, 0).unwrap().unwrap();
    let res_alt_mate =
        validate_tactical_move(&db, &mate_ex, &["a2h2".into()], false, true).unwrap();
    assert!(res_alt_mate.solved);
    assert!(res_alt_mate.used_equivalent_alt);

    // 2) Validação via Tablebase / Oráculo de Finais (K+P vs K):
    // Remove temporariamente equivalent_first_moves para provar que o oráculo Syzygy aceita `e6f6` mesmo fora da lista!
    let eg_id: i64 = conn
        .query_row(
            "SELECT id FROM academy_exercises WHERE external_key = 'tac:endgame:i1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut eg_ex = load_exercise_by_id(&conn, eg_id, 0).unwrap().unwrap();
    eg_ex.equivalent_first_moves.clear();
    let res_syzygy = validate_tactical_move(&db, &eg_ex, &["e6f6".into()], false, true).unwrap();
    assert!(
        res_syzygy.solved,
        "oráculo Syzygy deve aceitar e6f6 como alternativa vencedora equivalente"
    );
    assert_eq!(res_syzygy.validation_source, "syzygy_tablebase");

    // 3) Lance ilegal deve ser rejeitado pela camada de regras `cozy-chess`
    let illegal = validate_tactical_move(&db, &eg_ex, &["e6a1".into()], false, true);
    assert!(illegal.is_err());

    drop(conn);

    // 4) Desinstalação limpa de pacote opcional para liberar espaço (Android)
    let removed = uninstall_offline_tactical_pack(&db, "cf-tac-pack-endgame-defense").unwrap();
    assert!(removed > 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn training_modes_pause_resume_blind_calculation_mastery_exam_and_fsrs() {
    let (dir, db) = temp_db("training_modes");
    get_tactical_academy_overview(&db, None).unwrap();
    install_offline_tactical_pack(&db, "cf-tac-pack-mates-attack").unwrap();

    // 1) Cálculo sem mover peças (sequência multi-lance completa)
    let blind = start_tactical_session(
        &db,
        StartTacticalSessionRequest {
            mode: TacticalTrainingMode::BlindCalculation,
            theme_slug: None,
            min_rating: None,
            max_rating: None,
            target_count: Some(2),
            time_limit_sec: None,
            lives_limit: None,
        },
    )
    .unwrap();
    let ex0 = blind.current_exercise.clone().unwrap();
    let blind_out = submit_tactical_session_move(
        &db,
        SubmitTacticalSessionMoveRequest {
            session_id: blind.session.id,
            exercise_id: ex0.id,
            played_moves_uci: ex0.solution_uci.clone(),
            hints_used: 0,
            elapsed_ms: 4500,
            verify_with_syzygy: true,
        },
    )
    .unwrap();
    assert!(blind_out.solved);
    assert!(!blind_out.was_known_position);
    assert!(blind_out.fsrs_scheduled_days > 0.0);

    // 2) Interrupção (pausa) e retomada preservando estado exato da sessão
    let paused = update_tactical_session_status(&db, blind.session.id, "paused").unwrap();
    assert_eq!(paused.session.status, "paused");
    assert_eq!(paused.session.completed_count, 1);
    let resumed = update_tactical_session_status(&db, blind.session.id, "active").unwrap();
    assert_eq!(resumed.session.status, "active");
    assert_eq!(resumed.session.current_index, 1);

    // 3) Prova de domínio (somente posições inéditas, dicas desabilitadas à força)
    let exam = start_tactical_session(
        &db,
        StartTacticalSessionRequest {
            mode: TacticalTrainingMode::MasteryExam,
            theme_slug: None,
            min_rating: None,
            max_rating: None,
            target_count: Some(2),
            time_limit_sec: None,
            lives_limit: None,
        },
    )
    .unwrap();
    assert!(!exam.session.allow_hints);
    assert!(exam.session.only_unseen);

    let mut cur = exam;
    while let Some(ex) = cur.current_exercise.clone() {
        let out = submit_tactical_session_move(
            &db,
            SubmitTacticalSessionMoveRequest {
                session_id: cur.session.id,
                exercise_id: ex.id,
                played_moves_uci: ex.solution_uci.clone(),
                hints_used: 3, // mesmo se enviado, prova de domínio força hints_used = 0
                elapsed_ms: 2200,
                verify_with_syzygy: true,
            },
        )
        .unwrap();
        assert!(out.solved);
        cur = out.session_detail;
    }
    assert_eq!(cur.session.status, "completed");
    assert_eq!(cur.session.hints_used, 0);
    assert_eq!(cur.passed_mastery_exam, Some(true));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn repetition_cycles_separate_known_vs_novel_and_adapt_progressively() {
    let (dir, db) = temp_db("repetition_cycles");
    get_tactical_academy_overview(&db, None).unwrap();

    // Cria conjunto pedindo 100 exercícios — informa honestamente o total real disponível sem fabricar dados
    let set = create_repetition_set(
        &db,
        CreateRepetitionSetRequest {
            name: "Ciclo Intensivo Fundamentos".into(),
            description: "Conjunto original sem cópia de livros comerciais".into(),
            source_kinds: vec!["original_curriculum".into()],
            themes: vec!["fork".into(), "hanging_piece".into(), "pin".into()],
            min_rating: Some(600),
            max_rating: Some(2000),
            requested_size: 100,
            daily_budget_exercises: Some(20),
        },
    )
    .unwrap();
    assert!(set.actual_size >= 3 && set.actual_size < 100);
    assert!(set.availability_note.contains("base local atual possui"));
    assert_eq!(set.cycles.len(), 1);

    // Ciclo 1: posições ainda inéditas -> contabilizadas em `novel_attempts`, NÃO em `known_attempts`!
    let mut det = get_repetition_cycle_detail(&db, set.cycles[0].id).unwrap();
    while let Some(ex) = det.current_exercise.clone() {
        let res = submit_repetition_cycle_attempt(
            &db,
            SubmitRepetitionCycleAttemptRequest {
                cycle_id: det.cycle.id,
                exercise_id: ex.id,
                played_moves_uci: ex.solution_uci.clone(),
                hints_used: 0,
                elapsed_ms: 4000,
            },
        )
        .unwrap();
        assert!(res.solved);
        assert!(!res.is_known_position);
        det = res.detail;
    }
    assert_eq!(det.cycle.status, "completed");
    assert_eq!(det.cycle.accuracy_pct, 100.0);

    let prof_after_c1 = load_tactical_profile(&db).unwrap();
    assert_eq!(prof_after_c1.novel_attempts as usize, set.actual_size);
    assert_eq!(prof_after_c1.known_attempts, 0);

    // Ciclo 2: meta progressivamente mais rápida e TODAS as posições agora marcadas como `is_known_position = true`!
    let mut det2 = start_next_repetition_cycle(&db, set.id).unwrap();
    assert_eq!(det2.cycle.cycle_number, 2);
    assert!(det2.cycle.target_duration_sec <= det.cycle.target_duration_sec);
    assert!(det2.is_known_position);

    while let Some(ex) = det2.current_exercise.clone() {
        let res = submit_repetition_cycle_attempt(
            &db,
            SubmitRepetitionCycleAttemptRequest {
                cycle_id: det2.cycle.id,
                exercise_id: ex.id,
                played_moves_uci: ex.solution_uci.clone(),
                hints_used: 0,
                elapsed_ms: 1500,
            },
        )
        .unwrap();
        assert!(res.solved);
        assert!(res.is_known_position);
        det2 = res.detail;
    }
    assert_eq!(det2.cycle.status, "completed");
    assert_eq!(det2.cycle.retention_delta_pct, Some(0.0));

    let prof_after_c2 = load_tactical_profile(&db).unwrap();
    assert_eq!(prof_after_c2.novel_attempts as usize, set.actual_size);
    assert_eq!(prof_after_c2.known_attempts as usize, set.actual_size);
    assert!(prof_after_c2.known_avg_sec.unwrap() < prof_after_c2.novel_avg_sec.unwrap());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn personal_game_priorities_separate_modalities_and_link_original_games() {
    let (dir, db) = temp_db("personal_priorities");
    get_tactical_academy_overview(&db, None).unwrap();

    let pgn = "[Event \"Blitz Arena\"]\n[Site \"Lichess\"]\n[Date \"2026.11.01\"]\n[White \"Jogador\"]\n[Black \"Rival\"]\n[Result \"0-1\"]\n[TimeControl \"180+0\"]\n\n1. e4 e5 2. Nf3 Nc6 0-1";
    let parsed = chessforge::analysis::pgn_parser::parse_pgn_mainline(pgn).unwrap();
    let game_input: chessforge::catalog::GameInput = serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": "Jogador",
        "black": "Rival",
        "event": "Blitz Arena",
        "site": "Lichess",
        "playedOn": "2026.11.01",
        "round": "1",
        "result": "0-1",
        "eco": "C40",
        "whiteElo": 1500,
        "blackElo": 1520,
        "timeControl": "180+0",
        "ownership": "personal"
    }))
    .unwrap();
    let imported = chessforge::catalog::import(&db, vec![game_input]).unwrap();
    assert_eq!(imported.inserted, 1);

    let conn = Connection::open(&db).unwrap();
    let game_id: i64 = conn
        .query_row("SELECT id FROM games ORDER BY id DESC LIMIT 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    conn.execute(
        "INSERT INTO game_analyses (
            game_id, engine_name, algo_version, profile_name, options_json, budget_json, status,
            total_plies, evaluated_plies, coverage_pct, white_counts_json, black_counts_json,
            critical_plies_json, created_at_ms, updated_at_ms
         ) VALUES (
            ?1, 'Stockfish', 'cf-eval-v1', 'Rápido', '{}', '{}', 'completed',
            20, 20, 100.0, '{}', '{}', '[]', 1000, 1000
         )",
        [game_id],
    )
    .unwrap();
    let analysis_id = conn.last_insert_rowid();

    for ply in [10, 14, 18] {
        conn.execute(
            "INSERT INTO move_diagnostic_tags (
                analysis_id, game_id, ply, side, phase, pattern, confidence, win_pct_loss, cpl,
                evidence, under_time_pressure, intel_version
             ) VALUES (?1, ?2, ?3, 'white', 'middlegame', 'fork', 0.92, 24.0, 320.0, 'Garfo perdido', 0, 'cf-intel-v1')",
            rusqlite::params![analysis_id, game_id, ply],
        )
        .unwrap();
    }
    drop(conn);

    let blitz_prios = compute_tactical_priorities(&db, Some("Blitz")).unwrap();
    assert_eq!(blitz_prios.len(), 1);
    assert_eq!(blitz_prios[0].theme_slug, "fork");
    assert_eq!(blitz_prios[0].error_count, 3);
    assert_eq!(blitz_prios[0].sample_game_ids, vec![game_id]);
    assert!(blitz_prios[0].sample_warning.is_none());

    let rapid_prios = compute_tactical_priorities(&db, Some("Rapid")).unwrap();
    assert!(
        rapid_prios.is_empty(),
        "erros de Blitz não vazam para o recorte Rapid"
    );

    let _ = fs::remove_dir_all(&dir);
}
