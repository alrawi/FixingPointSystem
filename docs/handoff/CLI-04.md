# Handoff CLI-04 fps up, down, status and demo without root

| Field | Value |
|---|---|
| Issue | #955 |
| Branch | `wp/CLI-04` |
| Pull request | #962 |
| Status | ready for review |
| Progress | 100% (3 of 3 plan steps) |
| Current holder | claude-5437c9, lease until 2026-12-25T06:46:28Z |
| Last verified commit | 2ea1151c |

## Goal

A user unpacks one bundle directory and runs `./fps up`, `./fps demo`, `./fps down` without root, settings or YAML.

## Plan

- [x] 1. End to end tests that build the bundle directory
- [x] 2. The commands and the errors
- [x] 3. Wiki page, run as a user that is not root, pull request

## Done and verified

`FPS_REQUIRE_AGENT=1 FPS_E2E_AGENT=<agent of v1.0.0> go test -race ./...` in `cli/` passes, and `golangci-lint run` reports nothing. `fps up`, `demo`, and `down` ran as the user nobody from a directory with the 14 modules of the release.

## Next action

Review of #962. The coordinator adds the agent to `cli-go.yml`.

## Pitfalls

The controller of the checkout has no web UI unless `ui/` was built. `cli-go.yml` gives no agent, so the tests that need one skip there until the workflow sets `FPS_E2E_AGENT`.
