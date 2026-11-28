# SPDX-License-Identifier: GPL-3.0-only
"""QA-06 runner: the benchmark set on one KVM guest, kernel backend then AF_XDP.

    qa06.py OUTDIR [--agent PATH] [--steady S] [--levels BENCH=a,b,c] ...

Use bench/qa06/run.sh, which gains root through `sudo -n` and calls this file.
Every run is `fps-agent run` with the backend named in the plan, so a run is
forced and never falls back. Output, per backend, in OUTDIR:

    kernel.json, af_xdp.json   fps-bench/v1 documents (bench/compare.py reads them)
    summary.md, summary.json   the two backends against each other and against T1
    <backend>/                 plans, agent logs, snapshot lines of every level
"""

from __future__ import annotations

import argparse
import json
import os
import resource
import signal
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

import qa06_defs as defs
import qa06_host as hostinfo
import qa06_net as net
import qa06_parse as parse
import qa06_report as report

DEFAULT_AGENT = defs.ROOT / "target" / "release" / "fps-agent"
EXIT_OK = 0
EXIT_FAILED = 1
EXIT_USAGE = 2
READY_TIMEOUT = 30.0
NOFILE = 1_048_576


def raise_nofile() -> None:
    """Raises the open file limit of a child, which the kernel arm needs for held sessions."""
    soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    want = NOFILE if hard == resource.RLIM_INFINITY else min(NOFILE, hard)
    try:
        resource.setrlimit(resource.RLIMIT_NOFILE, (max(want, soft), max(want, hard)))
    except (ValueError, OSError):
        pass


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def parse_args(argv: list[str]) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0] if __doc__ else "")
    p.add_argument("outdir", type=Path)
    p.add_argument(
        "--agent",
        type=Path,
        default=DEFAULT_AGENT,
        help="fps-agent binary (cargo build --release)",
    )
    p.add_argument(
        "--backends", default="kernel,af_xdp", help="comma list, run in this order"
    )
    p.add_argument("--benchmarks", default=",".join(defs.BENCHMARKS))
    p.add_argument("--client-if", default="eth1")
    p.add_argument("--server-if", default="eth2")
    p.add_argument(
        "--ramp", type=int, default=defs.Timing.ramp, help="seconds of ramp up"
    )
    p.add_argument(
        "--steady", type=int, default=defs.Timing.steady, help="seconds of steady load"
    )
    p.add_argument(
        "--drain", type=int, default=defs.Timing.drain, help="seconds of ramp down"
    )
    p.add_argument("--levels", action="append", default=[], metavar="BENCH=a,b,c",
                   help="replace the ladder of a benchmark (repeatable)")  # fmt: skip
    p.add_argument(
        "--workers", type=int, default=0, help="plan workers, default one per vCPU"
    )
    p.add_argument(
        "--server-linger",
        type=int,
        default=12,
        help="seconds the kernel arm server outlives its load",
    )
    p.add_argument(
        "--smoke",
        action="store_true",
        help="run on a veth pair of its own, tiny ladders",
    )
    p.add_argument(
        "--dry-run",
        action="store_true",
        help="write the plans and print the commands, run nothing",
    )
    p.add_argument(
        "--detach-xdp",
        action="store_true",
        help="remove an XDP program from the data ports (not restored)",
    )
    p.add_argument(
        "--no-net",
        action="store_true",
        help="skip the network setup (tests with a fake agent)",
    )
    args = p.parse_args(argv)
    for name in ("ramp", "steady", "drain"):
        if getattr(args, name) < 1:
            p.error(f"--{name} must be at least 1")
    return args


def selected(args: argparse.Namespace) -> list[str]:
    names = [b for b in args.benchmarks.split(",") if b]
    for n in names:
        if n not in defs.BENCHMARKS:
            raise SystemExit(
                f"qa06: unknown benchmark {n!r}, choose from {', '.join(defs.BENCHMARKS)}"
            )
    return names


