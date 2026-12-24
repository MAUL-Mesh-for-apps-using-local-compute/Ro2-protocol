# 0025: Tools for chosen guests

## Context
`ARCHITECTURE.md` §11 promised that guests never use tools. Coding agents need
them. The maintainer approved changing this on 2026-12-24.

## Decision
- A guest has no tools unless the owner adds `--tools` to that invite.
- The pass says `tools("all")` or `tools("none")`, as `PROTOCOL.md` §5 already
  allowed. The hub decides from its own record, and records made before this
  mean no tools.
- The hub never runs a tool. It passes on tool descriptions and returns the
  model's request, which the guest's own program may carry out.

## Alternatives
Tools for every guest: simpler, but agents send far more and larger requests,
which the owner should choose to serve.

## Consequences
The guest trusts the hub's owner more: a dishonest owner could return harmful
tool calls. Agents should ask the guest before acting.
Daily limits, turns and cut-off apply as before.
