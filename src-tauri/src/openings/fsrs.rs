use serde::{Deserialize, Serialize};

/// Implementação determinística do algoritmo **FSRS-5** (Free Spaced Repetition Scheduler v5)
/// baseado na especificação aberta do projeto `open-spaced-repetition` (MIT).
/// https://github.com/open-spaced-repetition
pub const FSRS_ALGO_VERSION: &str = "fsrs-5-v1";
pub const DEFAULT_DESIRED_RETENTION: f64 = 0.90;
pub const MAX_INTERVAL_DAYS: f64 = 36_500.0;

/// 19 pesos padrão oficiais do FSRS-5 (`w[0..19]`).
pub const FSRS5_DEFAULT_WEIGHTS: [f64; 19] = [
    0.40255, 1.18385, 3.173, 15.69105, 7.1949, 0.5345, 1.4604, 0.0046, 1.54575, 0.1192, 1.01925,
    1.9395, 0.11, 0.29605, 2.2698, 0.2315, 2.9898, 0.51655, 0.6621,
];

const DECAY: f64 = -0.5;
const FACTOR: f64 = 19.0 / 81.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SrsState {
    New,
    Learning,
    Review,
    Relearning,
}

impl SrsState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Learning => "learning",
            Self::Review => "review",
            Self::Relearning => "relearning",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "learning" => Self::Learning,
            "review" => Self::Review,
            "relearning" => Self::Relearning,
            _ => Self::New,
        }
    }
}

/// Classificação FSRS (1 = Novamente, 2 = Difícil, 3 = Bom, 4 = Fácil).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FsrsRating {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

