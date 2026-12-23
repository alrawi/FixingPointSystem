# SPDX-License-Identifier: GPL-3.0-only
"""Parsers for the output of `fps-agent run`: the log and the snapshot lines."""

from __future__ import annotations

import json
import re
from dataclasses import dataclass, field
from datetime import datetime
from itertools import pairwise
from pathlib import Path
from typing import Any

BOUND = re.compile(
    r"backend af_xdp bound port (?P<port>\S+) interface (?P<interface>\S+) "
    r"attach (?P<attach>\S+) queues (?P<queues>\S*) xdp_driver_mode (?P<mode>\S+)"
    r"(?: lane_queues (?P<lane_queues>\S+) rx_only (?P<rx_only>\S+))?"
)
GUARD = re.compile(r"memory guard: (?P<text>.*)")
# The end of run line of the guard (`MemoryReport::line` in engine/fps-agent/src/memory.rs):
#   ceiling C session sides of K KiB (budget B MiB of A MiB available), peak live P,
#   refused R (ceiling .., memory pressure .., of them accepts .., never started ..), N probes,
#   least available L MiB
# `refused R (` follows `peak live P,` only there. The start line has no `refused`, the
# cause line reads `refused R session sides,`, and the plan warning says `never start`.
# R counts every side that the guard refused or never started.
GUARD_REFUSED = re.compile(r"peak live \d+, refused (?P<n>\d+) \(")
# Each figure of the end line is read on its own, so a field that a later agent adds
# between them (`process memory N` since bug #772) or after them cannot hide the rest.
GUARD_END_FIELDS = {
    "budget": re.compile(r"budget (\d+) MiB of \d+ MiB available"),
    "available": re.compile(r"budget \d+ MiB of (\d+) MiB available"),
    "peak": re.compile(r"peak live (\d+)"),
    "refused": re.compile(r"refused (\d+) \("),
}
GUARD_LEAST = re.compile(r"least available (?P<least>\d+) MiB")
GUARD_SIDE = re.compile(r"session sides of (?P<kib>\d+) KiB")
NSTAT_KEYS = ("TcpExtListenOverflows", "TcpExtListenDrops")
LANE = re.compile(r"datapath lane (?P<n>\d+) (?P<rest>.*)")
LANE_PAIR = re.compile(r"([a-z][a-z_ ]*?) (\d+)")
SUMMARY = re.compile(
    r"fps-agent: (?P<side>client|server) sessions attempted (?P<attempted>\d+) "
    r"succeeded (?P<succeeded>\d+) failed (?P<failed>\d+)"
)
VERDICT = re.compile(r"fps-agent: verdict (?P<verdict>\w+)")
# The start line of AGT-33: "jemalloc <version>, dirty decay ..." or "system".
ALLOCATOR = re.compile(r"fps-agent: allocator (?P<text>.+)")
# TRN-41: the AF_XDP backend writes `fps-agent: stack second T key value key value ...`
# once a second. The keys are whatever the agent adds, so they are read as pairs.
STACK = re.compile(r"fps-agent: stack second (?P<rest>.*)")
STACK_PAIR = re.compile(r"([a-z][a-z0-9_]*) (-?\d+(?:\.\d+)?)")
# Keys of the stack second line that are totals since the start (run.rs, transport.rs):
# the SYNs that the server host dropped at a full backlog, and the sessions that the
# hub reset because the queue of their call was full, and (TRN-46) the sessions that
# the lanes handed to the queue of a call and the offers that found it full. The
# largest value over the lines is the count of the run. An agent from before TRN-46
# prints no accept_handed and no accept_full, which leaves them out of the record.
STACK_TOTALS = (
    "syn_dropped_backlog",
    "hub_reset_queue_full",
    "accept_handed",
    "accept_full",
)
# The share of the offered rate below which a second of the steady phase is low, and
# the low seconds in a row that make an overload event (QA-06 round 5, TRN-41).
LOW_SHARE = 0.90
LOW_RUN = 3
# The held reading of a concurrency level (QA-14): the share of the level that the
# server side must hold, and the seconds of the steady phase that are not read.
HELD_SHARE = 0.999
HELD_SKIP = 2.0
# `fps-agent run` writes one snapshot line this often, and a line holds for each worker its
# newest snapshot, which can be one interval old.
SNAPSHOT_INTERVAL = 1.0


