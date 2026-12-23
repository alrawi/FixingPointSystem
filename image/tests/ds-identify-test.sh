#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Runs ds-identify of cloud-init on made DMI trees and checks which datasource it
# enables (IMG-08). ds-identify reads every file under PATH_ROOT, and stubs stand
# in for blkid and the VMware tools, so the test reads nothing of the host, needs no
# root and no network, and changes nothing.
#
#   ds-identify-test.sh [CLOUD_DIR]
#
# CLOUD_DIR is the /etc/cloud to test. image/tests/vm-checks.sh passes the one of
# the image. Without it the test builds one from image/files and the datasource
# list that the Ubuntu cloud image ships in 90_dpkg.cfg.
# DS_IDENTIFY names the script (default /usr/lib/cloud-init/ds-identify, from the
# package cloud-init). Without it the test prints a NOTE and passes.
set -euo pipefail

img="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
di="${DS_IDENTIFY:-/usr/lib/cloud-init/ds-identify}"
if [[ ! -r "$di" ]]; then
	echo "NOTE $di is not here, so ds-identify-test.sh checks nothing"
	exit 0
fi
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fails=0

if (($# > 0)); then
	cloud="$1"
else
	cloud="$work/cloud"
	mkdir -p "$cloud/cloud.cfg.d"
	: >"$cloud/cloud.cfg"
	# The line of the Ubuntu 24.04 cloud image, which our file must override.
	echo 'datasource_list: [ NoCloud, ConfigDrive, OpenNebula, DigitalOcean, Azure, AltCloud, VMware, OVF, MAAS, GCE, OpenStack, CloudSigma, SmartOS, Bigstep, Scaleway, AliYun, Ec2, CloudStack, Hetzner, IBMCloud, Oracle, Exoscale, RbxCloud, UpCloud, Vultr, LXD, NWCS, Akamai, WSL, CloudCIX, None ]' >"$cloud/cloud.cfg.d/90_dpkg.cfg"
	cp "$img"/files/etc/cloud/cloud.cfg.d/*.cfg "$cloud/cloud.cfg.d/"
fi

readonly AZURE_TAG=7783-7084-3265-9085-8269-3286-77

# run NAME VIRT WANT [KEY=VALUE...]
# KEY is a file of /sys/class/dmi/id, label (of a disk), or guestinfo (user data of
# VMware). WANT is the datasource list, or "disabled".
run() {
	local name="$1" virt="$2" want="$3" root="$work/root" kv got rc=0 label="" guestinfo=""
	shift 3
	rm -rf "$root"
	mkdir -p "$root/etc" "$root/run/systemd" "$root/sys/class/dmi/id" "$root/proc" "$root/stub"
	cp -R "$cloud" "$root/etc/cloud"
	echo "root=LABEL=cloudimg-rootfs ro" >"$root/proc/cmdline"
	for kv in "$@"; do
		case "${kv%%=*}" in
		label) label="${kv#*=}" ;;
		guestinfo) guestinfo="${kv#*=}" ;;
		*) printf '%s\n' "${kv#*=}" >"$root/sys/class/dmi/id/${kv%%=*}" ;;
		esac
	done
	{
		echo '#!/bin/sh'
		if [[ -n "$label" ]]; then printf 'echo DEVNAME=/dev/vdb\necho LABEL=%s\necho TYPE=iso9660\n' "$label"; fi
	} >"$root/stub/blkid"
	{
		echo '#!/bin/sh'
		if [[ -n "$guestinfo" ]]; then
			printf 'case "$*" in *guestinfo.userdata*) echo %s ;; *) exit 1 ;; esac\n' "$guestinfo"
		else
			echo 'exit 1'
		fi
	} >"$root/stub/vmware-rpctool"
	cp "$root/stub/vmware-rpctool" "$root/stub/vmtoolsd"
	chmod +x "$root"/stub/*
	env -u VMX_GUESTINFO -u KERNEL_CMDLINE PATH="$root/stub:$PATH" PATH_ROOT="$root" \
		SYSTEMD_VIRTUALIZATION="vm:$virt" sh "$di" --force >/dev/null 2>&1 || rc=$?
	case "$rc" in
	0) got="$(sed -n 's/^datasource_list: *\[ *\(.*[^ ]\) *\]$/\1/p' "$root/run/cloud-init/cloud.cfg")" ;;
	1) got=disabled ;;
	*) got="exit status $rc" ;;
	esac
	if [[ "$got" == "$want" ]]; then
		echo "PASS ds-identify, $name: $got"
	else
		echo "FAIL ds-identify, $name: $got, wanted $want"
		fails=$((fails + 1))
	fi
}

qemu=(sys_vendor=QEMU "product_name=Standard PC (Q35 + ICH9, 2009)")
vmware=("sys_vendor=VMware, Inc." "product_name=VMware Virtual Platform")
hyperv=("sys_vendor=Microsoft Corporation" "product_name=Virtual Machine")

run "KVM with a cidata disk" kvm "NoCloud, None" "${qemu[@]}" label=cidata
run "KVM with a config drive" kvm "ConfigDrive, None" "${qemu[@]}" label=config-2
run "KVM without data" kvm disabled "${qemu[@]}"
run "the Azure asset tag" microsoft "Azure, None" "${hyperv[@]}" "chassis_asset_tag=$AZURE_TAG"
run "Hyper-V without the tag and without data" microsoft disabled "${hyperv[@]}"
run "Hyper-V with a cidata disk" microsoft "NoCloud, None" "${hyperv[@]}" label=cidata
run "VMware with guestinfo user data" vmware "VMware, None" "${vmware[@]}" guestinfo=data
run "VMware with a cidata disk" vmware "NoCloud, None" "${vmware[@]}" label=cidata
run "VMware without data" vmware disabled "${vmware[@]}"
run "OpenStack without a config drive" kvm "OpenStack, None" "sys_vendor=OpenStack Foundation" "product_name=OpenStack Nova"
run "AWS by its DMI data" kvm "Ec2, None" "sys_vendor=Amazon EC2" product_name=m7i.large \
	product_uuid=ec2e1916-9099-7caf-fd21-012345abcdef product_serial=ec2e1916-9099-7caf-fd21-012345abcdef
run "Google Cloud by its DMI data" kvm "GCE, None" sys_vendor=Google "product_name=Google Compute Engine"
# A platform of the Ubuntu list that ours leaves out: disabled shows that our file wins over 90_dpkg.cfg.
run "a platform that is not in the list" kvm disabled sys_vendor=Hetzner

((fails == 0))
