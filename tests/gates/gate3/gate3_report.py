# SPDX-License-Identifier: GPL-3.0-only
"""Gate 3 report and verdict of the stages that run.

The script reads the files that the stages of the suite leave in an output
directory, decides whether every check of every selected stage passed, and
writes ``report.md`` and ``summary.json``.

    python3 -I gate3_report.py --out-dir OUT [--stages multiagent,images,ui,t1]

    multiagent/  one run on three real agents (multiagent.sh)
    images/      the appliance disk formats and their boots (images.sh)
    ui/          the browser tests of the web UI (ui.sh)
    t1/          the three rows of tier T1 (t1.sh)

The script exits with 0 when every check of every selected stage passes, with
1 when a check fails, and with 2 when an input file is unreadable. A stage that
is selected and has no files fails its checks, so a stage cannot pass by being
absent.

A report is a gate result only when all four stages are selected and made every
check on their files, they name one commit and where they ran (multiagent,
images and ui in one workflow run), and the t1 stage ran its gate
profile on REFERENCE_HOST, the host that the plan names as the reference host,
with 16 vCPUs under KVM. Every other report says NOT A GATE RESULT in its first and
last line.
"""

from __future__ import annotations

import argparse
import hashlib
import itertools
import json
import math
import re
import statistics
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
# `python3 -I` leaves the directory of the script out of the import path. The
# readings of a level are those of bench/qa06, imported and not written again.
sys.path[:0] = [str(HERE), str(HERE.parents[2] / "bench" / "qa06")]

import qa06_defs as defs  # type: ignore[import-not-found, unused-ignore]
import qa06_parse as parse  # type: ignore[import-not-found, unused-ignore]
import qa06_report as qa06  # type: ignore[import-not-found, unused-ignore]
import t1_plan

# The host that the plan names as the reference host, by its host name. The owner
# named it on 2026-12-22 (QA-07 in plan/work-packages.yaml).
REFERENCE_HOST: str | None = "fps-qa06"
REFERENCE_VCPUS = 16
REFERENCE_HYPERVISOR = "kvm"

NOTICE = "NOT A GATE RESULT"
STAGES = ("multiagent", "images", "ui", "t1")
# The stages that exist. run.sh selects these by default.
DEFAULT_STAGES = ("multiagent", "images", "ui")

AGENTS = 3
CAPTURE_TOLERANCE = 0.01
# Fewer TCP connection starts than this in a capture are too few to tell
# whether two agents send in step.
MIN_STARTS = 100
# Field of the run summary and the counter of an agent that it sums.
TOTALS = (
    ("sessions_attempted", "sessions.attempted"),
    ("sessions_succeeded", "sessions.succeeded"),
    ("sessions_failed", "sessions.failed"),
    ("bytes_tx", "bytes.tx"),
    ("bytes_rx", "bytes.rx"),
)
FORMATS = ("qcow2", "raw", "vhdx", "vhd", "ova")
# The format that qemu-img calls the disk that an overlay sits on.
BACKING = {
    "qcow2": "qcow2",
    "raw": "raw",
    "vhdx": "vhdx",
    "vhd": "vpc",
    "ova": "vmdk",
}
NOT_BOOTED = "No format was booted on Hyper-V, VMware, or Azure."
OWN_SLICES = (
    "Each agent runs both sides of its own slices inside its namespace. No session "
    "crosses from one agent to another, and no device under test is between them. The "
    "stage shows that one run splits over three real agents and that their counters "
    "add up."
)
EQUAL_SHARES = (
    "The check that two agents are not in step compares the n-th TCP connection "
    "starts of their captures with the mean gap of the first agent. The rule holds "
    "for equal shares, which test-config.yaml gives."
)
WARMUP_WHY = (
    "This run is there because in the rehearsal and in the trial of 2026-12-22 the "
    "first level of the first run was slower (9.84 and 10.13 Gbit/s against 16.6 to "
    "16.9 later). No row reads it and its result changes no verdict."
)


class GateInputError(Exception):
    """An input file exists and cannot be read."""


@dataclass(frozen=True)
class Check:
    """One gate check with its measured value and the rule it applies."""

    stage: str
    name: str
    passed: bool
    measured: str
    rule: str


def read_text(path: Path) -> str | None:
    """Return the text of a file, or None when it does not exist."""
    if not path.is_file():
        return None
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError as e:
        raise GateInputError(f"{path} is not readable: {e}") from e


def load(path: Path) -> Any | None:
    """Read a JSON file, or return None when it does not exist."""
    text = read_text(path)
    if text is None:
        return None
    try:
        return json.loads(text)
    except ValueError as e:
        raise GateInputError(f"{path} is not readable JSON: {e}") from e


def load_object(path: Path) -> dict[str, Any]:
    """Read a JSON object, or return an empty one when the file is absent."""
    doc = load(path)
    if doc is None:
        return {}
    if not isinstance(doc, dict):
        raise GateInputError(f"{path} is not a JSON object")
    return doc


# Stage multiagent.


def client_counters(
    finals: dict[str, dict[str, Any]], metric: str
) -> dict[str, dict[str, int]]:
    """Return each agent's final value of a counter by application.

    The rule is the one of the controller's run totals. A counter that any
    agent reports without labels is a run total, which repeats its labeled
    series. Otherwise the run total is the sum of the labeled series that are
    not of the server side.
    """
    rows = {
        agent: [c for c in doc.get("counters", []) if c.get("metric") == metric]
        for agent, doc in finals.items()
    }
    unlabeled = any(not c.get("labels") for found in rows.values() for c in found)
    out: dict[str, dict[str, int]] = {}
    for agent, found in rows.items():
        per: dict[str, int] = {}
        for c in found:
            labels = c.get("labels") or {}
            if unlabeled != (not labels) or labels.get("side") == "server":
                continue
            app = str(labels.get("application", ""))
            per[app] = per.get(app, 0) + int(c.get("count", 0))
        out[agent] = per
    return out


def capture_sessions(out: Path, agent: str) -> tuple[dict[str, int], str]:
    """Return the sessions per application of one capture, or why it has none."""
    pcap = out / "captures" / f"{agent}.pcapng"
    realism = load_object(out / "captures" / f"{agent}.realism.json")
    if not pcap.is_file():
        return {}, "no capture"
    if not realism:
        return {}, "no realism report of the capture"
    with pcap.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    if (realism.get("capture") or {}).get("sha256") != digest:
        return {}, "the realism report is of another capture"
    for check in realism.get("checks", []):
        if check.get("check") == "conformance":
            return {
                str(a["application"]): int(a.get("sessions", 0))
                for a in check.get("applications", [])
            }, ""
    return {}, "the realism report has no conformance check"