impl FsrsRating {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Again),
            2 => Some(Self::Hard),
            3 => Some(Self::Good),
            4 => Some(Self::Easy),
            _ => None,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FsrsCardState {
    pub state: SrsState,
    pub stability: f64,
    pub difficulty: f64,
    pub reps: u32,
    pub lapses: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FsrsScheduleOutcome {
    pub state: SrsState,
    pub stability: f64,
    pub difficulty: f64,
    pub retrievability: f64,
    pub scheduled_days: f64,
    pub reps: u32,
    pub lapses: u32,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FsrsIntervalPreview {
    pub again_days: f64,
    pub hard_days: f64,
    pub good_days: f64,
    pub easy_days: f64,
}

/// Probabilidade de lembrança `R(t, S) = (1 + FACTOR * t / S)^DECAY`.
pub fn retrievability(elapsed_days: f64, stability: f64) -> f64 {
    if stability <= 0.0 {
        return 0.0;
    }
    let t = elapsed_days.max(0.0);
    (1.0 + FACTOR * t / stability).powf(DECAY).clamp(0.0, 1.0)
}

/// Intervalo (em dias) para atingir a retenção desejada `r` dada a estabilidade `S`.
pub fn next_interval_days(stability: f64, desired_retention: f64) -> f64 {
    let r = desired_retention.clamp(0.70, 0.99);
    let raw = (stability.max(0.1) / FACTOR) * (r.powf(1.0 / DECAY) - 1.0);
    raw.round().clamp(1.0, MAX_INTERVAL_DAYS)
}

fn init_stability(rating: FsrsRating) -> f64 {
    FSRS5_DEFAULT_WEIGHTS[(rating.as_u8() - 1) as usize].max(0.1)
}

fn init_difficulty(rating: FsrsRating) -> f64 {
    let g = f64::from(rating.as_u8());
    let raw = FSRS5_DEFAULT_WEIGHTS[4] - (FSRS5_DEFAULT_WEIGHTS[5] * (g - 1.0)).exp() + 1.0;
    raw.clamp(1.0, 10.0)
}

fn next_difficulty(current_d: f64, rating: FsrsRating) -> f64 {
    let g = f64::from(rating.as_u8());
    let delta = -FSRS5_DEFAULT_WEIGHTS[6] * (g - 3.0);
    let linear_damped = current_d + delta * (10.0 - current_d) / 9.0;
    let d0_easy = init_difficulty(FsrsRating::Easy);
    let mean_reverted =
        FSRS5_DEFAULT_WEIGHTS[7] * d0_easy + (1.0 - FSRS5_DEFAULT_WEIGHTS[7]) * linear_damped;
    mean_reverted.clamp(1.0, 10.0)
}

fn short_term_stability(stability: f64, rating: FsrsRating) -> f64 {
    let g = f64::from(rating.as_u8());
    let factor = (FSRS5_DEFAULT_WEIGHTS[17] * (g - 3.0 + FSRS5_DEFAULT_WEIGHTS[18])).exp();
    (stability.max(0.1) * factor).max(0.1)
}

fn next_recall_stability(d: f64, s: f64, r: f64, rating: FsrsRating) -> f64 {
    let hard_penalty = if rating == FsrsRating::Hard {
        FSRS5_DEFAULT_WEIGHTS[15]
    } else {
        1.0
    };
    let easy_bonus = if rating == FsrsRating::Easy {
        FSRS5_DEFAULT_WEIGHTS[16]
    } else {
        1.0
    };
    let gain = FSRS5_DEFAULT_WEIGHTS[8].exp()
        * (11.0 - d)
        * s.max(0.1).powf(-FSRS5_DEFAULT_WEIGHTS[9])
        * ((FSRS5_DEFAULT_WEIGHTS[10] * (1.0 - r)).exp() - 1.0)
        * hard_penalty
        * easy_bonus;
    (s.max(0.1) * (1.0 + gain)).max(0.1)
}

fn next_forget_stability(d: f64, s: f64, r: f64) -> f64 {
    let s_new = FSRS5_DEFAULT_WEIGHTS[11]
        * d.powf(-FSRS5_DEFAULT_WEIGHTS[12])
        * ((s.max(0.1) + 1.0).powf(FSRS5_DEFAULT_WEIGHTS[13]) - 1.0)
        * (FSRS5_DEFAULT_WEIGHTS[14] * (1.0 - r)).exp();
    s_new.min(s.max(0.1)).max(0.1)
}

/// Aplica uma revisão FSRS-5 sobre o estado atual do cartão e devolve o novo estado e intervalo.
pub fn schedule_review(
    card: FsrsCardState,
    rating: FsrsRating,
    elapsed_days: f64,
    desired_retention: f64,
) -> FsrsScheduleOutcome {
    let elapsed = elapsed_days.max(0.0);

    if card.state == SrsState::New || card.stability <= 0.0 {
        let s = init_stability(rating);
        let d = init_difficulty(rating);
        let (state, scheduled_days, lapses) = match rating {
            FsrsRating::Again => (SrsState::Learning, 10.0 / 1440.0, card.lapses + 1), // 10 min
            FsrsRating::Hard => (SrsState::Learning, 0.5, card.lapses),                // 12 h
            FsrsRating::Good => (
                SrsState::Review,
                next_interval_days(s, desired_retention),
                card.lapses,
            ),
            FsrsRating::Easy => (
                SrsState::Review,
                next_interval_days(s, desired_retention).max(4.0),
                card.lapses,
            ),
        };
        return FsrsScheduleOutcome {
            state,
            stability: round4(s),
            difficulty: round4(d),
            retrievability: 1.0,
            scheduled_days: round4(scheduled_days),
            reps: card.reps + 1,
            lapses,
        };
    }

    let r = retrievability(elapsed, card.stability);
    let d_next = next_difficulty(card.difficulty.clamp(1.0, 10.0), rating);

    let same_day = elapsed < 1.0;
    match rating {
        FsrsRating::Again => {
            let s_next = if same_day {
                short_term_stability(card.stability, rating).min(card.stability)
            } else {
                next_forget_stability(d_next, card.stability, r)
            };
            FsrsScheduleOutcome {
                state: SrsState::Relearning,
                stability: round4(s_next),
                difficulty: round4(d_next),
                retrievability: round4(r),
                scheduled_days: round4(10.0 / 1440.0), // 10 minutos
                reps: card.reps + 1,
                lapses: card.lapses + 1,
            }
        }
        FsrsRating::Hard | FsrsRating::Good | FsrsRating::Easy => {
            let s_next = if same_day {
                short_term_stability(card.stability, rating)
            } else {
                next_recall_stability(d_next, card.stability, r, rating)
            };
            let mut interval = next_interval_days(s_next, desired_retention);
            if rating == FsrsRating::Hard {
                interval = interval
                    .min(next_interval_days(card.stability, desired_retention))
                    .max(1.0);
            } else if rating == FsrsRating::Easy {
                interval = interval.max(next_interval_days(s_next, desired_retention) + 1.0);
            }
            FsrsScheduleOutcome {
                state: SrsState::Review,
                stability: round4(s_next),
                difficulty: round4(d_next),
                retrievability: round4(r),
                scheduled_days: round4(interval.min(MAX_INTERVAL_DAYS)),
                reps: card.reps + 1,
                lapses: card.lapses,
            }
        }
    }
}

pub fn preview_intervals(card: FsrsCardState, elapsed_days: f64) -> FsrsIntervalPreview {
    let r = DEFAULT_DESIRED_RETENTION;
    FsrsIntervalPreview {
        again_days: schedule_review(card, FsrsRating::Again, elapsed_days, r).scheduled_days,
        hard_days: schedule_review(card, FsrsRating::Hard, elapsed_days, r).scheduled_days,
        good_days: schedule_review(card, FsrsRating::Good, elapsed_days, r).scheduled_days,
        easy_days: schedule_review(card, FsrsRating::Easy, elapsed_days, r).scheduled_days,
    }
}

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fsrs5_retrievability_anchors_at_90_percent_when_elapsed_equals_stability() {
        let r = retrievability(10.0, 10.0);
        assert!((r - 0.90).abs() < 1e-6, "R(S, S) deve ser 0.90, obtido {r}");
        let ivl = next_interval_days(10.0, 0.90);
        assert_eq!(ivl, 10.0);
    }

    #[test]
    fn fsrs5_grows_stability_on_recall_and_resets_interval_on_lapse() {
        let new_card = FsrsCardState {
            state: SrsState::New,
            stability: 0.0,
            difficulty: 0.0,
            reps: 0,
            lapses: 0,
        };
        let first = schedule_review(new_card, FsrsRating::Good, 0.0, DEFAULT_DESIRED_RETENTION);
        assert_eq!(first.state, SrsState::Review);
        assert!(first.scheduled_days >= 3.0);
        assert_eq!(first.lapses, 0);

        let second = schedule_review(
            FsrsCardState {
                state: first.state,
                stability: first.stability,
                difficulty: first.difficulty,
                reps: first.reps,
                lapses: first.lapses,
            },
            FsrsRating::Good,
            first.scheduled_days,
            DEFAULT_DESIRED_RETENTION,
        );
        assert!(second.stability > first.stability);
        assert!(second.scheduled_days > first.scheduled_days);

        let lapse = schedule_review(
            FsrsCardState {
                state: second.state,
                stability: second.stability,
                difficulty: second.difficulty,
                reps: second.reps,
                lapses: second.lapses,
            },
            FsrsRating::Again,
            second.scheduled_days,
            DEFAULT_DESIRED_RETENTION,
        );
        assert_eq!(lapse.state, SrsState::Relearning);
        assert_eq!(lapse.lapses, 1);
        assert!(lapse.stability < second.stability);
        assert!(lapse.difficulty > second.difficulty);
        assert!(lapse.scheduled_days < 0.02);
    }
}
