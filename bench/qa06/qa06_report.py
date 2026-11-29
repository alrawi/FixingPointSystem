# SPDX-License-Identifier: GPL-3.0-only
"""Result documents (fps-bench/v1) and the summary table of QA-06."""

from __future__ import annotations

from typing import Any

import qa06_defs as defs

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
# A level of an offered load sustains it when it reaches this share of it.
REACH = 0.90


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
    if bench in ("session_rate", "concurrency", "tls"):
        return value >= REACH * offered
    return True


def series_of(run: dict[str, Any]) -> str:
    """The series of a record. Records from before the series existed are `vcpu`."""
    return str(run.get("series", "vcpu"))


def best_levels(
    bench: str, runs: list[dict[str, Any]], series: str = "vcpu"
) -> dict[str, Any]:
    """The sustained and the peak measure of one benchmark over its levels.

    `sustained` is the best passed level over all repeats. With repeats,
    `repeat_sustained` has the best passed level of each repeat and `range` the
    smallest and the largest of them. `failed_above` is the lowest level above
    the sustained one that no run passed, and `bracketed` says whether it sits
    within the distance that the benchmark names (QA-06 acceptance).
    """
    sustained = 0.0
    sustained_level: float | None = None
    peak = 0.0
    peak_level: float | None = None
    per_repeat: dict[int, float] = {}
    passed_levels: set[float] = set()
    levels: set[float] = set()
    memory_bound_levels: set[float] = set()
    for run in runs:
        # The refined rungs sit between two levels of the full series. They decide
        # the sustained and the failed level, and stay out of the repeat range.
        refined = series == "vcpu" and series_of(run) == "refine"
        if run["bench"] != bench or not (series_of(run) == series or refined):
            continue
        value = achieved(bench, run["metrics"]) or 0.0
        levels.add(run["level"])
        rep = int(run.get("repeat", 1))
        if not refined:
            per_repeat.setdefault(rep, 0.0)
        if run.get("memory_bound"):
            memory_bound_levels.add(run["level"])
        if value > peak:
            peak, peak_level = value, run["level"]
        if run["passed"]:
            passed_levels.add(run["level"])
            if not refined:
                per_repeat[rep] = max(per_repeat[rep], value)
            if value > sustained:
                sustained, sustained_level = value, run["level"]
    above = sorted(
        v
        for v in levels
        if sustained_level is not None
        and v > sustained_level
        and v not in passed_levels
    )
    failed_above = above[0] if above else None
    spec = defs.BENCHMARKS.get(bench)
    limit = spec.bracket if spec else 0.0
    bracketed = (
        None
        if not limit
        else bool(
            sustained_level and failed_above and failed_above <= limit * sustained_level
        )
    )
    repeats = [per_repeat[k] for k in sorted(per_repeat)]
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
        "repeat_sustained": repeats,
        "range": [min(repeats), max(repeats)] if repeats else [0.0, 0.0],
        "failed_above": failed_above,
        "bracketed": bracketed,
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


def _bracket(v: bool | None) -> str:
    return "n/a" if v is None else ("yes" if v else "NO")


def _cell(best: dict[str, Any] | None, unit: str) -> str:
    """The best sustained level of a backend, marked when its limit was the memory of the guest."""
    if not best:
        return "not run"
    text = _fmt(best["sustained"], unit)
    return text + (" (memory bound)" if best.get("memory_bound") else "")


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
        k = row["kernel"]["sustained"]
        a = row["af_xdp"]["sustained"]
        row["af_xdp_over_kernel"] = (a / k) if k else None
        row["verdict"] = verdict(k, a)
    return row


def summary(docs: dict[str, dict[str, Any]]) -> dict[str, Any]:
    """Compares the backends with each other and with the T1 targets."""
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
                        "seconds_of_steady": r["metrics"].get("steady_seconds"),
                        "achieved": achieved(r["bench"], r["metrics"]),
                        "failed_ratio": r["metrics"].get("failed_ratio"),
                        "passed": r["passed"],
                    }
                )  # fmt: skip
    mem = memory_rows(docs)
    return {
        "format": "fps-qa06-summary/v1",
        "memory": mem,
        "t1_memory": t1_memory(docs, mem),
        "measured_vcpus": vcpus,
        "t1_vcpus": defs.T1_VCPUS,
        "rows": rows,
        "one_worker_rows": one_worker,
        "steady": steady,
        "connect_timeouts": {b: timeout_failures(d) for b, d in docs.items()},
        "suspects": {b: suspects(d) for b, d in docs.items()},
        "queues": queue_rows(docs),
    }


def render_markdown(docs: dict[str, dict[str, Any]], summ: dict[str, Any]) -> str:
    """The summary table, in Markdown, with the notes that a reader needs."""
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
        (
            f"**Measured on {summ['measured_vcpus']} vCPU. Tier T1 is defined for "
            f"{summ['t1_vcpus']} vCPU**, so the targets below are the 16 vCPU figures of "
            "the documents, not scaled. Read the percentage as the share of the 16 vCPU "
            "target that this guest reached."
        ),
        "",
        (
            "A level counts as sustained when no more than 0.1% of its sessions failed and "
            "it reached 90% of its offered load (throughput: no failures). The table shows "
            "the best sustained level of each backend."
        ),
        "",
        "| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for row in summ["rows"]:
        unit = row["unit"]
        k = row.get("kernel")
        a = row.get("af_xdp")
        ratio = row.get("af_xdp_over_kernel")
        ratio_text = "n/a" if ratio is None else f"{ratio:.2f} ({row['verdict']})"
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
        "Range over the repeats of the ladder (best sustained level of each repeat) and the level that bounds it:",
        "",
    ]
    lines += [
        "| Benchmark | Backend | Repeats | Range | Sustained level | Lowest failed level above it | Gap | Bracketed |",
        "|---|---|---|---|---|---|---|---|",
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
                f"{_bracket(best['bracketed'])} |"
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
            ratio = row.get("af_xdp_over_kernel")
            lines.append(
                f"| {row['benchmark']} | {unit} | {_cell(k, unit)} | "
                f"{_cell(a, unit)} | "
                f"{'n/a' if ratio is None else format(ratio, '.2f') + ' (' + row['verdict'] + ')'} | "
                f"{_range(k, unit)} | {_range(a, unit)} |"
            )
    if summ.get("steady"):
        lines += ["", "## Steady load, one level for the whole run", ""]
        for st in summ["steady"]:
            lines.append(
                f"- {st['backend']} {st['bench']} {st['level']:g}: achieved {_fmt(st['achieved'], 'x')} "
                f"over {_fmt(st['seconds_of_steady'], 'x')} s of steady phase, failed ratio "
                f"{st['failed_ratio']}, passed {st['passed']}"
            )
    lines += ["", "Targets quoted from:", ""]
    seen: set[str] = set()
    for row in summ["rows"]:
        if row["t1_source"] in seen:
            continue
        seen.add(row["t1_source"])
        lines.append(f"- {row['t1_source']}")
    lines += [
        "",
        (
            "The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, "
            "ECDSA P-256), not a row of the specification table. Concurrency levels stop "
            "below the 2,000,000 target, so that row shows how far the highest tested "
            "level went."
        ),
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
