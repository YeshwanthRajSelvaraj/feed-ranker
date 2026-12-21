use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A member of the network. `degree` is graph distance from the viewer
/// (1 = connection, 2 = second-degree, ...). LinkedIn's earliest public
/// ranking description used exactly this signal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: u64,
    pub name: String,
    /// Skills/interests used for content affinity.
    pub interests: Vec<String>,
}

/// An update in the candidate pool.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Post {
    pub id: u64,
    pub author_id: u64,
    pub text: String,
    pub interests: Vec<String>,
    pub created_at: DateTime<Utc>,
    /// Running counters, updated as simulated engagements arrive.
    pub likes: u64,
    pub comments: u64,
    pub reshares: u64,
    pub total_dwell_ms: u64,
    pub impressions: u64,
}

impl Post {
    pub fn new(
        id: u64,
        author_id: u64,
        text: &str,
        interests: &[&str],
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            author_id,
            text: text.to_string(),
            interests: interests.iter().map(|s| s.to_string()).collect(),
            created_at,
            likes: 0,
            comments: 0,
            reshares: 0,
            total_dwell_ms: 0,
            impressions: 0,
        }
    }

    /// Average dwell time per impression — the "dwell time" signal LinkedIn
    /// describes as a proxy for content value to the viewer.
    pub fn avg_dwell_ms(&self) -> f64 {
        if self.impressions == 0 {
            return 0.0;
        }
        self.total_dwell_ms as f64 / self.impressions as f64
    }
}

/// A viewer's interaction history, used by the engagement model.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EngagementHistory {
    /// post_id -> dwell ms observed
    pub dwells: Vec<(u64, u64)>,
    /// Interest -> implicit preference weight, learned from history.
    pub interest_weights: Vec<(String, f64)>,
}

/// Result of scoring one post for one viewer.
#[derive(Debug, Clone, Serialize)]
pub struct ScoredPost {
    pub post_id: u64,
    pub author_id: u64,
    pub score: f64,
    pub breakdown: ScoreBreakdown,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScoreBreakdown {
    /// Predicted passive consumption (click + dwell).
    pub passive: f64,
    /// Predicted active contribution (comment + reshare).
    pub active: f64,
    /// Freshness component.
    pub freshness: f64,
    /// Network-distance prior.
    pub network_prior: f64,
    /// Creator-side / ecosystem penalty.
    pub ecosystem_penalty: f64,
}

/// Tunable weights. Mirrors the alpha/lambda split in LinkedIn's
/// multi-task utility function: passive vs. active objectives.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankWeights {
    /// Weight on predicted passive consumption (pCTR-like + dwell).
    pub passive: f64,
    /// Weight on predicted active contribution (comment/reshare).
    pub active: f64,
    /// Weight on freshness.
    pub freshness: f64,
    /// Weight on network distance prior.
    pub network: f64,
    /// Half-life (hours) for freshness decay.
    pub freshness_half_life_hours: f64,
    /// Weight on creator-side feedback penalty.
    pub ecosystem: f64,
}

impl Default for RankWeights {
    fn default() -> Self {
        Self {
            passive: 1.0,
            active: 0.6,
            freshness: 0.4,
            network: 0.3,
            freshness_half_life_hours: 48.0,
            ecosystem: 0.2,
        }
    }
}
