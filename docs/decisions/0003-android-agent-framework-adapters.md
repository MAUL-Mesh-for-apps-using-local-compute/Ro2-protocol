# 0003: Drop LangChain4j, keep Koog and add Google's ADK as Android adapter targets

## Context
`ARCHITECTURE.md` §9 listed "optional adapters for LangChain4j and Koog `[verify current Android agent frameworks]`" as a placeholder. Gate G0.3 researched the current (as of 2026-12-20) state of on-device/Android agent frameworks in the Kotlin ecosystem.

## Decision
- **Koog** (JetBrains) reached 1.0 in May 2026 with a stable core API and on-device Android support (running LiteRT models locally); keep it as an adapter target.
- **Google's ADK for Android 0.1.0** (announced 21 May 2026) specifically targets on-device agents and wraps ML Kit GenAI/AICore for Gemini Nano — a more direct fit for MAUL's Kotlin SDK than Koog's. Added as a second adapter target.
- **LangChain4j** is dropped from this line: no evidence found of a dedicated Android or on-device story; it reads as JVM/server-focused in current sources.

`ARCHITECTURE.md` §9 updated accordingly. Full sourcing in `docs/research/verified-facts.md` → "Current Android on-device agent frameworks".

## Alternatives considered
- Keep LangChain4j in the list on the assumption it will eventually add Android support: rejected — speculative, and the gate's job is to record current state, not a roadmap bet. If LangChain4j ships an Android story before gate G11.x, add it back then with its own sourced research entry.

## Consequences
- G8.1/G11.x integration recipes and docs should reference Koog 1.0 and Google's ADK for Android 0.1.0, not LangChain4j, when demonstrating MAUL from an agent framework on Android.
- Both named frameworks are young (Koog 1.0 is ~7 months old at the time of this check, ADK for Android is a 0.1.0 pre-1.0 release) — re-verify their API stability immediately before building against them at G8.1, not from this note.
