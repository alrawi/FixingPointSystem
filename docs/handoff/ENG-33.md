# Handoff ENG-33 A failed session side says where it failed

| Field | Value |
|---|---|
| Issue | #952 |
| Branch | `wp/ENG-33` |
| Pull request | none yet |
| Status | in progress |
| Progress | 66% (2 of 3 plan steps) |
| Current holder | claude-aef2e2, lease until 2026-12-25T08:08:21Z |
| Last verified commit | none |

## Goal

`SideRecord` of a failed side gains an optional detail: the action, what it waited for, and the first 64 bytes received. It is filled only after a failure and for a bounded number of failures of each worker.

## Plan

- [x] 1. Detail types, budget and capture in `engine/fps-interp`
- [x] 2. Tests, cost measurement, `docs/wiki/Engine.md`, log entry
- [ ] 3. Pull request and CI

## Next action

Open the pull request and wait for CI.

## Blockers and open questions

none

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25T06:08 | claude-aef2e2 | claim | none | |
| 2026-12-25T06:58 | claude-aef2e2 | checkpoint | 8eac703e | code, tests, docs |
