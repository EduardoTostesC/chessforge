use chessforge::{
    analysis::{
        cache::{save_game_analysis, AnalysisBudget, SaveGameAnalysisInput},
        metrics::{CategoryCounts, GameMetricsSummary},
        pgn_parser::parse_pgn_mainline,
    },
    catalog::{self, GameInput},
    engine::{EngineSlot, Options},
    strategy::{
        analyze_player_strategy_integration, complete_strategy_step, get_strategy_academy_overview,
        get_strategy_concept_detail, list_calculation_exercises, save_strategy_notes,
        schema::{SubmitCalculationProposalRequest, SubmitGuessMoveRequest},
        submit_calculation_proposal, submit_guess_move,
    },
};
use rusqlite::Connection;
use tempfile::tempdir;

fn make_game(white: &str, black: &str, pgn: &str, eco: &str, ownership: &str) -> GameInput {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": "Torneio Meio-jogo",
        "site": "Local",
        "playedOn": "2026.12.02",
        "round": "1",
        "result": "1-0",
        "eco": eco,
        "whiteElo": 1950,
        "blackElo": 1920,
        "timeControl": "900+10",
        "ownership": ownership
    }))
    .unwrap()
}

#[test]
fn curriculum_28_concepts_cross_links_and_study_mastery_cap() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("strategy_curriculum.sqlite");

    let ov = get_strategy_academy_overview(&db).unwrap();
    assert_eq!(ov.total_concepts, 28);
    assert_eq!(ov.evaluation_structures_count, 12);
    assert_eq!(ov.pieces_dynamics_count, 10);
    assert_eq!(ov.operations_transitions_count, 6);
    assert_eq!(ov.total_model_games, 28);
    assert_eq!(ov.calculation_categories.len(), 9);
    assert_eq!(ov.total_calculation_exercises, 9);
    assert!(ov.engine_limitations_policy.contains("nunca inventa"));

    // Verifica detalhe do conceito Carlsbad com conexões cruzadas reais
    let det = get_strategy_concept_detail(&db, "carlsbad").unwrap();
    assert_eq!(det.editorial_status, "verified");
    assert!(!det.related_openings.is_empty());
    assert!(!det.related_endgames.is_empty());
    assert!(det.model_game.provenance.contains("domínio público"));

    // Regra pedagógica: apenas leitura + partida modelo limita domínio em <= 20%
    let p1 = complete_strategy_step(&db, "carlsbad", "lesson").unwrap();
    let p2 = complete_strategy_step(&db, "carlsbad", "model_game").unwrap();
    assert!(p1.lesson_completed);
    assert!(p2.model_game_completed);
    assert!(p2.mastery_score <= 20.0);
    assert_eq!(p2.mastery_status, "studying");

    // Anotações persistentes
    let p3 = save_strategy_notes(&db, "carlsbad", "Atentar ao ataque de minoria b4-b5.").unwrap();
    assert_eq!(p3.user_notes, "Atentar ao ataque de minoria b4-b5.");
}

#[test]
fn calculation_lab_accepts_san_and_uci_free_variations_defensible_alternatives_and_blind_mode() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("strategy_calc_lab.sqlite");
    let slot = EngineSlot::default();

    let all = list_calculation_exercises(None).unwrap();
    assert_eq!(all.len(), 9);
    let blind = list_calculation_exercises(Some("blind_calculation")).unwrap();
    assert_eq!(blind.len(), 1);
    assert!(blind[0].is_blind_mode);

    // 1. Aceita variante livre em SAN com números de lance no modo cálculo sem mover peças
    let blind_res = submit_calculation_proposal(
        &db,
        &slot,
        SubmitCalculationProposalRequest {
            exercise_id: "calc-blind-1".into(),
            proposed_line: "9. Bb5+ Bd7 10. Bxd7+ Kxd7 11. Qxd4".into(),
            user_eval: "white_winning".into(),
            user_reasoning: "Xeque descoberto ganha a dama limpa em d4.".into(),
        },
    )
    .unwrap();
    assert!(blind_res.legal);
    assert!(blind_res.accepted_defensible);
    assert_eq!(blind_res.verdict, "primary_plan");
    assert!(blind_res.user_eval_matches_direction);
    assert_eq!(blind_res.proposed_line_san.len(), 5);
    assert!(!blind_res.resulting_fen.is_empty());

    // 2. NÃO limita à única PV da engine: aceita alternativa defensável em UCI (9.O-O em vez de 9.Dc2!)
    let alt_res = submit_calculation_proposal(
        &db,
        &slot,
        SubmitCalculationProposalRequest {
            exercise_id: "calc-compare-1".into(),
            proposed_line: "e1g1".into(),
            user_eval: "white_better".into(),
            user_reasoning: "Roque flexível antes de definir Dc2 ou f3+e4.".into(),
        },
    )
    .unwrap();
    assert!(alt_res.legal);
    assert!(alt_res.accepted_defensible);
    assert_eq!(alt_res.verdict, "defensible_alternative");
    assert!(alt_res.progress.calc_defensible >= 1);
    assert!(alt_res.progress.srs_reps >= 1);

    // 3. Rejeita variante ilegal segundo cozy-chess
    let illegal = submit_calculation_proposal(
        &db,
        &slot,
        SubmitCalculationProposalRequest {
            exercise_id: "calc-candidate-1".into(),
            proposed_line: "Qh8+".into(),
            user_eval: "white_winning".into(),
            user_reasoning: "".into(),
        },
    );
    assert!(illegal.is_err());

    // 4. Confirma gravação no SQLite em strategy_calculation_logs e schema v16
    let conn = Connection::open(&db).unwrap();
    let user_ver: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(user_ver, 16);
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM strategy_calculation_logs", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(count, 2);
}

