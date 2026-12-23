# 0012: Fallback and test doubles are written in Swift

## Context

G3.1 asks for `MAULTesting` with a simulated mesh in which a client streams,
calls tools and falls back. `ARCHITECTURE.md` §8 names `maul-sim` for it.

## Decision

`ReplySource`, `FallbackSource` and `SimulatedHub` are small Swift types.
The fallback rules copy `maul_client::execute`.

## Alternatives

Exposing `maul-sim` and `execute` through UniFFI: one implementation, but the
simulator would ship inside the app's binary, and `execute` is synchronous
and stops at the first token.

## Consequences

Two copies of the fallback rules can drift. Routing (G3.3's shared test
vectors) still has to come from the Rust router, and fallback should move
there with it.
