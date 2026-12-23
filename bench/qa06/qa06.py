# SPDX-License-Identifier: GPL-3.0-only
"""QA-06 runner: the benchmark set on one KVM guest, kernel backend then AF_XDP.

    qa06.py OUTDIR [--agent PATH] [--steady S] [--levels BENCH=a,b,c] ...
    qa06.py OUTDIR --preset trn31 [--dry-run]     the set that TRN-31 asks for
    qa06.py OUTDIR2 --preset trn31 --refine OUTDIR [--dry-run]
                                                  step two: rungs between the best sustained
                                                  and the first failed level of OUTDIR
    qa06.py OUTDIR --backends af_xdp --benchmarks none --sustain 1800 --sustain-level L --overload-step
                                                  one long run and the overload step at L

Use bench/qa06/run.sh, which gains root through `sudo -n` and calls this file.
Every run is `fps-agent run` with the backend named in the plan, so a run is
forced and never falls back. Output, per backend, in OUTDIR:

    kernel.json, af_xdp.json   fps-bench/v1 documents (bench/compare.py reads them)
    summary.md, summary.json   the two backends against each other and against T1
    <backend>/                 plans, agent logs, snapshot lines of every level
"""

from __future__ import annotations

import argparse
import dataclasses
import json
import os
import re
import resource
import signal
import subprocess
import sys
import time
from collections.abc import Sequence
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

import qa06_defs as defs
import qa06_host as hostinfo
import qa06_net as net
import qa06_parse as parse
import qa06_refine as refine
import qa06_report as report

# The agent that ships: the static musl build of release.yml (AGT-33).
DEFAULT_AGENT = (
    defs.ROOT / "target" / hostinfo.SHIPPED_TARGET_DIR / "release" / "fps-agent"
)
BUILD_COMMAND = f"cargo build --release --locked --target {hostinfo.SHIPPED_TARGET_DIR} -p fps-agent"
EXIT_OK = 0
EXIT_FAILED = 1
EXIT_USAGE = 2
READY_TIMEOUT = 30.0
# Open files of a process and of the host. The kernel arm holds one socket per session side, a
# process per side, so the T1 target of 2,000,000 sessions needs 2,000,000 descriptors in each
# process and 4,000,000 in the host. 2^20 stopped the run at 524,224 live sessions (bug 839).
# 2^22 is the value of the image (fs.file-max, fs.nr_open, LimitNOFILE).
NOFILE = 4_194_304
PROC_FS = Path("/proc/sys/fs")
# Options that a preset fills when the command line leaves them out.
PLAIN_DEFAULTS: dict[str, Any] = {
    "backends": "kernel,af_xdp",
    "one_worker": False,
    "repeat": 1,
    "repeat_only": "",
    "sustain": "0",
}
PRESETS: dict[str, dict[str, Any]] = {
    # What the QA-06 acceptance asks for on fps-qa06: the two ladders of session
    # rate and concurrency three times with one worker per vCPU, the rows with
    # one worker, and the hold runs at the compared session rate level: three of
    # 120 s and one of 600 s (round 5).
    "trn31": {
        "backends": "kernel,af_xdp",
        "one_worker": True,
        "repeat": 3,
        "repeat_only": "session_rate,concurrency",
        "sustain": "120,120,120,600",
    }
}
MEMORY_LIMIT = re.compile(r"auto|off|\d+(\.\d+)?\s*([KMGT]i?B?)?", re.IGNORECASE)
SUSTAIN_BENCH = "session_rate"
# The hold runs step down to a lower measured level when a run is not held, until a level
# holds or this many more levels have failed (QA-06 round 4).
STEADY_STEP_DOWN = 3
SUSTAIN = re.compile(r"\d+(,\d+)*")
# At most this many levels extend one ladder of one backend. A ladder still at its top after
# them is marked as such. 1.1 ** 8 is 2.1 times the top rung.
MAX_EXTENSIONS = 8
# Seconds that a kernel level costs beyond its phases, and an AF_XDP level, for the estimate.
START_KERNEL = 2
START_AFXDP = 4
BACKEND_SETUP = 10


def raise_fs_floor(
    proc_fs: Path = PROC_FS, want: int = NOFILE
) -> dict[str, tuple[int, int]]:
    """Raises fs.nr_open and fs.file-max to at least `want`, as far as the host allows.

    A hard limit above fs.nr_open (2^20 on a stock kernel) is refused, and fs.file-max bounds
    the sockets of both processes together. Returns name -> (before, after) of what it read.
    """
    seen: dict[str, tuple[int, int]] = {}
    for name in ("nr_open", "file-max"):
        path = proc_fs / name
        try:
            before = int(path.read_text())
        except (OSError, ValueError):
            continue
        after = before
        if before < want:
            try:
                path.write_text(f"{want}\n")
                after = int(path.read_text())
            except (OSError, ValueError):
                pass
        seen[name] = (before, after)
    return seen


def raise_nofile(proc_fs: Path = PROC_FS, want: int = NOFILE) -> int:
    """Raises the open file limit of a child, which the kernel arm needs for held sessions.

    Returns the soft limit that results.
    """
    raise_fs_floor(proc_fs, want)
    soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    if hard == resource.RLIM_INFINITY:
        attempts = [(max(want, soft), hard)]
    else:
        # Raise the hard limit too (root, up to fs.nr_open); else take what the hard limit gives.
        attempts = [
            (max(want, soft), max(want, hard)),
            (max(min(want, hard), soft), hard),
        ]
    for pair in attempts:
        try:
            resource.setrlimit(resource.RLIMIT_NOFILE, pair)
            break
        except (ValueError, OSError):
            continue
    return resource.getrlimit(resource.RLIMIT_NOFILE)[0]


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


# Agent settings for measurement (AGT-32). A run with any of them is diagnostic.
AGENT_FLAGS = (
    "lane-spin-passes",
    "lane-idle-sleep-us",
    "tcp-backlog",
    "tcp-rto-ms",
    "lanes",
    # TRN-41 step 4: the timer slack of the lane threads.
    "lane-timer-slack-ns",
)
AGENT_FLAG = re.compile(r"(?P<name>[a-z-]+)=(?P<value>\d+)")


