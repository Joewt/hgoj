//! Pure-function multi-player Elo Rating engine (Codeforces-inspired).

pub const DEFAULT_INITIAL_RATING: i32 = 1500;
pub const MIN_RATING: i32 = 1;

#[derive(Debug, Clone, Copy)]
pub struct RatingParticipantInput {
    pub user_id: i64,
    /// 1-based competition rank (ties share the same rank value).
    pub rank: i32,
    pub old_rating: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RatingParticipantOutput {
    pub user_id: i64,
    pub rank: i32,
    pub old_rating: i32,
    pub new_rating: i32,
    pub delta: i32,
}

fn win_probability(ra: f64, rb: f64) -> f64 {
    1.0 / (1.0 + 10.0_f64.powf((rb - ra) / 400.0))
}

fn expected_seed(ratings: &[f64], skip_idx: usize, candidate_rating: f64) -> f64 {
    let mut seed = 1.0_f64;
    for (j, &rj) in ratings.iter().enumerate() {
        if j != skip_idx {
            seed += win_probability(rj, candidate_rating);
        }
    }
    seed
}

/// Calculate rating updates for a single official contest (requires at least 2 participants).
pub fn calculate_contest_ratings(
    participants: &[RatingParticipantInput],
) -> Vec<RatingParticipantOutput> {
    let n = participants.len();
    if n < 2 {
        return vec![];
    }

    // Group ties by rank and assign arithmetic midpoint rank within each tied group.
    let mut rank_counts: std::collections::HashMap<i32, usize> = std::collections::HashMap::new();
    for p in participants {
        *rank_counts.entry(p.rank).or_insert(0) += 1;
    }

    let ratings: Vec<f64> = participants.iter().map(|p| p.old_rating as f64).collect();
    let mut deltas: Vec<i32> = Vec::with_capacity(n);

    for (i, p) in participants.iter().enumerate() {
        let seed = expected_seed(&ratings, i, ratings[i]);
        let group_size = *rank_counts.get(&p.rank).unwrap_or(&1) as f64;
        // If two people tie at rank 1, their group occupies positions [1, 2] -> midpoint 1.5
        let effective_rank = (p.rank as f64) + (group_size - 1.0) / 2.0;
        let target_rank = (seed * effective_rank).sqrt();

        // Binary search performance rating R in [1, 4500] where expected_seed(R) == target_rank
        let mut lo = 1.0_f64;
        let mut hi = 4500.0_f64;
        for _ in 0..40 {
            let mid = (lo + hi) * 0.5;
            if expected_seed(&ratings, i, mid) < target_rank {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let perf = (lo + hi) * 0.5;
        let delta = ((perf - ratings[i]) / 2.0).round() as i32;
        deltas.push(delta);
    }

    // Zero-sum anti-inflation correction
    let sum_delta: i64 = deltas.iter().map(|&d| d as i64).sum();
    let inc = ((-sum_delta) / (n as i64)) as i32;
    for d in &mut deltas {
        *d += inc;
    }

    participants
        .iter()
        .zip(deltas)
        .map(|(p, raw_delta)| {
            let new_rating = (p.old_rating + raw_delta).max(MIN_RATING);
            let delta = new_rating - p.old_rating;
            RatingParticipantOutput {
                user_id: p.user_id,
                rank: p.rank,
                old_rating: p.old_rating,
                new_rating,
                delta,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_ratings_winner_gains_loser_loses() {
        let input = vec![
            RatingParticipantInput {
                user_id: 1,
                rank: 1,
                old_rating: 1500,
            },
            RatingParticipantInput {
                user_id: 2,
                rank: 2,
                old_rating: 1500,
            },
            RatingParticipantInput {
                user_id: 3,
                rank: 3,
                old_rating: 1500,
            },
        ];
        let out = calculate_contest_ratings(&input);
        assert_eq!(out.len(), 3);
        assert!(out[0].delta > 0);
        assert!(out[0].delta > out[1].delta);
        assert!(out[1].delta > out[2].delta);
        assert!(out[2].delta < 0);
        assert!((out[0].delta + out[1].delta + out[2].delta).abs() <= 3);
    }

    #[test]
    fn tied_equal_ratings_produce_equal_deltas() {
        let input = vec![
            RatingParticipantInput {
                user_id: 1,
                rank: 1,
                old_rating: 1500,
            },
            RatingParticipantInput {
                user_id: 2,
                rank: 1,
                old_rating: 1500,
            },
            RatingParticipantInput {
                user_id: 3,
                rank: 3,
                old_rating: 1500,
            },
        ];
        let out = calculate_contest_ratings(&input);
        assert_eq!(out[0].delta, out[1].delta);
        assert!(out[0].delta > 0);
        assert!(out[2].delta < 0);
    }

    #[test]
    fn upset_gives_bigger_gain_to_underdog() {
        let input = vec![
            RatingParticipantInput {
                user_id: 1,
                rank: 1,
                old_rating: 1200,
            },
            RatingParticipantInput {
                user_id: 2,
                rank: 2,
                old_rating: 2000,
            },
        ];
        let out = calculate_contest_ratings(&input);
        assert!(out[0].delta > 80);
        assert!(out[1].delta < -80);
    }

    #[test]
    fn single_participant_returns_empty() {
        let input = vec![RatingParticipantInput {
            user_id: 1,
            rank: 1,
            old_rating: 1500,
        }];
        assert!(calculate_contest_ratings(&input).is_empty());
        assert!(calculate_contest_ratings(&[]).is_empty());
    }

    #[test]
    fn rating_never_drops_below_min_floor() {
        let input = vec![
            RatingParticipantInput {
                user_id: 1,
                rank: 1,
                old_rating: 100,
            },
            RatingParticipantInput {
                user_id: 2,
                rank: 2,
                old_rating: 100,
            },
        ];
        let out = calculate_contest_ratings(&input);
        assert_eq!(out.len(), 2);
        assert!(out[1].new_rating >= MIN_RATING);
        assert_eq!(out[1].delta, out[1].new_rating - out[1].old_rating);
    }
}
