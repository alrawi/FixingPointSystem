# SPDX-License-Identifier: GPL-3.0-only
"""Compare the metric names of a real run with the catalog.

The scenario view of a run must hold exactly the metrics of the scenario and
flow action levels that the catalog says the agent or the controller emits. A
name that is missing is a page that stays empty, and a name that is extra is a
catalog that says `none` for a metric that something records. The script needs
only the standard library, because the gate runs it with `python3 -I`.

Usage: metric_names.py CATALOG SCENARIO_METRICS_JSON
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

LEVELS = ("scenario", "flow_action")
EMITTERS = ("agent", "controller")


def expected(catalog: str) -> set[str]:
    """Return the catalog names that a real run records at the scenario level."""
    names = set()
    for block in re.split(r"(?m)^  - name: ", catalog)[1:]:
        field = dict(re.findall(r"(?m)^    (level|emitter): (\S+)$", block))
        if field["level"] in LEVELS and field["emitter"] in EMITTERS:
            names.add(block.split()[0])
    return names


def seen(metrics: dict[str, object]) -> set[str]:
    """Return the metric names of every sample, without histogram statistics."""
    samples = metrics["samples"]
    assert isinstance(samples, list)
    names = set()
    for sample in samples:
        for name in sample["values"]:
            names.add(re.sub(r"\.(p50|p90|p99|p999|min|max|mean|count)$", "", name))
    return names


def main(argv: list[str]) -> int:
    catalog, metrics = Path(argv[0]), Path(argv[1])
    want = expected(catalog.read_text(encoding="utf-8"))
    got = seen(json.loads(metrics.read_text(encoding="utf-8")))
    if want == got:
        print(f"metric names: the run recorded the {len(want)} metrics of the catalog")
        return 0
    print(
        f"metric names: missing from the run {sorted(want - got)}, "
        f"not in the catalog as agent or controller {sorted(got - want)}",
        file=sys.stderr,
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
