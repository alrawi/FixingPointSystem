# Handoff AGT-41 Two more rules for the module check

| Field | Value |
|---|---|
| Issue | #988 |
| Branch | `wp/AGT-41` |
| Pull request | none yet |
| Status | ready for review |
| Progress | 95% (the pull request and CI remain) |
| Current holder | claude-a36f1c |
| Last verified commit | none |

## Goal

`module check` warns about a `default` that no run uses and about a literal backslash in a `send` or a `pattern`.

## Plan

- [x] 1. Rules and fixtures
- [x] 2. First party modules, documentation
- [ ] 3. Pull request and CI

## Done and verified

`cargo test -p fps-agent --test module_check` (17 tests), the `module_test` tests without the first party one, clippy of fps-agent.

## Remaining

CI and the merge by the coordinator.

## Next action

Watch CI of the pull request.

## Blockers and open questions

none

## Decisions taken in this package

- `default-not-used` warns only when no scenario has the default. The wider rule gives 43 findings on values that differ on purpose.

## Pitfalls

none

## Verify the current state

```bash
cargo test -p fps-agent --test module_check
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25T10:50Z | claude-a36f1c | start | - | on top of wp/AGT-36 |
| 2026-12-25T11:20Z | claude-a36f1c | claim | - | after #989 merged |
