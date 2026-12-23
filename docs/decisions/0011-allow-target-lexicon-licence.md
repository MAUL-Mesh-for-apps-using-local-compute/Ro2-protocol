# 0011: Allow `target-lexicon` (Apache-2.0 WITH LLVM-exception)

## Context

UniFFI's binding generator depends on `target-lexicon`, whose licence is not
on the allow-list. It is not part of the shipped library.

## Decision

The maintainer approved it on 2026-12-23. `deny.toml` allows that licence
for this one crate only.

## Alternatives

Generating bindings without UniFFI's generator, which means writing and
maintaining them by hand.

## Consequences

Any other crate under this licence still fails `cargo deny`.
