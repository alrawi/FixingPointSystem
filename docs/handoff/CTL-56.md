# Handoff CTL-56 The compiler gives each agent of a run its index

| Field | Value |
|---|---|
| Issue | #883 |
| Branch | `wp/CTL-56` |
| Pull request | none yet |
| Status | in progress |
| Progress | 0% (0 of 3 plan steps) |
| Current holder | claude-110cc7, lease until 2026-12-22T17:23:48Z |
| Last verified commit | none |

## Goal

`compiler.Compile` sets `Plan.agent_index` to the position of the agent in the sorted agent ids, and `multiagent.Split` refuses two plans with one index. This is the controller part of the fix of bug #875.

## Plan

- [ ] 1. Field, compiler, split check, goldens, and tests
- [ ] 2. Wiki paragraph, log entry, checks, and pull request
- [ ] 3. CI, Gate 3 evidence, and review

## Next action

Add `AgentIndex` to `controller/internal/compiler/plan.go`.
