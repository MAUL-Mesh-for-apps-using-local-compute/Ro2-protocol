# 0008: Pairing link address hint, and what the proof covers

## Context

`PROTOCOL.md` §7 gives the link a node ID but no address, so it can only be
dialled with a relay or discovery service. This repo operates neither. §7
also says the proof covers `canonical(device_cert)` without defining a
canonical form.

## Decision

- The link may carry repeatable `a=<ip:port>` direct-address hints.
  Readers ignore parameters they do not know.
- The proof covers the exact UTF-8 bytes of the `device_cert` field as
  sent. There is nothing to re-serialize, so implementations cannot
  disagree.

## Alternatives

- Require a relay or discovery: contradicts the no-hosted-service scope.
- Define a canonical JSON form: more code in every SDK for no gain, since
  the receiver already has the exact bytes.

## Consequences

`PROTOCOL.md` §7 is updated. `a=` is additive. Neither change alters the
security guarantees in `ARCHITECTURE.md` §11.
