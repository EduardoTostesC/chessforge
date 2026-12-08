use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

use chessforge::{
    analysis::pgn_parser::parse_pgn_mainline,
    backup::{
        apply_backup_json, export::export_backup_json, schema::BackupMode, ApplyBackupOptions,
    },
    books::{
        add_book_annotation, export_demo_book_pack_json, get_book_detail, import_book_pack_json,
        link_book_pdf_and_page, list_book_review_queue, list_books_shelf_overview,
        save_book_checkpoint,
        schema::{
            AddBookAnnotationRequest, BooksShelfFilter, LinkBookPdfAndPageRequest,
            PortableBookPack, SaveBookCheckpointRequest, SubmitBookAttemptRequest,
            ALL_BOOK_CATEGORIES, ALL_BOOK_UNIT_TYPES,
        },
        set_book_installed, submit_book_attempt, toggle_book_favorite,
    },
    catalog::{self, GameInput, GameQuery},
    library::{private_pdf::import_private_pdf, schema::ImportPrivatePdfRequest},
    profiles::{set_game_ownership, GameOwnership, PlayerColor},
};
use rusqlite::Connection;

static COUNTER: AtomicUsize = AtomicUsize::new(1);

fn temp_dir_for(label: &str) -> PathBuf {
    let idx = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "chessforge_interactive_books_{label}_{}_{}",
        std::process::id(),
        idx
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn shelf_categories_permissions_and_all_20_unit_types_verified() {
    let dir = temp_dir_for("shelf_v18");
    let db = dir.join("chessforge.sqlite3");

    let shelf = list_books_shelf_overview(&db, BooksShelfFilter::default()).unwrap();
    assert_eq!(shelf.categories.len(), 11);
    assert_eq!(shelf.books.len(), 13);
    assert_eq!(shelf.training_methods.len(), 6);

    let conn = Connection::open(&db).unwrap();
    let user_ver: i32 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(user_ver, 18, "Schema SQLite deve estar na versão 18");

    for cat in ALL_BOOK_CATEGORIES {
        let filtered = list_books_shelf_overview(
            &db,
            BooksShelfFilter {
                category: cat.to_owned(),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            !filtered.books.is_empty(),
            "Deve existir livro na categoria {cat}"
        );
    }

    let detail = get_book_detail(&db, "book-fundamentos-vivos").unwrap();
    assert_eq!(detail.units.len(), 20);
    for ut in ALL_BOOK_UNIT_TYPES {
        assert!(
            detail.units.iter().any(|u| u.unit_type == ut),
            "Unidade obrigatória ausente no banco: {ut}"
        );
    }

    // Verifica reutilização de partida histórica sem duplicação em `games`
    let u5 = detail
        .units
        .iter()
        .find(|u| u.unit_type == "full_game_analysis")
        .unwrap();
    assert_eq!(u5.game_references.len(), 1);
    assert_eq!(
        u5.game_references[0].library_game_id.as_deref(),
        Some("gm-capablanca-fonaroff-1918")
    );
    let catalog_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
        .unwrap();
    assert_eq!(catalog_count, 0, "Não deve duplicar partidas no catálogo");

    let fav = toggle_book_favorite(&db, "book-fundamentos-vivos").unwrap();
    assert!(fav);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reading_never_grants_mastery_checkpoint_resume_and_specific_criteria() {
    let dir = temp_dir_for("mastery_and_criteria");
    let db = dir.join("chessforge.sqlite3");

    let detail = get_book_detail(&db, "book-fundamentos-vivos").unwrap();
    let mut prog = detail.summary.progress.clone();

    // Percorre e marca leitura de TODAS as 20 unidades do livro
    for (idx, u) in detail.units.iter().enumerate() {
        prog = save_book_checkpoint(
            &db,
            SaveBookCheckpointRequest {
                book_id: "book-fundamentos-vivos".into(),
                study_mode: "interactive_course".into(),
                unit_id: u.id.clone(),
                position_id: u.positions[0].id.clone(),
                ply: (idx % 3) as i64,
                physical_pdf_page: (10 + idx) as i64,
                printed_page: u.positions[0].printed_page.clone(),
                mark_unit_read: true,
                added_study_seconds: 45,
            },
        )
        .unwrap();
    }

    assert!((prog.read_pct - 100.0).abs() < 0.01);
    assert_eq!(
        prog.mastery_status, "reading",
        "Ler 100% do livro jamais deve conceder domínio"
    );
    assert!(
        prog.demonstrated_mastery_pct <= 15.0,
        "Teto de domínio apenas por leitura deve ser <= 15%, obtido {}",
        prog.demonstrated_mastery_pct
    );
    assert_eq!(prog.last_unit_id, "unit-fund-20");
    assert_eq!(prog.total_study_time_sec, 900);

    // Critério específico 1: Cálculo sem movimentar peças (`blind_calculation`)
    let blind_ok = submit_book_attempt(
        &db,
        SubmitBookAttemptRequest {
            book_id: "book-fundamentos-vivos".into(),
            unit_id: "unit-fund-11".into(),
            exercise_id: "ex-fund-11".into(),
            study_mode: "training".into(),
            submitted_move: String::new(),
            submitted_line: "1. Qe8+ Rxe8 2. Rxe8#".into(),
            submitted_choice: String::new(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: "Desvio forçado da torre de a8.".into(),
            hints_used: 0,
            elapsed_ms: 5100,
        },
    )
    .unwrap();
    assert!(blind_ok.passed);
    assert_eq!(blind_ok.verdict_code, "blind_calculation_exact");

    // Critério específico 2: Identificação de sacrifício incorreto + refutação (`unsound_sacrifice_detection`)
    let sac_ok = submit_book_attempt(
        &db,
        SubmitBookAttemptRequest {
            book_id: "book-fundamentos-vivos".into(),
            unit_id: "unit-fund-16".into(),
            exercise_id: "ex-fund-16".into(),
            study_mode: "training".into(),
            submitted_move: "Rxf7".into(),
            submitted_line: String::new(),
            submitted_choice: String::new(),
            submitted_verdict: "unsound".into(),
            submitted_target_square: String::new(),
            submitted_reasoning: "Sem peças atacantes suficientes.".into(),
            hints_used: 0,
            elapsed_ms: 3900,
        },
    )
    .unwrap();
    assert!(sac_ok.passed);
    assert_eq!(sac_ok.verdict_code, "unsound_sacrifice_refuted");

    // Critério específico 3: Escolha de plano + lance (`plan_choice`)
    let plan_ok = submit_book_attempt(
        &db,
        SubmitBookAttemptRequest {
            book_id: "book-fundamentos-vivos".into(),
            unit_id: "unit-fund-09".into(),
            exercise_id: "ex-fund-09".into(),
            study_mode: "training".into(),
            submitted_move: "b4".into(),
            submitted_line: String::new(),
            submitted_choice:
                "Avançar a minoria a2-b2 (Tb1 e b4-b5) para criar peão atrasado ou isolado em c6"
                    .into(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: String::new(),
            hints_used: 0,
            elapsed_ms: 4400,
        },
    )
    .unwrap();
    assert!(plan_ok.passed);

    // Exercício inédito de transferência rejeita uso de dicas e aprova sem dicas
    let unseen_with_hint = submit_book_attempt(
        &db,
        SubmitBookAttemptRequest {
            book_id: "book-fundamentos-vivos".into(),
            unit_id: "unit-fund-20".into(),
            exercise_id: "ex-fund-20".into(),
            study_mode: "training".into(),
            submitted_move: "Rg4".into(),
            submitted_line: String::new(),
            submitted_choice: String::new(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: String::new(),
            hints_used: 1,
            elapsed_ms: 2000,
        },
    );
    assert!(unseen_with_hint.is_err());

    let unseen_clean = submit_book_attempt(
        &db,
        SubmitBookAttemptRequest {
            book_id: "book-fundamentos-vivos".into(),
            unit_id: "unit-fund-20".into(),
            exercise_id: "ex-fund-20".into(),
            study_mode: "training".into(),
            submitted_move: "Rg4".into(),
            submitted_line: String::new(),
            submitted_choice: String::new(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: String::new(),
            hints_used: 0,
            elapsed_ms: 2800,
        },
    )
    .unwrap();
    assert!(unseen_clean.passed);
    assert!(unseen_clean
        .updated_progress
        .mastered_concepts
        .contains(&"finais_torre_lucena".to_owned()));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn companion_reading_private_pdf_missing_fen_fields_and_personal_variations() {
    let dir = temp_dir_for("companion_pdf");
    let db = dir.join("chessforge.sqlite3");

    // Cria um PDF mínimo válido (sem /Encrypt)
    let raw_pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Count 1 /Kids [3 0 R] >> endobj\n3 0 obj << /Type /Page /Parent 2 0 R >> endobj\n%%EOF";
    let pdf_b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, raw_pdf);
    let pdf = import_private_pdf(
        &db,
        ImportPrivatePdfRequest {
            title: "Meu Exemplar Pessoal de Finais".into(),
            author_label: "Estudo Pessoal".into(),
            edition: "2024".into(),
            file_name: "finais-pessoal.pdf".into(),
            source_path: None,
            content_base64: Some(pdf_b64),
        },
    )
    .unwrap();

    let pref = link_book_pdf_and_page(
        &db,
        LinkBookPdfAndPageRequest {
            book_id: "book-finais-torre-essenciais".into(),
            private_pdf_id: Some(pdf.id.clone()),
            physical_pdf_page: Some(18),
            printed_page_label: "14".into(),
            section_id: None,
            diagram_identifier: "Diagrama 7".into(),
            excerpt_reference_note: "Análise pessoal da barreira lateral.".into(),
            diagram_fen: "4k3/8/4K3/4P3/8/8/8/8 b - - 0 1".into(),
            diagram_unit_id: String::new(),
            diagram_title: "Oposição lateral p. 14".into(),
            known_move_history_uci: String::new(),
            castling_explicit_in_source: false,
            en_passant_explicit_in_source: false,
            move_counters_explicit_in_source: false,
        },
    )
    .unwrap();
    assert!(pref.linked_position_id.is_some());

    let detail_before = get_book_detail(&db, "book-finais-torre-essenciais").unwrap();
    assert_eq!(
        detail_before.summary.linked_private_pdf_id.as_deref(),
        Some(pdf.id.as_str())
    );
    let linked_pos = detail_before.units[0]
        .positions
        .iter()
        .find(|p| Some(&p.id) == pref.linked_position_id.as_ref())
        .unwrap();
    assert_eq!(linked_pos.validation_status, "partial_metadata");
    assert_eq!(linked_pos.permission_level, "private_local_only");
    assert!(linked_pos.missing_fen_fields.len() >= 3);

    // Adiciona variante pessoal separada sem alterar a linha principal
    let mainline_before = detail_before.units[0].positions[0].mainline_san.clone();
    let ann = add_book_annotation(
        &db,
        AddBookAnnotationRequest {
            book_id: "book-finais-torre-essenciais".into(),
            unit_id: detail_before.units[0].id.clone(),
            position_id: detail_before.units[0].positions[0].id.clone(),
            ply: 0,
            annotation_layer: "personal_variation".into(),
            body: "Teste alternativo na 6ª fileira".into(),
            base_fen: detail_before.units[0].positions[0].original_fen.clone(),
            personal_variation_input: "1... Rb6 2. Kf5 Ra6".into(),
            physical_pdf_page: Some(18),
            printed_page: "14".into(),
        },
    )
    .unwrap();
    assert_eq!(ann.personal_variation_san, "Rb6 Kf5 Ra6");

    let detail_after = get_book_detail(&db, "book-finais-torre-essenciais").unwrap();
    assert_eq!(
        detail_after.units[0].positions[0].mainline_san, mainline_before,
        "Linha principal original deve permanecer intacta"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn demo_pack_export_import_lifecycle_and_portable_backup_roundtrip() {
    let dir = temp_dir_for("pack_and_backup");
    let win_db = dir.join("windows.sqlite3");
    let android_db = dir.join("android.sqlite3");

    // Exporta e importa o pacote demonstrativo original `cf-book-pack-v1`
    let pack_json = export_demo_book_pack_json(Some("book-preparacao-competitiva-pack")).unwrap();
    let job = import_book_pack_json(&win_db, &pack_json).unwrap();
    assert_eq!(job.status, "completed");

    // Tentativa de pacote com PDF privado deve ser bloqueada e registrada como `blocked`
    let mut tampered: PortableBookPack = serde_json::from_str(&pack_json).unwrap();
    tampered.contains_private_pdf = true;
    tampered.content_sha256.clear();
    let bad_json = serde_json::to_string(&tampered).unwrap();
    assert!(import_book_pack_json(&win_db, &bad_json).is_err());

    // Registra progresso, tentativa, nota pessoal e desinstala/reinstala preservando tudo
    submit_book_attempt(
        &win_db,
        SubmitBookAttemptRequest {
            book_id: "book-preparacao-competitiva-pack".into(),
            unit_id: "unit-comp-1".into(),
            exercise_id: "ex-comp-1".into(),
            study_mode: "training".into(),
            submitted_move: "Rxd8#".into(),
            submitted_line: String::new(),
            submitted_choice: String::new(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: String::new(),
            hints_used: 0,
            elapsed_ms: 1900,
        },
    )
    .unwrap();
    add_book_annotation(
        &win_db,
        AddBookAnnotationRequest {
            book_id: "book-preparacao-competitiva-pack".into(),
            unit_id: "unit-comp-1".into(),
            position_id: "pos-comp-1".into(),
            ply: 1,
            annotation_layer: "personal_note".into(),
            body: "Nota criada no Windows para levar ao Android".into(),
            base_fen: String::new(),
            personal_variation_input: String::new(),
            physical_pdf_page: None,
            printed_page: "4".into(),
        },
    )
    .unwrap();

    set_book_installed(&win_db, "book-preparacao-competitiva-pack", false).unwrap();
    let reinstalled =
        set_book_installed(&win_db, "book-preparacao-competitiva-pack", true).unwrap();
    assert_eq!(reinstalled.progress.attempts_count, 1);

    // Exporta backup criptografado no Windows e restaura no Android
    let (encrypted_backup, export_rep) =
        export_backup_json(&win_db, Some("SenhaForteLivros2026!")).unwrap();
    assert_eq!(export_rep.schema_version, 18);
    assert!(export_rep.record_counts.book_attempts >= 1);
    assert!(export_rep.record_counts.book_annotations >= 1);

    // Inicializa estante Android e aplica backup
    list_books_shelf_overview(&android_db, BooksShelfFilter::default()).unwrap();
    import_book_pack_json(&android_db, &pack_json).unwrap();
    apply_backup_json(
        &android_db,
        &encrypted_backup,
        ApplyBackupOptions {
            mode: BackupMode::Merge,
            passphrase: Some("SenhaForteLivros2026!".into()),
            apply_preferences: false,
            confirmed: true,
        },
    )
    .unwrap();

    let android_detail = get_book_detail(&android_db, "book-preparacao-competitiva-pack").unwrap();
    assert_eq!(android_detail.summary.progress.attempts_count, 1);
    assert!(android_detail
        .annotations
        .iter()
        .any(|a| a.body.contains("levar ao Android")));

    let _ = fs::remove_dir_all(&dir);
}

fn make_game_input(white: &str, black: &str, result: &str, eco: &str, pgn: &str) -> GameInput {
    let parsed = parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": "Torneio Clássico",
        "site": "Local",
        "playedOn": "2026.11.20",
        "round": "1",
        "result": result,
        "eco": eco,
        "whiteElo": 1800,
        "blackElo": 1920,
        "timeControl": "900+10"
    }))
    .unwrap()
}

#[test]
fn player_game_integration_recommends_rook_endgames_and_pawn_structures_isolating_opponents() {
    let dir = temp_dir_for("player_integration");
    let db = dir.join("chessforge.sqlite3");

    // 1) Importa partida pessoal perdida em estrutura D35 (Carlsbad) e partida de adversário
    catalog::import(
        &db,
        vec![
            make_game_input(
                "JogadorLocal",
                "MestreRival",
                "0-1",
                "D35",
                "[Event \"Torneio Clássico\"]\n[White \"JogadorLocal\"]\n[Black \"MestreRival\"]\n[Result \"0-1\"]\n[ECO \"D35\"]\n\n1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. cxd5 exd5 5. Bg5 Be7 6. e3 c6 7. Bd3 Nbd7 8. Nf3 O-O 9. Qc2 Re8 10. O-O Nf8 11. h3 g6 12. Rab1 Ne6 13. Bh4 Ng7 0-1",
            ),
            make_game_input(
                "AdversarioIsolado",
                "Outro",
                "0-1",
                "B90",
                "[White \"AdversarioIsolado\"]\n[Black \"Outro\"]\n[Result \"0-1\"]\n\n1. e4 c5 2. Nf3 d6 3. d4 cxd4 0-1",
            ),
        ],
    )
    .unwrap();

    let games = catalog::list(&db, GameQuery::default()).unwrap().games;
    let personal_game = games.iter().find(|g| g.white == "JogadorLocal").unwrap();
    let opp_game = games
        .iter()
        .find(|g| g.white == "AdversarioIsolado")
        .unwrap();

    set_game_ownership(
        &db,
        personal_game.id,
        GameOwnership::Personal,
        None,
        Some(PlayerColor::White),
    )
    .unwrap();
    set_game_ownership(
        &db,
        opp_game.id,
        GameOwnership::Opponent,
        None,
        Some(PlayerColor::White),
    )
    .unwrap();

    // Registra um erro de final de torre na partida pessoal e outro na partida do adversário
    {
        let conn = Connection::open(&db).unwrap();
        conn.execute(
            "INSERT INTO endgame_personal_exercises (
                game_id, ply, fen, side, endgame_class, recommended_module_slug, goal,
                best_move_uci, best_move_san, played_move_san, loss_kind, evidence_note, created_at_ms
             ) VALUES (?1, 60, '4k3/R7/8/4K3/4P3/8/8/1r6 b - - 0 1', 'black', 'rook_endgame', 'philidor-defense', 'draw',
                       'b1b6', 'Rb6!', 'Rb2?', 'unpreserved_draw', 'Falha na defesa de Philidor', 1796300000000)",
            [personal_game.id],
        )
        .unwrap();
    }

    let shelf = list_books_shelf_overview(&db, BooksShelfFilter::default()).unwrap();
    assert!(shelf
        .player_recommendations
        .iter()
        .any(|r| r.trigger_source == "endgame_rook_errors"
            && r.book_id == "book-finais-torre-essenciais"));
    assert!(shelf
        .player_recommendations
        .iter()
        .any(|r| r.trigger_source == "pawn_structure_losses"
            && r.book_id == "book-estrategia-estruturas"));

    let rev_queue = list_book_review_queue(&db, None).unwrap();
    assert!(
        rev_queue
            .iter()
            .any(|item| item.source_reason == "player_game_weakness"),
        "Deve enfileirar automaticamente exercícios ligados às fraquezas reais do jogador na fila de Revisão"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn original_tactical_foundations_pack_imports_probes_syzygy_and_grades_all_six_exercises() {
    let dir = temp_dir_for("tactical_foundations_pack");
    let db = dir.join("chessforge.sqlite3");

    let pack_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../docs/books/packs/cf-book-pack-fundamentos-reconhecimento-tatico-v1.json");
    let raw_json = fs::read_to_string(&pack_path).expect("Pacote original tático I deve existir");

    let imported = import_book_pack_json(&db, &raw_json).unwrap();
    assert_eq!(imported.status, "completed");
    assert_eq!(
        imported.target_book_id,
        "book-fundamentos-reconhecimento-tatico"
    );
    assert_eq!(imported.items_validated, 6);
    assert_eq!(imported.items_rejected, 0);

    let book_id = imported.target_book_id.clone();
    let detail = get_book_detail(&db, &book_id).unwrap();
    assert_eq!(detail.summary.category, "Táticas");
    assert_eq!(detail.summary.units_count, 6);
    assert_eq!(detail.summary.positions_count, 6);
    assert_eq!(detail.sections.len(), 3);
    assert_eq!(detail.units.len(), 6);

    // Verifica assinatura de 5 peças (escopo Syzygy KRBvKR) na posição de transferência P06
    let p6_fen = &detail.units[5].positions[0].original_fen;
    let syz = chessforge::syzygy::probe_syzygy_position(&db, p6_fen, None).unwrap();
    assert_eq!(syz.piece_count, 5);
    assert_eq!(syz.material_signature, "KRBvKR");
    assert!(!syz.castling_rights_present);

    // Resolve e valida todos os 6 exercícios interativos originais
    let attempts = [
        SubmitBookAttemptRequest {
            book_id: book_id.clone(),
            unit_id: "unit-tac01-01".into(),
            exercise_id: "ex-tac01-01".into(),
            study_mode: "training".into(),
            submitted_move: "Qd1".into(),
            submitted_line: String::new(),
            submitted_choice: "Ameaça ...Qe1+ seguida de ...Rxe1# na 1ª fileira".into(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: "Profilaxia na 1ª fileira.".into(),
            hints_used: 0,
            elapsed_ms: 4200,
        },
        SubmitBookAttemptRequest {
            book_id: book_id.clone(),
            unit_id: "unit-tac01-02".into(),
            exercise_id: "ex-tac01-02".into(),
            study_mode: "training".into(),
            submitted_move: "Qxc4".into(),
            submitted_line: String::new(),
            submitted_choice: String::new(),
            submitted_verdict: "unsound".into(),
            submitted_target_square: String::new(),
            submitted_reasoning: "Bispo atacante solto em c4.".into(),
            hints_used: 0,
            elapsed_ms: 5100,
        },
        SubmitBookAttemptRequest {
            book_id: book_id.clone(),
            unit_id: "unit-tac01-03".into(),
            exercise_id: "ex-tac01-03".into(),
            study_mode: "training".into(),
            submitted_move: "Ng6+".into(),
            submitted_line: String::new(),
            submitted_choice: String::new(),
            submitted_verdict: String::new(),
            submitted_target_square: "g6".into(),
            submitted_reasoning: "Rei sem casas legais.".into(),
            hints_used: 0,
            elapsed_ms: 3800,
        },
        SubmitBookAttemptRequest {
            book_id: book_id.clone(),
            unit_id: "unit-tac01-04".into(),
            exercise_id: "ex-tac01-04".into(),
            study_mode: "training".into(),
            submitted_move: "Qd3+".into(),
            submitted_line: String::new(),
            submitted_choice: String::new(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: "Ataque duplo sem sacrifício em h7 e b5.".into(),
            hints_used: 0,
            elapsed_ms: 3100,
        },
        SubmitBookAttemptRequest {
            book_id: book_id.clone(),
            unit_id: "unit-tac01-05".into(),
            exercise_id: "ex-tac01-05".into(),
            study_mode: "training".into(),
            submitted_move: String::new(),
            submitted_line: "1. Bxh7+ Kh8 2. Rxe7".into(),
            submitted_choice: String::new(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: "Torre em tocaia atrás do bispo.".into(),
            hints_used: 0,
            elapsed_ms: 6300,
        },
        SubmitBookAttemptRequest {
            book_id: book_id.clone(),
            unit_id: "unit-tac01-06".into(),
            exercise_id: "ex-tac01-06".into(),
            study_mode: "training".into(),
            submitted_move: "Be5+".into(),
            submitted_line: String::new(),
            submitted_choice: String::new(),
            submitted_verdict: String::new(),
            submitted_target_square: String::new(),
            submitted_reasoning: "Interseção geométrica única em KRBvKR.".into(),
            hints_used: 0,
            elapsed_ms: 5500,
        },
    ];

    for req in attempts {
        let ex_id = req.exercise_id.clone();
        let res = submit_book_attempt(&db, req).unwrap();
        assert!(res.passed, "Exercício {ex_id} deveria ser aprovado");
    }

    let updated = get_book_detail(&db, &book_id).unwrap();
    assert_eq!(updated.summary.progress.exercises_completed, 6);
    assert!((updated.summary.progress.activities_completed_pct - 100.0).abs() < 0.01);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn original_tactical_pack_ii_discovered_and_fork_exercises_are_graded() {
    let dir = temp_dir_for("tactical_pack_ii");
    let db = dir.join("chessforge.sqlite3");
    let pack_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../docs/books/packs/cf-book-pack-descobertos-duplos-garfos-v1.json");
    let raw_json = fs::read_to_string(&pack_path).expect("Pacote tático II deve existir");

    let imported = import_book_pack_json(&db, &raw_json).unwrap();
    assert_eq!(imported.status, "completed");
    assert_eq!(imported.items_validated, 6);
    let book_id = imported.target_book_id.clone();
    assert_eq!(book_id, "book-descobertos-duplos-garfos");

    let make = |n: usize, mv: &str, sq: &str, hints: i64| SubmitBookAttemptRequest {
        book_id: book_id.clone(),
        unit_id: format!("unit-tac02-{n:02}"),
        exercise_id: format!("ex-tac02-{n:02}"),
        study_mode: "training".into(),
        submitted_move: mv.into(),
        submitted_line: String::new(),
        submitted_choice: String::new(),
        submitted_verdict: String::new(),
        submitted_target_square: sq.into(),
        submitted_reasoning: String::new(),
        hints_used: hints,
        elapsed_ms: 3000,
    };

    // Alternativas decisivas verificadas pelo motor também são aceitas
    assert!(
        submit_book_attempt(&db, make(1, "Nc6+", "", 0))
            .unwrap()
            .passed
    );
    assert!(
        submit_book_attempt(&db, make(2, "Nc3+", "", 0))
            .unwrap()
            .passed
    );
    // Lance inferior é reprovado
    assert!(
        !submit_book_attempt(&db, make(3, "Bb3", "f7", 0))
            .unwrap()
            .passed
    );

    for (n, mv, sq) in [
        (1, "Ng6+", ""),
        (2, "Nf6+", ""),
        (3, "Bxf7+", "f7"),
        (4, "Bb5+", "b5"),
        (5, "Qd8+", ""),
        (6, "Nc7+", ""),
    ] {
        let res = submit_book_attempt(&db, make(n, mv, sq, 0)).unwrap();
        assert!(res.passed, "exercício {n} deveria ser aprovado");
    }

    let detail = get_book_detail(&db, &book_id).unwrap();
    assert_eq!(detail.summary.progress.exercises_completed, 6);
    let _ = fs::remove_dir_all(&dir);
}
