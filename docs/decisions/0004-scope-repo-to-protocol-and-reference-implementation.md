# 0004: Scope this repository to the Rule of Two protocol, its reference implementation, and thin client SDKs

## Context
The build kit this repo started from (`CLAUDE.md`, `PRODUCT.md`, `ARCHITECTURE.md`, `GATES.md`) describes building **MAUL**, a complete consumer/developer product and company: a Mac menu bar app, iOS/Android companion apps, accounts, billing, Teams, push notifications, relay hosting, a developer dashboard, app marketplaces, and a research paper — 16 levels, 70 gates — with the **Rule of Two** wire protocol as one piece inside that larger product.

The repository is named `Ro2-protocol` and lives under the `MAUL-Mesh-for-apps-using-local-compute` org, but as a standalone repo. The maintainer clarified (2026-12-20) that this specific repository should contain only what is open-sourced and usable by the public as a protocol: the wire spec, a reference implementation good enough to prove the protocol works end-to-end, and thin client SDKs that third parties (including a future, separate MAUL company repo) can build on. Everything that is specifically the for-profit MAUL product — consumer apps, companion apps, accounts/billing/Teams, hosted services, demo apps, and vendor-specific on-device AI integrations (Apple Foundation Models, Google ML Kit GenAI/Gemini Nano) — belongs in that separate, not-yet-created repo, not here.

This matches how other open wire protocols are usually split from the companies built on them (e.g. a protocol spec + reference client/server vs. a hosted product).

## Decision
Narrow this repo's scope to:
1. The protocol spec (`PROTOCOL.md` / `spec/`) — unchanged, already protocol-only.
2. The Rust reference implementation of the protocol itself (`core/maul-proto`, `maul-identity`, `maul-pass`, `maul-net`, `maul-router`, `maul-sim`, `maul-client`, `maul-hub`) plus a reference CLI (`cli/`) and a reference headless hub daemon (`hubd/`) — enough to prove two independent processes can speak Rule of Two correctly, with a pluggable local-model backend (llama.cpp by default) as the simplest concrete backend, not a curated consumer model catalog.
3. Thin client SDKs that only speak the wire protocol and do on-device discovery: Swift (`MAULClient`, no Foundation Models provider), Kotlin (core client, no Gemini Nano runtime), JS/TS, Python.
4. Protocol-level benchmarking (does the router/placement logic actually reduce cloud calls, measured against the reference implementation) — not a consumer demo app or marketing baselines.
5. Open-source repo hygiene (README, CONTRIBUTING, CODE_OF_CONDUCT, SECURITY, docs site for the protocol/SDKs) and a 1.0 release of the crates/packages themselves (crates.io, SwiftPM, Maven Central, npm, PyPI) — not app-store or Play-store releases, since there are no apps here.

Explicitly **out of scope** for this repo (moved conceptually to the future separate MAUL product repo):
- Mac menu bar hub **app** (SwiftUI UI, onboarding, Sparkle updates, notarization, consumer model-tier recommendations) — old Level 3.
- iOS/Android **companion apps** and the app-authorization hand-off UX built around them — old Level 5.
- The **TapOrder-lite demo app** — old Level 6's demo half (the benchmark *harness* stays, scoped down; see below).
- **Vendor-specific on-device AI providers**: Apple Foundation Models `LanguageModel`/`LanguageModelExecutor` provider and `Transcript` mapping, Google ML Kit GenAI Prompt API (Gemini Nano) runtime adapter, MLX-as-a-Mac-app-feature — old parts of Levels 4, 8, and §7–9 of `ARCHITECTURE.md`. A thin SDK just forwards bytes over Rule of Two; wrapping a specific vendor's on-device model API is a product-layer integration choice, not a protocol concern.
- **Services**: directory/accounts (Sign in with Apple/Google/passkey), push notification fan-out, billing, telemetry ingestion, and operating relay infrastructure — old Level 9. This repo documents the extension points (configurable relay map, pass-sync semantics) that such a service would need to respect; it does not build or host one.
- **Sharing UX**: invite links, guest-approval UI, sharing screens — old Level 10. The underlying guest-pass *type* and hub-side quota/isolation enforcement already live in Levels 1 and are kept; only the consumer-facing flow around them is cut.
- **Developer dashboard** and the **learned router v3** (which needs a live product generating opt-in telemetry to train against) — old parts of Level 11. The algorithmic router v2 (escalation) stays, since it's verifiable against the reference implementation and simulator alone.
- **Monetization**: Stripe, plans, Teams, SSO — old Level 13.
- **Accessibility/localization of app UI** — old G14.4; there is no UI in this repo to audit.
- **Research paper** — old Level 15. Revisit later if there's an appetite to publish on the protocol specifically; dropped for now since the original framing leaned on product benchmark baselines and YC positioning.

