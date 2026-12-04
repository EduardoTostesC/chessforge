use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

use cozy_chess::{util::parse_uci_move, Color};
use rusqlite::{params, OptionalExtension};

use crate::{
    analysis::{
        cache::now_ms,
        pgn_parser::{move_to_san, move_to_standard_uci},
    },
    engine::{validate_fen, EngineSlot, Options, Score, SearchPriority, SearchRequest},
    persistence::{connect, db_error, settings as load_settings},
    AppResult,
};

use super::{
    academy_schema::{
        CreateEditorialItemRequest, OpeningAcademyOverview, OpeningCourseDetail,
        OpeningCourseProgressView, OpeningCourseSummary, OpeningEditorialGoalStatus,
        OpeningEditorialItem, OpeningPracticePrompt, OpeningPracticeRequest,
        RealPlayedOpeningSummary, RepertoireComparisonReport, RepertoireGapItem,
        SubmitOpeningPracticeMoveRequest, SubmitOpeningPracticeMoveResult,
    },
    book::{opening_book, repertoire_pos_key, OPENINGS_DATASET_COMMIT, OPENINGS_DATASET_LICENSE},
    catalog_37::{
        all_opening_families, build_course_detail, count_lichess_book_entries_for_family,
        find_opening_family, group_label_pt, replay_pgn_verified, FamilySpec, THEORY_REVIEWED_ON,
    },
    explorer::ensure_games_opening_indexed,
    fsrs::{schedule_review, FsrsCardState, FsrsRating, SrsState, DEFAULT_DESIRED_RETENTION},
    repertoire::load_repertoire_tree,
};

const TARGET_LESSONS: usize = 5;
const TARGET_MODEL_GAMES: usize = 5;
const TARGET_EXERCISES: usize = 20;
const DAY_MS: f64 = 86_400_000.0;

fn map_opening_name_to_academy_slug(opening_name: &str, eco: &str) -> Option<&'static str> {
    let low = opening_name.to_ascii_lowercase();
    if low.contains("italian")
        || low.contains("giuoco")
        || low.contains("two knights")
        || low.contains("evans gambit")
    {
        return Some("italian");
    }
    if low.contains("ruy lopez") || low.contains("spanish") {
        return Some("ruy_lopez");
    }
    if low.contains("scotch") {
        return Some("scotch");
    }
    if low.contains("vienna") {
        return Some("vienna");
    }
    if low.contains("four knights") {
        return Some("four_knights");
    }
    if low.contains("king's gambit") {
        return Some("kings_gambit");
    }
    if low.contains("russian game") || low.contains("petrov") {
        return Some("petrov");
    }
    if low.contains("philidor") {
        return Some("philidor");
    }
    if low.contains("sicilian") {
        return Some("sicilian");
    }
    if low.contains("french") {
        return Some("french");
    }
    if low.contains("caro-kann") {
        return Some("caro_kann");
    }
    if low.contains("scandinavian") {
        return Some("scandinavian");
    }
    if low.contains("pirc") {
        return Some("pirc");
    }
    if low.contains("modern defense") {
        return Some("modern");
    }
    if low.contains("alekhine") {
        return Some("alekhine");
    }
    if low.contains("queen's gambit accepted") {
        return Some("qga");
    }
    if low.contains("semi-slav") {
        return Some("semi_slav");
    }
    if low.contains("slav") {
        return Some("slav");
    }
    if low.contains("queen's gambit declined") {
        return Some("qgd");
    }
    if low.contains("catalan") {
        return Some("catalan");
    }
    if low.contains("london") {
        return Some("london");
    }
    if low.contains("colle") {
        return Some("colle");
    }
    if low.contains("torre") {
        return Some("torre");
    }
    if low.contains("trompowsky") {
        return Some("trompowsky");
    }
    if low.contains("king's indian defense") {
        return Some("kings_indian");
    }
    if low.contains("king's indian attack") {
        return Some("kia");
    }
    if low.contains("queen's indian") {
        return Some("queens_indian");
    }
    if low.contains("nimzo-indian") {
        return Some("nimzo_indian");
    }
    if low.contains("grünfeld") || low.contains("grunfeld") {
        return Some("grunfeld");
    }
    if low.contains("bogo-indian") {
        return Some("bogo_indian");
    }
    if low.contains("benko") {
        return Some("benko");
    }
    if low.contains("benoni") {
        return Some("benoni");
    }
    if low.contains("dutch") {
        return Some("dutch");
    }
    if low.contains("english") {
        return Some("english");
    }
    if low.contains("réti") || low.contains("reti") {
        return Some("reti");
    }
    if low.contains("bird") {
        return Some("bird");
    }
    if low.contains("larsen") || low.contains("nimzo-larsen") {
        return Some("larsen");
    }
    let e = eco.trim().to_ascii_uppercase();
    if e.starts_with("B2")
        || e.starts_with("B3")
        || e.starts_with("B4")
        || e.starts_with("B5")
        || e.starts_with("B6")
        || e.starts_with("B7")
        || e.starts_with("B8")
        || e.starts_with("B9")
    {
        return Some("sicilian");
    }
    if e.starts_with("C6") || e.starts_with("C7") || e.starts_with("C8") || e.starts_with("C9") {
        return Some("ruy_lopez");
    }
    if e.starts_with("C5") {
        return Some("italian");
    }
    None
}

fn default_progress_view(slug: &str) -> OpeningCourseProgressView {
    OpeningCourseProgressView {
        opening_slug: slug.to_owned(),
        studied_levels: Vec::new(),
        completed_lessons: 0,
        exercises_attempted: 0,
        exercises_passed: 0,
        exercises_no_hint_passed: 0,
        mastery_exam_passed: false,
        mastery_score: 0.0,
        mastery_status: "not_started".to_owned(),
        srs_state: "new".to_owned(),
        srs_stability: 0.0,
        srs_reps: 0,
        srs_scheduled_days: 0.0,
        is_due_for_review: false,
        user_notes: String::new(),
    }
}

fn load_progress_view(
    conn: &rusqlite::Connection,
    slug: &str,
    now: i64,
) -> AppResult<OpeningCourseProgressView> {
    let row = conn
        .query_row(
            "SELECT studied_levels_json, completed_lessons, exercises_attempted, exercises_passed,
                    exercises_no_hint_passed, mastery_exam_passed, mastery_score, mastery_status,
                    srs_state, srs_stability, srs_reps, srs_due_at_ms, srs_scheduled_days, user_notes
             FROM opening_course_progress
             WHERE opening_slug = ?1",
            params![slug],
            |r| {
                let levels_json: String = r.get(0)?;
                let studied_levels: Vec<String> =
                    serde_json::from_str(&levels_json).unwrap_or_default();
                let srs_reps: i64 = r.get(10)?;
                let srs_due_at_ms: i64 = r.get(11)?;
                Ok(OpeningCourseProgressView {
                    opening_slug: slug.to_owned(),
                    studied_levels,
                    completed_lessons: r.get(1)?,
                    exercises_attempted: r.get(2)?,
                    exercises_passed: r.get(3)?,
                    exercises_no_hint_passed: r.get(4)?,
                    mastery_exam_passed: r.get::<_, i64>(5)? != 0,
                    mastery_score: r.get(6)?,
                    mastery_status: r.get(7)?,
                    srs_state: r.get(8)?,
                    srs_stability: r.get(9)?,
                    srs_reps,
                    srs_scheduled_days: r.get(12)?,
                    is_due_for_review: srs_reps > 0 && srs_due_at_ms <= now,
                    user_notes: r.get(13)?,
                })
            },
        )
        .optional()
        .map_err(db_error)?;
    Ok(row.unwrap_or_else(|| default_progress_view(slug)))
}

