# SPDX-License-Identifier: GPL-3.0-only
"""Benchmark definitions of QA-06 and the plan builder.

Four benchmarks run through `fps-agent run` with the transport backend named
in the plan, so a run is forced and never falls back:

| id            | what it measures                                  | load            |
|---------------|---------------------------------------------------|-----------------|
| throughput    | payload bits per second, both directions          | closed loop, K bulk flows |
| session_rate  | sessions per second that complete, 64 byte pair    | open loop, offered rate   |
| concurrency   | sessions held open at once                        | closed loop, N held flows |
| tls           | full TLS 1.3 handshakes per second, both sides    | open loop, offered rate   |

Each benchmark has a ladder of levels. A level is one run of the agent with
one offered load. The definitions are data, so a unit test can check them and a
host run can override the ladder and the durations.
"""

from __future__ import annotations

import hashlib
import json
import math
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SCENARIO_DIR = HERE / "scenarios"
# The module tree that the plans digest. The scenarios only use the built in
# actions and functions, so the small example module is enough, and it gives
# the same digest in every checkout.
MODULE = "http1"
MODULE_TREE = ROOT / "contracts" / "examples" / "modules" / MODULE

BACKENDS = {"kernel": "BACKEND_KERNEL", "af_xdp": "BACKEND_AF_XDP"}

# Tier T1 as the documents state it. Nothing here is derived.
T1_VCPUS = 16
T1_SOURCE = (
    "docs/spec/specification.md, Non-Functional Requirements, row T1 "
    "(AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context"
)
T1_TLS_SOURCE = (
    "docs/phase0/gate0-report.md and spikes/s2-tls/RESULTS.md, Proposed TLS "
    "targets, T1 (16 vCPU), both sides; a proposal of Spike S2 and not a row "
    "of the specification table"
)
T1_TARGETS: dict[str, dict[str, Any]] = {
    "throughput": {
        "value": 10.0,
        "unit": "Gbit/s",
        "source": T1_SOURCE,
        "note": "Throughput per agent",
    },
    "session_rate": {
        "value": 100_000.0,
        "unit": "sessions/s",
        "source": T1_SOURCE,
        "note": "New sessions per second per agent",
    },
    "concurrency": {
        "value": 2_000_000.0,
        "unit": "sessions",
        "source": T1_SOURCE,
        "note": "Concurrent sessions per agent",
    },
    "tls": {
        "value": 19_000.0,
        "unit": "handshakes/s",
        "source": T1_TLS_SOURCE,
        "note": (
            "Full TLS 1.3, ECDSA P-256 leaf, X25519, with both sides emulated; "
            "the proposal also lists 30,000 for client only"
        ),
    },
}

# How fast a level of the concurrency benchmark opens (bug #850, QA-14): the T1 figure
# for new sessions, the row "New sessions per second per agent".
CONCURRENCY_OPEN_RATE = int(T1_TARGETS["session_rate"]["value"])
CONCURRENCY_OPEN_RATE_SOURCE = T1_SOURCE

# A level whose failed session ratio is above this did not sustain its load.
MAX_FAILED_RATIO = 0.001


@dataclass(frozen=True)
class Benchmark:
    """One benchmark: a scenario and a ladder of offered loads."""

    id: str
    title: str
    scenario: str
    # "rate" is an open loop in sessions per second, "concurrent" a closed loop
    # that keeps a number of sessions open.
    kind: str
    # Total offered load per level, split over the workers.
    levels: tuple[float, ...]
    # The smoke ladder runs on a veth pair in a sandbox.
    smoke_levels: tuple[float, ...]
    unit: str
    # The ladder of the rows with one worker. One worker carries a fraction of
    # what one worker per vCPU carries, so it needs levels of its own.
    one_worker_levels: tuple[float, ...] = ()
    # How far above the best sustained level the next failed level may sit for
    # the ladder to bracket the limit (QA-06 acceptance), or 0 for no rule.
    bracket: float = 0.0
    # Template variables of the scenario, with the server port.
    params: dict[str, Any] = field(default_factory=dict)
    # Seconds that a held session sleeps is the run length, see `hold_ms`.
    holds: bool = False
    # The ladder of the full series of one backend, where it differs from `levels`.
    backend_levels: dict[str, tuple[float, ...]] = field(default_factory=dict)

    def levels_of(self, backend: str) -> tuple[float, ...]:
        """The ladder of the full series of one backend, before any extension."""
        return self.backend_levels.get(backend, self.levels)

    def smoke_levels_for(self, workers: int) -> tuple[float, ...]:
        """The smoke ladder on `workers` workers.

        A closed loop level is split into whole sessions, and the agent refuses a
        worker without one, so no such level is below the number of workers.
        """
        if self.kind != "concurrent":
            return self.smoke_levels
        return tuple(max(level, workers) for level in self.smoke_levels)


