#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# A test on two machines through a real kernel firewall (QA-19). Network
# namespaces stand for the two computers and the firewall between them, which
# uses nftables. One controller runs each test over the agents of both, over a
# management network of their own, and fps starts it from a test file as a
# user writes one.
#
#   sudo tests/gates/split/run.sh CONTROLLER AGENT FPS OUT
#
#   FPS_SPLIT_PARTS  what runs, of "cases modules guide" (the default: all)
#   FPS_SPLIT_GUIDE  require makes it a failure that guide.sh cannot run here
#   FPS_NETNS        name prefix of the namespaces, qa19
#
# cases: the firewall open, one port dropped, everything dropped, the data
# dropped, the UDP answers dropped, address translation, both directions, a
# transparent firewall, no way back, and an agent forced to AF_XDP.
# modules: every scenario of the first party modules once, with the firewall
# open. scenarios.tsv lists those that need other params or fail.
# guide: the commands of docs/wiki/Two-Machines.md (guide.sh), where computer B
# is a container, and the cases that must not work (join.sh).
#
# Needs root, iproute2, nftables, curl, tar, and python3.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "${HERE}/../../.." && pwd)"

usage() {
  echo "usage: run.sh CONTROLLER AGENT FPS OUT" >&2
  exit 2
}
[[ $# -eq 4 ]] || usage
[[ "${EUID}" -eq 0 ]] || { echo "run.sh: this test needs root" >&2; exit 2; }
for program in "$1" "$2" "$3"; do
  [[ -x "${program}" ]] || { echo "run.sh: ${program} is not executable" >&2; exit 2; }
done
for command in ip nft curl tar python3; do
  command -v "${command}" >/dev/null || { echo "run.sh: missing command ${command}" >&2; exit 2; }
done
CONTROLLER="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
AGENT="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
FPS="$(cd "$(dirname "$3")" && pwd)/$(basename "$3")"
mkdir -p "$4"
OUT="$(cd "$4" && pwd)"
PARTS="${FPS_SPLIT_PARTS:-cases modules guide}"
# The tokens, the keys, and the database of the run go away on every exit.
WORK="$(mktemp -d)"
readonly HERE ROOT CONTROLLER AGENT FPS OUT PARTS WORK

# shellcheck source=tests/gates/split/lib.sh
. "${HERE}/lib.sh"
# shellcheck source=tests/gates/split/cases.sh
. "${HERE}/cases.sh"

if [[ " ${PARTS} " == *" cases "* || " ${PARTS} " == *" modules "* ]]; then
  trap cleanup EXIT
  net_up
  start_controller
  upload_modules
  start_agent a
  start_agent b
  [[ " ${PARTS} " != *" cases "* ]] || run_cases
  [[ " ${PARTS} " != *" modules "* ]] || run_modules
  cleanup
  trap - EXIT
fi

if [[ " ${PARTS} " == *" guide "* ]]; then
  "${HERE}/guide.sh" "${CONTROLLER}" "${AGENT}" "${FPS}" "${OUT}/guide"
fi
log "passed: ${PARTS}"