fn recompute_mastery(
    studied_levels_count: usize,
    exercises_passed: i64,
    exercises_no_hint_passed: i64,
    mastery_exam_passed: bool,
    srs_reps: i64,
    srs_stability: f64,
) -> (f64, &'static str) {
    let study_part = ((studied_levels_count.min(4) as f64) / 4.0) * 30.0;
    let exercise_part = ((exercises_passed.min(5) as f64) / 5.0) * 30.0;
    let exam_part = if mastery_exam_passed { 25.0 } else { 0.0 };
    let retention_part = if srs_reps >= 2 && srs_stability >= 2.0 {
        15.0
    } else if srs_reps >= 1 {
        7.5
    } else {
        0.0
    };
    let score = (study_part + exercise_part + exam_part + retention_part).clamp(0.0, 100.0);
    let status = if score <= 0.0 {
        "not_started"
    } else if mastery_exam_passed && exercises_no_hint_passed >= 1 && srs_reps >= 2 {
        "mastered"
    } else if mastery_exam_passed && srs_reps < 2 {
        "needs_retention"
    } else if exercises_passed >= 1 {
        "practicing"
    } else {
        "studying"
    };
    ((score * 10.0).round() / 10.0, status)
}

fn load_editorial_goal_status(
    conn: &rusqlite::Connection,
    spec: &FamilySpec,
) -> AppResult<OpeningEditorialGoalStatus> {
    let mut pub_lessons = 0usize;
    let mut pub_games = 0usize;
    let mut pub_exercises = 0usize;
    let mut published_total = 0usize;
    let mut draft_total = 0usize;

    let mut stmt = conn
        .prepare(
            "SELECT item_kind, status, COUNT(*)
             FROM opening_editorial_items
             WHERE opening_slug = ?1
             GROUP BY item_kind, status",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(params![spec.slug], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)? as usize,
            ))
        })
        .map_err(db_error)?;

    for item in rows {
        let (kind, status, count) = item.map_err(db_error)?;
        if status == "published" {
            published_total += count;
            match kind.as_str() {
                "lesson" | "variant_note" => pub_lessons += count,
                "model_game" => pub_games += count,
                "exercise" => pub_exercises += count,
                _ => {}
            }
        } else if status != "rejected" {
            draft_total += count;
        }
    }

    // Conteúdo nativo já entregue pelo currículo verificado + itens publicados no fluxo editorial
    let builtin_lessons = 4usize; // 4 níveis estruturados (Básico, Intermediário, Avançado, Competitivo)
    let builtin_games = spec.subvariants.len();
    let builtin_exercises = spec.subvariants.len() + 1; // 1 por variante + 1 armadilha/refutação

    Ok(OpeningEditorialGoalStatus {
        opening_slug: spec.slug.to_owned(),
        target_lessons: TARGET_LESSONS,
        current_lessons: builtin_lessons + pub_lessons,
        target_model_games: TARGET_MODEL_GAMES,
        current_model_games: builtin_games + pub_games,
        target_exercises: TARGET_EXERCISES,
        current_exercises: builtin_exercises + pub_exercises,
        published_editorial_items: published_total,
        draft_editorial_items: draft_total,
        quality_notice: "Metas numéricas iniciais (5 lições, 5 partidas modelo e 20 exercícios relevantes por abertura) orientam a expansão curatorial, mas nunca substituem validação técnica em engine nem revisão pedagógica.".into(),
    })
}

pub fn get_opening_academy_overview(path: &Path) -> AppResult<OpeningAcademyOverview> {
    let _ = ensure_games_opening_indexed(path);
    let conn = connect(path)?;
    let now = now_ms();

    // Mapa de jogos reais do usuário por família da academia
    let mut real_counts: HashMap<&'static str, usize> = HashMap::new();
    let mut gstmt = conn
        .prepare("SELECT eco, opening_name FROM game_opening_index")
        .map_err(db_error)?;
    let grows = gstmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(db_error)?;
    for row in grows {
        let (eco, name) = row.map_err(db_error)?;
        if let Some(slug) = map_opening_name_to_academy_slug(&name, &eco) {
            *real_counts.entry(slug).or_insert(0) += 1;
        }
    }

    let families = all_opening_families();
    let mut courses = Vec::with_capacity(families.len());
    let mut total_subvariants = 0usize;

    for spec in families {
        let (resulting_fen, _, _, _, _) = replay_pgn_verified(spec.initial_pgn)?;
        let prog = load_progress_view(&conn, spec.slug, now)?;
        total_subvariants += spec.subvariants.len();
        courses.push(OpeningCourseSummary {
            slug: spec.slug.to_owned(),
            name: spec.name.to_owned(),
            group: spec.group.to_owned(),
            group_label: group_label_pt(spec.group).to_owned(),
            eco_range: spec.eco_range.to_owned(),
            initial_pgn: spec.initial_pgn.to_owned(),
            resulting_fen,
            summary: spec.intro.to_owned(),
            subvariants_count: spec.subvariants.len(),
            subvariant_names: spec.subvariants.iter().map(|s| s.name.to_owned()).collect(),
            exercises_count: spec.subvariants.len() + 1,
            theory_reviewed_on: THEORY_REVIEWED_ON.to_owned(),
            mastery_status: prog.mastery_status,
            mastery_score: prog.mastery_score,
            user_real_games_count: real_counts.get(spec.slug).copied().unwrap_or(0),
            lichess_book_entries_count: count_lichess_book_entries_for_family(spec),
        });
    }

    let due_line_reviews_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM opening_line_retention WHERE srs_due_at_ms <= ?1",
            params![now],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let editorial_published_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM opening_editorial_items WHERE status = 'published'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let editorial_draft_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM opening_editorial_items WHERE status IN ('draft', 'auto_validated', 'under_review')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let book = opening_book();
    Ok(OpeningAcademyOverview {
        total_families: families.len(),
        total_subvariants,
        lichess_book_entries: book.entry_count(),
        lichess_book_license: OPENINGS_DATASET_LICENSE.to_owned(),
        lichess_book_commit: OPENINGS_DATASET_COMMIT.to_owned(),
        courses,
        due_line_reviews_count: due_line_reviews_count.max(0) as usize,
        editorial_published_count: editorial_published_count.max(0) as usize,
        editorial_draft_count: editorial_draft_count.max(0) as usize,
        curriculum_expansion_note: "Currículo inicial cobre integralmente as 37 famílias obrigatórias e suas subvariantes nomeadas; novas famílias, subvariantes, partidas modelo e exercícios podem ser expandidos pelo pipeline editorial (rascunho -> validação automática -> revisão -> publicado) e pacotes educacionais cf-edu-pack-v1.".into(),
    })
}

pub fn get_opening_course_detail(path: &Path, slug: &str) -> AppResult<OpeningCourseDetail> {
    let spec = find_opening_family(slug)
        .ok_or_else(|| format!("Família de abertura não encontrada na academia: '{slug}'."))?;
    let conn = connect(path)?;
    let now = now_ms();
    let progress = load_progress_view(&conn, spec.slug, now)?;
    let goals = load_editorial_goal_status(&conn, spec)?;
    build_course_detail(spec, progress, goals)
}

pub fn mark_opening_level_studied(
    path: &Path,
    slug: &str,
    level: &str,
) -> AppResult<OpeningCourseProgressView> {
    let spec = find_opening_family(slug)
        .ok_or_else(|| format!("Família de abertura desconhecida: '{slug}'."))?;
    let norm_level = level.trim().to_ascii_lowercase();
    if !matches!(
        norm_level.as_str(),
        "basic" | "intermediate" | "advanced" | "competitive"
    ) {
        return Err("Nível inválido. Utilize basic, intermediate, advanced ou competitive.".into());
    }
    let conn = connect(path)?;
    let now = now_ms();
    let current = load_progress_view(&conn, spec.slug, now)?;
    let mut levels = current.studied_levels;
    if !levels.contains(&norm_level) {
        levels.push(norm_level);
    }
    let completed_lessons = (levels.len() as i64).max(current.completed_lessons);
    let (score, status) = recompute_mastery(
        levels.len(),
        current.exercises_passed,
        current.exercises_no_hint_passed,
        current.mastery_exam_passed,
        current.srs_reps,
        current.srs_stability,
    );
    let levels_json = serde_json::to_string(&levels).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "INSERT INTO opening_course_progress (
            opening_slug, studied_levels_json, completed_lessons, mastery_score, mastery_status, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(opening_slug) DO UPDATE SET
            studied_levels_json = excluded.studied_levels_json,
            completed_lessons = excluded.completed_lessons,
            mastery_score = excluded.mastery_score,
            mastery_status = excluded.mastery_status,
            updated_at_ms = excluded.updated_at_ms",
        params![spec.slug, levels_json, completed_lessons, score, status, now],
    )
    .map_err(db_error)?;
    load_progress_view(&conn, spec.slug, now)
}

