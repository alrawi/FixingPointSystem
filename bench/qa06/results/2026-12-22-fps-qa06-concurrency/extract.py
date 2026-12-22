# SPDX-License-Identifier: GPL-3.0-only
"""Figures of the QA-14 guest session of 2026-12-22, read from the committed raw files.

    python3 -I extract.py report .    prints the tables of README.md
    python3 -I extract.py files .     writes lines.txt.gz and seconds.tsv.gz

The held reading is recomputed with `qa06_parse.held_reading` of this checkout and
compared with the record that the runner wrote.
"""

from __future__ import annotations

import gzip
import json
import re
import sys
from datetime import datetime, timezone
from itertools import pairwise
from pathlib import Path
from typing import Any

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

import qa06_parse as parse

# Intervals shorter than this are no second: the last line of a run follows early.
SHORTEST = 0.5
UTC = timezone.utc
PAIR = re.compile(r"([a-z][a-z0-9_]*) (-?\d+(?:\.\d+)?)")


def text_of(path: Path) -> str:
    return gzip.decompress(path.read_bytes()).decode(errors="replace")


class Run:
    """One run of the session: its record, its snapshot lines and its agent logs."""

    def __init__(self, root: Path, name: str, exit_code: int) -> None:
        self.name, self.exit_code = name, exit_code
        base = root / name
        self.backend = "kernel" if (base / "kernel.json").is_file() else "af_xdp"
        doc = json.loads((base / f"{self.backend}.json").read_text(encoding="utf-8"))
        (self.rec,) = doc["runs"]
        self.diagnostic = bool(doc["diagnostic"])
        self.sides = ["client", "server"] if self.backend == "kernel" else ["both"]
        self.snaps: dict[str, list[parse.Snapshot]] = {}
        self.logs: dict[str, list[str]] = {}
        for side in self.sides:
            jsonl, log = self.rec["files"][side]
            folder = base / self.backend
            self.snaps[side] = parse.parse_snapshots(text_of(folder / f"{jsonl}.gz"))
            self.logs[side] = text_of(folder / f"{log}.gz").splitlines()
        self.client = self.snaps[self.sides[0]]
        self.server = self.snaps[self.sides[-1]]
        self.stack: list[dict[str, float]] = []
        for line in self.logs[self.sides[0]]:
            if "fps-agent: stack second " in line:
                rest = line.split("stack second ", 1)[1].split(" ", 1)
                values = {k: float(v) for k, v in PAIR.findall(rest[1])}
                self.stack.append({"second": float(rest[0]), **values})

    def check(self) -> None:
        """The record of the runner holds the held reading that the lines give."""
        again = parse.held_reading(self.server, self.client, self.rec["level"])
        for key, value in again.items():
            if value != self.rec[key]:
                raise SystemExit(f"{self.name}: {key} {self.rec[key]} != {value}")

    def reasons(self, side: str) -> str:
        snaps = self.client if side == "client" else self.server
        found = parse.failed_reasons(snaps, side)
        return ", ".join(f"{k} {v:,}" for k, v in sorted(found.items())) or "none"

    def at(self, second: float) -> dict[str, float]:
        """The last stack second line at or before `second`."""
        return [s for s in self.stack if s["second"] <= second + 0.01][-1]

    def rate(self, key: str, lo: float, hi: float) -> float:
        """The gain of a nanosecond total between two lines, in seconds a second."""
        a, b = self.at(lo), self.at(hi)
        return (b[key] - a[key]) / 1e9 / (b["second"] - a["second"])

    def closes_peak(self, side: str) -> float:
        """The most sessions a second that one side completed between two lines."""
        snaps = self.client if side == "client" else self.server
        key = ("sessions.succeeded", side)
        return max(
            (b.counters.get(key, 0.0) - a.counters.get(key, 0.0)) / (b.time - a.time)
            for a, b in pairwise(snaps)
            if b.time - a.time >= SHORTEST
        )


