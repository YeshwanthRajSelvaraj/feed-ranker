"""Run after cargo build --release --locked. Requires Python 3.8+."""
import os
import re
import statistics
import subprocess
import time
from pathlib import Path

binary = Path("target/release") / ("feed-ranker.exe" if os.name == "nt" else "feed-ranker")
print("posts,candidates,median_ms,p95_ms")
for size in (2000, 10000, 50000):
    args = [binary, "--posts", str(size), "--seed", "42", "--users", "200", "--top-k", "10"]
    times = []
    for i in range(33):
        start = time.perf_counter_ns()
        result = subprocess.run(args, capture_output=True, check=True)
        duration = (time.perf_counter_ns() - start) / 1e6
        if i >= 3:
            times.append(duration)
    count = re.search(rb"(\d+) candidates", result.stderr)[1].decode()
    print(f"{size},{count},{statistics.median(times):.2f},{sorted(times)[28]:.2f}")
