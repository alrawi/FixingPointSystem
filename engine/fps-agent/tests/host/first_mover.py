#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""AGT-32: which figure of the `stack second` lines moves first.

    python3 -I engine/fps-agent/tests/host/first_mover.py AGENT_LOG [AGENT_LOG ...]
        [--queue 1000] [--lag-us 20000] [--runq-ms 100] [--window 8]

Reads the `fps-agent: stack second T k v k v ...` lines of an agent log of a
forced AF_XDP run (the `*.log` of the process that runs both sides in
`bench/qa06` output). The lines carry totals and maxima. The script turns a
total into the change from the line before, per second.

The reference is the first second in which `server_accept_queued` (the sessions
that the stacks completed and no worker accepted yet) reaches `--queue`. The
candidates are checked in that second and in the `--window` seconds before it,
and each prints the first second at which it passed its threshold:

  hub_lag      hub_lag_max_us >= --lag-us (a stalled hub thread)
  hub_runq     the change of hub_runq_wait_ns >= --runq-ms ms in the second
  worker_runq  the change of sworker_runq_wait_ns or cworker_runq_wait_ns,
               per thread, >= --runq-ms ms in the second
  lane_runq    the change of lane_runq_wait_ns, per lane, >= --runq-ms ms
  lane_slow    slow_passes rose in the second (a lane pass over 1 ms)
  hub_reset    hub_reset_queue_full or hub_reset_no_call rose

It also prints the table of those figures for the seconds around the
reference. The thresholds are the ones of TRN-41 section 5 (a hub lag of 20 ms)
and a tenth of a second of waiting for a CPU in a second. A run with no such
second prints "no second with server_accept_queued >= N". Pass the logs of
every repeat.
"""

import argparse
import re
import sys
from pathlib import Path

LINE = re.compile(r"fps-agent: stack second (?P<rest>.*)")
PAIR = re.compile(r"([a-z][a-z0-9_]*) (-?\d+(?:\.\d+)?)")


def read(text):
    """The `stack second` lines of a log, as a list of `{key: number}`."""
    rows = []
    for line in text.splitlines():
        m = LINE.search(line)
        if not m:
            continue
        parts = m["rest"].split(None, 1)
        row = {"second": float(parts[0])}
        for k, v in PAIR.findall(parts[1] if len(parts) > 1 else ""):
            row[k] = float(v)
        rows.append(row)
    return rows


def changes(rows):
    """Per line, the values that it holds and the change of the totals."""
    totals = (
        "hub_cpu_ns hub_runq_wait_ns sworker_runq_wait_ns cworker_runq_wait_ns "
        "lane_cpu_ns lane_runq_wait_ns slow_passes passes busy_passes "
        "hub_reset_queue_full hub_reset_no_call hub_routed"
    ).split()
    out = []
    prev = None
    for r in rows:
        d = dict(r)
        for k in totals:
            d["d_" + k] = r.get(k, 0.0) - (prev.get(k, 0.0) if prev else r.get(k, 0.0))
        out.append(d)
        prev = r
    return out


def analyse(rows, queue, lag_us, runq_ms, window):
    """Returns (reference index or None, {candidate: first index or None})."""
    rows = changes(rows)
    ref = next((i for i, r in enumerate(rows) if r.get("server_accept_queued", 0) >= queue), None)
    if ref is None:
        return None, {}
    ns = runq_ms * 1e6
    per = lambda r, total, threads: r[total] / max(r.get(threads, 1.0), 1.0)
    tests = {
        "hub_lag": lambda r: r.get("hub_lag_max_us", 0) >= lag_us,
        "hub_runq": lambda r: r["d_hub_runq_wait_ns"] >= ns,
        "worker_runq": lambda r: max(
            per(r, "d_sworker_runq_wait_ns", "sworker_threads"),
            per(r, "d_cworker_runq_wait_ns", "cworker_threads"),
        )
        >= ns,
        "lane_runq": lambda r: per(r, "d_lane_runq_wait_ns", "lanes") >= ns,
        "lane_slow": lambda r: r["d_slow_passes"] > 0,
        "hub_reset": lambda r: r["d_hub_reset_queue_full"] + r["d_hub_reset_no_call"] > 0,
    }
    lo = max(ref - window, 1)  # line 0 has no change to read
    first = {}
    for name, test in tests.items():
        first[name] = next((i for i in range(lo, ref + 1) if test(rows[i])), None)
    return ref, first


def table(rows, ref, window):
    rows = changes(rows)
    cols = [
        ("second", "second", "{:8.1f}"),
        ("srv_acc_q", "server_accept_queued", "{:9.0f}"),
        ("hub_lag_us", "hub_lag_max_us", "{:10.0f}"),
        ("hub_q_max", "hub_queue_depth_max", "{:9.0f}"),
        ("hub_runq_ms", "d_hub_runq_wait_ns", "{:11.1f}"),
        ("sw_runq_ms", "d_sworker_runq_wait_ns", "{:10.1f}"),
        ("cw_runq_ms", "d_cworker_runq_wait_ns", "{:10.1f}"),
        ("lane_runq_ms", "d_lane_runq_wait_ns", "{:12.1f}"),
        ("lane_cpu_ms", "d_lane_cpu_ns", "{:11.1f}"),
        ("pass_max_us", "pass_max_us", "{:11.0f}"),
        ("slow", "d_slow_passes", "{:5.0f}"),
        ("empty_passes", None, "{:12.0f}"),
        ("rst_full", "d_hub_reset_queue_full", "{:8.0f}"),
        ("rst_nocall", "d_hub_reset_no_call", "{:10.0f}"),
    ]
    ms = {"d_hub_runq_wait_ns", "d_sworker_runq_wait_ns", "d_cworker_runq_wait_ns",
          "d_lane_runq_wait_ns", "d_lane_cpu_ns"}
    print(" ".join(f"{h:>{len(f.format(0))}}" for h, _, f in cols))
    for i in range(max(ref - window, 0), min(ref + 2, len(rows))):
        r = rows[i]
        cells = []
        for _, key, fmt in cols:
            if key is None:
                v = r["d_passes"] - r["d_busy_passes"]
            else:
                v = r.get(key, 0.0)
                v = v / 1e6 if key in ms else v
            cells.append(fmt.format(v))
        print(" ".join(cells) + ("   <- reference" if i == ref else ""))


def main(argv):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("logs", nargs="+", type=Path)
    p.add_argument("--queue", type=float, default=1000)
    p.add_argument("--lag-us", type=float, default=20000)
    p.add_argument("--runq-ms", type=float, default=100)
    p.add_argument("--window", type=int, default=8)
    args = p.parse_args(argv)
    status = 0
    for path in args.logs:
        rows = read(path.read_text(encoding="utf-8", errors="replace"))
        print(f"== {path}: {len(rows)} stack second lines")
        if not rows:
            print("no stack second lines")
            status = 1
            continue
        ref, first = analyse(rows, args.queue, args.lag_us, args.runq_ms, args.window)
        if ref is None:
            print(f"no second with server_accept_queued >= {args.queue:g}")
            continue
        print(f"reference: line {ref}, second {rows[ref]['second']:.1f}, server_accept_queued {rows[ref]['server_accept_queued']:.0f}")
        for name, i in sorted(first.items(), key=lambda kv: (kv[1] is None, kv[1] or 0)):
            print(f"  {name:12s} " + ("never in the window" if i is None else f"first at second {rows[i]['second']:.1f} ({ref - i} s before the reference)" if i < ref else "first in the reference second"))
        table(rows, ref, args.window)
    return status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
