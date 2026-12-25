#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# A test with the clients on one machine and the servers on another (AGT-39,
# CON-41), in the QA-01 namespace harness: two agents and a router between
# them. Neither agent gets --side.
#
# The first run takes contracts/examples/plans/split_client.json and
# split_server.json unchanged. Both sides must report successful http1 and
# dns sessions, and as many sessions must arrive at the servers as the clients
# started.
#
# The second run derives from them a plan of ten seconds of load whose servers
# answer after 20 s, so every session is still open 10 s after the end of the
# load. All of them must succeed.
#
# Each pool becomes a local route on the loopback of its namespace
# (`ip route add local`), and the router routes it to its arm.
#
# Usage: sudo engine/fps-agent/tests/netns_split.sh AGENT_BINARY [OUT_DIR]
# It takes about 75 seconds.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
readonly ROOT
AGENT="${1:?usage: netns_split.sh AGENT_BINARY [OUT_DIR]}"
AGENT="$(cd "$(dirname "${AGENT}")" && pwd)/$(basename "${AGENT}")"
OUT="${2:-$(mktemp -d)}"
mkdir -p "${OUT}"
OUT="$(cd "${OUT}" && pwd)"
readonly AGENT OUT
PLANS="${ROOT}/contracts/examples/plans"
MODULES="${ROOT}/contracts/examples/modules"
HARNESS="${ROOT}/tests/harness/netns.sh"

export FPS_NETNS="${FPS_NETNS:-agt39}"
export FPS_STATE_DIR="${FPS_STATE_DIR:-${OUT}/state}"

die() {
  echo "netns_split.sh: $*" >&2
  exit 1
}

[[ "${EUID}" -eq 0 ]] || die "this test needs root"
[[ -x "${AGENT}" ]] || die "agent binary ${AGENT} is not executable"

cleanup() {
  "${HARNESS}" down >/dev/null 2>&1 || true
}
trap cleanup EXIT

"${HARNESS}" up
info() {
  "${HARNESS}" info | sed -n "s/^$1=//p"
}

# The interfaces take the names of the ports of the plans.
rename() {
  local side="$1" name="$2" gateway="$3"
  "${HARNESS}" exec "${side}" ip link set eth0 down
  "${HARNESS}" exec "${side}" ip link set eth0 name "${name}"
  "${HARNESS}" exec "${side}" ip link set "${name}" up
  "${HARNESS}" exec "${side}" ip route add default via "${gateway}" dev "${name}"
}
rename client veth-c0 "$(info CLIENT_GW)"
rename server veth-s0 "$(info SERVER_GW)"

# The pools, read from the client plan, which lists both.
pool() {
  python3 -I -c 'import json,sys; p=json.load(open(sys.argv[1])); print(next(h["ipv4Prefix"] for h in p["hostPools"] if h["role"]==sys.argv[2]))' "${PLANS}/split_client.json" "$1"
}
CLIENT_POOL="$(pool HOST_ROLE_CLIENT)"
SERVER_POOL="$(pool HOST_ROLE_SERVER)"
"${HARNESS}" exec router ip route add "${CLIENT_POOL}" via "$(info CLIENT_ADDR)"
"${HARNESS}" exec router ip route add "${SERVER_POOL}" via "$(info SERVER_ADDR)"
"${HARNESS}" exec client ip route add local "${CLIENT_POOL}" dev lo
"${HARNESS}" exec server ip route add local "${SERVER_POOL}" dev lo
FIRST_SERVER="$(python3 -I -c 'import ipaddress,sys; print(next(ipaddress.ip_network(sys.argv[1]).hosts()))' "${SERVER_POOL}")"

# run_pair NAME CLIENT_PLAN SERVER_PLAN LINGER runs both agents and requires
# the pass code of each. No controller stops the servers, so --linger has to
# cover the slow sessions of the clients.
run_pair() {
  local name="$1" client_plan="$2" server_plan="$3" linger="$4"
  "${HARNESS}" exec server "${AGENT}" run --plan "${server_plan}" --modules "${MODULES}" \
    --linger "${linger}" >"${OUT}/${name}-server.jsonl" 2>"${OUT}/${name}-server.log" &
  local server_pid=$! i
  # The servers are ready when their first TCP listener is bound.
  for ((i = 0; i < 100; i++)); do
    if "${HARNESS}" exec server ss -Hltn src "${FIRST_SERVER}" | grep -q .; then
      break
    fi
    kill -0 "${server_pid}" 2>/dev/null ||
      { cat "${OUT}/${name}-server.log" >&2; die "${name}: the server agent ended early"; }
    sleep 0.1
  done
  local client_rc=0 server_rc=0
  "${HARNESS}" exec client "${AGENT}" run --plan "${client_plan}" --modules "${MODULES}" \
    >"${OUT}/${name}-client.jsonl" 2>"${OUT}/${name}-client.log" || client_rc=$?
  wait "${server_pid}" || server_rc=$?
  echo "--- ${name}: client log (exit ${client_rc})"
  cat "${OUT}/${name}-client.log"
  echo "--- ${name}: server log (exit ${server_rc})"
  cat "${OUT}/${name}-server.log"
  [[ "${client_rc}" -eq 0 ]] || die "${name}: the client agent exited with ${client_rc}, not the pass code 0"
  [[ "${server_rc}" -eq 0 ]] || die "${name}: the server agent exited with ${server_rc}, not the pass code 0"
}

