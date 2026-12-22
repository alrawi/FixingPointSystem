# SPDX-License-Identifier: GPL-3.0-only
"""Tables of the TRN-45 session of 2026-12-22, written from the raw files of the runs.

    python3 -I extract.py tables RUNS OUT
    python3 -I extract.py rounds RUNS

RUNS is the directory that holds the run directories with all their files (the
archive of the session, unpacked). `tables` writes two files into OUT:

seconds.tsv.gz  for every log without a committed jsonl (every run that is not a
                round run), the sessions succeeded on each side between each two
                aggregate snapshots, and the client failed.
lines.txt.gz    for every log, a header "## run/log", one "extract:" line with
                the percentiles and counts read from the jsonl, the count of
                first event fields that are set (whole run and window) and the
                steal ticks of the window from steal.tsv, and the lines of the
                agent log that the README quotes, as the agent wrote them.

`rounds` prints the latency figures of clauses (1) to (3) and needs only the
files of the round runs (r1-*, r2-*, r3-*), which the repository holds.

The histogram decoder and the windows are those of the figures of record,
../trn41/guest-2026-12-13-s1/analyze.py: seconds 15 to 58 of a run of 60 s and 20
to 115 of a run of 120 s. Every other run (concurrency, throughput) is read as a
whole.

The first event times are CLOCK_MONOTONIC and steal.tsv has /proc/uptime, the
same clock; the snapshots of the jsonl have wall clock time. For every run with a
first event in 30 seconds or more: the agent's stack second t ends at uptime
(start + t), where start is the median over the seconds of the latest first event
time less t; snapshot i is the agent's second (i + lag), where lag is the median
second t at which accept_handed reads the count of server sessions of snapshot i,
less i (about 1). The offset of uptime against the wall clock is the median over
those runs. The window in uptime is the wall clock time of its two snapshots plus
that offset, and its steal is the difference of the steal.tsv rows at or before
the two ends.
"""

import base64
import bisect
import datetime
import gzip
import json
import math
import re
import statistics
import struct
import sys
import zlib
from pathlib import Path

WINDOWS = {60: (15, 58), 120: (20, 115)}
QUANTILES = (0.5, 0.99, 0.999)
KEPT = re.compile(
    r"fps-agent: (stack settings |datapath lane |stack lane |verdict |criterion "
    r"|client sessions attempted|server sessions attempted"
    r"|memory guard: .*peak live)"
)
STACK = re.compile(r"fps-agent: stack (second|lock lane \d+ second) ([\d.]+) ")
FIRST = re.compile(r"(?:hub_)?first_\w+_us (\d+)")
ROUND = re.compile(r"r[123]-")
HANDED = re.compile(r"fps-agent: stack second ([\d.]+) .* accept_handed (\d+)")


def leb(buf, i):
    r = s = 0
    while True:
        b = buf[i]
        i += 1
        r |= (b & 0x7F) << s
        s += 7
        if not b & 0x80 or s >= 63:
            if s >= 63 and b & 0x80:
                b = buf[i]
                i += 1
                r |= b << 63
            break
    return (r >> 1) ^ -(r & 1), i


def hdr(text):
    """The counts by value of one base64 hdrV2 histogram."""
    raw = base64.b64decode(text)
    _, length = struct.unpack(">ii", raw[:8])
    body = zlib.decompress(raw[8 : 8 + length])
    _, plen, _, sig, lo, _, _ = struct.unpack(">iiiiqqd", body[:40])
    sbc = 2 ** math.ceil(math.log2(2 * 10**sig))
    half = sbc // 2
    hmag = int(math.log2(sbc)) - 1
    unit = math.floor(math.log2(max(lo, 1)))
    payload = body[40 : 40 + plen]
    i = idx = 0
    out = {}
    while i < len(payload):
        v, i = leb(payload, i)
        if v < 0:
            idx += -v
            continue
        if v:
            bucket = (idx >> hmag) - 1
            sub = (idx & (half - 1)) + half
            if bucket < 0:
                sub -= half
                bucket = 0
            value = sub << (bucket + unit)
            out[value] = out.get(value, 0) + v
        idx += 1
    return out


def quantiles(hist):
    total = sum(hist.values())
    if total <= 0:
        return "n/a"
    out = []
    for f in QUANTILES:
        seen = 0
        for k in sorted(hist):
            seen += hist[k]
            if seen >= f * total:
                out.append(str(k))
                break
    return "/".join(out)


