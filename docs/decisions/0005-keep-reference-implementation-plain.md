# 0005: Keep the reference implementation deliberately plain, so it doesn't cannibalize MAUL's paid tier

## Context
`docs/decisions/0004-scope-repo-to-protocol-and-reference-implementation.md` narrowed this repo to the protocol, a reference implementation, and thin SDKs, and moved the for-profit MAUL product to a separate, future repo (seeded locally at `.context/maul-product/` in the Conductor workspace this was built in — see that folder's `README.md`). That split only protects the business if the *content* of what ships here stays within bounds, not just the repo it lives in. This ADR records where that line is, so a future session extending the reference hub, CLI, or SDKs doesn't accidentally rebuild MAUL's paid convenience layer in the open-source repo by well-intentioned feature creep.

MAUL's business model (`.context/maul-product/PRODUCT.md` §7) is a standard open-core split:
- **Free, open source:** SDKs, hub, same-network and peer-to-peer use, community relay with fair-use limits.
- **Paid (Personal/Family/Teams/Developer cloud):** priority relay, unlimited devices with multi-device *sync*, history/insights, guest passes with a polished sharing UX, admin console, audit log, SSO, hosted fallback billing and analytics.

The paid tier is entirely about **convenience and reach you don't have to run yourself** (sync across devices without your own infra, reliable relay priority, a consumer-grade app, team administration) — never about withholding protocol capability. That is exactly what this repo should preserve: full protocol capability, zero consumer/operational convenience.

## Decision
When building anything in this repo (reference hub, CLI, SDKs, docs, examples), apply this test before adding a feature: **"does this make the protocol work correctly, or does it make running it effortless for a non-technical consumer?"** The first is always in scope here. The second belongs in the future MAUL product repo. Concretely, in this repo:

- **Reference model config (G2.4) stays a flat list for conformance/benchmark testing** — no RAM-based tier recommendations, no "pick the best model for your machine" UX, no curated consumer catalog with display names like "Fast/Balanced/Smart". That recommendation logic is a product feature (`ARCHITECTURE.full.md` §7's old "Model manager"), not a protocol concern.
- **The reference hub (`maul-hub`/`maul-hubd`) and CLI (`maul`) stay operator-facing tools, not a consumer app.** No onboarding flow, no "Set up in under 2 minutes" UX, no menu-bar app, no auto-update mechanism distributed to end users. A developer or self-hoster who's comfortable with a CLI is the audience; a non-technical consumer installing an app is the product's audience.
- **No multi-device sync beyond direct reachability.** `maul-pass` revocation pushes directly over Rule of Two to reachable hubs (§4 of `ARCHITECTURE.md`); this repo does not add a sync/relay *service* that fans updates out to currently-offline devices. That's the product's directory service.
- **No relay hosting.** The relay map is configurable (so self-hosters and the future product can point it anywhere), but this repo never operates relay infrastructure or bundles a "MAUL's relays" default. Running reliable, low-latency relays in multiple regions is exactly the kind of ongoing operational cost the paid tier funds.
- **No sharing/guest UX.** Guest pass *semantics* (scopes, rate limits, isolation) are core protocol (`G1.3`, `G1.7`) and stay. An "Invite someone" flow, approval notifications, and a one-tap revoke screen are product UX.
- **No account system, billing, or entitlement checks of any kind.** There is no "logged in" state in this repo at all — see `ARCHITECTURE.md` §4, "No account required."
- **Docs and examples demonstrate self-hosting, not consumer onboarding.** A quick start here should read "run `maul hub start`, here's a token, here's a curl command," not marketing copy about setup time or model recommendations.

This is not a restriction on protocol *capability* — anything that makes Rule of Two itself more correct, faster, more secure, or easier for a developer to integrate against is still fully in scope (that's the entire point of Levels 1–7 in `GATES.md`). It is specifically a restriction on consumer-facing polish and hosted-operations convenience, which is where the business model's value actually lives.

## Alternatives considered
- **Don't worry about it — a separate repo is enough isolation.** Rejected: a sufficiently polished, free, self-hostable reference hub with a nice model picker and auto-sync would still remove most consumers' reason to ever install the Mac app, even living in a different repo. The isolation needs to be in *scope of features*, not just *location of code*.
- **Make the reference implementation intentionally worse than it needs to be (e.g. artificially rate-limited) to force upgrades.** Rejected: that would violate `PRODUCT.md`'s own principle #4 ("private by construction... open source, so anyone can verify") and #6 ("honest numbers... never inflate") — crippling the open protocol to manufacture demand is dishonest and would undermine trust in the protocol itself, which is the opposite of what an open-core strategy needs. The reference implementation should be *fully capable and correct* — just not *polished for a non-technical consumer* or *backed by hosted infrastructure MAUL pays for*.

## Consequences
- Any future gate or feature request in this repo that starts to look like consumer onboarding, a model recommendation UX, multi-device sync, relay hosting, or billing should be redirected to `.context/maul-product/` instead of built here — flag it to the maintainer rather than assuming it's in scope.
- This reasoning is also saved outside git (in this session's persistent memory, project-scoped) so a brand-new session with no conversation history still has it before starting any new gate.
