# SPDX-License-Identifier: GPL-3.0-only
"""Unit and component tests of the QA-06 runner. They run no benchmark."""

from __future__ import annotations

import json
import os
import shutil
import stat
import sys
from pathlib import Path
from typing import Any

import pytest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent))

import compare
import qa06
import qa06_defs as defs
import qa06_host as host
import qa06_net as net
import qa06_parse as parse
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
        and "does not print the splitter counters" in text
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
