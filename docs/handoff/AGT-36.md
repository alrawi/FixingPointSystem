# Handoff AGT-36 fps-agent module test runs a module without a controller

| Field | Value |
|---|---|
| Issue | #954 |
| Branch | `wp/AGT-36` |
| Pull request | none yet |
| Status | in progress |
| Progress | 40% (1 of 4 plan steps) |
| Current holder | claude-a36f1c, lease until 2026-12-25T09:21:49Z |
| Last verified commit | none |

## Goal

`fps-agent module test DIR` runs every scenario of a module, client against server, in memory, and says why a session fails.

## Plan

- [x] 1. The command, and the detail index of a flow with `transport`
- [ ] 2. Tests with fixtures
- [ ] 3. First party modules, running times, trial variants
- [ ] 4. Documentation, pull request, CI

## Done and verified

The command builds and runs the trial module. `cargo test -p fps-interp -p fps-flow` passed before the merge of main.

## Remaining

Steps 2 to 4.

## Next action

Write `engine/fps-agent/tests/module_test.rs`.

## Blockers and open questions

none

## Decisions taken in this package

- Time is paused with the tokio feature `test-util`, so a timeout costs nothing.

## Pitfalls

- A debug build takes minutes for the ftp module.

## Verify the current state

```bash
cargo test -p fps-agent --test module_test
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25T07:21Z | claude-a36f1c | claim | - | claimed after #978 merged |