pub fn save_opening_course_notes(
    path: &Path,
    slug: &str,
    notes: &str,
) -> AppResult<OpeningCourseProgressView> {
    let spec = find_opening_family(slug)
        .ok_or_else(|| format!("Família de abertura desconhecida: '{slug}'."))?;
    let trimmed = notes.trim();
    if trimmed.len() > 8000 {
        return Err("As anotações da abertura devem ter no máximo 8.000 caracteres.".into());
    }
    let conn = connect(path)?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO opening_course_progress (opening_slug, user_notes, updated_at_ms)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(opening_slug) DO UPDATE SET
            user_notes = excluded.user_notes,
            updated_at_ms = excluded.updated_at_ms",
        params![spec.slug, trimmed, now],
    )
    .map_err(db_error)?;
    load_progress_view(&conn, spec.slug, now)
}

fn modality_matches_scope(normalized_modality: &str, scope: &str) -> bool {
    match scope {
        "all" => true,
        "blitz" => normalized_modality.eq_ignore_ascii_case("blitz"),
        "rapid" => normalized_modality.eq_ignore_ascii_case("rapid"),
        "classical" => normalized_modality.eq_ignore_ascii_case("classical"),
        _ => true,
    }
}

/// Compara repertório planejado com partidas reais do usuário (filtradas por cor e modalidade),
/// detecta lacunas (lances adversários sem resposta cadastrada), desvios do próprio jogador e
/// erros recorrentes de abertura, com opção de gerar cartões FSRS-5 imediatamente.
pub fn analyze_repertoire_vs_real_games(
    path: &Path,
    repertoire_id: i64,
    generate_srs_cards: bool,
) -> AppResult<RepertoireComparisonReport> {
    let _ = ensure_games_opening_indexed(path);
    let tree = load_repertoire_tree(path, repertoire_id)?;
    let conn = connect(path)?;
    let now = now_ms();

    let rep_color = tree.repertoire.color.clone();
    let rep_is_white = rep_color == "white";
    let scope = tree.repertoire.modality_scope.clone();

    // Nomes de contas vinculadas (se existirem) para identificar qual lado é o usuário
    let mut linked_names: HashSet<String> = HashSet::new();
    let mut acc_stmt = conn
        .prepare("SELECT LOWER(username) FROM player_accounts")
        .map_err(db_error)?;
    for row in acc_stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(db_error)?
    {
        linked_names.insert(row.map_err(db_error)?);
    }

    // Mapeia nós e arestas do repertório
    let node_by_key: HashMap<String, &super::repertoire::RepertoireNode> =
        tree.nodes.iter().map(|n| (n.pos_key.clone(), n)).collect();
    let mut edges_by_parent: HashMap<String, Vec<&super::repertoire::RepertoireEdge>> =
        HashMap::new();
    for edge in &tree.edges {
        edges_by_parent
            .entry(edge.parent_pos_key.clone())
            .or_default()
            .push(edge);
    }

    // Coleta partidas pessoais/referência (excluindo explicitamente partidas de adversários!)
    let mut game_stmt = conn
        .prepare(
            "SELECT g.id, g.white, g.black, g.result, g.normalized_modality,
                    COALESCE(i.eco, ''), COALESCE(i.opening_name, '')
             FROM games g
             LEFT JOIN game_opening_index i ON i.game_id = g.id
             WHERE g.ownership != 'opponent'
             ORDER BY g.id DESC",
        )
        .map_err(db_error)?;
    let all_games: Vec<(i64, String, String, String, String, String, String)> = game_stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;

    let mut scoped_game_ids: HashSet<i64> = HashSet::new();
    // (eco, opening_name, modality) -> (games, points)
    let mut real_openings_agg: BTreeMap<(String, String, String), (usize, f64)> = BTreeMap::new();

    for (gid, white, black, result, modality, eco, opening_name) in &all_games {
        if !modality_matches_scope(modality, &scope) {
            continue;
        }
        let user_matches_color = if linked_names.is_empty() {
            true
        } else if rep_is_white {
            linked_names.contains(&white.to_ascii_lowercase())
        } else {
            linked_names.contains(&black.to_ascii_lowercase())
        };
        if !user_matches_color {
            continue;
        }
        scoped_game_ids.insert(*gid);
        let pts = match (rep_is_white, result.as_str()) {
            (true, "1-0") | (false, "0-1") => 1.0,
            (_, "1/2-1/2") => 0.5,
            _ => 0.0,
        };
        let key = (
            if eco.is_empty() {
                "—".into()
            } else {
                eco.clone()
            },
            if opening_name.is_empty() {
                "Sem classificação ECO".into()
            } else {
                opening_name.clone()
            },
            modality.clone(),
        );
        let entry = real_openings_agg.entry(key).or_insert((0, 0.0));
        entry.0 += 1;
        entry.1 += pts;
    }

    // Quais aberturas o repertório cobre (por ECO/nome nos nós)
    let rep_ecos: HashSet<String> = tree
        .nodes
        .iter()
        .filter(|n| !n.eco.is_empty())
        .map(|n| n.eco.clone())
        .collect();
    let rep_opening_names: Vec<String> = tree
        .nodes
        .iter()
        .filter(|n| !n.opening_name.is_empty())
        .map(|n| n.opening_name.to_ascii_lowercase())
        .collect();

    let mut real_openings_played: Vec<RealPlayedOpeningSummary> = real_openings_agg
        .into_iter()
        .map(|((eco, opening_name, modality), (games, pts))| {
            let low = opening_name.to_ascii_lowercase();
            let covered = rep_ecos.contains(&eco)
                || rep_opening_names
                    .iter()
                    .any(|rn| !rn.is_empty() && (low.contains(rn) || rn.contains(&low)));
            RealPlayedOpeningSummary {
                academy_slug: map_opening_name_to_academy_slug(&opening_name, &eco)
                    .map(str::to_owned),
                eco,
                opening_name,
                color: rep_color.clone(),
                modality,
                games,
                score_pct: if games > 0 {
                    ((pts / games as f64) * 1000.0).round() / 10.0
                } else {
                    0.0
                },
                covered_by_repertoire: covered,
            }
        })
        .collect();
    real_openings_played.sort_by_key(|a| std::cmp::Reverse(a.games));

    // Escaneia game_opening_positions para detectar:
    // 1) lances do adversário sem resposta cadastrada (gap)
    // 2) desvios do próprio jogador em relação ao repertório planejado
    let mut covered_positions: HashSet<String> = HashSet::new();
    // (pos_key, move_uci, gap_kind) -> (move_san, times, planned_san, sample_game_ids, user_replies)
    #[allow(clippy::type_complexity)]
    let mut gap_map: HashMap<
        (String, String, &'static str),
        (String, usize, Option<String>, Vec<i64>, Vec<String>),
    > = HashMap::new();

    if !scoped_game_ids.is_empty() && !node_by_key.is_empty() {
        let mut p_stmt = conn
            .prepare(
                "SELECT game_id, ply, pos_key, move_uci, move_san, next_pos_key
                 FROM game_opening_positions
                 ORDER BY game_id ASC, ply ASC",
            )
            .map_err(db_error)?;
        let pos_rows = p_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })
            .map_err(db_error)?;

        let mut next_reply_lookup: HashMap<(i64, i64), String> = HashMap::new();
        let mut all_pos_rows = Vec::new();
        for r in pos_rows {
            let item = r.map_err(db_error)?;
            if scoped_game_ids.contains(&item.0) {
                next_reply_lookup.insert((item.0, item.1), item.4.clone());
                all_pos_rows.push(item);
            }
        }

        for (gid, ply, pos_key, move_uci, move_san, next_pos_key) in all_pos_rows {
            if !node_by_key.contains_key(&pos_key) {
                continue;
            }
            // ply 1 é lance das Brancas (ímpar), ply 2 é lance das Pretas (par)
            let is_white_move = ply % 2 == 1;
            let is_user_turn = is_white_move == rep_is_white;
            let planned_edges = edges_by_parent.get(&pos_key);

            if is_user_turn {
                if let Some(edges) = planned_edges {
                    if !edges.is_empty() {
                        if edges.iter().any(|e| e.move_uci == move_uci) {
                            covered_positions.insert(pos_key.clone());
                        } else {
                            let planned_san = edges
                                .iter()
                                .find(|e| e.is_mainline || e.is_preferred)
                                .or_else(|| edges.first())
                                .map(|e| e.move_san.clone());
                            let entry = gap_map
                                .entry((
                                    pos_key.clone(),
                                    move_uci.clone(),
                                    "deviation_from_repertoire",
                                ))
                                .or_insert_with(|| {
                                    (move_san.clone(), 0, planned_san, Vec::new(), Vec::new())
                                });
                            entry.1 += 1;
                            if entry.3.len() < 5 && !entry.3.contains(&gid) {
                                entry.3.push(gid);
                            }
                            if !entry.4.contains(&move_san) {
                                entry.4.push(move_san.clone());
                            }
                        }
                    }
                }
            } else {
                // Turno do adversário: se o lance adversário NÃO está no repertório (ou não tem resposta nossa depois)
                let opp_in_rep = planned_edges
                    .map(|es| es.iter().any(|e| e.move_uci == move_uci))
                    .unwrap_or(false);
                let has_user_followup = edges_by_parent
                    .get(&next_pos_key)
                    .map(|es| !es.is_empty())
                    .unwrap_or(false);

                if opp_in_rep && has_user_followup {
                    covered_positions.insert(pos_key.clone());
                } else if !opp_in_rep {
                    let entry = gap_map
                        .entry((pos_key.clone(), move_uci.clone(), "unstudied_opponent_move"))
                        .or_insert_with(|| (move_san.clone(), 0, None, Vec::new(), Vec::new()));
                    entry.1 += 1;
                    if entry.3.len() < 5 && !entry.3.contains(&gid) {
                        entry.3.push(gid);
                    }
                    if let Some(reply) = next_reply_lookup.get(&(gid, ply + 1)) {
                        if !entry.4.contains(reply) && entry.4.len() < 4 {
                            entry.4.push(reply.clone());
                        }
                    }
                }
            }
        }
    }

    // Erros recorrentes na fase de abertura via move_diagnostic_tags (phase = 'opening')
    let side_str = if rep_is_white { "white" } else { "black" };
    let mut err_stmt = conn
        .prepare(
            "SELECT t.game_id, t.ply, t.pattern, t.evidence, COALESCE(i.eco, ''), COALESCE(i.opening_name, '')
             FROM move_diagnostic_tags t
             LEFT JOIN game_opening_index i ON i.game_id = t.game_id
             WHERE t.phase = 'opening' AND t.side = ?1
             ORDER BY t.win_pct_loss DESC
             LIMIT 30",
        )
        .map_err(db_error)?;
    let err_rows = err_stmt
        .query_map(params![side_str], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .map_err(db_error)?;

    let mut gaps_and_alerts: Vec<RepertoireGapItem> = Vec::new();
    let mut gaps_count = 0usize;
    let mut deviations_count = 0usize;
    let mut recurrent_errors_count = 0usize;

    for ((pos_key, move_uci, gap_kind), (move_san, times, planned_san, sample_ids, replies)) in
        gap_map
    {
        let node = node_by_key.get(&pos_key);
        let fen = node
            .map(|n| n.fen.clone())
            .unwrap_or_else(|| tree.repertoire.root_fen.clone());
        let eco = node.map(|n| n.eco.clone()).unwrap_or_default();
        let opening_name = node
            .map(|n| {
                if n.opening_name.is_empty() {
                    tree.repertoire.name.clone()
                } else {
                    n.opening_name.clone()
                }
            })
            .unwrap_or_else(|| tree.repertoire.name.clone());

        let severity_note = match gap_kind {
            "deviation_from_repertoire" => {
                deviations_count += 1;
                format!(
                    "Desvio real detectado ({times}x): você jogou {move_san} em vez da linha planejada {}.",
                    planned_san.as_deref().unwrap_or("do repertório")
                )
            }
            _ => {
                gaps_count += 1;
                format!(
                    "Lacuna no repertório: adversários jogaram {move_san} ({times}x) sem resposta estudada cadastrada."
                )
            }
        };

        gaps_and_alerts.push(RepertoireGapItem {
            pos_key,
            fen,
            opening_name,
            eco,
            opponent_move_uci: move_uci,
            opponent_move_san: move_san,
            times_faced: times,
            user_real_replies: replies,
            gap_kind: gap_kind.to_owned(),
            planned_move_san: planned_san,
            severity_note,
            sample_game_ids: sample_ids,
        });
    }

    for err in err_rows {
        let (gid, ply, pattern, evidence, eco, opening_name) = err.map_err(db_error)?;
        if !scoped_game_ids.contains(&gid) {
            continue;
        }
        recurrent_errors_count += 1;
        gaps_and_alerts.push(RepertoireGapItem {
            pos_key: format!("err-g{gid}-p{ply}"),
            fen: tree.repertoire.root_fen.clone(),
            opening_name: if opening_name.is_empty() {
                "Erro recorrente na abertura".into()
            } else {
                opening_name
            },
            eco,
            opponent_move_uci: String::new(),
            opponent_move_san: format!("Lance {ply}"),
            times_faced: 1,
            user_real_replies: Vec::new(),
            gap_kind: "recurrent_opening_error".into(),
            planned_move_san: None,
            severity_note: format!("Erro recorrente ({pattern}): {evidence}"),
            sample_game_ids: vec![gid],
        });
    }

    gaps_and_alerts.sort_by_key(|a| std::cmp::Reverse(a.times_faced));

    // Opcionalmente gera/atualiza cartões FSRS-5 de retenção para todos os desvios detectados!
    let mut generated_srs_cards = 0usize;
    if generate_srs_cards {
        for item in &gaps_and_alerts {
            if item.gap_kind == "deviation_from_repertoire" {
                if let Some(edges) = edges_by_parent.get(&item.pos_key) {
                    if let Some(planned) = edges
                        .iter()
                        .find(|e| e.is_mainline || e.is_preferred)
                        .or_else(|| edges.first())
                    {
                        let slug = map_opening_name_to_academy_slug(&item.opening_name, &item.eco)
                            .unwrap_or("italian");
                        let changed = conn
                            .execute(
                                "INSERT INTO opening_line_retention (
                                    opening_slug, repertoire_id, pos_key, fen, expected_move_uci, expected_move_san,
                                    line_label, practice_policy, srs_state, srs_due_at_ms, updated_at_ms
                                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'observed_frequency', 'new', ?8, ?8)
                                 ON CONFLICT(opening_slug, pos_key, expected_move_uci) DO UPDATE SET
                                    srs_due_at_ms = MIN(opening_line_retention.srs_due_at_ms, excluded.srs_due_at_ms),
                                    updated_at_ms = excluded.updated_at_ms",
                                params![
                                    slug,
                                    repertoire_id,
                                    item.pos_key,
                                    item.fen,
                                    planned.move_uci,
                                    planned.move_san,
                                    format!("Correção de desvio · {}", item.opening_name),
                                    now
                                ],
                            )
                            .unwrap_or(0);
                        if changed > 0 {
                            generated_srs_cards += 1;
                        }
                    }
                }
            }
        }
    }

    Ok(RepertoireComparisonReport {
        repertoire_id,
        repertoire_name: tree.repertoire.name,
        repertoire_color: rep_color,
        modality_scope: scope,
        total_real_games_in_scope: scoped_game_ids.len(),
        covered_positions_count: covered_positions.len(),
        gaps_count,
        deviations_count,
        recurrent_errors_count,
        real_openings_played,
        gaps_and_alerts,
        generated_srs_cards,
    })
}

