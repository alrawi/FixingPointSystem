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
# The third run is a test in both directions: each agent runs the clients of one
# entry and the servers of the other. The clients of the first send the slow
# HTTP sessions, and the clients of the second send DNS, which ends with the
# load. The second agent has to keep its servers 20 s longer than its own
# clients run, and both agents have to end well before the bound of 35 s.
#
# Each pool becomes a local route on the loopback of its namespace
# (`ip route add local`), and the router routes it to its arm.
#
# Usage: sudo engine/fps-agent/tests/netns_split.sh AGENT_BINARY [OUT_DIR]
# It takes about two minutes.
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

# The third run. The first agent keeps the pools of the first two runs, and the
# second direction takes a client pool on the second machine and a server pool
# on the first.
BACK_CLIENTS=198.18.2.0/24
BACK_SERVERS=198.19.2.0/24
"${HARNESS}" exec router ip route add "${BACK_CLIENTS}" via "$(info SERVER_ADDR)"
"${HARNESS}" exec router ip route add "${BACK_SERVERS}" via "$(info CLIENT_ADDR)"
"${HARNESS}" exec server ip route add local "${BACK_CLIENTS}" dev lo
"${HARNESS}" exec client ip route add local "${BACK_SERVERS}" dev lo

python3 -I - "${OUT}/slow_client.json" "${OUT}/slow_server.json" "${PLANS}/split_client.json" \
  "${OUT}/both_a.json" "${OUT}/both_b.json" "${BACK_CLIENTS}" "${BACK_SERVERS}" <<'EOF'
import copy
import json
import sys

slow_client, slow_server, example = (json.load(open(p)) for p in sys.argv[1:4])
out_a, out_b, back_clients, back_servers = sys.argv[4:]
dns = next(m for m in example["mix"] if m["id"] == "dns_lookup")
pools = {p["name"]: p for p in slow_client["hostPools"]}
# No session starts in the first 3 s, so that both agents listen by then.
phases = [
    {"name": name, "duration": duration, "shape": "PHASE_SHAPE_HOLD", "startFraction": f, "endFraction": f}
    for name, duration, f in (("wait", "3s", 0), ("steady", "10s", 1))
]


def pool(name, like, prefix, port, here):
    count = pools[like]["poolCount"] if here else 0
    return dict(pools[like], name=name, ipv4Prefix=prefix, port=port, count=count)


def plan(base, host_pools, mix, rate_entry, rate, hosts):
    made = copy.deepcopy(base)
    made["mix"] = mix
    made["hostPools"] = host_pools
    made["load"]["phases"] = phases
    for i, worker in enumerate(made["workers"]):
        worker["hosts"] = [{"pool": name, "offset": i * n, "count": n} for name, n in hosts]
        worker["rates"] = [{"mixEntry": rate_entry, "sessionsPerSecond": rate}]
    return made


prefix = {name: p["ipv4Prefix"] for name, p in pools.items()}
http_a, http_b = slow_client["mix"][0], slow_server["mix"][0]
back = dict(dns, serverPool="back")
served = {k: v for k, v in back.items() if k != "clientPool"}
a = plan(
    slow_client,
    [
        pool("clients", "clients", prefix["clients"], "client0", True),
        pool("servers", "servers", prefix["servers"], "client0", False),
        pool("back", "servers", back_servers, "client0", True),
    ],
    [http_a, served],
    "web_get",
    3,
    [("clients", 50), ("back", 1)],
)
b = plan(
    slow_server,
    [
        pool("servers", "servers", prefix["servers"], "server0", True),
        pool("back", "servers", back_servers, "server0", False),
        pool("clients_b", "clients", back_clients, "server0", True),
    ],
    [http_b, dict(back, clientPool="clients_b")],
    "dns_lookup",
    10,
    [("servers", 1), ("clients_b", 50)],
)
json.dump(a, open(out_a, "w"))
json.dump(b, open(out_b, "w"))
EOF

"${HARNESS}" exec server "${AGENT}" run --plan "${OUT}/both_b.json" --modules "${MODULES}" \
  >"${OUT}/both-b.jsonl" 2>"${OUT}/both-b.log" &
B_PID=$!
for ((i = 0; i < 100; i++)); do
  if "${HARNESS}" exec server ss -Hltn src "${FIRST_SERVER}" | grep -q .; then
    break
  fi
  kill -0 "${B_PID}" 2>/dev/null || { cat "${OUT}/both-b.log" >&2; die "the second agent ended early"; }
  sleep 0.1
done
A_RC=0
"${HARNESS}" exec client "${AGENT}" run --plan "${OUT}/both_a.json" --modules "${MODULES}" \
  >"${OUT}/both-a.jsonl" 2>"${OUT}/both-a.log" || A_RC=$?
B_RC=0
wait "${B_PID}" || B_RC=$?
echo "--- both directions: first agent (exit ${A_RC})"
cat "${OUT}/both-a.log"
echo "--- both directions: second agent (exit ${B_RC})"
cat "${OUT}/both-b.log"
[[ "${A_RC}" -eq 0 ]] || die "both directions: the first agent exited with ${A_RC}, not the pass code 0"
[[ "${B_RC}" -eq 0 ]] || die "both directions: the second agent exited with ${B_RC}, not the pass code 0"

python3 -I - "${OUT}/both-a.jsonl" "${OUT}/both-b.jsonl" <<'EOF'
import json
import sys

a, b = ([json.loads(line) for line in open(p) if line.strip()] for p in sys.argv[1:])


def total(lines, metric, side, app):
    return sum(
        int(c.get("count", "0"))
        for c in lines[-1].get("counters", [])
        if c["metric"] == metric and c["labels"].get("side") == side and c["labels"].get("application") == app
    )


for app, clients, servers in (("http1", a, b), ("dns", b, a)):
    started = total(clients, "sessions.attempted", "client", app)
    counts = [
        total(clients, "sessions.succeeded", "client", app),
        total(servers, "sessions.attempted", "server", app),
        total(servers, "sessions.succeeded", "server", app),
    ]
    print(f"{app}: {started} started; succeeded at the clients, arrived, and finished: {counts}")
    if started == 0 or counts != [started] * 3:
        sys.exit(f"{app}: the sessions do not add up")
# One snapshot line a second. The load ends at second 13, the last slow session
# 20 s later, and the bound is at second 48.
for name, lines in (("first", a), ("second", b)):
    print(f"the {name} agent wrote {len(lines)} snapshot lines")
    if len(lines) > 44:
        sys.exit(f"the {name} agent waited for its bound")
EOF
echo "netns_split.sh: the two agents passed, with sessions open 10 s after the load and in both directions"
