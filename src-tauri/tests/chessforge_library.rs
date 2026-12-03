use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chessforge::library::{
    add_library_comment,
    editorial::{import_editorial_pgn_batch, list_editorial_packages, publish_editorial_package},
    export_library_game_pgn, get_library_game_detail,
    notation::{approve_notation_conversion, convert_chess_notation},
    private_pdf::{
        add_private_pdf_link, delete_private_pdf, import_private_pdf, list_private_pdfs,
        read_private_pdf_base64, update_private_pdf_state,
    },
    schema::{
        AddLibraryCommentRequest, AddPrivatePdfLinkRequest, ConvertChessNotationRequest,
        EditorialManifestInput, ImportPrivatePdfRequest, LibraryGuessMoveRequest,
        LibrarySearchRequest, PrivatePdfBookmark, UpdateLibraryProgressRequest,
        UpdatePrivatePdfStateRequest,
    },
    search_library_overview, submit_library_guess_move, toggle_library_favorite,
    update_library_progress,
};
use rusqlite::Connection;
use tempfile::tempdir;

#[test]
fn library_seeds_12_gms_825_goal_14_reference_books_12_games_4_studies_and_cross_refs() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("library_seed.sqlite");

    let ov = search_library_overview(
        &db,
        LibrarySearchRequest {
            query: String::new(),
            kind_filter: String::new(),
            player_slug: String::new(),
            theme: String::new(),
            only_favorites: false,
        },
    )
    .unwrap();

    // Verifica migração v17
    let conn = Connection::open(&db).unwrap();
    let ver: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ver, 17);

    assert_eq!(ov.editorial_goal_games, 825);
    assert_eq!(ov.players_count, 12);
    assert_eq!(ov.published_historical_games, 12);
    assert_eq!(ov.reference_books_count, 14);
    assert_eq!(ov.studies_count, 4);
    assert_eq!(ov.exercises_count, 12);
    assert_eq!(ov.diagrams_count, 12);

    // Confirma que NENHUM comentário é atribuído falsamente a jogadores históricos
    for g in &ov.games {
        assert!(
            g.commentary_author.contains("ChessForge"),
            "Autoria editorial deve ser explicitamente ChessForge em {}",
            g.id
        );
        assert!(!g.provenance.origin.is_empty());
        assert!(!g.provenance.license.is_empty());
    }

    // Confirma registros das fontes abertas prioritárias Gutenberg #33870 e #5614 com alerta jurisdicional
    let cf_book = ov
        .reference_books
        .iter()
        .find(|b| b.slug == "chess-fundamentals")
        .unwrap();
    assert_eq!(
        cf_book.open_source_url,
        "https://www.gutenberg.org/ebooks/33870"
    );
    let cs_book = ov
        .reference_books
        .iter()
        .find(|b| b.slug == "chess-strategy")
        .unwrap();
    assert_eq!(
        cs_book.open_source_url,
        "https://www.gutenberg.org/ebooks/5614"
    );
    assert!(
        cs_book.provenance.jurisdiction_note.contains("1981"),
        "Deve alertar sobre vida+70 de Edward Lasker (falecido em 1981)"
    );

    // Pesquisa filtrada por jogador + favoritos + progresso + comentário pessoal
    assert!(toggle_library_favorite(&db, "game", "hist-morphy-opera-1858").unwrap());
    let fav_ov = search_library_overview(
        &db,
        LibrarySearchRequest {
            query: String::new(),
            kind_filter: String::new(),
            player_slug: "paul-morphy".into(),
            theme: String::new(),
            only_favorites: true,
        },
    )
    .unwrap();
    assert_eq!(fav_ov.games.len(), 1);
    assert_eq!(fav_ov.games[0].id, "hist-morphy-opera-1858");

    let prog = update_library_progress(
        &db,
        UpdateLibraryProgressRequest {
            item_kind: "game".into(),
            item_id: "hist-morphy-opera-1858".into(),
            status: "completed".into(),
            progress_pct: 100.0,
            last_ply: 33,
            last_page: 1,
            personal_notes: Some("Modelo perfeito de desenvolvimento rápido.".into()),
        },
    )
    .unwrap();
    assert_eq!(prog.status, "completed");
    assert_eq!(
        prog.personal_notes,
        "Modelo perfeito de desenvolvimento rápido."
    );

    let comm = add_library_comment(
        &db,
        AddLibraryCommentRequest {
            item_kind: "game".into(),
            item_id: "hist-morphy-opera-1858".into(),
            ply: 19,
            body: "Meu comentário pessoal sobre 10.Cxb5!".into(),
            variation_san: "10. Nxb5 cxb5 11. Bxb5+".into(),
        },
    )
    .unwrap();
    assert!(comm.is_user_comment);
    assert_eq!(comm.author_label, "Nota pessoal do usuário");
}

