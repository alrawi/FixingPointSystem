# Handoff CLI-04 fps up, down, status and demo without root

| Field | Value |
|---|---|
| Issue | #955 |
| Branch | `wp/CLI-04` |
| Pull request | none yet |
| Status | in progress |
| Progress | 0% (0 of 3 plan steps) |
| Current holder | claude-5437c9, lease until 2026-12-25T06:46:28Z |
| Last verified commit | none |

## Goal

A user unpacks one bundle directory and runs `./fps up`, `./fps demo`, `./fps down` without root, settings or YAML.

## Plan

- [ ] 1. End to end tests that build the bundle directory
- [ ] 2. The commands and the errors
- [ ] 3. Wiki page, run as a user that is not root, pull request

## Next action

Write `cli/e2e/local_test.go`.