/// Modo de prática adaptativa de aberturas que seleciona a próxima posição/continuação
/// de acordo com 3 políticas explícitas:
/// - `observed_frequency`: frequência observada nas partidas reais do usuário (e desvios/lacunas);
/// - `repertoire_coverage`: cobertura de ramos menos praticados ou vencidos no FSRS-5;
/// - `pedagogical_objective`: progressão pedagógica da família de abertura (básico -> armadilhas -> prova).
pub fn next_opening_practice_prompt(
    path: &Path,
    req: OpeningPracticeRequest,
) -> AppResult<OpeningPracticePrompt> {
    let policy = match req.policy.trim() {
        "observed_frequency" | "repertoire_coverage" | "pedagogical_objective" => {
            req.policy.trim().to_owned()
        }
        other => {
            return Err(format!(
                "Política de prática inválida: '{other}'. Use observed_frequency, repertoire_coverage ou pedagogical_objective."
            ))
        }
    };

    let conn = connect(path)?;
    let now = now_ms();

    // Se um repertório foi especificado e tem arestas, tenta selecionar dele primeiro conforme a política
    if let Some(rep_id) = req.repertoire_id {
        if let Ok(tree) = load_repertoire_tree(path, rep_id) {
            let rep_is_white = tree.repertoire.color == "white";
            let node_map: HashMap<&str, &super::repertoire::RepertoireNode> =
                tree.nodes.iter().map(|n| (n.pos_key.as_str(), n)).collect();

            // Coleta todas as arestas jogáveis pelo usuário no repertório
            let mut candidates: Vec<(
                &super::repertoire::RepertoireNode,
                &super::repertoire::RepertoireEdge,
                i64, // freq observada
                i64, // srs_reps
                i64, // srs_due_at_ms
                String,
                f64,
            )> = Vec::new();

            for edge in &tree.edges {
                let Some(node) = node_map.get(edge.parent_pos_key.as_str()) else {
                    continue;
                };
                let Ok(board) = validate_fen(&node.fen) else {
                    continue;
                };
                let side_matches = (board.side_to_move() == Color::White) == rep_is_white;
                if !side_matches {
                    continue;
                }
                let observed_freq: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM game_opening_positions WHERE pos_key = ?1",
                        params![node.pos_key],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                let (srs_state, srs_reps, srs_stability, srs_due_at_ms): (String, i64, f64, i64) =
                    conn.query_row(
                        "SELECT srs_state, srs_reps, srs_stability, srs_due_at_ms
                         FROM opening_line_retention
                         WHERE pos_key = ?1 AND expected_move_uci = ?2
                         LIMIT 1",
                        params![node.pos_key, edge.move_uci],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .unwrap_or_else(|_| ("new".into(), 0, 0.0, 0));

                candidates.push((
                    node,
                    edge,
                    observed_freq,
                    srs_reps,
                    srs_due_at_ms,
                    srs_state,
                    srs_stability,
                ));
            }

            if !candidates.is_empty() {
                match policy.as_str() {
                    "observed_frequency" => {
                        candidates.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.3.cmp(&b.3)));
                    }
                    "repertoire_coverage" => {
                        candidates.sort_by(|a, b| {
                            let a_due = if a.4 <= now { 0 } else { 1 };
                            let b_due = if b.4 <= now { 0 } else { 1 };
                            a_due.cmp(&b_due).then_with(|| a.3.cmp(&b.3))
                        });
                    }
                    _ => {
                        // pedagogical_objective: linha principal primeiro, depois prioridade crescente
                        candidates.sort_by(|a, b| {
                            b.1.is_mainline
                                .cmp(&a.1.is_mainline)
                                .then_with(|| a.1.priority_order.cmp(&b.1.priority_order))
                                .then_with(|| a.3.cmp(&b.3))
                        });
                    }
                }

                let (node, edge, freq, reps, _due, srs_state, stability) = &candidates[0];
                let slug = req
                    .opening_slug
                    .clone()
                    .or_else(|| {
                        map_opening_name_to_academy_slug(&node.opening_name, &node.eco)
                            .map(str::to_owned)
                    })
                    .unwrap_or_else(|| "italian".to_owned());
                let reason = match policy.as_str() {
                    "observed_frequency" => format!(
                        "Selecionado por frequência observada ({freq} partida(s) reais nesta posição do repertório '{}').",
                        tree.repertoire.name
                    ),
                    "repertoire_coverage" => format!(
                        "Selecionado para ampliar a cobertura do repertório '{}' ({reps} revisão(ões) FSRS-5 registradas).",
                        tree.repertoire.name
                    ),
                    _ => format!(
                        "Selecionado por objetivo pedagógico (linha principal/prioritária do repertório '{}').",
                        tree.repertoire.name
                    ),
                };

                return Ok(OpeningPracticePrompt {
                    opening_slug: slug,
                    opening_name: if node.opening_name.is_empty() {
                        tree.repertoire.name
                    } else {
                        node.opening_name.clone()
                    },
                    policy,
                    policy_reason: reason,
                    pos_key: node.pos_key.clone(),
                    fen: node.fen.clone(),
                    player_color: tree.repertoire.color,
                    opponent_last_move_san: None,
                    expected_move_uci: edge.move_uci.clone(),
                    expected_move_san: edge.move_san.clone(),
                    equivalent_moves_uci: Vec::new(),
                    line_label: format!(
                        "{} · {}",
                        if node.eco.is_empty() {
                            "REP"
                        } else {
                            &node.eco
                        },
                        edge.move_san
                    ),
                    hint: if edge.comment.is_empty() {
                        "Execute o lance planejado no seu repertório pessoal.".into()
                    } else {
                        edge.comment.clone()
                    },
                    explanation: if edge.comment.is_empty() {
                        format!(
                            "{} mantém a coerência estrutural do seu repertório pessoal.",
                            edge.move_san
                        )
                    } else {
                        edge.comment.clone()
                    },
                    srs_state: srs_state.clone(),
                    srs_reps: *reps,
                    srs_stability: *stability,
                });
            }
        }
    }

    // Fallback (ou seleção direta por família da academia) usando os exercícios verificados do catálogo de 37 famílias
    let target_slug = req
        .opening_slug
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("italian");
    let spec = find_opening_family(target_slug)
        .ok_or_else(|| format!("Família de abertura desconhecida: '{target_slug}'."))?;
    let detail = get_opening_course_detail(path, spec.slug)?;

    // Avalia retenção FSRS-5 de cada exercício do curso para aplicar a política selecionada
    let mut ranked = Vec::new();
    for (idx, ex) in detail.exercises.iter().enumerate() {
        let board = validate_fen(&ex.fen)?;
        let pos_key = repertoire_pos_key(&board);
        let (srs_state, srs_reps, srs_stability, srs_due_at_ms): (String, i64, f64, i64) = conn
            .query_row(
                "SELECT srs_state, srs_reps, srs_stability, srs_due_at_ms
                 FROM opening_line_retention
                 WHERE opening_slug = ?1 AND pos_key = ?2 AND expected_move_uci = ?3",
                params![spec.slug, pos_key, ex.expected_move_uci],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap_or_else(|_| ("new".into(), 0, 0.0, 0));
        let observed_freq: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM game_opening_positions WHERE pos_key = ?1",
                params![pos_key],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let level_rank = match ex.level.as_str() {
            "basic" => 0,
            "intermediate" => 1,
            "advanced" => 2,
            _ => 3,
        };
        let side_color = if board.side_to_move() == Color::White {
            "white"
        } else {
            "black"
        };
        ranked.push((
            idx,
            ex,
            pos_key,
            side_color,
            observed_freq,
            srs_reps,
            srs_due_at_ms,
            srs_state,
            srs_stability,
            level_rank,
        ));
    }

    if let Some(pref_color) = req.player_color.as_deref() {
        let filtered: Vec<_> = ranked
            .iter()
            .filter(|r| r.3 == pref_color)
            .cloned()
            .collect();
        if !filtered.is_empty() {
            ranked = filtered;
        }
    }

    match policy.as_str() {
        "observed_frequency" => {
            ranked.sort_by(|a, b| b.4.cmp(&a.4).then_with(|| a.5.cmp(&b.5)));
        }
        "repertoire_coverage" => {
            ranked.sort_by(|a, b| {
                let a_due = if a.6 <= now { 0 } else { 1 };
                let b_due = if b.6 <= now { 0 } else { 1 };
                a_due.cmp(&b_due).then_with(|| a.5.cmp(&b.5))
            });
        }
        _ => {
            ranked.sort_by(|a, b| a.9.cmp(&b.9).then_with(|| a.5.cmp(&b.5)));
        }
    }

    let (_, ex, pos_key, side_color, freq, reps, _, srs_state, stability, _) = ranked
        .into_iter()
        .next()
        .ok_or_else(|| "Nenhum exercício disponível para esta família de abertura.".to_string())?;

    let policy_reason = match policy.as_str() {
        "observed_frequency" => format!(
            "Política Frequência Observada: posição com maior incidência ({freq} partida(s) locais) ou prioridade prática na {}.",
            spec.name
        ),
        "repertoire_coverage" => format!(
            "Política Cobertura do Repertório: ramo menos revisado ({reps} revisão(ões) FSRS-5) na {}.",
            spec.name
        ),
        _ => format!(
            "Política Objetivo Pedagógico: etapa '{}' na trilha progressiva da {}.",
            ex.level, spec.name
        ),
    };

    Ok(OpeningPracticePrompt {
        opening_slug: spec.slug.to_owned(),
        opening_name: spec.name.to_owned(),
        policy,
        policy_reason,
        pos_key,
        fen: ex.fen.clone(),
        player_color: side_color.to_owned(),
        opponent_last_move_san: None,
        expected_move_uci: ex.expected_move_uci.clone(),
        expected_move_san: ex.expected_move_san.clone(),
        equivalent_moves_uci: ex.equivalent_moves_uci.clone(),
        line_label: ex.title.clone(),
        hint: ex.hint.clone(),
        explanation: ex.explanation.clone(),
        srs_state,
        srs_reps: reps,
        srs_stability: stability,
    })
}

