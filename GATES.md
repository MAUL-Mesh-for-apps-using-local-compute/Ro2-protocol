# MAUL levels and gates

The whole product, in build order. **Levels** group related work. **Gates** are the checkpoints inside a level. A gate is passed only when every acceptance check is true and the evidence exists. The agent works through gates in order, following `CLAUDE.md`.

**Gate types**
- **AUTO**: the agent can build and verify it alone.
- **HUMAN**: needs the maintainer (accounts, money, signing, real devices, legal, publishing). The agent prepares everything, writes exact steps in `HUMAN_TASKS.md`, marks the gate `WAITING_HUMAN` in `STATUS.md`, and continues with the next gate that does not depend on it.
- **DEVICE**: needs real hardware (iPhone, Android phone, second Mac). Same handling as HUMAN, but the agent provides a scripted test checklist for the maintainer to run and paste results.

**Evidence** for every gate goes in `docs/progress/<gate-id>.md`: what was built, commands run with their output summary, test counts, screenshots where UI is involved, deviations with ADR links.

Performance numbers in gates are targets set before measurement. If a target is missed but the cause is understood and documented, the agent MAY pass the gate with a `PASS_WITH_NOTE` status and an ADR, except for gates marked **hard**.

---

## Level 0 — Foundations

**G0.1 Repository and tooling (AUTO)**
- Build: monorepo per `ARCHITECTURE.md` §12; MIT licence; README stub; `CLAUDE.md`, `STATUS.md` copied from the kit; Rust workspace; `.editorconfig`; pre-commit hooks for fmt/lint.
- Accept: `cargo build` and `cargo test` pass on macOS and Linux; `cargo clippy -- -D warnings` clean; `cargo fmt --check` clean.
- Evidence: `docs/progress/G0.1.md`.

**G0.2 CI (AUTO)**
- Build: GitHub Actions for Rust (Linux, macOS), `cargo audit`, `cargo deny` (licence allow-list MIT/Apache-2.0/BSD/MPL-2.0/ISC/Zlib/Unicode), Swift package build on macOS runner (placeholder target).
- Accept: CI green on a pull request; a deliberately disallowed licence fails `cargo deny` (test then revert).

**G0.3 Research verification (AUTO)**
- Build: `docs/research/verified-facts.md` confirming, with links and the date checked: Foundation Models custom provider API and OS requirements; ML Kit GenAI Prompt API status, devices, quotas, Gradle coordinates; iroh version, Swift/Kotlin bindings status, relay setup; biscuit-auth version; llama.cpp server flags for tool calling and JSON schema; MLX Swift LM status; iOS local network permission rules; Mac notarization and Sparkle current practice.
- Accept: every **[verify]** in `ARCHITECTURE.md` has a resolved entry; any contradiction produces an ADR and an update to the architecture.

**G0.4 Protocol spec and schemas (AUTO)**
- Build: `spec/rule-of-two.md` from `PROTOCOL.md`; JSON Schema per message; examples; test vectors (valid and invalid frames, certs, passes).
- Accept: schema validation test passes for all examples; invalid vectors fail with the expected reason.

## Level 1 — Core mesh

**G1.1 Framing and messages (AUTO)** — `maul-proto`
- Accept: round-trip tests for every message type; property tests (10,000 cases) for framing; fuzz target runs 10 minutes in CI nightly without crashes; oversize frame → `bad_request`.

**G1.2 Identity (AUTO)** — `maul-identity`
- Build: `DeviceSigner` trait; software signer; owner root generation; cert creation and verification; recovery code export/import.
- Accept: tampered cert fails; node-ID mismatch fails; cert chain to wrong owner fails; recovery code restores the same owner public key.

**G1.3 Passes and revocation (AUTO, hard)** — `maul-pass`
- Build: issue owner/app/guest passes; attenuation; authorizer with time, resource, operation, model; revocation store.
- Accept: test matrix of at least 25 cases (expired, wrong hub, wrong grantee, wrong app, model not allowed, attenuated widening attempt, revoked, clock skew ±5 min) all behave as specified.

**G1.4 Transport (AUTO)** — `maul-net`
- Build: iroh endpoint wrapper; accept/dial by node ID with ALPN; stream per request; presence subscription; configurable relay map.
- Accept: two processes on one machine exchange 1,000 frames in order; disconnect mid-stream is detected within 2 s; works with relays forced (direct paths disabled) using a local relay in tests.

