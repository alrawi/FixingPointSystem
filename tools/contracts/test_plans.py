# SPDX-License-Identifier: GPL-3.0-only
"""Tests for the agent plan checker. Run with: python3 -m pytest tools/contracts/test_plans.py"""

from __future__ import annotations

import copy
import json
import shutil
import sys
from pathlib import Path

import pytest

pytest.importorskip("google.protobuf")
pytest.importorskip("grpc_tools")

sys.path.insert(0, str(Path(__file__).parent))
import check_plans as cp

EXAMPLE = cp.PLANS / "http_dns_smoke.json"
MODULES = cp.v.EXAMPLES / "modules"


@pytest.fixture()
def plan() -> dict:
    return json.loads(EXAMPLE.read_text(encoding="utf-8"))


def errors_for(doc: dict, tmp_path: Path, modules: Path | None = MODULES) -> list[str]:
    path = tmp_path / "plan.json"
    path.write_text(json.dumps(doc), encoding="utf-8")
    report = cp.v.Report()
    cp.check_plan_file(path, report, modules)
    return [f.message for f in report.errors]


def test_examples_pass() -> None:
    assert cp.main([]) == 0


def test_example_is_canonical(plan: dict) -> None:
    assert cp.canonical(cp.parse_plan(json.dumps(plan))) == plan


def test_unknown_field_fails(plan: dict, tmp_path: Path) -> None:
    plan["workers"][0]["threads"] = 4
    assert any(
        "does not match fps.agent.v1.Plan" in m for m in errors_for(plan, tmp_path)
    )


def test_wrong_enum_fails(plan: dict, tmp_path: Path) -> None:
    plan["topology"] = "TOPOLOGY_MESH"
    assert any(
        "does not match fps.agent.v1.Plan" in m for m in errors_for(plan, tmp_path)
    )


def test_snake_case_names_are_not_canonical(plan: dict, tmp_path: Path) -> None:
    plan["plan_id"] = plan.pop("planId")
    assert any("canonical form" in m for m in errors_for(plan, tmp_path))


def test_default_values_are_not_canonical(plan: dict, tmp_path: Path) -> None:
    plan["workers"][0]["hosts"][0]["offset"] = 0
    assert any("canonical form" in m for m in errors_for(plan, tmp_path))


def test_missing_seed_fails(plan: dict, tmp_path: Path) -> None:
    del plan["seed"]
    assert any("seed is required" in m for m in errors_for(plan, tmp_path))


def test_module_digest_mismatch_fails(plan: dict, tmp_path: Path) -> None:
    mods = tmp_path / "modules"
    shutil.copytree(MODULES, mods)
    (mods / "dns" / "README.md").write_text("changed\n", encoding="utf-8")
    assert any("module dns has digest" in m for m in errors_for(plan, tmp_path, mods))


def test_module_digest_ignores_file_order(tmp_path: Path) -> None:
    a, b = tmp_path / "a", tmp_path / "b"
    for root, order in ((a, ["x", "y/z"]), (b, ["y/z", "x"])):
        for name in order:
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(name, encoding="utf-8")
    assert cp.module_tree_digest(a) == cp.module_tree_digest(b)


def test_module_digest_rejects_symlinks(tmp_path: Path) -> None:
    (tmp_path / "real").write_text("x", encoding="utf-8")
    (tmp_path / "link").symlink_to(tmp_path / "real")
    with pytest.raises(ValueError, match="symbolic link"):
        cp.module_tree_digest(tmp_path)


def test_scenario_digest_mismatch_fails(plan: dict, tmp_path: Path) -> None:
    plan["scenarios"][0]["source"] += "# edited\n"
    assert any(
        "digest does not match the source" in m for m in errors_for(plan, tmp_path)
    )


def test_invalid_scenario_source_fails(plan: dict, tmp_path: Path) -> None:
    source = plan["scenarios"][0]["source"].replace("min_bytes: 12", "min_bytes: -1", 1)
    plan["scenarios"][0]["source"] = source
    plan["scenarios"][0]["digest"] = cp.sha256_digest(source.encode())
    assert any("/source" in f for f in _paths(plan, tmp_path))


