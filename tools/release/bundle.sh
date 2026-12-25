#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Packs the files of a release into the one file that a user downloads (OPS-10).
#
#   tools/release/bundle.sh PARTS VERSION OUT EPOCH
#
# PARTS holds the files that the jobs of release.yml made: fps-agent-*, fps-controller-*,
# fps-<version>-*, fps-module-*.tar.gz and fps-notices-*. The script writes
#
#   OUT/fixingpoint-VERSION-linux-x86_64.tar.gz
#   OUT/fixingpoint-linux-x86_64.tar.gz           the same bytes, for releases/latest/download/
#
# Both unpack into the directory fixingpoint/, which holds fps, fps-controller, fps-agent, one
# plain tree for each module below modules/, LICENSE, README.txt, the notices, and SHA256SUMS.
# fps up and fps setup read this layout (docs/wiki/CLI.md). The order, the owner and the time in
# the archive are fixed, so the same parts give the same file.
set -euo pipefail

[[ $# -eq 4 ]] || { echo "usage: bundle.sh PARTS VERSION OUT EPOCH" >&2; exit 2; }
parts=$(cd "$1" && pwd)
version=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
epoch=$4
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
dir=$work/fixingpoint
mkdir -p "$dir/modules" "$dir/notices"

install -m 0755 "$parts/fps-$version-linux-amd64" "$dir/fps"
install -m 0755 "$parts/fps-controller-$version-linux-amd64" "$dir/fps-controller"
install -m 0755 "$parts/fps-agent-$version-linux-x86_64" "$dir/fps-agent"

# The trees come from the archives of the same release, so both hold the same files.
count=0
for archive in "$parts"/fps-module-*.tar.gz; do
  [[ -f $archive ]] || continue
  tree=$work/tree
  mkdir "$tree"
  tar -xzf "$archive" -C "$tree" --no-same-owner --no-same-permissions
  name=$(sed -n 's/^name: *\([a-z][a-z0-9_]*\) *$/\1/p' "$tree/manifest.yaml" | head -n 1)
  [[ -n $name && ! -e $dir/modules/$name ]] || { echo "bundle.sh: $archive names no module of its own" >&2; exit 1; }
  mv "$tree" "$dir/modules/$name"
  count=$((count + 1))
done
want=$("$root/tools/release/modules.sh" 2>/dev/null | wc -l)
[[ $count -eq $want ]] || { echo "bundle.sh: $count modules, and modules.sh names $want" >&2; exit 1; }

cp "$parts"/fps-notices-*.txt "$dir/notices/"
cp "$root/LICENSE" "$dir/LICENSE"
cat > "$dir/README.txt" <<TEXT
FixingPointSystem $version

Makes realistic network traffic to test firewalls and other network devices.
It needs an x86_64 Linux computer with kernel 6.3 or newer, for example Ubuntu 24.04.

First test, inside this computer, without root. Run these in this directory:

  ./fps up      start it (it keeps running when you close the terminal)
  ./fps demo    run a sample test of 10 seconds and write report.html
  ./fps down    stop it

./fps status shows what runs. ./fps token shows the password of the web UI at
http://127.0.0.1:8443/

To keep it on this computer, so that it starts again after a restart (needs root
and systemd, tested on Ubuntu 24.04), run ./fps down, and then:

  sudo ./fps setup --operator "\$USER"
  sudo /usr/local/bin/fps demo

sudo ./fps setup --dry-run shows every step first and changes nothing.
sudo /usr/local/bin/fps uninstall removes it and keeps your data.

To write a module for a protocol of your own: ./fps module guide

Documents: https://github.com/alrawi/FixingPointSystem
License: GPL-3.0-only, see LICENSE. Third party code: see notices/.
TEXT

find "$dir" -type d -exec chmod 0755 {} +
find "$dir" -type f ! -name fps ! -name fps-controller ! -name fps-agent -exec chmod 0644 {} +
(cd "$dir" && find . -type f ! -path ./SHA256SUMS -printf '%P\0' | LC_ALL=C sort -z | xargs -0 sha256sum --) > "$work/sums"
mv "$work/sums" "$dir/SHA256SUMS"
chmod 0644 "$dir/SHA256SUMS"

file=$out/fixingpoint-$version-linux-x86_64.tar.gz
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" -C "$work" -cf - fixingpoint | gzip -n -9 > "$file"
cp "$file" "$out/fixingpoint-linux-x86_64.tar.gz"
echo "bundle.sh: $file, $(stat -c %s "$file") bytes, $count modules"
