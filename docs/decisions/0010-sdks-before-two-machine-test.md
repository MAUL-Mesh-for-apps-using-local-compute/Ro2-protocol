# 0010: Start the SDKs before the two-machine test (G2.5)

## Context

The dependency map makes Level 2 a prerequisite for Level 3, and G2.5 needs
a second machine. The maintainer does not have one now.

## Decision

With the maintainer's approval (2026-12-23), Level 3 and the docs gates may
start while G2.5 is `WAITING_HUMAN`. Nothing is announced, tagged or
published until G2.5 has passed.

## Alternatives

- Wait for a second machine: stops all further work.
- Rent a cloud server: costs money, and tests an internet path rather than a
  home network.

## Consequences

A network problem found by G2.5 may require rework in the SDKs. G2.5 keeps
its own acceptance checks and is not passed without a real run.
