# UniFFI for Swift (G3.1), checked 2026-12-23

Sources: `cargo info uniffi@0.33.0`, docs.rs/uniffi, and the UniFFI user
guide (proc-macro, `swift/uniffi-bindgen-swift`, `swift/xcode`,
`swift/overview`).

- Version 0.33.0, MPL-2.0. Features include `cli` and `tokio`.
- Proc-macro setup: `uniffi::setup_scaffolding!();`, `#[uniffi::export]`,
  derives `uniffi::{Record, Enum, Error, Object}`.
- Bindings come from a small in-crate binary calling
  `uniffi::uniffi_bindgen_swift()`, run against the built library with
  `--swift-sources`, `--headers`, `--modulemap` and `--xcframework`.
- Swift 6 support is partial: generated async code is not `Sendable`
  (uniffi-rs issue 2448). The Swift wrapper must isolate it.

Still to check before relying on them: foreign-trait and async export
syntax, and the `xcodebuild -create-xcframework` steps.
