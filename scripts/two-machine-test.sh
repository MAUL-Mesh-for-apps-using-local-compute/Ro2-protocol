#!/usr/bin/env bash
# G2.5: hub on one machine, client on another.
#
#   scripts/two-machine-test.sh hub [relay-url]     on machine A
#   scripts/two-machine-test.sh client '<link>'     on machine B
#
# With a relay URL the hub turns direct paths off, so everything is relayed.
# Both use a fresh temporary identity and the echo backend.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
if [ -x "$here/maul" ]; then
  # Downloaded with the binaries: nothing to build.
  binary=$here/maul
  commit=$(cat "$here/COMMIT")
else
  cd "$here/.."
  cargo build -q -p maul
  binary=$PWD/target/debug/maul
  commit=$(git rev-parse --short HEAD)
fi
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
maul=("$binary" --home "$home")
"${maul[@]}" init --name "two-machine $1" >/dev/null

case "${1:-}" in
  hub)
    if [ -n "${2:-}" ]; then
      "${maul[@]}" hub start --relay "$2" --relay-only
    else
      "${maul[@]}" hub start
    fi
    ;;
  client)
    link=${2:?usage: two-machine-test.sh client '<link>'}
    "${maul[@]}" pair "$link"
    "${maul[@]}" devices
    reply=$("${maul[@]}" chat "two machines")
    echo "$reply"
    "${maul[@]}" conformance
    [ "$reply" = "echo: two machines" ]
    case "$link" in *"&r="*) route=relay ;; *) route=direct ;; esac
    echo "RESULT: PASS ($route) $(uname -sm), commit $commit, $(date -u +%F)"
    ;;
  *)
    echo "usage: two-machine-test.sh hub [relay-url] | client '<link>'" >&2
    exit 2
    ;;
esac