def connection_starts(out: Path, agent: str) -> tuple[list[float], str]:
    """Return when one capture opened its connections, or why that is not known."""
    pcap = out / "captures" / f"{agent}.pcapng"
    text = read_text(out / "captures" / f"{agent}.starts.json")
    if not pcap.is_file():
        return [], "no capture"
    if text is None:
        return [], "no start times of the capture"
    try:
        doc = json.loads(text)
        digest, starts = doc["capture_sha256"], doc["starts_s"]
        ordered = (
            isinstance(starts, list)
            and all(type(t) in (int, float) and math.isfinite(t) for t in starts)
            and starts == sorted(starts)
        )
    except (ValueError, KeyError, TypeError):
        return [], "the start times cannot be read"
    with pcap.open("rb") as f:
        if digest != hashlib.file_digest(f, "sha256").hexdigest():
            return [], "the start times are of another capture"
    if not ordered or (starts and starts[0] != 0):
        return [], "the start times are not offsets from the first one, in order"
    if len(starts) < MIN_STARTS:
        return [], f"{len(starts)} connection starts, fewer than {MIN_STARTS}"
    return [float(t) for t in starts], ""


def step_check(out: Path, first: str, second: str) -> tuple[Check, dict[str, Any]]:
    """Judge whether two agents opened their connections in step (bug 875)."""
    x, problem_x = connection_starts(out, first)
    y, problem_y = connection_starts(out, second)
    name = f"Agents {first} and {second} are not in step"
    rule = (
        "the median distance of the n-th TCP connection starts, counted from the "
        f"first of each capture, at least the mean gap of {first}"
    )
    problems = [f"{a}: {p}" for a, p in ((first, problem_x), (second, problem_y)) if p]
    if problems:
        return Check("multiagent", name, False, "; ".join(problems), rule), {}
    n = min(len(x), len(y))
    median = statistics.median(abs(b - a) for a, b in zip(x[:n], y[:n]))
    gap = x[-1] / (len(x) - 1)
    facts = {"starts": n, "median_distance_s": median, "mean_gap_s": gap}
    measured = (
        f"median distance {1000 * median:.1f} ms of {n} starts, mean gap "
        f"{1000 * gap:.1f} ms"
        + (f", ratio {median / gap:.2f}" if gap > 0 else ", no gap")
    )
    return Check("multiagent", name, gap > 0 and median >= gap, measured, rule), facts


def equal_finals_check(
    finals: dict[str, dict[str, Any]], agents: Sequence[str], run_id: str
) -> Check:
    """Judge that the final counters of this run differ from agent to agent."""
    counters: dict[str, list[str]] = {}
    for agent in agents:
        doc = finals.get(agent) or {}
        if run_id and doc.get("plan_id") == f"{run_id}/{agent}" and doc.get("counters"):
            counters[agent] = sorted(
                json.dumps(c, sort_keys=True) for c in doc["counters"]
            )
    absent = [a for a in agents if a not in counters]
    same = [
        f"{a} and {b}"
        for a, b in itertools.combinations(counters, 2)
        if counters[a] == counters[b]
    ]
    if absent:
        measured = f"no final counters of this run from {', '.join(absent)}"
    elif same:
        measured = f"the same counters: {', '.join(same)}"
    else:
        measured = f"{len(counters)} different sets of counters"
    return Check(
        "multiagent",
        "No two agents sent the same final counters",
        len(agents) == AGENTS and len(counters) == AGENTS and not same,
        measured,
        "the final counters of this run of the three agents all differ",
    )


def multiagent_stage(out_dir: Path) -> tuple[list[Check], dict[str, Any]]:
    """Judge the one run on three real agents."""
    stage = "multiagent"
    out = out_dir / stage
    context = load_object(out / "context.json")
    report = load_object(out / "run-report.json")
    run = report.get("run") or load_object(out / "run.json")
    if not context or not run:
        return [Check(stage, "Run on three agents", False, "absent", "multiagent/")], {}
    agents = [str(a) for a in context.get("agents", [])]
    state = str(run.get("state", ""))
    verdict = (run.get("verdict") or {}).get("passed") is True
    degraded = run.get("degraded") is True
    in_run = len(run.get("agents") or [])
    checks = [
        Check(
            stage,
            "Run completed and passed",
            bool(report)
            and state == "completed"
            and verdict
            and not degraded
            and len(agents) == AGENTS
            and in_run == AGENTS,
            f"state {state}, verdict {'passed' if verdict else 'not passed'}, "
            f"degraded {str(degraded).lower()}, {in_run} agents in the run"
            + (f", reason {run['reason']}" if run.get("reason") else "")
            + ("" if report else ", no run report")
            # A context from before QA-17 names no target.
            + (
                f", agent {context['agent_target']}, allocator {context.get('agent_allocator') or 'not stated'}"
                if context.get("agent_target")
                else ""
            ),
            f"completed, passed, not degraded, {AGENTS} agents, with a report",
        )
    ]

    finals: dict[str, dict[str, Any]] = {}
    for agent in agents:
        doc = load_object(out / "agents" / f"{agent}.final.json")
        if doc.get("is_final") is True:
            finals[agent] = doc
    attempted = client_counters(finals, "sessions.attempted")
    for agent in agents:
        n = sum(attempted.get(agent, {}).values())
        checks.append(
            Check(
                stage,
                f"Agent {agent} attempted sessions",
                n > 0,
                f"{n} sessions" if agent in finals else "no final counters",
                "a final counter snapshot with attempted sessions",
            )
        )

    summary = run.get("summary") or {}
    totals: dict[str, Any] = {}
    for field, metric in TOTALS:
        values = client_counters(finals, metric)
        per = {a: sum(values.get(a, {}).values()) for a in agents}
        want = sum(per.values())
        got = summary.get(field)
        ok = len(finals) == AGENTS and got == want
        if metric != "sessions.failed":
            ok = ok and want > 0
        totals[field] = {"run": got, "sum": want, "agents": per}
        parts = " + ".join(str(per[a]) if a in finals else "missing" for a in agents)
        checks.append(
            Check(
                stage,
                f"Total {field} equals the agents",
                ok,
                f"run {got}, agents {parts} = {want}",
                "equal to the sum of the final counters of the three agents",
            )
        )

    captured: dict[str, Any] = {}
    for agent in agents:
        sessions, problem = capture_sessions(out, agent)
        captured[agent] = sessions
        want_apps = attempted.get(agent, {})
        ok = not problem and bool(want_apps)
        apps: list[str] = []
        for app in sorted(set(want_apps) | set(sessions)):
            want, have = want_apps.get(app, 0), sessions.get(app, 0)
            ok = ok and want > 0 and want * (1 - CAPTURE_TOLERANCE) <= have <= want
            apps.append(f"{app} {have} of {want}")
        checks.append(
            Check(
                stage,
                f"Capture of {agent}",
                ok,
                problem or ", ".join(apps) or "no attempted sessions",
                "99% to 100% of the sessions that the agent attempted, per application",
            )
        )

    hosts = {
        a: set((read_text(out / "captures" / f"{a}.hosts.txt") or "").split())
        for a in agents
    }
    union: set[str] = set().union(*hosts.values()) if hosts else set()
    total = sum(len(h) for h in hosts.values())
    checks.append(
        Check(
            stage,
            "Every agent runs the hosts of its own slices",
            len(agents) == AGENTS and all(hosts.values()) and len(union) == total,
            ", ".join(f"{a} {len(h)} addresses" for a, h in hosts.items())
            + f", {total - len(union)} shared",
            "each capture holds addresses, and no two captures share one",
        )
    )
    steps: dict[str, Any] = {}
    for first, second in itertools.combinations(agents, 2):
        check, steps[f"{first} {second}"] = step_check(out, first, second)
        checks.append(check)
    checks.append(equal_finals_check(finals, agents, str(context.get("run_id", ""))))
    return checks, {
        "context": context,
        "totals": totals,
        "captured": captured,
        "connection_starts": steps,
    }


