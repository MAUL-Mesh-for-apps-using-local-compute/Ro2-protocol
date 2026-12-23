# 0014: A relay URL in the pairing link

## Context

Devices away from the hub's network need a relay. G2.5 also needs a relayed
run with direct paths off. This project operates no relay.

## Decision

`maul hub start --relay <url>` uses a relay the owner chooses, and puts it in
the pairing link as `r=`. `--relay-only` turns direct paths off. No relay is
used unless asked for.

## Alternatives

A default public relay: traffic metadata would go somewhere the owner did
not choose.

## Consequences

The relay sees which node IDs talk, when and how much, not the content
(QUIC is end-to-end encrypted). An `http://` relay is for testing.
