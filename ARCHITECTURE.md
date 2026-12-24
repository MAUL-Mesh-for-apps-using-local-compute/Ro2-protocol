# Rule of Two architecture

This file is the technical design for the Rule of Two protocol and this repository's reference implementation and client SDKs. `PROTOCOL.md` is the normative wire spec. `GATES.md` is the build order. Facts marked **[verify]** must be checked against current official docs before code depends on them; record the result in `docs/decisions/`.

This repo's scope is deliberately narrow: the protocol itself, a Rust reference implementation good enough to prove it works end to end, and thin client SDKs that only speak the wire protocol. It does **not** include a consumer product (Mac/iOS/Android apps with onboarding and account management), hosted services (accounts, billing, push, relay hosting), or vendor-specific on-device AI integrations (Apple Foundation Models, Google ML Kit GenAI/Gemini Nano) — those belong to a separate product built on top of this protocol. See `docs/decisions/0004-scope-repo-to-protocol-and-reference-implementation.md` for the full rationale.

---

## 1. System overview

```
┌──────────────── Apprentices (clients) ────────────────┐
│ Thin SDKs: Swift (MAULClient), Kotlin, JS/TS, Python   │
│ `maul` CLI                                              │
│ Any script/IDE/agent via a hub's OpenAI-compatible     │
│ endpoint                                                │
└───────────────┬────────────────────────────────────────┘
                │ Rule of Two over iroh (QUIC, E2E encrypted, dial by key)
┌───────────────▼──────────────── Masters (hubs) ────────┐
│ Reference hub (`maul-hub` / `maul-hubd`): scheduler,    │
│ backend manager → llama-server (default) | GPU/MLX      │
│ backend (optional)                                      │
└───────────────┬────────────────────────────────────────┘
                │ only for discovery and relaying encrypted packets
                │ (no service in this repo reads prompts; nothing
                │  in this repo operates such a service at all)
                ▼
         Any iroh relay a deployment configures
         (self-hostable, open source; not run by this repo)

Cloud fallback (only if the embedding application's own policy allows):
whatever `LanguageModel`/provider the embedding application configures —
this repo neither bundles nor requires one.
```

## 2. Components

| Component | Language | Runs on | Responsibility |
| --- | --- | --- | --- |
| `maul-core` | Rust | everywhere | Protocol, framing, identity, passes, router, transport, presence, quotas, simulated mesh |
| `maul-ffi` | Rust + UniFFI | everywhere | Swift, Kotlin, Python bindings for the core |
| `maul-hub` / `maul-hubd` | Rust | macOS, Linux, Windows | Reference hub (master): backend lifecycle, scheduler, pairing, local OpenAI-compatible endpoint |
| Swift SDK `MAULClient` | Swift | iOS 17+/macOS 14+ | Thin async streaming client over the core; no vendor-specific on-device provider |
| Kotlin SDK | Kotlin | Android | Thin client over the core via UniFFI; no vendor-specific on-device runtime |
| JS/TS and Python clients | TS, Python | Node, browsers (via hub HTTP), Python | Talk to hubs; Python via UniFFI |
| `maul` CLI | Rust | macOS, Linux, Windows | Pair, inspect, chat, route-explain, conformance, bench |
| Docs site | Static (e.g. Astro/Docusaurus) | Web | Protocol/SDK guides, API reference, spec mirror |
| Bench harness | Python | Dev machines | Protocol/reference-implementation baselines and reports |

## 3. Key technology decisions

