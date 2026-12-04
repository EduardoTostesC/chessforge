pub mod builtin_packs;
pub mod mastery;
pub mod schema;
pub mod validator;

use cozy_chess::util::parse_uci_move;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    engine::validate_fen,
    persistence::{connect, db_error},
    AppResult,
};

use self::{
    builtin_packs::{builtin_educational_packages, diagnostic_questions},
    mastery::{compute_mastery_breakdown, step_lesson_fsrs},
    schema::{
        EduActivity, EduAttemptRecord, EduCourseOverview, EduDiagnosticAnswer,
        EduDiagnosticDomainScore, EduDiagnosticQuestion, EduDiagnosticResult, EduDiagram,
        EduExampleGame, EduLesson, EduLessonDetail, EduLessonOverview, EduLevel,
        EduMasteryBreakdown, EduPackage, EduPackageSummary, EduReference, EduValidationReport,
        EduVariantNode, SubmitActivityAttemptRequest, SubmitActivityAttemptResult,
    },
    validator::{compute_package_content_sha256, validate_edu_package},
};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn level_label(level: &str) -> String {
    match level {
        "basic" => EduLevel::Basic.label_pt(),
        "intermediate" => EduLevel::Intermediate.label_pt(),
        "advanced" => EduLevel::Advanced.label_pt(),
        "competitive" => EduLevel::Competitive.label_pt(),
        "specialist" => EduLevel::Specialist.label_pt(),
        _ => "Múltiplos níveis",
    }
    .to_owned()
}

/// Garante de forma idempotente que os 5 pacotes educacionais core estejam instalados e
/// o catálogo opcional (`cf-opt-specialist-endgames`) esteja registrado como disponível sob demanda.
pub fn ensure_builtin_packages_seeded(db_path: &Path) -> AppResult<()> {
    let conn = connect(db_path)?;
    let installed_ids: HashSet<String> = {
        let mut st = conn
            .prepare("SELECT package_id FROM edu_packages")
            .map_err(db_error)?;
        let rows = st
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(db_error)?;
        rows.filter_map(Result::ok).collect()
    };
    drop(conn);

    for pack in builtin_educational_packages() {
        if installed_ids.contains(&pack.manifest.package_id) {
            continue;
        }
        if pack.manifest.is_optional {
            register_optional_package_catalog_only(db_path, &pack)?;
        } else {
            install_or_update_package(db_path, &pack)?;
        }
    }
    Ok(())
}

fn register_optional_package_catalog_only(db_path: &Path, pack: &EduPackage) -> AppResult<()> {
    let report = validate_edu_package(pack)?;
    if !report.valid {
        return Err(format!(
            "Pacote opcional '{}' inválido: {}",
            pack.manifest.package_id,
            report.errors.join(" | ")
        ));
    }
    let size_bytes = serde_json::to_vec(pack)
        .map(|b| b.len() as i64)
        .unwrap_or(0);
    let ts = now_ms();
    let conn = connect(db_path)?;
    conn.execute(
        "INSERT OR IGNORE INTO edu_packages (
            package_id, schema_version, version, title, description, domain, author, license,
            origin, language, level, objectives_json, dependencies_json, review_status,
            content_sha256, size_bytes, is_optional, is_installed, installed_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 1, 0, 0, ?17)",
        params![
            pack.manifest.package_id,
            pack.manifest.schema_version,
            pack.manifest.version,
            pack.manifest.title,
            pack.manifest.description,
            pack.manifest.domain.as_str(),
            pack.manifest.author,
            pack.manifest.license,
            pack.manifest.origin,
            pack.manifest.language,
            pack.manifest.level,
            serde_json::to_string(&pack.manifest.objectives).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&pack.manifest.dependencies).unwrap_or_else(|_| "[]".into()),
            pack.manifest.review_status,
            report.content_sha256,
            size_bytes,
            ts,
        ],
    )
    .map_err(db_error)?;
    Ok(())
}