@dataclass
class AgentLog:
    """What the agent reports about a run on standard error."""

    bound: list[dict[str, Any]] = field(default_factory=list)
    lanes: int = 0
    lanes_panicked: int = 0
    # What the agent printed for each lane, as `key: number`. Today the agent
    # prints tcp frames and the UDP counters only. A key that a later agent adds
    # (other_dropped, vlan_dropped, ...) lands here without a code change.
    lane_stats: list[dict[str, Any]] = field(default_factory=list)
    totals: dict[str, dict[str, int]] = field(default_factory=dict)
    verdict: str = ""
    # What the start line of AGT-33 names; "" from an agent without one.
    allocator: str = ""
    warnings: list[str] = field(default_factory=list)
    # The `memory guard: ...` lines of the agent (bug #754), verbatim.
    memory_guard: list[str] = field(default_factory=list)
    # The `stack second` lines (TRN-41): how many, and the last one as `key: number`.
    # The lines themselves stay in the agent log that is published.
    stack_seconds: int = 0
    stack_last: dict[str, float] = field(default_factory=dict)
    # The largest value of each key of STACK_TOTALS over the stack second lines, and
    # the second of the first line that counts a SYN dropped at a full backlog.
    stack_totals: dict[str, int] = field(default_factory=dict)
    syn_drop_second: float | None = None

    def xdp_modes(self) -> dict[str, str]:
        """The reported `xdp_driver_mode` of each port, by port name."""
        return {b["port"]: b["xdp_driver_mode"] for b in self.bound}


def _isnum(text: str) -> bool:
    try:
        float(text)
    except ValueError:
        return False
    return True


def _numbers(text: str | None) -> list[int]:
    """`0,1,2` or `none` as a list of queue numbers."""
    if not text or text == "none":
        return []
    return [int(part) for part in text.split(",") if part.isdigit()]


def _rx_only(text: str | None) -> list[dict[str, Any]]:
    """`8:copy,9:zerocopy` or `none` as queue and mode pairs."""
    out: list[dict[str, Any]] = []
    if not text or text == "none":
        return out
    for part in text.split(","):
        number, _, mode = part.partition(":")
        if number.isdigit():
            out.append({"queue": int(number), "mode": mode})
    return out


def parse_nstat(text: str) -> dict[str, int]:
    """`nstat -az` lines `Name value rate` of the keys in NSTAT_KEYS."""
    out: dict[str, int] = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[0] in NSTAT_KEYS and parts[1].isdigit():
            out[parts[0].removeprefix("TcpExt")] = int(parts[1])
    return out


def nstat_delta(before: dict[str, int], after: dict[str, int]) -> dict[str, int]:
    """What the counters gained during a level. A missing key counts as 0."""
    return {
        k: after.get(k, 0) - before.get(k, 0) for k in sorted(set(before) | set(after))
    }


