#!/usr/bin/env bash
# Builds apple/sdk/Frameworks/MaulCore.xcframework and the generated Swift
# bindings. With --host-only, builds just this Mac's architecture (quicker).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
sdk=apple/sdk
work=target/xcframework
lib=libmaul_ffi.a

if [ "${1:-}" = "--host-only" ]; then
  targets=("$(rustc -vV | sed -n 's/^host: //p')")
else
  targets=(aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios)
fi

export IPHONEOS_DEPLOYMENT_TARGET=17.0 MACOSX_DEPLOYMENT_TARGET=14.0
for target in "${targets[@]}"; do
  rustup target add "$target"
  cargo build --release -p maul-ffi --target "$target"
done

rm -rf "$work" "$sdk/Frameworks/MaulCore.xcframework"
mkdir -p "$work/headers" "$sdk/Sources/MAULCore"
first="target/${targets[0]}/release/$lib"
bindgen() { cargo run -q -p maul-ffi --features bindgen --bin uniffi-bindgen-swift -- "$first" "$@"; }
bindgen "$sdk/Sources/MAULCore" --swift-sources
bindgen "$work/headers" --headers
bindgen "$work/headers" --modulemap --module-name maul_ffiFFI --modulemap-filename module.modulemap

# One static library per platform, universal where it has two architectures.
args=()
add() {
  local name=$1 inputs=() target
  shift
  for target in "$@"; do
    case " ${targets[*]} " in *" $target "*) inputs+=("target/$target/release/$lib") ;; esac
  done
  [ ${#inputs[@]} -gt 0 ] || return 0
  mkdir -p "$work/$name"
  lipo -create "${inputs[@]}" -output "$work/$name/$lib"
  args+=(-library "$work/$name/$lib" -headers "$work/headers")
}
add macos aarch64-apple-darwin x86_64-apple-darwin
add ios aarch64-apple-ios
add ios-simulator aarch64-apple-ios-sim x86_64-apple-ios

xcodebuild -create-xcframework "${args[@]}" -output "$sdk/Frameworks/MaulCore.xcframework"
