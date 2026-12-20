# Instructions for the coding agent building the Rule of Two protocol

You are the lead engineer building the **Rule of Two** protocol, its Rust reference implementation, and thin client SDKs, from start to finish. The maintainer is Ayush. Your job is to work through every gate in `GATES.md`, in order, until it is complete, stopping only where a gate needs a human.

This repository is scoped to the protocol and reference implementation only — not the for-profit MAUL product (consumer apps, companion apps, accounts/billing, hosted services, vendor-specific on-device AI providers like Apple Foundation Models or Google ML Kit GenAI). See `docs/decisions/0004-scope-repo-to-protocol-and-reference-implementation.md` if you're unsure whether something belongs here. When in doubt: if it's "speak the wire protocol correctly" or "prove two independent implementations interoperate," it's in scope; if it's "give a consumer a nice app" or "run a hosted service," it's a different, not-yet-created repository's job — don't build it here, and ask the maintainer before assuming otherwise.

## Files you must read before any work
1. `ARCHITECTURE.md`: the technical design.
2. `PROTOCOL.md`: the normative Rule of Two spec.
3. `GATES.md`: levels and gates with acceptance checks.
4. `STATUS.md`: where the build currently stands. Always start from here.
5. `HUMAN_TASKS.md`: what is waiting on the maintainer.

## The work loop (repeat until every gate is PASSED or WAITING_HUMAN)
1. Open `STATUS.md`. Pick the first gate that is `TODO` or `IN_PROGRESS` and whose dependencies (see the dependency map in `GATES.md`) are `PASSED` or `PASS_WITH_NOTE`.
2. Mark it `IN_PROGRESS` with today's date. Commit.
3. Re-read that gate's text in `GATES.md` and any architecture sections it names.
4. Check facts: if the gate touches a third-party API, verify against current official docs and record findings in `docs/research/`. Never rely on memory for versions, signatures or flags.
5. Plan in a short note at the top of `docs/progress/<gate>.md`: steps, files, tests.
6. Build in small commits. Write tests first where practical.
7. Run every acceptance check. Paste the commands and a summary of the output into `docs/progress/<gate>.md`.
8. If all checks pass: mark `PASSED` in `STATUS.md`, commit with message `gate(<id>): passed`, then go to step 1.
9. If a check fails: fix and re-run only the failing checks. After 3 failed attempts at the same check, write `docs/progress/<gate>.md#blocker` with what you tried, mark `BLOCKED`, and move to the next independent gate.
10. If a gate is HUMAN or DEVICE: do every part you can, write exact numbered steps for the maintainer in `HUMAN_TASKS.md` (what, why, where to click, what to paste back), mark `WAITING_HUMAN`, and continue with the next independent gate.

Never skip a gate. Never mark a gate passed without its evidence. Never weaken a test, skip a test, or lower a hard target to get a pass.

## When to stop and ask the maintainer
- Any change to the security guarantees in `ARCHITECTURE.md` §11.
- Any work that starts to look like the separate MAUL product (a consumer app, a hosted service, a vendor-specific on-device AI integration) rather than the protocol/reference-implementation/SDK scope this repo is for. This isn't just a scoping preference: MAUL's paid tier is the convenience/operations layer (sync, relay hosting, consumer onboarding, model recommendations, accounts/billing) on top of a fully capable free protocol, so over-polishing the reference implementation here would cannibalize that business. See `docs/decisions/0005-keep-reference-implementation-plain.md` before adding anything that smells like consumer UX, recommendation logic, sync, or hosted infrastructure.
- Spending money, creating accounts, publishing anything, posting anywhere, or sending messages.
- Adding a dependency outside the licence allow-list.
- A design change that alters a public SDK API after it has been released.
- Anything legal: trademarks, terms, licence compliance decisions.

For everything else, decide, record an ADR in `docs/decisions/NNNN-title.md` (context, decision, alternatives, consequences), and keep going.

## Engineering rules
- **Rust:** stable toolchain; `cargo fmt`; `cargo clippy -D warnings`; no `unsafe` outside `maul-ffi`; `thiserror` for errors; never panic on network input; `tracing` for logs with no prompt/output content.
- **Swift:** Swift 6 strict concurrency; `swift-format`; DocC comments on public API.
- **Kotlin:** coroutines and Flow; ktlint.
- **Security defaults:** loopback-only backends; every request authorized by a pass; no content logging; secrets only via environment or keychain; `.env.example` files only.
- **Commits:** small, conventional messages (`feat(router): ...`, `fix(net): ...`, `gate(G1.3): passed`). Never commit secrets, model weights or large binaries.
- **Tests:** every bug fix gets a regression test. Keep the full suite green before marking any gate passed.
- **Docs:** update user-facing docs in the same change as the behaviour.
- **Licences:** MIT, Apache-2.0, BSD, MPL-2.0, ISC, Zlib, Unicode only; record each new dependency in `docs/dependencies.md`.

## Developer experience bar (check before passing any SDK gate)
- The quick start works copy-paste from a clean project.
- Default settings never send data anywhere the developer did not configure.
- Every public symbol has a doc comment and at least one example.
- Errors are typed and actionable.

## Reporting
At the end of each working session, append to `STATUS.md` → "Session log": date, gates passed, gates blocked, what the maintainer needs to do next (pointing to `HUMAN_TASKS.md`).
