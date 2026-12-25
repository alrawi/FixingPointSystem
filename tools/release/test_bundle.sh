#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Uses a bundle as a person does who is not root (OPS-10): unpack, up, demo, down.
#
#   tools/release/test_bundle.sh BUNDLE.tar.gz VERSION
#
# It needs the ports 8443 to 8445 and 127.92.0.1:8080. HOME is a new directory, and no setting of
# the caller reaches the programs.
set -euo pipefail
[[ $# -eq 2 ]] || { echo "usage: test_bundle.sh BUNDLE.tar.gz VERSION" >&2; exit 2; }
[[ $(id -u) -ne 0 ]] || { echo "test_bundle.sh: run it as a user that is not root" >&2; exit 2; }
bundle=$(realpath "$1")
home=$(mktemp -d)
run() { env -i HOME="$home" PATH=/usr/bin:/bin "$@"; }
finish() {
  code=$?
  if [[ $code -ne 0 ]]; then tail -n 20 "$home"/.local/state/fixingpoint/*.log >&2 || true; fi
  if [[ -x $home/fixingpoint/fps ]]; then (cd "$home/fixingpoint" && run ./fps down) || true; fi
  rm -rf "$home"
  exit "$code"
}
trap finish EXIT
cd "$home"
tar -xzf "$bundle"
[[ $(ls) == fixingpoint ]] || { echo "the archive holds more than fixingpoint/" >&2; exit 1; }
cd fixingpoint
sha256sum --quiet -c SHA256SUMS
[[ $(run ./fps --version) == "fps $2" ]]
run ./fps up
run ./fps status
run ./fps demo | tee demo.txt
grep -Eq '^Verdict: +passed' demo.txt
test -s report.html
installed=$(find modules -mindepth 2 -maxdepth 2 -name manifest.yaml | wc -l)
held=$(find "$home/.local/state/fixingpoint/modules" -mindepth 2 -maxdepth 2 -name manifest.yaml | wc -l)
[[ $installed -eq $held && $installed -gt 0 ]] || { echo "$held of $installed modules are installed" >&2; exit 1; }
run ./fps down
echo "PASS the bundle: up, demo and down, $installed modules"
