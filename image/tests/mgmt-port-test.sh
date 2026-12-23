#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# The choice of the management port by fps-mgmt-net, on sysfs trees that this script
# makes (IMG-08). It needs no root and renames nothing.
set -euo pipefail

img="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
script="$img/files/usr/libexec/fps/fps-mgmt-net"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fails=0

# nic TREE NAME DEVPATH BUS IFINDEX MAC [FLAGS] [MASTER]
nic() {
	local tree="$1" name="$2" path="$3" bus="$4" index="$5" mac="$6" flags="${7:-0x1002}" master="${8:-}"
	local dev="$tree/devices/$path"
	mkdir -p "$dev/net/$name" "$tree/bus/$bus" "$tree/class/net"
	ln -sfn "$tree/bus/$bus" "$dev/subsystem"
	ln -s "$dev" "$dev/net/$name/device"
	echo 1 >"$dev/net/$name/type"
	echo "$index" >"$dev/net/$name/ifindex"
	echo "$mac" >"$dev/net/$name/address"
	echo "$flags" >"$dev/net/$name/flags"
	ln -s "$dev/net/$name" "$tree/class/net/$name"
	if [[ -n "$master" ]]; then ln -s "$(readlink -f "$tree/class/net/$master")" "$dev/net/$name/master"; fi
}

expect() { # expect DESCRIPTION TREE WANT [MAC]
	local got mac="${4:-}"
	printf 'FPS_MGMT_MAC=%s\n' "$mac" >"$work/image.env"
	got="$(FPS_SYSFS="$2" FPS_IMAGE_ENV="$work/image.env" "$script" choose || echo none)"
	if [[ "$got" == "$3" ]]; then
		echo "PASS $1: $got"
	else
		echo "FAIL $1: chose $got, wanted $3"
		fails=$((fails + 1))
	fi
}

# Two PCI adapters. The kernel names and interface indexes run against the PCI
# addresses, which must decide, as before IMG-08.
pci="$work/pci"
nic "$pci" enp9s0 pci0000:00/0000:00:09.0 pci 4 52:54:00:00:00:ab
nic "$pci" ens4 pci0000:00/0000:00:04.0/virtio1 virtio 2 52:54:00:00:00:02
nic "$pci" ens3 pci0000:00/0000:00:03.0/virtio0 virtio 3 52:54:00:00:00:01
# A device without a bus, as a bridge or the loopback, is never a candidate.
mkdir -p "$pci/class/net/lo"
expect "two PCI adapters: the lowest PCI address" "$pci" ens3
expect "two PCI adapters: FPS_MGMT_MAC wins" "$pci" ens4 52:54:00:00:00:02
expect "FPS_MGMT_MAC matches in either case" "$pci" enp9s0 52:54:00:00:00:AB
expect "a MAC that no device has selects none" "$pci" none 52:54:00:00:00:99

# Two VMBus adapters whose GUIDs sort against their order: eth0 has the higher GUID.
hv="$work/vmbus"
nic "$hv" eth0 VMBUS:00/f0000000-0000-0000-0000-000000000000 vmbus 2 00:15:5d:00:00:01
nic "$hv" eth1 VMBUS:00/10000000-0000-0000-0000-000000000000 vmbus 3 00:15:5d:00:00:02
expect "two VMBus adapters: the order of the adapters, not of the GUIDs" "$hv" eth0
expect "two VMBus adapters: FPS_MGMT_MAC wins" "$hv" eth1 00:15:5d:00:00:02

# Interface index 10 comes after 9: the order is numeric.
many="$work/many"
nic "$many" eth8 VMBUS:00/20000000-0000-0000-0000-000000000000 vmbus 10 00:15:5d:00:00:0a
nic "$many" eth7 VMBUS:00/30000000-0000-0000-0000-000000000000 vmbus 9 00:15:5d:00:00:09
expect "VMBus adapters: the interface index is a number" "$many" eth7

# A VMBus adapter with a virtual function. The function has the MAC of its master,
# a PCI path that sorts first, and here even the lower interface index.
vf="$work/vf"
nic "$vf" eth0 VMBUS:00/f0000000-0000-0000-0000-000000000000 vmbus 3 00:15:5d:00:00:01
nic "$vf" enP1s1 VMBUS:00/00000000-0000-0000-0000-000000000000/pci0001:00/0001:00:02.0 pci 2 00:15:5d:00:00:01 0x1802 eth0
expect "a VMBus adapter with a virtual function: the synthetic adapter" "$vf" eth0
expect "a virtual function is no candidate for its MAC" "$vf" eth0 00:15:5d:00:00:01
# The flag alone, before the master link exists, and the link alone, both exclude it.
flag="$work/vf-flag"
nic "$flag" enP1s1 pci0001:00/0001:00:02.0 pci 2 00:15:5d:00:00:01 0x1802
expect "a slave by its flag alone is no candidate" "$flag" none
link="$work/vf-link"
nic "$link" eth0 VMBUS:00/f0000000-0000-0000-0000-000000000000 vmbus 3 00:15:5d:00:00:01
nic "$link" enP1s1 VMBUS:00/a/pci0001:00/0001:00:02.0 pci 2 00:15:5d:00:00:01 0x1002 eth0
expect "a slave of a VMBus adapter by its master link is no candidate" "$link" eth0

# A PCI adapter next to a VMBus adapter (a passed through device): the VMBus one.
mix="$work/mix"
nic "$mix" ens1 LNXSYSTM:00/pci0000:00/0000:00:01.0 pci 2 52:54:00:00:00:07
nic "$mix" eth0 VMBUS:00/f0000000-0000-0000-0000-000000000000 vmbus 3 00:15:5d:00:00:01
expect "a PCI adapter next to a VMBus adapter: the VMBus adapter" "$mix" eth0
expect "FPS_MGMT_MAC selects the PCI adapter next to a VMBus adapter" "$mix" ens1 52:54:00:00:00:07

((fails == 0))