**G1.5 Simulated mesh (AUTO)** — `maul-sim`
- Build: virtual devices, fake backends with configurable latency/errors, network faults, deterministic seeds.
- Accept: a 10-device scenario with 5% packet loss runs 1,000 requests deterministically; used by later gates.

**G1.6 Router v1 (AUTO, hard)** — `maul-router`
- Build: rules from `ARCHITECTURE.md` §6; `PlacementTrace`; `explain()` output in plain English.
- Accept: table-driven test with at least 40 cases (all step kinds, privacy modes, capability gaps, stale/hot/busy hubs); `devices_only` never yields a cloud target (property test).

**G1.7 Client and hub modes (AUTO)** — `maul-client`, `maul-hub`
- Build: client executes the placement chain with fallback on error/timeout/disconnect; hub verifies hello, schedules, forwards to a backend trait, streams back, handles cancel, enforces quotas.
- Accept: in `maul-sim`, fallback works for each failure type; cancel stops backend work within 200 ms; quota exceeded returns `quota_exceeded` with `retry_after_ms`.

## Level 2 — First real hub

**G2.1 llama.cpp backend (AUTO)**
- Build: backend adapter spawning `llama-server` on loopback with a model path; health check; restart with backoff; maps OpenAI responses to `chunk`/`done`; tool calling and JSON schema passthrough.
- Accept: integration test with a tiny GGUF model (under 1 GB) streams tokens; backend killed → `model_unavailable` then auto-restart; port bound only to 127.0.0.1 (test asserts).

**G2.2 CLI v1 (AUTO)**
- Build: `maul init`, `maul hub start` (headless hub for dev), `maul pair`, `maul devices`, `maul chat`, `maul presence`, `maul route --explain`, `maul conformance`.
- Accept: on one Mac, `maul hub start` + `maul pair` + `maul chat` works end to end; conformance passes against the hub.

**G2.3 Pairing (AUTO)**
- Build: QR/URL pairing per `PROTOCOL.md` §7; rate limiting; approval callback.
- Accept: valid pairing succeeds; reused code fails; wrong HMAC fails; sixth attempt in a minute is rejected.

**G2.4 Model catalog and choices (AUTO)**
- Build: research current open-weight instruct models with good tool calling for Fast (~3B), Balanced (7–9B), Smart (~14B), Max (30B+) tiers; check licences permit redistribution links and commercial use; write `catalog.json` with checksums; ADR explaining choices.
- Accept: each catalog entry downloads, verifies checksum, loads in llama-server, and passes a 20-prompt tool-calling smoke test (≥ 18/20 correct tool selection for Balanced and above).

**G2.5 Two-machine test (DEVICE)**
- Build: script `scripts/two-machine-test.sh` and a checklist.
- Accept (maintainer runs): hub on Mac A, client on Mac B or Linux box, same Wi-Fi and via phone hotspot (remote path); first token under 800 ms on LAN with the Balanced model on a 16 GB Mac (target); results pasted into `docs/progress/G2.5.md`.

## Level 3 — Mac hub app

**G3.1 App shell (AUTO)**
- Build: SwiftUI menu bar app embedding the core via XCFramework; launch at login; settings window; logging without content.
- Accept: app builds in CI; UI test launches app and opens menu; no network listener except iroh and loopback backend (test via `lsof` in a script).

**G3.2 Onboarding F1 (AUTO + DEVICE check)**
- Build: welcome, RAM-based model recommendation, download with progress/resume/verify, pairing QR, "Wake for network access" guidance, done screen.
- Accept: UI tests cover each screen; fresh-install manual run under 2 minutes to QR (excluding download time) recorded by maintainer.

**G3.3 Backend and model management (AUTO)**
- Build: model picker by tier, switch models without restart of the app, disk usage view, delete model; optional MLX backend via `mlx-swift-lm` behind a setting.
- Accept: switching models while idle succeeds; switching during a request finishes or cancels it cleanly; MLX backend passes the same smoke test as llama.cpp on Apple silicon.

**G3.4 Devices, usage and pause (AUTO)**
- Build: device list with remove; per-day usage by device/app/model; "Pause MAUL"; thermal handling.
- Accept: removing a device revokes its passes and its next request fails with `pass_revoked`; pause makes hello return `overloaded` with retry; usage counters match test traffic exactly.

**G3.5 Local OpenAI endpoint (AUTO)**
- Build: loopback `/v1/chat/completions`, `/v1/models`, `/v1/embeddings` with local token; routes through the same scheduler and quotas.
- Accept: the official OpenAI Python client and `curl` work against it; requests without token get 401; endpoint not reachable from another machine.

