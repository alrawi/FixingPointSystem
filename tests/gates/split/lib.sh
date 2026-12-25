# SPDX-License-Identifier: GPL-3.0-only
# shellcheck shell=bash
#
# The two computers, the firewall, and the controller of run.sh (QA-19). The
# file is sourced. It needs ROOT, HERE, CONTROLLER, AGENT, FPS, OUT, and WORK.

HARNESS="${ROOT}/tests/harness/netns.sh"
export FPS_NETNS="${FPS_NETNS:-qa19}"
export FPS_STATE_DIR="${WORK}/state"
NS_A="${FPS_NETNS}-client"
NS_FW="${FPS_NETNS}-router"
NS_B="${FPS_NETNS}-server"

# The addresses are those of docs/wiki/Two-Machines.md.
MGMT_A=10.10.0.1
MGMT_B=10.10.0.2
TEST_IF=eth1
CLIENTS=198.18.0.0/24
SERVERS=198.19.0.0/24
# cases.sh reads these two.
# shellcheck disable=SC2034
BACK_CLIENTS=198.18.2.0/24
# shellcheck disable=SC2034
BACK_SERVERS=198.19.2.0/24
REST=127.0.0.1:8443

PIDS=()

die() {
  echo "run.sh: $*" >&2
  exit 1
}

log() {
  echo "run.sh: $*" >&2
}

# on a|b|fw CMD... runs a command on a computer or on the firewall.
on() {
  local ns
  case "$1" in
    a) ns="${NS_A}" ;;
    b) ns="${NS_B}" ;;
    fw) ns="${NS_FW}" ;;
    *) die "no machine $1" ;;
  esac
  shift
  ip netns exec "${ns}" "$@"
}

# net_up makes the two computers with the firewall between them. The harness
# calls them client, router, and server. A management link of its own joins the
# two computers for the controller and the agents.
net_up() {
  FPS_CLIENT_NET=10.1.0.0/24 FPS_SERVER_NET=10.2.0.0/24 "${HARNESS}" up
  local side
  for side in a b; do
    on "${side}" ip link set eth0 down
    on "${side}" ip link set eth0 name "${TEST_IF}"
    on "${side}" ip link set "${TEST_IF}" up
  done
  ip -n "${NS_A}" link add mgmt0 type veth peer name mgmt0 netns "${NS_B}"
  on a ip link set mgmt0 up
  on b ip link set mgmt0 up
  on a ip addr add "${MGMT_A}/24" dev mgmt0
  on b ip addr add "${MGMT_B}/24" dev mgmt0
  # Test traffic never goes over the management link: these rules count it.
  for side in a b; do
    on "${side}" nft -f - <<'EOF'
table inet mgmt_watch {
  counter test_packets {}
  chain out {
    type filter hook output priority 0; policy accept;
    oifname "mgmt0" ip saddr 198.18.0.0/15 counter name test_packets
    oifname "mgmt0" ip daddr 198.18.0.0/15 counter name test_packets
  }
  chain in {
    type filter hook input priority 0; policy accept;
    iifname "mgmt0" ip saddr 198.18.0.0/15 counter name test_packets
    iifname "mgmt0" ip daddr 198.18.0.0/15 counter name test_packets
  }
}
EOF
  done
  on a ip route add local "${CLIENTS}" dev lo
  on b ip route add local "${SERVERS}" dev lo
  routed_up
}

# routed_up sets the routes through a firewall that routes.
routed_up() {
  on a ip route replace "${SERVERS}" via 10.1.0.1 dev "${TEST_IF}"
  on b ip route replace "${CLIENTS}" via 10.2.0.1 dev "${TEST_IF}"
  on fw ip route replace "${CLIENTS}" via 10.1.0.2
  on fw ip route replace "${SERVERS}" via 10.2.0.2
}

mgmt_is_clean() {
  local side n
  for side in a b; do
    n="$(on "${side}" nft list counter inet mgmt_watch test_packets | sed -n 's/.*packets \([0-9]*\) .*/\1/p')"
    [[ "${n}" == 0 ]] || die "computer ${side} sent or got ${n:-?} test packets on its management interface"
  done
}

