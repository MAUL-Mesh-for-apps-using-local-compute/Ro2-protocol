#!/bin/sh
# Point git at the repo's tracked hooks (run once after cloning).
set -e
cd "$(dirname "$0")/.."
git config core.hooksPath .githooks
chmod +x .githooks/pre-commit
echo "Installed .githooks/pre-commit as the git hooks path."
