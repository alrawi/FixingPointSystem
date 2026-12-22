# Handoff TRN-45 The lane timer slack of 1 ns becomes the default

| Field | Value |
|---|---|
| Issue | #845 |
| Branch | `wp/TRN-45` |
| Pull request | not yet |
| Status | in progress |
| Progress | 0% (0 of 3 plan steps) |
| Current holder | claude worker, lease per the card on #845 |
| Last verified commit | none |

## Goal

Deliverables 1 and 2 of TRN-45: `DatapathConfig::default` sets `lane_timer_slack_ns` to 1, and the agent's tests and settings line follow. The PR stays unmerged until the vetting agent has read the guest session.

## Plan

- [ ] 1. Datapath commit: default, `tests/timer_slack.rs`, crate docs.
- [ ] 2. Agent commit in coordinator style.
- [ ] 3. Wiki text drafts, log entry, checks, PR.

## Next action

Step 1.

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-22 | worker | claim | caec9189 | branch from main |
