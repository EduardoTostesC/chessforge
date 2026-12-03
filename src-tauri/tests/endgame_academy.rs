use std::fs;

use chessforge::{
    analysis::{
        cache::{save_game_analysis, AnalysisBudget, SaveGameAnalysisInput},
        metrics::{
            CategoryCounts, EvalSnapshot, GameMetricsSummary, MoveClassification, PlyEvaluation,
        },
        pgn_parser::parse_pgn_mainline,
    },
    catalog::{self, GameInput},
    endgames::{
        complete_endgame_study_step, get_endgame_academy_overview, get_endgame_module_detail,
        get_endgame_session, play_vs_engine,
        player_analysis::analyze_player_endgames,
        save_endgame_notes,
        schema::{
            PlayEndgameVsEngineRequest, StartEndgameSessionRequest, SubmitEndgameMoveRequest,
        },
        start_endgame_session, submit_endgame_move,
    },
    engine::{EngineSlot, Options, Score},
    syzygy::{
        probe_syzygy_position, save_syzygy_settings, SyzygySettings, SyzygyWdl, SYZYGY_DTZ_MAGIC,
        SYZYGY_WDL_MAGIC,
    },
};
use tempfile::tempdir;

fn make_personal_or_opp_game(
    white: &str,
    black: &str,
    pgn: &str,
    result: &str,
    ownership: &str,
) -> GameInput {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": "Torneio Finais",
        "site": "Local",
        "playedOn": "2026.12.01",
        "round": "1",
        "result": result,
        "eco": "",
        "whiteElo": 1900,
        "blackElo": 1880,
        "timeControl": "900+10",
        "ownership": ownership
    }))
    .unwrap()
}

#[test]
fn curriculum_40_modules_all_levels_and_classic_studies_saavedra_reti() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("endgame_curriculum.sqlite");

    let ov = get_endgame_academy_overview(&db).unwrap();
    assert_eq!(ov.total_modules, 40);
    assert_eq!(ov.basic_count, 8);
    assert_eq!(ov.intermediate_count, 12);
    assert_eq!(ov.advanced_count, 14);
    assert_eq!(ov.specialist_count, 6);
    assert_eq!(ov.study_modes.len(), 10);
    assert_eq!(ov.references.len(), 5);

    // Confirma estudos clássicos Saavedra (13 meios-lances terminando em c8=T + Rb3) e Réti
    let studies = get_endgame_module_detail(&db, "classic_studies_saavedra_reti").unwrap();
    assert_eq!(studies.demo_steps.len(), 13);
    assert_eq!(studies.demo_steps[10].move_uci, "c7c8r");
    assert!(studies
        .exercises
        .iter()
        .any(|e| e.primary_move_uci == "c7c8r"));
    assert!(studies
        .exercises
        .iter()
        .any(|e| e.primary_move_uci == "h8g7"));

    // Regra pedagógica: concluir apenas demo + interativo nunca concede domínio ("mastered")
    let p1 = complete_endgame_study_step(&db, "lucena", "demo").unwrap();
    let p2 = complete_endgame_study_step(&db, "lucena", "interactive").unwrap();
    assert!(p1.demo_completed);
    assert!(p2.interactive_completed);
    assert_eq!(p2.mastery_status, "studying");
    assert!(p2.mastery_score <= 20.0);

    let noted = save_endgame_notes(
        &db,
        "lucena",
        "Construir ponte na 4a fileira antes de sair com o rei.",
    )
    .unwrap();
    assert!(noted.user_notes.contains("4a fileira"));
}

