use chessforge::{
    analysis::{
        cache::{save_game_analysis, AnalysisBudget, SaveGameAnalysisInput},
        metrics::{
            CategoryCounts, EvalSnapshot, GameMetricsSummary, MoveAlternative, MoveClassification,
            PlyEvaluation,
        },
        pgn_parser,
    },
    catalog::{self, GameInput},
    engine::{Options, Score},
    intelligence::{
        aggregator::{wilson_ci_95, IntelligenceQuery},
        classifier::{classify_ply_diagnostics, ErrorPattern, INTEL_ALGO_VERSION},
        features::{extract_position_features, GamePhase},
        generate_report,
        recommender::compute_priority_score,
        tactics::{
            detect_discovered_attack_on_move, detect_fork_on_move, detect_pin_against,
            detect_skewer_against,
        },
    },
    profiles::{self, GameOwnership, PlayerColor},
};
use cozy_chess::{util::parse_uci_move, Board, Color};

// ============================================================================
// TESTE 1: Posições curadas — exemplos POSITIVOS e NEGATIVOS de motivos táticos
// ============================================================================

#[test]
fn curated_tactical_motifs_positive_and_negative_examples() {
    // 1A. Garfo POSITIVO: Cavalo branco e4 -> d6 aplica garfo no Rei preto em e8 e Dama preta em f7.
    let fork_pos = Board::from_fen("4k3/5q2/8/8/4N3/8/8/4K3 w - - 0 1", false).unwrap();
    let fork_mv = parse_uci_move(&fork_pos, "e4d6").unwrap();
    let fork_detected = detect_fork_on_move(&fork_pos, fork_mv, Color::White);
    assert!(
        fork_detected.is_some(),
        "deveria detectar garfo real de cavalo em d6 sobre rei e8 e dama f7"
    );

    // 1B. Garfo NEGATIVO: Cavalo vai para casa onde ataca apenas 1 peça.
    let no_fork_mv = parse_uci_move(&fork_pos, "e4c5").unwrap();
    assert!(
        detect_fork_on_move(&fork_pos, no_fork_mv, Color::White).is_none(),
        "não deve sinalizar garfo quando ataca apenas um alvo"
    );

    // 1C. Garfo NEGATIVO (falso positivo por peça capturável sem xeque): Cavalo vai para d5 atacando duas torres,
    // mas peão preto em c6 captura o cavalo imediatamente sem xeque.
    let unsafe_fork = Board::from_fen("4k3/8/2p1r3/8/4N3/8/2r5/4K3 w - - 0 1", false).unwrap();
    let bad_knight = parse_uci_move(&unsafe_fork, "e4d5").unwrap();
    assert!(
        detect_fork_on_move(&unsafe_fork, bad_knight, Color::White).is_none(),
        "não deve classificar lance suicida capturável por peão como garfo real"
    );

    // 2A. Cravada POSITIVA (absoluta): Bispo branco b5 crava cavalo preto c6 contra rei preto e8.
    let pin_pos = Board::from_fen("4k3/8/2n5/1B6/8/8/8/4K3 b - - 0 1", false).unwrap();
    let pin_res = detect_pin_against(&pin_pos, Color::Black);
    assert!(
        pin_res
            .as_deref()
            .is_some_and(|s| s.contains("cravada absoluta")),
        "deveria detectar cravada absoluta Bb5-Nc6-Ke8: {pin_res:?}"
    );

    // 2B. Cravada NEGATIVA: Peão preto em d7 bloqueia a diagonal entre c6 e e8.
    let no_pin_pos = Board::from_fen("4k3/3p4/2n5/1B6/8/8/8/4K3 b - - 0 1", false).unwrap();
    assert!(
        detect_pin_against(&no_pin_pos, Color::Black).is_none(),
        "não deve detectar cravada quando há outra peça bloqueando o raio"
    );

    // 3A. Espeto POSITIVO: Torre branca a1 espeta Rei preto a5 expondo Torre preta a8.
    let skewer_pos = Board::from_fen("r3k3/8/8/k7/8/8/8/R3K3 b - - 0 1", false);
    // (corrigindo FEN com apenas 1 rei preto)
    let _ = skewer_pos;
    let skewer_valid = Board::from_fen("r7/8/8/k7/8/8/8/R3K3 b - - 0 1", false).unwrap();
    let skewer_res = detect_skewer_against(&skewer_valid, Color::Black);
    assert!(
        skewer_res.as_deref().is_some_and(|s| s.contains("espeta")),
        "deveria detectar espeto Ra1-Ka5-Ra8: {skewer_res:?}"
    );

    // 3B. Espeto NEGATIVO: Torre branca ataca peão preto em a5 na frente de rei preto a8 (não é espeto).
    let no_skewer = Board::from_fen("k7/8/8/p7/8/8/8/R3K3 b - - 0 1", false).unwrap();
    assert!(
        detect_skewer_against(&no_skewer, Color::Black).is_none(),
        "peão na frente do rei não é espeto"
    );

    // 4A. Ataque descoberto POSITIVO: Bispo branco e4 sai para b7, liberando Torre branca e1 contra Dama preta e8.
    let disc_pos = Board::from_fen("4q1k1/8/8/8/4B3/8/8/4R1K1 w - - 0 1", false).unwrap();
    let disc_mv = parse_uci_move(&disc_pos, "e4b7").unwrap();
    let disc_res = detect_discovered_attack_on_move(&disc_pos, disc_mv, Color::White);
    assert!(
        disc_res
            .as_deref()
            .is_some_and(|s| s.contains("ataque descoberto")),
        "deveria detectar ataque descoberto Re1->Qe8 após Be4-b7: {disc_res:?}"
    );

    // 4B. Ataque descoberto NEGATIVO: Rei branco move g1->h1 sem desobstruir nenhum raio.
    let no_disc_mv = parse_uci_move(&disc_pos, "g1h1").unwrap();
    assert!(
        detect_discovered_attack_on_move(&disc_pos, no_disc_mv, Color::White).is_none(),
        "mover peça fora do raio não deve gerar ataque descoberto"
    );

    // 5. Detecção geométrica de fase e peão passado.
    let endgame_board = Board::from_fen("8/4k3/8/3P4/8/8/8/4K3 w - - 0 42", false).unwrap();
    let eg_feats = extract_position_features(&endgame_board, 83);
    assert_eq!(eg_feats.phase, GamePhase::Endgame);
    assert_eq!(eg_feats.white.pawn_structure.passed_pawns.len(), 1);
}

