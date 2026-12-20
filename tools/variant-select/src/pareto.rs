//! Pareto frontier: which variants nothing else beats on every axis.

use crate::variant::Score;

/// Indices of the scores that are not dominated.
///
/// A score is dominated when another one is not worse on every axis
/// (correctness, median, p95, peak allocation, panics) and better on at least
/// one. The result keeps input order.
pub fn pareto_indices(scores: &[Score]) -> Vec<usize> {
    (0..scores.len())
        .filter(|&i| {
            !scores
                .iter()
                .enumerate()
                .any(|(j, other)| j != i && other.dominates(&scores[i]))
        })
        .collect()
}