# Stage images.


def boot_result(text: str) -> tuple[bool, str]:
    """Judge the log of image/boot-test.sh."""
    result = re.findall(r"^RESULT: (\w+)(.*)$", text, re.MULTILINE)
    last = result[-1] if result else ("missing", "")
    passes = len(re.findall(r"^PASS ", text, re.MULTILINE))
    fails = len(re.findall(r"^FAIL ", text, re.MULTILINE))
    return (
        last[0] == "PASS" and fails == 0 and passes > 0,
        f"RESULT {last[0]}, {passes} PASS lines, {fails} FAIL lines",
    )


def run_result(directory: Path) -> tuple[bool, str]:
    """Judge the unattended run inside the VM."""
    summary = load_object(directory / "run-summary.json")
    if not summary:
        return False, "no run summary"
    metrics = load_object(directory / "run-metrics.json")
    succeeded: dict[str, int] = {}
    for sample in metrics.get("samples", []):
        key = str(sample.get("key", ""))
        value = int((sample.get("values") or {}).get("sessions.succeeded", 0))
        succeeded[key] = max(succeeded.get(key, 0), value)
    state = str(summary.get("state", ""))
    verdict = (summary.get("verdict") or {}).get("passed") is True
    return (
        state == "completed"
        and verdict
        and bool(succeeded)
        and all(v > 0 for v in succeeded.values()),
        f"state {state}, verdict {'passed' if verdict else 'not passed'}, succeeded "
        + (", ".join(f"{k} {v}" for k, v in sorted(succeeded.items())) or "none"),
    )


def images_stage(out_dir: Path) -> tuple[list[Check], dict[str, Any]]:
    """Judge the disk formats and their boots."""
    stage = "images"
    out = out_dir / stage
    context = load_object(out / "context.json")
    if not context:
        return [Check(stage, "Image formats and boots", False, "absent", "images/")], {}
    sums = read_text(out / "SHA256SUMS") or ""
    listed = [line.split()[-1].lstrip("*") for line in sums.splitlines() if line]
    verify = read_text(out / "sha256sum.log") or ""
    ok_files = re.findall(r"^(.+): OK$", verify, re.MULTILINE)
    wanted = [f for f in FORMATS if f != "qcow2"]
    absent = [f for f in wanted if not any(n.endswith(f".{f}") for n in listed)]
    bad = [n for n in listed if n not in ok_files]
    checks = [
        Check(
            stage,
            "SHA256SUMS verifies",
            not absent and not bad and context.get("sha256sum_exit") == 0,
            f"{len(listed) - len(bad)} of {len(listed)} listed files OK"
            + (f", no {', '.join(absent)}" if absent else "")
            + (f", not OK {', '.join(bad)}" if bad else ""),
            "raw, vhdx, vhd, and ova listed, and sha256sum -c passes",
        )
    ]
    disks: dict[str, Any] = {}
    for fmt in FORMATS:
        directory = out / f"boot-{fmt}"
        disk = load_object(directory / "disk.json")
        log = read_text(directory / "boot-test.log")
        disks[fmt] = disk
        if log is None or not disk:
            checks.append(
                Check(stage, f"Boot {fmt}", False, "absent", f"images/boot-{fmt}/")
            )
            continue
        booted, detail = boot_result(log)
        backing = disk.get("backing_format")
        checks.append(
            Check(
                stage,
                f"Boot {fmt}",
                booted and backing == BACKING[fmt],
                f"{detail}, overlay on {backing}",
                f"RESULT PASS with no FAIL line, through an overlay on {BACKING[fmt]}",
            )
        )
        ran, detail = run_result(directory / "run")
        checks.append(
            Check(
                stage,
                f"Unattended run {fmt}",
                ran,
                detail,
                "completed, passed, and every application succeeded at least once",
            )
        )
    return checks, {"context": context, "disks": disks}


# Stage ui.


def ui_tests(doc: dict[str, Any]) -> dict[str, dict[str, Any]]:
    """Index the tests of a Playwright JSON report by project, file, and title."""
    out: dict[str, dict[str, Any]] = {}

    def walk(suite: dict[str, Any], titles: tuple[str, ...]) -> None:
        for spec in suite.get("specs", []):
            for test in spec.get("tests", []):
                name = " > ".join(
                    (str(test.get("projectName", "")), *titles, str(spec.get("title")))
                )
                out[name] = test
        for child in suite.get("suites", []):
            walk(child, (*titles, str(child.get("title", ""))))

    for suite in doc.get("suites", []):
        walk(suite, (str(suite.get("title", "")),))
    return out


def ui_stage(out_dir: Path) -> tuple[list[Check], dict[str, Any]]:
    """Judge the browser tests against the list of the commit."""
    stage = "ui"
    out = out_dir / stage
    listing = load_object(out / "list.json")
    report = load_object(out / "report.json")
    context = load_object(out / "context.json")
    if not listing or not report or not context:
        return [Check(stage, "Browser tests", False, "absent", "ui/")], {}
    listed = ui_tests(listing)
    ran = ui_tests(report)
    passed: list[str] = []
    skipped: list[str] = []
    failed: list[str] = []
    missing: list[str] = []
    for name in sorted(set(listed) | set(ran)):
        test = ran.get(name)
        results = (test or {}).get("results") or []
        statuses = [r.get("status") for r in results]
        if test is None or not results:
            (skipped if (test or {}).get("status") == "skipped" else missing).append(
                name
            )
        elif "skipped" in statuses:
            skipped.append(name)
        elif (
            statuses == ["passed"]
            and results[0].get("retry") == 0
            and test.get("status") == "expected"
        ):
            passed.append(name)
        else:
            failed.append(name)
    projects = (report.get("config") or {}).get("projects") or []
    retries = sorted({p.get("retries") for p in projects}, key=str)
    errors = report.get("errors") or []
    chromium = bool(listed) and all(n.startswith("chromium > ") for n in listed)
    checks = [
        Check(
            stage,
            "Every listed test ran and passed",
            bool(listed)
            and set(passed) == set(listed)
            and not failed
            and not missing
            and not errors
            and context.get("playwright_exit") == 0,
            f"{len(passed)} of {len(listed)} listed tests passed, {len(failed)} failed, "
            f"{len(missing)} did not run, {len(errors)} errors",
            "every test of playwright --list ran and passed, and Playwright exited 0",
        ),
        Check(
            stage,
            "No test skipped",
            bool(listed) and not skipped,
            f"{len(skipped)} skipped"
            + (f": {'; '.join(skipped[:5])}" if skipped else ""),
            "0 skipped",
        ),
        Check(
            stage,
            "Chromium without retries",
            chromium and retries == [0],
            f"projects {', '.join(str(p.get('name')) for p in projects) or 'none'}, "
            f"retries {', '.join(map(str, retries)) or 'unknown'}",
            "the project chromium only, with retries 0",
        ),
    ]
    facts = {
        "context": context,
        "tests": {n: n in passed for n in sorted(listed)},
    }
    return checks, facts


