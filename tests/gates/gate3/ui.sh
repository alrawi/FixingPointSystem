#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# UI stage of the Gate 3 suite: the Playwright suite of UI-07 against a real
# controller with fake agents.
#
#   tests/gates/gate3/ui.sh OUT_DIR
#
# The stage builds the UI, lists the tests of the commit with playwright --list,
# and runs them with the JSON reporter. It needs `make ui-deps`, the Chromium of
# Playwright (`npx playwright install --with-deps chromium-headless-shell`), and
# Go. The configuration of the suite sets retries 0. The files are in
# OUT_DIR/ui and gate3_report.py judges them. It exits with 0 when Playwright
# passed, 1 when a test failed, and 2 when the stage cannot run.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
readonly here root

die() {
  echo "ui.sh: $*" >&2
  exit 2
}

[[ $# -eq 1 ]] || die "usage: ui.sh OUT_DIR"
command -v npm >/dev/null 2>&1 || die "missing command npm"
rm -rf "$1/ui"
mkdir -p "$1/ui"
out=$(cd "$1/ui" && pwd)
readonly out
cd "$root/ui"
[[ -d node_modules ]] || die "ui/node_modules is missing, run make ui-deps"
export GOWORK=off

# The controller serves the UI, as in the release (CTL-57).
export FPS_E2E_SERVE=controller
"$root/controller/build-ui.sh" >"$out/build.log" 2>&1 || {
  cat "$out/build.log" >&2
  die "controller/build-ui.sh failed"
}
PLAYWRIGHT_JSON_OUTPUT_NAME="$out/list.json" \
  npx --no-install playwright test --config playwright.controller.config.ts --list --reporter=json >/dev/null ||
  die "playwright --list failed"
rc=0
PLAYWRIGHT_JSON_OUTPUT_NAME="$out/report.json" \
  npm run e2e:controller -- --reporter=list,json || rc=$?
[[ -s $out/report.json ]] || die "Playwright wrote no report"

commit=$(git -c safe.directory="$root" -C "$root" rev-parse --short HEAD 2>/dev/null || echo unknown)
ran_on=$(python3 -I "$here/ran_on.py")
python3 -I -c 'import json, sys
json.dump({"ran_on": json.loads(sys.argv[4]), "playwright_exit": int(sys.argv[1]), "commit": sys.argv[2]},
          open(sys.argv[3] + "/context.json", "w"), indent=2)' "$rc" "$commit" "$out" "$ran_on"
[[ $rc -eq 0 ]] || exit 1
