# Handoff CLI-06 fps module new, check, test, pack and install

| Field | Value |
|---|---|
| Issue | #957 |
| Branch | `wp/CLI-06` |
| Pull request | none yet |
| Status | in progress |
| Progress | 90% (3 of 4 plan steps) |
| Current holder | claude-7a2fe0, no lease yet: the claim waits for #954 to close |
| Last verified commit | see the pull request |

## Goal

`fps module new, check, test, pack, install` replace the seven manual steps of an edit of a module, for an author who has only the download of a release.

## Plan

- [x] 1. `new` (embedded template), `check` and `test` (pass through to fps-agent)
- [x] 2. `pack`
- [x] 3. `install`, `--bump`, `--force`, placement, test configuration
- [ ] 4. End to end tests, CLI.md, log entry (done), pull request, CI

## Done and verified

- `go test ./internal/fpscli/` and `golangci-lint run ./...` in `cli/`: pass, 0 issues.
- `TestLocalInstallModule` passes with the released agent v1.0.0 and with the agent of `wp/AGT-36` at 66381478.
- `TestModuleLoop` passes with the agent of `wp/AGT-36` at 66381478 and skips with v1.0.0.

## Remaining

The coordinator merges after AGT-36 and adds the workflow job for `TestModuleLoop`; do not push before it says so once this round is reported. CI of the pull request. In CI `TestModuleLoop` skips until a job builds an agent with `module test` (log entry, shared page notes).

## Next action

Claim #957 once #954 is closed, then `fps_swarm.py review 957 --pr 985`.

## Blockers and open questions

#954 (AGT-36) is open, so the claim is refused.

## Decisions taken in this package

- `install` writes `NAME-test.yaml` beside the module (not `new`), so a module made by hand gets one too.
- The API does not give the digest of a version: the registry index on this computer, or the note of own uploads, tells it.
- When the digest of a version is unknown, the message never claims other files; on a permanent install it says what root can do.
- The tree is swapped with `renameat2(RENAME_EXCHANGE)`, so there is no moment without it.

## Pitfalls

- The agent of a permanent install on a hosted runner reports no `lo`, so a test must never assume it (`loopbackPort`).
- The settings file of the permanent install is `/etc/fps/controller.yaml`.
- `TestPermanentInstall` cannot run without systemd; the module part of it (`moduleOfOperator`) runs in the job `permanent-install` only.
- The module of the operator stays through the first `uninstall` of `TestPermanentInstall`, which asserts that it is kept and named, and the test then removes it. A step that adds files below `/opt` or `/var/lib` must take them away before the `gone` check in the same way: `t.Cleanup` of a helper runs only when the whole test ends.
- Full `go test ./internal/fpscli/` takes about 4 minutes on a loaded machine; `-run 'Module|Template'` takes seconds.

## Verify the current state

```bash
cd cli && GOWORK=off go test ./internal/fpscli/ -run 'Module|Template'
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-7a2fe0 | start | - | branch from c9703fe6, claim refused until #954 closes |
