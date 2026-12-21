use crate::models::{EngagementHistory, Post, RankWeights, ScoreBreakdown, User};
use chrono::{DateTime, Utc};

/// Feature extraction + scoring.
///
/// Each component is deliberately simple and inspectable — the point of the
/// project is to mirror LinkedIn's *structure* (two-pass, multi-objective,
/// named signals), not to reproduce their models.

/// Jaccard similarity between two interest sets — stand-in for the
/// embedding-similarity retrieval LinkedIn now uses ("high-quality
/// representation of members and content").
pub fn interest_similarity(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let set_a: std::collections::HashSet<_> = a.iter().collect();
    let set_b: std::collections::HashSet<_> = b.iter().collect();
    let inter = set_a.intersection(&set_b).count() as f64;
    let union = set_a.union(&set_b).count() as f64;
    inter / union
}

/// Learned preference for an interest, defaulting to a neutral 0.5.
fn interest_weight(history: &EngagementHistory, interest: &str) -> f64 {
    history
        .interest_weights
        .iter()
        .find(|(name, _)| name == interest)
        .map(|(_, w)| *w)
        .unwrap_or(0.5)
}

/// Predicted passive consumption: a pCTR-like term blended with average
/// dwell time, gated by content affinity.
fn passive_score(viewer: &User, post: &Post, history: &EngagementHistory) -> f64 {
    let affinity = post
        .interests
        .iter()
        .map(|i| {
            interest_similarity(std::slice::from_ref(i), &viewer.interests)
                * interest_weight(history, i)
        })
        .fold(0.0, f64::max);

    // Smoothed CTR proxy from observed counters.
    let ctr = if post.impressions > 0 {
        (post.likes + post.comments) as f64 / post.impressions as f64
    } else {
        0.0
    };
    let ctr_component = ctr.min(1.0);

    // Dwell proxy: longer average dwell => more value (LinkedIn's dwell-time post).
    // Saturate at ~30s so one viral post can't dominate.
    let dwell_component = (post.avg_dwell_ms() / 30_000.0).min(1.0);

    0.5 * ctr_component + 0.3 * dwell_component + 0.2 * affinity
}

/// Predicted active contribution: comments + reshares normalized, weighted
/// by affinity — the "active consumption" side of the utility function.
fn active_score(viewer: &User, post: &Post, history: &EngagementHistory) -> f64 {
    let base = if post.impressions > 0 {
        (post.comments as f64 + 2.0 * post.reshares as f64) / post.impressions as f64
    } else {
        0.0
    };
    let affinity = interest_similarity(&post.interests, &viewer.interests);
    let learned = post
        .interests
        .iter()
        .map(|i| interest_weight(history, i))
        .fold(0.0, f64::max);
    base.min(1.0) * (0.5 * affinity + 0.5 * learned)
}

/// Exponential freshness decay with a configurable half-life.
fn freshness_score(post: &Post, now: DateTime<Utc>, half_life_hours: f64) -> f64 {
    let age_hours = (now - post.created_at).num_seconds() as f64 / 3600.0;
    if age_hours <= 0.0 {
        return 1.0;
    }
    0.5f64.powf(age_hours / half_life_hours)
}

/// Network-distance prior: closer ties rank higher, matching LinkedIn's
/// original "network distance" feature.
pub fn network_prior(degree: u32) -> f64 {
    match degree {
        1 => 1.0,
        2 => 0.6,
        3 => 0.3,
        _ => 0.1,
    }
}

/// Creator-side feedback penalty: posts whose author has a history of
/// low-quality engagement (high impressions, near-zero dwell) get demoted —
/// the "creator side feedback optimization" objective.
fn ecosystem_penalty(post: &Post) -> f64 {
    if post.impressions < 100 {
        return 0.0;
    }
    let dwell_ratio = post.avg_dwell_ms() / 5_000.0; // 5s = healthy baseline
    if dwell_ratio < 0.2 {
        1.0 - dwell_ratio / 0.2 // ramps 0 -> 1 as dwell collapses
    } else {
        0.0
    }
}

/// Combine components into the final utility score plus an inspectable
/// breakdown (useful for explaining *why* a post ranked where it did).
///
/// U = w_passive * F_passive + w_active * F_active + w_fresh * F_fresh
///     + w_net * prior - w_eco * penalty
pub fn score_detailed(
    viewer: &User,
    post: &Post,
    degree: u32,
    history: &EngagementHistory,
    weights: &RankWeights,
    now: DateTime<Utc>,
) -> (f64, ScoreBreakdown) {
    let breakdown = ScoreBreakdown {
        passive: passive_score(viewer, post, history),
        active: active_score(viewer, post, history),
        freshness: freshness_score(post, now, weights.freshness_half_life_hours),
        network_prior: network_prior(degree),
        ecosystem_penalty: ecosystem_penalty(post),
    };
    let total = weights.passive * breakdown.passive
        + weights.active * breakdown.active
        + weights.freshness * breakdown.freshness
        + weights.network * breakdown.network_prior
        - weights.ecosystem * breakdown.ecosystem_penalty;
    (total, breakdown)
}
