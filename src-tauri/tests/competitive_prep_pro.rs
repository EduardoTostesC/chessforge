use chessforge::{
    analysis::pgn_parser::parse_pgn_mainline,
    catalog::{self, GameInput},
    engines_hub::{
        compare_engines_on_position, list_configured_engines, play_sparring_move,
        save_configured_engine, CompareEnginesRequest, ConfiguredEngineInput, SparringMoveRequest,
    },
    intelligence::{self, aggregator::IntelligenceQuery},
    opponents::{
        generate_opponent_prep_report, import_opponent_games, save_opponent, OpponentInput,
    },
    pro_db::{
        get_pro_index_status, index_pro_database, search_pro_database, stable_hash_i64,
        ProSearchQuery,
    },
    reports::{generate_competitive_report, save_report_to_file, ExportReportRequest},
    syzygy::{
        inspect_syzygy_inventory, probe_syzygy_position, save_syzygy_settings, SyzygySettings,
        SyzygyWdl, SYZYGY_DTZ_MAGIC, SYZYGY_WDL_MAGIC,
    },
    tournaments::{
        get_tournament_detail, save_tournament, save_tournament_round, update_tournament_prep_item,
        TournamentInput, TournamentRoundInput, UpdatePrepItemRequest,
    },
};
use rusqlite::{params, Connection};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static COUNTER: AtomicU64 = AtomicU64::new(1);

fn temp_dir(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "chessforge_proprep_{name}_{}_{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[allow(clippy::too_many_arguments)]
fn make_game(
    white: &str,
    black: &str,
    event: &str,
    pgn: &str,
    date: &str,
    result: &str,
    tc: &str,
    white_elo: u32,
    black_elo: u32,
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
        "site": "São Paulo",
        "playedOn": date,
        "round": "1",
        "result": result,
        "eco": "",
        "whiteElo": white_elo,
        "blackElo": black_elo,
        "timeControl": tc,
        "ownership": ownership
    }))
    .unwrap()
}

