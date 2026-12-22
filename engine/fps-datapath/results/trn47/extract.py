# SPDX-License-Identifier: GPL-3.0-only
"""Tables of the TRN-47 session of 2026-12-22, written from the raw files of the runs.

    python3 -I extract.py tables RUNS OUT
    python3 -I extract.py report GUEST

RUNS is the directory that holds the run directories with all their files (the
archive of the session, unpacked). `tables` writes two files into OUT:

seconds.tsv.gz  for every log without a committed jsonl (M1, R1 of part 1 and the
                discarded run) and every run of part 2, the sessions succeeded on
                each side between each two aggregate snapshots and the client
                failed; for part 2 also the client sessions over 1 ms and over
                2 ms of that second and the steal ticks of that second.
lines.txt.gz    for every log, a header "## run/log", one "extract:" line with
                the percentiles and counts read from the jsonl and the checks
                read from every line of the agent log, and the lines of the agent
                log that the README quotes, as the agent wrote them.

`report` prints every table of the README. GUEST is the directory of the session
in the repository (guest-2026-12-22): it needs only the files committed there.

The histogram decoder and the windows are those of the figures of record,
../trn41/guest-2026-12-13-s1/analyze.py: seconds 15 to 58 of a run of 60 s and 20
to 115 of a run of 120 s.

The snapshots of the jsonl have wall clock time and steal.tsv has /proc/uptime.
The offset between them is found as in ../trn45/extract.py, from the first event
times of the runs that have them in 30 seconds or more. steal.tsv has one sample a
second, so the steal of a second is exact to about one second.
"""

import base64
import bisect
import collections
import datetime
import gzip
import itertools
import json
import math
import re
import statistics
import struct
import sys
import zlib
from pathlib import Path

med = statistics.median
WINDOWS = {60: (15, 58), 120: (20, 115)}
ARMS = ("M", "F", "R", "M1", "R1")
ROUNDS = (1, 2, 3)
LEVELS = (93200, 139800)
# The seconds that wake.bt traced: the ticks 0 to 45 of its interval probe.
TRACED = 46
KEPT = re.compile(
    r"fps-agent: (stack settings |datapath lane |stack lane |verdict |criterion "
    r"|client sessions attempted|server sessions attempted"
    r"|memory guard: .*peak live)"
)
STACK = re.compile(r"fps-agent: stack (second|lock lane \d+ second) ([\d.]+) ")
FIRST = re.compile(r"(?:hub_)?first_\w+_us (\d+)")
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


def quantile(hist, f):
    total = sum(hist.values())
    seen = 0
    for k in sorted(hist):
        seen += hist[k]
        if seen >= f * total:
            return k
    return None


def over(hist, us):
    return sum(v for k, v in hist.items() if k > us)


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


def minus(a, b):
    return {k: v - b.get(k, 0) for k, v in a.items()}


def window(snaps):
    steady = [s.get("phase") for s in snaps].count("steady")
    a, b = WINDOWS[steady]
    return a, min(b, len(snaps) - 1)


def windowed(snaps, side):
    a, b = window(snaps)
    return minus(histogram(snaps[b], side), histogram(snaps[a], side))


def at(snap):
    """The wall clock time of a snapshot, in seconds."""
    stamp = snap["time"][:26].rstrip("Z") + "+00:00"
    return datetime.datetime.fromisoformat(stamp).timestamp()


def logs(runs):
    for run in sorted(p for p in runs.iterdir() if p.is_dir()):
        for log in sorted(run.glob("af_xdp/*.both.log")):
            name = log.name.removesuffix(".both.log")
            jsonl = log.with_suffix(".jsonl.gz")
            if not jsonl.exists():
                jsonl = log.with_suffix(".jsonl")
            yield run.name, name, log, jsonl


def committed(run):
    """Whether the jsonl of the run is in the repository."""
    return run.startswith(("p2-", "p3-")) or (
        run.startswith("p1-") and run.rsplit("-", 1)[1] in ("M", "F", "R")
    )


