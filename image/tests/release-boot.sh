#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Boots the decompressed files of image/release-files.sh the way the images stage
# of Gate 3 boots its disks: the all-in-one role from each of the five formats,
# with image/boot-test.sh --run. The disk of the ova is its vmdk.
#
#   image/tests/release-boot.sh RELEASE_DIR OUT_DIR
#
# It needs what the images stage needs, and zstd. Each disk is removed after its
# boot. FPS_ACCEL is kvm or tcg, as for tests/gates/gate3/images.sh.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
[[ $# -eq 2 ]] || {
	echo "usage: release-boot.sh RELEASE_DIR OUT_DIR" >&2
	exit 2
}
release="$(cd "$1" && pwd)"
mkdir -p "$2"
out="$(cd "$2" && pwd)"
sums=("$release"/fps-image-*.sha256)
name="$(basename "${sums[0]}" .sha256)"
(cd "$release" && sha256sum -c "$name.sha256")

work="$(mktemp -d "$out/disks.XXXXXX")"
trap 'rm -rf "$work"' EXIT
failed=0
for entry in qcow2:qcow2 raw:raw vhdx:vhdx vhd:vpc ova:vmdk; do
	kind="${entry%:*}" format="${entry#*:}"
	disk="$work/$name.$kind"
	zstd -q -d "$release/$name.$kind.zst" -o "$disk"
	if [[ "$kind" == ova ]]; then
		tar -C "$work" -xf "$disk" "$name.vmdk"
		rm -f "$disk"
		disk="$work/$name.vmdk"
	fi
	echo "=== boot of the decompressed $kind"
	"$root/tests/gates/gate3/images.sh" --boot "$format" "$disk" "$out/boot-$kind" || failed=1
	rm -f "$disk"
done
if ((failed == 0)); then
	echo "PASS all five decompressed formats boot"
else
	echo "FAIL a decompressed format did not boot"
fi
exit "$failed"