pub fn submit_opening_practice_move(
    path: &Path,
    req: SubmitOpeningPracticeMoveRequest,
) -> AppResult<SubmitOpeningPracticeMoveResult> {
    let spec = find_opening_family(&req.opening_slug)
        .ok_or_else(|| format!("Família de abertura desconhecida: '{}'.", req.opening_slug))?;
    let board = validate_fen(&req.fen)?;
    let played_uci_norm = req.played_move_uci.trim().to_ascii_lowercase();
    let mv = parse_uci_move(&board, &played_uci_norm)
        .map_err(|_| format!("Lance UCI inválido: '{played_uci_norm}'."))?;
    if !board.is_legal(mv) {
        return Err(format!(
            "O lance '{played_uci_norm}' não é legal nesta posição."
        ));
    }
    let played_san = move_to_san(&board, mv);
    let std_uci = move_to_standard_uci(&board, mv);

    let exact_match = std_uci.eq_ignore_ascii_case(req.expected_move_uci.trim());
    let alt_match = !exact_match
        && req
            .equivalent_moves_uci
            .iter()
            .any(|alt| alt.trim().eq_ignore_ascii_case(&std_uci));
    let passed = exact_match || alt_match;

    let rating = if !passed {
        FsrsRating::Again
    } else if req.used_hint {
        FsrsRating::Hard
    } else {
        FsrsRating::Good
    };

    let conn = connect(path)?;
    let now = now_ms();

    // 1. Atualiza retenção FSRS-5 por linha em opening_line_retention
    let existing_line: Option<(String, f64, f64, i64, i64, Option<i64>)> = conn
        .query_row(
            "SELECT srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses, srs_last_review_ms
             FROM opening_line_retention
             WHERE opening_slug = ?1 AND pos_key = ?2 AND expected_move_uci = ?3",
            params![spec.slug, req.pos_key, req.expected_move_uci],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(db_error)?;

    let (line_card, line_elapsed) = match existing_line {
        Some((st, stab, diff, reps, lapses, last_ms)) => {
            let elapsed = last_ms
                .map(|m| ((now - m).max(0) as f64) / DAY_MS)
                .unwrap_or(0.0);
            (
                FsrsCardState {
                    state: SrsState::from_db(&st),
                    stability: stab,
                    difficulty: diff,
                    reps: reps.max(0) as u32,
                    lapses: lapses.max(0) as u32,
                },
                elapsed,
            )
        }
        None => (
            FsrsCardState {
                state: SrsState::New,
                stability: 0.0,
                difficulty: 5.0,
                reps: 0,
                lapses: 0,
            },
            0.0,
        ),
    };

    let line_outcome = schedule_review(line_card, rating, line_elapsed, DEFAULT_DESIRED_RETENTION);
    let next_due_ms = now + (line_outcome.scheduled_days * DAY_MS) as i64;

    conn.execute(
        "INSERT INTO opening_line_retention (
            opening_slug, repertoire_id, pos_key, fen, expected_move_uci, expected_move_san,
            line_label, practice_policy, srs_state, srs_stability, srs_difficulty,
            srs_reps, srs_lapses, srs_due_at_ms, srs_last_review_ms, srs_scheduled_days,
            last_correct, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?15)
         ON CONFLICT(opening_slug, pos_key, expected_move_uci) DO UPDATE SET
            practice_policy = excluded.practice_policy,
            srs_state = excluded.srs_state,
            srs_stability = excluded.srs_stability,
            srs_difficulty = excluded.srs_difficulty,
            srs_reps = excluded.srs_reps,
            srs_lapses = excluded.srs_lapses,
            srs_due_at_ms = excluded.srs_due_at_ms,
            srs_last_review_ms = excluded.srs_last_review_ms,
            srs_scheduled_days = excluded.srs_scheduled_days,
            last_correct = excluded.last_correct,
            updated_at_ms = excluded.updated_at_ms",
        params![
            spec.slug,
            req.repertoire_id,
            req.pos_key,
            req.fen,
            req.expected_move_uci,
            req.expected_move_san,
            req.line_label,
            req.policy,
            line_outcome.state.as_str(),
            line_outcome.stability,
            line_outcome.difficulty,
            i64::from(line_outcome.reps),
            i64::from(line_outcome.lapses),
            next_due_ms,
            now,
            line_outcome.scheduled_days,
            if passed { 1 } else { 0 },
        ],
    )
    .map_err(db_error)?;

    // 2. Atualiza progresso agregado e retenção FSRS-5 do curso em opening_course_progress
    let current = load_progress_view(&conn, spec.slug, now)?;
    let existing_course_srs: Option<(f64, i64, Option<i64>)> = conn
        .query_row(
            "SELECT srs_difficulty, srs_lapses, srs_last_review_ms FROM opening_course_progress WHERE opening_slug = ?1",
            params![spec.slug],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_error)?;
    let (course_diff, course_lapses, course_last) = existing_course_srs.unwrap_or((5.0, 0, None));
    let course_elapsed = course_last
        .map(|m| ((now - m).max(0) as f64) / DAY_MS)
        .unwrap_or(0.0);
    let course_outcome = schedule_review(
        FsrsCardState {
            state: SrsState::from_db(&current.srs_state),
            stability: current.srs_stability,
            difficulty: course_diff,
            reps: current.srs_reps.max(0) as u32,
            lapses: course_lapses.max(0) as u32,
        },
        rating,
        course_elapsed,
        DEFAULT_DESIRED_RETENTION,
    );
    let course_due_ms = now + (course_outcome.scheduled_days * DAY_MS) as i64;

    let attempts = current.exercises_attempted + 1;
    let passed_cnt = current.exercises_passed + if passed { 1 } else { 0 };
    let no_hint_cnt =
        current.exercises_no_hint_passed + if passed && !req.used_hint { 1 } else { 0 };
    let exam_passed = current.mastery_exam_passed || (passed && req.is_mastery_exam);
    let (score, status) = recompute_mastery(
        current.studied_levels.len(),
        passed_cnt,
        no_hint_cnt,
        exam_passed,
        i64::from(course_outcome.reps),
        course_outcome.stability,
    );
    let levels_json =
        serde_json::to_string(&current.studied_levels).unwrap_or_else(|_| "[]".into());

    conn.execute(
        "INSERT INTO opening_course_progress (
            opening_slug, studied_levels_json, completed_lessons,
            exercises_attempted, exercises_passed, exercises_no_hint_passed,
            mastery_exam_passed, mastery_score, mastery_status,
            srs_state, srs_stability, srs_difficulty, srs_reps, srs_lapses,
            srs_due_at_ms, srs_last_review_ms, srs_scheduled_days, user_notes, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?16)
         ON CONFLICT(opening_slug) DO UPDATE SET
            exercises_attempted = excluded.exercises_attempted,
            exercises_passed = excluded.exercises_passed,
            exercises_no_hint_passed = excluded.exercises_no_hint_passed,
            mastery_exam_passed = excluded.mastery_exam_passed,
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
            updated_at_ms = excluded.updated_at_ms",
        params![
            spec.slug,
            levels_json,
            current.completed_lessons,
            attempts,
            passed_cnt,
            no_hint_cnt,
            if exam_passed { 1 } else { 0 },
            score,
            status,
            course_outcome.state.as_str(),
            course_outcome.stability,
            course_outcome.difficulty,
            i64::from(course_outcome.reps),
            i64::from(course_outcome.lapses),
            course_due_ms,
            now,
            course_outcome.scheduled_days,
            current.user_notes,
        ],
    )
    .map_err(db_error)?;

    let updated_progress = load_progress_view(&conn, spec.slug, now)?;
    let feedback = if exact_match {
        format!(
            "Correto! {played_san} corresponde à linha esperada. Próxima revisão FSRS-5 em {:.1} dia(s).",
            line_outcome.scheduled_days
        )
    } else if alt_match {
        format!(
            "Alternativa equivalente aceita ({played_san})! Próxima revisão FSRS-5 em {:.1} dia(s).",
            line_outcome.scheduled_days
        )
    } else {
        format!(
            "Você jogou {played_san}, mas o lance temático esperado era {}. A linha foi reagendada no FSRS-5 para reforço imediato.",
            req.expected_move_san
        )
    };

    Ok(SubmitOpeningPracticeMoveResult {
        passed,
        used_equivalent_alt: alt_match,
        played_move_san: played_san,
        feedback,
        srs_state: line_outcome.state.as_str().to_owned(),
        srs_stability: line_outcome.stability,
        srs_scheduled_days: line_outcome.scheduled_days,
        progress: updated_progress,
    })
}