# check NAME OPEN_AT APP... compares the totals of the two sides. Each APP
# must have successful sessions. A nonzero OPEN_AT names the snapshot line, one
# per second, at which sessions of the clients must still be open.
check() {
  python3 -I - "${OUT}/$1-client.jsonl" "${OUT}/$1-server.jsonl" "${@:2}" <<'EOF'
import json
import sys

METRICS = ("sessions.attempted", "sessions.succeeded", "sessions.failed")


def read(path):
    lines = [json.loads(line) for line in open(path) if line.strip()]
    if not lines or not lines[-1].get("isFinal"):
        sys.exit(f"{path}: the last line is not the final snapshot")
    return lines


def total(line, metric, side, app=None):
    return sum(
        int(c.get("count", "0"))
        for c in line.get("counters", [])
        if c["metric"] == metric
        and c["labels"].get("side") == side
        and app in (None, c["labels"].get("application"))
    )


client, server = read(sys.argv[1]), read(sys.argv[2])
open_at, apps = int(sys.argv[3]), sys.argv[4:]
c = {m: total(client[-1], m, "client") for m in METRICS}
s = {m: total(server[-1], m, "server") for m in METRICS}
print(f"client {c}")
print(f"server {s}")
if c["sessions.attempted"] != s["sessions.attempted"]:
    sys.exit("the sessions that arrived differ from the sessions that started")
for side, last, t in (("client", client[-1], c), ("server", server[-1], s)):
    if t["sessions.succeeded"] != t["sessions.attempted"] or t["sessions.failed"]:
        sys.exit(f"{side}: not every session succeeded")
    for app in apps:
        if total(last, "sessions.succeeded", side, app) == 0:
            sys.exit(f"{side}: no successful {app} sessions")
if total(client[-1], "sessions.attempted", "server") or total(server[-1], "sessions.attempted", "client"):
    sys.exit("an agent counted sessions of the side that it does not run")
if open_at:
    line = client[open_at - 1]
    still = total(line, "sessions.attempted", "client") - total(line, "sessions.succeeded", "client")
    print(f"open at second {open_at}: {still}")
    if still <= 0:
        sys.exit(f"no session was open at second {open_at}")
EOF
}

run_pair examples "${PLANS}/split_client.json" "${PLANS}/split_server.json" 10
check examples 0 http1 dns
grep -q "criterion sessions.failed_ratio .* not evaluated" "${OUT}/examples-server.log" ||
  die "the server agent judged a criterion of the client side"

# The slow run: one HTTP request a session, answered after 20 s, for 10 s of
# load. Second 20 is 10 s after the end of the load.
for side in client server; do
  python3 -I - "${PLANS}/split_${side}.json" "${OUT}/slow_${side}.json" <<'EOF'
import hashlib
import json
import sys

plan = json.load(open(sys.argv[1]))
for scenario in plan["scenarios"]:
    if scenario["ref"] != "http1/web_get":
        continue
    head, server = scenario["source"].split("    server:\n")
    head = head.replace("timeout_ms: 5000", "timeout_ms: 30000")
    send = '            - send: "HTTP/1.1 200 OK'
    if send not in server:
        sys.exit("the scenario changed, and the delay has no place")
    server = server.replace(send, "            - delay: { ms: 20000 }\n" + send)
    scenario["source"] = head + "    server:\n" + server
    scenario["digest"] = "sha256:" + hashlib.sha256(scenario["source"].encode()).hexdigest()
plan["mix"] = [m for m in plan["mix"] if m["id"] == "web_get"]
plan["mix"][0]["params"]["requests"] = 1
for worker in plan["workers"]:
    if "rates" in worker:
        worker["rates"] = [{"mixEntry": "web_get", "sessionsPerSecond": 5}]
plan["load"]["phases"] = [
    {"name": "steady", "duration": "10s", "shape": "PHASE_SHAPE_HOLD", "startFraction": 1, "endFraction": 1}
]
plan["warmup"] = "0s"
json.dump(plan, open(sys.argv[2], "w"))
EOF
done
run_pair slow "${OUT}/slow_client.json" "${OUT}/slow_server.json" 35
check slow 20 http1
echo "netns_split.sh: the two agents passed, also with sessions open 10 s after the load"
