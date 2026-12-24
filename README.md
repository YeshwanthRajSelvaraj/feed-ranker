# Feed Ranker

[**Open the live ranking lab**](https://yeshwanthrajselvaraj.github.io/feed-ranker/) · [Architecture](#architecture) · [Benchmarks](#benchmarks) · [Run locally](#run-locally)

A two-pass recommendation engine in Rust that explains why one post outranks another. The CLI simulates a social network, retrieves candidates and scores each post. The browser lets you change the scoring policy and inspect the result.

**Try a ranking experiment.** Raise **Active** from 0.60 to 2.00. Post #443 overtakes #27 for second place. Its stronger comment and reshare signal outweighs its original 0.0363-point deficit. Expand both rows to compare contributions, then press **Reset**.

## Preview from a fresh clone

Use Git and Python 3.8+ for this local preview. Substitute `python3` or `py` if needed.

```sh
git clone https://github.com/YeshwanthRajSelvaraj/feed-ranker.git
cd feed-ranker
python -m http.server 8788 --bind 127.0.0.1 --directory docs
```

Open [localhost:8788](http://127.0.0.1:8788/). Adjust the Active slider and watch posts #443 and #27 exchange positions. The browser recomputes scores from the checked-in `feed.json` snapshot. Rust is only needed to rebuild the snapshot or run the CLI. Stop the preview with Ctrl+C.

## Architecture

The default simulation has 200 authors and 2,000 posts. With seed 42, retrieval sends 1,132 unique candidates to the scorer.

```mermaid
flowchart LR
    S[Seeded corpus] --> N[First and second degree]
    S --> T[Top 200 by engagement]
    S --> I[Top 200 by interest overlap]
    N --> U[Candidate union]
    T --> U
    I --> U
    U --> F[Compute five signals]
    F --> R[Weighted score and sort]
    R --> K[Top K with explanations]
```

[Retrieval](src/pipeline.rs) collects discovery IDs in a hash set and scans the corpus once. Each unique post appears at most once, even if all three channels select it. The two discovery lists still require sorting the corpus. For **N** posts and **C** candidates, the full pipeline takes **O(N log N + C log C)** time with bounded topic counts. A bounded heap could reduce selection cost for small K.

### Scoring policy

[The scorer](src/scoring.rs) keeps raw signals separate from [policy weights](src/models.rs). The CLI prints raw components with `--explain`. The demo displays their weighted contributions.

| Signal | Default weight | Meaning |
| --- | ---: | --- |
| Passive | +1.00 | Engagement per impression, average dwell and topic affinity |
| Active | +0.60 | Comments and reshares adjusted for the viewer’s interests |
| Freshness | +0.40 | Exponential decay with a 48-hour half-life |
| Network | +0.30 | Preference for closer authors |
| Penalty | −0.20 | Low average dwell below one second after at least 100 impressions |

### How the live demo works

```mermaid
sequenceDiagram
    participant CLI as Rust CLI
    participant Pages as GitHub Pages
    participant UI as Browser
    CLI->>Pages: Publish candidate scores as feed.json
    UI->>Pages: Request snapshot once
    Pages-->>UI: Raw components for every candidate
    loop On weight change
        UI->>UI: Recompute totals and sort
        UI->>UI: Display top ten and explanations
    end
```

The [ranking lab](docs/index.html) runs entirely in the browser after loading the snapshot. Retrieval stays fixed so each adjustment isolates the effect of a scoring decision.

## Benchmarks

End-to-end release CLI runtime on an Intel Core i5-1135G7 running Windows x86-64, Rust 1.100.1 GNU. Each workload uses 200 authors, seed 42 and K = 10.

| Corpus | Candidates scored | Median | p95 |
| ---: | ---: | ---: | ---: |
| 2,000 | 1,132 | 26.03 ms | 109.26 ms |
| 10,000 | 4,849 | 48.11 ms | 97.95 ms |
| 50,000 | 23,344 | 183.34 ms | 322.19 ms |

[The benchmark](benchmark.py) starts a fresh process per sample and includes startup, simulation, retrieval, scoring, sorting, summary metrics and output capture. Each row uses three warmups and 30 measured runs. The nearest-rank p95 is the second slowest sample, so background activity can move it considerably. These numbers describe local batch execution. They do not measure server latency or throughput.

## Run the Rust CLI

From the cloned repository, use stable Rust with Cargo. The benchmark also requires Python 3.8+.

```sh
cargo test --locked
cargo run --release --locked -- --seed 42 --posts 2000 --top-k 10 --explain
python benchmark.py
```

If the Windows GNU toolchain reports missing startup objects such as `crt2.o`, use the Rust toolchain's bundled linker libraries for this PowerShell session. This assumes the `stable-gnu` toolchain is installed via rustup.

```powershell
$env:Path = "$HOME\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$env:Path"
$env:RUSTFLAGS = "-C link-self-contained=yes"
cargo +stable-gnu test --locked
```

Tests cover overlapping retrieval channels, an empty corpus, unique results, sort order and reconstruction of scores from their components.

To refresh the snapshot on a POSIX shell, run the following command from the repository root.

```sh
cargo run --release --locked -- --seed 42 --posts 2000 --top-k 2000 --json > docs/feed.json
```

On Windows with the Rust GNU toolchain installed, [preview.ps1](preview.ps1) runs the tests, builds the CLI, refreshes the snapshot and starts the preview.

## Evaluation limits

All interactions are [synthetic](src/simulation.rs). The weights are hand-set and the engagement counters are generated independently. Dwell time contributes to the score, so higher dwell among selected posts is a sanity check only. A useful next evaluation would hold out future interactions and compare NDCG@10 against a chronological baseline.

## License

[MIT](LICENSE)

---

If you find this project useful, please consider giving it a ⭐ star!
