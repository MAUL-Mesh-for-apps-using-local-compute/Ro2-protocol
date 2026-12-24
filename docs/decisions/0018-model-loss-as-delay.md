# 0018 — Packet loss in the simulator is a delay on reliable links

## Context

G7.2's failure test reached 98.97% against a target above 99%. `maul-sim`
dropped a lost message for good. The mesh runs on QUIC, which sends lost
stream data again (RFC 9000 §13.3).

## Decision

`NetworkConfig::resend_ticks` delays a lost message instead of dropping it.
Partitions still drop. The test keeps its loss rate, outages, seed, request
count and target, and adds 200 ms per loss against a 500 ms budget. The
maintainer left the choice to the agent on 2026-12-24.

## Alternatives

Retry the whole chain once in the client (changes `ARCHITECTURE.md` §6, and
would hide failures the router should see).

## Consequences

The result (2,994/3,000) measures fallback around outages and slow links, not
datagram loss. It is a model: it says nothing about a real network.
