#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Runs the command blocks of docs/wiki/Two-Machines.md as they are written
# (QA-19). Computer A is this host, with the permanent install of fps setup and
# its systemd units. Computer B and the firewall are network namespaces. The
# names and the addresses are those of the page.
#
#   sudo tests/gates/split/guide.sh CONTROLLER AGENT FPS OUT
#
# It changes this host and takes the changes back: fps setup and fps uninstall
# --purge, the interfaces eth1 and mgmt0, and routes to 198.18.0.0/15. It
# refuses to start when one of them exists. Without systemd it does nothing and
# ends with code 0, unless FPS_SPLIT_GUIDE=require. Use it on a throwaway host.
#
# A bash block of the page needs a line "<!-- split:NAME -->" above it, and a
# name that this script does not run fails the test.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "${HERE}/../../.." && pwd)"
readonly HERE ROOT
readonly PAGE="${ROOT}/docs/wiki/Two-Machines.md"
readonly NS_B=qa19g-b NS_FW=qa19g-fw

die() {
  echo "guide.sh: $*" >&2
  exit 1
}

log() {
  echo "guide.sh: $*" >&2
}

[[ $# -eq 4 ]] || die "usage: guide.sh CONTROLLER AGENT FPS OUT"
[[ "${EUID}" -eq 0 ]] || die "this test needs root"
if [[ ! -d /run/systemd/system ]]; then
  [[ "${FPS_SPLIT_GUIDE:-}" != require ]] || die "this host does not run systemd"
  log "SKIPPED: the page installs with fps setup, and this host does not run systemd"
  exit 0
fi
for path in /etc/fps /opt/fixingpoint /var/lib/fps /usr/local/bin/fps; do
  [[ ! -e "${path}" ]] || die "${path} exists, and this test would remove the install"
done
for link in eth1 mgmt0; do
  ! ip link show "${link}" >/dev/null 2>&1 || die "the interface ${link} exists on this host"
done
CONTROLLER="$1" AGENT="$2" FPS="$3"
mkdir -p "$4"
OUT="$(cd "$4" && pwd)"

# The two download directories, which only root can change.
WORK="$(mktemp -d /var/tmp/qa19-guide.XXXXXX)"
A_DIR="${WORK}/a" B_DIR="${WORK}/b" BLOCKS="${WORK}/blocks"

cleanup() {
  local rc=$?
  journalctl --no-pager -u fps-controller -u fps-agent -n 200 >"${OUT}/journal.log" 2>&1 || true
  ip netns pids "${NS_B}" 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true
  [[ ! -x /usr/local/bin/fps ]] || /usr/local/bin/fps uninstall --purge >"${OUT}/uninstall.log" 2>&1 || true
  ip route del local 198.18.0.0/24 dev lo 2>/dev/null || true
  ip link del eth1 2>/dev/null || true
  ip link del mgmt0 2>/dev/null || true
  ip netns del "${NS_B}" 2>/dev/null || true
  ip netns del "${NS_FW}" 2>/dev/null || true
  rm -rf "/etc/netns/${NS_B}"
  rm -rf "${WORK}"
  exit "${rc}"
}
trap cleanup EXIT

umask 022
mkdir -p "${A_DIR}/modules" "${BLOCKS}"
install -m 0755 "${CONTROLLER}" "${A_DIR}/fps-controller"
install -m 0755 "${AGENT}" "${A_DIR}/fps-agent"
install -m 0755 "${FPS}" "${A_DIR}/fps"
for name in $("${ROOT}/tools/release/modules.sh" "${ROOT}"); do
  cp -R "${ROOT}/modules/${name}" "${A_DIR}/modules/${name}"
done
# The list leaves itself out, so find does not read what sha256sum writes.
# shellcheck disable=SC2094
(cd "${A_DIR}" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum >SHA256SUMS)
cp -R "${A_DIR}" "${B_DIR}"

# Take the blocks from the page.
python3 -I - "${PAGE}" "${BLOCKS}" <<'PY'
import re
import sys

page, out = sys.argv[1:]
text = open(page, encoding="utf-8").read()
found = re.findall(r"^<!-- split:([a-z-]+) -->\n```bash\n(.*?)^```$", text, re.M | re.S)
total = len(re.findall(r"^```bash$", text, re.M))
if len(found) != total:
    sys.exit(f"guide.sh: {total - len(found)} bash blocks of the page have no split: line")
want = {
    "a-address", "b-address", "a-route", "b-route", "a-setup", "a-open", "a-token", "copy", "b-agent",
    "a-testfile", "a-preflight", "b-guard", "a-run", "a-report", "a-transparent", "b-transparent",
}
names = [name for name, _ in found]
if sorted(names) != sorted(want):
    sys.exit(f"guide.sh: the page has the blocks {sorted(names)}, and the test runs {sorted(want)}")
for name, body in found:
    open(f"{out}/{name}.sh", "w", encoding="utf-8").write(body)
PY

# The cables, and the management addresses that the computers already have.
# ip netns exec shows this file as /etc/hosts, so that sudo on computer B finds
# the name of the host without a DNS server.
mkdir -p "/etc/netns/${NS_B}"
printf '127.0.0.1 localhost\n127.0.1.1 %s\n' "$(hostname)" >"/etc/netns/${NS_B}/hosts"
ip netns add "${NS_B}"
ip netns add "${NS_FW}"
ip -n "${NS_B}" link set lo up
ip -n "${NS_FW}" link set lo up
ip link add eth1 type veth peer name cli0 netns "${NS_FW}"
ip -n "${NS_B}" link add eth1 type veth peer name srv0 netns "${NS_FW}"
ip link add mgmt0 type veth peer name mgmt0 netns "${NS_B}"
ip addr add 10.10.0.1/24 dev mgmt0
ip link set mgmt0 up
ip -n "${NS_B}" addr add 10.10.0.2/24 dev mgmt0
ip -n "${NS_B}" link set mgmt0 up
fw() {
  ip netns exec "${NS_FW}" "$@"
}
fw ip addr add 10.1.0.1/24 dev cli0
fw ip addr add 10.2.0.1/24 dev srv0
fw ip link set cli0 up
fw ip link set srv0 up
fw sysctl -qw net.ipv4.ip_forward=1

# a NAME runs a block on computer A, b NAME on computer B, in the download.
a() {
  log "computer A: $1"
  (cd "${A_DIR}" && timeout 300 bash -euo pipefail "${BLOCKS}/$1.sh")
}
b() {
  log "computer B: $1"
  (cd "${B_DIR}" && ip netns exec "${NS_B}" bash -euo pipefail "${BLOCKS}/$1.sh")
}

a a-address
b b-address
fw ip route add 198.18.0.0/24 via 10.1.0.2
fw ip route add 198.19.0.0/24 via 10.2.0.2
a a-route
b b-route
a a-setup
a a-open
a a-token
# scp has no second computer here: the block has to name the two files.
grep -q 'agent-b.token ca.crt' "${BLOCKS}/copy.sh" || die "the copy block does not name the two files"
cp "${A_DIR}/agent-b.token" "${A_DIR}/ca.crt" "${B_DIR}/"

agent_b_online() {
  local token i
  token="$(/usr/local/bin/fps token)"
  for ((i = 0; i < 200; i++)); do
    if curl -s -H "Authorization: Bearer ${token}" http://127.0.0.1:8443/v1/agents |
      python3 -I -c 'import json, sys
sys.exit(0 if any(a.get("id") == "agent-b" and a.get("state") == "online" for a in json.load(sys.stdin)) else 1)' 2>/dev/null; then
      return 0
    fi
    sleep 0.1
  done
  tail -n 30 "${OUT}/agent-b.log" >&2
  die "agent-b did not come online"
}
start_b() {
  b b-agent >>"${OUT}/agent-b.log" 2>&1 &
  agent_b_online
}
stop_b() {
  ip netns pids "${NS_B}" | xargs -r kill -TERM
  local i
  for ((i = 0; i < 100; i++)); do
    [[ -n "$(ip netns pids "${NS_B}")" ]] || return 0
    sleep 0.1
  done
  die "agent-b did not stop"
}
start_b
# The same command again, now without the token file, as the page says.
stop_b
[[ ! -e "${B_DIR}/agent-b.token" ]] || die "the agent kept its token file"
# The controller marks the agent offline before the new one is waited for.
sleep 2
start_b

a a-testfile
cp "${BLOCKS}/a-run.sh" "${WORK}/a-run.template"
cp "${BLOCKS}/a-report.sh" "${WORK}/a-report.template"

# preflight NAME WANT_EXIT runs the block of step 6, and takes the identifier
# of the configuration from the command that it prints.
preflight() {
  local name="$1" want="$2" rc=0 config
  a a-preflight >"${OUT}/${name}-preflight.txt" 2>&1 || rc=$?
  # Both computers read one clock here, and a busy runner can delay a heartbeat
  # past the 10 ms limit: once more then.
  if grep -q 'clock offset' "${OUT}/${name}-preflight.txt"; then
    log "${name}: preflight saw a clock offset on one clock, again"
    sleep 6
    rc=0
    a a-preflight >"${OUT}/${name}-preflight.txt" 2>&1 || rc=$?
  fi
  cat "${OUT}/${name}-preflight.txt"
  [[ "${rc}" -eq "${want}" ]] || die "${name}: preflight ended with code ${rc}, not ${want}"
  config="$(grep -om1 'cfg_[0-9a-f]\{8,\}' "${OUT}/${name}-preflight.txt" || true)"
  [[ -z "${config}" ]] || sed "s/CONFIG_ID/${config}/" "${WORK}/a-run.template" >"${BLOCKS}/a-run.sh"
}

# The route of the answers, as the page says to check it.
guard() {
  local route
  route="$(b b-guard)"
  echo "${route}"
  grep -q 'dev eth1' <<<"${route}" || die "computer B does not send the answers through the test port: ${route}"
}

# run_and_report NAME WANT_EXIT runs the blocks of steps 6 and 7.
run_and_report() {
  local name="$1" want="$2" rc=0 run
  a a-run >"${OUT}/${name}-watch.txt" 2>&1 || rc=$?
  if grep -q 'clock offset' "${OUT}/${name}-watch.txt"; then
    log "${name}: the run saw a clock offset on one clock, again"
    sleep 6
    rc=0
    a a-run >"${OUT}/${name}-watch.txt" 2>&1 || rc=$?
  fi
  cat "${OUT}/${name}-watch.txt"
  [[ "${rc}" -eq "${want}" ]] || die "${name}: the run ended with code ${rc}, not ${want}"
  run="$(grep -om1 'run_[0-9a-f]\{8,\}' "${OUT}/${name}-watch.txt")" || die "${name}: no run identifier"
  sed "s/RUN_ID/${run}/" "${WORK}/a-report.template" >"${BLOCKS}/a-report.sh"
  a a-report
  cp "${A_DIR}/report.html" "${OUT}/${name}.html"
}

# reports NAME TEXT fails when the web page of the report lacks TEXT.
reports() {
  grep -Eq "$2" "${OUT}/$1.html" || die "$1: the report does not say: $2"
}

WHOLE='Arrived at the servers: ([1-9][0-9]*) of \1 sessions'
preflight open 0
grep -q 'All is well' "${OUT}/open-preflight.txt" || die "open: preflight does not say that all is well"
guard
run_and_report open 0
reports open "${WHOLE}"

fw nft -f - <<'NFT'
table inet case {
  chain forward { type filter hook forward priority 0; policy accept; tcp dport 8080 drop; }
}
NFT
preflight blocked 1
grep -q '^Blocked' "${OUT}/blocked-preflight.txt" || die "blocked: preflight does not say Blocked"
run_and_report blocked 1
reports blocked 'sessions did not arrive at the servers'
fw nft delete table inet case

# A transparent firewall.
fw ip addr flush dev cli0
fw ip addr flush dev srv0
fw ip link add br0 type bridge
fw ip link set cli0 master br0
fw ip link set srv0 master br0
fw ip link set br0 up
a a-transparent
b b-transparent
preflight transparent 0
guard
run_and_report transparent 0
reports transparent "${WHOLE}"

log "passed: the blocks of the page"
