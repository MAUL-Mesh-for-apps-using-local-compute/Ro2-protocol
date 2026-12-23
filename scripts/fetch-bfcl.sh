#!/usr/bin/env bash
# Downloads the benchmark cases (BFCL v3, Apache-2.0) at a pinned revision.
# Nothing is committed to this repository.
set -euo pipefail

revision=61fc0608cfd831fcfbbaa676ebdfef0ed963eeda
base=https://huggingface.co/datasets/gorilla-llm/Berkeley-Function-Calling-Leaderboard/resolve/$revision
dir=${1:-$HOME/.cache/ro2-bench/bfcl}
mkdir -p "$dir/possible_answer"
for file in BFCL_v3_{simple,multiple,irrelevance}.json possible_answer/BFCL_v3_{simple,multiple}.json; do
  curl -fsSL -o "$dir/$file" "$base/$file"
done
(cd "$dir" && shasum -a 256 -c -) <<'SUMS'
975f51c51f688649fd190078efd87081241e0a326f9114a2ea3c1ca2440d8690  BFCL_v3_irrelevance.json
aef168155ebd74b7ac2401198b201343bc7d16d7a3d7e0d4e6d8ee82c6969b2a  BFCL_v3_multiple.json
fbc37b2ad252bf9af985582e0e07b456173fe627d957491472ea9cef5fb83158  BFCL_v3_simple.json
244e00ce9395df948bcafc7bee64e8f9c87ef70887587d83cae45b13699f3047  possible_answer/BFCL_v3_multiple.json
2911a2bc00df82c4f999ffa64fedb0164cb88e96212ffa5972087eb91fd496ee  possible_answer/BFCL_v3_simple.json
SUMS
