#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Prints the names of the modules that a release and the appliance image hold, one
# on a line: every directory of modules/ with a manifest whose type is not left
# out. release.yml and image/build.sh both read this list.
#
#   tools/release/modules.sh [REPOSITORY]
set -euo pipefail

# The specification gives v1 no attack traffic (feature area 2), and it plans a
# registry of its own for strikes. The module stays in the repository.
readonly left_out="strike"

root=${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)}
count=0
for manifest in "$root"/modules/*/manifest.yaml; do
  [[ -f $manifest ]] || continue
  dir=$(dirname "$manifest")
  # _template is the start of a new module and not one itself.
  [[ $(basename "$dir") != _* ]] || continue
  type=$(sed -n 's/^type: *\([a-z_]*\).*$/\1/p' "$manifest" | head -n 1)
  [[ -n $type ]] || { echo "modules.sh: $manifest names no type" >&2; exit 1; }
  if [[ " $left_out " == *" $type "* ]]; then
    echo "modules.sh: $(basename "$dir") is left out, type $type" >&2
    continue
  fi
  basename "$dir"
  count=$((count + 1))
done
[[ $count -gt 0 ]] || { echo "modules.sh: no module found under $root/modules" >&2; exit 1; }