# Stage t1.

BOUND_KEYS = (
    "port",
    "interface",
    "attach",
    "xdp_driver_mode",
    "zero_copy_queues",
    "queues",
)
ADDRESSES = re.compile(
    r"(?<![0-9A-Fa-f:])(?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}(?![0-9A-Fa-f:])"
    r"|(?<![\d.])(?:\d{1,3}\.){3}\d{1,3}(?![\d.])"
    r"|(?<![\w:])(?:[0-9A-Fa-f]{1,4}:){7}[0-9A-Fa-f]{1,4}(?![\w:])"
    r"|(?<![\w:])(?:[0-9A-Fa-f]{1,4}:){1,6}:(?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?(?![\w:])"
)


def redact(value: Any) -> Any:
    """Removes MAC and IP addresses from every string, the repository being public."""
    if isinstance(value, str):
        return ADDRESSES.sub("<removed>", value)
    if isinstance(value, dict):
        return {redact(k): redact(v) for k, v in value.items()}
    if isinstance(value, list):
        return [redact(v) for v in value]
    return value


def steal_rows(path: Path) -> list[tuple[int, int, int]]:
    """The rows of steal.sh as (uptime in microseconds, steal, total jiffies)."""
    out: list[tuple[int, int, int]] = []
    for line in (read_text(path) or "").splitlines()[1:]:
        parts = line.split("\t")
        # The last line can be half written while the sampler runs.
        if len(parts) >= 4 and all(p.isdigit() for p in parts[1:4]):
            out.append((int(parts[1]), int(parts[2]), int(parts[3])))
    return out


def steal_pct(
    rows: Sequence[tuple[int, int, int]], start: int, end: int
) -> float | None:
    """The steal share over the window of one run, or None when no rows cover it.

    The window runs from the last row at or before `start` to the first row at or
    after `end`, so it covers the whole run.
    """
    before = [r for r in rows if r[0] <= start]
    after = [r for r in rows if r[0] >= end]
    if not before or not after or end <= start:
        return None
    total = after[0][2] - before[-1][2]
    if total <= 0:
        return None
    return 100.0 * (after[0][1] - before[-1][1]) / total


def read_attempts(stage: Path) -> list[dict[str, Any]]:
    """The finished runs of attempts.jsonl."""
    out = []
    for line in (read_text(stage / "attempts.jsonl") or "").splitlines():
        try:
            entry = json.loads(line)
        except ValueError as e:
            raise GateInputError(f"{stage}/attempts.jsonl is not readable: {e}") from e
        out.append(entry)
    return out


def counted_attempt(
    slot: t1_plan.Slot,
    attempts: Sequence[dict[str, Any]],
    rows: Sequence[tuple[int, int, int]],
) -> tuple[dict[str, Any] | None, list[str], list[dict[str, Any]]]:
    """The run of a slot that counts, why there is none, and every run of the slot.

    A void run is one whose steal is above the limit. The run that counts is the
    one run after the void ones. It is never a void one.
    """
    mine = [a for a in attempts if a["slot"] == slot.name]
    listed: list[dict[str, Any]] = []
    problems: list[str] = []
    for n, a in enumerate(mine, 1):
        pct = steal_pct(rows, a["start_us"], a["end_us"])
        void = pct is not None and pct > t1_plan.STEAL_LIMIT_PCT
        listed.append(
            {
                "slot": slot.name,
                "attempt": n,
                "steal_pct": None if pct is None else round(pct, 3),
                "void": void,
                "exit_code": a["exit_code"],
                "dir": a["dir"],
            }
        )
        if a["attempt"] != n or a["dir"] != f"{slot.name}.a{n}":
            problems.append("the attempts are not numbered in order")
        if pct is None:
            problems.append(f"the steal of attempt {n} was not read")
        elif n < len(mine) and not void:
            problems.append(f"attempt {n} was not void and ran again")
    if not mine:
        return None, ["no run"], listed
    if len(mine) > t1_plan.MAX_ATTEMPTS:
        problems.append(f"{len(mine)} attempts, more than {t1_plan.MAX_ATTEMPTS}")
    if listed[-1]["void"]:
        voids = sum(1 for r in listed if r["void"])
        problems.append(
            f"void: steal above {t1_plan.STEAL_LIMIT_PCT:g}% in {voids} of {len(mine)} "
            "attempts, and no run that counts"
        )
        return None, problems, listed
    return mine[-1], problems, listed


def present(path: Path) -> bool:
    """Whether a file of a run is there, as written or gzipped for a commit."""
    return path.is_file() or path.with_name(path.name + ".gz").is_file()


