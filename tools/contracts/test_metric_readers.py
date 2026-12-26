# SPDX-License-Identifier: GPL-3.0-only
"""A page, the CLI, and the report may not show a metric that nothing records.

The catalog names the emitter of every metric. This test reads the string
literals of the code that shows metrics to a person, and of the mock server of
the web UI, which must not invent a value that a real controller cannot give.
A metric with emitter `none` may be read only when ALLOWED says how the code
shows that it has no value.
"""

from __future__ import annotations

import re
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]

# Metric name to the reason why code that reads it is right. Only metrics with
# emitter none may be here. The mock server gets no entry of its own, because
# an entry holds for the page that reads the name.
ALLOWED = {
    "sessions.response_time": "the run page shows its chart as Not measured in this version",
}

LITERAL = re.compile(r'"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\]|\\.)*)`')
STATISTICS = ("p50", "p90", "p99", "p999", "min", "max", "mean", "count")


def catalog() -> dict[str, str]:
    doc = yaml.safe_load((ROOT / "contracts/metrics/catalog.yaml").read_text(encoding="utf-8"))
    return {m["name"]: m["emitter"] for m in doc["metrics"]}


def readers() -> list[Path]:
    ui = [
        p
        for folder in ("ui/src", "ui/mock")
        for p in (ROOT / folder).rglob("*.ts*")
        if ".test." not in p.name and p.name != "schema.d.ts" and "fixtures" not in p.parts
    ]
    go = [
        ROOT / "cli/internal/fpscli/cmd_watch.go",
        ROOT / "controller/internal/report/report.go",
        ROOT / "controller/internal/report/html/convert.go",
    ]
    return sorted(ui) + go


def metrics_read(text: str, names: dict[str, str]) -> set[str]:
    """Return the catalog metrics that a string literal of text names."""
    found = set()
    # A comment line may name a metric without reading it.
    code = "\n".join(
        line for line in text.splitlines() if not line.lstrip().startswith(("//", "*", "/*"))
    )
    for match in LITERAL.finditer(code):
        value = match.group(1) if match.group(1) is not None else match.group(2)
        base, _, last = value.rpartition(".")
        if value in names:
            found.add(value)
        elif last in STATISTICS and base in names:
            found.add(base)
    return found


def test_every_metric_that_is_shown_has_an_emitter() -> None:
    names = catalog()
    wrong = []
    for path in readers():
        for name in metrics_read(path.read_text(encoding="utf-8"), names):
            if names[name] == "none" and name not in ALLOWED:
                wrong.append(f"{path.relative_to(ROOT)} reads {name}, which nothing records")
    assert not wrong, "\n".join(sorted(wrong))


def test_allowed_metrics_have_no_emitter() -> None:
    names = catalog()
    assert {name: names.get(name) for name in ALLOWED} == dict.fromkeys(ALLOWED, "none")


def test_reader_finds_a_name_and_a_statistic() -> None:
    names = {"port.drops": "none", "sessions.duration": "agent"}
    text = '// "a.b"\nx = ["port.drops", `sessions.duration.p99`, "other"]'
    assert metrics_read(text, names) == {"port.drops", "sessions.duration"}
