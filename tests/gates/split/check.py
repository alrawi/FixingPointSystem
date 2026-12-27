#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Judge one run of the two machine test (QA-19).

check.py DIR CASE reads what run_file of lib.sh left in DIR and compares the
numbers and the verdict with those of CASE. It prints the numbers, and it ends
with code 1 and the reason when one differs.
"""

import csv
import json
import sys
from pathlib import Path

NOTHING = "Nothing arrived at the servers: the traffic is dropped on the way, or there is no route."
NONE_FINISHED = "Sessions arrived at the servers and none finished there: the handshake passed and the data was dropped."


def fail(why):
    sys.exit(f"check.py: {why}")


def expect(name, got, want):
    if got != want:
        fail(f"{name} is {got!r}, not {want!r}")


def load(directory):
    refused = directory / "refused.txt"
    if refused.exists():
        fail(f"the run did not start: {refused.read_text()}")
    report = json.loads((directory / "report.json").read_text())
    with (directory / "report.csv").open(newline="") as f:
        rows = {r["name"]: r["detail"] or r["value"] for r in csv.DictReader(f) if r["kind"] == "run"}
    code = int((directory / "exit").read_text())
    return report, rows, code


def main():
    directory, case = Path(sys.argv[1]), sys.argv[2]
    report, rows, code = load(directory)
    run = report["run"]
    total = run["summary"]
    started = total.get("sessions_attempted", 0)
    done = total.get("sessions_succeeded", 0)
    arrived = total.get("server_sessions_arrived", 0)
    finished = total.get("server_sessions_finished", 0)
    entries = {s["application"]: s for s in report["scenarios"]}
    passed = run.get("verdict", {}).get("passed")
    print(
        f"{directory.name}: {run['state']}, degraded {bool(run.get('degraded'))}, exit {code}, "
        f"started {started}, succeeded {done}, arrived {arrived}, finished {finished}; {rows.get('arrival', '')}"
    )

    if case == "refused-af-xdp":
        expect("the state", run["state"], "failed")
        expect("degraded", bool(run.get("degraded")), True)
        expect("the exit code", code, 1)
        want = (
            "agent agent-b: command failed with ERROR_CODE_UNIMPLEMENTED: backend af_xdp: port server0 "
            "(interface eth1) has no driver name, so AF_XDP would run in generic mode there"
        )
        if want not in run.get("reason", rows.get("reason", "")):
            fail(f"the reason does not name the refusal: {rows.get('reason')}")
        expect("the sessions", started, 0)
        return

    expect("degraded", bool(run.get("degraded")), False)
    if started == 0:
        fail("no session started")
    if case == "warm-up":
        expect("the state", run["state"], "completed")
        expect("the verdict", passed, True)
        expect("the exit code", code, 0)
        expect("the failed sessions", total.get("sessions_failed"), 0)
        excluded = run.get("warmup_excluded_s", 0)
        if excluded < 5:
            fail(f"warmup_excluded_s is {excluded}, not at least 5")
        # The counts of the servers cover the whole run, warm up included.
        if arrived < started:
            fail(f"{arrived} sessions arrived, fewer than the {started} after the warm up")
        return
    if case == "warm-up-control":
        expect("the state", run["state"], "failed")
        expect("the verdict", passed, False)
        expect("the exit code", code, 1)
        expect("the excluded seconds", run.get("warmup_excluded_s"), None)
        if total.get("sessions_failed", 0) == 0:
            fail("no session failed, so the warm up case proves nothing")
        return
    if case == "passed":
        expect("the state", run["state"], "completed")
        expect("the verdict", passed, True)
        expect("the exit code", code, 0)
        expect("succeeded, arrived, finished", (done, arrived, finished), (started, started, started))
        expect("the sentence of the report", rows.get("arrival"), None)
        return

    expect("the state", run["state"], "failed")
    expect("the verdict", passed, False)
    expect("the exit code", code, 1)
    if case == "port-dropped":
        web, other = entries["http1"], entries["ldap"]
        expect("http1 succeeded and failed", (web["sessions_succeeded"], web["sessions_failed"]), (0, web["sessions_attempted"]))
        expect("ldap succeeded", other["sessions_succeeded"], other["sessions_attempted"])
        if web["sessions_attempted"] == 0 or other["sessions_attempted"] == 0:
            fail("an entry started no session")
        expect("succeeded, arrived, finished", (done, arrived, finished), (other["sessions_attempted"],) * 3)
        expect(
            "the sentence of the report",
            rows.get("arrival"),
            f"{web['sessions_attempted']} of {started} sessions did not arrive at the servers.",
        )
    elif case == "nothing":
        expect("succeeded, arrived, finished", (done, arrived, finished), (0, 0, 0))
        expect("the sentence of the report", rows.get("arrival"), NOTHING)
    elif case == "data-dropped":
        expect("succeeded, finished", (done, finished), (0, 0))
        if arrived == 0:
            fail("no session arrived")
        expect("the sentence of the report", rows.get("arrival"), NONE_FINISHED)
    elif case == "answers-dropped":
        # UDP: the server side of dns/lookup_a needs no further datagram.
        expect("succeeded, arrived, finished", (done, arrived, finished), (0, started, started))
        expect(
            "the sentence of the report",
            rows.get("arrival"),
            f"{started} sessions finished on the servers and failed on the clients: the answers did not come back.",
        )
    else:
        fail(f"no case {case}")


if __name__ == "__main__":
    main()