def parse_log(text: str) -> AgentLog:
    """Reads the log lines of one agent process."""
    log = AgentLog()
    for line in text.splitlines():
        if (m := BOUND.search(line)) is not None:
            queues = [q for q in m["queues"].split(",") if q]
            lane_queues = _numbers(m["lane_queues"])
            rx_only = _rx_only(m["rx_only"])
            log.bound.append(
                {
                    "port": m["port"],
                    "interface": m["interface"],
                    "attach": m["attach"],
                    "queue_modes": queues,
                    "queues": len(queues),
                    "zero_copy_queues": sum(1 for q in queues if q == "zerocopy"),
                    "xdp_driver_mode": m["mode"],
                    # The queues that the lanes use, and the receive only queues
                    # that the agent opens beside them (AGT-31). An agent from
                    # before reports neither, and then every queue is a lane queue.
                    "lane_queues": lane_queues,
                    "rx_only": rx_only,
                    "rx_queues": (
                        len(lane_queues) + len(rx_only)
                        if m["lane_queues"] is not None
                        else len(queues)
                    ),
                    "reports_queue_numbers": m["lane_queues"] is not None,
                }
            )
        elif (m := LANE.search(line)) is not None:
            log.lanes += 1
            panicked = "panicked" in m["rest"]
            if panicked:
                log.lanes_panicked += 1
            stats: dict[str, Any] = {"lane": int(m["n"]), "panicked": panicked}
            for key, value in LANE_PAIR.findall(m["rest"]):
                stats[key.strip().replace(" ", "_")] = int(value)
            log.lane_stats.append(stats)
        elif (m := SUMMARY.search(line)) is not None:
            log.totals[m["side"]] = {
                "attempted": int(m["attempted"]),
                "succeeded": int(m["succeeded"]),
                "failed": int(m["failed"]),
            }
        elif (m := VERDICT.search(line)) is not None:
            log.verdict = m["verdict"]
        elif (m := ALLOCATOR.search(line)) is not None:
            log.allocator = m["text"].strip()
        elif (m := STACK.search(line)) is not None:
            log.stack_seconds += 1
            rest = m["rest"].split(None, 1)
            log.stack_last = (
                {"second": float(rest[0])} if rest and _isnum(rest[0]) else {}
            )
            for key, value in STACK_PAIR.findall(rest[1] if len(rest) > 1 else ""):
                log.stack_last[key] = float(value)
            for key in STACK_TOTALS:
                if key in log.stack_last:
                    n = int(log.stack_last[key])
                    log.stack_totals[key] = max(log.stack_totals.get(key, 0), n)
            if (
                log.syn_drop_second is None
                and log.stack_last.get("syn_dropped_backlog", 0) > 0
            ):
                log.syn_drop_second = log.stack_last.get("second")
        elif (m := GUARD.search(line)) is not None:
            log.memory_guard.append(m["text"].strip())
        elif "warning:" in line:
            log.warnings.append(line.strip())
    return log


def guard_refused(lines: list[str]) -> int:
    """Session sides that the memory guards of a level refused or never started."""
    return sum(int(m["n"]) for t in lines if (m := GUARD_REFUSED.search(t)))


def guard_figures(line: str) -> dict[str, int] | None:
    """The numbers of one end of run guard line, or None for any other guard line.

    `least_available_mib` is absent from a line of an agent that does not print it.
    """
    found = {k: rx.search(line) for k, rx in GUARD_END_FIELDS.items()}
    if any(m is None for m in found.values()):
        return None
    out = {k: int(m[1]) for k, m in found.items() if m is not None}
    if (least := GUARD_LEAST.search(line)) is not None:
        out["least_available_mib"] = int(least["least"])
    if (side := GUARD_SIDE.search(line)) is not None:
        out["side_kib"] = int(side["kib"])
    out["available_mib"] = out.pop("available")
    out["budget_mib"] = out.pop("budget")
    out["peak_live"] = out.pop("peak")
    return out