def _paths(doc: dict, tmp_path: Path) -> list[str]:
    path = tmp_path / "plan.json"
    path.write_text(json.dumps(doc), encoding="utf-8")
    report = cp.v.Report()
    cp.check_plan_file(path, report, MODULES)
    return [f.path for f in report.errors]


def test_unknown_mix_entry_fails(plan: dict, tmp_path: Path) -> None:
    plan["workers"][1]["rates"][0]["mixEntry"] = "video"
    assert any("unknown mix entry 'video'" in m for m in errors_for(plan, tmp_path))


def test_weights_must_sum_to_one(plan: dict, tmp_path: Path) -> None:
    plan["mix"][0]["weight"] = 0.5
    assert any("sum to 1" in m for m in errors_for(plan, tmp_path))


def test_overlapping_host_ranges_fail(plan: dict, tmp_path: Path) -> None:
    plan["workers"][1]["hosts"][0]["offset"] = 100
    assert any("overlaps worker 0" in m for m in errors_for(plan, tmp_path))


def test_host_range_outside_slice_fails(plan: dict, tmp_path: Path) -> None:
    plan["workers"][1]["hosts"][0]["count"] = 200
    assert any("outside the slice" in m for m in errors_for(plan, tmp_path))


def test_pool_larger_than_prefix_fails(plan: dict, tmp_path: Path) -> None:
    plan["hostPools"][0]["poolCount"] = 300
    assert any("usable addresses" in m for m in errors_for(plan, tmp_path))


def test_rate_kind_must_match_objective(plan: dict, tmp_path: Path) -> None:
    plan["load"]["objective"] = "LOAD_OBJECTIVE_CONCURRENT_SESSIONS"
    assert any("needs concurrentSessions" in m for m in errors_for(plan, tmp_path))


def test_hold_phase_needs_equal_fractions(plan: dict, tmp_path: Path) -> None:
    plan["load"]["phases"][1]["endFraction"] = 0.5
    assert any("equal start and end" in m for m in errors_for(plan, tmp_path))


def test_app_sim_needs_both_roles(plan: dict, tmp_path: Path) -> None:
    doc = copy.deepcopy(plan)
    doc["hostPools"] = [p for p in doc["hostPools"] if p["role"] == "HOST_ROLE_CLIENT"]
    assert any("app_sim needs" in m for m in errors_for(doc, tmp_path))


# DHCP slices (agent protocol 0.2.6, CON-34). Presence of dhcp4 means DHCP, and the
# prefixes and the gateway are then empty.

def dhcp_plan(plan: dict) -> dict:
    doc = copy.deepcopy(plan)
    pool = doc["hostPools"][0]
    del pool["ipv4Prefix"]
    pool["dhcp4"] = {}
    return doc


def test_dhcp_slice_without_a_prefix_passes(plan: dict, tmp_path: Path) -> None:
    doc = dhcp_plan(plan)
    assert errors_for(doc, tmp_path) == []
    assert cp.canonical(cp.parse_plan(json.dumps(doc)))["hostPools"][0]["dhcp4"] == {}


def test_slice_without_prefix_or_dhcp_fails(plan: dict, tmp_path: Path) -> None:
    doc = dhcp_plan(plan)
    del doc["hostPools"][0]["dhcp4"]
    assert any("or dhcp4" in m for m in errors_for(doc, tmp_path))


@pytest.mark.parametrize("key,value", [
    ("ipv4Prefix", "16.0.0.0/24"),
    ("ipv6Prefix", "2001:db8:10::/64"),
    ("gateway", "16.0.0.1"),
])
def test_dhcp_slice_with_a_prefix_or_gateway_fails(plan: dict, tmp_path: Path, key: str, value: str) -> None:
    doc = dhcp_plan(plan)
    doc["hostPools"][0][key] = value
    assert any(f"must not set {key}" in m for m in errors_for(doc, tmp_path))


def test_dhcp_slice_on_a_server_fails(plan: dict, tmp_path: Path) -> None:
    doc = dhcp_plan(plan)
    del doc["hostPools"][1]["ipv4Prefix"]
    doc["hostPools"][1]["dhcp4"] = {}
    assert any("only on a client slice" in m for m in errors_for(doc, tmp_path))


