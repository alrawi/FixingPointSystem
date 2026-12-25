# CLI-05 handoff: fps setup and uninstall

Issue #956, branch `wp/CLI-05`.

## Goal

`sudo ./fps setup` from an unpacked bundle makes a permanent install on a systemd host, and `sudo fps uninstall [--purge]` removes it.

## Plan

- [x] 1. setup, uninstall, units, record, client resolution, and unit tests against a fake root
- [x] 2. End to end test as root with systemd, and the workflow job
- [x] 3. CLI wiki page, log entry, pull request, CI
- [x] 4. Review of #966: links of the service users
- [x] 5. Second review of #966: B1, S1 to S5, notes

## Done and verified

1. `cd cli && GOWORK=off go test ./internal/... ./cmd/...` and `golangci-lint run` pass.

## Remaining

B1, S1 to S5, and the small notes of the second review are done and pushed, each with its test. What is left is to see CI green on the head, the job `permanent-install` with its two killed upgrades included.

## Next action

Read the CI of #966.

## Blockers and open questions

none

## Decisions taken in this package

See the section The permanent install of `docs/wiki/CLI.md`.

## Pitfalls

This sandbox has no systemd as init. Do not try to install here.

## Verify the current state

```bash
cd cli && GOWORK=off go test ./internal/...
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | CLI-05 worker | claim, checkpoint | | step 1 done |
| 2026-12-25 | CLI-05 worker | checkpoint | | e2e test, job, wiki page, log entry |
| 2026-12-25 | CLI-05 worker | review fix | | root no longer follows links of the service users (coordinator review of #966) |
| 2026-12-25 | CLI-05 worker | ready for review | | 100% |
| 2026-12-25 | CLI-05 worker | in progress | | second review of #966 |
| 2026-12-25 | CLI-05 worker | checkpoint | 21e16e95 | B1, S1 to S5, and notes fixed; waiting for CI |
