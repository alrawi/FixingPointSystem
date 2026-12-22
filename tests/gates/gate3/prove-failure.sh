#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Negative proofs of the Gate 3 suite on the files of a passing run.
#
#   tests/gates/gate3/prove-failure.sh [--only multiagent|images|ui|t1] OUT_DIR
#
# Each proof copies the files of one stage, damages the copy, and passes only
# when the report then fails the gate with exit code 1 and names the check that
# the damage breaks. Before the damage, the copy of the stage must pass, so a
# failure comes from the damage and from nothing else.
#
# multiagent  the totals with the counters of one agent left out, one capture
#             removed, the connection starts of one agent copied over another,
#             and the final counters of one agent copied over another
# images      one format left out, and a raw disk whose first MiB is zeroed,
#             which must fail its checksum and must not boot. The second proof
#             boots the damaged disk, so it needs QEMU and the disks that
#             images.sh left in OUT_DIR/images/disks
# ui          a report with one failed test, and one with one skipped test
# t1          the result of a concurrency run removed, the steal samples left
#             out, and a throughput run with an agent flag. Not a default proof:
#             it needs the files of a t1 run, so ask for it with --only t1
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
readonly here

die() {
  echo "prove-failure.sh: $*" >&2
  exit 2
}

only=""
if [[ ${1:-} == --only ]]; then
  [[ $# -ge 2 ]] || die "--only needs a stage"
  only=$2
  shift 2
fi
[[ $# -eq 1 && -d $1 ]] || die "usage: prove-failure.sh [--only STAGE] OUT_DIR"
out=$(cd "$1" && pwd)
readonly out only
work=$(mktemp -d "${TMPDIR:-/tmp}/fps-gate3-proof.XXXXXX")
trap 'rm -rf "$work"' EXIT

# fresh STAGE copies the files of STAGE, without the disks, into a new
# directory that the variable copy names, and requires that the copy passes.
fresh() {
  local stage=$1
  [[ -d $out/$stage ]] || die "$out has no $stage files"
  copy=$(mktemp -d "$work/$stage.XXXXXX")
  tar -C "$out" --exclude="$stage/disks" -cf - "$stage" | tar -C "$copy" -xf -
  python3 -I "$here/gate3_report.py" --out-dir "$copy" --stages "$stage" >/dev/null 2>&1 ||
    die "the unchanged files of $stage do not pass, so they prove nothing"
}

# expect STAGE WHAT CHECK... requires exit code 1 and every CHECK among the
# failed checks of the copy.
expect() {
  local stage=$1 what=$2 rc=0 name
  shift 2
  python3 -I "$here/gate3_report.py" --out-dir "$copy" --stages "$stage" >"$work/report.log" 2>&1 || rc=$?
  [[ $rc -eq 1 ]] || {
    cat "$work/report.log" >&2
    echo "prove-failure.sh: FAIL $what: the report exited with $rc, want 1" >&2
    exit 1
  }
  for name in "$@"; do
    python3 -I -c 'import json, sys
checks = json.load(open(sys.argv[1]))["checks"]
failed = [c for c in checks if c["name"] == sys.argv[2] and not c["passed"]]
for c in failed:
    print("  " + c["name"] + ": " + c["measured"])
sys.exit(0 if failed else 1)' "$copy/summary.json" "$name" || {
      cat "$work/report.log" >&2
      echo "prove-failure.sh: FAIL $what: the check '$name' did not fail" >&2
      exit 1
    }
  done
  echo "prove-failure.sh: PASS $what fails the gate"
}

# copy_key FROM TO KEY copies one key of a JSON file over that of another. What
# binds the second file to its capture or its plan stays, so only the check of
# the values can fail on the copy.
copy_key() {
  python3 -I -c 'import json, sys
source, target, key = sys.argv[1:]
doc = json.load(open(target))
doc[key] = json.load(open(source))[key]
json.dump(doc, open(target, "w"))' "$@"
}

prove_multiagent() {
  local agent other
  read -r agent other < <(python3 -I -c 'import json, sys
print(*json.load(open(sys.argv[1]))["agents"][:2])' "$out/multiagent/context.json")
  fresh multiagent
  rm "$copy/multiagent/agents/$agent.final.json"
  expect multiagent "totals without the counters of $agent" \
    "Total sessions_attempted equals the agents" "Total bytes_rx equals the agents"
  fresh multiagent
  rm "$copy/multiagent/captures/$agent.pcapng"
  expect multiagent "a removed capture of $agent" "Capture of $agent"
  fresh multiagent
  copy_key "$copy/multiagent/captures/$agent.starts.json" \
    "$copy/multiagent/captures/$other.starts.json" starts_s
  expect multiagent "the connection starts of $agent copied over those of $other" \
    "Agents $agent and $other are not in step"
  fresh multiagent
  copy_key "$copy/multiagent/agents/$agent.final.json" \
    "$copy/multiagent/agents/$other.final.json" counters
  expect multiagent "the final counters of $agent copied over those of $other" \
    "No two agents sent the same final counters"
}

prove_images() {
  local raw name disks
  fresh images
  rm -r "$copy/images/boot-vhdx"
  sed -i '/\.vhdx$/d' "$copy/images/SHA256SUMS"
  expect images "a left out vhdx" "SHA256SUMS verifies" "Boot vhdx"

  raw=$(find "$out/images/disks" -maxdepth 1 -name '*.raw' | head -n 1)
  [[ -s $raw ]] || die "no raw disk in $out/images/disks"
  fresh images
  name=$(basename "$raw")
  disks=$work/disks
  mkdir -p "$disks"
  cp --sparse=always "$raw" "$disks/$name"
  dd if=/dev/zero of="$disks/$name" bs=1M count=1 conv=notrunc status=none
  local other
  while read -r _ other; do
    [[ $other == "$name" ]] || ln -s "$out/images/disks/$other" "$disks/$other"
  done <"$out/images/SHA256SUMS"
  cp "$out/images/SHA256SUMS" "$disks/"
  "$here/images.sh" --verify "$disks" 2>/dev/null && die "SHA256SUMS verified a damaged disk"
  cp "$disks/sha256sum.log" "$copy/images/"
  # A disk without its first MiB never boots, so the wait can be short.
  FPS_TEST_BOOT_WAIT=${FPS_GATE3_PROOF_BOOT_WAIT:-90} \
    "$here/images.sh" --boot raw "$disks/$name" "$copy/images/boot-raw" >"$work/boot.log" 2>&1 &&
    die "the damaged disk booted"
  expect images "a raw disk whose first MiB is zeroed" "SHA256SUMS verifies" "Boot raw"
}

# counted SLOT prints the directory of the last attempt of SLOT in the copy.
counted() {
  find "$copy/t1/runs" -mindepth 1 -maxdepth 1 -name "$1.a*" | sort -V | tail -n 1
}

prove_t1() {
  local run
  fresh t1
  run=$(counted concurrency-1)
  rm "$run/af_xdp.json"
  expect t1 "a removed concurrency result" "Concurrent sessions run 1"
  fresh t1
  sed -i '2,$d' "$copy/t1/steal.tsv"
  expect t1 "left out steal samples" "Throughput run 1"
  fresh t1
  run=$(counted throughput-1)
  python3 -I -c 'import json, sys
path = sys.argv[1]
doc = json.load(open(path))
doc["options"]["agent_flags"] = {"lanes": "1"}
json.dump(doc, open(path, "w"))' "$run/af_xdp.json"
  expect t1 "a throughput run with an agent flag" "Throughput run 1"
}

prove_ui() {
  local status
  for status in failed skipped; do
    fresh ui
    python3 -I -c 'import json, sys
path, status = sys.argv[1:]
doc = json.load(open(path))
def first(suite):
    for spec in suite.get("specs", []):
        return spec["tests"][0]
    for child in suite.get("suites", []):
        found = first(child)
        if found:
            return found
test = first(doc["suites"][0])
test["status"] = "unexpected" if status == "failed" else "skipped"
test["results"] = [{"status": status, "retry": 0}]
json.dump(doc, open(path, "w"))' "$copy/ui/report.json" "$status"
    if [[ $status == failed ]]; then
      expect ui "a report with a failed test" "Every listed test ran and passed"
    else
      expect ui "a report with a skipped test" "No test skipped"
    fi
  done
}

case $only in
  multiagent) prove_multiagent ;;
  images) prove_images ;;
  ui) prove_ui ;;
  t1) prove_t1 ;;
  "")
    prove_multiagent
    prove_images
    prove_ui
    ;;
  *) die "unknown stage $only" ;;
esac
echo "prove-failure.sh: NOT A GATE RESULT"