// ============================================================================
// Pipeline editorial: rascunho -> validação automática -> revisão -> publicado
// ============================================================================

fn row_to_editorial_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<OpeningEditorialItem> {
    Ok(OpeningEditorialItem {
        id: r.get(0)?,
        opening_slug: r.get(1)?,
        item_kind: r.get(2)?,
        title: r.get(3)?,
        level: r.get(4)?,
        pgn: r.get(5)?,
        fen: r.get(6)?,
        content_md: r.get(7)?,
        status: r.get(8)?,
        validation_notes: r.get(9)?,
        stockfish_checked: r.get::<_, i64>(10)? != 0,
        stockfish_eval_note: r.get(11)?,
        reviewer_note: r.get(12)?,
        theory_reviewed_on: r.get(13)?,
        created_at_ms: r.get(14)?,
        updated_at_ms: r.get(15)?,
    })
}

fn load_editorial_item_by_id(
    conn: &rusqlite::Connection,
    id: i64,
) -> AppResult<OpeningEditorialItem> {
    conn.query_row(
        "SELECT id, opening_slug, item_kind, title, level, pgn, fen, content_md, status,
                validation_notes, stockfish_checked, stockfish_eval_note, reviewer_note,
                theory_reviewed_on, created_at_ms, updated_at_ms
         FROM opening_editorial_items
         WHERE id = ?1",
        params![id],
        row_to_editorial_item,
    )
    .optional()
    .map_err(db_error)?
    .ok_or_else(|| format!("Item editorial #{id} não encontrado."))
}

