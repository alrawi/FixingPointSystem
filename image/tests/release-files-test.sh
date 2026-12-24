#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Offline test of image/release-files.sh on a tiny qcow2. It needs qemu-img and
# zstd. Without them the test prints SKIP and succeeds, unless
# FPS_REQUIRE_IMAGE_TOOLS=1 makes a missing tool a failure.
set -euo pipefail

img="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fails=0
pass() { echo "PASS $1"; }
fail() {
	echo "FAIL $1"
	fails=$((fails + 1))
}
for tool in qemu-img zstd; do
	if ! command -v "$tool" >/dev/null 2>&1; then
		if [[ "${FPS_REQUIRE_IMAGE_TOOLS:-0}" == 1 ]]; then
			echo "FAIL $tool is missing and FPS_REQUIRE_IMAGE_TOOLS=1"
			exit 1
		fi
		echo "SKIP release-files-test: $tool is not installed"
		exit 0
	fi
done

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
qemu-img create -q -f qcow2 "$tmp/fps-base.qcow2" 5000K
echo "FPS_VERSION=1.2.3-rc.1" >"$tmp/fps-release"
name=fps-image-1.2.3-rc.1-x86_64

if "$img/release-files.sh" "$tmp/fps-base.qcow2" >"$tmp/log" 2>&1; then
	pass "release-files.sh packs a tiny qcow2"
else
	fail "release-files.sh packs a tiny qcow2"
	cat "$tmp/log"
	exit 1
fi
out="$tmp/release"
want="$name.ova.zst $name.qcow2.zst $name.raw.zst $name.sha256 $name.vhd.zst $name.vhdx.zst "
have="$(cd "$out" && printf '%s ' *)"
if [[ "$have" == "$want" ]]; then pass "the five formats and the checksums, and nothing else"; else fail "the files are: $have"; fi
if (cd "$out" && sha256sum -c --quiet "$name.sha256"); then pass "the checksums verify"; else fail "the checksums verify"; fi
zstd -q -d "$out/$name.vhd.zst" -o "$tmp/x.vhd"
size="$(stat -c %s "$tmp/x.vhd")"
if ((size == 5 * 1048576 + 512)); then
	pass "the decompressed VHD has 5 MiB and the footer"
else
	fail "the decompressed VHD has $size bytes"
fi
if FPS_MAX_FILE_BYTES=100 "$img/release-files.sh" -o "$tmp/small" "$tmp/fps-base.qcow2" >"$tmp/log" 2>&1; then
	fail "a file at the size limit fails"
else
	pass "a file at the size limit fails"
fi
exit "$((fails > 0))"
