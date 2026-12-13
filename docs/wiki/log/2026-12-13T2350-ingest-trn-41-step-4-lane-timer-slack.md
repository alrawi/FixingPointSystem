## [2026-12-13] ingest | TRN-41: round 4 step 4, the lane timer slack and the measured sleep (pull request; the session is the coordinator's)

Issue #774. The pull request of step 4 that the vetting of 2026-12-13 asked for (`2026-12-13T2330-decision-trn-41-64-stays-step-4-idle-sleep-closing-run.md`, and the plan item of TRN-41 that starts "Step 4 is one pull request").

- **Timer slack.** Each lane thread sets its timer slack to `DatapathConfig::lane_timer_slack_ns` when it starts (`PR_SET_TIMERSLACK` from the `sys` module of `fps-backend-afxdp`), 1 ns by default; 0 leaves the thread with the slack it inherits (50 µs by default).
- **Figures.** `LoopStats::timer_slack_ns` is the slack read back by the thread (`PR_GET_TIMERSLACK`), and `LoopStats::sleep_ns` the measured time of the idle sleeps (the monotonic clock read around each sleep).
- **Unchanged.** `idle_sleep` stays 30 µs and `spin_passes` 64; `deny.toml` is unchanged.
- **Test without root.** `engine/fps-datapath/tests/timer_slack.rs` reads the slack of a lane thread on memory ports as 1; at `15b6b4c0` it fails with 50,000.
- **Agent (coordinator style commit).** The flag `--lane-timer-slack-ns`, the field `lane_timer_slack_ns` of the `stack settings` line, `sleep_ns` on the `stack second` line, `lane_sleeps`, `lane_sleep_ns` and `lane_timer_slack_ns` on each `stack lock lane` line, and `sleep_ns` and `timer_slack_ns` on the lane summary at the end of the run. `bench/qa06` accepts the flag in `AGENT_FLAGS`.

### Shared page notes

- **Agent page:** the settings line, the flag row, the `sleep_ns` row and the lane line paragraph of `docs/wiki/Agent.md` are in this pull request (the agent commit).
- **Transport page:** one sentence on the slack and the measured sleep after the paragraph on the lane spin and sleep.
- **Testing page:** no change.