pub fn list_opening_editorial_items(
    path: &Path,
    opening_slug: Option<&str>,
) -> AppResult<Vec<OpeningEditorialItem>> {
    let conn = connect(path)?;
    let mut out = Vec::new();
    if let Some(slug) = opening_slug.filter(|s| !s.trim().is_empty()) {
        let mut stmt = conn
            .prepare(
                "SELECT id, opening_slug, item_kind, title, level, pgn, fen, content_md, status,
                        validation_notes, stockfish_checked, stockfish_eval_note, reviewer_note,
                        theory_reviewed_on, created_at_ms, updated_at_ms
                 FROM opening_editorial_items
                 WHERE opening_slug = ?1
                 ORDER BY updated_at_ms DESC, id DESC",
            )
            .map_err(db_error)?;
        for row in stmt
            .query_map(params![slug.trim()], row_to_editorial_item)
            .map_err(db_error)?
        {
            out.push(row.map_err(db_error)?);
        }
    } else {
        let mut stmt = conn
            .prepare(
                "SELECT id, opening_slug, item_kind, title, level, pgn, fen, content_md, status,
                        validation_notes, stockfish_checked, stockfish_eval_note, reviewer_note,
                        theory_reviewed_on, created_at_ms, updated_at_ms
                 FROM opening_editorial_items
                 ORDER BY updated_at_ms DESC, id DESC
                 LIMIT 200",
            )
            .map_err(db_error)?;
        for row in stmt
            .query_map([], row_to_editorial_item)
            .map_err(db_error)?
        {
            out.push(row.map_err(db_error)?);
        }
    }
    Ok(out)
}

pub fn create_opening_editorial_item(
    path: &Path,
    req: CreateEditorialItemRequest,
) -> AppResult<OpeningEditorialItem> {
    let spec = find_opening_family(&req.opening_slug)
        .ok_or_else(|| format!("Família de abertura desconhecida: '{}'.", req.opening_slug))?;
    if !matches!(
        req.item_kind.as_str(),
        "lesson" | "model_game" | "exercise" | "variant_note"
    ) {
        return Err(
            "Tipo editorial inválido (use lesson, model_game, exercise ou variant_note).".into(),
        );
    }
    if !matches!(
        req.level.as_str(),
        "basic" | "intermediate" | "advanced" | "competitive"
    ) {
        return Err("Nível inválido (basic, intermediate, advanced ou competitive).".into());
    }
    let title = req.title.trim();
    if title.is_empty() || title.len() > 140 {
        return Err("Informe um título editorial válido (1 a 140 caracteres).".into());
    }

    let conn = connect(path)?;
    let now = now_ms();
    conn.execute(
        "INSERT INTO opening_editorial_items (
            opening_slug, item_kind, title, level, pgn, fen, content_md,
            status, validation_notes, theory_reviewed_on, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'draft', 'Aguardando validação automática (cozy-chess/chess.js).', ?8, ?9, ?9)",
        params![
            spec.slug,
            req.item_kind,
            title,
            req.level,
            req.pgn.trim(),
            req.fen.trim(),
            req.content_md.trim(),
            THEORY_REVIEWED_ON,
            now
        ],
    )
    .map_err(db_error)?;
    let id = conn.last_insert_rowid();
    load_editorial_item_by_id(&conn, id)
}

/// Valida automaticamente FEN e PGN do item editorial via `cozy-chess`,
/// promovendo `draft` -> `auto_validated` ou marcando `rejected` se houver lance/FEN ilegal.
pub fn auto_validate_opening_editorial_item(
    path: &Path,
    item_id: i64,
) -> AppResult<OpeningEditorialItem> {
    let conn = connect(path)?;
    let item = load_editorial_item_by_id(&conn, item_id)?;
    let mut issues: Vec<String> = Vec::new();
    let mut resolved_fen = item.fen.clone();

    if item.content_md.trim().len() < 12 {
        issues
            .push("Texto explicativo original em pt-BR muito curto (mínimo 12 caracteres).".into());
    }
    if item.pgn.trim().is_empty() && item.fen.trim().is_empty() {
        issues.push("Informe pelo menos uma sequência PGN ou posição FEN para validação.".into());
    }
    if !item.fen.trim().is_empty() {
        if let Err(e) = validate_fen(item.fen.trim()) {
            issues.push(format!("FEN ilegal segundo cozy-chess: {e}"));
        }
    }
    if !item.pgn.trim().is_empty() {
        match replay_pgn_verified(item.pgn.trim()) {
            Ok((final_fen, _pos_key, _last_uci, last_san, _prev_fen)) => {
                if resolved_fen.trim().is_empty() {
                    resolved_fen = final_fen;
                }
                if issues.is_empty() {
                    let note = format!(
                        "Validado automaticamente via cozy-chess: PGN legal concluído em {last_san}; posição resultante verificada."
                    );
                    let now = now_ms();
                    conn.execute(
                        "UPDATE opening_editorial_items
                         SET status = 'auto_validated', fen = ?1, validation_notes = ?2, updated_at_ms = ?3
                         WHERE id = ?4",
                        params![resolved_fen, note, now, item_id],
                    )
                    .map_err(db_error)?;
                    return load_editorial_item_by_id(&conn, item_id);
                }
            }
            Err(e) => {
                issues.push(format!("PGN ilegal segundo cozy-chess: {e}"));
            }
        }
    }

    let now = now_ms();
    if issues.is_empty() {
        let note = "Validado automaticamente via cozy-chess: FEN legal e conteúdo original aprovado para revisão pedagógica.";
        conn.execute(
            "UPDATE opening_editorial_items
             SET status = 'auto_validated', validation_notes = ?1, updated_at_ms = ?2
             WHERE id = ?3",
            params![note, now, item_id],
        )
        .map_err(db_error)?;
    } else {
        let joined = issues.join(" | ");
        conn.execute(
            "UPDATE opening_editorial_items
             SET status = 'rejected', validation_notes = ?1, updated_at_ms = ?2
             WHERE id = ?3",
            params![joined, now, item_id],
        )
        .map_err(db_error)?;
    }
    load_editorial_item_by_id(&conn, item_id)
}

