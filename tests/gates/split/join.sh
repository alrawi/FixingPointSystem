# shellcheck shell=bash
# SPDX-License-Identifier: GPL-3.0-only
#
# What must not work when a second computer joins (CLI-09, #1021). guide.sh
# sources this file and calls the functions between the blocks of the page.
# shellcheck disable=SC2154  # the variables and helpers of guide.sh

# b_state is what setup could have changed on computer B.
b_state() {
  b_exec bash --norc -c 'find /etc /opt /usr/local/bin /var/lib/fps* -printf "%p %m %u %s %T@\n" 2>/dev/null | sort; getent passwd; getent group'
}

# refused NAME TEXT ARGS... runs setup on computer B, which must fail, say
# TEXT, and change nothing.
refused() {
  local name="$1" text="$2" before rc=0
  shift 2
  before="$(b_state)"
  b_sh "timeout 120 ./fps setup $* </dev/null" >"${OUT}/refused-${name}.txt" 2>&1 || rc=$?
  cat "${OUT}/refused-${name}.txt"
  [[ "${rc}" -ne 0 ]] || die "${name}: setup did not fail"
  grep -q -- "${text}" "${OUT}/refused-${name}.txt" || die "${name}: setup does not say: ${text}"
  [[ "$(b_state)" == "${before}" ]] || die "${name}: computer B changed"
}

# edited NAME PYTHON writes a changed copy of the join file of agent-b into the
# download of computer B. The code runs on the dict j.
edited() {
  python3 -I -c 'import base64, hashlib, json, sys
j = json.load(open(sys.argv[1]))
exec(sys.argv[3])
with open(sys.argv[2], "w") as f:
    json.dump(j, f)' "${A_DIR}/agent-b.fpsjoin" "${B_DIR}/$1" "$2"
  chmod 0600 "${B_DIR}/$1"
}

# The join file of agent-b, spoiled in every way. The real one stays unused.
refused_joins() {
  log "cases: join files that setup refuses"
  # Another authority in the file, as after a change on its way.
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 -subj /CN=other \
    -addext basicConstraints=critical,CA:TRUE -keyout "${WORK}/other.key" -out "${WORK}/other.crt" 2>/dev/null
  edited changed.fpsjoin "pem = open('${WORK}/other.crt').read()
j['ca_pem'] = pem
j['ca_sha256'] = hashlib.sha256(base64.b64decode(''.join(pem.split('-----')[2].split()))).hexdigest()"
  refused changed-file 'someone changed the file' --join changed.fpsjoin --code "${CODE}"
  cp -p "${A_DIR}/agent-b.fpsjoin" "${B_DIR}/real.fpsjoin"
  refused no-terminal 'add --code CODE' --join real.fpsjoin
  cp -p "${A_DIR}/agent-b.fpsjoin" "${B_DIR}/open.fpsjoin"
  chmod 0644 "${B_DIR}/open.fpsjoin"
  refused mode-0644 'chmod 600' --join open.fpsjoin --code "${CODE}"
  ln -s real.fpsjoin "${B_DIR}/link.fpsjoin"
  refused link 'link.fpsjoin' --join link.fpsjoin --code "${CODE}"
  cp -p "${A_DIR}/agent-b.fpsjoin" "${B_ROOT}/root/agent-b.fpsjoin"
  b_exec cp -p /root/agent-b.fpsjoin /tmp/agent-b.fpsjoin
  refused in-tmp '/tmp' --join /tmp/agent-b.fpsjoin --code "${CODE}"
  edited old.fpsjoin "j['expires'] = '2020-01-01T00:00:00Z'"
  refused expired 'expired' --join old.fpsjoin --code "${CODE}"
  edited version.fpsjoin "j['version'] = '0.9.0'"
  refused wrong-version '0.9.0' --join version.fpsjoin --code "${CODE}"
  ip link set mgmt0 down
  refused unreachable '10.10.0.1' --join real.fpsjoin --code "${CODE}"
  ip link set mgmt0 up
  rm -f "${B_DIR:?}"/{changed,open,real,link,old,version}.fpsjoin "${B_ROOT:?}/root/agent-b.fpsjoin"
}

