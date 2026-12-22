# SPDX-License-Identifier: GPL-3.0-only
"""Unit tests of the Gate 3 report. They need no root and no network."""

from __future__ import annotations

import hashlib
import json
import random
import re
import shutil
import struct
import subprocess
from pathlib import Path
from typing import Any

import gate3_report as g
import pytest
import syn_starts

AGENT_IDS = ("gate3-a", "gate3-b", "gate3-c")
STAGES = ("multiagent", "images", "ui")
FIXTURES = Path(__file__).resolve().parent / "fixtures"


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
    # A counter that no total sums, and that differs from agent to agent.
    counters.append({"metric": "tcp.segments", "count": AGENT_IDS.index(agent)})
    return {
        "agent_id": agent,
        "plan_id": f"r/{agent}",
        "is_final": True,
        "counters": counters,
    }


def independent_starts(seed: int, n: int = 395) -> list[float]:
    """Offsets of a Poisson stream at 16 connections a second."""
    draws = random.Random(seed)
    out = [0.0]
    for _ in range(n - 1):
        out.append(round(out[-1] + draws.expovariate(16.0), 6))
    return out


def write_starts(out: Path, agent: str, starts: list[float]) -> None:
    captures = out / "multiagent" / "captures"
    digest = hashlib.sha256((captures / f"{agent}.pcapng").read_bytes()).hexdigest()
    write(
        captures / f"{agent}.starts.json",
        {"capture_sha256": digest, "starts_s": starts},
    )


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
        write_starts(out, agent, independent_starts(n))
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


STEP_AB = "Agents gate3-a and gate3-b are not in step"
STEP_AC = "Agents gate3-a and gate3-c are not in step"
STEP_BC = "Agents gate3-b and gate3-c are not in step"
STEPS = {STEP_AB, STEP_AC, STEP_BC}
EQUAL = "No two agents sent the same final counters"


def measured(out: Path, name: str) -> str:
    doc = json.loads((out / "summary.json").read_text(encoding="utf-8"))
    return str(next(c["measured"] for c in doc["checks"] if c["name"] == name))


def recorded_starts(run_id: str) -> dict[str, list[float]]:
    text = (FIXTURES / f"starts-{run_id}.json").read_text(encoding="utf-8")
    starts: dict[str, list[float]] = json.loads(text)["starts_s"]
    return starts


def test_the_report_says_that_the_rule_holds_for_equal_shares(passing: Path) -> None:
    run(passing)
    text = (passing / "report.md").read_text(encoding="utf-8")
    assert g.OWN_SLICES in text
    assert "holds for equal shares" in text
    assert "do not tell the sum of three agents" not in text


def test_the_starts_of_the_run_of_bug_875_fail(passing: Path) -> None:
    for agent, starts in recorded_starts("51045238544").items():
        write_starts(passing, agent, starts)
    assert run(passing) == (1, STEPS)
    assert measured(passing, STEP_AB) == (
        "median distance 9.3 ms of 395 starts, mean gap 61.3 ms, ratio 0.15"
    )
    assert measured(passing, STEP_AC).endswith("ratio 0.05")


def test_the_starts_of_a_run_with_streams_of_their_own_pass(passing: Path) -> None:
    for agent, starts in recorded_starts("51109132155").items():
        write_starts(passing, agent, starts)
    assert run(passing) == (0, set())
    assert measured(passing, STEP_AB) == (
        "median distance 617.6 ms of 395 starts, mean gap 61.2 ms, ratio 10.09"
    )


def test_the_starts_of_one_agent_over_another_fail(passing: Path) -> None:
    write_starts(passing, "gate3-b", independent_starts(0))
    assert run(passing) == (1, {STEP_AB})


@pytest.mark.parametrize(("shift", "failed"), [(0.999, {STEP_AB}), (1.0, set())])
def test_the_bar_is_one_mean_gap(passing: Path, shift: float, failed: set[str]) -> None:
    # A mean gap of 0.125 s. b is `shift` gaps late at every start but the first.
    first = [n * 0.125 for n in range(200)]
    write_starts(passing, "gate3-a", first)
    write_starts(passing, "gate3-b", [0.0] + [t + shift * 0.125 for t in first[1:]])
    assert run(passing) == (1 if failed else 0, failed)


