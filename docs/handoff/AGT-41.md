# Handoff AGT-41 Two more rules for the module check

| Field | Value |
|---|---|
| Issue | #988 |
| Branch | `wp/AGT-41` |
| Pull request | none yet |
| Status | in progress |
| Progress | 80% (2 of 3 plan steps) |
| Current holder | claude-a36f1c, not claimed until #954 is closed |
| Last verified commit | none |

## Goal

`module check` warns about a `default` that no run uses and about a literal backslash in a `send` or a `pattern`.

## Plan

- [x] 1. Rules and fixtures
- [x] 2. First party modules, documentation
- [ ] 3. Claim, pull request, CI

## Done and verified

`cargo test -p fps-agent --test module_check` (17 tests), the `module_test` tests without the first party one, clippy of fps-agent.

## Remaining

The pull request, after #989 is on main.

## Next action

Merge origin/main, claim #988, open the pull request.

## Blockers and open questions

#988 cannot be claimed while #954 is open.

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