def record_problems(
    record: dict[str, Any], slot: t1_plan.Slot, vcpus: int, directory: Path
) -> list[str]:
    """Why one level of a bar run does not pass as bench/qa06 reads it."""
    out: list[str] = []
    level = record["level"]
    if not record.get("exit_codes"):
        out.append("no exit code")
    for side, code in qa06.bad_exits(record).items():
        out.append(f"the {side} process ended with {code}")
    if record.get("error") != "":
        out.append(f"error: {record.get('error', 'not recorded')}")
    if record.get("workers") != vcpus:
        out.append(f"{record.get('workers')} workers on {vcpus} vCPUs")
    guard = record.get("memory_guard") or []
    if not any(parse.guard_figures(line) for line in guard):
        out.append("no end line of the memory guard")
    if parse.guard_refused(guard) or record.get("memory_bound") is not False:
        out.append("the memory guard refused sessions")
    if not record.get("lanes") or record.get("lanes_panicked") != 0:
        out.append("no lane line, or a lane panicked")
    bound = {b["port"] for b in record.get("bound") or [] if b.get("xdp_driver_mode")}
    if bound != {"client0", "server0"}:
        out.append("the bound XDP mode of both ports is not recorded")
    metrics = record["metrics"]
    ratio = metrics.get("failed_ratio")
    if ratio is None:
        out.append("no failed ratio")
    elif ratio > defs.MAX_FAILED_RATIO:
        out.append(f"{100 * ratio:.3f}% of the sessions failed")

    if slot.row == "throughput":
        if metrics.get("failed") != 0:
            out.append(f"{metrics.get('failed')} failed sessions")
        lanes = record.get("lane_stats") or []
        if not lanes or any("handoff_dropped" not in lane for lane in lanes):
            out.append("the frames dropped between lanes are not reported")
        elif dropped := sum(lane["handoff_dropped"] for lane in lanes):
            out.append(f"{dropped} frames dropped between lanes")
    elif slot.row == "session_rate":
        if record.get("hold_seconds") != slot.steady:
            out.append(f"held for {record.get('hold_seconds')} s, not {slot.steady} s")
        event = qa06.hold_event(record, "af_xdp") or record.get("overload_event")
        if event:
            out.append(f"not held: {event}")
        # Stricter than round 5 of QA-06: a rate the client did not offer is not held.
        share = record.get("offered_share")
        if share is None:
            out.append("the share that the client started is not read")
        elif qa06.short_of_offer(share):
            out.append(f"offer bound: the client started {100 * share:.1f}%")
    else:
        low = record.get("held_low")
        if low is None or low < parse.HELD_SHARE * level:
            out.append(f"held_low {'not read' if low is None else f'{low:,.0f}'}")
        share = record.get("offered_share")
        if share is None or qa06.ramp_offer_bound(share, record.get("ramp")):
            out.append("offer bound, or the share that the client started is not read")
        ramp = defs.level_timing(
            slot.row, level, defs.Timing(), defs.CONCURRENCY_OPEN_RATE
        ).ramp
        if record.get("ramp") != ramp:
            out.append(f"ramp {record.get('ramp')} s, not {ramp} s")
        if (
            record.get("open_rate") != defs.CONCURRENCY_OPEN_RATE
            or record.get("diagnostic") is not False
        ):
            out.append(f"another open rate ({record.get('open_rate')})")

    if (
        not qa06.level_passed(slot.row, level, record)
        or record.get("passed") is not True
    ):
        out.append("bench/qa06 does not pass the level")
    return out


def document_problems(
    doc: dict[str, Any], slot: t1_plan.Slot, context: dict[str, Any]
) -> list[str]:
    """Why the result document of a bar run is not one of this stage."""
    out: list[str] = []
    options = doc.get("options") or {}
    if doc.get("backend") != "af_xdp":
        out.append("not the AF_XDP backend")
    if options.get("agent_flags") != {}:
        out.append(f"agent flags {options.get('agent_flags')}")
    if "memory_limit" not in options or options["memory_limit"] is not None:
        out.append("a memory limit was set")
    if options.get("concurrency_open_rate") != defs.CONCURRENCY_OPEN_RATE:
        out.append(f"another open rate ({options.get('concurrency_open_rate')})")
    if options.get("max_extensions") != 0 or doc.get("diagnostic") is not False:
        out.append("an extended or diagnostic run")
    if doc.get("smoke") is not (context["profile"] == "small"):
        out.append("smoke levels do not match the profile")
    if (doc.get("provenance") or {}).get("commit") != context.get("commit"):
        out.append("the run names another commit than the stage")
    if (doc.get("timing") or {}).get("steady") != (
        defs.Timing.steady if slot.row == "session_rate" else slot.steady
    ):
        out.append("another steady phase")
    return out


def warmup_facts(stage: Path, entry: dict[str, Any]) -> dict[str, str]:
    """What the discarded run did. No file of it can stop or fail the report."""
    found = {
        "measure": "",
        "exit_code": str(entry.get("exit_code", "not recorded")),
        "failed": "not read",
        "dropped": "not read",
    }
    try:
        doc = load(stage / "runs" / str(entry.get("dir")) / "af_xdp.json")
    except GateInputError:
        return {**found, "measure": "af_xdp.json is not readable"}
    if doc is None:
        return {**found, "measure": "no af_xdp.json"}
    try:
        record = dict(doc["runs"][0])
    except (IndexError, KeyError, TypeError, ValueError):
        return {**found, "measure": "no record of a level in af_xdp.json"}
    try:
        gbps = float(record["metrics"]["gbps"])
        found["measure"] = f"{gbps:.2f} Gbit/s at {float(record['level']):g} flows"
    except (KeyError, TypeError, ValueError, OverflowError):
        found["measure"] = "no throughput value in af_xdp.json"
    try:
        found["failed"] = str(int(record["metrics"]["failed"]))
    except (KeyError, TypeError, ValueError, OverflowError):
        found["failed"] = "not recorded"
    try:
        lanes = record["lane_stats"]
        dropped = sum(int(lane["handoff_dropped"]) for lane in lanes)
        found["dropped"] = str(dropped) if lanes else "not recorded"
    except (KeyError, TypeError, ValueError, OverflowError):
        found["dropped"] = "not recorded"
    return found


def judge_slot(
    stage: Path,
    slot: t1_plan.Slot,
    entry: dict[str, Any],
    context: dict[str, Any],
) -> tuple[list[str], dict[str, Any]]:
    """Judges the counted run of one slot and takes its measured values."""
    directory = stage / "runs" / entry["dir"]
    problems: list[str] = []
    # A figure has no bar: only what it takes to show it is checked.
    bar = slot.kind == "bar"
    if bar and entry["exit_code"] not in (0, 1):
        problems.append(f"bench/qa06 ended with {entry['exit_code']}")
    doc = load_object(directory / "af_xdp.json")
    if not doc:
        return [*problems, "no af_xdp.json"], {}
    if bar:
        problems += document_problems(doc, slot, context)
    series = "steady" if slot.row == "session_rate" else "vcpu"
    records = doc.get("runs") or []
    levels = [r.get("level") for r in records]
    if sorted(levels) != sorted(slot.levels) or any(
        r.get("bench") != slot.row or r.get("series") != series for r in records
    ):
        return [*problems, f"records of levels {levels}, not {list(slot.levels)}"], {}
    scenario = (
        t1_plan.HTTP_FIGURES[slot.row][0]
        if slot.kind == "figure"
        else defs.BENCHMARKS[slot.row].scenario
    )
    source = "modules/http1" if slot.kind == "figure" else "bench/qa06"
    values: dict[str, Any] = {
        "scenario": f"{source} {scenario}",
        "levels": [],
        "bound": [],
    }
    for record in records:
        files = (record.get("files") or {}).get("both") or []
        missing = [n for n in files if not present(directory / "af_xdp" / n)]
        if len(files) != 2 or missing:
            problems.append(f"missing files of level {record['level']:g}")
        else:
            stem = files[0].removesuffix(".both.jsonl")
            plan = load_object(directory / "af_xdp" / f"{stem}.plan.json")
            mix = (plan.get("mix") or [{}])[0]
            if mix.get("scenario") != f"http1/{scenario}":
                problems.append(f"the plan does not run http1/{scenario}")
            values["params"] = mix.get("params")
        if bar:
            found = record_problems(record, slot, context["vcpus"], directory)
            problems += [f"level {record['level']:g}: {p}" for p in found]
        metrics = record.get("metrics") or {}
        values["levels"].append(
            {
                "level": record["level"],
                "gbps": metrics.get("gbps"),
                "sessions_per_s": metrics.get("sessions_per_s"),
                "failed": metrics.get("failed"),
                "failed_ratio": metrics.get("failed_ratio"),
                "held_low": record.get("held_low"),
                "offered_share": record.get("offered_share"),
                "kib_per_side": (record.get("memory") or {}).get("kib_per_side"),
                "overload_event": record.get("overload_event", ""),
                "error": record.get("error", ""),
            }
        )
        values["bound"] += record.get("bound") or []
    key = "gbps" if slot.row == "throughput" else "sessions_per_s"
    if not bar and any(lv[key] is None for lv in values["levels"]):
        problems.append("no value was measured")
    if slot.row == "throughput":
        best = qa06.best_levels("throughput", records)
        values["row_gbps"] = best["sustained"] if best["sustained_level"] else None
        if (
            bar
            and context["profile"] == "gate"
            and (values["row_gbps"] or 0.0) < t1_plan.THROUGHPUT_BAR_GBPS
        ):
            shown = values["row_gbps"]
            problems.append(
                "no level passed"
                if shown is None
                else f"{shown:.2f} Gbit/s, below {t1_plan.THROUGHPUT_BAR_GBPS:g}"
            )
    return problems, values