@pytest.mark.parametrize(
    ("content", "reason"),
    [
        (None, "no start times"),
        ("", "cannot be read"),
        ("[]", "cannot be read"),
        ({"starts_s": []}, "cannot be read"),
        ({"starts_s": independent_starts(1, 99)}, "99 connection starts, fewer"),
        ({"starts_s": []}, "0 connection starts, fewer"),
        ({"starts_s": [5.0 + t for t in independent_starts(1)]}, "not offsets"),
        ({"starts_s": independent_starts(1)[::-1]}, "not offsets"),
        ({"starts_s": ["0"] * 200}, "not offsets"),
        ({"capture_sha256": "0" * 64}, "another capture"),
    ],
)
def test_a_start_file_that_proves_nothing(
    passing: Path, content: Any, reason: str
) -> None:
    path = passing / "multiagent" / "captures" / "gate3-b.starts.json"
    if content is None:
        path.unlink()
    elif isinstance(content, str):
        write(path, content)
    else:
        doc = json.loads(path.read_text(encoding="utf-8"))
        if content == {"starts_s": []} and reason == "cannot be read":
            del doc["capture_sha256"]
        write(path, {**doc, **content} if "capture_sha256" in doc else content)
    assert run(passing) == (1, {STEP_AB, STEP_BC})
    assert reason in measured(passing, STEP_AB)


def test_equal_final_counters_fail(passing: Path) -> None:
    agents = passing / "multiagent" / "agents"
    doc = json.loads((agents / "gate3-a.final.json").read_text(encoding="utf-8"))
    edit(
        agents / "gate3-b.final.json",
        lambda d: d.update(counters=doc["counters"][::-1]),
    )
    assert run(passing) == (1, {EQUAL})
    assert measured(passing, EQUAL) == "the same counters: gate3-a and gate3-b"


@pytest.mark.parametrize(
    "change",
    [
        lambda d: d.update(counters=[]),
        lambda d: d.update(plan_id="another-run/gate3-c"),
        lambda d: d.update(is_final=False),
    ],
)
def test_final_counters_that_prove_nothing(passing: Path, change: Any) -> None:
    edit(passing / "multiagent" / "agents" / "gate3-c.final.json", change)
    code, failed = run(passing)
    assert code == 1
    assert EQUAL in failed
    assert "gate3-c" in measured(passing, EQUAL)


def test_the_start_times_are_offsets_of_one_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    pcap, out = tmp_path / "a.pcapng", tmp_path / "a.starts.json"
    pcap.write_bytes(b"capture")
    lines = ["1798000000.000002000\n", "1798000000.000001000\n", "1798000001.5\n"]
    monkeypatch.setattr("sys.stdin", lines)
    assert syn_starts.main([str(pcap), str(out)]) == 0
    assert json.loads(out.read_text(encoding="utf-8")) == {
        "capture_sha256": hashlib.sha256(b"capture").hexdigest(),
        "starts_s": [0.0, 1e-06, 1.499999],
    }
    out.unlink()
    monkeypatch.setattr("sys.stdin", ["not a time\n"])
    assert syn_starts.main([str(pcap), str(out)]) == 1
    assert syn_starts.main([str(tmp_path / "absent"), str(out)]) == 1
    assert not out.exists()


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
    failed = {"Capture of gate3-a", STEP_AB, STEP_AC}
    assert run(passing) == (1, failed)
    pcap.unlink()
    assert run(passing) == (1, failed)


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


def syn_filter() -> str:
    """The tshark filter of the connection starts in multiagent.sh."""
    script = Path(__file__).resolve().parent / "multiagent.sh"
    found = re.findall(r"-Y '(tcp\.flags\.syn[^']*)'", script.read_text("utf-8"))
    assert len(found) == 1
    return str(found[0])


def test_the_filter_of_the_starts_is_the_documented_one() -> None:
    assert syn_filter().endswith("&& !tcp.analysis.retransmission")
    assert f"'{syn_filter()}'" in (syn_starts.__doc__ or "")


@pytest.mark.skipif(shutil.which("tshark") is None, reason="needs tshark")
def test_a_request_that_was_sent_again_is_not_a_start(tmp_path: Path) -> None:
    def syn(port: int, number: int) -> bytes:
        ip = struct.pack(
            "!BBHHHBBH4s4s", 0x45, 0, 40, 0, 0, 64, 6, 0,
            bytes([198, 18, 0, 1]), bytes([198, 19, 0, 1]),
        )  # fmt: skip
        tcp = struct.pack("!HHIIBBHHH", port, 80, number, 0, 0x50, 2, 65535, 0, 0)
        return bytes(12) + b"\x08\x00" + ip + tcp

    data = struct.pack("<IHHiIII", 0xA1B2C3D4, 2, 4, 0, 0, 65535, 1)
    # A request, the same again, another connection, and the first port reused.
    for second, port, number in (
        (0, 1000, 5),
        (1, 1000, 5),
        (2, 1001, 7),
        (3, 1000, 900_000),
    ):
        frame = syn(port, number)
        data += struct.pack("<IIII", 100 + second, 0, len(frame), len(frame)) + frame
    pcap = tmp_path / "syn.pcap"
    pcap.write_bytes(data)
    done = subprocess.run(
        ["tshark", "-r", str(pcap), "-Y", syn_filter(), "-T", "fields",
         "-e", "frame.time_epoch"],
        capture_output=True, text=True, check=True,
    )  # fmt: skip
    assert syn_starts.offsets(done.stdout.splitlines()) == [0.0, 2.0, 3.0]