def test_dhcp4_is_field_13_of_host_pool_slice() -> None:
    field = _file().message_types_by_name["HostPoolSlice"].fields_by_name["dhcp4"]
    assert field.number == 13 and field.message_type.name == "Dhcp4"
    assert not _file().message_types_by_name["Dhcp4"].fields


# Agent control protocol 0.2.2 on the CON-06 shape. Agents dial the controller, so the
# controller serves the only service and the agent serves none.

GRPC_CODES = {
    "INVALID_ARGUMENT": 3,
    "NOT_FOUND": 5,
    "RESOURCE_EXHAUSTED": 8,
    "FAILED_PRECONDITION": 9,
    "UNIMPLEMENTED": 12,
    "INTERNAL": 13,
}


def _file() -> object:
    return cp.proto_pool().FindFileByName(cp.AGENT_PROTO)


def test_controller_service_is_the_only_service() -> None:
    assert list(_file().services_by_name) == ["ControllerService"]


def test_register_is_unary_and_session_is_bidirectional() -> None:
    svc = _file().services_by_name["ControllerService"]
    register, session = svc.methods_by_name["Register"], svc.methods_by_name["Session"]
    assert not register.client_streaming and not register.server_streaming
    assert session.client_streaming and session.server_streaming
    assert register.input_type.name == "RegisterRequest"
    assert session.input_type.name == "SessionRequest"
    assert session.output_type.name == "SessionResponse"


def _oneof(message: str, oneof: str) -> dict[str, str]:
    desc = cp.proto_pool().FindMessageTypeByName(f"fps.agent.v1.{message}")
    return {f.name: f.message_type.name for f in desc.oneofs_by_name[oneof].fields}


def test_agent_messages_cover_heartbeats_results_and_counters() -> None:
    assert _oneof("SessionRequest", "body") == {
        "open": "SessionOpen",
        "heartbeat": "Heartbeat",
        "result": "CommandResult",
        "snapshot": "CounterSnapshot",
    }


def test_controller_messages_cover_the_commands() -> None:
    assert _oneof("SessionResponse", "body") == {
        "heartbeat_ack": "HeartbeatAck",
        "prepare": "PrepareCommand",
        "start": "StartCommand",
        "stop": "StopCommand",
        "update_rates": "UpdateRatesCommand",
        "start_capture": "StartCaptureCommand",
        "stop_capture": "StopCaptureCommand",
        "fetch_capture": "FetchCaptureCommand",
    }
    assert _oneof("CommandResult", "result") == {
        "prepare": "PrepareResult",
        "start": "StartResult",
        "stop": "StopResult",
        "update_rates": "UpdateRatesResult",
        "start_capture": "StartCaptureResult",
        "stop_capture": "StopCaptureResult",
        "fetch_capture": "FetchCaptureResult",
    }


def test_upload_capture_is_a_client_streaming_call_with_ordered_chunks() -> None:
    svc = _file().services_by_name["ControllerService"]
    assert list(svc.methods_by_name) == ["Register", "Session", "UploadCapture"]
    upload = svc.methods_by_name["UploadCapture"]
    assert upload.client_streaming and not upload.server_streaming
    assert upload.input_type.name == "UploadCaptureRequest"
    assert upload.output_type.name == "UploadCaptureResponse"
    assert _oneof("UploadCaptureRequest", "body") == {
        "open": "UploadCaptureOpen",
        "chunk": "CaptureChunk",
        "end": "CaptureEnd",
    }
    assert _numbers("CaptureChunk") == {"offset": 1, "data": 2}


def _numbers(message: str) -> dict[str, int]:
    desc = cp.proto_pool().FindMessageTypeByName(f"fps.agent.v1.{message}")
    return {f.name: f.number for f in desc.fields}


def test_version_0_1_field_numbers_are_unchanged() -> None:
    """Versions 0.2.0, 0.2.1, and 0.2.2 only add fields, so every 0.1.0 number keeps its meaning."""
    assert {k: v for k, v in _numbers("ModuleRef").items() if v <= 5} == {
        "name": 1,
        "version": 2,
        "digest": 3,
        "signature": 4,
        "signature_key_id": 5,
    }
    assert {k: v for k, v in _numbers("SessionResponse").items() if v <= 5} == {
        "command_id": 1,
        "heartbeat_ack": 2,
        "prepare": 3,
        "start": 4,
        "stop": 5,
    }