| Decision | Choice | Reason | Alternatives considered |
| --- | --- | --- | --- |
| Shared core | Rust + UniFFI | One behaviour everywhere; good FFI to Swift/Kotlin/Python | Separate Swift/Kotlin implementations (drift risk) |
| Transport | iroh 1.x, ALPN `rule-of-two/1` | QUIC, dial by public key, hole punching, relays, official Rust/Swift/Kotlin/Python/JS bindings ([iroh 1.0](https://iroh.computer/blog/v1)) | libp2p (heavier), Tailscale embedding (licence/product coupling), WebRTC |
| Relays | Self-hostable `iroh-relay` ([docs](https://docs.iroh.computer/iroh-services/relays/self-hosted)); the relay map is configurable | Any deployment can point at its own relay(s) or n0's public relays for development; this repo does not operate relay infrastructure itself | Baking in a single operator's relay endpoints |
| Passes | Biscuit (`biscuit-auth`) in the Rust core | Public-key signed, offline verification, attenuation, Datalog checks | JWT (no attenuation), macaroons (shared secret) |
| Device keys | Secure Enclave P-256 (Apple), Android Keystore/StrongBox, software keys for CLI/tests | Non-exportable identity | Software-only keys |
| Reference hub backend | llama.cpp `llama-server` (default), optional MLX backend on Apple silicon | Proven, OpenAI-compatible, pluggable | Ollama (adds a second daemon), vLLM (heavier to bundle) |
| Serialization | Length-prefixed JSON v1; CBOR negotiated later | Debuggable; schema-validated | Protobuf |

## 4. Identity model

**Entities.**
- **Owner root key**: an Ed25519 key that signs device certificates and passes. In this repo's reference implementation it lives wherever the host platform keeps keys (Keychain, Keystore, or a software key for CLI/tests); a recovery code lets it be restored. Any account/sync layer on top of this (e.g. iCloud Keychain sync, a directory service) is an application concern, not part of the protocol.
- **Device**: has a hardware key (where available) and an iroh Ed25519 node key. The **device certificate** binds them and is signed by the owner root.
- **App instance**: a third-party app on a device. Gets an **app key** (software key in its own keystore) and an **app pass** delegated from the device's owner pass, scoped to that app's bundle/package ID.
- **Pass**: a Biscuit token. Kinds: `owner` (your own devices), `app` (an app on your device), `guest` (another person), `service` (hub to any sync/directory layer an application adds).

**Why app passes.** On platforms where different apps cannot share a keystore (e.g. iOS), each app needs its own key and an app pass. In this repo's scope, an app obtains one the same way any device does: by pairing directly with a hub over QR/URL per `PROTOCOL.md` §7, becoming its own entry in the device list. A smoother one-tap hand-off through a shared companion app is a product-layer feature built on top of this protocol, not part of it.

**No account required.** Nothing in this repo requires signing in anywhere: the first device creates an owner root locally, and pairing works over the local network or peer-to-peer by QR. Multi-device sync, remote revocation when no device is reachable, and cross-person invites beyond direct pairing are extension points a deployment can add (e.g. by running a directory-style sync service that only ever sees encrypted pass blobs) — none of that is built in this repo.

**Revocation.** Each pass has an ID. Revocations are signed by the owner root and pushed directly over Rule of Two to every reachable hub. Hubs refuse revoked IDs immediately. Passes are also short-lived where possible (app and guest passes refresh every 7 days automatically). Fan-out to currently-unreachable devices via some sync layer is, again, an extension point outside this repo.

## 5. Transport and discovery

- **Endpoint:** each device runs one iroh endpoint. Hubs accept ALPN `rule-of-two/1`.
- **Local discovery:** hubs advertise Bonjour/mDNS `_maul._udp.local` with TXT `node=<node id>`, `name=<display name>`, `v=1`. On iOS use Network.framework `NWBrowser` (declare in `NSBonjourServices`, explain in `NSLocalNetworkUsageDescription`). On Android use `NsdManager`. Feed found node IDs into the core.
- **Remote:** dial by node ID; iroh handles hole punching and falls back to whatever relay map the client is configured with (see §3 — this repo doesn't ship a default operator-run relay).
- **Presence:** clients subscribe to hub presence while active (`presence` frames every 5 s, or on change). The core keeps a `MeshSnapshot` with staleness; entries older than 15 s are treated as unknown.
- **Sleeping/unreachable hubs:** a client tries a hub for up to its first-token budget (`latency_budget_ms` on the step), then falls back per the embedding application's policy. Any "please keep this machine reachable" guidance for an end user is a product-layer UX concern.
- **Mobile background limits:** mobile platforms suspend background apps, so phones are apprentices (clients) only in this design — never hubs.

## 6. Router

`place(step, policy, mesh) -> Vec<Target>` is pure and deterministic (seeded tie-breaks). Targets: `OnDevice{runtime}`, `Hub{device, model}`, `Cloud{provider}` (the last of which only ever means "whatever fallback the embedding application configured" — this repo supplies no cloud provider itself).

**v1 rules (in order):**
1. **Capability filter:** drop targets missing any `needs` (tool_calling, json_schema, vision, long_context, reasoning) or whose context window < prompt + max output.
2. **Health filter:** drop hubs with stale presence, `thermal ≥ serious`, `queue_depth > 4`, or over the pass's quota.
3. **Privacy filter:** `devices_only` drops all clouds; `apple_cloud`/`any_cloud` (or whatever named fallback classes an embedding application defines) keep the configured subset.
4. **Data locality:** `data_locality = phone` puts `OnDevice` first.
5. **Step kind:**
   - `classify`, `extract`, `tool_choice`, `verify`, `rewrite` under 1,000 prompt tokens → `OnDevice`, then hubs.
   - `plan`, `write`, `summarize`, `reason`, or prompt over 6,000 tokens → hubs (largest suitable model first), then an on-device target if the step fits it, then clouds.
   - `other` → hubs, then on-device, then clouds.
6. **Hub ordering:** same network > direct remote > relayed; on power > battery; lower queue; larger model; lower recent p50 latency.
7. **Terminal:** cloud if allowed, else `Unavailable`.

**Execution:** the client tries targets in order. It moves on after an error (except `unauthorized`, which surfaces), a disconnect, or no first token within `latency_budget_ms`. Each attempt is recorded in a `PlacementTrace`.

**v2 (escalation, gate G4.4):** a cheap local verifier (on device or hub) scores the result of `extract`/`tool_choice`/`plan` steps against the schema and a self-consistency check. Below threshold, the step is retried one tier up. Thresholds are per step kind and tuned by the benchmark (Level 6).

**v3 (learned, not built in this repo):** a small model trained on opt-in anonymous outcomes could predict success and latency per (step features, target features), shipped as a signed file the core loads with the v1/v2 rules kept as guardrails. This needs a live product generating opted-in telemetry to train against, which is out of this repo's scope — documented here as a future extension point only.

## 7. Reference hub internals

- **Backend manager:** starts, health-checks and restarts one or more backends on `127.0.0.1` random ports. Default backend: `llama-server`. Optional: a GPU (CUDA/Vulkan) or MLX backend. Never binds to non-loopback.
- **Model config:** a small, explicit list of model files (id, source URL and checksum, size, quantization, context, capabilities) for conformance and benchmark testing — not a consumer-facing tiered catalog with RAM-based recommendations. Downloads are resumable with checksum verification.
- **Scheduler:** per-backend concurrency limit; fair queue across devices and apps; a separate lane and quota for guest passes (no tools unless the owner allows them for that guest, can't starve the owner's lane); cancellation propagates to the backend.
- **Local OpenAI-compatible endpoint:** `http://127.0.0.1:<port>/v1` for apps on the same machine and for scripts/IDEs/MCP clients, protected by a local token. No LAN exposure; remote access always goes through Rule of Two.
- **Usage store:** per-day counters by device, app and model, kept locally. No prompt or output text stored.

## 8. Swift SDK internals (`MAULClient`)

- Async API: `respond(messages:options:) -> AsyncThrowingStream<Delta>`, targeting iOS 17+/macOS 14+.
- **Streaming:** `.updateMetadata` (model ID, target, request ID), `.updateUsage` before generation, `.appendText` per delta, a final event with `timeToFirstToken` and `tokensPerSecond`.
- **Errors:** map Rule of Two errors (`quota_exceeded`, `context_too_long`, `timeout`, `unsupported_capability`, …) to typed Swift errors when moving on is impossible.
- **Packaging:** core as an XCFramework (iOS device, iOS simulator, macOS universal) built in CI and attached to releases; SwiftPM binary target with checksum; a `MAULTesting` product exposing the simulated mesh (`maul-sim`) for app unit tests.
- Wrapping a specific vendor's on-device model API (e.g. Apple's Foundation Models `LanguageModel`/`LanguageModelExecutor` protocol, with `Transcript` mapping) is explicitly **not** part of this package — that is a product-layer integration a consumer of this SDK can build separately.

## 9. Kotlin SDK internals

- `Maul.connect(context)`, `maul.auto(policy)` returning a `MaulModel` with `generate(messages, options): Flow<Delta>`.
- Core via UniFFI AAR (arm64-v8a, x86_64 for emulators). Discovery via `NsdManager`.
- Wrapping a specific vendor's on-device runtime (e.g. Google's ML Kit GenAI Prompt API / Gemini Nano) is, as with the Swift SDK, outside this package's scope.

## 10. Extension points this repo documents but does not build

A full product built on Rule of Two will likely add things this repo deliberately stops short of. Documenting the shape of each here means an implementer doesn't have to guess what the protocol expects of them:

- **Account/sync service**: a service that relays encrypted pass blobs and revocations between a person's devices when none are directly reachable. It must never be able to read pass contents or mint passes (no owner root keys) — it can only deny service, never forge consent. `maul-net`'s configurable relay map and `maul-pass`'s pass format are designed so such a service only ever moves opaque bytes.
- **Push notifications**: an approval-request or revocation fan-out, if a product wants faster-than-polling delivery. Payloads should carry IDs only, never content.
- **Companion/management app**: a nicer UX than the CLI for pairing, device lists, and app-authorization hand-off (so a third-party app's user doesn't have to QR-pair every app separately). The hand-off is naturally a PKCE-style flow layered on top of the pairing mechanism in `PROTOCOL.md` §7.
- **Relay hosting**: running `iroh-relay` instances so remote peers behind restrictive NATs can still connect. The client-side relay map is already configurable (§3); operating the relay fleet is infrastructure, not protocol.

**Why this list exists, not just what's on it:** these aren't arbitrary cuts — each one is exactly the convenience/operations layer a product built on Rule of Two would charge for. Keeping this repo's reference implementation deliberately plain (no consumer onboarding, no model-recommendation UX, no sync, no relay hosting, no accounts/billing) is a business-model decision, not just a scoping one. Before adding a feature here, ask whether it makes the protocol more correct/complete (in scope) or makes running it effortless for a non-technical consumer (out of scope — belongs to the product repo). See `docs/decisions/0005-keep-reference-implementation-plain.md` for the full reasoning and concrete examples.

## 11. Security model

**Assets:** prompts and outputs, device identities, owner root keys, passes.

**Trust boundaries:** device ↔ device (mutually authenticated by certificates and passes), device ↔ any relay/sync layer an application adds (trusted for availability only, never confidentiality), app ↔ SDK (app trusted by user consent).

**Threats and controls:** (**Not yet** marks what the reference implementation does not do; see ADR 0019.)

| Threat | Control |
| --- | --- |
| Eavesdropping or relay snooping | iroh end-to-end encryption between node keys; a relay sees only ciphertext |
| Impersonating a device | Node key must match a certificate signed by a trusted owner root; hardware-backed device keys where available. **Not yet:** the reference CLI and SDKs hold software keys |
| Stolen device | Revocation from any other reachable device; passes expire; device key needs device unlock. **Not yet:** only the hub can revoke, and unlock is not enforced |
| Malicious app on a paired device | App passes per bundle/package ID, per-app quotas, user consent, visible usage. **Not yet** |
| Guest abusing a hub | Guest passes: model allow-list, rate and daily limits, no tools unless the owner allows them for that guest (they run on the guest's machine, never the hub), isolated scheduler lane, one-tap revoke, which also stops a reply in progress. **Not yet:** the model allow-list (the reference hub serves one model) |
| Prompt injection via tool output | SDKs mark tool outputs as untrusted; docs and helpers for confirmation of high-risk actions. **Not yet** |
| A compromised sync/relay layer (if a deployment adds one) | Must never be able to read prompts or pass contents, and must never be able to mint passes (no owner root keys) — it can only deny service |
| Malicious model files | Checksummed model config; models run in llama.cpp/MLX without code execution; no pickle formats |
| Local network attackers | No plaintext LAN service; backends on loopback only |
| Supply chain | Locked dependencies, `cargo audit`, `cargo deny`, signed releases, reproducible builds where practical. **Not yet:** nothing has been released |

**Privacy:** no content logging anywhere in the reference implementation by default; any telemetry an application layers on top must be opt-in and documented.

## 12. Repository layout

```
ro2-protocol/
  README.md  LICENSE (MIT)  SECURITY.md  CONTRIBUTING.md  CODE_OF_CONDUCT.md
  CLAUDE.md                      agent rules
  STATUS.md                      gate tracker
  GATES.md  ARCHITECTURE.md  PROTOCOL.md  HUMAN_TASKS.md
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
  hubd/                          headless reference hub daemon (Linux/Windows)
  apple/
    sdk/                         Swift package: MAULClient, MAULTesting
  android/
    sdk/                         Kotlin library
  clients/
    js/                          TypeScript client
    python/                      Python package (UniFFI)
  examples/                      small, single-purpose usage snippets per SDK (not full apps)
  site/                          protocol/SDK docs site
  bench/                         harness, datasets, results (protocol/reference-impl only)
  .github/workflows/             CI
```

## 13. Testing strategy

| Layer | Tests |
| --- | --- |
| Core | Unit tests per crate, property tests for framing and passes (`proptest`), fuzzing for frame parsing (`cargo fuzz`), protocol test vectors |
| Mesh | `maul-sim`: N virtual devices with fake backends, network faults (latency, loss, partitions), clock skew |
| Integration | Real iroh connections between processes; reference hub with a tiny real model (e.g. a sub-1B GGUF) in CI |
| Swift | XCTest/Swift Testing for the client and its streaming/error mapping |
| Android | JUnit + instrumented tests on emulator |
| End to end | A real two-machine conformance run (reference hub + reference client) before each release |
| Security | Threat-model checklist per release |
| Bench | Reproducible runs with pinned models and recorded hardware |

## 14. Release and distribution

- **SDKs:** SwiftPM (git tags + binary XCFramework), Maven Central, npm, PyPI, crates.io for the core crates.
- **Versioning:** SemVer for all packages; Rule of Two protocol versions are negotiated separately, in `hello`.
