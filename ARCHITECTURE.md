# MAUL architecture

Read `PRODUCT.md` first. This file is the technical design. `PROTOCOL.md` is the normative wire spec. `GATES.md` is the build order. Facts marked **[verify]** must be checked against current official docs before code depends on them; record the result in `docs/decisions/`.

---

## 1. System overview

```
┌──────────────── Apprentices (clients) ────────────────┐
│ iPhone/iPad app + MAUL SDK   Android app + MAUL SDK    │
│   on-device: Apple FM          on-device: Gemini Nano  │
│ Companion app (identity, pairing, sharing UI)          │
│ Scripts/IDEs via hub's OpenAI-compatible endpoint      │
└───────────────┬────────────────────────────────────────┘
                │ Rule of Two over iroh (QUIC, E2E encrypted, dial by key)
┌───────────────▼────────────── Masters (hubs) ──────────┐
│ MAUL Hub (Mac menu bar app; later Windows/Linux daemon)│
│   maul-core (hub mode) → backend manager →             │
│   llama-server | MLX (mlx-swift-lm or mlx_lm.server)   │
└───────────────┬────────────────────────────────────────┘
                │ only for discovery, pass sync, relay (never prompts)
┌───────────────▼──────────── MAUL services ─────────────┐
│ Directory API (accounts, devices, pass/revocation sync)│
│ iroh relays (self-hosted, several regions)             │
│ Billing (Stripe), telemetry ingest (opt-in, no content)│
└────────────────────────────────────────────────────────┘
Cloud fallback (only if app policy allows): Apple PCC, frontier APIs.
```

## 2. Components