def ladders(args: argparse.Namespace) -> dict[str, tuple[float, ...]]:
    out = {
        n: (b.smoke_levels if args.smoke else b.levels)
        for n, b in defs.BENCHMARKS.items()
    }
    for spec in args.levels:
        name, sep, text = spec.partition("=")
        if not sep or name not in defs.BENCHMARKS:
            raise SystemExit(f"qa06: --levels {spec!r} is not BENCH=a,b,c")
        out[name] = defs.parse_levels(text)
    return out


def backends_of(args: argparse.Namespace) -> list[str]:
    names = [b for b in args.backends.split(",") if b]
    for n in names:
        if n not in defs.BACKENDS:
            raise SystemExit(f"qa06: unknown backend {n!r}, choose kernel or af_xdp")
    return names


def agent_argv(
    agent: Path, plan: Path, modules: Path, side: str, linger: int
) -> list[str]:
    return [str(agent), "run", "--plan", str(plan), "--modules", str(modules),
            "--side", side, "--linger", str(linger)]  # fmt: skip


def wait_listening(
    layout: net.Layout, proc: subprocess.Popen[bytes], port: int
) -> None:
    """Waits until the server process listens on the server port."""
    deadline = time.monotonic() + READY_TIMEOUT
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError("the server side ended before it listened")
        argv = [*layout.prefix("server"), "ss", "-Hltn", f"sport = :{port}"]
        if net.sh(argv, check=False).strip():
            return
        time.sleep(0.2)
    raise RuntimeError(
        f"the server side did not listen on port {port} in {READY_TIMEOUT:.0f} s"
    )


def run_level(
    args: argparse.Namespace,
    layout: net.Layout | None,
    backend: str,
    bench: defs.Benchmark,
    level: float,
    plan: dict[str, Any],
    workdir: Path,
    timing: defs.Timing,
    modules: Path,
) -> dict[str, Any]:
    """Runs one level and returns its record."""
    stem = f"{bench.id}-{level:g}"
    plan_path = workdir / f"{stem}.plan.json"
    defs.write_plan(plan, plan_path)
    sides = ["both"] if backend == "af_xdp" else ["server", "client"]
    procs: dict[str, subprocess.Popen[bytes]] = {}
    files: dict[str, tuple[Path, Path]] = {}
    before_cpu = hostinfo.cpu_times()
    load_before = hostinfo.loadavg()
    started = time.monotonic()
    timeout = timing.total() + args.server_linger + 60
    error = ""
    codes: dict[str, int] = {}
    try:
        for side in sides:
            out = workdir / f"{stem}.{side}.jsonl"
            log = workdir / f"{stem}.{side}.log"
            files[side] = (out, log)
            linger = args.server_linger if side == "server" else 2
            argv = agent_argv(args.agent, plan_path, modules, side, linger)
            prefix = (
                layout.prefix("server" if side == "server" else "client")
                if layout
                else []
            )
            procs[side] = subprocess.Popen(
                [*prefix, *argv],
                stdout=out.open("wb"),
                stderr=log.open("wb"),
            )
            if side == "server" and layout is not None and layout.use_namespaces:
                wait_listening(layout, procs[side], int(bench.params["server_port"]))
        for side, proc in procs.items():
            left = max(1.0, timeout - (time.monotonic() - started))
            codes[side] = proc.wait(timeout=left)
    except (subprocess.TimeoutExpired, RuntimeError) as e:
        error = str(e)
        for proc in procs.values():
            if proc.poll() is None:
                proc.send_signal(signal.SIGKILL)
                proc.wait()
        for side, proc in procs.items():
            codes.setdefault(
                side, proc.returncode if proc.returncode is not None else -9
            )
    seconds = time.monotonic() - started
    cpu = hostinfo.cpu_usage(before_cpu, hostinfo.cpu_times())
    client_side = "both" if backend == "af_xdp" else "client"
    try:
        snaps = parse.load_snapshots(files[client_side][0])
    except (OSError, ValueError, KeyError):
        snaps = []
    metrics = parse.level_metrics(snaps)
    logs = {
        s: parse.parse_log(files[s][1].read_text(encoding="utf-8", errors="replace"))
        for s in files
    }
    exit_code = max(codes.values()) if codes else EXIT_USAGE
    record: dict[str, Any] = {
        "bench": bench.id,
        "backend": backend,
        "level": level,
        "unit": bench.unit,
        "kind": bench.kind,
        "workers": len(plan["workers"]),
        "exit_code": exit_code,
        "exit_codes": codes,
        "error": error,
        "verdict": next((lg.verdict for lg in logs.values() if lg.verdict), ""),
        "seconds": round(seconds, 1),
        "metrics": metrics,
        "loadavg_before": load_before,
        "loadavg_after": hostinfo.loadavg(),
        "cpu": cpu,
        "bound": [b for lg in logs.values() for b in lg.bound],
        "lanes": sum(lg.lanes for lg in logs.values()),
        "lane_stats": [st for lg in logs.values() for st in lg.lane_stats],
        "failed_reasons": parse.failed_reasons(snaps, "client"),
        "lanes_panicked": sum(lg.lanes_panicked for lg in logs.values()),
        "files": {s: [str(f[0].name), str(f[1].name)] for s, f in files.items()},
    }
    if not snaps:
        record["error"] = record["error"] or "the agent wrote no snapshot line"
    record["passed"] = report.level_passed(bench.id, level, record) and not error
    return record


