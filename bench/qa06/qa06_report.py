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


def level_passed(bench: str, offered: float, run: dict[str, Any]) -> bool:
    """A level passes when the agent ended, nothing failed, and the offered load was reached."""
    if run.get("exit_code") not in (0, 1):
        return False
    metrics = run["metrics"]
    ratio = metrics.get("failed_ratio")
    value = achieved(bench, metrics)
    if ratio is None or value is None or ratio > defs.MAX_FAILED_RATIO:
        return False
    if bench in ("session_rate", "concurrency", "tls"):
        return value >= REACH * offered
    return True


def best_levels(bench: str, runs: list[dict[str, Any]]) -> dict[str, Any]:
    """The sustained and the peak measure of one benchmark over its levels."""
    sustained = 0.0
    sustained_level: float | None = None
    peak = 0.0
    peak_level: float | None = None
    for run in runs:
        if run["bench"] != bench:
            continue
        value = achieved(bench, run["metrics"]) or 0.0
        if value > peak:
            peak, peak_level = value, run["level"]
        if run["passed"] and value > sustained:
            sustained, sustained_level = value, run["level"]
    return {
        "sustained": sustained,
        "sustained_level": sustained_level,
        "peak": peak,
        "peak_level": peak_level,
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
        if not any(r["bench"] == bench for r in runs):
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


def summary(docs: dict[str, dict[str, Any]]) -> dict[str, Any]:
    """Compares the backends with each other and with the T1 targets."""
    some = next(iter(docs.values()))
    vcpus = some["host"]["vcpus"]
    rows = []
    for bench, (_, unit) in MEASURES.items():
        if not any(r["bench"] == bench for d in docs.values() for r in d["runs"]):
            continue
        target = defs.T1_TARGETS[bench]
        row: dict[str, Any] = {
            "benchmark": bench,
            "unit": unit,
            "t1_target": target["value"],
            "t1_vcpus": defs.T1_VCPUS,
            "t1_source": target["source"],
            "t1_note": target["note"],
            "measured_vcpus": vcpus,
        }
        for backend, doc in docs.items():
            best = best_levels(bench, doc["runs"])
            row[backend] = best
            row[f"{backend}_pct_of_t1"] = 100.0 * best["sustained"] / target["value"]
        if "kernel" in docs and "af_xdp" in docs:
            k = row["kernel"]["sustained"]
            a = row["af_xdp"]["sustained"]
            row["af_xdp_over_kernel"] = (a / k) if k else None
            row["verdict"] = verdict(k, a)
        rows.append(row)
    return {
        "format": "fps-qa06-summary/v1",
        "measured_vcpus": vcpus,
        "t1_vcpus": defs.T1_VCPUS,
        "rows": rows,
        "connect_timeouts": {b: timeout_failures(d) for b, d in docs.items()},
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
                k=_fmt(k["sustained"], unit) if k else "not run",
                a=_fmt(a["sustained"], unit) if a else "not run",
                r=ratio_text,
                t=_fmt(row["t1_target"], unit),
                kp=f"{row['kernel_pct_of_t1']:.1f}%" if k else "n/a",
                ap=f"{row['af_xdp_pct_of_t1']:.1f}%" if a else "n/a",
            )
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
                lines.append(f"- {backend} {r['bench']} {r['level']:g}: {other}")
    if not any_failed:
        lines.append("- No level failed a session.")
    lines += ["", "## Datapath lanes (AF_XDP)", ""]
    shown = False
    for r in docs.get("af_xdp", {}).get("runs", []):
        stats = r.get("lane_stats", [])
        if not stats:
            continue
        shown = True
        parts = []
        for st in stats:
            body = ", ".join(
                f"{k} {v}" for k, v in st.items() if k not in ("lane", "panicked")
            )
            parts.append(
                f"lane {st['lane']}: {body}{' PANICKED' if st['panicked'] else ''}"
            )
        lines.append(f"- {r['bench']} {r['level']:g}: " + "; ".join(parts))
    if shown:
        lines.append(
            "- The agent prints only the TCP frames and the UDP counters of a lane. It does "
            "not print the splitter counters (other_dropped, vlan_dropped, nd_unsupported, "
            "malformed), so frames that a lane drops are not visible here."
        )
    else:
        lines.append("- No lane line in the agent log.")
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
                f"- {backend} {r['bench']} {r['level']:g}: load {load[0]}, guest CPU "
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