/// Instala ou atualiza um pacote educacional validado (`cf-edu-pack-v1`) dentro de transação
/// atômica **SEM jamais apagar ou resetar `edu_lesson_progress` nem `edu_activity_attempts`**.
pub fn install_or_update_package(
    db_path: &Path,
    pack: &EduPackage,
) -> AppResult<EduValidationReport> {
    let report = validate_edu_package(pack)?;
    if !report.valid {
        return Err(format!(
            "Pacote educacional rejeitado na validação: {}",
            report.errors.join(" | ")
        ));
    }

    let size_bytes = serde_json::to_vec(pack)
        .map(|b| b.len() as i64)
        .unwrap_or(0);
    let ts = now_ms();
    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    // Atualiza ou insere o cabeçalho do pacote; substitui apenas cursos/lições do pacote,
    // mantendo intactas as tabelas independentes de progresso (`edu_lesson_progress`, `edu_activity_attempts`).
    tx.execute(
        "DELETE FROM edu_courses WHERE package_id = ?1",
        params![pack.manifest.package_id],
    )
    .map_err(db_error)?;

    tx.execute(
        "INSERT INTO edu_packages (
            package_id, schema_version, version, title, description, domain, author, license,
            origin, language, level, objectives_json, dependencies_json, review_status,
            content_sha256, size_bytes, is_optional, is_installed, installed_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, 1, ?18, ?18)
         ON CONFLICT(package_id) DO UPDATE SET
            schema_version = excluded.schema_version,
            version = excluded.version,
            title = excluded.title,
            description = excluded.description,
            domain = excluded.domain,
            author = excluded.author,
            license = excluded.license,
            origin = excluded.origin,
            language = excluded.language,
            level = excluded.level,
            objectives_json = excluded.objectives_json,
            dependencies_json = excluded.dependencies_json,
            review_status = excluded.review_status,
            content_sha256 = excluded.content_sha256,
            size_bytes = excluded.size_bytes,
            is_optional = excluded.is_optional,
            is_installed = 1,
            updated_at_ms = excluded.updated_at_ms",
        params![
            pack.manifest.package_id,
            pack.manifest.schema_version,
            pack.manifest.version,
            pack.manifest.title,
            pack.manifest.description,
            pack.manifest.domain.as_str(),
            pack.manifest.author,
            pack.manifest.license,
            pack.manifest.origin,
            pack.manifest.language,
            pack.manifest.level,
            serde_json::to_string(&pack.manifest.objectives).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&pack.manifest.dependencies).unwrap_or_else(|_| "[]".into()),
            pack.manifest.review_status,
            report.content_sha256,
            size_bytes,
            i64::from(pack.manifest.is_optional),
            ts,
        ],
    )
    .map_err(db_error)?;

    for (c_idx, course) in pack.courses.iter().enumerate() {
        tx.execute(
            "INSERT INTO edu_courses (
                course_id, package_id, domain, level, title, summary,
                objectives_json, prerequisites_json, references_json, sort_order
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                course.course_id,
                pack.manifest.package_id,
                course.domain.as_str(),
                course.level.as_str(),
                course.title,
                course.summary,
                serde_json::to_string(&course.objectives).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(&course.prerequisites).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(&course.references).unwrap_or_else(|_| "[]".into()),
                c_idx as i64,
            ],
        )
        .map_err(db_error)?;

        for (m_idx, module) in course.modules.iter().enumerate() {
            tx.execute(
                "INSERT INTO edu_modules (module_id, course_id, title, description, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    module.module_id,
                    course.course_id,
                    module.title,
                    module.description,
                    m_idx as i64,
                ],
            )
            .map_err(db_error)?;

            for (ch_idx, chapter) in module.chapters.iter().enumerate() {
                tx.execute(
                    "INSERT INTO edu_chapters (chapter_id, module_id, title, summary, sort_order)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        chapter.chapter_id,
                        module.module_id,
                        chapter.title,
                        chapter.summary,
                        ch_idx as i64,
                    ],
                )
                .map_err(db_error)?;

                for (l_idx, lesson) in chapter.lessons.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO edu_lessons (
                            lesson_id, chapter_id, course_id, domain, level, title,
                            objectives_json, prerequisites_json, explanation_md,
                            diagrams_json, examples_json, variant_tree_json,
                            activities_json, references_json, estimated_minutes,
                            review_status, sort_order
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                        params![
                            lesson.lesson_id,
                            chapter.chapter_id,
                            course.course_id,
                            course.domain.as_str(),
                            course.level.as_str(),
                            lesson.title,
                            serde_json::to_string(&lesson.objectives).unwrap_or_else(|_| "[]".into()),
                            serde_json::to_string(&lesson.prerequisites).unwrap_or_else(|_| "[]".into()),
                            lesson.explanation_md,
                            serde_json::to_string(&lesson.diagrams).unwrap_or_else(|_| "[]".into()),
                            serde_json::to_string(&lesson.examples).unwrap_or_else(|_| "[]".into()),
                            serde_json::to_string(&lesson.variant_tree).unwrap_or_else(|_| "[]".into()),
                            serde_json::to_string(&lesson.activities).unwrap_or_else(|_| "[]".into()),
                            serde_json::to_string(&lesson.references).unwrap_or_else(|_| "[]".into()),
                            lesson.estimated_minutes,
                            lesson.review_status,
                            l_idx as i64,
                        ],
                    )
                    .map_err(db_error)?;
                }
            }
        }
    }

    tx.commit().map_err(db_error)?;
    Ok(report)
}

pub fn validate_edu_package_json(raw_json: &str) -> AppResult<EduValidationReport> {
    if raw_json.len() > 16 * 1024 * 1024 {
        return Err("Pacote educacional excede o limite seguro de 16 MiB.".into());
    }
    let pack: EduPackage = serde_json::from_str(raw_json)
        .map_err(|e| format!("JSON de pacote educacional inválido: {e}"))?;
    validate_edu_package(&pack)
}

pub fn import_edu_package_json(db_path: &Path, raw_json: &str) -> AppResult<EduValidationReport> {
    if raw_json.len() > 16 * 1024 * 1024 {
        return Err("Pacote educacional excede o limite seguro de 16 MiB.".into());
    }
    let pack: EduPackage = serde_json::from_str(raw_json)
        .map_err(|e| format!("JSON de pacote educacional inválido: {e}"))?;
    install_or_update_package(db_path, &pack)
}

pub fn install_builtin_optional_package(
    db_path: &Path,
    package_id: &str,
) -> AppResult<EduValidationReport> {
    ensure_builtin_packages_seeded(db_path)?;
    let pack = builtin_educational_packages()
        .into_iter()
        .find(|p| p.manifest.package_id == package_id)
        .ok_or_else(|| {
            format!("Pacote opcional '{package_id}' não encontrado no catálogo interno.")
        })?;
    install_or_update_package(db_path, &pack)
}

