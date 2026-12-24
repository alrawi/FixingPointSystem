#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Makes the files of the appliance that a release can carry (IMG-11): the five
# formats qcow2, raw, vhdx, vhd, and ova, each compressed with zstd, and one
# checksum file. Nothing is split and nothing is published.
#
#   image/release-files.sh [-o OUT_DIR] [--version VERSION] [QCOW2]
#
# QCOW2 defaults to image/output/fps-base.qcow2, OUT_DIR to release/ beside it,
# and VERSION to FPS_VERSION of the fps-release file that image/build.sh writes
# beside QCOW2. The files are
#
#   fps-image-<version>-x86_64.<format>.zst   for each format
#   fps-image-<version>-x86_64.sha256         sha256sum -c reads it
#
# Every file is decompressed again and compared with its source, byte for byte by
# digest, so the fixed VHD that Azure takes has its exact size after `zstd -d`.
# A file of 2 GiB or more fails, because GitHub takes no release file of that size.
#
# Settings through the environment:
#   FPS_ZSTD_LEVEL       compression level                       (default 12)
#   FPS_MAX_FILE_BYTES   a file must stay below this             (default 2147483648)
set -euo pipefail

img="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
level="${FPS_ZSTD_LEVEL:-12}"
max="${FPS_MAX_FILE_BYTES:-2147483648}"
input="" out="" version=""

die() {
	echo "FAIL $*" >&2
	exit 1
}
while (($# > 0)); do
	case "$1" in
	-o | --out-dir)
		[[ $# -ge 2 ]] || die "$1 needs a value"
		out="$2"
		shift 2
		;;
	--version)
		[[ $# -ge 2 ]] || die "$1 needs a value"
		version="$2"
		shift 2
		;;
	-h | --help)
		sed -n '4,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'
		exit 0
		;;
	-*) die "unknown option: $1 (see --help)" ;;
	*)
		[[ -z "$input" ]] || die "more than one input file"
		input="$1"
		shift
		;;
	esac
done
input="${input:-$img/output/fps-base.qcow2}"
[[ -f "$input" ]] || die "no such file: $input (build it with image/build.sh)"
input="$(cd "$(dirname "$input")" && pwd)/$(basename "$input")"
if [[ -z "$version" ]]; then
	version="$(sed -n 's/^FPS_VERSION=//p' "$(dirname "$input")/fps-release" 2>/dev/null)" || true
	[[ -n "$version" ]] || die "no FPS_VERSION in $(dirname "$input")/fps-release, give --version"
fi
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || die "'$version' is not a version"
for cmd in zstd qemu-img sha256sum stat; do
	command -v "$cmd" >/dev/null 2>&1 || die "missing command: $cmd"
done

out="${out:-$(dirname "$input")/release}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
name="fps-image-$version-x86_64"
work="$out/.work"
rm -rf "$work" "$out/$name".*
mkdir -p "$work"
trap 'rm -rf "$work"' EXIT
ln -s "$input" "$work/$name.qcow2"

files=()
# pack FORMAT compresses work/<name>.FORMAT, proves the round trip, and checks the size.
pack() {
	local src="$work/$name.$1" dst="$out/$name.$1.zst" want got size packed
	want="$(sha256sum <"$src")"
	size="$(stat -L -c %s "$src")"
	zstd -q -f -T0 "-$level" -o "$dst" "$src"
	got="$(zstd -q -dc "$dst" | sha256sum)"
	[[ "$got" == "$want" ]] || die "$(basename "$dst") does not decompress to its source"
	packed="$(stat -c %s "$dst")"
	((packed < max)) || die "$(basename "$dst") has $packed bytes, and a file must stay below $max"
	echo "PASS $(basename "$dst"): $packed bytes, decompresses to $size bytes with the digest of the source"
	files+=("$name.$1.zst")
}

pack qcow2
# One conversion at a time, and each result is removed once it is packed, to save disk.
# The VHD is made from the raw disk, so those two go together.
for formats in vhdx ova raw,vhd; do
	"$img/convert.sh" -o "$work" -f "$formats" "$work/$name.qcow2"
	for f in ${formats//,/ }; do
		pack "$f"
		rm -f "$work/$name.$f"
	done
done

(cd "$out" && sha256sum "${files[@]}" >"$name.sha256")
cat "$out/$name.sha256"
echo
echo "Decompress with: zstd -d <file>.zst"
echo "PASS release files of version $version are in $out"
