#!/usr/bin/env bash
# Builds the native library and generated bindings into python/maul.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build -q -p maul-ffi
case "$(uname -s)" in
  Darwin) lib=libmaul_ffi.dylib ;;
  *) lib=libmaul_ffi.so ;;
esac
cargo run -q -p maul-ffi --features bindgen --bin uniffi-bindgen -- \
  generate "target/debug/$lib" --language python --no-format --out-dir python/maul
cp "target/debug/$lib" python/maul/