#[test]
fn interactive_game_study_guess_the_move_and_permission_gated_pgn_export() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("library_study.sqlite");

    let det = get_library_game_detail(&db, "hist-morphy-opera-1858").unwrap();
    assert_eq!(det.moves_san.len(), 33);
    assert_eq!(det.moves_san.last().unwrap(), "Rd8#");
    assert!(!det.cross_refs.is_empty());
    assert!(!det.derived_exercises.is_empty());

    // Modo Adivinhe o Lance no momento crítico (ply 31 = 16.Qb8+!)
    let hit = submit_library_guess_move(
        &db,
        LibraryGuessMoveRequest {
            game_id: "hist-morphy-opera-1858".into(),
            critical_ply: 31,
            played_move: "Qb8+".into(),
        },
    )
    .unwrap();
    assert!(hit.matched_master);
    assert_eq!(hit.verdict, "master_played");
    assert_eq!(hit.progress.guess_hits, 1);

    let miss = submit_library_guess_move(
        &db,
        LibraryGuessMoveRequest {
            game_id: "hist-morphy-opera-1858".into(),
            critical_ply: 31,
            played_move: "Qc4".into(),
        },
    )
    .unwrap();
    assert!(!miss.matched_master);
    assert_eq!(miss.progress.guess_attempts, 2);

    // Exportação PGN permitida com cabeçalhos de procedência e licença
    let pgn = export_library_game_pgn(&db, "hist-morphy-opera-1858").unwrap();
    assert!(pgn.contains("[Annotator \"Equipe Editorial ChessForge (comentários originais)\"]"));
    assert!(pgn.contains("[License "));
    assert!(pgn.contains("16. Qb8+"));

    // Simula item com permissão restrita e confirma bloqueio na exportação PGN
    let conn = Connection::open(&db).unwrap();
    conn.execute(
        "UPDATE library_games SET distribution_permission = 'private_local_only' WHERE id = 'hist-morphy-opera-1858'",
        [],
    )
    .unwrap();
    drop(conn);
    assert!(export_library_game_pgn(&db, "hist-morphy-opera-1858").is_err());
}

