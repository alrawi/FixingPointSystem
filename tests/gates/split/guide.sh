#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Runs the command blocks of docs/wiki/Two-Machines.md as they are written
# (QA-19). Computer A is this host, with the permanent install of fps setup and
# its systemd units. Computer B is a container that boots systemd in a network
# namespace, and the firewall is another namespace. The names and the addresses
# are those of the page. join.sh then runs the cases that must not work.
#
#   sudo tests/gates/split/guide.sh CONTROLLER AGENT FPS OUT
#
# It changes this host and takes the changes back: fps setup and fps uninstall
# --purge, the interfaces eth1 and mgmt0, and routes to 198.18.0.0/15. It
# refuses to start when one of them exists. Without systemd it does nothing and
# ends with code 0, unless FPS_SPLIT_GUIDE=require. Use it on a throwaway host.
#
#   FPS_SPLIT_NEXT    an fps of a newer version, for the upgrade of computer B
#   FPS_SPLIT_B_ROOT  a root file system for computer B, which is not changed;
#                     without it debootstrap makes one from the Ubuntu archive
#
# Needs systemd-nspawn and debootstrap besides the tools of run.sh.
#
# A bash block of the page needs a line "<!-- split:NAME -->" above it, and a
# name that this script does not run fails the test. The blocks for version
# 1.1 are fenced as sh: nothing runs them since the page has the new commands.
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
for command in systemd-nspawn openssl; do
  command -v "${command}" >/dev/null || die "missing command ${command}"
done
[[ -n "${FPS_SPLIT_B_ROOT:-}" ]] || command -v debootstrap >/dev/null || die "missing command debootstrap"
for path in /etc/fps /opt/fixingpoint /var/lib/fps /usr/local/bin/fps; do
  [[ ! -e "${path}" ]] || die "${path} exists, and this test would remove the install"
done
for link in eth1 mgmt0; do
  ! ip link show "${link}" >/dev/null 2>&1 || die "the interface ${link} exists on this host"
done
CONTROLLER="$1" AGENT="$2" FPS="$3"
mkdir -p "$4"
OUT="$(cd "$4" && pwd)"

# The download directory of computer A, which only root can change, and the
# root file system of computer B with its download.
WORK="$(mktemp -d /var/tmp/qa19-guide.XXXXXX)"
A_DIR="${WORK}/a" B_ROOT="${WORK}/broot" BLOCKS="${WORK}/blocks"
B_DIR="${B_ROOT}/root/fixingpoint"
B_PID=""

cleanup() {
  local rc=$?
  journalctl --no-pager -u fps-controller -u fps-agent -n 200 >"${OUT}/journal.log" 2>&1 || true
  if [[ -n "${B_PID}" ]]; then
    b_exec journalctl --no-pager -u fps-agent -n 200 >"${OUT}/b-journal.log" 2>&1 || true
    kill -KILL "${B_PID}" 2>/dev/null || true
    wait "${B_PID}" 2>/dev/null || true
  fi
  ip netns pids "${NS_B}" 2>/dev/null | xargs -r kill -KILL 2>/dev/null || true
  [[ ! -x /usr/local/bin/fps ]] || /usr/local/bin/fps uninstall --purge >"${OUT}/uninstall.log" 2>&1 || true
  ip route del local 198.18.0.0/24 dev lo 2>/dev/null || true
  ip link del eth1 2>/dev/null || true
  ip link del mgmt0 2>/dev/null || true
  ip netns del "${NS_B}" 2>/dev/null || true
  ip netns del "${NS_FW}" 2>/dev/null || true
  ! mountpoint -q "${B_ROOT}" || umount -l "${B_ROOT}" || true
  ! mountpoint -q "${WORK}/over" || umount -l "${WORK}/over" || true
  rm -rf --one-file-system "${WORK:?}"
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

# Computer B: a root file system of its own.
if [[ -n "${FPS_SPLIT_B_ROOT:-}" ]]; then
  mkdir -p "${WORK}/over" "${B_ROOT}"
  # The upper layer of an overlay cannot be on an overlay.
  mount -t tmpfs tmpfs "${WORK}/over"
  mkdir "${WORK}/over/upper" "${WORK}/over/work"
  mount -t overlay overlay -o "lowerdir=${FPS_SPLIT_B_ROOT},upperdir=${WORK}/over/upper,workdir=${WORK}/over/work" "${B_ROOT}"
else
  log "computer B: debootstrap"
  timeout 900 debootstrap --variant=minbase --include=systemd,systemd-sysv,dbus,sudo,iproute2 \
    noble "${B_ROOT}" >"${OUT}/debootstrap.log" 2>&1 || die "debootstrap failed: $(tail -n 5 "${OUT}/debootstrap.log")"
fi
echo qa19-b >"${B_ROOT}/etc/hostname"
printf '127.0.0.1 localhost\n127.0.1.1 qa19-b\n' >"${B_ROOT}/etc/hosts"
mkdir -p "${B_ROOT}/root/blocks"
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
    "a-address", "b-address", "a-route", "b-route", "a-setup", "a-add", "copy", "b-join",
    "a-testfile", "a-preflight", "b-guard", "a-run", "a-report", "a-transparent", "b-transparent",
    "b-undo", "a-undo",
}
names = [name for name, _ in found]
if sorted(names) != sorted(want):
    sys.exit(f"guide.sh: the page has the blocks {sorted(names)}, and the test runs {sorted(want)}")