// ============================================================================
// TESTE 2: Múltiplos rótulos sustentados por evidência e ausência de falsos rótulos
// ============================================================================

#[test]
fn multi_label_error_classification_and_clean_move_produces_zero_tags() {
    // Posição onde torre branca em d4 já está atacada por bispo preto em g7 (indefesa)
    // e as brancas estão ganhas (+400 cp), com apenas 12s no relógio (600+0),
    // mas jogam h2h3 ignorando a ameaça!
    let fen_before = "6k1/5pbp/6p1/8/3R4/8/2Q3PP/6K1 w - - 0 25";
    let fen_after = "6k1/5pbp/6p1/8/3R4/7P/2Q3P1/6K1 b - - 0 25";

    let blunder_ply = PlyEvaluation {
        ply: 49,
        side: "white".into(),
        move_uci: "h2h3".into(),
        move_san: "h3".into(),
        fen_before: fen_before.into(),
        fen_after: fen_after.into(),
        eval_before: Some(EvalSnapshot {
            white_score: Score::Cp(420),
            bound: None,
            depth: 16,
            nodes: Some(40_000),
            wdl_white: None,
        }),
        eval_after: Some(EvalSnapshot {
            white_score: Score::Cp(-110),
            bound: None,
            depth: 16,
            nodes: Some(40_000),
            wdl_white: None,
        }),
        depth_before: Some(16),
        depth_after: Some(16),
        win_pct_before: Some(82.4),
        win_pct_after: Some(40.0),
        win_pct_loss: Some(42.4),
        wdl_expected_before: None,
        wdl_expected_after: None,
        cpl: Some(530.0),
        accuracy: Some(13.1),
        classification: MoveClassification::Blunder,
        best_move_uci: Some("d4d8".into()),
        alternatives: vec![MoveAlternative {
            rank: 1,
            move_uci: "d4d8".into(),
            move_san: "Rd8+".into(),
            pv_uci: vec!["d4d8".into()],
            pv_san: "25. Rd8+".into(),
            white_score: Score::Cp(420),
            depth: 16,
            bound: None,
            wdl_white: None,
        }],
        reason: "Capivarada.".into(),
        is_critical: true,
        low_confidence: false,
        budget_comparable: true,
        clock_sec: Some(12.0),
        time_spent_sec: Some(4.0),
    };

    let classified =
        classify_ply_diagnostics(&blunder_ply, &["g7d4".to_owned()], Some(600), Some(0)).unwrap();
    let patterns: Vec<ErrorPattern> = classified.tags.iter().map(|t| t.pattern).collect();

    // Deve produzir múltiplos rótulos independentemente sustentados por evidência!
    assert!(patterns.contains(&ErrorPattern::HangingPiece));
    assert!(patterns.contains(&ErrorPattern::UnansweredThreat));
    assert!(patterns.contains(&ErrorPattern::AdvantageConversion));
    assert!(patterns.contains(&ErrorPattern::ClockPressureError));
    assert!(patterns.contains(&ErrorPattern::MaterialLoss));
    assert!(classified
        .tags
        .iter()
        .all(|t| t.confidence >= 0.70 && !t.evidence.is_empty()));

    // Um lance Best na mesma posição não pode gerar nenhum rótulo de erro.
    let mut best_ply = blunder_ply;
    best_ply.classification = MoveClassification::Best;
    best_ply.win_pct_loss = Some(0.0);
    let clean = classify_ply_diagnostics(&best_ply, &[], Some(600), Some(0)).unwrap();
    assert!(clean.tags.is_empty());
}

