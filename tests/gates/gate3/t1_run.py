# SPDX-License-Identifier: GPL-3.0-only
"""The driver of the T1 stage. t1.sh calls it as root.

    python3 -I t1_run.py run OUT --profile gate|small [--client-if IF]
                                 [--server-if IF] [--agent PATH]
    python3 -I t1_run.py publish OUT DEST

``run`` checks the checkout and the agent, records the host, samples the steal
time with steal.sh of TRN-41, and makes the runs of t1_plan.py. A run whose
steal is above 1% is void and runs again in a directory of its own, so every
run stays on disk. The warm up run that starts the gate profile runs once, void
or not. It judges nothing else: gate3_report.py reads the files.

``publish`` copies the files of a finished run for a commit: it gzips the logs
and the snapshot lines, leaves out the module copies, and removes every MAC
address.

Files under OUT/t1: context.json, attempts.jsonl (one line a finished run),
steal.tsv, and runs/SLOT.aN/ with the output of bench/qa06 and runner.log.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import os
import platform
import re
import signal
import subprocess
import sys
import time
from collections.abc import Callable, Sequence
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE), str(ROOT / "bench" / "qa06")]

import gate3_report as gate
import qa06  # type: ignore[import-not-found, unused-ignore]
import qa06_defs as defs  # type: ignore[import-not-found, unused-ignore]
import qa06_host as hostinfo  # type: ignore[import-not-found, unused-ignore]
import t1_plan

STEAL_SH = ROOT / "engine" / "fps-datapath" / "results" / "trn41" / "steal.sh"
QA06_SH = ROOT / "bench" / "qa06" / "run.sh"
# A run that takes this many seconds more than planned is stopped.
GRACE_S = 600
# How long to wait for the steal sample that closes the window of a run.
SAMPLE_WAIT_S = 10.0
MAC = re.compile(
    r"(?<![0-9A-Fa-f:])(?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}(?![0-9A-Fa-f:])"
)

Runner = Callable[[Sequence[str], Path, float], int]


class CannotRun(Exception):
    """The stage cannot run on this host or from this checkout."""


def git(*args: str) -> str:
    # The relay runs as root in a checkout of another user.
    done = subprocess.run(
        ["git", "-c", f"safe.directory={ROOT}", "-C", str(ROOT), *args],
        capture_output=True, text=True, check=False,
    )  # fmt: skip
    if done.returncode != 0:
        raise CannotRun(f"git {' '.join(args)} failed: {done.stderr.strip()}")
    return done.stdout.strip()


def sha256(path: Path) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def checkout_commit(agent: Path) -> str:
    """The commit of the run. Refuses a dirty checkout and an older agent."""
    dirty = git("status", "--porcelain")
    if dirty:
        first = dirty.splitlines()[0]
        raise CannotRun(f"the checkout is dirty ({first}), commit or clean it first")
    commit = git("rev-parse", "HEAD")
    committed = int(git("show", "-s", "--format=%ct", "HEAD"))
    if not agent.is_file() or not os.access(agent, os.X_OK):
        raise CannotRun(f"{agent} is not an executable agent")
    if agent.stat().st_mtime < committed:
        raise CannotRun(
            f"{agent} is older than the commit {commit[:12]} that it would be recorded "
            "with: build it from this checkout, into a new target directory"
        )
    return commit


def shipped_target(agent: Path, profile: str) -> str:
    """The target of the agent. The gate profile measures only what ships (AGT-33)."""
    target = str(hostinfo.agent_target(agent))
    if warning := hostinfo.target_warning(agent, target):
        if profile == "gate":
            raise CannotRun(f"{warning}. Build it with: {qa06.BUILD_COMMAND}")
        print(f"t1: {warning}", file=sys.stderr, flush=True)
    return target


def allocators(stage: Path) -> str:
    """The allocator that the agent of the runs named in its start lines."""
    named: set[str] = set()
    for path in stage.glob("runs/*/af_xdp.json"):
        try:
            doc = json.loads(path.read_text(encoding="utf-8"))
            named.add(doc["host"]["agent"]["allocator"])
        except (OSError, ValueError, KeyError, TypeError):
            continue
    return "; ".join(sorted(named)) or "not stated"


def hypervisor() -> str:
    try:
        done = subprocess.run(
            ["systemd-detect-virt", "--vm"],
            capture_output=True, text=True, check=False, timeout=20,
        )  # fmt: skip
    except (OSError, subprocess.TimeoutExpired):
        return "unknown"
    return done.stdout.strip() or "unknown"


def port_speed(interface: str) -> int | None:
    """The speed of a port in Mbit/s, or None when the port does not say."""
    try:
        speed = int(Path(f"/sys/class/net/{interface}/speed").read_text())
    except (OSError, ValueError):
        return None
    return speed if speed > 0 else None


def host_facts() -> dict[str, Any]:
    mem = 0.0
    for line in Path("/proc/meminfo").read_text(encoding="utf-8").splitlines():
        if line.startswith("MemTotal:"):
            mem = round(int(line.split()[1]) / 1024 / 1024, 1)
    return {
        "hostname": platform.node(),
        "vcpus": len(os.sched_getaffinity(0)),
        "hypervisor": hypervisor(),
        "memory_gib": mem,
        "kernel": platform.release(),
    }


def planned_seconds(slot: t1_plan.Slot) -> int:
    """The seconds that bench/qa06 expects one run of a slot to take."""
    total = int(qa06.BACKEND_SETUP)
    for level in slot.levels:
        timing = defs.level_timing(
            slot.row,
            level,
            defs.Timing(steady=slot.steady),
            defs.CONCURRENCY_OPEN_RATE,
        )
        total += qa06.START_AFXDP + timing.total() + defs.CLIENT_LINGER
    return total


def uptime_us() -> int:
    """The clock that steal.sh writes in its second column."""
    return int(float(Path("/proc/uptime").read_text().split()[0]) * 1_000_000)


def run_process(argv: Sequence[str], log: Path, timeout: float) -> int:
    """Runs one command with its output in `log`, and returns its exit code."""
    # bench/qa06 asks git for the commit, and may run as root in a checkout of
    # another user.
    env = {
        **os.environ,
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": "safe.directory",
        "GIT_CONFIG_VALUE_0": str(ROOT),
    }
    with log.open("wb") as out:
        proc = subprocess.Popen(
            list(argv),
            stdout=out,
            stderr=subprocess.STDOUT,
            start_new_session=True,
            env=env,
        )
        try:
            return proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            stop(proc)
            return -int(signal.SIGKILL)
        except BaseException:
            stop(proc)
            raise


def stop(proc: subprocess.Popen[bytes]) -> None:
    """Stops a run. SIGINT first, so the runner restores the ports and its veth."""
    os.killpg(proc.pid, signal.SIGINT)
    try:
        proc.wait(timeout=60)
    except subprocess.TimeoutExpired:
        os.killpg(proc.pid, signal.SIGKILL)
        proc.wait()


def interrupted(number: int, frame: object) -> None:
    raise KeyboardInterrupt


def wait_for_sample(steal: Path, at: int) -> None:
    """Waits until steal.sh has written a row at or after `at`."""
    deadline = time.monotonic() + SAMPLE_WAIT_S
    while time.monotonic() < deadline:
        rows = gate.steal_rows(steal)
        if rows and rows[-1][0] >= at:
            return
        time.sleep(0.2)


def command(slot: t1_plan.Slot, out: Path, common: Sequence[str]) -> list[str]:
    args = [str(out), *common, *slot.args]
    if slot.kind == "figure":
        return [sys.executable, "-I", str(HERE / "t1_http.py"), slot.row, *args]
    return [str(QA06_SH), *args]


def make_runs(
    stage: Path,
    plan: Sequence[t1_plan.Slot],
    common: Sequence[str],
    runner: Runner = run_process,
    clock: Callable[[], int] = uptime_us,
    wait: Callable[[Path, int], None] = wait_for_sample,
) -> None:
    """Makes every planned run, and runs a void one again."""
    steal = stage / "steal.tsv"
    ledger = stage / "attempts.jsonl"
    for slot in plan:
        for attempt in range(1, t1_plan.MAX_ATTEMPTS + 1):
            out = stage / "runs" / f"{slot.name}.a{attempt}"
            out.mkdir(parents=True)
            print(f"t1: {slot.name} attempt {attempt}", flush=True)
            start = clock()
            code = runner(
                command(slot, out, common),
                out / "runner.log",
                planned_seconds(slot) + GRACE_S,
            )
            end = clock()
            wait(steal, end)
            pct = gate.steal_pct(gate.steal_rows(steal), start, end)
            entry = {
                "slot": slot.name,
                "attempt": attempt,
                "dir": out.name,
                "start_us": start,
                "end_us": end,
                "exit_code": code,
            }
            discarded = slot.kind == "warmup"
            if discarded:
                entry["discarded"] = True
            with ledger.open("a", encoding="utf-8") as f:
                f.write(json.dumps(entry) + "\n")
            shown = "not read" if pct is None else f"{pct:.2f}%"
            print(
                f"t1: {slot.name} attempt {attempt} exit {code}, steal {shown}",
                flush=True,
            )
            if discarded or pct is None or pct <= t1_plan.STEAL_LIMIT_PCT:
                break
            print(f"t1: {slot.name} attempt {attempt} is void", flush=True)


def write_context(stage: Path, context: dict[str, Any]) -> None:
    (stage / "context.json").write_text(
        json.dumps(context, indent=2) + "\n", encoding="utf-8"
    )


def now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def run(args: argparse.Namespace) -> None:
    if os.geteuid() != 0:
        raise CannotRun("needs root, use t1.sh")
    profile: str = args.profile
    if profile == "gate":
        if not args.client_if or not args.server_if or args.client_if == args.server_if:
            raise CannotRun("the gate profile needs --client-if and --server-if")
        for port in (args.client_if, args.server_if):
            if not Path(f"/sys/class/net/{port}").exists():
                raise CannotRun(f"there is no port {port}")
    stage: Path = args.out.resolve() / "t1"
    if stage.exists():
        raise CannotRun(f"{stage} exists, give a new output directory")
    agent: Path = args.agent.resolve()
    commit = checkout_commit(agent)
    target = shipped_target(agent, profile)
    facts = host_facts()
    lowest = min(t1_plan.THROUGHPUT_LEVELS)
    if profile == "gate" and facts["vcpus"] > lowest:
        raise CannotRun(
            f"{facts['vcpus']} vCPUs: the throughput level of {lowest} flows gives a "
            "worker no session, and the agent refuses such a plan"
        )
    plan = t1_plan.slots(profile, facts["vcpus"])
    expected = sum(planned_seconds(s) for s in plan)
    print(
        f"t1: {profile} profile, {len(plan)} runs, expected total "
        f"{qa06.format_duration(expected)}; a void run adds its own time, and at most "
        f"{t1_plan.MAX_ATTEMPTS} attempts of every run give "
        f"{qa06.format_duration(expected * t1_plan.MAX_ATTEMPTS)}",
        flush=True,
    )
    stage.mkdir(parents=True)
    context: dict[str, Any] = {
        "profile": profile,
        "ran_on": {"host": facts["hostname"]},
        "commit": commit,
        "agent_sha256": sha256(agent),
        "agent_target": target,
        "expected_seconds": expected,
        "started": now(),
        **facts,
    }
    if profile == "gate":
        context["ports"] = {
            side: {"interface": port, "speed_mbit": port_speed(port)}
            for side, port in (("client", args.client_if), ("server", args.server_if))
        }
    write_context(stage, context)
    # A stopped stage still stops its run and its sampler.
    signal.signal(signal.SIGTERM, interrupted)
    common = t1_plan.common_args(
        profile, args.client_if or "", args.server_if or "", str(agent)
    )
    sampler = subprocess.Popen(
        ["bash", str(STEAL_SH), str(stage / "steal.tsv"), "86400"],
        stdout=subprocess.DEVNULL,
        start_new_session=True,
    )
    try:
        time.sleep(2)  # the first sample comes before the first window
        make_runs(stage, plan, common)
    finally:
        os.killpg(sampler.pid, signal.SIGTERM)
        sampler.wait()
    context["agent_allocator"] = allocators(stage)
    context["agent_sha256_end"] = sha256(agent)
    context["commit_end"] = git("rev-parse", "HEAD")
    context["ended"] = now()
    write_context(stage, context)


def publish(source: Path, dest: Path) -> None:
    """Copies the files of a run for a commit, without MAC addresses."""
    if not (source / "t1" / "context.json").is_file():
        raise CannotRun(f"{source} holds no t1 run")
    if dest.exists():
        raise CannotRun(f"{dest} exists, give a new directory")
    for path in sorted(p for p in source.rglob("*") if p.is_file()):
        rel = path.relative_to(source)
        if "modules" in rel.parts:
            continue
        data = path.read_bytes()
        try:
            data = MAC.sub("<removed>", data.decode("utf-8")).encode("utf-8")
        except UnicodeDecodeError as e:
            raise CannotRun(f"{path} is not text, so it is not published: {e}") from e
        target = dest / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        if (
            "runs" in rel.parts
            and path.suffix in (".jsonl", ".log")
            and rel.name != "runner.log"
        ):
            target = target.with_name(target.name + ".gz")
            target.write_bytes(gzip.compress(data, mtime=0))
        else:
            target.write_bytes(data)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    sub = p.add_subparsers(dest="command", required=True)
    r = sub.add_parser("run")
    r.add_argument("out", type=Path)
    r.add_argument("--profile", choices=t1_plan.PROFILES, required=True)
    r.add_argument("--client-if")
    r.add_argument("--server-if")
    r.add_argument("--agent", type=Path, default=qa06.DEFAULT_AGENT)
    u = sub.add_parser("publish")
    u.add_argument("source", type=Path)
    u.add_argument("dest", type=Path)
    args = p.parse_args(argv)
    try:
        if args.command == "run":
            run(args)
        else:
            publish(args.source, args.dest)
    except CannotRun as e:
        print(f"t1: cannot run: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
