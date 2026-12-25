# Handoff OPS-10 One file to download

| Field | Value |
|---|---|
| Issue | #959 |
| Branch | `wp/OPS-10`, `wp/OPS-10-release` (#1012) |
| Status | ready for review |
| Progress | done, #1012 merges right before the tag v1.1.0 |
| Current holder | coordinator |

## Done and verified

- `tools/release/bundle.sh` packs the parts of a release, twice the same bytes.
- `tools/release/test_bundle.sh` passed as the user nobody with the agent and modules of v1.0.0 and the controller and `fps` of main: 15 modules, 1,048 sessions, none failed, 13 seconds.

## The last rehearsal, 2026-12-25

The dry run of the release workflow on 02c67a74 (run 51824471981) made the bundle. On a computer with Ubuntu 24.04 that never had the project (a systemd container), as the user of a new account: `up` in under a second, `demo` with 1,048 sessions and none failed, `down`; then `sudo ./fps setup`, a restart after which both services ran, `sudo fps demo`, and `sudo fps uninstall --purge`, which left only the data of the trial in the home of the user, and named it. The agent of that bundle gave the speed figures of `docs/release/v1.1.0.md`.

## Left

- The owner tags the merge commit of #1012 as `v1.1.0`, waits for the draft, and publishes it.
