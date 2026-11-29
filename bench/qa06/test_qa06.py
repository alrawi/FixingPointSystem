# SPDX-License-Identifier: GPL-3.0-only
"""Unit and component tests of the QA-06 runner. They run no benchmark."""

from __future__ import annotations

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
    run["passed"] = report.level_passed(bench, level, run)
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
    ]
    afxdp_runs = [
        make_run("throughput", 16, "af_xdp", 5.0),
        make_run("session_rate", 25000, "af_xdp", 24900),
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
    assert b["concurrency"].levels == (20_000, 50_000, 100_000, 200_000, 400_000)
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
        and sum(1 for i in only if i.bench == "concurrency") == 5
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
    assert (
        best["sustained_level"] == 80_000
        and best["failed_above"] == 90_000
        and best["bracketed"] is True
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
        and args.sustain == 120
        and args.one_worker
    )
    assert len(items) == 3 + 3 + 18 + 5 + 15 + 5 + 3 + 5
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
    assert "kernel: 58 levels" in printed and "af_xdp: 58 levels" in printed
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
                      "--benchmarks", "session_rate", "--levels", "session_rate=1000", "--memory-limit", "2G"])  # fmt: skip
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
        assert it.series == "refine" and it.repeat == 1 and it.workers == 8
        by_bench.setdefault(it.bench, []).append(it.level)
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


def test_refined_rungs_decide_the_levels_but_not_the_repeat_range() -> None:
    runs = [
        make_run("session_rate", 70_000, "kernel", 70_000),
        make_run("session_rate", 80_000, "kernel", 10_000),
    ]
    rung = dict(make_run("session_rate", 75_000, "kernel", 75_000), series="refine")
    rung_fail = dict(make_run("session_rate", 77_500, "kernel", 1_000), series="refine")
    best = report.best_levels("session_rate", [*runs, rung, rung_fail])
    assert best["sustained_level"] == 75_000 and best["failed_above"] == 77_500
    assert best["range"] == [70_000, 70_000] and best["repeat_sustained"] == [70_000]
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
    assert "one_worker" not in printed and "repeat 2" not in printed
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
