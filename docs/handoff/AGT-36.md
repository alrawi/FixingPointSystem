# Handoff AGT-36 fps-agent module test runs a module without a controller

| Field | Value |
|---|---|
| Issue | #954 |
| Branch | `wp/AGT-36` |
| Pull request | none yet |
| Status | ready for review |
| Progress | 95% (the pull request and CI remain) |
| Current holder | claude-a36f1c, lease until 2026-12-25T09:21:49Z |
| Last verified commit | 48b5bd04 |

## Goal

`fps-agent module test DIR` runs every scenario of a module, client against server, in memory, and says why a session fails.

## Plan

- [x] 1. The command, and the detail index of a flow with `transport`
- [x] 2. Tests with fixtures
- [x] 3. First party modules, running times, trial variants
- [x] 4. Documentation
- [ ] 5. Pull request and CI

## Done and verified

At 48b5bd04: `cargo test -p fps-interp -p fps-flow -p fps-agent --lib --test detail --test module_check --test module_test`, `cargo clippy` of the three crates with `-D warnings`, `cargo fmt --check`, and the three `plan.py` checks.

## Remaining

CI and the merge by the coordinator.

## Next action

Watch CI of the pull request.

## Blockers and open questions

none

## Decisions taken in this package

- Time is paused with the tokio feature `test-util`, so a timeout costs nothing.
- `unread-bytes` is an error, and a warning only where the reader hangs up at a marker in the middle of a line (coordinator).
- A parameter value above 4 MiB is skipped and named.

## Pitfalls

- A debug build of `tests/module_test.rs` takes two to six minutes for the first party modules.
- A reply that is too long passes when a later `expect pattern` consumes the surplus.

## Verify the current state

```bash
cargo test -p fps-agent --test module_test
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25T07:21Z | claude-a36f1c | claim | - | claimed after #978 merged |
| 2026-12-25T10:40Z | claude-a36f1c | work done | 48b5bd04 | tests, first party runs, trial variants |