def parse_args(argv: list[str]) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0] if __doc__ else "")
    p.add_argument("outdir", type=Path)
    p.add_argument(
        "--agent",
        type=Path,
        default=DEFAULT_AGENT,
        help=f"fps-agent binary (default: the build of `{BUILD_COMMAND}`)",
    )
    p.add_argument(
        "--backends",
        default=None,
        help="comma list, run in this order (default kernel,af_xdp)",
    )
    p.add_argument(
        "--benchmarks",
        default=",".join(defs.BENCHMARKS),
        help="comma list, or none for no ladder (with --sustain-level or --overload-level)",
    )
    p.add_argument("--client-if", default="eth1")
    p.add_argument("--server-if", default="eth2")
    p.add_argument(
        "--ramp", type=int, default=defs.Timing.ramp, help="seconds of ramp up"
    )
    p.add_argument(
        "--steady",
        type=int,
        default=defs.Timing.steady,
        help="seconds of steady load of every level",
    )
    p.add_argument(
        "--drain", type=int, default=defs.Timing.drain, help="seconds of ramp down"
    )
    p.add_argument("--levels", action="append", default=[], metavar="BENCH=a,b,c",
                   help="replace the ladder of a benchmark (repeatable)")  # fmt: skip
    p.add_argument("--one-worker-levels", action="append", default=[], metavar="BENCH=a,b,c",
                   help="replace the one worker ladder of a benchmark (repeatable)")  # fmt: skip
    p.add_argument(
        "--workers", type=int, default=0, help="plan workers, default one per vCPU"
    )
    p.add_argument(
        "--one-worker",
        action="store_true",
        default=None,
        help="also run the ladders with one worker, on levels of their own",
    )
    p.add_argument(
        "--repeat",
        type=int,
        default=None,
        help="run each ladder of the full worker series N times and show the range (default 1)",
    )
    p.add_argument(
        "--repeat-only",
        default=None,
        metavar="BENCH,BENCH",
        help="repeat only these benchmarks (default: all selected)",
    )
    p.add_argument(
        "--sustain",
        default=None,
        metavar="SECONDS[,SECONDS...]",
        help=(
            "the hold runs: per backend, run session_rate at its compared level once for each "
            "SECONDS of steady load, stop the level at its first run that is not held, and step "
            "down the measured levels (trn31: 120,120,120,600; 0: none)"
        ),
    )
    p.add_argument(
        "--sustain-level",
        type=float,
        default=None,
        help="the level of the hold runs when this run has no session_rate ladder to take it from",
    )
    p.add_argument(
        "--overload-step",
        action="store_true",
        help=(
            "per backend, after the hold runs, one run with the overload step of TRN-41 at the "
            "held level (or --overload-level): the level for 30 s, --overload-factor times it for "
            "--overload-seconds, the level for --overload-after more"
        ),
    )
    p.add_argument(
        "--overload-factor",
        type=float,
        default=defs.OVERLOAD_FACTOR,
        help="the offered rate of the overload step over the level (default %(default)s)",
    )
    p.add_argument(
        "--overload-seconds",
        type=int,
        default=defs.OVERLOAD_STEP,
        help="seconds of the overload step (default %(default)s)",
    )
    p.add_argument(
        "--overload-after",
        type=int,
        default=defs.OVERLOAD_AFTER,
        help=(
            "seconds at the level after the overload step (default %(default)s, "
            f"more than the {defs.OVERLOAD_RECOVER} s that the check leaves out)"
        ),
    )
    p.add_argument(
        "--overload-level",
        type=float,
        default=None,
        help="the level of --overload-step instead of the held level",
    )
    p.add_argument(
        "--preset",
        choices=sorted(PRESETS),
        default=None,
        help="trn31: both backends, one worker rows, three repeats of session_rate and concurrency, 120 s steady",
    )
    p.add_argument(
        "--refine",
        type=Path,
        default=None,
        metavar="PREV_OUTDIR",
        help=(
            "second step: read the results of PREV_OUTDIR, and for each backend run extra rungs of "
            "session_rate and concurrency between the best sustained level and the first failed level "
            "until adjacent rungs are at most 10%% apart. Runs nothing else, except the --sustain run "
            "at the refined best level. The new OUTDIR holds both passes"
        ),
    )
    p.add_argument(
        "--refine-benchmarks",
        default=",".join(refine.REFINE_BENCHMARKS),
        metavar="BENCH,BENCH",
        help="the benchmarks that --refine refines",
    )
    p.add_argument(
        "--max-extensions",
        type=int,
        default=MAX_EXTENSIONS,
        metavar="N",
        help=(
            "a session_rate or concurrency ladder that a backend passes at its top rung is extended "
            "upward in the same run, in steps of at most 10%%, until a level that no repeat passed; "
            "at most N levels per ladder and backend (0 turns it off)"
        ),
    )
    p.add_argument(
        "--memory-limit",
        default=None,
        metavar="auto|off|SIZE",
        help="passed to the agent as --memory-limit (default: the agent's own default)",
    )
    p.add_argument(
        "--agent-flag",
        action="append",
        default=[],
        metavar="NAME=VALUE",
        help=(
            "diagnostic (AGT-32): pass --NAME VALUE to every AF_XDP agent process. NAME is one of "
            + ", ".join(AGENT_FLAGS)
            + ". A run with it is marked diagnostic and is never compared or published"
        ),
    )
    p.add_argument(
        "--concurrency-open-rate",
        type=int,
        default=defs.CONCURRENCY_OPEN_RATE,
        metavar="N",
        help=(
            "sessions a second at which a concurrency level opens: its ramp is the larger of "
            "--ramp and the level over N, rounded up (default %(default)s; 0: --ramp for every "
            "level). A concurrency level run with another value is diagnostic and never compared"
        ),
    )
    p.add_argument(
        "--server-linger",
        type=int,
        default=0,
        help="seconds the kernel arm server outlives its load; 0 derives it from the client's longest run",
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
    preset = PRESETS.get(args.preset or "", {})
    for key, default in {**PLAIN_DEFAULTS, **preset}.items():
        if getattr(args, key) is None:
            setattr(args, key, default)
    if args.repeat < 1:
        p.error("--repeat must be at least 1")
    if not SUSTAIN.fullmatch(str(args.sustain)):
        p.error("--sustain is 0 or a comma list of seconds such as 120,120,120,600")
    args.hold = tuple(int(x) for x in str(args.sustain).split(",") if int(x) > 0)
    if args.overload_level is not None:
        args.overload_step = True
    if not 1 < args.overload_factor < float("inf"):
        p.error("--overload-factor must be above 1")
    if args.overload_seconds < 1:
        p.error("--overload-seconds must be at least 1")
    if args.overload_after <= defs.OVERLOAD_RECOVER:
        p.error(f"--overload-after must be above {defs.OVERLOAD_RECOVER}")
    if args.benchmarks == "none":
        args.benchmarks = ""
        if args.sustain_level is None and args.overload_level is None:
            p.error("--benchmarks none needs --sustain-level or --overload-level")
    if args.concurrency_open_rate < 0:
        p.error("--concurrency-open-rate must be 0 or more")
    if args.max_extensions < 0:
        p.error("--max-extensions must be 0 or more")
    if args.refine is not None:
        unknown = [
            b
            for b in args.refine_benchmarks.split(",")
            if b and b not in defs.BENCHMARKS
        ]
        if unknown:
            p.error(f"--refine-benchmarks names unknown benchmarks {unknown}")
        if args.refine.resolve() == args.outdir.resolve():
            p.error("--refine reads another OUTDIR than the one it writes")
    if args.memory_limit is not None and not MEMORY_LIMIT.fullmatch(args.memory_limit):
        p.error("--memory-limit is auto, off, or a size such as 512M or 4G")
    flags: dict[str, str] = {}
    for item in args.agent_flag:
        m = AGENT_FLAG.fullmatch(item)
        if m is None or m["name"] not in AGENT_FLAGS:
            p.error(
                f"--agent-flag {item!r}: NAME=VALUE with NAME one of {', '.join(AGENT_FLAGS)} and VALUE digits"
            )
        if m["name"] in flags:
            p.error(f"--agent-flag {m['name']} is given twice")
        flags[m["name"]] = m["value"]
    if flags and backends_of(args) != ["af_xdp"]:
        p.error("--agent-flag needs --backends af_xdp")
    args.agent_flags = flags
    return args


def selected(args: argparse.Namespace) -> list[str]:
    names = [b for b in args.benchmarks.split(",") if b]
    for n in names:
        if n not in defs.BENCHMARKS:
            raise SystemExit(
                f"qa06: unknown benchmark {n!r}, choose from {', '.join(defs.BENCHMARKS)}"
            )
    return names


def ladders(
    args: argparse.Namespace, backend: str = "kernel", workers: int = 1
) -> dict[str, tuple[float, ...]]:
    """The ladders of the full series of one backend, before any extension.

    `workers` is the number that the series runs with. Only a smoke ladder follows
    it, and a ladder that --levels names stays as named.
    """
    out = {
        n: (b.smoke_levels_for(workers) if args.smoke else b.levels_of(backend))
        for n, b in defs.BENCHMARKS.items()
    }
    return _override(out, args.levels, "--levels")


def one_worker_ladders(args: argparse.Namespace) -> dict[str, tuple[float, ...]]:
    out = {
        n: (b.smoke_levels if args.smoke else b.one_worker_levels)
        for n, b in defs.BENCHMARKS.items()
    }
    return _override(out, args.one_worker_levels, "--one-worker-levels")


def _override(
    out: dict[str, tuple[float, ...]], specs: list[str], option: str
) -> dict[str, tuple[float, ...]]:
    for spec in specs:
        name, sep, text = spec.partition("=")
        if not sep or name not in defs.BENCHMARKS:
            raise SystemExit(f"qa06: {option} {spec!r} is not BENCH=a,b,c")
        out[name] = defs.parse_levels(text)
    return out


def backends_of(args: argparse.Namespace) -> list[str]:
    names = [b for b in args.backends.split(",") if b]
    for n in names:
        if n not in defs.BACKENDS:
            raise SystemExit(f"qa06: unknown backend {n!r}, choose kernel or af_xdp")
    return names


@dataclass(frozen=True)
class Item:
    """One level of the run: a row series, a benchmark, an offered load, a repeat."""

    series: str
    bench: str
    level: float
    repeat: int
    workers: int
    timing: defs.Timing
    # A level that extends a ladder upward (the run found its top rung passed).
    extended: bool = False
    # The attempt of the hold runs: 1 at the compared level, then one per level stepped down to.
    attempt: int = 1
    # The hold run of its attempt (1 to `hold_runs`).
    hold: int = 1
    hold_runs: int = 1

    @property
    def stem(self) -> str:
        """The file stem. The plain first run of the full series keeps the plain name."""
        text = f"{self.bench}-{self.level:g}"
        if self.series == "one_worker":
            text += f".w{self.workers}"
        elif self.series == "refine":
            text += ".refine"
        elif self.series == "steady":
            text += f".steady{self.timing.steady}"
            if self.hold > 1:
                text += f".h{self.hold}"
        elif self.series == "overload":
            text += ".overload"
        if self.repeat > 1:
            text += f".r{self.repeat}"
        return text

    @property
    def tag(self) -> str:
        """Appended to the run id of the plan, so no two levels share one."""
        return self.stem.removeprefix(f"{self.bench}-{self.level:g}").replace(".", "-")


def repeats_of(args: argparse.Namespace, name: str) -> int:
    """How often the full series of one benchmark runs: --repeat, or once outside --repeat-only."""
    only = {n for n in args.repeat_only.split(",") if n}
    unknown = only - set(defs.BENCHMARKS)
    if unknown:
        raise SystemExit(
            f"qa06: --repeat-only names unknown benchmarks {sorted(unknown)}"
        )
    return int(args.repeat) if (not only or name in only) else 1


def level_timing(
    args: argparse.Namespace, bench: str, level: float, timing: defs.Timing
) -> defs.Timing:
    """The timing of one level, or a stop for a level whose ramp is too long to run."""
    own = defs.level_timing(bench, level, timing, args.concurrency_open_rate)
    if refusal := defs.ramp_refusal(bench, level, own):
        raise SystemExit(f"qa06: {refusal}")
    return own


def plan_items(
    args: argparse.Namespace,
    names: list[str],
    ladder: dict[str, tuple[float, ...]],
    single: dict[str, tuple[float, ...]],
    timing: defs.Timing,
    workers: int,
) -> list[Item]:
    """The levels of one backend in the order they run, without the steady run.

    The full series comes first. A repeat runs the whole ladder again, so the
    repeats of one benchmark are spread over time and a noisy minute of the host
    does not fall on one repeat only. The steady run needs the best level of
    the ladder, so `steady_item` makes it when the ladder is done.
    """
    items: list[Item] = []
    for name in names:
        times = repeats_of(args, name)
        for rep in range(1, times + 1):
            items += [
                Item("vcpu", name, v, rep, workers, level_timing(args, name, v, timing))
                for v in ladder[name]
            ]
    if args.one_worker:
        for name in names:
            items += [
                Item("one_worker", name, v, 1, 1, level_timing(args, name, v, timing))
                for v in single[name]
            ]
    return items


def steady_item(
    args: argparse.Namespace,
    runs: list[dict[str, Any]],
    timing: defs.Timing,
    workers: int,
    tried: Sequence[float] = (),
) -> Item | None:
    """The first hold run of the next level of this backend, or None.

    The first level is the compared session rate level (the highest level that passed
    in every repeat), or --sustain-level. After a run that was not held the next is the
    highest measured level below the last one tried that passed in every repeat of the
    ladder. None when there is no such level, so the backend has no held level.
    `hold_items` gives the other hold runs of the level.
    """
    if not args.hold:
        return None
    if not tried:
        level = args.sustain_level
        if level is None:
            best = report.best_levels(SUSTAIN_BENCH, runs, "vcpu")["sustained_level"]
            if best is None:
                return None
            level = float(best)
    else:
        below = [
            lv
            for lv, t in report.level_table(SUSTAIN_BENCH, runs, "vcpu").items()
            if t["all_passed"] and lv < min(tried)
        ]
        if not below:
            return None
        level = max(below)
    long = defs.Timing(timing.ramp, args.hold[0], timing.drain)
    return Item(
        "steady", SUSTAIN_BENCH, level, 1, workers, long, attempt=len(tried) + 1,
        hold_runs=len(args.hold),
    )  # fmt: skip


def hold_items(args: argparse.Namespace, first: Item) -> list[Item]:
    """The hold runs of one level in order: `first`, then one for each later SECONDS of --sustain."""
    return [
        dataclasses.replace(
            first,
            timing=defs.Timing(first.timing.ramp, seconds, first.timing.drain),
            hold=n,
            hold_runs=len(args.hold),
        )
        for n, seconds in enumerate(args.hold, 1)
    ]


def overload_shape(args: argparse.Namespace) -> defs.Overload:
    return defs.Overload(
        args.overload_factor, args.overload_seconds, args.overload_after
    )


def overload_item(
    args: argparse.Namespace,
    runs: list[dict[str, Any]],
    timing: defs.Timing,
    workers: int,
) -> Item | None:
    """The run with the overload step of this backend, or None.

    At --overload-level, else at the level that the backend held in its hold runs, else
    at --sustain-level when this run made no hold run.
    """
    if not args.overload_step:
        return None
    level = args.overload_level
    if level is None:
        held = report.held_steady(runs)
        if held is not None:
            level = held["level"]
        elif not args.hold:
            level = args.sustain_level
    if level is None:
        return None
    return Item(
        "overload",
        SUSTAIN_BENCH,
        float(level),
        1,
        workers,
        defs.overload_timing(timing, overload_shape(args)),
    )


def extension_items(
    args: argparse.Namespace,
    runs: list[dict[str, Any]],
    targets: set[tuple[str, str]],
    workers: int,
    timing: defs.Timing,
    counts: dict[tuple[str, str], int],
) -> list[Item]:
    """The repeats of the next level of the first ladder that a backend passes at its top, or [].

    A ladder is extended while it has a compared level (passed in every repeat) and no
    level above it that no repeat passed. The new level is at most 10% above the highest
    level tried, and runs as often as the ladder does. `counts` holds the levels added
    so far per ladder, and stops at --max-extensions.
    """
    for series, bench in sorted(targets):
        key = (series, bench)
        if counts.get(key, 0) >= args.max_extensions:
            continue
        best = report.best_levels(bench, runs, series)
        if best["sustained_level"] is None or best["none_passed_above"] is not None:
            continue
        level = refine.next_rung(float(best["top_level"]))
        own = defs.level_timing(bench, level, timing, args.concurrency_open_rate)
        if refusal := defs.ramp_refusal(bench, level, own):
            # The ladder stops here, and its cell stays at the top of the ladder.
            counts[key] = args.max_extensions
            print(f"qa06: {bench} is not extended: {refusal}", flush=True)
            continue
        counts[key] = counts.get(key, 0) + 1
        w = 1 if series == "one_worker" else workers
        return [
            Item(series, bench, level, rep, w, own, extended=True)
            for rep in range(1, int(best["repeats"]) + 1)
        ]
    return []


@dataclass
class BackendPlan:
    """What one backend runs: its levels, and the records of the first pass that it carries."""

    items: list[Item]
    carried: list[dict[str, Any]]
    host: dict[str, Any] | None = None
    refinements: list[dict[str, Any]] | None = None


def backend_plan(
    args: argparse.Namespace,
    backend: str,
    names: list[str],
    ladder: dict[str, tuple[float, ...]],
    single: dict[str, tuple[float, ...]],
    timing: defs.Timing,
    workers: int,
) -> BackendPlan:
    """The plan of one backend: the ladders, or with --refine the rungs between two levels."""
    if args.refine is None:
        return BackendPlan(plan_items(args, names, ladder, single, timing, workers), [])
    prev = refine.load_previous(args.refine.resolve(), backend)
    prev_flags = (prev.get("options") or {}).get("agent_flags") or {}
    if prev_flags != args.agent_flags:
        raise SystemExit(
            f"qa06: --refine {args.refine}: its agent flags {prev_flags} differ from this run's "
            f"{args.agent_flags}, so a diagnostic ladder never refines a published one"
        )
    prev_rate = (prev.get("options") or {}).get("concurrency_open_rate")
    if prev_rate is not None and prev_rate != args.concurrency_open_rate:
        raise SystemExit(
            f"qa06: --refine {args.refine}: its --concurrency-open-rate {prev_rate} differs "
            f"from this run's {args.concurrency_open_rate}"
        )
    carried = refine.carried_runs(prev, args.refine.resolve(), bool(args.hold))
    if any(r["bench"] == "concurrency" and "held_low" not in r for r in carried):
        raise SystemExit(
            f"qa06: --refine {args.refine}: its concurrency records carry no held reading "
            "(a pass from before QA-14); run the first pass again"
        )
    base_ramp = (prev.get("timing") or {}).get("ramp", defs.Timing.ramp)
    for r in carried:
        if r["bench"] != "concurrency":
            continue
        had = r.get("ramp", base_ramp)
        now = defs.level_timing(
            r["bench"], r["level"], timing, args.concurrency_open_rate
        ).ramp
        if had != now:
            raise SystemExit(
                f"qa06: --refine {args.refine}: its concurrency level {r['level']:g} ramped for "
                f"{had} s and this run would ramp it for {now} s, so the two are never put in "
                "one table; run the first pass again"
            )
    benches = [b for b in args.refine_benchmarks.split(",") if b]
    plans = refine.plan_backend({"runs": carried}, benches)
    # The rungs are repeated as often as the ladder of their benchmark.
    items = [
        Item(
            "refine",
            p["bench"],
            rung,
            rep,
            workers,
            level_timing(args, p["bench"], rung, timing),
        )
        for p in plans
        for rep in range(1, repeats_of(args, p["bench"]) + 1)
        for rung in p["rungs"]
    ]
    return BackendPlan(items, carried, prev["host"], plans)


def linger_of(args: argparse.Namespace) -> int:
    """The `--linger` of the kernel arm server."""
    return args.server_linger or defs.server_linger()


def agent_argv(
    agent: Path,
    plan: Path,
    modules: Path,
    side: str,
    linger: int,
    memory_limit: str | None = None,
    agent_flags: dict[str, str] | None = None,
) -> list[str]:
    argv = [str(agent), "run", "--plan", str(plan), "--modules", str(modules),
            "--side", side, "--linger", str(linger)]  # fmt: skip
    if memory_limit is not None:
        argv += ["--memory-limit", memory_limit]
    for name, value in (agent_flags or {}).items():
        argv += ["--" + name, value]
    return argv


def wait_listening(
    layout: net.Layout, proc: subprocess.Popen[bytes], port: int
) -> float:
    """Waits until the server process listens on the server port. Returns the seconds it took."""
    started = time.monotonic()
    deadline = started + READY_TIMEOUT
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError("the server side ended before it listened")
        argv = [*layout.prefix("server"), "ss", "-Hltn", f"sport = :{port}"]
        if net.sh(argv, check=False).strip():
            return time.monotonic() - started
        time.sleep(0.2)
    raise RuntimeError(
        f"the server side did not listen on port {port} in {READY_TIMEOUT:.0f} s"
    )


def signal_text(side: str, code: int) -> str:
    """Says what a code outside 0 and 1 means."""
    if code < 0:
        return f"the {side} process died from signal {-code}"
    if code > 128:
        return f"the {side} process ended with code {code} (signal {code - 128} seen through a shell)"
    return f"the {side} process ended with code {code}"


def run_level(
    args: argparse.Namespace,
    layout: net.Layout | None,
    backend: str,
    bench: defs.Benchmark,
    item: Item,
    plan: dict[str, Any],
    workdir: Path,
    modules: Path,
) -> dict[str, Any]:
    """Runs one level and returns its record.

    The kernel arm starts the server first and waits until it listens. The
    server ends `linger` s after its own phases, and `linger` outlives the
    longest client (CLIENT_GRACE after its phases), so a late connect still finds
    a listener. The runner waits for the client first and then checks that the
    server was still up when the client ended.
    """
    level, timing = item.level, item.timing
    stem = item.stem
    plan_path = workdir / f"{stem}.plan.json"
    defs.write_plan(plan, plan_path)
    sides = ["both"] if backend == "af_xdp" else ["server", "client"]
    procs: dict[str, subprocess.Popen[bytes]] = {}
    files: dict[str, tuple[Path, Path]] = {}
    before_cpu = hostinfo.cpu_times()
    load_before = hostinfo.loadavg()
    namespaced = layout is not None and layout.use_namespaces
    nstat_before = (
        hostinfo.read_nstat(layout.prefix("server")) if layout and namespaced else {}
    )
    started = time.monotonic()
    linger = linger_of(args)
    timeout = timing.total() + linger + 60
    errors: list[str] = []
    codes: dict[str, int] = {}
    ready = 0.0
    server_up_at_client_exit: bool | None = None
    try:
        for side in sides:
            out = workdir / f"{stem}.{side}.jsonl"
            log = workdir / f"{stem}.{side}.log"
            files[side] = (out, log)
            side_linger = linger if side == "server" else defs.CLIENT_LINGER
            argv = agent_argv(
                args.agent,
                plan_path,
                modules,
                side,
                side_linger,
                args.memory_limit,
                args.agent_flags if backend == "af_xdp" else None,
            )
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
                ready = wait_listening(
                    layout, procs[side], int(bench.params["server_port"])
                )
                if ready > defs.CLIENT_START_MARGIN:
                    errors.append(
                        f"the server needed {ready:.1f} s to listen, more than the "
                        f"{defs.CLIENT_START_MARGIN} s that its linger allows for"
                    )
        # The client first: the server must outlive it.
        order = [s for s in sides if s != "server"] + [
            s for s in sides if s == "server"
        ]
        for side in order:
            left = max(1.0, timeout - (time.monotonic() - started))
            codes[side] = procs[side].wait(timeout=left)
            if side == "client" and "server" in procs and namespaced:
                server_up_at_client_exit = procs["server"].poll() is None
                if not server_up_at_client_exit:
                    errors.append(
                        "the server ended before the client did, so late connects had no listener"
                    )
    except (subprocess.TimeoutExpired, RuntimeError) as e:
        errors.append(str(e))
        for proc in procs.values():
            if proc.poll() is None:
                proc.send_signal(signal.SIGKILL)
                proc.wait()
        for side, proc in procs.items():
            codes.setdefault(
                side, proc.returncode if proc.returncode is not None else -9
            )
    seconds = time.monotonic() - started
    nstat_after = (
        hostinfo.read_nstat(layout.prefix("server")) if layout and namespaced else {}
    )
    cpu = hostinfo.cpu_usage(before_cpu, hostinfo.cpu_times())
    client_side = "both" if backend == "af_xdp" else "client"
    try:
        snaps = parse.load_snapshots(files[client_side][0])
    except (OSError, ValueError, KeyError):
        snaps = []
    # The server side of the kernel arm is the other process, with a file of its own.
    server_snaps = snaps
    if "server" in files:
        try:
            server_snaps = parse.load_snapshots(files["server"][0])
        except (OSError, ValueError, KeyError):
            server_snaps = []
    metrics = parse.level_metrics(snaps)
    logs = {
        s: parse.parse_log(files[s][1].read_text(encoding="utf-8", errors="replace"))
        for s in files
    }
    # A signal death or any other code outside 0 and 1 fails the level. Both
    # codes stay in `exit_codes`, and `exit_code` is the offending one.
    bad = report.bad_exits({"exit_codes": codes})
    for side, code in bad.items():
        errors.append(signal_text(side, code))
    exit_code = (
        next(iter(bad.values()))
        if bad
        else (max(codes.values()) if codes else EXIT_USAGE)
    )
    server_record: dict[str, Any] | None = None
    if "server" in files:
        server_record = {
            "exit_code": codes.get("server"),
            "log": files["server"][1].name,
            "outlived_client": server_up_at_client_exit,
            "linger": linger,
            "ready_seconds": round(ready, 2),
        }
        if namespaced:
            server_record["nstat"] = parse.nstat_delta(nstat_before, nstat_after)
    record: dict[str, Any] = {
        "bench": bench.id,
        "backend": backend,
        "series": item.series,
        "repeat": item.repeat,
        "level": level,
        "unit": bench.unit,
        "kind": bench.kind,
        "workers": len(plan["workers"]),
        "exit_code": exit_code,
        "exit_codes": codes,
        "error": "; ".join(errors),
        "verdict": next((lg.verdict for lg in logs.values() if lg.verdict), ""),
        "seconds": round(seconds, 1),
        "metrics": metrics,
        "loadavg_before": load_before,
        "loadavg_after": hostinfo.loadavg(),
        "cpu": cpu,
        "bound": [b for lg in logs.values() for b in lg.bound],
        "lanes": sum(lg.lanes for lg in logs.values()),
        "lane_stats": [st for lg in logs.values() for st in lg.lane_stats],
        "memory_guard": [t for lg in logs.values() for t in lg.memory_guard],
        "memory_guard_by_side": {s: lg.memory_guard for s, lg in logs.items()},
        "memory": parse.memory_per_side({s: lg.memory_guard for s, lg in logs.items()}),
        "failed_reasons": parse.failed_reasons(snaps, "client"),
        "lanes_panicked": sum(lg.lanes_panicked for lg in logs.values()),
        "files": {s: [str(f[0].name), str(f[1].name)] for s, f in files.items()},
        # TRN-41: the totals of the stack second lines (SYNs dropped at a full backlog,
        # hub resets at a full queue) and the second of the first SYN dropped.
        "stack_totals": {
            k: max(lg.stack_totals[k] for lg in logs.values() if k in lg.stack_totals)
            for k in parse.STACK_TOTALS
            if any(k in lg.stack_totals for lg in logs.values())
        },
        "syn_drop_second": next(
            (
                lg.syn_drop_second
                for lg in logs.values()
                if lg.syn_drop_second is not None
            ),
            None,
        ),
        **report.offer(defs.planned_sessions(plan), metrics.get("attempted")),
        "ramp": timing.ramp,
        "allocator": next((lg.allocator for lg in logs.values() if lg.allocator), None),
    }
    if bench.kind == "rate":
        # Each second of the steady phase that the server side completed (round 5).
        record["server_seconds"] = parse.server_seconds(server_snaps, snaps, level)
    if bench.id == "concurrency":
        record["open_rate"] = args.concurrency_open_rate
        record["diagnostic"] = args.concurrency_open_rate != defs.CONCURRENCY_OPEN_RATE
        record.update(parse.held_reading(server_snaps, snaps, level))
        record["offer_bound"] = report.ramp_offer_bound(
            record["offered_share"], timing.ramp
        )
    if server_record is not None:
        record["server"] = server_record
    if not snaps:
        record["error"] = record["error"] or "the agent wrote no snapshot line"
    # A level where a guard refused a side, or never started one, measured the
    # memory of the guest and not the backend: it is not sustained (bug #759).
    record["memory_bound"] = parse.guard_refused(record["memory_guard"]) > 0
    record["passed"] = report.level_passed(bench.id, level, record) and not errors
    if item.series == "steady":
        # A hold run passes by the bar of the runner and holds no overload event.
        record["hold_run"], record["hold_runs"] = item.hold, item.hold_runs
        record["hold_seconds"] = timing.steady
        record["overload_event"] = report.hold_event(record, backend)
        record["passed"] = record["passed"] and not record["overload_event"]
    elif item.series == "overload":
        record["overload_step"] = parse.overload_check(
            server_snaps, snaps, level, defs.OVERLOAD_RECOVER
        )
        record["overload_shape"] = dataclasses.asdict(overload_shape(args))
        record["passed"] = report.overload_passed(record)
    return record


def default_workers(args: argparse.Namespace, vcpus: int) -> int:
    return args.workers if args.workers > 0 else vcpus


def namespace_facts(layout: net.Layout) -> dict[str, Any]:
    """The facts that are read through the namespaces that hold the ports.

    Both namespaces' sysctls are kept: a limit that the server namespace lacks
    (somaxconn, tcp_max_syn_backlog) is the first suspect of connect_refused.
    """
    return {
        "ports": {
            "client": hostinfo.port_info(layout.client_if, layout.prefix("client")),
            "server": hostinfo.port_info(layout.server_if, layout.prefix("server")),
        },
        "sysctl": hostinfo.sysctl_values(layout.prefix("client")),
        "sysctl_server": hostinfo.sysctl_values(layout.prefix("server")),
        "neigh_gc_thresh": layout.neigh,
    }


def first_plan(
    args: argparse.Namespace, backend: str, items: list[Item], workers: int, vcpus: int
) -> dict[str, Any]:
    # The pools are the same in every plan, so a run with no ladder takes any plan.
    it = (
        items[0]
        if items
        else Item("vcpu", SUSTAIN_BENCH, 1.0, 1, workers, defs.Timing())
    )
    return defs.build_plan(
        defs.BENCHMARKS[it.bench], it.level, backend, args.client_if,
        args.server_if, it.workers, vcpus, it.timing,
    )  # fmt: skip


def run_backend(
    args: argparse.Namespace,
    backend: str,
    items: list[Item],
    timing: defs.Timing,
    workers: int,
    vcpus: int,
    modules: Path,
    carried: list[dict[str, Any]] | None = None,
) -> tuple[list[dict[str, Any]], dict[str, Any]]:
    """Runs every level of one backend. Returns the records and the host facts.

    `carried` are the records of a first pass (--refine). They come first in the
    result, and the steady run takes its best level from them and the new rungs.
    """
    workdir = args.outdir / backend
    workdir.mkdir(parents=True, exist_ok=True)
    client_pool, server_pool = defs.pool_prefixes(
        first_plan(args, backend, items, workers, vcpus)
    )
    layout: net.Layout | None = None
    runs: list[dict[str, Any]] = list(carried or [])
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
            host.update(namespace_facts(layout))

        def execute(item: Item) -> dict[str, Any]:
            bench = defs.BENCHMARKS[item.bench]
            plan = defs.build_plan(
                bench, item.level, backend, args.client_if, args.server_if,
                item.workers, vcpus, item.timing, tag=item.tag,
                overload=item.series == "overload", step_shape=overload_shape(args),
            )  # fmt: skip
            note = " (extends the ladder)" if item.extended else ""
            print(f"qa06: {backend} {item.series} {item.stem}{note}", flush=True)
            rec = run_level(args, layout, backend, bench, item, plan, workdir, modules)
            rec["extended"] = item.extended
            if item.series == "steady":
                rec["steady_attempt"] = item.attempt
            runs.append(rec)
            m = rec["metrics"]
            print(
                f"qa06:   exit {rec['exit_codes']} passed {rec['passed']} "
                f"achieved {report.achieved(item.bench, m)} failed_ratio {m.get('failed_ratio')} "
                f"{report.held_text(rec)}"
                f"{rec['error']}{rec.get('overload_event', '')}",
                flush=True,
            )
            return rec

        for item in items:
            execute(item)
        # A ladder that the backend passes at its top rung goes on upward, in the same
        # run, until a level that no repeat passed. A refining pass has no ladder to extend.
        if args.refine is None and args.max_extensions:
            targets = {
                (i.series, i.bench)
                for i in items
                if i.series in ("vcpu", "one_worker")
                and i.bench in refine.EXTEND_BENCHMARKS
            }
            counts: dict[tuple[str, str], int] = {}
            while batch := extension_items(
                args, runs, targets, workers, timing, counts
            ):
                for item in batch:
                    execute(item)
        # The hold runs: at the compared level, each level stopped at its first run
        # that is not held, then down the measured levels.
        tried: list[float] = []
        failures = 0
        while (steady := steady_item(args, runs, timing, workers, tried)) is not None:
            tried.append(steady.level)
            if all(execute(item)["passed"] for item in hold_items(args, steady)):
                break
            failures += 1
            if failures > STEADY_STEP_DOWN:
                break
        if args.hold and not tried:
            print(
                f"qa06: {backend} no compared {SUSTAIN_BENCH} level, no hold run",
                flush=True,
            )
        elif args.hold:
            held = report.held_steady(runs)
            print(
                f"qa06: {backend} hold runs: tried {tried}, held "
                f"{held['level'] if held and held['level'] is not None else 'no level'}",
                flush=True,
            )
        # The overload step of TRN-41, at the held level.
        if (over := overload_item(args, runs, timing, workers)) is not None:
            execute(over)
        elif args.overload_step:
            print(f"qa06: {backend} no held level, no overload step", flush=True)
    finally:
        if layout is not None:
            layout.teardown()
    return runs, host


def estimate(args: argparse.Namespace, backend: str, item: Item) -> tuple[int, int]:
    """Expected and worst case seconds of one level.

    Kernel: the server ends `total + linger` s after its start, and the runner
    waits for it. AF_XDP: one process, `total` plus 2 s of linger plus the attach.
    The worst case is the timeout of the runner, which kills what is left.
    """
    total = item.timing.total()
    if backend == "kernel":
        linger = linger_of(args)
        return START_KERNEL + total + linger, total + linger + 60
    return START_AFXDP + total + defs.CLIENT_LINGER, total + defs.CLIENT_LINGER + 60


def format_duration(seconds: float) -> str:
    minutes = round(seconds / 60)
    return f"{seconds:.0f} s (about {minutes // 60} h {minutes % 60} min)"


def dry_run(args: argparse.Namespace, names: list[str],
            single: dict[str, tuple[float, ...]], timing: defs.Timing, workers: int,
            vcpus: int) -> int:  # fmt: skip
    """Writes the plans, prints the plan list, the commands and the expected runtime."""
    modules = defs.stage_modules(args.outdir)
    grand = 0
    worst = 0
    print(
        f"qa06: plan list, {workers} workers, {vcpus} vCPU, memory limit {args.memory_limit or 'agent default'}"
    )
    for backend in backends_of(args):
        workdir = args.outdir / backend
        workdir.mkdir(parents=True, exist_ok=True)
        ladder = ladders(args, backend, workers)
        bp = backend_plan(args, backend, names, ladder, single, timing, workers)
        items = bp.items
        for p in bp.refinements or []:
            print(f"qa06: {backend} refine {refine.describe(p)}")
        if args.refine is not None and not items and not args.hold:
            print(
                f"qa06: {backend}: no rung to run, the backend keeps its first pass as it is"
            )
            continue
        top = ladder[SUSTAIN_BENCH][-1]
        if args.refine is not None:
            rate = next(
                (p for p in bp.refinements or [] if p["bench"] == SUSTAIN_BENCH), None
            )
            top = rate["rungs"][-1] if rate and rate["rungs"] else top
        if args.hold:
            level = args.sustain_level
            if level is None and any(
                i.bench == SUSTAIN_BENCH and i.series in ("vcpu", "refine")
                for i in items
            ):
                level = -1.0  # the compared level of this backend, known at run time
            elif level is None and args.refine is not None:
                known = report.best_levels(SUSTAIN_BENCH, bp.carried, "vcpu")
                level = known["sustained_level"]
            if level is not None:
                shown = level if level > 0 else top
                first = Item(
                    "steady", SUSTAIN_BENCH, shown, 1, workers,
                    defs.Timing(timing.ramp, args.hold[0], timing.drain),
                    hold_runs=len(args.hold),
                )  # fmt: skip
                items += hold_items(args, first)
        if args.overload_step:
            # The held level is known at run time; --sustain-level is the first level tried.
            level = args.overload_level or args.sustain_level
            items.append(
                Item(
                    "overload",
                    SUSTAIN_BENCH,
                    level or top,
                    1,
                    workers,
                    defs.overload_timing(timing, overload_shape(args)),
                )
            )
        seconds = BACKEND_SETUP
        worst += BACKEND_SETUP
        for n, item in enumerate(items, 1):
            plan = defs.build_plan(defs.BENCHMARKS[item.bench], item.level, backend, args.client_if,
                                   args.server_if, item.workers, vcpus, item.timing, tag=item.tag,
                                   overload=item.series == "overload",
                                   step_shape=overload_shape(args))  # fmt: skip
            path = workdir / f"{item.stem}.plan.json"
            defs.write_plan(plan, path)
            expected, bound = estimate(args, backend, item)
            seconds += expected
            worst += bound
            note = (
                " (level = the compared session_rate level of this backend; the plan shows the top rung)"
                if item.series == "steady" and args.sustain_level is None
                else (
                    " (level = the level this backend holds, known at run time)"
                    if item.series == "overload" and args.overload_level is None
                    else ""
                )
            )
            print(f"qa06: {backend} {n}/{len(items)} {item.series} {item.bench} {item.level:g} "
                  f"workers {item.workers} repeat {item.repeat} ramp {item.timing.ramp} s steady {item.timing.steady} s, about {expected} s{note}")  # fmt: skip
            for side in ["both"] if backend == "af_xdp" else ["server", "client"]:
                where = "" if backend == "af_xdp" else (
                    f"ip netns exec {net.NS_SERVER if side == 'server' else net.NS_CLIENT} "
                )  # fmt: skip
                side_linger = (
                    linger_of(args) if side == "server" else defs.CLIENT_LINGER
                )
                argv = agent_argv(
                    args.agent,
                    path,
                    modules,
                    side,
                    side_linger,
                    args.memory_limit,
                    args.agent_flags if backend == "af_xdp" else None,
                )
                print("  " + where + " ".join(argv))
        extra_worst = 0
        if args.refine is None and args.max_extensions:
            cells = [
                (name, 1 if series == "one_worker" else repeats_of(args, name))
                for series in ("vcpu", "one_worker")
                for name in refine.EXTEND_BENCHMARKS
                if name in names and (series == "vcpu" or args.one_worker)
            ]
            for name, reps in cells:
                # An extension of the concurrency ladder ramps longer, up to the limit.
                longest = timing
                if name == "concurrency" and args.concurrency_open_rate:
                    ramp = max(timing.ramp, defs.MAX_CONCURRENCY_RAMP)
                    longest = defs.Timing(ramp, timing.steady, timing.drain)
                one_level = estimate(
                    args, backend, Item("vcpu", name, 1, 1, workers, longest)
                )[1]
                extra_worst += args.max_extensions * reps * one_level
            if cells:
                print(
                    f"qa06: {backend}: a session_rate or concurrency ladder that this backend passes at its top rung "
                    f"is extended at run time in steps of 10%, up to {args.max_extensions} levels of {len(cells)} ladders, "
                    "each as often as the ladder; the figures here do not count them, and the worst case adds "
                    f"{format_duration(extra_worst)}"
                )
        if args.hold:
            step = [
                estimate(
                    args,
                    backend,
                    Item(
                        "steady",
                        SUSTAIN_BENCH,
                        1,
                        1,
                        workers,
                        defs.Timing(timing.ramp, seconds, timing.drain),
                    ),
                )
                for seconds in args.hold
            ]
            per_level = sum(e[0] for e in step), sum(e[1] for e in step)
            extra_worst += STEADY_STEP_DOWN * per_level[1]
            print(
                f"qa06: {backend}: a level stops at its first hold run that is not held, and the runner steps "
                f"down the measured levels, up to {STEADY_STEP_DOWN} more levels of up to {len(args.hold)} runs, "
                f"about {per_level[0]} s a level when every run holds (worst case adds "
                f"{STEADY_STEP_DOWN * per_level[1]} s)"
            )
        worst += extra_worst
        print(
            f"qa06: {backend}: {len(items)} levels, expected {format_duration(seconds)}"
        )
        grand += seconds
    print(
        f"qa06: dry run, expected total {format_duration(grand)}, worst case {format_duration(worst)} "
        f"if every level runs into its timeout; plans under {args.outdir}"
    )
    return EXIT_OK


def commit_of() -> str:
    """The commit of the checkout, for the provenance of the result files."""
    try:
        done = subprocess.run(
            ["git", "-C", str(defs.ROOT), "rev-parse", "HEAD"],
            capture_output=True, text=True, timeout=10, check=False,
        )  # fmt: skip
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return done.stdout.strip()


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    names = selected(args)
    single = one_worker_ladders(args)
    backends = backends_of(args)
    timing = defs.Timing(args.ramp, args.steady, args.drain)
    args.outdir = args.outdir.resolve()
    args.outdir.mkdir(parents=True, exist_ok=True)
    raise_nofile()
    vcpus = hostinfo.vcpus()
    workers = default_workers(args, vcpus)
    if args.dry_run:
        return dry_run(args, names, single, timing, workers, vcpus)
    if os.geteuid() != 0 and not args.no_net:
        print("qa06: needs root for AF_XDP and namespaces, use run.sh", file=sys.stderr)
        return EXIT_USAGE
    if not args.agent.is_file() or not os.access(args.agent, os.X_OK):
        print(
            f"qa06: {args.agent} is not an executable agent, run {BUILD_COMMAND}",
            file=sys.stderr,
        )
        return EXIT_USAGE
    args.agent = args.agent.resolve()
    target = hostinfo.agent_target(args.agent)
    if warning := hostinfo.target_warning(args.agent, target):
        print(f"qa06: {warning}", file=sys.stderr)
    if args.server_linger and args.server_linger < defs.server_linger():
        print(
            f"qa06: warning: --server-linger {args.server_linger} is below the {defs.server_linger()} s "
            "that outlives the longest client; late connects may find no listener",
            file=sys.stderr,
        )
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
            ladder = ladders(args, backend, workers)
            bp = backend_plan(args, backend, names, ladder, single, timing, workers)
            for p in bp.refinements or []:
                print(f"qa06: {backend} refine {refine.describe(p)}", flush=True)
            if args.refine is not None and not bp.items and not args.hold:
                # Nothing between the two levels: the first pass stands as it is.
                runs, host = bp.carried, bp.host or {}
            else:
                runs, host = run_backend(
                    args, backend, bp.items, timing, workers, vcpus, modules, bp.carried
                )
            host = dict(host, agent=report.agent_facts(target, runs))
            bound = [b for r in runs for b in r["bound"]]
            unique = {
                (
                    b["port"],
                    b["attach"],
                    tuple(b["queue_modes"]),
                    b["xdp_driver_mode"],
                    tuple(b.get("lane_queues", [])),
                    tuple(x["queue"] for x in b.get("rx_only", [])),
                ): b
                for b in bound
            }
            doc = report.result_document(
                backend, host, runs, utc_now(),
                f"bench/qa06 run of {args.agent.name} with the backend {backend} forced in the plan",
                {"bound_modes": list(unique.values()), "workers": workers,
                 "timing": {"ramp": timing.ramp, "steady": timing.steady, "drain": timing.drain},
                 "smoke": args.smoke,
                 "diagnostic": bool(args.agent_flags) or any(r.get("diagnostic") for r in runs),
                 "options": {"agent_flags": args.agent_flags, "repeat": args.repeat, "repeat_only": args.repeat_only,
                             "one_worker": args.one_worker, "sustain": list(args.hold),
                             "overload_step": args.overload_step, "overload_level": args.overload_level,
                             **{f"overload_{k}": v for k, v in dataclasses.asdict(overload_shape(args)).items()},
                             "preset": args.preset, "memory_limit": args.memory_limit,
                             "refine": str(args.refine) if args.refine else None,
                             "max_extensions": args.max_extensions,
                             "server_linger": linger_of(args),
                             "concurrency_open_rate": args.concurrency_open_rate},
                 "refinements": bp.refinements,
                 "provenance": {"argv": ["qa06.py", *argv], "commit": commit_of()}},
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
