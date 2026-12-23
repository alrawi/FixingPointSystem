# SPDX-License-Identifier: GPL-3.0-only
"""Result documents (fps-bench/v1) and the summary table of QA-06."""

from __future__ import annotations

import dataclasses
from typing import Any

import qa06_defs as defs
import qa06_host as hostinfo
import qa06_parse as parse

FORMAT = "fps-bench/v1"
SUITE = "qa06-kvm"
TOLERANCE = 0.10

# What each benchmark reports: the level key that holds its measure, the unit,
# and the offered load key that a level must reach to count as sustained.
MEASURES: dict[str, tuple[str, str]] = {
    "throughput": ("gbps", "Gbit/s"),
    "session_rate": ("sessions_per_s", "sessions/s"),
    "concurrency": ("peak_concurrent", "sessions"),
    "tls": ("handshakes_per_s", "handshakes/s"),
}
# The benchmark of the hold runs, whose ratio and verdict come from the levels held in them.
STEADY_BENCH = "session_rate"
# A level of an offered load sustains it when it reaches this share of it.
REACH = 0.90
# A level whose client started less than this share of the planned sessions is marked
# offer bound: the client could not offer the level (QA-06 round 5).
OFFER_SHARE = 0.97


def achieved(bench: str, metrics: dict[str, float | None]) -> float | None:
    key, _ = MEASURES[bench]
    value = metrics.get(key)
    if bench == "tls" and not value:
        # An agent that records no tls.handshakes still counts sessions.
        value = metrics.get("sessions_per_s")
    return value


def bad_exits(run: dict[str, Any]) -> dict[str, int]:
    """The processes of a level that ended with a code outside 0 and 1, by side.

    Code 1 is a verdict of fail and is a result. Anything else is a crash: a
    negative code is a signal (-9 is SIGKILL, from the OOM killer too), 137 and
    139 are the same seen through a shell, 2 is a usage error. A level with such
    a process never counts as passed, whatever its snapshots say.
    """
    codes = run.get("exit_codes") or {}
    if not codes and "exit_code" in run:
        codes = {"agent": run["exit_code"]}
    return {side: code for side, code in codes.items() if code not in (0, 1)}


def level_passed(bench: str, offered: float, run: dict[str, Any]) -> bool:
    """A level passes when the agent ended, nothing failed, and the offered load was reached."""
    if bad_exits(run):
        return False
    if run.get("memory_bound"):
        return False
    metrics = run["metrics"]
    ratio = metrics.get("failed_ratio")
    value = achieved(bench, metrics)
    if ratio is None or value is None or ratio > defs.MAX_FAILED_RATIO:
        return False
    if bench == "concurrency":
        # QA-14: reached on the client side is not held. The server side must hold the
        # level through the steady phase, and the client must not be behind its ramp.
        low, share = run.get("held_low"), run.get("offered_share")
        if low is None or low < parse.HELD_SHARE * offered:
            return False
        if share is None or ramp_offer_bound(share, run.get("ramp")):
            return False
    if bench in ("session_rate", "concurrency", "tls"):
        return value >= REACH * offered
    return True


def series_of(run: dict[str, Any]) -> str:
    """The series of a record. Records from before the series existed are `vcpu`."""
    return str(run.get("series", "vcpu"))


def run_ok(run: dict[str, Any]) -> bool:
    """A record counts as passed only when it passed, with no signal exit and no memory bound mark."""
    return (
        bool(run.get("passed")) and not run.get("memory_bound") and not bad_exits(run)
    )


def short_of_offer(share: float | None) -> bool:
    """Whether a client that started `share` of what it was asked for is offer bound."""
    return share is not None and share < OFFER_SHARE


def ramp_offer_bound(share: float | None, ramp: float | None) -> bool:
    """Whether a concurrency level is offer bound.

    `share` is what the client had started of the level at its first snapshot of the
    steady phase. A line can be one snapshot interval old, so the share is held against
    what a ramp of `ramp` seconds asked one interval earlier, level x (ramp - 1) / ramp.
    Without a ramp it is held against the level.
    """
    if share is None:
        return False
    asked = (ramp - parse.SNAPSHOT_INTERVAL) / ramp if ramp else 1.0
    return share < OFFER_SHARE * asked


def held_text(run: dict[str, Any]) -> str:
    """The held reading of a concurrency level for the line that the runner prints."""
    if run["bench"] != "concurrency":
        return ""
    return (
        f"held_low {_n(run.get('held_low'))} held after {run.get('held_after_seconds')} s "
        f"started {_share(run.get('offered_share'))} "
        + ("(offer bound) " if run.get("offer_bound") else "")
    )


def offer(planned: float | None, started: float | None) -> dict[str, Any]:
    """The share of the planned sessions that the client started, and the offer bound mark."""
    share = (started / planned) if planned and started is not None else None
    return {
        "planned_sessions": planned,
        "offered_share": share,
        "offer_bound": short_of_offer(share),
    }


def hold_event(run: dict[str, Any], backend: str) -> str:
    """Why a hold run is not held (an overload event of TRN-41), or "" when it is.

    A run is not held when the server side completed below 90% of the offered rate
    in three seconds in a row of the steady phase (`server_seconds`, from the
    snapshot files), or, on AF_XDP, when a stack second line counts a SYN dropped at
    a full backlog (`stack_totals`). A run with no second of the server side read is
    not held either, because nothing shows that it held.
    """
    reasons = []
    srv = run.get("server_seconds") or {}
    if not srv.get("seconds"):
        reasons.append("no second of the server side in the steady phase")
    elif srv.get("longest", 0) >= parse.LOW_RUN:
        reasons.append(
            f"{srv['longest']} seconds in a row of the steady phase completed below "
            f"{100 * parse.LOW_SHARE:.0f}% of the offered rate on the server side"
        )
    drops = int((run.get("stack_totals") or {}).get("syn_dropped_backlog", 0))
    if backend == "af_xdp" and drops > 0:
        at = run.get("syn_drop_second")
        reasons.append(
            f"a stack second line counts {drops} SYN(s) dropped at a full backlog"
            + ("" if at is None else f" (first at second {at:g})")
        )
    return "; ".join(reasons)


def agent_facts(target: str, runs: list[dict[str, Any]]) -> dict[str, str]:
    """The target of the agent binary and the allocator that its start lines name.

    An agent from before AGT-33 names none.
    """
    named = sorted({r["allocator"] for r in runs if r.get("allocator")})
    return {"target": target, "allocator": "; ".join(named) or "not stated"}


def agent_rows(docs: dict[str, dict[str, Any]]) -> dict[str, dict[str, str]]:
    """The agent of each backend, as its host record names it (AGT-33).

    A document from before has no such record and no entry.
    """
    return {
        backend: doc["host"]["agent"]
        for backend, doc in docs.items()
        if doc["host"].get("agent")
    }


def overload_passed(run: dict[str, Any]) -> bool:
    """A run with the overload step passes when it returned, ended well, and no guard refused."""
    check = run.get("overload_step") or {}
    return (
        bool(check.get("returned"))
        and not run.get("memory_bound")
        and not bad_exits(run)
        and not run.get("error")
    )


