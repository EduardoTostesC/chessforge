use chessforge::{
    analysis::pgn_parser::{parse_pgn_mainline, STANDARD_START_FEN},
    catalog::{self, GameInput},
    engine::EngineSlot,
    openings::{
        academy::{
            analyze_repertoire_vs_real_games, auto_validate_opening_editorial_item,
            check_opening_editorial_item_with_stockfish, create_opening_editorial_item,
            get_opening_academy_overview, get_opening_course_detail, list_opening_editorial_items,
            mark_opening_level_studied, next_opening_practice_prompt, save_opening_course_notes,
            submit_opening_practice_move, transition_opening_editorial_status,
        },
        academy_schema::{
            CreateEditorialItemRequest, OpeningPracticeRequest, SubmitOpeningPracticeMoveRequest,
        },
        book::repertoire_pos_key_from_fen,
        repertoire::{add_repertoire_move, save_repertoire, AddMoveRequest, RepertoireInput},
    },
};
use tempfile::tempdir;

fn make_game(white: &str, black: &str, pgn: &str, tc: &str, result: &str) -> GameInput {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": "Torneio Opening Academy",
        "site": "Local",
        "playedOn": "2026.12.01",
        "round": "1",
        "result": result,
        "eco": "",
        "whiteElo": 1850,
        "blackElo": 1830,
        "timeControl": tc,
        "ownership": "personal"
    }))
    .unwrap()
}

#[test]
fn overview_exposes_all_37_mandatory_families_with_lichess_cc0_provenance() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("opening_academy.sqlite");

    let overview = get_opening_academy_overview(&db).unwrap();
    assert_eq!(overview.total_families, 37);
    assert_eq!(overview.courses.len(), 37);
    assert_eq!(overview.lichess_book_license, "CC0-1.0");
    assert_eq!(
        overview.lichess_book_commit,
        "48a8c0e733facfdc9a3723fe882e51ec28014074"
    );
    assert!(overview.lichess_book_entries >= 3500);

    // Verifica subvariantes obrigatórias nas 5 grandes famílias nomeadas
    let italian = get_opening_course_detail(&db, "italian").unwrap();
    assert_eq!(
        italian.main_variants.len() + italian.secondary_variants.len(),
        4
    );
    assert_eq!(italian.level_guides.len(), 4);
    assert!(!italian.theory_reviewed_on.is_empty());
    assert!(!italian.evaluation_uncertainty_note.is_empty());

    let ruy = get_opening_course_detail(&db, "ruy_lopez").unwrap();
    assert_eq!(ruy.main_variants.len() + ruy.secondary_variants.len(), 5);

    let sicilian = get_opening_course_detail(&db, "sicilian").unwrap();
    assert_eq!(
        sicilian.main_variants.len() + sicilian.secondary_variants.len(),
        10
    );

    let french = get_opening_course_detail(&db, "french").unwrap();
    assert_eq!(
        french.main_variants.len() + french.secondary_variants.len(),
        5
    );

    let caro = get_opening_course_detail(&db, "caro_kann").unwrap();
    assert_eq!(caro.main_variants.len() + caro.secondary_variants.len(), 4);

    // Progresso de estudo e anotações pessoais
    let prog = mark_opening_level_studied(&db, "sicilian", "basic").unwrap();
    assert!(prog.studied_levels.contains(&"basic".to_string()));
    assert!(prog.mastery_score > 0.0);

    let noted =
        save_opening_course_notes(&db, "sicilian", "Revisar 6.Bg5 na Najdorf no Stockfish.")
            .unwrap();
    assert_eq!(noted.user_notes, "Revisar 6.Bg5 na Najdorf no Stockfish.");
}