#[test]
fn private_pdf_library_local_only_drm_block_bookmarks_notes_and_validated_links() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("library_pdf.sqlite");

    // 1. PDF com DRM (/Encrypt) é estritamente rejeitado (sem contorno!)
    let drm_bytes = b"%PDF-1.7\n1 0 obj << /Type /Catalog /Encrypt 5 0 R >> endobj\n%%EOF";
    let drm_res = import_private_pdf(
        &db,
        ImportPrivatePdfRequest {
            title: "Livro DRM".into(),
            author_label: "Autor".into(),
            edition: "".into(),
            file_name: "drm.pdf".into(),
            source_path: None,
            content_base64: Some(BASE64.encode(drm_bytes)),
        },
    );
    assert!(drm_res.is_err());
    assert!(drm_res.unwrap_err().contains("DRM"));

    // 2. PDF local válido sem DRM é salvo localmente com is_private = true e distribution_permission = private_local_only
    let clean_pdf =
        b"%PDF-1.4\n1 0 obj << /Type /Page >> endobj\n2 0 obj << /Type /Page >> endobj\n%%EOF";
    let imported = import_private_pdf(
        &db,
        ImportPrivatePdfRequest {
            title: "Apostila Pessoal de Finais".into(),
            author_label: "Estudo Próprio".into(),
            edition: "2026".into(),
            file_name: "apostila.pdf".into(),
            source_path: None,
            content_base64: Some(BASE64.encode(clean_pdf)),
        },
    )
    .unwrap();
    assert!(imported.is_private);
    assert_eq!(imported.distribution_permission, "private_local_only");
    assert_eq!(imported.page_count, Some(2));
    assert_eq!(list_private_pdfs(&db).unwrap().len(), 1);

    // Leitura local em Base64 para visualizador interno
    let read_back = read_private_pdf_base64(&db, &imported.id).unwrap();
    assert_eq!(BASE64.decode(read_back).unwrap(), clean_pdf);

    // Atualiza página, favoritos e notas pessoais
    let updated = update_private_pdf_state(
        &db,
        UpdatePrivatePdfStateRequest {
            pdf_id: imported.id.clone(),
            current_page: 2,
            bookmarks: vec![PrivatePdfBookmark {
                page: 2,
                label: "Posição de Lucena".into(),
            }],
            personal_notes: "Revisar construção da ponte.".into(),
        },
    )
    .unwrap();
    assert_eq!(updated.current_page, 2);
    assert_eq!(updated.bookmarks.len(), 1);

    // Associa FEN válido e PGN válido à página 2; rejeita FEN inválido!
    let with_fen = add_private_pdf_link(
        &db,
        AddPrivatePdfLinkRequest {
            pdf_id: imported.id.clone(),
            page_number: 2,
            link_kind: "fen".into(),
            title: "Lucena p.2".into(),
            content: "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1".into(),
        },
    )
    .unwrap();
    assert_eq!(with_fen.links.len(), 1);
    assert!(with_fen.links[0].validated);

    let bad_fen = add_private_pdf_link(
        &db,
        AddPrivatePdfLinkRequest {
            pdf_id: imported.id.clone(),
            page_number: 2,
            link_kind: "fen".into(),
            title: "FEN quebrado".into(),
            content: "8/8/8/8 w - - 0 1".into(),
        },
    );
    assert!(bad_fen.is_err());

    delete_private_pdf(&db, &imported.id).unwrap();
    assert!(list_private_pdfs(&db).unwrap().is_empty());
}

#[test]
fn notation_converter_descriptive_en_pt_figurines_and_human_review_approval() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("library_notation.sqlite");

    let conv = convert_chess_notation(
        &db,
        ConvertChessNotationRequest {
            raw_input: "1. P-K4 P-K4 2. Kt-KB3 Kt-QB3 3. B-B4 B-B4 {Abertura Italiana}".into(),
            source_notation_kind: "descriptive_english".into(),
            start_fen: None,
            pdf_id: None,
            page_number: None,
            persist: true,
        },
    )
    .unwrap();
    assert!(conv.id.is_some());
    assert_eq!(conv.moves_san, vec!["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5"]);
    assert!(conv.requires_human_review);
    assert!(!conv.human_reviewed);
    assert!(conv.pgn_preference_notice.contains("Prefira arquivos PGN"));

    // Revisão humana revalida e aprova
    let approved = approve_notation_conversion(
        &db,
        conv.id.unwrap(),
        "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5",
        "Conferido com edição original.",
    )
    .unwrap();
    assert!(approved.human_reviewed);
    assert!(!approved.requires_human_review);
    assert_eq!(approved.reviewer_notes, "Conferido com edição original.");
}

#[test]
fn editorial_pipeline_batch_pgn_manifest_and_strict_private_leak_blockers() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("library_editorial.sqlite");

    // Garante seed inicial
    let _ = search_library_overview(
        &db,
        LibrarySearchRequest {
            query: String::new(),
            kind_filter: String::new(),
            player_slug: String::new(),
            theme: String::new(),
            only_favorites: false,
        },
    )
    .unwrap();

    // 1. Bloqueia tentativa de incluir PDF privado na distribuição pública
    let blocked = import_editorial_pgn_batch(
        &db,
        EditorialManifestInput {
            package_id: "pkg-private-leak".into(),
            title: "Pacote Privado".into(),
            version: "1.0.0".into(),
            origin: "private_library_pdfs/livro.pdf".into(),
            author: "Usuário".into(),
            edition: "".into(),
            license: "Privado".into(),
            jurisdiction_note: "".into(),
            distribution_permission: "private_local_only".into(),
            target_collection_id: "col-bobby-fischer".into(),
            commentary_author: "".into(),
            pgn_batch: "".into(),
            contains_private_pdf: true,
            contains_protected_book_text: false,
        },
    );
    assert!(blocked.is_err());
    assert!(publish_editorial_package(&db, "pkg-private-leak").is_err());

    // 2. Importa lote autorizado (2 PGNs válidos + 1 PGN ilegal) -> valida, deduplica e publica
    let batch_pgn = r#"
