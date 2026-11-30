#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""TRN-41: the per second timeline of a steady120 run of bench/qa06, read from
the committed snapshot files (no run needed).

    python3 -I timeline.py RESULT_DIR/steady120 OUT_DIR

Writes af_xdp.csv and kernel.csv to OUT_DIR and prints the finding: the
seconds at which the completed rate first falls below 90% of the offered rate
(and again after a recovery), and the failure reasons by second.
Each row is the change of the cumulative counters between two snapshots, so a
second at a batch boundary can show 78k or 101k for 90k offered.
"""

import csv
import gzip
import json
import sys
from collections import defaultdict


def load(path):
    with gzip.open(path, "rt") as f:
        return [json.loads(l) for l in f if l.strip()]


def read(row):
    d = defaultdict(int)
    for c in row["counters"]:
        lab = c["labels"]
        key = (c["metric"], lab.get("side", ""), lab.get("reason", ""))
        d[key] = int(c["count"]) if "count" in c else c["gauge"]
    return d


def series(rows):
    prev = None
    for r in rows:
        cur = read(r)
        if prev is not None and "time" in r:
            yield r, cur, prev
        prev = cur


def delta(cur, prev, m, side, reason=""):
    return cur[(m, side, reason)] - prev[(m, side, reason)]


def reasons(cur, prev, side):
    out = {}
    for (m, s, reason), v in cur.items():
        if m == "sessions.failed" and s == side and reason:
            dv = v - prev[(m, s, reason)]
            if dv:
                out[reason] = dv
    return out


def write_csv(path, client_rows, server_rows):
    srv = (
        {r["sequence"]: (c, p) for r, c, p in series(server_rows)}
        if server_rows
        else {}
    )
    with open(path, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(
            [
                "seq",
                "time",
                "phase",
                "c_attempted",
                "c_established",
                "c_completed",
                "c_failed_by_reason",
                "c_live",
                "s_attempted",
                "s_established",
                "s_completed",
                "s_failed_by_reason",
                "s_live",
                "bytes_rx",
                "bytes_tx",
            ]
        )
        out = []
        for r, cur, prev in series(client_rows):
            s_cur, s_prev = (cur, prev)
            if server_rows:
                if r["sequence"] not in srv:
                    continue
                s_cur, s_prev = srv[r["sequence"]]
            row = [
                r["sequence"],
                r["time"],
                r.get("phase", ""),
                delta(cur, prev, "sessions.attempted", "client"),
                delta(cur, prev, "sessions.established", "client"),
                delta(cur, prev, "sessions.succeeded", "client"),
                json.dumps(reasons(cur, prev, "client"), sort_keys=True),
                cur[("sessions.concurrent", "client", "")],
                delta(s_cur, s_prev, "sessions.attempted", "server"),
                delta(s_cur, s_prev, "sessions.established", "server"),
                delta(s_cur, s_prev, "sessions.succeeded", "server"),
                json.dumps(reasons(s_cur, s_prev, "server"), sort_keys=True),
                s_cur[("sessions.concurrent", "server", "")],
                delta(cur, prev, "bytes.rx", "client")
                if ("bytes.rx", "client", "") in cur
                else 0,
                delta(cur, prev, "bytes.tx", "client")
                if ("bytes.tx", "client", "") in cur
                else 0,
            ]
            w.writerow(row)
            out.append(row)
        return out


def find(rows, offered):
    bar = 0.9 * offered
    below = [(r[0], r[1], r[5]) for r in rows if r[2] == "steady" and r[5] < bar]
    spans, cur = [], []
    for item in below:
        if cur and int(item[0]) != int(cur[-1][0]) + 1:
            spans.append(cur)
            cur = []
        cur.append(item)
    if cur:
        spans.append(cur)
    return bar, spans


def main(base, out):
    af = load(f"{base}/af_xdp/session_rate-90000.steady120.both.jsonl.gz")
    rows = write_csv(f"{out}/af_xdp.csv", af, None)
    k_c = load(f"{base}/kernel/session_rate-100000.steady120.client.jsonl.gz")
    k_s = load(f"{base}/kernel/session_rate-100000.steady120.server.jsonl.gz")
    krows = write_csv(f"{out}/kernel.csv", k_c, k_s)
    for name, data, offered in (("af_xdp", rows, 90000), ("kernel", krows, 100000)):
        bar, spans = find(data, offered)
        steady = [r for r in data if r[2] == "steady"]
        print(
            f"{name}: offered {offered}, bar {bar:.0f}, steady seconds {len(steady)}, below the bar {sum(len(s) for s in spans)}"
        )
        for s in spans:
            print(
                f"  below from seq {s[0][0]} {s[0][1][11:19]} for {len(s)} s, first completed {s[0][2]}"
            )


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
