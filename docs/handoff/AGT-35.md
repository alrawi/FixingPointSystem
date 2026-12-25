# Handoff AGT-35 fps-agent module check finds the mistakes that pass every check today

| Field | Value |
|---|---|
| Issue | #953 |
| Branch | `wp/AGT-35` |
| Pull request | none yet |
| Status | in progress |
| Progress | 80% (4 of 5 plan steps) |
| Current holder | claude-b75799, lease until 2026-12-25T07:56:00Z |
| Last verified commit | af965b3e |

## Goal

`fps-agent module check DIR` loads and compiles a module with the loader of a run and applies rules with stable identifiers, without a controller, a process or a socket. `version_of` reads the manifest version as YAML.

## Plan

- [x] 1. Split the loader so that a run and the check share it; read the version as YAML
- [x] 2. Tests of the rules (failing first), the trial variants and the first party modules
- [x] 3. The command, the rules and the output
- [x] 4. Agent.md, log entry, strace check
- [ ] 5. Pull request and CI

## Done and verified

`cargo test -p fps-agent --test module_check --lib --bins`: 231 passed. `cargo clippy -p fps-agent --all-targets -- -D warnings`: clean. The AF_XDP and cgroup tests of the crate cannot run in the worker sandbox.

## Next action

Open the pull request and wait for CI.

## Blockers and open questions

none

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25T05:56 | claude-b75799 | claim | none | |
