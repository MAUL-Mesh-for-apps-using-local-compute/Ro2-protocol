#!/usr/bin/env bash
# Builds the native libraries (arm64-v8a, x86_64) and Kotlin bindings into
# android/sdk. Needs the Android NDK (ANDROID_NDK_HOME) and cargo-ndk.
set -euo pipefail

cd "$(dirname "$0")/.."
main=android/sdk/maul/src/main
rustup target add aarch64-linux-android x86_64-linux-android
cargo ndk -t arm64-v8a -t x86_64 -P 26 -o "$main/jniLibs" build --release -p maul-ffi

# The bindings, and the host library the unit tests load.
cargo build -p maul-ffi
case "$(uname -s)" in
  Darwin) lib=libmaul_ffi.dylib ;;
  *) lib=libmaul_ffi.so ;;
esac
cargo run -q -p maul-ffi --features bindgen --bin uniffi-bindgen -- \
  generate "target/debug/$lib" --language kotlin --no-format --out-dir "$main/kotlin"