# --- tables ---------------------------------------------------------------


def first_events(lines):
    for line in lines:
        if m := STACK.match(line):
            for v in FIRST.findall(line):
                if v != "0":
                    yield float(m[2]), int(v)


def lag(snaps, lines):
    """The agent's stack second of snapshot i, less i."""
    handed = {}
    for line in lines:
        if m := HANDED.match(line):
            handed[float(m[1])] = int(m[2])
    done = [count(s, "sessions.succeeded", "server") for s in snaps]
    return med(
        t - (i + (h - done[i]) / (done[i + 1] - done[i]))
        for t, h in handed.items()
        for i in range(10, len(done) - 4)
        if done[i] <= h < done[i + 1]
    )


def clock(runs):
    """CLOCK_MONOTONIC less the wall clock of the snapshots: offsets by run."""
    offsets = []
    for _, _, log, jsonl in logs(runs):
        lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
        latest = {}
        for t, us in first_events(lines):
            latest[t] = max(us, latest.get(t, us))
        # M, before TRN-46, has no accept_handed field to align the clocks with.
        if len(latest) < 30 or not any(map(HANDED.match, lines)):
            continue
        snaps = snapshots(jsonl)
        start = med(us / 1e6 - t for t, us in latest.items() if t > 5)
        offsets.append(start + lag(snaps, lines) - at(snaps[0]))
    return offsets


def steal_rows(runs):
    """(uptime in seconds, steal ticks, cpu ticks) of every sample of steal.tsv."""
    text = (runs / "steal.tsv").read_text(encoding="utf-8")
    rows = [x.split("\t") for x in text.splitlines() if x[:1].isdigit()]
    return [(int(x[1]) / 1e6, int(x[2]), int(x[3])) for x in rows]


def steal_ticks(steal, start, end):
    ups = [row[0] for row in steal]

    def value(t):
        return steal[max(bisect.bisect_right(ups, t) - 1, 0)][1]

    return value(end) - value(start)


def extract_line(snaps, lines):
    a, b = window(snaps)
    last = snaps[-1]
    out = [f"window {a}..{b}", f"start {snaps[0]['time']}", f"end {last['time']}"]
    for side in ("client", "server"):
        h = windowed(snaps, side)
        q = "/".join(str(quantile(h, f)) for f in (0.5, 0.99, 0.999))
        out.append(f"{side}_us {q}")
    for side in ("client", "server"):
        inside = count(snaps[b], "sessions.succeeded", side) - count(
            snaps[a], "sessions.succeeded", side
        )
        out.append(
            f"{side}_succeeded {count(last, 'sessions.succeeded', side)}"
            f" {side}_per_s {inside / (b - a):.1f}"
            f" {side}_failed {count(last, 'sessions.failed', side)}"
        )
    text = "\n".join(lines)

    def most(key):
        return max(map(int, re.findall(rf" {key} (\d+)", text)))

    slack = sorted(set(re.findall(r" lane_timer_slack_ns (\d+) lk_pass", text)))
    out.append(f"lanes {len(set(re.findall(r'stack lock lane (\d+)', text)))}")
    out.append(f"slack_ns {','.join(slack)}")
    for key in ("hub_reset_queue_full", "syn_dropped_backlog", "handoff_dropped"):
        out.append(f"{key}_max {most(key)}")
    out.append(f"first_events {len(list(first_events(lines)))}")
    return "extract: " + " ".join(out)


def quoted(lines, w):
    """The lines of an agent log that the README quotes, in the order of the log."""
    seconds = sorted({float(m[2]) for line in lines if (m := STACK.match(line))})
    wanted = {seconds[-1]}
    wanted |= {min(seconds, key=lambda t: abs(t - end)) for end in w}
    for line in lines:
        m = STACK.match(line)
        if (m and float(m[2]) in wanted) or (not m and KEPT.match(line)):
            yield line


