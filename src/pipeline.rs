use crate::models::{Post, ScoredPost, User};
use crate::scoring;
use std::collections::HashMap;

/// Union of nearby authors and two discovery channels, in corpus order.
pub fn retrieve_candidates<'a>(
    _viewer: &User,
    all_posts: &'a [Post],
    degrees: &HashMap<u64, u32>,
    trending_ids: &[u64],
    interest_matches: &[u64],
) -> Vec<&'a Post> {
    let discovery: std::collections::HashSet<_> = trending_ids
        .iter()
        .chain(interest_matches)
        .copied()
        .collect();
    // Each post occurs once in the corpus, even when several channels match.
    all_posts
        .iter()
        .filter(|post| {
            matches!(degrees.get(&post.author_id), Some(1 | 2)) || discovery.contains(&post.id)
        })
        .collect()
}

/// Pass 2: score and rerank candidates for the viewer.
pub fn rank(
    viewer: &User,
    candidates: Vec<&Post>,
    degrees: &HashMap<u64, u32>,
    history: &crate::models::EngagementHistory,
    weights: &crate::models::RankWeights,
    now: chrono::DateTime<chrono::Utc>,
    top_k: usize,
) -> Vec<ScoredPost> {
    let mut scored: Vec<ScoredPost> = candidates
        .into_iter()
        .map(|post| {
            let degree = degrees.get(&post.author_id).copied().unwrap_or(u32::MAX);
            let (score, breakdown) =
                scoring::score_detailed(viewer, post, degree, history, weights, now);
            ScoredPost {
                post_id: post.id,
                author_id: post.author_id,
                score,
                breakdown,
            }
        })
        .collect();

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(top_k);
    scored
}