def measure(slot: t1_plan.Slot, values: dict[str, Any]) -> str:
    """The measure of one run, in the words of its row."""
    levels = values.get("levels") or []
    if not levels:
        return "no value"
    if slot.row == "throughput":
        each = ", ".join(
            f"{lv['level']:g} flows "
            + ("n/a" if lv["gbps"] is None else f"{lv['gbps']:.2f}")
            for lv in levels
        )
        row = values.get("row_gbps")
        return (
            "no level passed" if row is None else f"{row:.2f} Gbit/s"
        ) + f" ({each})"
    lv = levels[0]
    ratio = lv["failed_ratio"]
    failed = "n/a" if ratio is None else f"{100 * ratio:.3f}%"
    if slot.row == "session_rate":
        rate = lv["sessions_per_s"]
        shown = "n/a" if rate is None else f"{rate:,.0f}"
        event = lv["overload_event"]
        share = lv["offered_share"]
        if share is not None:
            failed += f", started {100 * share:.1f}%"
            failed += " (offer bound)" if qa06.short_of_offer(share) else ""
        return (
            f"{shown} sessions/s of {lv['level']:,.0f} offered, {slot.steady} s, "
            f"failed {failed}" + (f", overload event: {event}" if event else "")
        )
    low, share = lv["held_low"], lv["offered_share"]
    return (
        f"held_low {'n/a' if low is None else f'{low:,.0f}'} of {lv['level']:,.0f}, "
        f"started {'n/a' if share is None else f'{100 * share:.1f}%'}, failed {failed}"
    )


def t1_stage(out_dir: Path) -> tuple[list[Check], dict[str, Any]]:
    """Judge the three rows of tier T1."""
    out = out_dir / "t1"
    context = load_object(out / "context.json")
    if context.get("profile") not in t1_plan.PROFILES:
        return [Check("t1", "T1 tier", False, "absent", "t1/context.json")], {}
    profile = context["profile"]
    attempts = read_attempts(out)
    rows = steal_rows(out / "steal.tsv")
    vcpus = context.get("vcpus")
    plan = t1_plan.slots(profile, vcpus if isinstance(vcpus, int) else REFERENCE_VCPUS)
    host = ("hostname", "vcpus", "hypervisor", "memory_gib", "kernel")
    unrecorded = [k for k in (*host, "commit", "agent_sha256") if not context.get(k)]
    if profile == "gate" and not context.get("ports"):
        unrecorded.append("ports")
    same = (
        bool(context.get("ended"))
        and context.get("agent_sha256_end") == context.get("agent_sha256")
        and context.get("commit_end") == context.get("commit")
    )
    checks = [
        Check(
            "t1",
            "Host, commit and agent recorded",
            not unrecorded,
            "all recorded" if not unrecorded else f"no {', '.join(unrecorded)}",
            "host name, vCPUs, hypervisor, memory, kernel, ports, commit, agent sha256",
        ),
        Check(
            "t1",
            "Stage ran to its end with one agent",
            same,
            "ended, agent and commit unchanged"
            if same
            else "not ended, or the agent or the commit changed",
            "the agent sha256 and the commit at the end are those of the start",
        ),
    ]
    listed = {a["dir"] for a in attempts}
    on_disk = (
        {p.name for p in (out / "runs").iterdir()} if (out / "runs").is_dir() else set()
    )
    names = {s.name for s in plan}
    unknown = sorted({a["slot"] for a in attempts} - names)
    stray = sorted(listed ^ on_disk) + unknown
    # The warm up run decides no row, so only here does the gate see that it ran.
    for slot in plan:
        if slot.kind == "warmup":
            times = sum(1 for a in attempts if a["slot"] == slot.name)
            if times != 1:
                stray.append(f"{slot.name} ran {times} times, not once")
    checks.append(
        Check(
            "t1",
            "Every run is accounted for",
            bool(listed) and not stray,
            f"{len(on_disk)} run directories, {len(listed)} listed"
            + (f", not accounted for: {', '.join(stray)}" if stray else ""),
            "every run directory is listed, every listed run has one, none unplanned, "
            "and a planned warm up run ran once",
        )
    )
    runs: list[dict[str, Any]] = []
    every: list[dict[str, Any]] = []
    bound: dict[tuple[Any, ...], dict[str, Any]] = {}
    ran = True
    warmup: list[dict[str, str]] = []
    for slot in plan:
        entry, problems, tried = counted_attempt(slot, attempts, rows)
        every += tried
        if slot.kind == "warmup":
            warmup += [
                {"run": slot.name, **warmup_facts(out, a), "use": "discarded"}
                for a in attempts
                if a["slot"] == slot.name
            ]
            continue
        values: dict[str, Any] = {}
        if entry is not None:
            found, values = judge_slot(out, slot, entry, context)
            problems += found
        ran = ran and (slot.kind == "figure" or bool(values))
        title = t1_plan.ROW_TITLES[slot.row]
        shown = measure(slot, values) if values else "absent"
        rule = slot_rule(slot, profile)
        name = (
            f"{title} run {slot.number}"
            if slot.kind == "bar"
            else f"HTTP/1.1 figure of {title} recorded"
        )
        passed = bool(values) and not problems
        checks.append(
            Check(
                "t1",
                name,
                passed,
                redact(shown + (f"; {'; '.join(problems)}" if problems else "")),
                rule,
            )
        )
        runs.append(
            {
                "slot": slot.name,
                "row": slot.row,
                "kind": slot.kind,
                "scenario": values.get("scenario", ""),
                "params": values.get("params"),
                "measure": shown,
                "passed": passed,
                "levels": values.get("levels", []),
            }
        )
        for b in values.get("bound", []):
            bound[tuple(b.get(k) for k in BOUND_KEYS)] = b
    facts = {
        "context": context,
        "readings": readings(context),
        "runs": runs,
        "warmup": warmup,
        "attempts": every,
        "bound": [dict(zip(BOUND_KEYS, key)) for key in sorted(bound, key=str)],
        "ran": ran and same,
    }
    return checks, redact(facts)