BENCHMARKS: dict[str, Benchmark] = {
    "throughput": Benchmark(
        id="throughput",
        title="Throughput: bulk transfers, 1 MiB each way",
        scenario="bulk",
        kind="concurrent",
        levels=(16, 64, 256),
        one_worker_levels=(4, 16, 64),
        smoke_levels=(4,),
        unit="flows",
        params={"server_port": 9101, "bytes": 1_048_576},
    ),
    "session_rate": Benchmark(
        id="session_rate",
        title="Session rate: connect, 64 bytes each way, close",
        scenario="tiny",
        kind="rate",
        levels=(50_000, 60_000, 70_000, 80_000, 90_000, 100_000),
        # No level up to 140,000 fell at main on 2026-12-13 (TRN-41), so the AF_XDP
        # ladder reaches 140,000 before it is extended (QA-06 round 5).
        backend_levels={
            "af_xdp": (
                50_000,
                60_000,
                70_000,
                80_000,
                90_000,
                100_000,
                110_000,
                120_000,
                130_000,
                140_000,
            ),
        },
        one_worker_levels=(5_000, 10_000, 15_000, 20_000, 25_000),
        bracket=1.2,
        smoke_levels=(100,),
        unit="sessions/s",
        params={"server_port": 9102},
    ),
    "concurrency": Benchmark(
        id="concurrency",
        title="Concurrency: sessions held open for the whole run",
        scenario="hold",
        kind="concurrent",
        levels=(
            20_000,
            50_000,
            100_000,
            200_000,
            400_000,
            800_000,
            1_600_000,
            2_000_000,
        ),
        one_worker_levels=(2_500, 5_000, 10_000, 20_000, 40_000),
        bracket=2.0,
        smoke_levels=(200,),
        unit="sessions",
        params={"server_port": 9103},
        holds=True,
    ),
    "tls": Benchmark(
        id="tls",
        title="TLS: full TLS 1.3 handshake, chrome-136 client, server-tls13",
        scenario="tls_full",
        kind="rate",
        levels=(2_500, 10_000, 19_000),
        one_worker_levels=(1_000, 1_500, 2_000, 2_500, 3_000),
        smoke_levels=(50,),
        unit="handshakes/s",
        params={"server_port": 9104},
    ),
}


@dataclass(frozen=True)
class Timing:
    """The load phases of a level, in seconds."""

    ramp: int = 3
    steady: int = 10
    drain: int = 2

    def total(self) -> int:
        return self.ramp + self.steady + self.drain


def level_timing(bench: str, level: float, timing: Timing, open_rate: int) -> Timing:
    """The timing of one level of a benchmark.

    A level of `concurrency` ramps for the larger of the given ramp and the level over
    the open rate, rounded up to a whole second; an open rate of 0 keeps the given
    ramp. Every other benchmark keeps the timing as it is.
    """
    if bench != "concurrency" or open_rate <= 0:
        return timing
    ramp = max(timing.ramp, math.ceil(level / open_rate))
    return Timing(ramp, timing.steady, timing.drain)


