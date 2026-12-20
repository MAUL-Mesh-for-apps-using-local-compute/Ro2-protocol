# MAUL build status

Statuses: `TODO`, `IN_PROGRESS`, `PASSED`, `PASS_WITH_NOTE`, `BLOCKED`, `WAITING_HUMAN`. The agent updates this file at every gate change (see `CLAUDE.md`).

| Gate | Title | Type | Status | Updated | Notes |
| --- | --- | --- | --- | --- | --- |
| G0.1 | Repository and tooling | AUTO | PASSED | 2026-12-20 | Linux note closed by G0.2's CI run |
| G0.2 | CI | AUTO | PASSED | 2026-12-20 | PR #1, run 50597006917, all 5 checks green |
| G0.3 | Research verification | AUTO | PASS_WITH_NOTE | 2026-12-20 | biscuit-auth exact version and Mac App Store sandbox policy unresolved by design, see docs/progress/G0.3.md |
| G0.4 | Protocol spec and schemas | AUTO | PASSED | 2026-12-20 | 34/34 conformance vectors pass, see docs/progress/G0.4.md |
| G1.1 | Framing and messages | AUTO | TODO | | |
| G1.2 | Identity | AUTO | TODO | | |
| G1.3 | Passes and revocation | AUTO, hard | TODO | | |
| G1.4 | Transport | AUTO | TODO | | |
| G1.5 | Simulated mesh | AUTO | TODO | | |
| G1.6 | Router v1 | AUTO, hard | TODO | | |
| G1.7 | Client and hub modes | AUTO | TODO | | |
| G2.1 | llama.cpp backend | AUTO | TODO | | |
| G2.2 | CLI v1 | AUTO | TODO | | |
| G2.3 | Pairing | AUTO | TODO | | |
| G2.4 | Model catalog and choices | AUTO | TODO | | |
| G2.5 | Two-machine test | DEVICE | TODO | | |
| G3.1 | Mac app shell | AUTO | TODO | | |
| G3.2 | Onboarding F1 | AUTO + DEVICE | TODO | | |
| G3.3 | Backend and model management | AUTO | TODO | | |
| G3.4 | Devices, usage and pause | AUTO | TODO | | |
| G3.5 | Local OpenAI endpoint | AUTO | TODO | | |
| G3.6 | Signing, notarization, updates | HUMAN | TODO | | |
| G4.1 | XCFramework and package | AUTO | TODO | | |
| G4.2 | Transcript mapping | AUTO, hard | TODO | | |
| G4.3 | Foundation Models provider | AUTO | TODO | | |
| G4.4 | MAULClient for older OS | AUTO | TODO | | |
| G4.5 | Discovery and permissions | AUTO + DEVICE | TODO | | |
| G4.6 | Real-device end to end | DEVICE | TODO | | |
| G5.1 | Companion app core (iOS) | AUTO | TODO | | |
| G5.2 | App authorization hand-off | AUTO, hard | TODO | | |
| G5.3 | Developer UI components | AUTO | TODO | | |
| G6.1 | TapOrder-lite demo | AUTO | TODO | | |
| G6.2 | Benchmark harness | AUTO | TODO | | |
| G6.3 | Benchmark on real hardware | DEVICE | TODO | | |
| G7.1 | Docs and site | AUTO | TODO | | |
| G7.2 | Repo polish | AUTO | TODO | | |
| G7.3 | Demo video and launch drafts | AUTO | TODO | | |
| G7.4 | Public launch | HUMAN | TODO | | |
| G8.1 | Android core and SDK skeleton | AUTO | TODO | | |
| G8.2 | Gemini Nano runtime | AUTO + DEVICE | TODO | | |
| G8.3 | Android discovery and router parity | AUTO | TODO | | |
| G8.4 | Android companion app | AUTO + DEVICE | TODO | | |
| G8.5 | Play release | HUMAN | TODO | | |
| G9.1 | Directory service | AUTO | TODO | | |
| G9.2 | Push notifications | AUTO + HUMAN | TODO | | |
| G9.3 | Relays | AUTO + HUMAN | TODO | | |
| G9.4 | Infra, environments, backups | AUTO + HUMAN | TODO | | |
| G10.1 | Invites and guest passes | AUTO | TODO | | |
| G10.2 | Guest isolation on the hub | AUTO, hard | TODO | | |
| G10.3 | Sharing UI on all platforms | AUTO + DEVICE | TODO | | |
| G11.1 | JS/TS client | AUTO | TODO | | |
| G11.2 | Python client | AUTO | TODO | | |
| G11.3 | MCP and IDE recipes | AUTO | TODO | | |
| G11.4 | Developer dashboard | AUTO | TODO | | |
| G11.5 | Escalation router v2 | AUTO | TODO | | |
| G11.6 | Telemetry and learned router v3 | AUTO | TODO | | |
| G12.1 | Headless hub daemon | AUTO | TODO | | |
| G12.2 | GPU backends | AUTO + DEVICE | TODO | | |
| G12.3 | Multi-hub scheduling | AUTO | TODO | | |
| G13.1 | Plans and entitlements | AUTO + HUMAN | TODO | | |
| G13.2 | In-app purchase compliance | HUMAN + AUTO | TODO | | |
| G13.3 | Teams | AUTO | TODO | | |
| G14.1 | Security review | AUTO + HUMAN | TODO | | |
| G14.2 | Reliability | AUTO | TODO | | |
| G14.3 | Performance | AUTO + DEVICE | TODO | | |
| G14.4 | Accessibility and localization | AUTO | TODO | | |
| G14.5 | Store submissions and 1.0 | HUMAN | TODO | | |
| G15.1 | Paper experiments | AUTO + DEVICE | TODO | | |
| G15.2 | Paper draft | AUTO | TODO | | |
| G15.3 | Paper submission | HUMAN | TODO | | |

## Session log
<!-- The agent appends: date · gates passed · gates blocked · next human actions -->

**2026-12-20** — Gates passed: G0.1 (repository and tooling), G0.2 (CI), G0.3 (research verification, PASS_WITH_NOTE), G0.4 (protocol spec and schemas). All of Level 0 is complete; next up is Level 1 (G1.1 `maul-proto` framing and messages). No gates blocked. Nothing needs the maintainer yet — see `HUMAN_TASKS.md`, still empty under "Waiting now". Two open research notes from G0.3 to revisit when they start mattering: `biscuit-auth`'s exact crates.io patch version (pin it for real at G1.3), and Apple's current Mac App Store sandboxing policy for a bundled `llama-server` child process (resolve before attempting the Mac App Store distribution path mentioned in `ARCHITECTURE.md` §14).
