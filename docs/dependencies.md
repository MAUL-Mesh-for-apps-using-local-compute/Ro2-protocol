# Dependencies

Licence allow-list: MIT, Apache-2.0, BSD, MPL-2.0, ISC, Zlib, Unicode (see `CLAUDE.md`).

This table is updated every time a dependency is added, starting at gate G1.1.

| Crate | Dependency | Version | Licence | Why | Added at |
| --- | --- | --- | --- | --- | --- |
| `maul-proto` | `serde` (+`derive`) | 1.0.230 | MIT OR Apache-2.0 | (De)serialize Rule of Two message types | G1.1 |
| `maul-proto` | `serde_json` | 1.0.157 | MIT OR Apache-2.0 | Frame payload encoding, per `PROTOCOL.md` §1 (`u32` length + UTF-8 JSON) | G1.1 |
| `maul-proto` | `uuid` (+`serde`, `v7`) | 1.29.3 | MIT OR Apache-2.0 | `request_id`/`trace_id` are UUIDv7 per `PROTOCOL.md` §3 | G1.1 |
| `maul-proto` | `thiserror` | 2.0.21 | MIT OR Apache-2.0 | Typed `FrameError`, per `CLAUDE.md`'s Rust error-handling rule | G1.1 |
| `maul-proto` (dev) | `proptest` | 1.12.0 | MIT OR Apache-2.0 | 10,000-case property tests for frame round-tripping, per G1.1's acceptance check | G1.1 |
| `maul-proto/fuzz` (dev-only, not shipped; standalone Cargo workspace) | `libfuzzer-sys` | 0.4.13 | (MIT OR Apache-2.0) AND NCSA | `cargo-fuzz` harness for the `frame_decode` fuzz target, per G1.1's acceptance check. NCSA allowed for fuzz-only tooling per `docs/decisions/0006-ncsa-license-for-fuzz-tooling.md` | G1.1 |
| `maul-proto/fuzz` (dev-only, not shipped) | `arbitrary` | 1.5.0 | MIT OR Apache-2.0 | Transitive dep of `libfuzzer-sys` (raw-byte fuzz input) | G1.1 |
| `maul-identity` | `maul-proto` (path) | 0.1.0 | MIT | Reuses `V1` and `Platform` so the device certificate shape matches `maul-proto`'s message types | G1.2 |
| `maul-identity` | `ed25519-dalek` (+`rand_core`, `pkcs8`) | 3.0.0 | BSD-3-Clause | Owner root keypair (Ed25519), per `ARCHITECTURE.md` §4 | G1.2 |
| `maul-identity` | `p256` (+`ecdsa`) | 0.14.0 | Apache-2.0 OR MIT | Device hardware-key signer (P-256), matching Secure Enclave/Keystore, per `PROTOCOL.md` §6 | G1.2 |
| `maul-identity` | `data-encoding` | 2.11.1 | MIT | Base32 recovery codes, Base64 cert fields | G1.2 |
| `maul-identity` | `rand` | 0.10.5 | MIT OR Apache-2.0 | `CryptoRng` source (`rand::rng()`) for key generation | G1.2 |
| `maul-identity` | `serde` (+`derive`), `serde_json` | 1.0.230 / 1.0.157 | MIT OR Apache-2.0 | (De)serialize `DeviceCert`; canonical signing bytes | G1.2 |
| `maul-identity` | `thiserror` | 2.0.21 | MIT OR Apache-2.0 | Typed `IdentityError` | G1.2 |
| `maul-pass` | `biscuit-auth` | 7.0.0 | Apache-2.0 | Biscuit tokens for passes — issuance, attenuation, Datalog authorization, per `PROTOCOL.md` §5. Not dual-licensed as of 7.0.0 (checked live against docs.rs/crates.io; `docs/research/verified-facts.md`'s G0.3 note that the exact version was unresolvable no longer applies) | G1.3 |
| `maul-pass` | `maul-proto` (path) | 0.1.0 | MIT | Reuses the `Revocation` message type | G1.3 |
| `maul-pass` | `ed25519-dalek` | 3.0.0 | BSD-3-Clause | Verifies/signs revocation objects' Ed25519 signatures | G1.3 |
| `maul-pass` | `data-encoding` | 2.11.1 | MIT | Base64 for revocation signatures | G1.3 |
| `maul-pass` | `serde` (+`derive`), `serde_json` | 1.0.230 / 1.0.157 | MIT OR Apache-2.0 | (De)serialize `PassFacts`; canonical revocation signing bytes | G1.3 |
| `maul-pass` | `thiserror` | 2.0.21 | MIT OR Apache-2.0 | Typed `PassError` | G1.3 |
| `maul-pass` (dev) | `maul-identity` (path) | 0.1.0 | MIT | Generates owner keypairs in tests | G1.3 |
| `maul-net` | `iroh` | 1.7.0 | MIT OR Apache-2.0 | QUIC/P2P transport (endpoints, ALPN, streams, relay), per `ARCHITECTURE.md` §5 | G1.4 |
| `maul-net` | `iroh` (transitive: `webpki-roots`) | 1.7.0 | CDLA-Permissive-2.0 | Bundled Mozilla root CA certs for relay/DNS TLS; allowed per `docs/decisions/0007-allow-cdla-permissive-license.md` | G1.4 |
| `maul-net` | `maul-proto` (path) | 0.1.0 | MIT | Shares the frame codec and `Message` types between the sync and async (iroh) transports | G1.4 |
| `maul-net` | `thiserror` | 2.0.21 | MIT OR Apache-2.0 | Typed `NetError` | G1.4 |
| `maul-net` | `serde_json` | 1.0.157 | MIT OR Apache-2.0 | `NetError::InvalidJson` conversion at the async decode boundary | G1.4 |
| `maul-net` (dev) | `iroh` (`test-utils` feature) | 1.7.0 | MIT OR Apache-2.0 | Spins up a local relay server in tests, for the "relays forced" acceptance check | G1.4 |
| `maul-net` (dev) | `iroh-relay` | 1.7.0 | MIT OR Apache-2.0 | `CaTlsConfig::insecure_skip_verify()` for the test relay's self-signed cert (test-only; never reachable from `NetEndpoint`'s production API) | G1.4 |
| `maul-net` (dev) | `tokio` | 1.54.2 | MIT | Async test runtime (`#[tokio::test]`) | G1.4 |
| `maul-net` (dev) | `tracing`, `tracing-subscriber` (+`env-filter`) | 0.1.45 / 0.3.24 | MIT | Debug logging for diagnosing relay-path test flakiness | G1.4 |
| `maul-sim` | `maul-proto` (path) | 0.1.0 | MIT | Simulated devices exchange real `Message` types | G1.5 |
| `maul-sim` | `rand` | 0.10.5 | MIT OR Apache-2.0 | `RngExt::random_bool`/`random_range` for loss/latency sampling | G1.5 |
| `maul-sim` | `rand_chacha` | 0.10.1 | MIT OR Apache-2.0 | Seeded, reproducible RNG (`ChaCha8Rng`) — the determinism this gate's acceptance check requires | G1.5 |
| `maul-sim` | `thiserror` | 2.0.21 | MIT OR Apache-2.0 | Typed `SimError` | G1.5 |
| `maul-sim` (dev) | `uuid`, `serde_json` | 1.29.3 / 1.0.157 | MIT OR Apache-2.0 | Build `Infer` request fixtures in the acceptance test | G1.5 |
| `maul-router` | `maul-proto` (path) | 0.1.0 | MIT | Reuses `Step`, `Message`, `Thermal`, `NetworkPath`, `Privacy`, `DataLocality` types for placement decisions | G1.6 |
| `maul-router` (dev) | `proptest` | 1.12.0 | MIT OR Apache-2.0 | `devices_only_never_yields_a_cloud_target` property test, per G1.6's acceptance check | G1.6 |
| `maul-client` | `maul-proto` (path) | 0.1.0 | MIT | `Step`/`ErrorCode` types the execution chain carries | G1.7 |
| `maul-client` | `maul-router` (path) | 0.1.0 | MIT | Calls `place()` to get the ordered target list to execute | G1.7 |
| `maul-client` | `thiserror` | 2.0.21 | MIT OR Apache-2.0 | Typed `ClientError` | G1.7 |
| `maul-client` (dev) | `maul-sim` (path) | 0.1.0 | MIT | `SimMesh`-backed fallback acceptance test, per G1.7's "in `maul-sim`" check | G1.7 |
| `maul-client` (dev) | `rand_chacha`, `serde_json`, `uuid` (+`v7`) | 0.10.1 / 1.0.157 / 1.29.3 | MIT OR Apache-2.0 | Test fixture backend and `Infer` request construction | G1.7 |
| `maul-hub` | `maul-proto` (path) | 0.1.0 | MIT | `Infer`/`Error`/`Delta` types the scheduler dispatches and reports | G1.7 |
| `maul-hub` | `maul-quota` (path) | 0.1.0 | MIT | Per-pass rate/daily-seconds enforcement | G1.7 |
| `maul-hub` | `uuid` | 1.29.3 | MIT OR Apache-2.0 | Request IDs, keying in-flight requests | G1.7 |
| `maul-hub` (dev) | `proptest` | 1.12.0 | MIT OR Apache-2.0 | `guest_traffic_can_never_deny_the_owners_reserved_slots` property test, per G1.7's guest-isolation acceptance check | G1.7 |
| `maul-hub` (dev) | `uuid` (+`v7`) | 1.29.3 | MIT OR Apache-2.0 | Test fixtures | G1.7 |
| `maul-hub` | `serde_json` | 1.0.157 | MIT OR Apache-2.0 | Builds/parses the OpenAI-compatible request/SSE-chunk JSON the `llama-server` adapter speaks | G2.1 |
| `maul-hub` | `tracing` | 0.1.45 | MIT | Logs backend spawn/restart failures with no prompt/output content | G2.1 |
| `maul-hub` | `reqwest` (`blocking`, `json`) | 0.13.5 | MIT OR Apache-2.0 | Loopback-only HTTP client to `llama-server`'s OpenAI-compatible endpoint; already in the dependency graph via `iroh` (G1.4), so this adds no new licence surface | G2.1 |
| `cli` | `maul-hub`, `maul-identity`, `maul-net`, `maul-pass`, `maul-proto`, `maul-router` (path) | 0.1.0 | MIT | Wires every reference-implementation crate into the `maul` binary | G2.2 |
| `cli` | `clap` (+`derive`) | 4.5.51 | MIT OR Apache-2.0 | Subcommand/flag parsing for `init`/`hub`/`pair`/`devices`/`chat`/`presence`/`route`/`conformance` | G2.2 |
| `cli` | `anyhow` | 1.0.100 | MIT OR Apache-2.0 | Ergonomic error handling at the CLI boundary (not inside library crates, which keep `thiserror`) | G2.2 |
| `cli` | `data-encoding` | 2.11.1 | MIT | Base32 pairing codes, Base64 cert/pass/key wire fields | G2.2 |
| `cli` | `ed25519-dalek` | 3.0.0 | BSD-3-Clause | Already required transitively via `maul-identity`; not called directly, but pinned so the CLI's own Cargo.lock entry matches | G2.2 |
| `cli` | `iroh` | 1.7.0 | MIT OR Apache-2.0 | Node key generation/parsing for identities and dialing, already in the workspace via `maul-net` (G1.4) | G2.2 |
| `cli` | `rand` | 0.10.5 | MIT OR Apache-2.0 | Random bytes (identity keys) | G2.2 |
| `cli` | `serde` (+`derive`), `serde_json` | 1.0.230 / 1.0.157 | MIT OR Apache-2.0 | On-disk identity/hub state, device-cert wire encoding | G2.2 |
| `cli` | `thiserror` | 2.0.21 | MIT OR Apache-2.0 | Typed `StoreError`/`CliIdentityError` | G2.2 |
| `cli` | `tokio` (`rt-multi-thread`, `macros`, `time`, `sync`) | 1.54.2 | MIT | Async runtime for the hub's connection-serving loop and client dialing | G2.2 |
| `cli` | `uuid` (+`v7`) | 1.29.3 | MIT OR Apache-2.0 | `owner_id`/`device_id`/`pass_id` generation, `request_id` for `infer` | G2.2 |
| `cli` | `qrcode` (`std`, no image features) | 0.15.0 | MIT OR Apache-2.0 | Prints the pairing link as a terminal QR code | G2.3 |
| `maul-identity` | `hmac`, `sha2` | 0.13 / 0.11 | MIT OR Apache-2.0 | HMAC-SHA256 pairing proof, per `PROTOCOL.md` §7; both already in the graph | G2.3 |
| `maul-proto` | `thiserror` (also used by `link`) | 2.0.21 | MIT OR Apache-2.0 | Typed `LinkError` | G2.3 |
| `maul-hub` | `maul-identity` (path), `data-encoding`, `rand`, `thiserror` | 0.1.0 / 2.11 / 0.10 / 2.0 | MIT, MIT OR Apache-2.0 | `PairingHost`: code generation, proof and certificate checks | G2.3 |
| `maul-client` | `iroh`, `data-encoding`, `serde`, `serde_json`, `tokio`, `uuid` (already in the workspace) | MIT OR Apache-2.0; `data-encoding` and `tokio` MIT | Apprentice networking, moved here from `cli` so the SDKs share it | G3.1 |
| `maul-ffi` | `uniffi` (`tokio`; `cli` for the generator only) | 0.33.0 | MPL-2.0 | Generates the Swift, Kotlin and Python bindings | G3.1 |
| `maul-ffi` generator (build time only, not shipped) | `target-lexicon` | 0.13.6 | Apache-2.0 WITH LLVM-exception | Pulled in by `uniffi_bindgen`; allowed by ADR 0011 | G3.1 |
| `cli` | `axum` 0.8.9, `futures-util` 0.3 (both already in the graph via `iroh`) | as locked | MIT | Local OpenAI-compatible endpoint | G2.6 |
| `hubd` (Windows only) | `windows-services` | 0.101.0 | MIT OR Apache-2.0 | Answers the Windows service control manager, ADR 0016 | G4.1 |
| `android/sdk` | `net.java.dev.jna:jna` | 5.12.0 | Apache-2.0 (dual-licensed with LGPL; used under Apache-2.0) | UniFFI's Kotlin runtime | G3.2 |
| `android/sdk` | `kotlinx-coroutines-core` | 1.11.0 | Apache-2.0 | `Flow` API | G3.2 |
| `android/sdk` (tests only) | `org.testng:testng` | 7.11.0 | Apache-2.0 | Test runner; JUnit (EPL) is not allow-listed | G3.2 |
| `scripts/recipes-test.sh` (tests only, not shipped) | `openai` (PyPI) | 1.x or 2.x | Apache-2.0 | Checks the local API with a real client | G3.6 |
| `scripts/js-test.sh` (tests only, not shipped) | `typescript` (npm) | 5.9.3 | Apache-2.0 | Type-checks the published declarations | G3.4 |
| `bench` | `reqwest`, `tokio`, `serde_json`, `anyhow` (all already in the graph) | as locked | MIT / MIT OR Apache-2.0 | Benchmark harness | G6.1 |
| `scripts/fetch-bfcl.sh` (downloaded, not committed) | `gorilla-llm/Berkeley-Function-Calling-Leaderboard` dataset | Apache-2.0 | Tool-calling benchmark cases, pinned revision and SHA-256 | G6.1 |
| `maul-quota` | `serde` (already in the graph) | 1.0.230 | MIT OR Apache-2.0 | Saves usage counts | ADR 0023 |
| `cli` | `mdns-sd` (no default features) | 0.23.1 | Apache-2.0 OR MIT | Announces and finds hubs on the local network | G3.3 |
| `android/sdk` (tests only) | `org.jetbrains.kotlinx:kotlinx-serialization-json` | 1.9.0 | Apache-2.0 | Reads the shared router vectors | G3.3 |
| `maul-ffi` | `maul-router` (path) | 0.1.0 | MIT | Router vectors from Swift and Kotlin | G3.3 |
| Android build tools, not shipped | Android Gradle Plugin 9.5.3, `cargo-ndk` 4.1.2 | as listed | Apache-2.0; MIT OR Apache-2.0 | Build the AAR and native libraries | G3.2 |

