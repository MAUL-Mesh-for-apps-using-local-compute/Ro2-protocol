# Rule of Two levels and gates

Everything this repository builds, in order: the Rule of Two wire protocol, its Rust reference implementation, a reference CLI and headless hub, and thin client SDKs. **Levels** group related work. **Gates** are the checkpoints inside a level. A gate is passed only when every acceptance check is true and the evidence exists. The agent works through gates in order, following `CLAUDE.md`.

This repo is scoped to the **protocol and its reference implementation**, not the for-profit MAUL product (consumer apps, companion apps, accounts/billing, hosted services, vendor-specific on-device AI providers). See `docs/decisions/0004-scope-repo-to-protocol-and-reference-implementation.md` for the full rationale and a mapping back to the original, broader build-kit's gate numbering.

**Gate types**
- **AUTO**: the agent can build and verify it alone.
- **HUMAN**: needs the maintainer (accounts, real devices, publishing). The agent prepares everything, writes exact steps in `HUMAN_TASKS.md`, marks the gate `WAITING_HUMAN` in `STATUS.md`, and continues with the next gate that does not depend on it.
- **DEVICE**: needs real hardware (a second Mac/Linux box, a phone). Same handling as HUMAN, but the agent provides a scripted test checklist for the maintainer to run and paste results.

**Evidence** for every gate goes in `docs/progress/<gate-id>.md`: what was built, commands run with their output summary, test counts, deviations with ADR links.

Performance numbers in gates are targets set before measurement. If a target is missed but the cause is understood and documented, the agent MAY pass the gate with a `PASS_WITH_NOTE` status and an ADR, except for gates marked **hard**.

---

## Level 0 — Foundations

**G0.1 Repository and tooling (AUTO)** — `PASSED`. Monorepo layout, MIT licence, Rust workspace, tooling, pre-commit hooks.

**G0.2 CI (AUTO)** — `PASSED`. GitHub Actions for Rust (Linux, macOS), `cargo audit`, `cargo deny`, Swift package build, spec conformance.

**G0.3 Research verification (AUTO)** — `PASS_WITH_NOTE`. `docs/research/verified-facts.md` for the facts this repo's scope actually depends on: iroh version/bindings/relay setup, biscuit-auth version, llama.cpp `llama-server` tool-calling/JSON-schema flags, iOS local network permission rules (needed for SDK discovery, G3.3). Two items left genuinely unresolved rather than faked (exact `biscuit-auth` patch version; see the doc).

**G0.4 Protocol spec and schemas (AUTO)** — `PASSED`. `spec/rule-of-two.md`, JSON Schemas per message, examples, 34 passing/failing conformance test vectors.

## Level 1 — Core protocol engine (Rust)

**G1.1 Framing and messages (AUTO)** — `maul-proto`
- Accept: round-trip tests for every message type; property tests (10,000 cases) for framing; fuzz target runs 10 minutes in CI nightly without crashes; oversize frame → `bad_request`.

**G1.2 Identity (AUTO)** — `maul-identity`
- Build: `DeviceSigner` trait; software signer; owner root generation; cert creation and verification; recovery code export/import.
- Accept: tampered cert fails; node-ID mismatch fails; cert chain to wrong owner fails; recovery code restores the same owner public key.

**G1.3 Passes and revocation (AUTO, hard)** — `maul-pass`
- Build: issue owner/app/guest passes; attenuation; authorizer with time, resource, operation, model; revocation store.
- Accept: test matrix of at least 25 cases (expired, wrong hub, wrong grantee, wrong app, model not allowed, attenuated widening attempt, revoked, clock skew ±5 min) all behave as specified.

**G1.4 Transport (AUTO)** — `maul-net`
- Build: iroh endpoint wrapper; accept/dial by node ID with ALPN; stream per request; presence subscription; configurable relay map (this repo never operates a relay itself — see `ARCHITECTURE.md` §5).
- Accept: two processes on one machine exchange 1,000 frames in order; disconnect mid-stream is detected within 2 s; works with relays forced (direct paths disabled) using a local relay in tests.

**G1.5 Simulated mesh (AUTO)** — `maul-sim`
- Build: virtual devices, fake backends with configurable latency/errors, network faults, deterministic seeds.
- Accept: a 10-device scenario with 5% packet loss runs 1,000 requests deterministically; used by later gates.

**G1.6 Router v1 (AUTO, hard)** — `maul-router`
- Build: rules from `ARCHITECTURE.md` §6; `PlacementTrace`; `explain()` output in plain English.
- Accept: table-driven test with at least 40 cases (all step kinds, privacy modes, capability gaps, stale/hot/busy hubs); `devices_only` never yields a cloud target (property test).