#[test]
fn evaluator_accepts_multiple_solutions_enforces_stalemate_and_fifty_move_rule() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("endgame_eval.sqlite");
    let slot = EngineSlot::default();

    // 1. Múltiplas soluções válidas em mate de Dama: Qa8# (primário) E Qg7# (alternativa equivalente!)
    let mate_alt = submit_endgame_move(
        &db,
        &slot,
        SubmitEndgameMoveRequest {
            session_id: None,
            module_slug: "kq_vs_k".into(),
            exercise_key: "kq_vs_k-mate1".into(),
            fen: "6k1/8/6K1/8/8/8/8/Q7 w - - 0 1".into(),
            goal: "mate".into(),
            primary_move_uci: "a1a8".into(),
            equivalent_moves_uci: vec!["a1g7".into()],
            played_move_uci: "a1g7".into(),
            mode: "move_choice".into(),
            used_hint: false,
            elapsed_ms: 1500,
        },
    )
    .unwrap();
    assert!(mate_alt.passed);
    assert!(mate_alt.accepted_as_alternative);
    assert_eq!(mate_alt.wdl_after, SyzygyWdl::Win);
    assert_eq!(mate_alt.mate_in_moves_after, Some(0));
    assert_eq!(mate_alt.dtz_after, Some(0));
    assert!(mate_alt.srs_stability > 0.0);

    // 2. Evitar afogamento: Df7?? em 7k/4Q3/5K2/8/8/8/8/8 w - - 0 1 deve ser REJEITADO!
    let stalemate_blunder = submit_endgame_move(
        &db,
        &slot,
        SubmitEndgameMoveRequest {
            session_id: None,
            module_slug: "avoid_stalemate".into(),
            exercise_key: "avoid_stalemate-nostale".into(),
            fen: "7k/4Q3/5K2/8/8/8/8/8 w - - 0 1".into(),
            goal: "mate".into(),
            primary_move_uci: "e7g7".into(),
            equivalent_moves_uci: vec!["e7f8".into()],
            played_move_uci: "e7f7".into(),
            mode: "move_choice".into(),
            used_hint: false,
            elapsed_ms: 900,
        },
    )
    .unwrap();
    assert!(!stalemate_blunder.passed);
    assert_eq!(stalemate_blunder.wdl_after, SyzygyWdl::Draw);
    assert!(stalemate_blunder
        .feedback
        .to_lowercase()
        .contains("afogamento"));

    // 3. Oráculo exato KRvK aceita QUALQUER lance legal que preserva vitória teórica (mesmo fora da lista curada!)
    let kr_any_win = submit_endgame_move(
        &db,
        &slot,
        SubmitEndgameMoveRequest {
            session_id: None,
            module_slug: "kr_vs_k".into(),
            exercise_key: "kr_vs_k-wait".into(),
            fen: "8/3k4/8/4K3/8/8/8/R7 w - - 0 1".into(),
            goal: "win".into(),
            primary_move_uci: "a1a6".into(),
            equivalent_moves_uci: vec![],
            played_move_uci: "a1b1".into(), // Não está na lista curada, mas preserva Win em KRvK!
            mode: "convert_winning".into(),
            used_hint: false,
            elapsed_ms: 1000,
        },
    )
    .unwrap();
    assert!(kr_any_win.passed);
    assert!(kr_any_win.accepted_as_alternative);
    assert_eq!(kr_any_win.validation_source, "exact_elementary_oracle");
    assert_eq!(kr_any_win.wdl_after, SyzygyWdl::Win);

    // 4. Regra dos 50 lances: em relógio 99/100, lance quieto sem mate aciona empate (100/100) e falha objetivo 'win'!
    let fifty_move_fail = submit_endgame_move(
        &db,
        &slot,
        SubmitEndgameMoveRequest {
            session_id: None,
            module_slug: "kr_vs_k".into(),
            exercise_key: "kr_vs_k-fifty".into(),
            fen: "8/3k4/8/4K3/8/8/8/R7 w - - 99 60".into(),
            goal: "win".into(),
            primary_move_uci: "a1a6".into(),
            equivalent_moves_uci: vec![],
            played_move_uci: "a1b1".into(),
            mode: "convert_winning".into(),
            used_hint: false,
            elapsed_ms: 500,
        },
    )
    .unwrap();
    assert!(!fifty_move_fail.passed);
    assert!(fifty_move_fail.fifty_move_rule_triggered);
    assert_eq!(fifty_move_fail.wdl_after, SyzygyWdl::Draw);

    // 5. Lance ilegal rejeitado com erro claro
    let illegal = submit_endgame_move(
        &db,
        &slot,
        SubmitEndgameMoveRequest {
            session_id: None,
            module_slug: "kq_vs_k".into(),
            exercise_key: "kq_vs_k-mate1".into(),
            fen: "6k1/8/6K1/8/8/8/8/Q7 w - - 0 1".into(),
            goal: "mate".into(),
            primary_move_uci: "a1a8".into(),
            equivalent_moves_uci: vec![],
            played_move_uci: "a1b3".into(), // movimento de cavalo para a dama -> ilegal!
            mode: "move_choice".into(),
            used_hint: false,
            elapsed_ms: 100,
        },
    );
    assert!(illegal.is_err());

    // 6. Sem Syzygy nem Stockfish em posição 5 peças, lance fora do gabarito reporta limitação de confiança explícita
    let no_tb_fallback = submit_endgame_move(
        &db,
        &slot,
        SubmitEndgameMoveRequest {
            session_id: None,
            module_slug: "lucena".into(),
            exercise_key: "lucena-bridge".into(),
            fen: "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1".into(),
            goal: "win".into(),
            primary_move_uci: "c1c4".into(),
            equivalent_moves_uci: vec!["c1d1".into()],
            played_move_uci: "c1h1".into(),
            mode: "move_choice".into(),
            used_hint: false,
            elapsed_ms: 400,
        },
    )
    .unwrap();
    assert!(!no_tb_fallback.passed);
    assert_eq!(no_tb_fallback.validation_source, "offline_curated_only");
    assert!(no_tb_fallback.confidence_note.contains("Syzygy"));
}

