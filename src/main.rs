mod models;
mod pipeline;
mod scoring;
mod simulation;

use chrono::Utc;
use clap::Parser;
use models::RankWeights;

#[derive(Parser)]
#[command(about = "Mini LinkedIn-style feed ranking engine (two-pass, multi-objective)")]
struct Args {
    /// RNG seed for the synthetic network.
    #[arg(long, default_value_t = 42)]
    seed: u64,
    /// Number of simulated users.
    #[arg(long, default_value_t = 200)]
    #[arg(value_parser = parse_users)]
    users: usize,
    /// Number of simulated posts.
    #[arg(long, default_value_t = 2_000)]
    posts: usize,
    /// Feed size (top-k).
    #[arg(long, default_value_t = 10)]
    top_k: usize,
    /// Emit the ranked feed as JSON.
    #[arg(long)]
    json: bool,
    /// Print score-component breakdowns.
    #[arg(long)]
    explain: bool,
}

fn parse_users(input: &str) -> Result<usize, String> {
    input
        .parse::<usize>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| "expected at least one user".into())
}

fn main() {
    let args = Args::parse();
    let net = simulation::generate(args.seed, args.users, args.posts);
    let now = chrono::DateTime::<Utc>::from(std::time::SystemTime::now());
    let weights = RankWeights::default();

    // ---- Pass 1: candidate generation ----
    let trending = simulation::trending_ids(&net.posts, 200);
    let matches = simulation::interest_matches(&net.viewer, &net.posts, 200);
    let candidates =
        pipeline::retrieve_candidates(&net.viewer, &net.posts, &net.degrees, &trending, &matches);
    eprintln!(
        "pass1: {} users, {} candidates from {} posts ({} nearby authors, {} trending, {} interest)",
        net.users.len(),
        candidates.len(),
        net.posts.len(),
        net.degrees.values().filter(|&&degree| degree <= 2).count(),
        trending.len(),
        matches.len()
    );

    // ---- Pass 2: ranking ----
    let feed = pipeline::rank(
        &net.viewer,
        candidates,
        &net.degrees,
        &net.history,
        &weights,
        now,
        args.top_k,
    );

    if args.json {
        println!("{}", serde_json::to_string_pretty(&feed).unwrap());
        return;
    }

    println!("viewer interests: {:?}", net.viewer.interests);
    println!(
        "{:<4} {:>10} {:>8}  breakdown (passive/active/fresh/net/eco)",
        "rank", "score", "post"
    );
    for (i, s) in feed.iter().enumerate() {
        let b = &s.breakdown;
        println!(
            "{:<4} {:>10.4} {:>8}  {:.3}/{:.3}/{:.3}/{:.3}/{:.3}",
            i + 1,
            s.score,
            s.post_id,
            b.passive,
            b.active,
            b.freshness,
            b.network_prior,
            b.ecosystem_penalty
        );
        if args.explain {
            let post = net.posts.iter().find(|p| p.id == s.post_id).unwrap();
            println!(
                "      author={} degree={} impressions={} likes={} comments={} reshares={} avg_dwell={:.0}ms age_h={:.1}",
                post.author_id,
                net.degrees.get(&post.author_id).copied().unwrap_or(99),
                post.impressions, post.likes, post.comments, post.reshares,
                post.avg_dwell_ms(),
                (now - post.created_at).num_seconds() as f64 / 3600.0,
            );
        }
    }

    // ---- Offline sanity metrics ----
    let served_dwell: f64 = feed
        .iter()
        .filter_map(|s| net.posts.iter().find(|p| p.id == s.post_id))
        .map(|p| p.avg_dwell_ms())
        .sum::<f64>()
        / feed.len().max(1) as f64;
    let corpus_dwell: f64 =
        net.posts.iter().map(|p| p.avg_dwell_ms()).sum::<f64>() / net.posts.len().max(1) as f64;
    println!(
        "\nserved avg dwell: {:.0}ms | corpus avg dwell: {:.0}ms | lift: {:.2}x",
        served_dwell,
        corpus_dwell,
        if corpus_dwell > 0.0 {
            served_dwell / corpus_dwell
        } else {
            0.0
        }
    );
}

#[test]
fn feed_is_sorted_unique_and_explainable() {
    let net = simulation::generate(42, 200, 2000);
    let trending = simulation::trending_ids(&net.posts, 200);
    let matches = simulation::interest_matches(&net.viewer, &net.posts, 200);
    let candidates =
        pipeline::retrieve_candidates(&net.viewer, &net.posts, &net.degrees, &trending, &matches);
    let feed = pipeline::rank(
        &net.viewer,
        candidates,
        &net.degrees,
        &net.history,
        &RankWeights::default(),
        std::time::SystemTime::now().into(),
        20,
    );
    assert_eq!(feed.len(), 20);
    assert!(feed.windows(2).all(|pair| pair[0].score >= pair[1].score));
    let mut seen = std::collections::HashSet::new();
    for post in feed {
        assert!(seen.insert(post.post_id));
        let b = post.breakdown;
        let expected = b.passive + 0.6 * b.active + 0.4 * b.freshness + 0.3 * b.network_prior
            - 0.2 * b.ecosystem_penalty;
        assert!((post.score - expected).abs() < 1e-10);
    }
}

#[test]
fn discovery_adds_distant_posts_once() {
    let mut net = simulation::generate(42, 3, 5);
    net.degrees.clear();
    let found =
        pipeline::retrieve_candidates(&net.viewer, &net.posts, &net.degrees, &[1, 2], &[2, 3]);
    assert_eq!(
        found.iter().map(|p| p.id).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

#[test]
fn empty_corpus_returns_no_candidates() {
    let net = simulation::generate(42, 1, 0);
    assert!(
        pipeline::retrieve_candidates(&net.viewer, &net.posts, &net.degrees, &[], &[]).is_empty()
    );
}