def test_module_ref_carries_settings_as_field_6() -> None:
    desc = cp.proto_pool().FindMessageTypeByName("fps.agent.v1.ModuleRef")
    field = desc.fields_by_name["settings"]
    assert field.number == 6
    assert field.message_type.full_name == "google.protobuf.Struct"


def test_plan_with_module_settings_parses_and_round_trips(plan: dict, tmp_path: Path) -> None:
    settings = {"zone_file": "zones/example.zone", "ttl": 300, "names": ["a", "b"]}
    plan["modules"][0]["settings"] = settings
    assert errors_for(plan, tmp_path) == []
    assert cp.canonical(cp.parse_plan(json.dumps(plan))) == plan


def test_error_codes_equal_grpc_status_codes() -> None:
    enum = cp.proto_pool().FindEnumTypeByName("fps.agent.v1.ErrorCode")
    values = {v.name: v.number for v in enum.values}
    assert values.pop("ERROR_CODE_UNSPECIFIED") == 0
    assert values == {f"ERROR_CODE_{k}": n for k, n in GRPC_CODES.items()}


def test_readme_lists_every_error_code() -> None:
    readme = (cp.v.CONTRACTS / "README.md").read_text(encoding="utf-8")
    for name in GRPC_CODES:
        assert f"`ERROR_CODE_{name}`" in readme


# The backend that ran and the bound XDP mode of each port (agent protocol 0.2.7, CON-35).
# They ride on the Heartbeat, which the agent resends after every state change and which a
# reconnected agent keeps sending, so a controller learns them again after a lost session.


def _message_class(name: str) -> type:
    from google.protobuf import message_factory

    return message_factory.GetMessageClass(cp.proto_pool().FindMessageTypeByName(f"fps.agent.v1.{name}"))


def test_heartbeat_says_what_the_first_failed_sessions_saw() -> None:
    desc = cp.proto_pool().FindMessageTypeByName("fps.agent.v1.Heartbeat")
    samples = desc.fields_by_name["failure_samples"]
    assert samples.is_repeated and samples.message_type.name == "FailureSample"
    assert _numbers("FailureSample") == {
        "mix_entry": 1, "scenario": 2, "flow": 3, "side": 4, "action": 5, "reason": 6, "detail": 7, "count": 8,
    }


def test_heartbeat_carries_the_backend_that_ran_and_the_bound_mode_of_each_port() -> None:
    desc = cp.proto_pool().FindMessageTypeByName("fps.agent.v1.Heartbeat")
    assert _numbers("Heartbeat") == {
        "sequence": 1,
        "state": 2,
        "plan_id": 3,
        "phase": 4,
        "agent_time": 5,
        "message": 6,
        "run_backend": 7,
        "run_ports": 8,
        "failure_samples": 9,
    }
    assert desc.fields_by_name["run_backend"].enum_type.full_name == "fps.agent.v1.Backend"
    ports = desc.fields_by_name["run_ports"]
    assert ports.is_repeated and ports.message_type.name == "RunPort"
    assert _numbers("RunPort") == {"name": 1, "interface_name": 2, "xdp_mode": 3}
    run_port = cp.proto_pool().FindMessageTypeByName("fps.agent.v1.RunPort")
    assert run_port.fields_by_name["xdp_mode"].enum_type.full_name == "fps.agent.v1.XdpMode"


