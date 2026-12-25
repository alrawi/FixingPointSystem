# Handoff ENG-32 and CON-38 set keeps the bytes that it rendered

| Field | Value |
|---|---|
| Issue | #951 (with #950) |
| Branch | `wp/ENG-32` |
| Pull request | #964 |
| Status | ready for review |
| Progress | 100% (4 of 4 plan steps) |
| Current holder | claude-e32a9c, lease on #950 (#951 is in backlog until CON-38 merges, so the tool refuses its claim) |
| Last verified commit | 1350a2e, all CI checks green |

## Goal

A `set` result becomes a number or boolean only when it renders back to the same bytes. Other text stays text, other bytes stay bytes. Both packages land in one pull request.

## Plan

- [x] 1. `Value::Bytes`, the canonical rule, text to number binding for typed module arguments
- [x] 2. Property test, allocation test, argument tests
- [x] 3. Contract sentences, schema description, contracts/changes/CON-38.md
- [x] 4. Module tests, log entry, pull request, CI

## Next action

Coordinator review of #964.

## Done and verified

- `cargo test -p fps-flow -p fps-interp -p fps-runtime` and `-p fps-module-ssh -p fps-module-smb2 -p fps-module-http2`: pass, no testdata changed.
- `cargo clippy` of the three engine crates with `-D warnings`: clean.
- `python3 tools/contracts/validate.py`: 0 errors. `pytest tools/contracts`: 345 passed, 2 skipped.
- With the old `Op::Set` line, `fps-interp/tests/set_bytes.rs` fails (3 tests).

## Decisions taken in this package

- Modules take no text for an `int`, so the loader marks variables that bind `int` or `float` parameters (`Template::mark_numbers`).
- `-0` stays text, although `-0.0` as a float renders the same.
- The controller copy of the scenario schema changes too, outside the package paths, because a test requires equal bytes.

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-e32a9c | start | - | claimed #950 |
| 2026-12-25 | claude-e32a9c | finish | 1350a2e | PR #964, CI green |
