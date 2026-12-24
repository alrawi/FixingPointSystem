#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Builds the web UI and puts it where go build embeds it into fps-controller.
#
#   controller/build-ui.sh              npm ci and npm run build in ui/, then copy
#   controller/build-ui.sh --from DIR   only copy DIR, a ui/dist built elsewhere
#
# Run go build of ./cmd/fps-controller afterwards. The first form needs Node.js
# 22.22 or later and npm; the second needs neither, for a build that has a Node
# stage of its own. Source maps are left out of the copy.
set -euo pipefail

controller=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
readonly controller
readonly dest=$controller/internal/webui/dist

die() {
  echo "build-ui.sh: $*" >&2
  exit 1
}

case $# in
  0)
    ui=$controller/../ui
    command -v npm >/dev/null 2>&1 || die "missing command npm"
    command -v node >/dev/null 2>&1 || die "missing command node"
    node -e 'const [a, b] = process.versions.node.split(".").map(Number);
      process.exit(a > 22 || (a === 22 && b >= 22) ? 0 : 1)' ||
      die "Node.js 22.22 or later is needed, found $(node --version)"
    (cd "$ui" && npm ci --include=dev && npm run build)
    from=$ui/dist
    ;;
  2)
    [[ $1 == --from ]] || die "usage: build-ui.sh [--from DIR]"
    from=$2
    ;;
  *) die "usage: build-ui.sh [--from DIR]" ;;
esac

[[ -f $from/index.html ]] || die "$from has no index.html"
# Remove an earlier build, and keep the tracked placeholder.
find "$dest" -mindepth 1 -maxdepth 1 ! -name .gitignore -exec rm -rf {} +
cp -R "$from"/. "$dest"/
find "$dest" -type f -name '*.map' -delete
echo "build-ui.sh: the UI is in ${dest#"$controller"/}; now build ./cmd/fps-controller"
