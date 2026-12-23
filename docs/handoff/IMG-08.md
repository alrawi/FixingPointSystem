# Handoff IMG-08 The image finds its management port and its first boot data on VMware, Hyper-V and Azure

| Field | Value |
|---|---|
| Issue | #898 |
| Branch | `wp/IMG-08` |
| Pull request | none yet |
| Status | in progress |
| Progress | 70% (4 of 6 plan steps) |
| Current holder | claude-8d3f57 |
| Last verified commit | none |

## Goal

The image chooses the right management port on VMBus, reads the data of Azure and VMware, and boot-test.sh boots it under UEFI with Secure Boot and on the VMware devices of QEMU. No claim that a platform is supported.

## Plan

- [x] 1. Read the sources of cloud-init 26.2 and Linux 6.8, decide the order and linux-modules-extra
- [x] 2. fps-mgmt-net rule, unit order, offline test
- [x] 3. Datasource list, ds-identify test, static check
- [x] 4. boot-test.sh profiles and the checks in the VM, README and wiki
- [ ] 5. Pull request, CI green on all four profiles, time to ssh against main
- [ ] 6. Review

## Done and verified

`image/tests/static-check.sh` with `DS_IDENTIFY` set to the script of cloud-init 26.2 passes, shellcheck is clean, `make lint-img` passes. No VM was booted in the sandbox (no KVM): the boots are proven by the image workflow only.

## Remaining

CI. IMG-09 and IMG-10 check on the platforms: the order of VMBus adapters against the VM settings, the DMI of the platforms, Azure report ready without walinuxagent.

## Next action

Open the pull request and read the image workflow log.

## Blockers and open questions

none

## Decisions taken in this package

See the log entry `docs/wiki/log/` of IMG-08: the order of fps-mgmt-net after cloud-init-local, the file name 99-fps.cfg, OpenStack in the list, no linux-modules-extra, the profiles boot in the image workflow without a workflow edit.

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
