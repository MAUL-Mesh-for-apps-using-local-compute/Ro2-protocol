# MAUL

**MAUL** (Mesh for Agents Using Local compute) turns the AI hardware you already own into one private AI team that any app can use. Devices talk over **Rule of Two**: a *master* device (a hub, usually a Mac) and *apprentice* devices (phones, tablets, laptops) share each agent's work.

The AI you already own, working together, for you.

> This repository is under active build-out. See [`STATUS.md`](STATUS.md) for current gate status and [`HUMAN_TASKS.md`](HUMAN_TASKS.md) for what is waiting on the maintainer.

## What is here
- [`PRODUCT.md`](PRODUCT.md) — what we are building and for whom.
- [`ARCHITECTURE.md`](ARCHITECTURE.md) — technical design.
- [`PROTOCOL.md`](PROTOCOL.md) / [`spec/`](spec/) — the normative Rule of Two wire protocol.
- [`GATES.md`](GATES.md) — the build plan, as levels and gates with acceptance checks.
- `core/` — the Rust workspace implementing Rule of Two (`maul-proto`, `maul-identity`, `maul-pass`, `maul-net`, `maul-router`, `maul-sim`, `maul-ffi`, and more).
- `cli/` — the `maul` command-line tool.
- `hubd/` — the headless hub daemon (Linux/Windows).
- `apple/`, `android/` — native hub, SDK and companion apps.
- `clients/` — JS/TS and Python clients.
- `services/` — directory, billing and telemetry services.
- `bench/` — benchmark harness and results.

## Status

This project is licensed under the [MIT License](LICENSE) and is not yet ready for general use. Quick-start instructions will land here once the SDKs ship (see `GATES.md` levels 2 and 4).

## Contributing

Not yet open for external contributions. `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md` will land before the Level 7 public launch.
