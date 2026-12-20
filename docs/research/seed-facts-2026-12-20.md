# Facts checked on 20 December 2026

The agent must re-verify these at gate G0.3; APIs and versions change.

| Topic | Finding | Source |
| --- | --- | --- |
| Foundation Models custom providers | `LanguageModel` (capabilities, `executorConfiguration`) and `LanguageModelExecutor` (`init(configuration:)`, optional `prewarm`, `respond(to:model:streamingInto:)`). Configuration must be `Hashable`; sessions cache one executor per configuration. Channel events: `.updateMetadata`, `.updateUsage`, `.appendText`, `.updateCustomSegment`, final `.metadataUpdate`. Errors via `LanguageModelError` (`contextSizeExceeded`, `rateLimited`, `unsupportedCapability`, `timeout`, and more). Availability shown as iOS/macOS/visionOS/watchOS 27. Apple also ships `MLXLanguageModel(modelID:)` and `PrivateCloudComputeLanguageModel()` (32K context). Tool-call streaming code was not shown on the page | [WWDC26 session 339](https://developer.apple.com/videos/play/wwdc2026/339/) |
| iOS 27 devices | iOS 27 supports iPhone 11 and newer; Apple Intelligence features need newer models | [AppleInsider](https://appleinsider.com/articles/26/06/08/ios-27-keeps-iphone-11-and-newer-compatibility) |
| macOS 27 Foundation Model | `fm` command line tool; on-device AFM 3 with 8,192-token context; PCC 32K context | [NYU Shanghai RITS summary](https://rits.shanghai.nyu.edu/ai/apple-foundation-models-macos-27/) |
| Apple model usage terms | Prohibits "exposing" the model in prohibited ways; "expose" is undefined | [Acceptable use requirements](https://developer.apple.com/apple-intelligence/acceptable-use-requirements-for-the-foundation-models-framework/) |
| PCC for developers | Apps under 2 million first-time downloads can use Apple's model on Private Cloud Compute | [WWDC26 ML guide](https://developer.apple.com/wwdc26/guides/machine-learning/) |
| ML Kit GenAI (Gemini Nano) | Devices with Gemini Nano 2–4 (Pixel 9+, Galaxy S25+, others). Foreground-only except embeddings; errors `BUSY`, `PER_APP_BATTERY_USE_QUOTA_EXCEEDED`, `BACKGROUND_USE_BLOCKED`. Function calling in Preview; structured output Experimental | [ML Kit GenAI overview](https://developers.google.com/ml-kit/genai) |
| iroh | 1.x released 2026; dial by key; official Swift, Kotlin, Python, JS bindings; mDNS and Bluetooth still Rust-only | [iroh 1.0](https://iroh.computer/blog/v1), [language support](https://iroh.computer/blog/iroh-language-support) |
| iroh relay self-hosting | Binary or `n0computer/iroh-relay` Docker image; TOML config; ports 80/443; Let's Encrypt; `/healthz` | [Self-hosted relays](https://docs.iroh.computer/iroh-services/relays/self-hosted) |
| Biscuit | Rust `biscuit-auth` crate is mature; a Swift implementation exists under eclipse-biscuit; MAUL keeps Biscuit in the Rust core and exposes it via UniFFI | [biscuit](https://github.com/eclipse-biscuit/biscuit) |
| LM Studio LM Link | iPhone app chats with models on your Mac, remote and end-to-end encrypted (June 2026); end-user app, not an SDK | [LM Studio blog](https://lmstudio.ai/blog/locally-lm-link) |
| Minions / OpenJarvis | Local-cloud collaboration; MinionS kept 97.9% of GPT-4o accuracy at 5.7x lower cost | [Hazy Research retrospective](https://hazyresearch.stanford.edu/blog/2026-05-15-minions-to-openjarvis-retrospective) |
| YC | Spring 2027 batch, on-time deadline 15 Feb 2027 8pm PT, decisions by 5 Mar | [YC apply](https://ycombinator.com/apply) |
