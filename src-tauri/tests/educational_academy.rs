use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use chessforge::education::{
    builtin_packs::builtin_educational_packages,
    export_builtin_package_template_json, get_diagnostic_assessment_questions,
    get_edu_lesson_detail, get_latest_diagnostic_assessment, import_edu_package_json,
    install_builtin_optional_package, list_edu_courses, list_edu_packages, mark_edu_lesson_read,
    save_edu_lesson_notes,
    schema::{EduDiagnosticAnswer, EduPackage, SubmitActivityAttemptRequest},
    submit_diagnostic_assessment, submit_edu_activity_attempt, uninstall_edu_package,
    validate_edu_package_json,
};

fn temp_db(label: &str) -> (PathBuf, PathBuf) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("chessforge_edu_{label}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    let db = dir.join("academy.sqlite3");
    (dir, db)
}

#[test]
fn builtin_curriculum_covers_all_domains_levels_and_all_12_activity_types() {
    let (dir, db) = temp_db("curriculum_coverage");

    let packages = list_edu_packages(&db).unwrap();
    assert_eq!(
        packages.len(),
        6,
        "5 pacotes core + 1 pacote especialista opcional"
    );
    let installed_core = packages
        .iter()
        .filter(|p| p.is_installed && !p.is_optional)
        .count();
    let optional_not_installed = packages
        .iter()
        .filter(|p| p.is_optional && !p.is_installed)
        .count();
    assert_eq!(installed_core, 5);
    assert_eq!(optional_not_installed, 1);

    // Instala também o pacote opcional de Especialista para auditar 100% do catálogo
    let opt_report = install_builtin_optional_package(&db, "cf-opt-specialist-endgames").unwrap();
    assert!(opt_report.valid);
    assert!(opt_report.verified_positions > 0);

    let all_courses = list_edu_courses(&db, None, None).unwrap();
    assert!(
        all_courses.len() >= 21,
        "4 níveis x 5 domínios + especialista"
    );

    let domains: HashSet<String> = all_courses.iter().map(|c| c.domain.clone()).collect();
    for required in [
        "tactics",
        "openings",
        "middlegame",
        "endgames",
        "tournaments",
    ] {
        assert!(domains.contains(required), "domínio ausente: {required}");
    }

    let levels: HashSet<String> = all_courses.iter().map(|c| c.level.clone()).collect();
    for lv in [
        "basic",
        "intermediate",
        "advanced",
        "competitive",
        "specialist",
    ] {
        assert!(levels.contains(lv), "nível ausente: {lv}");
    }

    // Confirma presença de todos os 12 tipos pedagógicos de atividade no currículo oficial
    let mut kinds = HashSet::new();
    for pack in builtin_educational_packages() {
        for course in pack.courses {
            for m in course.modules {
                for ch in m.chapters {
                    for lesson in ch.lessons {
                        for act in lesson.activities {
                            kinds.insert(act.kind.as_str().to_owned());
                        }
                    }
                }
            }
        }
    }
    for required_kind in [
        "theory_lesson",
        "interactive_demo",
        "move_choice",
        "threat_identification",
        "variant_calculation",
        "position_evaluation",
        "strategic_plan",
        "repertoire_drill",
        "annotated_game",
        "engine_practice",
        "mastery_exam",
        "error_review",
    ] {
        assert!(
            kinds.contains(required_kind),
            "tipo de atividade pedagógica ausente no currículo: {required_kind}"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn strict_four_pillar_mastery_never_grants_mastery_on_reading_alone() {
    let (dir, db) = temp_db("mastery_four_pillars");

    let courses = list_edu_courses(&db, Some("tactics"), Some("basic")).unwrap();
    let lesson_id = courses[0].lessons[0].lesson_id.clone();

    // 1) Somente ler a lição NUNCA confere domínio (teto estrito de 15%)
    let after_read = mark_edu_lesson_read(&db, &lesson_id).unwrap();
    assert!(after_read.read_completed);
    assert_eq!(after_read.mastery_status, "reading");
    assert!((after_read.mastery_score - 15.0).abs() < 0.01);
    assert_eq!(after_read.blocking_criteria.len(), 4);

    let detail = get_edu_lesson_detail(&db, &lesson_id).unwrap();
    let regular_act = detail
        .lesson
        .activities
        .iter()
        .find(|a| !a.is_unseen && !a.expected_moves_uci.is_empty())
        .expect("atividade prática regular");
    let unseen_act = detail
        .lesson
        .activities
        .iter()
        .find(|a| a.is_unseen)
        .expect("prova inédita");

    // 2) Resolver exercício regular COM dica não cumpre independência de dicas nem prova inédita
    let with_hint = submit_edu_activity_attempt(
        &db,
        SubmitActivityAttemptRequest {
            lesson_id: lesson_id.clone(),
            activity_id: regular_act.activity_id.clone(),
            played_moves_uci: regular_act.expected_moves_uci.clone(),
            selected_option_id: None,
            used_hint: true,
            elapsed_ms: 4200,
            is_spaced_review: false,
        },
    )
    .unwrap();
    assert!(with_hint.passed);
    assert_ne!(with_hint.progress.mastery_status, "mastered");
    assert_eq!(with_hint.progress.hint_independence_pct, 0.0);

    // 3) Resolver 3x sem dica (independência >= 75%) + passar na prova inédita sem dica
    for _ in 0..3 {
        let r = submit_edu_activity_attempt(
            &db,
            SubmitActivityAttemptRequest {
                lesson_id: lesson_id.clone(),
                activity_id: regular_act.activity_id.clone(),
                played_moves_uci: regular_act.expected_moves_uci.clone(),
                selected_option_id: None,
                used_hint: false,
                elapsed_ms: 2100,
                is_spaced_review: false,
            },
        )
        .unwrap();
        assert!(r.passed);
    }

    let unseen_res = submit_edu_activity_attempt(
        &db,
        SubmitActivityAttemptRequest {
            lesson_id: lesson_id.clone(),
            activity_id: unseen_act.activity_id.clone(),
            played_moves_uci: unseen_act.expected_moves_uci.clone(),
            selected_option_id: unseen_act.correct_option_id.clone(),
            used_hint: false,
            elapsed_ms: 3000,
            is_spaced_review: false,
        },
    )
    .unwrap();
    assert!(unseen_res.passed);
    assert!(unseen_res.progress.exercise_accuracy_pct >= 80.0);
    assert!(unseen_res.progress.hint_independence_pct >= 75.0);
    assert!(unseen_res.progress.unseen_accuracy_pct >= 75.0);
    // Com múltiplas recordações FSRS-5 estáveis já acumuladas, atinge domínio completo!
    assert_eq!(unseen_res.progress.mastery_status, "mastered");
    assert!(unseen_res.progress.blocking_criteria.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn package_uninstall_and_update_preserve_user_progress_notes_and_attempt_history() {
    let (dir, db) = temp_db("package_lifecycle_preserve_progress");

    // 1) Instala pacote opcional de Especialista
    let rep = install_builtin_optional_package(&db, "cf-opt-specialist-endgames").unwrap();
    assert!(rep.valid);
    let courses = list_edu_courses(&db, Some("endgames"), Some("specialist")).unwrap();
    assert_eq!(courses.len(), 1);
    let lesson_id = courses[0].lessons[0].lesson_id.clone();

    // 2) Registra leitura, anotações pessoais e tentativa avaliada
    mark_edu_lesson_read(&db, &lesson_id).unwrap();
    save_edu_lesson_notes(&db, &lesson_id, "Lembrar do triângulo Rd5-Rc5-Rd4!").unwrap();
    let detail_before = get_edu_lesson_detail(&db, &lesson_id).unwrap();
    let act = &detail_before.lesson.activities[0];
    let attempt_res = submit_edu_activity_attempt(
        &db,
        SubmitActivityAttemptRequest {
            lesson_id: lesson_id.clone(),
            activity_id: act.activity_id.clone(),
            played_moves_uci: act.expected_moves_uci.clone(),
            selected_option_id: act.correct_option_id.clone(),
            used_hint: false,
            elapsed_ms: 1900,
            is_spaced_review: false,
        },
    )
    .unwrap();
    assert!(attempt_res.passed);

    // 3) Desinstala pacote opcional (ex.: liberar armazenamento no Android)
    uninstall_edu_package(&db, "cf-opt-specialist-endgames").unwrap();
    let courses_after_uninstall =
        list_edu_courses(&db, Some("endgames"), Some("specialist")).unwrap();
    assert!(courses_after_uninstall.is_empty());

    // 4) Atualiza/reinstala versão 1.1.0 via importação JSON (cf-edu-pack-v1)
    let raw = export_builtin_package_template_json("cf-opt-specialist-endgames").unwrap();
    let mut pack: EduPackage = serde_json::from_str(&raw).unwrap();
    pack.manifest.version = "1.1.0".into();
    pack.manifest.content_sha256.clear(); // recalcula na importação se vazio
    let updated_json = serde_json::to_string_pretty(&pack).unwrap();
    let update_rep = import_edu_package_json(&db, &updated_json).unwrap();
    assert!(update_rep.valid);
    assert_eq!(update_rep.version, "1.1.0");

    // 5) Confirma 100% de preservação do progresso, anotações e histórico de tentativas!
    let detail_after = get_edu_lesson_detail(&db, &lesson_id).unwrap();
    assert!(detail_after.progress.read_completed);
    assert_eq!(
        detail_after.progress.user_notes,
        "Lembrar do triângulo Rd5-Rc5-Rd4!"
    );
    assert_eq!(detail_after.progress.exercises_passed, 1);
    assert_eq!(detail_after.recent_attempts.len(), 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn package_validator_rejects_tampered_sha256_and_illegal_chess_positions() {
    let raw = export_builtin_package_template_json("cf-opt-specialist-endgames").unwrap();

    // 1) Rejeita adulteração de SHA-256
    let mut tampered: EduPackage = serde_json::from_str(&raw).unwrap();
    tampered.manifest.content_sha256 =
        "0000000000000000000000000000000000000000000000000000000000000000".into();
    let rep_sha = validate_edu_package_json(&serde_json::to_string(&tampered).unwrap()).unwrap();
    assert!(!rep_sha.valid);
    assert!(rep_sha.errors.iter().any(|e| e.contains("SHA-256")));

    // 2) Rejeita lance ilegal via cozy-chess
    let mut bad_move: EduPackage = serde_json::from_str(&raw).unwrap();
    bad_move.manifest.content_sha256.clear();
    bad_move.courses[0].modules[0].chapters[0].lessons[0].activities[0].expected_moves_uci =
        vec!["a1h8".into()];
    let rep_move = validate_edu_package_json(&serde_json::to_string(&bad_move).unwrap()).unwrap();
    assert!(!rep_move.valid);
    assert!(rep_move.errors.iter().any(|e| e.contains("ilegal")));
}

#[test]
fn diagnostic_assessment_recommends_levels_without_blocking_voluntary_access() {
    let (dir, db) = temp_db("diagnostic_non_blocking");

    let qs = get_diagnostic_assessment_questions();
    assert_eq!(qs.len(), 5);

    // Simula jogador iniciante errando todas as questões para receber recomendação 'basic'
    let answers: Vec<EduDiagnosticAnswer> = qs
        .iter()
        .map(|q| EduDiagnosticAnswer {
            question_id: q.question_id.clone(),
            selected_option_id: "opcao-inexistente".into(),
        })
        .collect();
    let result = submit_diagnostic_assessment(&db, answers).unwrap();
    assert_eq!(result.overall_recommended_level, "basic");
    assert!(result
        .voluntary_access_note
        .contains("não bloqueia o acesso voluntário"));

    let persisted = get_latest_diagnostic_assessment(&db).unwrap().unwrap();
    assert_eq!(persisted.overall_recommended_level, "basic");

    // Mesmo com recomendação 'basic', cursos de nível Competitivo continuam 100% acessíveis!
    let comp_courses = list_edu_courses(&db, Some("tactics"), Some("competitive")).unwrap();
    assert_eq!(comp_courses.len(), 1);
    let comp_lesson = get_edu_lesson_detail(&db, &comp_courses[0].lessons[0].lesson_id).unwrap();
    assert_eq!(comp_lesson.level, "competitive");

    let _ = fs::remove_dir_all(&dir);
}