## Gate renumbering
`GATES.md` is rewritten with a new, protocol-scoped level/gate numbering. Level 0 (already `PASSED`/`PASS_WITH_NOTE`, gates G0.1–G0.4) is unchanged — it was already protocol-scoped. Everything from Level 1 onward is renumbered. Mapping from the old build-kit gate IDs to the new ones (`—` means dropped, not carried forward in this repo):

| Old ID | Old title | New ID | Notes |
| --- | --- | --- | --- |
| G0.1–G0.4 | Foundations | G0.1–G0.4 | Unchanged, already passed |
| G1.1–G1.7 | Core mesh | G1.1–G1.7 | Unchanged — this *is* the protocol core |
| G2.1 llama.cpp backend | | G2.1 | Unchanged — reference backend adapter |
| G2.2 CLI v1 | | G2.2 | Unchanged |
| G2.3 Pairing | | G2.3 | Unchanged |
| G2.4 Model catalog and choices | | G2.4 Reference model config | Reframed: one or two small open models for conformance/testing, not a consumer RAM-tiered catalog with recommendation UX |
| G2.5 Two-machine test | | G2.5 | Unchanged |
| G3.1–G3.6 Mac hub app | | — | Dropped (MAUL product) |
| G4.1 XCFramework and package | | G3.1 Swift package | Unchanged scope (packaging), renumbered |
| G4.2 Transcript mapping | | — | Dropped (Apple Foundation Models vendor integration) |
| G4.3 Foundation Models provider | | — | Dropped (vendor integration) |
| G4.4 MAULClient for older OS | | folded into G3.1 | `MAULClient` is now the *only* Swift SDK target, so this isn't a separate gate |
| G4.5 Discovery and permissions | | G3.3 Discovery parity | Renumbered, kept — this is genuinely protocol/SDK-level |
| G4.6 Real-device end to end | | — | Dropped as a separate product gate; discovery/transport device checks live in G3.3's accept criteria instead |
| G5.1–G5.3 Companion app | | — | Dropped (MAUL product) |
| G6.1 TapOrder-lite | | — | Dropped (demo app) |
| G6.2 Benchmark harness | | G6.1 Benchmark harness | Reframed to protocol/reference-impl scope (configs: `cloud_fallback`, `hub_only`, `rule_of_two`; no TapOrder-lite dataset) |
| G6.3 Benchmark on real hardware | | G6.2 | Renumbered |
| G7.1 Docs and site | | G5.1 Protocol docs and site | Renumbered, scoped to protocol/SDK docs (no consumer marketing sections) |
| G7.2 Repo polish | | G5.2 | Renumbered, unchanged |
| G7.3 Demo video and launch drafts | | — | Dropped (marketing) |
| G7.4 Public launch | | G5.3 Public repository launch | Renumbered, reframed to "make this repo public + tag v0.x," not TestFlight/posting |
| G8.1 Android core and SDK skeleton | | G3.2 Kotlin core library | Renumbered, scoped to thin client only |
| G8.2 Gemini Nano runtime | | — | Dropped (vendor integration) |
| G8.3 Android discovery and router parity | | folded into G3.3 | Combined with iOS discovery parity into one cross-platform gate |
| G8.4 Android companion app | | — | Dropped (MAUL product) |
| G8.5 Play release | | — | Dropped |
| G9.1–G9.4 Services | | — | Dropped (MAUL product/infra) |
| G10.1–G10.3 Sharing | | — | Dropped (MAUL product UX; guest pass semantics already covered by G1.3/G1.7) |
| G11.1 JS/TS client | | G3.4 | Renumbered, unchanged |
| G11.2 Python client | | G3.5 | Renumbered, unchanged |
| G11.3 MCP and IDE recipes | | G3.6 | Renumbered, unchanged |
| G11.4 Developer dashboard | | — | Dropped (MAUL product web app) |
| G11.5 Escalation router v2 | | G4.4 Router v2 | Renumbered, unchanged — pure algorithmic improvement, testable in `maul-sim` |
| G11.6 Telemetry and learned router v3 | | — | Dropped — needs opt-in telemetry from a live product this repo doesn't build |
| G12.1 Headless hub daemon | | G4.1 | Renumbered, unchanged |
| G12.2 GPU backends | | G4.2 | Renumbered, unchanged |
| G12.3 Multi-hub scheduling | | G4.3 | Renumbered, unchanged |
| G13.1–G13.3 Monetization | | — | Dropped (MAUL product) |
| G14.1 Security review | | G7.1 | Renumbered, scoped to core/SDKs |
| G14.2 Reliability | | G7.2 | Renumbered, scoped to core/sim |
| G14.3 Performance | | G7.3 | Renumbered, scoped to core/SDK overhead |
| G14.4 Accessibility and localization | | — | Dropped — no UI in this repo |
| G14.5 Store submissions and 1.0 | | G7.4 Package releases | Renumbered, reframed to crates.io/SwiftPM/Maven/npm/PyPI, not app/Play Store |
| G15.1–G15.3 Research paper | | — | Dropped for now |

