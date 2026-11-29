#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""TRN-41 round 2: the event of repeat 3 and the thread split of the guest run
of 2026-11-29 (second session), read from the committed files.

    python3 -I event.py guest-2026-11-29b [--run DIR --stem NAME --lo S --hi S --threads FILE]

Prints (1) the per second snapshots of repeat 3 around the event (sessions
started, established, completed and accepted, live sessions, failures),
(2) the `stack second` lines of the same run as per second changes, and
(3) the CPU and run queue wait of the thread groups from profile/threads.tsv.
The `stack second` lines are not one a second: the agent prints one only when
`now >= next_stack`, and `next_stack = now + 1 s` runs ahead of the 1 s tick,
so about a third of the seconds are missing. The profile covers 105 s of one
run, not 420 s, and not the run of repeat 3.
"""

import collections
import gzip
import json
import re
import sys
from pathlib import Path


def snapshots(path):
    rows = [json.loads(l) for l in gzip.open(path, "rt") if l.strip()]

    def read(r):
        d = {}
        for c in r["counters"]:
            lab = c["labels"]
            d[(c["metric"], lab.get("side", ""), lab.get("reason", ""))] = (
                int(c["count"]) if "count" in c else c.get("gauge")
            )
        return d

    prev = None
    for i, r in enumerate(rows):
        cur = read(r)
        if prev is not None:
            yield i, r["time"], cur, prev
        prev = cur


def event(run, stem, lo, hi):
    print("== snapshots of repeat 3 (one row a second; deltas of cumulative counters)")
    print("idx  time(UTC)       cl_started cl_estab cl_done srv_accept srv_done  cl_live srv_live  failures(client)")
    for i, t, cur, prev in snapshots(run / f"{stem}.jsonl.gz"):
        if not lo <= i <= hi:
            continue
        d = lambda m, s, k="": cur.get((m, s, k), 0) - prev.get((m, s, k), 0)
        fails = {
            k[2]: cur[k] - prev.get(k, 0)
            for k in cur
            if k[0] == "sessions.failed" and k[1] == "client" and k[2] and cur[k] - prev.get(k, 0)
        }
        print(
            f"{i:3d}  {t[11:23]}  {d('sessions.attempted','client'):9d} {d('sessions.established','client'):8d} "
            f"{d('sessions.succeeded','client'):7d} {d('sessions.attempted','server'):10d} "
            f"{d('sessions.succeeded','server'):8d}  {int(cur[('sessions.concurrent','client','')]):7d} "
            f"{int(cur[('sessions.concurrent','server','')]):8d}  {fails}"
        )


def stack_lines(path):
    rows = []
    for l in open(path):
        if "stack second" not in l:
            continue
        t = l.split("stack second", 1)[1].split()
        d = {"t": float(t[0])}
        for i in range(1, len(t) - 1, 2):
            try:
                d[t[i]] = int(t[i + 1])
            except ValueError:
                pass
        rows.append(d)
    return rows


def stack(run, stem, lo, hi):
    print("\n== `stack second` lines of repeat 3 (per second rates between printed lines; 8 lanes summed)")
    print("t    dt  lane_cpu lane_rq lock_wait slow  pass_max syn_rtx syn_drop resets  cl_live srv_live backlog acceptq waiters  rss_MiB")
    rows = stack_lines(run / f"{stem}.log")
    for a, b in zip(rows, rows[1:]):
        if not lo <= b["t"] <= hi:
            continue
        dt = b["t"] - a["t"]
        r = lambda k: (b[k] - a[k]) / dt
        print(
            f"{b['t']:4.0f} {dt:3.0f}  {r('lane_cpu_ns')/1e9:7.2f} {r('lane_runq_wait_ns')/1e9:6.2f} {r('lock_wait_ns')/1e9:9.2f} "
            f"{r('slow_passes'):4.0f} {b['pass_max_us']:8d} {r('syn_retransmits'):7.0f} {r('syn_dropped_backlog'):8.0f} "
            f"{r('resets_sent'):6.0f}  {b['client_live']:7d} {b['server_live']:8d} {b['server_backlog_pending']:7d} "
            f"{b['server_accept_queued']:6d} {b['server_accept_waiters']:7d}  {b['rss_kib']//1024:7d}"
        )
    secs = [x["t"] for x in rows]
    print(f"printed {len(rows)} lines for {secs[-1]:.0f} s")


def group(name):
    if re.match(r"fps-dp\d+$", name):
        return "lanes(8)"
    if name == "fps-dp-hub":
        return "hub"
    if name.startswith("fps-worker"):
        return "workers server(8)" if int(name.split("-")[-1]) % 256 == 1 else "workers client(8)"
    return name


def profile(path):
    print("\n== threads.tsv: vCPU seconds a second and run queue wait a second, by thread group")
    data = collections.defaultdict(lambda: collections.defaultdict(lambda: [0, 0, 0]))
    for l in list(open(path))[1:]:
        s, tid, name, cpu, rq, sl = l.rstrip("\n").split("\t")
        d = data[int(s)][group(name)]
        d[0] += int(cpu)
        d[1] += int(rq)
        d[2] += int(sl)
    secs = sorted(data)
    a, b = secs[1], secs[-2]
    n = b - a
    print(f"rows {len(secs)} (seconds {secs[0]} to {secs[-1]}); averages over seconds {a} to {b}")
    print("group               cpu/s   runq_wait/s  wakeups/s   waited/(cpu+waited)")
    tot = 0.0
    for g in data[b]:
        cpu = (data[b][g][0] - data[a][g][0]) / n / 1e9
        rq = (data[b][g][1] - data[a][g][1]) / n / 1e9
        sl = (data[b][g][2] - data[a][g][2]) / n
        tot += cpu
        print(f"{g:19s} {cpu:6.2f}  {rq:11.2f}  {sl:9.0f}   {rq/(cpu+rq) if cpu+rq else 0:6.0%}")
    print(f"threads total       {tot:6.2f} vCPU of 8")


if __name__ == "__main__":
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("base", help="the results directory, e.g. guest-2026-11-29b")
    ap.add_argument("--run", help="directory of the snapshot and log files (default BASE/trn41-120/af_xdp)")
    ap.add_argument("--stem", default="session_rate-90000.r3.both", help="file name without .jsonl.gz or .log")
    ap.add_argument("--lo", type=int, default=112, help="first second to print")
    ap.add_argument("--hi", type=int, default=126, help="last second to print")
    ap.add_argument("--threads", help="threads.tsv (default BASE/profile/threads.tsv)")
    a = ap.parse_args()
    base = Path(a.base)
    run = Path(a.run) if a.run else base / "trn41-120" / "af_xdp"
    event(run, a.stem, a.lo, a.hi)
    stack(run, a.stem, a.lo - 12, a.hi + 4)
    profile(Path(a.threads) if a.threads else base / "profile" / "threads.tsv")