def memory_per_side(by_side: dict[str, list[str]]) -> dict[str, Any] | None:
    """The memory that a held session side cost in one level, from the guard lines.

    Per process: the memory available at its start, less the least available,
    over its peak live sides. The processes share one host, so the level takes
    the largest start, the smallest least and the sum of the peaks (the kernel
    arm holds one side in each process, the AF_XDP agent both in one). Memory is
    read in MiB, so a level with few sides has a coarse figure. None when no
    process printed an end line with a least available figure.
    """
    procs: dict[str, dict[str, Any]] = {}
    for side, lines in by_side.items():
        for line in lines:
            f = guard_figures(line)
            if f is None or "least_available_mib" not in f:
                continue
            drop = f["available_mib"] - f["least_available_mib"]
            procs[side] = {
                **f,
                "drop_mib": drop,
                "kib_per_side": (drop * 1024 / f["peak_live"])
                if f["peak_live"]
                else None,
            }
    if not procs:
        return None
    start = max(p["available_mib"] for p in procs.values())
    least = min(p["least_available_mib"] for p in procs.values())
    peak = sum(p["peak_live"] for p in procs.values())
    drop = start - least
    return {
        "available_mib": start,
        "least_available_mib": least,
        "peak_live": peak,
        "drop_mib": drop,
        "kib_per_side": (drop * 1024 / peak) if peak else None,
        "refused": sum(p["refused"] for p in procs.values()),
        "processes": procs,
    }


@dataclass
class Snapshot:
    """One snapshot line, reduced to what the benchmarks use."""

    sequence: int
    time: float
    phase: str
    final: bool
    counters: dict[tuple[str, str], float]
    gauges: dict[tuple[str, str], float]
    # sessions.failed by side and reason
    reasons: dict[str, dict[str, int]] = field(default_factory=dict)


def _epoch(text: str) -> float:
    """Parses an RFC 3339 time with up to nanosecond digits."""
    text = text.replace("Z", "+00:00")
    match = re.match(r"(.*\.\d{6})\d*(.*)", text)
    if match:
        text = match.group(1) + match.group(2)
    return datetime.fromisoformat(text).timestamp()


def parse_snapshots(text: str) -> list[Snapshot]:
    """Reads the JSON lines of the run output.

    A counter is keyed by (metric, side) and sums over the other labels. A gauge
    is keyed the same way and sums too, so `sessions.concurrent` is the number of
    open sessions of the side.
    """
    out: list[Snapshot] = []
    for line in text.splitlines():
        if not line.strip():
            continue
        doc = json.loads(line)
        counters: dict[tuple[str, str], float] = {}
        gauges: dict[tuple[str, str], float] = {}
        reasons: dict[str, dict[str, int]] = {}
        for c in doc.get("counters", []):
            labels = c.get("labels", {})
            key = (c["metric"], labels.get("side", ""))
            if c["metric"] == "sessions.failed" and "count" in c:
                by = reasons.setdefault(labels.get("side", ""), {})
                reason = labels.get("reason", "unknown")
                by[reason] = by.get(reason, 0) + int(c["count"])
            if "count" in c:
                counters[key] = counters.get(key, 0.0) + float(c["count"])
            elif "gauge" in c:
                gauges[key] = gauges.get(key, 0.0) + float(c["gauge"])
        out.append(
            Snapshot(
                sequence=int(doc.get("sequence", 0)),
                time=_epoch(doc["time"]),
                phase=doc.get("phase", ""),
                final=bool(doc.get("isFinal", False)),
                counters=counters,
                gauges=gauges,
                reasons=reasons,
            )
        )
    return out


def load_snapshots(path: Path) -> list[Snapshot]:
    return parse_snapshots(path.read_text(encoding="utf-8"))


def steady_window(
    snaps: list[Snapshot], phase: str = "steady"
) -> tuple[Snapshot, Snapshot] | None:
    """The first and the last snapshot labelled with the steady phase.

    The window holds no ramp and no drain: a snapshot of the last second of the
    ramp would pull the mean below the offered load. Two snapshots are the
    least that make an interval.
    """
    inside = [s for s in snaps if s.phase == phase]
    if len(inside) < 2:
        return None
    return inside[0], inside[-1]


def rate(window: tuple[Snapshot, Snapshot], metric: str, side: str) -> float | None:
    """The mean increase per second of a counter over the window."""
    first, last = window
    span = last.time - first.time
    if span <= 0:
        return None
    key = (metric, side)
    return (last.counters.get(key, 0.0) - first.counters.get(key, 0.0)) / span


