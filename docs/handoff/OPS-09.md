# Handoff OPS-09 The release says what it is and holds what v1 promises

| Field | Value |
|---|---|
| Issue | none yet (the catalog entry merges with #933) |
| Branch | `wp/OPS-09` |
| Pull request | see the branch |
| Status | ready for review |
| Progress | 100% of the parts of this worker |
| Current holder | coordinator |
| Last verified commit | the head of the branch |

## Goal

The parts of OPS-09 that the coordinator handed to a worker: versions 1.0.0, the contracts changelog, the README, the release notes, and the third party notices.

## Done and verified

- [x] Versions: `cargo build --release --locked -p fps-agent`, `fps --version` test, 30 SDK tests.
- [x] Changelog: `python3 tools/contracts/validate.py` reports no error.
- [x] README quick start: run from the checkout, verdict passed with 2076 sessions.
- [x] Release notes: every shell block ran from release files as the user `nobody`, verdict passed. The apt line and the web UI step were not run.
- [x] Notices: `python3 -m pytest tools/release`, 9 tests, and all four parts written.

## Remaining

- Run the web UI step of the release notes with the controller of CTL-57.
- The coordinator calls the notices script in `release.yml`.

## Next action

After CTL-57 merges, open `/` on the release controller, sign in, and remove the `CHECK(CTL-57)` comment.

## Blockers and open questions

Module signing and the strike module in the release are open decisions of the owner.

## Decisions taken in this package

- `go list -deps` and not `go list -m all`, so the notices name only the modules that are linked.
- The notes hold the repack step for module archives, because the archives of `release.yml` cannot be installed as they are.

## Pitfalls

The location `local/eth1` means the agent with the id `local`.

## Verify the current state

```bash
python3 -m pytest -q tools/release   # 9 passed
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-24T19:30 | worker of the coordinator | finish | head | no lease, no issue yet |