#[test]
fn repertoire_modality_scopes_and_planned_vs_real_gap_detection() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("repertoire_gaps.sqlite");

    // Cria repertório de Brancas específico para Pensadas (classical)
    let classical_rep = save_repertoire(
        &db,
        RepertoireInput {
            id: None,
            profile_id: None,
            name: "Brancas Pensadas 1.e4".into(),
            color: "white".into(),
            modality_scope: Some("classical".into()),
            description: "Italiana principal".into(),
            root_fen: None,
        },
    )
    .unwrap();
    assert_eq!(classical_rep.modality_scope, "classical");

    // Cria repertório separado para Blitz
    let blitz_rep = save_repertoire(
        &db,
        RepertoireInput {
            id: None,
            profile_id: None,
            name: "Brancas Blitz".into(),
            color: "white".into(),
            modality_scope: Some("blitz".into()),
            description: "Repertório rápido".into(),
            root_fen: None,
        },
    )
    .unwrap();
    assert_eq!(blitz_rep.modality_scope, "blitz");

    // Constrói linha planejada no repertório clássico: 1. e4 e5 2. Nf3
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: classical_rep.id,
            parent_fen: STANDARD_START_FEN.into(),
            move_uci: "e2e4".into(),
            comment: "1.e4".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: classical_rep.id,
            parent_fen: after_e4.into(),
            move_uci: "e7e5".into(),
            comment: String::new(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    let after_e5 = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: classical_rep.id,
            parent_fen: after_e5.into(),
            move_uci: "g1f3".into(),
            comment: "Cf3".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();

    // Importa 2 partidas clássicas (1 com desvio do usuário: 2.Nc3 em vez de 2.Nf3; 1 com lacuna: adversário jogou 1...c5!)
    // + 1 partida Blitz (que NÃO deve entrar no escopo classical)
    catalog::import(
        &db,
        vec![
            make_game(
                "Jogador",
                "Adv1",
                "1. e4 e5 2. Nc3 Nf6 3. Nf3 Nc6 1-0",
                "1800+30",
                "1-0",
            ),
            make_game(
                "Jogador",
                "Adv2",
                "1. e4 c5 2. Nf3 d6 3. d4 cxd4 0-1",
                "1800+30",
                "0-1",
            ),
            make_game("Jogador", "Adv3", "1. d4 d5 2. c4 e6 1-0", "180+0", "1-0"),
        ],
    )
    .unwrap();

    let report = analyze_repertoire_vs_real_games(&db, classical_rep.id, true).unwrap();
    assert_eq!(report.modality_scope, "classical");
    // Apenas as 2 partidas clássicas devem ser contabilizadas no escopo classical
    assert_eq!(report.total_real_games_in_scope, 2);
    assert!(
        report.deviations_count >= 1,
        "Deveria detectar desvio real 2.Nc3 vs 2.Nf3 planejado."
    );
    assert!(
        report.gaps_count >= 1,
        "Deveria detectar lacuna real 1...c5 não coberta pelo repertório."
    );
    assert!(
        report.generated_srs_cards >= 1,
        "Deveria gerar ao menos 1 cartão FSRS-5 para o desvio detectado."
    );
    assert!(!report.real_openings_played.is_empty());
}

#[test]
fn adaptive_practice_all_three_policies_and_fsrs5_retention() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("opening_practice.sqlite");

    for policy in [
        "observed_frequency",
        "repertoire_coverage",
        "pedagogical_objective",
    ] {
        let prompt = next_opening_practice_prompt(
            &db,
            OpeningPracticeRequest {
                opening_slug: Some("italian".into()),
                repertoire_id: None,
                policy: policy.into(),
                player_color: None,
            },
        )
        .unwrap();
        assert_eq!(prompt.opening_slug, "italian");
        assert_eq!(prompt.policy, policy);
        assert!(!prompt.policy_reason.is_empty());
        assert!(!prompt.expected_move_uci.is_empty());

        // Executa o lance esperado e verifica atualização FSRS-5
        let res = submit_opening_practice_move(
            &db,
            SubmitOpeningPracticeMoveRequest {
                opening_slug: prompt.opening_slug.clone(),
                repertoire_id: None,
                pos_key: prompt.pos_key.clone(),
                fen: prompt.fen.clone(),
                expected_move_uci: prompt.expected_move_uci.clone(),
                expected_move_san: prompt.expected_move_san.clone(),
                equivalent_moves_uci: prompt.equivalent_moves_uci.clone(),
                played_move_uci: prompt.expected_move_uci.clone(),
                line_label: prompt.line_label.clone(),
                policy: policy.into(),
                used_hint: false,
                is_mastery_exam: policy == "pedagogical_objective",
            },
        )
        .unwrap();
        assert!(res.passed);
        assert!(res.srs_stability > 0.0);
        assert!(res.srs_scheduled_days >= 1.0);
        assert!(res.progress.exercises_passed >= 1);
    }

    // Verifica que a prova de domínio foi registrada e estabilidade FSRS-5 persistida
    let detail = get_opening_course_detail(&db, "italian").unwrap();
    assert!(detail.progress.mastery_exam_passed);
    assert!(detail.progress.srs_reps >= 3);

    // Testa erro de lance e reagendamento imediato (Again)
    let start_pos_key = repertoire_pos_key_from_fen(
        "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
    )
    .unwrap();
    let wrong = submit_opening_practice_move(
        &db,
        SubmitOpeningPracticeMoveRequest {
            opening_slug: "italian".into(),
            repertoire_id: None,
            pos_key: start_pos_key,
            fen: "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3".into(),
            expected_move_uci: "f1c4".into(),
            expected_move_san: "Bc4".into(),
            equivalent_moves_uci: Vec::new(),
            played_move_uci: "a2a3".into(),
            line_label: "Teste de erro".into(),
            policy: "repertoire_coverage".into(),
            used_hint: false,
            is_mastery_exam: false,
        },
    )
    .unwrap();
    assert!(!wrong.passed);
    assert!(wrong.srs_scheduled_days < 0.1);
}

