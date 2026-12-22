# SPDX-License-Identifier: GPL-3.0-only
"""The runs of the T1 stage, which t1_run.py makes and gate3_report.py judges.

A run is one call of bench/qa06 with one row of tier T1. The runs of kind
``bar`` use the scenarios of bench/qa06 and decide the row. The runs of kind
``figure`` show the same measure with a scenario of modules/http1 and have no
bar. The run of kind ``warmup`` starts the gate profile: its result is
discarded, no row reads it, and it does not run again. The gate profile runs the T1 levels on two ports. The small profile runs
the smoke levels of bench/qa06 on the veth pair that ``--smoke`` builds.
"""

from __future__ import annotations

from dataclasses import dataclass

PROFILES = ("gate", "small")
ROWS = ("throughput", "session_rate", "concurrency")
ROW_TITLES = {
    "throughput": "Throughput",
    "session_rate": "New sessions per second",
    "concurrency": "Concurrent sessions",
}

# The T1 levels and bars (docs/spec/specification.md, row T1).
THROUGHPUT_BAR_GBPS = 10.0
SESSION_RATE = 100_000
CONCURRENCY = 2_000_000
# The hold runs of one level (QA-06 round 5) and the steady phase of a
# concurrency run (the QA-07 entry).
HOLD_SECONDS = (120, 120, 120, 600)
CONCURRENCY_STEADY_S = 60
# The smoke levels of bench/qa06, and short runs on them. A level of a closed
# loop row is split over one worker a vCPU, and the agent refuses a plan that
# gives a worker no session. So the small profile has its own levels: at least
# these, and never below the vCPU count. The smoke throughput level of
# bench/qa06 is 4, which fails on a host with more than 4 vCPUs.
SMOKE_THROUGHPUT_LEVEL = 16
SMOKE_SESSION_RATE = 100
SMOKE_CONCURRENCY = 200
SMOKE_HOLD_SECONDS = (10,)
# The ladder of the throughput row of bench/qa06.
THROUGHPUT_LEVELS = (16, 64, 256)

# A run whose steal is above this share is void and runs again, at most
# MAX_ATTEMPTS times in all.
STEAL_LIMIT_PCT = 1.0
MAX_ATTEMPTS = 3

# The HTTP/1.1 figures: the scenario of modules/http1 and the variables that
# the stage sets over those of the scenario file.
HTTP_FIGURES: dict[str, tuple[str, dict[str, int]]] = {
    "throughput": ("single_fetch", {"server_port": 9101, "body_size": 1_048_576}),
    "session_rate": ("single_fetch", {"server_port": 9102, "body_size": 64}),
}
NO_FIGURE = {
    "concurrency": (
        "No scenario of the http1 module fits: none keeps a session open for a "
        "set time. keepalive_browse and http10_keepalive pause for milliseconds "
        "between requests and keep sending them."
    )
}


@dataclass(frozen=True)
class Slot:
    """One planned run."""

    name: str
    row: str
    kind: str  # "bar", "figure" or "warmup"
    number: int
    # The arguments of bench/qa06 that name the row and its level.
    args: tuple[str, ...]
    # The levels that the records of the run must hold, one record each.
    levels: tuple[int, ...]
    # The planned seconds of the steady phase of each of those levels.
    steady: int


def _throughput(profile: str, kind: str, number: int, vcpus: int) -> Slot:
    args: tuple[str, ...] = ("--benchmarks", "throughput")
    levels: tuple[int, ...] = THROUGHPUT_LEVELS
    if profile == "small":
        levels = (max(SMOKE_THROUGHPUT_LEVEL, vcpus),)
        args += ("--levels", f"throughput={levels[0]}")
    suffix = "-http" if kind == "figure" else ""
    return Slot(
        f"throughput{suffix}-{number}",
        "throughput",
        kind,
        number,
        args,
        levels,
        10,
    )


def _warmup() -> Slot:
    """One throughput level before the first run that counts, the slowest to start."""
    level = THROUGHPUT_LEVELS[0]
    args = ("--benchmarks", "throughput", "--levels", f"throughput={level}")
    return Slot("warmup", "throughput", "warmup", 1, args, (level,), 10)


def _session_rate(profile: str, kind: str, number: int, seconds: int) -> Slot:
    level = SESSION_RATE if profile == "gate" else SMOKE_SESSION_RATE
    suffix = "-http" if kind == "figure" else ""
    return Slot(
        f"session_rate{suffix}-{number}",
        "session_rate",
        kind,
        number,
        (
            "--benchmarks",
            "none",
            "--sustain-level",
            str(level),
            "--sustain",
            str(seconds),
        ),
        (level,),
        seconds,
    )


def _concurrency(profile: str, number: int, vcpus: int) -> Slot:
    args: tuple[str, ...] = ("--benchmarks", "concurrency")
    if profile == "gate":
        level, steady = CONCURRENCY, CONCURRENCY_STEADY_S
        args += ("--levels", f"concurrency={level}", "--steady", str(steady))
    else:
        level, steady = max(SMOKE_CONCURRENCY, vcpus), 10
        args += ("--levels", f"concurrency={level}")
    return Slot(
        f"concurrency-{number}", "concurrency", "bar", number, args, (level,), steady
    )


def slots(profile: str, vcpus: int) -> list[Slot]:
    """The planned runs of a profile on a host of `vcpus`, in the order they run."""
    if profile not in PROFILES:
        raise ValueError(f"unknown profile {profile!r}")
    gate = profile == "gate"
    runs = 3 if gate else 1
    holds = HOLD_SECONDS if gate else SMOKE_HOLD_SECONDS
    out = [_warmup()] if gate else []
    out += [_throughput(profile, "bar", n, vcpus) for n in range(1, runs + 1)]
    out.append(_throughput(profile, "figure", 1, vcpus))
    out += [_session_rate(profile, "bar", n, s) for n, s in enumerate(holds, 1)]
    out.append(_session_rate(profile, "figure", 1, holds[0]))
    out += [_concurrency(profile, n, vcpus) for n in range(1, runs + 1)]
    return out


def common_args(
    profile: str, client_if: str, server_if: str, agent: str
) -> tuple[str, ...]:
    """The arguments of bench/qa06 that every run of the stage gets."""
    ports = (
        ("--client-if", client_if, "--server-if", server_if)
        if profile == "gate"
        else ("--smoke",)
    )
    return ("--agent", agent, "--backends", "af_xdp", "--max-extensions", "0", *ports)
