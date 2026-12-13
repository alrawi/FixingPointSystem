#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# TRN-41 round 4, step 1: the steal time of the guest, once a second, for the
# 18 runs of 60 s at 100,000. `bench/qa06/run.sh` reports the steal of a whole
# run (one figure from /proc/stat before and after), which cannot say whether
# a second with a long event was a second with steal.
#
#   steal.sh OUTFILE SECONDS
#
# It reads only /proc/stat and /proc/uptime, needs no root, and changes
# nothing on the host. OUTFILE is a TSV with one row a second:
#   second        0, 1, 2, ... since the start of the script
#   uptime_us     /proc/uptime in microseconds, which on a guest that is not
#                 suspended is the clock of the first event times
#                 (CLOCK_MONOTONIC) to the 10 ms that uptime has
#   steal         the `steal` jiffies of the `cpu` line (all vCPUs, 1/100 s)
#   cpu_total     the sum of all fields of that line, in jiffies
#   steal0..N     the steal jiffies of each vCPU (the `cpuN` lines)
# The difference of two rows is the steal of that second.
set -euo pipefail

out=${1:?usage: steal.sh OUTFILE SECONDS}
seconds=${2:?usage: steal.sh OUTFILE SECONDS}
mkdir -p "$(dirname "$out")"

cpus=$(grep -c '^cpu[0-9]' /proc/stat)
{
  printf 'second\tuptime_us\tsteal\tcpu_total'
  for i in $(seq 0 $((cpus - 1))); do printf '\tsteal%s' "$i"; done
  printf '\n'
} >"$out"

for second in $(seq 0 "$seconds"); do
  read -r up _ </proc/uptime
  up_us=$(awk -v u="$up" 'BEGIN { printf "%d", u * 1000000 }')
  awk -v s="$second" -v up="$up_us" '
    /^cpu / { steal = $9; total = 0; for (i = 2; i <= NF; i++) total += $i }
    /^cpu[0-9]/ { per[n++] = $9 }
    END {
      printf "%s\t%s\t%s\t%s", s, up, steal, total
      for (i = 0; i < n; i++) printf "\t%s", per[i]
      printf "\n"
    }' /proc/stat >>"$out"
  sleep 1
done