def test_heartbeat_reports_a_kernel_fallback_and_an_af_xdp_run() -> None:
    heartbeat, run_port = _message_class("Heartbeat"), _message_class("RunPort")
    pool = cp.proto_pool()
    backend = {v.name: v.number for v in pool.FindEnumTypeByName("fps.agent.v1.Backend").values}
    mode = {v.name: v.number for v in pool.FindEnumTypeByName("fps.agent.v1.XdpMode").values}

    fell_back = heartbeat(sequence=7, plan_id="r1/a1", run_backend=backend["BACKEND_KERNEL"])
    fell_back.run_ports.extend(
        run_port(name=n, interface_name=i) for n, i in (("client0", "eth1"), ("server0", "eth2"))
    )
    back = heartbeat.FromString(fell_back.SerializeToString())
    assert back.run_backend == backend["BACKEND_KERNEL"]
    assert [p.xdp_mode for p in back.run_ports] == [mode["XDP_MODE_UNSPECIFIED"]] * 2

    af_xdp = heartbeat(run_backend=backend["BACKEND_AF_XDP"])
    af_xdp.run_ports.extend(
        [
            run_port(name="client0", interface_name="eth1", xdp_mode=mode["XDP_MODE_ZERO_COPY"]),
            run_port(name="server0", interface_name="eth2", xdp_mode=mode["XDP_MODE_NATIVE"]),
        ]
    )
    back = heartbeat.FromString(af_xdp.SerializeToString())
    assert back.run_backend == backend["BACKEND_AF_XDP"]
    assert [(p.name, p.interface_name, p.xdp_mode) for p in back.run_ports] == [
        ("client0", "eth1", mode["XDP_MODE_ZERO_COPY"]),
        ("server0", "eth2", mode["XDP_MODE_NATIVE"]),
    ]


def test_heartbeat_of_an_agent_before_0_2_7_reads_as_not_reported() -> None:
    heartbeat = _message_class("Heartbeat")
    old = heartbeat(sequence=3, plan_id="r1/a1", phase="ramp")
    back = heartbeat.FromString(old.SerializeToString())
    assert back.run_backend == 0 and len(back.run_ports) == 0


def test_the_agent_protocol_version_is_the_same_in_the_proto_header_buf_yaml_and_readme() -> None:
    proto = (cp.v.CONTRACTS / "proto" / "fps" / "agent" / "v1" / "agent.proto").read_text(encoding="utf-8")
    buf = (cp.v.CONTRACTS / "proto" / "buf.yaml").read_text(encoding="utf-8")
    readme = (cp.v.CONTRACTS / "README.md").read_text(encoding="utf-8")
    assert "contract version 0.2.16." in proto and "contract version 0.2.16." in buf
    assert "Agent control protocol 0.2.16 " in readme and "the agent protocol 0.2.16," in readme


# The place of an agent among the agents of its run (agent protocol 0.2.8, CON-37).


def test_plan_carries_the_agent_index_as_a_uint32_in_field_19() -> None:
    from google.protobuf.descriptor import FieldDescriptor

    field = cp.proto_pool().FindMessageTypeByName("fps.agent.v1.Plan").fields_by_name["agent_index"]
    assert field.number == 19
    assert field.type == FieldDescriptor.TYPE_UINT32


def test_plan_without_an_agent_index_reads_0_and_writes_none(plan: dict) -> None:
    assert "agentIndex" not in plan
    parsed = cp.parse_plan(json.dumps(plan))
    assert parsed.agent_index == 0
    assert "agentIndex" not in cp.canonical(parsed)
    explicit = cp.parse_plan(json.dumps({**plan, "agentIndex": 0}))
    assert "agentIndex" not in cp.canonical(explicit)


def test_plan_with_an_agent_index_round_trips_as_a_number(plan: dict, tmp_path: Path) -> None:
    doc = {**plan, "agentIndex": 2}
    parsed = cp.parse_plan(json.dumps(doc))
    assert parsed.agent_index == 2
    written = cp.canonical(parsed)
    assert written == doc
    assert '"agentIndex": 2' in json.dumps(written)
    assert type(parsed).FromString(parsed.SerializeToString()).agent_index == 2
    assert errors_for(doc, tmp_path) == []


# A pool that other agents run (agent protocol 0.2.9, CON-41, and 0.2.10, bug #1006). A slice
# of count 0 lists no host of this agent: the clients dial the indices 0 to poolCount - 1 of a
# server slice, and the servers answer those of a client slice.

SPLIT_CLIENT = cp.PLANS / "split_client.json"
SPLIT_SERVER = cp.PLANS / "split_server.json"
PINNED_B = cp.v.CONTRACTS.parent / "controller" / "internal" / "compiler" / "testdata" / "pinned_port" / "agent-b.json"