/// Executa checagem opcional com Stockfish local na posição crítica do item editorial.
pub fn check_opening_editorial_item_with_stockfish(
    path: &Path,
    engine_slot: &EngineSlot,
    item_id: i64,
) -> AppResult<OpeningEditorialItem> {
    let conn = connect(path)?;
    let item = load_editorial_item_by_id(&conn, item_id)?;
    let settings = load_settings(path)?;
    let executable = settings
        .engine_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "Stockfish não configurado. Configure o binário local em Configurações para auditar linhas críticas."
                .to_string()
        })?
        .to_owned();

    let target_fen = if !item.fen.trim().is_empty() {
        validate_fen(item.fen.trim())?;
        item.fen.trim().to_owned()
    } else if !item.pgn.trim().is_empty() {
        let (final_fen, _, _, _, _) = replay_pgn_verified(item.pgn.trim())?;
        final_fen
    } else {
        return Err(
            "Item editorial não possui FEN nem PGN válido para checagem no Stockfish.".into(),
        );
    };

    let options = Options {
        depth: 14,
        time_ms: 1500,
        nodes: Some(250_000),
        multi_pv: 2,
        threads: settings.analysis_threads.clamp(1, 4),
        hash_mb: settings.analysis_hash_mb.clamp(16, 256),
    };
    let analysis = engine_slot.search(SearchRequest {
        request_id: None,
        executable,
        fen: target_fen.clone(),
        history: None,
        options,
        priority: SearchPriority::Interactive,
        new_game: true,
        external_cancel: None,
        on_event: None,
    })?;

    let eval_summary = if let Some(top) = analysis.lines.first() {
        let score_txt = match top.score {
            Score::Cp(cp) => format!("{:+.2} peões", f64::from(cp) / 100.0),
            Score::Mate(m) => format!("Mate em {m}"),
        };
        let pv = top.pv.iter().take(4).cloned().collect::<Vec<_>>().join(" ");
        format!(
            "Checado em {} (prof. {}): {} · PV: {}",
            analysis.engine, top.depth, score_txt, pv
        )
    } else {
        format!(
            "Checado em {} (prof. {}): melhor lance {}.",
            analysis.engine,
            analysis.depth,
            analysis.best_move.as_deref().unwrap_or("—")
        )
    };

    let now = now_ms();
    conn.execute(
        "UPDATE opening_editorial_items
         SET fen = ?1, stockfish_checked = 1, stockfish_eval_note = ?2, updated_at_ms = ?3
         WHERE id = ?4",
        params![target_fen, eval_summary, now, item_id],
    )
    .map_err(db_error)?;
    load_editorial_item_by_id(&conn, item_id)
}

/// Transiciona o estado editorial respeitando a máquina de estados:
/// `draft` -> (apenas via validação automática) -> `auto_validated` -> `under_review` -> `published` / `rejected`.
pub fn transition_opening_editorial_status(
    path: &Path,
    item_id: i64,
    next_status: &str,
    reviewer_note: &str,
) -> AppResult<OpeningEditorialItem> {
    let conn = connect(path)?;
    let item = load_editorial_item_by_id(&conn, item_id)?;
    let target = next_status.trim();

    let allowed = matches!(
        (item.status.as_str(), target),
        ("auto_validated", "under_review")
            | ("auto_validated", "rejected")
            | ("under_review", "published")
            | ("under_review", "rejected")
            | ("rejected", "draft")
            | ("published", "under_review")
    );
    if !allowed {
        return Err(format!(
            "Transição editorial não permitida: '{}' -> '{}'. Execute a validação automática antes de enviar para revisão e publicação.",
            item.status, target
        ));
    }

    let now = now_ms();
    conn.execute(
        "UPDATE opening_editorial_items
         SET status = ?1, reviewer_note = ?2, theory_reviewed_on = ?3, updated_at_ms = ?4
         WHERE id = ?5",
        params![
            target,
            reviewer_note.trim(),
            THEORY_REVIEWED_ON,
            now,
            item_id
        ],
    )
    .map_err(db_error)?;
    load_editorial_item_by_id(&conn, item_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::openings::catalog_37::{all_opening_families, build_course_detail};

    #[test]
    fn all_37_mandatory_families_and_named_subvariants_are_legal_in_cozy_chess() {
        let families = all_opening_families();
        assert_eq!(
            families.len(),
            37,
            "O catálogo deve conter exatamente as 37 famílias obrigatórias."
        );

        let mut groups: HashMap<&str, usize> = HashMap::new();
        for spec in families {
            *groups.entry(spec.group).or_insert(0) += 1;

            let progress = default_progress_view(spec.slug);
            let goals = OpeningEditorialGoalStatus {
                opening_slug: spec.slug.to_owned(),
                target_lessons: 5,
                current_lessons: 4,
                target_model_games: 5,
                current_model_games: spec.subvariants.len(),
                target_exercises: 20,
                current_exercises: spec.subvariants.len() + 1,
                published_editorial_items: 0,
                draft_editorial_items: 0,
                quality_notice: "Teste".into(),
            };

            let detail = build_course_detail(spec, progress, goals)
                .unwrap_or_else(|e| panic!("Falha ao validar família '{}': {e}", spec.slug));

            assert!(
                !detail.main_variants.is_empty() || !detail.secondary_variants.is_empty(),
                "Família '{}' precisa de subvariantes.",
                spec.slug
            );
            assert_eq!(detail.level_guides.len(), 4);
            assert!(!detail.exercises.is_empty());
            assert!(!detail.theory_reviewed_on.is_empty());
            assert!(!detail.evaluation_uncertainty_note.is_empty());

            // Valida cada exercício interativo via cozy-chess
            for ex in &detail.exercises {
                let board = validate_fen(&ex.fen).unwrap_or_else(|e| {
                    panic!("FEN inválido no exercício '{}': {e}", ex.exercise_id)
                });
                let mv = parse_uci_move(&board, &ex.expected_move_uci).unwrap_or_else(|_| {
                    panic!(
                        "UCI esperado inválido '{}' no exercício '{}'",
                        ex.expected_move_uci, ex.exercise_id
                    )
                });
                assert!(
                    board.is_legal(mv),
                    "Lance esperado '{}' ilegal no exercício '{}'",
                    ex.expected_move_uci,
                    ex.exercise_id
                );
            }
        }

        // Confirma contagem exata por grupo obrigatório
        assert_eq!(groups.get("open").copied(), Some(8));
        assert_eq!(groups.get("semi_open").copied(), Some(7));
        assert_eq!(groups.get("closed").copied(), Some(9));
        assert_eq!(groups.get("indian").copied(), Some(8));
        assert_eq!(groups.get("flank").copied(), Some(5));

        // Confirma todas as subvariantes explicitamente nomeadas pelo usuário
        let italian = find_opening_family("italian").unwrap();
        assert_eq!(italian.subvariants.len(), 4);
        let ruy = find_opening_family("ruy_lopez").unwrap();
        assert_eq!(ruy.subvariants.len(), 5);
        let sicilian = find_opening_family("sicilian").unwrap();
        assert_eq!(sicilian.subvariants.len(), 10);
        let french = find_opening_family("french").unwrap();
        assert_eq!(french.subvariants.len(), 5);
        let caro = find_opening_family("caro_kann").unwrap();
        assert_eq!(caro.subvariants.len(), 4);
    }
}
