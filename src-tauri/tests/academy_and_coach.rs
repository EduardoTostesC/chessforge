use chessforge::{
    academy::{
        evaluator::{
            evaluate_exercise_attempt, get_academy_overview, list_academy_exercises, AcademyQuery,
            EvaluateAttemptRequest,
        },
        generator::generate_own_game_exercises,
        lichess_import::{import_lichess_puzzles_file, LichessImportFilter},
    },
    analysis::{
        cache::{save_game_analysis, AnalysisBudget, SaveGameAnalysisInput},
        metrics::{
            CategoryCounts, EvalSnapshot, GameMetricsSummary, MoveAlternative, MoveClassification,
            PlyEvaluation,
        },
        pgn_parser::parse_pgn_mainline,
    },
    catalog::{self, GameInput},
    coach::{
        generate_adaptive_plan, get_coach_profile, get_coach_report, log_coach_session,
        save_coach_profile, CoachProfile, LogCoachSessionRequest, StudyPreferences,
    },
    engine::{Options, Score},
    intelligence::indexer::ensure_all_analyzed_games_indexed,
    profiles::{self, GameOwnership, PlayerColor},
};

fn make_game(white: &str, black: &str, pgn: &str) -> GameInput {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": "Partida Teste",
        "site": "Local",
        "playedOn": "2026.11.28",
        "round": "1",
        "result": "0-1",
        "eco": "C50",
        "whiteElo": 1650,
        "blackElo": 1660,
        "timeControl": "600+5",
        "ownership": "personal"
    }))
    .unwrap()
}

fn eval_cp(cp: i32, depth: u32) -> EvalSnapshot {
    EvalSnapshot {
        white_score: Score::Cp(cp),
        bound: None,
        depth,
        nodes: Some(50_000),
        wdl_white: None,
    }
}

fn alt_cp(rank: u8, uci: &str, san: &str, cp: i32, pv: Vec<&str>) -> MoveAlternative {
    MoveAlternative {
        rank,
        move_uci: uci.into(),
        move_san: san.into(),
        pv_uci: pv.into_iter().map(str::to_owned).collect(),
        pv_san: san.into(),
        white_score: Score::Cp(cp),
        depth: 14,
        bound: None,
        wdl_white: None,
    }
}

// ============================================================================
// TESTE 1: Importação streaming incremental Lichess CC0 (.csv) aplicando Moves[0]
// ============================================================================