#[test]
fn pro_db_exact_position_pawn_structure_move_sequence_fts5_and_collision_safety() {
    let dir = temp_dir("pro_db");
    let db = dir.join("pro.sqlite3");

    // 1) Siciliana clássica
    let g1 = make_game(
        "Eduardo Tostes",
        "Adversário Átila",
        "Campeonato Paulista Clássico",
        "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 1-0",
        "2026.11.01",
        "1-0",
        "5400+30",
        2150,
        2100,
        "personal",
    );
    // 2) Mesma posição via transposição (1. Nf3 c5 2. e4 d6 ...)
    let g2 = make_game(
        "Eduardo Tostes",
        "Mestre Transposição",
        "Torneio Aberto Rápido",
        "1. Nf3 c5 2. e4 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 1/2-1/2",
        "2026.11.05",
        "1/2-1/2",
        "900+10",
        2160,
        2180,
        "personal",
    );
    // 3) Estrutura de peões idêntica ao início após 1. Nf3 Nf6 2. Nc3 Nc6 (sem mexer peões!)
    let g3 = make_game(
        "Outro Jogador",
        "Rival Peões",
        "Copa Blitz",
        "1. Nf3 Nf6 2. Nc3 Nc6 3. d4 d5 0-1",
        "2026.11.10",
        "0-1",
        "180+2",
        1850,
        1840,
        "reference",
    );

    catalog::import(&db, vec![g1, g2, g3]).unwrap();

    // Indexação incremental em lote
    let idx_report = index_pro_database(&db, 100).unwrap();
    assert_eq!(idx_report.newly_indexed_games, 3);
    assert_eq!(idx_report.remaining_games, 0);
    assert!(
        idx_report.fts5_enabled,
        "SQLite FTS5 deve estar ativo no build bundled"
    );

    let status = get_pro_index_status(&db).unwrap();
    assert_eq!(status.total_games, 3);
    assert_eq!(status.indexed_games, 3);
    assert_eq!(status.fts5_rows, 3);

    // 1. Busca por posição exata após 5...a6 (Najdorf) — deve encontrar AMBAS (g1 e g2 por transposição!)
    let najdorf_fen = "rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R w KQkq - 0 6";
    let pos_res = search_pro_database(
        &db,
        ProSearchQuery {
            exact_fen: Some(najdorf_fen.into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(pos_res.used_position_hash);
    assert!(pos_res.collision_verified);
    assert_eq!(pos_res.total_matches, 2);
    assert!(pos_res.items.iter().all(|h| h.matched_ply == Some(10)));

    // 2. Prova de segurança contra colisão de hash: injeta linha sintética em g3 com mesmo `pos_hash`
    //    da Najdorf, mas `pos_key` diferente — busca DEVE rejeitar o falso positivo!
    {
        let conn = Connection::open(&db).unwrap();
        let g3_id: i64 = conn
            .query_row(
                "SELECT id FROM games WHERE white = 'Outro Jogador'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let najdorf_key = "rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R w KQkq -";
        conn.execute(
            "INSERT INTO game_position_hashes (game_id, ply, pos_hash, pos_key, pawn_hash, pawn_key)
             VALUES (?1, 99, ?2, 'synthetic-collision-different-key', 0, 'W:|B:')",
            params![g3_id, stable_hash_i64(najdorf_key)],
        )
        .unwrap();
    }
    let pos_res_after_collision = search_pro_database(
        &db,
        ProSearchQuery {
            exact_fen: Some(najdorf_fen.into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        pos_res_after_collision.total_matches, 2,
        "Colisão de hash de 64 bits nunca pode produzir falso positivo graças à verificação exata de pos_key"
    );

    // 3. Busca por estrutura de peões (peões da Najdorf após 3...cxd4 5...a6)
    let pawn_res = search_pro_database(
        &db,
        ProSearchQuery {
            pawn_structure_fen: Some(najdorf_fen.into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(pawn_res.used_pawn_hash);
    assert_eq!(pawn_res.total_matches, 2);

    // 4. Busca por sequência de lances (SAN prefixo: apenas g1 começa com 1. e4 c5!)
    let seq_res = search_pro_database(
        &db,
        ProSearchQuery {
            move_sequence: Some("1. e4 c5 2. Nf3 d6".into()),
            move_sequence_mode: Some("prefix".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(seq_res.used_move_sequence);
    assert_eq!(seq_res.total_matches, 1);
    assert_eq!(seq_res.items[0].black, "Adversário Átila");

    // 5. Busca por sequência (subsequência: ambos g1 e g2 contêm d2d4 c5d4 f3d4)
    let subseq_res = search_pro_database(
        &db,
        ProSearchQuery {
            move_sequence: Some("d2d4 c5d4 f3d4".into()),
            move_sequence_mode: Some("subsequence".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(subseq_res.total_matches, 2);

    // 6. Busca textual SQLite FTS5 (tolerante a acentos: "atila" encontra "Adversário Átila"!)
    let fts_res = search_pro_database(
        &db,
        ProSearchQuery {
            text_query: Some("atila paulista".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(fts_res.used_fts5);
    assert_eq!(fts_res.total_matches, 1);
    assert_eq!(fts_res.items[0].black, "Adversário Átila");

    // 7. Filtros combinados (jogador + cor + modalidade + data + rating + paginação por cursor)
    let filter_res = search_pro_database(
        &db,
        ProSearchQuery {
            player: Some("Eduardo".into()),
            player_color: Some("white".into()),
            modality: Some("Classical".into()),
            min_rating: Some(2100),
            date_from: Some("2026-10-01".into()),
            date_to: Some("2026-12-01".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(filter_res.total_matches, 1);
    assert_eq!(filter_res.items[0].event, "Campeonato Paulista Clássico");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pro_db_large_base_benchmark_1500_games() {
    let dir = temp_dir("bench_1500");
    let db = dir.join("large_1500.sqlite3");

    let templates = [
        "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 1-0",
        "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 1-0",
        "1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. Bg5 Be7 5. e3 O-O 1/2-1/2",
        "1. c4 e5 2. Nc3 Nf6 3. Nf3 Nc6 4. g3 d5 5. cxd5 Nxd5 0-1",
    ];

    // Insere 1.500 partidas distintas em lotes de 30 (respeitando o limite de 40 partidas/lote do catálogo)
    for chunk in 0..50 {
        let mut batch = Vec::with_capacity(30);
        for i in 0..30 {
            let idx = chunk * 30 + i;
            let pgn = templates[idx % templates.len()];
            let white = format!("Jogador_{idx}");
            let black = format!("Rival_{idx}");
            let event = format!("Torneio Bench {}", idx % 20);
            batch.push(make_game(
                &white,
                &black,
                &event,
                pgn,
                "2026.11.15",
                "1-0",
                "600+5",
                1600 + (idx % 600) as u32,
                1600 + ((idx + 50) % 600) as u32,
                "reference",
            ));
        }
        catalog::import(&db, batch).unwrap();
    }

    // Indexação incremental em 2 passos (1000 + 500)
    let r1 = index_pro_database(&db, 1000).unwrap();
    assert_eq!(r1.newly_indexed_games, 1000);
    assert_eq!(r1.remaining_games, 500);
    let r2 = index_pro_database(&db, 1000).unwrap();
    assert_eq!(r2.newly_indexed_games, 500);
    assert_eq!(r2.remaining_games, 0);

    let st = get_pro_index_status(&db).unwrap();
    assert_eq!(st.total_games, 1500);
    assert_eq!(st.indexed_games, 1500);
    assert_eq!(st.total_positions_indexed, 1500 * 11); // 11 posições (ply 0..=10) por partida = 16.500 posições!

    // Medições reais de latência sobre 1.500 partidas / 16.500 posições
    let pos_q = search_pro_database(
        &db,
        ProSearchQuery {
            exact_fen: Some(
                "rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R w KQkq - 0 6".into(),
            ),
            limit: Some(50),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(pos_q.total_matches, 375); // 1500 / 4
    assert!(pos_q.has_more);
    assert!(pos_q.next_cursor.is_some());

    // Segunda página por cursor keyset
    let page2 = search_pro_database(
        &db,
        ProSearchQuery {
            exact_fen: Some(
                "rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R w KQkq - 0 6".into(),
            ),
            limit: Some(50),
            cursor_game_id: pos_q.next_cursor,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(page2.items.len(), 50);
    assert!(page2.items[0].game_id < pos_q.items.last().unwrap().game_id);

    let fts_q = search_pro_database(
        &db,
        ProSearchQuery {
            text_query: Some("Jogador_1499".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(fts_q.used_fts5);
    assert_eq!(fts_q.total_matches, 1);

    println!(
        "[BENCH 1500 GAMES / 16500 POSITIONS] index={}ms+{}ms | exact_pos={}ms (hits={}) | page2={}ms | fts5={}ms",
        r1.elapsed_ms, r2.elapsed_ms, pos_q.elapsed_ms, pos_q.total_matches, page2.elapsed_ms, fts_q.elapsed_ms
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tournament_preparation_plan_checklist_and_post_round_review() {
    let dir = temp_dir("tournament");
    let db = dir.join("tourn.sqlite3");

    let detail = save_tournament(
        &db,
        TournamentInput {
            id: None,
            name: "Aberto Nacional Clássico 2027".into(),
            start_date: "2027-03-10".into(),
            end_date: "2027-03-16".into(),
            modality: "Classical".into(),
            objectives: "Manter precisão > 85% e zero apuro de tempo".into(),
            rounds_count: 7,
            daily_training_minutes: 90,
            status: "upcoming".into(),
            notes: "Foco em Siciliana e finais de torre".into(),
        },
    )
    .unwrap();

    assert_eq!(detail.rounds.len(), 7);
    assert_eq!(detail.prep_items.len(), 6);
    let categories: Vec<&str> = detail
        .prep_items
        .iter()
        .map(|i| i.category.as_str())
        .collect();
    for required in [
        "repertoire",
        "recurrent_errors",
        "calculation",
        "endgame",
        "time_management",
        "post_round_review",
    ] {
        assert!(
            categories.contains(&required),
            "Faltou categoria {required}"
        );
    }

    // Marca 3 itens como concluídos -> progresso = 50%
    for item in detail.prep_items.iter().take(3) {
        update_tournament_prep_item(
            &db,
            UpdatePrepItemRequest {
                id: item.id,
                completed: true,
                completed_minutes: None,
            },
        )
        .unwrap();
    }
    let after_check = get_tournament_detail(&db, detail.tournament.id).unwrap();
    assert_eq!(after_check.tournament.prep_completed_items, 3);
    assert!((after_check.tournament.prep_completion_pct - 50.0).abs() < 0.2);

    // Registra revisão pós-rodada da Rodada 1
    let after_round = save_tournament_round(
        &db,
        TournamentRoundInput {
            tournament_id: detail.tournament.id,
            round_number: 1,
            opponent_name: "FM Oponente".into(),
            opponent_rating: Some(2310),
            player_color: "white".into(),
            result: "1/2-1/2".into(),
            game_id: None,
            time_management_note: "Sobraram 18 minutos no lance 40".into(),
            post_round_review: "Perdi chance tática no lance 24, mas defendi bem o final.".into(),
            key_takeaways: "Revisar estrutura Carlsbad".into(),
            reviewed: true,
        },
    )
    .unwrap();
    assert_eq!(after_round.tournament.reviewed_rounds, 1);
    assert_eq!(after_round.rounds[0].opponent_name, "FM Oponente");
    assert!(after_round.rounds[0].reviewed);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn opponent_preparation_strict_isolation_from_personal_stats_and_sample_warnings() {
    let dir = temp_dir("opponent_prep");
    let db = dir.join("opp.sqlite3");

    // 1 partida pessoal do usuário
    catalog::import(
        &db,
        vec![make_game(
            "MeuUsuario",
            "OutroQualquer",
            "Minha Partida",
            "1. d4 d5 2. c4 c6 1-0",
            "2026.11.01",
            "1-0",
            "600+5",
            1900,
            1880,
            "personal",
        )],
    )
    .unwrap();

    // Cadastra adversário e importa 4 partidas públicas dele
    let opp = save_opponent(
        &db,
        OpponentInput {
            id: None,
            display_name: "GM Rival".into(),
            platform: "lichess".into(),
            username: "gm_rival".into(),
            notes: "Adversário da rodada 3".into(),
        },
    )
    .unwrap();

    let opp_games = vec![
        make_game(
            "gm_rival",
            "A1",
            "Lichess",
            "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 1-0",
            "2026.11.02",
            "1-0",
            "600+5",
            2350,
            2300,
            "personal", // Mesmo que venha marcado como personal, import_opponent_games DEVE forçar 'opponent'!
        ),
        make_game(
            "gm_rival",
            "A2",
            "Lichess",
            "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 1-0",
            "2026.11.03",
            "1-0",
            "600+5",
            2355,
            2310,
            "reference",
        ),
        make_game(
            "gm_rival",
            "A3",
            "Lichess",
            "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 1/2-1/2",
            "2026.11.04",
            "1/2-1/2",
            "180+2",
            2360,
            2340,
            "opponent",
        ),
        make_game(
            "B1",
            "gm_rival",
            "Lichess",
            "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 0-1",
            "2026.11.05",
            "0-1",
            "600+5",
            2320,
            2365,
            "opponent",
        ),
    ];

    let imp = import_opponent_games(&db, opp.id, opp_games).unwrap();
    assert_eq!(imp.games_imported_as_opponent, 4);
    assert_eq!(imp.games_linked, 4);
    assert!(imp.isolated_from_personal_stats);

    // GARANTIA DE ISOLAMENTO: Player Intelligence pessoal continua enxergando APENAS 1 partida pessoal!
    let personal_intel = intelligence::generate_report(&db, &IntelligenceQuery::default()).unwrap();
    assert_eq!(
        personal_intel.aggregated.quality.total_matching_games, 1,
        "Partidas de adversários NUNCA podem contaminar estatísticas pessoais do usuário!"
    );

    // Relatório de preparação do adversário
    let rep = generate_opponent_prep_report(&db, opp.id, None).unwrap();
    assert_eq!(rep.total_games, 4);
    assert_eq!(rep.white_games, 3);
    assert_eq!(rep.black_games, 1);
    assert!(rep.sample_warning.is_some()); // n=4 < 10 -> aviso obrigatório!
    assert!(rep.uncertainty_disclaimer.contains("não garantem"));
    assert!(!rep.white_repertoire.is_empty());
    assert!(!rep.black_repertoire.is_empty());
    assert!(rep.modalities.len() >= 2); // Rapid + Blitz

    // Filtro por modalidade Rapid retorna apenas as 3 partidas Rapid
    let rapid_only = generate_opponent_prep_report(&db, opp.id, Some("Rapid")).unwrap();
    assert_eq!(rapid_only.total_games, 3);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn syzygy_inventory_pack_validation_and_wdl_dtz_mate_fifty_move_rule() {
    let dir = temp_dir("syzygy");
    let db = dir.join("syz.sqlite3");
    let tb_dir = dir.join("syzygy_3_4");
    fs::create_dir_all(&tb_dir).unwrap();

    // Cria arquivos Syzygy válidos (magic bytes oficiais) + 1 arquivo corrompido + 1 WDL sem DTZ
    let mut wdl_bytes = SYZYGY_WDL_MAGIC.to_vec();
    wdl_bytes.extend_from_slice(&[0u8; 64]);
    let mut dtz_bytes = SYZYGY_DTZ_MAGIC.to_vec();
    dtz_bytes.extend_from_slice(&[0u8; 64]);

    fs::write(tb_dir.join("KQvK.rtbw"), &wdl_bytes).unwrap();
    fs::write(tb_dir.join("KQvK.rtbz"), &dtz_bytes).unwrap();
    fs::write(tb_dir.join("KRvK.rtbw"), &wdl_bytes).unwrap(); // Sem .rtbz -> missing companion!
    fs::write(tb_dir.join("KPvK.rtbw"), b"CORRUPTED_HEADER").unwrap(); // Inválido!

    let inv = save_syzygy_settings(
        &db,
        SyzygySettings {
            paths: vec![tb_dir.to_string_lossy().into_owned()],
            probe_limit: 5,
            fifty_move_rule: true,
        },
    )
    .unwrap();
    assert_eq!(inv.valid_wdl_files, 2);
    assert_eq!(inv.valid_dtz_files, 1);
    assert_eq!(inv.invalid_files, 1);
    assert_eq!(inv.missing_dtz_companions, 1);
    assert_eq!(inv.max_pieces_installed, 3);
    assert!(inv.recommended_packs.iter().any(|p| p.max_pieces == 4));
    assert!(inv.recommended_packs.iter().any(|p| p.max_pieces == 5));
    let _ = inspect_syzygy_inventory(&db).unwrap();

    // 1) Empate teórico por material insuficiente (KB vs K)
    let draw_kb =
        probe_syzygy_position(&db, "8/8/8/4k3/8/4B3/8/4K3 w - - 0 1", Some(true)).unwrap();
    assert_eq!(draw_kb.wdl, SyzygyWdl::Draw);
    assert_eq!(draw_kb.dtz, Some(0));
    assert_eq!(draw_kb.mate_in_moves, None);

    // 2) Mate imediato em 1 lance (diferencia DTM=1 de DTZ=1)
    let mate1 = probe_syzygy_position(&db, "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1", Some(true)).unwrap();
    assert_eq!(mate1.wdl, SyzygyWdl::Win);
    assert_eq!(mate1.mate_in_moves, Some(1));
    assert_eq!(mate1.dtz, Some(1));
    assert!(!mate1.best_moves.is_empty());

    // 3) KQ vs K com relógio = 0 -> Win
    let kq_win = probe_syzygy_position(&db, "8/8/8/8/8/5k2/2Q5/2K5 w - - 0 1", Some(true)).unwrap();
    assert_eq!(kq_win.material_signature, "KQvK");
    assert_eq!(kq_win.wdl, SyzygyWdl::Win);
    assert!(!kq_win.fifty_move_rule_applies);

    // 4) KQ vs K com relógio = 90 e regra dos 50 lances ATIVA -> CursedWin (empate pelos 50 lances!)
    let kq_cursed =
        probe_syzygy_position(&db, "8/8/8/8/8/5k2/2Q5/2K5 w - - 90 60", Some(true)).unwrap();
    assert_eq!(kq_cursed.wdl, SyzygyWdl::CursedWin);
    assert!(kq_cursed.fifty_move_rule_applies);

    // 5) Mesma posição com regra dos 50 lances DESATIVADA -> Win
    let kq_no50 =
        probe_syzygy_position(&db, "8/8/8/8/8/5k2/2Q5/2K5 w - - 90 60", Some(false)).unwrap();
    assert_eq!(kq_no50.wdl, SyzygyWdl::Win);
    assert!(!kq_no50.fifty_move_rule_applies);

    // 6) Relógio = 100 -> Empate imediato pela regra dos 50 lances
    let draw50 =
        probe_syzygy_position(&db, "8/8/8/8/8/5k2/2Q5/2K5 w - - 100 65", Some(true)).unwrap();
    assert_eq!(draw50.wdl, SyzygyWdl::Draw);
    assert!(draw50.fifty_move_rule_applies);

    // 7) Posição com direito de roque -> fora do escopo Syzygy
    let castling =
        probe_syzygy_position(&db, "4k3/8/8/8/8/8/8/4K2R w K - 0 1", Some(true)).unwrap();
    assert_eq!(castling.wdl, SyzygyWdl::Unknown);
    assert!(castling.castling_rights_present);

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn multi_engine_uci_configuration_comparison_and_sparring_with_mock_uci() {
    let dir = temp_dir("multi_engine");
    let db = dir.join("engines.sqlite3");

    // Cria dois mocks UCI Windows (.cmd) determinísticos simulando duas engines distintas
    let eng1_path = dir.join("mock_engine_alpha.cmd");
    let eng2_path = dir.join("mock_engine_beta.cmd");
    fs::write(
        &eng1_path,
        "@echo off\r\n\
         echo id name MockAlpha 1.0\r\n\
         echo uciok\r\n\
         echo readyok\r\n\
         echo info depth 14 seldepth 18 multipv 1 score cp 35 wdl 410 500 90 nodes 120000 nps 400000 pv e2e4 e7e5\r\n\
         echo bestmove e2e4\r\n",
    )
    .unwrap();
    fs::write(
        &eng2_path,
        "@echo off\r\n\
         echo id name MockBeta 2.0\r\n\
         echo uciok\r\n\
         echo readyok\r\n\
         echo info depth 14 seldepth 17 multipv 1 score cp 20 wdl 380 520 100 nodes 95000 nps 350000 pv d2d4 d7d5\r\n\
         echo bestmove d2d4\r\n",
    )
    .unwrap();

    let e1 = save_configured_engine(
        &db,
        ConfiguredEngineInput {
            id: None,
            name: "Alpha Principal".into(),
            executable_path: eng1_path.to_string_lossy().into_owned(),
            resource_profile: "equilibrado".into(),
            threads: 2,
            hash_mb: 64,
            limit_strength: false,
            uci_elo: None,
            skill_level: None,
            is_primary: true,
            notes: "Motor tático".into(),
        },
    )
    .unwrap();
    let e2 = save_configured_engine(
        &db,
        ConfiguredEngineInput {
            id: None,
            name: "Beta Sparring".into(),
            executable_path: eng2_path.to_string_lossy().into_owned(),
            resource_profile: "leve".into(),
            threads: 1,
            hash_mb: 32,
            limit_strength: true,
            uci_elo: Some(1750),
            skill_level: Some(8),
            is_primary: false,
            notes: "Motor posicional".into(),
        },
    )
    .unwrap();

    let listed = list_configured_engines(&db).unwrap();
    assert_eq!(listed.len(), 2);

    let start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let cmp = compare_engines_on_position(
        &db,
        CompareEnginesRequest {
            fen: start_fen.into(),
            history: None,
            engine_ids: vec![e1.id, e2.id],
            depth: 12,
            time_ms: 1000,
            multi_pv: 1,
        },
    )
    .unwrap();
    assert_eq!(cmp.entries.len(), 2);
    assert_eq!(cmp.entries[0].best_move.as_deref(), Some("e2e4"));
    assert_eq!(cmp.entries[1].best_move.as_deref(), Some("d2d4"));
    assert!(cmp.consensus_best_move.is_none()); // Divergiram entre e2e4 e d2d4!
    assert_eq!(cmp.max_cp_spread, Some(15)); // 35 - 20 = 15 cp

    // Prática contra motor com força ajustável
    let spar = play_sparring_move(
        &db,
        SparringMoveRequest {
            engine_id: Some(e2.id),
            fen: start_fen.into(),
            history: None,
            limit_strength: true,
            uci_elo: Some(1650),
            skill_level: Some(6),
            time_ms: 500,
        },
    )
    .unwrap();
    assert_eq!(spar.move_uci, "d2d4");
    assert_eq!(spar.applied_elo, Some(1650));
    assert_eq!(spar.applied_skill_level, Some(6));
    assert!(spar.next_fen.contains("3P4")); // Peão em d4!

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn exportable_reports_all_7_kinds_md_html_json_with_mandatory_metadata() {
    let dir = temp_dir("reports");
    let db = dir.join("rep.sqlite3");

    catalog::import(
        &db,
        vec![make_game(
            "MeuUsuario",
            "Adversario1",
            "Torneio Teste",
            "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 1-0",
            "2026.11.20",
            "1-0",
            "600+5",
            1850,
            1830,
            "personal",
        )],
    )
    .unwrap();

    let tourn = save_tournament(
        &db,
        TournamentInput {
            id: None,
            name: "Copa Verão".into(),
            start_date: "2027-01-20".into(),
            end_date: String::new(),
            modality: "Rapid".into(),
            objectives: "Consistência".into(),
            rounds_count: 5,
            daily_training_minutes: 45,
            status: "upcoming".into(),
            notes: String::new(),
        },
    )
    .unwrap();

    let opp = save_opponent(
        &db,
        OpponentInput {
            id: None,
            display_name: "Rival Copa".into(),
            platform: "manual".into(),
            username: "rival_copa".into(),
            notes: String::new(),
        },
    )
    .unwrap();

    let kinds = [
        ("competitive_performance", "markdown"),
        ("openings", "html"),
        ("evolution", "json"),
        ("weaknesses", "markdown"),
        ("study_plan", "markdown"),
        ("tournament_prep", "markdown"),
        ("opponent_prep", "html"),
    ];

    for (kind, fmt) in kinds {
        let rep = generate_competitive_report(
            &db,
            ExportReportRequest {
                report_kind: kind.into(),
                format: fmt.into(),
                modality: Some("Rapid".into()),
                date_from: None,
                date_to: None,
                profile_id: None,
                tournament_id: Some(tourn.tournament.id),
                opponent_id: Some(opp.id),
            },
        )
        .unwrap();

        assert!(!rep.metadata.generated_at_iso.is_empty());
        assert!(rep.metadata.filters_summary.contains("Rapid"));
        assert!(!rep.metadata.methodology.is_empty());
        assert!(!rep.metadata.data_source.is_empty());
        assert!(rep.metadata.fair_play_notice.contains("estudo"));
        assert!(!rep.content.is_empty());
    }

    // Salva relatório em disco atomicamente e confirma leitura
    let out_md = dir.join("relatorio_desempenho.md");
    save_report_to_file(
        &db,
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
        &out_md,
    )
    .unwrap();
    let disk_content = fs::read_to_string(&out_md).unwrap();
    assert!(disk_content.contains("Cobertura de análise"));
    assert!(disk_content.contains("Metodologia"));
    assert!(disk_content.contains("Fonte dos dados"));

    let _ = fs::remove_dir_all(&dir);
}