# The overload step of TRN-41 (QA-06 round 5): the level for 30 s, 1.25 times the
# level for 2 s, and the level for 60 s more, as phases of the plan. From 15 s after
# the end of the step to the end of the load every second must complete at least
# 90% of the level on the server side.
OVERLOAD_BEFORE = 30
OVERLOAD_STEP = 2
OVERLOAD_FACTOR = 1.25
OVERLOAD_AFTER = 60
OVERLOAD_RECOVER = 15
OVERLOAD_PHASES = ("steady", "step", "recovery")


@dataclass(frozen=True)
class Overload:
    """The shape of the overload step: --overload-factor, --overload-seconds, --overload-after."""

    factor: float = OVERLOAD_FACTOR
    seconds: int = OVERLOAD_STEP
    after: int = OVERLOAD_AFTER


DEFAULT_SHAPE = Overload()


def load_phases(
    timing: Timing, overload: bool = False, step_shape: Overload = DEFAULT_SHAPE
) -> list[dict[str, Any]]:
    """The load phases of a level: ramp, steady and drain, or with the overload step."""
    ramp = {
        "name": "ramp_up",
        "duration": f"{timing.ramp}s",
        "shape": "PHASE_SHAPE_LINEAR",
        "endFraction": 1,
    }
    drain = {
        "name": "drain",
        "duration": f"{timing.drain}s",
        "shape": "PHASE_SHAPE_LINEAR",
        "startFraction": 1,
        "endFraction": 0,
    }

    def hold(name: str, seconds: int, fraction: float) -> dict[str, Any]:
        return {
            "name": name,
            "duration": f"{seconds}s",
            "shape": "PHASE_SHAPE_HOLD",
            "startFraction": fraction,
            "endFraction": fraction,
        }

    if not overload:
        return [ramp, hold("steady", timing.steady, 1), drain]
    before, step, after = OVERLOAD_PHASES
    return [
        ramp,
        hold(before, OVERLOAD_BEFORE, 1),
        hold(step, step_shape.seconds, step_shape.factor),
        hold(after, step_shape.after, 1),
        drain,
    ]


def overload_timing(timing: Timing, step_shape: Overload = DEFAULT_SHAPE) -> Timing:
    """The timing of a run with the overload step: its load phases as one steady length."""
    return Timing(
        timing.ramp,
        OVERLOAD_BEFORE + step_shape.seconds + step_shape.after,
        timing.drain,
    )


def _seconds(text: str) -> float:
    return float(text.removesuffix("s"))


def planned_sessions(plan: dict[str, Any]) -> float | None:
    """The sessions that a plan of an offered rate asks the client to start, or None.

    The integral of the offered rate over the load phases: a hold phase keeps its
    start fraction, a linear phase moves from its start to its end fraction.
    """
    load = plan["load"]
    if load["objective"] != "LOAD_OBJECTIVE_SESSIONS_PER_SECOND":
        return None
    total = 0.0
    for ph in load["phases"]:
        start = float(ph.get("startFraction", 0))
        end = float(ph.get("endFraction", 0))
        seconds = _seconds(ph["duration"])
        if ph.get("shape") == "PHASE_SHAPE_HOLD":
            total += start * seconds
        else:
            total += (start + end) / 2 * seconds
    return total * float(load["objectiveValue"])


