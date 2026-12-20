# Rule of Two

**Rule of Two** is an open wire protocol for sharing AI inference work across the devices a person already owns: a *master* device (a hub) serves models; *apprentice* devices (phones, tablets, laptops, scripts) send steps of an agent's work to it over an end-to-end encrypted, dial-by-key transport.

This repository holds the protocol spec, a Rust reference implementation (core engine, reference hub, reference CLI), and thin client SDKs that just speak the protocol. It does **not** hold a consumer product — no companion apps, no accounts/billing, no hosted services, no vendor-specific on-device AI integrations. Those belong to a separate product built on top of this protocol. See [`docs/decisions/0004-scope-repo-to-protocol-and-reference-implementation.md`](docs/decisions/0004-scope-repo-to-protocol-and-reference-implementation.md) for the full rationale.

> This repository is under active build-out. See [`STATUS.md`](STATUS.md) for current gate status and [`HUMAN_TASKS.md`](HUMAN_TASKS.md) for what is waiting on the maintainer.

## What is here
- [`ARCHITECTURE.md`](ARCHITECTURE.md) — technical design.
- [`PROTOCOL.md`](PROTOCOL.md) / [`spec/`](spec/) — the normative Rule of Two wire protocol, JSON Schemas, and conformance test vectors.
- [`GATES.md`](GATES.md) — the build plan, as levels and gates with acceptance checks.
- `core/` — the Rust workspace implementing Rule of Two (`maul-proto`, `maul-identity`, `maul-pass`, `maul-net`, `maul-router`, `maul-sim`, `maul-ffi`, and more).
- `cli/` — the `maul` reference command-line tool.
- `hubd/` — the headless reference hub daemon (Linux/Windows).
- `apple/sdk`, `android/sdk` — thin Swift and Kotlin client SDKs.
- `clients/` — JS/TS and Python clients.
- `bench/` — benchmark harness and results for the reference implementation.

## Status

This project is licensed under the [MIT License](LICENSE) and is not yet ready for general use. Quick-start instructions will land here once the reference implementation and SDKs ship (see `GATES.md` levels 2 and 3).

## Contributing

Not yet open for external contributions. `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md` will land before the Level 5 public launch.
