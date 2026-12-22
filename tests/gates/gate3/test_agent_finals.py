# SPDX-License-Identifier: GPL-3.0-only
"""Unit tests of the decoder of the agents' final counters."""

from __future__ import annotations

import struct

import agent_finals as a
import pytest


def varint(n: int) -> bytes:
    out = bytearray()
    while n >= 0x80:
        out.append(n & 0x7F | 0x80)
        n >>= 7
    out.append(n)
    return bytes(out)


def num(field: int, value: int) -> bytes:
    return varint(field << 3) + varint(value)


def raw(field: int, value: bytes) -> bytes:
    return varint(field << 3 | 2) + varint(len(value)) + value


def snap(plan: str, count: int, final: bool = True) -> bytes:
    label = raw(1, b"side") + raw(2, b"client")
    counter = raw(1, b"bytes.rx") + raw(2, label) + num(3, count)
    gauge = raw(1, b"g") + varint(4 << 3 | 1) + struct.pack("<d", 1.5)
    head = raw(1, plan.encode()) + num(2, 9) + num(7, int(final))
    return head + raw(8, counter) + raw(8, gauge)


def test_snapshot_and_stop_result_of_each_agent() -> None:
    sent = raw(4, snap("r/x", 1 << 40))
    stopped = raw(3, num(1, 2) + raw(5, num(1, 1) + raw(2, snap("r/y", 7))))
    lines = [f"{sent.hex()},{stopped.hex()}\n", "", "zz\n"]
    got = a.finals(lines, "r")
    assert set(got) == {"x", "y"}
    assert got["x"]["counters"] == [
        {"metric": "bytes.rx", "labels": {"side": "client"}, "count": 1 << 40},
        {"metric": "g", "labels": {}, "gauge": 1.5},
    ]


def test_other_runs_and_interim_snapshots_are_passed_over() -> None:
    lines = [raw(4, snap("other/x", 1)).hex(), raw(4, snap("r/x", 1, False)).hex()]
    assert a.finals(lines, "r") == {}


def test_two_different_finals_fail() -> None:
    lines = [raw(4, snap("r/x", 1)).hex(), raw(4, snap("r/x", 2)).hex()]
    with pytest.raises(a.DecodeError):
        a.finals(lines, "r")
