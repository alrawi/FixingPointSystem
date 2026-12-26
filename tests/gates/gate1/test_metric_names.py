# SPDX-License-Identifier: GPL-3.0-only
"""Unit tests of the metric name check, which need no root."""

from __future__ import annotations

import json
from pathlib import Path

import metric_names

CATALOG = Path(__file__).resolve().parents[3] / "contracts/metrics/catalog.yaml"


def write(tmp_path: Path, names: set[str]) -> str:
    path = tmp_path / "metrics.json"
    path.write_text(json.dumps({"samples": [{"values": dict.fromkeys(names, 1)}]}))
    return str(path)


def names_of_a_run() -> set[str]:
    names = metric_names.expected(CATALOG.read_text(encoding="utf-8"))
    return {f"{n}.p99" if n == "sessions.duration" else n for n in names}


def test_a_run_with_the_emitted_names_passes(tmp_path: Path) -> None:
    assert {"sessions.rate", "throughput.bps"} <= names_of_a_run()
    assert metric_names.main([str(CATALOG), write(tmp_path, names_of_a_run())]) == 0


def test_a_missing_or_an_extra_name_fails(tmp_path: Path) -> None:
    for names in (
        names_of_a_run() - {"sessions.rate"},
        names_of_a_run() | {"sessions.response_time.p99"},
    ):
        assert metric_names.main([str(CATALOG), write(tmp_path, names)]) == 1