def load(here: Path) -> list[Run]:
    root = here / "raw" / "qa14"
    runs = []
    for line in (root / "exits.txt").read_text(encoding="utf-8").splitlines():
        name, code = line.split(" exit=")
        runs.append(Run(root, name, int(code)))
    return runs


def table(head: list[str], rows: list[list[str]]) -> None:
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for row in rows:
        print("| " + " | ".join(row) + " |")
    print()


def n(value: float | None) -> str:
    return "n/a" if value is None else f"{value:,.0f}"


def clock(epoch: float) -> str:
    return datetime.fromtimestamp(epoch, UTC).strftime("%H:%M:%S")


def report(here: Path) -> None:
    runs = load(here)
    for run in runs:
        run.check()
    root = here / "raw" / "qa14"
    print("### Run checks\n")
    first = min(s.time for r in runs for s in r.client)
    last = max(s.time for r in runs for s in r.client)
    ticks = [x.split("\t") for x in (root / "steal.tsv").read_text().splitlines()[1:]]
    stolen = int(ticks[-1][2]) - int(ticks[0][2])
    total = int(ticks[-1][3]) - int(ticks[0][3])
    print(
        f"- {len(runs)} runs in `exits.txt`, in this order: {', '.join(r.name for r in runs)}."
    )
    print(f"- First to last snapshot: {clock(first)} to {clock(last)} UTC.")
    print(
        f"- Steal over `steal.tsv`: {stolen} ticks of {total} ({100 * stolen / total:.3f}%), {len(ticks)} samples."
    )
    settings = sorted({x.split("stack settings ")[1] for r in runs for s in r.sides
                       for x in r.logs[s] if "stack settings " in x})  # fmt: skip
    for text in settings:
        print(f"- AF_XDP settings line: `{text}`.")
    lanes = sorted({r.rec["lanes"] for r in runs if r.backend == "af_xdp"})
    print(
        f"- Lanes of the AF_XDP runs: {lanes}. Workers of every run: {sorted({r.rec['workers'] for r in runs})}.\n"
    )
    print("### Verdicts and the held reading\n")
    rows = []
    for r in runs:
        rec = r.rec
        after = rec["held_after_seconds"]
        rows.append([
            r.name, "yes" if rec["passed"] else "NO",
            f"{rec['verdict']}, {r.exit_code}" + (", diagnostic" if r.diagnostic else ""),
            f"{rec['ramp']}", r.reasons("client"), r.reasons("server"),
            f"{100 * rec['metrics']['failed_ratio']:.4f}%", n(rec["held_low"]),
            "never" if after is None else f"{after:g}",
            f"{100 * rec['offered_share']:.2f}%" + (" (offer bound)" if rec["offer_bound"] else ""),
        ])  # fmt: skip
    table(["Run", "Passed", "Agent verdict, exit", "Ramp s", "Failed, client", "Failed, server",
           "Failed ratio", "held_low", "Held after s", "Started at end of ramp"], rows)  # fmt: skip
    print("### Drops, resets and closes\n")
    rows = []
    for r in runs:
        stack = ["n/a"] * 6
        if r.stack:
            end = r.rec["ramp"] + 10
            totals = r.rec["stack_totals"]
            dropped = r.stack[-1]["handoff_dropped"]
            before = r.at(end)["handoff_dropped"]
            stack = [
                n(totals["syn_dropped_backlog"]), n(totals["accept_full"]),
                n(totals["hub_reset_queue_full"]), n(before), n(dropped - before),
                n(max(s["client_syn_sent"] for s in r.stack)),
            ]  # fmt: skip
        rows.append(
            [r.name, *stack, n(r.closes_peak("client")), n(r.closes_peak("server"))]
        )
    table(["Run", "syn_dropped_backlog", "accept_full", "hub_reset_queue_full",
           "handoff_dropped, opening and hold", "handoff_dropped, close", "Most in SYN-SENT",
           "Peak closes/s, client", "Peak closes/s, server"], rows)  # fmt: skip
    print("### Memory, CPU and steal\n")
    rows = []
    for r in runs:
        rec = r.rec
        mem = rec["memory"]
        rows.append([
            r.name, f"{mem['kib_per_side']:.1f}", n(mem["peak_live"]), n(mem["refused"]),
            n(mem["least_available_mib"]), f"{rec['cpu']['busy_pct']:g}", f"{rec['cpu']['steal_pct']:g}",
        ])  # fmt: skip
    table(["Run", "KiB per side", "Peak live sides", "Refused", "Least available MiB",
           "Guest CPU busy %", "Steal %"], rows)  # fmt: skip
    print("### Lane CPU and run queue waits (AF_XDP)\n")
    print(
        "Ramp: from the start to the last `stack second` line of the ramp. Hold: from 2 s after the ramp to 10 s after it.\n"
    )
    rows = []
    for r in runs:
        if not r.stack:
            continue
        ramp = r.rec["ramp"]
        cells = [r.name]
        for key in (
            "lane_cpu_ns",
            "lane_runq_wait_ns",
            "sworker_runq_wait_ns",
            "cworker_runq_wait_ns",
        ):
            cells += [
                f"{r.rate(key, 0, ramp):.2f} / {r.rate(key, ramp + 2, ramp + 10):.2f}"
            ]
        rows.append(cells)
    table(["Run", "Lane CPU, vCPU (ramp / hold)", "Lane rq wait, s/s", "Server worker rq wait, s/s",
           "Client worker rq wait, s/s"], rows)  # fmt: skip
    print("### Memory guard lines\n")
    for r in runs:
        for side, lines in r.rec["memory_guard_by_side"].items():
            print(f"- {r.name} {side}: `{lines[-1]}`")