# The files of agent add belong to who ran it through sudo, here root, so the
# copies on computer B belong to root too.
#
# Somebody else uses the file of agent-x first. Computer B then learns it, and
# computer A removes the agent as the message says.
stolen_file() {
  log "cases: a stolen join file"
  (cd "${A_DIR}" && sudo /usr/local/bin/fps agent add agent-x --address 10.10.0.1) >"${OUT}/add-x.txt" 2>&1 ||
    die "agent add agent-x: $(cat "${OUT}/add-x.txt")"
  local thief i code
  code="$(code_of "${OUT}/add-x.txt")"
  mkdir -p "${WORK}/thief"
  python3 -I -c 'import json, os, sys
os.umask(0o077)
j = json.load(open(sys.argv[1]))
open(sys.argv[2] + "/token", "w").write(j["token"] + "\n")
open(sys.argv[2] + "/ca.crt", "w").write(j["ca_pem"])' "${A_DIR}/agent-x.fpsjoin" "${WORK}/thief"
  "${A_DIR}/fps-agent" connect --controller https://10.10.0.1:8444 --enroll-address 10.10.0.1:8445 \
    --agent-id agent-x --modules "${A_DIR}/modules" --backend kernel --cert-dir "${WORK}/thief/pki" \
    --tls-ca "${WORK}/thief/ca.crt" --enroll-token-file "${WORK}/thief/token" >"${OUT}/thief.log" 2>&1 &
  thief=$!
  for ((i = 0; i < 200; i++)); do
    [[ -e "${WORK}/thief/token" ]] || break
    sleep 0.1
  done
  kill "${thief}" 2>/dev/null || true
  wait "${thief}" 2>/dev/null || true
  [[ ! -e "${WORK}/thief/token" ]] || die "the second user of the token did not enroll"

  cp -p "${A_DIR}/agent-x.fpsjoin" "${B_DIR}/"
  local rc=0
  b_sh "timeout 200 ./fps setup --join agent-x.fpsjoin --code ${code} </dev/null" >"${OUT}/stolen.txt" 2>&1 || rc=$?
  cat "${OUT}/stolen.txt"
  [[ "${rc}" -ne 0 ]] || die "stolen file: setup did not fail"
  grep -q 'refused the token' "${OUT}/stolen.txt" || die "stolen file: setup does not say that the token was refused"
  grep -q 'agent remove agent-x' "${OUT}/stolen.txt" || die "stolen file: setup does not name agent remove"
  b_exec bash --norc -c '! test -e /usr/local/bin/fps && ! test -e /etc/fps/install.json' || die "stolen file: computer B kept an install"
  /usr/local/bin/fps agent remove agent-x
  rm -f "${B_DIR:?}/agent-x.fpsjoin" "${A_DIR:?}/agent-x.fpsjoin"
}

# A second join to another name is killed after the unit is replaced and before
# the token is there. setup without the file must not take the old certificate
# for that join.
killed_join() {
  log "cases: a killed second join"
  (cd "${A_DIR}" && sudo /usr/local/bin/fps agent add agent-c --address 10.10.0.1) >"${OUT}/add-c.txt" 2>&1 ||
    die "agent add agent-c: $(cat "${OUT}/add-c.txt")"
  local code
  code="$(code_of "${OUT}/add-c.txt")"
  cp -p "${A_DIR}/agent-c.fpsjoin" "${B_DIR}/"
  b_sh "mkfifo /root/kill.fifo
./fps setup --join agent-c.fpsjoin --code ${code} </dev/null >/root/kill.fifo 2>&1 &
pid=\$!
while IFS= read -r line; do
  echo \"\$line\"
  if [[ \$line == *'give the agent the token'* ]]; then kill -KILL \$pid; break; fi
done </root/kill.fifo
wait \$pid || true
systemctl stop fps-agent.service
rm -f /var/lib/fps-agent/enroll.token /root/kill.fifo" >"${OUT}/killed.txt" 2>&1
  cat "${OUT}/killed.txt"
  grep -q 'give the agent the token' "${OUT}/killed.txt" || die "killed join: setup did not reach the token"
  refused after-kill 'has not joined computer A'
  b_sh "timeout 200 ./fps setup --join agent-c.fpsjoin --code ${code} </dev/null"
  agent_online agent-c
}

# An upgrade whose new agent does not run goes back to the old one.
failed_upgrade() {
  if [[ -z "${FPS_SPLIT_NEXT:-}" ]]; then
    [[ "${FPS_SPLIT_GUIDE:-}" != require ]] || die "FPS_SPLIT_NEXT is not set"
    log "SKIPPED: the failed upgrade needs FPS_SPLIT_NEXT"
    return 0
  fi
  log "cases: an upgrade with an agent that fails"
  local next="${B_ROOT}/root/next" old rc=0
  cp -R "${B_DIR}" "${next}"
  install -m 0755 "${FPS_SPLIT_NEXT}" "${next}/fps"
  printf '#!/bin/sh\necho "fps-agent: error: broken on purpose" >&2\nexit 1\n' >"${next}/fps-agent"
  (cd "${next}" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum >"${WORK}/next.sums")
  cp "${WORK}/next.sums" "${next}/SHA256SUMS"
  old="$(b_exec fps --version)"
  b_exec bash --norc -c 'cd /root/next && timeout 200 ./fps setup' >"${OUT}/upgrade.txt" 2>&1 || rc=$?
  cat "${OUT}/upgrade.txt"
  [[ "${rc}" -eq 1 ]] || die "failed upgrade: setup ended with code ${rc}"
  grep -q 'installed as it was before' "${OUT}/upgrade.txt" || die "failed upgrade: setup does not say that it went back"
  [[ "$(b_exec fps --version)" == "${old}" ]] || die "failed upgrade: fps is not the old one"
  rm -rf "${next:?}"
}
