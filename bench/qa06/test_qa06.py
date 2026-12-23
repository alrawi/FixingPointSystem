# SPDX-License-Identifier: GPL-3.0-only
"""Unit and component tests of the QA-06 runner. They run no benchmark."""

from __future__ import annotations

import gzip
import hashlib
import json
import os
import shutil
import stat
import sys
import time
from itertools import pairwise
from pathlib import Path
from typing import Any

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent))

import compare
import publish
import qa06
import qa06_defs as defs
import qa06_host as host
import qa06_net as net
import qa06_parse as parse
import qa06_refine as refine
import qa06_report as report

EXAMPLE_PLAN = defs.ROOT / "contracts" / "examples" / "plans" / "http_dns_smoke.json"

LOG = """\
fps-agent: warning: no --module-trust-store: the signatures of 1 module(s) are not required and not checked
fps-agent: backend af_xdp bound port client0 interface eth1 attach native queues zerocopy,zerocopy xdp_driver_mode XDP_MODE_ZERO_COPY
fps-agent: backend af_xdp bound port server0 interface eth2 attach generic queues copy,copy xdp_driver_mode XDP_MODE_GENERIC
fps-agent: client sessions attempted 200 succeeded 199 failed 1
fps-agent: server sessions attempted 199 succeeded 199 failed 0
fps-agent: datapath lane 0 tcp frames 3316 udp datagrams sent 0 delivered 0 accepted 0
fps-agent: datapath lane 1 tcp frames 12 udp datagrams sent 0 delivered 0 accepted 0 panicked
fps-agent: verdict pass
"""


def snap(seq: int, t: int, phase: str, ok: float, tx: float, rx: float, conc: float = 0.0,
         final: bool = False) -> str:  # fmt: skip
    counters = [
        {
            "metric": "sessions.attempted",
            "labels": {"side": "client", "scenario": "x"},
            "count": str(int(ok)),
        },
        {
            "metric": "sessions.succeeded",
            "labels": {"side": "client", "scenario": "x"},
            "count": str(int(ok)),
        },
        {
            "metric": "sessions.failed",
            "labels": {"side": "client", "reason": "a"},
            "count": "0",
        },
        {"metric": "bytes.tx", "labels": {"side": "client"}, "count": str(int(tx))},
        {"metric": "bytes.rx", "labels": {"side": "client"}, "count": str(int(rx))},
        {
            "metric": "sessions.succeeded",
            "labels": {"side": "server"},
            "count": str(int(ok)),
        },
        {"metric": "sessions.concurrent", "labels": {"side": "client"}, "gauge": conc},
    ]
    return json.dumps(
        {
            "sequence": str(seq),
            "time": f"2026-11-28T10:00:{t:02d}.123456789Z",
            "phase": phase,
            "isFinal": final,
            "counters": counters,
        }
    )


def run_text() -> str:
    lines = [
        snap(1, 1, "ramp_up", 100, 1e9, 1e9, 50),
        snap(2, 2, "steady", 1100, 2e9, 2e9, 100),
        snap(3, 3, "steady", 2100, 3e9, 3e9, 100),
        snap(4, 4, "steady", 3100, 4e9, 4e9, 120),
        snap(5, 5, "drain", 3200, 4.1e9, 4.1e9, 10, final=True),
    ]
    return "\n".join(lines) + "\n"


# ---- definitions and plans -------------------------------------------------


def test_tree_digest_matches_the_example_plan() -> None:
    plan = json.loads(EXAMPLE_PLAN.read_text(encoding="utf-8"))
    digest = next(m["digest"] for m in plan["modules"] if m["name"] == "http1")
    assert defs.tree_digest(defs.MODULE_TREE) == digest


def test_every_benchmark_has_a_scenario_and_a_target() -> None:
    for name, bench in defs.BENCHMARKS.items():
        assert bench.id == name
        assert defs.scenario_text(bench.scenario).startswith(
            f"scenario: {bench.scenario}"
        )
        assert name in defs.T1_TARGETS and name in report.MEASURES
        assert bench.levels and bench.smoke_levels


def test_t1_numbers_are_the_documented_ones() -> None:
    spec = (defs.ROOT / "docs" / "spec" / "specification.md").read_text(
        encoding="utf-8"
    )
    assert (
        "| T1 | AF\\_XDP | KVM or cloud VM, 16 vCPU | 10 Gbps | 100,000 | 2,000,000 |"
        in spec
    )
    assert defs.T1_TARGETS["throughput"]["value"] == 10.0
    assert defs.T1_TARGETS["session_rate"]["value"] == 100_000
    assert defs.T1_TARGETS["concurrency"]["value"] == 2_000_000
    s2 = (defs.ROOT / "spikes" / "s2-tls" / "RESULTS.md").read_text(encoding="utf-8")
    assert "| T1 | 16 vCPU | 30,000 hs/s | 19,000 hs/s |" in s2
    assert defs.T1_TARGETS["tls"]["value"] == 19_000


@pytest.mark.parametrize(
    "backend,expected", [("kernel", "BACKEND_KERNEL"), ("af_xdp", "BACKEND_AF_XDP")]
)
def test_plan_forces_the_backend_and_the_ports(backend: str, expected: str) -> None:
    plan = defs.build_plan(
        defs.BENCHMARKS["session_rate"],
        8000,
        backend,
        "eth1",
        "eth2",
        8,
        8,
        defs.Timing(),
    )
    assert plan["backend"] == expected
    assert [p["interfaceName"] for p in plan["ports"]] == ["eth1", "eth2"]
    assert len(plan["workers"]) == 8
    total = sum(w["rates"][0]["sessionsPerSecond"] for w in plan["workers"])
    assert total == pytest.approx(8000)
    ids = [w.get("workerId", 0) for w in plan["workers"]]
    assert ids == list(range(8))
    assert plan["workers"][3]["core"] == 3
    servers = [h for w in plan["workers"] for h in w["hosts"] if h["pool"] == "servers"]
    assert [h["offset"] for h in servers] == list(range(8))
    assert plan["load"]["phases"][1]["name"] == "steady"


def test_closed_loop_levels_split_exactly() -> None:
    plan = defs.build_plan(
        defs.BENCHMARKS["concurrency"], 100_003, "kernel", "a", "b", 8, 8, defs.Timing()
    )
    counts = [w["rates"][0]["concurrentSessions"] for w in plan["workers"]]
    assert sum(counts) == 100_003 and max(counts) - min(counts) <= 1
    assert plan["load"]["objective"] == "LOAD_OBJECTIVE_CONCURRENT_SESSIONS"
    assert plan["mix"][0]["params"]["hold_ms"] == 13_000


def test_plan_client_hosts_cover_every_worker_without_overlap() -> None:
    plan = defs.build_plan(
        defs.BENCHMARKS["tls"],
        100,
        "af_xdp",
        "a",
        "b",
        5,
        4,
        defs.Timing(),
        client_hosts=11,
    )
    ranges = [h for w in plan["workers"] for h in w["hosts"] if h["pool"] == "clients"]
    assert sum(r["count"] for r in ranges) == 11
    assert [r["offset"] for r in ranges] == [0, 3, 5, 7, 9]
    assert plan["workers"][4]["core"] == 0  # more workers than vCPUs wrap around


def test_plan_rejects_bad_input() -> None:
    bench = defs.BENCHMARKS["tls"]
    with pytest.raises(ValueError):
        defs.build_plan(bench, 1, "dpdk", "a", "b", 1, 1, defs.Timing())
    with pytest.raises(ValueError):
        defs.build_plan(bench, 1, "kernel", "a", "b", 0, 1, defs.Timing())


def test_parse_levels() -> None:
    assert defs.parse_levels("1, 2.5,3") == (1.0, 2.5, 3.0)
    with pytest.raises(ValueError):
        defs.parse_levels("1,0")
    with pytest.raises(ValueError):
        defs.parse_levels("")


# ---- agent output ----------------------------------------------------------


def test_parse_log_reads_bound_modes_lanes_and_totals() -> None:
    log = parse.parse_log(LOG)
    assert log.xdp_modes() == {
        "client0": "XDP_MODE_ZERO_COPY",
        "server0": "XDP_MODE_GENERIC",
    }
    assert log.bound[0]["zero_copy_queues"] == 2 and log.bound[1]["attach"] == "generic"
    assert log.lanes == 2 and log.lanes_panicked == 1
    assert log.totals["client"] == {"attempted": 200, "succeeded": 199, "failed": 1}
    assert log.verdict == "pass" and len(log.warnings) == 1


def test_snapshot_window_and_rates() -> None:
    snaps = parse.parse_snapshots(run_text())
    assert [s.phase for s in snaps][-1] == "drain" and snaps[-1].final
    window = parse.steady_window(snaps)
    assert window is not None
    assert window[1].time - window[0].time == pytest.approx(2.0)
    m = parse.level_metrics(snaps)
    assert m["sessions_per_s"] == pytest.approx(1000.0)
    assert m["gbps"] == pytest.approx(
        (1e9 + 1e9) * 8 / 1e9
    )  # 2 GB/s over both directions
    assert m["peak_concurrent"] == 120
    assert m["failed_ratio"] == 0.0 and m["steady_seconds"] == pytest.approx(2.0)


def test_rates_cover_the_steady_phase_only() -> None:
    # A slow ramp (100 sessions in its last second) and a drain must not lower the
    # steady rate of 1,000 per second.
    lines = [
        snap(1, 1, "ramp_up", 10, 0, 0),
        snap(2, 2, "ramp_up", 110, 0, 0),
        snap(3, 3, "steady", 1110, 0, 0),
        snap(4, 4, "steady", 2110, 0, 0),
        snap(5, 5, "steady", 3110, 0, 0),
        snap(6, 6, "drain", 3200, 0, 0),
        snap(7, 7, "drain", 3201, 0, 0, final=True),
    ]
    snaps = parse.parse_snapshots("\n".join(lines) + "\n")
    m = parse.level_metrics(snaps)
    assert m["sessions_per_s"] == pytest.approx(1000.0)
    assert m["steady_seconds"] == pytest.approx(2.0)
    run = make_run("session_rate", 1000, "kernel", m["sessions_per_s"] or 0)
    assert run["passed"] is True
    # The mean over the whole load would have said 3201 / 6 = 533 per second.


def test_one_steady_snapshot_is_not_a_window() -> None:
    snaps = parse.parse_snapshots(
        snap(1, 1, "ramp_up", 1, 1, 1) + "\n" + snap(2, 2, "steady", 5, 1, 1) + "\n"
    )
    assert parse.steady_window(snaps) is None


def test_failed_reasons_and_lane_stats() -> None:
    doc = json.loads(snap(1, 1, "steady", 10, 1, 1))
    doc["counters"] += [
        {
            "metric": "sessions.failed",
            "labels": {"side": "client", "reason": "connect_timeout"},
            "count": "7",
        },
        {
            "metric": "sessions.failed",
            "labels": {"side": "client", "reason": "aborted"},
            "count": "0",
        },
    ]
    snaps = parse.parse_snapshots(json.dumps(doc) + "\n")
    assert parse.failed_reasons(snaps) == {"connect_timeout": 7}
    log = parse.parse_log(
        LOG
        + "fps-agent: datapath lane 2 tcp frames 9 udp datagrams sent 1 delivered 2 accepted 3 other_dropped 44\n"
    )
    assert log.lane_stats[0] == {
        "lane": 0, "panicked": False, "tcp_frames": 3316, "udp_datagrams_sent": 0, "delivered": 0, "accepted": 0,
    }  # fmt: skip
    assert log.lane_stats[1]["panicked"] is True
    assert (
        log.lane_stats[2]["other_dropped"] == 44
        and log.lane_stats[2]["tcp_frames"] == 9
    )


def test_summary_says_plainly_when_a_level_failed_by_connect_timeout() -> None:
    bad = make_run("session_rate", 25000, "af_xdp", 1500, ratio=0.94)
    bad["failed_reasons"] = {"connect_timeout": 94}
    bad["metrics"]["attempted"] = 100
    bad["lane_stats"] = [{"lane": 0, "panicked": False, "tcp_frames": 5}]
    docs = {"af_xdp": report.result_document("af_xdp", fake_host(), [bad], "t", "t")}
    summ = report.summary(docs)
    assert summ["connect_timeouts"]["af_xdp"][0]["connect_timeout"] == 94
    text = report.render_markdown(docs, summ)
    assert "failed by connect_timeout**: 94 of 100 sessions (94.0%)" in text
    assert (
        "lane 0: tcp_frames 5" in text
        and "prints no handoff or kernel_rx counters" in text
    )


def test_snapshot_without_steady_phase_has_no_rates() -> None:
    snaps = parse.parse_snapshots(snap(1, 1, "ramp_up", 1, 1, 1) + "\n")
    assert parse.steady_window(snaps) is None
    assert parse.level_metrics(snaps)["sessions_per_s"] is None


def test_epoch_accepts_nanoseconds_and_zulu() -> None:
    a = parse.parse_snapshots(snap(1, 1, "x", 0, 0, 0))[0].time
    b = parse.parse_snapshots(snap(2, 2, "x", 0, 0, 0))[0].time
    assert b - a == pytest.approx(1.0)


# ---- host facts ------------------------------------------------------------

ETHTOOL_I = (
    "driver: virtio_net\nversion: 1.0.0\nfirmware-version: \nbus-info: 0000:00:05.0\n"
)
ETHTOOL_L = """Channel parameters for eth1:
Pre-set maximums:
RX:		n/a
TX:		n/a
Other:		n/a
Combined:	16
Current hardware settings:
RX:		n/a
TX:		n/a
Other:		n/a
Combined:	8
"""
ETHTOOL_K = """Features for eth1:
rx-checksumming: off [fixed]
tx-checksumming: off
scatter-gather: on
tcp-segmentation-offload: off
\ttx-tcp-segmentation: off
generic-receive-offload: on
unrelated: on
"""


def test_ethtool_parsers() -> None:
    assert host.parse_ethtool_i(ETHTOOL_I)["driver"] == "virtio_net"
    ch = host.parse_ethtool_l(ETHTOOL_L)
    assert (
        ch["max"]["combined"] == 16
        and ch["current"]["combined"] == 8
        and ch["current"]["rx"] is None
    )
    k = host.parse_ethtool_k(ETHTOOL_K)
    assert k["tx-checksumming"] is False and k["scatter-gather"] is True
    assert k["tx-tcp-segmentation"] is False and "unrelated" not in k


def test_ip_link_parser_sees_an_xdp_program() -> None:
    plain = json.dumps(
        [
            {
                "mtu": 1500,
                "operstate": "UP",
                "flags": ["UP"],
                "address": "52:54:00:aa:bb:cc",
            }
        ]
    )
    assert host.parse_ip_link(plain)["xdp_attached"] is False
    xdp = json.dumps([{"mtu": 1500, "xdp": {"mode": "driver", "prog": {"id": 7}}}])
    got = host.parse_ip_link(xdp)
    assert (
        got["xdp_attached"] is True
        and got["xdp_mode"] == "driver"
        and got["xdp_prog_id"] == 7
    )
    assert host.parse_ip_link("not json") == {}


def test_cpu_usage_reports_steal() -> None:
    a = host.parse_cpu_line("cpu  100 0 100 700 0 0 50 50")
    b = host.parse_cpu_line("cpu  200 0 200 800 0 0 100 100")
    u = host.cpu_usage(a, b)
    assert u["busy_pct"] == pytest.approx(100 * 300 / 400, abs=0.1)
    assert u["steal_pct"] == pytest.approx(12.5)
    assert host.cpu_usage(a, a)["busy_pct"] == 0.0


# ---- reports ---------------------------------------------------------------


def make_run(
    bench: str,
    level: float,
    backend: str,
    value: float,
    ratio: float = 0.0,
    code: int = 0,
) -> dict[str, Any]:
    key = report.MEASURES[bench][0]
    metrics: dict[str, Any] = {
        "failed_ratio": ratio,
        key: value,
        "sessions_per_s": value,
    }
    run: dict[str, Any] = {
        "bench": bench, "backend": backend, "level": level, "metrics": metrics,
        "exit_code": code, "loadavg_after": [0.5, 0.4, 0.3], "cpu": {"busy_pct": 50.0, "steal_pct": 1.0},
    }  # fmt: skip
    if bench == "concurrency":
        # The server side holds what the client reached, and the client kept its ramp.
        run.update(held_low=value, offered_share=1.0)
    run["passed"] = report.level_passed(bench, level, run)
    return run


def steady_run(
    backend: str, level: float, value: float, ratio: float = 0.0, attempt: int = 1
) -> dict[str, Any]:
    """A 120 s run of the session rate benchmark."""
    run = make_run("session_rate", level, backend, value, ratio)
    run.update(series="steady", steady_attempt=attempt)
    run["metrics"]["steady_seconds"] = 120.0
    return run


def fake_host() -> dict[str, Any]:
    port = {
        "interface": "eth1", "mtu": 1500, "driver": {"driver": "virtio_net"},
        "channels": {"current": {"combined": 8}, "max": {"combined": 16}},
    }  # fmt: skip
    return {
        "cpu": "Intel(R) Core(TM) Ultra 9 285HX", "vcpus": 8, "kernel": "7.0.0-43", "memory_gib": 16.0,
        "hostname": "fps-qa06", "ports": {"client": port, "server": dict(port, interface="eth2")}, "sysctl": {},
    }  # fmt: skip


def test_level_passed_rules() -> None:
    assert make_run("session_rate", 1000, "kernel", 920)["passed"] is True
    assert make_run("session_rate", 1000, "kernel", 850)["passed"] is False  # below 90%
    assert make_run("session_rate", 1000, "kernel", 1000, ratio=0.01)["passed"] is False
    assert make_run("session_rate", 1000, "kernel", 1000, code=2)["passed"] is False
    assert make_run("throughput", 16, "kernel", 3.0)["passed"] is True


def test_best_levels_separates_sustained_from_peak() -> None:
    runs = [
        make_run("session_rate", 1000, "kernel", 990),
        make_run("session_rate", 2000, "kernel", 1500, ratio=0.2),
        make_run("tls", 100, "kernel", 99),
    ]
    best = report.best_levels("session_rate", runs)
    assert best["sustained"] == 990 and best["sustained_level"] == 1000
    assert best["peak"] == 1500 and best["peak_level"] == 2000


def test_result_document_is_readable_by_compare(tmp_path: Path) -> None:
    runs = [
        make_run("session_rate", 1000, "kernel", 990),
        make_run("throughput", 16, "kernel", 3.5),
    ]
    doc = report.result_document(
        "kernel", fake_host(), runs, "2026-11-28T00:00:00Z", "test"
    )
    path = tmp_path / "kernel.json"
    path.write_text(json.dumps(doc), encoding="utf-8")
    parsed = compare.load(path)
    assert parsed.suite == report.SUITE
    assert parsed.metrics["session_rate.sustained"].value == 990
    assert parsed.host["vcpus"] == 8
    # AF_XDP as the result against the kernel document as the baseline.
    better = report.result_document(
        "af_xdp",
        fake_host(),
        [
            make_run("session_rate", 1000, "af_xdp", 1000),
            make_run("throughput", 16, "af_xdp", 4.0),
        ],
        "t",
        "t",
    )
    other = tmp_path / "af_xdp.json"
    other.write_text(json.dumps(better), encoding="utf-8")
    assert compare.main([str(other), str(path)]) == 0


def test_verdict_thresholds() -> None:
    assert report.verdict(100, 120) == "ahead"
    assert report.verdict(100, 95) == "within 10%"
    assert report.verdict(100, 80) == "BEHIND"
    assert report.verdict(0, 0) == "n/a"


def test_summary_table_quotes_t1_and_says_it_is_16_vcpu() -> None:
    kernel_runs = [
        make_run("throughput", 16, "kernel", 2.0),
        make_run("session_rate", 25000, "kernel", 24800),
        make_run("session_rate", 30000, "kernel", 12000),
        steady_run("kernel", 25000, 24800),
    ]
    afxdp_runs = [
        make_run("throughput", 16, "af_xdp", 5.0),
        make_run("session_rate", 25000, "af_xdp", 24900),
        make_run("session_rate", 30000, "af_xdp", 12000),
        steady_run("af_xdp", 25000, 24900),
    ]
    docs = {
        "kernel": report.result_document("kernel", fake_host(), kernel_runs, "t", "t"),
        "af_xdp": report.result_document(
            "af_xdp", fake_host(), afxdp_runs, "t", "t",
            {"bound_modes": [{"port": "client0", "interface": "eth1", "attach": "native", "queues": 8,
                              "zero_copy_queues": 0, "xdp_driver_mode": "XDP_MODE_NATIVE"}]},
        ),
    }  # fmt: skip
    summ = report.summary(docs)
    rows = {r["benchmark"]: r for r in summ["rows"]}
    assert (
        rows["throughput"]["verdict"] == "ahead"
        and rows["throughput"]["af_xdp_over_kernel"] == 2.5
    )
    assert rows["throughput"]["af_xdp_pct_of_t1"] == pytest.approx(50.0)
    assert (
        rows["session_rate"]["t1_target"] == 100_000
        and rows["session_rate"]["verdict"] == "within 10%"
    )
    text = report.render_markdown(docs, summ)
    assert "Measured on 8 vCPU. Tier T1 is defined for 16 vCPU" in text
    assert "xdp_driver_mode XDP_MODE_NATIVE" in text and "steal 1.0%" in text
    assert (
        "| throughput | Gbit/s | 2.00 | 5.00 | 2.50 (ahead) | 10.00 | 20.0% | 50.0% |"
        in text
    )