def write_gz(path, lines):
    data = "".join(line + "\n" for line in lines).encode()
    path.write_bytes(gzip.compress(data, 9, mtime=0))


def tables(runs, out):
    header = (
        "run\tlog\tindex\ttime\tphase\tclient_succeeded\tserver_succeeded"
        "\tclient_failed\tclient_over_1ms\tclient_over_2ms\tsteal_ticks"
    )
    seconds, text = [header], []
    offsets = clock(runs)
    offset, steal = med(offsets), steal_rows(runs)
    for run, name, log, jsonl in logs(runs):
        snaps = snapshots(jsonl)
        lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
        text += [f"## {run}/{name}", extract_line(snaps, lines)]
        text += quoted(lines, window(snaps))
        part2 = run.startswith("p2-")
        if committed(run) and not part2:
            continue
        before = (0, 0, 0)
        previous = {}
        for i, s in enumerate(snaps):
            now = (
                count(s, "sessions.succeeded", "client"),
                count(s, "sessions.succeeded", "server"),
                count(s, "sessions.failed", "client"),
            )
            row = [run, name, str(i), s["time"], s.get("phase", "final")]
            row += [str(a - b) for a, b in zip(now, before)]
            if part2:
                h = histogram(s, "client")
                d = minus(h, previous)
                previous = h
                ticks = (
                    steal_ticks(steal, at(snaps[i - 1]) + offset, at(s) + offset)
                    if i
                    else ""
                )
                row += [str(over(d, 1000)), str(over(d, 2000)), str(ticks)]
            else:
                row += ["", "", ""]
            seconds.append("\t".join(row))
            before = now
    write_gz(out / "seconds.tsv.gz", seconds)
    write_gz(out / "lines.txt.gz", text)
    print(
        f"clock: {len(offsets)} runs, offset spread"
        f" {min(offsets) - offset:+.3f} to {max(offsets) - offset:+.3f} s"
    )


# --- report ---------------------------------------------------------------


def table(head, rows):
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for row in rows:
        print("| " + " | ".join(str(x) for x in row) + " |")
    print()


def pairs(words):
    return {words[i]: words[i + 1] for i in range(0, len(words) - 1, 2)}


def load(guest):
    """Every run of the session, in the order of exits.txt."""
    raw = guest / "raw" / "trn47"
    blocks = {}
    with gzip.open(guest / "lines.txt.gz", "rt", encoding="utf-8") as f:
        for line in f.read().splitlines():
            if line.startswith("## "):
                lines = blocks.setdefault(line[3:].split("/")[0], [])
            else:
                lines.append(line)
    runs = {}
    for entry in (raw / "exits.txt").read_text(encoding="utf-8").splitlines():
        name, status = entry.split()
        parts = name.split("-")
        r = runs[name] = {
            "name": name,
            "exit": status.split("=")[1],
            "level": int(parts[-2]),
            "arm": parts[-1],
        }
        lines = blocks[name]
        r["x"] = x = pairs(lines[0].split()[1:])
        for side in ("client", "server"):
            r[side] = tuple(map(int, x[f"{side}_us"].split("/")))
        seconds = {}
        for line in lines:
            if line.startswith("fps-agent: stack second "):
                w = line.split()[3:]
                seconds[round(float(w[0]))] = {
                    k: int(v) for k, v in pairs(w[1:]).items()
                }
            elif line.startswith("fps-agent: stack settings "):
                r["settings"] = line.split("stack settings ")[1]
        ends = [
            min(seconds, key=lambda t: abs(t - end))
            for end in map(int, x["window"].split(".."))
        ]
        a, b = (seconds[t] for t in ends)

        def per_s(k, a=a, b=b, ends=ends):
            return (b[k] - a[k]) / (ends[1] - ends[0])

        rate = float(x["server_per_s"])
        r["lcpu"] = per_s("lane_cpu_ns") / 1e9
        r["lrq"] = per_s("lane_runq_wait_ns") / 1e9
        r["wsl"] = (per_s("sworker_slices") + per_s("cworker_slices")) / rate
        r["wrq"] = (per_s("sworker_runq_wait_ns") + per_s("cworker_runq_wait_ns")) / 1e9
        r["lock"] = per_s("lock_wait_ns") / 1e9
        r["hub"] = per_s("hub_busy_ns") / 1e9
        last = seconds[max(seconds)]
        r["depth"] = last["hub_queue_depth_max"]
        r["full"] = last.get("accept_full", "n/a")
        bench = json.loads((raw / name / "af_xdp.json").read_text(encoding="utf-8"))
        (row,) = bench["runs"]
        r["lowest"] = 100 * row["server_seconds"]["min_share"]
        r["steal"] = row["cpu"]["steal_pct"]
        if committed(name):
            (jsonl,) = (raw / name / "af_xdp").glob("*.jsonl.gz")
            r["snaps"] = snaps = snapshots(jsonl)
            for side in ("client", "server"):
                h = windowed(snaps, side)
                q = tuple(quantile(h, f) for f in (0.5, 0.99, 0.999))
                assert q == r[side], (name, side, q, r[side])
    return runs