def series_runs(
    bench: str, runs: list[dict[str, Any]], series: str
) -> list[dict[str, Any]]:
    """The records of one benchmark in one row series.

    The refined rungs and the levels that extend a ladder belong to the ladder
    of the full series: they are levels of it, and each is repeated as often.
    """
    return [
        r
        for r in runs
        if r["bench"] == bench
        and (series_of(r) == series or (series == "vcpu" and series_of(r) == "refine"))
    ]


def level_table(
    bench: str, runs: list[dict[str, Any]], series: str = "vcpu"
) -> dict[float, dict[str, Any]]:
    """What each level of a ladder did over its repeats.

    `all_passed` says that the level passed in every repeat of the ladder, with no
    signal exit and no memory bound mark in any of them. `any_passed` says that
    one repeat did. The repeats of a ladder are the largest repeat number that its
    records carry, so a rung that ran fewer repeats than the ladder is not passed
    in every repeat.
    """
    mine = series_runs(bench, runs, series)
    repeats = max((int(r.get("repeat", 1)) for r in mine), default=1)
    table: dict[float, dict[str, Any]] = {}
    for r in mine:
        t = table.setdefault(
            r["level"],
            {"runs": [], "passed_repeats": set(), "spoiled": False, "values": []},
        )
        t["runs"].append(r)
        if r.get("memory_bound") or bad_exits(r):
            t["spoiled"] = True
        if run_ok(r):
            t["passed_repeats"].add(int(r.get("repeat", 1)))
            t["values"].append(achieved(bench, r["metrics"]) or 0.0)
    for t in table.values():
        t["any_passed"] = bool(t["passed_repeats"])
        t["all_passed"] = (
            set(range(1, repeats + 1)) <= t["passed_repeats"] and not t["spoiled"]
        )
        t["repeats"] = repeats
    return table


def best_levels(
    bench: str, runs: list[dict[str, Any]], series: str = "vcpu"
) -> dict[str, Any]:
    """The compared level of one benchmark, the level that bounds it, and the range of the repeats.

    The compared level (`sustained_level`, with the measure `sustained`) is the
    highest level that passed in every repeat, with no signal exit and no memory
    bound mark at it in any repeat (throughput: the passed level with the most
    Gbit/s, since more flows is not a harder level). `failed_above` is the lowest
    level above it that did not pass in every repeat, and `bracketed` says whether
    it sits within the distance that the benchmark names (QA-06 acceptance).
    `repeat_sustained` and `range` hold the best passed measure of each repeat. That
    range is shown and never compared. `none_passed_above` is the lowest level above
    the compared one that no repeat passed. A session rate or concurrency ladder that
    has none is still at its top (`top_of_ladder`): the cell is no limit of the
    backend, and no ratio or verdict is drawn from it.
    """
    table = level_table(bench, runs, series)
    mine = series_runs(bench, runs, series)
    repeats = max((t["repeats"] for t in table.values()), default=1)
    peak = 0.0
    peak_level: float | None = None
    per_repeat: dict[int, float] = {}
    per_repeat_level: dict[int, float] = {}
    memory_bound_levels: set[float] = set()
    for run in mine:
        value = achieved(bench, run["metrics"]) or 0.0
        rep = int(run.get("repeat", 1))
        per_repeat.setdefault(rep, 0.0)
        if run.get("memory_bound"):
            memory_bound_levels.add(run["level"])
        if value > peak:
            peak, peak_level = value, run["level"]
        if run_ok(run) and value >= per_repeat[rep]:
            per_repeat[rep] = value
            per_repeat_level[rep] = max(per_repeat_level.get(rep, 0.0), run["level"])
    everywhere = {lv: t for lv, t in table.items() if t["all_passed"]}
    sustained_level: float | None = None
    sustained = 0.0
    if everywhere:
        if bench == "throughput":
            sustained_level = max(
                everywhere, key=lambda lv: (min(everywhere[lv]["values"]), lv)
            )
        else:
            sustained_level = max(everywhere)
        sustained = min(everywhere[sustained_level]["values"])
    above = sorted(
        lv for lv, t in table.items()
        if sustained_level is not None and lv > sustained_level and not t["all_passed"]
    )  # fmt: skip
    failed_above = above[0] if above else None
    none_passed = sorted(
        lv for lv, t in table.items()
        if sustained_level is not None and lv > sustained_level and not t["any_passed"]
    )  # fmt: skip
    none_passed_above = none_passed[0] if none_passed else None
    spec = defs.BENCHMARKS.get(bench)
    limit = spec.bracket if spec else 0.0
    bracketed = (
        None
        if not limit
        else bool(
            sustained_level and failed_above and failed_above <= limit * sustained_level
        )
    )
    repeat_values = [per_repeat[k] for k in sorted(per_repeat)]
    gap = (
        (failed_above / sustained_level - 1.0)
        if sustained_level and failed_above
        else None
    )
    return {
        # The first failed level held back by the guard of a process: the limit
        # that this backend reached is the memory of the guest (bug #759).
        "memory_bound": failed_above in memory_bound_levels,
        "memory_bound_levels": sorted(memory_bound_levels),
        "gap_above": gap,
        "sustained": sustained,
        "sustained_level": sustained_level,
        "peak": peak,
        "peak_level": peak_level,
        "repeats": repeats,
        "repeat_sustained": repeat_values,
        "repeat_levels": [per_repeat_level.get(k) for k in sorted(per_repeat)],
        "range": [min(repeat_values), max(repeat_values)]
        if repeat_values
        else [0.0, 0.0],
        "failed_above": failed_above,
        "none_passed_above": none_passed_above,
        "top_level": max(table) if table else None,
        # Only the ladders that are extended (the ones with a bracket rule) have a top.
        "top_of_ladder": bool(limit)
        and sustained_level is not None
        and none_passed_above is None,
        "bracketed": bracketed,
    }


def hold_row(r: dict[str, Any]) -> dict[str, Any]:
    """What the summary lists for one hold run."""
    srv = r.get("server_seconds") or {}
    totals = r.get("stack_totals") or {}
    return {
        "hold": int(r.get("hold_run", 1)),
        # A record from before round 5 is the one 120 s run of its level.
        "hold_seconds": r.get("hold_seconds", None if "hold_runs" in r else 120),
        "passed": bool(run_ok(r)),
        "achieved": achieved(r["bench"], r["metrics"]),
        "failed_ratio": r["metrics"].get("failed_ratio"),
        "steady_seconds": r["metrics"].get("steady_seconds"),
        "seconds_read": srv.get("seconds"),
        "below_90": srv.get("below"),
        "longest_below_90": srv.get("longest"),
        "hub_reset_queue_full": totals.get("hub_reset_queue_full"),
        "syn_dropped_backlog": totals.get("syn_dropped_backlog"),
        "accept_handed": totals.get("accept_handed"),
        "accept_full": totals.get("accept_full"),
        "overload_event": r.get("overload_event", ""),
        "offered_share": r.get("offered_share"),
        "offer_bound": bool(r.get("offer_bound")),
    }


