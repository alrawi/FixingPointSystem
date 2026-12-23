# SPDX-License-Identifier: GPL-3.0-only
"""Unit tests of the T1 stage. They need no root and no network.

The records are those of real runs on fps-qa06 under bench/qa06/results/, with
the level, the hold time and the steady phase of the stage written over them.
"""

from __future__ import annotations

import copy
import gzip
import json
import shutil
from collections.abc import Callable
from pathlib import Path
from typing import Any

import gate3_report as g
import pytest
import qa06  # type: ignore[import-not-found, unused-ignore]
import qa06_defs as defs  # type: ignore[import-not-found, unused-ignore]
import t1_http
import t1_plan
import t1_run
import test_gate3_report as other
import test_qa06  # type: ignore[import-not-found, unused-ignore]

RESULTS = Path(__file__).resolve().parents[3] / "bench" / "qa06" / "results"
E810 = RESULTS / "2026-12-19-fps-qa06-e810-16vcpu" / "af_xdp.json"
QA14 = RESULTS / "2026-12-22-fps-qa06-concurrency" / "raw" / "qa14"
COMMIT = "0" * 40
MAC = "02:11:22:33:44:55"

Change = Callable[[dict[str, Any]], None]


def load(path: Path) -> dict[str, Any]:
    doc: dict[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    return doc


E810_DOC = load(E810)


def real_record(row: str, seconds: int = 0) -> dict[str, Any]:
    """A record of a real run that passed, or all the throughput levels."""
    if row == "concurrency":
        doc = load(QA14 / "x-r1-2000000-X" / "af_xdp.json")
        return dict(copy.deepcopy(doc["runs"][0]))
    for r in E810_DOC["runs"]:
        if (
            r["bench"] == row
            and r["series"] == "steady"
            and r["passed"]
            and r["hold_seconds"] == seconds
        ):
            return dict(copy.deepcopy(r))
    raise AssertionError(f"no real record of {row} held {seconds} s")


def records(slot: t1_plan.Slot, profile: str) -> list[dict[str, Any]]:
    out = []
    if slot.row == "throughput":
        real = [
            r
            for r in E810_DOC["runs"]
            if r["bench"] == "throughput" and r["series"] == "vcpu"
        ]
        for level, r in zip(slot.levels, copy.deepcopy(real)):
            r["level"] = level
            out.append(r)
    elif slot.row == "session_rate":
        seconds = 600 if slot.steady == 600 else 120
        r = real_record(slot.row, seconds)
        r.update(level=slot.levels[0], hold_seconds=slot.steady, hold_runs=1)
        r["metrics"]["sessions_per_s"] = float(slot.levels[0])
        out.append(r)
    else:
        r = real_record(slot.row)
        r.update(level=slot.levels[0])
        if profile == "small":
            r.update(ramp=3, held_low=float(slot.levels[0]))
            r["metrics"]["peak_concurrent"] = float(slot.levels[0])
        out.append(r)
    for r in out:
        name = f"{r['bench']}-{r['level']:g}"
        if r["series"] == "steady":
            name += f".steady{slot.steady}"
        r["files"] = {"both": [f"{name}.both.jsonl", f"{name}.both.log"]}
    return out


def document(slot: t1_plan.Slot, profile: str, vcpus: int = 16) -> dict[str, Any]:
    doc = {
        k: copy.deepcopy(v) for k, v in E810_DOC.items() if k not in ("runs", "metrics")
    }
    doc["options"].update(
        max_extensions=0, concurrency_open_rate=defs.CONCURRENCY_OPEN_RATE
    )
    doc["host"]["vcpus"] = vcpus
    doc["smoke"] = profile == "small"
    doc["provenance"]["commit"] = COMMIT
    doc["timing"]["steady"] = 10 if slot.row == "session_rate" else slot.steady
    doc["runs"] = records(slot, profile)
    for r in doc["runs"]:
        r["workers"] = vcpus
    return doc


def write_run(directory: Path, slot: t1_plan.Slot, doc: dict[str, Any]) -> None:
    arm = directory / "af_xdp"
    arm.mkdir(parents=True)
    scenario = (
        t1_plan.HTTP_FIGURES[slot.row][0]
        if slot.kind == "figure"
        else defs.BENCHMARKS[slot.row].scenario
    )
    for r in doc["runs"]:
        jsonl, log = r["files"]["both"]
        (arm / jsonl).write_text("{}\n")
        (arm / log).write_text("log\n")
        plan = {"mix": [{"scenario": f"http1/{scenario}", "params": {}}]}
        (arm / f"{jsonl.removesuffix('.both.jsonl')}.plan.json").write_text(
            json.dumps(plan)
        )
    (directory / "af_xdp.json").write_text(json.dumps(doc))


def write_steal(stage: Path, steal_at: dict[int, int] | None = None) -> None:
    """One row a second, 1600 jiffies a row. `steal_at` adds steal in a second."""
    rows = ["second\tuptime_us\tsteal\tcpu_total"]
    steal = 0
    for second in range(2000):
        steal += (steal_at or {}).get(second, 0)
        rows.append(f"{second}\t{second * 1_000_000}\t{steal}\t{second * 1600}")
    (stage / "steal.tsv").write_text("\n".join(rows) + "\n")


def window(n: int) -> tuple[int, int]:
    return (n * 40 + 1) * 1_000_000, (n * 40 + 21) * 1_000_000


def write_stage(
    out: Path,
    profile: str = "gate",
    vcpus: int = 16,
    host: str = "fps-qa06",
    hypervisor: str = "kvm",
) -> Path:
    stage = out / "t1"
    stage.mkdir(parents=True)
    context = {
        "profile": profile,
        "hostname": host,
        "ran_on": {"host": host},
        "vcpus": vcpus,
        "hypervisor": hypervisor,
        "memory_gib": 125.0,
        "kernel": "7.0.0",
        "commit": COMMIT,
        "commit_end": COMMIT,
        "agent_sha256": "ab" * 32,
        "agent_sha256_end": "ab" * 32,
        "started": "2026-12-22T00:00:00Z",
        "ended": "2026-12-22T00:40:00Z",
    }
    if profile == "gate":
        context["ports"] = {
            s: {"interface": f"port-{s}", "speed_mbit": 10000}
            for s in ("client", "server")
        }
    (stage / "context.json").write_text(json.dumps(context))
    write_steal(stage)
    with (stage / "attempts.jsonl").open("w") as ledger:
        counted = 0
        for slot in t1_plan.slots(profile, vcpus):
            # The windows of the tests count the runs from the first one that
            # counts, and the warm up run gets a window after all of them.
            if slot.kind == "warmup":
                n = 40
            else:
                n, counted = counted, counted + 1
            name = f"{slot.name}.a1"
            write_run(stage / "runs" / name, slot, document(slot, profile, vcpus))
            start, end = window(n)
            entry = {"slot": slot.name, "attempt": 1, "dir": name,
                     "start_us": start, "end_us": end, "exit_code": 0}  # fmt: skip
            ledger.write(json.dumps(entry) + "\n")
    return out


def judge(out: Path, stages: str = "t1") -> tuple[int, dict[str, str]]:
    """The exit code of the report, and the failed checks with their values."""
    code = g.main(["--out-dir", str(out), "--stages", stages])
    summary = load(out / "summary.json")
    return code, {
        c["name"]: c["measured"] for c in summary["checks"] if not c["passed"]
    }


def is_noticed(out: Path) -> bool:
    lines = (out / "report.md").read_text().splitlines()
    noticed = lines[0] == g.NOTICE
    assert (lines[-1] == g.NOTICE) is noticed
    assert load(out / "summary.json")["gate_result"] is not noticed
    return noticed


def edit_doc(out: Path, name: str, change: Change) -> None:
    path = out / "t1" / "runs" / f"{name}.a1" / "af_xdp.json"
    doc = load(path)
    change(doc)
    path.write_text(json.dumps(doc))


def edit_record(out: Path, name: str, change: Change, index: int = -1) -> None:
    edit_doc(out, name, lambda d: change(d["runs"][index]))


def ledger(out: Path) -> list[dict[str, Any]]:
    text = (out / "t1" / "attempts.jsonl").read_text()
    return [json.loads(x) for x in text.splitlines()]


def write_ledger(out: Path, entries: list[dict[str, Any]]) -> None:
    text = "".join(json.dumps(e) + "\n" for e in entries)
    (out / "t1" / "attempts.jsonl").write_text(text)


@pytest.fixture
def stage(tmp_path: Path) -> Path:
    return write_stage(tmp_path)


def test_a_passing_stage(stage: Path) -> None:
    assert judge(stage) == (0, {})
    assert is_noticed(stage)  # the other three stages did not run
    text = (stage / "report.md").read_text()
    for line in (
        "Throughput counts both directions added, and the ports run at 10G.",
        "which send fill bytes over TCP and no HTTP/1.1 message",
        "One agent carries both sides.",
        "A concurrency level opens at 100,000 sessions a second.",
        "No scenario of the http1 module fits",
        "XDP_MODE_ZERO_COPY",
        "modules/http1 single_fetch",
        "bench/qa06 bulk",
    ):
        assert line in text
    assert g.REFERENCE_HOST == "fps-qa06"


ALL = "multiagent,images,ui,t1"


RAN_ON = {"run_id": "1234", "run_attempt": "1", "image": "ubuntu24 20261215.1"}


def write_others(out: Path, commits: dict[str, str | None] | None = None) -> None:
    """Passing files of the three other stages, each with a commit."""
    other.write_multiagent(out)
    other.write_images(out)
    other.write_ui(out)
    for name in ("multiagent", "images", "ui"):
        path = out / name / "context.json"
        context = load(path)
        context["ran_on"] = dict(RAN_ON)
        context["commit"] = (commits or {}).get(name, COMMIT[:8])
        if context["commit"] is None:
            del context["commit"]
        path.write_text(json.dumps(context))


@pytest.mark.parametrize(
    ("kwargs", "noticed"),
    [
        ({}, False),
        ({"host": "another"}, True),
        ({"vcpus": 8}, True),
        ({"hypervisor": "none"}, True),
    ],
)
def test_the_notice(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    kwargs: dict[str, Any],
    noticed: bool,
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    out = write_stage(tmp_path, **kwargs)
    write_others(out)
    assert judge(out, ALL) == (0, {})
    assert is_noticed(out) is noticed


def test_the_t1_stage_alone_is_no_gate_result(
    stage: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    write_others(stage)
    assert judge(stage) == (0, {})
    assert is_noticed(stage)


@pytest.mark.parametrize("name", ["multiagent", "images", "ui"])
@pytest.mark.parametrize("commit", [None, "unknown", "1234567"])
def test_the_stages_name_one_commit(
    stage: Path, monkeypatch: pytest.MonkeyPatch, name: str, commit: str | None
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    write_others(stage, {name: commit})
    assert judge(stage, ALL) == (0, {})
    assert is_noticed(stage)


def set_ran_on(out: Path, name: str, value: dict[str, str] | None) -> None:
    path = out / name / "context.json"
    context = load(path)
    del context["ran_on"]
    if value is not None:
        context["ran_on"] = value
    path.write_text(json.dumps(context))


def report_text(out: Path) -> str:
    return (out / "report.md").read_text(encoding="utf-8")


def test_every_stage_says_where_it_ran(
    stage: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    write_others(stage)
    set_ran_on(stage, "ui", {**RAN_ON, "run_attempt": "2"})
    assert judge(stage, ALL) == (0, {})
    assert not is_noticed(stage)
    lines = [n for n in report_text(stage).splitlines() if n.startswith("Ran on:")]
    run = "Ran on: workflow run 1234, attempt {}, runner image ubuntu24 20261215.1"
    assert lines == [
        run.format(1),
        run.format(1),
        run.format(2),
        "Ran on: host fps-qa06",
    ]


@pytest.mark.parametrize("name", ["multiagent", "images", "ui", "t1"])
def test_a_stage_without_ran_on(
    stage: Path, monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    write_others(stage)
    set_ran_on(stage, name, None)
    assert judge(stage, ALL) == (0, {})
    assert is_noticed(stage)
    assert "Ran on: not recorded" in report_text(stage)


@pytest.mark.parametrize("name", ["multiagent", "images", "ui"])
@pytest.mark.parametrize("value", [{**RAN_ON, "run_id": "99"}, {"host": "a-host"}])
def test_a_stage_from_another_run(
    stage: Path,
    monkeypatch: pytest.MonkeyPatch,
    name: str,
    value: dict[str, str],
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    write_others(stage)
    set_ran_on(stage, name, value)
    assert judge(stage, ALL) == (0, {})
    assert is_noticed(stage)


def test_published_t1_files_join_the_other_stages(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    run = write_stage(tmp_path / "run")
    t1_run.publish(run, tmp_path / "published")
    out = tmp_path / "joined"
    write_others(out)
    shutil.copytree(tmp_path / "published" / "t1", out / "t1")
    assert list((out / "t1" / "runs").rglob("*.jsonl.gz"))
    assert judge(out, ALL) == (0, {})
    assert not is_noticed(out)


def test_a_failed_check_is_a_gate_result_and_an_absent_file_is_not(
    stage: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    write_others(stage)
    edit_record(stage, "throughput-1", metric(failed=1))
    assert judge(stage, ALL)[0] == 1
    assert not is_noticed(stage)
    (stage / "images" / "boot-vhdx" / "boot-test.log").unlink()
    assert judge(stage, ALL)[0] == 1
    assert is_noticed(stage)


def test_the_small_profile_is_never_a_gate_result(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    out = write_stage(tmp_path, profile="small")
    write_others(out)
    assert judge(out, ALL) == (0, {})
    assert is_noticed(out)
    assert "no bar of tier T1 is judged" in (out / "report.md").read_text()


def test_the_small_profile_has_no_throughput_bar(tmp_path: Path) -> None:
    out = write_stage(tmp_path, profile="small")
    edit_record(out, "throughput-1", lambda r: r["metrics"].update(gbps=0.5))
    assert judge(out) == (0, {})


def test_no_stage_files(tmp_path: Path) -> None:
    assert judge(tmp_path) == (1, {"T1 tier": "absent"})
    assert is_noticed(tmp_path)


def slow(doc: dict[str, Any]) -> None:
    for r in doc["runs"]:
        r["metrics"]["gbps"] = 9.99


def metric(**kv: Any) -> Change:
    return lambda r: r["metrics"].update(kv)


def record(**kv: Any) -> Change:
    return lambda r: r.update(kv)


def dropped(r: dict[str, Any]) -> None:
    r["lane_stats"][3]["handoff_dropped"] = 7


def unreported(r: dict[str, Any]) -> None:
    del r["lane_stats"][3]["handoff_dropped"]


def refused(r: dict[str, Any]) -> None:
    r["memory_guard"] = [
        line.replace("refused 0 (", "refused 5 (") for line in r["memory_guard"]
    ]


RECORD_CASES: list[tuple[str, Change, str]] = [
    ("throughput-1", metric(failed=1), "1 failed sessions"),
    ("throughput-2", dropped, "7 frames dropped between lanes"),
    ("throughput-2", unreported, "not reported"),
    ("throughput-3", record(exit_codes={"both": -9}), "ended with -9"),
    ("throughput-3", record(error="boom"), "boom"),
    ("throughput-3", record(passed=False), "does not pass"),
    ("throughput-3", record(memory_guard=[]), "no end line"),
    ("throughput-3", record(bound=[]), "XDP mode"),
    ("throughput-3", record(workers=8), "8 workers"),
    ("throughput-3", record(lanes_panicked=1), "panicked"),
    ("session_rate-1", record(server_seconds={}), "not held"),
    (
        "session_rate-2",
        record(server_seconds={"seconds": 120, "longest": 3}),
        "3 seconds in a row",
    ),
    ("session_rate-2", record(stack_totals={"syn_dropped_backlog": 4}), "4 SYN"),
    ("session_rate-3", metric(failed_ratio=0.002), "0.200% of the sessions"),
    ("session_rate-3", metric(sessions_per_s=80_000.0), "does not pass"),
    ("session_rate-4", record(hold_seconds=120), "not 600 s"),
    ("session_rate-1", record(offered_share=0.969), "offer bound"),
    ("session_rate-1", record(offered_share=None), "is not read"),
    ("concurrency-1", record(held_low=1_997_999.0), "held_low 1,997,999"),
    ("concurrency-1", record(held_low=None), "held_low not read"),
    ("concurrency-2", metric(failed_ratio=0.002), "0.200% of the sessions"),
    ("concurrency-2", record(offered_share=0.5), "offer bound"),
    ("concurrency-2", record(offered_share=None), "offer bound"),
    ("concurrency-3", refused, "refused sessions"),
    ("concurrency-3", record(memory_bound=True), "refused sessions"),
    ("concurrency-3", record(open_rate=0, diagnostic=True), "another open rate"),
    ("concurrency-3", record(ramp=3), "ramp 3 s, not 20 s"),
]


def check_name(slot_name: str) -> str:
    row, _, number = slot_name.rpartition("-")
    return f"{t1_plan.ROW_TITLES[row]} run {number}"


@pytest.mark.parametrize(("name", "change", "reason"), RECORD_CASES)
def test_a_row_fails_for_its_record(
    stage: Path, name: str, change: Change, reason: str
) -> None:
    edit_record(stage, name, change)
    code, failed = judge(stage)
    assert code == 1
    assert list(failed) == [check_name(name)]
    assert reason in failed[check_name(name)]


DOC_CASES: list[tuple[str, Change, str]] = [
    ("throughput-1", slow, "9.99 Gbit/s, below 10"),
    (
        "throughput-1",
        lambda d: d["options"].update(agent_flags={"lanes": "8"}),
        "agent flags",
    ),
    (
        "session_rate-1",
        lambda d: d["options"].update(memory_limit="off"),
        "memory limit",
    ),
    (
        "concurrency-1",
        lambda d: d["options"].update(concurrency_open_rate=0),
        "another open rate",
    ),
    (
        "concurrency-1",
        lambda d: d.update(backend="kernel"),
        "not the AF_XDP backend",
    ),
    ("concurrency-1", lambda d: d["provenance"].update(commit=""), "another commit"),
    ("concurrency-1", lambda d: d["timing"].update(steady=10), "steady phase"),
    ("throughput-1", lambda d: d["runs"].pop(), "records of levels"),
]


@pytest.mark.parametrize(("name", "change", "reason"), DOC_CASES)
def test_a_row_fails_for_its_document(
    stage: Path, name: str, change: Change, reason: str
) -> None:
    edit_doc(stage, name, change)
    code, failed = judge(stage)
    assert code == 1
    assert reason in failed[check_name(name)]


def test_real_failed_runs_fail(stage: Path) -> None:
    """A hold run that fell, and the fixed ramp of 2,000,000."""
    fell = next(
        r for r in E810_DOC["runs"] if r.get("series") == "steady" and not r["passed"]
    )
    ramp = load(QA14 / "xr-fixed-2000000-X" / "af_xdp.json")["runs"][0]
    for name, real, level in (
        ("session_rate-1", fell, 100_000),
        ("concurrency-1", ramp, 2_000_000),
    ):

        def replace(d: dict[str, Any], real: Any = real, level: int = level) -> None:
            files = d["runs"][0]["files"]
            d["runs"] = [dict(copy.deepcopy(real), level=level, files=files)]

        edit_doc(stage, name, replace)
    code, failed = judge(stage)
    assert code == 1
    assert "SYN(s) dropped" in failed["New sessions per second run 1"]
    assert "held_low 743,017" in failed["Concurrent sessions run 1"]


@pytest.mark.parametrize(
    "path",
    [
        "af_xdp.json",
        "af_xdp/concurrency-2e+06.both.jsonl",
        "af_xdp/concurrency-2e+06.both.log",
        "af_xdp/concurrency-2e+06.plan.json",
    ],
)
def test_a_missing_file(stage: Path, path: str) -> None:
    (stage / "t1" / "runs" / "concurrency-1.a1" / path).unlink()
    code, failed = judge(stage)
    assert code == 1
    assert "Concurrent sessions run 1" in failed


def test_a_missing_steal_file(stage: Path) -> None:
    (stage / "t1" / "steal.tsv").unlink()
    code, failed = judge(stage)
    assert code == 1
    assert "was not read" in failed["Throughput run 1"]


def test_a_missing_run(stage: Path) -> None:
    write_ledger(stage, [e for e in ledger(stage) if e["slot"] != "concurrency-3"])
    code, failed = judge(stage)
    assert code == 1
    assert "no run" in failed["Concurrent sessions run 3"]
    assert "concurrency-3.a1" in failed["Every run is accounted for"]


@pytest.mark.parametrize("code_of_run", [-9, 2, 137])
def test_a_runner_that_did_not_end_well(stage: Path, code_of_run: int) -> None:
    entries = ledger(stage)
    next(e for e in entries if e["slot"] == "throughput-1")["exit_code"] = code_of_run
    write_ledger(stage, entries)
    code, failed = judge(stage)
    assert code == 1
    assert f"ended with {code_of_run}" in failed["Throughput run 1"]


@pytest.mark.parametrize(
    "key", ["ended", "agent_sha256_end", "hypervisor", "ports", "commit_end"]
)
def test_an_incomplete_context(stage: Path, key: str) -> None:
    path = stage / "t1" / "context.json"
    context = load(path)
    del context[key]
    path.write_text(json.dumps(context))
    assert judge(stage)[0] == 1


def another_attempt(out: Path, name: str, attempt: int, at: int) -> None:
    """Adds a run of a slot, in window `at`, after all the others."""
    source = out / "t1" / "runs" / f"{name}.a1"
    target = out / "t1" / "runs" / f"{name}.a{attempt}"
    for path in source.rglob("*"):
        if path.is_file():
            to = target / path.relative_to(source)
            to.parent.mkdir(parents=True, exist_ok=True)
            to.write_bytes(path.read_bytes())
    start, end = window(at)
    entry = {"slot": name, "attempt": attempt, "dir": f"{name}.a{attempt}",
             "start_us": start, "end_us": end, "exit_code": 0}  # fmt: skip
    write_ledger(out, [*ledger(out), entry])


def second_attempt(out: Path, name: str) -> None:
    another_attempt(out, name, 2, 30)


# The first slot runs from second 1 to second 21, 32,000 jiffies: 321 are above 1%.
def test_a_void_run_runs_again(stage: Path) -> None:
    write_steal(stage / "t1", {10: 321})
    second_attempt(stage, "throughput-1")
    assert judge(stage) == (0, {})
    attempts = load(stage / "summary.json")["facts"]["t1"]["attempts"]
    assert [a["void"] for a in attempts if a["slot"] == "throughput-1"] == [True, False]
    assert "VOID" in (stage / "report.md").read_text()


def test_one_percent_of_steal_is_not_void(stage: Path) -> None:
    write_steal(stage / "t1", {10: 320})
    assert judge(stage) == (0, {})


def test_a_void_run_alone_does_not_pass(stage: Path) -> None:
    write_steal(stage / "t1", {10: 321})
    code, failed = judge(stage)
    assert code == 1
    assert "void" in failed["Throughput run 1"]


def test_a_void_that_never_clears(stage: Path) -> None:
    write_steal(stage / "t1", {10: 321, 1210: 321})
    second_attempt(stage, "throughput-1")
    code, failed = judge(stage)
    assert code == 1
    assert "2 of 2 attempts" in failed["Throughput run 1"]


def test_a_run_that_was_not_void_does_not_run_again(stage: Path) -> None:
    second_attempt(stage, "throughput-1")
    code, failed = judge(stage)
    assert code == 1
    assert "was not void" in failed["Throughput run 1"]


def test_more_attempts_than_the_limit(stage: Path) -> None:
    """Three void runs and a fourth that would pass."""
    write_steal(stage / "t1", {10: 321, 1210: 321, 1250: 321})
    for attempt, at in ((2, 30), (3, 31), (4, 32)):
        another_attempt(stage, "throughput-1", attempt, at)
    code, failed = judge(stage)
    assert code == 1
    assert "4 attempts, more than 3" in failed["Throughput run 1"]


def test_a_figure(stage: Path) -> None:
    name = "HTTP/1.1 figure of Throughput recorded"
    edit_record(stage, "throughput-http-1", metric(gbps=0.1, failed_ratio=0.5))
    edit_record(stage, "throughput-http-1", record(passed=False))
    assert judge(stage) == (0, {})  # no bar
    run = stage / "t1" / "runs" / "throughput-http-1.a1" / "af_xdp"
    for plan in run.glob("*.plan.json"):
        plan.write_text(json.dumps({"mix": [{"scenario": "http1/bulk"}]}))
    code, failed = judge(stage)
    assert code == 1 and "does not run http1/single_fetch" in failed[name]


@pytest.mark.parametrize("row", ["throughput", "session_rate"])
def test_a_figure_without_a_value(stage: Path, row: str) -> None:
    edit_record(stage, f"{row}-http-1", metric(gbps=None, sessions_per_s=None), index=0)
    code, failed = judge(stage)
    assert code == 1
    assert list(failed) == [f"HTTP/1.1 figure of {t1_plan.ROW_TITLES[row]} recorded"]


def test_no_address_in_the_report(stage: Path) -> None:
    edit_record(
        stage,
        "throughput-1",
        record(error=f"connect to 192.0.2.7 from {MAC} and 2001:db8::1 failed"),
    )
    assert judge(stage)[0] == 1
    for name in ("report.md", "summary.json"):
        text = (stage / name).read_text()
        assert "192.0.2.7" not in text and MAC not in text and "2001:db8" not in text
        assert "<removed>" in text


@pytest.mark.parametrize(
    ("profile", "vcpus"),
    [
        ("gate", 8),
        ("gate", 16),
        ("small", 2),
        ("small", 8),
        ("small", 16),
        ("small", 64),
        ("small", 256),
    ],
)
def test_every_worker_of_a_closed_loop_level_has_a_session(
    profile: str, vcpus: int, tmp_path: Path
) -> None:
    common = t1_plan.common_args(profile, "c0", "s0", "/agent")
    closed = [s for s in t1_plan.slots(profile, vcpus) if s.row != "session_rate"]
    assert {s.row for s in closed} == {"throughput", "concurrency"}
    for slot in closed:
        args = qa06.parse_args([str(tmp_path), *common, *slot.args])
        # What bench/qa06 runs, with --smoke and --levels together.
        ladder = qa06.ladders(args, "af_xdp")[slot.row]
        assert ladder == slot.levels or ladder == tuple(map(float, slot.levels))
        for level in ladder:
            plan = defs.build_plan(
                defs.BENCHMARKS[slot.row], level, "af_xdp", "c0", "s0", vcpus,
                vcpus, defs.Timing(),
            )  # fmt: skip
            targets = [w["rates"][0]["concurrentSessions"] for w in plan["workers"]]
            assert len(targets) == vcpus and min(targets) > 0


def test_the_plan_of_the_gate_profile() -> None:
    plan = t1_plan.slots("gate", 16)
    bars = [(s.row, s.steady) for s in plan if s.kind == "bar"]
    assert bars == [
        *[("throughput", 10)] * 3,
        *[("session_rate", s) for s in (120, 120, 120, 600)],
        *[("concurrency", 60)] * 3,
    ]
    assert [s.row for s in plan if s.kind == "figure"] == ["throughput", "session_rate"]
    warmup = plan[0]
    assert (warmup.name, warmup.kind, warmup.levels) == ("warmup", "warmup", (16,))
    assert [s.kind for s in plan].count("warmup") == 1
    assert "warmup" not in [s.kind for s in t1_plan.slots("small", 16)]
    assert t1_run.planned_seconds(warmup) == 31
    assert sum(t1_run.planned_seconds(s) for s in plan) == 1771 + 31


@pytest.mark.parametrize("profile", t1_plan.PROFILES)
def test_bench_qa06_takes_every_run(profile: str, tmp_path: Path) -> None:
    common = t1_plan.common_args(profile, "c0", "s0", "/agent")
    for slot in t1_plan.slots(profile, 16):
        args = qa06.parse_args([str(tmp_path), *common, *slot.args])
        assert args.backends == "af_xdp" and args.max_extensions == 0
        assert args.agent_flags == {} and args.memory_limit is None
        assert args.concurrency_open_rate == 100_000
        assert args.smoke is (profile == "small")


def test_the_figures_use_the_module(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("MODULE_TREE", "SCENARIO_DIR", "module_version"):
        monkeypatch.setattr(defs, name, getattr(defs, name))
    monkeypatch.setattr(defs, "BENCHMARKS", dict(defs.BENCHMARKS))
    for row, (scenario, params) in t1_plan.HTTP_FIGURES.items():
        t1_http.substitute(row)
        plan = defs.build_plan(
            defs.BENCHMARKS[row], 4, "af_xdp", "c0", "s0", 2, 2, defs.Timing()
        )
        assert plan["mix"][0]["scenario"] == f"http1/{scenario}"
        assert plan["mix"][0]["params"] == params
        assert "http1.response" in plan["scenarios"][0]["source"]
        assert plan["modules"][0]["digest"] == defs.tree_digest(t1_http.HTTP_TREE)


@pytest.mark.parametrize(
    ("steal", "attempts"), [({}, 1), ({10: 321}, 2), ({10: 321, 50: 321, 90: 321}, 3)]
)
def test_the_driver_runs_a_void_run_again(
    tmp_path: Path, steal: dict[int, int], attempts: int
) -> None:
    write_steal(tmp_path, steal)
    ticks = iter(x for n in range(3) for x in window(n))
    calls = []

    def runner(argv: Any, log: Path, timeout: float) -> int:
        calls.append(list(argv))
        return 0

    t1_run.make_runs(
        tmp_path,
        t1_plan.slots("gate", 16)[1:2],
        ("--agent", "/agent"),
        runner=runner,
        clock=lambda: next(ticks),
        wait=lambda path, at: None,
    )
    assert len(calls) == attempts
    assert calls[0][0] == str(t1_run.QA06_SH)
    written = (tmp_path / "attempts.jsonl").read_text().splitlines()
    assert len(written) == attempts
    assert len(list((tmp_path / "runs").iterdir())) == attempts


@pytest.mark.parametrize(
    ("dirty", "committed", "reason"),
    [(" M file", 0, "dirty"), ("", 2**40, "older than the commit"), ("", 0, "")],
)
def test_the_driver_refuses(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    dirty: str,
    committed: int,
    reason: str,
) -> None:
    agent = tmp_path / "fps-agent"
    agent.write_text("#!/bin/sh\n")
    agent.chmod(0o755)
    answers = {"status": dirty, "rev-parse": COMMIT, "show": str(committed)}
    monkeypatch.setattr(t1_run, "git", lambda *a: answers[a[0]])
    if not reason:
        assert t1_run.checkout_commit(agent) == COMMIT
        return
    with pytest.raises(t1_run.CannotRun, match=reason):
        t1_run.checkout_commit(agent)


def test_a_published_copy(stage: Path, tmp_path: Path) -> None:
    run = stage / "t1" / "runs" / "concurrency-1.a1"
    edit_record(stage, "concurrency-1", record(note=f"port {MAC}"))
    (run / "modules").mkdir()
    (run / "modules" / "manifest.yaml").write_text("name: http1\n")
    dest = tmp_path / "published"
    assert t1_run.main(["publish", str(stage), str(dest)]) == 0
    published = dest / "t1" / "runs" / "concurrency-1.a1"
    assert not (published / "modules").exists()
    assert MAC not in (published / "af_xdp.json").read_text()
    log = published / "af_xdp" / "concurrency-2e+06.both.log.gz"
    assert gzip.decompress(log.read_bytes()) == b"log\n"
    assert judge(dest) == (0, {})
    assert t1_run.main(["publish", str(stage), str(dest)]) == 2


ACCOUNTED = "Every run is accounted for"


def checks_of(out: Path) -> list[tuple[str, bool]]:
    doc = load(out / "summary.json")
    return [(c["name"], c["passed"]) for c in doc["checks"]]


def test_the_report_lists_the_warm_up_run_as_discarded(stage: Path) -> None:
    edit_record(stage, "warmup", metric(gbps=10.13))
    assert judge(stage) == (0, {})
    facts = load(stage / "summary.json")["facts"]["t1"]
    assert facts["warmup"] == [
        {
            "run": "warmup",
            "measure": "10.13 Gbit/s at 16 flows",
            "exit_code": "0",
            "failed": "0",
            "dropped": "0",
            "use": "discarded",
        }
    ]
    assert "warmup" not in [r["slot"] for r in facts["runs"]]
    assert "warmup" in [a["slot"] for a in facts["attempts"]]
    text = report_text(stage)
    assert "### Warm up run, discarded" in text
    assert "| warmup | 10.13 Gbit/s at 16 flows | 0 | 0 | 0 | discarded |" in text
    assert "9.84 and 10.13 Gbit/s against 16.6 to 16.9 later" in text


def slow_and_failed(out: Path) -> None:
    edit_record(out, "warmup", metric(gbps=0.01, failed=9, failed_ratio=0.5))
    edit_record(out, "warmup", record(passed=False, error="boom", exit_codes={}))
    entries = ledger(out)
    entries[0]["exit_code"] = -9
    write_ledger(out, entries)


def no_result(out: Path) -> None:
    (out / "t1" / "runs" / "warmup.a1" / "af_xdp.json").unlink()


def not_json(out: Path) -> None:
    (out / "t1" / "runs" / "warmup.a1" / "af_xdp.json").write_text("{")


def another_shape(out: Path) -> None:
    (out / "t1" / "runs" / "warmup.a1" / "af_xdp.json").write_text('{"runs": {}}')


def void(out: Path) -> None:
    write_steal(out / "t1", {40 * 40 + 10: 321})


@pytest.mark.parametrize(
    "damage", [slow_and_failed, no_result, not_json, another_shape, void]
)
def test_the_warm_up_run_changes_no_verdict(
    stage: Path,
    monkeypatch: pytest.MonkeyPatch,
    damage: Callable[[Path], None],
) -> None:
    monkeypatch.setattr(g, "REFERENCE_HOST", "fps-qa06")
    write_others(stage)
    assert judge(stage, ALL) == (0, {})
    before = checks_of(stage)
    damage(stage)
    assert judge(stage, ALL) == (0, {})
    assert checks_of(stage) == before
    assert not is_noticed(stage)


def test_a_gate_profile_without_a_warm_up_run(stage: Path) -> None:
    write_ledger(stage, [e for e in ledger(stage) if e["slot"] != "warmup"])
    shutil.rmtree(stage / "t1" / "runs" / "warmup.a1")
    code, failed = judge(stage)
    assert code == 1
    assert list(failed) == [ACCOUNTED]
    assert "warmup ran 0 times, not once" in failed[ACCOUNTED]


def test_a_warm_up_run_that_ran_again(stage: Path) -> None:
    another_attempt(stage, "warmup", 2, 41)
    code, failed = judge(stage)
    assert code == 1
    assert "warmup ran 2 times, not once" in failed[ACCOUNTED]


@pytest.mark.parametrize(("steal", "exit_code"), [({10: 321}, 0), ({}, -9)])
def test_the_driver_runs_the_warm_up_once(
    tmp_path: Path, steal: dict[int, int], exit_code: int
) -> None:
    write_steal(tmp_path, steal)
    ticks = iter(x for n in range(2) for x in window(n))
    calls = []

    def runner(argv: Any, log: Path, timeout: float) -> int:
        calls.append(list(argv))
        return exit_code if len(calls) == 1 else 0

    t1_run.make_runs(
        tmp_path,
        t1_plan.slots("gate", 16)[:2],
        ("--agent", "/agent"),
        runner=runner,
        clock=lambda: next(ticks),
        wait=lambda path, at: None,
    )
    assert [Path(c[1]).name for c in calls] == ["warmup.a1", "throughput-1.a1"]
    assert calls[0][0] == str(t1_run.QA06_SH)
    assert calls[0][-4:] == [
        "--benchmarks", "throughput", "--levels", "throughput=16",
    ]  # fmt: skip
    first, second = [
        json.loads(x) for x in (tmp_path / "attempts.jsonl").read_text().splitlines()
    ]
    assert first["discarded"] is True and "discarded" not in second


def test_a_failed_warm_up_run_is_shown(stage: Path) -> None:
    edit_record(stage, "warmup", metric(gbps=9.84, failed=9))
    edit_record(stage, "warmup", lambda r: r["lane_stats"][3].update(handoff_dropped=7))
    entries = ledger(stage)
    entries[0]["exit_code"] = 1
    write_ledger(stage, entries)
    assert judge(stage) == (0, {})
    row = "| warmup | 9.84 Gbit/s at 16 flows | 1 | 9 | 7 | discarded |"
    assert row in report_text(stage)


@pytest.mark.parametrize(
    ("content", "row"),
    [
        (None, "no af_xdp.json | 0 | not read | not read"),
        ("{", "af_xdp.json is not readable | 0 | not read | not read"),
        (
            '{"runs": []}',
            "no record of a level in af_xdp.json | 0 | not read | not read",
        ),
        (
            '{"runs": [{"metrics": {}}]}',
            "no throughput value in af_xdp.json | 0 | not recorded | not recorded",
        ),
    ],
)
def test_a_warm_up_run_says_what_cannot_be_read(
    stage: Path, content: str | None, row: str
) -> None:
    path = stage / "t1" / "runs" / "warmup.a1" / "af_xdp.json"
    if content is None:
        path.unlink()
    else:
        path.write_text(content)
    assert judge(stage) == (0, {})
    assert f"| warmup | {row} | discarded |" in report_text(stage)


@pytest.mark.parametrize(
    ("interpreter", "profile", "refused"),
    [(False, "gate", False), (True, "gate", True), (True, "small", False)],
)
def test_the_gate_profile_measures_only_the_shipped_agent(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    interpreter: bool,
    profile: str,
    refused: bool,
) -> None:
    agent = tmp_path / "fps-agent"
    agent.write_bytes(test_qa06.elf(interpreter))
    if refused:
        with pytest.raises(t1_run.CannotRun, match="WARNING.*--target x86_64"):
            t1_run.shipped_target(agent, profile)
        return
    target = t1_run.shipped_target(agent, profile)
    assert ("WARNING" in capsys.readouterr().err) == interpreter
    assert (target == "x86_64 static musl") != interpreter


def test_the_report_names_the_agent_and_reads_a_stage_without_it(
    tmp_path: Path,
) -> None:
    out = write_stage(tmp_path)
    assert judge(out) == (0, {})
    assert "Agent:" not in (out / "report.md").read_text()
    path = out / "t1" / "context.json"
    context = load(path)
    context["agent_target"] = "x86_64 static musl"
    context["agent_allocator"] = "jemalloc 5.3.0"
    path.write_text(json.dumps(context))
    assert judge(out) == (0, {})
    line = "- Agent: x86_64 static musl, allocator jemalloc 5.3.0."
    assert line in (out / "report.md").read_text()
    summary = load(out / "summary.json")
    assert "x86_64 static musl" in json.dumps(summary)
    run = out / "t1" / "runs" / "session_rate-1.a1"
    run.mkdir(parents=True, exist_ok=True)
    host = {"agent": {"target": "unknown", "allocator": "system"}}
    (run / "af_xdp.json").write_text(json.dumps({"host": host}))
    assert t1_run.allocators(out / "t1") == "system"
