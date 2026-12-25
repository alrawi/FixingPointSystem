#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Judge one fps preflight of the two machine test (QA-19).

check_preflight.py FILE CODE WANT_CODE FINDING... compares the exit code CODE
and the field finding of each finding in FILE, the --json document, with the
wanted ones, and not the sentences. A FINDING may name alternatives with |.
"""

import json
import sys
from pathlib import Path


def main():
    path, code, want = Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
    wanted = [set(f.split("|")) for f in sys.argv[4:]]
    document = json.loads(path.read_text())
    findings = document["findings"]
    counts = [
        f"{f['finding']} ({f.get('entry', '-')}: started {f.get('sessions_started', '-')}, "
        f"succeeded {f.get('sessions_succeeded', '-')}, arrived {f.get('sessions_arrived', '-')}, "
        f"finished {f.get('sessions_finished', '-')})"
        for f in findings
    ]
    print(f"preflight {path.parent.name}: exit {code}, {document['result']}: {'; '.join(counts)}")
    got = [f["finding"] for f in findings]
    same = len(got) == len(wanted) and all(any(g in w for g in got) for w in wanted)
    same = same and all(any(g in w for w in wanted) for g in got)
    if not same or code != want or document["exit_code"] != want:
        sys.exit(f"check_preflight.py: want exit {want} and {sys.argv[4:]}")


if __name__ == "__main__":
    main()
