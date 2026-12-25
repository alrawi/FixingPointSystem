# SPDX-License-Identifier: GPL-3.0-only
# shellcheck shell=bash
#
# The cases and the scenarios of run.sh. The file is sourced after lib.sh.

WEB_AND_NAMES='    - { scenario: http1/single_fetch, weight: 1 }
    - { scenario: dns/lookup_a, weight: 1 }'
WEB_AND_DIRECTORY='    - { scenario: http1/single_fetch, weight: 1 }
    - { scenario: ldap/rootdse_probe, weight: 1 }'

# forward RULE [POLICY] sets what the routing firewall does with what it
# forwards.
forward() {
  echo "chain forward { type filter hook forward priority 0; policy ${2:-accept}; $1; }" | fw_rules inet
}

# saw_packets FAMILY is true when the counter of the case's rule moved.
saw_packets() {
  local rules
  rules="$(on fw nft list table "$1" case)"
  grep -q 'counter packets [1-9]' <<<"${rules}"
}

# preflight NAME EXIT FINDING... runs fps preflight on OUT/NAME/test.yaml and
# compares its exit code and the findings of --json, not its sentences. A
# finding WANT may name alternatives, as ok|still_running.
preflight() {
  judge_preflight "$@"
  mgmt_is_clean
}

# run_preflight_only NAME is for the known bug: preflight says that all is
# well, and its packets cross the management link.
run_preflight_only() {
  judge_preflight "$1" 0 ok ok
}

judge_preflight() {
  local name="$1" want="$2" rc=0
  shift 2
  timeout 200 ip netns exec "${NS_A}" env "FPS_HISTORY_FILE=${WORK}/history" "${FPS}" --url "http://${REST}" \
    --token-file "${WORK}/token" preflight "${OUT}/${name}/test.yaml" --json >"${OUT}/${name}/preflight.json" \
    2>"${OUT}/${name}/preflight.log" || rc=$?
  python3 -I "${HERE}/check_preflight.py" "${OUT}/${name}/preflight.json" "${rc}" "${want}" "$@" ||
    die "${name}: preflight differs, see ${OUT}/${name}"
}

# judge NAME CASE runs OUT/NAME/test.yaml and checks the result and that no
# test traffic crossed the management link.
judge() {
  run_file "$1"
  python3 -I "${HERE}/check.py" "${OUT}/$1" "$2" || die "$1: see ${OUT}/$1"
  mgmt_is_clean
}

# one NAME CASE MIX
one() {
  MIX="$3" test_file "$1"
  judge "$1" "$2"
}

# both_directions runs clients on A against servers on B and clients on B
# against servers on A in one test. A session of the second direction lasts
# about 10 s and outlives the load of both.
both_directions() {
  on a ip route add local "${BACK_SERVERS}" dev lo
  on b ip route add local "${BACK_CLIENTS}" dev lo
  on a ip route add "${BACK_CLIENTS}" via 10.1.0.1 dev "${TEST_IF}"
  on b ip route add "${BACK_SERVERS}" via 10.2.0.1 dev "${TEST_IF}"
  on fw ip route add "${BACK_CLIENTS}" via 10.2.0.2
  on fw ip route add "${BACK_SERVERS}" via 10.1.0.2
  mkdir -p "${OUT}/both"
  cat >"${OUT}/both/test.yaml" <<YAML
apiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata: { name: both }
topology: app_sim
network:
  ports:
    - { name: client0, location: local/${TEST_IF} }
    - { name: server0, location: agent-b/${TEST_IF} }
    - { name: client1, location: agent-b/${TEST_IF} }
    - { name: server1, location: local/${TEST_IF} }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: ${CLIENTS}, count: 16 }
    - { name: servers, port: server0, role: server, ipv4: ${SERVERS}, count: 1 }
    - { name: clients-back, port: client1, role: client, ipv4: ${BACK_CLIENTS}, count: 16 }
    - { name: servers-back, port: server1, role: server, ipv4: ${BACK_SERVERS}, count: 1 }
profile:
  basis: sessions
  mix:
    - { scenario: http1/single_fetch, weight: 1, client_pool: clients, server_pool: servers }
    - { scenario: mqtt/keepalive, weight: 1, client_pool: clients-back, server_pool: servers-back, params: { keepalive: 5, pings: 2 } }
load:
  objective: { type: sessions_per_second, value: 4 }
  phases:
    - { name: steady, duration_s: 3, shape: hold }
timeline: { seed: 7 }
criteria:
  - { metric: sessions.failed_ratio, op: "==", value: 0 }
YAML
  judge both passed
  python3 -I - "${OUT}/both/report.json" <<'PY' || die "both: a direction did not run whole"
import json
import sys

entries = {s["scenario"]: s for s in json.load(open(sys.argv[1]))["scenarios"]}
for name in ("single_fetch", "keepalive"):
    e = entries[name]
    print(f"both: {name} started {e['sessions_attempted']}, succeeded {e['sessions_succeeded']}")
    if e["sessions_attempted"] == 0 or e["sessions_succeeded"] != e["sessions_attempted"]:
        sys.exit(1)
