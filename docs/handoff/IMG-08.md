# Handoff IMG-08 The image finds its management port and its first boot data on VMware, Hyper-V and Azure

| Field | Value |
|---|---|
| Issue | #898 |
| Branch | `wp/IMG-08` |
| Pull request | #901 |
| Status | ready for review |
| Progress | 100% (6 of 6 plan steps) |
| Current holder | claude-8d3f57 |
| Last verified commit | ea7a9802 (image workflow run 51268760983) |

## Goal

The image chooses the right management port on VMBus, reads the data of Azure and VMware, and boot-test.sh boots it under UEFI with Secure Boot and on the VMware devices of QEMU. No claim that a platform is supported.

## Plan

- [x] 1. Read the sources of cloud-init 26.2 and Linux 6.8, decide the order and linux-modules-extra
- [x] 2. fps-mgmt-net rule, unit order, offline test
- [x] 3. Datasource list, ds-identify test, static check
- [x] 4. boot-test.sh profiles and the checks in the VM, README and wiki
- [x] 5. Pull request, CI green on all four profiles, time to ssh against main
- [x] 6. Review

## Done and verified

`image/tests/static-check.sh` with `DS_IDENTIFY` set to the script of cloud-init 26.2 passes, shellcheck is clean, `make lint-img` passes. No VM was booted in the sandbox (no KVM): the boots are proven by the image workflow only.

Run 51268760983 on ea7a9802: three virtio boots, secureboot, vmware-vmxnet3, vmware-e1000 and the negative boot, all as expected, each profile with the HTTP and DNS run. VM start to ssh: 16.8 s on virtio (main: 16.8 and 17.3 s in its logs of runs 51114572946 and 51254565282).

## Remaining

IMG-09 and IMG-10 check on the platforms: the order of VMBus adapters against the VM settings, the DMI of the platforms, Azure report ready without walinuxagent.

## Next action

Coordinator review of pull request #901.

## Blockers and open questions

none

## Decisions taken in this package

See the log entry `docs/wiki/log/` of IMG-08: the order of fps-mgmt-net after cloud-init-local, the file name 99-fps.cfg, OpenStack, Ec2 and GCE in the list, no linux-modules-extra, and the profiles need the workflow lines of the coordinator (review notes).

## Pitfalls

`90_dpkg.cfg` of the Ubuntu cloud image sorts after `90-fps.cfg` and overrode our datasource list.

## Verify the current state

```bash
make lint-img test-img
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-23 | claude-8d3f57 | claim | 2826ea73 | |
| 2026-12-23 | claude-8d3f57 | pull request #901, CI green on the boots | ea7a9802 | |
| 2026-12-23 | claude-8d3f57 | review notes applied, CI left to the coordinator | | |