def _clients_only(plan: dict) -> dict:
    """The example plan with its server pool served by other agents."""
    doc = copy.deepcopy(plan)
    del doc["hostPools"][1]["count"]
    for worker in doc["workers"]:
        worker["hosts"] = [h for h in worker["hosts"] if h["pool"] != "servers"]
    return doc


def _servers_only(plan: dict) -> dict:
    """The example plan of an agent that only runs servers: no client slice and no rate."""
    doc = copy.deepcopy(plan)
    doc["ports"] = [p for p in doc["ports"] if p["name"] == "server0"]
    doc["hostPools"] = [p for p in doc["hostPools"] if p["role"] == "HOST_ROLE_SERVER"]
    for entry in doc["mix"]:
        del entry["clientPool"]
    for worker in doc["workers"]:
        worker["hosts"] = [h for h in worker["hosts"] if h["pool"] == "servers"]
        del worker["rates"]
    return doc


def test_server_slice_of_count_0_passes(plan: dict, tmp_path: Path) -> None:
    assert errors_for(_clients_only(plan), tmp_path) == []


def _with_remote_clients(tmp: dict) -> dict:
    """The plan of the servers' agent, with the client pool that dials it from other agents."""
    doc = _servers_only(tmp)
    doc["hostPools"].append({
        "name": "clients", "port": "server0", "role": "HOST_ROLE_CLIENT",
        "ipv4Prefix": "198.18.1.0/24", "poolCount": 100, "macBase": "02:00:10:00:00:01",
    })
    return doc


def test_a_client_slice_of_count_0_passes(plan: dict, tmp_path: Path) -> None:
    assert errors_for(_with_remote_clients(plan), tmp_path) == []


@pytest.mark.parametrize(
    ("key", "value", "text"),
    [("offset", 1, "offset 0"), ("poolCount", 0, "poolCount")],
)
def test_a_client_slice_of_count_0_has_the_rules_of_a_server_slice(
    plan: dict, tmp_path: Path, key: str, value: int, text: str
) -> None:
    doc = _with_remote_clients(plan)
    doc["hostPools"][-1][key] = value
    assert any("host pool 'clients'" in m and text in m for m in errors_for(doc, tmp_path))


def test_a_client_slice_of_count_0_takes_no_worker_range(plan: dict, tmp_path: Path) -> None:
    doc = _with_remote_clients(plan)
    doc["workers"][0]["hosts"].append({"pool": "clients", "count": 1})
    assert any("no host range" in m for m in errors_for(doc, tmp_path))


def test_an_entry_that_names_a_client_slice_of_count_0_fails(plan: dict, tmp_path: Path) -> None:
    doc = _with_remote_clients(plan)
    doc["mix"][0]["clientPool"] = "clients"
    assert any(
        "host pool 'clients'" in m and "leave clientPool empty" in m
        for m in errors_for(doc, tmp_path)
    )


def test_dhcp4_on_a_client_slice_of_count_0_fails(plan: dict, tmp_path: Path) -> None:
    doc = _with_remote_clients(plan)
    del doc["hostPools"][-1]["ipv4Prefix"]
    doc["hostPools"][-1]["dhcp4"] = {}
    assert any(
        "host pool 'clients'" in m and "dhcp4" in m for m in errors_for(doc, tmp_path)
    )


def test_a_client_slice_of_count_0_is_no_client_pool_for_a_rate(plan: dict, tmp_path: Path) -> None:
    doc = _with_remote_clients(plan)
    doc["workers"][0]["rates"] = [{"mixEntry": "web_get", "sessionsPerSecond": 1}]
    assert any("app_sim needs" in m for m in errors_for(doc, tmp_path))


def test_count_0_with_a_worker_range_fails(plan: dict, tmp_path: Path) -> None:
    del plan["hostPools"][1]["count"]
    plan["workers"][1]["hosts"] = plan["workers"][1]["hosts"][:1]
    assert any(
        "host pool 'servers'" in m and "no host range" in m
        for m in errors_for(plan, tmp_path)
    )


