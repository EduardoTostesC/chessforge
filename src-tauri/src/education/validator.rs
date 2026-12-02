use cozy_chess::util::parse_uci_move;
use sha2::{Digest, Sha256};
use std::collections::HashSet;

use crate::{analysis::pgn_parser::parse_pgn_mainline, engine::validate_fen, AppResult};

use super::schema::{EduPackage, EduValidationReport, EDU_PACKAGE_SCHEMA_VERSION};

/// Calcula SHA-256 canônico do conteúdo pedagógico (`courses`) de um pacote `cf-edu-pack-v1`.
pub fn compute_package_content_sha256(pack: &EduPackage) -> AppResult<String> {
    let bytes = serde_json::to_vec(&pack.courses)
        .map_err(|e| format!("Falha ao serializar cursos para integridade SHA-256: {e}"))?;
    let digest = Sha256::digest(&bytes);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

fn is_valid_semver_like(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    let patch_main = parts[2].split('-').next().unwrap_or("");
    parts[0].chars().all(|c| c.is_ascii_digit())
        && !parts[0].is_empty()
        && parts[1].chars().all(|c| c.is_ascii_digit())
        && !parts[1].is_empty()
        && patch_main.chars().all(|c| c.is_ascii_digit())
        && !patch_main.is_empty()
}

/// Pipeline rigoroso de validação de schema, integridade SHA-256, qualidade editorial
/// e legalidade enxadrística (`cozy-chess`) para todo pacote educacional `cf-edu-pack-v1`.
pub fn validate_edu_package(pack: &EduPackage) -> AppResult<EduValidationReport> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let m = &pack.manifest;
    if m.schema_version != EDU_PACKAGE_SCHEMA_VERSION {
        errors.push(format!(
            "Versão de schema inválida: '{}' (esperado '{}').",
            m.schema_version, EDU_PACKAGE_SCHEMA_VERSION
        ));
    }
    if m.package_id.trim().is_empty()
        || !m
            .package_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        errors.push("Identificador estável 'packageId' inválido ou vazio.".into());
    }
    if !is_valid_semver_like(m.version.trim()) {
        errors.push(format!(
            "Versão '{}' inválida (use formato SemVer, ex.: 1.0.0).",
            m.version
        ));
    }
    if m.title.trim().is_empty() || m.author.trim().is_empty() || m.license.trim().is_empty() {
        errors.push("Manifesto deve informar título, autoria e licença explícitos.".into());
    }
    if m.origin.trim().is_empty() || m.language.trim().is_empty() {
        errors.push("Manifesto deve informar origem e idioma explícitos.".into());
    }
    if m.objectives.is_empty() {
        errors.push("Manifesto deve declarar objetivos pedagógicos.".into());
    }
    if !matches!(m.review_status.as_str(), "verified" | "reviewed" | "draft") {
        errors.push(format!(
            "Estado de revisão inválido: '{}' (use 'verified', 'reviewed' ou 'draft').",
            m.review_status
        ));
    }

    let computed_sha = compute_package_content_sha256(pack)?;
    if !m.content_sha256.trim().is_empty() && m.content_sha256.trim() != computed_sha {
        errors.push(format!(
            "Falha de integridade SHA-256 do pacote '{}': esperado '{}', calculado '{}'.",
            m.package_id, m.content_sha256, computed_sha
        ));
    }

    if pack.courses.is_empty() {
        errors.push("O pacote educacional não contém nenhum curso.".into());
    }

    let mut course_ids = HashSet::new();
    let mut module_ids = HashSet::new();
    let mut chapter_ids = HashSet::new();
    let mut lesson_ids = HashSet::new();

    let mut lessons_count = 0usize;
    let mut activities_count = 0usize;
    let mut verified_positions = 0usize;

    for course in &pack.courses {
        if course.course_id.trim().is_empty() || !course_ids.insert(course.course_id.clone()) {
            errors.push(format!(
                "courseId duplicado ou vazio: '{}'.",
                course.course_id
            ));
        }
        if course.title.trim().is_empty() || course.objectives.is_empty() {
            errors.push(format!(
                "Curso '{}' sem título ou objetivos pedagógicos.",
                course.course_id
            ));
        }
        if course.modules.is_empty() {
            errors.push(format!("Curso '{}' sem módulos.", course.course_id));
        }

        for module in &course.modules {
            if module.module_id.trim().is_empty() || !module_ids.insert(module.module_id.clone()) {
                errors.push(format!(
                    "moduleId duplicado ou vazio: '{}'.",
                    module.module_id
                ));
            }
            for chapter in &module.chapters {
                if chapter.chapter_id.trim().is_empty()
                    || !chapter_ids.insert(chapter.chapter_id.clone())
                {
                    errors.push(format!(
                        "chapterId duplicado ou vazio: '{}'.",
                        chapter.chapter_id
                    ));
                }
                for lesson in &chapter.lessons {
                    lessons_count += 1;
                    if lesson.lesson_id.trim().is_empty()
                        || !lesson_ids.insert(lesson.lesson_id.clone())
                    {
                        errors.push(format!(
                            "lessonId duplicado ou vazio: '{}'.",
                            lesson.lesson_id
                        ));
                    }
                    if lesson.objectives.is_empty() {
                        errors.push(format!(
                            "Lição '{}' sem objetivos pedagógicos claros.",
                            lesson.lesson_id
                        ));
                    }
                    if lesson.explanation_md.trim().len() < 80 {
                        errors.push(format!(
                            "Lição '{}' possui explicação superficial (< 80 caracteres).",
                            lesson.lesson_id
                        ));
                    }
                    if lesson.references.is_empty() {
                        warnings.push(format!(
                            "Lição '{}' sem referências bibliográficas cadastradas.",
                            lesson.lesson_id
                        ));
                    }

                    // Valida diagramas interativos via cozy-chess
                    for (d_idx, diag) in lesson.diagrams.iter().enumerate() {
                        match validate_fen(&diag.fen) {
                            Ok(_) => verified_positions += 1,
                            Err(_) => errors.push(format!(
                                "FEN inválida no diagrama #{} da lição '{}': '{}'.",
                                d_idx + 1,
                                lesson.lesson_id,
                                diag.fen
                            )),
                        }
                    }

                    // Valida exemplos PGN demonstrativos via parser + cozy-chess
                    for (e_idx, ex) in lesson.examples.iter().enumerate() {
                        match parse_pgn_mainline(&ex.pgn) {
                            Ok(parsed) if !parsed.uci_moves.is_empty() => {
                                verified_positions += 1;
                            }
                            _ => errors.push(format!(
                                "PGN demonstrativo inválido no exemplo #{} da lição '{}'.",
                                e_idx + 1,
                                lesson.lesson_id
                            )),
                        }
                    }

                    // Valida nós da árvore de variantes
                    for (v_idx, node) in lesson.variant_tree.iter().enumerate() {
                        match validate_fen(&node.fen) {
                            Ok(board) => {
                                verified_positions += 1;
                                if !node.move_uci.trim().is_empty() {
                                    let legal = parse_uci_move(&board, node.move_uci.trim())
                                        .map(|mv| board.is_legal(mv))
                                        .unwrap_or(false);
                                    if !legal {
                                        errors.push(format!(
                                            "Lance ilegal '{}' no nó #{} da árvore de variantes da lição '{}'.",
                                            node.move_uci,
                                            v_idx + 1,
                                            lesson.lesson_id
                                        ));
                                    }
                                }
                            }
                            Err(_) => errors.push(format!(
                                "FEN inválida no nó #{} da árvore de variantes da lição '{}'.",
                                v_idx + 1,
                                lesson.lesson_id
                            )),
                        }
                    }

                    // Valida atividades interativas e garante critérios mínimos de domínio
                    let mut activity_ids = HashSet::new();
                    let mut regular_practice = 0usize;
                    let mut unseen_eval = 0usize;
                    for act in &lesson.activities {
                        activities_count += 1;
                        if act.activity_id.trim().is_empty()
                            || !activity_ids.insert(act.activity_id.clone())
                        {
                            errors.push(format!(
                                "activityId duplicado ou vazio '{}' na lição '{}'.",
                                act.activity_id, lesson.lesson_id
                            ));
                        }
                        if act.is_unseen {
                            unseen_eval += 1;
                        } else {
                            regular_practice += 1;
                        }

                        if let Some(ref fen) = act.fen {
                            match validate_fen(fen) {
                                Ok(mut board) => {
                                    verified_positions += 1;
                                    // Valida sequência esperada de lances UCI
                                    for uci in &act.expected_moves_uci {
                                        match parse_uci_move(&board, uci.trim()) {
                                            Ok(mv) if board.is_legal(mv) => {
                                                board.play_unchecked(mv);
                                            }
                                            _ => {
                                                errors.push(format!(
                                                    "Lance solução ilegal '{}' na atividade '{}' da lição '{}'.",
                                                    uci, act.activity_id, lesson.lesson_id
                                                ));
                                                break;
                                            }
                                        }
                                    }
                                    // Valida alternativas equivalentes a partir da posição inicial da atividade
                                    if let Ok(base_board) = validate_fen(fen) {
                                        for alt in &act.equivalent_first_moves_uci {
                                            let legal = parse_uci_move(&base_board, alt.trim())
                                                .map(|mv| base_board.is_legal(mv))
                                                .unwrap_or(false);
                                            if !legal {
                                                errors.push(format!(
                                                    "Alternativa equivalente ilegal '{}' na atividade '{}' da lição '{}'.",
                                                    alt, act.activity_id, lesson.lesson_id
                                                ));
                                            }
                                        }
                                    }
                                }
                                Err(_) => errors.push(format!(
                                    "FEN inválida na atividade '{}' da lição '{}': '{}'.",
                                    act.activity_id, lesson.lesson_id, fen
                                )),
                            }
                        }

                        // Garante que atividades de múltipla escolha possuam opção correta válida
                        if !act.options.is_empty() {
                            match act.correct_option_id.as_deref() {
                                Some(cid) if act.options.iter().any(|o| o.id == cid) => {}
                                _ => errors.push(format!(
                                    "Atividade '{}' da lição '{}' sem 'correctOptionId' válido.",
                                    act.activity_id, lesson.lesson_id
                                )),
                            }
                        }
                    }

                    if regular_practice == 0 {
                        errors.push(format!(
                            "Lição '{}' precisa ter ao menos 1 atividade de prática interativa.",
                            lesson.lesson_id
                        ));
                    }
                    if unseen_eval == 0 {
                        errors.push(format!(
                            "Lição '{}' precisa ter ao menos 1 posição inédita/teste de domínio (`isUnseen: true`).",
                            lesson.lesson_id
                        ));
                    }
                }
            }
        }
    }

    Ok(EduValidationReport {
        valid: errors.is_empty(),
        package_id: m.package_id.clone(),
        version: m.version.clone(),
        courses_count: pack.courses.len(),
        lessons_count,
        activities_count,
        verified_positions,
        content_sha256: computed_sha,
        errors,
        warnings,
    })
}
