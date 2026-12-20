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

## Non-Rust tooling dependencies

| Tool | Package | Licence | Why | Added at |
| --- | --- | --- | --- | --- |
| `spec/test-vectors/validate.py` | `jsonschema` (PyPI) | MIT | JSON Schema Draft 2020-12 validation for the Rule of Two conformance vectors | G0.4 |
