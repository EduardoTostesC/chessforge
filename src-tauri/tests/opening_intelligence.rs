use chessforge::{
    analysis::{
        cache::{save_game_analysis, AnalysisBudget, SaveGameAnalysisInput},
        metrics::{
            CategoryCounts, EvalSnapshot, GameMetricsSummary, MoveAlternative, MoveClassification,
            PlyEvaluation,
        },
        pgn_parser::{parse_pgn_mainline, STANDARD_START_FEN},
    },
    catalog::{self, GameInput},
    engine::{Options, Score},
    intelligence::indexer::ensure_all_analyzed_games_indexed,
    openings::{
        book::repertoire_pos_key_from_fen,
        explorer::{explore_opening_position, OpeningExplorerQuery},
        fsrs::{SrsState, FSRS_ALGO_VERSION},
        repertoire::{
            add_repertoire_move, export_repertoire_pgn, import_pgn_into_repertoire,
            link_reference_game, load_repertoire_tree, promote_repertoire_edge,
            remove_repertoire_edge, save_repertoire, update_repertoire_node, AddMoveRequest,
            BoardMarking, RepertoireInput,
        },
        training::{
            list_srs_deck, submit_srs_review, sync_opening_error_srs_cards,
            sync_repertoire_srs_cards, SubmitSrsReviewRequest,
        },
    },
    profiles::{self, GameOwnership, PlayerColor},
};

fn make_game(white: &str, black: &str, pgn: &str, tc: &str, result: &str) -> GameInput {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": "Torneio Aberturas",
        "site": "Local",
        "playedOn": "2026.11.29",
        "round": "1",
        "result": result,
        "eco": "",
        "whiteElo": 1850,
        "blackElo": 1820,
        "timeControl": tc,
        "ownership": "personal"
    }))
    .unwrap()
}

// ============================================================================
// TESTE 1: Transposições sem duplicação, árvore persistente, promoção, remoção,
// comentários, marcações e partidas de referência
// ============================================================================

