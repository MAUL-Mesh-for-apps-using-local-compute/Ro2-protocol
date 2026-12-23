# Benchmark (G6.1)

```sh
scripts/fetch-bfcl.sh                       # BFCL v3 cases, Apache-2.0
scripts/bench-hub.sh path/to/model.gguf     # starts a hub and runs everything
```

With a hub already running (`maul hub start --http-port 0`):
`cargo run --release -p maul-bench -- run --all`. `bench --help` lists the
options and the variables that configure a fallback endpoint.

Three configurations: `hub_only`, `cloud_fallback_only` (needs a fallback) and
`rule_of_two` (the router chooses, moving to the fallback on failure or no
first token in 30 s). Reports go to `bench/results/<date>/report.md`.

Scoring is simpler than BFCL's own, so the numbers are not comparable with its
leaderboard. Only the public dataset is ever sent to a fallback.

The GitHub `Benchmark` workflow runs `hub_only` with the reference model.
