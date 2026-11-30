#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# TRN-41: the CPU time of every thread of a running fps-agent, once a second,
# and a perf profile of the same window when perf is installed. Start it a few
# seconds after the qa06 run starts its steady load; it waits for the agent.
#
#   threads.sh OUTDIR SECONDS [PROCESS_NAME]
#
# It reads only /proc and runs `perf record` on the one process, so it changes
# nothing on the host. Files in OUTDIR:
#   threads.tsv   second, tid, thread name, cpu_ns, runq_wait_ns, slices
#   perf.data and perf-by-thread.txt (only with perf installed, and only when
#   the script runs as the owner of the agent, which `bench/qa06/run.sh` starts
#   under sudo: run this script with sudo too, or `perf record` fails and
#   perf-by-thread.txt stays empty, as on 2026-11-29. perf-record.log says why.
#   TRN41_PERF=0 skips perf for a long run: 199 Hz with call graphs of 8 lanes
#   and 16 workers is large.)
# The thread names tell the parts apart: the lane threads (fps-dp0 to fps-dpN, or the
# name that DatapathConfig::name sets), the Tokio workers, fps-dp-hub, and the
# memory guard monitor. The difference of cpu_ns between two seconds is the
# CPU of that thread in that second; runq_wait_ns is the time that it waited
# for a CPU (CPU steal on a guest is in /proc/stat and is not in this file).
set -euo pipefail

out=${1:?usage: threads.sh OUTDIR SECONDS [PROCESS_NAME]}
seconds=${2:?usage: threads.sh OUTDIR SECONDS [PROCESS_NAME]}
name=${3:-fps-agent}
mkdir -p "$out"

pid=""
for _ in $(seq 1 120); do
  pid=$(pgrep -n -x "$name" || true)
  [[ -n $pid ]] && break
  sleep 1
done
[[ -n $pid ]] || { echo "threads.sh: no process named $name" >&2; exit 1; }
echo "threads.sh: sampling pid $pid for $seconds s" >&2

perf_pid=""
if [[ ${TRN41_PERF:-1} == 1 ]] && command -v perf >/dev/null 2>&1; then
  perf record -F 199 -g -p "$pid" -o "$out/perf.data" -- sleep "$seconds" \
    >"$out/perf-record.log" 2>&1 &
  perf_pid=$!
fi

printf 'second\ttid\tname\tcpu_ns\trunq_wait_ns\tslices\n' >"$out/threads.tsv"
for second in $(seq 0 "$seconds"); do
  for task in /proc/"$pid"/task/*; do
    [[ -r $task/schedstat ]] || continue
    read -r cpu runq slices <"$task/schedstat" || continue
    tname=$(<"$task/comm") || continue
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$second" "${task##*/}" "$tname" "$cpu" "$runq" "$slices" \
      >>"$out/threads.tsv"
  done
  sleep 1
done

if [[ -n $perf_pid ]]; then
  wait "$perf_pid" || true
  perf report -i "$out/perf.data" --no-children --sort comm,dso,sym --stdio \
    >"$out/perf-by-thread.txt" 2>"$out/perf-report.log" || true
fi
