# SPDX-License-Identifier: GPL-3.0-only
"""Refined rungs: the second step of the run that TRN-31 is decided on.

The first pass measures the ladders. For each backend and benchmark it leaves a
best sustained level and the lowest level above it that no run passed. The real
limit lies between the two, and the ladders are coarse (20% to 100% apart). This
module reads the first pass and lists extra rungs between the two, so that
adjacent rungs are at most 10% apart. The second pass runs them and the summary
compares the backends on the union of both passes.
"""

from __future__ import annotations

import json
import math
from itertools import pairwise
from pathlib import Path
from typing import Any

import qa06_parse as parse
import qa06_report as report

MAX_GAP = 0.10
REFINE_BENCHMARKS = ("session_rate", "concurrency")
# The ladders that a run extends upward while a backend passes their top rung.
EXTEND_BENCHMARKS = REFINE_BENCHMARKS
EXTEND_STEP = 0.10


def next_rung(top: float, step: float = EXTEND_STEP) -> float:
    """The whole number level above `top` that is at most `step` higher (at least one more).

    Rounded down, so the step never goes over `step`. Levels below ten have no whole
    number that is at most 10% higher, and take one more.
    """
    return float(max(math.floor(top * (1.0 + step)), math.floor(top) + 1))


def rungs_between(low: float, high: float, max_gap: float = MAX_GAP) -> list[float]:
    """The whole number rungs strictly between `low` and `high` that leave no gap above `max_gap`.

    Equal ratio steps. Empty when `high` is at most `max_gap` above `low`.
    """
    if low <= 0 or high <= low * (1.0 + max_gap):
        return []
    # Aim a little under the gap, so that rounding cannot push a step over it.
    aim = 1.0 + max_gap * 0.99
    segments = max(2, math.ceil(math.log(high / low) / math.log(aim)))
    while True:
        rungs = sorted(
            {
                float(round(low * (high / low) ** (i / segments)))
                for i in range(1, segments)
            }
            - {low, high}
        )
        points = [low, *rungs, high]
        if all(b / a <= 1.0 + max_gap for a, b in pairwise(points)):
            return rungs
        if segments > 1000:  # the whole numbers between are all there is
            return rungs
        segments += 1


def load_previous(outdir: Path, backend: str) -> dict[str, Any]:
    """Reads `<outdir>/<backend>.json` of the first pass, or stops with the reason."""
    path = outdir / f"{backend}.json"
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        raise SystemExit(f"qa06: --refine cannot read {path}: {e}") from e
    if (
        not isinstance(doc, dict)
        or doc.get("format") != report.FORMAT
        or "runs" not in doc
    ):
        raise SystemExit(
            f"qa06: --refine: {path} is not an fps-bench/v1 result document"
        )
    return doc


def carried_runs(
    doc: dict[str, Any], outdir: Path, drop_steady: bool
) -> list[dict[str, Any]]:
    """The records of the first pass, to be kept in the document of the second.

    Each says where its logs are. A record from before the memory guard figures
    gets `memory_bound` from its guard lines, and loses `passed` when it is set.
    The steady run is dropped when this pass makes one of its own.
    """
    out = []
    for r in doc["runs"]:
        if drop_steady and report.series_of(r) == "steady":
            continue
        rec = dict(r)
        rec.setdefault("carried_from", str(outdir))
        if "memory_bound" not in rec:
            rec["memory_bound"] = parse.guard_refused(rec.get("memory_guard", [])) > 0
            rec["passed"] = bool(rec["passed"]) and not rec["memory_bound"]
        out.append(rec)
    return out


def plan_bench(bench: str, runs: list[dict[str, Any]]) -> dict[str, Any]:
    """The refinement of one benchmark: the two bounding levels, the rungs between, the reason for none."""
    best = report.best_levels(bench, runs, "vcpu")
    low, high = best["sustained_level"], best["failed_above"]
    out: dict[str, Any] = {
        "bench": bench,
        "sustained_level": low,
        "failed_level": high,
        "rungs": [],
        "note": "",
    }
    if low is None:
        out["note"] = (
            "no level was sustained in the first pass, so there is nothing to refine "
            "(lower the ladder with --levels and run the first pass again)"
        )
    elif high is None:
        out["note"] = (
            f"every level above {low:g} passed or none was tried, so no failed level bounds the "
            "limit (raise the ladder with --levels and run the first pass again)"
        )
    else:
        out["rungs"] = rungs_between(low, high)
        if not out["rungs"]:
            out["note"] = f"{high:g} is already within {MAX_GAP:.0%} of {low:g}"
    return out


def plan_backend(doc: dict[str, Any], benches: list[str]) -> list[dict[str, Any]]:
    """`plan_bench` for each benchmark that the first pass of this backend ran."""
    return [
        plan_bench(b, doc["runs"])
        for b in benches
        if any(r["bench"] == b and report.series_of(r) == "vcpu" for r in doc["runs"])
    ]


def describe(plan: dict[str, Any]) -> str:
    """One line for the dry run and the log."""
    low, high = plan["sustained_level"], plan["failed_level"]
    head = (
        f"{plan['bench']}: sustained {'none' if low is None else format(low, ',g')}, "
        f"first failed {'none' if high is None else format(high, ',g')}"
    )
    if plan["rungs"]:
        points = [low, *plan["rungs"], high]
        gaps = [f"{100 * (b / a - 1):.1f}%" for a, b in pairwise(points)]
        return (
            f"{head}, rungs {', '.join(format(r, ',g') for r in plan['rungs'])} "
            f"(steps {', '.join(gaps)})"
        )
    return f"{head}, no rungs: {plan['note']}"
