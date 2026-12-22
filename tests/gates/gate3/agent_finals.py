# SPDX-License-Identifier: GPL-3.0-only
"""Write the final counters of every agent from its own control messages.

multiagent.sh records the plain gRPC traffic between the agents and the
controller and pipes the message bytes that tshark finds in the agent to
controller direction, in hexadecimal, to this script:

    tshark ... -T fields -e grpc.message_data | python3 -I agent_finals.py OUT_DIR RUN_ID

The script decodes each ``fps.agent.v1.SessionRequest`` and keeps the final
counter snapshot of each plan of the run, which an agent sends as a snapshot
and again in the result of the stop command. It writes one
``OUT_DIR/AGENT.final.json`` per agent. The counters therefore come from the
agents and not from the controller whose sums the gate checks.
"""

from __future__ import annotations

import json
import struct
import sys
from collections.abc import Iterable, Iterator
from pathlib import Path
from typing import Any

# Field numbers of contracts/proto/fps/agent/v1/agent.proto.
REQUEST_RESULT, REQUEST_SNAPSHOT = 3, 4
RESULT_STOP = 5
STOP_FINAL_SNAPSHOT = 2
SNAPSHOT_PLAN, SNAPSHOT_SEQUENCE, SNAPSHOT_FINAL, SNAPSHOT_COUNTERS = 1, 2, 7, 8
COUNTER_METRIC, COUNTER_LABELS, COUNTER_COUNT, COUNTER_GAUGE = 1, 2, 3, 4

Field = tuple[int, int, Any]


class DecodeError(Exception):
    """A message is not valid protobuf, or two final snapshots differ."""


def varint(data: bytes, pos: int) -> tuple[int, int]:
    """Read one varint and return it with the position after it."""
    value = shift = 0
    while pos < len(data) and shift < 70:
        byte = data[pos]
        pos += 1
        value |= (byte & 0x7F) << shift
        if byte < 0x80:
            return value, pos
        shift += 7
    raise DecodeError("truncated varint")


def fields(data: bytes) -> Iterator[Field]:
    """Yield the number, wire type, and value of every field of a message."""
    pos = 0
    while pos < len(data):
        key, pos = varint(data, pos)
        number, wire = key >> 3, key & 7
        value: Any
        if wire == 0:
            value, pos = varint(data, pos)
        else:
            if wire == 2:
                size, pos = varint(data, pos)
            elif wire in (1, 5):
                size = 8 if wire == 1 else 4
            else:
                raise DecodeError(f"wire type {wire}")
            value, pos = data[pos : pos + size], pos + size
            if len(value) != size:
                raise DecodeError("truncated field")
        yield number, wire, value


def sub(data: bytes, number: int) -> bytes | None:
    """Return the last length delimited field of the number, or None."""
    found = None
    for n, wire, value in fields(data):
        if n == number and wire == 2:
            found = value
    return found


def counter(data: bytes) -> dict[str, Any]:
    """Decode one CounterValue."""
    out: dict[str, Any] = {"metric": "", "labels": {}}
    for number, wire, value in fields(data):
        if number == COUNTER_METRIC and wire == 2:
            out["metric"] = value.decode()
        elif number == COUNTER_LABELS and wire == 2:
            pair = {n: v.decode() for n, w, v in fields(value) if w == 2}
            out["labels"][pair.get(1, "")] = pair.get(2, "")
        elif number == COUNTER_COUNT and wire == 0:
            out["count"] = value
        elif number == COUNTER_GAUGE and wire == 1:
            out["gauge"] = struct.unpack("<d", value)[0]
    return out


def snapshot(data: bytes) -> dict[str, Any]:
    """Decode one CounterSnapshot."""
    out: dict[str, Any] = {
        "plan_id": "",
        "sequence": 0,
        "is_final": False,
        "counters": [],
    }
    for number, wire, value in fields(data):
        if number == SNAPSHOT_PLAN and wire == 2:
            out["plan_id"] = value.decode()
        elif number == SNAPSHOT_SEQUENCE and wire == 0:
            out["sequence"] = value
        elif number == SNAPSHOT_FINAL and wire == 0:
            out["is_final"] = bool(value)
        elif number == SNAPSHOT_COUNTERS and wire == 2:
            out["counters"].append(counter(value))
    return out


def snapshots_of(message: bytes) -> Iterator[dict[str, Any]]:
    """Yield the counter snapshots that one SessionRequest carries."""
    direct = sub(message, REQUEST_SNAPSHOT)
    if direct is not None:
        yield snapshot(direct)
    result = sub(message, REQUEST_RESULT)
    stop = sub(result, RESULT_STOP) if result is not None else None
    final = sub(stop, STOP_FINAL_SNAPSHOT) if stop is not None else None
    if final is not None:
        yield snapshot(final)


def finals(lines: Iterable[str], run_id: str) -> dict[str, dict[str, Any]]:
    """Return the final snapshot of each agent of the run, by agent id."""
    out: dict[str, dict[str, Any]] = {}
    prefix = run_id + "/"
    for line in lines:
        for chunk in line.strip().split(","):
            if not chunk:
                continue
            # Other calls of the agent service share the port, so a message
            # that is not a SessionRequest of this run is passed over.
            try:
                found = list(snapshots_of(bytes.fromhex(chunk.replace(":", ""))))
            except (DecodeError, ValueError):
                continue
            for snap in found:
                plan = snap["plan_id"]
                if not snap["is_final"] or not plan.startswith(prefix):
                    continue
                agent = plan[len(prefix) :]
                if agent in out and out[agent]["counters"] != snap["counters"]:
                    raise DecodeError(f"agent {agent} sent two different finals")
                out[agent] = {"agent_id": agent, **snap}
    return out


def main(argv: list[str]) -> int:
    """Run the command line interface."""
    if len(argv) != 2:
        print("usage: agent_finals.py OUT_DIR RUN_ID", file=sys.stderr)
        return 2
    out = Path(argv[0])
    out.mkdir(parents=True, exist_ok=True)
    try:
        found = finals(sys.stdin, argv[1])
    except DecodeError as e:
        print(f"agent_finals.py: {e}", file=sys.stderr)
        return 1
    for agent, doc in found.items():
        if "/" in agent or agent.startswith("."):
            continue
        (out / f"{agent}.final.json").write_text(
            json.dumps(doc, indent=1) + "\n", encoding="utf-8"
        )
    print(f"agent_finals.py: final counters of {len(found)} agents", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