#[test]
fn repertoire_tree_persists_unifies_transpositions_promotes_and_prunes_safely() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("rep.sqlite3");

    let rep = save_repertoire(
        &db,
        RepertoireInput {
            id: None,
            profile_id: None,
            name: "Repertório D4/C4".into(),
            color: "white".into(),
            modality_scope: None,
            description: "Linhas com transposição".into(),
            root_fen: None,
        },
    )
    .unwrap();

    // Caminho 1: 1. d4 Nf6 2. c4 e6
    let e_d4 = add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: STANDARD_START_FEN.into(),
            move_uci: "d2d4".into(),
            comment: "Abertura de peão da dama".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    assert!(e_d4.is_mainline);

    let after_d4 = "rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq - 0 1";
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: after_d4.into(),
            move_uci: "g8f6".into(),
            comment: String::new(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    let after_nf6 = "rnbqkb1r/pppppppp/5n2/8/3P4/8/PPP1PPPP/RNBQKBNR w KQkq - 1 2";
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: after_nf6.into(),
            move_uci: "c2c4".into(),
            comment: String::new(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    let after_c4 = "rnbqkb1r/pppppppp/5n2/8/2PP4/8/PP2PPPP/RNBQKBNR b KQkq - 0 2";
    let e_end1 = add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: after_c4.into(),
            move_uci: "e7e6".into(),
            comment: String::new(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();

    // Caminho 2 (transposição!): 1. c4 e6 2. d4 Nf6 -> converge exatamente para `e_end1.child_pos_key`!
    let e_c4_root = add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: STANDARD_START_FEN.into(),
            move_uci: "c2c4".into(),
            comment: "Ordem inglesa".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    assert!(!e_c4_root.is_mainline);

    let after_1c4 = "rnbqkbnr/pppppppp/8/8/2P5/8/PP1PPPPP/RNBQKBNR b KQkq - 0 1";
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: after_1c4.into(),
            move_uci: "e7e6".into(),
            comment: String::new(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    let after_1c4_e6 = "rnbqkbnr/pppp1ppp/4p3/8/2P5/8/PP1PPPPP/RNBQKBNR w KQkq - 0 2";
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: after_1c4_e6.into(),
            move_uci: "d2d4".into(),
            comment: String::new(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    let after_2d4 = "rnbqkbnr/pppp1ppp/4p3/8/2PP4/8/PP2PPPP/RNBQKBNR b KQkq - 0 2";
    let e_end2 = add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: after_2d4.into(),
            move_uci: "g8f6".into(),
            comment: String::new(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();

    assert_eq!(e_end1.child_pos_key, e_end2.child_pos_key);

    // Promove `1. c4` à linha principal na raiz.
    promote_repertoire_edge(&db, rep.id, e_c4_root.id).unwrap();

    // Salva comentário e marcação no nó transposto e vincula partida de referência.
    update_repertoire_node(
        &db,
        rep.id,
        &e_end1.child_pos_key,
        "Estrutura chave da Nimzo/QGD",
        &[BoardMarking {
            kind: "arrow".into(),
            from: "b1".into(),
            to: Some("c3".into()),
            color: "amber".into(),
        }],
    )
    .unwrap();

    catalog::import(
        &db,
        vec![make_game(
            "Kasparov",
            "Karpov",
            "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 1-0",
            "5400+30",
            "1-0",
        )],
    )
    .unwrap();
    link_reference_game(&db, rep.id, &e_end1.child_pos_key, 1, "Partida modelo").unwrap();

    let tree = load_repertoire_tree(&db, rep.id).unwrap();
    let shared_node = tree
        .nodes
        .iter()
        .find(|n| n.pos_key == e_end1.child_pos_key)
        .unwrap();
    assert!(shared_node.is_transposition);
    assert_eq!(shared_node.in_degree, 2);
    assert_eq!(shared_node.comment, "Estrutura chave da Nimzo/QGD");
    assert_eq!(shared_node.markings.len(), 1);
    assert_eq!(tree.reference_games.len(), 1);
    assert!(
        tree.edges
            .iter()
            .find(|e| e.id == e_c4_root.id)
            .unwrap()
            .is_mainline
    );

    // Remover o caminho 1 (`1. d4`) poda o ramo órfão de `1. d4`, mas PRESERVA o nó transposto
    // alcançável via `1. c4 e6 2. d4 Nf6`!
    remove_repertoire_edge(&db, rep.id, e_d4.id).unwrap();
    let tree_after = load_repertoire_tree(&db, rep.id).unwrap();
    let still_present = tree_after
        .nodes
        .iter()
        .find(|n| n.pos_key == e_end1.child_pos_key)
        .expect("nó transposto ainda alcançável pelo caminho 2 deve ser preservado");
    assert_eq!(still_present.in_degree, 1);
    assert_eq!(still_present.comment, "Estrutura chave da Nimzo/QGD");
}

// ============================================================================
// TESTE 2: Importação e exportação de PGN com variantes aninhadas `(...)` e comentários
// ============================================================================

#[test]
fn repertoire_imports_and_exports_nested_pgn_variations_with_comments_and_transpositions() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("pgn_rep.sqlite3");

    let rep = save_repertoire(
        &db,
        RepertoireInput {
            id: None,
            profile_id: None,
            name: "Siciliana".into(),
            color: "white".into(),
            modality_scope: None,
            description: String::new(),
            root_fen: None,
        },
    )
    .unwrap();

    let pgn = r#"[Event "Estudo Siciliana"]
[Result "*"]

1. e4 c5 2. Nf3 { Linha principal aberta } d6 ( 2... Nc6 3. d4 cxd4 4. Nxd4 { Variante clássica } ) 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 ( 5... Nc6 6. Bg5 ) *"#;

    let report = import_pgn_into_repertoire(&db, rep.id, pgn).unwrap();
    assert!(report.moves_added >= 14);
    assert_eq!(report.comments_imported, 2);

    let exported = export_repertoire_pgn(&db, rep.id).unwrap();
    assert!(exported.contains("( 2... Nc6"));
    assert!(exported.contains("Linha principal aberta"));
    assert!(exported.contains("( 5... Nc6"));

    // Round-trip: reimporta o PGN exportado em um 2º repertório e compara contagem de arestas.
    let rep2 = save_repertoire(
        &db,
        RepertoireInput {
            id: None,
            profile_id: None,
            name: "Siciliana Cópia".into(),
            color: "white".into(),
            modality_scope: None,
            description: String::new(),
            root_fen: None,
        },
    )
    .unwrap();
    let report2 = import_pgn_into_repertoire(&db, rep2.id, &exported).unwrap();
    assert_eq!(report2.moves_added, report.moves_added);
}

// ============================================================================
// TESTE 3: Explorador local com transposições, separação de ritmos e desvios
// ============================================================================

#[test]
fn explorer_unifies_transpositions_separates_modalities_and_flags_deviations() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("explorer.sqlite3");

    let profile = profiles::save_profile(
        &db,
        profiles::ProfileInput {
            id: None,
            display_name: "Eduardo".into(),
            is_primary: true,
        },
    )
    .unwrap();

    // Duas partidas sem tag [ECO] que chegam na MESMA posição Nimzo-Índia (E20) por ordens diferentes:
    // Partida 1 (Blitz): 1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. Qc2
    // Partida 2 (Rapid): 1. c4 e6 2. Nc3 Nf6 3. d4 Bb4 4. e3
    catalog::import(
        &db,
        vec![
            make_game(
                "Eduardo",
                "Rival1",
                "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. Qc2 O-O 1-0",
                "180+0",
                "1-0",
            ),
            make_game(
                "Eduardo",
                "Rival2",
                "1. c4 e6 2. Nc3 Nf6 3. d4 Bb4 4. e3 O-O 0-1",
                "600+0",
                "0-1",
            ),
        ],
    )
    .unwrap();

    for gid in [1i64, 2i64] {
        profiles::set_game_ownership(
            &db,
            gid,
            GameOwnership::Personal,
            Some(profile.id),
            Some(PlayerColor::White),
        )
        .unwrap();
    }

    // Repertório das Brancas prefere `4. Qc2` na Nimzo-Índia.
    let rep = save_repertoire(
        &db,
        RepertoireInput {
            id: None,
            profile_id: Some(profile.id),
            name: "Brancas D4".into(),
            color: "white".into(),
            modality_scope: None,
            description: String::new(),
            root_fen: None,
        },
    )
    .unwrap();
    let nimzo_fen = "rnbqk2r/pppp1ppp/4pn2/8/1bPP4/2N5/PP2PPPP/R1BQKBNR w KQkq - 2 4";
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: nimzo_fen.into(),
            move_uci: "d1c2".into(),
            comment: "Variante Clássica".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();

    let res = explore_opening_position(
        &db,
        &OpeningExplorerQuery {
            fen: nimzo_fen.into(),
            repertoire_id: Some(rep.id),
            profile_id: Some(profile.id),
            ownership: Some("personal".into()),
            ..Default::default()
        },
    )
    .unwrap();

    // Identificou E20 Nimzo-Indian Defense sem depender de cabeçalho ECO!
    assert_eq!(res.opening.as_ref().unwrap().eco, "E20");
    assert_eq!(
        res.opening.as_ref().unwrap().opening_name,
        "Nimzo-Indian Defense"
    );
    // Unificou ambas as partidas transpostas na mesma posição!
    assert_eq!(res.total_games, 2);
    assert!(res.small_sample_warning.is_some());
    // Separou Blitz e Rapid no breakdown!
    assert!(res
        .modality_breakdown
        .iter()
        .any(|m| m.modality == "Blitz" && m.games == 1));
    assert!(res
        .modality_breakdown
        .iter()
        .any(|m| m.modality == "Rapid" && m.games == 1));
    // `Qc2` é preferido e `e3` é marcado como desvio do repertório!
    let qc2 = res
        .continuations
        .iter()
        .find(|c| c.move_uci == "d1c2")
        .unwrap();
    let e3 = res
        .continuations
        .iter()
        .find(|c| c.move_uci == "e2e3")
        .unwrap();
    assert!(qc2.is_repertoire_preferred && !qc2.is_deviation);
    assert!(!e3.is_repertoire_preferred && e3.is_deviation);
}

// ============================================================================
// TESTE 4: Treino FSRS-5 com alternativas equivalentes, histórico de revisão e
// integração de erros reais contra a Defesa Siciliana
// ============================================================================

#[test]
fn fsrs_training_accepts_equivalent_alternatives_schedules_and_integrates_real_sicilian_errors() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("fsrs_train.sqlite3");

    let profile = profiles::save_profile(
        &db,
        profiles::ProfileInput {
            id: None,
            display_name: "Eduardo".into(),
            is_primary: true,
        },
    )
    .unwrap();

    // Repertório com DUAS alternativas preferidas equivalentes na posição inicial (`1. e4` e `1. d4`).
    let rep = save_repertoire(
        &db,
        RepertoireInput {
            id: None,
            profile_id: Some(profile.id),
            name: "Repertório Duplo".into(),
            color: "white".into(),
            modality_scope: None,
            description: String::new(),
            root_fen: None,
        },
    )
    .unwrap();
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: STANDARD_START_FEN.into(),
            move_uci: "e2e4".into(),
            comment: "Opção principal".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();
    add_repertoire_move(
        &db,
        AddMoveRequest {
            repertoire_id: rep.id,
            parent_fen: STANDARD_START_FEN.into(),
            move_uci: "d2d4".into(),
            comment: "Alternativa equivalente".into(),
            nag: String::new(),
            is_preferred: Some(true),
        },
    )
    .unwrap();

    let synced_rep = sync_repertoire_srs_cards(&db, rep.id).unwrap();
    assert_eq!(synced_rep, 1);

    let deck = list_srs_deck(&db, Some(rep.id), Some("repertoire"), true).unwrap();
    assert_eq!(deck.cards.len(), 1);
    assert_eq!(deck.cards[0].expected_moves.len(), 2);

    // Usuário joga a 2ª alternativa equivalente (`d2d4`): deve ser aceita como CORRETA!
    let ok_review = submit_srs_review(
        &db,
        SubmitSrsReviewRequest {
            card_id: deck.cards[0].id,
            played_move_uci: "d2d4".into(),
            rating: 3, // Good
            response_time_ms: 1800,
        },
    )
    .unwrap();
    assert!(ok_review.correct);
    assert_eq!(ok_review.matched_move_san.as_deref(), Some("d4"));
    assert_eq!(ok_review.algo_version, FSRS_ALGO_VERSION);
    assert_eq!(ok_review.schedule.state, SrsState::Review);
    assert!(ok_review.schedule.scheduled_days >= 3.0);

    // Erro subsequente com lance fora do repertório (`h2h4`) força Relearning e incrementa lapses.
    let fail_review = submit_srs_review(
        &db,
        SubmitSrsReviewRequest {
            card_id: deck.cards[0].id,
            played_move_uci: "h2h4".into(),
            rating: 3, // Mesmo tentando marcar Good, erro força Again
            response_time_ms: 2100,
        },
    )
    .unwrap();
    assert!(!fail_review.correct);
    assert_eq!(fail_review.schedule.state, SrsState::Relearning);
    assert_eq!(fail_review.schedule.lapses, 1);

    // Agora testa integração de ERRO REAL contra a Defesa Siciliana!
    let sicilian_pgn = "1. e4 c5 2. Nf3 d6 3. Bc4 Nc6 0-1";
    catalog::import(
        &db,
        vec![make_game(
            "Eduardo",
            "SicilianPlayer",
            sicilian_pgn,
            "300+0",
            "0-1",
        )],
    )
    .unwrap();
    profiles::set_game_ownership(
        &db,
        1,
        GameOwnership::Personal,
        Some(profile.id),
        Some(PlayerColor::White),
    )
    .unwrap();

    let parsed = parse_pgn_mainline(sicilian_pgn).unwrap();
    let opts = Options {
        depth: 14,
        time_ms: 2000,
        nodes: None,
        multi_pv: 2,
        threads: 1,
        hash_mb: 32,
    };
    let budget = AnalysisBudget::from_options("Rápido", opts);
    let mut moves = Vec::new();
    for p in &parsed.plies {
        let is_err = p.ply == 5; // 3. Bc4 simulado como erro grave na Siciliana
        moves.push(PlyEvaluation {
            ply: p.ply,
            side: p.side.to_owned(),
            move_uci: p.move_uci.clone(),
            move_san: p.move_san.clone(),
            fen_before: p.fen_before.clone(),
            fen_after: p.fen_after.clone(),
            eval_before: Some(EvalSnapshot {
                white_score: Score::Cp(35),
                bound: None,
                depth: 14,
                nodes: Some(25_000),
                wdl_white: None,
            }),
            eval_after: Some(EvalSnapshot {
                white_score: Score::Cp(if is_err { -240 } else { 30 }),
                bound: None,
                depth: 14,
                nodes: Some(25_000),
                wdl_white: None,
            }),
            depth_before: Some(14),
            depth_after: Some(14),
            win_pct_before: Some(53.0),
            win_pct_after: Some(if is_err { 30.0 } else { 52.5 }),
            win_pct_loss: Some(if is_err { 23.0 } else { 0.0 }),
            wdl_expected_before: None,
            wdl_expected_after: None,
            cpl: Some(if is_err { 275.0 } else { 0.0 }),
            accuracy: Some(if is_err { 34.0 } else { 98.0 }),
            classification: if is_err {
                MoveClassification::Blunder
            } else {
                MoveClassification::Best
            },
            best_move_uci: Some(if is_err {
                "d2d4".into()
            } else {
                p.move_uci.clone()
            }),
            alternatives: if is_err {
                vec![
                    MoveAlternative {
                        rank: 1,
                        move_uci: "d2d4".into(),
                        move_san: "3. d4".into(),
                        pv_uci: vec!["d2d4".into(), "c5d4".into()],
                        pv_san: "3. d4 cxd4".into(),
                        white_score: Score::Cp(35),
                        depth: 14,
                        bound: None,
                        wdl_white: None,
                    },
                    MoveAlternative {
                        rank: 2,
                        move_uci: "f1b5".into(),
                        move_san: "3. Bb5+".into(),
                        pv_uci: vec!["f1b5".into(), "c8d7".into()],
                        pv_san: "3. Bb5+ Bd7".into(),
                        white_score: Score::Cp(30), // equivalente dentro de 1.5% ΔW!
                        depth: 14,
                        bound: None,
                        wdl_white: None,
                    },
                ]
            } else {
                Vec::new()
            },
            reason: if is_err {
                "Erro na Siciliana.".into()
            } else {
                "Bom.".into()
            },
            is_critical: is_err,
            low_confidence: false,
            budget_comparable: true,
            clock_sec: None,
            time_spent_sec: None,
        });
    }

    save_game_analysis(
        &db,
        &SaveGameAnalysisInput {
            game_id: 1,
            engine_name: "Stockfish 19",
            nnue_network: "nn-test.nnue",
            profile_name: "Rápido",
            options: opts,
            budget: &budget,
            status: "completed",
            summary: &GameMetricsSummary {
                total_plies: moves.len(),
                evaluated_plies: moves.len(),
                coverage_pct: 100.0,
                low_confidence_plies: 0,
                white_accuracy: Some(72.0),
                black_accuracy: Some(98.0),
                white_acpl: Some(90.0),
                black_acpl: Some(0.0),
                white_acpl_samples: 3,
                black_acpl_samples: 3,
                white_counts: CategoryCounts::default(),
                black_counts: CategoryCounts::default(),
                critical_plies: vec![5],
            },
            moves: &moves,
            elapsed_ms: 400,
            total_nodes: 100_000,
            cache_hits: 0,
            error_message: "",
        },
    )
    .unwrap();

    // Indexa aberturas + diagnósticos e sincroniza erros reais de abertura para o FSRS-5!
    chessforge::openings::explorer::ensure_games_opening_indexed(&db).unwrap();
    ensure_all_analyzed_games_indexed(&db).unwrap();
    let err_cards = sync_opening_error_srs_cards(&db, Some(profile.id)).unwrap();
    assert_eq!(err_cards, 1);

    let err_deck = list_srs_deck(&db, None, Some("opening_error"), true).unwrap();
    assert_eq!(err_deck.cards.len(), 1);
    let card = &err_deck.cards[0];
    assert_eq!(card.source_kind, "opening_error");
    assert!(card.opening_name.contains("Sicilian Defense"));
    assert_eq!(
        card.expected_moves.len(),
        2,
        "deve aceitar ambas alternativas equivalentes d4 e Bb5+"
    );
    assert_eq!(
        card.pos_key,
        repertoire_pos_key_from_fen(&parsed.plies[4].fen_before).unwrap()
    );
}