def test_summary_with_one_backend_still_renders() -> None:
    docs = {
        "kernel": report.result_document(
            "kernel", fake_host(), [make_run("tls", 10, "kernel", 10)], "t", "t"
        )
    }
    text = report.render_markdown(docs, report.summary(docs))
    assert "not run" in text


# ---- network layout --------------------------------------------------------


class FakeHost:
    """Stands in for `net.sh`: a table of sysctls and a record of the commands."""

    def __init__(self, neigh: int = 1024, fail_write: bool = False) -> None:
        self.sysctl = {f"net.ipv4.neigh.default.{k}": neigh for k in net.NEIGH_KEYS}
        self.fail_write = fail_write
        self.commands: list[list[str]] = []

    def __call__(self, argv: list[str], check: bool = True) -> str:
        self.commands.append(argv)
        if argv[:2] == ["sysctl", "-n"]:
            return f"{self.sysctl[argv[2]]}\n"
        if argv[:2] == ["sysctl", "-w"]:
            if self.fail_write:
                raise net.NetError("sysctl: permission denied")
            key, _, value = argv[2].partition("=")
            self.sysctl[key] = int(value)
        return ""


def make_layout(up: bool = True) -> net.Layout:
    layout = net.Layout(
        "eth1", "eth2", "16.0.0.0/20", "48.0.0.0/24", use_namespaces=True
    )
    layout.saved = {
        i: {"up": up, "mtu": 1500, "addresses": []} for i in ("eth1", "eth2")
    }
    layout.active = True
    return layout