// ============================================================================
// TESTE 3: Validação estatística independente, Wilson CI, conversão/recuperação,
// separação de ratings Chess.com vs Lichess e encolhimento de amostras pequenas
// ============================================================================

#[test]
fn statistical_aggregation_independent_math_verification_and_cross_platform_safety() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("intel.sqlite3");

    let profile = profiles::save_profile(
        &db,
        profiles::ProfileInput {
            id: None,
            display_name: "Eduardo".into(),
            is_primary: true,
        },
    )
    .unwrap();

    // Importa 6 partidas pessoais (4 Blitz com relógio, 2 Rapid sem relógio) em datas crescentes
    // para validar evolução longitudinal, conversão, recuperação e separação de ratings.
    let pgn_with_clk = r#"[Event "Blitz"]
[TimeControl "180+0"]
[Result "1-0"]

1. e4 {[%clk 0:02:58]} e5 {[%clk 0:02:57]} 2. Nf3 {[%clk 0:02:50]} Nc6 {[%clk 0:02:49]} 3. Bb5 {[%clk 0:00:12]} a6 {[%clk 0:02:40]} 1-0"#;
    let parsed = pgn_parser::parse_pgn_mainline(pgn_with_clk).unwrap();

    let games_spec = [
        ("2026.10.01", "1-0", "blitz", 1500, true, true), // Janela 1: ganhou com vantagem -> conversão 1/1
        ("2026.10.05", "0-1", "blitz", 1510, true, false), // Janela 1: teve vantagem e perdeu -> conversão 1/2
        ("2026.10.10", "1/2-1/2", "blitz", 1520, false, true), // Janela 1: ficou inferior e empatou -> recuperação 1/1
        ("2026.11.01", "1-0", "blitz", 1550, true, false), // Janela 2: ganhou com vantagem -> conversão 2/3
        ("2026.11.10", "0-1", "rapid", 1850, false, true), // Janela 2 (Lichess): ficou inferior e perdeu -> recuperação 1/2
        ("2026.11.20", "1-0", "rapid", 1870, true, false), // Janela 2 (Lichess): ganhou com vantagem -> conversão 3/4
    ];

    for (idx, (date, result, modality, elo, _reached_win, _reached_inf)) in
        games_spec.iter().enumerate()
    {
        let input: GameInput = serde_json::from_value(serde_json::json!({
            "pgn": pgn_with_clk.replace("1-0", result),
            "initialFen": parsed.root_fen,
            "moves": parsed.uci_moves,
            "white": "Eduardo",
            "black": format!("Oponente{idx}"),
            "event": format!("Torneio {idx}"),
            "site": "Local",
            "playedOn": date,
            "round": format!("{}", idx + 1),
            "result": result,
            "eco": "C65",
            "whiteElo": elo,
            "blackElo": elo - 10,
            "timeControl": if *modality == "blitz" { "180+0" } else { "600+0" },
            "rawModality": modality,
            "ownership": "personal",
            "profileId": profile.id
        }))
        .unwrap();
        catalog::import(&db, vec![input]).unwrap();
        let game_id = (idx + 1) as i64;
        profiles::set_game_ownership(
            &db,
            game_id,
            GameOwnership::Personal,
            Some(profile.id),
            Some(PlayerColor::White),
        )
        .unwrap();

        // Vincula 4 jogos ao Chess.com e 2 ao Lichess diretamente em `game_sources` para testar separação de ratings.
        let platform = if idx < 4 { "chesscom" } else { "lichess" };
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute(
            "INSERT INTO game_sources (platform, external_id, game_id, white_rating, black_rating, modality)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![platform, format!("ext-{game_id}"), game_id, elo, elo - 10, modality],
        )
        .unwrap();
    }

    // Salva análises determinísticas nas 6 partidas:
    // Nas 3 primeiras partidas (anteriores): 2 erros das brancas por partida (6 erros em 9 lances das brancas).
    // Nas 3 últimas partidas (recentes): 1 erro das brancas por partida (3 erros em 9 lances das brancas).
    // Total esperado: 18 lances das brancas, 9 erros => exatamente 50.0 erros / 100 lances!
    let opts = Options {
        depth: 14,
        time_ms: 2000,
        nodes: None,
        multi_pv: 2,
        threads: 1,
        hash_mb: 32,
    };
    let budget = AnalysisBudget::from_options("Rápido", opts);

    for (idx, (_, _, _, _, reached_win, reached_inf)) in games_spec.iter().enumerate() {
        let game_id = (idx + 1) as i64;
        let is_earlier = idx < 3;
        let mut moves = Vec::new();
        for (p_idx, p) in parsed.plies.iter().enumerate() {
            let is_white = p.side == "white";
            // Brancas têm 3 lances por partida (plies 1, 3, 5).
            // Janela anterior: erros em plies 3 e 5 (2 erros). Janela recente: erro apenas em ply 5 (1 erro).
            let make_error = is_white && (p.ply == 5 || (is_earlier && p.ply == 3));
            let eval_after_cp = if is_white && p.ply == 1 && *reached_win {
                320
            } else if is_white && p.ply == 1 && *reached_inf {
                -310
            } else if make_error {
                -150
            } else {
                30
            };

            moves.push(PlyEvaluation {
                ply: p.ply,
                side: p.side.to_owned(),
                move_uci: p.move_uci.clone(),
                move_san: p.move_san.clone(),
                fen_before: p.fen_before.clone(),
                fen_after: p.fen_after.clone(),
                eval_before: Some(EvalSnapshot {
                    white_score: Score::Cp(if *reached_win && p.ply >= 3 { 320 } else { 40 }),
                    bound: None,
                    depth: 14,
                    nodes: Some(20_000),
                    wdl_white: None,
                }),
                eval_after: Some(EvalSnapshot {
                    white_score: Score::Cp(eval_after_cp),
                    bound: None,
                    depth: 14,
                    nodes: Some(20_000),
                    wdl_white: None,
                }),
                depth_before: Some(14),
                depth_after: Some(14),
                win_pct_before: Some(if *reached_win && p.ply >= 3 {
                    78.0
                } else {
                    54.0
                }),
                win_pct_after: Some(if make_error { 32.0 } else { 54.0 }),
                win_pct_loss: Some(if make_error { 22.0 } else { 0.0 }),
                wdl_expected_before: None,
                wdl_expected_after: None,
                cpl: Some(if make_error { 190.0 } else { 0.0 }),
                accuracy: Some(if make_error { 36.0 } else { 98.0 }),
                classification: if make_error {
                    MoveClassification::Blunder
                } else {
                    MoveClassification::Best
                },
                best_move_uci: Some(p.move_uci.clone()),
                alternatives: Vec::new(),
                reason: if make_error {
                    "Capivarada teste.".into()
                } else {
                    "Melhor lance.".into()
                },
                is_critical: make_error,
                low_confidence: false,
                budget_comparable: true,
                clock_sec: if p.ply == 5 { Some(12.0) } else { p.clock_sec },
                time_spent_sec: Some(5.0),
            });
            let _ = p_idx;
        }
        let summary = GameMetricsSummary {
            total_plies: moves.len(),
            evaluated_plies: moves.len(),
            coverage_pct: 100.0,
            low_confidence_plies: 0,
            white_accuracy: Some(if is_earlier { 56.7 } else { 77.3 }),
            black_accuracy: Some(98.0),
            white_acpl: Some(if is_earlier { 126.7 } else { 63.3 }),
            black_acpl: Some(0.0),
            white_acpl_samples: 3,
            black_acpl_samples: 3,
            white_counts: CategoryCounts::default(),
            black_counts: CategoryCounts::default(),
            critical_plies: vec![5],
        };
        save_game_analysis(
            &db,
            &SaveGameAnalysisInput {
                game_id,
                engine_name: "Stockfish 19",
                nnue_network: "nn-test.nnue",
                profile_name: "Rápido",
                options: opts,
                budget: &budget,
                status: "completed",
                summary: &summary,
                moves: &moves,
                elapsed_ms: 500,
                total_nodes: 120_000,
                cache_hits: 0,
                error_message: "",
            },
        )
        .unwrap();
    }

    let report = generate_report(
        &db,
        &IntelligenceQuery {
            profile_id: Some(profile.id),
            ownership: Some("personal".into()),
            ..Default::default()
        },
    )
    .unwrap();

    let agg = &report.aggregated;
    // 1. Verificação matemática independente dos totais.
    assert_eq!(agg.quality.total_matching_games, 6);
    assert_eq!(agg.quality.analyzed_games, 6);
    assert_eq!(agg.quality.analysis_coverage_pct, 100.0);
    assert_eq!(agg.quality.evaluated_comparable_plies, 18);
    assert_eq!(agg.quality.algo_version, INTEL_ALGO_VERSION);
    assert_eq!(agg.total_errors, 9);
    assert_eq!(agg.errors_per_100_moves, 50.0); // (9 / 18) * 100 = 50.0 exato!

    // 2. Taxa de conversão (3 vitórias / 4 partidas com vantagem >= +250 cp = 75.0%) e Wilson CI.
    let expected_conv = wilson_ci_95(3, 4);
    assert_eq!(agg.advantage_conversion.successes, 3);
    assert_eq!(agg.advantage_conversion.opportunities, 4);
    assert_eq!(agg.advantage_conversion.rate_pct, Some(75.0));
    assert_eq!(agg.advantage_conversion.ci95_low, expected_conv.ci95_low);
    assert_eq!(agg.advantage_conversion.ci95_high, expected_conv.ci95_high);

    // 3. Taxa de recuperação (1 empate / 2 partidas inferiores <= -250 cp = 50.0%).
    assert_eq!(agg.recovery_rate.successes, 1);
    assert_eq!(agg.recovery_rate.opportunities, 2);
    assert_eq!(agg.recovery_rate.rate_pct, Some(50.0));

    // 4. Comparação longitudinal consigo mesmo: janela recente melhorou (menos erros/100 e maior precisão).
    assert!(agg.self_comparison.available);
    assert_eq!(agg.self_comparison.previous_games, 3);
    assert_eq!(agg.self_comparison.recent_games, 3);
    assert!(agg.self_comparison.accuracy_delta.unwrap() > 15.0);
    assert!(agg.self_comparison.errors_per_100_delta.unwrap() < -30.0);

    // 5. Separação estrita de ratings entre Chess.com e Lichess + aviso explícito.
    assert!(agg.quality.cross_platform_rating_warning.is_some());
    let cc = agg
        .platform_breakdown
        .iter()
        .find(|p| p.platform == "chesscom")
        .unwrap();
    let li = agg
        .platform_breakdown
        .iter()
        .find(|p| p.platform == "lichess")
        .unwrap();
    assert_eq!(cc.games, 4);
    assert_eq!(li.games, 2);
    assert_eq!(cc.avg_player_rating, Some(1520)); // (1500+1510+1520+1550)/4 = 1520
    assert_eq!(li.avg_player_rating, Some(1860)); // (1850+1870)/2 = 1860

    // 6. Prioridades explicáveis com evidências clicáveis e encolhimento de amostra pequena.
    assert!(!report.priorities.is_empty());
    let top = &report.priorities[0];
    assert!(top.priority_score > 0.0);
    assert!(!top.evidences.is_empty());
    assert!(top.evidences[0].game_id >= 1 && top.evidences[0].ply > 0);

    // Verifica matematicamente que o shrinkage `n / (n + 5)` penaliza fortemente `n = 1` vs `n = 8`.
    let mut small_stat = agg
        .patterns
        .iter()
        .find(|p| p.occurrences > 0)
        .unwrap()
        .clone();
    small_stat.occurrences = 1;
    let (score_small, bd_small) = compute_priority_score(&small_stat, 6);
    let mut large_stat = small_stat.clone();
    large_stat.occurrences = 8;
    let (score_large, bd_large) = compute_priority_score(&large_stat, 6);
    assert!(
        (bd_small.sample_shrinkage - (1.0 / 6.0)).abs() < 0.02,
        "shrinkage para n=1 deve ser ~0.17"
    );
    assert!(
        (bd_large.sample_shrinkage - (8.0 / 13.0)).abs() < 0.02,
        "shrinkage para n=8 deve ser ~0.62"
    );
    assert!(score_large > score_small * 2.5);
}
