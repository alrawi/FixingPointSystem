#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Images stage of the Gate 3 suite: the appliance disk formats and their boots.
#
#   tests/gates/gate3/images.sh OUT_DIR [QCOW2]
#   tests/gates/gate3/images.sh --verify DIR
#   tests/gates/gate3/images.sh --boot FORMAT DISK DEST_DIR
#
# The first form takes the qcow2 of image/build.sh, which it runs when QCOW2 is
# not given, writes raw, vhdx, vhd, and ova from it with image/convert.sh,
# checks SHA256SUMS, and boots the all in one role from the qcow2 and from each
# of the four with image/boot-test.sh --run. Every boot goes through a qcow2
# overlay whose backing file is the disk in its own format, and the disk of the
# ova is its vmdk. The disks stay in OUT_DIR/images/disks.
#
# The other forms are the two steps on their own, which prove-failure.sh uses on
# a damaged disk: --verify writes sha256sum.log in DIR, and --boot boots one
# disk and writes DEST_DIR.
#
# The stage exits with 0 when every step succeeded, 1 when a check of a disk or
# of a boot failed, and 2 when it cannot run. gate3_report.py judges the files,
# so the verdict never rests on the exit code alone.
#   FPS_ACCEL  kvm or tcg, default by /dev/kvm. tcg takes the longer waits of
#              the image workflow
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
readonly here root

die() {
  echo "images.sh: $*" >&2
  exit 2
}

accel=${FPS_ACCEL:-}
if [[ -z $accel ]]; then
  if [[ -w /dev/kvm ]]; then accel=kvm; else accel=tcg; fi
fi
if [[ $accel == tcg ]]; then
  export FPS_ALLOW_TCG=1
  # The boot test multiplies the boot wait by 4 under software emulation.
  export FPS_TEST_BOOT_WAIT=${FPS_TEST_BOOT_WAIT:-600}
  export FPS_RUN_RATE=${FPS_RUN_RATE:-10}
  export FPS_RUN_STEADY_S=${FPS_RUN_STEADY_S:-10}
  export FPS_RUN_WAIT_S=${FPS_RUN_WAIT_S:-600}
  export FPS_SSH_TIMEOUT=${FPS_SSH_TIMEOUT:-60m}
fi

# verify DIR checks every file that SHA256SUMS of DIR lists. The log goes to
# DIR/sha256sum.log.
verify() {
  local rc=0
  (cd "$1" && sha256sum -c SHA256SUMS) >"$1/sha256sum.log" 2>&1 || rc=$?
  cat "$1/sha256sum.log" >&2
  return "$rc"
}

# boot FORMAT DISK DEST boots DISK, whose format qemu-img calls FORMAT, through
# a qcow2 overlay. The boot test puts its own overlay on that one.
boot() {
  local format=$1 disk=$2 dest=$3 overlay rc=0
  disk=$(cd "$(dirname "$disk")" && pwd)/$(basename "$disk")
  rm -rf "$dest"
  mkdir -p "$dest"
  dest=$(cd "$dest" && pwd)
  overlay=$(dirname "$disk")/overlay-$format.qcow2
  qemu-img create -q -f qcow2 -F "$format" -b "$disk" "$overlay" || die "no overlay on $disk"
  # The backing format is read back from the overlay, not taken from the caller.
  qemu-img info --output=json "$overlay" |
    python3 -I -c 'import json, os, sys
info = json.load(sys.stdin)
json.dump({"file": os.path.basename(sys.argv[1]), "bytes": os.path.getsize(sys.argv[1]),
           "backing_format": info.get("backing-filename-format")},
          open(sys.argv[2], "w"), indent=2)' "$disk" "$dest/disk.json"
  FPS_TEST_ARTIFACT_DIR="$dest" FPS_TEST_REPEAT=1 FPS_TEST_NEGATIVE="" \
    "$root/image/boot-test.sh" --role all-in-one --run "$overlay" 2>&1 | tee "$dest/boot-test.log" ||
    rc=${PIPESTATUS[0]}
  rm -f "$overlay"
  return "$rc"
}

case ${1:-} in
  --verify)
    [[ $# -eq 2 && -s $2/SHA256SUMS ]] || die "usage: images.sh --verify DIR"
    verify "$2" || exit 1
    exit 0
    ;;
  --boot)
    [[ $# -eq 4 && -s $3 ]] || die "usage: images.sh --boot FORMAT DISK DEST_DIR"
    boot "$2" "$3" "$4" || exit 1
    exit 0
    ;;
esac

[[ $# -ge 1 && $# -le 2 ]] || die "usage: images.sh OUT_DIR [QCOW2]"
for cmd in qemu-img qemu-system-x86_64 sha256sum tar python3; do
  command -v "$cmd" >/dev/null 2>&1 || die "missing command $cmd"
done
rm -rf "$1/images"
mkdir -p "$1/images/disks"
out=$(cd "$1/images" && pwd)
disks=$out/disks
readonly out disks
image=${2:-$root/image/output/fps-base.qcow2}

built=no
if [[ $# -eq 1 ]]; then
  echo "images.sh: building the image with $accel" >&2
  (cd "$root" && FPS_ACCEL="$accel" image/build.sh) 2>&1 | tee "$out/build.log" || die "image/build.sh failed"
  built=yes
fi
[[ -s $image ]] || die "no image at $image"
image=$(cd "$(dirname "$image")" && pwd)/$(basename "$image")

failed=0
"$root/image/convert.sh" --out-dir "$disks" --formats raw,vhdx,vhd,ova "$image" 2>&1 |
  tee "$out/convert.log" || failed=1
sums_rc=1
if [[ -s $disks/SHA256SUMS ]]; then
  sums_rc=0
  verify "$disks" || sums_rc=$?
  cp "$disks/SHA256SUMS" "$disks/sha256sum.log" "$out/"
fi
[[ $sums_rc -eq 0 ]] || failed=1

name=$(basename "$image" .qcow2)
if [[ -s $disks/$name.ova ]]; then
  tar -C "$disks" -xf "$disks/$name.ova" "$name.vmdk" || failed=1
fi

boot qcow2 "$image" "$out/boot-qcow2" || failed=1
for entry in raw:raw vhdx:vhdx vhd:vpc ova:vmdk; do
  kind=${entry%:*} format=${entry#*:}
  disk=$disks/$name.$kind
  [[ $kind != ova ]] || disk=$disks/$name.vmdk
  if [[ -s $disk ]]; then
    boot "$format" "$disk" "$out/boot-$kind" || failed=1
  else
    echo "images.sh: no disk $disk" >&2
    failed=1
  fi
done

commit=$(git -c safe.directory="$root" -C "$root" rev-parse --short HEAD 2>/dev/null || echo unknown)
ran_on=$(python3 -I "$here/ran_on.py")
python3 -I -c 'import json, sys
json.dump({"ran_on": json.loads(sys.argv[7]), "accelerator": sys.argv[1], "built_by_stage": sys.argv[2], "image_sha256": sys.argv[3],
           "sha256sum_exit": int(sys.argv[4]), "commit": sys.argv[5]},
          open(sys.argv[6] + "/context.json", "w"), indent=2)' \
  "$accel" "$built" "$(sha256sum "$image" | cut -d' ' -f1)" "$sums_rc" "$commit" "$out" "$ran_on"
exit "$failed"