#[test]
fn editorial_pipeline_enforces_validation_state_machine_and_rejects_illegal_pgn() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("opening_editorial.sqlite");

    // 1. Cria item editorial válido em estado draft
    let created = create_opening_editorial_item(
        &db,
        CreateEditorialItemRequest {
            opening_slug: "sicilian".into(),
            item_kind: "lesson".into(),
            title: "Najdorf: controle da casa d5".into(),
            level: "advanced".into(),
            pgn: "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6".into(),
            fen: String::new(),
            content_md: "As Pretas evitam Bb5+ e preparam ...e5 para disputar o centro ativamente."
                .into(),
        },
    )
    .unwrap();
    assert_eq!(created.status, "draft");

    // 2. Tentativa de pular diretamente de draft -> published deve falhar!
    let direct_pub = transition_opening_editorial_status(&db, created.id, "published", "Atalho");
    assert!(direct_pub.is_err());

    // 3. Validação automática via cozy-chess promove draft -> auto_validated e preenche FEN
    let validated = auto_validate_opening_editorial_item(&db, created.id).unwrap();
    assert_eq!(validated.status, "auto_validated");
    assert!(!validated.fen.is_empty());

    // 4. Sem Stockfish configurado, checagem informa claramente como configurar (sem pânico)
    let engine_slot = EngineSlot::default();
    let sf_res = check_opening_editorial_item_with_stockfish(&db, &engine_slot, created.id);
    assert!(sf_res.is_err());

    // 5. Fluxo completo: auto_validated -> under_review -> published
    let reviewing =
        transition_opening_editorial_status(&db, created.id, "under_review", "Em revisão técnica")
            .unwrap();
    assert_eq!(reviewing.status, "under_review");

    let published = transition_opening_editorial_status(
        &db,
        created.id,
        "published",
        "Aprovado por revisão pedagógica.",
    )
    .unwrap();
    assert_eq!(published.status, "published");

    // Confirma atualização das metas editoriais da Siciliana
    let detail = get_opening_course_detail(&db, "sicilian").unwrap();
    assert_eq!(detail.editorial_goals.published_editorial_items, 1);
    assert_eq!(detail.editorial_goals.current_lessons, 5);

    // 6. Item com PGN ilegal deve ser rejeitado na validação automática
    let bad = create_opening_editorial_item(
        &db,
        CreateEditorialItemRequest {
            opening_slug: "italian".into(),
            item_kind: "exercise".into(),
            title: "Lance ilegal de teste".into(),
            level: "basic".into(),
            pgn: "1. e4 e5 2. Qh8#".into(),
            fen: String::new(),
            content_md: "Sequência propositalmente ilegal para testar o bloqueio automático."
                .into(),
        },
    )
    .unwrap();
    let rejected = auto_validate_opening_editorial_item(&db, bad.id).unwrap();
    assert_eq!(rejected.status, "rejected");

    let all_items = list_opening_editorial_items(&db, None).unwrap();
    assert_eq!(all_items.len(), 2);
}
