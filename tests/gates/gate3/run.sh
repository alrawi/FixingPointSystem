#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Gate 3 acceptance suite, the stages that need no reference host.
#
#   sudo tests/gates/gate3/run.sh FPS_CONTROLLER FPS_AGENT OUT_DIR [QCOW2]
#   tests/gates/gate3/run.sh --report OUT_DIR
#
# 1. multiagent.sh runs one configuration on three real agents through a real
#    controller and keeps the run report, the final counters of each agent, and
#    a capture of each.
# 2. images.sh converts the appliance image into raw, vhdx, vhd, and ova and
#    boots the qcow2 and each of the four under QEMU.
# 3. ui.sh runs the browser tests of the web UI.
# The t1 stage of the suite comes with QA-07.
#
# A stage that fails does not stop the others. gate3_report.py then reads the
# files of the selected stages and writes OUT_DIR/report.md and
# OUT_DIR/summary.json. The second form writes them again from the files of
# earlier stage runs, which is how the workflow combines its jobs.
#
# Exit codes are 0 when every check passes, 1 when a check fails, and 2 when the
# suite cannot run. A selected stage without files fails. No variable waives a
# check.
#   FPS_GATE3_STAGES  stages to run and to judge, default multiagent,images,ui
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
readonly here
stages=${FPS_GATE3_STAGES:-multiagent,images,ui}

die() {
  echo "run.sh: $*" >&2
  exit 2
}

report() {
  python3 -I "$here/gate3_report.py" --out-dir "$1" --stages "$stages"
}

if [[ ${1:-} == --report ]]; then
  [[ $# -eq 2 && -d $2 ]] || die "usage: run.sh --report OUT_DIR"
  rc=0
  report "$2" || rc=$?
  exit "$rc"
fi

[[ $# -ge 3 && $# -le 4 ]] || die "usage: run.sh FPS_CONTROLLER FPS_AGENT OUT_DIR [QCOW2]"
controller=$1 agent=$2 out=$3 image=${4:-}
for stage in ${stages//,/ }; do
  case $stage in
    multiagent) [[ $EUID -eq 0 ]] || die "the multiagent stage needs root for the namespace harness" ;;
    images | ui | t1) ;;
    *) die "unknown stage $stage" ;;
  esac
done
mkdir -p "$out"

cannot=""
for stage in ${stages//,/ }; do
  rc=0
  case $stage in
    multiagent) "$here/multiagent.sh" "$controller" "$agent" "$out" || rc=$? ;;
    images) "$here/images.sh" "$out" ${image:+"$image"} || rc=$? ;;
    ui) "$here/ui.sh" "$out" || rc=$? ;;
    t1) echo "run.sh: the suite has no t1 stage yet (QA-07)" >&2 ;;
  esac
  echo "run.sh: stage $stage exited with $rc" >&2
  [[ $rc -ne 2 ]] || cannot="$cannot $stage"
done

rc=0
report "$out" || rc=$?
[[ -z $cannot ]] || die "these stages could not run:$cannot"
exit "$rc"