def peak_gauge(snaps: list[Snapshot], metric: str, side: str) -> float:
    """The largest value of a gauge over the whole run."""
    return max((s.gauges.get((metric, side), 0.0) for s in snaps), default=0.0)


def final_counter(snaps: list[Snapshot], metric: str, side: str) -> float:
    if not snaps:
        return 0.0
    return snaps[-1].counters.get((metric, side), 0.0)


def failed_reasons(snaps: list[Snapshot], side: str = "client") -> dict[str, int]:
    """The failed sessions of the run by reason label, nonzero reasons only."""
    out: dict[str, int] = {}
    if not snaps:
        return out
    return {reason: n for reason, n in snaps[-1].reasons.get(side, {}).items() if n > 0}


def level_metrics(snaps: list[Snapshot]) -> dict[str, float | None]:
    """The measures of one level, from the client side."""
    window = steady_window(snaps)
    side = "client"
    attempted = final_counter(snaps, "sessions.attempted", side)
    failed = final_counter(snaps, "sessions.failed", side)
    result: dict[str, float | None] = {
        "attempted": attempted,
        "succeeded": final_counter(snaps, "sessions.succeeded", side),
        "failed": failed,
        "failed_ratio": (failed / attempted) if attempted else None,
        "peak_concurrent": peak_gauge(snaps, "sessions.concurrent", side),
        "steady_seconds": None,
        "sessions_per_s": None,
        "gbps": None,
        "handshakes_per_s": None,
    }
    if window is None:
        return result
    result["steady_seconds"] = window[1].time - window[0].time
    result["sessions_per_s"] = rate(window, "sessions.succeeded", side)
    tx = rate(window, "bytes.tx", side)
    rx = rate(window, "bytes.rx", side)
    if tx is not None and rx is not None:
        result["gbps"] = (tx + rx) * 8 / 1e9
    result["handshakes_per_s"] = rate(window, "tls.handshakes", side)
    return result


def phase_span(snaps: list[Snapshot], phase: str) -> tuple[float, float] | None:
    """The times of the first and the last snapshot labelled with a phase, or None."""
    times = [s.time for s in snaps if s.phase == phase]
    return (times[0], times[-1]) if times else None


def second_rates(
    snaps: list[Snapshot], metric: str, side: str, span: tuple[float, float]
) -> list[tuple[float, float]]:
    """The increase per second of a counter between each two snapshots in a row.

    Both snapshots of a pair lie in `span` (wall clock times, with 10 ms for the
    jitter of the snapshot clock). The span comes from the phases of the client
    side, so the server process of the kernel arm, which starts first and labels
    its snapshots by its own clock, is read over the seconds of the client's load.
    Each entry is the time of the first snapshot of the pair and the rate. The
    agent writes one snapshot a second, so each entry is one second.
    """
    lo, hi = span[0] - 0.01, span[1] + 0.01
    out: list[tuple[float, float]] = []
    key = (metric, side)
    for a, b in pairwise(snaps):
        if a.time < lo or b.time > hi:
            continue
        gap = b.time - a.time
        if gap <= 0:
            continue
        out.append(
            (a.time, (b.counters.get(key, 0.0) - a.counters.get(key, 0.0)) / gap)
        )
    return out


def low_seconds(
    rates: list[float], offered: float, share: float = LOW_SHARE
) -> tuple[int, int]:
    """How many seconds completed below `share` of the offered rate, and the longest row of them."""
    count = longest = row = 0
    for r in rates:
        if r < share * offered:
            count += 1
            row += 1
            longest = max(longest, row)
        else:
            row = 0
    return count, longest