def held_steady(runs: list[dict[str, Any]]) -> dict[str, Any] | None:
    """The level that a backend held in its hold runs, or None when it made none.

    The runs of the steady series are the hold runs: at the compared session rate
    level first (three of 120 s and one of 600 s with the preset trn31), then at
    lower measured levels after a run that was not held. A level is held when every
    planned hold run at it ran and passed (`hold_runs`, 1 for a record from before
    round 5). The held level is the highest one, and its `achieved` rate is the rate
    over all its steady seconds. `attempts` lists every level that was tried, in
    order, with its runs.
    """
    steady = [r for r in runs if series_of(r) == "steady"]
    if not steady:
        return None
    groups: dict[tuple[int, float], list[dict[str, Any]]] = {}
    for r in steady:
        groups.setdefault((int(r.get("steady_attempt", 1)), r["level"]), []).append(r)
    attempts: list[dict[str, Any]] = []
    for (attempt, level), rs in groups.items():
        planned = int(rs[0].get("hold_runs", 1))
        rows = [hold_row(r) for r in rs]
        passed = len(rs) >= planned and all(row["passed"] for row in rows)
        weights = [
            (row["achieved"] or 0.0, row["steady_seconds"] or 0.0) for row in rows
        ]
        seconds = sum(w for _, w in weights)
        attempts.append(
            {
                "level": level,
                "attempt": attempt,
                "passed": passed,
                "planned_runs": planned,
                "achieved": (sum(a * w for a, w in weights) / seconds)
                if seconds
                else rows[0]["achieved"],
                "failed_ratio": max(
                    (
                        row["failed_ratio"]
                        for row in rows
                        if row["failed_ratio"] is not None
                    ),
                    default=None,
                ),
                "steady_seconds": seconds,
                "runs": rows,
            }
        )
    held = [a for a in attempts if a["passed"]]
    top = max(held, key=lambda a: a["level"]) if held else None
    return {
        "level": top["level"] if top else None,
        "achieved": top["achieved"] if top else None,
        "attempts": attempts,
    }