def snapshots(path):
    """The aggregate lines of a jsonl file, plain or gzipped."""
    opener = gzip.open if path.suffix == ".gz" else open
    with opener(path, "rt", encoding="utf-8") as f:
        return [x for x in map(json.loads, f) if x.get("aggregate")]


def count(snap, metric, side):
    return sum(
        int(e.get("count") or 0)
        for e in snap["counters"]
        if e["metric"] == metric and e["labels"].get("side") == side
    )


def histogram(snap, side):
    for e in snap["histograms"]:
        if e["labels"].get("side") == side:
            return hdr(e["hdrV2"])
    return {}


def window(snaps):
    """The first and last index of the window, or None for the whole run."""
    phases = [s.get("phase") for s in snaps]
    if "step" in phases:
        return None
    w = WINDOWS.get(phases.count("steady"))
    return (w[0], min(w[1], len(snaps) - 1)) if w else None


def lowest(snaps, w):
    """The fewest server sessions succeeded per second between two snapshots of the window."""

    return min(
        (
            count(b, "sessions.succeeded", "server")
            - count(a, "sessions.succeeded", "server")
        )
        / (at(b) - at(a))
        for a, b in zip(snaps[w[0] : w[1]], snaps[w[0] + 1 : w[1] + 1])
    )


def at(snap):
    """The wall clock time of a snapshot, in seconds."""
    stamp = snap["time"][:26].rstrip("Z") + "+00:00"
    return datetime.datetime.fromisoformat(stamp).timestamp()


def first_events(log):
    """(second, time in microseconds) of every first event field that is set."""
    with log.open(encoding="utf-8", errors="replace") as f:
        for line in f:
            if m := STACK.match(line):
                for v in FIRST.findall(line):
                    if v != "0":
                        yield float(m[2]), int(v)


def lag(snaps, log):
    """The agent's stack second of snapshot i, less i."""
    handed = {}
    with log.open(encoding="utf-8", errors="replace") as f:
        for line in f:
            if m := HANDED.match(line):
                handed[float(m[1])] = int(m[2])
    done = [count(s, "sessions.succeeded", "server") for s in snaps]
    return statistics.median(
        t - (i + (h - done[i]) / (done[i + 1] - done[i]))
        for t, h in handed.items()
        for i in range(10, len(done) - 4)
        if done[i] <= h < done[i + 1]
    )


def clock(runs):
    """CLOCK_MONOTONIC less the wall clock of the snapshots, in seconds."""
    offsets = []
    for _, _, log, jsonl in logs(runs):
        latest = {}
        for t, us in first_events(log):
            latest[t] = max(us, latest.get(t, us))
        if len(latest) < 30:
            continue
        snaps = snapshots(jsonl)
        start = statistics.median(us / 1e6 - t for t, us in latest.items() if t > 5)
        offsets.append(start + lag(snaps, log) - at(snaps[0]))
    return statistics.median(offsets)


def steal_ticks(steal, start, end):
    """The steal ticks of all vCPUs between two uptimes, from steal.tsv."""
    ups = [row[0] for row in steal]

    def value(t):
        return steal[max(bisect.bisect_right(ups, t) - 1, 0)][1]

    return value(end) - value(start)


def steal_rows(runs):
    """(uptime in seconds, steal ticks) of every sample of steal.tsv."""
    text = (runs / "steal.tsv").read_text(encoding="utf-8")
    rows = [x.split("\t") for x in text.splitlines() if x[:1].isdigit()]
    return [(int(x[1]) / 1e6, int(x[2])) for x in rows]


def figures(snaps):
    w = window(snaps)
    last = snaps[-1]
    out = [f"window {w[0]}..{w[1]}" if w else "window run"]
    for side in ("client", "server"):
        hist = histogram(snaps[w[1]] if w else last, side)
        if w:
            first = histogram(snaps[w[0]], side)
            hist = {k: v - first.get(k, 0) for k, v in hist.items()}
        out.append(f"{side}_us {quantiles(hist)}")
    for side in ("client", "server"):
        total = count(last, "sessions.succeeded", side)
        out.append(f"{side}_succeeded {total}")
        if w:
            inside = count(snaps[w[1]], "sessions.succeeded", side) - count(
                snaps[w[0]], "sessions.succeeded", side
            )
            out.append(f"{side}_per_s {inside / (w[1] - w[0]):.1f}")
        out.append(f"{side}_failed {count(last, 'sessions.failed', side)}")
    if w:
        out.append(f"server_lowest_per_s {lowest(snaps, w):.1f}")
    return "extract: " + " ".join(out)


