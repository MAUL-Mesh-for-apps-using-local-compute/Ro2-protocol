# 0020 — Router v2 verifies form only

## Context

`ARCHITECTURE.md` §6 v2: score `extract`, `tool_choice` and `plan` results
against the schema and a self-consistency check, and retry one tier up.

## Decision

`maul_router::verify` scores tool calls against the tool's schema, with a
threshold of 1.0. The self-consistency check is not built: it needs a second
generation per step, about doubling latency.

## Alternatives

Ask twice and compare; ask a second model to judge.

## Consequences

Only malformed calls are caught, not a well-formed wrong one, so the gain may
be small. Whether it is worth anything is undecided until the benchmark runs
with a fallback.
