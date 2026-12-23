#!/usr/bin/env bash
# Runs the unit tests against a real hub in echo mode, then builds the sample
# app. Run scripts/build-android.sh first. Needs Gradle and the Android SDK.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build -q -p maul
home=$(mktemp -d)
target/debug/maul --home "$home" init >/dev/null
target/debug/maul --home "$home" hub start --yes --name "Kotlin test hub" >"$home/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true; rm -rf "$home"' EXIT
for _ in $(seq 100); do
  [ -s "$home/pairing-link" ] && break
  sleep 0.1
done
MAUL_TEST_LINK="$(cat "$home/pairing-link")" \
  gradle --no-daemon -p android/sdk :maul:testDebugUnitTest :sample:assembleDebug