def quoted(log, w):
    """The lines of an agent log that the README quotes, in the order of the log."""
    lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
    seconds = sorted({float(m[2]) for line in lines if (m := STACK.match(line))})
    wanted = {seconds[-1]} if seconds else set()
    if w and seconds:
        wanted |= {min(seconds, key=lambda t: abs(t - at)) for at in w}
    for line in lines:
        m = STACK.match(line)
        if (m and float(m[2]) in wanted) or (not m and KEPT.match(line)):
            yield line


def logs(runs):
    for run in sorted(p for p in runs.iterdir() if p.is_dir()):
        for log in sorted(run.glob("af_xdp/*.both.log")):
            name = log.name.removesuffix(".both.log")
            jsonl = log.with_suffix(".jsonl.gz")
            if not jsonl.exists():
                jsonl = log.with_suffix(".jsonl")
            yield run.name, name, log, jsonl


def write_gz(path, lines):
    data = "".join(line + "\n" for line in lines).encode()
    path.write_bytes(gzip.compress(data, 9, mtime=0))


def tables(runs, out):
    header = "run\tlog\tindex\ttime\tphase\tclient_succeeded\tserver_succeeded\tclient_failed"
    seconds, text = [header], []
    offset, steal = clock(runs), steal_rows(runs)
    for run, name, log, jsonl in logs(runs):
        snaps = snapshots(jsonl)
        w = window(snaps)
        a, b = w or (0, len(snaps) - 1)
        start, end = at(snaps[a]) + offset, at(snaps[b]) + offset
        firsts = [us / 1e6 for _, us in first_events(log)]
        extra = (
            f" first_events {len(firsts)}"
            f" first_events_window {sum(start < t <= end for t in firsts)}"
            f" steal_ticks_window {steal_ticks(steal, start, end)}"
        )
        text += [f"## {run}/{name}", figures(snaps) + extra, *quoted(log, w)]
        if ROUND.match(run):
            continue
        before = (0, 0, 0)
        for i, s in enumerate(snaps):
            now = (
                count(s, "sessions.succeeded", "client"),
                count(s, "sessions.succeeded", "server"),
                count(s, "sessions.failed", "client"),
            )
            step = "\t".join(str(a - b) for a, b in zip(now, before))
            seconds.append(
                f"{run}\t{name}\t{i}\t{s['time']}\t{s.get('phase', 'final')}\t{step}"
            )
            before = now
    write_gz(out / "seconds.tsv.gz", seconds)
    write_gz(out / "lines.txt.gz", text)


def rounds(runs):
    got = {}
    for run in sorted(runs.glob("r[123]-*")):
        if not run.is_dir():
            continue
        rnd, level, arm = run.name.split("-")
        (jsonl,) = run.glob("af_xdp/*.jsonl.gz")
        got[int(level), rnd, arm] = figures(snapshots(jsonl)).split()
    for (level, rnd, arm), words in sorted(got.items()):
        print(level, rnd, arm, " ".join(words[1:]))
    for level in sorted({k[0] for k in got}):

        def p(rnd, arm, which, level=level):
            words = got[level, rnd, arm]
            return int(words[words.index("client_us") + 1].split("/")[which])

        names = ("r1", "r2", "r3")
        for which, label in enumerate(("p50", "p99", "p99.9")):
            delta = [100 * (p(r, "B", which) / p(r, "A", which) - 1) for r in names]
            a = sum(p(r, "A", which) for r in names) / 3
            b = sum(p(r, "B", which) for r in names) / 3
            print(
                f"{level} client {label} B against A:",
                " ".join(f"{d:+.1f}%" for d in delta),
                f"mean {100 * (b / a - 1):+.1f}%",
            )


if __name__ == "__main__":
    if sys.argv[1:2] == ["tables"] and len(sys.argv) == 4:
        tables(Path(sys.argv[2]), Path(sys.argv[3]))
    elif sys.argv[1:2] == ["rounds"] and len(sys.argv) == 3:
        rounds(Path(sys.argv[2]))
    else:
        sys.exit(__doc__)