def tree_digest(directory: Path) -> str:
    """The tree digest of the agent: sha256 over the sorted `<sha256>  <path>` lines."""
    lines = []
    for path in sorted(p for p in directory.rglob("*") if p.is_file()):
        rel = path.relative_to(directory).as_posix()
        lines.append((rel, f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {rel}\n"))
    lines.sort(key=lambda item: item[0].encode())
    return (
        "sha256:"
        + hashlib.sha256("".join(line for _, line in lines).encode()).hexdigest()
    )


def module_version(tree: Path = MODULE_TREE) -> str:
    """Reads the `version:` line of the manifest, which needs no YAML parser."""
    for line in (tree / "manifest.yaml").read_text(encoding="utf-8").splitlines():
        if line.startswith("version:"):
            return line.split(":", 1)[1].strip().strip("\"'")
    raise ValueError(f"{tree}/manifest.yaml has no version")


def scenario_text(name: str) -> str:
    return (SCENARIO_DIR / f"{name}.yaml").read_text(encoding="utf-8")


def hold_ms(timing: Timing) -> int:
    """How long a held session sleeps: the ramp and the steady phase."""
    return (timing.ramp + timing.steady) * 1000


def parse_levels(text: str) -> tuple[float, ...]:
    """Parses `a,b,c` into a ladder. Every level is positive."""
    levels = tuple(float(part) for part in text.split(",") if part.strip())
    if not levels or any(v <= 0 for v in levels):
        raise ValueError(f"not a ladder of positive numbers: {text!r}")
    return levels


def split(total: float, parts: int, integer: bool) -> list[float]:
    """Splits a load over workers so that the shares add up to the total."""
    if integer:
        whole = round(total)
        base, extra = divmod(whole, parts)
        return [float(base + (1 if i < extra else 0)) for i in range(parts)]
    return [total / parts] * parts


def worker_cores(workers: int, vcpus: int) -> list[int]:
    """The core of each worker: worker i on vCPU i modulo the vCPU count."""
    return [i % max(1, vcpus) for i in range(workers)]


def build_plan(
    bench: Benchmark,
    level: float,
    backend: str,
    client_if: str,
    server_if: str,
    workers: int,
    vcpus: int,
    timing: Timing,
    seed: int = 4206,
    client_hosts: int = 2048,
    tag: str = "",
    overload: bool = False,
    step_shape: Overload = DEFAULT_SHAPE,
) -> dict[str, Any]:
    """Builds the plan of one level, in the proto3 JSON mapping the agent reads.

    `overload` writes the overload step of TRN-41 into the phases, with `timing`
    giving the ramp and the drain.
    """
    if backend not in BACKENDS:
        raise ValueError(f"unknown backend {backend!r}")
    if workers < 1:
        raise ValueError("a plan needs at least one worker")
    client_hosts = max(client_hosts, workers)
    text = scenario_text(bench.scenario)
    params = dict(bench.params)
    if bench.holds:
        params["hold_ms"] = hold_ms(timing)
    ref = f"{MODULE}/{bench.scenario}"
    concurrent = bench.kind == "concurrent"
    shares = split(level, workers, integer=concurrent)
    per_clients = split(client_hosts, workers, integer=True)
    rates: list[list[dict[str, Any]]] = []
    for share in shares:
        key = "concurrentSessions" if concurrent else "sessionsPerSecond"
        value: Any = int(share) if concurrent else share
        rates.append([{"mixEntry": bench.id, key: value}])
    worker_plans: list[dict[str, Any]] = []
    offset = 0
    for i, core in enumerate(worker_cores(workers, vcpus)):
        count = int(per_clients[i])
        plan_worker: dict[str, Any] = {
            "core": core,
            "hosts": [
                {"pool": "clients", "offset": offset, "count": count},
                {"pool": "servers", "offset": i, "count": 1},
            ],
            "rates": rates[i],
        }
        if i:
            plan_worker["workerId"] = i
        worker_plans.append(plan_worker)
        offset += count
    phases = load_phases(timing, overload, step_shape)
    objective = (
        "LOAD_OBJECTIVE_CONCURRENT_SESSIONS"
        if concurrent
        else "LOAD_OBJECTIVE_SESSIONS_PER_SECOND"
    )
    run_id = f"qa06-{backend}-{bench.id}-{int(level)}{tag}"
    return {
        "planId": f"{run_id}/agent-a",
        "runId": run_id,
        "agentId": "agent-a",
        "testName": f"qa06_{bench.id}",
        "engineApi": "0.2.0",
        "seed": str(seed),
        "topology": "TOPOLOGY_APP_SIM",
        "backend": BACKENDS[backend],
        "modules": [
            {
                "name": MODULE,
                "version": module_version(),
                "digest": tree_digest(MODULE_TREE),
            }
        ],
        "scenarios": [
            {
                "ref": ref,
                "module": MODULE,
                "source": text,
                "digest": "sha256:" + hashlib.sha256(text.encode()).hexdigest(),
            }
        ],
        "mix": [
            {
                "id": bench.id,
                "scenario": ref,
                "weight": 1.0,
                "params": params,
                "clientPool": "clients",
                "serverPool": "servers",
            }
        ],
        "ports": [
            {"name": "client0", "interfaceName": client_if},
            {"name": "server0", "interfaceName": server_if},
        ],
        "hostPools": [
            {
                "name": "clients",
                "port": "client0",
                "role": "HOST_ROLE_CLIENT",
                "ipv4Prefix": "16.0.0.0/20",
                "poolCount": client_hosts,
                "count": client_hosts,
                "macBase": "02:00:10:00:00:01",
                "osProfile": "linux6",
            },
            {
                "name": "servers",
                "port": "server0",
                "role": "HOST_ROLE_SERVER",
                "ipv4Prefix": "48.0.0.0/24",
                "poolCount": workers,
                "count": workers,
                "macBase": "02:00:30:00:00:01",
                "osProfile": "linux6",
            },
        ],
        "workers": worker_plans,
        "load": {
            "objective": objective,
            "objectiveValue": level,
            "phases": phases,
        },
        "warmup": "0s",
        "criteria": [
            {
                "metric": "sessions.failed_ratio",
                "op": "CRITERION_OP_LT",
                "value": MAX_FAILED_RATIO,
            }
        ],
    }


def pool_prefixes(plan: dict[str, Any]) -> tuple[str, str]:
    """The client and the server pool prefix of a plan."""
    prefixes = {p["role"]: p["ipv4Prefix"] for p in plan["hostPools"]}
    return prefixes["HOST_ROLE_CLIENT"], prefixes["HOST_ROLE_SERVER"]


def write_plan(plan: dict[str, Any], path: Path) -> None:
    path.write_text(json.dumps(plan, indent=2) + "\n", encoding="utf-8")


def stage_modules(out: Path) -> Path:
    """Copies the module tree next to the plans, so the plans digest what runs."""
    import shutil

    target = out / "modules" / MODULE
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(MODULE_TREE, target)
    return out / "modules"


# The kinds of row a run produces. "vcpu" is one worker per vCPU (or --workers),
# "one_worker" the ladders of their own, "steady" the hold runs at the compared level
# (three of 120 s and one of 600 s with the preset trn31), and "overload" the run with
# the overload step of TRN-41.
SERIES = ("vcpu", "one_worker", "steady", "overload")

# `fps-agent run` ends a client CLIENT_GRACE after its load phases (run.rs), and a
# client side lingers 2 s. A server that must still listen for the last late
# connect has to outlive both, plus the time the client needed to start.
CLIENT_GRACE = 30
CLIENT_LINGER = 2
CLIENT_START_MARGIN = 8


# `fps-agent run` resets the client sessions that are open CLIENT_GRACE after the load
# phases. A held session lives ramp + steady, so the last ones end a ramp after the
# steady phase does, and a longer ramp than this would put them into that reset.
MAX_CONCURRENCY_RAMP = CLIENT_GRACE - CLIENT_LINGER


def ramp_refusal(bench: str, level: float, timing: Timing) -> str:
    """Why a level cannot run with its ramp, or "" when it can."""
    if bench != "concurrency" or timing.ramp <= MAX_CONCURRENCY_RAMP:
        return ""
    return (
        f"concurrency level {level:g} needs a ramp of {timing.ramp} s, more than "
        f"{MAX_CONCURRENCY_RAMP} s: fps-agent run resets the client sessions that are open "
        f"CLIENT_GRACE ({CLIENT_GRACE} s) after the load phases, and its last sessions "
        "would be among them"
    )


def server_linger() -> int:
    """The `--linger` of the kernel arm server: it outlives the longest client.

    The server and the client run the same plan, so the server ends `linger` s
    after the client's phases would end if both started together. The client
    starts after the server listens (at most CLIENT_START_MARGIN s later, the
    runner checks) and ends at most `total + CLIENT_GRACE + CLIENT_LINGER` s
    after its start, so the server always answers the last connect.
    """
    return CLIENT_GRACE + CLIENT_LINGER + CLIENT_START_MARGIN
