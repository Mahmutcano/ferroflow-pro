#!/usr/bin/env bash
# Build the AGPL community edition of Ferroflow from this (Pro) repository.
#
#   scripts/export-community.sh <output-dir> [--check]
#
# Removes everything Pro (src/pro, ui/src/pro, business docs, Pro screenshots), drops in the
# community stubs from editions/community, strips <!-- pro:start/end --> blocks from the README,
# and with --check builds the UI and server and runs the tests. The output has no git history.
set -euo pipefail

OUT="${1:?usage: scripts/export-community.sh <output-dir> [--check]}"
CHECK="${2:-}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

mkdir -p "$OUT"
# Keep the output's .git (if it is already a clone) but replace everything else.
find "$OUT" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +

tar -C "$ROOT" \
  --exclude=./.git --exclude=./target --exclude=./ui/node_modules --exclude=./ui/dist --exclude=./ui/tsconfig.tsbuildinfo --exclude=./target-community \
  --exclude=./editions --exclude=./scripts --exclude=./.github/workflows/community-export.yml --exclude=./STRATEGY.md --exclude=./LICENSE \
  --exclude=./src/pro --exclude=./ui/src/pro \
  --exclude=./docs/prompt-builder.png --exclude=./docs/ai-proposal.png --exclude=./docs/n8n-import.png \
  --exclude='*.db' --exclude='*.db-*' --exclude='*.key' --exclude=./.env \
  -cf - . | tar -C "$OUT" -xf -

cp -R "$ROOT/editions/community/." "$OUT/"

sed -i 's/^publish = false$/license = "AGPL-3.0-only"/' "$OUT/Cargo.toml"

python3 - "$OUT/README.md" <<'PY'
import re, sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
s = re.sub(r"<!-- pro:start -->.*?<!-- pro:end -->\n?", "", s, flags=re.S)
s = s.replace("<!-- community:license -->",
              "Ferroflow Community is licensed under the GNU Affero General Public License v3.0 — see [LICENSE](LICENSE).\n"
              "If you run a modified version as a network service, you must offer its source code to its users.")
open(p, "w", encoding="utf-8").write(s)
PY

# Nothing Pro may remain.
if grep -rIl --exclude-dir=node_modules -e "pro::builder" -e "builder::build" -e "n8n::import" -e "Ferroflow Pro:" "$OUT/src" "$OUT/ui/src" 2>/dev/null; then
  echo "error: Pro code found in the community export" >&2; exit 1
fi
test ! -e "$OUT/src/pro/builder.rs" && test ! -e "$OUT/ui/src/pro/Composer.tsx"

if [ "$CHECK" = "--check" ]; then
  (cd "$OUT/ui" && npm install --no-audit --no-fund --silent && npm run build --silent)
  (cd "$OUT" && cargo build --release --quiet && cargo test --quiet)
  # The built editor must not contain Pro UI.
  if grep -l "What should happen automatically" "$OUT"/ui/dist/assets/*.js >/dev/null 2>&1; then
    echo "error: Pro UI found in the community bundle" >&2; exit 1
  fi
  echo "community edition builds and tests pass"
fi
echo "community edition written to $OUT"
