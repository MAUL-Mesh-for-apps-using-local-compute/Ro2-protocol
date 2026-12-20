# 0002: Correct the Kotlin SDK minimum Android version to API 26

## Context
`ARCHITECTURE.md` §2's component table listed the Kotlin SDK's minimum platform as "Android 12+ `[verify ML Kit min]`" (API 31). Gate G0.3 re-checked this against Google's current ML Kit GenAI Prompt API documentation.

## Decision
The ML Kit GenAI Prompt API's documented prerequisite is Android API level **26** (Android 8.0), not API 31 (Android 12). `ARCHITECTURE.md` §2 is corrected to "Android 8.0+ (API 26+, the ML Kit GenAI Prompt API's minimum)". See `docs/research/verified-facts.md` → "ML Kit GenAI Prompt API" / "ML Kit min" rows for sources.

This does not change which devices actually *run* Gemini Nano (that's still Pixel 9+, Galaxy S25+ and similar — a hardware/model-availability gate, not an SDK-level one). It changes the floor below which the Kotlin SDK itself cannot build against the Prompt API at all, and therefore the floor for MAUL's hub-only (no on-device) code paths on Android.

## Alternatives considered
- Leave the component table's placeholder "Android 12+" uncorrected until G8.1: rejected — `CLAUDE.md` says every `[verify]` must be resolved at G0.3, and the gap (API 26 vs. 31) is large enough to affect `minSdk` decisions made well before G8.1.

## Consequences
- `android/sdk`'s `build.gradle.kts` (created at G8.1) should set `minSdk = 26` for the parts of the library that merely depend on the Prompt API artifact being present, while any Gemini-Nano-specific on-device path still needs its own runtime availability check (per `ARCHITECTURE.md` §9's `BUSY`/quota handling) regardless of API level.
