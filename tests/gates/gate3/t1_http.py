# SPDX-License-Identifier: GPL-3.0-only
"""One bench/qa06 run with a scenario of modules/http1, for a figure with no bar.

    python3 -I t1_http.py ROW OUTDIR [options of bench/qa06/qa06.py]

bench/qa06 takes its scenarios from its own directory and has no option for
another one. This script changes no file of it. It imports the runner and
replaces, in this process only, three of its definitions: the module tree that
the plans digest and copy (modules/http1), the scenario directory, and the
scenario and its variables of the one row. Everything else, the plan, the run,
and the record, is bench/qa06 as it is. It needs root, as run.sh gets it.
"""

from __future__ import annotations

import dataclasses
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE), str(ROOT / "bench" / "qa06")]

import qa06  # type: ignore[import-not-found, unused-ignore]
import qa06_defs as defs  # type: ignore[import-not-found, unused-ignore]
import t1_plan

HTTP_TREE = ROOT / "modules" / "http1"
_module_version = defs.module_version


def substitute(row: str) -> None:
    """Points the definitions of bench/qa06 at the HTTP/1.1 scenario of a row."""
    scenario, params = t1_plan.HTTP_FIGURES[row]
    defs.MODULE_TREE = HTTP_TREE
    defs.SCENARIO_DIR = HTTP_TREE / "scenarios"
    # module_version took the old tree as its default when it was defined.
    defs.module_version = lambda tree=HTTP_TREE: _module_version(tree)
    defs.BENCHMARKS[row] = dataclasses.replace(
        defs.BENCHMARKS[row], scenario=scenario, params=dict(params)
    )


def main(argv: list[str]) -> int:
    if len(argv) < 2 or argv[0] not in t1_plan.HTTP_FIGURES:
        print("usage: t1_http.py ROW OUTDIR [qa06 options]", file=sys.stderr)
        return 2
    substitute(argv[0])
    return int(qa06.main(argv[1:]))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