#[test]
fn guess_the_move_distinguishes_all_5_decision_categories_and_acknowledges_engine_limits() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("strategy_guess.sqlite");
    let slot = EngineSlot::default();

    // Em positional_evaluation (Capablanca vs Tartakower 1924):
    // master = f6e4 (Ne4), engine = d7d6 (d6), equivalent = b8c6 (Nc6),
    // practical = d7d5 (d5), error = f5f4 (f4).
    let r_master = submit_guess_move(
        &db,
        &slot,
        SubmitGuessMoveRequest {
            concept_slug: "positional_evaluation".into(),
            played_move_uci: "f6e4".into(),
        },
    )
    .unwrap();
    assert_eq!(r_master.decision_category, "master_played");
    assert!(r_master.is_acceptable_decision);
    assert!(r_master.engine_limitation_note.contains("nunca inventa"));

    let r_engine = submit_guess_move(
        &db,
        &slot,
        SubmitGuessMoveRequest {
            concept_slug: "positional_evaluation".into(),
            played_move_uci: "d6".into(), // SAN aceito também!
        },
    )
    .unwrap();
    assert_eq!(r_engine.decision_category, "engine_preferred");
    assert!(r_engine.is_acceptable_decision);

    let r_equiv = submit_guess_move(
        &db,
        &slot,
        SubmitGuessMoveRequest {
            concept_slug: "positional_evaluation".into(),
            played_move_uci: "b8c6".into(),
        },
    )
    .unwrap();
    assert_eq!(r_equiv.decision_category, "equivalent_alternative");
    assert!(r_equiv.is_acceptable_decision);

    let r_prac = submit_guess_move(
        &db,
        &slot,
        SubmitGuessMoveRequest {
            concept_slug: "positional_evaluation".into(),
            played_move_uci: "d7d5".into(),
        },
    )
    .unwrap();
    assert_eq!(r_prac.decision_category, "practical_acceptable");
    assert!(r_prac.is_acceptable_decision);

    let r_err = submit_guess_move(
        &db,
        &slot,
        SubmitGuessMoveRequest {
            concept_slug: "positional_evaluation".into(),
            played_move_uci: "f5f4".into(),
        },
    )
    .unwrap();
    assert_eq!(r_err.decision_category, "objective_error");
    assert!(!r_err.is_acceptable_decision);
    assert_eq!(r_err.progress.guess_attempts, 5);
    assert_eq!(r_err.progress.guess_good_decisions, 4);
    assert!(r_err.progress.srs_reps >= 5);

    // Lance ilegal é rejeitado
    let bad = submit_guess_move(
        &db,
        &slot,
        SubmitGuessMoveRequest {
            concept_slug: "positional_evaluation".into(),
            played_move_uci: "g7g5".into(),
        },
    );
    assert!(bad.is_err());
}

