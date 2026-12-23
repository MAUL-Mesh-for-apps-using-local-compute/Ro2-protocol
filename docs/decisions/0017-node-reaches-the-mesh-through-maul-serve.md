# 0017 — Node reaches the mesh through `maul serve`

## Context

G3.4 asks the JavaScript client to reach a hub over the mesh from Node,
through the core.

## Decision

`maul serve` offers the local endpoint of G2.6 on a paired device and
forwards each request to the hub with `maul-client`. `meshClient()` runs it
as a child process that exits when its parent does.

## Alternatives

- A native addon (napi-rs): generates `unsafe`, and needs a binary built per
  platform.
- FFI to the UniFFI C ABI from JavaScript: unsupported and fragile.

## Consequences

Node users need the `maul` program. Anything that speaks the OpenAI API can
use `maul serve` too. Same loopback and token rules as the hub's endpoint.
