# SPDX-License-Identifier: GPL-3.0-only
"""Parsers for the output of `fps-agent run`: the log and the snapshot lines."""

from __future__ import annotations

import json
import re
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path
from typing import Any

BOUND = re.compile(
    r"backend af_xdp bound port (?P<port>\S+) interface (?P<interface>\S+) "
    r"attach (?P<attach>\S+) queues (?P<queues>\S*) xdp_driver_mode (?P<mode>\S+)"
)
LANE = re.compile(r"datapath lane (?P<n>\d+) tcp frames (?P<tcp>\d+)(?P<rest>.*)")
SUMMARY = re.compile(
    r"fps-agent: (?P<side>client|server) sessions attempted (?P<attempted>\d+) "
    r"succeeded (?P<succeeded>\d+) failed (?P<failed>\d+)"
)
VERDICT = re.compile(r"fps-agent: verdict (?P<verdict>\w+)")


@dataclass
class AgentLog:
    """What the agent reports about a run on standard error."""

    bound: list[dict[str, Any]] = field(default_factory=list)
    lanes: int = 0
    lanes_panicked: int = 0
    totals: dict[str, dict[str, int]] = field(default_factory=dict)
    verdict: str = ""
    warnings: list[str] = field(default_factory=list)

    def xdp_modes(self) -> dict[str, str]:
        """The reported `xdp_driver_mode` of each port, by port name."""
        return {b["port"]: b["xdp_driver_mode"] for b in self.bound}


def parse_log(text: str) -> AgentLog:
    """Reads the log lines of one agent process."""
    log = AgentLog()
    for line in text.splitlines():
        if (m := BOUND.search(line)) is not None:
            queues = [q for q in m["queues"].split(",") if q]
            log.bound.append(
                {
                    "port": m["port"],
                    "interface": m["interface"],
                    "attach": m["attach"],
                    "queue_modes": queues,
                    "queues": len(queues),
                    "zero_copy_queues": sum(1 for q in queues if q == "zerocopy"),
                    "xdp_driver_mode": m["mode"],
                }
            )
        elif (m := LANE.search(line)) is not None:
            log.lanes += 1
            if "panicked" in m["rest"]:
                log.lanes_panicked += 1
        elif (m := SUMMARY.search(line)) is not None:
            log.totals[m["side"]] = {
                "attempted": int(m["attempted"]),
                "succeeded": int(m["succeeded"]),
                "failed": int(m["failed"]),
            }
        elif (m := VERDICT.search(line)) is not None:
            log.verdict = m["verdict"]
        elif "warning:" in line:
            log.warnings.append(line.strip())
    return log


@dataclass
class Snapshot:
    """One snapshot line, reduced to what the benchmarks use."""

    sequence: int
    time: float
    phase: str
    final: bool
    counters: dict[tuple[str, str], float]
    gauges: dict[tuple[str, str], float]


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
        for c in doc.get("counters", []):
            key = (c["metric"], c.get("labels", {}).get("side", ""))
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
            )
        )
    return out


def load_snapshots(path: Path) -> list[Snapshot]:
    return parse_snapshots(path.read_text(encoding="utf-8"))


def steady_window(
    snaps: list[Snapshot], phase: str = "steady"
) -> tuple[Snapshot, Snapshot] | None:
    """The snapshots that bound the steady phase: the last one before it and the last in it."""
    inside = [i for i, s in enumerate(snaps) if s.phase == phase]
    if not inside or inside[0] == 0:
        return None
    return snaps[inside[0] - 1], snaps[inside[-1]]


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
