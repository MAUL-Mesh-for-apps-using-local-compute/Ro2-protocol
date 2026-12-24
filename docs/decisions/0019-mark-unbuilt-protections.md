# 0019 — Mark unbuilt protections in the threat model

## Context

`ARCHITECTURE.md` §11 described controls the reference implementation does not
have: guest invites, per-app passes, hardware keys, prompt-injection helpers,
revocation from any device, signed releases.

## Decision

Keep them as the design and mark each **not yet** in §11. The maintainer left
the choice to the agent on 2026-12-24.

## Alternatives

Build them all before 1.0; delete them from the design.

## Consequences

Readers are not misled. Each remains open work, and `docs/guide/security.md`
says the same.
