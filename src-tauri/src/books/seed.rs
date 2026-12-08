use cozy_chess::{
    util::{parse_san_move, parse_uci_move},
    Board, Color,
};
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    persistence::db_error,
    AppResult,
};

use super::schema::{
    BookArrowSpec, BookCrossLink, BookMoveComment, BookPieceCallout, BookVariationLine,
    ExerciseEvaluationCriteria, PackExerciseInput, PackPositionInput, PackSectionInput,
    PackUnitInput, PortableBookPack, ALL_BOOK_CATEGORIES, ALL_BOOK_UNIT_TYPES,
    BOOK_PACK_FORMAT_VERSION,
};

pub const BOOKS_SEED_TS_MS: i64 = 1_796_300_000_000;
pub const CHESSFORGE_BOOKS_AUTHOR: &str = "Equipe Editorial ChessForge";

/// Computa o SHA-256 canônico de um pacote `PortableBookPack`.
pub fn compute_book_pack_sha256(pack: &PortableBookPack) -> String {
    let mut clone = pack.clone();
    clone.content_sha256.clear();
    let bytes = serde_json::to_vec(&clone).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub type ValidatedBookPosOutcome = (Board, String, Vec<String>, Vec<String>, String, String);

/// Valida uma posição de livro sem inventar metadados ausentes (roque, en passant, contadores, repetição).
/// Retorna `(board, side_to_move_str, mainline_uci, missing_fen_fields, validation_status, confidence_level)`.
pub fn validate_book_position_input(
    pos: &PackPositionInput,
) -> Result<ValidatedBookPosOutcome, String> {
    let fen_trimmed = pos.original_fen.trim();
    if fen_trimmed.split_whitespace().count() != 6 {
        return Err(format!(
            "Posição '{}' possui FEN incompleta ('{}'): informe os 6 campos canônicos e sinalize explicitamente campos não verificados na fonte.",
            pos.position_code, pos.original_fen
        ));
    }
    let board: Board = fen_trimmed.parse().map_err(|e| {
        format!(
            "Posição '{}' possui FEN ilegal em cozy-chess ('{}'): {e}",
            pos.position_code, pos.original_fen
        )
    })?;

    // Valida histórico de lances conhecido, se presente (sem inventar quando ausente!)
    if !pos.known_move_history_uci.trim().is_empty() {
        let mut hist_board = Board::default();
        for tok in pos.known_move_history_uci.split_whitespace() {
            let mv = parse_uci_move(&hist_board, tok).map_err(|_| {
                format!(
                    "Histórico UCI inválido ('{tok}') na posição '{}'.",
                    pos.position_code
                )
            })?;
            hist_board.try_play(mv).map_err(|_| {
                format!(
                    "Lance ilegal ('{tok}') no histórico de '{}'.",
                    pos.position_code
                )
            })?;
        }
    }

    let side_str = if board.side_to_move() == Color::White {
        "w".to_owned()
    } else {
        "b".to_owned()
    };

    // Replay da sequência principal SAN -> UCI
    let mut main_board = board.clone();
    let mut mainline_uci = Vec::with_capacity(pos.mainline_san.len());
    let mut boards_by_ply = Vec::with_capacity(pos.mainline_san.len() + 1);
    boards_by_ply.push(board.clone());

    for san in &pos.mainline_san {
        let mv = parse_san_move(&main_board, san.trim()).map_err(|_| {
            format!(
                "Lance SAN ilegal '{}' na linha principal da posição '{}'.",
                san, pos.position_code
            )
        })?;
        let uci = move_to_standard_uci(&main_board, mv);
        main_board.try_play(mv).map_err(|_| {
            format!(
                "Falha ao aplicar lance '{}' na posição '{}'.",
                san, pos.position_code
            )
        })?;
        mainline_uci.push(uci);
        boards_by_ply.push(main_board.clone());
    }

    // Valida variantes alternativas a partir de `anchor_ply`
    for var in &pos.variations {
        let anchor_idx = (var.anchor_ply.max(0) as usize).min(boards_by_ply.len() - 1);
        let mut var_board = boards_by_ply[anchor_idx].clone();
        for san in &var.moves_san {
            let mv = parse_san_move(&var_board, san.trim()).map_err(|_| {
                format!(
                    "Lance SAN ilegal '{}' na variante '{}' da posição '{}'.",
                    san, var.label, pos.position_code
                )
            })?;
            var_board.try_play(mv).map_err(|_| {
                format!(
                    "Falha ao reproduzir variante '{}' na posição '{}'.",
                    var.label, pos.position_code
                )
            })?;
        }
    }

    // Valida primeiro lance de solução e alternativas na posição inicial (quando houver)
    if let Some(first_sol) = pos.solution_uci.first() {
        let mut sol_b = board.clone();
        for (idx, uci_tok) in pos.solution_uci.iter().enumerate() {
            let mv = parse_uci_move(&sol_b, uci_tok.trim()).map_err(|_| {
                format!(
                    "Solução UCI inválida '{}' (passo {}) na posição '{}'.",
                    uci_tok,
                    idx + 1,
                    pos.position_code
                )
            })?;
            sol_b.try_play(mv).map_err(|_| {
                format!(
                    "Solução UCI ilegal '{}' na posição '{}' (primeiro lance '{}').",
                    uci_tok, pos.position_code, first_sol
                )
            })?;
        }
    }
    for alt_uci in &pos.alternatives_uci {
        let mv = parse_uci_move(&board, alt_uci.trim()).map_err(|_| {
            format!(
                "Alternativa UCI inválida '{}' na posição '{}'.",
                alt_uci, pos.position_code
            )
        })?;
        let mut b2 = board.clone();
        b2.try_play(mv).map_err(|_| {
            format!(
                "Alternativa UCI ilegal '{}' na posição '{}'.",
                alt_uci, pos.position_code
            )
        })?;
    }

    // Identifica metadados ausentes na fonte sem inventar informação
    let mut missing = Vec::new();
    if !pos.fen_has_explicit_castling {
        missing.push("castling_rights_not_stated_in_source".to_owned());
    }
    if !pos.fen_has_explicit_ep {
        missing.push("en_passant_not_stated_in_source".to_owned());
    }
    if !pos.fen_has_explicit_clocks {
        missing.push("move_counters_not_stated_in_source".to_owned());
    }
    if pos.known_move_history_uci.trim().is_empty()
        && fen_trimmed != "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
    {
        missing.push("repetition_history_unknown".to_owned());
    }

    let (status, confidence) = if !pos.fen_has_explicit_castling
        || !pos.fen_has_explicit_ep
        || !pos.fen_has_explicit_clocks
    {
        ("partial_metadata".to_owned(), "inferred_partial".to_owned())
    } else {
        ("verified".to_owned(), "exact".to_owned())
    };

    Ok((board, side_str, mainline_uci, missing, status, confidence))
}

/// Audita direitos autorais, atribuição honesta e legalidade enxadrística completa de um `PortableBookPack`.
pub fn audit_and_validate_book_pack(pack: &PortableBookPack) -> Result<(), String> {
    if pack.format_version != BOOK_PACK_FORMAT_VERSION {
        return Err(format!(
            "Formato de pacote de livro incompatível: '{}' (esperado '{}').",
            pack.format_version, BOOK_PACK_FORMAT_VERSION
        ));
    }
    if pack.book_id.trim().is_empty() || pack.title.trim().is_empty() || pack.slug.trim().is_empty()
    {
        return Err("Pacote de livro incompleto: informe bookId, slug e title.".into());
    }
    if !ALL_BOOK_CATEGORIES.contains(&pack.category.as_str()) {
        return Err(format!("Categoria de livro inválida: '{}'.", pack.category));
    }
    if pack.contains_private_pdf || pack.permission_level == "private_local_only" {
        return Err(
            "BLOQUEIO DE CONTEÚDO: PDFs pessoais privados ('private_local_only') não podem ser empacotados como pacotes distribuíveis."
                .into(),
        );
    }
    if pack.contains_unauthorized_protected_text
        || pack.permission_level == "restricted_no_redistribution"
    {
        return Err(
            "BLOQUEIO DE DIREITOS AUTORAIS: capítulos, traduções ou comentários protegidos sem autorização expressa não podem ser importados em pacotes públicos."
                .into(),
        );
    }

    for unit in &pack.units {
        if !ALL_BOOK_UNIT_TYPES.contains(&unit.unit_type.as_str()) {
            return Err(format!(
                "Tipo de unidade pedagógica inválido '{}' na unidade '{}'.",
                unit.unit_type, unit.unit_code
            ));
        }
        if !unit.author_commentary_authorized.trim().is_empty() && !pack.allow_author_quote {
            return Err(format!(
                "BLOQUEIO DE ATRIBUIÇÃO: a unidade '{}' contém citação do autor, mas o livro não possui 'allowAuthorQuote = true'.",
                unit.unit_code
            ));
        }
        if !unit.author_commentary_authorized.trim().is_empty()
            && unit.author_quote_source_page.trim().is_empty()
        {
            return Err(format!(
                "BLOQUEIO DE PROCEDÊNCIA: citação autorizada na unidade '{}' exige referência explícita à página original ('authorQuoteSourcePage').",
                unit.unit_code
            ));
        }
        if unit.positions.is_empty() {
            return Err(format!(
                "Unidade '{}' deve conter ao menos uma posição de estudo verificada.",
                unit.unit_code
            ));
        }
        for pos in &unit.positions {
            let (_board, _side, _uci, _missing, _status, _conf) =
                validate_book_position_input(pos)?;
            for mc in &pos.move_comments {
                if !mc.author_authorized.trim().is_empty() && !pack.allow_author_quote {
                    return Err(format!(
                        "BLOQUEIO DE ATRIBUIÇÃO: comentário no lance {} de '{}' usa camada do autor sem autorização.",
                        mc.ply, pos.position_code
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Constrói o pacote demonstrativo original `cf-book-pack-v1` (instalável/exportável entre Windows e Android).
pub fn build_demo_competitive_book_pack() -> PortableBookPack {
    let mut pack = PortableBookPack {
        format_version: BOOK_PACK_FORMAT_VERSION.to_owned(),
        package_id: "cf-book-pack-competitive-prep-v1".to_owned(),
        package_version: "1.0.0".to_owned(),
        book_id: "book-preparacao-competitiva-pack".to_owned(),
        slug: "caderno-competitivo-decisoes-relogio".to_owned(),
        title: "Caderno Competitivo: Cálculo, Relógio e Transições".to_owned(),
        subtitle: "Pacote Demonstrativo Original ChessForge (Blitz, Rápidas e Pensadas)".to_owned(),
        author_name: CHESSFORGE_BOOKS_AUTHOR.to_owned(),
        edition_label: "1ª Edição Digital Interativa ChessForge (2026)".to_owned(),
        publication_year: "2026".to_owned(),
        language: "pt-BR".to_owned(),
        description: "Livro interativo autoral demonstrativo no formato portável cf-book-pack-v1: decisões críticas sob pressão de tempo, cálculo disciplinado, simplificação favorável e exercícios inéditos de transferência.".to_owned(),
        category: "Preparação competitiva".to_owned(),
        recommended_level: "competitive".to_owned(),
        bibliographic_id: "CF-BOOK-2026-COMP-01".to_owned(),
        origin_label: "Produção Editorial Original ChessForge (Domínio Aberto com Atribuição)".to_owned(),
        permission_level: "public_with_attribution".to_owned(),
        license_label: "CC-BY-4.0 — Equipe Editorial ChessForge".to_owned(),
        allow_public_export: true,
        allow_author_quote: true,
        copyright_holder: CHESSFORGE_BOOKS_AUTHOR.to_owned(),
        jurisdiction_note: "Conteúdo 100% original produzido para o ChessForge; livre para uso offline no Windows e Android.".to_owned(),
        contains_private_pdf: false,
        contains_unauthorized_protected_text: false,
        sections: vec![
            PackSectionInput {
                id: "sec-comp-1".into(),
                section_number: "Cap. 1".into(),
                title: "Gestão de Risco e Cálculo Pragmático".into(),
                summary: "Como decidir entre complicação tática e simplificação técnica conforme o ritmo de jogo.".into(),
                printed_page_start: "1".into(),
                printed_page_end: "18".into(),
                sort_order: 1,
            },
        ],
        units: vec![
            PackUnitInput {
                id: "unit-comp-1".into(),
                section_id: "sec-comp-1".into(),
                unit_code: "COMP-1.1".into(),
                title: "Simplificação Cirúrgica para Final de Peões Ganho".into(),
                unit_type: "move_choice".into(),
                conceptual_explanation_original: "Em torneios rápidos e pensados, trocar peças quando você já possui oposição direta garantida elimina qualquer contrajogo do adversário.".into(),
                author_commentary_authorized: "Nota autoral ChessForge: calcule até a posição resultante de reis antes de trocar a última torre.".into(),
                author_quote_source_page: "Edição Digital ChessForge, p. 4".into(),
                engine_analysis_summary: "Stockfish UCI confirma vitória forçada após a troca em d8 seguida de oposição direta.".into(),
                concepts: vec!["simplificacao".into(), "oposicao".into(), "gestao_risco".into()],
                cross_links: vec![
                    BookCrossLink {
                        target_module: "tournaments".into(),
                        target_slug: "prep-checklist".into(),
                        relation_label: "Preparação para Campeonatos".into(),
                    },
                    BookCrossLink {
                        target_module: "endgames".into(),
                        target_slug: "kp-vs-k-opposition".into(),
                        relation_label: "Academia de Finais: Oposição".into(),
                    },
                ],
                sort_order: 1,
                estimated_minutes: 8,
                positions: vec![PackPositionInput {
                    id: "pos-comp-1".into(),
                    position_code: "D-COMP-1".into(),
                    title: "Troca Decisiva na 8ª Fileira".into(),
                    original_fen: "3r1k2/8/4KP2/8/8/8/8/3R4 w - - 0 1".into(),
                    fen_has_explicit_castling: true,
                    fen_has_explicit_ep: true,
                    fen_has_explicit_clocks: true,
                    known_move_history_uci: String::new(),
                    board_orientation: "white".into(),
                    mainline_san: vec!["Rxd8#".into()],
                    variations: vec![],
                    arrows: vec![BookArrowSpec {
                        from: "d1".into(),
                        to: "d8".into(),
                        label: "Mate imediato / liquidação".into(),
                    }],
                    highlights: vec!["d8".into(), "f6".into()],
                    piece_callouts: vec![BookPieceCallout {
                        square: "f6".into(),
                        piece_label: "Peão Branco em f6".into(),
                        role_note: "Corta as casas e7 e g7 do rei adversário.".into(),
                    }],
                    move_comments: vec![BookMoveComment {
                        ply: 1,
                        author_authorized: String::new(),
                        page_reference: "p. 4".into(),
                        chessforge_editorial: "1. Txd8# aproveita a rede criada pelo peão em f6 e pelo rei em e6.".into(),
                        engine_analysis: "Mate em 1 (#1).".into(),
                    }],
                    printed_page: "4".into(),
                    diagram_identifier: "Diag. 1.1".into(),
                    solution_uci: vec!["d1d8".into()],
                    alternatives_uci: vec!["f6f7".into()],
                    reuse_library_game_id: None,
                }],
                exercises: vec![
                    PackExerciseInput {
                        id: "ex-comp-1".into(),
                        position_id: "pos-comp-1".into(),
                        exercise_code: "EX-COMP-1".into(),
                        activity_type: "move_choice".into(),
                        prompt_text: "Brancas jogam e arrematam imediatamente aproveitando a rede do peão em f6.".into(),
                        evaluation_criteria: ExerciseEvaluationCriteria {
                            mode: "exact_or_alt_uci".into(),
                            hide_eval_during_attempt: true,
                            ..Default::default()
                        },
                        options: vec![],
                        expected_moves_uci: vec!["d1d8".into()],
                        accepted_alternatives_uci: vec![],
                        refutation_line_san: "1. Rxd8#".into(),
                        progressive_hints: vec![
                            "Observe quais casas da 7ª fileira já estão vigiadas pelo peão em f6 e pelo rei em e6.".into(),
                            "Verifique o xeque direto na 8ª fileira.".into(),
                        ],
                        solution_explanation_original: "1. Txd8# é xeque-mate imediato porque e7 e g7 estão controladas pelo peão de f6 e e8 está atacada pela torre.".into(),
                        is_unseen_transfer: false,
                        difficulty: 1350,
                        sort_order: 1,
                    },
                    PackExerciseInput {
                        id: "ex-comp-2-transfer".into(),
                        position_id: "pos-comp-1".into(),
                        exercise_code: "EX-COMP-TRANSFER".into(),
                        activity_type: "unseen_transfer_exercise".into(),
                        prompt_text: "Transferência sem dicas: confirme o lance de arremate direto na 8ª fileira.".into(),
                        evaluation_criteria: ExerciseEvaluationCriteria {
                            mode: "exact_or_alt_uci".into(),
                            disallow_hints: true,
                            hide_eval_during_attempt: true,
                            ..Default::default()
                        },
                        options: vec![],
                        expected_moves_uci: vec!["d1d8".into()],
                        accepted_alternatives_uci: vec![],
                        refutation_line_san: "1. Rxd8#".into(),
                        progressive_hints: vec![],
                        solution_explanation_original: "Domínio confirmado em exercício de transferência sem auxílio.".into(),
                        is_unseen_transfer: true,
                        difficulty: 1450,
                        sort_order: 2,
                    },
                ],
            },
        ],
        content_sha256: String::new(),
    };
    pack.content_sha256 = compute_book_pack_sha256(&pack);
    pack
}

/// Constrói o livro principal de Fundamentos cobrindo TODOS os 20 tipos pedagógicos obrigatórios!
pub fn build_foundations_20_units_pack() -> PortableBookPack {
    let u = |idx: i64,
             utype: &str,
             title: &str,
             expl: &str,
             quote: &str,
             qpage: &str,
             concept: &str,
             target_mod: &str,
             fen: &str,
             explicit_meta: bool,
             orientation: &str,
             mainline_san: Vec<&str>,
             variations: Vec<BookVariationLine>,
             arrows: Vec<BookArrowSpec>,
             highlights: Vec<&str>,
             callouts: Vec<BookPieceCallout>,
             sol_uci: Vec<&str>,
             alt_uci: Vec<&str>,
             reuse_game: Option<&str>,
             ex_type: &str,
             prompt: &str,
             criteria: ExerciseEvaluationCriteria,
             options: Vec<&str>,
             refutation: &str,
             hints: Vec<&str>,
             sol_expl: &str,
             unseen: bool|
     -> PackUnitInput {
        let uid = format!("unit-fund-{idx:02}");
        let pid = format!("pos-fund-{idx:02}");
        let eid = format!("ex-fund-{idx:02}");
        let first_san = mainline_san.first().copied().unwrap_or("");
        PackUnitInput {
            id: uid.clone(),
            section_id: if idx <= 7 {
                "sec-fund-1".into()
            } else if idx <= 14 {
                "sec-fund-2".into()
            } else {
                "sec-fund-3".into()
            },
            unit_code: format!("FUND-{idx:02}"),
            title: title.into(),
            unit_type: utype.into(),
            conceptual_explanation_original: expl.into(),
            author_commentary_authorized: quote.into(),
            author_quote_source_page: qpage.into(),
            engine_analysis_summary: format!(
                "Avaliação computacional Stockfish UCI separada da explicação editorial (foco: {concept})."
            ),
            concepts: vec![concept.into()],
            cross_links: vec![BookCrossLink {
                target_module: target_mod.into(),
                target_slug: concept.into(),
                relation_label: format!("Integrar com {target_mod}"),
            }],
            sort_order: idx,
            estimated_minutes: 7,
            positions: vec![PackPositionInput {
                id: pid.clone(),
                position_code: format!("D-FUND-{idx:02}"),
                title: title.into(),
                original_fen: fen.into(),
                fen_has_explicit_castling: explicit_meta,
                fen_has_explicit_ep: explicit_meta,
                fen_has_explicit_clocks: explicit_meta,
                known_move_history_uci: String::new(),
                board_orientation: orientation.into(),
                mainline_san: mainline_san.into_iter().map(String::from).collect(),
                variations,
                arrows,
                highlights: highlights.into_iter().map(String::from).collect(),
                piece_callouts: callouts,
                move_comments: if first_san.is_empty() {
                    vec![]
                } else {
                    vec![BookMoveComment {
                        ply: 1,
                        author_authorized: quote.into(),
                        page_reference: qpage.into(),
                        chessforge_editorial: format!(
                            "Comentário autoral ChessForge sobre {first_san}: aplica diretamente o conceito '{concept}'."
                        ),
                        engine_analysis: "Linha principal verificada legalmente via cozy-chess.".into(),
                    }]
                },
                printed_page: format!("{}", 10 + idx * 3),
                diagram_identifier: format!("Diag. {idx}"),
                solution_uci: sol_uci.into_iter().map(String::from).collect(),
                alternatives_uci: alt_uci.into_iter().map(String::from).collect(),
                reuse_library_game_id: reuse_game.map(String::from),
            }],
            exercises: vec![PackExerciseInput {
                id: eid,
                position_id: pid,
                exercise_code: format!("EX-FUND-{idx:02}"),
                activity_type: ex_type.into(),
                prompt_text: prompt.into(),
                evaluation_criteria: criteria,
                options: options.into_iter().map(String::from).collect(),
                expected_moves_uci: vec![], // preenchido a partir de sol_uci logo abaixo
                accepted_alternatives_uci: vec![],
                refutation_line_san: refutation.into(),
                progressive_hints: hints.into_iter().map(String::from).collect(),
                solution_explanation_original: sol_expl.into(),
                is_unseen_transfer: unseen,
                difficulty: 1200 + idx * 35,
                sort_order: 1,
            }],
        }
    };

    let mut units = vec![
        // 1. conceptual_intro
        u(
            1,
            "conceptual_intro",
            "1. Introdução Conceitual: Tempo, Centro e Segurança do Rei",
            "Antes de calcular variantes profundas, todo estudo literário começa pela harmonia entre desenvolvimento rápido, controle central e roque oportuno.",
            "\"First of all, study simple endings before complex openings.\" — Capablanca, Chess Fundamentals (1921, ed. original em domínio público).",
            "Ed. 1921, Cap. I, p. 3",
            "desenvolvimento_central",
            "openings",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            true,
            "white",
            vec!["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5", "O-O"],
            vec![],
            vec![BookArrowSpec { from: "e2".into(), to: "e4".into(), label: "Controle central".into() }],
            vec!["e4", "d4", "e5", "d5"],
            vec![BookPieceCallout { square: "e1".into(), piece_label: "Rei Branco".into(), role_note: "Deve colocar-se em segurança após desenvolver a ala do rei.".into() }],
            vec!["e2e4"],
            vec!["d2d4"],
            None,
            "comprehension_question",
            "Qual princípio explica estudar finais simples e coordenação de peças desde o início?",
            ExerciseEvaluationCriteria {
                mode: "choice".into(),
                expected_choice: "Compreender para onde as peças se dirigem na simplificação e coordenar rei e torres".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![
                "Decorar 25 lances de abertura sem entender planos de final",
                "Compreender para onde as peças se dirigem na simplificação e coordenar rei e torres",
                "Evitar trocas de peças em qualquer circunstância",
            ],
            "1. e4 e5 2. Nf3 Nc6",
            vec!["Pense na conexão entre o meio-jogo e o final resultante."],
            "Entender finais simples orienta quais trocas favorecem sua estrutura desde a abertura.",
            false,
        ),
        // 2. theoretical_explanation
        u(
            2,
            "theoretical_explanation",
            "2. Explicação Teórica: Oposição Direta e Casas-Chave",
            "Quando dois reis se enfrentam separados por uma casa na mesma coluna ou fileira, quem NÃO tem a vez possui a oposição e força o recuo adversário.",
            "\"The King becomes a fighting piece in the endgame.\" — Capablanca, Chess Fundamentals (1921).",
            "Ed. 1921, Cap. I, p. 11",
            "oposicao",
            "endgames",
            "4k3/8/4K3/4P3/8/8/8/8 b - - 0 1",
            false,
            "white",
            vec!["Kf8", "Kd7", "Kf7", "e6+", "Kf6", "e7"],
            vec![],
            vec![BookArrowSpec { from: "e6".into(), to: "d7".into(), label: "Flanqueamento".into() }],
            vec!["d7", "f7", "e8"],
            vec![BookPieceCallout { square: "e6".into(), piece_label: "Rei Ativo".into(), role_note: "Domina as casas à frente do peão passado.".into() }],
            vec!["e8f8"],
            vec!["e8d8"],
            None,
            "comprehension_question",
            "Na posição em que Brancas têm Rei em e6, Peão em e5 e Pretas têm Rei em e8 (vez das Pretas), por que as Brancas vencem?",
            ExerciseEvaluationCriteria {
                mode: "choice".into(),
                expected_choice: "Porque as Brancas detêm a oposição direta e flanqueiam para d7 ou f7 assim que o rei preto ceder".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![
                "Porque as Brancas dão xeque imediato com e5-e6+",
                "Porque as Brancas detêm a oposição direta e flanqueiam para d7 ou f7 assim que o rei preto ceder",
                "A posição é empate teórico inevitável",
            ],
            "1... Kf8 2. Kd7!",
            vec!["Observe quem precisa mover o rei primeiro e ceder espaço lateral."],
            "Com as Brancas detendo a oposição na 6ª fileira, 1... Rf8 permite 2. Rd7 (e 1... Rd8 permite 2. Rf7), controlando a casa de coroação e8.",
            false,
        ),
        // 3. position_showcase
        u(
            3,
            "position_showcase",
            "3. Demonstração de Posição: Posto Avançado em d5 vs. Bispo Mau",
            "Diagrama clássico de avaliação estática: compare o raio de ação do cavalo instalado em d5 com um bispo bloqueado pelos próprios peões.",
            "",
            "Diagrama Didático, p. 19",
            "posto_avancado",
            "middlegame",
            "r4rk1/pp2ppbp/2np2p1/3N4/2P1P3/6P1/PP3PBP/R4RK1 w - - 0 1",
            false, // Diagrama impresso sem roque/ep/contadores informados na fonte!
            "white",
            vec!["Rab1", "Rab8", "b4"],
            vec![],
            vec![BookArrowSpec { from: "d5".into(), to: "c7".into(), label: "Pressão no campo preto".into() }],
            vec!["d5", "d6"],
            vec![
                BookPieceCallout { square: "d5".into(), piece_label: "Cavalo em Posto Avançado".into(), role_note: "Inexpugnável por peões pretos e pressiona e7 e c7.".into() },
                BookPieceCallout { square: "d6".into(), piece_label: "Peão Atrasado".into(), role_note: "Fixa a fraqueza estrutural na coluna semiaberta.".into() },
            ],
            vec!["a1b1"],
            vec!["f1d1", "b2b4"],
            None,
            "move_choice",
            "Escolha um lance natural de preparação para expandir na ala da dama aproveitando o domínio central em d5.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Rab1",
            vec!["Prepare o avanço b2-b4 ou centralize as torres."],
            "1. Tab1 (ou 1. b4 / 1. Tfd1) mobiliza a maioria na ala da dama mantendo o cavalo soberano em d5.",
            false,
        ),
        // 4. step_by_step_demo
        u(
            4,
            "step_by_step_demo",
            "4. Demonstração Lance a Lance: A Construção da Ponte de Lucena",
            "Percorra lance a lance a técnica mais importante dos finais de torre: usar a própria torre na 4ª fileira como escudo contra xeques verticais.",
            "",
            "Cap. Finais de Torre, p. 24",
            "finais_torre_lucena",
            "endgames",
            "1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1",
            false,
            "white",
            vec!["Rc4", "Kd7", "Rd4+", "Ke7", "Kc7", "Rc2+", "Kb6", "Rb2+", "Kc6", "Rc2+", "Kb5", "Rb2+", "Rb4"],
            vec![],
            vec![BookArrowSpec { from: "c1".into(), to: "c4".into(), label: "Torre à 4ª fileira!".into() }],
            vec!["c4", "b4", "b7"],
            vec![BookPieceCallout { square: "c1".into(), piece_label: "Torre Construtora".into(), role_note: "Sobe à 4ª fileira para interceptar xeques em b4.".into() }],
            vec!["c1c4"],
            vec![],
            None,
            "move_choice",
            "Execute o primeiro lance preparatório clássico da Ponte de Lucena com a torre branca.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Rc4!",
            vec!["Para qual fileira a torre precisa subir a fim de cobrir futuros xeques na coluna b?"],
            "1. Tc4! prepara a interposição em b4 assim que o rei branco sair de b8 em zigue-zague.",
            false,
        ),
        // 5. full_game_analysis
        u(
            5,
            "full_game_analysis",
            "5. Análise de Partida Completa: Capablanca vs. Fonaroff (1918)",
            "Estudo integrado sem duplicação de banco: vincula diretamente a partida histórica verificada da ChessForge Library para examinar a abertura de linhas contra o centro.",
            "",
            "Partidas Ilustrativas, p. 31",
            "coordenacao_ataque",
            "library",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            true,
            "white",
            vec!["e4", "e5", "Nf3", "Nc6", "Bb5", "d6", "d4", "Bd7", "Nc3", "Nf6", "O-O", "Be7", "Re1", "exd4", "Nxd4", "Nxd4", "Qxd4", "Bxb5", "Nxb5", "O-O"],
            vec![],
            vec![BookArrowSpec { from: "f1".into(), to: "e1".into(), label: "Torre centralizada".into() }],
            vec!["d4", "e5"],
            vec![],
            vec!["e2e4"],
            vec!["d2d4"],
            Some("gm-capablanca-fonaroff-1918"),
            "comprehension_question",
            "Qual vantagem estratégica imediata Capablanca obtém após 7...exd4 8.Cxd4 na Defesa Steinitz?",
            ExerciseEvaluationCriteria {
                mode: "choice".into(),
                expected_choice: "Vantagem de espaço central e liberdade superior de manobra para dama e peças menores".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![
                "Ganho imediato de uma peça menor no lance 8",
                "Vantagem de espaço central e liberdade superior de manobra para dama e peças menores",
                "Ataque de peões com g2-g4 antes do roque",
            ],
            "8. Nxd4",
            vec!["Compare as colunas e diagonais abertas para as peças brancas vs. o bispo em e7."],
            "Ao ceder o centro com ...exd4, as Pretas ficam restringidas nas três primeiras fileiras enquanto a dama branca centraliza com ganho de espaço.",
            false,
        ),
        // 6. variation_exploration
        u(
            6,
            "variation_exploration",
            "6. Exploração de Variantes: Italiana vs. Defesa dos Dois Cavalos",
            "Compare a linha posicional 3...Bc5 (Giuoco Piano) com o contragolpe dinâmico 3...Cf6, testando subvariantes em exploração não destrutiva e salvando suas próprias linhas.",
            "",
            "Seção Aberturas Clássicas, p. 36",
            "aberturas_abertas",
            "openings",
            "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3",
            true,
            "black",
            vec!["Bc5", "c3", "Nf6", "d4", "exd4", "cxd4", "Bb4+"],
            vec![BookVariationLine {
                id: "var-two-knights".into(),
                label: "3...Cf6 (Defesa dos Dois Cavalos)".into(),
                anchor_ply: 0,
                moves_uci: vec!["g8f6".into(), "f3g5".into(), "d7d5".into(), "e4d5".into(), "c6a5".into()],
                moves_san: vec!["Nf6".into(), "Ng5".into(), "d5".into(), "exd5".into(), "Na5".into()],
                explanation_original: "Sacrifica um peão pelo desenvolvimento acelerado e iniciativa contra o bispo de c4.".into(),
            }],
            vec![
                BookArrowSpec { from: "f8".into(), to: "c5".into(), label: "Giuoco Piano".into() },
                BookArrowSpec { from: "g8".into(), to: "f6".into(), label: "Dois Cavalos".into() },
            ],
            vec!["c5", "f6", "f7"],
            vec![],
            vec!["f8c5"],
            vec!["g8f6"],
            None,
            "move_choice",
            "Jogue uma das duas respostas clássicas principais das Pretas contra 3.Bc4.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "3... Bc5 / 3... Nf6",
            vec!["Desenvolva o bispo para a diagonal ativa a7-g1 ou ataque e4 com o cavalo."],
            "3...Bc5 e 3...Cf6 são os dois pilares clássicos: desenvolvimento simétrico sólido ou luta imediata pelo peão central e4.",
            false,
        ),
        // 7. pattern_recognition
        u(
            7,
            "pattern_recognition",
            "7. Reconhecimento de Padrões: Rede de Mate Sufocado",
            "Reconheça instantaneamente a geometria do rei bloqueado pelas próprias peças e aponte a casa fatal do salto do cavalo.",
            "",
            "Caderno de Padrões, p. 42",
            "mate_sufocado",
            "tactics",
            "6rk/6pp/7N/8/8/8/5Q2/6K1 w - - 0 1",
            false,
            "white",
            vec!["Nf7#"],
            vec![],
            vec![BookArrowSpec { from: "h6".into(), to: "f7".into(), label: "Mate sufocado".into() }],
            vec!["f7", "h8"],
            vec![BookPieceCallout { square: "h8".into(), piece_label: "Rei Encurralado".into(), role_note: "Sem casas de fuga devido a Tg8, g7 e h7.".into() }],
            vec!["h6f7"],
            vec![],
            None,
            "pattern_recognition",
            "Identifique a casa crítica do padrão de mate sufocado e execute o lance no tabuleiro.",
            ExerciseEvaluationCriteria {
                mode: "pattern_square_and_move".into(),
                target_square: "f7".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Nf7#",
            vec!["Repare que g8, g7 e h7 estão bloqueadas pelas próprias peças pretas."],
            "1. Cf7# aplica o padrão clássico de mate sufocado: o cavalo ataca h8 sem poder ser capturado.",
            false,
        ),
        // 8. move_choice
        u(
            8,
            "move_choice",
            "8. Escolha de Lance: Garfo Real na Sétima Fileira",
            "Encontre o lance tático direto que explora a falta de coordenação entre o rei em g8 e a torre desprotegida em c8.",
            "",
            "Tática Essencial, p. 46",
            "garfo",
            "tactics",
            "2r3k1/5ppp/8/3N4/8/8/5PPP/3R2K1 w - - 0 1",
            false,
            "white",
            vec!["Ne7+", "Kf8", "Nxc8"],
            vec![],
            vec![BookArrowSpec { from: "d5".into(), to: "e7".into(), label: "Garfo em g8 e c8".into() }],
            vec!["e7", "g8", "c8"],
            vec![],
            vec!["d5e7"],
            vec![],
            None,
            "move_choice",
            "Brancas jogam e ganham material decisivo com ataque duplo.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Ne7+ Kf8 2. Nxc8",
            vec!["Procure uma casa da qual o cavalo ataque simultaneamente o rei e a torre em c8."],
            "1. Ce7+ força o movimento do rei preto e captura a torre inteira em c8.",
            false,
        ),
        // 9. plan_choice
        u(
            9,
            "plan_choice",
            "9. Escolha de Plano: Ataque da Minoria na Estrutura Carlsbad",
            "Em posições estratégicas sem tática imediata, você deve selecionar o plano de longo prazo correto e o lance que o inicia.",
            "",
            "Estruturas Clássicas, p. 52",
            "ataque_minoria_carlsbad",
            "middlegame",
            "r1bq1rk1/pp1nbppp/2p2n2/3p4/3P4/2NBPN2/PP3PPP/R1BQ1RK1 w - - 0 9",
            true,
            "white",
            vec!["b4", "a6", "Rb1"],
            vec![],
            vec![BookArrowSpec { from: "b2".into(), to: "b4".into(), label: "Início do ataque da minoria".into() }],
            vec!["b4", "b5", "c6"],
            vec![BookPieceCallout { square: "c6".into(), piece_label: "Base da Cadeia Preta".into(), role_note: "Alvo estrutural da ruptura b4-b5.".into() }],
            vec!["b2b4"],
            vec!["a1b1"],
            None,
            "plan_choice",
            "Selecione o plano clássico das Brancas nesta estrutura Carlsbad e execute um lance inicial coerente (b4 ou Tb1).",
            ExerciseEvaluationCriteria {
                mode: "plan_and_move".into(),
                expected_choice: "Avançar a minoria a2-b2 (Tb1 e b4-b5) para criar peão atrasado ou isolado em c6".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![
                "Lançar g2-g4 imediatamente enfraquecendo o próprio roque",
                "Avançar a minoria a2-b2 (Tb1 e b4-b5) para criar peão atrasado ou isolado em c6",
                "Trocar o bispo de d3 por f6 sem preparação",
            ],
            "9. b4 / 9. Rb1",
            vec!["Observe a maioria de 3 contra 2 das Pretas na ala da dama e onde reside a base c6."],
            "O ataque da minoria (Tb1 seguido de b4-b5) força uma debilidade crônica em c6 ou d5.",
            false,
        ),
        // 10. threat_identification
        u(
            10,
            "threat_identification",
            "10. Identificação de Ameaças: Vigilância da Primeira Fileira",
            "Antes de executar seu próprio plano, pergunte sempre: 'Se meu adversário jogasse agora, qual seria a ameaça concreta?'",
            "",
            "Profilaxia Tática, p. 58",
            "profilaxia_ameacas",
            "tactics",
            "6k1/5ppp/8/8/8/2q5/5PPP/3R2K1 w - - 0 1",
            false,
            "white",
            vec!["h3"],
            vec![],
            vec![BookArrowSpec { from: "c3".into(), to: "e1".into(), label: "Ameaça adversária!".into() }],
            vec!["e1", "g1"],
            vec![],
            vec!["h2h3"],
            vec!["g2g3", "f2f3", "d1f1", "g1f1"],
            None,
            "threat_identification",
            "Identifique a ameaça direta das Pretas (em notação UCI ou SAN do lance adversário ameaçado, ex.: Qe1# / c3e1) e jogue um lance defensivo legal para as Brancas!",
            ExerciseEvaluationCriteria {
                mode: "threat_and_defense".into(),
                expected_choice: "c3e1".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![
                "c3e1 (Qe1# — mate na primeira fileira)",
                "c3c2 (ataque ao peão f2)",
                "g8h8 (profilaxia do rei preto)",
            ],
            "Ameaça: ...Qe1#; Defesa: 1. h3 (ar para o rei)",
            vec!["Olhe para a falta de casa de respiro do rei branco em g1 e a diagonal/coluna de Dc3."],
            "As Pretas ameaçam ...De1+ seguido de mate na 1ª fileira; abrir um respiro com 1. h3 ou 1. Rf1 neutraliza o golpe.",
            false,
        ),
        // 11. blind_calculation
        u(
            11,
            "blind_calculation",
            "11. Cálculo sem Movimentar Peças: Sacrifício de Desvio na Oitava",
            "Com o tabuleiro estático (movimentação bloqueada durante o cálculo), visualize a sequência forçada completa de 3 meios-lances até o mate.",
            "",
            "Laboratório de Visualização, p. 63",
            "calculo_forçado",
            "middlegame",
            "r5k1/5ppp/8/8/8/8/4QPPP/4R1K1 w - - 0 1",
            false,
            "white",
            vec!["Qe8+", "Rxe8", "Rxe8#"],
            vec![],
            vec![],
            vec!["e8"],
            vec![],
            vec!["e2e8", "a8e8", "e1e8"],
            vec![],
            None,
            "blind_calculation",
            "Sem mover as peças no tabuleiro, digite a variante completa de 3 meios-lances (SAN ou UCI, ex.: Qe8+ Rxe8 Rxe8#) que força o mate.",
            ExerciseEvaluationCriteria {
                mode: "blind_line".into(),
                min_line_plies: 3,
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Qe8+ Rxe8 2. Rxe8#",
            vec![
                "Visualize a bateria Dama + Torre na coluna aberta e.",
                "Se 1. De8+, qual é a única resposta legal das Pretas?",
            ],
            "1. De8+! força 1...Txe8 e 2. Txe8# conclui o mate no corredor.",
            false,
        ),
        // 12. positional_evaluation
        u(
            12,
            "positional_evaluation",
            "12. Avaliação Posicional: Torre Ativa na Sétima vs. Rei Cortado",
            "Avalie objetivamente quem está melhor, identifique o fator posicional dominante e indique uma continuação construtiva.",
            "",
            "Avaliação de Finais de Torres, p. 68",
            "torre_na_setima",
            "middlegame",
            "6k1/1R3ppp/4p3/8/8/4P3/5PPP/6K1 w - - 0 1",
            false,
            "white",
            vec!["g4", "g5", "Kg2"],
            vec![],
            vec![BookArrowSpec { from: "b7".into(), to: "f7".into(), label: "Corte na 7ª fileira".into() }],
            vec!["b7", "g8"],
            vec![BookPieceCallout { square: "b7".into(), piece_label: "Torre na 7ª".into(), role_note: "Prende o rei preto na 8ª fileira e pressiona f7.".into() }],
            vec!["g2g4"],
            vec!["g1f1", "h2h3", "h2h4", "g2g3"],
            None,
            "positional_evaluation",
            "Avalie a posição e indique um lance útil para melhorar o rei ou ganhar espaço na ala do rei.",
            ExerciseEvaluationCriteria {
                mode: "verdict_and_move".into(),
                expected_verdict: "white_better".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![
                "white_better — Brancas têm clara vantagem pela torre dominante na 7ª cortando o rei preto",
                "equal — Igualdade morta imediata",
                "black_better — Pretas vencem pelo peão central em e6",
            ],
            "1. g4 / 1. Kf1 (Brancas claramente melhores)",
            vec!["Compare a atividade da torre em b7 com o confinamento do rei em g8."],
            "A torre absoluta na 7ª fileira confina o rei preto à 8ª fileira, permitindo às Brancas centralizar o rei e expandir sem risco.",
            false,
        ),
        // 13. engine_practice
        u(
            13,
            "engine_practice",
            "13. Prática contra Engine: Restrição Metódica com Dama e Rei",
            "Pratique a restrição técnica contra resistência defensiva iniciando o confinamento do rei adversário sem afogá-lo.",
            "",
            "Finais Elementares, p. 74",
            "mates_elementares",
            "endgames",
            "8/8/8/4k3/8/8/3QK3/8 w - - 0 1",
            false,
            "white",
            vec!["Qe3+", "Kd5", "Kd3"],
            vec![],
            vec![BookArrowSpec { from: "d2".into(), to: "e3".into(), label: "Restringe o rei".into() }],
            vec!["e3", "d3"],
            vec![],
            vec!["d2e3"],
            vec!["e2f3", "e2d3", "d2d3", "d2b4", "d2g5"],
            None,
            "engine_practice",
            "Inicie a conversão técnica contra a engine reduzindo a caixa do rei preto com lance seguro.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Qe3+ Kd5 2. Kd3",
            vec!["Aproxime dama ou rei a salto de cavalo reduzindo as casas centrais do rei em e5."],
            "1. De3+ (ou 1. Rd3 / 1. Rf3) reduz imediatamente o espaço vital do rei preto e coopera com o próprio rei.",
            false,
        ),
        // 14. winning_endgame_conversion
        u(
            14,
            "winning_endgame_conversion",
            "14. Conversão de Final Ganho: Rei na Sexta Fileira à Frente do Peão",
            "Converta a vantagem decisiva em final de peões sem permitir que o defensor retome a oposição nem provoque afogamento.",
            "",
            "Conversão Técnica, p. 79",
            "conversao_finais_peoes",
            "endgames",
            "3k4/8/5K2/4P3/8/8/8/8 w - - 0 1",
            false,
            "white",
            vec!["Kf7", "Kd7", "e6+", "Kd8", "e7+"],
            vec![],
            vec![BookArrowSpec { from: "f6".into(), to: "f7".into(), label: "Domina e8/e7".into() }],
            vec!["f7", "e8"],
            vec![],
            vec!["f6f7"],
            vec!["e5e6"],
            None,
            "winning_endgame_conversion",
            "Converta este final ganho escolhendo um lance que garanta a coroação forçada do peão e.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Kf7! (ou 1. e6 Ke8 2. e7 Kd7 3. Kf7)",
            vec!["Controle a casa de promoção e8 com o rei ou avance mantendo a casa f7 disponível."],
            "1. Rf7! controla e7 e e8 de uma só vez, assegurando a promoção limpa do peão sem afogamento.",
            false,
        ),
        // 15. drawn_endgame_defense
        u(
            15,
            "drawn_endgame_defense",
            "15. Defesa de Final Empatado: O Corte de Philidor na Terceira Fileira",
            "Salve um meio-ponto crucial impedindo que o rei atacante cruze para a sexta fileira.",
            "",
            "Defesa Técnica em Finais, p. 84",
            "defesa_philidor",
            "endgames",
            "4k3/R7/8/4K3/4P3/8/8/1r6 b - - 0 1",
            false,
            "black",
            vec!["Rb6", "Kf5", "Rc6", "e5", "Rc1"],
            vec![],
            vec![BookArrowSpec { from: "b1".into(), to: "b6".into(), label: "Barreira na 6ª fileira!".into() }],
            vec!["b6", "d6", "f6"],
            vec![BookPieceCallout { square: "b6".into(), piece_label: "Casa da Barreira Philidor".into(), role_note: "Corta o rei branco ao longo de toda a 6ª fileira.".into() }],
            vec!["b1b6"],
            vec![],
            None,
            "drawn_endgame_defense",
            "Pretas jogam e asseguram o empate teórico pela técnica clássica de Philidor.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1... Rb6! (seguido de ...Rb1 caso as Brancas avancem e4-e5)",
            vec!["Qual fileira o rei branco em e5 deseja invadir? Coloque sua torre vigiando essa fileira!"],
            "1... Tb6! estabelece a defesa de Philidor: o rei branco não entra na 6ª fileira sem avançar e4-e5, momento em que a torre volta a b1 dando xeques perpétuos pela retaguarda.",
            false,
        ),
        // 16. unsound_sacrifice_detection
        u(
            16,
            "unsound_sacrifice_detection",
            "16. Identificação de Sacrifício Incorreto: Refutando Bxf7+ Precipitado",
            "Nem todo golpe em f7 ou h7 funciona: avalie friamente a ausência de peças atacantes de apoio e capture o material com segurança.",
            "",
            "Crítica de Sacrifícios, p. 90",
            "refutacao_sacrificio",
            "tactics",
            "r1bq1rk1/pppp1Bpp/2n2n2/4p3/4P3/5N2/PPPP1PPP/RNBQ1RK1 b - - 0 5",
            true,
            "black",
            vec!["Rxf7", "Ng5", "Rf8"],
            vec![],
            vec![BookArrowSpec { from: "f8".into(), to: "f7".into(), label: "Refutação simples".into() }],
            vec!["f7", "f6"],
            vec![BookPieceCallout { square: "f6".into(), piece_label: "Cavalo Defensor".into(), role_note: "Controla d5, e4, g4 e h5, anulando qualquer sequência imediata.".into() }],
            vec!["f8f7"],
            vec!["g8h8"],
            None,
            "unsound_sacrifice_detection",
            "As Brancas acabaram de sacrificar Bxf7+ sem peças desenvolvidas na ala da dama. Classifique o sacrifício e execute a refutação correta no tabuleiro!",
            ExerciseEvaluationCriteria {
                mode: "unsound_verdict_and_refutation".into(),
                expected_verdict: "unsound".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![
                "unsound — Sacrifício incorreto: as Pretas capturam em f7 mantendo peça a mais e rei seguro",
                "sound — Sacrifício vencedor para as Brancas",
            ],
            "5... Rxf7! 6. Ng5 Rf8 (Pretas com peça limpa de vantagem)",
            vec!["Verifique se há dama ou cavalo branco capaz de dar xeque útil após 5...Txf7."],
            "O sacrifício Bxf7+ é objetivamente incorreto: após 5...Txf7! 6. Cg5 Tf8, a torre recua protegida e as Pretas ficam com um bispo inteiro a mais.",
            false,
        ),
        // 17. guess_master_move
        u(
            17,
            "guess_master_move",
            "17. Adivinhe o Lance do Mestre: Ruptura Central de Morphy",
            "Modo Xadrez Solitário: coloque-se no lugar do mestre na posição crítica e escolha o lance mais enérgico.",
            "",
            "Xadrez Solitário Clássico, p. 96",
            "iniciativa_abertura_linhas",
            "library",
            "rnbqkbnr/ppp2ppp/3p4/4p3/3PP3/5N2/PPP2PPP/RNBQKB1R w KQkq - 0 4",
            true,
            "white",
            vec!["Bc4", "exd4", "Nxd4"],
            vec![],
            vec![BookArrowSpec { from: "f1".into(), to: "c4".into(), label: "Desenvolvimento com mira em f7".into() }],
            vec!["c4", "d4"],
            vec![],
            vec!["f1c4"],
            vec!["b1c3", "d4e5"],
            Some("gm-morphy-opera-1858"),
            "guess_master_move",
            "Adivinhe o lance jogado por Paul Morphy na Partida da Ópera (Paris, 1858) no lance 4 das Brancas!",
            ExerciseEvaluationCriteria {
                mode: "guess_master".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "4. Bc4! (Morphy — desenvolvimento ativo mirando f7)",
            vec!["Morphy priorizou desenvolver o bispo da ala do rei para a diagonal mais ativa antes de definir d4."],
            "Morphy jogou 4. Bc4! acelerando o roque e mirando f7 (4. Cc3 e 4. dxe5 também são alternativas sãs na Defesa Philidor).",
            false,
        ),
        // 18. content_review
        u(
            18,
            "content_review",
            "18. Revisão de Conteúdo: Síntese Ativa de Defesa de Torre",
            "Consolide para a memória de longo prazo FSRS-5 a barreira defensiva na sexta fileira.",
            "",
            "Síntese de Revisão, p. 102",
            "defesa_philidor",
            "endgames",
            "3k4/R7/8/3K4/3P4/8/8/2r5 b - - 0 1",
            false,
            "black",
            vec!["Rc6"],
            vec![],
            vec![],
            vec!["c6"],
            vec![],
            vec!["c1c6"],
            vec![],
            None,
            "content_review",
            "Revisão ativa: erga a barreira de Philidor na 6ª fileira contra o peão d4 e rei d5.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1... Rc6!",
            vec!["Aplique o mesmo princípio da unidade 15 agora deslocado uma coluna à esquerda."],
            "1... Tc6! impede 2. Rc6/Re6 e mantém o empate teórico de Philidor.",
            false,
        ),
        // 19. mastery_assessment
        u(
            19,
            "mastery_assessment",
            "19. Avaliação de Domínio: Arremate Exato de Torre e Rei",
            "Exame prático com dicas desativadas e avaliação oculta para verificar precisão técnica.",
            "",
            "Exame do Capítulo, p. 108",
            "mates_elementares",
            "endgames",
            "3k4/R7/3K4/8/8/8/8/8 w - - 0 1",
            false,
            "white",
            vec!["Ra8#"],
            vec![],
            vec![],
            vec!["a8", "d8"],
            vec![],
            vec!["a7a8"],
            vec![],
            None,
            "mastery_assessment",
            "Avaliação de Domínio (sem dicas): dê o xeque-mate em 1 lance com a torre.",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                disallow_hints: true,
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Ra8#",
            vec![],
            "1. Ta8# utiliza a oposição do rei branco em d6 para aplicar mate na 8ª fileira.",
            false,
        ),
        // 20. unseen_transfer_exercise
        u(
            20,
            "unseen_transfer_exercise",
            "20. Transferência de Conhecimento (Inédita): Ponte de Lucena no Flanco do Rei",
            "Posição inédita espelhada jamais exibida na leitura anterior: demonstre domínio real construindo o escudo na 4ª fileira sob xeque!",
            "",
            "Prova de Transferência, p. 112",
            "finais_torre_lucena",
            "endgames",
            "8/3k2P1/8/6K1/4R3/8/6r1/8 w - - 0 1",
            false,
            "white",
            vec!["Rg4", "Rxg4+", "Kxg4", "Ke7", "Kg5", "Kf7", "Kh6", "Kg8", "Kg6"],
            vec![],
            vec![],
            vec!["g4", "g7"],
            vec![],
            vec!["e4g4"],
            vec![],
            None,
            "unseen_transfer_exercise",
            "Exercício Inédito de Transferência (sem dicas): seu rei em g5 está em xeque pela torre preta em g2. Erga a Ponte de Lucena para forçar a promoção de g7!",
            ExerciseEvaluationCriteria {
                mode: "exact_or_alt_uci".into(),
                disallow_hints: true,
                hide_eval_during_attempt: true,
                ..Default::default()
            },
            vec![],
            "1. Rg4! Rxg4+ 2. Kxg4 (promovendo g8=Q)",
            vec![],
            "1. Tg4! intercepta o xeque exatamente na 4ª fileira protegida pelo rei em g5, transferindo o princípio da Ponte de Lucena para uma geometria inédita!",
            true,
        ),
    ];

    // Preenche `expected_moves_uci` e `accepted_alternatives_uci` a partir das posições correspondentes
    for unit in &mut units {
        let sol = unit.positions[0].solution_uci.clone();
        let alt = unit.positions[0].alternatives_uci.clone();
        for ex in &mut unit.exercises {
            ex.expected_moves_uci = sol.clone();
            ex.accepted_alternatives_uci = alt.clone();
        }
    }

    let mut pack = PortableBookPack {
        format_version: BOOK_PACK_FORMAT_VERSION.to_owned(),
        package_id: "cf-book-pack-fundamentos-vivos-v1".to_owned(),
        package_version: "1.0.0".to_owned(),
        book_id: "book-fundamentos-vivos".to_owned(),
        slug: "fundamentos-vivos-xadrez-classico".to_owned(),
        title: "Fundamentos Vivos do Xadrez Clássico".to_owned(),
        subtitle: "Curso Interativo Completo ChessForge & Edição Histórica 1921".to_owned(),
        author_name: "José Raúl Capablanca (ed. 1921 domínio público) · Curso Interativo Equipe Editorial ChessForge".to_owned(),
        edition_label: "Edição Original 1921 (Gutenberg #33870) + Adaptação Pedagógica Original pt-BR ChessForge".to_owned(),
        publication_year: "1921 / 2026".to_owned(),
        language: "pt-BR".to_owned(),
        description: "Jornada interativa completa pelos fundamentos atemporais do xadrez: 20 unidades cobrindo todos os tipos pedagógicos (demonstração, padrões, escolha de lance/plano, ameaças, cálculo sem mover peças, avaliação, engine, conversão/defesa de finais, crítica de sacrifícios, adivinhe o lance e transferência inédita).".to_owned(),
        category: "Fundamentos".to_owned(),
        recommended_level: "basic".to_owned(),
        bibliographic_id: "PG-33870 / CF-BOOK-FUND-01".to_owned(),
        origin_label: "Project Gutenberg #33870 (Domínio Público 1921) + Explicações Originais ChessForge".to_owned(),
        permission_level: "public_with_attribution".to_owned(),
        license_label: "Domínio Público (obra original 1921) + Original ChessForge (curso pt-BR)".to_owned(),
        allow_public_export: true,
        allow_author_quote: true,
        copyright_holder: "Domínio Público (Capablanca fal. 1942 > 70 anos) / Equipe Editorial ChessForge".to_owned(),
        jurisdiction_note: "Edição original inglesa de 1921 em domínio público nos EUA, Brasil e UE (autor falecido em 1942). Explicações em pt-BR são 100% autorais do ChessForge (nunca copiadas de traduções comerciais).".to_owned(),
        contains_private_pdf: false,
        contains_unauthorized_protected_text: false,
        sections: vec![
            PackSectionInput {
                id: "sec-fund-1".into(),
                section_number: "Parte I".into(),
                title: "Princípios Fundamentais, Padrões e Demonstrações".into(),
                summary: "Unidades 1 a 7: conceitos iniciais, oposição, postos avançados, Lucena, partida modelo e variantes.".into(),
                printed_page_start: "1".into(),
                printed_page_end: "44".into(),
                sort_order: 1,
            },
            PackSectionInput {
                id: "sec-fund-2".into(),
                section_number: "Parte II".into(),
                title: "Decisão Prática, Planos, Ameaças e Cálculo Deliberado".into(),
                summary: "Unidades 8 a 14: garfos, Carlsbad, profilaxia, visualização sem mover peças, avaliação e conversão.".into(),
                printed_page_start: "45".into(),
                printed_page_end: "82".into(),
                sort_order: 2,
            },
            PackSectionInput {
                id: "sec-fund-3".into(),
                section_number: "Parte III".into(),
                title: "Defesa Técnica, Crítica de Sacrifícios, Mestre e Domínio".into(),
                summary: "Unidades 15 a 20: Philidor, refutação de sacrifícios incorretos, adivinhe o lance e transferência inédita.".into(),
                printed_page_start: "83".into(),
                printed_page_end: "115".into(),
                sort_order: 3,
            },
        ],
        units,
        content_sha256: String::new(),
    };
    pack.content_sha256 = compute_book_pack_sha256(&pack);
    pack
}

/// Constrói um livro temático focado para completar as demais categorias da estante `Livros`.
#[allow(clippy::too_many_arguments)]
fn make_category_book_pack(
    book_id: &str,
    slug: &str,
    title: &str,
    category: &str,
    level: &str,
    bib_id: &str,
    description: &str,
    concept: &str,
    target_academy: &str,
    fen: &str,
    orientation: &str,
    mainline_san: Vec<&str>,
    sol_uci: &str,
    prompt: &str,
    sol_expl: &str,
) -> PortableBookPack {
    let sec_id = format!("sec-{slug}");
    let u1_id = format!("unit-{slug}-1");
    let p1_id = format!("pos-{slug}-1");
    let e1_id = format!("ex-{slug}-1");
    let e2_id = format!("ex-{slug}-transfer");
    let mut pack = PortableBookPack {
        format_version: BOOK_PACK_FORMAT_VERSION.to_owned(),
        package_id: format!("cf-book-pack-{slug}-v1"),
        package_version: "1.0.0".to_owned(),
        book_id: book_id.to_owned(),
        slug: slug.to_owned(),
        title: title.to_owned(),
        subtitle: format!("Caderno Interativo ChessForge — {category}"),
        author_name: CHESSFORGE_BOOKS_AUTHOR.to_owned(),
        edition_label: "Edição Interativa Local-First (2026)".to_owned(),
        publication_year: "2026".to_owned(),
        language: "pt-BR".to_owned(),
        description: description.to_owned(),
        category: category.to_owned(),
        recommended_level: level.to_owned(),
        bibliographic_id: bib_id.to_owned(),
        origin_label: "Currículo Literário Original ChessForge".to_owned(),
        permission_level: "public_with_attribution".to_owned(),
        license_label: "CC-BY-4.0 — Equipe Editorial ChessForge".to_owned(),
        allow_public_export: true,
        allow_author_quote: true,
        copyright_holder: CHESSFORGE_BOOKS_AUTHOR.to_owned(),
        jurisdiction_note:
            "Material didático 100% autoral produzido em português brasileiro para o ChessForge."
                .to_owned(),
        contains_private_pdf: false,
        contains_unauthorized_protected_text: false,
        sections: vec![PackSectionInput {
            id: sec_id.clone(),
            section_number: "Cap. 1".into(),
            title: format!("Núcleo Prático de {category}"),
            summary: description.into(),
            printed_page_start: "1".into(),
            printed_page_end: "24".into(),
            sort_order: 1,
        }],
        units: vec![PackUnitInput {
            id: u1_id,
            section_id: sec_id,
            unit_code: "CAP-1.1".into(),
            title: format!("Estudo Essencial: {title}"),
            unit_type: "move_choice".into(),
            conceptual_explanation_original: description.into(),
            author_commentary_authorized: String::new(),
            author_quote_source_page: String::new(),
            engine_analysis_summary:
                "Verificado via motor de regras cozy-chess e integrado ao FSRS-5.".into(),
            concepts: vec![concept.into()],
            cross_links: vec![BookCrossLink {
                target_module: target_academy.into(),
                target_slug: concept.into(),
                relation_label: format!("Abrir módulo {target_academy}"),
            }],
            sort_order: 1,
            estimated_minutes: 8,
            positions: vec![PackPositionInput {
                id: p1_id.clone(),
                position_code: "DIAG-1".into(),
                title: title.into(),
                original_fen: fen.into(),
                fen_has_explicit_castling: true,
                fen_has_explicit_ep: true,
                fen_has_explicit_clocks: true,
                known_move_history_uci: String::new(),
                board_orientation: orientation.into(),
                mainline_san: mainline_san.into_iter().map(String::from).collect(),
                variations: vec![],
                arrows: vec![],
                highlights: vec![],
                piece_callouts: vec![],
                move_comments: vec![],
                printed_page: "5".into(),
                diagram_identifier: "Diag. 1".into(),
                solution_uci: vec![sol_uci.into()],
                alternatives_uci: vec![],
                reuse_library_game_id: None,
            }],
            exercises: vec![
                PackExerciseInput {
                    id: e1_id,
                    position_id: p1_id.clone(),
                    exercise_code: "EX-1".into(),
                    activity_type: "move_choice".into(),
                    prompt_text: prompt.into(),
                    evaluation_criteria: ExerciseEvaluationCriteria {
                        mode: "exact_or_alt_uci".into(),
                        hide_eval_during_attempt: true,
                        ..Default::default()
                    },
                    options: vec![],
                    expected_moves_uci: vec![sol_uci.into()],
                    accepted_alternatives_uci: vec![],
                    refutation_line_san: String::new(),
                    progressive_hints: vec![
                        "Analise os xeques, capturas e ameaças diretas na posição.".into(),
                    ],
                    solution_explanation_original: sol_expl.into(),
                    is_unseen_transfer: false,
                    difficulty: 1450,
                    sort_order: 1,
                },
                PackExerciseInput {
                    id: e2_id,
                    position_id: p1_id,
                    exercise_code: "EX-2-TR".into(),
                    activity_type: "unseen_transfer_exercise".into(),
                    prompt_text: format!("Confirmação sem dicas ({category}): {prompt}"),
                    evaluation_criteria: ExerciseEvaluationCriteria {
                        mode: "exact_or_alt_uci".into(),
                        disallow_hints: true,
                        hide_eval_during_attempt: true,
                        ..Default::default()
                    },
                    options: vec![],
                    expected_moves_uci: vec![sol_uci.into()],
                    accepted_alternatives_uci: vec![],
                    refutation_line_san: String::new(),
                    progressive_hints: vec![],
                    solution_explanation_original: sol_expl.into(),
                    is_unseen_transfer: true,
                    difficulty: 1520,
                    sort_order: 2,
                },
            ],
        }],
        content_sha256: String::new(),
    };
    pack.content_sha256 = compute_book_pack_sha256(&pack);
    pack
}

/// Retorna todos os 11 livros do catálogo inicial cobrindo todas as 11 categorias obrigatórias.
pub fn builtin_book_packs() -> Vec<(PortableBookPack, bool, i64)> {
    vec![
        (build_foundations_20_units_pack(), true, 1),
        (
            make_category_book_pack(
                "book-finais-torre-essenciais",
                "finais-torre-essenciais",
                "Técnica Prática de Finais de Torre e Peões",
                "Finais",
                "intermediate",
                "CF-BOOK-END-01",
                "Domínio sistemático de Lucena, Philidor, corte lateral do rei e conversão técnica de peões passados em finais de torre.",
                "finais_torre",
                "endgames",
                "4k3/R7/8/4K3/4P3/8/8/1r6 b - - 0 1",
                "black",
                vec!["Rb6", "Kf5", "Rc6"],
                "b1b6",
                "Estabeleça a barreira defensiva de Philidor na sexta fileira com a torre preta.",
                "1... Tb6! impede a infiltração do rei branco e garante o empate teórico.",
            ),
            true,
            2,
        ),
        (
            make_category_book_pack(
                "book-estrategia-estruturas",
                "estrategia-estruturas-peoes",
                "Estruturas de Peões e Decisões Estratégicas",
                "Estratégia",
                "advanced",
                "CF-BOOK-STR-01",
                "Planos típicos para Peão da Dama Isolado (IQP), estrutura Carlsbad, peões pendentes, cadeias bloqueadas e maioria de peões.",
                "estruturas_peoes",
                "middlegame",
                "r1bq1rk1/pp1nbppp/2p2n2/3p4/3P4/2NBPN2/PP3PPP/R1BQ1RK1 w - - 0 9",
                "white",
                vec!["b4", "a6", "Rb1"],
                "b2b4",
                "Inicie o ataque da minoria na ala da dama contra a cadeia preta c6-d5.",
                "9. b4! prepara b4-b5 para criar uma fraqueza permanente em c6.",
            ),
            true,
            3,
        ),
        (
            make_category_book_pack(
                "book-taticas-padroes",
                "visao-tatica-padroes",
                "Visão Tática e Reconhecimento de Padrões",
                "Táticas",
                "basic",
                "CF-BOOK-TAC-01",
                "Treinamento estruturado de garfos, cravadas, espetos, ataques descobertos e eliminação do defensor com ciclos espaçados.",
                "garfo",
                "tactics",
                "2r3k1/5ppp/8/3N4/8/8/5PPP/3R2K1 w - - 0 1",
                "white",
                vec!["Ne7+", "Kf8", "Nxc8"],
                "d5e7",
                "Execute o garfo real com o cavalo branco.",
                "1. Ce7+ ataca simultaneamente o rei em g8 e a torre em c8.",
            ),
            true,
            4,
        ),
        (
            make_category_book_pack(
                "book-combinacoes-sacrificios",
                "combinacoes-critica-sacrificios",
                "Combinações Clássicas e Crítica de Sacrifícios",
                "Combinações",
                "advanced",
                "CF-BOOK-COMB-01",
                "Como distinguir sacrifícios temáticos corretos de especulações incorretas mediante cálculo de refutação concreta.",
                "combinacoes_desvio",
                "tactics",
                "r5k1/5ppp/8/8/8/8/4QPPP/4R1K1 w - - 0 1",
                "white",
                vec!["Qe8+", "Rxe8", "Rxe8#"],
                "e2e8",
                "Inicie o sacrifício de dama que desvia o único defensor da oitava fileira.",
                "1. De8+! Txe8 2. Txe8# é uma combinação exata de desvio e mate no corredor.",
            ),
            true,
            5,
        ),
        (
            make_category_book_pack(
                "book-aberturas-principios-planos",
                "planos-nas-aberturas",
                "Compreendendo Planos nas Aberturas Clássicas e Semiabertas",
                "Aberturas",
                "intermediate",
                "CF-BOOK-OPN-01",
                "Estudo conceitual das conexões entre ordens de lances, transposições e estruturas de meio-jogo.",
                "planos_abertura",
                "openings",
                "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3",
                "black",
                vec!["Bc5", "c3", "Nf6"],
                "f8c5",
                "Desenvolva o bispo para a casa ativa clássica da Abertura Italiana.",
                "3... Bc5 desenvolve peça menor com olho em f2 e prepara o roque curto.",
            ),
            false,
            6,
        ),
        (
            make_category_book_pack(
                "book-meio-jogo-dinamica",
                "coordenacao-pecas-meio-jogo",
                "Coordenação de Peças e Transições no Meio-Jogo",
                "Meio-jogo",
                "intermediate",
                "CF-BOOK-MID-01",
                "Melhoria da pior peça, troca de peças favoráveis, domínio de colunas abertas e transição oportuna para o final.",
                "atividade_pecas",
                "middlegame",
                "6k1/1R3ppp/4p3/8/8/4P3/5PPP/6K1 w - - 0 1",
                "white",
                vec!["Kf1", "Kf8", "Ke2"],
                "g1f1",
                "Ative imediatamente a única peça branca ainda fora de jogo rumo ao centro.",
                "1. Rf1! traz o rei ao centro enquanto a torre em b7 mantém o rei preto cortado.",
            ),
            false,
            7,
        ),
        (
            make_category_book_pack(
                "book-ataque-rei",
                "anatomia-ataque-ao-rei",
                "Anatomia do Ataque Direto ao Rei",
                "Ataque",
                "advanced",
                "CF-BOOK-ATK-01",
                "Convergência de forças, abertura de colunas sobre o roque, eliminação do cavalo em f6 e remates geométricos.",
                "ataque_ao_rei",
                "middlegame",
                "6rk/6pp/7N/8/8/8/5Q2/6K1 w - - 0 1",
                "white",
                vec!["Nf7#"],
                "h6f7",
                "Conclua o ataque sobre a ala do rei aproveitando o bloqueio de h8.",
                "1. Cf7# encerra a partida com mate sufocado.",
            ),
            false,
            8,
        ),
        (
            make_category_book_pack(
                "book-defesa-profilaxia",
                "recursos-defensivos-profilaxia",
                "Recursos Defensivos, Profilaxia e Contra-Ataque",
                "Defesa",
                "advanced",
                "CF-BOOK-DEF-01",
                "Antecipação de ameaças adversárias, lances profiláticos de respiro, devolução tática de material e fortalezas.",
                "profilaxia_defesa",
                "middlegame",
                "6k1/5ppp/8/8/8/2q5/5PPP/3R2K1 w - - 0 1",
                "white",
                vec!["h3", "g6", "Kh2"],
                "h2h3",
                "Neutralize profilaticamente a ameaça de mate na primeira fileira criando casa de escape.",
                "1. h3 elimina de vez os temas de mate na 1ª fileira e libera a torre de d1.",
            ),
            false,
            9,
        ),
        (
            make_category_book_pack(
                "book-partidas-mestres-comentadas",
                "antologia-obras-primas-comentadas",
                "Antologia Interativa de Obras-Primas Clássicas",
                "Partidas de mestres",
                "intermediate",
                "CF-BOOK-GM-01",
                "Leitura guiada e modo Adivinhe o Lance conectado diretamente às partidas dos Grandes Mestres na ChessForge Library.",
                "partidas_modelo",
                "library",
                "rnbqkbnr/ppp2ppp/3p4/4p3/3PP3/5N2/PPP2PPP/RNBQKB1R w KQkq - 0 4",
                "white",
                vec!["Bc4", "exd4", "Nxd4"],
                "f1c4",
                "Jogue o lance clássico de desenvolvimento acelerado de Paul Morphy.",
                "4. Bc4! prioriza atividade máxima sobre a diagonal a2-g8.",
            ),
            false,
            10,
        ),
        // 11. Pacote demonstrativo original instalável/exportável
        (build_demo_competitive_book_pack(), false, 11),
        // 12. Caderno Tático I original (CC-BY-4.0, validado com Stockfish 19 e sonda KRBvKR)
        (
            serde_json::from_str(include_str!(
                "../../../docs/books/packs/cf-book-pack-fundamentos-reconhecimento-tatico-v1.json"
            ))
            .expect("Pacote autoral Caderno Tático I deve ser JSON válido"),
            true,
            12,
        ),
        // 13. Caderno Tático II original (CC-BY-4.0, validado com Stockfish 19 MultiPV)
        (
            serde_json::from_str(include_str!(
                "../../../docs/books/packs/cf-book-pack-descobertos-duplos-garfos-v1.json"
            ))
            .expect("Pacote autoral Caderno Tático II deve ser JSON válido"),
            true,
            13,
        ),
    ]
}

/// Persiste ou atualiza um `PortableBookPack` auditado no banco SQLite sem destruir progresso/notas do usuário.
pub fn upsert_book_pack_in_db(
    conn: &Connection,
    pack: &PortableBookPack,
    is_builtin: bool,
    is_installed: bool,
    sort_order: i64,
) -> AppResult<()> {
    audit_and_validate_book_pack(pack)?;
    let sha = if pack.content_sha256.trim().is_empty() {
        compute_book_pack_sha256(pack)
    } else {
        pack.content_sha256.clone()
    };
    let now = now_ms();

    conn.execute(
        "INSERT INTO books (
            id, slug, title, subtitle, author_name, description, category, recommended_level,
            language, bibliographic_id, package_id, package_version, content_sha256,
            is_builtin, is_installed, is_favorite, sort_order, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 0, ?16, ?17, ?17)
         ON CONFLICT(id) DO UPDATE SET
            title = excluded.title,
            subtitle = excluded.subtitle,
            author_name = excluded.author_name,
            description = excluded.description,
            category = excluded.category,
            recommended_level = excluded.recommended_level,
            package_version = excluded.package_version,
            content_sha256 = excluded.content_sha256,
            is_installed = excluded.is_installed,
            updated_at_ms = excluded.updated_at_ms",
        params![
            pack.book_id,
            pack.slug,
            pack.title,
            pack.subtitle,
            pack.author_name,
            pack.description,
            pack.category,
            pack.recommended_level,
            pack.language,
            pack.bibliographic_id,
            pack.package_id,
            pack.package_version,
            sha,
            i64::from(is_builtin),
            i64::from(is_installed),
            sort_order,
            now
        ],
    )
    .map_err(db_error)?;

    // Edição primária e Fonte
    let ed_id = format!("ed-{}", pack.book_id);
    conn.execute(
        "INSERT INTO book_editions (
            id, book_id, edition_label, publication_year, publisher_or_repo, translator_or_editor,
            notation_system, total_printed_pages, is_primary_edition, edition_notes
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'algebraic', 120, 1, ?7)
         ON CONFLICT(id) DO UPDATE SET edition_label = excluded.edition_label",
        params![
            ed_id,
            pack.book_id,
            pack.edition_label,
            pack.publication_year,
            pack.origin_label,
            CHESSFORGE_BOOKS_AUTHOR,
            pack.jurisdiction_note
        ],
    )
    .map_err(db_error)?;

    let src_id = format!("src-{}", pack.book_id);
    let src_kind = if pack.bibliographic_id.contains("PG-") {
        "public_domain_verified"
    } else if is_builtin {
        "original_chessforge_pack"
    } else {
        "authorized_pack"
    };
    conn.execute(
        "INSERT INTO book_sources (
            id, book_id, source_kind, origin_label, source_url_or_ref, private_pdf_id, imported_at_ms, jurisdiction_note
         ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7)
         ON CONFLICT(id) DO UPDATE SET origin_label = excluded.origin_label",
        params![
            src_id,
            pack.book_id,
            src_kind,
            pack.origin_label,
            pack.bibliographic_id,
            now,
            pack.jurisdiction_note
        ],
    )
    .map_err(db_error)?;

    // Permissões multinível (livro + pacote)
    for (scope_kind, scope_id) in [("book", &pack.book_id), ("package", &pack.package_id)] {
        let perm_id = format!("perm-{scope_kind}-{scope_id}");
        conn.execute(
            "INSERT INTO content_permissions (
                id, scope_kind, scope_id, permission_level, license_label,
                allow_public_export, allow_author_quote, copyright_holder, verification_note, updated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(scope_kind, scope_id) DO UPDATE SET
                permission_level = excluded.permission_level,
                license_label = excluded.license_label,
                updated_at_ms = excluded.updated_at_ms",
            params![
                perm_id,
                scope_kind,
                scope_id,
                pack.permission_level,
                pack.license_label,
                i64::from(pack.allow_public_export),
                i64::from(pack.allow_author_quote),
                pack.copyright_holder,
                pack.jurisdiction_note,
                now
            ],
        )
        .map_err(db_error)?;
    }

    // Validação do pacote
    conn.execute(
        "INSERT INTO content_validation (
            id, target_kind, target_id, validator_layer, validation_status, confidence_level,
            missing_fen_fields_json, checksum_sha256, validation_notes, validated_at_ms
         ) VALUES (?1, 'book_pack', ?2, 'cozy_chess_and_chessjs', 'verified', 'exact', '[]', ?3, ?4, ?5)
         ON CONFLICT(target_kind, target_id) DO UPDATE SET
            checksum_sha256 = excluded.checksum_sha256,
            validated_at_ms = excluded.validated_at_ms",
        params![
            format!("val-pack-{}", pack.book_id),
            pack.book_id,
            sha,
            format!("{} seções e {} unidades verificadas via cozy-chess.", pack.sections.len(), pack.units.len()),
            now
        ],
    )
    .map_err(db_error)?;

    // Seções
    for sec in &pack.sections {
        conn.execute(
            "INSERT INTO book_sections (
                id, book_id, parent_section_id, section_number, title, summary,
                printed_page_start, printed_page_end, sort_order
             ) VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title, summary = excluded.summary, sort_order = excluded.sort_order",
            params![
                sec.id,
                pack.book_id,
                sec.section_number,
                sec.title,
                sec.summary,
                sec.printed_page_start,
                sec.printed_page_end,
                sec.sort_order
            ],
        )
        .map_err(db_error)?;
    }

    // Unidades, Posições, Referências e Exercícios
    for unit in &pack.units {
        conn.execute(
            "INSERT INTO book_study_units (
                id, book_id, section_id, unit_code, title, unit_type,
                conceptual_explanation_original, author_commentary_authorized,
                author_quote_source_page, engine_analysis_summary, concepts_json,
                cross_links_json, sort_order, estimated_minutes
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                unit_type = excluded.unit_type,
                conceptual_explanation_original = excluded.conceptual_explanation_original",
            params![
                unit.id,
                pack.book_id,
                unit.section_id,
                unit.unit_code,
                unit.title,
                unit.unit_type,
                unit.conceptual_explanation_original,
                unit.author_commentary_authorized,
                unit.author_quote_source_page,
                unit.engine_analysis_summary,
                serde_json::to_string(&unit.concepts).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(&unit.cross_links).unwrap_or_else(|_| "[]".into()),
                unit.sort_order,
                unit.estimated_minutes
            ],
        )
        .map_err(db_error)?;

        for pos in &unit.positions {
            let (_board, side_str, mainline_uci, missing, val_status, conf_level) =
                validate_book_position_input(pos)?;

            conn.execute(
                "INSERT INTO book_positions (
                    id, book_id, unit_id, position_code, title, original_fen,
                    fen_has_explicit_castling, fen_has_explicit_ep, fen_has_explicit_clocks,
                    known_move_history_uci, side_to_move, board_orientation,
                    mainline_uci_json, mainline_san_json, variations_json,
                    arrows_json, highlights_json, piece_callouts_json, move_comments_json,
                    origin_label, physical_pdf_page, printed_page, diagram_identifier,
                    solution_uci_json, alternatives_uci_json, confidence_level,
                    validation_status, permission_level, reuse_library_game_id, reuse_catalog_game_id
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                    ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, NULL, ?21, ?22,
                    ?23, ?24, ?25, ?26, ?27, ?28, NULL
                 )
                 ON CONFLICT(id) DO UPDATE SET
                    original_fen = excluded.original_fen,
                    mainline_uci_json = excluded.mainline_uci_json,
                    mainline_san_json = excluded.mainline_san_json",
                params![
                    pos.id,
                    pack.book_id,
                    unit.id,
                    pos.position_code,
                    pos.title,
                    pos.original_fen,
                    i64::from(pos.fen_has_explicit_castling),
                    i64::from(pos.fen_has_explicit_ep),
                    i64::from(pos.fen_has_explicit_clocks),
                    pos.known_move_history_uci,
                    side_str,
                    pos.board_orientation,
                    serde_json::to_string(&mainline_uci).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&pos.mainline_san).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&pos.variations).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&pos.arrows).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&pos.highlights).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&pos.piece_callouts).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&pos.move_comments).unwrap_or_else(|_| "[]".into()),
                    pack.origin_label,
                    pos.printed_page,
                    pos.diagram_identifier,
                    serde_json::to_string(&pos.solution_uci).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&pos.alternatives_uci).unwrap_or_else(|_| "[]".into()),
                    conf_level,
                    val_status,
                    pack.permission_level,
                    pos.reuse_library_game_id,
                ],
            )
            .map_err(db_error)?;

            // Registra validação individual da posição com campos ausentes explícitos
            conn.execute(
                "INSERT INTO content_validation (
                    id, target_kind, target_id, validator_layer, validation_status,
                    confidence_level, missing_fen_fields_json, checksum_sha256, validation_notes, validated_at_ms
                 ) VALUES (?1, 'position', ?2, 'cozy_chess', ?3, ?4, ?5, '', ?6, ?7)
                 ON CONFLICT(target_kind, target_id) DO UPDATE SET
                    validation_status = excluded.validation_status,
                    missing_fen_fields_json = excluded.missing_fen_fields_json",
                params![
                    format!("val-pos-{}", pos.id),
                    pos.id,
                    val_status,
                    conf_level,
                    serde_json::to_string(&missing).unwrap_or_else(|_| "[]".into()),
                    if missing.is_empty() {
                        "FEN completa e lances validados sem campos inferidos."
                    } else {
                        "Posição de diagrama impresso: campos não informados na fonte foram registrados sem inventar histórico/roque."
                    },
                    now
                ],
            )
            .map_err(db_error)?;

            // Se reutiliza partida da Library, grava `book_game_references` sem duplicar PGN!
            if let Some(lib_game_id) = &pos.reuse_library_game_id {
                conn.execute(
                    "INSERT INTO book_game_references (
                        id, book_id, unit_id, library_game_id, catalog_game_id,
                        reference_role, critical_ply, note_original
                     ) VALUES (?1, ?2, ?3, ?4, NULL, 'model_game', 8, ?5)
                     ON CONFLICT(id) DO NOTHING",
                    params![
                        format!("gref-{}-{}", unit.id, lib_game_id),
                        pack.book_id,
                        unit.id,
                        lib_game_id,
                        "Vínculo direto à partida histórica verificada da ChessForge Library (zero duplicação no banco)."
                    ],
                )
                .map_err(db_error)?;
            }

            // Referência de página impressa
            if !pos.printed_page.trim().is_empty() {
                conn.execute(
                    "INSERT INTO book_page_references (
                        id, book_id, edition_id, private_pdf_id, physical_pdf_page,
                        printed_page_label, section_id, diagram_identifier,
                        excerpt_reference_note, linked_position_id, created_at_ms
                     ) VALUES (?1, ?2, ?3, NULL, NULL, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(id) DO NOTHING",
                    params![
                        format!("pref-{}", pos.id),
                        pack.book_id,
                        ed_id,
                        pos.printed_page,
                        unit.section_id,
                        pos.diagram_identifier,
                        format!(
                            "Referência bibliográfica: {}, {}.",
                            pos.printed_page, pos.diagram_identifier
                        ),
                        pos.id,
                        now
                    ],
                )
                .map_err(db_error)?;
            }
        }

        for ex in &unit.exercises {
            conn.execute(
                "INSERT INTO book_exercises (
                    id, book_id, unit_id, position_id, exercise_code, activity_type,
                    prompt_text, evaluation_criteria_json, options_json,
                    expected_moves_uci_json, accepted_alternatives_uci_json,
                    refutation_line_san, progressive_hints_json,
                    solution_explanation_original, is_unseen_transfer, difficulty, sort_order
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17
                 )
                 ON CONFLICT(id) DO UPDATE SET
                    prompt_text = excluded.prompt_text,
                    expected_moves_uci_json = excluded.expected_moves_uci_json",
                params![
                    ex.id,
                    pack.book_id,
                    unit.id,
                    ex.position_id,
                    ex.exercise_code,
                    ex.activity_type,
                    ex.prompt_text,
                    serde_json::to_string(&ex.evaluation_criteria).unwrap_or_else(|_| "{}".into()),
                    serde_json::to_string(&ex.options).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&ex.expected_moves_uci).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&ex.accepted_alternatives_uci)
                        .unwrap_or_else(|_| "[]".into()),
                    ex.refutation_line_san,
                    serde_json::to_string(&ex.progressive_hints).unwrap_or_else(|_| "[]".into()),
                    ex.solution_explanation_original,
                    i64::from(ex.is_unseen_transfer),
                    ex.difficulty,
                    ex.sort_order
                ],
            )
            .map_err(db_error)?;
        }
    }

    // Garante registro inicial em `book_progress` sem sobrescrever se já existir!
    conn.execute(
        "INSERT INTO book_progress (book_id, last_activity_at_ms)
         VALUES (?1, 0)
         ON CONFLICT(book_id) DO NOTHING",
        params![pack.book_id],
    )
    .map_err(db_error)?;

    Ok(())
}

