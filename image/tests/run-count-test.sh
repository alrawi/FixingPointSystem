#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Offline test of how image/tests/vm-run.sh and image/containers/lab/run-test.sh read
# the succeeded sessions of a run from GET /v1/runs/{id}/metrics?view=application
# (bug #893). The samples of that view are running totals, one a second, so the count
# of an application is the value of its last sample, never the sum. The fixture has the
# shape of such a response. It needs no root and no VM, and jq only for the lab script.
set -euo pipefail

img="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=/dev/null
. "$img/tests/vm-run.sh"
# run-test.sh runs the lab when it is sourced, so the test takes the one function.
eval "$(sed -n '/^sessions_of() {/,/^}/p' "$img/containers/lab/run-test.sh")"

work="$(mktemp -d "${TMPDIR:-/tmp}/fps-count-test.XXXXXX")"
trap 'rm -rf "$work"' EXIT
fails=0
pass() { echo "PASS $1"; }
fail() {
	echo "FAIL $1"
	fails=$((fails + 1))
}
expect() { # expect NAME WANT GOT
	if [[ "$3" == "$2" ]]; then pass "$1 -> $3"; else fail "$1: wanted $2, got '$3'"; fi
}

# The key "*" is the total of all applications, dns has no sample in the first second,
# and the last dns sample of the file is older than the last http1 sample.
python3 -I -c 'import json
rows = [("*", 6), ("http1", 6), ("*", 34), ("http1", 30), ("dns", 4),
        ("*", 71), ("http1", 63), ("dns", 8), ("*", 101), ("http1", 93)]
print(json.dumps({"view": "application", "samples": [
    {"ts": "2026-01-01T00:00:00Z", "view": "application", "key": k,
     "values": {"sessions.attempted": n, "sessions.succeeded": n}} for k, n in rows]}))' >"$work/metrics.json"
echo '{"view":"application","samples":[]}' >"$work/empty.json"

expect "vm-run.sh counts the last http1 sample" 93 "$(succeeded_of http1 "$work/metrics.json")"
expect "vm-run.sh counts the last dns sample" 8 "$(succeeded_of dns "$work/metrics.json")"
expect "vm-run.sh counts 0 for an absent application" 0 "$(succeeded_of tls "$work/metrics.json")"
expect "vm-run.sh counts 0 without samples" 0 "$(succeeded_of http1 "$work/empty.json")"
expect "vm-run.sh counts 0 without the file" 0 "$(succeeded_of http1 "$work/absent.json")"

if command -v jq >/dev/null; then
	expect "run-test.sh counts the last http1 sample" 93 "$(sessions_of "$work/metrics.json" http1)"
	expect "run-test.sh counts the last dns sample" 8 "$(sessions_of "$work/metrics.json" dns)"
	expect "run-test.sh counts 0 for an absent application" 0 "$(sessions_of "$work/metrics.json" tls)"
	expect "run-test.sh counts 0 without samples" 0 "$(sessions_of "$work/empty.json" http1)"
else
	echo "NOTE jq is not installed, the cases of run-test.sh are skipped"
fi

if ((fails > 0)); then
	echo "RESULT FAIL $fails check(s) failed"
	exit 1
fi
echo "RESULT PASS the scripts read the last sample of each application"
