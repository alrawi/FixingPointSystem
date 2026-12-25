#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# The check of the host before a run (AGT-40): the agent of each side of the
# split examples runs on a machine that lacks an address, lacks a route, or
# routes the test or its answers through its management interface. Each message is compared
# with the expected text, and then the commands of its `run:` line are run as
# they are printed, after which the next check has to see the fault gone.
#
# Usage: netns_check.sh AGENT_BINARY [OUT_DIR]. Needs root, iproute2, ethtool,
# sysctl, and python3. It takes about 30 seconds.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
readonly ROOT
AGENT="${1:?usage: netns_check.sh AGENT_BINARY [OUT_DIR]}"
AGENT="$(cd "$(dirname "${AGENT}")" && pwd)/$(basename "${AGENT}")"
OUT="${2:-$(mktemp -d)}"
mkdir -p "${OUT}"
OUT="$(cd "${OUT}" && pwd)"
readonly AGENT OUT
PLANS="${ROOT}/contracts/examples/plans"
MODULES="${ROOT}/contracts/examples/modules"
HARNESS="${ROOT}/tests/harness/netns.sh"

export FPS_NETNS="${FPS_NETNS:-agt40}"
export FPS_STATE_DIR="${FPS_STATE_DIR:-${OUT}/state}"

die() {
  echo "netns_check.sh: $*" >&2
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
client() {
  "${HARNESS}" exec client "$@"
}
server() {
  "${HARNESS}" exec server "$@"
}
rename() {
  local side="$1" name="$2"
  "${HARNESS}" exec "${side}" ip link set eth0 down
  "${HARNESS}" exec "${side}" ip link set eth0 name "${name}"
  "${HARNESS}" exec "${side}" ip link set "${name}" up
}
rename client veth-c0
rename server veth-s0
CLIENT_GW="$(info CLIENT_GW)"
SERVER_GW="$(info SERVER_GW)"
readonly CLIENT_GW SERVER_GW
"${HARNESS}" exec router ip route add 198.18.1.0/24 via "$(info CLIENT_ADDR)"
"${HARNESS}" exec router ip route add 198.19.1.0/24 via "$(info SERVER_ADDR)"
server ip route add default via "${SERVER_GW}" dev veth-s0

# The client machine has a management interface, which holds its default route.
client ip link add mgmt0 type veth peer name mgmt1
client ip link set mgmt1 up
client ip link set mgmt0 up
client ip addr add 10.99.0.2/24 dev mgmt0

# The two examples with a load of one second.
python3 -I - "${PLANS}" "${OUT}" <<'PY'
import json
import sys

plans, out = sys.argv[1:]
for name in ("client", "server"):
    plan = json.load(open(f"{plans}/split_{name}.json"))
    plan["load"]["phases"] = [
        {"name": "steady", "duration": "1s", "shape": "PHASE_SHAPE_HOLD", "startFraction": 1, "endFraction": 1}
    ]
    plan["warmup"] = "0s"
    plan["criteria"] = []
    json.dump(plan, open(f"{out}/{name}.json", "w"))
    if name == "client":
        for pool, prefix in zip(plan["hostPools"], ("2001:db8:18::/64", "2001:db8:19::/64")):
            del pool["ipv4Prefix"]
            pool["ipv6Prefix"] = prefix
        json.dump(plan, open(f"{out}/client6.json", "w"))
PY

# run SIDE PLAN runs the agent on a machine and sets RC and MESSAGE, the lines
# of the error that ended the run before it started, or nothing.
run() {
  local side="$1" plan="$2"
  shift 2
  RC=0
  "${HARNESS}" exec "${side}" timeout 60 "${AGENT}" run --plan "${plan}" --modules "${MODULES}" "$@" \
    >"${OUT}/run.jsonl" 2>"${OUT}/run.log" || RC=$?
  # The sentence about address translation follows the `run:` line.
  MESSAGE="$({
    grep -A1 -E 'host pool|no interface' "${OUT}/run.log" || true
    grep -E '^If the device under test' "${OUT}/run.log" || true
  } | sed -E 's/^(fps-agent: )?(error: )?//')"
}

# expect CASE SIDE PLAN TEXT fails when the run does not end with code 2 and
# exactly TEXT.
expect() {
  local name="$1" side="$2" plan="$3" want="$4"
  run "${side}" "${plan}"
  echo "--- ${name}"
  echo "${MESSAGE}"
  [[ "${RC}" -eq 2 ]] || { cat "${OUT}/run.log" >&2; die "${name}: exit ${RC}, not 2"; }
  [[ "${MESSAGE}" == "${want}" ]] || die "${name}: expected:
${want}"
}

# repair SIDE runs the commands of the last message, with the router as the
# device under test.
repair() {
  local side="$1" gateway="${2:-}" commands
  commands="$(sed -n 's/^run: //p' <<<"${MESSAGE}")"
  [[ -n "${commands}" ]] || die "the message has no command"
  commands="${commands//sudo /}"
  commands="${commands//<address of the device under test>/${gateway}}"
  "${HARNESS}" exec "${side}" sh -ec "${commands}"
}

# passes CASE SIDE PLAN fails when the check of the host still finds a fault.
passes() {
  local name="$1" side="$2" plan="$3"
  run "${side}" "${plan}"
  echo "--- ${name}: exit ${RC}"
  [[ -z "${MESSAGE}" && "${RC}" -ne 2 && "${RC}" -ne 124 ]] ||
    { cat "${OUT}/run.log" >&2; die "${name}: the run did not start"; }
}