PY
  on a ip route del local "${BACK_SERVERS}" dev lo
  on b ip route del local "${BACK_CLIENTS}" dev lo
  on a ip route del "${BACK_CLIENTS}"
  on b ip route del "${BACK_SERVERS}"
  on fw ip route del "${BACK_CLIENTS}"
  on fw ip route del "${BACK_SERVERS}"
}

# transparent turns the firewall into a bridge with no address, so both test
# ports are on one link.
transparent() {
  fw_clear
  on fw ip addr flush dev cli0
  on fw ip addr flush dev srv0
  on fw ip link add br0 type bridge
  on fw ip link set cli0 master br0
  on fw ip link set srv0 master br0
  on fw ip link set br0 up
  on a ip route replace "${SERVERS}" dev "${TEST_IF}"
  on b ip route replace "${CLIENTS}" dev "${TEST_IF}"
  one bridge-open passed "${WEB_AND_DIRECTORY}"
  echo "chain forward { type filter hook forward priority 0; policy accept; tcp dport 8080 counter drop; }" |
    fw_rules bridge
  one bridge-port port-dropped "${WEB_AND_DIRECTORY}"
  saw_packets bridge || die "the bridge rule saw no packet"
  fw_clear
  on fw ip link del br0
  on fw ip addr add 10.1.0.1/24 dev cli0
  on fw ip addr add 10.2.0.1/24 dev srv0
  routed_up
}

# long_sessions runs preflight on scenarios whose sessions can outlast its
# wait: a session of ntp/poll_cycle takes 192 s, and a SIP call some seconds.
long_sessions() {
  local poll='    - { scenario: ntp/poll_cycle, weight: 1 }'
  local call='    - { scenario: sip_rtp/call_pcmu, weight: 1 }'
  fw_clear
  MIX="${poll}" test_file poll-open
  preflight poll-open 0 'ok|still_running'
  MIX="${call}" test_file call-open
  preflight call-open 0 'ok|still_running'
  # The first request passes and every answer is dropped.
  forward "ip saddr ${SERVERS} meta l4proto udp drop"
  MIX="${poll}" test_file poll-answers
  preflight poll-answers 1 'data_dropped|no_answers'
  # The signalling passes and the voice is dropped.
  forward "udp dport != 5060 drop"
  MIX="${call}" test_file call-media
  preflight call-media 1 data_dropped
  fw_clear
}

# missing_address takes the addresses of the clients from their computer.
missing_address() {
  fw_clear
  on a ip route del local "${CLIENTS}" dev lo
  MIX="${WEB_AND_NAMES}" test_file no-address
  preflight no-address 2 agent_setup
  on a ip route add local "${CLIENTS}" dev lo
}

mgmt_packets() {
  on a nft list counter inet mgmt_watch test_packets | sed -n 's/.*packets \([0-9]*\) .*/\1/p'
}

# What the product does when the servers' computer sends its answers through
# the management network: passes is today's bug #1006, and refused is the
# state after its fix. This is the line to change.
NOWAY_DEFAULT=passes

# The answers go around the firewall, and the run and preflight both say that
# all is well. It fails when the product learns to notice it.
noway_default_passes() {
  local around side
  run_file noway-default
  python3 -I "${HERE}/check.py" "${OUT}/noway-default" passed ||
    die "noway-default: the product no longer passes this test, set NOWAY_DEFAULT=refused"
  around="$(mgmt_packets)"
  [[ "${around}" -gt 0 ]] || die "noway-default: no answer went over the management link"
  log "KNOWN BUG #1006: noway-default passed, with ${around} test packets on the management link of computer A"
  reset_mgmt
  run_preflight_only noway-default
  [[ "$(mgmt_packets)" -gt 0 ]] || die "noway-default: preflight sent nothing over the management link"
  reset_mgmt
}

# The servers' agent refuses the plan and says which command repairs it.
noway_default_refused() {
  run_file noway-default
  local want
  for want in 'would pass by the device under test' 'ip route replace'; do
    grep -q "${want}" "${OUT}/noway-default/report.json" ||
      die "noway-default: the run was not refused with: ${want}"
  done
  preflight noway-default 2 agent_setup
}

reset_mgmt() {
  local side
  for side in a b; do
    on "${side}" nft reset counter inet mgmt_watch test_packets >/dev/null
  done
}

# no_way_back takes the route to the clients from the computer of the servers.
no_way_back() {
  fw_clear
  on b ip route del "${CLIENTS}"
  one noway nothing "${WEB_AND_NAMES}"
  preflight noway 1 nothing_arrives nothing_arrives

  # A computer has a default route through its management network.
  on b ip route add default via "${MGMT_A}" dev mgmt0
  MIX="${WEB_AND_NAMES}" test_file noway-default
  "noway_default_${NOWAY_DEFAULT}"

  # The page adds an unreachable route behind the route, which closes this.
  on b ip route add unreachable "${CLIENTS}" metric 4000
  one noway-guarded nothing "${WEB_AND_NAMES}"
  preflight noway-guarded 1 nothing_arrives nothing_arrives
  on b ip route del unreachable "${CLIENTS}" metric 4000
  on b ip route del default
  routed_up
}