def slow(r):
    """Figures of a run with a committed jsonl that part 2 and part 3 state."""
    snaps = r["snaps"]
    a, b = window(snaps)
    client = [histogram(s, "client") for s in snaps[a : b + 1]]
    d = minus(client[-1], client[0])
    server = windowed(snaps, "server")
    total = sum(server.values())
    per_second = [minus(y, x) for x, y in itertools.pairwise(client)]
    return {
        "c995": quantile(d, 0.995),
        "s995": quantile(server, 0.995),
        "o1": 100 * over(d, 1000) / sum(d.values()),
        "s1": [over(h, 1000) for h in per_second],
        "s2": [over(h, 2000) for h in per_second],
        "steps": [
            round(1e5 * sum(v for k, v in server.items() if x <= k < x + 50) / total)
            for x in range(500, 1500, 50)
        ],
    }


def cell(values):
    return " / ".join(str(v) for v in values)


def report_runs(runs):
    print("### Every run\n")
    print("Latency in µs over the window of the run.\n")
    head = [
        "Run",
        "Client p50 / p99 / p99.9",
        "Server p50 / p99 / p99.9",
        "Server count",
        "Failed c / s",
        "Lowest server second",
        "Lanes, slack ns",
        "Lane CPU",
        "Lane rq wait",
        "Worker slices",
        "Worker rq wait",
        "Lock wait",
        "Hub busy",
        "Hub depth max",
        "Full queue: resets / SYN drops / offers",
        "Steal %",
    ]
    rows = []
    for r in runs.values():
        x = r["x"]
        rows.append(
            [
                r["name"],
                cell(r["client"]),
                cell(r["server"]),
                x["server_succeeded"],
                f"{x['client_failed']} / {x['server_failed']}",
                f"{r['lowest']:.1f}%",
                f"{x['lanes']}, {x['slack_ns']}",
                f"{r['lcpu']:.2f}",
                f"{r['lrq']:.2f}",
                f"{r['wsl']:.2f}",
                f"{r['wrq']:.2f}",
                f"{r['lock']:.2f}",
                f"{r['hub']:.3f}",
                r["depth"],
                (
                    f"{x['hub_reset_queue_full_max']} / {x['syn_dropped_backlog_max']}"
                    f" / {r['full']}"
                ),
                f"{r['steal']:.3f}",
            ]
        )
    table(head, rows)


def hashes(path):
    """The sha256 of each binary of a binaries.sha256, by its build directory."""
    rows = (x.split() for x in path.read_text(encoding="utf-8").splitlines())
    return {Path(name).parts[-3]: digest for digest, name in rows}


