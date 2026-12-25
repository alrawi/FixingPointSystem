# Handoff OPS-10 One file to download

| Field | Value |
|---|---|
| Issue | #959 |
| Branch | `wp/OPS-10` |
| Status | ready for review |
| Progress | the workflow part is done; README, CONTRIBUTING.md and docs/release/v1.1.0.md follow in the preparation of the release |
| Current holder | coordinator |

## Done and verified

- `tools/release/bundle.sh` packs the parts of a release, twice the same bytes.
- `tools/release/test_bundle.sh` passed as the user nobody with the agent and modules of v1.0.0 and the controller and `fps` of main: 15 modules, 1,048 sessions, none failed, 13 seconds.

## Left

- Done since: `README.txt` in the bundle names `fps setup` and `fps module guide`.
- `docs/release/v1.1.0.md`, the first screen of README with the install from the bundle, and the build from source in CONTRIBUTING.md.