**G3.6 Signing, notarization and updates (HUMAN)**
- Agent prepares: entitlements, hardened runtime, notarization script, Sparkle integration and appcast generation, Homebrew cask draft.
- Maintainer: Apple Developer Program membership, Developer ID certificate, notarization credentials (see `HUMAN_TASKS.md`).
- Accept: signed, notarized DMG opens on a clean Mac without warnings; update from version N to N+1 via Sparkle works.

## Level 4 — iOS SDK

**G4.1 XCFramework and package (AUTO)**
- Build: CI builds core for iOS device, simulator, macOS; SwiftPM package with `MAUL`, `MAULClient`, `MAULTesting` products.
- Accept: a sample app adds the package by URL and builds for device and simulator.

**G4.2 Transcript mapping (AUTO, hard)**
- Build: Foundation Models `Transcript` ⇄ OpenAI messages, tools ⇄ `tools`, guided generation schema ⇄ `response_format`.
- Accept: at least 30 round-trip tests including tool calls, tool outputs, reasoning entries, images (vision models), long transcripts, unsupported content → `unsupportedTranscriptContent`.

**G4.3 Foundation Models provider (AUTO)**
- Build: `MAULModel` + `MAULExecutor` per `ARCHITECTURE.md` §8; streaming events; error mapping; on-device target via `SystemLanguageModel`; cloud fallback via any `LanguageModel`.
- Accept: with `MAULTesting` simulated mesh, `LanguageModelSession` responds, streams, calls tools, and falls back; `devicesOnly` never invokes the fallback model (assert).

**G4.4 MAULClient for older OS (AUTO)**
- Accept: iOS 17 simulator sample app streams from a hub; same router behaviour (shared tests).

**G4.5 Discovery and permissions (AUTO + DEVICE)**
- Build: `NWBrowser` discovery, Info.plist keys, permission pre-prompt UI helper, graceful handling of denied permission (falls back to remote by node ID).
- Accept: on a real iPhone, hub appears in nearby list within 3 s; denying permission still allows QR pairing and remote use.

**G4.6 Real-device end to end (DEVICE)**
- Accept (maintainer runs the provided checklist): iPhone 15 Pro or later on iOS 27 + Mac hub: pair, chat, tool call, hub off → fallback, away on cellular → remote path works; results recorded.

## Level 5 — Companion app (iOS) and app authorization

**G5.1 Companion app core (AUTO)**
- Build: SwiftUI app: onboarding, owner identity, connect a Mac (scan + nearby list), devices list, usage, privacy screen, pause, recovery code flow.
- Accept: UI tests for each flow; accessibility audit passes (Dynamic Type, VoiceOver labels).

**G5.2 App authorization hand-off (AUTO, hard)**
- Build: universal-link authorize flow with PKCE-style verifier; consent screen naming the app; app pass issuance; SDK helper `MAUL.requestAccess()`; fallback direct QR pairing when companion is absent.
- Accept: sample third-party app obtains an app pass; pass is scoped to its bundle ID (a different bundle ID using it is refused); user can revoke the app from the companion.

**G5.3 Status chip and sheets for developers (AUTO)**
- Build: SwiftUI components: `MAULStatusChip`, `MAULConnectSheet`, `MAULTraceView`.
- Accept: snapshot tests in light/dark, all Dynamic Type sizes.

## Level 6 — Demo and benchmark

**G6.1 TapOrder-lite (AUTO)**
- Build: SwiftUI demo with a 40-item menu, voice and text input, three-step agent (extract on device, plan with `MenuSearch` tool on hub, confirm on device), live placement chips, hub-off toggle.
- Accept: UI test completes 10 scripted orders in the simulator against a simulated mesh.

**G6.2 Benchmark harness (AUTO)**
- Build: configurations `cloud_only`, `hub_only`, `phone_plus_cloud`, `maul`, optional `minions_style`; datasets: 200 TapOrder-lite orders with gold outputs plus a public tool-calling subset (licence checked); metrics: accuracy, local share, p50/p95 latency, TTFT, cloud tokens and cost (prices recorded with date), optional energy.
- Accept: `bench run --all` produces `bench/results/<date>/report.md` with every metric and hardware details.

**G6.3 Benchmark on real hardware (DEVICE)**
- Accept: maintainer runs on a 16 GB+ Mac and an iPhone 15 Pro+; `maul` config achieves ≥ 70% local share and accuracy within 5 points of `cloud_only` (target; PASS_WITH_NOTE allowed with analysis).

## Level 7 — Open-source launch (v0.x)

