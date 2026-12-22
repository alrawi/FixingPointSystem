# SPDX-License-Identifier: GPL-3.0-only
"""Gate 3 report and verdict of the stages that run.

The script reads the files that the stages of the suite leave in an output
directory, decides whether every check of every selected stage passed, and
writes ``report.md`` and ``summary.json``.

    python3 -I gate3_report.py --out-dir OUT [--stages multiagent,images,ui,t1]

    multiagent/  one run on three real agents (multiagent.sh)
    images/      the appliance disk formats and their boots (images.sh)
    ui/          the browser tests of the web UI (ui.sh)
    t1/          the T1 tier, which QA-07 adds

The script exits with 0 when every check of every selected stage passes, with
1 when a check fails, and with 2 when an input file is unreadable. A stage that
is selected and has no files fails its checks, so a stage cannot pass by being
absent.

Gate 3 holds only with the t1 stage and its gate profile on the reference host
that the plan names. The plan names no such host yet and the suite has no t1
stage yet (QA-07), so every report says NOT A GATE RESULT in its first and last
line.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

NOTICE = "NOT A GATE RESULT"
STAGES = ("multiagent", "images", "ui", "t1")
# The stages that exist. run.sh selects these by default.
DEFAULT_STAGES = ("multiagent", "images", "ui")

AGENTS = 3
CAPTURE_TOLERANCE = 0.01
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
EQUAL_FINALS = (
    "The agents sent the same final counters, so these sums do not tell the sum of "
    "three agents from three times one agent. The captures count the sessions of each "
    "agent on their own."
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
            + ("" if report else ", no run report"),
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
    counters = [
        sorted(json.dumps(c, sort_keys=True) for c in doc.get("counters", []))
        for doc in finals.values()
    ]
    equal = len(counters) > 1 and all(c == counters[0] for c in counters)
    return checks, {
        "context": context,
        "totals": totals,
        "captured": captured,
        "equal_final_counters": equal,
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


def t1_stage(out_dir: Path) -> tuple[list[Check], dict[str, Any]]:
    """The T1 tier has no stage yet, so selecting it fails."""
    return [Check("t1", "T1 tier", False, "absent", "QA-07 adds the t1 stage")], {}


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
    lines = [
        NOTICE,
        "",
        "# Gate 3 report",
        "",
        f"**Stages {', '.join(stages)}: {word}**"
        + (f" (not run: {', '.join(left)})" if left else ""),
        "",
        (
            "Gate 3 also needs the T1 tier on the reference host that the plan names. "
            "No such host is named yet, and QA-07 adds that stage."
        ),
    ]
    for stage in stages:
        lines += ["", f"## Stage {stage}", ""]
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
            lines += ["", OWN_SLICES]
            if found.get("equal_final_counters"):
                lines += ["", EQUAL_FINALS]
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
        if context:
            lines += [""]
            lines += table(
                ("Context", "Value"),
                [(k, str(v)) for k, v in sorted(context.items())],
            )
    lines += ["", NOTICE]
    return "\n".join(lines) + "\n"


def summary_json(
    checks: Sequence[Check], facts: dict[str, Any], stages: Sequence[str]
) -> str:
    """Return summary.json, whose first and last lines carry the notice."""
    body = json.dumps(
        {
            "gate": 3,
            "gate_result": False,
            "passed": all(c.passed for c in checks),
            "stages": list(stages),
            "checks": [c.__dict__ for c in checks],
            "facts": facts,
        },
        indent=2,
    )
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
    print(f"gate3_report.py: {NOTICE}", file=sys.stderr)
    return 0 if all(c.passed for c in checks) else 1


if __name__ == "__main__":
    sys.exit(main())