def result_document(
    backend: str,
    host: dict[str, Any],
    runs: list[dict[str, Any]],
    recorded: str,
    source: str,
    extra: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """The fps-bench/v1 document of one backend, which bench/compare.py reads."""
    metrics: dict[str, Any] = {}
    for bench in defs.BENCHMARKS:
        if not any(r["bench"] == bench and series_of(r) == "vcpu" for r in runs):
            continue
        _, unit = MEASURES[bench]
        best = best_levels(bench, runs)
        for name in ("sustained", "peak"):
            metrics[f"{bench}.{name}"] = {
                "value": best[name],
                "better": "higher",
                "tolerance": TOLERANCE,
                "unit": unit,
            }
    doc: dict[str, Any] = {
        "format": FORMAT,
        "suite": SUITE,
        "recorded": recorded,
        "source": source,
        "backend": backend,
        "host": {
            "cpu": host["cpu"],
            "vcpus": host["vcpus"],
            "kernel": host["kernel"],
            "memory_gib": host["memory_gib"],
            "hostname": host["hostname"],
            **({"agent": host["agent"]} if "agent" in host else {}),
            "ports": host["ports"],
            "sysctl": host["sysctl"],
            "sysctl_server": host.get("sysctl_server", host["sysctl"]),
            **(
                {"neigh_gc_thresh": host["neigh_gc_thresh"]}
                if "neigh_gc_thresh" in host
                else {}
            ),
        },
        "metrics": metrics,
        "runs": runs,
    }
    if extra:
        doc.update(extra)
    return doc


def _fmt(value: float | None, unit: str) -> str:
    if value is None:
        return "n/a"
    if unit == "Gbit/s":
        return f"{value:,.2f}"
    return f"{value:,.0f}"


def level_tag(r: dict[str, Any]) -> str:
    """`bench level` with the series and the repeat when they are not the plain first run."""
    text = f"{r['bench']} {r['level']:g}"
    if series_of(r) != "vcpu":
        text += f" {series_of(r)}"
    if int(r.get("repeat", 1)) > 1:
        text += f" repeat {r['repeat']}"
    return text


def _level(v: float | None) -> str:
    return "none" if v is None else f"{v:,.0f}"


def _gap(v: float | None) -> str:
    return "n/a" if v is None else f"{100 * v:.1f}%"


def _n(v: float | None) -> str:
    return "n/a" if v is None else f"{v:,.0f}"


def _share(v: float | None) -> str:
    return "n/a" if v is None else f"{100 * v:.1f}%"


def _bracket(v: bool | None) -> str:
    return "n/a" if v is None else ("yes" if v else "NO")


def _cell(best: dict[str, Any] | None, unit: str) -> str:
    """The best sustained level of a backend, marked when its limit was the memory of the guest."""
    if not best:
        return "not run"
    if best.get("sustained_level") is None:
        return "no level passed in every repeat"
    text = _fmt(best["sustained"], unit)
    text += " (top of ladder)" if best.get("top_of_ladder") else ""
    return text + (" (memory bound)" if best.get("memory_bound") else "")


def _ratio(row: dict[str, Any]) -> str:
    """The ratio column: the ratio with its verdict, or n/a with the reason."""
    ratio = row.get("af_xdp_over_kernel")
    if ratio is None:
        reason = row.get("no_verdict_reason")
        return f"n/a ({reason})" if reason else "n/a"
    basis = row.get("ratio_basis", "")
    return f"{ratio:.2f} ({row['verdict']}" + (
        f", {basis})" if basis != "compared level" else ")"
    )


def _range(best: dict[str, Any] | None, unit: str) -> str:
    if not best:
        return "not run"
    lo, hi = best["range"]
    return f"{_fmt(lo, unit)} to {_fmt(hi, unit)}"


def verdict(kernel: float, afxdp: float) -> str:
    """AF_XDP against the kernel backend, with the 10% tolerance of bench/compare.py."""
    if kernel <= 0:
        return "n/a" if afxdp <= 0 else "ahead"
    ratio = afxdp / kernel
    if ratio >= 1.0 + TOLERANCE:
        return "ahead"
    if ratio >= 1.0 - TOLERANCE:
        return "within 10%"
    return "BEHIND"


def timeout_failures(doc: dict[str, Any]) -> list[dict[str, Any]]:
    """The levels of a backend that lost sessions by connect_timeout, with the share."""
    out = []
    for r in doc["runs"]:
        n = r.get("failed_reasons", {}).get("connect_timeout", 0)
        attempted = r["metrics"].get("attempted") or 0
        if n:
            out.append(
                {
                    "bench": r["bench"],
                    "level": r["level"],
                    "connect_timeout": n,
                    "attempted": attempted,
                    "share": (n / attempted) if attempted else None,
                }
            )
    return out


SETUP_REASONS = ("connect_refused",)


def suspects(doc: dict[str, Any]) -> list[dict[str, Any]]:
    """The levels that failed in a way that may come from the setup, not from the speed.

    That is a level with a process outside the exit codes 0 and 1, a level that
    failed sessions with connect_refused (no listener answered), and a level
    with a runner error. Each entry carries what a reader needs to explain it
    from the logs: the exit codes of both sides, the listen queue counters of
    the server namespace, the failed reasons, and the log files.
    """
    out = []
    for r in doc["runs"]:
        reasons = r.get("failed_reasons", {})
        bad = bad_exits(r)
        refused = {k: v for k, v in reasons.items() if k in SETUP_REASONS}
        if not (bad or refused or r.get("error")):
            continue
        out.append(
            {
                "bench": r["bench"],
                "level": r["level"],
                "series": series_of(r),
                "repeat": int(r.get("repeat", 1)),
                "bad_exits": bad,
                "exit_codes": r.get("exit_codes", {}),
                "failed_reasons": reasons,
                "error": r.get("error", ""),
                "server_nstat": (r.get("server") or {}).get("nstat"),
                "files": r.get("files", {}),
            }
        )
    return out


def queue_rows(docs: dict[str, dict[str, Any]]) -> list[dict[str, Any]]:
    """The receive queues of each bound port while the agent ran, from the agent's own line."""
    rows = []
    for backend, doc in docs.items():
        for b in doc.get("bound_modes", []):
            rows.append(
                {
                    "backend": backend,
                    "port": b["port"],
                    "interface": b["interface"],
                    "rx_queues": b.get("rx_queues", b.get("queues")),
                    "lane_queues": b.get("lane_queues", []),
                    "rx_only": b.get("rx_only", []),
                    "reports_queue_numbers": b.get("reports_queue_numbers", False),
                }
            )
    return rows


LANE_SUMS = (
    "handoff_out", "handoff_in", "handoff_dropped", "unowned", "rx_only_frames",
    "dropped_owner_idle", "kernel_rx_dropped", "kernel_rx_ring_full", "kernel_rx_fill_empty",
)  # fmt: skip
LANE_MAXES = ("ring_high_water", "drop_owner_age_max_us")


def lane_totals(stats: list[dict[str, Any]]) -> dict[str, int]:
    """The lane counters of one level over its lanes: sums, and maxima for the high water marks."""
    out: dict[str, int] = {}
    for key in LANE_SUMS:
        if any(key in st for st in stats):
            out[key] = sum(int(st.get(key, 0)) for st in stats)
    for key in LANE_MAXES:
        if any(key in st for st in stats):
            out[key] = max(int(st.get(key, 0)) for st in stats)
    return out


# The guard's budget is 7/8 of the available memory less 256 MiB
# (`budget_of` in engine/fps-agent/src/memory.rs).
GUARD_RESERVE_MIB = 256
MEMORY_BENCHES = ("session_rate", "concurrency")


def memory_rows(docs: dict[str, dict[str, Any]]) -> list[dict[str, Any]]:
    """The memory per held session side of every session_rate and concurrency level."""
    rows = []
    for backend, doc in docs.items():
        for r in doc["runs"]:
            if r["bench"] not in MEMORY_BENCHES:
                continue
            mem = r.get("memory")
            rows.append(
                {
                    "backend": backend,
                    "bench": r["bench"],
                    "level": r["level"],
                    "series": series_of(r),
                    "repeat": int(r.get("repeat", 1)),
                    "memory_bound": bool(r.get("memory_bound")),
                    "refused": mem["refused"] if mem else None,
                    "peak_live": mem["peak_live"] if mem else None,
                    "available_mib": mem["available_mib"] if mem else None,
                    "least_available_mib": mem["least_available_mib"] if mem else None,
                    "kib_per_side": mem["kib_per_side"] if mem else None,
                    "processes": {
                        side: {
                            k: p.get(k)
                            for k in (
                                "peak_live",
                                "available_mib",
                                "least_available_mib",
                                "kib_per_side",
                            )
                        }
                        for side, p in (mem or {}).get("processes", {}).items()
                    },
                }
            )
    return rows


def t1_memory(
    docs: dict[str, dict[str, Any]], rows: list[dict[str, Any]]
) -> dict[str, dict[str, Any]]:
    """The memory that the T1 concurrency target needs, per backend, at the measured cost per side.

    The cost is the one of the concurrency level with the most live sides
    (the finest MiB resolution). Every session has two sides, so 2,000,000 held
    sessions are 4,000,000 sides. `available_gib` is what the guard needs to
    admit them: the inverse of its budget rule.
    """
    target = defs.T1_TARGETS["concurrency"]["value"]
    sides = 2 * target
    out: dict[str, dict[str, Any]] = {}
    for backend in docs:
        best = max(
            (
                r
                for r in rows
                if r["backend"] == backend
                and r["bench"] == "concurrency"
                and r["kib_per_side"]
            ),
            key=lambda r: r["peak_live"],
            default=None,
        )
        if best is None:
            continue
        held_mib = sides * best["kib_per_side"] / 1024
        out[backend] = {
            "sessions": target,
            "sides": sides,
            "kib_per_side": best["kib_per_side"],
            "measured_at_level": best["level"],
            "measured_peak_live": best["peak_live"],
            "held_gib": held_mib / 1024,
            "available_gib": (held_mib + GUARD_RESERVE_MIB) * 8 / 7 / 1024,
        }
    return out


def pair_row(
    bench: str, series: str, docs: dict[str, dict[str, Any]]
) -> dict[str, Any] | None:
    """One row of the table: the best levels of each backend for a benchmark and a series."""
    present = {
        b: d for b, d in docs.items()
        if any(
            r["bench"] == bench
            and (series_of(r) == series or (series == "vcpu" and series_of(r) == "refine"))
            for r in d["runs"]
        )
    }  # fmt: skip
    if not present:
        return None
    row: dict[str, Any] = {
        "benchmark": bench,
        "series": series,
        "unit": MEASURES[bench][1],
    }
    for backend, doc in present.items():
        row[backend] = best_levels(bench, doc["runs"], series)
        workers = sorted(
            {
                r.get("workers")
                for r in doc["runs"]
                if r["bench"] == bench and series_of(r) == series
            }
        )
        row[f"{backend}_workers"] = workers
    if "kernel" in present and "af_xdp" in present:
        row.update(compare_backends(bench, series, row, present))
    return row


# Why a row has no ratio and no verdict.
NO_VERDICT_TOP = "top of ladder"
NO_VERDICT_LEVEL = "no level passed in every repeat"
NO_VERDICT_HELD = "no level held in its hold runs"


def compare_backends(
    bench: str,
    series: str,
    row: dict[str, Any],
    docs: dict[str, dict[str, Any]],
) -> dict[str, Any]:
    """The ratio and the verdict of AF_XDP against the kernel backend, or why there is none.

    Both come from the compared levels (the highest level that passed in every
    repeat). A backend whose cell is still the top of its ladder, or that has no
    such level, gets neither. The session rate of the full series is the
    exception: its ratio and its verdict come from the levels that the backends
    held in their hold runs (`held_steady`), and a backend with none has no verdict.
    """
    kernel, afxdp = row["kernel"], row["af_xdp"]
    out: dict[str, Any] = {
        "af_xdp_over_kernel": None,
        "verdict": "n/a",
        "no_verdict_reason": "",
        "ratio_basis": "compared level",
    }
    if kernel["top_of_ladder"] or afxdp["top_of_ladder"]:
        out["no_verdict_reason"] = NO_VERDICT_TOP
        return out
    if kernel["sustained_level"] is None or afxdp["sustained_level"] is None:
        out["no_verdict_reason"] = NO_VERDICT_LEVEL
        return out
    k, a = kernel["sustained"], afxdp["sustained"]
    if bench == STEADY_BENCH and series == "vcpu":
        held = {b: held_steady(d["runs"]) for b, d in docs.items()}
        out["held_120s"] = held
        hk, ha = held.get("kernel"), held.get("af_xdp")
        if not hk or not ha or hk["level"] is None or ha["level"] is None:
            out["no_verdict_reason"] = NO_VERDICT_HELD
            return out
        k, a = hk["achieved"] or 0.0, ha["achieved"] or 0.0
        out["ratio_basis"] = "held levels"
    out["af_xdp_over_kernel"] = (a / k) if k else None
    out["verdict"] = verdict(k, a)
    return out


def offer_rows(docs: dict[str, dict[str, Any]]) -> list[dict[str, Any]]:
    """For every level of an offered rate, the share of the planned sessions that the client started."""
    return [
        {
            "backend": backend,
            "tag": level_tag(r),
            "bench": r["bench"],
            "level": r["level"],
            "series": series_of(r),
            "repeat": int(r.get("repeat", 1)),
            "planned_sessions": r.get("planned_sessions"),
            "offered_share": r.get("offered_share"),
            "offer_bound": bool(r.get("offer_bound")),
        }
        for backend, doc in docs.items()
        for r in doc["runs"]
        if r.get("planned_sessions")
    ]


def concurrency_rows(docs: dict[str, dict[str, Any]]) -> list[dict[str, Any]]:
    """How each concurrency level opened and what the server side held (QA-14).

    A record from before QA-14 has no held reading and is not listed.
    """
    return [
        {
            "backend": backend,
            "tag": level_tag(r),
            "level": r["level"],
            "series": series_of(r),
            "repeat": int(r.get("repeat", 1)),
            "ramp": r.get("ramp"),
            "open_rate": r.get("open_rate"),
            "held_low": r.get("held_low"),
            "held_after_seconds": r.get("held_after_seconds"),
            "offered_share": r.get("offered_share"),
            "offer_bound": bool(r.get("offer_bound")),
            "passed": bool(run_ok(r)),
            "diagnostic": bool(r.get("diagnostic")),
        }
        for backend, doc in docs.items()
        for r in doc["runs"]
        if r["bench"] == "concurrency" and "held_low" in r
    ]


def concurrency_section(rows: list[dict[str, Any]]) -> list[str]:
    """The lines of the summary on how a concurrency level opens and what held."""
    if not rows:
        return []
    lines = [
        "",
        "## Concurrency: opening and holding",
        "",
        (
            f"A concurrency level opens at {defs.CONCURRENCY_OPEN_RATE:,} sessions a second, the T1 figure "
            "for new sessions: its ramp is the larger of --ramp and the level over that rate, rounded up to "
            "a whole second (--concurrency-open-rate sets the rate, 0 keeps --ramp; another rate is "
            "diagnostic). A level counts as held when the server side holds at least "
            f"{100 * parse.HELD_SHARE:g}% of it in every snapshot of the steady phase after its first "
            f"{parse.HELD_SKIP:g} s (half a second is allowed for the clock of the snapshots), and the client was not behind its ramp. A level is marked offer bound when, "
            f"at its first snapshot of the steady phase, the client had started less than {100 * OFFER_SHARE:.0f}% "
            f"of what its ramp asked one snapshot interval ({parse.SNAPSHOT_INTERVAL:g} s) earlier, level x "
            "(ramp - 1) / ramp, because a line can be one interval old; the share in the table is of the level."
        ),
        "",
        "| Backend | Level | Ramp (s) | Open rate | Lowest held on the server side | Seconds to held | Started at the end of the ramp | Passed |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for row in rows:
        after = row["held_after_seconds"]
        lines.append(
            f"| {row['backend']} | {row['tag']} | {_n(row['ramp'])} | {_n(row['open_rate'])} | "
            f"{_n(row['held_low'])} | {'never' if after is None else f'{after:g}'} | "
            f"{_share(row['offered_share'])}{' (offer bound)' if row['offer_bound'] else ''} | "
            f"{'yes' if row['passed'] else 'NO'} |"
        )
    return lines


def overload_rows(docs: dict[str, dict[str, Any]]) -> list[dict[str, Any]]:
    """The runs with the overload step of TRN-41 and whether each returned."""
    out = []
    for backend, doc in docs.items():
        for r in doc["runs"]:
            if series_of(r) != "overload":
                continue
            check = r.get("overload_step") or {}
            # A record from before the options of the shape holds none.
            shape = r.get("overload_shape") or dataclasses.asdict(defs.Overload())
            out.append(
                {
                    "backend": backend,
                    "level": r["level"],
                    "factor": shape["factor"],
                    "step_seconds": shape["seconds"],
                    "after_seconds": shape["after"],
                    "returned": bool(check.get("returned")),
                    "checked_seconds": check.get("checked"),
                    "low_seconds": check.get("low", []),
                    "min_share": check.get("min_share"),
                    "reason": check.get("reason", ""),
                    "memory_bound": bool(r.get("memory_bound")),
                    "hub_reset_queue_full": (r.get("stack_totals") or {}).get(
                        "hub_reset_queue_full"
                    ),
                    "syn_dropped_backlog": (r.get("stack_totals") or {}).get(
                        "syn_dropped_backlog"
                    ),
                    "passed": bool(r.get("passed")),
                }
            )
    return out


def summary(docs: dict[str, dict[str, Any]]) -> dict[str, Any]:
    """Compares the backends with each other and with the T1 targets.

    A diagnostic document (a run with agent flags, AGT-32) is listed under `diagnostic`
    and has no compared level, no sustained level, no ratio and no verdict.
    """
    diagnostic = {
        b: (d.get("options") or {}).get("agent_flags") or {}
        for b, d in docs.items()
        if d.get("diagnostic")
    }
    for b, d in docs.items():
        rate = (d.get("options") or {}).get("concurrency_open_rate")
        if b in diagnostic and rate not in (None, defs.CONCURRENCY_OPEN_RATE):
            diagnostic[b] = {**diagnostic[b], "concurrency-open-rate": str(rate)}
    all_docs = docs
    docs = {b: d for b, d in docs.items() if not d.get("diagnostic")}
    if not docs:
        some = next(iter(all_docs.values()))
        return {
            "format": "fps-qa06-summary/v1",
            "diagnostic": diagnostic,
            "agent": agent_rows(all_docs),
            "measured_vcpus": some["host"]["vcpus"],
            "t1_vcpus": defs.T1_VCPUS,
            "memory": [],
            "t1_memory": None,
            "rows": [],
            "one_worker_rows": [],
            "steady": [],
            "held_120s": {},
            "offer": [],
            "concurrency": concurrency_rows(all_docs),
            "overload": [],
            "connect_timeouts": {},
            "suspects": {},
            "queues": [],
        }
    some = next(iter(docs.values()))
    vcpus = some["host"]["vcpus"]
    rows = []
    one_worker = []
    for bench in MEASURES:
        full = pair_row(bench, "vcpu", docs)
        if full is not None:
            target = defs.T1_TARGETS[bench]
            full.update(
                t1_target=target["value"], t1_vcpus=defs.T1_VCPUS, t1_source=target["source"],
                t1_note=target["note"], measured_vcpus=vcpus,
            )  # fmt: skip
            for backend in docs:
                if backend in full:
                    full[f"{backend}_pct_of_t1"] = (
                        100.0 * full[backend]["sustained"] / target["value"]
                    )
            rows.append(full)
        single = pair_row(bench, "one_worker", docs)
        if single is not None:
            one_worker.append(single)
    steady = []
    for backend, doc in docs.items():
        for r in doc["runs"]:
            if series_of(r) == "steady":
                steady.append(
                    {
                        "backend": backend, "bench": r["bench"], "level": r["level"],
                        "attempt": r.get("steady_attempt", 1),
                        "seconds_of_steady": r["metrics"].get("steady_seconds"),
                        "passed": r["passed"],
                        **hold_row(r),
                    }
                )  # fmt: skip
    mem = memory_rows(docs)
    return {
        "format": "fps-qa06-summary/v1",
        "agent": agent_rows(docs),
        "memory": mem,
        "t1_memory": t1_memory(docs, mem),
        "measured_vcpus": vcpus,
        "t1_vcpus": defs.T1_VCPUS,
        "rows": rows,
        "one_worker_rows": one_worker,
        "steady": steady,
        "held_120s": {b: held_steady(d["runs"]) for b, d in docs.items()},
        "offer": offer_rows(docs),
        "concurrency": concurrency_rows(docs),
        "overload": overload_rows(docs),
        "connect_timeouts": {b: timeout_failures(d) for b, d in docs.items()},
        "suspects": {b: suspects(d) for b, d in docs.items()},
        "queues": queue_rows(docs),
        "diagnostic": diagnostic,
    }


def render_markdown(docs: dict[str, dict[str, Any]], summ: dict[str, Any]) -> str:
    """The summary table, in Markdown, with the notes that a reader needs."""
    if summ.get("diagnostic"):
        found = {
            name: value
            for b in sorted(summ["diagnostic"])
            for name, value in summ["diagnostic"][b].items()
        }
        rate = found.pop("concurrency-open-rate", None)
        parts = []
        if found:
            parts.append(
                "agent flags " + ", ".join(f"{n}={v}" for n, v in found.items())
            )
        if rate is not None:
            parts.append(f"--concurrency-open-rate {rate}")
        head = f"DIAGNOSTIC RUN, NOT A RESULT: {'; '.join(parts)}\n\n"
        if not summ["rows"] and not summ["one_worker_rows"]:
            return (
                head
                + "# QA-06 benchmark summary\n\nNo level of a diagnostic run is compared.\n"
                + "".join(
                    f"{x}\n" for x in concurrency_section(summ.get("concurrency", []))
                )
            )
        return head + render_markdown(
            {b: d for b, d in docs.items() if not d.get("diagnostic")},
            {**summ, "diagnostic": {}},
        )
    some = next(iter(docs.values()))
    host = some["host"]
    lines = [
        "# QA-06 benchmark summary",
        "",
        (
            f"Host: {host['cpu']}, {host['vcpus']} vCPU, {host['memory_gib']} GiB, "
            f"kernel {host['kernel']} ({host['hostname']})."
        ),
        "",
        *[
            f"Agent of the {backend} arm: {a['target']}, allocator {a['allocator']}."
            + (
                ""
                if a["target"] == hostinfo.SHIPPED_TARGET
                else " NOT THE SHIPPED BUILD."
            )
            for backend, a in (summ.get("agent") or {}).items()
        ],
        *([""] if summ.get("agent") else []),
        (
            f"**Measured on {summ['measured_vcpus']} vCPU. Tier T1 is defined for "
            f"{summ['t1_vcpus']} vCPU**, so the targets below are the 16 vCPU figures of "
            "the documents, not scaled. Read the percentage as the share of the 16 vCPU "
            "target that this guest reached."
        ),
        "",
        (
            "A level counts as sustained when no more than 0.1% of its sessions failed and "
            "it reached 90% of its offered load (throughput: no failures; concurrency: it must "
            "also be held, see below). The table shows the best sustained level of each backend."
        ),
        "",
        "| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for row in summ["rows"]:
        unit = row["unit"]
        k = row.get("kernel")
        a = row.get("af_xdp")
        ratio_text = _ratio(row)
        lines.append(
            "| {b} | {u} | {k} | {a} | {r} | {t} | {kp} | {ap} |".format(
                b=row["benchmark"],
                u=unit,
                k=_cell(k, unit),
                a=_cell(a, unit),
                r=ratio_text,
                t=_fmt(row["t1_target"], unit),
                kp=f"{row['kernel_pct_of_t1']:.1f}%" if k else "n/a",
                ap=f"{row['af_xdp_pct_of_t1']:.1f}%" if a else "n/a",
            )
        )
    lines += [
        "",
        (
            "The compared level of a backend is the highest level that passed in every repeat, with no signal "
            "exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is "
            "shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:"
        ),
        "",
    ]
    lines += [
        "| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |",
        "|---|---|---|---|---|---|---|---|---|",
    ]
    for row in summ["rows"]:
        for backend in docs:
            best = row.get(backend)
            if not best:
                continue
            rng = best["range"]
            lines.append(
                f"| {row['benchmark']} | {backend} | {len(best['repeat_sustained'])} | "
                f"{_fmt(rng[0], row['unit'])} to {_fmt(rng[1], row['unit'])} | {_level(best['sustained_level'])} | "
                f"{_level(best['failed_above'])} | {_gap(best.get('gap_above'))} | "
                f"{_bracket(best['bracketed'])} | {'YES' if best.get('top_of_ladder') else 'no'} |"
            )
    if summ.get("one_worker_rows"):
        lines += [
            "",
            "## Rows with one worker",
            "",
            "Each runs on a ladder of its own.",
            "",
        ]
        lines += [
            "| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | Kernel range | AF_XDP range |",
            "|---|---|---|---|---|---|---|",
        ]
        for row in summ["one_worker_rows"]:
            unit = row["unit"]
            k = row.get("kernel")
            a = row.get("af_xdp")
            lines.append(
                f"| {row['benchmark']} | {unit} | {_cell(k, unit)} | "
                f"{_cell(a, unit)} | "
                f"{_ratio(row)} | "
                f"{_range(k, unit)} | {_range(a, unit)} |"
            )
    if summ.get("steady"):
        lines += [
            "",
            "## Hold runs at the compared session rate level",
            "",
            (
                "Each backend runs its compared session rate level in every planned hold run (three of 120 s "
                "and one of 600 s with the preset trn31) and stops a level at its first run that is not held. "
                "A run is not held when the server side completed below 90% of the offered rate in three "
                "seconds in a row of the steady phase (read from the snapshot files), or on AF_XDP when a "
                "stack second line counts a SYN dropped at a full backlog. The runner then steps down the "
                "measured levels."
            ),
            "",
        ]
        for backend, held in (summ.get("held_120s") or {}).items():
            if held is None:
                lines.append(f"- {backend}: no hold run.")
            elif held["level"] is None:
                tried = ", ".join(f"{a['level']:,.0f}" for a in held["attempts"])
                lines.append(
                    f"- {backend}: **no level held in its hold runs** (tried {tried}), so it has no session rate verdict."
                )
            else:
                top = next(
                    a
                    for a in held["attempts"]
                    if a["level"] == held["level"] and a["passed"]
                )
                runs_text = ", ".join(
                    f"{r['hold_seconds'] or '?'} s" for r in top["runs"]
                )
                lines.append(
                    f"- {backend}: **held {held['level']:,.0f} sessions/s** in {len(top['runs'])} run(s) "
                    f"({runs_text}; achieved {_fmt(held['achieved'], 'x')} over its steady seconds), after "
                    f"{len(held['attempts'])} level(s) tried."
                )
        lines += [
            "",
            "| Backend | Level | Attempt | Run | Seconds | Achieved | Failed ratio | Seconds below 90% | Longest row | Hub resets at a full queue | SYNs dropped at a full backlog | Sessions handed over | Offers at a full queue | Started of planned | Held |",
            "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
        ]
        for st in summ["steady"]:
            share = st.get("offered_share")
            lines.append(
                f"| {st['backend']} | {st['level']:,.0f} | {st.get('attempt', 1)} | {st.get('hold', 1)} | "
                f"{st.get('hold_seconds') or _fmt(st['seconds_of_steady'], 'x')} | {_fmt(st['achieved'], 'x')} | "
                f"{st['failed_ratio']} | {_n(st.get('below_90'))} | {_n(st.get('longest_below_90'))} | "
                f"{_n(st.get('hub_reset_queue_full'))} | {_n(st.get('syn_dropped_backlog'))} | "
                f"{_n(st.get('accept_handed'))} | {_n(st.get('accept_full'))} | "
                f"{_share(share)}{' (offer bound)' if st.get('offer_bound') else ''} | "
                f"{'yes' if st['passed'] else 'NO'}{': ' + st['overload_event'] if st.get('overload_event') else ''} |"
            )
    if summ.get("overload"):
        first = summ["overload"][0]
        lines += [
            "",
            "## Overload step",
            "",
            (
                f"The level for {defs.OVERLOAD_BEFORE} s, {first['factor']:g} times the level for "
                f"{first['step_seconds']} s, and the level for {first['after_seconds']} s more, as phases of the plan. "
                f"The run returns when every second from {defs.OVERLOAD_RECOVER} s after the end of the step to "
                "the end of the load completes at least 90% of the level on the server side, and no guard refuses "
                "a session."
            ),
            "",
        ]
        for ov in summ["overload"]:
            low = ", ".join(f"{x:g}" for x in ov["low_seconds"]) or "none"
            lines.append(
                f"- {ov['backend']} {ov['level']:,.0f}: **{'returned' if ov['returned'] else 'DID NOT RETURN'}**, "
                f"{_n(ov['checked_seconds'])} seconds checked, seconds below 90% at {low} s after the step, "
                f"least share {_share(ov['min_share'])}, hub resets at a full queue {_n(ov['hub_reset_queue_full'])}, "
                f"SYNs dropped at a full backlog {_n(ov['syn_dropped_backlog'])}"
                + (", memory bound" if ov["memory_bound"] else "")
                + (f" ({ov['reason']})" if ov["reason"] else "")
            )
    if summ.get("offer"):
        bound = [o for o in summ["offer"] if o["offer_bound"]]
        lines += [
            "",
            "## Offered load",
            "",
            (
                f"The share of the planned sessions that the client started, for every level of an offered rate. "
                f"A level below {100 * OFFER_SHARE:.0f}% is marked offer bound: the client could not offer it."
            ),
            "",
            "| Backend | Level | Planned sessions | Started of planned | Offer bound |",
            "|---|---|---|---|---|",
        ]
        for o in summ["offer"]:
            lines.append(
                f"| {o['backend']} | {o['tag']} | {_n(o['planned_sessions'])} | {_share(o['offered_share'])} | "
                f"{'OFFER BOUND' if o['offer_bound'] else 'no'} |"
            )
        if not bound:
            lines += ["", "No level is offer bound."]
    lines += concurrency_section(summ.get("concurrency", []))
    lines += ["", "Targets quoted from:", ""]
    seen: set[str] = set()
    for row in summ["rows"]:
        if row["t1_source"] in seen:
            continue
        seen.add(row["t1_source"])
        lines.append(f"- {row['t1_source']}")
    note = (
        "The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, "
        "ECDSA P-256), not a row of the specification table."
    )
    target = defs.T1_TARGETS["concurrency"]["value"]
    tested = [
        row[b]["top_level"]
        for row in summ["rows"]
        if row["benchmark"] == "concurrency"
        for b in docs
        if b in row
    ]
    if tested and max(tested) < target:
        note += (
            f" Concurrency levels stop below the {target:,.0f} target, so that row shows "
            "how far the highest tested level went."
        )
    lines += [
        "",
        note,
        "",
        "## Peak, regardless of failures",
        "",
        "| Benchmark | Kernel peak | AF_XDP peak |",
        "|---|---|---|",
    ]
    for row in summ["rows"]:
        unit = row["unit"]
        lines.append(
            "| {b} | {k} | {a} |".format(
                b=row["benchmark"],
                k=_fmt(row["kernel"]["peak"], unit) if "kernel" in row else "not run",
                a=_fmt(row["af_xdp"]["peak"], unit) if "af_xdp" in row else "not run",
            )
        )
    lines += ["", "## Failed sessions", ""]
    any_failed = False
    for backend, doc in docs.items():
        for tf in timeout_failures(doc):
            any_failed = True
            share = "?" if tf["share"] is None else f"{100 * tf['share']:.1f}%"
            lines.append(
                f"- **{backend} {tf['bench']} {tf['level']:g} failed by connect_timeout**: "
                f"{tf['connect_timeout']} of {tf['attempted']:.0f} sessions ({share}). "
                "The SYN or its answer never arrived, so the numbers of this level "
                "measure a path that loses frames, not the speed of the backend."
            )
        for r in doc["runs"]:
            other = {
                k: v
                for k, v in r.get("failed_reasons", {}).items()
                if k != "connect_timeout"
            }
            if other:
                any_failed = True
                lines.append(f"- {backend} {level_tag(r)}: {other}")
    if not any_failed:
        lines.append("- No level failed a session.")
    lines += ["", "## Levels that may have failed for a reason of the setup", ""]
    shown_s = False
    for backend, items in summ.get("suspects", {}).items():
        for it in items:
            shown_s = True
            nstat = it["server_nstat"]
            lines.append(
                f"- {backend} {it['bench']} {it['level']:g} ({it['series']}, repeat {it['repeat']}): "
                f"exit codes {it['exit_codes']}"
                + (f", NOT 0 or 1: {it['bad_exits']}" if it["bad_exits"] else "")
                + f", failed {it['failed_reasons']}"
                + (
                    f", server ListenOverflows {nstat.get('ListenOverflows')} ListenDrops {nstat.get('ListenDrops')}"
                    if nstat
                    else ""
                )
                + (f", runner error: {it['error']}" if it["error"] else "")
                + f", logs {it['files']}"
            )
    if not shown_s:
        lines.append(
            "- None: every level ended with exit code 0 or 1 and no level refused a connect."
        )
    lines += ["", "## Datapath lanes (AF_XDP)", ""]
    shown = False
    counters_seen = False
    for r in docs.get("af_xdp", {}).get("runs", []):
        stats = r.get("lane_stats", [])
        if not stats:
            continue
        shown = True
        tag = f"{r['bench']} {r['level']:g}" + (
            "" if series_of(r) == "vcpu" else f" ({series_of(r)})"
        )
        total = lane_totals(stats)
        counters_seen = counters_seen or bool(total)
        if total:
            lines.append(
                f"- {tag}, all lanes: "
                + ", ".join(f"{k} {v}" for k, v in total.items())
            )
        parts = []
        for st in stats:
            body = ", ".join(
                f"{k} {v}" for k, v in st.items() if k not in ("lane", "panicked")
            )
            parts.append(
                f"lane {st['lane']}: {body}{' PANICKED' if st['panicked'] else ''}"
            )
        lines.append(f"  - {tag} by lane: " + "; ".join(parts))
    if shown and not counters_seen:
        lines.append(
            "- This agent prints no handoff or kernel_rx counters of a lane (an agent from before TRN-39), "
            "so frames that a lane drops are not visible here."
        )
    elif not shown:
        lines.append("- No lane line in the agent log.")
    lines += ["", "## Receive queues of each port while the agent runs", ""]
    if summ.get("queues"):
        for q in summ["queues"]:
            if q["reports_queue_numbers"]:
                rxo = (
                    ",".join(f"{x['queue']}:{x['mode']}" for x in q["rx_only"])
                    or "none"
                )
                lines.append(
                    f"- {q['backend']}, port {q['port']} on `{q['interface']}`: {q['rx_queues']} receive queues "
                    f"(lane queues {','.join(map(str, q['lane_queues'])) or 'none'}, receive only {rxo})"
                )
            else:
                lines.append(
                    f"- {q['backend']}, port {q['port']} on `{q['interface']}`: {q['rx_queues']} queues "
                    "(the agent does not print queue numbers)"
                )
    else:
        lines.append(
            "- No port was bound by the agent (the kernel backend binds none)."
        )
    guards = [
        (backend, r)
        for backend, d in docs.items()
        for r in d["runs"]
        if r.get("memory_guard")
    ]
    lines += ["", "## Memory guard", ""]
    if guards:
        for backend, r in guards:
            by_side = r.get("memory_guard_by_side") or {"all": r["memory_guard"]}
            parts = [
                f"{side}: " + " | ".join(texts)
                for side, texts in by_side.items()
                if texts
            ]
            lines.append(f"- {backend} {level_tag(r)}: " + "; ".join(parts))
    else:
        lines.append("- No `memory guard:` line in the agent logs.")
    lines += [
        "",
        "## Memory per held session side",
        "",
        (
            "Per level: the memory available at the start, less the least available, over the peak "
            "live sides, all from the guard lines (the guard reads whole MiB, and the figure includes "
            "whatever else grew in the guest during the level; bug 765). A level with `memory bound` "
            "had a guard refuse a session or never start one: it measured the memory of the guest, is "
            "never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process "
            "are in the result documents under `memory_guard_by_side`."
        ),
        "",
    ]
    mrows = summ.get("memory", [])
    if mrows:
        lines += [
            "| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |",
            "|---|---|---|---|---|---|---|---|",
        ]
        for m in mrows:
            tag = f"{m['bench']} {m['level']:g}"
            if m["series"] != "vcpu":
                tag += f" {m['series']}"
            if m["repeat"] > 1:
                tag += f" repeat {m['repeat']}"
            kib = "n/a" if m["kib_per_side"] is None else f"{m['kib_per_side']:.1f}"
            lines.append(
                f"| {m['backend']} | {tag} | {_n(m['peak_live'])} | {_n(m['available_mib'])} | "
                f"{_n(m['least_available_mib'])} | {kib} | {_n(m['refused'])} | "
                f"{'memory bound' if m['memory_bound'] else 'no'} |"
            )
    else:
        lines.append("- No session_rate or concurrency level in this run.")
    lines += ["", "## Memory for tier T1 (2,000,000 held sessions)", ""]
    tm = summ.get("t1_memory", {})
    if tm:
        for backend, t in tm.items():
            lines.append(
                f"- {backend}: {t['sessions']:,.0f} held sessions are {t['sides']:,.0f} session sides. "
                f"At the measured {t['kib_per_side']:.1f} KiB per side (concurrency {t['measured_at_level']:g}, "
                f"{t['measured_peak_live']:,} live sides) they hold {t['held_gib']:,.0f} GiB, and the guard "
                f"at its default needs about {t['available_gib']:,.0f} GiB available to admit them "
                f"(budget 7/8 of available less {GUARD_RESERVE_MIB} MiB)."
            )
    else:
        lines.append(
            "- No concurrency level with a guard figure, so no cost per side is measured."
        )
    lines += ["", "## Sysctls of the client and the server namespace", ""]
    for backend, doc in docs.items():
        h = doc["host"]
        client = h["sysctl"]
        server = h.get("sysctl_server", client)
        for key in sorted(set(client) | set(server)):
            c, v = client.get(key, "unset"), server.get(key, "unset")
            lines.append(
                f"- {backend} {key}: client {c}"
                + ("" if c == v else f", server {v}")
                + (" (same)" if c == v else "")
            )
    lines += ["", "## Ports and bound XDP mode", ""]
    for backend, doc in docs.items():
        ports = doc["host"]["ports"]
        for role in ("client", "server"):
            p = ports[role]
            ch = p.get("channels", {})
            lines.append(
                f"- {backend}, {role} port `{p['interface']}`: driver "
                f"{p.get('driver', {}).get('driver', '?')}, MTU {p.get('mtu')}, "
                f"channels combined {ch.get('current', {}).get('combined')} of "
                f"{ch.get('max', {}).get('combined')}"
            )
        neigh = doc["host"].get("neigh_gc_thresh")
        if neigh:
            text = ", ".join(
                f"{k} {v['before']} to {v['after']}" for k, v in neigh.items()
            )
            lines.append(
                f"  - neighbor limits of the initial namespace during the run: {text}"
            )
        bound = doc.get("bound_modes", [])
        for b in bound:
            lines.append(
                f"  - agent bound port {b['port']} on `{b['interface']}`: attach "
                f"{b['attach']}, queues {b['queues']} ({b['zero_copy_queues']} zero copy), "
                f"xdp_driver_mode {b['xdp_driver_mode']}"
            )
    lines += ["", "## Load of the host during the runs", ""]
    for backend, doc in docs.items():
        for r in doc["runs"]:
            load = r.get("loadavg_after") or [None]
            cpu = r.get("cpu", {})
            lines.append(
                f"- {backend} {level_tag(r)}: load {load[0]}, guest CPU "
                f"busy {cpu.get('busy_pct')}%, steal {cpu.get('steal_pct')}%, "
                f"passed {r['passed']}"
            )
    lines += [
        "",
        (
            "Another workload shares the physical host without a cpuset. A guest sees "
            "that load only as steal time and as a slower run, so read a high steal "
            "percentage as a noisy run."
        ),
        "",
    ]
    return "\n".join(lines)
