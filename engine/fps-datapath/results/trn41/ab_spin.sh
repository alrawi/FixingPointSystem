#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# TRN-41 round 4, step 2: the spin default (64; 32 in the first version) against its parent, on the guest,
# in one session, with the steal sampler running and no agent flag on either arm.
#
#   ab_spin.sh pairs PARENT_AGENT HEAD_AGENT OUTDIR
#       three pairs of 120 s at 90,000, three pairs of 60 s at 100,000 and three
#       pairs of 60 s at 45,000, in the
#       order 90k pair 1, 100k pair 1, 45k pair 1, 90k pair 2, ... The arms
#       alternate: pairs 1 and 3 run the parent first, pair 2 the head first.
#       Every run has --max-extensions 0, so each is its stated length.
#   ab_spin.sh ladder WINNER_AGENT OUTDIR
#       at the winner, 3 runs of 60 s at each of 105,000, 110,000, 115,000 and
#       120,000 with --max-extensions 0
#
# A run that does not pass the runner's bar is noted in OUTDIR/failed-runs.txt
# and the session goes on (a fall is a result). The steal sampler runs until
# the script ends. Every run is one `bench/qa06/run.sh` call with --repeat 1 into its own
# directory OUTDIR/<name>, so the arms alternate. The script starts
# `steal.sh` for the whole session and stops it at the end. It passes no
# --agent-flag. It needs sudo (run.sh calls `sudo -n`) and nothing else on the
# host. Build the agents into ~/tgt-<name> on the guest disk, never /tmp.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/../../../.." && pwd)
readonly here repo

mode=${1:?usage: ab_spin.sh pairs PARENT HEAD OUTDIR | ladder AGENT OUTDIR}

run() { # name agent level seconds
  local name=$1 agent=$2 level=$3 seconds=$4
  "$repo/bench/qa06/run.sh" "$out/$name" --agent "$agent" --backends af_xdp \
    --benchmarks session_rate --levels "session_rate=$level" --steady "$seconds" \
    --repeat 1 --max-extensions 0 || echo "$name exit=$?" >>"$out/failed-runs.txt"
}

case $mode in
pairs)
  parent=${2:?parent agent} head=${3:?head agent} out=${4:?outdir}
  total=86400
  ;;
ladder)
  winner=${2:?winner agent} out=${3:?outdir}
  total=86400
  ;;
*)
  echo "usage: ab_spin.sh pairs PARENT HEAD OUTDIR | ladder AGENT OUTDIR" >&2
  exit 2
  ;;
esac

mkdir -p "$out"
"$here/steal.sh" "$out/steal.tsv" "$total" &
sampler=$!
trap 'kill "$sampler" 2>/dev/null || true' EXIT

if [[ $mode == pairs ]]; then
  for n in 1 2 3; do
    if ((n % 2 == 1)); then first=parent second=head a=$parent b=$head; else first=head second=parent a=$head b=$parent; fi
    run "p$n-90000-$first" "$a" 90000 120
    run "p$n-90000-$second" "$b" 90000 120
    run "p$n-100000-$first" "$a" 100000 60
    run "p$n-100000-$second" "$b" 100000 60
    run "p$n-45000-$first" "$a" 45000 60
    run "p$n-45000-$second" "$b" 45000 60
  done
else
  for level in 105000 110000 115000 120000; do
    for n in 1 2 3; do
      run "l$level-r$n" "$winner" "$level" 60
    done
  done
fi