def test_neighbor_limits_are_raised_recorded_and_restored(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    fake = FakeHost(neigh=1024)
    monkeypatch.setattr(net, "sh", fake)
    monkeypatch.setattr(net, "namespace_exists", lambda name: False)
    layout = make_layout()
    layout.raise_neigh()
    assert fake.sysctl["net.ipv4.neigh.default.gc_thresh3"] == 65536
    assert layout.neigh["gc_thresh3"] == {"before": 1024, "after": 65536}
    layout.teardown()
    assert set(fake.sysctl.values()) == {1024}


def test_a_higher_neighbor_limit_stays(monkeypatch: pytest.MonkeyPatch) -> None:
    fake = FakeHost(neigh=100000)
    monkeypatch.setattr(net, "sh", fake)
    layout = make_layout()
    layout.raise_neigh()
    assert layout.neigh["gc_thresh1"] == {"before": 100000, "after": 100000}
    assert not any(c[:2] == ["sysctl", "-w"] for c in fake.commands)


def test_neighbor_limits_that_cannot_be_set_fail_loudly(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(net, "sh", FakeHost(fail_write=True))
    with pytest.raises(net.NetError, match="permission denied"):
        make_layout().raise_neigh()


def test_a_restore_failure_is_raised_after_the_ports_are_back(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    fake = FakeHost()
    monkeypatch.setattr(net, "sh", fake)
    monkeypatch.setattr(net, "namespace_exists", lambda name: False)
    layout = make_layout()
    layout.raise_neigh()
    fake.fail_write = True
    with pytest.raises(net.NetError):
        layout.teardown()
    assert ["ip", "link", "set", "dev", "eth1", "up"] in fake.commands


@pytest.mark.parametrize("was_up", [True, False])
def test_teardown_restores_the_admin_state(
    monkeypatch: pytest.MonkeyPatch, was_up: bool
) -> None:
    fake = FakeHost()
    monkeypatch.setattr(net, "sh", fake)
    monkeypatch.setattr(net, "namespace_exists", lambda name: False)
    layout = make_layout(up=was_up)
    layout.teardown()
    word = "up" if was_up else "down"
    for interface in ("eth1", "eth2"):
        assert ["ip", "link", "set", "dev", interface, word] in fake.commands


@pytest.mark.skipif(
    os.geteuid() != 0 or shutil.which("ip") is None,
    reason="the real namespace round trip needs root and ip",
)
def test_ports_come_back_up_after_the_namespace_round_trip() -> None:
    names = ("q6t1", "q6t2", "q6t3", "q6t4")
    try:
        for ours, theirs in (("q6t1", "q6t3"), ("q6t2", "q6t4")):
            net.sh(["ip", "link", "add", ours, "type", "veth", "peer", "name", theirs])
        for name in names:
            net.sh(["ip", "link", "set", name, "up"])
        layout = net.Layout(
            "q6t1", "q6t2", "16.0.0.0/20", "48.0.0.0/24", use_namespaces=True
        )
        layout.setup()
        assert "q6t1" not in net.sh(
            ["ip", "-o", "link", "show"]
        )  # moved into a namespace
        layout.teardown()
        for interface in ("q6t1", "q6t2"):
            assert net.link_state(interface)["up"] is True
        assert not net.namespace_exists(net.NS_CLIENT)
    finally:
        for name in ("q6t1", "q6t2"):
            net.sh(["ip", "link", "del", name], check=False)


# ---- the runner with a fake agent ------------------------------------------

FAKE_AGENT = """#!/usr/bin/env python3
import json, sys
args = sys.argv[1:]
side = args[args.index("--side") + 1]
plan = json.load(open(args[args.index("--plan") + 1]))
assert plan["backend"] in ("BACKEND_KERNEL", "BACKEND_AF_XDP")
lines = {run_text!r}
sys.stdout.write(lines)
if plan["backend"] == "BACKEND_AF_XDP":
    sys.stderr.write({log!r})
sys.stderr.write("fps-agent: verdict pass\\n")
"""


def write_fake_agent(tmp_path: Path) -> Path:
    path = tmp_path / "fake-agent"
    path.write_text(
        FAKE_AGENT.format(
            run_text=run_text(), log=LOG.replace("fps-agent: verdict pass\n", "")
        ),
        encoding="utf-8",
    )
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


def test_runner_end_to_end_with_a_fake_agent(tmp_path: Path) -> None:
    agent = write_fake_agent(tmp_path)
    out = tmp_path / "out"
    code = qa06.main([
        str(out), "--agent", str(agent), "--no-net", "--workers", "2",
        "--benchmarks", "throughput,session_rate", "--levels", "throughput=4", "--levels", "session_rate=1000",
        "--max-extensions", "0",
    ])  # fmt: skip
    assert code == 0
    for name in ("kernel.json", "af_xdp.json", "summary.json", "summary.md"):
        assert (out / name).is_file(), name
    kernel = json.loads((out / "kernel.json").read_text(encoding="utf-8"))
    afxdp = json.loads((out / "af_xdp.json").read_text(encoding="utf-8"))
    assert kernel["metrics"]["session_rate.sustained"]["value"] == pytest.approx(1000.0)
    assert kernel["backend"] == "kernel" and afxdp["backend"] == "af_xdp"
    assert afxdp["bound_modes"][0]["xdp_driver_mode"] == "XDP_MODE_ZERO_COPY"
    assert (out / "kernel" / "session_rate-1000.plan.json").is_file()
    assert (out / "kernel" / "session_rate-1000.server.log").is_file()
    assert (out / "af_xdp" / "session_rate-1000.both.jsonl").is_file()
    assert compare.main([str(out / "af_xdp.json"), str(out / "kernel.json")]) == 0
    forced = json.loads(
        (out / "kernel" / "session_rate-1000.plan.json").read_text(encoding="utf-8")
    )
    assert forced["backend"] == "BACKEND_KERNEL"


def test_runner_reports_a_missing_agent(tmp_path: Path) -> None:
    assert (
        qa06.main([str(tmp_path / "o"), "--agent", str(tmp_path / "nope"), "--no-net"])
        == qa06.EXIT_USAGE
    )


def test_dry_run_writes_plans_and_runs_nothing(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    code = qa06.main([str(tmp_path / "o"), "--dry-run", "--smoke", "--workers", "2"])
    assert code == 0
    printed = capsys.readouterr().out
    assert "ip netns exec fpsq6s" in printed and "--side both" in printed
    plans = sorted((tmp_path / "o" / "af_xdp").glob("*.plan.json"))
    assert len(plans) == 4
    assert (tmp_path / "o" / "modules" / "http1" / "manifest.yaml").is_file()


@pytest.mark.parametrize("workers", [1, 2, 4, 8, 16, 32, 256])
def test_a_smoke_run_gives_every_worker_a_session(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, workers: int
) -> None:
    # Bug #889: 4 flows over more than 4 workers gave a worker a target of 0,
    # which the agent refuses. The default is one worker per vCPU.
    monkeypatch.setattr(host, "vcpus", lambda: workers)
    out = tmp_path / "o"
    assert qa06.main([str(out), "--dry-run", "--smoke", "--agent", "/nonexistent"]) == 0
    plans = sorted(out.glob("*/*.plan.json"))
    assert plans
    for path in plans:
        plan = json.loads(path.read_text(encoding="utf-8"))
        assert len(plan["workers"]) == workers
        for w in plan["workers"]:
            (rate,) = w["rates"]
            target = rate.get("concurrentSessions", rate.get("sessionsPerSecond"))
            assert target > 0, f"{path.name}: {w}"
    assert {p.name for p in out.glob("af_xdp/*.plan.json")} >= {
        f"throughput-{max(4, workers)}.plan.json",
        f"concurrency-{max(200, workers)}.plan.json",
        "session_rate-100.plan.json",
        "tls-50.plan.json",
    }


def test_only_the_closed_loop_smoke_levels_follow_the_workers() -> None:
    args = qa06.parse_args(["o", "--smoke"])
    assert qa06.ladders(args, "af_xdp", 300) == {
        "throughput": (300,),
        "session_rate": (100,),
        "concurrency": (300,),
        "tls": (50,),
    }
    # A level that the caller names stays as named.
    named = qa06.parse_args(["o", "--smoke", "--levels", "throughput=8"])
    assert qa06.ladders(named, "af_xdp", 16)["throughput"] == (8,)
    # Without --smoke the number of workers changes no ladder.
    full = qa06.parse_args(["o"])
    for backend in defs.BACKENDS:
        assert qa06.ladders(full, backend, 4096) == {
            n: b.levels_of(backend) for n, b in defs.BENCHMARKS.items()
        }


def test_unknown_names_are_refused(tmp_path: Path) -> None:
    with pytest.raises(SystemExit):
        qa06.main([str(tmp_path), "--dry-run", "--benchmarks", "nope"])
    with pytest.raises(SystemExit):
        qa06.main([str(tmp_path), "--dry-run", "--backends", "dpdk"])
    with pytest.raises(SystemExit):
        qa06.main([str(tmp_path), "--dry-run", "--levels", "tls"])


def test_run_sh_dry_run_needs_no_root(tmp_path: Path) -> None:
    import subprocess

    done = subprocess.run(
        ["bash", str(HERE / "run.sh"), str(tmp_path / "o"), "--dry-run", "--smoke"],
        capture_output=True, text=True, check=False,
    )  # fmt: skip
    assert done.returncode == 0, done.stderr
    assert "dry run" in done.stdout


@pytest.mark.skipif(
    os.geteuid() != 0 or not os.environ.get("FPS_QA06_AGENT"),
    reason="the veth smoke run needs root, ip, and FPS_QA06_AGENT=path of a built fps-agent",
)
def test_smoke_on_a_veth_pair(tmp_path: Path) -> None:
    code = qa06.main([
        str(tmp_path / "o"), "--smoke", "--agent", os.environ["FPS_QA06_AGENT"], "--ramp", "2",
        "--steady", "4", "--drain", "2", "--workers", "2", "--benchmarks", "session_rate",
    ])  # fmt: skip
    assert code in (0, 1)  # 1: a level missed its offered load, which a sandbox may do
    doc = json.loads((tmp_path / "o" / "af_xdp.json").read_text(encoding="utf-8"))
    assert doc["bound_modes"] and doc["metrics"]["session_rate.peak"]["value"] > 0


# ---- round 2: runner fixes, ladders, publish --------------------------------

NEW_BOUND = (
    "fps-agent: backend af_xdp bound port client0 interface eth1 attach native queues copy,copy,copy,copy "
    "xdp_driver_mode XDP_MODE_NATIVE lane_queues 0,1,2,3 rx_only 4:copy,5:copy\n"
    "fps-agent: backend af_xdp bound port server0 interface eth2 attach native queues copy "
    "xdp_driver_mode XDP_MODE_NATIVE lane_queues 0 rx_only none\n"
)
NEW_LANE = (
    "fps-agent: datapath lane 0 tcp frames 10 udp datagrams sent 0 delivered 0 accepted 0 "
    "handoff_out 5 handoff_in 4 handoff_dropped 1 unowned 0 rx_only_frames 7 ring_high_water 33 "
    "dropped_owner_idle 2 drop_owner_age_max_us 9 kernel_rx_dropped 3 kernel_rx_ring_full 4 "
    "kernel_rx_fill_empty 5\n"
    "fps-agent: datapath lane 1 tcp frames 10 udp datagrams sent 0 delivered 0 accepted 0 "
    "handoff_out 1 handoff_in 1 handoff_dropped 0 unowned 0 rx_only_frames 1 ring_high_water 50 "
    "dropped_owner_idle 0 drop_owner_age_max_us 4 kernel_rx_dropped 0 kernel_rx_ring_full 0 "
    "kernel_rx_fill_empty 1\n"
)


def test_bound_line_gives_lane_queues_and_rx_only_and_old_lines_still_parse() -> None:
    log = parse.parse_log(
        NEW_BOUND + "fps-agent: memory guard: ceiling 1 GiB, refused 0\n"
    )
    b = log.bound[0]
    assert b["lane_queues"] == [0, 1, 2, 3]
    assert b["rx_only"] == [{"queue": 4, "mode": "copy"}, {"queue": 5, "mode": "copy"}]
    assert b["rx_queues"] == 6 and b["reports_queue_numbers"] is True
    assert log.bound[1]["rx_queues"] == 1 and log.bound[1]["rx_only"] == []
    assert log.memory_guard == ["ceiling 1 GiB, refused 0"]
    old = parse.parse_log(LOG).bound[0]
    assert old["rx_queues"] == 2 and old["reports_queue_numbers"] is False


def test_new_lane_counters_parse_and_the_summary_prints_them_and_the_queues() -> None:
    log = parse.parse_log(NEW_BOUND + NEW_LANE)
    assert log.lane_stats[0]["ring_high_water"] == 33
    assert log.lane_stats[0]["kernel_rx_fill_empty"] == 5
    assert log.lane_stats[0]["drop_owner_age_max_us"] == 9
    run = make_run("session_rate", 1000, "af_xdp", 1000)
    run["lane_stats"] = log.lane_stats
    run["memory_guard"] = ["ceiling 1 GiB"]
    doc = report.result_document(
        "af_xdp", fake_host(), [run], "t", "t", {"bound_modes": log.bound}
    )
    summ = report.summary({"af_xdp": doc})
    text = report.render_markdown({"af_xdp": doc}, summ)
    assert "all lanes: handoff_out 6, handoff_in 5, handoff_dropped 1" in text
    assert "ring_high_water 50" in text and "dropped_owner_idle 2" in text
    assert "kernel_rx_dropped 3, kernel_rx_ring_full 4, kernel_rx_fill_empty 6" in text
    assert (
        "port client0 on `eth1`: 6 receive queues (lane queues 0,1,2,3, receive only 4:copy,5:copy)"
        in text
    )
    assert (
        "memory guard" not in text.lower().replace("## memory guard", "")
        or "ceiling 1 GiB" in text
    )
    assert "prints no handoff" not in text


def test_nstat_parse_and_delta() -> None:
    text = "#kernel\nTcpExtListenOverflows 7 0.0\nTcpExtListenDrops 9 0.0\nTcpExtOther 3 0.0\n"
    after = parse.parse_nstat(text)
    assert after == {"ListenOverflows": 7, "ListenDrops": 9}
    assert parse.nstat_delta({"ListenOverflows": 2}, after) == {
        "ListenDrops": 9,
        "ListenOverflows": 5,
    }


def test_exit_codes_outside_0_and_1_fail_the_level_and_both_codes_stay() -> None:
    base = make_run("session_rate", 1000, "kernel", 1000)
    assert base["passed"] is True
    for codes in (
        {"server": -9, "client": 0},
        {"server": 0, "client": 137},
        {"server": 2, "client": 1},
    ):
        run = dict(base, exit_codes=codes, exit_code=max(codes.values()))
        assert report.bad_exits(run)
        assert report.level_passed("session_rate", 1000, run) is False
    ok = dict(base, exit_codes={"server": 1, "client": 0})
    assert (
        report.bad_exits(ok) == {}
        and report.level_passed("session_rate", 1000, ok) is True
    )


class StubLayout:
    use_namespaces = True

    def prefix(self, side: str) -> list[str]:
        return []


def fake_level_agent(tmp_path: Path, server_body: str, client_body: str = "") -> Path:
    script = f"""#!/usr/bin/env python3
import os, signal, sys, time, json
args = sys.argv[1:]
side = args[args.index("--side") + 1]
log = open({str(tmp_path / "calls.jsonl")!r}, "a")
log.write(json.dumps({{"side": side, "t": time.time(), "argv": args}}) + "\\n")
log.close()
if side == "server":
{server_body or "    pass"}
else:
{client_body or "    pass"}
sys.stdout.write({run_text()!r})
sys.stderr.write("fps-agent: verdict pass\\n")
"""
    path = tmp_path / "level-agent"
    path.write_text(script, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


def level_args(tmp_path: Path, agent: Path, *extra: str) -> Any:
    return qa06.parse_args([str(tmp_path / "o"), "--agent", str(agent), *extra])


def drive_level(
    tmp_path: Path, agent: Path, monkeypatch: pytest.MonkeyPatch, *extra: str
) -> dict[str, Any]:
    calls = tmp_path / "calls.jsonl"

    def server_is_up(layout: Any, proc: Any, port: int) -> float:
        """Stands in for `ss`: returns once the fake server has logged its start."""
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            if calls.is_file() and '"server"' in calls.read_text(encoding="utf-8"):
                return 0.1
            time.sleep(0.02)
        raise RuntimeError("the fake server never started")

    monkeypatch.setattr(qa06, "wait_listening", server_is_up)
    counts = iter(
        [
            {"ListenOverflows": 4, "ListenDrops": 4},
            {"ListenOverflows": 10, "ListenDrops": 12},
        ]
    )
    monkeypatch.setattr(host, "read_nstat", lambda prefix: next(counts))
    args = level_args(tmp_path, agent, *extra)
    work = tmp_path / "w"
    work.mkdir()
    timing = defs.Timing(1, 2, 1)
    bench = defs.BENCHMARKS["session_rate"]
    item = qa06.Item("vcpu", "session_rate", 1000, 1, 2, timing)
    plan = defs.build_plan(bench, 1000, "kernel", "eth1", "eth2", 2, 2, timing)
    layout: Any = StubLayout()
    return qa06.run_level(args, layout, "kernel", bench, item, plan, work, work)


def test_kernel_server_starts_first_outlives_the_client_and_records_its_counters(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    agent = fake_level_agent(tmp_path, "    time.sleep(1.5)")
    rec = drive_level(tmp_path, agent, monkeypatch)
    calls = [
        json.loads(x)
        for x in (tmp_path / "calls.jsonl").read_text(encoding="utf-8").splitlines()
    ]
    assert [c["side"] for c in calls] == ["server", "client"]
    server_linger = int(calls[0]["argv"][calls[0]["argv"].index("--linger") + 1])
    assert (
        server_linger
        >= defs.CLIENT_GRACE + defs.CLIENT_LINGER + defs.CLIENT_START_MARGIN
    )
    assert rec["server"]["outlived_client"] is True
    assert rec["server"]["nstat"] == {"ListenDrops": 8, "ListenOverflows": 6}
    assert rec["server"]["exit_code"] == 0 and rec["server"]["log"].endswith(
        ".server.log"
    )
    assert rec["passed"] is True and rec["exit_codes"] == {"client": 0, "server": 0}


def test_a_server_that_ends_before_the_client_fails_the_level(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    agent = fake_level_agent(tmp_path, "    pass", "    time.sleep(1.0)")
    rec = drive_level(tmp_path, agent, monkeypatch)
    assert rec["server"]["outlived_client"] is False
    assert "server ended before the client" in rec["error"] and rec["passed"] is False


def test_a_signal_death_of_one_kernel_side_fails_the_level(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    agent = fake_level_agent(
        tmp_path, "    time.sleep(0.5)\n    os.kill(os.getpid(), signal.SIGKILL)"
    )
    rec = drive_level(tmp_path, agent, monkeypatch)
    assert rec["exit_codes"]["server"] == -9 and rec["exit_codes"]["client"] == 0
    assert rec["exit_code"] == -9 and rec["passed"] is False
    assert "died from signal 9" in rec["error"]


def test_server_linger_is_derived_and_explicit_values_win(tmp_path: Path) -> None:
    agent = fake_level_agent(tmp_path, "")
    assert qa06.linger_of(level_args(tmp_path, agent)) == defs.server_linger() == 40
    assert qa06.linger_of(level_args(tmp_path, agent, "--server-linger", "90")) == 90


def test_both_namespaces_sysctls_are_read(monkeypatch: pytest.MonkeyPatch) -> None:
    seen: list[tuple[str, ...]] = []

    def fake_sysctl(prefix: list[str]) -> dict[str, str]:
        seen.append(tuple(prefix))
        return {"net.core.somaxconn": "4096" if prefix[-1] == "fpsq6c" else "128"}

    monkeypatch.setattr(host, "sysctl_values", fake_sysctl)
    monkeypatch.setattr(host, "port_info", lambda i, p: {"interface": i})
    layout = net.Layout(
        "eth1", "eth2", "16.0.0.0/20", "48.0.0.0/24", use_namespaces=True
    )
    facts = qa06.namespace_facts(layout)
    assert facts["sysctl"] == {"net.core.somaxconn": "4096"}
    assert facts["sysctl_server"] == {"net.core.somaxconn": "128"}
    assert len(set(seen)) == 2
    doc = report.result_document("kernel", dict(fake_host(), **facts), [], "t", "t")
    assert doc["host"]["sysctl_server"]["net.core.somaxconn"] == "128"
    run = make_run("session_rate", 1000, "kernel", 1000)
    text = report.render_markdown(
        {"kernel": doc}, report.summary({"kernel": dict(doc, runs=[run])})
    )
    assert "net.core.somaxconn: client 4096, server 128" in text


def test_ladders_are_the_fine_ones_and_one_worker_ladders_start_low() -> None:
    b = defs.BENCHMARKS
    assert b["session_rate"].levels == (50_000, 60_000, 70_000, 80_000, 90_000, 100_000)
    assert b["concurrency"].levels == (
        *(20_000, 50_000, 100_000, 200_000, 400_000),
        *(800_000, 1_600_000, 2_000_000),
    )
    assert b["session_rate"].one_worker_levels == (
        5_000,
        10_000,
        15_000,
        20_000,
        25_000,
    )
    assert b["tls"].one_worker_levels == (1_000, 1_500, 2_000, 2_500, 3_000)
    for bench in b.values():
        assert bench.one_worker_levels and min(bench.one_worker_levels) < min(
            bench.levels
        )


def plan_for(tmp_path: Path, *extra: str) -> tuple[Any, list[qa06.Item]]:
    args = qa06.parse_args([str(tmp_path), *extra])
    names = qa06.selected(args)
    items = qa06.plan_items(
        args,
        names,
        qa06.ladders(args),
        qa06.one_worker_ladders(args),
        defs.Timing(3, 10, 2),
        8,
    )
    return args, items


def test_repeat_runs_each_ladder_n_times_and_one_worker_rows_run_once(
    tmp_path: Path,
) -> None:
    _, items = plan_for(
        tmp_path, "--repeat", "3", "--one-worker", "--benchmarks", "session_rate"
    )
    full = [i for i in items if i.series == "vcpu"]
    assert len(full) == 18 and [i.repeat for i in full[:12:6]] == [1, 2]
    assert len({i.stem for i in items}) == len(items)
    single = [i for i in items if i.series == "one_worker"]
    assert [i.level for i in single] == [5000, 10000, 15000, 20000, 25000] and {
        i.workers for i in single
    } == {1}
    _, only = plan_for(tmp_path, "--repeat", "2", "--repeat-only", "tls")
    assert (
        sum(1 for i in only if i.bench == "tls") == 6
        and sum(1 for i in only if i.bench == "concurrency") == 8
    )


def test_range_and_bracket_over_repeats() -> None:
    runs = []
    for rep, top in ((1, 70_000), (2, 80_000), (3, 70_000)):
        for level in (50_000, 60_000, 70_000, 80_000, 90_000):
            run = make_run(
                "session_rate", level, "kernel", level if level <= top else level * 0.5
            )
            run.update(repeat=rep, series="vcpu")
            runs.append(run)
    best = report.best_levels("session_rate", runs)
    assert best["repeat_sustained"] == [70_000, 80_000, 70_000] and best["range"] == [
        70_000,
        80_000,
    ]
    # The compared level passed in every repeat. 80,000 passed in one repeat only.
    assert (
        best["sustained_level"] == 70_000
        and best["failed_above"] == 80_000
        and best["none_passed_above"] == 90_000
        and best["bracketed"] is True
        and best["top_of_ladder"] is False
    )
    far = [dict(r, passed=r["level"] < 60_000) for r in runs]
    assert (
        report.best_levels("session_rate", far)["bracketed"] is True
    )  # 60k fails, within 20% of 50k? 1.2 yes
    wide = [dict(r, passed=r["level"] <= 50_000) for r in runs if r["level"] != 60_000]
    assert (
        report.best_levels("session_rate", wide)["bracketed"] is False
    )  # 70k is 40% above 50k
    text = report.render_markdown(
        {"kernel": report.result_document("kernel", fake_host(), runs, "t", "t")},
        report.summary(
            {"kernel": report.result_document("kernel", fake_host(), runs, "t", "t")}
        ),
    )
    assert "70,000 to 80,000" in text


def test_steady_mode_takes_the_best_sustained_level(tmp_path: Path) -> None:
    args = qa06.parse_args([str(tmp_path), "--sustain", "120"])
    runs = [
        make_run("session_rate", lv, "kernel", lv if lv <= 70_000 else 1)
        for lv in (60_000, 70_000, 80_000)
    ]
    item = qa06.steady_item(args, runs, defs.Timing(3, 10, 2), 8)
    assert item is not None and item.series == "steady" and item.level == 70_000
    assert item.timing.steady == 120 and item.stem == "session_rate-70000.steady120"
    assert (
        qa06.steady_item(
            args,
            [make_run("session_rate", 60_000, "kernel", 1)],
            defs.Timing(3, 10, 2),
            8,
        )
        is None
    )
    pinned = qa06.parse_args(
        [str(tmp_path), "--sustain", "120", "--sustain-level", "55000"]
    )
    assert qa06.steady_item(pinned, [], defs.Timing(3, 10, 2), 8) is not None


def test_preset_trn31_plan_and_dry_run(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    args, items = plan_for(tmp_path, "--preset", "trn31")
    assert (
        args.backends == "kernel,af_xdp"
        and args.repeat == 3
        and args.hold == (120, 120, 120, 600)
        and args.one_worker
    )
    assert len(items) == 3 + 3 + 18 + 5 + 24 + 5 + 3 + 5
    assert sum(1 for i in items if i.series == "vcpu" and i.bench == "throughput") == 3
    explicit = qa06.parse_args([str(tmp_path), "--preset", "trn31", "--repeat", "1"])
    assert explicit.repeat == 1
    out = tmp_path / "dry"
    assert (
        qa06.main(
            [
                str(out),
                "--preset",
                "trn31",
                "--dry-run",
                "--workers",
                "8",
                "--memory-limit",
                "auto",
            ]
        )
        == 0
    )
    printed = capsys.readouterr().out
    # Four hold runs per backend, and the AF_XDP session rate ladder runs to 140,000.
    assert "kernel: 70 levels" in printed and "af_xdp: 82 levels" in printed
    assert "expected total" in printed and "worst case" in printed
    assert "--memory-limit auto" in printed and "steady 120 s" in printed
    assert "--linger 40" in printed


def test_runtime_estimate_matches_the_phases() -> None:
    args = qa06.parse_args(["x"])
    item = qa06.Item("vcpu", "tls", 2500, 1, 8, defs.Timing(3, 10, 2))
    assert qa06.estimate(args, "kernel", item)[0] == 2 + 15 + 40
    assert qa06.estimate(args, "af_xdp", item)[0] == 4 + 15 + 2


def test_memory_limit_is_passed_through_only_when_given(tmp_path: Path) -> None:
    a = qa06.agent_argv(Path("a"), Path("p"), Path("m"), "both", 2)
    assert "--memory-limit" not in a
    b = qa06.agent_argv(Path("a"), Path("p"), Path("m"), "both", 2, "4G")
    assert b[-2:] == ["--memory-limit", "4G"]
    for good in ("auto", "off", "512M", "4G", "1024"):
        assert (
            qa06.parse_args([str(tmp_path), "--memory-limit", good]).memory_limit
            == good
        )
    for bad in ("--x", "lots", ""):
        with pytest.raises(SystemExit):
            qa06.parse_args([str(tmp_path), "--memory-limit", bad])


def test_runner_passes_the_limit_to_the_agent_and_records_the_guard(
    tmp_path: Path,
) -> None:
    script = (
        "#!/usr/bin/env python3\nimport sys\nargs = sys.argv[1:]\n"
        f"sys.stdout.write({run_text()!r})\n"
        "sys.stderr.write('fps-agent: memory guard: ceiling ' + args[args.index('--memory-limit') + 1] + '\\n')\n"
        "sys.stderr.write('fps-agent: verdict pass\\n')\n"
    )
    agent = tmp_path / "agent"
    agent.write_text(script, encoding="utf-8")
    agent.chmod(0o755)
    out = tmp_path / "out"
    code = qa06.main([str(out), "--agent", str(agent), "--no-net", "--workers", "2", "--backends", "af_xdp",
                      "--benchmarks", "session_rate", "--levels", "session_rate=1000", "--memory-limit", "2G",
                      "--max-extensions", "0"])  # fmt: skip
    assert code == 0
    doc = json.loads((out / "af_xdp.json").read_text(encoding="utf-8"))
    assert doc["runs"][0]["memory_guard"] == ["ceiling 2G"]
    assert (
        doc["provenance"]["argv"][0] == "qa06.py"
        and doc["options"]["memory_limit"] == "2G"
    )


# ---- memory bound, memory per side, refined rungs (round 3) -----------------

# Real lines of engine/fps-agent/src/memory.rs, as the agent prints them with its
# `fps-agent: ` prefix: `start_line`, `unstarted_line`, `cause_line`, `line`.
GUARD_START = (
    "fps-agent: memory guard: ceiling 715597 session sides of 18 KiB (budget 12583 MiB of 14999 MiB "
    "available); --memory-limit SIZE or off changes it"
)
GUARD_START_HALVED = (
    "fps-agent: memory guard: ceiling 70000 session sides of 76 KiB (budget 5300 MiB of 12100 MiB "
    "available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it"
)
GUARD_UNSTARTED = "fps-agent: memory guard: 400000 held sessions of the plan never start, so the verdict will be fail"
GUARD_CAUSE = "fps-agent: memory guard: refused 317762 session sides, so the verdict is fail whatever the criteria say"
GUARD_END_REFUSED = (
    "fps-agent: memory guard: ceiling 715597 session sides of 18 KiB (budget 12583 MiB of 14999 MiB available), "
    "peak live 715584, refused 317762 (ceiling 226, memory pressure 0, of them accepts 216, never started 317320), "
    "9 probes, least available 1900 MiB"
)
GUARD_END_CLEAN = (
    "fps-agent: memory guard: ceiling 70000 session sides of 76 KiB (budget 5300 MiB of 12100 MiB available), "
    "peak live 20000, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), "
    "5 probes, least available 10600 MiB"
)


def test_guard_refused_reads_only_the_end_of_run_figure() -> None:
    texts = [
        parse.parse_log(line + "\n").memory_guard[0]
        for line in (GUARD_START, GUARD_START_HALVED, GUARD_UNSTARTED, GUARD_CAUSE)
    ]
    assert parse.guard_refused(texts) == 0
    refused = parse.parse_log(GUARD_END_REFUSED + "\n").memory_guard
    assert parse.guard_refused(refused) == 317762
    assert parse.guard_refused(refused + texts) == 317762
    clean = parse.parse_log(GUARD_END_CLEAN + "\n").memory_guard
    assert parse.guard_refused(clean) == 0
    # The text of an older note, cut short, still counts.
    assert (
        parse.guard_refused(
            [
                "ceiling 5 session sides of 18 KiB (budget ... MiB), peak live 4, refused 3 ("
            ]
        )
        == 3
    )
    # Two processes add.
    assert parse.guard_refused(refused + refused) == 2 * 317762


def test_guard_figures_and_memory_per_side() -> None:
    f = parse.guard_figures(GUARD_END_CLEAN)
    assert f == {
        "refused": 0, "side_kib": 76, "least_available_mib": 10600, "available_mib": 12100,
        "budget_mib": 5300, "peak_live": 20000,
    }  # fmt: skip
    assert (
        parse.guard_figures(GUARD_START) is None
        and parse.guard_figures(GUARD_CAUSE) is None
    )
    one = parse.memory_per_side({"both": [GUARD_END_CLEAN]})
    assert one is not None and one["drop_mib"] == 1500 and one["peak_live"] == 20000
    assert one["kib_per_side"] == pytest.approx(1500 * 1024 / 20000)
    # The kernel arm: two processes on one host. Largest start, smallest least, summed peaks.
    server = GUARD_END_CLEAN.replace("least available 10600", "least available 10700")
    client = GUARD_END_CLEAN.replace("available), ", "available), ").replace(
        "12100 MiB", "12000 MiB"
    )
    two = parse.memory_per_side({"server": [server], "client": [client]})
    assert two is not None
    assert (two["available_mib"], two["least_available_mib"], two["peak_live"]) == (
        12100,
        10600,
        40000,
    )
    assert set(two["processes"]) == {"server", "client"}
    # No end line, or one without the least available figure: no figure.
    assert parse.memory_per_side({"both": [GUARD_START]}) is None
    assert parse.memory_per_side({}) is None
    no_least = "ceiling 5 session sides of 18 KiB (budget 9 MiB of 10 MiB available), peak live 4, refused 0 ("
    assert parse.memory_per_side({"both": [no_least]}) is None


def test_a_memory_bound_level_never_passes() -> None:
    ok = make_run("session_rate", 1000, "kernel", 1000)
    assert ok["passed"] is True
    bound = dict(ok, memory_bound=True)
    assert report.level_passed("session_rate", 1000, bound) is False
    free = dict(ok, memory_bound=False)
    assert report.level_passed("session_rate", 1000, free) is True


def guard_agent(tmp_path: Path, guard_line: str) -> Path:
    script = (
        "#!/usr/bin/env python3\nimport sys\n"
        f"sys.stdout.write({run_text()!r})\n"
        f"sys.stderr.write({guard_line + chr(10)!r})\n"
        "sys.stderr.write('fps-agent: verdict pass\\n')\n"
    )
    agent = tmp_path / "guard-agent"
    agent.write_text(script, encoding="utf-8")
    agent.chmod(0o755)
    return agent


@pytest.mark.parametrize(
    ("line", "bound"), [(GUARD_END_REFUSED, True), (GUARD_END_CLEAN, False)]
)
def test_runner_marks_a_level_memory_bound_and_records_each_process(
    tmp_path: Path, line: str, bound: bool
) -> None:
    out = tmp_path / "out"
    qa06.main([str(out), "--agent", str(guard_agent(tmp_path, line)), "--no-net", "--workers", "2",
               "--backends", "af_xdp", "--benchmarks", "concurrency", "--levels", "concurrency=1000"])  # fmt: skip
    doc = json.loads((out / "af_xdp.json").read_text(encoding="utf-8"))
    run = doc["runs"][0]
    assert run["memory_bound"] is bound
    assert run["memory_guard_by_side"] == {"both": run["memory_guard"]}
    assert run["memory"]["peak_live"] in (715584, 20000)
    if bound:
        assert run["passed"] is False
    summ = json.loads((out / "summary.json").read_text(encoding="utf-8"))
    assert summ["memory"][0]["memory_bound"] is bound
    text = (out / "summary.md").read_text(encoding="utf-8")
    assert "## Memory per held session side" in text and "KiB per side" in text


def test_rungs_between_leave_no_gap_above_ten_percent() -> None:
    assert qa06_refine_rungs(100, 110) == [] and qa06_refine_rungs(100, 105) == []
    for low, high in [
        (80_000, 100_000),
        (50_000, 400_000),
        (20_000, 50_000),
        (90_000, 100_000),
    ]:
        rungs = qa06_refine_rungs(low, high)
        pts = [low, *rungs, high]
        assert rungs == sorted(set(rungs)) and all(low < r < high for r in rungs)
        assert all(b / a <= 1.10 for a, b in pairwise(pts)), (low, high, pts)
    assert (
        len(qa06_refine_rungs(80_000, 100_000)) == 2
    )  # 80,000 -> 100,000 is 25%: three steps


def qa06_refine_rungs(low: float, high: float) -> list[float]:
    return refine.rungs_between(low, high)


def first_pass(
    tmp_path: Path, rate: dict[float, float], conc: dict[float, tuple[float, bool]]
) -> Path:
    """A first pass OUTDIR for both backends. `rate` maps level to achieved, `conc` to (achieved, memory bound)."""
    out = tmp_path / "pass1"
    out.mkdir(exist_ok=True)
    for backend in ("kernel", "af_xdp"):
        runs = [make_run("session_rate", lv, backend, v) for lv, v in rate.items()]
        for lv, (v, bound) in conc.items():
            r = make_run("concurrency", lv, backend, v)
            r["memory_bound"] = bound
            r["passed"] = report.level_passed("concurrency", lv, r)
            r["memory"] = parse.memory_per_side({"both": [GUARD_END_CLEAN]})
            runs.append(r)
        doc = report.result_document(backend, fake_host(), runs, "t", "t", {})
        (out / f"{backend}.json").write_text(json.dumps(doc), encoding="utf-8")
    return out


def test_refine_plans_rungs_between_the_sustained_and_the_first_failed_level(
    tmp_path: Path,
) -> None:
    prev = first_pass(
        tmp_path,
        {
            50_000: 50_000,
            60_000: 60_000,
            70_000: 70_000,
            80_000: 40_000,
            90_000: 30_000,
        },
        {20_000: (20_000, False), 50_000: (50_000, False), 100_000: (100_000, True)},
    )
    args = qa06.parse_args(
        [str(tmp_path / "pass2"), "--preset", "trn31", "--refine", str(prev)]
    )
    assert args.refine == prev and args.repeat == 3
    names = qa06.selected(args)
    bp = qa06.backend_plan(
        args,
        "kernel",
        names,
        qa06.ladders(args),
        qa06.one_worker_ladders(args),
        defs.Timing(3, 10, 2),
        8,
    )
    by_bench: dict[str, list[float]] = {}
    for it in bp.items:
        assert it.series == "refine" and it.workers == 8
        if it.repeat == 1:
            by_bench.setdefault(it.bench, []).append(it.level)
        # Every rung is repeated as often as the ladders (--repeat 3).
    for bench, rungs in by_bench.items():
        each = [i for i in bp.items if i.bench == bench]
        assert sorted({i.repeat for i in each}) == [1, 2, 3]
        assert len(each) == 3 * len(rungs)
    assert set(by_bench) == {"session_rate", "concurrency"}
    for bench, low, high in (
        ("session_rate", 70_000, 80_000),
        ("concurrency", 50_000, 100_000),
    ):
        pts = [low, *by_bench[bench], high]
        assert all(b / a <= 1.10 for a, b in pairwise(pts))
    assert len({i.stem for i in bp.items}) == len(bp.items) and all(
        ".refine" in i.stem for i in bp.items
    )
    # 70k sustained and 80k failed: 14% apart, so rungs between; the memory bound 100k fails.
    assert len(bp.carried) == 8 and all(
        r["carried_from"] == str(prev) for r in bp.carried
    )
    plans = {p["bench"]: p for p in bp.refinements or []}
    assert (
        plans["concurrency"]["failed_level"] == 100_000
        and plans["session_rate"]["sustained_level"] == 70_000
    )
    # Nothing to refine when the levels are within 10%, or when there is no failed level.
    tight = refine.plan_bench(
        "session_rate",
        [
            make_run("session_rate", 100, "kernel", 100),
            make_run("session_rate", 105, "kernel", 10),
        ],
    )
    assert tight["rungs"] == [] and "within 10%" in tight["note"]
    open_top = refine.plan_bench(
        "session_rate", [make_run("session_rate", 100, "kernel", 100)]
    )
    assert open_top["rungs"] == [] and "no failed level" in open_top["note"]
    none = refine.plan_bench(
        "session_rate", [make_run("session_rate", 100, "kernel", 1)]
    )
    assert none["rungs"] == [] and "nothing to refine" in none["note"]


def test_refined_rungs_decide_the_levels_and_the_range() -> None:
    runs = [
        make_run("session_rate", 70_000, "kernel", 70_000),
        make_run("session_rate", 80_000, "kernel", 10_000),
    ]
    rung = dict(make_run("session_rate", 75_000, "kernel", 75_000), series="refine")
    rung_fail = dict(make_run("session_rate", 77_500, "kernel", 1_000), series="refine")
    best = report.best_levels("session_rate", [*runs, rung, rung_fail])
    assert best["sustained_level"] == 75_000 and best["failed_above"] == 77_500
    # The rungs are repeated as often as the ladder, so they count in the range.
    assert best["range"] == [75_000, 75_000] and best["repeat_sustained"] == [75_000]
    assert best["gap_above"] == pytest.approx(77_500 / 75_000 - 1)


def test_memory_bound_cell_and_t1_memory_line_in_the_summary() -> None:
    def doc_of(backend: str) -> dict[str, Any]:
        runs = [make_run("concurrency", 50_000, backend, 50_000)]
        high = make_run("concurrency", 100_000, backend, 82_000)
        high["memory_bound"] = True
        high["passed"] = report.level_passed("concurrency", 100_000, high)
        for r in (*runs, high):
            r["memory"] = parse.memory_per_side({"both": [GUARD_END_CLEAN]})
        return report.result_document(backend, fake_host(), [*runs, high], "t", "t", {})

    docs = {"kernel": doc_of("kernel"), "af_xdp": doc_of("af_xdp")}
    summ = report.summary(docs)
    assert summ["rows"][0]["kernel"]["memory_bound"] is True
    t = summ["t1_memory"]["af_xdp"]
    kib = 1500 * 1024 / 20000  # 76.8 KiB a side
    assert t["sides"] == 4_000_000 and t["kib_per_side"] == pytest.approx(kib)
    assert t["held_gib"] == pytest.approx(4_000_000 * kib / 1024 / 1024)
    assert t["available_gib"] == pytest.approx(
        (t["held_gib"] * 1024 + 256) * 8 / 7 / 1024
    )
    text = report.render_markdown(docs, summ)
    assert (
        "(memory bound)" in text
        and "Memory for tier T1 (2,000,000 held sessions)" in text
    )
    assert "4,000,000 session sides" in text and "76.8 KiB per side" in text
    assert (
        "| kernel | concurrency 100000 | 20,000 |" in text and "memory bound |" in text
    )


def test_refine_dry_run_lists_rungs_and_second_pass_keeps_both(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    prev = first_pass(
        tmp_path,
        {50_000: 50_000, 60_000: 60_000, 70_000: 70_000, 80_000: 40_000},
        {20_000: (20_000, False), 100_000: (100_000, True)},
    )
    out = tmp_path / "pass2"
    code = qa06.main(
        [
            str(out),
            "--preset",
            "trn31",
            "--refine",
            str(prev),
            "--dry-run",
            "--workers",
            "8",
        ]
    )
    printed = capsys.readouterr().out
    assert code == 0
    assert (
        "refine session_rate: sustained 70,000, first failed 80,000, rungs" in printed
    )
    assert (
        "refine concurrency: sustained 20,000, first failed 100,000, rungs" in printed
    )
    assert "steady 120 s" in printed and "expected total" in printed
    assert "one_worker" not in printed and "refine session_rate" in printed
    assert "repeat 3" in printed  # the rungs run as often as the ladders
    # The first pass is not touched, and the plans of the rungs are written.
    assert (out / "kernel").is_dir() and any(
        f.name.endswith(".refine.plan.json") for f in (out / "kernel").iterdir()
    )
    for bad in (
        [str(prev), "--refine", str(prev)],
        [str(tmp_path / "x"), "--refine", str(tmp_path / "missing"), "--dry-run"],
    ):
        with pytest.raises(SystemExit):
            qa06.main(bad)


# ---- publish ---------------------------------------------------------------

MAC_A = "52:54:00:12:34:56"


def make_outdir(tmp_path: Path, name: str, backends: tuple[str, ...]) -> Path:
    out = tmp_path / name
    for backend in backends:
        (out / backend).mkdir(parents=True)
        (out / backend / "x.both.log").write_text(
            f"link {MAC_A} up, peer 02-00-10-00-00-01\n", encoding="utf-8"
        )
        host = fake_host()
        host["ports"]["client"]["address"] = MAC_A
        host["ports"]["server"]["address"] = "52:54:00:12:34:57"
        host["sysctl_server"] = {}
        run = make_run("session_rate", 1000, backend, 1000)
        run["server"] = {"nstat": {"ListenOverflows": 1, "ListenDrops": 1}}
        run["bound"] = [{"note": f"mac {MAC_A}"}]
        doc = report.result_document(
            backend,
            host,
            [run],
            "t",
            "t",
            {"provenance": {"argv": ["qa06.py", "--x"], "commit": "abc123"}},
        )
        (out / f"{backend}.json").write_text(json.dumps(doc), encoding="utf-8")
    return out


def test_publish_strips_macs_and_summary_equals_the_recomputed_one(
    tmp_path: Path,
) -> None:
    one = make_outdir(tmp_path, "k", ("kernel",))
    two = make_outdir(tmp_path, "a", ("af_xdp",))
    dest = tmp_path / "results" / "2026-11-30-test"
    assert publish.main([str(one), str(two), str(dest)]) == 0
    for name in (
        "kernel.json",
        "af_xdp.json",
        "summary.md",
        "summary.json",
        "README.md",
    ):
        assert (dest / name).is_file(), name
    assert (
        (dest / "logs" / "kernel" / "x.both.log")
        .read_text(encoding="utf-8")
        .startswith("link xx:xx:xx:xx:xx:xx up")
    )
    for path in dest.rglob("*"):
        if path.is_file():
            assert publish.MAC.search(path.read_text(encoding="utf-8")) is None, path
    docs = {
        b: json.loads((dest / f"{b}.json").read_text(encoding="utf-8"))
        for b in ("kernel", "af_xdp")
    }
    assert all(
        "address" not in p for d in docs.values() for p in d["host"]["ports"].values()
    )
    assert json.loads(
        (dest / "summary.json").read_text(encoding="utf-8")
    ) == report.summary(docs)
    text = (dest / "README.md").read_text(encoding="utf-8")
    assert (
        "INTERIM" in text
        and "abc123" in text
        and "qa06.py --x" in text
        and "Caveats" in text
    )
    assert publish.main([str(one), str(two), str(dest)]) == 1  # not empty, no --force
    assert publish.main([str(one), str(one), str(tmp_path / "d2")]) == 1  # kernel twice


def test_publish_with_one_outdir_copies_the_summary_and_refuses_a_smoke_run(
    tmp_path: Path,
) -> None:
    out = make_outdir(tmp_path, "both", ("kernel", "af_xdp"))
    docs = {
        b: json.loads((out / f"{b}.json").read_text(encoding="utf-8"))
        for b in ("kernel", "af_xdp")
    }
    summ = report.summary(docs)
    (out / "summary.json").write_text(json.dumps(summ), encoding="utf-8")
    (out / "summary.md").write_text("COPIED " + MAC_A + "\n", encoding="utf-8")
    dest = tmp_path / "r"
    assert publish.main([str(out), str(dest)]) == 0
    assert (dest / "summary.md").read_text(
        encoding="utf-8"
    ) == "COPIED xx:xx:xx:xx:xx:xx\n"
    smoke = make_outdir(tmp_path, "smoke", ("kernel",))
    doc = json.loads((smoke / "kernel.json").read_text(encoding="utf-8"))
    doc["smoke"] = True
    (smoke / "kernel.json").write_text(json.dumps(doc), encoding="utf-8")
    assert publish.main([str(smoke), str(tmp_path / "s")]) == 1


# ---- round 4: compared level, extended ladders, 120 s step down, publish (QA-06) -------------

RESULTS = HERE / "results"
RUN_OF_1129 = RESULTS / "2026-11-29-fps-qa06"
KERNEL_RATE_OF_1129 = RESULTS / "2026-11-29-fps-qa06-kernel-session-rate"


def rec(
    bench: str,
    level: float,
    backend: str,
    ok: bool,
    repeat: int = 1,
    series: str = "vcpu",
) -> dict[str, Any]:
    """A record of a level that passed (it reached its offered load) or failed (it reached a tenth)."""
    run = make_run(bench, level, backend, level if ok else level / 10)
    run.update(repeat=repeat, series=series)
    return run


def ladder_runs(
    backend: str,
    passed: dict[int, set[float]],
    levels: tuple[float, ...],
    bench: str = "session_rate",
) -> list[dict[str, Any]]:
    """Records of `levels` for each repeat in `passed` (repeat to the levels that passed)."""
    return [
        rec(bench, lv, backend, lv in ok, repeat)
        for repeat, ok in passed.items()
        for lv in levels
    ]


def test_compared_level_is_the_highest_that_passed_in_every_repeat() -> None:
    levels = (50_000.0, 60_000.0, 70_000.0, 80_000.0, 90_000.0)
    runs = ladder_runs(
        "kernel",
        {1: {*levels[:3]}, 2: {*levels[:4]}, 3: {*levels[:4], 90_000.0}},
        levels,
    )
    best = report.best_levels("session_rate", runs)
    # 80k passed in two of three repeats and 90k in one: neither is the compared level.
    assert best["sustained_level"] == 70_000 and best["sustained"] == 70_000
    assert best["failed_above"] == 80_000 and best["none_passed_above"] is None
    # The best of any one repeat is the range, and is not compared.
    assert best["repeat_levels"] == [70_000, 80_000, 90_000]
    assert best["range"] == [70_000, 90_000] and best["repeats"] == 3
    # 80k and 90k each passed somewhere, so no level was failed by every repeat: top of ladder.
    assert best["top_of_ladder"] is True


def test_a_signal_exit_or_memory_bound_mark_in_one_repeat_spoils_the_level() -> None:
    levels = (50_000.0, 60_000.0)
    runs = ladder_runs("kernel", {1: {*levels}, 2: {*levels}, 3: {*levels}}, levels)
    assert report.best_levels("session_rate", runs)["sustained_level"] == 60_000
    killed = [dict(r) for r in runs]
    victim = next(r for r in killed if r["level"] == 60_000 and r["repeat"] == 2)
    victim["exit_codes"] = {
        "client": 1,
        "server": -9,
    }  # `passed` says True, the exit code says killed
    assert report.best_levels("session_rate", killed)["sustained_level"] == 50_000
    bound = [dict(r) for r in runs]
    next(r for r in bound if r["level"] == 60_000 and r["repeat"] == 3)[
        "memory_bound"
    ] = True
    best = report.best_levels("session_rate", bound)
    assert best["sustained_level"] == 50_000 and best["failed_above"] == 60_000
    assert best["memory_bound"] is True


def test_refined_rungs_must_be_repeated_as_often_as_the_ladder() -> None:
    levels = (70_000.0, 80_000.0)
    runs = ladder_runs("kernel", {1: {70_000.0}, 2: {70_000.0}, 3: {70_000.0}}, levels)
    once = rec("session_rate", 75_000, "kernel", True, 1, "refine")
    assert (
        report.best_levels("session_rate", [*runs, once])["sustained_level"] == 70_000
    )
    full = [rec("session_rate", 75_000, "kernel", True, r, "refine") for r in (1, 2, 3)]
    best = report.best_levels("session_rate", [*runs, *full])
    assert best["sustained_level"] == 75_000 and best["failed_above"] == 80_000
    one_fails = [*full[:2], rec("session_rate", 75_000, "kernel", False, 3, "refine")]
    assert (
        report.best_levels("session_rate", [*runs, *one_fails])["sustained_level"]
        == 70_000
    )


def test_next_rung_is_at_most_ten_percent_up() -> None:
    for top in (1_000, 2_500, 25_000, 100_000, 121_000, 400_000, 733_333):
        nxt = refine.next_rung(top)
        assert top < nxt <= top * 1.10 and nxt == int(nxt)
    assert refine.next_rung(100_000) == 110_000 and refine.next_rung(5) == 6


def targets_of(*cells: tuple[str, str]) -> set[tuple[str, str]]:
    return set(cells)


def test_extension_adds_one_level_per_repeat_until_a_level_that_no_repeat_passed(
    tmp_path: Path,
) -> None:
    args = qa06.parse_args(
        [str(tmp_path), "--repeat", "3", "--repeat-only", "session_rate"]
    )
    levels = (90_000.0, 100_000.0)
    runs = ladder_runs("kernel", {1: {*levels}, 2: {*levels}, 3: {*levels}}, levels)
    counts: dict[tuple[str, str], int] = {}
    timing = defs.Timing(3, 10, 2)
    batch = qa06.extension_items(
        args, runs, targets_of(("vcpu", "session_rate")), 8, timing, counts
    )
    assert [(i.level, i.repeat, i.extended, i.series, i.workers) for i in batch] == [
        (110_000, r, True, "vcpu", 8) for r in (1, 2, 3)
    ]
    assert len({i.stem for i in batch}) == 3 and counts == {("vcpu", "session_rate"): 1}
    # 110k passes in two repeats only: the ladder goes on, 10% above the highest level tried.
    runs += [rec("session_rate", 110_000, "kernel", r != 3, r) for r in (1, 2, 3)]
    batch = qa06.extension_items(
        args, runs, targets_of(("vcpu", "session_rate")), 8, timing, counts
    )
    assert [i.level for i in batch] == [121_000] * 3
    # 121k passed in no repeat: the backend has a level that no repeat passed. Done.
    runs += [rec("session_rate", 121_000, "kernel", False, r) for r in (1, 2, 3)]
    assert (
        qa06.extension_items(
            args, runs, targets_of(("vcpu", "session_rate")), 8, timing, counts
        )
        == []
    )
    best = report.best_levels("session_rate", runs)
    assert best["sustained_level"] == 100_000 and best["top_of_ladder"] is False


def test_extension_stops_at_the_cap_and_skips_what_it_must(tmp_path: Path) -> None:
    args = qa06.parse_args([str(tmp_path), "--max-extensions", "2"])
    runs = [rec("session_rate", 1_000, "kernel", True)]
    cell = targets_of(("vcpu", "session_rate"))
    counts: dict[tuple[str, str], int] = {}
    timing = defs.Timing(3, 10, 2)
    for expected in (1_100, 1_210):
        (item,) = qa06.extension_items(args, runs, cell, 8, timing, counts)
        assert item.level == expected and item.repeat == 1
        runs.append(rec("session_rate", item.level, "kernel", True))
    assert qa06.extension_items(args, runs, cell, 8, timing, counts) == []  # the cap
    assert report.best_levels("session_rate", runs)["top_of_ladder"] is True
    # A ladder that no level passed in every repeat has nothing to extend, and 0 turns it off.
    nothing = [rec("session_rate", 1_000, "kernel", False)]
    assert qa06.extension_items(args, nothing, cell, 8, timing, {}) == []
    off = qa06.parse_args([str(tmp_path), "--max-extensions", "0"])
    assert qa06.extension_items(off, runs[:1], cell, 8, timing, {}) == []
    # The one worker ladder extends with one worker, once.
    one_worker = [rec("session_rate", 100, "kernel", True, 1, "one_worker")]
    (single,) = qa06.extension_items(
        args, one_worker, targets_of(("one_worker", "session_rate")), 8, timing, {}
    )
    assert (
        single.series == "one_worker"
        and single.workers == 1
        and single.stem.endswith(".w1")
    )


def test_a_cell_at_the_top_of_its_ladder_has_no_ratio_and_no_verdict() -> None:
    def doc_of(backend: str, one_worker: bool, top: bool) -> dict[str, Any]:
        runs = []
        for series, base in (("vcpu", 1_000), ("one_worker", 100)):
            for lv in (base, 2 * base):
                for r in (1, 2):
                    runs.append(
                        rec("session_rate", lv, backend, top or lv == base, r, series)
                    )
        runs.append(steady_run(backend, 1_000, 1_000))
        return report.result_document(backend, fake_host(), runs, "t", "t")

    docs = {
        "kernel": doc_of("kernel", True, True),
        "af_xdp": doc_of("af_xdp", True, False),
    }
    summ = report.summary(docs)
    for row in (summ["rows"][0], summ["one_worker_rows"][0]):
        assert (
            row["kernel"]["top_of_ladder"] is True
            and row["af_xdp"]["top_of_ladder"] is False
        )
        assert row["af_xdp_over_kernel"] is None and row["verdict"] == "n/a"
        assert row["no_verdict_reason"] == "top of ladder"
    text = report.render_markdown(docs, summ)
    assert "(top of ladder)" in text and "n/a (top of ladder)" in text
    assert "| YES |" in text
    # Both have a level that every repeat failed: a verdict comes back.
    both = report.summary(
        {
            "kernel": doc_of("kernel", True, False),
            "af_xdp": doc_of("af_xdp", True, False),
        }
    )
    assert (
        both["rows"][0]["verdict"] == "within 10%"
        and both["one_worker_rows"][0]["verdict"] == "within 10%"
    )


def test_the_session_rate_verdict_comes_from_the_levels_held_for_120_s() -> None:
    def doc_of(backend: str, steady: list[dict[str, Any]]) -> dict[str, Any]:
        runs = [
            rec("session_rate", lv, backend, lv <= 100_000, r)
            for lv in (90_000, 100_000, 110_000)
            for r in (1, 2)
        ]
        return report.result_document(backend, fake_host(), [*runs, *steady], "t", "t")

    # Kernel holds 100k at once. AF_XDP fails at 100k, steps down, and holds 90k.
    kernel = doc_of("kernel", [steady_run("kernel", 100_000, 100_000)])
    afxdp = doc_of(
        "af_xdp",
        [
            steady_run("af_xdp", 100_000, 33_000, ratio=0.6),
            steady_run("af_xdp", 90_000, 90_000, attempt=2),
        ],
    )
    summ = report.summary({"kernel": kernel, "af_xdp": afxdp})
    row = summ["rows"][0]
    # The compared levels of the short runs are both 100k, and the verdict ignores them.
    assert (
        row["kernel"]["sustained_level"] == row["af_xdp"]["sustained_level"] == 100_000
    )
    assert row["ratio_basis"] == "held levels"
    assert (
        row["af_xdp_over_kernel"] == pytest.approx(0.9)
        and row["verdict"] == "within 10%"
    )
    assert (
        summ["held_120s"]["kernel"]["level"] == 100_000
        and summ["held_120s"]["af_xdp"]["level"] == 90_000
    )
    assert [a["passed"] for a in summ["held_120s"]["af_xdp"]["attempts"]] == [
        False,
        True,
    ]
    text = report.render_markdown({"kernel": kernel, "af_xdp": afxdp}, summ)
    assert (
        "held 90,000 sessions/s** in 1 run(s) (120 s;" in text
        and "0.90 (within 10%, held levels)" in text
    )
    # A backend with no level that holds has no verdict, and a run without a 120 s run has none either.
    failing = doc_of("af_xdp", [steady_run("af_xdp", 100_000, 33_000, ratio=0.6)])
    none = report.summary({"kernel": kernel, "af_xdp": failing})
    assert (
        none["rows"][0]["verdict"] == "n/a"
        and none["rows"][0]["no_verdict_reason"] == "no level held in its hold runs"
    )
    assert none["held_120s"]["af_xdp"]["level"] is None
    assert "no level held in its hold runs" in report.render_markdown(
        {"kernel": kernel, "af_xdp": failing}, none
    )
    bare = report.summary(
        {"kernel": doc_of("kernel", []), "af_xdp": doc_of("af_xdp", [])}
    )
    assert bare["rows"][0]["no_verdict_reason"] == "no level held in its hold runs"


def test_the_steady_run_steps_down_the_levels_that_every_repeat_passed(
    tmp_path: Path,
) -> None:
    args = qa06.parse_args([str(tmp_path), "--sustain", "120"])
    timing = defs.Timing(3, 10, 2)
    levels = (50_000.0, 60_000.0, 70_000.0, 80_000.0)
    runs = ladder_runs("kernel", {1: {*levels[:3]}, 2: {*levels[:3]}}, levels)
    runs += [rec("session_rate", 65_000, "kernel", False, r, "refine") for r in (1, 2)]
    first = qa06.steady_item(args, runs, timing, 8)
    assert first is not None and first.level == 70_000 and first.attempt == 1
    tried = [70_000.0]
    step = qa06.steady_item(args, runs, timing, 8, tried)
    # 65k failed its short run, so it is no rung to step to; the next is 60k.
    assert step is not None and step.level == 60_000 and step.attempt == 2
    assert step.stem == "session_rate-60000.steady120" and step.timing.steady == 120
    last = qa06.steady_item(args, runs, timing, 8, [70_000.0, 60_000.0, 50_000.0])
    assert last is None  # nothing is left below 50k


FAKE_CAP_AGENT = """#!/usr/bin/env python3
import json, sys
args = sys.argv[1:]
plan = json.load(open(args[args.index("--plan") + 1]))
cfg = json.load(open({cfg!r}))
offered = plan["load"]["objectiveValue"]
long_run = plan["load"]["phases"][1]["duration"] == "120s"
cap = cfg["hold_cap"] if long_run else cfg["cap"]
achieved = min(offered, cap)
failed = 0 if offered <= cap * 1.1 else int(achieved)
def line(seq, t, phase, n, final=False):
    ok = int(n)
    counters = [
        {{"metric": "sessions.attempted", "labels": {{"side": "client"}}, "count": str(ok + (failed if final else 0))}},
        {{"metric": "sessions.succeeded", "labels": {{"side": "client"}}, "count": str(ok)}},
        {{"metric": "sessions.failed", "labels": {{"side": "client", "reason": "connect_timeout"}}, "count": str(failed if final else 0)}},
        {{"metric": "sessions.succeeded", "labels": {{"side": "server"}}, "count": str(ok)}},
    ]
    return json.dumps({{"sequence": str(seq), "time": "2026-11-28T10:00:%02d.000000000Z" % t,
                       "phase": phase, "isFinal": final, "counters": counters}})
rows = [line(1, 1, "ramp_up", 0), line(2, 2, "steady", 0), line(3, 3, "steady", achieved),
        line(4, 4, "drain", achieved, True)]
sys.stdout.write("\\n".join(rows) + "\\n")
sys.stderr.write("fps-agent: verdict pass\\n")
"""


def cap_agent(tmp_path: Path, cap: float, hold_cap: float) -> Path:
    cfg = tmp_path / "cap.json"
    cfg.write_text(json.dumps({"cap": cap, "hold_cap": hold_cap}), encoding="utf-8")
    path = tmp_path / "cap-agent"
    path.write_text(FAKE_CAP_AGENT.format(cfg=str(cfg)), encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


def run_capped(
    tmp_path: Path, cap: float, hold_cap: float, *extra: str
) -> dict[str, Any]:
    out = tmp_path / "out"
    qa06.main([str(out), "--agent", str(cap_agent(tmp_path, cap, hold_cap)), "--no-net", "--workers", "2",
               "--backends", "af_xdp", "--benchmarks", "session_rate", *extra])  # fmt: skip
    doc: dict[str, Any] = json.loads((out / "af_xdp.json").read_text(encoding="utf-8"))
    return doc


def test_a_run_extends_a_ladder_that_the_backend_passes_at_its_top(
    tmp_path: Path,
) -> None:
    doc = run_capped(
        tmp_path,
        2_100,
        2_100,
        "--levels",
        "session_rate=1000,2000",
        "--repeat",
        "2",
        "--sustain",
        "0",
    )
    seen = [
        (r["level"], r["repeat"], r["passed"], r.get("extended")) for r in doc["runs"]
    ]
    assert seen == [
        (1000, 1, True, False), (2000, 1, True, False), (1000, 2, True, False), (2000, 2, True, False),
        (2200, 1, True, True), (2200, 2, True, True),  # 2,100 is above 90% of 2,200
        (2420, 1, False, True), (2420, 2, False, True),
    ]  # fmt: skip
    best = report.best_levels("session_rate", doc["runs"])
    assert best["sustained_level"] == 2200 and best["failed_above"] == 2420
    assert best["top_of_ladder"] is False and best["bracketed"] is True
    stems = {f for r in doc["runs"] for f in (r["files"]["both"][0],)}
    assert len(stems) == len(doc["runs"])  # every extension has files of its own


def test_a_ladder_that_never_fails_stops_at_the_cap_and_is_marked(
    tmp_path: Path,
) -> None:
    doc = run_capped(
        tmp_path,
        1e9,
        1e9,
        "--levels",
        "session_rate=1000",
        "--max-extensions",
        "3",
        "--sustain",
        "0",
    )
    assert [r["level"] for r in doc["runs"]] == [1000, 1100, 1210, 1331]
    assert report.best_levels("session_rate", doc["runs"])["top_of_ladder"] is True


def test_the_steady_run_steps_down_in_a_run_and_stops_after_three_more_failures(
    tmp_path: Path,
) -> None:
    sub = tmp_path / "a"
    sub.mkdir()
    doc = run_capped(
        sub,
        1e9,
        1_500,
        "--levels",
        "session_rate=1000,2000",
        "--max-extensions",
        "0",
        "--sustain",
        "120",
    )
    steady = [r for r in doc["runs"] if r["series"] == "steady"]
    assert [(r["level"], r["steady_attempt"], r["passed"]) for r in steady] == [
        (2000, 1, False), (1000, 2, True),
    ]  # fmt: skip
    held = report.held_steady(doc["runs"])
    assert held is not None and held["level"] == 1000 and len(held["attempts"]) == 2
    # Nothing holds: the first level and three more fail, and the lowest rung is never tried.
    sub = tmp_path / "b"
    sub.mkdir()
    doc = run_capped(
        sub,
        1e9,
        100,
        "--levels",
        "session_rate=1000,2000,3000,4000,5000",
        "--max-extensions",
        "0",
        "--sustain",
        "120",
    )
    steady = [r for r in doc["runs"] if r["series"] == "steady"]
    assert [r["level"] for r in steady] == [5000, 4000, 3000, 2000]
    held = report.held_steady(doc["runs"])
    assert held is not None and held["level"] is None
    assert not (
        sub / "out" / "af_xdp" / "session_rate-1000.steady120.plan.json"
    ).exists()


def test_a_refining_pass_with_no_rungs_still_runs_the_steady_level(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    prev = tmp_path / "pass1"
    prev.mkdir()
    for backend in ("kernel", "af_xdp"):
        runs = [
            rec("session_rate", lv, backend, lv <= 100_000, r)
            for lv in (100_000, 105_000)
            for r in (1, 2, 3)
        ]
        runs.append(rec("concurrency", 20_000, backend, True))
        runs.append(rec("concurrency", 21_000, backend, False))
        doc = report.result_document(backend, fake_host(), runs, "t", "t", {})
        (prev / f"{backend}.json").write_text(json.dumps(doc), encoding="utf-8")
    code = qa06.main(
        [str(tmp_path / "p2"), "--preset", "trn31", "--refine", str(prev), "--dry-run"]
    )
    printed = capsys.readouterr().out
    assert code == 0 and "no rungs" in printed
    assert "keeps its first pass" not in printed and "steady 120 s" in printed
    assert "session_rate 100000" in printed  # the steady run is at the compared level


def test_dry_run_says_what_extension_and_step_down_add(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert (
        qa06.main(
            [str(tmp_path / "o"), "--preset", "trn31", "--dry-run", "--workers", "8"]
        )
        == 0
    )
    printed = capsys.readouterr().out
    assert (
        "is extended at run time in steps of 10%, up to 8 levels of 4 ladders"
        in printed
    )
    assert (
        "steps down the measured levels, up to 3 more levels of up to 4 runs" in printed
    )
    capsys.readouterr()
    assert (
        qa06.main(
            [
                str(tmp_path / "o2"),
                "--preset",
                "trn31",
                "--dry-run",
                "--max-extensions",
                "0",
            ]
        )
        == 0
    )
    assert "extended at run time" not in capsys.readouterr().out


def test_summary_of_the_1129_run_reads_with_the_new_rules() -> None:
    docs = {
        b: json.loads((RUN_OF_1129 / f"{b}.json").read_text(encoding="utf-8"))
        for b in ("kernel", "af_xdp")
    }
    summ = report.summary(docs)
    row = next(r for r in summ["rows"] if r["benchmark"] == "session_rate")
    # The kernel passed 100k in every repeat and nothing above it ran: still the top of its ladder.
    assert (
        row["kernel"]["sustained_level"] == 100_000
        and row["kernel"]["top_of_ladder"] is True
    )
    assert (
        row["af_xdp"]["sustained_level"] == 90_000
        and row["af_xdp"]["top_of_ladder"] is False
    )
    assert (
        row["af_xdp_over_kernel"] is None
        and row["no_verdict_reason"] == "top of ladder"
    )
    # The refined rungs of that run ran once, so they are not passed in every repeat.
    conc = next(r for r in summ["rows"] if r["benchmark"] == "concurrency")
    assert (
        conc["kernel"]["sustained_level"] == 200_000
        and conc["kernel"]["failed_above"] == 218_102
    )
    assert (
        summ["held_120s"]["kernel"]["level"] == 100_000
        and summ["held_120s"]["af_xdp"]["level"] is None
    )
    text = report.render_markdown(docs, summ)
    assert (
        "no level held in its hold runs" in text
        and "held 100,000 sessions/s** in 1 run(s) (120 s;" in text
    )
    # The supplementary kernel ladder, joined, brackets the kernel limit.
    supp = json.loads((KERNEL_RATE_OF_1129 / "kernel.json").read_text(encoding="utf-8"))
    joined = publish.join_documents(
        "kernel", [(docs["kernel"], Path("main")), (supp, Path("supp"))]
    )
    best = report.best_levels("session_rate", joined["runs"])
    assert best["sustained_level"] == 110_000 and best["failed_above"] == 115_000
    assert best["top_of_ladder"] is False and len(joined["runs"]) == 65 + 21


# ---- the agent log: extra lines and extra fields (TRN-41, bug 772) -----------------------------

STACK_LINE = (
    "fps-agent: stack second 12.003 lanes 4 busy_passes 910 sleeps 22 pass_max_us 311 slow_passes 0 "
    "lane_cpu_ns 912345678 lane_runq_wait_ns 5120 syn_retransmits 3 synack_retransmits 0 new_field 7"
)
GUARD_END_772 = (
    "fps-agent: memory guard: ceiling 165000 session sides of 20 KiB (budget 3000 MiB of 3600 MiB available), "
    "peak live 4821, refused 12 (ceiling 2, memory pressure 4, process memory 6, of them accepts 3, never started 0), "
    "9 probes, least available 3400 MiB, process memory 55 MiB, process grew 21 MiB at most, refusals waiting 0 at most"
)
GUARD_CAUSE_772 = (
    "fps-agent: memory guard: refused 12 session sides (2 at the ceiling of 165,000 live sides, 4 because the "
    "host's available memory fell under 512 MiB, to 400 MiB, 6 because the process grew by its budget of 3000 MiB), "
    "so the verdict is fail whatever the criteria say"
)


def test_stack_second_lines_and_extra_log_lines_do_not_change_the_reading() -> None:
    plain = parse.parse_log(LOG)
    extra = "".join(
        f"{STACK_LINE.replace('12.003', f'{n}.000')}\nfps-agent: something new 1 2 3\n"
        for n in range(5)
    )
    noisy = parse.parse_log(extra + LOG + extra)
    assert noisy.bound == plain.bound and noisy.lanes == plain.lanes == 2
    assert (
        noisy.totals == plain.totals
        and noisy.verdict == "pass"
        and noisy.memory_guard == []
    )
    assert noisy.warnings == plain.warnings and noisy.lane_stats == plain.lane_stats
    assert noisy.stack_seconds == 10 and noisy.stack_last["new_field"] == 7
    assert (
        noisy.stack_last["syn_retransmits"] == 3
        and noisy.stack_last["second"] == 0.0 + 4.0
    )
    # A lane line with fields that a later agent adds still lands in lane_stats.
    lane = parse.parse_log(
        "fps-agent: datapath lane 2 tcp frames 5 loop_busy_passes 9 clients_syn_retransmits 4\n"
    )
    assert (
        lane.lane_stats[0]["loop_busy_passes"] == 9
        and lane.lane_stats[0]["tcp_frames"] == 5
    )


def test_the_guard_line_may_gain_fields() -> None:
    log = parse.parse_log(f"{GUARD_END_772}\n{GUARD_CAUSE_772}\n")
    assert (
        log.memory_guard[0].startswith("ceiling 165000") and len(log.memory_guard) == 2
    )
    # Only the end of run line counts as a refusal: 12 sides, and the cause line is not added again.
    assert parse.guard_refused(log.memory_guard) == 12
    f = parse.guard_figures(log.memory_guard[0])
    assert f is not None and f["peak_live"] == 4821 and f["refused"] == 12
    assert (
        f["least_available_mib"] == 3400
        and f["budget_mib"] == 3000
        and f["available_mib"] == 3600
    )
    assert parse.guard_figures(log.memory_guard[1]) is None
    mem = parse.memory_per_side({"both": log.memory_guard})
    assert mem is not None and mem["peak_live"] == 4821 and mem["refused"] == 12
    # A field inserted before the budget, and one before the peak, do not hide the figures.
    shifted = GUARD_END_772.replace("(budget", "(note x, budget").replace(
        "peak live", "new 1, peak live"
    )
    assert (
        parse.guard_figures(shifted) is not None
        and parse.guard_refused([shifted]) == 12
    )


# ---- publish: carried logs, 120 s runs, joining runs of one commit -------------------------------


def write_outdir(
    tmp_path: Path,
    name: str,
    backend: str,
    runs: list[dict[str, Any]],
    commit: str = "c0ffee",
    extra: dict[str, Any] | None = None,
) -> Path:
    """An OUTDIR with one backend document whose records name files, and the files they name."""
    out = tmp_path / name
    (out / backend).mkdir(parents=True)
    for r in runs:
        if "files" in r and "carried_from" not in r:
            for side, (jsonl, log) in r["files"].items():
                (out / backend / log).write_text(
                    f"agent {side} {r['level']:g} mac {MAC_A}\n", encoding="utf-8"
                )
                (out / backend / jsonl).write_text(
                    f'{{"side": "{side}", "mac": "{MAC_A}"}}\n', encoding="utf-8"
                )
        if "carried_from" not in r and r.get("series") in ("steady", "overload"):
            stem = r["files"]["both"][1].removesuffix(".both.log")
            (out / backend / f"{stem}.plan.json").write_text(
                '{"plan": true}\n', encoding="utf-8"
            )
    host = fake_host()
    host["sysctl_server"] = {}
    doc = report.result_document(
        backend, host, runs, f"t-{name}", "t",
        {"provenance": {"argv": ["qa06.py", name], "commit": commit}, **(extra or {})},
    )  # fmt: skip
    (out / f"{backend}.json").write_text(json.dumps(doc), encoding="utf-8")
    return out


def with_files(run: dict[str, Any], stem: str) -> dict[str, Any]:
    run["files"] = {"both": [f"{stem}.both.jsonl", f"{stem}.both.log"]}
    return run


def test_publish_carries_the_logs_of_a_first_pass_and_the_120_s_run(
    tmp_path: Path,
) -> None:
    first = write_outdir(
        tmp_path, "pass1", "af_xdp",
        [with_files(rec("session_rate", 90_000, "af_xdp", True), "session_rate-90000")],
    )  # fmt: skip
    carried = dict(
        with_files(rec("session_rate", 90_000, "af_xdp", True), "session_rate-90000")
    )
    carried["carried_from"] = str(first)
    steady = with_files(
        steady_run("af_xdp", 90_000, 90_000), "session_rate-90000.steady120"
    )
    second = write_outdir(
        tmp_path, "pass2", "af_xdp",
        [carried, with_files(rec("session_rate", 95_000, "af_xdp", False, 1, "refine"), "session_rate-95000.refine"), steady],
    )  # fmt: skip
    # pass2 has the refine and the steady files, but not the carried level's: they are in pass1.
    assert not (second / "af_xdp" / "session_rate-90000.both.log").exists()
    dest = tmp_path / "res"
    assert publish.main([str(second), str(dest)]) == 0
    logs = sorted(p.name for p in (dest / "logs" / "af_xdp").iterdir())
    assert logs == [
        "session_rate-90000.both.log", "session_rate-90000.steady120.both.log", "session_rate-95000.refine.both.log",
    ]  # fmt: skip
    assert (dest / "logs" / "af_xdp" / "session_rate-90000.both.log").read_text(
        encoding="utf-8"
    ) == ("agent both 90,000 mac xx:xx:xx:xx:xx:xx\n".replace("90,000", "90000"))
    folder = dest / publish.HOLD_DIR / "af_xdp"
    assert sorted(p.name for p in folder.iterdir()) == [
        "session_rate-90000.steady120.both.jsonl.gz", "session_rate-90000.steady120.both.log",
        "session_rate-90000.steady120.plan.json",
    ]  # fmt: skip
    snap = gzip.decompress(
        (folder / "session_rate-90000.steady120.both.jsonl.gz").read_bytes()
    ).decode()
    assert "xx:xx:xx:xx:xx:xx" in snap and MAC_A not in snap
    readme = (dest / "README.md").read_text(encoding="utf-8")
    assert "hold/" in readme and "not found" not in readme
    # When the first pass is gone, the level is named in the README and nothing is invented.
    shutil.rmtree(first)
    gone = tmp_path / "gone"
    assert publish.main([str(second), str(gone)]) == 0
    assert (
        "Agent log not found among the given directories: af_xdp/session_rate-90000.both.log"
        in (gone / "README.md").read_text(encoding="utf-8")
    )
    # Giving the first pass as a directory too finds the log, even when `carried_from` is stale.
    first = write_outdir(
        tmp_path,
        "pass1b",
        "af_xdp",
        [with_files(rec("session_rate", 90_000, "af_xdp", True), "session_rate-90000")],
    )
    both = tmp_path / "both"
    assert publish.main([str(first), str(second), str(both)]) == 0
    assert (both / "logs" / "af_xdp" / "session_rate-90000.both.log").is_file()
    assert "not found" not in (both / "README.md").read_text(encoding="utf-8")


def test_publish_joins_two_runs_of_one_backend_and_one_commit(tmp_path: Path) -> None:
    main_runs = [
        with_files(rec("session_rate", lv, "kernel", lv <= 100_000, r), f"session_rate-{lv}.r{r}")
        for lv in (90_000, 100_000) for r in (1, 2)
    ]  # fmt: skip
    supp_runs = [
        with_files(rec("session_rate", lv, "kernel", lv <= 110_000, r), f"session_rate-{lv}.s.r{r}")
        for lv in (110_000, 121_000) for r in (1, 2)
    ]  # fmt: skip
    # The supplementary run also carries a copy of the 100k level.
    copy = dict(main_runs[2], carried_from="/tmp/gone")
    a = write_outdir(tmp_path, "main", "kernel", main_runs)
    b = write_outdir(tmp_path, "supp", "kernel", [copy, *supp_runs])
    dest = tmp_path / "joined"
    assert publish.main([str(a), str(b), str(dest)]) == 0
    doc = json.loads((dest / "kernel.json").read_text(encoding="utf-8"))
    assert [(r["level"], r["repeat"]) for r in doc["runs"]] == [
        (90_000, 1), (90_000, 2), (100_000, 1), (100_000, 2),
        (110_000, 1), (110_000, 2), (121_000, 1), (121_000, 2),
    ]  # fmt: skip
    assert "carried_from" not in doc["runs"][2]  # the original stays, not the copy
    # The metrics are those of the joined records, and the summary is recomputed from them.
    assert doc["metrics"]["session_rate.sustained"]["value"] == 110_000
    assert json.loads(
        (dest / "summary.json").read_text(encoding="utf-8")
    ) == report.summary({"kernel": doc})
    assert [p["directory"] for p in doc["provenance"]["joined"]] == ["main", "supp"]
    readme = (dest / "README.md").read_text(encoding="utf-8")
    assert "joined from 2 runs of commit `c0ffee`" in readme and "`supp`" in readme
    assert len(list((dest / "logs" / "kernel").iterdir())) == 8


def test_publish_refuses_a_join_that_it_cannot_stand_behind(tmp_path: Path) -> None:
    def one(name: str, **kw: Any) -> Path:
        run = with_files(rec("session_rate", 90_000, "kernel", True), f"x-{name}")
        return write_outdir(tmp_path, name, "kernel", [run], **kw)

    other_commit = one("c2", commit="deadbeef")
    assert publish.main([str(one("c1")), str(other_commit), str(tmp_path / "d1")]) == 1
    no_commit = one("c3", commit="")
    assert (
        publish.main([str(one("c4", commit="")), str(no_commit), str(tmp_path / "d2")])
        == 1
    )
    # Two measurements of one level that neither carried from the other: no choice is made.
    assert publish.main([str(one("c5")), str(one("c6")), str(tmp_path / "d3")]) == 1
    # Another guest.
    odd = one("c7")
    doc = json.loads((odd / "kernel.json").read_text(encoding="utf-8"))
    doc["host"]["hostname"] = "elsewhere"
    doc["runs"][0]["level"] = 95_000
    (odd / "kernel.json").write_text(json.dumps(doc), encoding="utf-8")
    assert publish.main([str(one("c8")), str(odd), str(tmp_path / "d4")]) == 1
    # The same directory twice is an input error, as before.
    same = one("c9")
    assert publish.main([str(same), str(same), str(tmp_path / "d5")]) == 1


def test_publish_names_the_bug_at_every_killed_level(tmp_path: Path) -> None:
    killed = rec("session_rate", 121_000, "kernel", False)
    killed.update(
        exit_codes={"client": 1, "server": -9},
        error="the server process died from signal 9",
    )
    killed["passed"] = False
    refused = rec("session_rate", 127_000, "kernel", False)
    refused.update(failed_reasons={"connect_refused": 4})
    out = write_outdir(
        tmp_path,
        "k",
        "kernel",
        [rec("session_rate", 100_000, "kernel", True), killed, refused],
    )
    dest = tmp_path / "r"
    assert publish.main([str(out), str(dest), "--killed-bug", "#772"]) == 0
    text = (dest / "README.md").read_text(encoding="utf-8")
    lines = [ln for ln in text.splitlines() if ln.startswith("- Suspect level")]
    assert len(lines) == 2
    assert "121000" in lines[0] and lines[0].endswith("Killed: bug #772.")
    assert "Killed" not in lines[1]  # refused, not killed
    plain = tmp_path / "plain"
    assert publish.main([str(out), str(plain)]) == 0
    assert "bug #" not in (plain / "README.md").read_text(encoding="utf-8")


# ---- agent flags for measurement, diagnostic runs (AGT-32) ------------------


def test_agent_flags_parse_and_are_checked() -> None:
    base = ["out", "--dry-run", "--no-net"]
    args = qa06.parse_args(
        base
        + [
            "--backends",
            "af_xdp",
            "--agent-flag",
            "lane-spin-passes=32",
            "--agent-flag",
            "tcp-rto-ms=1000",
        ]
    )
    assert args.agent_flags == {"lane-spin-passes": "32", "tcp-rto-ms": "1000"}
    assert qa06.parse_args(base + ["--backends", "af_xdp"]).agent_flags == {}
    for bad in (
        ["--backends", "af_xdp", "--agent-flag", "spin=32"],
        ["--backends", "af_xdp", "--agent-flag", "lanes=two"],
        ["--backends", "af_xdp", "--agent-flag", "lanes=2", "--agent-flag", "lanes=3"],
        ["--backends", "kernel,af_xdp", "--agent-flag", "lanes=2"],
        ["--agent-flag", "lanes=2"],
    ):
        with pytest.raises(SystemExit):
            qa06.parse_args(base + bad)


def test_agent_argv_without_flags_is_unchanged_and_with_flags_ends_with_them() -> None:
    plain = qa06.agent_argv(Path("agent"), Path("p.json"), Path("m"), "both", 2)
    assert plain == [
        "agent",
        "run",
        "--plan",
        "p.json",
        "--modules",
        "m",
        "--side",
        "both",
        "--linger",
        "2",
    ]
    assert (
        qa06.agent_argv(Path("agent"), Path("p.json"), Path("m"), "both", 2, None, {})
        == plain
    )
    flagged = qa06.agent_argv(
        Path("agent"),
        Path("p.json"),
        Path("m"),
        "both",
        2,
        "2G",
        {"lane-spin-passes": "32"},
    )
    assert flagged[-4:] == ["--memory-limit", "2G", "--lane-spin-passes", "32"]


def test_runner_passes_agent_flags_and_marks_the_run_diagnostic(tmp_path: Path) -> None:
    script = (
        "#!/usr/bin/env python3\nimport sys\n"
        f"sys.stdout.write({run_text()!r})\n"
        "sys.stderr.write('fps-agent: argv ' + ' '.join(sys.argv[1:]) + '\\n')\n"
        "sys.stderr.write('fps-agent: verdict pass\\n')\n"
    )
    agent = tmp_path / "agent"
    agent.write_text(script, encoding="utf-8")
    agent.chmod(0o755)
    common = ["--agent", str(agent), "--no-net", "--workers", "2", "--backends", "af_xdp",
              "--benchmarks", "session_rate", "--levels", "session_rate=1000", "--max-extensions", "0"]  # fmt: skip
    out = tmp_path / "diag"
    assert qa06.main([str(out), *common, "--agent-flag", "lane-spin-passes=32"]) == 0
    doc = json.loads((out / "af_xdp.json").read_text(encoding="utf-8"))
    assert doc["diagnostic"] is True and doc["options"]["agent_flags"] == {
        "lane-spin-passes": "32"
    }
    logs = "".join(p.read_text(encoding="utf-8") for p in out.rglob("*.log"))
    assert "--lane-spin-passes 32" in logs
    md = (out / "summary.md").read_text(encoding="utf-8")
    assert md.startswith(
        "DIAGNOSTIC RUN, NOT A RESULT: agent flags lane-spin-passes=32"
    )
    summ = json.loads((out / "summary.json").read_text(encoding="utf-8"))
    assert (
        summ["diagnostic"] == {"af_xdp": {"lane-spin-passes": "32"}}
        and summ["rows"] == []
    )
    assert publish.main([str(out), str(tmp_path / "pub")]) != 0
    plain = tmp_path / "plain"
    assert qa06.main([str(plain), *common]) == 0
    doc = json.loads((plain / "af_xdp.json").read_text(encoding="utf-8"))
    assert doc["diagnostic"] is False and doc["options"]["agent_flags"] == {}
    logs = "".join(p.read_text(encoding="utf-8") for p in plain.rglob("*.log"))
    assert "--lane-spin-passes" not in logs


# ---- round 5: hold runs, overload events, offered load, overload step --------------------


def second_lines(
    server: list[float],
    phases: list[str] | None = None,
    client: list[float] | None = None,
    start: int = 0,
) -> list[parse.Snapshot]:
    """Snapshots one second apart whose server side completes `server[i]` in second i.

    Snapshot i (time `start + i`) carries the totals of the seconds before it and the
    phase `phases[i]` (steady by default), so the pair (i, i + 1) is second i.
    """
    phases = phases or ["steady"] * (len(server) + 1)
    client = client if client is not None else server
    lines = []
    srv = cli = 0.0
    for i, phase in enumerate(phases):
        counters = [
            {"metric": "sessions.attempted", "labels": {"side": "client"}, "count": str(int(cli))},
            {"metric": "sessions.succeeded", "labels": {"side": "client"}, "count": str(int(cli))},
            {"metric": "sessions.succeeded", "labels": {"side": "server"}, "count": str(int(srv))},
        ]  # fmt: skip
        t = start + i
        lines.append(
            json.dumps(
                {
                    "sequence": str(i + 1),
                    "time": f"2026-12-13T10:{t // 60:02d}:{t % 60:02d}.000000000Z",
                    "phase": phase,
                    "counters": counters,
                }
            )
        )
        if i < len(server):
            srv += server[i]
            cli += client[i]
    return parse.parse_snapshots("\n".join(lines) + "\n")


def test_three_low_seconds_in_a_row_are_an_overload_event_and_two_are_not() -> None:
    level = 1000.0
    two = [1000.0] * 10 + [800.0, 899.0] + [1000.0] * 10 + [500.0] + [1000.0] * 5
    srv = parse.server_seconds(second_lines(two), second_lines(two), level)
    assert srv["seconds"] == len(two) and srv["below"] == 3 and srv["longest"] == 2
    assert srv["event"] is False
    three = [1000.0] * 10 + [800.0, 899.0, 700.0] + [1000.0] * 10
    srv3 = parse.server_seconds(second_lines(three), second_lines(three), level)
    assert srv3["below"] == 3 and srv3["longest"] == 3 and srv3["event"] is True
    # 90% itself is not low.
    assert parse.low_seconds([900.0, 900.0, 900.0], level) == (0, 0)
    # The seconds of the ramp and the drain do not count.
    phases = ["ramp_up"] * 4 + ["steady"] * 6 + ["drain"] * 3
    ramp = [0.0, 100.0, 200.0, 300.0] + [1000.0] * 5 + [0.0, 0.0, 0.0]
    snaps = second_lines(ramp, phases)
    srv4 = parse.server_seconds(snaps, snaps, level)
    assert srv4["seconds"] == 5 and srv4["below"] == 0


def hold_record(
    server: list[float], level: float = 1000.0, **extra: Any
) -> dict[str, Any]:
    snaps = second_lines(server)
    run = steady_run("af_xdp", level, level)
    run["server_seconds"] = parse.server_seconds(snaps, snaps, level)
    run.update(extra)
    return run


def test_a_hold_run_with_three_low_seconds_in_a_row_is_not_held() -> None:
    held = hold_record([1000.0] * 20 + [100.0, 100.0] + [1000.0] * 20)
    assert report.hold_event(held, "af_xdp") == ""
    event = report.hold_event(
        hold_record([1000.0] * 20 + [100.0] * 3 + [1000.0] * 20), "af_xdp"
    )
    assert "3 seconds in a row" in event and "server side" in event
    # A run with no second of the server side shows nothing that held.
    assert "no second of the server side" in report.hold_event(
        steady_run("kernel", 1, 1), "kernel"
    )


def test_a_syn_dropped_at_a_full_backlog_marks_an_af_xdp_run_not_held() -> None:
    log = parse.parse_log(
        "fps-agent: stack second 1.000 lanes 2 hub_reset_queue_full 0 syn_dropped_backlog 0\n"
        "fps-agent: stack second 2.001 lanes 2 hub_reset_queue_full 4 syn_dropped_backlog 3\n"
        "fps-agent: stack second 3.000 lanes 2 hub_reset_queue_full 4 syn_dropped_backlog 3\n"
    )
    assert log.stack_seconds == 3
    assert log.stack_totals == {"hub_reset_queue_full": 4, "syn_dropped_backlog": 3}
    assert log.syn_drop_second == pytest.approx(2.001)
    good = [1000.0] * 30
    run = hold_record(
        good, stack_totals=log.stack_totals, syn_drop_second=log.syn_drop_second
    )
    event = report.hold_event(run, "af_xdp")
    assert "3 SYN(s) dropped at a full backlog" in event and "second 2.001" in event
    # Hub resets alone are listed, and do not make a run not held.
    resets = hold_record(
        good, stack_totals={"hub_reset_queue_full": 9, "syn_dropped_backlog": 0}
    )
    assert report.hold_event(resets, "af_xdp") == ""
    assert report.hold_row(resets)["hub_reset_queue_full"] == 9


def test_the_accept_figures_of_the_lanes_are_parsed_and_listed_in_the_hold_table() -> (
    None
):
    # TRN-46: the stack second line ends with the sessions that the lanes handed
    # to a call and the offers that found its queue full, as totals.
    log = parse.parse_log(
        "fps-agent: stack second 1.000 lanes 2 hub_reset_queue_full 0 syn_dropped_backlog 0 "
        "accept_handed 10 accept_full 0\n"
        "fps-agent: stack second 2.001 lanes 2 hub_reset_queue_full 0 syn_dropped_backlog 0 "
        "accept_handed 25 accept_full 7\n"
        "fps-agent: stack second 3.000 lanes 2 hub_reset_queue_full 0 syn_dropped_backlog 0 "
        "accept_handed 40 accept_full 7\n"
    )
    assert log.stack_totals == {
        "hub_reset_queue_full": 0,
        "syn_dropped_backlog": 0,
        "accept_handed": 40,
        "accept_full": 7,
    }
    run = hold_record([1000.0] * 30, stack_totals=log.stack_totals)
    row = report.hold_row(run)
    assert (row["accept_handed"], row["accept_full"]) == (40, 7)
    # A record from before the package has neither.
    old = report.hold_row(hold_record([1000.0] * 30, stack_totals={}))
    assert (old["accept_handed"], old["accept_full"]) == (None, None)
    # The table lists both (see the hold test with a fake agent).


def test_offer_bound_marks_a_level_whose_client_started_below_97_percent() -> None:
    plan = defs.build_plan(
        defs.BENCHMARKS["session_rate"], 1000, "af_xdp", "eth1", "eth2", 2, 2,
        defs.Timing(3, 120, 2),
    )  # fmt: skip
    planned = defs.planned_sessions(plan)
    assert planned is not None and planned == pytest.approx(1000 * (1.5 + 120 + 1))
    assert report.offer(planned, 0.97 * planned)["offer_bound"] is False
    low = report.offer(planned, 0.96 * planned)
    assert low["offer_bound"] is True and low["offered_share"] == pytest.approx(0.96)
    assert (
        report.offer(None, 10)["offer_bound"] is False
    )  # a closed loop has no plan of sessions
    conc = defs.build_plan(
        defs.BENCHMARKS["concurrency"],
        1000,
        "af_xdp",
        "eth1",
        "eth2",
        2,
        2,
        defs.Timing(),
    )
    assert defs.planned_sessions(conc) is None
    runs = [dict(steady_run("af_xdp", 1000, 1000), **low)]
    doc = report.result_document("af_xdp", fake_host(), runs, "t", "t")
    summ = report.summary({"af_xdp": doc})
    assert summ["offer"][0]["offer_bound"] is True
    assert "OFFER BOUND" in report.render_markdown({"af_xdp": doc}, summ)


def test_overload_step_phases_and_the_check_from_15_s_after_the_step() -> None:
    timing = defs.overload_timing(defs.Timing(3, 10, 2))
    assert timing.steady == 92
    plan = defs.build_plan(
        defs.BENCHMARKS["session_rate"], 1000, "af_xdp", "eth1", "eth2", 2, 2,
        timing, overload=True,
    )  # fmt: skip
    phases = plan["load"]["phases"]
    assert [(p["name"], p["duration"], p.get("startFraction"), p.get("endFraction")) for p in phases] == [
        ("ramp_up", "3s", None, 1), ("steady", "30s", 1, 1), ("step", "2s", 1.25, 1.25),
        ("recovery", "60s", 1, 1), ("drain", "2s", 1, 0),
    ]  # fmt: skip
    assert defs.planned_sessions(plan) == pytest.approx(
        1000 * (1.5 + 30 + 2.5 + 60 + 1)
    )
    # Snapshot i is labelled with the phase at elapsed i: steady 0..29, step 30..31, recovery 32..91.
    names = ["steady"] * 30 + ["step"] * 2 + ["recovery"] * 60 + ["drain"]
    level = 1000.0

    def check(dips: dict[int, float]) -> dict[str, Any]:
        rates = [
            dips.get(i, 1250.0 if 30 <= i < 32 else level)
            for i in range(len(names) - 1)
        ]
        snaps = second_lines(rates, names)
        return parse.overload_check(snaps, snaps, level, defs.OVERLOAD_RECOVER)

    calm = check({})
    # The seconds that start 15 s or more after the end of the step (snapshot 32), up to
    # the last snapshot of the recovery phase: 47 to 90.
    assert calm["returned"] is True and calm["checked"] == 44
    # Seconds below 90% in the first 15 s after the step are allowed.
    assert check({32: 0.0, 40: 0.0, 46: 500.0})["returned"] is True
    late = check({47: 899.0})
    assert late["returned"] is False and late["low"] == [15.0]
    assert check({90: 100.0})["returned"] is False
    none = parse.overload_check(
        second_lines([level] * 5), second_lines([level] * 5), level, 15
    )
    assert none["returned"] is False and "no snapshot" in none["reason"]


def test_the_af_xdp_session_rate_ladder_reaches_140000_before_extensions(
    tmp_path: Path,
) -> None:
    args = qa06.parse_args([str(tmp_path)])
    assert qa06.ladders(args, "af_xdp")["session_rate"][-1] == 140_000
    assert qa06.ladders(args, "kernel")["session_rate"][-1] == 100_000
    rungs = qa06.ladders(args, "af_xdp")["session_rate"]
    assert all(b / a - 1 <= 0.2 for a, b in pairwise(rungs))
    pinned = qa06.parse_args([str(tmp_path), "--levels", "session_rate=1000,2000"])
    assert qa06.ladders(pinned, "af_xdp")["session_rate"] == (1000, 2000)


def test_the_runner_accepts_the_lane_timer_slack_flag(tmp_path: Path) -> None:
    args = qa06.parse_args(
        [str(tmp_path), "--backends", "af_xdp", "--agent-flag", "lane-timer-slack-ns=1"]
    )
    assert args.agent_flags == {"lane-timer-slack-ns": "1"}
    argv = qa06.agent_argv(
        Path("a"), Path("p"), Path("m"), "both", 2, None, args.agent_flags
    )
    assert argv[-2:] == ["--lane-timer-slack-ns", "1"]


def test_sustain_takes_the_hold_runs(tmp_path: Path) -> None:
    assert qa06.parse_args([str(tmp_path), "--sustain", "120,600"]).hold == (120, 600)
    assert qa06.parse_args([str(tmp_path), "--sustain", "0"]).hold == ()
    assert qa06.parse_args([str(tmp_path), "--sustain", "120"]).hold == (120,)
    with pytest.raises(SystemExit):
        qa06.parse_args([str(tmp_path), "--sustain", "120,x"])
    with pytest.raises(SystemExit):
        qa06.parse_args([str(tmp_path), "--benchmarks", "none"])
    args = qa06.parse_args([str(tmp_path), "--preset", "trn31"])
    first = qa06.Item(
        "steady", "session_rate", 70_000, 1, 8, defs.Timing(3, 120, 2), hold_runs=4
    )
    items = qa06.hold_items(args, first)
    assert [(i.timing.steady, i.hold, i.stem) for i in items] == [
        (120, 1, "session_rate-70000.steady120"), (120, 2, "session_rate-70000.steady120.h2"),
        (120, 3, "session_rate-70000.steady120.h3"), (600, 4, "session_rate-70000.steady600.h4"),
    ]  # fmt: skip
    assert len({i.tag for i in items}) == 4


FAKE_HOLD_AGENT = """#!/usr/bin/env python3
import datetime, json, sys
args = sys.argv[1:]
plan = json.load(open(args[args.index("--plan") + 1]))
cfg = json.load(open({cfg!r}))
level = plan["load"]["objectiveValue"]
run_id = plan["runId"]
def pick(name, default):
    for key, value in cfg.get(name, {{}}).items():
        if run_id.endswith(key):
            return value
    return default
dips = set(pick("dips", []))
share = pick("share", 1.0)
syn = pick("syn", 0)
timeline = []
for ph in plan["load"]["phases"]:
    n = int(ph["duration"].rstrip("s"))
    a, b = ph.get("startFraction", 0), ph.get("endFraction", 0)
    for i in range(n):
        f = a if ph["shape"] == "PHASE_SHAPE_HOLD" else a + (b - a) * (i + 0.5) / n
        timeline.append((ph["name"], level * f))
t0 = datetime.datetime(2026, 12, 13, 10, 0, 0)
cli = srv = 0.0
rows = []
for i in range(len(timeline) + 1):
    phase = timeline[i][0] if i < len(timeline) else "drain"
    counters = [
        {{"metric": "sessions.attempted", "labels": {{"side": "client"}}, "count": str(int(cli * share))}},
        {{"metric": "sessions.succeeded", "labels": {{"side": "client"}}, "count": str(int(cli * share))}},
        {{"metric": "sessions.failed", "labels": {{"side": "client", "reason": "a"}}, "count": "0"}},
        {{"metric": "sessions.succeeded", "labels": {{"side": "server"}}, "count": str(int(srv * share))}},
    ]
    t = (t0 + datetime.timedelta(seconds=i)).strftime("%Y-%m-%dT%H:%M:%S.000000000Z")
    rows.append(json.dumps({{"sequence": str(i + 1), "time": t, "phase": phase,
                            "isFinal": i == len(timeline), "counters": counters}}))
    if i < len(timeline):
        cli += timeline[i][1]
        srv += timeline[i][1] * (0.5 if i in dips else 1.0)
sys.stdout.write("\\n".join(rows) + "\\n")
for s in range(1, 4):
    sys.stderr.write("fps-agent: stack second %d.000 lanes 1 hub_reset_queue_full %d syn_dropped_backlog %d accept_handed %d accept_full %d\\n"
                     % (s, 2 * s, syn if s == 3 else 0, 1000 * s, 5 * s))
sys.stderr.write("fps-agent: verdict pass\\n")
"""


def run_hold(tmp_path: Path, cfg: dict[str, Any], *extra: str) -> dict[str, Any]:
    conf = tmp_path / "hold.json"
    conf.write_text(json.dumps(cfg), encoding="utf-8")
    agent = tmp_path / "hold-agent"
    agent.write_text(FAKE_HOLD_AGENT.format(cfg=str(conf)), encoding="utf-8")
    agent.chmod(agent.stat().st_mode | stat.S_IXUSR)
    out = tmp_path / "out"
    qa06.main([str(out), "--agent", str(agent), "--no-net", "--workers", "2", "--backends", "af_xdp",
               "--benchmarks", "session_rate", "--max-extensions", "0", "--steady", "4", *extra])  # fmt: skip
    doc: dict[str, Any] = json.loads((out / "af_xdp.json").read_text(encoding="utf-8"))
    return doc


def holds(doc: dict[str, Any]) -> list[tuple[float, int, int, bool]]:
    return [
        (r["level"], r["steady_attempt"], r["hold_run"], r["passed"])
        for r in doc["runs"]
        if r["series"] == "steady"
    ]


LADDER = ("--levels", "session_rate=1000,2000", "--sustain", "120,120,120,600")


def test_the_hold_runs_hold_a_level_in_three_runs_of_120_s_and_one_of_600_s(
    tmp_path: Path,
) -> None:
    # Two low seconds in a row, twice, still hold.
    doc = run_hold(tmp_path, {"dips": {"2000-steady120-h2": [10, 11, 20, 21]}}, *LADDER)
    assert holds(doc) == [
        (2000, 1, 1, True),
        (2000, 1, 2, True),
        (2000, 1, 3, True),
        (2000, 1, 4, True),
    ]
    runs = [r for r in doc["runs"] if r["series"] == "steady"]
    assert [r["hold_seconds"] for r in runs] == [120, 120, 120, 600]
    assert (
        runs[1]["server_seconds"]["below"] == 4
        and runs[1]["server_seconds"]["longest"] == 2
    )
    assert runs[0]["stack_totals"] == {
        "hub_reset_queue_full": 6,
        "syn_dropped_backlog": 0,
        "accept_handed": 3000,
        "accept_full": 15,
    }
    held = report.held_steady(doc["runs"])
    assert (
        held is not None
        and held["level"] == 2000
        and held["attempts"][0]["planned_runs"] == 4
    )
    summ = report.summary({"af_xdp": doc})
    text = report.render_markdown({"af_xdp": doc}, summ)
    assert "held 2,000 sessions/s** in 4 run(s) (120 s, 120 s, 120 s, 600 s" in text
    assert "| Sessions handed over | Offers at a full queue |" in text
    assert (
        "| af_xdp | 2,000 | 1 | 2 | 120 | 2,000 | 0.0 | 4 | 2 | 6 | 0 | 3,000 | 15 | 100.0% | yes |"
        in text
    )


def test_a_level_stops_at_its_first_run_that_is_not_held_and_steps_down(
    tmp_path: Path,
) -> None:
    sub = tmp_path / "low"
    sub.mkdir()
    doc = run_hold(sub, {"dips": {"2000-steady120-h2": [10, 11, 12]}}, *LADDER)
    assert holds(doc) == [
        (2000, 1, 1, True), (2000, 1, 2, False),
        (1000, 2, 1, True), (1000, 2, 2, True), (1000, 2, 3, True), (1000, 2, 4, True),
    ]  # fmt: skip
    bad = next(r for r in doc["runs"] if r["series"] == "steady" and not r["passed"])
    assert "3 seconds in a row" in bad["overload_event"]
    held = report.held_steady(doc["runs"])
    assert held is not None and held["level"] == 1000
    assert [a["passed"] for a in held["attempts"]] == [False, True]
    # A SYN dropped at a full backlog in the run of 600 s stops the level there.
    sub = tmp_path / "syn"
    sub.mkdir()
    doc = run_hold(sub, {"syn": {"2000-steady600-h4": 1}}, *LADDER)
    assert holds(doc)[:4] == [
        (2000, 1, 1, True),
        (2000, 1, 2, True),
        (2000, 1, 3, True),
        (2000, 1, 4, False),
    ]
    assert report.held_steady(doc["runs"])["level"] == 1000  # type: ignore[index]


def test_the_runner_marks_offer_bound_levels_and_runs_the_overload_step(
    tmp_path: Path,
) -> None:
    cfg = {"share": {"session_rate-1000": 0.9}, "dips": {"2000-overload": [40, 41]}}
    doc = run_hold(tmp_path, cfg, *LADDER, "--overload-step")
    ladder = {r["level"]: r for r in doc["runs"] if r["series"] == "vcpu"}
    assert ladder[1000]["offer_bound"] is True and ladder[2000]["offer_bound"] is False
    assert ladder[1000]["offered_share"] == pytest.approx(0.9, abs=0.01)
    over = [r for r in doc["runs"] if r["series"] == "overload"]
    assert len(over) == 1 and over[0]["level"] == 2000 and over[0]["passed"] is True
    assert over[0]["files"]["both"][0] == "session_rate-2000.overload.both.jsonl"
    plan = json.loads(
        (
            tmp_path / "out" / "af_xdp" / "session_rate-2000.overload.plan.json"
        ).read_text()
    )
    assert [p["name"] for p in plan["load"]["phases"]] == [
        "ramp_up",
        "steady",
        "step",
        "recovery",
        "drain",
    ]
    summ = report.summary({"af_xdp": doc})
    assert summ["overload"][0]["returned"] is True
    assert "returned" in report.render_markdown({"af_xdp": doc}, summ)
    # A low second 15 s after the step: the run did not return.
    sub = tmp_path / "late"
    sub.mkdir()
    late = run_hold(
        sub, {"dips": {"2000-overload": [3 + 32 + 16]}}, *LADDER, "--overload-step"
    )
    ov = next(r for r in late["runs"] if r["series"] == "overload")
    assert ov["passed"] is False and ov["overload_step"]["low"] == [16.0]
    # With no ladder and no hold run, the overload step runs at --sustain-level.
    sub = tmp_path / "only"
    sub.mkdir()
    only = run_hold(sub, {}, "--benchmarks", "none", "--sustain", "0", "--sustain-level", "1500",
                    "--overload-step")  # fmt: skip
    assert [(r["series"], r["level"]) for r in only["runs"]] == [("overload", 1500)]


def test_publish_publishes_the_hold_runs_and_the_overload_step(tmp_path: Path) -> None:
    runs = [
        with_files(dict(steady_run("af_xdp", 90_000, 90_000), hold_run=n, hold_runs=4), stem)
        for n, stem in enumerate(
            ["session_rate-90000.steady120", "session_rate-90000.steady120.h2",
             "session_rate-90000.steady120.h3", "session_rate-90000.steady600.h4"], 1)
    ]  # fmt: skip
    over = with_files(
        make_run("session_rate", 90_000, "af_xdp", 90_000),
        "session_rate-90000.overload",
    )
    over.update(
        series="overload", overload_step={"returned": True, "checked": 45, "low": []}
    )
    out = write_outdir(tmp_path, "run", "af_xdp", [*runs, over])
    dest = tmp_path / "res"
    assert publish.main([str(out), str(dest)]) == 0
    hold = sorted(p.name for p in (dest / publish.HOLD_DIR / "af_xdp").iterdir())
    assert "session_rate-90000.steady600.h4.both.jsonl.gz" in hold and len(hold) == 12
    assert sorted(p.name for p in (dest / publish.OVERLOAD_DIR / "af_xdp").iterdir()) == [
        "session_rate-90000.overload.both.jsonl.gz", "session_rate-90000.overload.both.log",
        "session_rate-90000.overload.plan.json",
    ]  # fmt: skip
    readme = (dest / "README.md").read_text(encoding="utf-8")
    assert "hold/" in readme and "overload/" in readme


def test_the_1129_af_xdp_run_holds_an_overload_event_by_the_round_5_rule() -> None:
    folder = HERE / "results" / "2026-11-29-fps-qa06" / "steady120"
    snaps = parse.parse_snapshots(
        gzip.decompress(
            (
                folder / "af_xdp" / "session_rate-90000.steady120.both.jsonl.gz"
            ).read_bytes()
        ).decode()
    )
    srv = parse.server_seconds(snaps, snaps, 90_000)
    assert srv["event"] is True and srv["longest"] >= 3 and srv["seconds"] >= 118
    # The kernel arm reads the server process over the steady seconds of the client.
    client = parse.parse_snapshots(
        gzip.decompress(
            (
                folder / "kernel" / "session_rate-100000.steady120.client.jsonl.gz"
            ).read_bytes()
        ).decode()
    )
    server = parse.parse_snapshots(
        gzip.decompress(
            (
                folder / "kernel" / "session_rate-100000.steady120.server.jsonl.gz"
            ).read_bytes()
        ).decode()
    )
    ksrv = parse.server_seconds(server, client, 100_000)
    assert ksrv["seconds"] >= 118 and ksrv["event"] is False
    assert parse.server_seconds(client, client, 100_000)["seconds"] == 0


def test_publish_joins_a_document_that_holds_hold_runs() -> None:
    hold = [
        dict(steady_run("af_xdp", 90_000, 90_000), hold_run=n, hold_runs=4)
        for n in range(1, 5)
    ]
    host = fake_host()
    commit = {"provenance": {"commit": "c0ffee"}}
    runs = [make_run("session_rate", 90_000, "af_xdp", 90_000), *hold]
    main = report.result_document("af_xdp", host, runs, "t-main", "t", commit)
    other = [make_run("session_rate", 99_000, "af_xdp", 50_000)]
    supp = report.result_document("af_xdp", host, other, "t-supp", "t", commit)
    joined = publish.join_documents(
        "af_xdp", [(main, Path("main")), (supp, Path("supp"))]
    )
    assert len(joined["runs"]) == 6
    held = report.held_steady(joined["runs"])
    assert held is not None and held["level"] == 90_000
    assert len(held["attempts"][0]["runs"]) == 4
    # A second measurement of a hold run, such as the run of 1,800 s at the held
    # level, is refused: joined, it would enter the rate of the held level.
    after = [dict(steady_run("af_xdp", 90_000, 90_000), hold_run=1, hold_runs=1)]
    again = report.result_document("af_xdp", host, after, "t-after", "t", commit)
    with pytest.raises(publish.PublishError):
        publish.join_documents("af_xdp", [(main, Path("m")), (again, Path("a"))])


def test_a_held_level_needs_every_planned_run_and_rates_over_all_seconds() -> None:
    two = [
        dict(steady_run("af_xdp", 90_000, 90_000), hold_run=n, hold_runs=4)
        for n in (1, 2)
    ]
    held = report.held_steady(two)
    assert held is not None and held["level"] is None
    attempt = held["attempts"][0]
    assert attempt["planned_runs"] == 4 and attempt["passed"] is False
    full = [
        dict(steady_run("af_xdp", 90_000, value), hold_run=n, hold_runs=2)
        for n, value in ((1, 90_000), (2, 84_000))
    ]
    full[1]["metrics"]["steady_seconds"] = 600.0
    both = report.held_steady(full)
    assert both is not None and both["level"] == 90_000
    # (90,000 x 120 s + 84,000 x 600 s) / 720 s
    assert both["achieved"] == pytest.approx(85_000)


def test_an_overload_step_passes_only_with_no_guard_refusal_and_no_bad_exit() -> None:
    run = make_run("session_rate", 90_000, "af_xdp", 90_000)
    run.update(
        series="overload", overload_step={"returned": True, "checked": 45, "low": []}
    )
    assert report.overload_passed(run) is True
    assert report.overload_passed(dict(run, memory_bound=True)) is False
    assert report.overload_passed(dict(run, exit_codes={"both": -9})) is False
    assert report.overload_passed(dict(run, error="x")) is False
    assert report.overload_passed(dict(run, overload_step={"returned": False})) is False


def test_nofile_covers_two_million_sessions_in_every_process_and_the_host() -> None:
    # Bug 839: 2 sides x 524,288 sessions = 2^20 = the old NOFILE. T1 holds 2,000,000.
    assert 2 * 524_288 == 1_048_576
    assert qa06.NOFILE >= 2 * 2_000_000 + 65_536


def test_raise_fs_floor_lifts_nr_open_and_file_max(tmp_path: Path) -> None:
    (tmp_path / "nr_open").write_text("1048576\n")
    (tmp_path / "file-max").write_text("9223372036854775807\n")
    seen = qa06.raise_fs_floor(tmp_path, qa06.NOFILE)
    assert seen["nr_open"] == (1_048_576, qa06.NOFILE)
    assert (tmp_path / "nr_open").read_text().strip() == str(qa06.NOFILE)
    assert seen["file-max"][0] == seen["file-max"][1]  # already higher, kept


def test_host_records_file_max() -> None:
    assert "fs.file-max" in host.SYSCTLS


# ---- QA-14: concurrency opens at the T1 session rate and counts when held ----

# The SHA-256 of the plan files at cf536857, the commit before QA-14, written by the dry
# run of the test below in a clean checkout of that commit.
PLANS_BEFORE_QA14 = {
    "af_xdp/concurrency-10000.w1": "47cbfc5060b6750a65beb1f8abf33f3d41b148db4168bbca3b9a3f5cbeb9d5b7",
    "af_xdp/concurrency-100000": "0a0dbdd6dedb88a3dfe3f72981e7ec0741980b63db97fa4aa6022320dff01ceb",
    "af_xdp/concurrency-20000": "806c3f5a7cef818f9cc47a5f0df4773265173d1067a317032da9e9b7647ec47b",
    "af_xdp/concurrency-20000.w1": "7e2872d47289589793647726072c838b6a3da97ef5d8248db4510aff57542d33",
    "af_xdp/concurrency-200000": "105d714d5b683244dba0960b36b5ad5f606d225b75b5427aa7125d94f328bd38",
    "af_xdp/concurrency-2500.w1": "71b1f3b4440c76f36de43115cefa898d74f589eda159ce24fb6712e35de24f69",
    "af_xdp/concurrency-300000": "8e499c466182d464a05bb1e065f99606dd9294047b8a41e12b2f0f948c8d0a80",
    "af_xdp/concurrency-40000.w1": "67ef5d5ccf3434a1fae97d59a653a6ac5ef49b7ecba3e6b47013e3c6cf59ec88",
    "af_xdp/concurrency-5000.w1": "036e0d801261b9058c3b20d6b0208342b2d803014855350cccd10a389d94c2d8",
    "af_xdp/concurrency-50000": "10821b5f19738a4fe36b79456597e9845b6e3595b774a7f57f0d8e82bb74d087",
    "af_xdp/session_rate-10000.w1": "4a3e4fb6daf07fd6a5803aa7208c4c6aa73964b367ab47a6e95b3977596aa766",
    "af_xdp/session_rate-100000.overload": "96fb9ad5e9fd92e0a2734fe6a3cfbb17f91e8dc9c19a4c9504f70cb6c094768a",
    "af_xdp/session_rate-100000": "3484ab609ba66ba5cd9535ea7c0ad3ded136270a4b0c9d68d803e144f278c3bf",
    "af_xdp/session_rate-100000.steady120.h2": "9295feace23505c634130369e4dabf72da3407c168afe70b80dacbf42d1f8d05",
    "af_xdp/session_rate-100000.steady120.h3": "618bfc03bd33c4239c807b96b2f07bd4a506509f50f00a6fec868d5972939a33",
    "af_xdp/session_rate-100000.steady120": "5ad077078017e7d7bf44e6caea4edfe202c4efe10eff020ecb363745654ecbaf",
    "af_xdp/session_rate-100000.steady600.h4": "e8ba23d284c27911ef8158d1fea3ed8f65b8276807146f5b27ec4b94be756a59",
    "af_xdp/session_rate-110000": "6801171430a5a25225c9500c93fbf57e24c486532ba710f6f5b65878a6215697",
    "af_xdp/session_rate-120000": "afbf9ffa8f958ddeee07d61a7a781d604ec81958b291e49cd35fe4234ccb97e6",
    "af_xdp/session_rate-130000": "d57797d15e9c35c4103e361aeba9ae24b31eb1b2b1cfd9774fd4d4f0a33a83c7",
    "af_xdp/session_rate-140000": "24716f26cbf4cb20a13e43a0f328654ca90c6714668182cdf344c50f6965dffa",
    "af_xdp/session_rate-15000.w1": "a86c85d87a037a2b4bdf2895c643fa84b96ce9226f4c1c8b6072063815b13b5d",
    "af_xdp/session_rate-20000.w1": "0dd56bbc130aba89b12f6ac34f501a4bb045c17f1c228c631730492fe17f921d",
    "af_xdp/session_rate-25000.w1": "6f2210961d198e4090a3c290957f081b389b641d74e269352b0f95f9b97ea621",
    "af_xdp/session_rate-5000.w1": "cfac8651e0c901438da513fea59df2e19b04538b0424a66ac340f7240e16478b",
    "af_xdp/session_rate-50000": "682354bdddc807426b354e9e860c2530d32620e7b4d4374bb31fcaf5680a67b8",
    "af_xdp/session_rate-60000": "e3363ff9ca6580d37116c72855906d5e392a946399b9f26509bef9489726e506",
    "af_xdp/session_rate-70000": "f4fb457f77aebbe8cb2fb3b780cd70a28c99d50422fd8e9612d6ddd780ae7216",
    "af_xdp/session_rate-80000": "59e5c626e6e45fd449237a90dcc3b77ec8a673a587ac129768e48d1aaed9b502",
    "af_xdp/session_rate-90000": "3e614c70844e125d84e3b8aac21e0d4648efa2a01fc000853bec81a2a31cce1a",
    "af_xdp/throughput-16": "d9269bf3f15c545e5649aacb5ea69a1106291e67c76e813a2efe0bf42e7ba7eb",
    "af_xdp/throughput-16.w1": "f1cf74d38189da0db84a1883b8a90745e869beb56df1a89a2d2f0f6c4b57299f",
    "af_xdp/throughput-256": "e53f32fd77ee5ba3edc980557f9171a9611219455e9959abffbfc5282c91c6bf",
    "af_xdp/throughput-4.w1": "281f8888a201ebb4a3f20584299bd4469903b7dd66b2b7d1a00c78b7210e9357",
    "af_xdp/throughput-64": "9c1b37ef40fa08d27cf3f4e63725a96952e9ae905d274b36b7cf758cb3e50a88",
    "af_xdp/throughput-64.w1": "9e158574e6c885f4bd5173eaf918a1438eb7b368814f0c790425f98440d5f984",
    "af_xdp/tls-1000.w1": "91f6d6ebd5422f11a366b5e2ee3d673c3f9a71b9934a7c7f31c7e03192b3933c",
    "af_xdp/tls-10000": "880c1dcdcad3aea273f61cbd3da06b6ad28b425940ff32f753085c89e477cb4b",
    "af_xdp/tls-1500.w1": "e6cb8e69f08da73e4c76fcba02c0598f69f9db05727fe03c3a5abd48781f0a6a",
    "af_xdp/tls-19000": "7ce8a057aac8e6a94376c408974996c2455e2fca1324ad274a6e479963d90c35",
    "af_xdp/tls-2000.w1": "f7944f947da2f0cb317afb8e7c3ef91e35274a0e9aa31152f172ab456f25e15e",
    "af_xdp/tls-2500": "7c09b00b378ee3c5f32d7bdb6735afdb172a58d795a7ac4124cda091ae70cead",
    "af_xdp/tls-2500.w1": "9ca9ec0d2d2e3fa93ed757ea7d6c8272d45b9d8d543f1141dc6a93a59df67ac1",
    "af_xdp/tls-3000.w1": "157aad697fea4a647326b5e413022c26b1aa4f05987af3032c61776afd448a72",
    "kernel/concurrency-10000.w1": "2fab2494d9cbd55c22debc3b68b18ecad79c42a5c6b775c4cda0bfb037f0d80e",
    "kernel/concurrency-100000": "4776c89f526428eba5997a017325fb83e5f856552fb4082aa52fbb26dbe41eac",
    "kernel/concurrency-20000": "75bdf43c1bed9e28963151ec410adf019fa577036f73ab9c1992c1742108bb57",
    "kernel/concurrency-20000.w1": "1b3634b306809db8fb6298b2895cd9ab7e229a1bcf38aeeeb54ca2934568f920",
    "kernel/concurrency-200000": "1b7602d49278105508f6a32566621146ea6943266f252811356544e83e59ce7b",
    "kernel/concurrency-2500.w1": "25afafc69c8de7803ebc5202b88574aa3b81bd02dfaed3b2e20159fcba9c0add",
    "kernel/concurrency-300000": "2d76dc20c23b6fbf1b518cd279d3c017b197c9ed5baf4dc78481d06a83153758",
    "kernel/concurrency-40000.w1": "86224b29bb2c47d42a7dc201d4a939ab7295c9e57894b739840c5135049440b1",
    "kernel/concurrency-5000.w1": "b031b4cd39361373dfbb44937beb641402acfcd193819dd8081ca02e2cd07845",
    "kernel/concurrency-50000": "f4031abfebb608fb85f533cb2220ef914c6e94214b3e87352e0b8c0ed5e6754e",
    "kernel/session_rate-10000.w1": "d4aa0a526e90adef6e586b961632dc106ab4d375d41eb74a03552229bfa1d036",
    "kernel/session_rate-100000.overload": "83df0b98bd7c2618706742e7066f7650bb35603dc204961dc8ec6c9a58d4c76d",
    "kernel/session_rate-100000": "962ba1b27b320e9a9f7808a9e60b50c7358ce5fcca544cbd5515256419851149",
    "kernel/session_rate-100000.steady120.h2": "46b0e709875b858b13701297d0411e35cdfd62bc1efe2e24372ac5f704aa49c5",
    "kernel/session_rate-100000.steady120.h3": "27350f2b6da0ef320ff566379b6e54bf088bca42f0899eb76eadcbce5c59ee67",
    "kernel/session_rate-100000.steady120": "c716370f57ddd72bc800edaae3763d978816bf25affc93df1f8b19a55b08a778",
    "kernel/session_rate-100000.steady600.h4": "c8dab877b9e7a933d6fc59f876667be6d9cb6e07b21daf6b1e356496cc1aa9dd",
    "kernel/session_rate-15000.w1": "abf80eae6e8f1d169a6f46f1ab998a5c34a3d239f8f6b6ea7c57b85d48e953bd",
    "kernel/session_rate-20000.w1": "a414b42684ad7576ed46884e5bbc4ac328fb0b800429d6c5650b2260a0653d34",
    "kernel/session_rate-25000.w1": "d2b573eeca72a3dda2cbcbddbf900b3187eab6411623d80c81ac47b5d03ba7f6",
    "kernel/session_rate-5000.w1": "41bade10e7acf1b23241d482660c7090cf3272ec04c0f1895b595182ac23bf71",
    "kernel/session_rate-50000": "497e06b9e31d48ba5295f1d294fe2e97e7f8725f840e204ee88c04e5933592d2",
    "kernel/session_rate-60000": "1ca419f883eb90dfc70945d3fc8549adede39ede214b61725be3925a264a5413",
    "kernel/session_rate-70000": "b9fe22bed75125a3f2836e96ebf7c8320140706ae656bf1a4604e64e9e77a742",
    "kernel/session_rate-80000": "552cc22675e480541d184f29e6467246657d49f322a81800bf34e7ffdd970eaa",
    "kernel/session_rate-90000": "9fc6ecd9259e9d8f8a5fc2dd8772a71733a73f3801bd61751d4d4cda6b3d94e8",
    "kernel/throughput-16": "0dc81c0d2ea3cc038ce0a0aa40c914592b5a2c499929f4e2127dad6e662fb648",
    "kernel/throughput-16.w1": "40ce2776067ff20ec3f816dc44cec6527f77da5d3c2bc24f1b5d1aae838e1ea1",
    "kernel/throughput-256": "5e7ac52635c4a2f8b90d20099509fdd8a06ab0ec9cfc1d4d3cc8e04f3231fa26",
    "kernel/throughput-4.w1": "5005728963a625997c260f683b289a1381dde8de5f27e151990629cb73f7c91b",
    "kernel/throughput-64": "a37c99e505cf8aad4293c70a7b0ac15c384f7c2d3356f8aeab2a0169bf001e31",
    "kernel/throughput-64.w1": "8630cd24bd00add138ed567cf6afaf88a95fef5a091ead01c97320755e8aeba1",
    "kernel/tls-1000.w1": "852962db81003c89bd10ce1ac358a908050a26b4c2d801a6f9c09e0070da5880",
    "kernel/tls-10000": "504d156ca2bb719c9b919ec6df4517ecbbf0ad522382a1398d973130e2cc1624",
    "kernel/tls-1500.w1": "606820489573426b0097d46054fd301609a3c7e8d94db66933871299adb60787",
    "kernel/tls-19000": "0da20dc371911b50164aba5275703ee93b2f53e66ca74d1d1423fcd6388cc17f",
    "kernel/tls-2000.w1": "42faec485db2dcf677adfa2c0bf6e4784431d866b63d808d0baf309570cffd85",
    "kernel/tls-2500": "0ed3017d8cc0fad75e3dad9b48e8e924ca58cab3f459bce4dd58a2a7e4997e5d",
    "kernel/tls-2500.w1": "24d84698b1f3eac6b9f64c777f69fd37246ea9cd79dc1c09361856047bbdaa10",
    "kernel/tls-3000.w1": "4f80f88191391edeabf341ca88c8a7e725c2c3a9c3885e5c89c9549dca19c581",
}


def test_the_plans_of_everything_else_are_the_same_bytes_as_before(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    # A plan puts worker i on vCPU i modulo the count, so the count is fixed.
    monkeypatch.setattr(host, "vcpus", lambda: 16)
    out = tmp_path / "plans"
    code = qa06.main([
        str(out), "--preset", "trn31", "--repeat", "1", "--dry-run", "--workers", "16",
        "--client-if", "enp8s0np0", "--server-if", "enp9s0np1", "--agent", "/nonexistent",
        "--levels", "concurrency=20000,50000,100000,200000,300000",
        "--sustain-level", "100000", "--overload-step",
    ])  # fmt: skip
    assert code == 0
    found = {
        p.relative_to(out).as_posix().removesuffix(".plan.json"): hashlib.sha256(
            p.read_bytes()
        ).hexdigest()
        for p in out.glob("*/*.plan.json")
    }
    assert found == PLANS_BEFORE_QA14


@pytest.mark.parametrize(
    ("level", "ramp"),
    [(300_000, 3), (400_000, 4), (484_000, 5), (1_000_000, 10), (2_000_000, 20),
     (2_200_000, 22), (2_800_000, 28)],
)  # fmt: skip
def test_a_concurrency_level_ramps_at_the_open_rate(
    tmp_path: Path, level: int, ramp: int
) -> None:
    assert defs.CONCURRENCY_OPEN_RATE == 100_000
    assert defs.CONCURRENCY_OPEN_RATE_SOURCE == defs.T1_SOURCE
    args, items = plan_for(
        tmp_path, "--benchmarks", "concurrency", "--levels", f"concurrency={level}"
    )
    (item,) = items
    assert item.timing == defs.Timing(ramp, 10, 2)
    plan = defs.build_plan(
        defs.BENCHMARKS["concurrency"], level, "af_xdp", "a", "b", 16, 16, item.timing
    )
    assert plan["load"]["phases"][0]["duration"] == f"{ramp}s"
    assert plan["mix"][0]["params"]["hold_ms"] == (ramp + 10) * 1000
    assert qa06.estimate(args, "af_xdp", item)[0] == 4 + ramp + 12 + 2


def test_other_benchmarks_and_the_one_worker_rows_keep_their_ramp(
    tmp_path: Path,
) -> None:
    _, items = plan_for(
        tmp_path, "--preset", "trn31", "--concurrency-open-rate", "100000"
    )
    for item in items:
        if item.bench != "concurrency" or item.series == "one_worker":
            assert item.timing.ramp == 3, item
    _, fixed = plan_for(tmp_path, "--preset", "trn31", "--concurrency-open-rate", "0")
    assert {item.timing.ramp for item in fixed} == {3}


def test_a_concurrency_ramp_above_28_s_is_refused_and_ends_an_extension(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    refused = ["--benchmarks", "concurrency", "--levels", "concurrency=2900000"]
    with pytest.raises(SystemExit, match="CLIENT_GRACE"):
        plan_for(tmp_path, *refused)
    for extra in ([], ["--dry-run"]):
        with pytest.raises(SystemExit, match="CLIENT_GRACE"):
            qa06.main([str(tmp_path / "o"), "--agent", str(write_fake_agent(tmp_path)),
                       "--no-net", *refused, *extra])  # fmt: skip
    assert not list((tmp_path / "o").rglob("*.log"))
    args = qa06.parse_args([str(tmp_path)])
    top = 2_662_000.0  # the next rung is 2,928,200
    runs = [make_run("concurrency", top, "kernel", top)]
    counts: dict[tuple[str, str], int] = {}
    targets = {("vcpu", "concurrency")}
    assert qa06.extension_items(args, runs, targets, 16, defs.Timing(), counts) == []
    assert "is not extended" in capsys.readouterr().out
    assert report.best_levels("concurrency", runs)["top_of_ladder"] is True
    below = [make_run("concurrency", 2_000_000.0, "kernel", 2_000_000.0)]
    (item,) = qa06.extension_items(args, below, targets, 16, defs.Timing(), {})
    assert item.level == 2_200_000 and item.timing.ramp == 22


def held_lines(
    level: int, client: float = 1.0, server: float = 1.0, started: float = 1.0
) -> dict[str, str]:
    """The snapshot lines of both sides of a level with 3 s of ramp and 10 s steady.

    `client` and `server` are the shares of the level that each gauge holds through the
    steady phase, and `started` the share that the client had started at its first
    steady snapshot.
    """
    out = {}
    for side in ("client", "server"):
        rows = []
        for t in range(1, 15):
            phase = "ramp_up" if t < 3 else ("steady" if t < 13 else "drain")
            share = t / 3 if t < 3 else (client if side == "client" else server)
            begun = t / 3 if t < 3 else (started if t == 3 else 1.0)
            counters: list[dict[str, Any]] = [
                {"metric": "sessions.concurrent", "labels": {"side": side},
                 "gauge": level * share},
            ]  # fmt: skip
            if side == "client":
                counters.append(
                    {"metric": "sessions.attempted", "labels": {"side": side},
                     "count": str(int(level * begun))}
                )  # fmt: skip
            rows.append(
                json.dumps({"sequence": str(t), "time": f"2026-12-22T10:00:{t:02d}Z",
                            "phase": phase, "counters": counters})
            )  # fmt: skip
        out[side] = "\n".join(rows) + "\n"
    out["both"] = "".join(
        json.dumps({**json.loads(a), "counters": json.loads(a)["counters"] + json.loads(b)["counters"]}) + "\n"
        for a, b in zip(out["client"].splitlines(), out["server"].splitlines(), strict=True)
    )  # fmt: skip
    return out


def run_held(tmp_path: Path, lines: dict[str, str], *extra: str) -> dict[str, Any]:
    """A run of the concurrency level 1000 of both backends with an agent that writes `lines`."""
    conf = tmp_path / "lines.json"
    conf.write_text(json.dumps(lines), encoding="utf-8")
    agent = tmp_path / "held-agent"
    agent.write_text(
        "#!/usr/bin/env python3\nimport json, sys\n"
        "side = sys.argv[sys.argv.index('--side') + 1]\n"
        f"sys.stdout.write(json.load(open({str(conf)!r}))[side])\n",
        encoding="utf-8",
    )
    agent.chmod(agent.stat().st_mode | stat.S_IXUSR)
    out = tmp_path / "out"
    qa06.main([str(out), "--agent", str(agent), "--no-net", "--workers", "2", "--benchmarks",
               "concurrency", "--levels", "concurrency=1000", "--max-extensions", "0", *extra])  # fmt: skip
    return {
        b: json.loads((out / f"{b}.json").read_text(encoding="utf-8"))
        for b in ("kernel", "af_xdp")
    }


@pytest.mark.parametrize(
    ("shares", "held_low", "started", "passed", "offer_bound"),
    [
        ({}, 1000, 1.0, True, False),
        ({"server": 0.97}, 970, 1.0, False, False),
        # At a ramp of 3 s the ramp asked two thirds of the level one line earlier.
        ({"started": 0.60}, 1000, 0.60, False, True),
        ({"started": 0.94}, 1000, 0.94, True, False),
    ],
)
def test_a_concurrency_level_counts_only_when_the_server_side_holds_it(
    tmp_path: Path,
    shares: dict[str, float],
    held_low: int,
    started: float,
    passed: bool,
    offer_bound: bool,
) -> None:
    docs = run_held(tmp_path, held_lines(1000, **shares))
    for backend, doc in docs.items():
        (run,) = doc["runs"]
        assert run["metrics"]["peak_concurrent"] == 1000, backend
        assert run["passed"] is passed, backend
        assert run["held_low"] == pytest.approx(held_low)
        assert run["offered_share"] == pytest.approx(started)
        assert run["offer_bound"] is offer_bound
        assert run["ramp"] == 3 and run["open_rate"] == 100_000
        assert doc["diagnostic"] is False and run["diagnostic"] is False
    assert docs["kernel"]["runs"][0]["held_after_seconds"] == (
        None if shares.get("server") else 3.0
    )
    text = (tmp_path / "out" / "summary.md").read_text(encoding="utf-8")
    assert "## Concurrency: opening and holding" in text
    assert "opens at 100,000 sessions a second" in text
    assert ("(offer bound)" in text) is offer_bound
    assert "Concurrency levels stop below the 2,000,000 target" in text


def test_the_held_reading_skips_the_first_2_s_of_the_steady_phase() -> None:
    lines = held_lines(1000)
    # The lines at 3 s and 4 s are short of the level, the line at 5 s is read.
    for t, gauge, low in ((4, 500, 1000), (5, 998, 998)):
        rows = [json.loads(x) for x in lines["server"].splitlines()]
        rows[t - 1]["counters"][0]["gauge"] = gauge
        server = parse.parse_snapshots("\n".join(json.dumps(r) for r in rows))
        client = parse.parse_snapshots(lines["client"])
        assert parse.held_reading(server, client, 1000)["held_low"] == low
    run = make_run("concurrency", 1000, "kernel", 1000)
    for held, passed in ((999, True), (998.9, False), (None, False)):
        assert (
            report.level_passed("concurrency", 1000, {**run, "held_low": held})
            is passed
        )
    assert parse.held_reading([], [], 1000) == {
        "held_low": None,
        "held_after_seconds": None,
        "offered_share": None,
    }


def test_another_open_rate_marks_the_run_diagnostic(tmp_path: Path) -> None:
    docs = run_held(tmp_path, held_lines(1000), "--concurrency-open-rate", "0")
    for doc in docs.values():
        assert doc["diagnostic"] is True and doc["runs"][0]["diagnostic"] is True
        assert doc["runs"][0]["open_rate"] == 0
        assert doc["options"]["concurrency_open_rate"] == 0
    out = tmp_path / "out"
    summ = json.loads((out / "summary.json").read_text(encoding="utf-8"))
    assert summ["rows"] == [] and len(summ["concurrency"]) == 2
    text = (out / "summary.md").read_text(encoding="utf-8")
    assert text.startswith("DIAGNOSTIC RUN, NOT A RESULT: --concurrency-open-rate 0\n")
    assert publish.main([str(out), str(tmp_path / "pub")]) != 0


def test_the_stop_below_the_target_sentence_needs_levels_below_it() -> None:
    sentence = "Concurrency levels stop below"
    for level, printed in ((400_000.0, True), (2_000_000.0, False)):
        runs = [make_run("concurrency", level, "kernel", level)]
        docs = {"kernel": report.result_document("kernel", fake_host(), runs, "t", "t")}
        assert (
            sentence in report.render_markdown(docs, report.summary(docs))
        ) is printed


def test_refine_refuses_a_first_pass_that_ramped_a_level_otherwise(
    tmp_path: Path,
) -> None:
    prev = tmp_path / "pass1"
    prev.mkdir()
    runs = [make_run("concurrency", 440_000, "kernel", 440_000)]
    doc = report.result_document("kernel", fake_host(), runs, "t", "t", {})
    (prev / "kernel.json").write_text(json.dumps(doc), encoding="utf-8")
    with pytest.raises(SystemExit, match="ramped for 3 s"):
        qa06.main([
            str(tmp_path / "o"), "--refine", str(prev), "--backends", "kernel",
            "--dry-run",
        ])  # fmt: skip


def test_refine_refuses_a_first_pass_without_a_held_reading(tmp_path: Path) -> None:
    prev = tmp_path / "pass1"
    prev.mkdir()
    run = make_run("concurrency", 50_000, "kernel", 50_000)
    del run["held_low"]
    doc = report.result_document("kernel", fake_host(), [run], "t", "t", {})
    (prev / "kernel.json").write_text(json.dumps(doc), encoding="utf-8")
    with pytest.raises(SystemExit, match="no held reading"):
        qa06.main([
            str(tmp_path / "o"), "--refine", str(prev), "--backends", "kernel",
            "--dry-run",
        ])  # fmt: skip


# ---- AGT-33: the shipped agent and the shape of the overload step -------------------------


def elf(interpreter: bool, data: bytes = b"") -> bytes:
    """The header of an x86_64 ELF file with one program header, and `data` after it."""
    header = bytearray(64)
    header[:6] = b"\x7fELF\x02\x01"
    header[18:20] = (62).to_bytes(2, "little")
    header[32:40] = (64).to_bytes(8, "little")
    header[54:56] = (56).to_bytes(2, "little")
    header[56:58] = (1).to_bytes(2, "little")
    program = bytearray(56)
    program[:4] = (3 if interpreter else 1).to_bytes(4, "little")
    return bytes(header + program) + data


def test_the_default_agent_is_the_shipped_build() -> None:
    assert qa06.parse_args(["o"]).agent == (
        defs.ROOT / "target" / "x86_64-unknown-linux-musl" / "release" / "fps-agent"
    )
    release = (defs.ROOT / ".github" / "workflows" / "release.yml").read_text()
    assert qa06.BUILD_COMMAND in release


def test_the_target_of_an_agent_is_read_from_its_file(tmp_path: Path) -> None:
    for name, content, target in (
        ("musl", elf(False), host.SHIPPED_TARGET),
        ("glibc", elf(False, b"..GLIBC_TUNABLES.."), "x86_64 static glibc"),
        ("dynamic", elf(True), "x86_64 dynamically linked"),
        ("script", b"#!/bin/sh\n", "unknown"),
        ("cut", b"\x7fELF\x02\x01", "unknown"),
    ):
        path = tmp_path / name
        path.write_bytes(content)
        assert host.agent_target(path) == target, name
        warning = host.target_warning(path, target)
        assert (warning == "") == (name == "musl"), name


def test_the_records_name_the_target_and_the_allocator(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    line = "jemalloc 5.3.0, dirty decay 10000 ms, muzzy decay 0 ms"
    agent = write_fake_agent(tmp_path)
    agent.write_text(
        agent.read_text(encoding="utf-8")
        + f"sys.stderr.write('fps-agent: allocator {line}\\n')\n",
        encoding="utf-8",
    )
    out = tmp_path / "out"
    assert qa06.main([
        str(out), "--agent", str(agent), "--no-net", "--workers", "2", "--backends", "kernel",
        "--benchmarks", "session_rate", "--levels", "session_rate=1000", "--max-extensions", "0",
    ]) == 0  # fmt: skip
    assert "WARNING" in capsys.readouterr().err
    facts = {"target": "unknown", "allocator": line}
    doc = json.loads((out / "kernel.json").read_text(encoding="utf-8"))
    assert doc["host"]["agent"] == facts
    summ = json.loads((out / "summary.json").read_text(encoding="utf-8"))
    assert summ["agent"] == {"kernel": facts}
    text = (out / "summary.md").read_text(encoding="utf-8")
    assert f"allocator {line}. NOT THE SHIPPED BUILD." in text
    # A document from before has no agent record, and the summary reads it.
    del doc["host"]["agent"]
    assert report.summary({"kernel": doc})["agent"] == {}
    assert "Agent of the" not in report.render_markdown(
        {"kernel": doc}, report.summary({"kernel": doc})
    )


def test_the_overload_step_takes_its_factor_and_lengths(tmp_path: Path) -> None:
    args = qa06.parse_args([
        "o", "--overload-step", "--overload-factor", "3", "--overload-seconds", "5",
        "--overload-after", "90",
    ])  # fmt: skip
    shape = qa06.overload_shape(args)
    assert shape == defs.Overload(3.0, 5, 90)
    timing = defs.overload_timing(defs.Timing(3, 10, 2), shape)
    assert timing.steady == defs.OVERLOAD_BEFORE + 5 + 90
    phases = defs.load_phases(timing, True, shape)
    assert [(p["duration"], p.get("startFraction")) for p in phases[1:4]] == [
        (f"{defs.OVERLOAD_BEFORE}s", 1),
        ("5s", 3.0),
        ("90s", 1),
    ]
    assert qa06.overload_shape(qa06.parse_args(["o"])) == defs.Overload(1.25, 2, 60)


@pytest.mark.parametrize(
    "bad",
    [
        ["--overload-factor", "1"],
        ["--overload-factor", "nan"],
        ["--overload-seconds", "0"],
        ["--overload-after", "15"],
    ],
)
def test_the_overload_step_refuses_a_shape_that_it_cannot_judge(bad: list[str]) -> None:
    with pytest.raises(SystemExit):
        qa06.parse_args(["o", *bad])


def test_the_summary_names_the_shape_of_the_overload_step() -> None:
    run = make_run("session_rate", 1000, "af_xdp", 1000)
    run.update(
        series="overload",
        overload_step={"returned": True, "checked": 45, "low": []},
        overload_shape={"factor": 3.0, "seconds": 5, "after": 90},
    )
    docs = {
        "af_xdp": report.result_document("af_xdp", fake_host(), [run], "t", "t", {})
    }
    summ = report.summary(docs)
    row = summ["overload"][0]
    assert (row["factor"], row["step_seconds"], row["after_seconds"]) == (3.0, 5, 90)
    assert "3 times the level for 5 s, and the level for 90 s more" in (
        report.render_markdown(docs, summ)
    )
    # A record from before the options names the shape that it ran.
    del run["overload_shape"]
    old = report.summary(docs)["overload"][0]
    assert (old["factor"], old["step_seconds"], old["after_seconds"]) == (1.25, 2, 60)