[Event "Torneio de Viena"]
[Site "Viena AUT"]
[Date "1910.??.??"]
[White "Richard Reti"]
[Black "Savielly Tartakower"]
[Result "1-0"]
[ECO "B15"]

1. e4 c6 2. d4 d5 3. Nc3 dxe4 4. Nxe4 Nf6 5. Qd3 e5 6. dxe5 Qa5+ 7. Bd2 Qxe5 8. O-O-O Nxe4 9. Qd8+ Kxd8 10. Bg5+ Kc7 11. Bd8# 1-0

[Event "Partida Ilegal Teste"]
[White "Teste"]
[Black "Teste"]
[Result "*"]

1. e4 e5 2. Qh8# *
"#;

    let report = import_editorial_pgn_batch(
        &db,
        EditorialManifestInput {
            package_id: "pkg-classicos-lote-01".into(),
            title: "Miniaturas Clássicas Verificadas".into(),
            version: "1.0.0".into(),
            origin: "Acervo Histórico de Domínio Público".into(),
            author: "Equipe Editorial ChessForge (comentários originais)".into(),
            edition: "v1".into(),
            license: "Domínio público (movimentos) + Original ChessForge".into(),
            jurisdiction_note: "Partida histórica de 1910 em domínio público.".into(),
            distribution_permission: "public_with_attribution".into(),
            target_collection_id: "col-classics-extra".into(),
            commentary_author: "Equipe Editorial ChessForge (comentários originais)".into(),
            pgn_batch: batch_pgn.into(),
            contains_private_pdf: false,
            contains_protected_book_text: false,
        },
    )
    .unwrap();
    assert_eq!(report.games_parsed, 2);
    assert_eq!(report.games_validated, 1);
    assert_eq!(report.games_imported, 1);
    assert_eq!(report.games_rejected, 1);
    assert!(!report.package.content_sha256.is_empty());

    // Lote limpo sem rejeições atinge status 'validated' e pode ser publicado!
    let clean_report = import_editorial_pgn_batch(
        &db,
        EditorialManifestInput {
            package_id: "pkg-reti-1910".into(),
            title: "Réti vs Tartakower (1910)".into(),
            version: "1.0.0".into(),
            origin: "Acervo Histórico de Domínio Público".into(),
            author: "Equipe Editorial ChessForge (comentários originais)".into(),
            edition: "v1".into(),
            license: "Domínio público (movimentos) + Original ChessForge".into(),
            jurisdiction_note: "Partida histórica de 1910 em domínio público.".into(),
            distribution_permission: "public_with_attribution".into(),
            target_collection_id: "col-classics-extra".into(),
            commentary_author: "Equipe Editorial ChessForge (comentários originais)".into(),
            pgn_batch: "[Event \"Viena\"]\n[White \"Richard Reti\"]\n[Black \"Savielly Tartakower\"]\n[Date \"1910.??.??\"]\n[Result \"1-0\"]\n\n1. e4 c6 2. d4 d5 3. Nc3 dxe4 4. Nxe4 Nf6 5. Qd3 e5 6. dxe5 Qa5+ 7. Bd2 Qxe5 8. O-O-O Nxe4 9. Qd8+ Kxd8 10. Bg5+ Kc7 11. Bd8# 1-0".into(),
            contains_private_pdf: false,
            contains_protected_book_text: false,
        },
    )
    .unwrap();
    assert_eq!(clean_report.package.status, "validated");
    let pub_pkg = publish_editorial_package(&db, "pkg-reti-1910").unwrap();
    assert_eq!(pub_pkg.status, "published");
    assert!(list_editorial_packages(&db).unwrap().len() >= 2);
}