def test_count_0_with_an_offset_fails(plan: dict, tmp_path: Path) -> None:
    doc = _clients_only(plan)
    doc["hostPools"][1]["offset"] = 1
    assert any(
        "host pool 'servers'" in m and "offset 0" in m for m in errors_for(doc, tmp_path)
    )


def test_count_0_of_an_empty_pool_fails(plan: dict, tmp_path: Path) -> None:
    doc = _clients_only(plan)
    del doc["hostPools"][1]["poolCount"]
    assert any(
        "host pool 'servers'" in m and "poolCount" in m for m in errors_for(doc, tmp_path)
    )


def test_count_0_keeps_the_address_rule(plan: dict, tmp_path: Path) -> None:
    doc = _clients_only(plan)
    doc["hostPools"][1]["poolCount"] = 300
    assert any("usable addresses" in m for m in errors_for(doc, tmp_path))


def test_servers_only_plan_without_rates_passes(plan: dict, tmp_path: Path) -> None:
    assert errors_for(_servers_only(plan), tmp_path) == []


def test_plan_without_a_client_slice_and_with_a_rate_fails(plan: dict, tmp_path: Path) -> None:
    doc = _servers_only(plan)
    doc["workers"][0]["rates"] = [{"mixEntry": "web_get", "sessionsPerSecond": 1}]
    assert any("app_sim needs" in m for m in errors_for(doc, tmp_path))


def test_plan_without_a_client_slice_and_without_a_server_host_fails(plan: dict, tmp_path: Path) -> None:
    doc = _servers_only(plan)
    del doc["hostPools"][0]["count"]
    for worker in doc["workers"]:
        worker["hosts"] = []
        del worker["hosts"]
    assert any("app_sim needs" in m for m in errors_for(doc, tmp_path))


def test_plan_of_the_second_agent_of_issue_910_passes(tmp_path: Path) -> None:
    """The client port is pinned to the other agent, so this one only runs servers."""
    doc = json.loads(PINNED_B.read_text(encoding="utf-8"))
    doc["ports"] = [p for p in doc["ports"] if p["name"] == "web0"]
    doc["hostPools"] = [p for p in doc["hostPools"] if p["name"] == "web"]
    for entry in doc["mix"]:
        entry.pop("clientPool", None)
    for worker in doc["workers"]:
        worker["hosts"] = [h for h in worker["hosts"] if h["pool"] == "web"]
        worker.pop("rates", None)
    assert errors_for(doc, tmp_path) == []


def test_split_examples_are_the_two_plans_of_one_test(tmp_path: Path) -> None:
    client = json.loads(SPLIT_CLIENT.read_text(encoding="utf-8"))
    server = json.loads(SPLIT_SERVER.read_text(encoding="utf-8"))
    for key in ("runId", "testName", "engineApi", "seed", "topology", "backend",
                "modules", "scenarios", "load", "warmup", "criteria"):
        assert client[key] == server[key], key
    assert (client["agentId"], server["agentId"]) == ("agent-a", "agent-b")
    assert (client.get("agentIndex", 0), server["agentIndex"]) == (0, 1)
    assert client["engineApi"] == "0.2.10"

    def without(items: list[dict], *keys: str) -> list[dict]:
        return [{k: v for k, v in item.items() if k not in keys} for item in items]

    assert without(client["mix"], "clientPool") == without(server["mix"], "clientPool")
    assert all("clientPool" not in e for e in server["mix"])
    pools = {p["name"]: p for p in client["hostPools"]}
    servers, clients = server["hostPools"]
    assert clients["role"] == "HOST_ROLE_CLIENT" and clients["port"] == "server0"
    assert "count" not in clients and "offset" not in clients
    assert without([pools[clients["name"]]], "port", "count") == without([clients], "port")
    assert servers["role"] == "HOST_ROLE_SERVER" and servers["count"] == servers["poolCount"]
    assert "count" not in pools[servers["name"]] and "offset" not in pools[servers["name"]]
    assert without([pools[servers["name"]]], "port") == without([servers], "port", "count")
    assert all("rates" in w for w in client["workers"])
    assert all("rates" not in w for w in server["workers"])
