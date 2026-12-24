# 0023: Guests, by plain command

## Context
The hub library limited guests, but nothing made one a guest. ADR 0005 keeps
the "invite someone" experience in the MAUL product and pass semantics here.

## Decision
- `maul hub invite <name>` leaves a file for the running hub and prints an
  ordinary pairing link. The rules of `PROTOCOL.md` §7 are unchanged: one use,
  five minutes, approval on the hub. The device gets a `guest` pass, so
  existing clients work as guests with no change.
- New optional pass fact `daily_requests`. Days are UTC.
- The hub reads limits from its record of the pass, looked up by the pass ID
  the owner signed. A pass without a record is refused.
- Usage is counts only and survives a restart.
- Access is rechecked every second during a reply.
- Guests wait in order for a turn. At most `--parallel` minus one run at once
  (at least one), so the owner waits behind few of them.
- The local API's token is kept across restarts, so configured tools keep
  working. It is as private as the hub's keys beside it (mode 0600).

## Alternatives
An invite that lasts for days: easier to send, but a leaked link stays usable
for longer. Guest tools: ARCHITECTURE §11 promises none; changing that is the
maintainer's decision.

## Consequences
No invite screens, notifications or history here; those are MAUL's.
A client holds one hub, so a guest who also runs a hub needs a second folder.
