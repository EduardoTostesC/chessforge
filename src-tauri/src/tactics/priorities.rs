use std::{collections::HashMap, path::Path};

use crate::{
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    schema::TacticalPriorityTheme,
    tracks::{all_track_blueprints, normalize_theme_slugs},
};

/// Identifica os temas táticos prioritários do jogador segundo modalidade (`All`, `Classical`,
/// `Rapid`, `Blitz`), gravidade média ($\overline{\Delta W}$), frequência real com encolhimento
/// de amostra pequena $n/(n+5)$ e dificuldade/taxa de acerto nos exercícios locais do tema.
pub fn compute_tactical_priorities(
    db_path: &Path,
    modality_filter: Option<&str>,
) -> AppResult<Vec<TacticalPriorityTheme>> {
    let conn = connect(db_path)?;
    let modality = modality_filter
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
        .unwrap_or("All");

    let sql = if modality == "All" {
        "SELECT t.pattern, t.win_pct_loss, COALESCE(t.cpl, 0.0), ga.game_id
         FROM move_diagnostic_tags t
         INNER JOIN game_analyses ga ON ga.id = t.analysis_id
         INNER JOIN games g ON g.id = ga.game_id
         WHERE g.ownership = 'personal'
           AND t.pattern IN (
             'hanging_piece', 'unanswered_threat', 'missed_mate', 'fork',
             'pin', 'skewer', 'discovered_attack', 'king_safety',
             'inferior_defense', 'endgame_error', 'material_loss'
           )"
    } else {
        "SELECT t.pattern, t.win_pct_loss, COALESCE(t.cpl, 0.0), ga.game_id
         FROM move_diagnostic_tags t
         INNER JOIN game_analyses ga ON ga.id = t.analysis_id
         INNER JOIN games g ON g.id = ga.game_id
         WHERE g.ownership = 'personal'
           AND g.normalized_modality = ?1
           AND t.pattern IN (
             'hanging_piece', 'unanswered_threat', 'missed_mate', 'fork',
             'pin', 'skewer', 'discovered_attack', 'king_safety',
             'inferior_defense', 'endgame_error', 'material_loss'
           )"
    };

    #[derive(Default)]
    struct Bucket {
        count: usize,
        win_loss_sum: f64,
        cpl_sum: f64,
        game_ids: Vec<i64>,
    }

    let mut buckets: HashMap<String, Bucket> = HashMap::new();
    {
        let mut st = conn.prepare(sql).map_err(db_error)?;
        let rows: Vec<(String, f64, f64, i64)> = if modality == "All" {
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(db_error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_error)?
        } else {
            st.query_map([modality], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?
        };

        for (pattern, win_loss, cpl, game_id) in rows {
            let slugs = normalize_theme_slugs(&[], &pattern, "tactics");
            let primary_slug = if slugs.iter().any(|s| s == &pattern) {
                pattern.clone()
            } else {
                slugs
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "hanging_piece".to_owned())
            };
            let entry = buckets.entry(primary_slug).or_default();
            entry.count += 1;
            entry.win_loss_sum += win_loss.max(0.0);
            entry.cpl_sum += cpl.max(0.0);
            if !entry.game_ids.contains(&game_id) && entry.game_ids.len() < 10 {
                entry.game_ids.push(game_id);
            }
        }
    }

    let blueprints = all_track_blueprints();
    let name_map: HashMap<&str, &str> = blueprints.iter().map(|b| (b.slug, b.name)).collect();

    let mut out = Vec::new();
    for (slug, bucket) in buckets {
        if bucket.count == 0 {
            continue;
        }
        let avg_win = bucket.win_loss_sum / bucket.count as f64;
        let avg_cpl = bucket.cpl_sum / bucket.count as f64;

        let available_exercises: usize = conn
            .query_row(
                "SELECT COUNT(DISTINCT exercise_id) FROM tactical_theme_index WHERE theme_slug = ?1",
                [&slug],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as usize;

        let (att, sol): (i64, i64) = conn
            .query_row(
                "SELECT COUNT(*), SUM(CASE WHEN a.solved = 1 THEN 1 ELSE 0 END)
                 FROM academy_attempts a
                 INNER JOIN tactical_theme_index ti ON ti.exercise_id = a.exercise_id
                 WHERE ti.theme_slug = ?1",
                [&slug],
                |r| {
                    Ok((
                        r.get::<_, Option<i64>>(0)?.unwrap_or(0),
                        r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    ))
                },
            )
            .unwrap_or((0, 0));

        let local_solve_rate_pct = if att > 0 {
            Some(((sol as f64 / att as f64) * 1000.0).round() / 10.0)
        } else {
            None
        };

        // Fórmula explícita: encolhimento n/(n+5) * (frequência + gravidade + dificuldade observada)
        let n = bucket.count as f64;
        let shrinkage = n / (n + 5.0);
        let freq_term = (n / 12.0).min(1.0);
        let sev_term = (avg_win / 25.0).min(1.0);
        let diff_term = match local_solve_rate_pct {
            Some(rate) => ((100.0 - rate) / 100.0).clamp(0.15, 1.0),
            None => 0.55,
        };
        let priority_score =
            ((100.0 * shrinkage * (0.40 * freq_term + 0.35 * sev_term + 0.25 * diff_term)) * 10.0)
                .round()
                / 10.0;

        let sample_warning = if bucket.count < 3 {
            Some("Amostra preliminar (< 3 erros observados nesta modalidade).".into())
        } else {
            None
        };
        let theme_name = name_map
            .get(slug.as_str())
            .copied()
            .unwrap_or(slug.as_str())
            .to_owned();

        let rationale = format!(
            "{} erro(s) em {} (perda média ΔW {:.1}%, CPL {:.0}){}.",
            bucket.count,
            if modality == "All" {
                "todas as modalidades"
            } else {
                modality
            },
            avg_win,
            avg_cpl,
            match local_solve_rate_pct {
                Some(r) => format!("; taxa de acerto local no tema: {r:.1}%"),
                None => String::new(),
            }
        );

        out.push(TacticalPriorityTheme {
            theme_slug: slug,
            theme_name,
            modality: modality.to_owned(),
            error_count: bucket.count,
            avg_win_pct_loss: (avg_win * 10.0).round() / 10.0,
            avg_cpl: (avg_cpl * 10.0).round() / 10.0,
            local_solve_rate_pct,
            available_exercises,
            priority_score,
            sample_warning,
            rationale,
            sample_game_ids: bucket.game_ids,
        });
    }

    out.sort_by(|a, b| {
        b.priority_score
            .partial_cmp(&a.priority_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.error_count.cmp(&a.error_count))
    });

    Ok(out)
}