**G7.1 Docs and site (AUTO)**
- Build: site with landing page (consumer and developer sections), quick starts (iOS, Mac hub, OpenAI endpoint), concepts, API reference (DocC export), protocol spec, security model, FAQ, privacy policy draft.
- Accept: link checker passes; quick starts tested by script from a clean environment.

**G7.2 Repo polish (AUTO)**
- Build: README with 60-second quick start, architecture diagram, badges; CONTRIBUTING, CODE_OF_CONDUCT, SECURITY (disclosure process), issue and PR templates, good-first-issue labels list; CHANGELOG.
- Accept: checklist complete; `scripts/fresh-clone-test.sh` builds everything from a clean clone.

**G7.3 Demo video script and assets (AUTO)**
- Build: 60-second script, shot list, screen recording checklist, launch posts drafts (HN, X, Reddit, LinkedIn) in `launch/`.
- Accept: drafts reviewed against `PRODUCT.md` claims; every number links to the bench report.

**G7.4 Public launch (HUMAN)**
- Maintainer: domain, publishing the repo, TestFlight public link, posting. Agent does not post anywhere.

## Level 8 — Android

**G8.1 Core AAR and Kotlin SDK skeleton (AUTO)**
- Accept: sample Android app builds; core links on arm64-v8a and x86_64; unit tests pass in CI.

**G8.2 Gemini Nano runtime (AUTO + DEVICE)**
- Build: ML Kit GenAI Prompt API adapter with availability checks, download state, foreground-only guard, `BUSY` backoff, quota handling.
- Accept: on a supported device (Pixel 9+/Galaxy S25+), on-device steps run; on unsupported devices the router skips the runtime without errors.

**G8.3 Discovery, pairing, router parity (AUTO)**
- Accept: shared router test vectors pass identically in Rust, Swift and Kotlin; `NsdManager` discovery finds the hub on a real device.

**G8.4 Android companion app (AUTO + DEVICE)**
- Build: Compose app mirroring iOS companion; app authorization via Android App Links.
- Accept: same flows as G5.1/G5.2 on a real Android phone.

**G8.5 Play release (HUMAN)**
- Maintainer: Play Console account, signing key, store listing.

## Level 9 — Services: accounts, sync and relays

**G9.1 Directory service (AUTO)**
- Build: axum service per `ARCHITECTURE.md` §10 with Postgres migrations, auth (Sign in with Apple, Google, passkeys), devices, encrypted pass inbox, revocations, invites; OpenAPI spec.
- Accept: API test suite ≥ 90% endpoint coverage; server never receives plaintext pass contents (test inspects stored rows); rate limiting works.

**G9.2 Push notifications (AUTO + HUMAN)**
- Build: APNs and FCM fan-out with ID-only payloads.
- Maintainer: APNs key, Firebase project.
- Accept: approval request reaches a real phone within 5 s (target).

**G9.3 Relays (AUTO + HUMAN)**
- Build: Docker/Terraform for `iroh-relay` with Let's Encrypt on 80/443, health checks, metrics; client relay map pointing at MAUL relays; region selection.
- Maintainer: cloud account, domain DNS.
- Accept: with direct paths blocked, phone on cellular reaches home hub through MAUL relay; relay logs contain no payload data.

**G9.4 Infra, environments and backups (AUTO + HUMAN)**
- Accept: dev/staging/prod deploy from CI; daily encrypted Postgres backup restored successfully in a drill; secrets not in repo.

## Level 10 — Sharing between people

**G10.1 Invites and guest passes (AUTO)**
- Build: invite links, request/approve flow, guest pass scopes (models, rate, daily seconds, tools none, expiry), auto-refresh every 7 days, revocation fan-out.
- Accept: end-to-end test with two simulated owners; revocation stops an in-flight guest within 5 s; attempts to widen scopes fail.

**G10.2 Guest isolation on the hub (AUTO, hard)**
- Build: separate scheduler lane and quotas for guests; tools disabled; no access to hub files or local endpoint; per-guest usage.
- Accept: security tests prove guests cannot call tools, exceed quotas, read other users' usage, or starve the owner (owner p95 latency under guest load stays within 1.5× of idle, target).

**G10.3 Sharing UI on Mac, iOS, Android (AUTO + DEVICE)**
- Accept: F5 completed on real devices by maintainer in under 2 minutes.

## Level 11 — Developer platform

**G11.1 JS/TS client (AUTO)** — npm package talking to the local hub endpoint and (in Node) to the mesh via the core. Accept: examples run; types published.