for name, body in found:
    open(f"{out}/{name}.sh", "w", encoding="utf-8").write(body)
PY

# The cables, and the management addresses that the computers already have.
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

# b_exec runs a program in computer B.
b_exec() {
  local init
  init="$(pgrep -P "${B_PID}" | head -n 1)"
  nsenter --target "${init}" --mount --uts --ipc --net --pid --root --wd -- \
    /usr/bin/env -i PATH=/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin HOME=/root "$@"
}
# b_sh runs shell code in computer B, in the download.
b_sh() {
  b_exec bash --norc -euo pipefail -c "cd /root/fixingpoint && $1"
}

# boot_b starts computer B and waits for systemd in it.
boot_b() {
  setsid systemd-nspawn --quiet --directory="${B_ROOT}" --machine=qa19-b --register=no \
    --network-namespace-path="/run/netns/${NS_B}" --capability=all --resolv-conf=off --timezone=off \
    --link-journal=no --console=read-only --boot >>"${OUT}/b-console.log" 2>&1 </dev/null &
  B_PID=$!
  local i state
  for ((i = 0; i < 600; i++)); do
    state="$(b_exec systemctl is-system-running 2>/dev/null || true)"
    [[ "${state}" != running && "${state}" != degraded ]] || return 0
    kill -0 "${B_PID}" 2>/dev/null || break
    sleep 0.1
  done
  tail -n 30 "${OUT}/b-console.log" >&2
  die "computer B did not boot"
}

# halt_b turns computer B off.
halt_b() {
  kill -s RTMIN+4 "$(pgrep -P "${B_PID}" | head -n 1)"
  timeout 120 tail --pid="${B_PID}" -f /dev/null || die "computer B did not turn off"
  wait "${B_PID}" || true
  B_PID=""
}

# a NAME runs a block on computer A, b NAME on computer B, in the download.
a() {
  log "computer A: $1"
  (cd "${A_DIR}" && timeout 300 bash -euo pipefail "${BLOCKS}/$1.sh")
}
b() {
  log "computer B: $1"
  cp "${BLOCKS}/$1.sh" "${B_ROOT}/root/blocks/$1.sh"
  b_sh "timeout 300 bash --norc -euo pipefail /root/blocks/$1.sh"
}

# agent_online NAME waits until the controller sees the agent online.
agent_online() {
  local token i
  token="$(/usr/local/bin/fps token)"
  for ((i = 0; i < 300; i++)); do
    if curl -s -H "Authorization: Bearer ${token}" http://127.0.0.1:8443/v1/agents |
      python3 -I -c 'import json, sys
sys.exit(0 if any(a.get("id") == sys.argv[1] and a.get("state") == "online" for a in json.load(sys.stdin)) else 1)' "$1" 2>/dev/null; then
      return 0
    fi
    sleep 0.1
  done
  b_exec journalctl --no-pager -u fps-agent -n 30 >&2
  die "$1 did not come online"
}

# code_of FILE is the line "Code: ..." of an output, without the pty's returns.
code_of() {
  tr -d '\r' <"$1" | sed -n 's/^Code: //p' | head -n 1
}

# shellcheck source=tests/gates/split/join.sh
. "${HERE}/join.sh"

boot_b
a a-address
b b-address
fw ip route add 198.18.0.0/24 via 10.1.0.2
fw ip route add 198.19.0.0/24 via 10.2.0.2
a a-route
b b-route
a a-setup
a a-add 2>&1 | tee "${OUT}/a-add.txt"
CODE="$(code_of "${OUT}/a-add.txt")"
[[ -n "${CODE}" ]] || die "agent add did not print a code"
refused_joins
stolen_file
# scp has no second computer here: the block has to name the file.
grep -q 'agent-b.fpsjoin' "${BLOCKS}/copy.sh" || die "the copy block does not name the file"
cp -p "${A_DIR}/agent-b.fpsjoin" "${B_DIR}/"

# The page's command asks about the code, so it gets a terminal, and the answer
# only after the question.
log "computer B: b-join"
cp "${BLOCKS}/b-join.sh" "${B_ROOT}/root/blocks/b-join.sh"
mkfifo "${WORK}/answer"
b_sh 'exec timeout 300 script -qec "bash -euo pipefail /root/blocks/b-join.sh" /dev/null' \
  <"${WORK}/answer" >"${OUT}/b-join.txt" 2>&1 &
join_pid=$!
exec 9>"${WORK}/answer"
for ((i = 0; i < 300; i++)); do
  ! grep -q 'same code' "${OUT}/b-join.txt" || break
  sleep 0.1
done
echo y >&9
wait "${join_pid}" || { cat "${OUT}/b-join.txt" >&2; die "b-join failed"; }
exec 9>&-
cat "${OUT}/b-join.txt"
[[ "$(code_of "${OUT}/b-join.txt")" == "${CODE}" ]] || die "computer B shows another code than computer A"
[[ ! -e "${B_DIR}/agent-b.fpsjoin" ]] || die "the join file is still on computer B"
agent_online agent-b

# The agent comes back without the file: after a restart of its unit, and after
# a restart of the computer.
b_exec systemctl restart fps-agent.service
sleep 2
agent_online agent-b
halt_b
sleep 2
boot_b
agent_online agent-b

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

killed_join
failed_upgrade
agent_online agent-c
b b-undo
a a-undo

log "passed: the blocks of the page and the cases of join.sh"