#[test]
fn streaming_lichess_csv_import_applies_first_move_filters_and_deduplicates() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("academy_import.sqlite3");
    let csv_path = dir.path().join("lichess_subset.csv");

    let csv_body = "\
PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags
L1001,5k2/4q3/8/2N5/8/8/5PPP/6K1 b - - 0 1,e7d8 c5e6 f8e7 e6d8,1320,70,95,800,fork middlegame short,https://lichess.org/abc1,Italian_Game
L1002,4k3/8/4P3/3K4/8/8/8/8 b - - 0 1,e8d8 d5d6 d8e8 e6e7 e8f7 d6d7,1450,70,91,420,endgame pawnEndgame,https://lichess.org/abc2,
L1003,5k2/4q3/8/2N5/8/8/5PPP/6K1 b - - 0 1,e7d8 c5e6 f8e7 e6d8,2600,70,88,200,fork middlegame,https://lichess.org/abc3,
";
    std::fs::write(&csv_path, csv_body).unwrap();

    let filter = LichessImportFilter {
        min_rating: Some(1100),
        max_rating: Some(1900),
        max_puzzles: 50,
        ..Default::default()
    };

    let rep1 = import_lichess_puzzles_file(&db, &csv_path, &filter).unwrap();
    assert_eq!(rep1.imported_rows, 2);
    assert_eq!(rep1.skipped_rows, 1);
    assert_eq!(rep1.invalid_rows, 0);
    assert_eq!(rep1.license, "CC0-1.0");

    // Reimportar o mesmo arquivo não duplica registros!
    let rep2 = import_lichess_puzzles_file(&db, &csv_path, &filter).unwrap();
    assert_eq!(rep2.imported_rows, 0);

    // Verifica que o filtro por tipo de final encontra o final de peões L1002 com setup aplicado!
    let pawn_endgames = list_academy_exercises(
        &db,
        &AcademyQuery {
            endgame_type: Some("pawn".into()),
            source_kind: Some("lichess_cc0".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(pawn_endgames.len(), 1);
    assert_eq!(pawn_endgames[0].setup_move_uci, "e8d8");
    assert!(pawn_endgames[0]
        .prompt_fen
        .starts_with("3k4/8/4P3/3K4/8/8/8/8 w "));
    assert_eq!(pawn_endgames[0].solution_uci[0], "d5d6");
}

// ============================================================================
// TESTE 2: Gerador de exercícios próprios valida os 7 critérios + alternativas equivalentes + mate-em-1
// ============================================================================

#[test]
fn own_game_exercise_generator_enforces_all_seven_quality_gates_and_equivalent_alternatives() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("academy_gen.sqlite3");

    catalog::import(
        &db,
        vec![make_game("Eduardo", "Rival", "1. e4 e5 2. Nf3 Nc6 0-1")],
    )
    .unwrap();
    profiles::set_game_ownership(
        &db,
        1,
        GameOwnership::Personal,
        None,
        Some(PlayerColor::White),
    )
    .unwrap();

    // 5 lances candidatos na mesma análise para testar TODOS os critérios do gerador:
    // Ply 1: Válido com alternativa equivalente MultiPV (<= 2.0% ΔW) -> GERADO com 2 soluções aceitas!
    // Ply 3: Baixa profundidade (depth=6) e low_confidence -> REJEITADO (qualidade Stockfish)
    // Ply 5: Já perdido (-800 cp) -> REJEITADO (sem solução relevante)
    // Ply 7: Posição amorfa com 4 lances igualmente bons -> REJEITADO (objetivo ambíguo)
    // Ply 9: Posição com DOIS mates-em-1 legais (Qa8# e Ra8#), onde a engine só listou Qa8# ->
    //        GERADO e AMBOS mates-em-1 automaticamente aceitos (zero falsa rejeição)!
    let valid_fen = "2r1r1k1/3Q1ppp/8/q7/8/8/5PPP/4R1K1 w - - 1 2";
    let two_mates_fen = "6k1/5ppp/8/8/8/8/Q4PPP/1R4K1 w - - 0 1";
    let quiet_fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 1";

    let plies = vec![
        // Ply 1: Válido com alternativa equivalente (d7e8 e e1e8 dão mate em 2!)
        PlyEvaluation {
            ply: 1,
            side: "white".into(),
            move_uci: "d7d2".into(),
            move_san: "Qd2".into(),
            fen_before: valid_fen.into(),
            fen_after: valid_fen.into(),
            eval_before: Some(EvalSnapshot {
                white_score: Score::Mate(2),
                bound: None,
                depth: 14,
                nodes: Some(40_000),
                wdl_white: None,
            }),
            eval_after: Some(eval_cp(-250, 14)),
            depth_before: Some(14),
            depth_after: Some(14),
            win_pct_before: Some(100.0),
            win_pct_after: Some(25.0),
            win_pct_loss: Some(75.0),
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: Some(700.0),
            accuracy: Some(10.0),
            classification: MoveClassification::Blunder,
            best_move_uci: Some("d7e8".into()),
            alternatives: vec![
                MoveAlternative {
                    rank: 1,
                    move_uci: "d7e8".into(),
                    move_san: "Qxe8+".into(),
                    pv_uci: vec!["d7e8".into(), "c8e8".into(), "e1e8".into()],
                    pv_san: "Qxe8+ Rxe8 Rxe8#".into(),
                    white_score: Score::Mate(2),
                    depth: 14,
                    bound: None,
                    wdl_white: None,
                },
                MoveAlternative {
                    rank: 2,
                    move_uci: "e1e8".into(),
                    move_san: "Rxe8+".into(),
                    pv_uci: vec!["e1e8".into(), "c8e8".into(), "d7e8".into()],
                    pv_san: "Rxe8+ Rxe8 Qxe8#".into(),
                    white_score: Score::Mate(2),
                    depth: 14,
                    bound: None,
                    wdl_white: None,
                },
            ],
            reason: "Mate em 2 desperdiçado.".into(),
            is_critical: true,
            low_confidence: false,
            budget_comparable: true,
            clock_sec: Some(300.0),
            time_spent_sec: Some(8.0),
        },
        // Ply 3: Baixa qualidade Stockfish (depth 6)
        PlyEvaluation {
            ply: 3,
            side: "white".into(),
            move_uci: "g1f3".into(),
            move_san: "Nf3".into(),
            fen_before: quiet_fen.into(),
            fen_after: quiet_fen.into(),
            eval_before: Some(eval_cp(40, 6)),
            eval_after: Some(eval_cp(-200, 6)),
            depth_before: Some(6),
            depth_after: Some(6),
            win_pct_before: Some(54.0),
            win_pct_after: Some(30.0),
            win_pct_loss: Some(24.0),
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: Some(240.0),
            accuracy: Some(40.0),
            classification: MoveClassification::Blunder,
            best_move_uci: Some("d2d4".into()),
            alternatives: vec![alt_cp(1, "d2d4", "d4", 40, vec!["d2d4"])],
            reason: "Baixa profundidade.".into(),
            is_critical: true,
            low_confidence: true,
            budget_comparable: true,
            clock_sec: None,
            time_spent_sec: None,
        },
        // Ply 5: Já perdido (-800 cp) -> sem solução relevante
        PlyEvaluation {
            ply: 5,
            side: "white".into(),
            move_uci: "g1f3".into(),
            move_san: "Nf3".into(),
            fen_before: quiet_fen.into(),
            fen_after: quiet_fen.into(),
            eval_before: Some(eval_cp(-800, 14)),
            eval_after: Some(eval_cp(-1100, 14)),
            depth_before: Some(14),
            depth_after: Some(14),
            win_pct_before: Some(5.0),
            win_pct_after: Some(1.0),
            win_pct_loss: Some(12.0),
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: Some(300.0),
            accuracy: Some(30.0),
            classification: MoveClassification::Mistake,
            best_move_uci: Some("d2d4".into()),
            alternatives: vec![alt_cp(1, "d2d4", "d4", -800, vec!["d2d4"])],
            reason: "Posição já perdida.".into(),
            is_critical: true,
            low_confidence: false,
            budget_comparable: true,
            clock_sec: None,
            time_spent_sec: None,
        },
        // Ply 7: Objetivo ambíguo (4 lances igualmente bons dentro de 2%)
        PlyEvaluation {
            ply: 7,
            side: "white".into(),
            move_uci: "a2a3".into(),
            move_san: "a3".into(),
            fen_before: quiet_fen.into(),
            fen_after: quiet_fen.into(),
            eval_before: Some(eval_cp(50, 14)),
            eval_after: Some(eval_cp(-180, 14)),
            depth_before: Some(14),
            depth_after: Some(14),
            win_pct_before: Some(55.0),
            win_pct_after: Some(33.0),
            win_pct_loss: Some(22.0),
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: Some(230.0),
            accuracy: Some(45.0),
            classification: MoveClassification::Mistake,
            best_move_uci: Some("d2d4".into()),
            alternatives: vec![
                alt_cp(1, "d2d4", "d4", 50, vec!["d2d4"]),
                alt_cp(2, "g1f3", "Nf3", 48, vec!["g1f3"]),
                alt_cp(3, "b1c3", "Nc3", 46, vec!["b1c3"]),
                alt_cp(4, "f1c4", "Bc4", 44, vec!["f1c4"]),
            ],
            reason: "Vários lances iguais.".into(),
            is_critical: true,
            low_confidence: false,
            budget_comparable: true,
            clock_sec: None,
            time_spent_sec: None,
        },
        // Ply 9: Dois mates-em-1 legais (`a2a8` e `a1a8`), engine só listou `a2a8`!
        PlyEvaluation {
            ply: 9,
            side: "white".into(),
            move_uci: "g1f1".into(),
            move_san: "Kf1".into(),
            fen_before: two_mates_fen.into(),
            fen_after: two_mates_fen.into(),
            eval_before: Some(EvalSnapshot {
                white_score: Score::Mate(1),
                bound: None,
                depth: 14,
                nodes: Some(20_000),
                wdl_white: None,
            }),
            eval_after: Some(eval_cp(0, 14)),
            depth_before: Some(14),
            depth_after: Some(14),
            win_pct_before: Some(100.0),
            win_pct_after: Some(50.0),
            win_pct_loss: Some(50.0),
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: Some(500.0),
            accuracy: Some(10.0),
            classification: MoveClassification::Blunder,
            best_move_uci: Some("a2a8".into()),
            alternatives: vec![MoveAlternative {
                rank: 1,
                move_uci: "a2a8".into(),
                move_san: "Qa8#".into(),
                pv_uci: vec!["a2a8".into()],
                pv_san: "Qa8#".into(),
                white_score: Score::Mate(1),
                depth: 14,
                bound: None,
                wdl_white: None,
            }],
            reason: "Mate em 1 perdido.".into(),
            is_critical: true,
            low_confidence: false,
            budget_comparable: true,
            clock_sec: None,
            time_spent_sec: None,
        },
    ];

    let opts = Options {
        depth: 14,
        time_ms: 2000,
        nodes: None,
        multi_pv: 4,
        threads: 1,
        hash_mb: 32,
    };
    let budget = AnalysisBudget::from_options("padrao", opts);
    save_game_analysis(
        &db,
        &SaveGameAnalysisInput {
            game_id: 1,
            engine_name: "Stockfish 19",
            nnue_network: "nn-test.nnue",
            profile_name: "padrao",
            options: opts,
            budget: &budget,
            status: "completed",
            summary: &GameMetricsSummary {
                total_plies: 5,
                evaluated_plies: 5,
                coverage_pct: 100.0,
                low_confidence_plies: 1,
                white_accuracy: Some(55.0),
                black_accuracy: Some(80.0),
                white_acpl: Some(200.0),
                black_acpl: Some(30.0),
                white_acpl_samples: 5,
                black_acpl_samples: 0,
                white_counts: CategoryCounts::default(),
                black_counts: CategoryCounts::default(),
                critical_plies: vec![1, 3, 5, 7, 9],
            },
            moves: &plies,
            elapsed_ms: 500,
            total_nodes: 200_000,
            cache_hits: 0,
            error_message: "",
        },
    )
    .unwrap();
    ensure_all_analyzed_games_indexed(&db).unwrap();

    let audit = generate_own_game_exercises(&db, 50).unwrap();
    assert_eq!(audit.candidates_scanned, 5);
    assert_eq!(audit.generated_or_updated, 2);
    assert_eq!(audit.rejected_low_stockfish_quality, 1);
    assert_eq!(audit.rejected_no_relevant_solution, 1);
    assert_eq!(audit.rejected_ambiguous_objective, 1);

    let own = list_academy_exercises(
        &db,
        &AcademyQuery {
            source_kind: Some("own_game".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(own.len(), 2);

    // Verifica que no exercício de dois mates-em-1, `b1b8` (Rb8#) foi incluído automaticamente!
    let mate_ex = own.iter().find(|e| e.source_ply == Some(9)).unwrap();
    assert!(mate_ex
        .equivalent_first_moves
        .iter()
        .any(|m| m.move_uci == "b1b8"));
}

// ============================================================================
// TESTE 3: Avaliação aceita alternativa equivalente, Cálculo sem mover peças e FSRS-5
// ============================================================================

#[test]
fn evaluation_accepts_equivalent_alternatives_blind_calculation_and_schedules_fsrs5() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("academy_eval.sqlite3");

    // Semeia currículo original e localiza exercício de cálculo sem mover peças (2 mates equivalentes)
    let ov = get_academy_overview(&db).unwrap();
    assert!(ov.dataset.local_curriculum_count >= 6);

    let calc_list = list_academy_exercises(
        &db,
        &AcademyQuery {
            category: Some("calculation".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!calc_list.is_empty());
    let calc_ex = &calc_list[0];

    // 1) Resolve no modo Cálculo sem mover peças usando a ALTERNATIVA EQUIVALENTE (`e1e8 c8e8 d7e8`)!
    let res_alt = evaluate_exercise_attempt(
        &db,
        EvaluateAttemptRequest {
            exercise_id: calc_ex.id,
            mode: "calculation_lab".into(),
            played_moves_uci: vec!["e1e8".into(), "c8e8".into(), "d7e8".into()],
            hints_used: 0,
            attempts_count: 1,
            elapsed_ms: 18_000,
            explicit_rating: None,
        },
    )
    .unwrap();
    assert!(res_alt.solved);
    assert!(res_alt.used_equivalent_alt);
    assert_eq!(res_alt.next_state, "review");
    assert!(res_alt.scheduled_days >= 1.0);
    assert_eq!(res_alt.algo_version, "fsrs-5-v1");

    // 2) Testa erro explícito -> FSRS-5 move para Relearning e reduz estabilidade/intervalo!
    let res_fail = evaluate_exercise_attempt(
        &db,
        EvaluateAttemptRequest {
            exercise_id: calc_ex.id,
            mode: "calculation_lab".into(),
            played_moves_uci: vec!["g1h1".into()],
            hints_used: 1,
            attempts_count: 2,
            elapsed_ms: 25_000,
            explicit_rating: None,
        },
    )
    .unwrap();
    assert!(!res_fail.solved);
    assert_eq!(res_fail.fsrs_rating, 1);
    assert_eq!(res_fail.next_state, "relearning");
    assert!(res_fail.scheduled_days < 0.05);

    let ov_after = get_academy_overview(&db).unwrap();
    assert_eq!(ov_after.total_attempts, 2);
    assert_eq!(ov_after.solved_attempts, 1);
    assert_eq!(ov_after.solve_rate_pct, Some(50.0));
}

// ============================================================================
// TESTE 4: Treinador Adaptativo — persistência, distribuição, adaptação e aderência
// ============================================================================

#[test]
fn adaptive_coach_persists_profile_allocates_by_evidence_adapts_and_tracks_adherence() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("adaptive_coach.sqlite3");

    let custom_profile = CoachProfile {
        daily_minutes: 60,
        training_days: vec![
            "mon".into(),
            "tue".into(),
            "thu".into(),
            "fri".into(),
            "sat".into(),
        ],
        primary_modality: "Classical".into(),
        chess_goal: "Melhorar cálculo profundo e técnica de finais em partidas clássicas".into(),
        next_tournament_name: "Aberto Clássico Estadual".into(),
        next_tournament_date: "2026-12-10".into(), // ~9 dias à frente -> modo torneio próximo!
        study_preferences: StudyPreferences {
            tactics: 1.0,
            calculation: 1.4,
            opening: 1.0,
            middlegame: 0.9,
            endgame: 1.3,
            review: 1.0,
        },
        weekly_exercise_goal: 30,
        weekly_review_games_goal: 2,
        weekly_srs_goal: 30,
        updated_at_ms: 0,
    };

    let plan1 = save_coach_profile(&db, custom_profile).unwrap();
    assert_eq!(plan1.daily_minutes, 60);
    assert_eq!(plan1.training_days_count, 5);
    assert_eq!(plan1.primary_modality, "Classical");
    assert_eq!(plan1.allocations.len(), 6);
    assert!(plan1
        .disclaimer
        .contains("sem prometer ganhos específicos de rating"));
    // Soma exata dos minutos alocados == daily_minutes!
    let sum_mins: i32 = plan1.allocations.iter().map(|a| a.daily_minutes).sum();
    assert_eq!(sum_mins, 60);
    assert_eq!(plan1.weekly_routine.len(), 5);
    assert_eq!(plan1.monthly_milestones.len(), 4);

    // Persiste perfil corretamente entre chamadas:
    let reloaded = get_coach_profile(&db).unwrap();
    assert_eq!(reloaded.daily_minutes, 60);
    assert_eq!(reloaded.next_tournament_name, "Aberto Clássico Estadual");

    // Registra conclusão de um bloco de 30 min e verifica aderência semanal!
    log_coach_session(
        &db,
        LogCoachSessionRequest {
            plan_id: Some(plan1.id),
            date_ymd: Some("2026-12-01".into()),
            block_pillar: "calculation".into(),
            title: "Laboratório de cálculo sem mover peças".into(),
            planned_minutes: 30,
            completed_minutes: 30,
            completed: true,
            notes: "4 exercícios completos".into(),
        },
    )
    .unwrap();

    // Executa uma tentativa na Academy após o plano 1 -> força adaptação automática no próximo relatório!
    let exs = list_academy_exercises(&db, &AcademyQuery::default()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(10));
    evaluate_exercise_attempt(
        &db,
        EvaluateAttemptRequest {
            exercise_id: exs[0].id,
            mode: "tactics_lab".into(),
            played_moves_uci: vec![exs[0].solution_uci[0].clone()],
            hints_used: 0,
            attempts_count: 1,
            elapsed_ms: 5_000,
            explicit_rating: None,
        },
    )
    .unwrap();

    let report = get_coach_report(&db).unwrap();
    assert!(
        report.active_plan.id > plan1.id,
        "plano deve se adaptar automaticamente após nova atividade"
    );
    assert_eq!(report.plan_history_count, 2);
    assert_eq!(report.completed_minutes_7d, 30);
    assert_eq!(report.exercises_solved_7d, 1);
    assert_eq!(report.recent_sessions.len(), 1);
    assert!((report.adherence_7d_pct.unwrap() - 10.0).abs() < 0.2); // 30 / (60*5=300) = 10%

    // Recálculo manual incrementa o histórico persistido:
    let plan3 = generate_adaptive_plan(&db, "manual_test").unwrap();
    assert!(plan3.id > report.active_plan.id);
}