/// Semeia idempotentemente metodologias e livros iniciais se a tabela `books` estiver vazia.
pub fn ensure_books_seeded(conn: &Connection) -> AppResult<()> {
    let existing: i64 = conn
        .query_row("SELECT COUNT(*) FROM books", [], |r| r.get(0))
        .optional()
        .map_err(db_error)?
        .unwrap_or(0);
    if existing > 0 {
        return Ok(());
    }

    let methods = [
        (
            "method-companion-reading",
            "guided_companion_reading",
            "Leitura Acompanhada Ativa",
            "Sincroniza a página física/impressa do seu exemplar pessoal com o tabuleiro interativo, registrando notas próprias e variantes sem copiar a obra.",
            "[\"companion_reading\", \"interactive_course\"]",
        ),
        (
            "method-deliberate-calc",
            "deliberate_calculation_protocol",
            "Protocolo de Cálculo Deliberado (Sem Mover Peças)",
            "Exige formular candidatos, refutações e avaliação final com o tabuleiro imóvel antes de verificar a solução.",
            "[\"training\", \"interactive_course\"]",
        ),
        (
            "method-solitaire-chess",
            "solitaire_guess_the_move",
            "Xadrez Solitário (Adivinhe o Lance do Mestre)",
            "Oculta o lance seguinte nas partidas modelo para treinar tomada de decisão estratégica e tática lance a lance.",
            "[\"interactive_course\", \"training\"]",
        ),
        (
            "method-concentric-cycles",
            "concentric_cycle_drill",
            "Ciclos Concêntricos de Padrões",
            "Revisita padrões essenciais da obra em janelas progressivamente mais curtas de tempo, distinguindo memória visual de cálculo inédito.",
            "[\"training\", \"review\"]",
        ),
        (
            "method-endgame-sparring",
            "endgame_sparring_conversion",
            "Conversão e Defesa Técnica contra Engine",
            "Prática ativa de posições-chave do livro contra resistência precisa, sem dicas durante a tentativa.",
            "[\"training\"]",
        ),
        (
            "method-spaced-transfer",
            "spaced_transfer_synthesis",
            "Síntese Espaçada FSRS-5 + Transferência Inédita",
            "Combina revisão espaçada de conceitos esquecidos com posições espelhadas/inéditas para comprovar domínio real.",
            "[\"review\", \"training\"]",
        ),
    ];

    for (id, slug, name, desc, modes) in methods {
        conn.execute(
            "INSERT INTO book_training_methods (id, slug, name, description_pt, recommended_modes_json, config_json)
             VALUES (?1, ?2, ?3, ?4, ?5, '{}')
             ON CONFLICT(id) DO NOTHING",
            params![id, slug, name, desc, modes],
        )
        .map_err(db_error)?;
    }

    for (pack, installed, order) in builtin_book_packs() {
        upsert_book_pack_in_db(conn, &pack, true, installed, order)?;
    }

    // Converte uma sequência SAN em variante validada apenas para garantir uso limpo de helpers
    let _ = move_to_san;
    Ok(())
}
