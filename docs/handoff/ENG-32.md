# Handoff ENG-32 and CON-38 set keeps the bytes that it rendered

| Field | Value |
|---|---|
| Issue | #951 (with #950) |
| Branch | `wp/ENG-32` |
| Pull request | none yet |
| Status | in progress |
| Progress | 0% (0 of 4 plan steps) |
| Current holder | claude-e32a9c, lease on #950 (#951 is in backlog until CON-38 merges, so the tool refuses its claim) |
| Last verified commit | none |

## Goal

A `set` result becomes a number or boolean only when it renders back to the same bytes. Other text stays text, other bytes stay bytes. Both packages land in one pull request.

## Plan

- [ ] 1. `Value::Bytes`, the canonical rule, text to number binding for typed module arguments
- [ ] 2. Property test, allocation test, argument tests
- [ ] 3. Contract sentences, schema description, contracts/changes/CON-38.md
- [ ] 4. Module tests, log entry, pull request, CI

## Next action

Step 1 in `engine/fps-flow/src/template.rs`.

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-e32a9c | start | - | claimed #950 |
