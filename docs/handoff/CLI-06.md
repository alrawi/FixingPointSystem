# Handoff CLI-06 fps module new, check, test, pack and install

| Field | Value |
|---|---|
| Issue | #957 |
| Branch | `wp/CLI-06` |
| Pull request | none yet |
| Status | in progress |
| Progress | 0% (0 of 4 plan steps) |
| Current holder | claude-7a2fe0, no lease yet: the claim waits for #954 to close |
| Last verified commit | none |

## Goal

`fps module new, check, test, pack, install` replace the seven manual steps of an edit of a module, for an author who has only the download of a release.

## Plan

- [ ] 1. `new` (embedded template), `check` and `test` (pass through to fps-agent)
- [ ] 2. `pack`
- [ ] 3. `install`, `--bump`, `--force`, placement, test configuration
- [ ] 4. End to end tests, CLI.md, log entry, pull request, CI

## Done and verified

nothing yet

## Remaining

Steps 1 to 4.

## Next action

Write the failing tests of `new`.

## Blockers and open questions

AGT-36 (#954) is open: `fps-agent module test` is on `wp/AGT-36` only.

## Decisions taken in this package

none yet

## Pitfalls

none yet

## Verify the current state

```bash
cd cli && GOWORK=off go test ./...
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-7a2fe0 | start | - | branch from c9703fe6, claim refused until #954 closes |