def default_workers(args: argparse.Namespace, vcpus: int) -> int:
    return args.workers if args.workers > 0 else vcpus


def run_backend(
    args: argparse.Namespace,
    backend: str,
    names: list[str],
    ladder: dict[str, tuple[float, ...]],
    timing: defs.Timing,
    workers: int,
    vcpus: int,
    modules: Path,
) -> tuple[list[dict[str, Any]], dict[str, Any]]:
    """Runs every level of one backend. Returns the records and the host facts."""
    workdir = args.outdir / backend
    workdir.mkdir(parents=True, exist_ok=True)
    first = defs.build_plan(
        defs.BENCHMARKS[names[0]], ladder[names[0]][0], backend, args.client_if,
        args.server_if, workers, vcpus, timing,
    )  # fmt: skip
    client_pool, server_pool = defs.pool_prefixes(first)
    layout: net.Layout | None = None
    runs: list[dict[str, Any]] = []
    host: dict[str, Any] = {}
    try:
        if not args.no_net:
            layout = net.Layout(
                args.client_if, args.server_if, client_pool, server_pool,
                use_namespaces=(backend == "kernel"),
            )  # fmt: skip
            layout.setup()
        # The facts are read through the namespaces that hold the ports.
        host = hostinfo.host_info(args.client_if, args.server_if)
        if layout is not None and layout.use_namespaces:
            host["ports"] = {
                "client": hostinfo.port_info(args.client_if, layout.prefix("client")),
                "server": hostinfo.port_info(args.server_if, layout.prefix("server")),
            }
            host["sysctl"] = hostinfo.sysctl_values(layout.prefix("client"))
            host["neigh_gc_thresh"] = layout.neigh
        for name in names:
            bench = defs.BENCHMARKS[name]
            for level in ladder[name]:
                plan = defs.build_plan(
                    bench,
                    level,
                    backend,
                    args.client_if,
                    args.server_if,
                    workers,
                    vcpus,
                    timing,
                )
                print(f"qa06: {backend} {name} {level:g}", flush=True)
                rec = run_level(
                    args, layout, backend, bench, level, plan, workdir, timing, modules
                )
                runs.append(rec)
                m = rec["metrics"]
                print(
                    f"qa06:   exit {rec['exit_code']} passed {rec['passed']} "
                    f"achieved {report.achieved(name, m)} failed_ratio {m.get('failed_ratio')} "
                    f"{rec['error']}",
                    flush=True,
                )
    finally:
        if layout is not None:
            layout.teardown()
    return runs, host