#[test]
fn syzygy_optional_packs_inventory_and_wdl_dtz_fifty_move_distinction() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("endgame_syzygy.sqlite");
    let tb_dir = dir.path().join("syzygy_3_4");
    fs::create_dir_all(&tb_dir).unwrap();

    // Cria arquivos sintéticos válidos com magic bytes oficiais Syzygy (.rtbw / .rtbz) para 3–4 peças
    fs::write(tb_dir.join("KQvK.rtbw"), SYZYGY_WDL_MAGIC).unwrap();
    fs::write(tb_dir.join("KQvK.rtbz"), SYZYGY_DTZ_MAGIC).unwrap();
    fs::write(tb_dir.join("KRvK.rtbw"), SYZYGY_WDL_MAGIC).unwrap();
    fs::write(tb_dir.join("KRvK.rtbz"), SYZYGY_DTZ_MAGIC).unwrap();
    fs::write(tb_dir.join("KRPvKR.rtbw"), SYZYGY_WDL_MAGIC).unwrap(); // 5 peças sem DTZ -> detectado!

    let inv = save_syzygy_settings(
        &db,
        SyzygySettings {
            paths: vec![tb_dir.to_string_lossy().into_owned()],
            probe_limit: 5,
            fifty_move_rule: true,
        },
    )
    .unwrap();
    assert_eq!(inv.valid_wdl_files, 3);
    assert_eq!(inv.valid_dtz_files, 2);
    assert_eq!(inv.missing_dtz_companions, 1);
    assert_eq!(inv.max_pieces_installed, 5);
    assert_eq!(inv.recommended_packs.len(), 4);

    // Distinção WDL vs CursedWin (regra dos 50 lances) vs DTZ em KRvK com halfmove_clock = 90
    let probe_cursed =
        probe_syzygy_position(&db, "8/3k4/8/4K3/8/8/8/R7 w - - 90 50", Some(true)).unwrap();
    assert_eq!(probe_cursed.wdl, SyzygyWdl::CursedWin);
    assert!(probe_cursed.fifty_move_rule_applies);
    assert_eq!(probe_cursed.dtz, Some(32));
    assert_eq!(probe_cursed.mate_in_moves, None);

    // Com regra dos 50 lances desligada, mesma posição volta a Win
    let probe_no_fifty =
        probe_syzygy_position(&db, "8/3k4/8/4K3/8/8/8/R7 w - - 90 50", Some(false)).unwrap();
    assert_eq!(probe_no_fifty.wdl, SyzygyWdl::Win);
    assert!(!probe_no_fifty.fifty_move_rule_applies);
}