def files(here: Path) -> None:
    """lines.txt.gz and seconds.tsv.gz."""
    lines: list[str] = []
    seconds = ["run\tside\tsequence\tphase\tconcurrent\tattempted\tsucceeded\tfailed"]
    keep = ("stack settings", "datapath lane", "stack lane ", "sessions attempted",
            "memory guard:", "criterion", "verdict")  # fmt: skip
    for r in load(here):
        for side in r.sides:
            log = r.logs[side]
            lines.append(f"== {r.name} {side}")
            lines += [x for x in log if any(k in x for k in keep)]
            end = r.rec["ramp"] + 10
            for mark in ("stack second ", "stack lock lane "):
                for at in (r.rec["ramp"], end):
                    lines += [x for x in log if f"{mark}" in x and f" {at}.000 " in x]
                if last := [x for x in log if mark in x]:
                    lines += last[-1:] if mark == "stack second " else last[-16:]
        for side, snaps in (("client", r.client), ("server", r.server)):
            for s in snaps:
                values = [
                    s.gauges.get(("sessions.concurrent", side), 0.0),
                    *(s.counters.get((f"sessions.{m}", side), 0.0)
                      for m in ("attempted", "succeeded", "failed")),
                ]  # fmt: skip
                cells = [
                    r.name,
                    side,
                    str(s.sequence),
                    s.phase or "-",
                    *(f"{v:.0f}" for v in values),
                ]
                seconds.append("\t".join(cells))
    for name, content in (("lines.txt.gz", lines), ("seconds.tsv.gz", seconds)):
        (here / name).write_bytes(
            gzip.compress(("\n".join(content) + "\n").encode(), mtime=0)
        )


def main(argv: list[str]) -> None:
    commands: dict[str, Any] = {"report": report, "files": files}
    if len(argv) != 2 or argv[0] not in commands:
        raise SystemExit(__doc__)
    commands[argv[0]](Path(argv[1]).resolve())


if __name__ == "__main__":
    main(sys.argv[1:])
