#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# QA-06: the benchmark set of one KVM guest, kernel backend and AF_XDP backend.
#
#   bench/qa06/run.sh OUTDIR [options]      options: see qa06.py --help
#
# Run it on the guest, from a checkout built with `cargo build --release -p fps-agent`.
# It needs root for AF_XDP and network namespaces, so it calls `sudo -n` itself
# when it does not run as root. It changes nothing on the host except the guest
# ports eth1 and eth2 for the length of the run (they move into two namespaces
# and back, and their link state is restored). --smoke builds its own veth pair
# instead. --dry-run writes the plans and prints the commands, and needs no root.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
readonly here

dry=0
for arg in "$@"; do
  [[ $arg != --dry-run && $arg != --help && $arg != -h ]] || dry=1
done
if [[ $dry -eq 0 && $EUID -ne 0 ]]; then
  exec sudo -n "${BASH_SOURCE[0]}" "$@"
fi
exec python3 "$here/qa06.py" "$@"
