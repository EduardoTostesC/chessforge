use crate::openings::fsrs::{
    schedule_review, FsrsCardState, FsrsRating, SrsState, DEFAULT_DESIRED_RETENTION,
};

use super::schema::EduMasteryBreakdown;

/// Política rigorosa de domínio pedagógico (`cf-mastery-v1`):
/// - Ler uma lição NUNCA a marca como dominada (pontuação travada em <= 15%, status `reading`).
/// - O domínio exige simultaneamente:
///   1. Desempenho em exercícios regulares >= 80% (com ao menos 1 aprovado)
///   2. Independência de dicas >= 75% entre os acertos regulares
///   3. Desempenho em posições inéditas (`is_unseen`) >= 75% (com ao menos 1 aprovado)
///   4. Retenção espaçada FSRS-5 confirmada (`srs_reps >= 2` e `srs_stability >= 1.5`)
#[allow(clippy::too_many_arguments)]
pub fn compute_mastery_breakdown(
    lesson_id: &str,
    read_completed: bool,
    exercises_attempted: i64,
    exercises_passed: i64,
    exercises_no_hint_passed: i64,
    unseen_attempted: i64,
    unseen_passed: i64,
    srs_state: &str,
    srs_stability: f64,
    srs_reps: i64,
    srs_due_at_ms: i64,
    srs_scheduled_days: f64,
    user_notes: String,
    now_ms: i64,
) -> EduMasteryBreakdown {
    let ex_acc = if exercises_attempted > 0 {
        ((exercises_passed as f64 / exercises_attempted as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let hint_indep = if exercises_passed > 0 {
        ((exercises_no_hint_passed as f64 / exercises_passed as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let unseen_acc = if unseen_attempted > 0 {
        ((unseen_passed as f64 / unseen_attempted as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let retention_score = if srs_reps >= 2 && srs_stability >= 1.5 {
        100.0
    } else if srs_reps >= 1 {
        50.0
    } else {
        0.0
    };

    let mut blocking_criteria = Vec::new();
    let ex_ok = exercises_passed >= 1 && ex_acc >= 80.0;
    if !ex_ok {
        blocking_criteria
            .push("Concluir exercícios práticos da lição com aproveitamento >= 80%.".into());
    }
    let hint_ok = exercises_passed >= 1 && hint_indep >= 75.0;
    if !hint_ok {
        blocking_criteria
            .push("Resolver ao menos 75% dos exercícios corretos sem uso de dicas.".into());
    }
    let unseen_ok = unseen_passed >= 1 && unseen_acc >= 75.0;
    if !unseen_ok {
        blocking_criteria
            .push("Acertar a posição inédita / prova de domínio (>= 75%, sem dicas).".into());
    }
    let retention_ok = srs_reps >= 2 && srs_stability >= 1.5;
    if !retention_ok {
        blocking_criteria.push(
            "Confirmar retenção em revisão espaçada FSRS-5 (ao menos 2 recordações estáveis)."
                .into(),
        );
    }

    let raw_composite =
        0.35 * ex_acc + 0.20 * hint_indep + 0.25 * unseen_acc + 0.20 * retention_score;

    let (mastery_status, mastery_score) = if ex_ok && hint_ok && unseen_ok && retention_ok {
        ("mastered".to_owned(), (raw_composite * 10.0).round() / 10.0)
    } else if ex_ok && hint_ok && unseen_ok {
        (
            "needs_retention".to_owned(),
            (raw_composite.min(89.9) * 10.0).round() / 10.0,
        )
    } else if exercises_attempted > 0 || unseen_attempted > 0 {
        (
            "practicing".to_owned(),
            (raw_composite.min(79.9) * 10.0).round() / 10.0,
        )
    } else if read_completed {
        // REGRA PEDAGÓGICA: leitura isolada nunca confere domínio (teto estrito de 15%)!
        ("reading".to_owned(), 15.0)
    } else {
        ("not_started".to_owned(), 0.0)
    };

    let is_due_for_review = srs_reps > 0
        && srs_due_at_ms > 0
        && srs_due_at_ms <= now_ms
        && mastery_status != "not_started";

    EduMasteryBreakdown {
        lesson_id: lesson_id.to_owned(),
        read_completed,
        exercises_attempted,
        exercises_passed,
        exercises_no_hint_passed,
        unseen_attempted,
        unseen_passed,
        exercise_accuracy_pct: (ex_acc * 10.0).round() / 10.0,
        hint_independence_pct: (hint_indep * 10.0).round() / 10.0,
        unseen_accuracy_pct: (unseen_acc * 10.0).round() / 10.0,
        retention_score_pct: retention_score,
        mastery_score,
        mastery_status,
        srs_state: srs_state.to_owned(),
        srs_stability: (srs_stability * 100.0).round() / 100.0,
        srs_reps,
        srs_due_at_ms,
        srs_scheduled_days: (srs_scheduled_days * 100.0).round() / 100.0,
        is_due_for_review,
        blocking_criteria,
        user_notes,
    }
}

/// Atualiza o estado FSRS-5 de retenção da lição após atividade prática ou revisão espaçada.
#[allow(clippy::too_many_arguments)]
pub fn step_lesson_fsrs(
    current_state: &str,
    stability: f64,
    difficulty: f64,
    reps: i64,
    lapses: i64,
    last_review_ms: Option<i64>,
    passed: bool,
    used_hint: bool,
    is_unseen: bool,
    now_ms: i64,
) -> (String, f64, f64, i64, i64, i64, f64) {
    let state = match current_state {
        "learning" => SrsState::Learning,
        "review" => SrsState::Review,
        "relearning" => SrsState::Relearning,
        _ => SrsState::New,
    };
    let card = FsrsCardState {
        state,
        stability: stability.max(0.0),
        difficulty: difficulty.clamp(1.0, 10.0),
        reps: reps.max(0) as u32,
        lapses: lapses.max(0) as u32,
    };
    let elapsed_days = last_review_ms
        .map(|prev| ((now_ms - prev).max(0) as f64) / 86_400_000.0)
        .unwrap_or(0.0);
    let rating = if !passed {
        FsrsRating::Again
    } else if used_hint {
        FsrsRating::Hard
    } else if is_unseen {
        FsrsRating::Easy
    } else {
        FsrsRating::Good
    };
    let out = schedule_review(card, rating, elapsed_days, DEFAULT_DESIRED_RETENTION);
    let due_ms = now_ms + (out.scheduled_days * 86_400_000.0).round() as i64;
    (
        out.state.as_str().to_owned(),
        out.stability,
        out.difficulty,
        out.reps as i64,
        out.lapses as i64,
        due_ms,
        out.scheduled_days,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_alone_never_grants_mastery() {
        let b = compute_mastery_breakdown(
            "tactics-b1",
            true,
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
            1_000,
        );
        assert_eq!(b.mastery_status, "reading");
        assert!(b.mastery_score <= 15.0);
        assert_eq!(b.blocking_criteria.len(), 4);
    }

    #[test]
    fn mastery_requires_accuracy_hint_independence_unseen_and_fsrs_retention() {
        // Exercícios + sem dica + inédita, mas sem retenção FSRS-5 -> `needs_retention`
        let b1 = compute_mastery_breakdown(
            "tactics-b1",
            true,
            2,
            2,
            2,
            1,
            1,
            "learning",
            1.2,
            1,
            10_000,
            1.0,
            String::new(),
            1_000,
        );
        assert_eq!(b1.mastery_status, "needs_retention");
        assert_eq!(b1.blocking_criteria.len(), 1);

        // Com retenção confirmada (reps >= 2, stability >= 1.5) -> `mastered`!
        let b2 = compute_mastery_breakdown(
            "tactics-b1",
            true,
            2,
            2,
            2,
            1,
            1,
            "review",
            4.5,
            2,
            100_000,
            4.0,
            String::new(),
            1_000,
        );
        assert_eq!(b2.mastery_status, "mastered");
        assert!(b2.mastery_score >= 95.0);
        assert!(b2.blocking_criteria.is_empty());

        // Se todas as soluções usaram dicas -> bloqueado por independência de dicas!
        let b3 = compute_mastery_breakdown(
            "tactics-b1",
            true,
            2,
            2,
            0,
            1,
            1,
            "review",
            4.5,
            2,
            100_000,
            4.0,
            String::new(),
            1_000,
        );
        assert_ne!(b3.mastery_status, "mastered");
        assert!(b3.blocking_criteria.iter().any(|c| c.contains("dicas")));
    }
}
