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

## Non-Rust tooling dependencies

| Tool | Package | Licence | Why | Added at |
| --- | --- | --- | --- | --- |
| `spec/test-vectors/validate.py` | `jsonschema` (PyPI) | MIT | JSON Schema Draft 2020-12 validation for the Rule of Two conformance vectors | G0.4 |