def slot_rule(slot: t1_plan.Slot, profile: str) -> str:
    """The rule of one run."""
    if slot.kind == "figure":
        return "recorded with the HTTP/1.1 scenario; the value has no bar"
    base = "as bench/qa06 reads it, no signal exit, no agent flag, not void"
    if slot.row == "throughput":
        bar = (
            f"at least {t1_plan.THROUGHPUT_BAR_GBPS:g} Gbit/s, "
            if profile == "gate"
            else ""
        )
        return (
            f"{bar}no failed session and no frame dropped between lanes at ANY level "
            f"of the ladder (stricter than the row of bench/qa06), {base}"
        )
    if slot.row == "session_rate":
        return (
            f"{slot.levels[0]:,} sessions/s held for {slot.steady} s (round 5) and "
            f"not offer bound, {base}"
        )
    level = slot.levels[0]
    return (
        f"held_low at least {parse.HELD_SHARE * level:,.0f}, at most 0.1% failed, not "
        f"offer bound, no memory guard refusal, {base}"
    )


def readings(context: dict[str, Any]) -> list[str]:
    """The readings that the sign-off carries, one line each."""
    if context["profile"] == "small":
        first = (
            "The small profile runs the smoke levels on a veth pair: no bar of tier "
            "T1 is judged, and throughput counts both directions."
        )
    else:
        speeds = [p.get("speed_mbit") for p in (context.get("ports") or {}).values()]
        ports = (
            "the ports run at 10G"
            if speeds == [10_000, 10_000]
            else "the ports report "
            + " and ".join("no speed" if s is None else f"{s} Mbit/s" for s in speeds)
        )
        first = f"Throughput counts both directions added, and {ports}."
    # A context from before AGT-33 names no target and no allocator.
    agent = (
        [
            "Agent: {agent_target}, allocator {allocator}.".format(
                allocator=context.get("agent_allocator", "not stated"), **context
            )
        ]
        if context.get("agent_target")
        else []
    )
    return [
        *agent,
        first,
        (
            "Every row is measured with the scenarios of bench/qa06, which send fill "
            "bytes over TCP and no HTTP/1.1 message, where the specification says "
            "cleartext HTTP/1.1."
        ),
        (
            "The HTTP/1.1 figure of throughput carries its data in one direction (a "
            "1 MiB response to a short request), where the row adds both; on 10G ports "
            "it cannot read above about 10 Gbit/s."
        ),
        (
            "A hold run that is offer bound fails, which is stricter than round 5 of "
            "QA-06."
        ),
        "One agent carries both sides.",
        f"A concurrency level opens at {defs.CONCURRENCY_OPEN_RATE:,} sessions a second.",
    ]


def render_t1(found: dict[str, Any]) -> list[str]:
    """The readings, the rows with their figures, every run, and the XDP modes."""
    lines = [""]
    lines += [f"- {line}" for line in found["readings"]]
    for row in t1_plan.ROWS:
        lines += ["", f"### {t1_plan.ROW_TITLES[row]}", ""]
        lines += table(
            ("Run", "Scenario", "Variables", "Measured", "Bar"),
            [
                (
                    r["slot"],
                    r["scenario"] or "absent",
                    ", ".join(f"{k}={v}" for k, v in (r["params"] or {}).items()),
                    r["measure"],
                    "none, a figure"
                    if r["kind"] == "figure"
                    else ("pass" if r["passed"] else "FAIL"),
                )
                for r in found["runs"]
                if r["row"] == row
            ],
        )
        if row in t1_plan.NO_FIGURE:
            lines += ["", f"HTTP/1.1 figure: {t1_plan.NO_FIGURE[row]}"]
    if found["warmup"]:
        lines += ["", "### Warm up run, discarded", "", WARMUP_WHY, ""]
        lines += table(
            (
                "Run",
                "Measured",
                "Exit",
                "Failed sessions",
                "Dropped between lanes",
                "Use",
            ),
            [
                tuple(
                    w[k]
                    for k in ("run", "measure", "exit_code", "failed", "dropped", "use")
                )
                for w in found["warmup"]
            ],
        )
    lines += ["", "### Every run and its steal", ""]
    lines += table(
        ("Run", "Attempt", "Steal %", "Void", "Exit"),
        [
            (
                a["slot"],
                str(a["attempt"]),
                "not read" if a["steal_pct"] is None else f"{a['steal_pct']:.2f}",
                "VOID" if a["void"] else "no",
                str(a["exit_code"]),
            )
            for a in found["attempts"]
        ],
    )
    lines += ["", "### Bound XDP modes", ""]
    lines += table(
        ("Port", "Interface", "Attach", "XDP driver mode", "Zero copy queues"),
        [
            (
                str(b["port"]),
                str(b["interface"]),
                str(b["attach"]),
                str(b["xdp_driver_mode"]),
                f"{b['zero_copy_queues']} of {b['queues']}",
            )
            for b in found["bound"]
        ],
    )
    return lines


JUDGES = {
    "multiagent": multiagent_stage,
    "images": images_stage,
    "ui": ui_stage,
    "t1": t1_stage,
}


def evaluate(
    out_dir: Path, stages: Sequence[str]
) -> tuple[list[Check], dict[str, Any]]:
    """Judge the selected stages."""
    checks: list[Check] = []
    facts: dict[str, Any] = {}
    for stage in stages:
        try:
            found, facts[stage] = JUDGES[stage](out_dir)
        except (AttributeError, KeyError, TypeError, ValueError) as e:
            raise GateInputError(
                f"the files of stage {stage} do not have the expected shape: {e!r}"
            ) from e
        checks += found
    return checks, facts


def one_commit(facts: dict[str, Any]) -> bool:
    """Whether every stage records a commit and they name the same one.

    The stages of QA-15 record the short hash and the t1 stage the full one.
    """
    commits = [
        str(((facts.get(stage) or {}).get("context") or {}).get("commit") or "")
        for stage in STAGES
    ]
    longest = max(commits, key=len)
    return all(
        re.fullmatch(r"[0-9a-f]{7,40}", c) and longest.startswith(c) for c in commits
    )


def ran_on(facts: dict[str, Any], stage: str) -> dict[str, str]:
    """The ran_on field of a stage, empty when the stage records none."""
    found = ((facts.get(stage) or {}).get("context") or {}).get("ran_on")
    if not isinstance(found, dict):
        return {}
    return {str(k): str(v) for k, v in found.items() if v}