#[test]
fn player_integration_links_real_openings_and_middlegame_errors_isolating_opponents() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("strategy_integration.sqlite");

    // 1 partida pessoal (Siciliana) + 1 partida de adversário (Francesa)
    let personal_game = make_game(
        "Eduardo",
        "Rival",
        "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6",
        "B90",
        "personal",
    );
    let opp_game = make_game(
        "AdversarioEstudado",
        "Outro",
        "1. e4 e6 2. d4 d5 3. Nc3 Bb4",
        "C15",
        "opponent",
    );
    catalog::import(&db, vec![personal_game, opp_game]).unwrap();

    let opts = Options {
        depth: 14,
        time_ms: 800,
        nodes: None,
        multi_pv: 1,
        threads: 1,
        hash_mb: 32,
    };
    let budget = AnalysisBudget::from_options("Padrao", opts);
    let summary = GameMetricsSummary {
        total_plies: 10,
        evaluated_plies: 10,
        coverage_pct: 100.0,
        low_confidence_plies: 0,
        white_accuracy: Some(72.0),
        black_accuracy: Some(70.0),
        white_acpl: Some(40.0),
        black_acpl: Some(45.0),
        white_acpl_samples: 5,
        black_acpl_samples: 5,
        white_counts: CategoryCounts::default(),
        black_counts: CategoryCounts::default(),
        critical_plies: vec![],
    };

    // Registra análises + índices de abertura + erros de meio-jogo em ambas as partidas
    let conn = Connection::open(&db).unwrap();
    let personal_id: i64 = conn
        .query_row(
            "SELECT id FROM games WHERE ownership = 'personal' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let opp_id: i64 = conn
        .query_row(
            "SELECT id FROM games WHERE ownership = 'opponent' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    drop(conn);

    for gid in [personal_id, opp_id] {
        save_game_analysis(
            &db,
            &SaveGameAnalysisInput {
                game_id: gid,
                engine_name: "Stockfish",
                nnue_network: "nn-test",
                profile_name: "Padrao",
                options: opts,
                budget: &budget,
                status: "completed",
                summary: &summary,
                moves: &[],
                elapsed_ms: 250,
                total_nodes: 50_000,
                cache_hits: 0,
                error_message: "",
            },
        )
        .unwrap();
    }

    let conn = Connection::open(&db).unwrap();
    let personal_an_id: i64 = conn
        .query_row(
            "SELECT id FROM game_analyses WHERE game_id = ?1 LIMIT 1",
            rusqlite::params![personal_id],
            |r| r.get(0),
        )
        .unwrap();
    let opp_an_id: i64 = conn
        .query_row(
            "SELECT id FROM game_analyses WHERE game_id = ?1 LIMIT 1",
            rusqlite::params![opp_id],
            |r| r.get(0),
        )
        .unwrap();

    conn.execute(
        "INSERT OR REPLACE INTO game_opening_index (game_id, eco, opening_name, variation, subvariation, full_name, book_ply, matched_by_transposition, openings_version, indexed_at_ms)
         VALUES (?1, 'B90', 'Sicilian Defense', 'Najdorf', '', 'Sicilian Defense: Najdorf', 10, 0, 'test', 1000)",
        rusqlite::params![personal_id],
    )
    .unwrap();
    conn.execute(
        "INSERT OR REPLACE INTO game_opening_index (game_id, eco, opening_name, variation, subvariation, full_name, book_ply, matched_by_transposition, openings_version, indexed_at_ms)
         VALUES (?1, 'C15', 'French Defense', 'Winawer', '', 'French Defense: Winawer', 6, 0, 'test', 1000)",
        rusqlite::params![opp_id],
    )
    .unwrap();

    conn.execute(
        "INSERT INTO move_diagnostic_tags (analysis_id, game_id, ply, side, phase, pattern, confidence, win_pct_loss, cpl, evidence, under_time_pressure, intel_version)
         VALUES (?1, ?2, 18, 'white', 'middlegame', 'unanswered_threat', 0.9, 18.5, 165.0, 'Permitiu ruptura central sem profilaxia', 0, 'v1')",
        rusqlite::params![personal_an_id, personal_id],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO move_diagnostic_tags (analysis_id, game_id, ply, side, phase, pattern, confidence, win_pct_loss, cpl, evidence, under_time_pressure, intel_version)
         VALUES (?1, ?2, 20, 'black', 'middlegame', 'king_safety_collapse', 0.9, 32.0, 290.0, 'Erro do adversário que NÃO deve vazar', 0, 'v1')",
        rusqlite::params![opp_an_id, opp_id],
    )
    .unwrap();
    drop(conn);

    let report = analyze_player_strategy_integration(&db).unwrap();
    assert_eq!(
        report.middlegame_errors_detected, 1,
        "Apenas erros de partidas pessoais devem ser contabilizados"
    );
    assert!(
        report
            .top_user_openings_linked
            .iter()
            .any(|o| o.opening_slug == "sicilian" && o.user_games_count == 1),
        "Siciliana pessoal deve estar vinculada"
    );
    assert!(
        !report
            .top_user_openings_linked
            .iter()
            .any(|o| o.opening_slug == "french"),
        "Francesa do adversário NÃO pode contaminar aberturas pessoais"
    );
    assert!(
        report
            .recommendations
            .iter()
            .any(|r| r.concept_slug == "prophylaxis" && r.sample_game_ids.contains(&personal_id)),
        "Erro unanswered_threat pessoal deve recomendar Profilaxia"
    );
    assert!(
        !report
            .recommendations
            .iter()
            .any(|r| r.sample_game_ids.contains(&opp_id)),
        "Partida de adversário nunca pode aparecer nas recomendações pessoais"
    );
}