## Non-Rust tooling dependencies

| Tool | Package | Licence | Why | Added at |
| --- | --- | --- | --- | --- |
| `spec/test-vectors/validate.py` | `jsonschema` (PyPI) | MIT | JSON Schema Draft 2020-12 validation for the Rule of Two conformance vectors | G0.4 |
| `maul-hub`'s `llama-integration` test (external binary, not a Cargo dependency) | `llama.cpp` (`llama-server`) | MIT | Reference backend `maul-hub::LlamaBackend` adapts to, per `ARCHITECTURE.md` §3/§7; shelled out to over loopback HTTP, never linked into this repo's binaries | G2.1 |
| `maul-hub`'s `llama-integration` test (downloaded test fixture, not committed) | `Segilmez06/SmolLM2-135M-Instruct-Q4_K_M-GGUF` model weights (Hugging Face) | Apache-2.0 | Tiny (~100 MB) GGUF model for G2.1's streaming/restart/loopback-binding integration test; pinned to commit `0fbb5f4` and checksum-verified in CI | G2.1 |
| `models.json` (downloaded by `scripts/fetch-models.sh`, not committed) | `ibm-granite/granite-4.1-3b-GGUF` model weights (Hugging Face) | Apache-2.0 | Reference model for the tool-calling smoke test; pinned revision and SHA-256 | G2.4 |