# fw_rules FAMILY loads the rules of a case on the firewall, from stdin: the
# body of one table.
fw_rules() {
  local family="$1" body
  body="$(cat)"
  fw_clear
  on fw nft -f - <<EOF
table ${family} case {
${body}
}
EOF
}

fw_clear() {
  local family
  for family in inet ip bridge; do
    on fw nft delete table "${family}" case 2>/dev/null || true
  done
}

api() {
  local method="$1" path="$2"
  shift 2
  on a curl -sS --fail-with-body -X "${method}" -H "Authorization: Bearer $(cat "${WORK}/token")" \
    "$@" "http://${REST}${path}" || { log "${method} ${path} failed"; return 1; }
}

fps() {
  on a env "FPS_HISTORY_FILE=${WORK}/history" "${FPS}" --url "http://${REST}" --token-file "${WORK}/token" "$@"
}

# start_controller writes what fps setup writes, with the two changes of the
# page: the agent ports on every address, and the names of the certificate.
start_controller() {
  od -An -N32 -tx1 /dev/urandom | tr -d ' \n' >"${WORK}/token"
  chmod 600 "${WORK}/token"
  cat >"${WORK}/controller.yaml" <<EOF
listen: ${REST}
grpc_listen: 0.0.0.0:8444
enroll_listen: 0.0.0.0:8445
tls_names: [localhost, 127.0.0.1, ${MGMT_A}]
# Both namespaces read one clock. The offset that the controller measures holds
# the delay of a heartbeat, which passed 10 ms on a busy machine.
max_clock_offset: 500ms
data_dir: ${WORK}/data
admin_socket: ${WORK}/admin.sock
tokens:
  - { name: admin, scope: admin, token_file: ${WORK}/token }
EOF
  # ip itself, not the function on, so that $! is the program.
  ip netns exec "${NS_A}" "${CONTROLLER}" -config "${WORK}/controller.yaml" >"${OUT}/controller.log" 2>&1 &
  PIDS+=($!)
  local i
  for ((i = 0; i < 100; i++)); do
    on a curl -s -o /dev/null "http://${REST}/v1/agents" && [[ -S "${WORK}/admin.sock" ]] && return 0
    sleep 0.1
  done
  tail -n 20 "${OUT}/controller.log" >&2
  die "the controller did not start"
}