def report_binaries(guest):
    earlier = guest.parent.parent / "trn46"
    now = hashes(guest / "raw" / "trn47" / "binaries.sha256")
    d20 = hashes(earlier / "guest-2026-12-20" / "raw" / "trn46" / "binaries.sha256")
    d21 = hashes(earlier / "guest-2026-12-21" / "raw" / "trn46r" / "binaries.sha256")
    print("### The binaries\n")
    table(
        ["Arm", "Commit", "This session", "2026-12-20", "2026-12-21"],
        [
            [arm, f"`{commit}`"]
            + [f"`{v}`" if v else "not run" for v in (now[a], d20.get(b), d21.get(c))]
            for arm, commit, a, b, c in (
                ("M, M1", "2f4f6ea1", "tgt-46m", "tgt-46m", "tgt-46m"),
                ("F", "9de2203b", "tgt-47f", "tgt-46b", "none"),
                ("R, R1", "2b411f30", "tgt-46r", "tgt-46r", "tgt-46r"),
            )
        ],
    )


def report_checks(runs, raw):
    print("### Run checks (from the files)\n")
    print(
        f"- {len(runs)} runs in `exits.txt`, {len(set(runs))} distinct,"
        f" exit codes {sorted({r['exit'] for r in runs.values()})}."
    )
    print(
        "- First to last snapshot:"
        f" {min(r['x']['start'] for r in runs.values())[11:19]} to"
        f" {max(r['x']['end'] for r in runs.values())[11:19]} UTC."
    )
    bound = [
        n
        for n in runs
        if json.loads((raw / n / "af_xdp.json").read_text(encoding="utf-8"))["runs"][0][
            "offer_bound"
        ]
    ]
    print(f"- Offer bound runs: {len(bound)} of {len(runs)}.")
    rows = steal_rows(raw)
    ticks, total = rows[-1][1] - rows[0][1], rows[-1][2] - rows[0][2]
    print(
        f"- Steal over `steal.tsv`: {ticks} ticks of {total}"
        f" ({100 * ticks / total:.3f}%), {len(rows)} samples.\n"
    )
    groups = collections.Counter(
        (r["arm"], r["settings"], r["x"]["lanes"], r["x"]["slack_ns"])
        for r in runs.values()
    )
    table(
        ["Arm", "Settings line (`stack settings`)", "Lanes", "Slack read back", "Runs"],
        [[a, f"`{s}`", n, k, c] for (a, s, n, k), c in sorted(groups.items())],
    )


def report_part1(runs):
    print("### Part 1: client latency by arm (µs, p50 / p99 / p99.9)\n")
    for level in LEVELS:
        table(
            [f"{level:,}"] + [f"Round {k}" for k in ROUNDS],
            [
                [a] + [cell(runs[f"p1-r{k}-{level}-{a}"]["client"]) for k in ROUNDS]
                for a in ARMS
            ],
        )
    print("### Part 1: the pairs the rule names\n")
    print(
        "Change of the first arm against the second by round. `named`: the same"
        " direction in three of three rounds and a mean difference larger than the"
        " range of the three rounds of either arm; else `no difference shown`.\n"
    )
    versus = (
        ("F", "M"),
        ("R", "M"),
        ("R", "F"),
        ("M1", "M"),
        ("R1", "R"),
        ("R1", "M1"),
        ("R1", "M"),
    )
    for level in LEVELS:
        rows = []
        for new, old in versus:
            for i, q in enumerate(("p50", "p99", "p99.9")):
                a = [runs[f"p1-r{k}-{level}-{old}"]["client"][i] for k in ROUNDS]
                b = [runs[f"p1-r{k}-{level}-{new}"]["client"][i] for k in ROUNDS]
                d = [y - x for x, y in zip(a, b)]
                mean = sum(d) / 3
                spread = max(max(a) - min(a), max(b) - min(b))
                same = all(v > 0 for v in d) or all(v < 0 for v in d)
                rows.append(
                    [f"{new} against {old}", q]
                    + [f"{100 * (y / x - 1):+.1f}%" for x, y in zip(a, b)]
                    + [
                        f"{100 * (sum(b) / sum(a) - 1):+.1f}% ({mean:+.0f})",
                        f"{max(a) - min(a)} / {max(b) - min(b)}",
                        "named"
                        if same and abs(mean) > spread
                        else "no difference shown",
                    ]
                )
        table(
            [f"{level:,}", "Figure", "Round 1", "Round 2", "Round 3"]
            + ["Mean (µs)", "Range of second / first (µs)", "Test"],
            rows,
        )
    print("### Part 1: worker slices, run queue waits, lock wait (rounds 1 / 2 / 3)\n")
    print(
        "Per second between the `stack second` lines at the ends of the window;"
        " slices per completed server session, waits and lane CPU in seconds a second.\n"
    )
    for level in LEVELS:
        rows = []
        for a in ARMS:
            rs = [runs[f"p1-r{k}-{level}-{a}"] for k in ROUNDS]
            rows.append(
                [a]
                + [
                    cell(f"{r[key]:.2f}" for r in rs)
                    for key in ("wsl", "wrq", "lrq", "lock", "lcpu")
                ]
            )
        table(
            [f"{level:,}", "Worker slices", "Worker rq wait", "Lane rq wait"]
            + ["Lock wait", "Lane CPU"],
            rows,
        )


