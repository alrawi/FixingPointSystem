# Handoff IMG-11 The image holds all of v1, in five formats that a release can carry

| Field | Value |
|---|---|
| Issue | #936 |
| Branch | `wp/IMG-11` |
| Pull request | see the branch |
| Status | in progress |
| Progress | 66% (2 of 3 plan steps) |
| Current holder | claude-b62759 |
| Last verified commit | the head of the branch |

## Goal

The appliance image holds every module of the release, the controller with the web UI and its version, and a base image that is fixed. Five compressed formats, each below 2 GiB, come from a workflow run by hand.

## Plan

- [x] 1. Modules, UI, version, base image, boot checks
- [x] 2. Release files script, its boot, the workflow, docs
- [ ] 3. Build and boot in CI

## Done and verified

- `FPS_REQUIRE_IMAGE_TOOLS=1 make test-img`, `shellcheck -x image/*.sh image/tests/*.sh`, and the plan checks pass.
- `image/tests/release-files-test.sh` passes with qemu-img 8.2.2 and zstd 1.5.5 on a tiny qcow2.
- `fps-load-modules` against a controller built from this branch: 15 modules installed (201), nothing on a second run, 409 accepted without the record, and `GET /v1/modules` lists the 15.

## Remaining

- The image build and the boots: the workspace has no KVM and no Packer. The `image` workflow of the pull request runs them.
- `release-files.sh` on a real image (size below 2 GiB, disk space of a hosted runner) and `release-boot.sh`: only a run of `image-release` shows them, and it can be started only once the workflow is on `main`.
- That the agent loads each of the 15 modules in the image: the boot runs load http1 and dns only. The checks compare the module directory with the manifests.

## Next action

Read the `image` check of the pull request.

## Blockers and open questions

none

## Decisions taken in this package

- `fps-modules.service` installs the modules through the API at boot, instead of filling the registry at build time, so the image holds no controller state.
- It records what it installed, so a deleted module stays deleted.
- The version is that of the tag on HEAD, with no override.

## Pitfalls

`image.yml` and `qa-gate3.yml` set `FPS_BASE_IMAGE_CHECKSUM` from the newest release, which fails the build once Ubuntu publishes after `release-20261213`.

## Verify the current state

```bash
FPS_REQUIRE_IMAGE_TOOLS=1 make test-img
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-24 | claude-b62759 | claim | branch head | Steps 1 and 2 built |
