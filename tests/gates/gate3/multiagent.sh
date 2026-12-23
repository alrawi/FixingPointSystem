#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Multiagent stage of the Gate 3 suite: one run of one configuration on three
# real agents through a real controller.
#
#   sudo tests/gates/gate3/multiagent.sh FPS_CONTROLLER FPS_AGENT OUT_DIR
#
# The stage brings up the QA-01 harness and puts one agent with the kernel
# backend and both sides into each of its three namespaces. The controller runs
# in the router namespace. One POST /v1/runs starts the configuration on the
# three agents, so the controller splits the host pools and the rate over them,
# and every agent runs the sessions of its own slices on the loopback of its
# namespace, where the stage records them. The stage also records the control
# traffic, from which agent_finals.py takes the final counters of each agent.
#
# The files are in OUT_DIR/multiagent and gate3_report.py judges them. A run
# that does not complete or does not pass is a result and not a fault of the
# stage, so the files are written and the report fails the gate. Exit codes are
# 0 when the files are written and 2 when the stage cannot run.
#   FPS_GATE3_RATE      sessions per second of the run, 90
#   FPS_GATE3_STEADY_S  seconds of the steady phase, 20
#   FPS_NETNS           name prefix of the harness, gate3
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
readonly here root
harness="$root/tests/harness/netns.sh"
rate=${FPS_GATE3_RATE:-90}
steady=${FPS_GATE3_STEADY_S:-20}

die() {
  echo "multiagent.sh: $*" >&2
  exit 2
}

log() {
  echo "multiagent.sh: $*" >&2
}