def report_part2(runs, guest):
    arms = ("M", "R", "M1", "R1")
    got = {(k, a): runs[f"p2-r{k}-5000-{a}"] for a in arms for k in ROUNDS}
    for r in got.values():
        r.update(slow(r))
    print("### Part 2: 5,000 (µs)\n")
    rows = []
    for a in arms:
        for k in ROUNDS:
            r = got[k, a]
            c, s = r["client"], r["server"]
            rows.append(
                [a, k, cell((c[0], c[1], r["c995"], c[2]))]
                + [cell((s[0], s[1], r["s995"], s[2])), f"{r['o1']:.3f}%"]
            )
    table(
        ["Arm", "Round", "Client p50 / p99 / p99.5 / p99.9"]
        + ["Server p50 / p99 / p99.5 / p99.9", "Client sessions over 1 ms"],
        rows,
    )
    print("Server sessions per 100,000 in steps of 50 µs (the column is the start):\n")
    table(
        ["Run"] + [f"{x}" for x in range(500, 1500, 50)],
        [[f"{a} r{k}"] + got[k, a]["steps"] for a in arms for k in ROUNDS],
    )
    ticks = collections.defaultdict(list)
    with gzip.open(guest / "seconds.tsv.gz", "rt", encoding="utf-8") as f:
        head = f.readline().rstrip("\n").split("\t")
        for line in f:
            row = dict(zip(head, line.rstrip("\n").split("\t")))
            if row["run"].startswith("p2-"):
                i, (a, b) = int(row["index"]), WINDOWS[120]
                if a < i <= b:
                    ticks[row["run"]].append(
                        (
                            i,
                            int(row["client_over_1ms"]),
                            int(row["client_over_2ms"]),
                            int(row["steal_ticks"]),
                        )
                    )
    print(
        "Per second of the window (every second is in `seconds.tsv.gz`, with its"
        " steal ticks):\n"
    )
    rows, spikes = [], []
    for a in arms:
        for k in ROUNDS:
            r = got[k, a]
            name = f"p2-r{k}-5000-{a}"
            t = ticks[name]
            assert [x[1] for x in t] == r["s1"], name
            hot = [x for x in t if x[2] >= 20]
            cold = [x for x in t if x[2] < 20]
            spikes += [[name, *x] for x in hot]
            rows.append(
                [name, f"{med(r['s1']):g}", max(r["s1"]), f"{med(r['s2']):g}"]
                + [max(r["s2"]), sum(x[3] for x in t), len(hot)]
                + [sum(x[3] > 0 for x in hot), f"{sum(x[3] > 0 for x in cold)}"]
            )
    table(
        ["Run", "Over 1 ms, median second", "max", "Over 2 ms, median second", "max"]
        + ["Steal ticks", "Seconds with 20 or more over 2 ms", "of them with steal"]
        + ["Other seconds with steal"],
        rows,
    )
    print("The seconds with 20 or more sessions over 2 ms:\n")
    table(["Run", "Second", "Over 1 ms", "Over 2 ms", "Steal ticks"], spikes)
    print("### (c): share of client sessions over 1 ms with slack 1 less without\n")
    diffs = [
        [got[k, new]["o1"] - got[k, old]["o1"] for k in ROUNDS]
        for new, old in (("M1", "M"), ("R1", "R"))
    ]
    table(
        ["Difference (points)", "Round 1", "Round 2", "Round 3", "Range"],
        [
            [label] + [f"{v:+.3f}" for v in d] + [f"{max(d) - min(d):.3f}"]
            for label, d in zip(("M1 less M", "R1 less R"), diffs)
        ],
    )
    print("Client p99 of R1 against R at 5,000 (no second reading of TRN-45):")
    print(
        ", ".join(
            f"{100 * (got[k, 'R1']['client'][1] / got[k, 'R']['client'][1] - 1):+.1f}%"
            for k in ROUNDS
        )
        + "\n"
    )
    return [med(got[k, "R1"]["s1"]) - med(got[k, "R"]["s1"]) for k in ROUNDS]


