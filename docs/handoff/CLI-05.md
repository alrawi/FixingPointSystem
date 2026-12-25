# CLI-05 handoff: fps setup and uninstall

Issue #956, branch `wp/CLI-05`.

## Goal

`sudo ./fps setup` from an unpacked bundle makes a permanent install on a systemd host, and `sudo fps uninstall [--purge]` removes it.

## Plan

- [x] 1. setup, uninstall, units, record, client resolution, and unit tests against a fake root
- [ ] 2. End to end test as root with systemd, and the workflow job
- [ ] 3. CLI wiki page, log entry, pull request, CI

## Done and verified

1. `cd cli && GOWORK=off go test ./internal/... ./cmd/...` and `golangci-lint run` pass.

## Remaining

Steps 2 and 3.

## Next action

Write `cli/e2e/setup_test.go`, guarded by `FPS_ALLOW_SETUP_TEST=1`.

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