ADD_LOCAL="sudo ip route add local 198.18.1.0/24 dev lo"
ADD_ROUTE="sudo ip route add 198.19.1.0/24 via <address of the device under test> dev veth-c0"
NOT_HERE="host pool clients (198.18.1.0/24) of port client0 on veth-c0 is not on this host"
NO_ROUTE="no route to host pool servers (198.19.1.0/24) on another agent, which port client0 on veth-c0 has to reach"
THROUGH="the route to host pool servers (198.19.1.0/24) goes through mgmt0 and not through veth-c0 of port client0, so the test would pass by the device under test"

# Neither the local route nor the route to the servers: both in one message.
expect "no local route and no route" client "${OUT}/client.json" "${NOT_HERE}; ${NO_ROUTE}
run: ${ADD_LOCAL} && ${ADD_ROUTE}"

# ip_nonlocal_bind lets every bind pass, and the message stays.
client sysctl -qw net.ipv4.ip_nonlocal_bind=1
expect "nonlocal bind" client "${OUT}/client.json" "${NOT_HERE}; ${NO_ROUTE}
run: ${ADD_LOCAL} && ${ADD_ROUTE}"
client sysctl -qw net.ipv4.ip_nonlocal_bind=0

# A default route through the management interface.
client ip route add default via 10.99.0.1 dev mgmt0
expect "route through the management interface" client "${OUT}/client.json" "${NOT_HERE}; ${THROUGH}
run: ${ADD_LOCAL} && ${ADD_ROUTE/route add/route replace}"

# The addresses of the servers are on the client machine.
client ip route add local 198.19.1.0/24 dev lo
expect "the remote pool is local" client "${OUT}/client.json" "${NOT_HERE}; host pool servers (198.19.1.0/24) runs on another agent, but its addresses are local on this host, so the test would not leave this machine
run: ${ADD_LOCAL} && sudo ip route del local 198.19.1.0/24 dev lo"

# The commands of the message repair both faults.
repair client
expect "after the first commands" client "${OUT}/client.json" "${THROUGH}
run: ${ADD_ROUTE/route add/route replace}"
repair client "${CLIENT_GW}"

# The servers machine without its local route.
expect "servers without the local route" server "${OUT}/server.json" \
  "host pool servers (198.19.1.0/24) of port server0 on veth-s0 is not on this host
run: sudo ip route add local 198.19.1.0/24 dev lo"
repair server

# The servers machine has a management interface too, which holds its default
# route, so its answers would not cross the device under test (bug #1006).
server ip link add mgmt0 type veth peer name mgmt1
server ip link set mgmt1 up
server ip link set mgmt0 up
server ip addr add 10.97.0.2/24 dev mgmt0
server ip route replace default via 10.97.0.1 dev mgmt0
expect "answers through the management interface" server "${OUT}/server.json" \
  "the route to host pool clients (198.18.1.0/24) goes through mgmt0 and not through veth-s0 of port server0, so the answers would pass by the device under test
run: sudo ip route replace 198.18.1.0/24 via <address of the device under test> dev veth-s0
If the device under test translates the addresses of the clients, the route to 198.18.1.0/24 is not used, and adding it does no harm."
repair server "${SERVER_GW}"

# All right: both agents run and every session succeeds.
server "${AGENT}" run --plan "${OUT}/server.json" --modules "${MODULES}" --linger 3 \
  >"${OUT}/server.jsonl" 2>"${OUT}/server.log" &
SERVER_PID=$!
for ((i = 0; i < 100; i++)); do
  if server ss -Hltn src 198.19.1.1 | grep -q .; then
    break
  fi
  kill -0 "${SERVER_PID}" 2>/dev/null || { cat "${OUT}/server.log" >&2; die "the server agent ended early"; }
  sleep 0.1
done
run client "${OUT}/client.json"
SERVER_RC=0
wait "${SERVER_PID}" || SERVER_RC=$?
echo "--- all right: client exit ${RC}, server exit ${SERVER_RC}"
grep -E "sessions attempted|verdict" "${OUT}/run.log" "${OUT}/server.log"
[[ "${RC}" -eq 0 && "${SERVER_RC}" -eq 0 ]] || die "all right: a run failed"
grep -qE "client sessions attempted ([1-9][0-9]*) succeeded \1 failed 0" "${OUT}/run.log" ||
  die "all right: not every session succeeded"

# A VLAN on the port counts as the port. Some kernels have no VLAN driver.
if client ip link add link veth-c0 name veth-c0.7 type vlan id 7 2>/dev/null; then
  client ip link set veth-c0.7 up
  client ip addr add 10.98.0.2/24 dev veth-c0.7
  client ip route replace 198.19.1.0/24 via 10.98.0.1 dev veth-c0.7
  passes "route through a VLAN on the port" client "${OUT}/client.json"
  client ip link del veth-c0.7
else
  echo "--- skipped: this kernel has no VLAN driver"
fi

# IPv6 pools. The harness turns IPv6 off, and some kernels have none.
for key in all lo veth-c0; do
  client sysctl -qw "net.ipv6.conf.${key}.disable_ipv6=0" 2>/dev/null || true
done
if client ip -6 addr add fd00:99::2/64 dev veth-c0 nodad 2>/dev/null; then
  run client "${OUT}/client6.json"
  echo "--- IPv6 without the routes"
  echo "${MESSAGE}"
  [[ "${RC}" -eq 2 ]] || die "IPv6: exit ${RC}, not 2"
  grep -qF "sudo ip route add local 2001:db8:18::/64 dev lo" <<<"${MESSAGE}" || die "IPv6: no local command"
  grep -qF "2001:db8:19::/64 via <address of the device under test> dev veth-c0" <<<"${MESSAGE}" ||
    die "IPv6: no route command"
  repair client fd00:99::1
  passes "IPv6 after the commands of the message" client "${OUT}/client6.json"
else
  echo "--- skipped: this kernel has no IPv6"
fi
echo "netns_check.sh: every fault of the host is named, and the commands repair it"
