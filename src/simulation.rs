use crate::models::{EngagementHistory, Post, User};
use chrono::{Duration, Utc};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;

/// Deterministic synthetic network generator.
///
/// Produces a small "LinkedIn": users with interest profiles, posts with
/// engagement counters, a degree map (network distance from viewer 0),
/// and an engagement history for the viewer.

pub const INTERESTS: &[&str] = &[
    "rust",
    "distributed-systems",
    "ml",
    "startups",
    "careers",
    "kubernetes",
    "databases",
    "frontend",
    "security",
    "leadership",
];

pub struct SimulatedNetwork {
    pub viewer: User,
    pub users: Vec<User>,
    pub posts: Vec<Post>,
    pub degrees: HashMap<u64, u32>, // author_id -> distance from viewer
    pub history: EngagementHistory,
}

fn random_interests(rng: &mut StdRng, n: usize) -> Vec<String> {
    let mut pool: Vec<&str> = INTERESTS.to_vec();
    let mut out = Vec::new();
    for _ in 0..n.min(pool.len()) {
        let idx = rng.gen_range(0..pool.len());
        out.push(pool.remove(idx).to_string());
    }
    out
}

pub fn generate(seed: u64, n_users: usize, n_posts: usize) -> SimulatedNetwork {
    let mut rng = StdRng::seed_from_u64(seed);
    let now = chrono::DateTime::<Utc>::from(std::time::SystemTime::now());

    // Viewer.
    let viewer = User {
        id: 0,
        name: "Viewer".into(),
        interests: random_interests(&mut rng, 4),
    };

    // Other users.
    let users: Vec<User> = (1..=n_users)
        .map(|id| User {
            id: id as u64,
            name: format!("user_{id}"),
            interests: {
                let count = rng.gen_range(2..=4);
                random_interests(&mut rng, count)
            },
        })
        .collect();

    // Degrees: ~20% 1st-degree, ~30% 2nd, rest farther.
    let mut degrees = HashMap::new();
    for u in &users {
        let r: f64 = rng.gen();
        let degree = if r < 0.2 {
            1
        } else if r < 0.5 {
            2
        } else if r < 0.8 {
            3
        } else {
            4
        };
        degrees.insert(u.id, degree);
    }

    // Posts: authors drawn from all users; some deliberately "viral"
    // (high impressions, varied dwell) to exercise scoring paths.
    let mut posts = Vec::new();
    for i in 0..n_posts {
        let author = &users[rng.gen_range(0..users.len())];
        let age_hours = rng.gen_range(0.0..240.0); // up to 10 days old
        let created = now - Duration::minutes((age_hours * 60.0) as i64);
        let viral = rng.gen_range(0..10) == 0;
        let (impressions, likes, comments, reshares, dwell) = if viral {
            (
                rng.gen_range(5_000..50_000),
                rng.gen_range(500..5_000),
                rng.gen_range(50..500),
                rng.gen_range(20..300),
                rng.gen_range(10_000..60_000) * rng.gen_range(100..2_000),
            )
        } else {
            (
                rng.gen_range(50..2_000),
                rng.gen_range(5..200),
                rng.gen_range(0..20),
                rng.gen_range(0..10),
                rng.gen_range(1_000..8_000) * rng.gen_range(1..50),
            )
        };
        let mut p = Post::new(
            i as u64 + 1,
            author.id,
            &format!("post {} by {}", i, author.name),
            &{
                let count = rng.gen_range(1..=3);
                random_interests(&mut rng, count)
            }
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>(),
            created,
        );
        p.impressions = impressions;
        p.likes = likes;
        p.comments = comments;
        p.reshares = reshares;
        p.total_dwell_ms = dwell;
        posts.push(p);
    }

    // One "engagement-bait" post: huge impressions, tiny dwell -> should be
    // penalized by the ecosystem term.
    if let Some(bait) = posts.iter_mut().find(|p| p.impressions > 10_000) {
        bait.total_dwell_ms = bait.impressions * 200; // 200ms avg dwell
    }

    // Viewer history: dwell on posts sharing viewer interests.
    let mut dwells = Vec::new();
    let mut interest_weights: HashMap<String, f64> = HashMap::new();
    for interest in &viewer.interests {
        interest_weights.insert(interest.clone(), rng.gen_range(0.6..1.0));
    }
    for p in posts.iter().take(50) {
        dwells.push((p.id, rng.gen_range(500..20_000)));
    }

    SimulatedNetwork {
        viewer,
        users,
        posts,
        degrees,
        history: EngagementHistory {
            dwells,
            interest_weights: interest_weights.into_iter().collect(),
        },
    }
}

/// Pass-1 helper inputs: trending = top posts by raw engagement;
/// interest_matches = posts sharing >=1 interest with viewer.
pub fn trending_ids(posts: &[Post], k: usize) -> Vec<u64> {
    let mut scored: Vec<(u64, u64)> = posts
        .iter()
        .map(|p| (p.id, p.likes + p.comments + p.reshares))
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1));
    scored.into_iter().take(k).map(|(id, _)| id).collect()
}

pub fn interest_matches(viewer: &User, posts: &[Post], k: usize) -> Vec<u64> {
    let mut scored: Vec<(u64, f64)> = posts
        .iter()
        .map(|p| {
            let sim = crate::scoring::interest_similarity(&p.interests, &viewer.interests);
            (p.id, sim)
        })
        .filter(|(_, s)| *s > 0.0)
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.into_iter().take(k).map(|(id, _)| id).collect()
}
