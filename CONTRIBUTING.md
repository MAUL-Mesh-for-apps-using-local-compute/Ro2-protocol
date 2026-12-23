# Contributing

The project is in early development; open an issue before a large change.

## Set up

```sh
scripts/install-hooks.sh
cargo test --workspace
```

## Before a pull request

- `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings`.
- A test for every bug fix. Never weaken or skip a test to get a pass.
- No `unsafe` outside `maul-ffi`. Never panic on network input. Never log
  prompts or model output.
- New dependencies must be MIT, Apache-2.0, BSD, MPL-2.0, ISC, Zlib or
  Unicode licensed, and listed in `docs/dependencies.md`.
- Small commits with conventional messages, such as `fix(net): ...`.
- Design decisions get a short record in `docs/decisions/`.

Contributions are under the [MIT License](LICENSE). Protocol changes need a
matching change to `PROTOCOL.md`, the schemas and the test vectors.

Security problems: see [`SECURITY.md`](SECURITY.md), not a public issue.
