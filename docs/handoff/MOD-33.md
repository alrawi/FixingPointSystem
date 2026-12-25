# Handoff MOD-33 The module guide for agents of other developers

| Field | Value |
|---|---|
| Issue | #960 |
| Branch | `wp/MOD-33` |
| Pull request | none yet |
| Status | in progress |
| Progress | 90% (5 of 6 plan steps) |
| Current holder | claude-d20dad |
| Last verified commit | 72c8a27d |

## Goal

An agent of another developer, who has only the download of a release, writes a module whose traffic a protocol decoder accepts from 1 byte to 1 MiB, and reads at most 5,000 words for it.

## Plan

- [x] 1. Second scenario of the template, `length_prefix`
- [x] 2. `modules/AGENTS.md`, `fps module guide`, and the `AGENTS.md` of a new module
- [x] 3. `Module-Development.md` as the reference, `Modules.md`, `Capture.md`
- [x] 4. `cli/e2e/guide_test.go`
- [x] 5. Two trials: memcached (text) and Gearman (binary)
- [ ] 6. main after #985 and AGT-36, claim, pull request, CI

## Done and verified

- All tests `TestModule*` of `cli/e2e` and `TestLocalInstallModule` pass as root with tshark 4.2.2 and an agent built from 3740b2fa. 72c8a27d has the same files. The path with `sudo` as a normal user runs in the workflow `module-loop` only.
- `TestLocalInstallModule` passes with the agent of v1.0.0, so the new scenario runs there too.
- `a_length_with_its_line_end_is_a_number_and_keeps_its_bytes` of `fps-flow` passes.
- `make lint-mod-template`, `plan.py check`, `plan.py lint`, `golangci-lint` in `cli/`.

## Remaining

CI of the pull request, and the merge of main after #991 (AGT-41), whose commits this branch holds.

## Next action

Watch CI. Fix failures inside the paths of the package.

## Blockers and open questions

none

## Decisions taken in this package

- Each side of the example reads by the length that came and not by its own parameter, because then the test kit finds a wrong length.
- Lengths that the core functions cannot make come from functions of `ftp` and `smb2` through `requires`.
- The capture of the guide is tcpdump, because the capture of the agent cuts a session after 1 MiB. The agent's capture is the way without root, for smaller sizes.

## Pitfalls

- After a change of `modules/AGENTS.md` or `modules/_template/`: `cd cli && go test ./internal/fpscli -run TestEmbedded -update-template`.
- The runs use 127.94.0.1 with ports 9000 to 9007. Two test runs on one machine at the same time collide there.

## Verify the current state

```bash
cd cli && GOWORK=off FPS_E2E_AGENT=<agent> FPS_REQUIRE_MODULE_TEST=1 FPS_REQUIRE_DECODER=1 go test -count=1 -v -run '^TestModule' ./e2e/
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | worker of MOD-33 | start | - | branch from 878ff67e with `wp/CLI-06` and `wp/AGT-36`, claim refused until #957 closes |
| 2026-12-25 | claude-d20dad | claim | 72c8a27d | claimed after #957 closed |