/// Remove os cursos/lições de um pacote para liberar espaço (ex.: Android),
/// preservando 100% do progresso (`edu_lesson_progress`) e do histórico (`edu_activity_attempts`)!
pub fn uninstall_edu_package(db_path: &Path, package_id: &str) -> AppResult<()> {
    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    let origin: Option<String> = tx
        .query_row(
            "SELECT origin FROM edu_packages WHERE package_id = ?1",
            [package_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let Some(origin_str) = origin else {
        return Err("Pacote educacional não encontrado.".into());
    };

    tx.execute(
        "DELETE FROM edu_courses WHERE package_id = ?1",
        [package_id],
    )
    .map_err(db_error)?;

    if origin_str == "builtin_optional" || origin_str == "builtin_core" {
        tx.execute(
            "UPDATE edu_packages SET is_installed = 0, updated_at_ms = ?1 WHERE package_id = ?2",
            params![now_ms(), package_id],
        )
        .map_err(db_error)?;
    } else {
        tx.execute(
            "DELETE FROM edu_packages WHERE package_id = ?1",
            [package_id],
        )
        .map_err(db_error)?;
    }

    tx.commit().map_err(db_error)?;
    Ok(())
}

pub fn export_builtin_package_template_json(package_id: &str) -> AppResult<String> {
    let mut pack = builtin_educational_packages()
        .into_iter()
        .find(|p| p.manifest.package_id == package_id)
        .ok_or_else(|| "Pacote não encontrado para exportação.".to_owned())?;
    pack.manifest.content_sha256 = compute_package_content_sha256(&pack)?;
    serde_json::to_string_pretty(&pack)
        .map_err(|e| format!("Falha ao serializar pacote educacional: {e}"))
}

pub fn list_edu_packages(db_path: &Path) -> AppResult<Vec<EduPackageSummary>> {
    ensure_builtin_packages_seeded(db_path)?;
    let conn = connect(db_path)?;
    let mut st = conn
        .prepare(
            "SELECT p.package_id, p.schema_version, p.version, p.title, p.description, p.domain,
                    p.author, p.license, p.origin, p.language, p.level, p.objectives_json,
                    p.dependencies_json, p.review_status, p.content_sha256, p.size_bytes,
                    p.is_optional, p.is_installed,
                    (SELECT COUNT(*) FROM edu_courses c WHERE c.package_id = p.package_id) AS courses_cnt,
                    (SELECT COUNT(*) FROM edu_lessons l
                       INNER JOIN edu_courses c ON c.course_id = l.course_id
                     WHERE c.package_id = p.package_id) AS lessons_cnt,
                    (SELECT COUNT(*) FROM edu_lessons l
                       INNER JOIN edu_courses c ON c.course_id = l.course_id
                       INNER JOIN edu_lesson_progress pr ON pr.lesson_id = l.lesson_id
                     WHERE c.package_id = p.package_id AND pr.mastery_status = 'mastered') AS mastered_cnt
             FROM edu_packages p
             ORDER BY p.is_optional ASC, p.domain ASC, p.package_id ASC",
        )
        .map_err(db_error)?;

    let iter = st
        .query_map([], |r| {
            let obj_json: String = r.get(11)?;
            let dep_json: String = r.get(12)?;
            Ok(EduPackageSummary {
                package_id: r.get(0)?,
                schema_version: r.get(1)?,
                version: r.get(2)?,
                title: r.get(3)?,
                description: r.get(4)?,
                domain: r.get(5)?,
                author: r.get(6)?,
                license: r.get(7)?,
                origin: r.get(8)?,
                language: r.get(9)?,
                level: r.get(10)?,
                objectives: serde_json::from_str(&obj_json).unwrap_or_default(),
                dependencies: serde_json::from_str(&dep_json).unwrap_or_default(),
                review_status: r.get(13)?,
                content_sha256: r.get(14)?,
                size_bytes: r.get(15)?,
                is_optional: r.get::<_, i64>(16)? != 0,
                is_installed: r.get::<_, i64>(17)? != 0,
                courses_count: r.get::<_, i64>(18)? as usize,
                lessons_count: r.get::<_, i64>(19)? as usize,
                mastered_lessons_count: r.get::<_, i64>(20)? as usize,
            })
        })
        .map_err(db_error)?;
    iter.collect::<Result<Vec<_>, _>>().map_err(db_error)
}

fn load_lesson_progress_row(
    conn: &rusqlite::Connection,
    lesson_id: &str,
) -> AppResult<EduMasteryBreakdown> {
    let now = now_ms();
    let row = conn
        .query_row(
            "SELECT read_completed, exercises_attempted, exercises_passed, exercises_no_hint_passed,
                    unseen_attempted, unseen_passed, srs_state, srs_stability, srs_reps,
                    srs_due_at_ms, srs_scheduled_days, user_notes
             FROM edu_lesson_progress WHERE lesson_id = ?1",
            [lesson_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)? != 0,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, f64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, f64>(10)?,
                    r.get::<_, String>(11)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?;

    if let Some((
        read_completed,
        ex_att,
        ex_pass,
        ex_no_hint,
        un_att,
        un_pass,
        srs_state,
        srs_stab,
        srs_reps,
        srs_due,
        srs_days,
        notes,
    )) = row
    {
        Ok(compute_mastery_breakdown(
            lesson_id,
            read_completed,
            ex_att,
            ex_pass,
            ex_no_hint,
            un_att,
            un_pass,
            &srs_state,
            srs_stab,
            srs_reps,
            srs_due,
            srs_days,
            notes,
            now,
        ))
    } else {
        Ok(compute_mastery_breakdown(
            lesson_id,
            false,
            0,
            0,
            0,
            0,
            0,
            "new",
            0.0,
            0,
            0,
            0.0,
            String::new(),
            now,
        ))
    }
}

pub fn list_edu_courses(
    db_path: &Path,
    domain: Option<&str>,
    level: Option<&str>,
) -> AppResult<Vec<EduCourseOverview>> {
    ensure_builtin_packages_seeded(db_path)?;
    let conn = connect(db_path)?;

    let mut courses_sql = String::from(
        "SELECT c.course_id, c.package_id, c.domain, c.level, c.title, c.summary,
                c.objectives_json, c.prerequisites_json, c.references_json
         FROM edu_courses c
         INNER JOIN edu_packages p ON p.package_id = c.package_id
         WHERE p.is_installed = 1",
    );
    let mut params_vec: Vec<String> = Vec::new();
    if let Some(d) = domain
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all")
    {
        courses_sql.push_str(" AND c.domain = ?");
        params_vec.push(d.to_lowercase());
    }
    if let Some(lv) = level
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all")
    {
        courses_sql.push_str(" AND c.level = ?");
        params_vec.push(lv.to_lowercase());
    }
    courses_sql.push_str(
        " ORDER BY CASE c.level
            WHEN 'basic' THEN 1
            WHEN 'intermediate' THEN 2
            WHEN 'advanced' THEN 3
            WHEN 'competitive' THEN 4
            WHEN 'specialist' THEN 5
            ELSE 6
          END, c.sort_order ASC",
    );

    struct RawCourseRow {
        course_id: String,
        package_id: String,
        dom: String,
        lvl: String,
        title: String,
        summary: String,
        objectives: Vec<String>,
        prerequisites: Vec<String>,
        references: Vec<EduReference>,
    }

    struct RawLessonRow {
        lesson_id: String,
        chapter_id: String,
        chapter_title: String,
        module_id: String,
        module_title: String,
        title: String,
        estimated_minutes: i64,
        activities_json: String,
    }

    let mut st = conn.prepare(&courses_sql).map_err(db_error)?;
    let raw_courses: Vec<RawCourseRow> = st
        .query_map(rusqlite::params_from_iter(&params_vec), |r| {
            let obj: String = r.get(6)?;
            let pre: String = r.get(7)?;
            let refs: String = r.get(8)?;
            Ok(RawCourseRow {
                course_id: r.get(0)?,
                package_id: r.get(1)?,
                dom: r.get(2)?,
                lvl: r.get(3)?,
                title: r.get(4)?,
                summary: r.get(5)?,
                objectives: serde_json::from_str(&obj).unwrap_or_default(),
                prerequisites: serde_json::from_str(&pre).unwrap_or_default(),
                references: serde_json::from_str(&refs).unwrap_or_default(),
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    // Descobre quais cursos já estão 100% dominados para sinalização informativa de pré-requisitos
    let mut mastered_courses: HashSet<String> = HashSet::new();
    {
        let mut st_mc = conn
            .prepare(
                "SELECT l.course_id, COUNT(*) AS tot,
                        SUM(CASE WHEN COALESCE(pr.mastery_status, '') = 'mastered' THEN 1 ELSE 0 END) AS mas
                 FROM edu_lessons l
                 LEFT JOIN edu_lesson_progress pr ON pr.lesson_id = l.lesson_id
                 GROUP BY l.course_id",
            )
            .map_err(db_error)?;
        let rows = st_mc
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .map_err(db_error)?;
        for (cid, tot, mas) in rows.flatten() {
            if tot > 0 && tot == mas {
                mastered_courses.insert(cid);
            }
        }
    }

    let mut out = Vec::with_capacity(raw_courses.len());
    for RawCourseRow {
        course_id,
        package_id,
        dom,
        lvl,
        title,
        summary,
        objectives,
        prerequisites,
        references,
    } in raw_courses
    {
        let mut st_l = conn
            .prepare(
                "SELECT l.lesson_id, l.chapter_id, ch.title, m.module_id, m.title,
                        l.title, l.estimated_minutes, l.activities_json
                 FROM edu_lessons l
                 INNER JOIN edu_chapters ch ON ch.chapter_id = l.chapter_id
                 INNER JOIN edu_modules m ON m.module_id = ch.module_id
                 WHERE l.course_id = ?1
                 ORDER BY m.sort_order ASC, ch.sort_order ASC, l.sort_order ASC",
            )
            .map_err(db_error)?;
        let raw_lessons: Vec<RawLessonRow> = st_l
            .query_map([&course_id], |r| {
                Ok(RawLessonRow {
                    lesson_id: r.get(0)?,
                    chapter_id: r.get(1)?,
                    chapter_title: r.get(2)?,
                    module_id: r.get(3)?,
                    module_title: r.get(4)?,
                    title: r.get(5)?,
                    estimated_minutes: r.get(6)?,
                    activities_json: r.get(7)?,
                })
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;

        let mut lessons = Vec::with_capacity(raw_lessons.len());
        let mut mastered_lessons = 0usize;
        let mut score_sum = 0.0f64;

        for RawLessonRow {
            lesson_id: lid,
            chapter_id: chid,
            chapter_title: chtitle,
            module_id: mid,
            module_title: mtitle,
            title: ltitle,
            estimated_minutes: est_min,
            activities_json: acts_json,
        } in raw_lessons
        {
            let acts: Vec<EduActivity> = serde_json::from_str(&acts_json).unwrap_or_default();
            let unseen_cnt = acts.iter().filter(|a| a.is_unseen).count();
            let prog = load_lesson_progress_row(&conn, &lid)?;
            if prog.mastery_status == "mastered" {
                mastered_lessons += 1;
            }
            score_sum += prog.mastery_score;
            lessons.push(EduLessonOverview {
                lesson_id: lid,
                chapter_id: chid,
                chapter_title: chtitle,
                module_id: mid,
                module_title: mtitle,
                course_id: course_id.clone(),
                domain: dom.clone(),
                level: lvl.clone(),
                title: ltitle,
                estimated_minutes: est_min,
                activities_count: acts.len(),
                unseen_activities_count: unseen_cnt,
                mastery_score: prog.mastery_score,
                mastery_status: prog.mastery_status,
                is_due_for_review: prog.is_due_for_review,
            });
        }

        let total_lessons = lessons.len();
        let avg_mastery = if total_lessons > 0 {
            ((score_sum / total_lessons as f64) * 10.0).round() / 10.0
        } else {
            0.0
        };
        let prerequisites_met = prerequisites.iter().all(|p| mastered_courses.contains(p));

        out.push(EduCourseOverview {
            course_id,
            package_id,
            domain: dom,
            level_label: level_label(&lvl),
            level: lvl,
            title,
            summary,
            objectives,
            prerequisites,
            prerequisites_met,
            references,
            lessons,
            total_lessons,
            mastered_lessons,
            avg_mastery_score: avg_mastery,
        });
    }

    Ok(out)
}

pub fn get_edu_lesson_detail(db_path: &Path, lesson_id: &str) -> AppResult<EduLessonDetail> {
    ensure_builtin_packages_seeded(db_path)?;
    let conn = connect(db_path)?;
    let row = conn
        .query_row(
            "SELECT course_id, domain, level, title, objectives_json, prerequisites_json,
                    explanation_md, diagrams_json, examples_json, variant_tree_json,
                    activities_json, references_json, estimated_minutes, review_status
             FROM edu_lessons WHERE lesson_id = ?1",
            [lesson_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, String>(11)?,
                    r.get::<_, i64>(12)?,
                    r.get::<_, String>(13)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?;

    let Some((
        course_id,
        domain,
        level,
        title,
        obj_j,
        pre_j,
        explanation_md,
        diag_j,
        ex_j,
        vt_j,
        act_j,
        ref_j,
        estimated_minutes,
        review_status,
    )) = row
    else {
        return Err(format!(
            "Lição '{lesson_id}' não encontrada (verifique se o pacote está instalado)."
        ));
    };

    let prerequisites: Vec<String> = serde_json::from_str(&pre_j).unwrap_or_default();
    let lesson = EduLesson {
        lesson_id: lesson_id.to_owned(),
        title,
        objectives: serde_json::from_str(&obj_j).unwrap_or_default(),
        prerequisites: prerequisites.clone(),
        explanation_md,
        diagrams: serde_json::from_str::<Vec<EduDiagram>>(&diag_j).unwrap_or_default(),
        examples: serde_json::from_str::<Vec<EduExampleGame>>(&ex_j).unwrap_or_default(),
        variant_tree: serde_json::from_str::<Vec<EduVariantNode>>(&vt_j).unwrap_or_default(),
        activities: serde_json::from_str::<Vec<EduActivity>>(&act_j).unwrap_or_default(),
        references: serde_json::from_str::<Vec<EduReference>>(&ref_j).unwrap_or_default(),
        estimated_minutes,
        review_status,
    };

    let progress = load_lesson_progress_row(&conn, lesson_id)?;

    let mut st_att = conn
        .prepare(
            "SELECT id, lesson_id, activity_id, activity_kind, is_unseen, passed, used_hint,
                    submitted_answer, elapsed_ms, score_pct, attempted_at_ms
             FROM edu_activity_attempts
             WHERE lesson_id = ?1
             ORDER BY attempted_at_ms DESC, id DESC
             LIMIT 25",
        )
        .map_err(db_error)?;
    let recent_attempts: Vec<EduAttemptRecord> = st_att
        .query_map([lesson_id], |r| {
            Ok(EduAttemptRecord {
                id: r.get(0)?,
                lesson_id: r.get(1)?,
                activity_id: r.get(2)?,
                activity_kind: r.get(3)?,
                is_unseen: r.get::<_, i64>(4)? != 0,
                passed: r.get::<_, i64>(5)? != 0,
                used_hint: r.get::<_, i64>(6)? != 0,
                submitted_answer: r.get(7)?,
                elapsed_ms: r.get(8)?,
                score_pct: r.get(9)?,
                attempted_at_ms: r.get(10)?,
            })
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let mut prerequisite_notes = Vec::new();
    for pre_id in &prerequisites {
        let p = load_lesson_progress_row(&conn, pre_id)?;
        if p.mastery_status != "mastered" {
            prerequisite_notes.push(format!(
                "Pré-requisito recomendado ainda não dominado: '{pre_id}' (acesso voluntário liberado)."
            ));
        }
    }

    Ok(EduLessonDetail {
        lesson,
        course_id,
        domain,
        level,
        progress,
        recent_attempts,
        prerequisite_notes,
    })
}

/// Marca leitura concluída — NUNCA marca a lição como dominada (teto de 15% e status `reading`).
pub fn mark_edu_lesson_read(db_path: &Path, lesson_id: &str) -> AppResult<EduMasteryBreakdown> {
    let ts = now_ms();
    let conn = connect(db_path)?;
    conn.execute(
        "INSERT INTO edu_lesson_progress (lesson_id, read_completed, mastery_score, mastery_status, updated_at_ms)
         VALUES (?1, 1, 15.0, 'reading', ?2)
         ON CONFLICT(lesson_id) DO UPDATE SET
            read_completed = 1,
            updated_at_ms = excluded.updated_at_ms",
        params![lesson_id, ts],
    )
    .map_err(db_error)?;

    let breakdown = load_lesson_progress_row(&conn, lesson_id)?;
    conn.execute(
        "UPDATE edu_lesson_progress SET mastery_score = ?1, mastery_status = ?2, updated_at_ms = ?3 WHERE lesson_id = ?4",
        params![breakdown.mastery_score, breakdown.mastery_status, ts, lesson_id],
    )
    .map_err(db_error)?;
    Ok(breakdown)
}

pub fn save_edu_lesson_notes(
    db_path: &Path,
    lesson_id: &str,
    notes: &str,
) -> AppResult<EduMasteryBreakdown> {
    let ts = now_ms();
    let conn = connect(db_path)?;
    conn.execute(
        "INSERT INTO edu_lesson_progress (lesson_id, user_notes, updated_at_ms)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(lesson_id) DO UPDATE SET
            user_notes = excluded.user_notes,
            updated_at_ms = excluded.updated_at_ms",
        params![lesson_id, notes.trim(), ts],
    )
    .map_err(db_error)?;
    load_lesson_progress_row(&conn, lesson_id)
}

/// Avalia uma tentativa de atividade pedagógica, registra histórico completo, atualiza
/// o agendador FSRS-5 e recalcula o domínio de 4 pilares da lição.
pub fn submit_edu_activity_attempt(
    db_path: &Path,
    req: SubmitActivityAttemptRequest,
) -> AppResult<SubmitActivityAttemptResult> {
    let detail = get_edu_lesson_detail(db_path, &req.lesson_id)?;
    let activity = detail
        .lesson
        .activities
        .iter()
        .find(|a| a.activity_id == req.activity_id)
        .ok_or_else(|| format!("Atividade '{}' não encontrada na lição.", req.activity_id))?;

    let effective_hint = if !activity.allow_hint {
        false
    } else {
        req.used_hint
    };

    let (passed, submitted_answer, feedback) = if !activity.expected_moves_uci.is_empty() {
        let played: Vec<String> = req
            .played_moves_uci
            .iter()
            .map(|m| m.trim().to_lowercase())
            .filter(|m| !m.is_empty())
            .collect();
        if played.is_empty() {
            return Err("Informe ao menos um lance UCI para submeter esta atividade.".into());
        }
        // Valida legalidade do primeiro lance na posição da atividade
        if let Some(ref fen) = activity.fen {
            let board = validate_fen(fen)?;
            let first_legal = parse_uci_move(&board, &played[0])
                .map(|mv| board.is_legal(mv))
                .unwrap_or(false);
            if !first_legal {
                return Err(format!("O lance '{}' é ilegal nesta posição.", played[0]));
            }
        }

        let exact_match = played == activity.expected_moves_uci
            || (activity.expected_moves_uci.len() == 1
                && played[0] == activity.expected_moves_uci[0]);
        let alt_match = activity
            .equivalent_first_moves_uci
            .iter()
            .any(|alt| alt.eq_ignore_ascii_case(&played[0]));

        if exact_match || alt_match {
            (
                true,
                played.join(" "),
                if alt_match && !exact_match {
                    "Excelente! Lance equivalente igualmente vencedor aceito.".into()
                } else {
                    "Correto! Solução verificada com sucesso.".into()
                },
            )
        } else {
            (
                false,
                played.join(" "),
                format!(
                    "Lance '{}' não corresponde à continuação mais precisa. Revise o motivo pedagógico e tente novamente.",
                    played.join(" ")
                ),
            )
        }
    } else if !activity.options.is_empty() {
        let selected = req
            .selected_option_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Selecione uma alternativa antes de enviar.".to_owned())?;
        let ok = activity.correct_option_id.as_deref() == Some(selected);
        let chosen_rationale = activity
            .options
            .iter()
            .find(|o| o.id == selected)
            .map(|o| o.rationale.clone())
            .unwrap_or_default();
        (
            ok,
            selected.to_owned(),
            if ok {
                format!("Correto! {chosen_rationale}")
            } else {
                format!("Ainda não: {chosen_rationale}")
            },
        )
    } else {
        (
            true,
            "completed".into(),
            "Atividade concluída com sucesso.".into(),
        )
    };

    let score_pct = if passed {
        if effective_hint {
            75.0
        } else {
            100.0
        }
    } else {
        0.0
    };

    let ts = now_ms();
    let mut conn = connect(db_path)?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;

    tx.execute(
        "INSERT INTO edu_activity_attempts (
            lesson_id, activity_id, activity_kind, is_unseen, passed, used_hint,
            submitted_answer, elapsed_ms, score_pct, attempted_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            req.lesson_id,
            req.activity_id,
            activity.kind.as_str(),
            i64::from(activity.is_unseen),
            i64::from(passed),
            i64::from(effective_hint),
            submitted_answer,
            req.elapsed_ms.max(0),
            score_pct,
            ts,
        ],
    )
    .map_err(db_error)?;

    // Carrega ou inicializa registro de progresso
    let current = tx
        .query_row(
            "SELECT read_completed, exercises_attempted, exercises_passed, exercises_no_hint_passed,
                    unseen_attempted, unseen_passed, srs_state, srs_stability, srs_difficulty,
                    srs_reps, srs_lapses, srs_last_review_ms, user_notes
             FROM edu_lesson_progress WHERE lesson_id = ?1",
            [&req.lesson_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)? != 0,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, f64>(7)?,
                    r.get::<_, f64>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, i64>(10)?,
                    r.get::<_, Option<i64>>(11)?,
                    r.get::<_, String>(12)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?
        .unwrap_or((
            false,
            0,
            0,
            0,
            0,
            0,
            "new".into(),
            0.0,
            5.0,
            0,
            0,
            None,
            String::new(),
        ));

    let (
        read_completed,
        mut ex_att,
        mut ex_pass,
        mut ex_no_hint,
        mut un_att,
        mut un_pass,
        srs_state,
        srs_stab,
        srs_diff,
        srs_reps,
        srs_lapses,
        srs_last_rev,
        user_notes,
    ) = current;

    if activity.is_unseen {
        un_att += 1;
        if passed {
            un_pass += 1;
        }
    } else {
        ex_att += 1;
        if passed {
            ex_pass += 1;
            if !effective_hint {
                ex_no_hint += 1;
            }
        }
    }

    // Atualiza FSRS-5 quando for prova/posição inédita, revisão espaçada ou acerto/erro prático relevante
    let (next_state, next_stab, next_diff, next_reps, next_lapses, next_due, next_days) =
        if req.is_spaced_review || activity.is_unseen || srs_reps == 0 || !passed {
            step_lesson_fsrs(
                &srs_state,
                srs_stab,
                srs_diff,
                srs_reps,
                srs_lapses,
                srs_last_rev,
                passed,
                effective_hint,
                activity.is_unseen,
                ts,
            )
        } else {
            (
                srs_state,
                srs_stab,
                srs_diff,
                srs_reps,
                srs_lapses,
                ts + 86_400_000,
                1.0,
            )
        };

    let breakdown = compute_mastery_breakdown(
        &req.lesson_id,
        read_completed,
        ex_att,
        ex_pass,
        ex_no_hint,
        un_att,
        un_pass,
        &next_state,
        next_stab,
        next_reps,
        next_due,
        next_days,
        user_notes.clone(),
        ts,
    );

    tx.execute(
        "INSERT INTO edu_lesson_progress (
            lesson_id, read_completed, exercises_attempted, exercises_passed,
            exercises_no_hint_passed, unseen_attempted, unseen_passed,
            mastery_score, mastery_status, srs_state, srs_stability, srs_difficulty,
            srs_reps, srs_lapses, srs_due_at_ms, srs_last_review_ms, srs_scheduled_days,
            user_notes, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)
         ON CONFLICT(lesson_id) DO UPDATE SET
            read_completed = excluded.read_completed,
            exercises_attempted = excluded.exercises_attempted,
            exercises_passed = excluded.exercises_passed,
            exercises_no_hint_passed = excluded.exercises_no_hint_passed,
            unseen_attempted = excluded.unseen_attempted,
            unseen_passed = excluded.unseen_passed,
            mastery_score = excluded.mastery_score,
            mastery_status = excluded.mastery_status,
            srs_state = excluded.srs_state,
            srs_stability = excluded.srs_stability,
            srs_difficulty = excluded.srs_difficulty,
            srs_reps = excluded.srs_reps,
            srs_lapses = excluded.srs_lapses,
            srs_due_at_ms = excluded.srs_due_at_ms,
            srs_last_review_ms = excluded.srs_last_review_ms,
            srs_scheduled_days = excluded.srs_scheduled_days,
            user_notes = excluded.user_notes,
            updated_at_ms = excluded.updated_at_ms",
        params![
            req.lesson_id,
            i64::from(read_completed),
            ex_att,
            ex_pass,
            ex_no_hint,
            un_att,
            un_pass,
            breakdown.mastery_score,
            breakdown.mastery_status,
            next_state,
            next_stab,
            next_diff,
            next_reps,
            next_lapses,
            next_due,
            ts,
            next_days,
            user_notes,
            ts,
        ],
    )
    .map_err(db_error)?;

    tx.commit().map_err(db_error)?;

    Ok(SubmitActivityAttemptResult {
        passed,
        score_pct,
        feedback,
        explanation: activity.explanation.clone(),
        progress: breakdown,
    })
}

/// Lista lições educacionais vencidas ou pendentes de confirmação de retenção FSRS-5.
pub fn list_due_edu_reviews(db_path: &Path) -> AppResult<Vec<EduLessonOverview>> {
    let all_courses = list_edu_courses(db_path, None, None)?;
    let mut due = Vec::new();
    for c in all_courses {
        for l in c.lessons {
            if l.is_due_for_review || l.mastery_status == "needs_retention" {
                due.push(l);
            }
        }
    }
    Ok(due)
}

pub fn get_diagnostic_assessment_questions() -> Vec<EduDiagnosticQuestion> {
    diagnostic_questions().into_iter().map(|(q, _)| q).collect()
}

pub fn submit_diagnostic_assessment(
    db_path: &Path,
    answers: Vec<EduDiagnosticAnswer>,
) -> AppResult<EduDiagnosticResult> {
    let questions = diagnostic_questions();
    let answer_map: HashMap<String, String> = answers
        .iter()
        .map(|a| (a.question_id.clone(), a.selected_option_id.clone()))
        .collect();

    let mut total_correct = 0usize;
    let total_q = questions.len();
    let mut domain_scores = Vec::with_capacity(total_q);

    for (q, correct_id) in &questions {
        let is_ok = answer_map
            .get(&q.question_id)
            .map(|s| s == correct_id)
            .unwrap_or(false);
        if is_ok {
            total_correct += 1;
        }
        let rec_level = if is_ok {
            q.target_level.clone()
        } else {
            "basic".to_owned()
        };
        domain_scores.push(EduDiagnosticDomainScore {
            domain: q.domain.clone(),
            correct: usize::from(is_ok),
            total: 1,
            recommended_level: rec_level,
        });
    }

    let pct = if total_q > 0 {
        ((total_correct as f64 / total_q as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };
    let overall = if total_correct >= 5 {
        "competitive"
    } else if total_correct == 4 {
        "advanced"
    } else if total_correct >= 2 {
        "intermediate"
    } else {
        "basic"
    };

    let summary = format!(
        "Diagnóstico concluído: {total_correct}/{total_q} acertos ({pct:.1}%). Nível inicial recomendado: {}. Todos os níveis permanecem abertos para estudo voluntário.",
        level_label(overall)
    );
    let ts = now_ms();
    let conn = connect(db_path)?;
    conn.execute(
        "INSERT INTO edu_diagnostic_assessments
            (overall_recommended_level, domain_levels_json, answers_json, total_score_pct, summary, taken_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            overall,
            serde_json::to_string(&domain_scores).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&answer_map).unwrap_or_else(|_| "{}".into()),
            pct,
            summary,
            ts,
        ],
    )
    .map_err(db_error)?;
    let id = conn.last_insert_rowid();

    Ok(EduDiagnosticResult {
        id,
        overall_recommended_level: overall.to_owned(),
        overall_recommended_label: level_label(overall),
        total_score_pct: pct,
        domain_scores,
        summary,
        voluntary_access_note:
            "Esta recomendação orienta seu ponto de partida, mas não bloqueia o acesso voluntário a nenhum nível (Básico ao Especialista)."
                .into(),
        taken_at_ms: ts,
    })
}

pub fn get_latest_diagnostic_assessment(db_path: &Path) -> AppResult<Option<EduDiagnosticResult>> {
    let conn = connect(db_path)?;
    let row = conn
        .query_row(
            "SELECT id, overall_recommended_level, domain_levels_json, total_score_pct, summary, taken_at_ms
             FROM edu_diagnostic_assessments
             ORDER BY taken_at_ms DESC, id DESC
             LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?;

    let Some((id, overall, dom_json, pct, summary, ts)) = row else {
        return Ok(None);
    };
    let domain_scores: Vec<EduDiagnosticDomainScore> =
        serde_json::from_str(&dom_json).unwrap_or_default();
    Ok(Some(EduDiagnosticResult {
        id,
        overall_recommended_label: level_label(&overall),
        overall_recommended_level: overall,
        total_score_pct: pct,
        domain_scores,
        summary,
        voluntary_access_note:
            "Esta recomendação orienta seu ponto de partida, mas não bloqueia o acesso voluntário a nenhum nível (Básico ao Especialista)."
                .into(),
        taken_at_ms: ts,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_educational_packages_pass_full_chess_and_editorial_validation() {
        let packs = builtin_educational_packages();
        assert_eq!(packs.len(), 6);
        for pack in &packs {
            let report = validate_edu_package(pack).unwrap();
            assert!(
                report.valid,
                "Pacote '{}' falhou na validação: {:?}",
                pack.manifest.package_id, report.errors
            );
            assert!(report.lessons_count >= 1);
            assert!(report.verified_positions >= 1);
        }
    }

    #[test]
    fn all_diagnostic_questions_have_valid_fens() {
        for (q, correct_id) in diagnostic_questions() {
            assert!(
                validate_fen(&q.fen).is_ok(),
                "FEN inválida em {}",
                q.question_id
            );
            assert!(q.options.iter().any(|o| o.id == correct_id));
        }
    }
}