#[test]
fn sessions_offline_vs_engine_and_fsrs_persistence() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("endgame_sessions.sqlite");
    let slot = EngineSlot::default();

    // Sessão em modo 'no_hints_exam' e 'timed_training' persistidas em SQLite
    let exam = start_endgame_session(
        &db,
        StartEndgameSessionRequest {
            mode: "no_hints_exam".into(),
            module_slug: Some("kq_vs_k".into()),
            timed_limit_sec: 0,
        },
    )
    .unwrap();
    assert!(exam.no_hints);
    assert_eq!(exam.total_items, 1);

    let ex = exam.current_exercise.clone().unwrap();
    let res = submit_endgame_move(
        &db,
        &slot,
        SubmitEndgameMoveRequest {
            session_id: Some(exam.session_id),
            module_slug: ex.module_slug,
            exercise_key: ex.exercise_key,
            fen: ex.fen,
            goal: ex.goal,
            primary_move_uci: ex.primary_move_uci,
            equivalent_moves_uci: ex.equivalent_moves_uci,
            played_move_uci: "a1a8".into(),
            mode: "no_hints_exam".into(),
            used_hint: false,
            elapsed_ms: 1200,
        },
    )
    .unwrap();
    assert!(res.passed);
    let reloaded = get_endgame_session(&db, exam.session_id).unwrap();
    assert_eq!(reloaded.status, "completed");
    assert_eq!(reloaded.solved_count, 1);

    // Prática completa offline contra engine (sem Stockfish configurado -> usa oponente de finais embutido!)
    let vs = play_vs_engine(
        &db,
        &slot,
        PlayEndgameVsEngineRequest {
            module_slug: "kr_vs_k".into(),
            fen: "8/3k4/8/4K3/8/8/8/R7 w - - 0 1".into(),
            player_move_uci: "a1a6".into(),
            goal: "win".into(),
            fifty_move_clock: 0,
        },
    )
    .unwrap();
    assert!(!vs.game_over);
    assert_eq!(vs.engine_source, "builtin_endgame_opponent");
    assert!(vs.engine_reply_uci.is_some());
    assert!(vs.engine_reply_san.is_some());

    // Xeque-mate no modo vs_engine conclui objetivo e incrementa vs_engine_completed!
    let vs_mate = play_vs_engine(
        &db,
        &slot,
        PlayEndgameVsEngineRequest {
            module_slug: "kq_vs_k".into(),
            fen: "6k1/8/6K1/8/8/8/8/Q7 w - - 0 1".into(),
            player_move_uci: "a1a8".into(),
            goal: "mate".into(),
            fifty_move_clock: 0,
        },
    )
    .unwrap();
    assert!(vs_mate.game_over);
    assert!(vs_mate.goal_achieved);
    assert_eq!(vs_mate.outcome, "player_won");
}