**G1.7 Client and hub modes (AUTO)** — `maul-client`, `maul-hub`
- Build: client executes the placement chain with fallback on error/timeout/disconnect; hub verifies hello, schedules, forwards to a backend trait, streams back, handles cancel, enforces quotas (including guest-pass isolation: separate scheduler lane, no tools, per-guest usage).
- Accept: in `maul-sim`, fallback works for each failure type; cancel stops backend work within 200 ms; quota exceeded returns `quota_exceeded` with `retry_after_ms`; a guest pass cannot exceed its scopes or starve the owner's lane (property/security test).

## Level 2 — Reference hub and CLI

**G2.1 llama.cpp backend (AUTO)**
- Build: backend adapter spawning `llama-server` on loopback with a model path; health check; restart with backoff; maps OpenAI responses to `chunk`/`done`; tool calling and JSON schema passthrough.
- Accept: integration test with a tiny GGUF model (under 1 GB) streams tokens; backend killed → `model_unavailable` then auto-restart; port bound only to 127.0.0.1 (test asserts).

**G2.2 CLI v1 (AUTO)**
- Build: `maul init`, `maul hub start` (reference hub), `maul pair`, `maul devices`, `maul chat`, `maul presence`, `maul route --explain`, `maul conformance`.
- Accept: on one machine, `maul hub start` + `maul pair` + `maul chat` works end to end; conformance passes against the hub.

**G2.3 Pairing (AUTO)**
- Build: QR/URL pairing per `PROTOCOL.md` §7; rate limiting; approval callback.
- Accept: valid pairing succeeds; reused code fails; wrong HMAC fails; sixth attempt in a minute is rejected.

**G2.4 Reference model config (AUTO)**
- Build: a small `models.json` (or CLI flag) naming one or two small open-weight instruct models with good tool calling (≤ ~4B), purely to exercise the backend adapter and CLI conformance tests — not a RAM-tiered consumer catalog. Check licences permit redistribution and testing.
- Accept: each entry downloads, verifies checksum, loads in `llama-server`, and passes a 20-prompt tool-calling smoke test.

**G2.6 Local OpenAI-compatible endpoint (AUTO)** — added by ADR 0013
- Build: `/v1/models` and `/v1/chat/completions` on loopback behind a local token (`ARCHITECTURE.md` §7).
- Accept: requests without the token are refused; streamed and whole replies work; nothing listens off loopback.

**G2.5 Two-machine test (DEVICE)**
- Build: script `scripts/two-machine-test.sh` and a checklist.
- Accept (maintainer runs): hub on machine A, client on machine B, same network and via a relay (direct paths disabled) as the remote path; results pasted into `docs/progress/G2.5.md`.

## Level 3 — Client SDKs

**G3.1 Swift package (AUTO)** — `MAULClient`
- Build: core as an XCFramework (iOS device, iOS simulator, macOS universal); SwiftPM package with `MAULClient` (async `respond(messages:options:) -> AsyncThrowingStream<Delta>`, iOS 17+/macOS 14+) and `MAULTesting` (simulated mesh) products. No Apple Foundation Models provider here — that is a separate, vendor-specific integration outside this repo's scope.
- Accept: a sample app adds the package by URL and builds for device and simulator; with `MAULTesting`, a client streams, calls tools, and falls back.

**G3.2 Kotlin core library (AUTO)**
- Build: `Maul.connect(context)`, `maul.auto(policy)` returning a `MaulModel` with `generate(messages, options): Flow<Delta>`; core via UniFFI AAR (arm64-v8a, x86_64 for emulators). No Gemini Nano / ML Kit GenAI runtime here.
- Accept: sample Android app builds; core links on arm64-v8a and x86_64; unit tests pass in CI.

**G3.3 Discovery parity (AUTO + DEVICE)**
- Build: `NWBrowser` discovery on iOS (declare `NSBonjourServices`, explain `NSLocalNetworkUsageDescription`); `NsdManager` on Android; shared router test vectors pass identically in Rust, Swift and Kotlin.
- Accept: on a real iPhone and a real Android phone, a hub appears in the nearby list within 3 s; denying the permission still allows QR pairing and remote use.

**G3.4 JS/TS client (AUTO)**
- Build: npm package talking to a hub's local OpenAI-compatible endpoint and (in Node) to the mesh via the core.
- Accept: examples run; types published.

**G3.5 Python client (AUTO)**
- Build: UniFFI package on PyPI with an async API.
- Accept: examples run in CI.

**G3.6 MCP and IDE recipes (AUTO)**
- Build: docs for using a reference hub from MCP clients and IDEs via its OpenAI-compatible endpoint.
- Accept: recipes tested.

