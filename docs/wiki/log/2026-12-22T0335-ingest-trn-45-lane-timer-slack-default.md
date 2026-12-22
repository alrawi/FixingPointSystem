## [2026-12-22] ingest | TRN-45 The lane timer slack of 1 ns as the default, on the branch and not merged

`DatapathConfig::default` on `wp/TRN-45` sets `lane_timer_slack_ns` to 1. With no flag, `fps-agent run` prints `lane_timer_slack_ns 1 diagnostic 0`; `--lane-timer-slack-ns 0` keeps the inherited slack and is `diagnostic 1`. No other default changes. Main keeps the inherited slack: the pull request stays open until the vetting agent has read the guest session under the rule of the plan.

No wiki page changes yet. The text for the Agent and Transport pages is in `docs/handoff/TRN-45.md` and is applied only if the session passes.

## Shared page notes

none
