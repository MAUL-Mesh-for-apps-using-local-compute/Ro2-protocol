# 0006: Allow the NCSA licence for fuzz-only tooling

## Context
`CLAUDE.md`'s dependency licence allow-list is MIT, Apache-2.0, BSD, MPL-2.0, ISC, Zlib, Unicode only, and adding a dependency outside it is one of the explicit "stop and ask the maintainer" triggers. `maul-proto`'s fuzz target (G1.1, `core/maul-proto/fuzz/`) uses `cargo-fuzz`'s standard harness crate, `libfuzzer-sys`. Its licence is `(MIT OR Apache-2.0) AND NCSA` — the `NCSA` (University of Illinois/NCSA Open Source Licence) component isn't on the allow-list, so `cargo deny check licenses` fails on it inside the `fuzz/` crate. The maintainer asked whether it's safe for this open-source repo to use, without having an existing view on the NCSA licence itself.

The NCSA licence is OSI-approved and permissive: it combines MIT-style wording with BSD-3-Clause's "don't use our name to endorse derived products without permission" clause. It imposes no copyleft, no reciprocity, no network-use trigger, and no further restriction beyond attribution and non-endorsement — functionally in the same category as the already-allowed BSD-3-Clause, just a distinct SPDX identifier (originally written for LLVM/clang, which `libfuzzer-sys` wraps). It is compatible with MIT/Apache-2.0 projects and widely used in exactly that combination (LLVM itself is Apache-2.0 WITH LLVM-exception plus NCSA-licensed historical pieces).

`libfuzzer-sys` is a dev-only dependency of `core/maul-proto/fuzz/`, a standalone Cargo workspace (empty `[workspace]` table) excluded from the main workspace specifically so this doesn't need to be resolved for every build. It is never compiled into, or shipped as part of, any published crate, SDK, or release artifact — it only runs inside the nightly fuzz CI job and ad hoc local fuzzing.

## Decision
Allow the NCSA licence, scoped to fuzz-only tooling dependencies that never ship in a published artifact. Concretely:
- `core/maul-proto/fuzz/` (and any later crate's equivalent `fuzz/` directory) may depend on `libfuzzer-sys` and its transitive deps despite the NCSA component, without that being a licence-allow-list violation requiring a fresh maintainer check each time.
- This does not extend the main allow-list in `deny.toml`/`CLAUDE.md` for anything that ships (core crates, CLI, SDKs, hub). A non-fuzz dependency with an NCSA component would still need the same stop-and-ask treatment this ADR just resolved for fuzzing.
- `docs/dependencies.md` records `libfuzzer-sys` with this ADR as the "why", so the exception is visible without re-deriving it.

## Alternatives considered
- **Find an alternative fuzzing harness without NCSA-licensed deps.** Investigated; `libfuzzer-sys` is the de facto standard `cargo-fuzz` backend and the only practical path to libFuzzer-based coverage-guided fuzzing in Rust. AFL.rs-based alternatives exist but trade one set of licence/toolchain questions for another without a clear win, and `GATES.md` doesn't mandate a specific fuzzer — `cargo fuzz` is the ecosystem default this repo already assumed when CI/`GATES.md` were drafted.
- **Skip the fuzz target for G1.1.** Rejected: `GATES.md`'s G1.1 acceptance check explicitly requires a 10-minute nightly fuzz run with no crashes; skipping it would mean marking an acceptance check un-met, which `CLAUDE.md` says never to do without recording a `BLOCKED` gate — and the actual blocker (a permissive licence one SPDX identifier away from already-allowed BSD-3-Clause) doesn't justify that.

## Consequences
- `deny.toml`'s license allow-list stays as `CLAUDE.md` specifies for the main workspace; `core/maul-proto/fuzz/` is deliberately its own Cargo workspace so `cargo deny check` run at the repo root never needs to resolve its dependency graph. A future CI job that lints the fuzz crate's licences (if added) should allow `NCSA` there specifically, citing this ADR.
- If a later gate's fuzz tooling pulls in a dependency whose licence is NCSA (or anything else off the allow-list) in a way that *does* ship, that still needs its own maintainer check — this ADR only covers the fuzz-only, never-shipped case.
