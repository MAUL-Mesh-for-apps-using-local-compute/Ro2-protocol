# 0013: Build the local OpenAI-compatible endpoint as gate G2.6

## Context

`ARCHITECTURE.md` §7 describes it, and G3.4 and G3.6 depend on it, but no
gate built it.

## Decision

Add G2.6. `maul hub start --http-port <port>` serves `/v1/models` and
`/v1/chat/completions` on `127.0.0.1`, behind a random bearer token written
to `<home>/local-endpoint` (mode 0600). It is off by default. Requests go
through the hub's scheduler, with the same per-minute limit as a device.

As §7 specifies, the local token authorizes these requests, not a pass.

## Alternatives

On by default: opens a port nobody asked for.

## Consequences

No CORS headers are sent, so web pages cannot call it. G3.4's browser case
will need a decision about allowed origins.