[[ $# -eq 3 ]] || die "usage: multiagent.sh FPS_CONTROLLER FPS_AGENT OUT_DIR"
[[ $EUID -eq 0 ]] || die "this stage needs root for the namespace harness"
controller=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
agent=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
[[ -x $controller ]] || die "controller binary $1 is not executable"
[[ -x $agent ]] || die "agent binary $2 is not executable"
# The stage judges the agent that ships, the static musl build of release.yml (QA-17).
agent_target=$(python3 -I -c 'import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import qa06_host as host
target = host.agent_target(Path(sys.argv[2]))
print(target)
sys.exit(target != host.SHIPPED_TARGET)' "$here/../../../bench/qa06" "$agent") ||
  die "agent binary $2 is $agent_target and not the build that ships: make build-qa-gate3"
for cmd in curl tar ip tcpdump tshark ndpiReader python3; do
  command -v "$cmd" >/dev/null 2>&1 || die "missing command $cmd"
done
mkdir -p "$3"
out=$(cd "$3" && pwd)/multiagent
rm -rf "$out"
mkdir -p "$out/agents" "$out/captures" "$out/work/modules"
work=$out/work
readonly controller agent out work

export FPS_NETNS=${FPS_NETNS:-gate3}
export FPS_STATE_DIR=$work/state
rest=127.0.0.1:7080
grpc_port=7443
admin=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
runner=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
# Agent ids, their namespaces, and the address at which each dials the controller.
agents=(gate3-a gate3-b gate3-c)
arms=(client server router)
dials=()
captures=()

fail() {
  echo "multiagent.sh: $*" >&2
  local f
  for f in "$out"/*.log; do
    echo "--- last lines of $(basename "$f")" >&2
    tail -n 20 "$f" >&2 || true
  done
  exit 2
}

cleanup() {
  stop_captures
  "$harness" down >/dev/null 2>&1 || true
  # The work directory holds the tokens of this run, the database, and copies of
  # the modules. It goes on every exit, so a stage that failed leaves none of it
  # to the artifact that the workflow uploads.
  rm -rf "$work"
}

stop_captures() {
  local pid
  for pid in "${captures[@]}"; do
    kill -INT "$pid" 2>/dev/null || true
  done
  for pid in "${captures[@]}"; do
    wait "$pid" 2>/dev/null || true
  done
  captures=()
}
trap cleanup EXIT

"$harness" up
info() {
  "$harness" info | sed -n "s/^$1=//p"
}
dials=("$(info CLIENT_GW)" "$(info SERVER_GW)" 127.0.0.1)

# Every agent needs an interface of the same name for the ports of the
# configuration. The client and server namespaces have eth0 from the harness,
# and the router namespace gets one end of a veth pair.
ip -n "$FPS_NETNS-router" link add eth0 type veth peer name eth0peer
ip -n "$FPS_NETNS-router" link set eth0 up
ip -n "$FPS_NETNS-router" link set eth0peer up

# The pools become local routes on the loopback of every namespace (AnyIP). The
# compiler gives each agent its own slice of each pool, and the report checks
# that the captures of the agents share no address.
for arm in "${arms[@]}"; do
  for pool in 198.18.0.0/24 198.19.0.0/24; do
    "$harness" exec "$arm" ip route add local "$pool" dev lo
  done
done

# capture ARM IFACE FILE FILTER... starts tcpdump and waits until it listens.
capture() {
  local arm=$1 iface=$2 file=$3 errlog
  shift 3
  errlog=$work/$(basename "$file").tcpdump.log
  ip netns exec "$FPS_NETNS-$arm" tcpdump -Z root -i "$iface" -s 0 -B 32768 --immediate-mode -U \
    -w "$file" "$@" 2>"$errlog" &
  captures+=($!)
  for _ in $(seq 100); do
    grep -q 'listening on' "$errlog" 2>/dev/null && return 0
    sleep 0.1
  done
  fail "tcpdump did not start: $(cat "$errlog")"
}
# The control capture starts before the agents connect, because the headers of
# HTTP/2 can only be read from the start of a connection.
capture router any "$out/control.pcapng" "tcp port $grpc_port"

cat >"$work/controller.yaml" <<EOC
listen: $rest
grpc_listen: 0.0.0.0:$grpc_port
# The plain mode keeps the control traffic readable for the final counters.
insecure_plain_grpc: true
log_level: debug
data_dir: $work/data
tokens:
  - { name: admin, scope: admin, token: $admin }
  - { name: gate3, scope: run, token: $runner }
EOC
"$harness" exec router "$controller" -config "$work/controller.yaml" 2>"$out/controller.log" &
disown

call() {
  local method=$1 path=$2 token=$3
  shift 3
  "$harness" exec router curl -sS --fail-with-body -X "$method" -H "Authorization: Bearer $token" \
    "$@" "http://$rest$path" || fail "$method $path failed"
}

json_field() {
  python3 -I -c 'import json, sys
v = json.load(sys.stdin)
for k in sys.argv[1].split("."):
    v = v.get(k)
print("" if v is None else v)' "$1"
}

up=""
for _ in $(seq 150); do
  if "$harness" exec router curl -s -o /dev/null "http://$rest/v1/agents" 2>/dev/null; then
    up=1
    break
  fi
  sleep 0.1
done
[[ -n $up ]] || fail "the controller did not listen on $rest"

# The modules are copies of the tracked trees, so build output in the checkout
# cannot change their digests.
for name in http1 dns; do
  if git -c safe.directory="$root" -C "$root" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    (cd "$root" && git -c safe.directory="$root" ls-files -z "modules/$name" | tar --null -T - -cf -) |
      tar -xf - -C "$work"
  else
    cp -R "$root/modules/$name" "$work/modules/"
  fi
  (cd "$work/modules/$name" && tar -czf "$work/$name.tar.gz" -- *)
done

agent_state() {
  call GET /v1/agents "$runner" | python3 -I -c 'import json, sys
for a in json.load(sys.stdin):
    if a.get("id") == sys.argv[1]:
        print(a.get("state", ""))' "$1"
}

for i in "${!agents[@]}"; do
  id=${agents[$i]}
  call POST /v1/agents "$admin" -H 'Content-Type: application/json' -d "{\"id\":\"$id\"}" >/dev/null
  "$harness" exec "${arms[$i]}" "$agent" connect --controller "http://${dials[$i]}:$grpc_port" \
    --agent-id "$id" --modules "$work/modules" --side both --backend kernel 2>"$out/$id.log" &
  disown
  state=""
  for _ in $(seq 150); do
    state=$(agent_state "$id")
    [[ $state == online ]] && break
    sleep 0.1
  done
  [[ $state == online ]] || fail "agent $id is ${state:-absent}, want online"
done
call GET /v1/agents "$runner" >"$out/agents.json"

for name in http1 dns; do
  call POST /v1/modules "$admin" -H 'Content-Type: application/gzip' \
    --data-binary "@$work/$name.tar.gz" >/dev/null
done

sed -e "s/@RATE@/$rate/g" -e "s/@STEADY_S@/$steady/g" "$here/test-config.yaml" >"$out/test-config.yaml"
config=$(call POST /v1/configs "$runner" -H 'Content-Type: application/yaml' \
  --data-binary "@$out/test-config.yaml" | json_field id)
valid=$(call POST "/v1/configs/$config:validate" "$runner")
[[ $(json_field valid <<<"$valid") == True ]] || fail "the configuration is not valid: $valid"

for i in "${!agents[@]}"; do
  capture "${arms[$i]}" lo "$out/captures/${agents[$i]}.pcapng" 'net 198.18.0.0/24 or net 198.19.0.0/24'
done

run=$(call POST /v1/runs "$runner" -H 'Content-Type: application/json' \
  -d "{\"config_id\":\"$config\",\"agents\":[\"${agents[0]}\",\"${agents[1]}\",\"${agents[2]}\"]}" |
  json_field id)
log "run $run started on ${agents[*]}"
state=""
deadline=$((SECONDS + steady + 180))
while ((SECONDS < deadline)); do
  state=$(call GET "/v1/runs/$run" "$runner" | json_field state)
  case $state in completed | failed | aborted) break ;; esac
  sleep 0.2
done
log "run $run is ${state:-unknown}"
# The last packets and the final snapshots are on their way.
sleep 2
stop_captures

call GET "/v1/runs/$run" "$runner" >"$out/run.json"
# A run that did not end has no report, which the gate report then says.
"$harness" exec router curl -sS --fail -H "Authorization: Bearer $runner" \
  "http://$rest/v1/runs/$run/report" >"$out/run-report.json" || rm -f "$out/run-report.json"

tshark -r "$out/control.pcapng" -d "tcp.port==$grpc_port,http2" -Y "tcp.dstport == $grpc_port && grpc" \
  -T fields -e grpc.message_data -E occurrence=a -E aggregator=, |
  python3 -I "$here/agent_finals.py" "$out/agents" "$run" ||
  log "the final counters of the agents could not be read"

for id in "${agents[@]}"; do
  pcap=$out/captures/$id.pcapng
  tshark -r "$pcap" -T fields -e ip.src -e ip.dst | tr '\t' '\n' | sort -u >"$out/captures/$id.hosts.txt"
  # The runner counts the sessions of the capture. Its exit code 1 means that a
  # check of its own failed, which the counts do not depend on.
  rc=0
  (cd "$root" && python3 -m realism score --pcap "$pcap" --labels "$root/tests/gates/gate1/expected.yaml" \
    --parsers none --output "$out/captures/$id.realism.json" >/dev/null) || rc=$?
  [[ $rc -ne 2 ]] || log "the realism runner could not score $pcap"
  # When the agent opened its TCP connections, for the check that the agents do
  # not send in step.
  starts=$out/captures/$id.starts.json
  # A request that was sent again is left out: the check compares by position.
  tshark -r "$pcap" -Y 'tcp.flags.syn == 1 && tcp.flags.ack == 0 && !tcp.analysis.retransmission' \
    -T fields -e frame.time_epoch |
    python3 -I "$here/syn_starts.py" "$pcap" "$starts" || {
    rm -f "$starts"
    log "the connection starts of $pcap could not be read"
  }
done

commit=$(git -c safe.directory="$root" -C "$root" rev-parse --short HEAD 2>/dev/null || echo unknown)
ran_on=$(python3 -I "$here/ran_on.py")
allocator=$(sed -n 's/^fps-agent: allocator //p' "$out"/gate3-*.log | sort -u)
python3 -I -c 'import json, sys
keys = ("run_id", "run_state", "rate", "steady_s", "commit")
doc = dict(zip(keys, sys.argv[1:6]))
doc["ran_on"] = json.loads(sys.argv[7])
doc["agent_target"], doc["agent_allocator"] = sys.argv[8:10]
doc["agents"] = sys.argv[10:]
json.dump(doc, open(sys.argv[6] + "/context.json", "w"), indent=2)' \
  "$run" "${state:-unknown}" "$rate" "$steady" "$commit" "$out" "$ran_on" \
  "$agent_target" "$allocator" "${agents[@]}"