## Level 4 — More hubs and routing

**G4.1 Headless hub daemon (AUTO)** — `maul-hubd` for Linux and Windows with config file, web UI on loopback, service installers (systemd, Windows service). Accept: same conformance and smoke tests as the reference hub.

**G4.2 GPU backends (AUTO + DEVICE)** — llama.cpp CUDA/Vulkan builds; optional MLX backend on Apple silicon. Accept: smoke tests on one NVIDIA machine (maintainer or cloud GPU) and one Apple silicon machine.

**G4.3 Multi-hub scheduling (AUTO)** — router prefers the best of several hubs; load spreads; a hub leaving mid-request triggers fallback. Accept: sim tests with 3 hubs.

**G4.4 Router v2 — escalation (AUTO)** — verifier step and thresholds from `ARCHITECTURE.md` §6. Accept: on the benchmark (Level 6), v2 improves accuracy or local share versus v1 without breaking latency targets; results in an ADR.

## Level 5 — Open-source release

**G5.1 Protocol docs and site (AUTO)**
- Build: a docs site: quick starts (reference hub, each SDK, the OpenAI-compatible endpoint), concepts, API reference, the protocol spec, the security model, FAQ. No consumer marketing sections — there is no consumer product here.
- Accept: link checker passes; quick starts tested by script from a clean environment.

**G5.2 Repo polish (AUTO)**
- Build: README with a 60-second quick start, architecture diagram, badges; CONTRIBUTING, CODE_OF_CONDUCT, SECURITY (disclosure process), issue and PR templates, good-first-issue labels; CHANGELOG.
- Accept: checklist complete; `scripts/fresh-clone-test.sh` builds everything from a clean clone.

**G5.3 Public repository launch (HUMAN)**
- Maintainer: make the repository public, tag the first release, decide on a mailing list/Discord/Discussions if wanted.
- Agent does not post anywhere or create accounts on the maintainer's behalf.

## Level 6 — Benchmark and evaluation

**G6.1 Benchmark harness (AUTO)**
- Build: configurations `cloud_fallback_only`, `hub_only`, `rule_of_two` (router active); a public tool-calling dataset (licence checked) run against the reference implementation; metrics: accuracy, local share, p50/p95 latency, TTFT, fallback-call count and cost (prices recorded with date).
- Accept: `bench run --all` produces `bench/results/<date>/report.md` with every metric and hardware details.

**G6.2 Benchmark on real hardware (DEVICE)**
- Accept: maintainer runs on at least one 16 GB+ machine; the `rule_of_two` config achieves a local-share and accuracy target documented in the report (target; `PASS_WITH_NOTE` allowed with analysis).

## Level 7 — Hardening and 1.0

**G7.1 Security review (AUTO + HUMAN)** — threat model update (`ARCHITECTURE.md` §11), fuzzing campaign (24 h) on `maul-proto`, dependency audit, secrets scan; maintainer may optionally engage an external auditor before 1.0. Accept: no open high-severity findings.

**G7.2 Reliability (AUTO)** — chaos tests in `maul-sim` (partitions, relay outages, clock skew), soak test 72 h with mixed traffic against the reference hub. Accept: no crashes, no memory growth beyond 10%, fallback success above 99% in sim.

**G7.3 Performance (AUTO + DEVICE)** — profile core and SDK overhead. Accept: SDK overhead per call under 15 ms p95 on a real phone (excluding model time), hub scheduling overhead under 5 ms p95 (targets).

**G7.4 Package releases 1.0 (HUMAN + AUTO)** — Agent prepares: `crates.io` publishing for the core crates, SwiftPM tag + XCFramework checksum, Maven Central coordinates, npm package, PyPI package; SemVer 1.0 tags; versioned docs. Maintainer: accounts/credentials for each registry. Accept: all published; release notes; a clean install of each SDK works from a fresh project.

---

## Dependency map (what can run in parallel)
- L0 → L1 → L2 are strictly sequential.
- ADR 0015: the other AUTO gates and parts may also proceed while G2.5 is `WAITING_HUMAN`; the release rule below still applies.
- Exception (ADR 0010): L3 and the L5 docs gates may start while G2.5 is `WAITING_HUMAN`. Nothing is announced, tagged or published until G2.5 has passed.
- L3 (SDKs) and L4 (more hubs/routing) can both start after L2, and can proceed in parallel with each other.
- L5 (open-source release) needs L2 at minimum for the quick starts to be real; benefits from L3 being done too.
- L6 (benchmark) needs L2 and benefits from L4.4 (router v2) if it has landed.
- L7 (hardening/1.0) needs everything before it.