def cls(comm):
    """The class of a thread by name; `idle` for the idle task."""
    if comm == "fps-dp-hub":
        return "hub"
    if comm.startswith("fps-dp"):
        return "lane"
    if m := re.match(r"fps-worker-(\d+)$", comm):
        return ("worker even", "worker odd")[int(m[1]) % 2]
    if comm.startswith("swapper"):
        return "idle"
    return "other"


CLASSES = ("lane", "worker even", "worker odd", "hub", "other")


def maps(path):
    out = {}
    probes = None
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        d = json.loads(line)
        assert d["type"] != "lost_events", path
        if d["type"] == "attached_probes":
            probes = d["data"]["probes"]
        if d["type"] in ("map", "hist"):
            out.update(d["data"])
    return out, probes


def by_class(m):
    c = collections.Counter()
    for comm, v in m.items():
        c[cls(comm)] += v
    return c


def seconds_over(m):
    """The events over 500 us of each of the traced seconds, by class and in all."""
    t = {c: [0] * TRACED for c in (*CLASSES, "all")}
    for key, v in m.items():
        second, comm = key.split(",", 1)
        if int(second) < TRACED:
            t[cls(comm)][int(second)] += v
            t["all"][int(second)] += v
    return t


def report_part3(runs, guest, s_part2):
    raw = guest / "raw" / "trn47"
    order = [f"p3-r{k}-5000-{a}" for k in ROUNDS for a in ("R", "R1")]
    got = {}
    for n in order:
        r = runs[n]
        r.update(slow(r))
        m, probes = maps(raw / f"{n}.trace.json")
        err = (raw / f"{n}.trace.err").read_text(encoding="utf-8").strip()
        got[n] = (r, m, probes, err)
    short = [n[3:] for n in order]
    print("### Part 3: the traced runs (read within part 3 only)\n")
    table(
        ["Run", "Probes attached", "trace.err", "Client p50 / p99 / p99.9"]
        + ["Client over 1 ms", "Over 1 ms in the median second"],
        [
            [n[3:], p, f"`{e}`", cell(r["client"]), f"{r['o1']:.3f}%"]
            + [f"{med(r['s1']):g}"]
            for n, (r, _, p, e) in got.items()
        ],
    )
    print("Server sessions per 100,000 in steps of 50 µs:\n")
    table(
        ["Run"] + [f"{x}" for x in range(500, 1500, 50)],
        [[n[3:]] + got[n][0]["steps"] for n in order],
    )
    for title, prefix, wakes in (
        ("Late timers", "sleep", "sleeps"),
        ("Late starts", "start", "starts"),
    ):
        print(f"{title}, events a second (total over {TRACED} s), by class:\n")
        rows = []
        for c in (*CLASSES, "all"):

            def total(n, key, c=c):
                counts = by_class(got[n][1].get(key, {}))
                return sum(counts.values()) if c == "all" else counts[c]

            all_key = f"@{wakes}"
            late = "sleep_late" if prefix == "sleep" else "start"
            for label, key in (
                ("all of them", all_key),
                ("over 200 µs", f"@{late}200"),
                ("over 500 µs", f"@{late}500"),
                ("over 900 µs", f"@{late}900"),
            ):
                rows.append(
                    [c, label] + [f"{total(n, key) / TRACED:.1f}" for n in order]
                )
        table(["Class", "Bound"] + short, rows)
    print(f"Events over 500 µs in the median second of the {TRACED}:\n")
    rows = []
    for kind, key in (
        ("late timer", "@sec_sleep500"),
        ("late start", "@sec_start500"),
    ):
        for c in (*CLASSES, "all"):
            rows.append(
                [kind, c]
                + [f"{med(seconds_over(got[n][1].get(key, {}))[c]):g}" for n in order]
            )
    table(["Kind", "Class"] + short, rows)
    for title, key in (
        ("Late timers", "@sleep_late200_cpu"),
        ("Late starts", "@start200_cpu"),
    ):
        print(f"{title} over 200 µs, a second by CPU (all classes together):\n")
        table(
            ["CPU"] + short,
            [
                [cpu]
                + [
                    f"{got[n][1].get(key, {}).get(str(cpu), 0) / TRACED:.1f}"
                    for n in order
                ]
                for cpu in range(16)
            ],
        )
    print(
        "Late starts over 200 µs a second, by the class of the late thread and by"
        " what the CPU switched away from to start it:\n"
    )
    behind = {}
    for n in order:
        c = behind[n] = collections.Counter()
        for key, v in got[n][1]["@start200_behind"].items():
            comm, prev, _ = key.rsplit(",", 2)
            c[cls(comm), cls(prev)] += v
    keys = sorted({k for c in behind.values() for k in c})
    table(
        ["Late thread", "On the CPU before"] + short,
        [
            list(k) + [f"{behind[n][k] / TRACED:.1f}" for n in order]
            for k in keys
            if max(behind[n][k] for n in order) >= TRACED / 10
        ],
    )
    print("Rows under 0.1 a second in every run are left out.\n")
    print("### (d): S and E by traced pair\n")
    rows = []
    s3 = [
        med(got[f"p3-r{k}-5000-R1"][0]["s1"]) - med(got[f"p3-r{k}-5000-R"][0]["s1"])
        for k in ROUNDS
    ]
    rows.append(["S of part 3 (sessions over 1 ms)"] + [f"{v:g}" for v in s3])
    rows.append(["S of part 2, same round"] + [f"{v:g}" for v in s_part2])
    for kind, key in (
        ("late timer", "@sec_sleep500"),
        ("late start", "@sec_start500"),
    ):
        for c in ("all", *CLASSES):
            e = []
            for k in ROUNDS:
                a, b = (
                    med(seconds_over(got[f"p3-r{k}-5000-{arm}"][1].get(key, {}))[c])
                    for arm in ("R", "R1")
                )
                e.append(f"{b - a:g}")
            rows.append([f"E, {kind}, {c}"] + e)
    table(["R1 less R, median second", "Pair 1", "Pair 2", "Pair 3"], rows)


def report(guest):
    runs = load(guest)
    report_binaries(guest)
    report_checks(runs, guest / "raw" / "trn47")
    report_runs(runs)
    report_part1(runs)
    s_part2 = report_part2(runs, guest)
    report_part3(runs, guest, s_part2)


if __name__ == "__main__":
    if sys.argv[1:2] == ["tables"] and len(sys.argv) == 4:
        tables(Path(sys.argv[2]), Path(sys.argv[3]))
    elif sys.argv[1:2] == ["report"] and len(sys.argv) == 3:
        report(Path(sys.argv[2]))
    else:
        sys.exit(__doc__)