def dry_run(args: argparse.Namespace, names: list[str], ladder: dict[str, tuple[float, ...]],
            timing: defs.Timing, workers: int, vcpus: int) -> int:  # fmt: skip
    """Writes the plans and prints what a real run would execute."""
    modules = defs.stage_modules(args.outdir)
    total = 0
    for backend in backends_of(args):
        workdir = args.outdir / backend
        workdir.mkdir(parents=True, exist_ok=True)
        for name in names:
            bench = defs.BENCHMARKS[name]
            for level in ladder[name]:
                plan = defs.build_plan(bench, level, backend, args.client_if, args.server_if,
                                       workers, vcpus, timing)  # fmt: skip
                path = workdir / f"{name}-{level:g}.plan.json"
                defs.write_plan(plan, path)
                sides = ["both"] if backend == "af_xdp" else ["server", "client"]
                for side in sides:
                    where = "" if backend == "af_xdp" else (
                        f"ip netns exec {net.NS_SERVER if side == 'server' else net.NS_CLIENT} "
                    )  # fmt: skip
                    linger = args.server_linger if side == "server" else 2
                    argv = agent_argv(args.agent, path, modules, side, linger)
                    print(where + " ".join(argv))
                total += timing.total()
    print(f"qa06: dry run, {total} s of load, plans under {args.outdir}")
    return EXIT_OK


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    names = selected(args)
    ladder = ladders(args)
    backends = backends_of(args)
    timing = defs.Timing(args.ramp, args.steady, args.drain)
    args.outdir = args.outdir.resolve()
    args.outdir.mkdir(parents=True, exist_ok=True)
    raise_nofile()
    vcpus = hostinfo.vcpus()
    workers = default_workers(args, vcpus)
    if args.dry_run:
        return dry_run(args, names, ladder, timing, workers, vcpus)
    if os.geteuid() != 0 and not args.no_net:
        print("qa06: needs root for AF_XDP and namespaces, use run.sh", file=sys.stderr)
        return EXIT_USAGE
    if not args.agent.is_file() or not os.access(args.agent, os.X_OK):
        print(
            f"qa06: {args.agent} is not an executable agent, run cargo build --release -p fps-agent",
            file=sys.stderr,
        )
        return EXIT_USAGE
    args.agent = args.agent.resolve()
    smoke_made = False
    exit_code = EXIT_OK
    try:
        if args.smoke:
            args.client_if, args.server_if = net.smoke_up()
            smoke_made = True
        if not args.no_net:
            for interface in (args.client_if, args.server_if):
                if net.xdp_attached(interface):
                    if not args.detach_xdp:
                        print(
                            f"qa06: an XDP program is attached to {interface}; detach it or pass --detach-xdp",
                            file=sys.stderr,
                        )
                        return EXIT_USAGE
                    net.sh(["ip", "link", "set", "dev", interface, "xdp", "off"])
        modules = defs.stage_modules(args.outdir)
        docs: dict[str, dict[str, Any]] = {}
        for backend in backends:
            runs, host = run_backend(
                args, backend, names, ladder, timing, workers, vcpus, modules
            )
            bound = [b for r in runs for b in r["bound"]]
            unique = {
                (
                    b["port"],
                    b["attach"],
                    tuple(b["queue_modes"]),
                    b["xdp_driver_mode"],
                ): b
                for b in bound
            }
            doc = report.result_document(
                backend, host, runs, utc_now(),
                f"bench/qa06 run of {args.agent.name} with the backend {backend} forced in the plan",
                {"bound_modes": list(unique.values()), "workers": workers,
                 "timing": {"ramp": timing.ramp, "steady": timing.steady, "drain": timing.drain},
                 "smoke": args.smoke},
            )  # fmt: skip
            docs[backend] = doc
            (args.outdir / f"{backend}.json").write_text(
                json.dumps(doc, indent=2) + "\n", encoding="utf-8"
            )
            if any(not r["passed"] for r in runs):
                exit_code = EXIT_FAILED
        summ = report.summary(docs)
        (args.outdir / "summary.json").write_text(
            json.dumps(summ, indent=2) + "\n", encoding="utf-8"
        )
        text = report.render_markdown(docs, summ)
        if args.smoke:
            text = "NOT A RESULT: smoke run on a veth pair in a sandbox.\n\n" + text
        (args.outdir / "summary.md").write_text(text, encoding="utf-8")
        print(text)
    finally:
        if smoke_made:
            net.smoke_down()
    return exit_code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