(The exact final numbering for the hardening level and the dependency map live in `GATES.md` itself, which is the source of truth going forward — this table is for traceability back to the original build kit, not a second copy to keep in sync.)

## What happens to already-completed work
- G0.1–G0.4 evidence (`docs/progress/G0.1.md`–`G0.4.md`) stands as-is; nothing in Level 0 changes.
- G0.3's research touched some now-out-of-scope vendor topics (Foundation Models, ML Kit GenAI, MLX Swift LM, Mac notarization/Sparkle, Mac App Store sandboxing). That research is harmless and stays as a historical record (`docs/research/seed-facts-2026-12-20.md`, and the pre-rewrite version of `verified-facts.md` is preserved in git history), but `docs/research/verified-facts.md` is trimmed going forward to only the topics this repo's scope still depends on (iroh, biscuit-auth, llama.cpp tool-calling/JSON-schema flags, iOS local network permission rules for SDK discovery). ADRs 0002 and 0003 (ML Kit minimum API level, Android agent framework choice) are left in place as historical record but are no longer load-bearing for this repo's gates.
- `PRODUCT.md` is removed from this repository (it is entirely a description of the MAUL company's product, personas, and business model — nothing in it is normative for the protocol). Protocol-motivating context that's still needed (why passes exist, why app passes are scoped per bundle ID, etc.) already lives in `ARCHITECTURE.md` and `PROTOCOL.md`, which are kept and trimmed to remove the product-only internals instead (the Mac app, companion app, services, and vendor-provider sections).
- `HUMAN_TASKS.md` is trimmed to remove asks that only make sense for the product (Apple Developer Program/notarization, Stripe, Play Console, APNs/Firebase, cloud hosting for services) and keeps the ones still relevant to an open protocol repo (hardware for conformance/benchmark device gates, GitHub org/domain/trademark checks for publishing an open-source project, crates.io/package-registry accounts for the 1.0 release gate).

## Alternatives considered
- **Keep everything, mark out-of-scope gates instead of deleting them** (the "keep as reference" option the maintainer was offered): rejected by the maintainer in favor of an actual strip, to keep this repo's `STATUS.md`/`GATES.md` honestly reflect only what this repo will ever build, rather than carrying 46 gates of a different project's backlog forever.
- **Split into a true multi-repo monorepo-of-repos now** (e.g. a `maul-product` sibling repo with its own `CLAUDE.md`/`GATES.md` today): not done in this session — out of scope for this change, which only had write access to `Ro2-protocol`. The maintainer can stand up the product repo separately whenever that work starts; this ADR's "dropped" list is exactly the backlog it would start from.

## Consequences
- `GATES.md`, `STATUS.md`, `ARCHITECTURE.md`, `HUMAN_TASKS.md`, `CLAUDE.md`, and `README.md` are all rewritten in the same change as this ADR to reflect the narrowed scope (see their diffs in this commit).
- `PRODUCT.md` is deleted from the repository (recoverable from git history / this PR's diff if the product repo wants to reuse it as a starting point).
- Future sessions resuming from `STATUS.md` will see a much shorter, fully protocol-scoped gate list starting at G1.1.
