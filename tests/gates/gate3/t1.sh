#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Stage t1 of the Gate 3 suite: the three rows of tier T1, measured by
# bench/qa06 with the AF_XDP backend.
#
#   tests/gates/gate3/t1.sh OUT_DIR --profile gate --client-if IF --server-if IF
#   tests/gates/gate3/t1.sh OUT_DIR --profile small
#     [--agent PATH]   default the static musl build of the checkout, as
#                      release.yml makes it:
#                      cargo build --release --locked --target x86_64-unknown-linux-musl -p fps-agent
#                      The gate profile refuses any other target (AGT-33).
#     [--no-report]    make the runs only; run.sh writes the report
#
# Run it from a clean checkout on the host, with fps-agent built from that
# commit. It needs root and calls `sudo -n` itself when it is not root. The
# gate profile runs on two ports that are joined outside the host. The small
# profile runs on a veth pair that bench/qa06 builds and deletes. The stage
# changes nothing on the host that bench/qa06 does not change and restore.
#
# It is usable under nohup: at its end it writes OUT_DIR/t1.done with the exit
# code. It never overwrites the files of an earlier run.
#
# Exit codes are 0 when every check passes, 1 when a check fails, and 2 when the
# stage cannot run.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
readonly here

die() {
  echo "t1.sh: $*" >&2
  exit 2
}

usage="usage: t1.sh OUT_DIR --profile gate|small [--client-if IF --server-if IF] [--agent PATH] [--no-report]"
[[ $# -ge 1 && $1 != -* ]] || die "$usage"
if [[ $EUID -ne 0 ]]; then
  exec sudo -n "${BASH_SOURCE[0]}" "$@"
fi
out=$1
shift
report=1
args=()
while [[ $# -gt 0 ]]; do
  case $1 in
    --no-report) report=0 ;;
    --profile | --client-if | --server-if | --agent)
      [[ $# -ge 2 ]] || die "$usage"
      args+=("$1" "$2")
      shift
      ;;
    *) die "$usage" ;;
  esac
  shift
done

mkdir -p "$out"
[[ ! -e $out/t1.done && ! -e $out/t1 ]] || die "$out holds an earlier t1 run, give a new directory"
# shellcheck disable=SC2317,SC2329 # the trap below calls it
done_marker() {
  local rc=$?
  echo "$rc" >"$out/t1.done"
}
trap done_marker EXIT

rc=0
python3 -I "$here/t1_run.py" run "$out" "${args[@]}" || rc=2
# Without the files of a stage there is nothing to report.
[[ -d $out/t1 ]] || exit 2
if [[ $report -eq 1 ]]; then
  judged=0
  python3 -I "$here/gate3_report.py" --out-dir "$out" --stages t1 || judged=$?
  [[ $rc -ne 0 ]] || rc=$judged
fi
exit "$rc"