#[test]
fn player_endgame_integration_detects_wasted_wins_unpreserved_draws_and_auto_converts_exercises() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("endgame_player.sqlite");

    // Importa 1 partida pessoal (empate após desperdiçar final de torre ganho) + 1 partida de adversário (isolada!)
    let pgn = "1. e4 e5 2. Nf3 Nc6 1/2-1/2";
    catalog::import(
        &db,
        vec![
            make_personal_or_opp_game("Eduardo", "Rival1", pgn, "1/2-1/2", "personal"),
            make_personal_or_opp_game("AdversarioPro", "Outro", pgn, "0-1", "opponent"),
        ],
    )
    .unwrap();

    // Insere análises sintéticas contendo 2 posições reais de final na partida pessoal (#1):
    // 1) Vitória teórica desperdiçada em final de torres (Posição de Lucena: 95% -> 50%)
    // 2) Empate não preservado em final de peões (KP vs K: 50% -> 10%)
    // E 1 análise na partida de adversário (#2) que NÃO pode contaminar o relatório pessoal!
    let opts = Options {
        depth: 14,
        time_ms: 1000,
        nodes: None,
        multi_pv: 2,
        threads: 2,
        hash_mb: 64,
    };
    let budget = AnalysisBudget::from_options("Padrao", opts);
    let summary = GameMetricsSummary {
        total_plies: 2,
        evaluated_plies: 2,
        coverage_pct: 100.0,
        low_confidence_plies: 0,
        white_accuracy: Some(60.0),
        black_accuracy: Some(80.0),
        white_acpl: Some(45.0),
        black_acpl: Some(20.0),
        white_acpl_samples: 1,
        black_acpl_samples: 1,
        white_counts: CategoryCounts::default(),
        black_counts: CategoryCounts::default(),
        critical_plies: vec![1, 2],
    };
    let moves = vec![
        PlyEvaluation {
            ply: 1,
            side: "white".into(),
            move_uci: "c1h1".into(),
            move_san: "Rh1".into(),
            fen_before: "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 40".into(),
            fen_after: "1K1k4/1P6/8/8/8/8/r7/7R b - - 1 40".into(),
            eval_before: Some(EvalSnapshot {
                white_score: Score::Cp(520),
                bound: None,
                depth: 14,
                nodes: Some(50_000),
                wdl_white: None,
            }),
            eval_after: Some(EvalSnapshot {
                white_score: Score::Cp(10),
                bound: None,
                depth: 14,
                nodes: Some(50_000),
                wdl_white: None,
            }),
            depth_before: Some(14),
            depth_after: Some(14),
            win_pct_before: Some(95.0),
            win_pct_after: Some(50.0),
            win_pct_loss: Some(45.0),
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: Some(510.0),
            accuracy: Some(20.0),
            classification: MoveClassification::Blunder,
            best_move_uci: Some("c1c4".into()),
            alternatives: vec![],
            reason: "Desperdiçou Lucena".into(),
            is_critical: true,
            low_confidence: false,
            budget_comparable: true,
            clock_sec: Some(120.0),
            time_spent_sec: Some(5.0),
        },
        PlyEvaluation {
            ply: 2,
            side: "black".into(),
            move_uci: "e7f7".into(),
            move_san: "Kf7".into(),
            fen_before: "8/4k3/8/3KP3/8/8/8/8 b - - 0 50".into(),
            fen_after: "8/5k2/8/3KP3/8/8/8/8 w - - 1 51".into(),
            eval_before: Some(EvalSnapshot {
                white_score: Score::Cp(0),
                bound: None,
                depth: 14,
                nodes: Some(50_000),
                wdl_white: None,
            }),
            eval_after: Some(EvalSnapshot {
                white_score: Score::Cp(450),
                bound: None,
                depth: 14,
                nodes: Some(50_000),
                wdl_white: None,
            }),
            depth_before: Some(14),
            depth_after: Some(14),
            win_pct_before: Some(50.0),
            win_pct_after: Some(10.0),
            win_pct_loss: Some(40.0),
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: Some(450.0),
            accuracy: Some(25.0),
            classification: MoveClassification::Blunder,
            best_move_uci: Some("e7d7".into()),
            alternatives: vec![],
            reason: "Perdeu oposição em KP vs K".into(),
            is_critical: true,
            low_confidence: false,
            budget_comparable: true,
            clock_sec: Some(60.0),
            time_spent_sec: Some(3.0),
        },
    ];

    for gid in [1, 2] {
        save_game_analysis(
            &db,
            &SaveGameAnalysisInput {
                game_id: gid,
                engine_name: "Stockfish 19",
                nnue_network: "nn-test.nnue",
                profile_name: "Padrao",
                options: opts,
                budget: &budget,
                status: "completed",
                summary: &summary,
                moves: &moves,
                elapsed_ms: 500,
                total_nodes: 100_000,
                cache_hits: 0,
                error_message: "",
            },
        )
        .unwrap();
    }

    let report = analyze_player_endgames(&db, true).unwrap();
    // Apenas a partida pessoal (#1) deve entrar no diagnóstico (adversário #2 isolado!)
    assert_eq!(report.total_analyzed_personal_games, 1);
    assert_eq!(report.games_reaching_endgame, 1);
    assert_eq!(report.wasted_theoretical_wins, 1);
    assert_eq!(report.unpreserved_draws, 1);
    assert_eq!(report.generated_new_exercises, 2);
    assert_eq!(report.personal_exercises.len(), 2);
    assert!(report
        .recommendations
        .iter()
        .any(|r| r.module_slug == "lucena"));
    assert!(report
        .recommendations
        .iter()
        .any(|r| r.module_slug == "kp_vs_k"));

    // Modo 'own_games_endgames' carrega automaticamente os 2 finais extraídos!
    let own_sess = start_endgame_session(
        &db,
        StartEndgameSessionRequest {
            mode: "own_games_endgames".into(),
            module_slug: None,
            timed_limit_sec: 0,
        },
    )
    .unwrap();
    assert_eq!(own_sess.total_items, 2);
    assert!(own_sess.current_exercise.is_some());
}
