#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# The response time against a known delay (BUG-1036): the two agents of
# netns_split.sh, and netem holding each packet DELAY_MS on each arm of the
# router, so that every answer takes at least twice that.
#
# The client agent judges the response time and the transactions itself, so
# its exit code is the result. The server agent must judge none of them.
#
# Usage: sudo engine/fps-agent/tests/netns_response_time.sh AGENT_BINARY [OUT_DIR]
# It takes about a minute and needs the kernel module sch_netem. CI does not
# run it. DELAY_MS=0 runs it without netem and without the lower bounds, to try
# the script on a host that has no sch_netem.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
readonly ROOT
AGENT="${1:?usage: netns_response_time.sh AGENT_BINARY [OUT_DIR]}"
AGENT="$(cd "$(dirname "${AGENT}")" && pwd)/$(basename "${AGENT}")"
OUT="${2:-$(mktemp -d)}"
mkdir -p "${OUT}"
OUT="$(cd "${OUT}" && pwd)"
readonly AGENT OUT
PLANS="${ROOT}/contracts/examples/plans"
MODULES="${ROOT}/contracts/examples/modules"
HARNESS="${ROOT}/tests/harness/netns.sh"
readonly DELAY_MS="${DELAY_MS:-25}"

export FPS_NETNS="${FPS_NETNS:-bug1036}"
export FPS_STATE_DIR="${FPS_STATE_DIR:-${OUT}/state}"

die() {
  echo "netns_response_time.sh: $*" >&2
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

# The delay stands in the router, as a device under test does, one half on the
# way to each side.
if [[ "${DELAY_MS}" -gt 0 ]]; then
  for interface in "$(info ROUTER_CLIENT_IF)" "$(info ROUTER_SERVER_IF)"; do
    "${HARNESS}" exec router tc qdisc add dev "${interface}" root netem \
      delay "${DELAY_MS}ms" limit 100000 ||
      die "netem is not available, load sch_netem or set DELAY_MS=0"
  done
fi

# The client plan with criteria on the response time, in microseconds. The
# upper bounds leave 10 ms for the hosts at the median and 50 ms at p99.
python3 -I - "${PLANS}/split_client.json" "${OUT}/client.json" "${DELAY_MS}" <<'PY'
import json
import sys

plan = json.load(open(sys.argv[1]))
floor = 2000 * int(sys.argv[3])


def criterion(metric, op, value):
    return {"metric": metric, "op": f"CRITERION_OP_{op}", "value": value}


plan["criteria"] += [
    criterion("transactions.succeeded", "GT", 0),
    criterion("sessions.response_time.min", "GE", floor * 0.99),
    criterion("sessions.response_time.p50", "GE", floor),
    criterion("sessions.response_time.p50", "LE", floor + 10_000),
    criterion("sessions.response_time.p99", "LE", floor + 50_000),
]
json.dump(plan, open(sys.argv[2], "w"))
PY

"${HARNESS}" exec server "${AGENT}" run --plan "${PLANS}/split_server.json" --modules "${MODULES}" \
  --linger 10 >"${OUT}/server.jsonl" 2>"${OUT}/server.log" &
SERVER_PID=$!
for ((i = 0; i < 100; i++)); do
  if "${HARNESS}" exec server ss -Hltn src "${FIRST_SERVER}" | grep -q .; then
    break
  fi
  kill -0 "${SERVER_PID}" 2>/dev/null || { cat "${OUT}/server.log" >&2; die "the server agent ended early"; }
  sleep 0.1
done
CLIENT_RC=0
"${HARNESS}" exec client "${AGENT}" run --plan "${OUT}/client.json" --modules "${MODULES}" \
  >"${OUT}/client.jsonl" 2>"${OUT}/client.log" || CLIENT_RC=$?
SERVER_RC=0
wait "${SERVER_PID}" || SERVER_RC=$?
echo "--- client log (exit ${CLIENT_RC})"
cat "${OUT}/client.log"
echo "--- server log (exit ${SERVER_RC})"
cat "${OUT}/server.log"
[[ "${CLIENT_RC}" -eq 0 ]] || die "the client agent exited with ${CLIENT_RC}, not the pass code 0"
[[ "${SERVER_RC}" -eq 0 ]] || die "the server agent exited with ${SERVER_RC}, not the pass code 0"
echo "netns_response_time.sh: passed, with ${DELAY_MS} ms on each arm"