**G11.2 Python client (AUTO)** — UniFFI package on PyPI with async API; LangChain and LlamaIndex integration examples. Accept: examples run in CI.

**G11.3 MCP and IDE recipes (AUTO)** — docs for using the hub from MCP clients and IDEs via the OpenAI endpoint. Accept: recipes tested.

**G11.4 Developer dashboard (AUTO)** — web app showing registered apps and opt-in aggregate stats. Accept: no content fields exist in the data model (schema test).

**G11.5 Escalation router v2 (AUTO)** — verifier step and thresholds from `ARCHITECTURE.md` §6. Accept: on the benchmark, v2 improves accuracy or local share versus v1 without breaking latency targets; results in an ADR.

**G11.6 Telemetry and learned router v3 (AUTO)** — opt-in telemetry, offline training script, signed router model, guardrail tests. Accept: v3 beats v2 on held-out benchmark data; rules still enforce privacy (property test).

## Level 12 — More hubs

**G12.1 Headless hub daemon (AUTO)** — `maul-hubd` for Linux and Windows with config file, web UI on loopback, service installers (systemd, Windows service). Accept: same conformance and smoke tests as the Mac hub.

**G12.2 GPU backends (AUTO + DEVICE)** — llama.cpp CUDA/Vulkan builds; optional vLLM adapter on Linux. Accept: smoke tests on one NVIDIA machine (maintainer or cloud GPU).

**G12.3 Multi-hub scheduling (AUTO)** — router prefers the best of several hubs; load spreads; a hub leaving mid-request triggers fallback. Accept: sim tests with 3 hubs.

## Level 13 — Monetization

**G13.1 Plans and entitlements (AUTO + HUMAN)** — Stripe Checkout and Customer Portal, webhooks, signed entitlement tokens, relay priority tier, family seats. Maintainer: Stripe account, tax settings. Accept: test-mode purchase upgrades entitlements on all devices within 1 minute; downgrade works.

**G13.2 In-app purchase compliance (HUMAN + AUTO)** — decide with the maintainer whether consumer subscriptions on iOS go through Apple In-App Purchase; implement StoreKit 2 if required. Accept: App Review guideline check documented in an ADR.

**G13.3 Teams (AUTO)** — organizations, admin roles, policy enforcement (devices-only, model allow-list), audit log export, SSO (SAML/OIDC). Accept: policy cannot be overridden by a member device (test).

## Level 14 — Hardening and 1.0

**G14.1 Security review (AUTO + HUMAN)** — threat model update, fuzzing campaign (24 h), dependency audit, secrets scan, penetration test checklist; maintainer engages an external auditor before 1.0. Accept: no open high-severity findings.

**G14.2 Reliability (AUTO)** — chaos tests in sim (partitions, relay outages, clock skew), soak test 72 h with mixed traffic. Accept: no crashes, no memory growth beyond 10%, fallback success above 99% in sim.

**G14.3 Performance (AUTO + DEVICE)** — profile core and SDK overhead. Accept: SDK overhead per call under 15 ms p95 on iPhone (excluding model time), hub scheduling overhead under 5 ms p95 (targets).

**G14.4 Accessibility and localization (AUTO)** — full VoiceOver/TalkBack passes; strings extracted; English plus at least Hindi and Spanish. Accept: audits pass.

**G14.5 Store submissions and 1.0 release (HUMAN)** — App Store, Play Store, notarized hub, SDK 1.0 tags, docs versioned. Accept: all published; release notes.

## Level 15 — Research paper

**G15.1 Experiments (AUTO + DEVICE)** — full benchmark matrix across hardware tiers and configurations, repeated 3 times, with confidence intervals.

**G15.2 Paper draft (AUTO)** — `paper/` in LaTeX: problem, Rule of Two design, step-level placement, consent passes, evaluation vs cloud-only, hub-only and Minions-style baselines, limitations, ethics. Accept: every number generated from `bench/results` by script.

**G15.3 Submission (HUMAN)** — maintainer chooses venue (arXiv first; then MobiSys/MobiCom/MLSys workshop), handles endorsement and submission.

---

## Dependency map (what can run in parallel)
- L0 → L1 → L2 are strictly sequential.
- L3 (Mac hub) and L4 (iOS SDK) can proceed in parallel after L2.
- L5 needs L4. L6 needs L3 + L4. L7 needs L6.
- L8 needs L1–L2 (can start after L2 in parallel with L3–L7).
- L9 can start after L1; L10 needs L9. L11 needs L7. L12 needs L2. L13 needs L9. L14 needs everything before 1.0. L15 needs L6 and benefits from L11.
