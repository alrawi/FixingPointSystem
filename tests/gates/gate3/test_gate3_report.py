# SPDX-License-Identifier: GPL-3.0-only
"""Unit tests of the Gate 3 report. They need no root and no network."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Any

import gate3_report as g
import pytest

AGENT_IDS = ("gate3-a", "gate3-b", "gate3-c")
STAGES = ("multiagent", "images", "ui")


def write(path: Path, doc: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(doc if isinstance(doc, str) else json.dumps(doc), encoding="utf-8")


def final(agent: str) -> dict[str, Any]:
    counters = []
    for metric, count in (
        ("sessions.attempted", 100),
        ("sessions.succeeded", 100),
        ("sessions.failed", 0),
        ("bytes.tx", 1000),
        ("bytes.rx", 5000),
    ):
        for side in ("client", "server"):
            counters.append(
                {
                    "metric": metric,
                    "labels": {"application": "http1", "side": side},
                    "count": count,
                }
            )
    return {"agent_id": agent, "is_final": True, "counters": counters}


def write_multiagent(out: Path) -> None:
    base = out / "multiagent"
    write(base / "context.json", {"agents": list(AGENT_IDS), "run_id": "r"})
    write(
        base / "run-report.json",
        {
            "run": {
                "state": "completed",
                "verdict": {"passed": True},
                "agents": [{"agent": a} for a in AGENT_IDS],
                "summary": {
                    "sessions_attempted": 300,
                    "sessions_succeeded": 300,
                    "sessions_failed": 0,
                    "bytes_tx": 3000,
                    "bytes_rx": 15000,
                },
            }
        },
    )
    for n, agent in enumerate(AGENT_IDS):
        write(base / "agents" / f"{agent}.final.json", final(agent))
        pcap = f"capture of {agent}"
        write(base / "captures" / f"{agent}.pcapng", pcap)
        write(base / "captures" / f"{agent}.hosts.txt", f"198.18.0.{n}\n")
        write(
            base / "captures" / f"{agent}.realism.json",
            {
                "capture": {"sha256": hashlib.sha256(pcap.encode()).hexdigest()},
                "checks": [
                    {
                        "check": "conformance",
                        "applications": [{"application": "http1", "sessions": 99}],
                    }
                ],
            },
        )


def write_images(out: Path) -> None:
    base = out / "images"
    write(base / "context.json", {"accelerator": "kvm", "sha256sum_exit": 0})
    names = [f"fps-base.{f}" for f in ("raw", "vhdx", "vhd", "ova")]
    write(base / "SHA256SUMS", "".join(f"{'0' * 64}  {n}\n" for n in names))
    write(base / "sha256sum.log", "".join(f"{n}: OK\n" for n in names))
    for fmt in g.FORMATS:
        boot = base / f"boot-{fmt}"
        write(boot / "disk.json", {"file": fmt, "backing_format": g.BACKING[fmt]})
        write(boot / "boot-test.log", "PASS boots\nRESULT: PASS (1 checks)\n")
        write(
            boot / "run" / "run-summary.json",
            {"state": "completed", "verdict": {"passed": True}},
        )
        write(
            boot / "run" / "run-metrics.json",
            {"samples": [{"key": "dns", "values": {"sessions.succeeded": 5}}]},
        )


def playwright(statuses: list[str] | None, retries: int = 0) -> dict[str, Any]:
    """A report of two tests, or the listing of them when statuses is None."""
    specs = []
    for n in range(2):
        test: dict[str, Any] = {"projectName": "chromium", "results": []}
        if statuses is not None:
            status = statuses[n]
            test["status"] = {"passed": "expected", "skipped": "skipped"}.get(
                status, "unexpected"
            )
            test["results"] = [{"status": status, "retry": 0}]
        specs.append({"title": f"test {n}", "tests": [test]})
    return {
        "config": {"projects": [{"name": "chromium", "retries": retries}]},
        "suites": [{"title": "a.spec.ts", "specs": specs}],
        "errors": [],
    }


def write_ui(out: Path, statuses: list[str] | None = None) -> None:
    write(out / "ui" / "list.json", playwright(None))
    write(out / "ui" / "report.json", playwright(statuses or ["passed", "passed"]))
    write(out / "ui" / "context.json", {"playwright_exit": 0, "commit": "abc"})


@pytest.fixture
def passing(tmp_path: Path) -> Path:
    write_multiagent(tmp_path)
    write_images(tmp_path)
    write_ui(tmp_path)
    return tmp_path


def run(out: Path, stages: tuple[str, ...] = STAGES) -> tuple[int, set[str]]:
    code = g.main(["--out-dir", str(out), "--stages", ",".join(stages)])
    if code == 2:
        return code, set()
    doc = json.loads((out / "summary.json").read_text(encoding="utf-8"))
    return code, {c["name"] for c in doc["checks"] if not c["passed"]}


def test_passing_directory(passing: Path) -> None:
    assert run(passing) == (0, set())


def test_every_report_says_not_a_gate_result(passing: Path) -> None:
    for stages in (STAGES, ("ui",), g.STAGES):
        run(passing, stages)
        for name in ("report.md", "summary.json"):
            lines = (passing / name).read_text(encoding="utf-8").splitlines()
            assert g.NOTICE in lines[0], name
            assert g.NOTICE in lines[-1], name
        doc = json.loads((passing / "summary.json").read_text(encoding="utf-8"))
        assert doc["gate_result"] is False


def test_report_names_the_accelerator_and_what_was_not_booted(passing: Path) -> None:
    run(passing)
    text = (passing / "report.md").read_text(encoding="utf-8")
    assert "Accelerator kvm." in text
    assert g.NOT_BOOTED in text


def test_report_says_what_equal_final_counters_do_not_show(passing: Path) -> None:
    run(passing)
    text = (passing / "report.md").read_text(encoding="utf-8")
    assert g.OWN_SLICES in text
    assert g.EQUAL_FINALS in text
    path = passing / "multiagent" / "agents" / "gate3-b.final.json"
    doc = json.loads(path.read_text(encoding="utf-8"))
    doc["counters"].append({"metric": "tcp.retransmits", "labels": {}, "count": 1})
    write(path, doc)
    assert run(passing) == (0, set())
    text = (passing / "report.md").read_text(encoding="utf-8")
    assert g.OWN_SLICES in text
    assert g.EQUAL_FINALS not in text


@pytest.mark.parametrize(
    ("stage", "check"),
    [
        ("multiagent", "Run on three agents"),
        ("images", "Image formats and boots"),
        ("ui", "Browser tests"),
    ],
)
def test_absent_stage(tmp_path: Path, stage: str, check: str) -> None:
    assert run(tmp_path, (stage,)) == (1, {check})


def test_t1_has_no_stage_yet(passing: Path) -> None:
    assert run(passing, ("ui", "t1")) == (1, {"T1 tier"})


def edit(path: Path, change: Any) -> None:
    doc = json.loads(path.read_text(encoding="utf-8"))
    change(doc)
    write(path, doc)


@pytest.mark.parametrize(
    ("change", "check"),
    [
        (
            lambda d: d["run"].update(state="failed"),
            "Run completed and passed",
        ),
        (
            lambda d: d["run"]["summary"].update(sessions_attempted=299),
            "Total sessions_attempted equals the agents",
        ),
        (
            lambda d: d["run"]["summary"].update(bytes_rx=15001),
            "Total bytes_rx equals the agents",
        ),
        (
            lambda d: d["run"]["summary"].pop("sessions_failed"),
            "Total sessions_failed equals the agents",
        ),
    ],
)
def test_multiagent_run_fails(passing: Path, change: Any, check: str) -> None:
    edit(passing / "multiagent" / "run-report.json", change)
    assert run(passing) == (1, {check})


def test_one_agent_without_counters(passing: Path) -> None:
    (passing / "multiagent" / "agents" / "gate3-b.final.json").unlink()
    code, failed = run(passing)
    assert code == 1
    assert "Total sessions_attempted equals the agents" in failed
    assert "Agent gate3-b attempted sessions" in failed


@pytest.mark.parametrize("sessions", [98, 101])
def test_capture_outside_the_tolerance(passing: Path, sessions: int) -> None:
    edit(
        passing / "multiagent" / "captures" / "gate3-c.realism.json",
        lambda d: d["checks"][0]["applications"][0].update(sessions=sessions),
    )
    assert run(passing) == (1, {"Capture of gate3-c"})


def test_capture_removed_or_replaced(passing: Path) -> None:
    pcap = passing / "multiagent" / "captures" / "gate3-a.pcapng"
    write(pcap, "another capture")
    assert run(passing) == (1, {"Capture of gate3-a"})
    pcap.unlink()
    assert run(passing) == (1, {"Capture of gate3-a"})


def test_agents_share_an_address(passing: Path) -> None:
    write(passing / "multiagent" / "captures" / "gate3-b.hosts.txt", "198.18.0.0\n")
    assert run(passing) == (1, {"Every agent runs the hosts of its own slices"})


def test_unlabeled_counter_is_the_total() -> None:
    finals = {
        "a": {
            "counters": [
                {"metric": "m", "count": 7},
                {"metric": "m", "labels": {"application": "x"}, "count": 7},
            ]
        }
    }
    assert g.client_counters(finals, "m") == {"a": {"": 7}}


def test_image_stage_fails(passing: Path) -> None:
    images = passing / "images"
    write(
        images / "boot-vhd" / "boot-test.log",
        "FAIL boots\nRESULT: FAIL (1 of 1 checks failed)\n",
    )
    write(images / "boot-raw" / "disk.json", {"backing_format": "qcow2"})
    (images / "boot-ova" / "run" / "run-summary.json").unlink()
    (images / "boot-vhdx" / "boot-test.log").unlink()
    assert run(passing) == (
        1,
        {"Boot vhd", "Boot raw", "Unattended run ova", "Boot vhdx"},
    )


def test_checksum_fails(passing: Path) -> None:
    write(passing / "images" / "sha256sum.log", "fps-base.raw: FAILED\n")
    assert run(passing) == (1, {"SHA256SUMS verifies"})


@pytest.mark.parametrize(
    ("status", "check"),
    [
        ("failed", "Every listed test ran and passed"),
        ("skipped", "No test skipped"),
    ],
)
def test_ui_stage_fails(passing: Path, status: str, check: str) -> None:
    write_ui(passing, ["passed", status])
    code, failed = run(passing)
    assert code == 1
    assert check in failed


def test_ui_test_that_did_not_run(passing: Path) -> None:
    edit(
        passing / "ui" / "report.json",
        lambda d: d["suites"][0]["specs"].pop(),
    )
    assert run(passing) == (1, {"Every listed test ran and passed"})


def test_ui_retries(passing: Path) -> None:
    edit(
        passing / "ui" / "report.json",
        lambda d: d["config"]["projects"][0].update(retries=2),
    )
    assert run(passing) == (1, {"Chromium without retries"})


def test_unreadable_file_cannot_run(passing: Path) -> None:
    write(passing / "ui" / "report.json", "{")
    assert run(passing) == (2, set())


def test_unexpected_shape_cannot_run(passing: Path) -> None:
    write(passing / "multiagent" / "run-report.json", {"run": {"summary": [1]}})
    assert run(passing) == (2, set())


def test_unknown_stage(passing: Path) -> None:
    with pytest.raises(SystemExit) as e:
        g.main(["--out-dir", str(passing), "--stages", "mix"])
    assert e.value.code == 2
