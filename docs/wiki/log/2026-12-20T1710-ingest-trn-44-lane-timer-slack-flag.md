## [2026-12-20] ingest | TRN-44: the lane timer slack of #812 on main as a measurement flag, default 0

The commits of #812 (f50f7d9b, c1bbf67c, 436e977f) are on main with `DatapathConfig::lane_timer_slack_ns` and `fps-agent run --lane-timer-slack-ns` defaulting to 0: no lane thread calls `PR_SET_TIMERSLACK` and each reads back the slack of the thread that started it. The flag (1 ns), the read back on the settings line, the stack lock lane lines and the lane summary, and the measured sleep are the instruments of the next reading (slack 0 against 1 at 16 vCPUs on the E810 ports). No default of main changes: `spin_passes` 64, `idle_sleep` 30 µs, the inherited slack. `tests/timer_slack.rs` runs without root and fails at f331ae73 (the lane reads 1) and does not build at cfaadc75. The guest session of the package (levels in `docs/handoff/TRN-44.md`) is the coordinator's and comes after the merge.

### Shared page notes

none
