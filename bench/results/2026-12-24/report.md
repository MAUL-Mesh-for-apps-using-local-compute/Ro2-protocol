# Benchmark 2026-12-24

## Hardware

- OS: linux x86_64
- CPU: AMD EPYC 9V74 80-Core Processor (4 threads)
- Memory: 16366604 kB

## Setup

- Dataset: BFCL v3 (Apache-2.0), categories simple, multiple, irrelevance.
- Scoring is a simplified checker; do not compare with the BFCL leaderboard.
- Hub: the reference hub's local endpoint. Rate-limited requests are waited for, not counted.
- Fallback: none configured.

## Results

| Config | Accuracy | Local share | Latency p50 / p95 | TTFT p50 / p95 | Fallback calls | Failed | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| hub_only | 88.0% (264/300) | 100.0% (300/300) | 10514 ms / 19085 ms | 6980 ms / 13719 ms | 0 | 0 | $0 (no fallback replies) |

## Accuracy by category

| Config | simple | multiple | irrelevance |
| --- | --- | --- | --- |
| hub_only | 93.0% (93/100) | 94.0% (94/100) | 77.0% (77/100) |