# upload_modules gives the controller and the agents the first party modules.
upload_modules() {
  local dir name
  mkdir -p "${WORK}/modules"
  for dir in "${ROOT}"/modules/*/; do
    name="$(basename "${dir}")"
    [[ -f "${dir}manifest.yaml" && "${name}" != _template ]] || continue
    cp -R "${dir%/}" "${WORK}/modules/${name}"
  done
  # content is a dependency of other modules, so it goes first.
  for name in content $(cd "${WORK}/modules" && printf '%s\n' * | grep -vx content); do
    tar -czf "${WORK}/${name}.tar.gz" -C "${WORK}/modules/${name}" .
    api POST /v1/modules -H 'Content-Type: application/gzip' --data-binary "@${WORK}/${name}.tar.gz" \
      >"${OUT}/upload.json" || die "the module ${name} was refused: $(cat "${OUT}/upload.json")"
  done
}

agent_online() {
  api GET /v1/agents | python3 -I -c 'import json, sys
sys.exit(0 if any(a.get("id") == sys.argv[1] and a.get("state") == "online" for a in json.load(sys.stdin)) else 1)' "$1"
}

declare -A AGENT_PID

# start_agent a|b [BACKEND] starts the agent of a computer as the page does:
# the first one is "local" and dials loopback, the second one is "agent-b" and
# dials the management address of the first.
start_agent() {
  local side="$1" backend="${2:-kernel}" id address ns
  case "${side}" in
    a) id=local address=127.0.0.1 ns="${NS_A}" ;;
    b) id=agent-b address="${MGMT_A}" ns="${NS_B}" ;;
    *) die "no agent on ${side}" ;;
  esac
  "${CONTROLLER}" token -admin-socket "${WORK}/admin.sock" -agent-id "${id}" >"${WORK}/${id}.token" 2>/dev/null ||
    die "no enrollment token for ${id}"
  ip netns exec "${ns}" "${AGENT}" connect --controller "https://${address}:8444" --enroll-address "${address}:8445" \
    --agent-id "${id}" --modules "${WORK}/modules" --backend "${backend}" --cert-dir "${WORK}/${id}-pki" \
    --tls-ca "${WORK}/data/pki/ca.crt" --enroll-token-file "${WORK}/${id}.token" >>"${OUT}/${id}.log" 2>&1 &
  AGENT_PID[${side}]=$!
  PIDS+=($!)
  local i
  for ((i = 0; i < 150; i++)); do
    agent_online "${id}" && return 0
    kill -0 "${AGENT_PID[${side}]}" 2>/dev/null || break
    sleep 0.1
  done
  tail -n 20 "${OUT}/${id}.log" >&2
  die "agent ${id} did not come online"
}

stop_agent() {
  local side="$1"
  # A background job of a script ignores SIGINT.
  kill -TERM "${AGENT_PID[${side}]}" 2>/dev/null || true
  wait "${AGENT_PID[${side}]}" 2>/dev/null || true
}

cleanup() {
  local pid
  for pid in "${PIDS[@]}"; do
    kill -KILL "${pid}" 2>/dev/null || true
  done
  "${HARNESS}" down >/dev/null 2>&1 || true
  rm -rf "${WORK}"
}

# test_file NAME writes OUT/NAME/test.yaml, a test as a user writes it: the
# clients on this computer and the servers on agent-b. MIX holds the lines of
# the mix, RATE the sessions per second, and SECONDS_ the duration.
test_file() {
  local name="$1"
  mkdir -p "${OUT}/${name}"
  cat >"${OUT}/${name}/test.yaml" <<EOF
apiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata: { name: ${name//_/-} }
topology: app_sim
network:
  ports:
    - { name: client0, location: local/${TEST_IF} }
    - { name: server0, location: agent-b/${TEST_IF} }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: ${CLIENTS}, count: 16 }
    - { name: servers, port: server0, role: server, ipv4: ${SERVERS}, count: 1 }
profile:
  basis: sessions
  mix:
${MIX}
load:
  objective: { type: sessions_per_second, value: ${RATE:-10} }
  phases:
    - { name: steady, duration_s: ${SECONDS_:-3}, shape: hold }
timeline: { seed: 7 }
criteria:
  - { metric: sessions.failed_ratio, op: "==", value: 0 }
EOF
}

# run_file NAME runs OUT/NAME/test.yaml with fps and keeps what fps says:
# start.json or refused.txt, run.json, report.json, and report.txt.
run_file() {
  local name="$1" config run
  local dir="${OUT}/${name}"
  rm -f "${dir}/refused.txt" "${dir}/report.json"
  if ! config="$(fps config upload "${dir}/test.yaml" --json 2>"${dir}/refused.txt")"; then
    return 0
  fi
  config="$(python3 -I -c 'import json,sys; print(json.load(sys.stdin)["id"])' <<<"${config}")"
  if ! fps config validate --id "${config}" >"${dir}/validate.txt" 2>&1; then
    cp "${dir}/validate.txt" "${dir}/refused.txt"
    return 0
  fi
  if ! fps run start "${config}" --agent local --agent agent-b --json >"${dir}/start.json" 2>"${dir}/refused.txt"; then
    return 0
  fi
  rm -f "${dir}/refused.txt"
  run="$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "${dir}/start.json")"
  local rc=0
  timeout "${RUN_LIMIT:-180}" ip netns exec "${NS_A}" env "FPS_HISTORY_FILE=${WORK}/history" "${FPS}" \
    --url "http://${REST}" --token-file "${WORK}/token" watch "${run}" --lines >"${dir}/watch.txt" 2>&1 || rc=$?
  echo "${rc}" >"${dir}/exit"
  [[ "${rc}" -ne 124 ]] || die "${name}: the run did not end, see ${dir}/watch.txt"
  fps run show "${run}" --json >"${dir}/run.json"
  fps report "${run}" --format json >"${dir}/report.json" || true
  fps report "${run}" >"${dir}/report.txt" || true
  fps report "${run}" --format csv >"${dir}/report.csv" || true
}