def ran_on_line(facts: dict[str, Any], stage: str) -> str:
    """Where a stage ran, as the report prints it."""
    found = ran_on(facts, stage)
    if "run_id" in found:
        text = (
            f"workflow run {found['run_id']}, attempt "
            f"{found.get('run_attempt', 'not recorded')}, runner image "
            f"{found.get('image', 'not recorded')}"
        )
    elif "host" in found:
        text = f"host {found['host']}"
    else:
        text = "not recorded"
    return f"Ran on: {redact(text)}"


def joined(facts: dict[str, Any]) -> bool:
    """Whether every stage records where it ran, the three of QA-15 in one run.

    multiagent, images and ui have to come from one workflow run.
    """
    runs = {ran_on(facts, s).get("run_id", "") for s in STAGES if s != "t1"}
    return len(runs) == 1 and "" not in runs and "host" in ran_on(facts, "t1")


def gate_result(
    checks: Sequence[Check], facts: dict[str, Any], stages: Sequence[str]
) -> bool:
    """Whether a report is a result of Gate 3, passed or failed.

    All stages are selected, every check was made on the files of its stage,
    the stages name one commit and where they ran, and the t1 stage ran its
    gate profile on the reference host.
    """
    if set(stages) != set(STAGES) or not one_commit(facts) or not joined(facts):
        return False
    if any(c.measured == "absent" or c.measured.startswith("absent;") for c in checks):
        return False
    found = facts.get("t1") or {}
    context = found.get("context") or {}
    return bool(
        REFERENCE_HOST
        and found.get("ran")
        and context.get("profile") == "gate"
        and context.get("hostname") == REFERENCE_HOST
        and context.get("vcpus") == REFERENCE_VCPUS
        and context.get("hypervisor") == REFERENCE_HYPERVISOR
    )


def table(header: Sequence[str], rows: Sequence[Sequence[str]]) -> list[str]:
    """Render one Markdown table."""
    out = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    out += [
        "| " + " | ".join(c.replace("|", "\\|").replace("\n", " ") for c in row) + " |"
        for row in rows
    ]
    return out


def render(
    checks: Sequence[Check], facts: dict[str, Any], stages: Sequence[str]
) -> str:
    """Render the report in Markdown."""
    word = "PASS" if all(c.passed for c in checks) else "FAIL"
    left = [s for s in STAGES if s not in stages]
    notice = [] if gate_result(checks, facts, stages) else [NOTICE, ""]
    lines = [
        *notice,
        "# Gate 3 report",
        "",
        f"**Stages {', '.join(stages)}: {word}**"
        + (f" (not run: {', '.join(left)})" if left else ""),
        "",
        (
            "A gate result needs all four stages at one commit, multiagent, images "
            "and ui from one workflow run, and the gate "
            "profile of the t1 stage on the reference host that the plan names, with "
            f"{REFERENCE_VCPUS} vCPUs under KVM. "
            + (
                "The plan names no such host yet."
                if REFERENCE_HOST is None
                else f"The plan names {REFERENCE_HOST}."
            )
        ),
    ]
    for stage in stages:
        lines += ["", f"## Stage {stage}", "", ran_on_line(facts, stage), ""]
        lines += table(
            ("Check", "Measured", "Rule", "Result"),
            [
                (c.name, c.measured, c.rule, "pass" if c.passed else "FAIL")
                for c in checks
                if c.stage == stage
            ],
        )
        found = facts.get(stage) or {}
        context = found.get("context") or {}
        if stage == "multiagent" and context:
            lines += ["", OWN_SLICES, "", EQUAL_SHARES]
        if stage == "images" and context:
            lines += [
                "",
                f"Accelerator {context.get('accelerator')}. {NOT_BOOTED}",
                "",
            ]
            lines += table(
                ("Format", "Disk file", "Bytes", "Overlay backing format"),
                [
                    (
                        fmt,
                        str(d.get("file", "")),
                        str(d.get("bytes", "")),
                        str(d.get("backing_format", "")),
                    )
                    for fmt, d in (found.get("disks") or {}).items()
                ],
            )
        if stage == "ui" and found.get("tests"):
            lines += [""]
            lines += table(
                ("Test", "Passed"),
                [(n, "yes" if ok else "NO") for n, ok in found["tests"].items()],
            )
        if stage == "t1" and context:
            lines += render_t1(found)
        if context:
            lines += [""]
            lines += table(
                ("Context", "Value"),
                [(k, str(v)) for k, v in sorted(context.items()) if k != "ran_on"],
            )
    if notice:
        lines += ["", NOTICE]
    return "\n".join(lines) + "\n"


def summary_json(
    checks: Sequence[Check], facts: dict[str, Any], stages: Sequence[str]
) -> str:
    """Return summary.json.

    Unless it is a gate result, its first and last lines carry the notice.
    """
    body = json.dumps(
        {
            "gate": 3,
            "gate_result": gate_result(checks, facts, stages),
            "passed": all(c.passed for c in checks),
            "stages": list(stages),
            "checks": [c.__dict__ for c in checks],
            "facts": facts,
        },
        indent=2,
    )
    if gate_result(checks, facts, stages):
        return body + "\n"
    inner = body[body.index("\n") + 1 : body.rindex("\n")]
    return f'{{"notice": "{NOTICE}",\n{inner},\n  "notice_end": "{NOTICE}"}}\n'


def parse_stages(text: str) -> list[str]:
    """Parse the comma separated stage list, in the order of STAGES."""
    wanted = [s for s in text.split(",") if s]
    unknown = [s for s in wanted if s not in STAGES]
    if unknown or not wanted:
        raise argparse.ArgumentTypeError(
            f"stages must be from {', '.join(STAGES)}, got {text!r}"
        )
    return [s for s in STAGES if s in wanted]


def main(argv: list[str] | None = None) -> int:
    """Run the command line interface."""
    p = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    p.add_argument("--out-dir", type=Path, required=True)
    p.add_argument("--stages", type=parse_stages, default=list(DEFAULT_STAGES))
    args = p.parse_args(argv)
    out: Path = args.out_dir
    if not out.is_dir():
        print(f"gate3_report.py: {out} is not a directory", file=sys.stderr)
        return 2
    try:
        checks, facts = evaluate(out, args.stages)
    except GateInputError as e:
        print(f"gate3_report.py: {e}", file=sys.stderr)
        return 2
    (out / "report.md").write_text(render(checks, facts, args.stages), encoding="utf-8")
    (out / "summary.json").write_text(
        summary_json(checks, facts, args.stages), encoding="utf-8"
    )
    for c in checks:
        if not c.passed:
            print(
                f"gate3_report.py: {c.stage}: {c.name} failed, measured {c.measured}, "
                f"rule {c.rule}",
                file=sys.stderr,
            )
    if not gate_result(checks, facts, args.stages):
        print(f"gate3_report.py: {NOTICE}", file=sys.stderr)
    return 0 if all(c.passed for c in checks) else 1


if __name__ == "__main__":
    sys.exit(main())
