# Rule of Two

[![CI](https://github.com/MAUL-Mesh-for-apps-using-local-compute/Ro2-protocol/actions/workflows/ci.yml/badge.svg)](https://github.com/MAUL-Mesh-for-apps-using-local-compute/Ro2-protocol/actions/workflows/ci.yml)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)

An open wire protocol for sharing AI inference across the devices a person
already owns. A **hub** serves models; phones, tablets, laptops and scripts
send it work over an end-to-end encrypted connection, addressed by public key.

> **Early development. Not ready for general use.** It has not yet been tested
> between two physical machines or on a phone.

```mermaid
flowchart LR
    subgraph devices [Your other devices]
        A[Swift / Python / CLI]
    end
    subgraph hub [Hub]
        S[pairing, passes, scheduler] --> B[llama-server, loopback only]
        L[local OpenAI-style API] --> S
    end
    A -- "rule-of-two/1 over QUIC" --> S
    J[scripts and editors on the hub] -- "127.0.0.1 + token" --> L
```

## Quick start

Needs [Rust](https://rustup.rs). Without a model the hub echoes your message,
which is enough to try pairing.

```sh
git clone https://github.com/MAUL-Mesh-for-apps-using-local-compute/Ro2-protocol.git
cd Ro2-protocol

# Terminal 1: the hub
cargo run -p maul -- init
cargo run -p maul -- hub start

# Terminal 2: another device (its own --home), using the link the hub printed
cargo run -p maul -- --home .demo-client init
cargo run -p maul -- --home .demo-client pair 'maul://pair?...'
# answer "y" in terminal 1
cargo run -p maul -- --home .demo-client chat "hello"
```

For real answers, install `llama-server` (llama.cpp) and add
`--model /path/to/model.gguf` to `hub start`.

## Libraries

| Language | Where | State |
| --- | --- | --- |
| Rust | [`core/maul-client`](core/maul-client) | used by the CLI |
| Swift | [`apple/sdk`](apple/sdk) | first version, build from source |
| Python | [`python`](python) | first version, build from source |
| Kotlin (Android) | [`android`](android) | first version, build from source |
| JavaScript | [`js`](js) | local hub only |

None is published to a package registry yet.

## Documents

- [`PROTOCOL.md`](PROTOCOL.md) and [`spec/`](spec/): the protocol, JSON Schemas, test vectors.
- [`ARCHITECTURE.md`](ARCHITECTURE.md): design and security model.
- [`STATUS.md`](STATUS.md) and [`GATES.md`](GATES.md): what is built and what is next.
- [`CONTRIBUTING.md`](CONTRIBUTING.md), [`SECURITY.md`](SECURITY.md), [`CHANGELOG.md`](CHANGELOG.md).

This repository is the protocol, a reference implementation and thin client
libraries. It holds no consumer app or hosted service
([ADR 0004](docs/decisions/0004-scope-repo-to-protocol-and-reference-implementation.md)).