forced_af_xdp() {
  stop_agent b
  start_agent b af_xdp
  MIX="${WEB_AND_NAMES}" test_file af-xdp
  judge af-xdp refused-af-xdp
  stop_agent b
  start_agent b

  # On a port with a driver, which a namespace does not have, the agent refuses
  # the plan of one side instead. The standalone mode, which checks no port,
  # shows that text with the example plan of the servers.
  local rc=0
  python3 -I -c 'import json, sys
plan = json.load(open(sys.argv[1]))
plan["backend"] = "BACKEND_AF_XDP"
json.dump(plan, open(sys.argv[2], "w"))' "${ROOT}/contracts/examples/plans/split_server.json" "${WORK}/split_server.json"
  on b timeout 60 "${AGENT}" run --plan "${WORK}/split_server.json" --modules "${ROOT}/contracts/examples/modules" \
    >"${OUT}/af-xdp/standalone.log" 2>&1 || rc=$?
  [[ "${rc}" -ne 0 && "${rc}" -ne 124 ]] || die "af-xdp: the standalone agent did not refuse the plan (${rc})"
  grep -o 'AF_XDP holds both sides of a session in one process.*' "${OUT}/af-xdp/standalone.log" ||
    die "af-xdp: no refusal of the split plan, see ${OUT}/af-xdp/standalone.log"
}

run_cases() {
  fw_clear
  one open passed "${WEB_AND_NAMES}"
  preflight open 0 ok ok

  forward "tcp dport 8080 drop"
  one port port-dropped "${WEB_AND_DIRECTORY}"
  preflight port 1 nothing_arrives ok

  forward "counter" drop
  one all nothing "${WEB_AND_NAMES}"
  preflight all 1 nothing_arrives nothing_arrives

  # A SYN is 60 bytes here and a bare ACK 52, so the handshake passes.
  forward "meta l4proto tcp ip length > 60 drop"
  one handshake data-dropped '    - { scenario: http1/single_fetch, weight: 1 }'
  preflight handshake 1 data_dropped

  forward "ip saddr ${SERVERS} meta l4proto udp drop"
  one udp-answers answers-dropped '    - { scenario: dns/lookup_a, weight: 1 }'
  preflight udp-answers 1 no_answers

  fw_clear
  on fw nft -f - <<NFT
table ip case {
  chain postrouting {
    type nat hook postrouting priority srcnat; policy accept;
    ip saddr ${CLIENTS} oifname "srv0" counter masquerade
  }
}
NFT
  # The servers no longer see the addresses of the clients.
  one nat passed "${WEB_AND_NAMES}"
  saw_packets ip || die "nat: nothing was translated"
  fw_clear

  long_sessions
  missing_address
  both_directions
  transparent
  no_way_back
  forced_af_xdp
}

run_modules() {
  local file scenario module name params want status=0 line
  fw_clear
  for file in "${ROOT}"/modules/*/scenarios/*.yaml; do
    module="$(basename "$(dirname "$(dirname "${file}")")")"
    [[ -f "${ROOT}/modules/${module}/manifest.yaml" && "${module}" != _template && "${module}" != content ]] || continue
    scenario="${module}/$(basename "${file}" .yaml)"
    line="$(awk -F'\t' -v s="${scenario}" '$1 == s' "${HERE}/scenarios.tsv")"
    params="$(cut -f2 <<<"${line}")"
    want="$(cut -f3 <<<"${line}")"
    if [[ -z "${params}" || "${params}" == - ]]; then
      params=""
    else
      params=", params: { ${params} }"
    fi
    name="module-${scenario/\//-}"
    MIX="    - { scenario: ${scenario}, weight: 1${params} }" RATE=3 SECONDS_=2 test_file "${name}"
    run_file "${name}"
    if python3 -I "${HERE}/check.py" "${OUT}/${name}" passed >"${OUT}/${name}/check.txt" 2>&1; then
      if [[ "${want}" == fail ]]; then
        log "${scenario} passes: take it off scenarios.tsv"
        status=1
      else
        log "${scenario}: $(head -n 1 "${OUT}/${name}/check.txt")"
      fi
    elif [[ "${want}" == fail ]]; then
      log "${scenario}: fails, as scenarios.tsv says: $(head -n 1 "${OUT}/${name}/check.txt")"
    else
      log "${scenario}: FAILED: $(cat "${OUT}/${name}/check.txt")"
      status=1
    fi
  done
  mgmt_is_clean
  [[ "${status}" -eq 0 ]] || die "modules: the scenarios above differ from scenarios.tsv"
}