| Component | Language | Runs on | Responsibility |
| --- | --- | --- | --- |
| `maul-core` | Rust | everywhere | Protocol, framing, identity, passes, router, transport, presence, quotas, simulated mesh |
| `maul-ffi` | Rust + UniFFI | everywhere | Swift, Kotlin, Python bindings for the core |
| MAUL Hub (Mac) | Swift + SwiftUI | macOS 14+ (FM features on 27+) | Menu bar UI, backend lifecycle, model catalog, pairing UI, sharing UI, local OpenAI endpoint |
| `maul-hubd` | Rust | Linux, Windows (later also headless Mac) | Headless hub daemon with config file and web UI |
| Swift SDK `MAUL` | Swift | iOS/macOS 27+ | Foundation Models `LanguageModel` provider |
| Swift SDK `MAULClient` | Swift | iOS 17+/macOS 14+ | Plain async streaming API over the same core |
| Kotlin SDK | Kotlin | Android 8.0+ (API 26+, the ML Kit GenAI Prompt API's minimum) | Gemini Nano + MAUL hubs, same router |
| JS/TS and Python clients | TS, Python | Node, browsers (via hub HTTP), Python | Talk to hubs; Python via UniFFI |
| Companion apps | SwiftUI, Jetpack Compose | iOS, Android | Identity, pairing, sharing, usage, app authorization |
| `maul` CLI | Rust | macOS, Linux, Windows | Pair, inspect, chat, route-explain, bench |
| Directory service | Rust (axum) + Postgres | Cloud | Accounts, device registry, encrypted pass sync, revocation fan-out, push notifications, invites |
| Relays | iroh-relay | Cloud (Docker) | Forward encrypted packets when direct paths fail |
| Billing | Rust + Stripe | Cloud | Plans, entitlements, webhooks |
| Telemetry ingest | Rust | Cloud | Opt-in aggregate counters only |
| Docs site | Static (e.g. Astro/Docusaurus) | Web | Guides, API reference, spec |
| Bench harness | Python | Dev machines | Baselines and reports |

## 3. Key technology decisions

| Decision | Choice | Reason | Alternatives considered |
| --- | --- | --- | --- |
| Shared core | Rust + UniFFI | One behaviour everywhere; good FFI to Swift/Kotlin/Python | Separate Swift/Kotlin implementations (drift risk) |
| Transport | iroh 1.x, ALPN `rule-of-two/1` | QUIC, dial by public key, hole punching, relays, official Swift/Kotlin bindings ([iroh 1.0](https://iroh.computer/blog/v1)) | libp2p (heavier), Tailscale embedding (licence/product coupling), WebRTC |
| Relays | Self-hosted `iroh-relay` ([docs](https://docs.iroh.computer/iroh-services/relays/self-hosted)) | Control, regions, cost; ports 80/443 with Let's Encrypt | n0's public relays for development only |
| Passes | Biscuit (`biscuit-auth`) in the Rust core | Public-key signed, offline verification, attenuation, Datalog checks | JWT (no attenuation), macaroons (shared secret) |
| Device keys | Secure Enclave P-256 (Apple), Android Keystore/StrongBox, software keys for CLI/tests | Non-exportable identity | Software-only keys |
| Hub backends | llama.cpp `llama-server` (default), MLX via `mlx-swift-lm` in-process or `mlx_lm.server` | Proven, OpenAI-compatible, Apple silicon fast paths | Ollama (adds a second daemon), vLLM (not for Mac) |
| Serialization | Length-prefixed JSON v1; CBOR negotiated later | Debuggable; schema-validated | Protobuf |
| Apple model integration | Foundation Models custom provider (`LanguageModel` + `LanguageModelExecutor`), iOS/macOS 27+ ([WWDC26 session 339](https://developer.apple.com/videos/play/wwdc2026/339/)) | Developers keep `LanguageModelSession` | Custom API only |
| Android on-device | ML Kit GenAI Prompt API (Gemini Nano); foreground only; quota errors `BUSY`, `PER_APP_BATTERY_USE_QUOTA_EXCEEDED`, `BACKGROUND_USE_BLOCKED` ([overview](https://developers.google.com/ml-kit/genai)) | Built into Pixel 9+, Galaxy S25+ and others | LiteRT with bundled small model as a second runtime |
| Services | Rust axum + Postgres + Redis (rate limits) | Same language as core | Firebase (lock-in) |

## 4. Identity model

**Entities.**
- **Account**: a person. Created by Sign in with Apple, Google, or passkey via the directory service. Optional for local-only use (see "local-only mode").
- **Owner root key**: an Ed25519 key per account that signs device certificates and passes. Stored in the Keychain with iCloud Keychain sync on Apple; on Android in Keystore plus encrypted backup; recoverable with a recovery code shown once (user must save it).
- **Device**: has a hardware key (P-256, non-exportable) and an iroh Ed25519 node key. The **device certificate** binds them and is signed by the owner root.
- **App instance**: a third-party app on a device. Gets an **app key** (software P-256 in its own Keychain/Keystore) and an **app pass** delegated from the device's owner pass, scoped to that app's bundle ID.
- **Pass**: a Biscuit token. Kinds: `owner` (your own devices), `app` (an app on your device), `guest` (another person), `service` (hub to directory).

**Why app passes.** iOS apps from different developers cannot share a Keychain. So each app gets its own key and an app pass. The app obtains it by a one-tap hand-off to the companion app (universal link `https://maul.dev/authorize?...` → companion shows "Allow Journal to use your MAUL devices?" → returns a pass through the app's callback URL, like OAuth with PKCE). Without the companion app installed, the SDK can pair the app directly with a hub by QR, and it becomes its own device in the list.

**Local-only mode.** No account needed: the first device creates an owner root locally; pairing works over the local network and peer-to-peer by QR. Accounts add multi-device sync, invites, remote revocation and billing.

**Revocation.** Each pass has an ID. Revocations are signed by the owner root and pushed (a) directly over Rule of Two to reachable hubs and (b) via the directory to all of the owner's devices. Hubs refuse revoked IDs immediately. Passes are also short-lived where possible (app and guest passes refresh every 7 days automatically).

## 5. Transport and discovery

- **Endpoint:** each device runs one iroh endpoint. Hubs accept ALPN `rule-of-two/1`.
- **Local discovery:** hubs advertise Bonjour/mDNS `_maul._udp.local` with TXT `node=<node id>`, `name=<display name>`, `v=1`. On iOS use Network.framework `NWBrowser` (declare in `NSBonjourServices`, explain in `NSLocalNetworkUsageDescription`). On Android use `NsdManager`. Feed found node IDs into the core.
- **Remote:** dial by node ID; iroh handles hole punching and falls back to MAUL relays. The relay map is configurable; default is MAUL's relays in several regions, with n0's public relays for development only.
- **Presence:** clients subscribe to hub presence while active (`presence` frames every 5 s, or on change). The core keeps a `MeshSnapshot` with staleness; entries older than 15 s are treated as unknown.
- **Sleeping hubs:** the Mac hub asks the user to enable "Wake for network access" during onboarding. Client tries a hub for up to its first-token budget, then falls back.
- **Mobile background limits:** iOS suspends background apps, so phones are clients only. Android may serve only in a foreground service, and Gemini Nano is foreground-only, so Android phones are also clients in v1.

## 6. Router

`place(step, policy, mesh) -> Vec<Target>` is pure and deterministic (seeded tie-breaks). Targets: `OnDevice{runtime}`, `Hub{device, model}`, `Cloud{provider}`.

**v1 rules (in order):**
1. **Capability filter:** drop targets missing any `needs` (tool_calling, json_schema, vision, long_context, reasoning) or whose context window < prompt + max output.
2. **Health filter:** drop hubs with stale presence, `thermal ≥ serious`, `queue_depth > 4`, or over the pass's quota.
3. **Privacy filter:** `devices_only` drops all clouds; `apple_cloud` keeps only Apple PCC; `any_cloud` keeps all configured clouds.
4. **Data locality:** `data_locality = phone` puts `OnDevice` first.
5. **Step kind:**
   - `classify`, `extract`, `tool_choice`, `verify`, `rewrite` under 1,000 prompt tokens → `OnDevice`, then hubs.
   - `plan`, `write`, `summarize`, `reason`, or prompt over 6,000 tokens → hubs (largest suitable model first), then clouds.
   - `other` → hubs, then on-device, then clouds.
6. **Hub ordering:** same network > direct remote > relayed; on power > battery; lower queue; larger model; lower recent p50 latency.
7. **Terminal:** cloud if allowed, else `Unavailable`.

**Execution:** the client tries targets in order. It moves on after an error (except `unauthorized`, which surfaces), a disconnect, or no first token within `latency_budget_ms`. Each attempt is recorded in a `PlacementTrace`.

**v2 (escalation):** a cheap local verifier (on device or hub) scores the result of `extract`/`tool_choice`/`plan` steps against the schema and a self-consistency check. Below threshold, the step is retried one tier up. Thresholds are per step kind and tuned by the benchmark.

**v3 (learned):** a small model (gradient-boosted trees) trained on opt-in anonymous outcomes predicts success and latency per (step features, target features). The model ships as a signed file the core loads; rules remain as guardrails.

## 7. Hub internals (Mac)

- **App shell:** SwiftUI `MenuBarExtra` + settings window + onboarding window. Launch at login (SMAppService). Auto-update (Sparkle) with signed appcasts.
- **Backend manager:** starts, health-checks and restarts one or more backends on `127.0.0.1` random ports. Default backend: `llama-server` (bundled, codesigned). Optional: MLX via `mlx-swift-lm` in process. Never bind to non-loopback.
- **Model manager:** catalog (`catalog.json`, signed) with id, display tier ("Fast", "Balanced", "Smart"), source URL and checksum, size, quantization, context, capabilities (tools, vision), minimum RAM, licence. Downloads resumable with checksum verification. Recommends by RAM: 8 GB → Fast (about 3B), 16 GB → Balanced (7–9B), 32 GB → Smart (14B), 64 GB+ → Max (30B+). Exact models chosen at gate L2 after checking current options and licences.
- **Scheduler:** per-backend concurrency limit; fair queue across devices and apps; quotas from passes; cancellation propagates to backend.
- **Local OpenAI endpoint:** `http://127.0.0.1:<port>/v1` for apps on the same Mac and the developer's tools, protected by a local token shown in settings. Optional LAN exposure is not offered; remote access always goes through Rule of Two.
- **Apple model on the hub:** `SystemLanguageModel` may serve requests from apps on the same Mac only. Serving it to other devices sits behind build flag `MAUL_SERVE_AFM`, off by default, until Apple confirms it is allowed under its [acceptable use requirements](https://developer.apple.com/apple-intelligence/acceptable-use-requirements-for-the-foundation-models-framework/).
- **Power and thermals:** read `ProcessInfo.thermalState`; pause new work at `.serious`; show in presence.
- **Usage store:** SQLite with per-day counters by device, app and model. No prompt or output text stored.

## 8. Swift SDK internals

- **`MAULModel: LanguageModel`** with `MAULExecutor: LanguageModelExecutor`. `Configuration` (Hashable) holds the policy and a mesh handle ID.
- **Request mapping:** Foundation Models `Transcript` (instructions, prompt, tool calls, tool outputs, reasoning, response) ⇄ OpenAI chat messages. Instructions → `system`, prompt → `user`, response → `assistant`, tool calls → assistant `tool_calls`, tool outputs → `tool` role. Guided generation: convert `request.schema` to JSON Schema and send as `response_format`; if the target cannot honour it, throw `LanguageModelError.unsupportedCapability`.
- **Streaming:** send `.updateMetadata` (model ID, target, request ID), `.updateUsage` before generation, `.appendText` per delta, final `.metadataUpdate` with `timeToFirstToken` and `tokensPerSecond`. Tool-call streaming: map OpenAI `tool_calls` deltas to `LanguageModelExecutorGenerationChannel`'s `.toolCalls(entryID:action:)` event, appending id/name/arguments incrementally via the nested `ToolCalls.Action` cases (see `docs/research/verified-facts.md`; this exact shape comes from secondary sources, not an official Apple reference page — confirm against the live Xcode 27 SDK before relying on it in G4.2).
- **On-device target:** run a nested `LanguageModelSession(model: SystemLanguageModel())` for the step and forward its stream.
- **Cloud target:** delegate to the developer's fallback `LanguageModel` (e.g. `PrivateCloudComputeLanguageModel()` or a provider's own Swift package).
- **Errors:** map Rule of Two errors to `LanguageModelError` (`rateLimited`, `contextSizeExceeded`, `timeout`, `unsupportedCapability`) when moving on is impossible.
- **`MAULClient`:** async API `respond(messages:options:) -> AsyncThrowingStream<Delta>` for iOS 17+; no on-device FM target below OS 27.
- **Packaging:** core as an XCFramework (iOS device, iOS simulator, macOS universal) built in CI and attached to releases; SwiftPM binary target with checksum.

## 9. Kotlin SDK internals
- `Maul.connect(context)`, `maul.auto(policy)` returning a `MaulModel` with `generate(messages, options): Flow<Delta>`.
- On-device runtime: ML Kit GenAI Prompt API. Handle `BUSY` with the provided `retryDelay` or backoff, never loop on `PER_APP_BATTERY_USE_QUOTA_EXCEEDED`, and only call in the foreground.
- Core via UniFFI AAR (arm64-v8a, x86_64 for emulators). Discovery via `NsdManager`.
- Optional adapters for Koog 1.0 (JetBrains, stable since May 2026, has on-device Android support) and Google's ADK for Android 0.1.0 (wraps ML Kit GenAI/AICore for Gemini Nano); LangChain4j has no evidence of an Android/on-device story as of this check and is dropped from this list (see `docs/research/verified-facts.md`).

## 10. Services

| Service | Endpoints (REST, JSON) | Notes |
| --- | --- | --- |
| Auth | `POST /v1/auth/apple`, `/google`, `/passkey/*` | Issues short-lived session tokens for directory calls only |
| Devices | `GET/POST/DELETE /v1/devices` | Stores public device certificates and display names |
| Passes | `POST /v1/passes` (encrypted blob for recipient), `GET /v1/passes/inbox`, `POST /v1/revocations` | Blobs encrypted to the recipient device key; server cannot read scopes |
| Invites | `POST /v1/invites`, `GET /v1/invites/{code}`, `POST /v1/invites/{code}/request` | Invite links for guest sharing |
| Push | APNs / FCM fan-out for approvals and revocations | Payloads contain IDs only |
| Billing | Stripe Checkout, Customer Portal, webhooks → entitlements | Entitlements as signed tokens the relay and clients check |
| Telemetry | `POST /v1/telemetry` (opt-in) | Only counters: step kind, target class, success, latency bucket, SDK version |
| Relay | iroh-relay instances behind DNS per region | Entitlement check for priority tier only; free tier rate-limited |

Infrastructure: containers on a single cloud first (Fly.io, Hetzner or AWS) with Terraform, Postgres with daily encrypted backups, secrets in a managed store, logs without request bodies.

## 11. Security model

**Assets:** prompts and outputs, device identities, owner root keys, passes, the hub's files.

**Trust boundaries:** device ↔ device (mutually authenticated by certificates and passes), device ↔ services (services trusted for availability only, never confidentiality), app ↔ SDK (app trusted by user consent).

**Threats and controls:**

| Threat | Control |
| --- | --- |
| Eavesdropping or relay snooping | iroh end-to-end encryption between node keys; relay sees only ciphertext |
| Impersonating a device | Node key must match a certificate signed by a trusted owner root; hardware-backed device keys |
| Stolen phone | Revocation from any other device or web; passes expire; device key needs device unlock |
| Malicious app on a paired device | App passes per bundle ID, per-app quotas, user consent, visible usage |
| Guest abusing a hub | Guest passes: model allow-list, rate and daily limits, no tools, sandboxed request handling, one-tap revoke |
| Prompt injection via tool output | SDK marks tool outputs as untrusted; docs and helpers for confirmation of high-risk actions |
| Compromised directory service | Cannot read prompts or pass contents; cannot mint passes (no owner root keys); can deny service only |
| Malicious model files | Signed catalog with checksums; models run in llama.cpp/MLX without code execution; no pickle formats |
| Local network attackers | No plaintext LAN service; backends on loopback only |
| Supply chain | Locked dependencies, `cargo audit`, `cargo deny`, signed releases, reproducible builds where practical |

**Privacy:** no content logging anywhere by default; crash reports scrubbed; telemetry opt-in with documented fields; privacy policy and App Store privacy labels accurate.

## 12. Repository layout

```
maul/
  README.md  LICENSE (MIT)  SECURITY.md  CONTRIBUTING.md  CODE_OF_CONDUCT.md
  CLAUDE.md                      agent rules (copy from the build kit)
  STATUS.md                      gate tracker (copy from the build kit)
  docs/
    decisions/                   ADRs 0001-...
    progress/                    one note per gate
    dependencies.md
    research/                    verified facts with links and dates
  spec/                          Rule of Two spec, JSON Schemas, examples, test vectors
  core/                          Rust workspace
    maul-proto  maul-identity  maul-pass  maul-net  maul-router
    maul-hub  maul-client  maul-quota  maul-telemetry  maul-sim  maul-ffi
  cli/                           maul CLI
  hubd/                          headless hub daemon (Linux/Windows)
  apple/
    MAULHub/                     Mac menu bar app (Xcode project)
    MAULCompanion/               iOS companion app
    sdk/                         Swift package: MAUL, MAULClient, MAULTesting
  android/
    sdk/                         Kotlin library
    companion/                   Android companion app
  clients/
    js/                          TypeScript client
    python/                      Python package (UniFFI)
  services/
    directory/  billing/  telemetry/  infra/ (Terraform, Docker, relay configs)
  site/                          docs and marketing site
  examples/
    taporder-lite-ios/  journal-ios/  android-shopping/  python-agent/
  bench/                         harness, datasets, results
  .github/workflows/             CI
```

## 13. Testing strategy

| Layer | Tests |
| --- | --- |
| Core | Unit tests per crate, property tests for framing and passes (`proptest`), fuzzing for frame parsing (`cargo fuzz`), protocol test vectors |
| Mesh | `maul-sim`: N virtual devices with fake backends, network faults (latency, loss, partitions), clock skew |
| Integration | Real iroh connections between processes; hub with a tiny real model (e.g. a sub-1B GGUF) in CI |
| Swift | XCTest/Swift Testing for mapping and executor; UI tests for hub onboarding and companion flows |
| Android | JUnit + instrumented tests on emulator; Gemini Nano paths tested on a real device listed in `docs/devices.md` |
| Services | API tests with ephemeral Postgres; load test of relay and directory |
| End to end | Scripted flows F1–F7 from `PRODUCT.md` on real hardware before each release |
| Security | Threat-model checklist per release; external audit before 1.0 |
| Bench | Reproducible runs with pinned models and recorded hardware |

## 14. Release and distribution

- **Mac hub:** Developer ID signed and notarized DMG, Sparkle updates, Homebrew cask. A Mac App Store version is a later, separate investigation: a sandboxed child process cannot exceed its parent's sandbox, so shipping `llama-server` through the Store would need either porting it to run inside a sandboxed XPC service or a pre-submission consultation with App Review — Apple's own DTS engineers give conflicting guidance on whether an unsandboxed bundled helper passes review at all, and no official policy page settles it (see `docs/research/verified-facts.md`). Treat Store distribution as unresolved, not planned, until that investigation happens.
- **iOS companion and demo apps:** TestFlight, then App Store. Local network usage string, privacy labels.
- **Android companion:** Play Store internal testing, then production.
- **SDKs:** SwiftPM (git tags + binary XCFramework), Maven Central, npm, PyPI, crates.io for the core crates.
- **Services:** staged environments (dev, staging, prod) via CI; database migrations reviewed.
- **Versioning:** SemVer for SDKs and apps; Rule of Two versions negotiated in `hello`.