def server_seconds(
    server: list[Snapshot], client: list[Snapshot], offered: float
) -> dict[str, Any]:
    """The seconds of the steady phase that the server side completed, against the offered rate.

    The steady phase is the one of the client snapshots (`client`; on AF_XDP both
    lists are the one file). `seconds` is how many seconds were read (0 when there is
    no steady phase or the snapshots carry no server side), `below` how many completed
    below 90% of the offered rate, `longest` the longest row of them, and `event`
    whether a row reached three seconds.
    """
    span = phase_span(client, "steady")
    has_server = any(("sessions.succeeded", "server") in s.counters for s in server)
    rates = (
        [r for _, r in second_rates(server, "sessions.succeeded", "server", span)]
        if span and has_server
        else []
    )
    below, longest = low_seconds(rates, offered)
    return {
        "seconds": len(rates),
        "below": below,
        "longest": longest,
        "event": longest >= LOW_RUN,
        "min_share": (min(rates) / offered) if rates and offered else None,
    }


def overload_check(
    server: list[Snapshot],
    client: list[Snapshot],
    level: float,
    recover: float,
    after: str = "recovery",
    step: str = "step",
) -> dict[str, Any]:
    """Whether a run with the overload step returned (TRN-41).

    The step ends at the first client snapshot of the phase `after`, and the load at
    its last one. Every second from `recover` seconds after the end of the step (half
    a second earlier, for the jitter of the snapshot clock) to the end of the load must
    complete at least 90% of the level on the server side. `low` lists the offsets from
    the end of the step of the seconds below it. A run with no second to check did not
    return.
    """
    span = phase_span(client, after)
    if span is None or phase_span(client, step) is None:
        return {"returned": False, "checked": 0, "low": [], "min_share": None,
                "reason": f"no snapshot of the phases {step!r} and {after!r}"}  # fmt: skip
    start = span[0]
    rates = [
        (t - start, r)
        for t, r in second_rates(server, "sessions.succeeded", "server", span)
        if t - start >= recover - 0.5
    ]
    low = [round(off, 1) for off, r in rates if r < LOW_SHARE * level]
    return {
        "returned": bool(rates) and not low,
        "checked": len(rates),
        "low": low,
        "min_share": (min(r for _, r in rates) / level) if rates and level else None,
        "reason": "" if rates else "no second of the server side to check",
    }


def held_reading(
    server: list[Snapshot], client: list[Snapshot], level: float
) -> dict[str, float | None]:
    """Whether the server side held a concurrency level (QA-14).

    The phases are those of the client snapshots, and the server snapshots are read by
    their time, as in `server_seconds` (on AF_XDP both lists are the one file).
    `held_low` is the lowest `sessions.concurrent` of the server side over the snapshots
    of the steady phase after its first HELD_SKIP seconds (with half a second for the
    jitter of the snapshot clock). `held_after_seconds` counts from the start of the
    client, one snapshot interval before its first line, to the first server snapshot
    that holds HELD_SHARE of the level. `offered_share` is the share of the level that
    the client had started at its first snapshot of the steady phase. A figure that the
    lines do not give is None.
    """
    key = ("sessions.concurrent", "server")
    steady = [s for s in client if s.phase == "steady"]
    low: float | None = None
    share: float | None = None
    after: float | None = None
    if steady and level:
        share = steady[0].counters.get(("sessions.attempted", "client"), 0.0) / level
    if steady and any(key in s.gauges for s in server):
        lo = steady[0].time + HELD_SKIP - 0.5
        hi = steady[-1].time + 0.01
        # A line without the gauge holds no session.
        low = min((s.gauges.get(key, 0.0) for s in server if lo <= s.time <= hi),
                  default=None)  # fmt: skip
    if client:
        start = client[0].time - SNAPSHOT_INTERVAL
        after = next(
            (
                round(s.time - start, 1)
                for s in server
                if s.gauges.get(key, 0.0) >= HELD_SHARE * level
            ),
            None,
        )
    return {"held_low": low, "held_after_seconds": after, "offered_share": share}
