# Handoff TRN-44 The lane timer slack of PR 812 lands on main as a measurement flag with default 0

| Field | Value |
|---|---|
| Issue | #836 |
| Branch | `wp/TRN-44` |
| Pull request | #842 |
| Status | ready for review |
| Progress | 100% (4 of 4 plan steps) |
| Current holder | claude worker, lease per the card on #836 |
| Last verified commit | c47ab21a |

## Goal

Bring the commits of closed PR #812 (`wp/TRN-41-s4`: f50f7d9b, c1bbf67c, 436e977f; merged into a recent main at f331ae73) onto main and set the default of `--lane-timer-slack-ns` / `DatapathConfig::lane_timer_slack_ns` to 0, which is the inherited slack: with no flag (or 0) no lane thread calls `PR_SET_TIMERSLACK` and the read back is the slack of the thread that started it. The flag, the read back of each lane thread's slack and the measured sleep stay as measurement instruments. No default of main changes.

## Plan

- [x] 1. Cherry-pick the three commits of #812 onto `origin/main` (cfaadc75), resolving conflicts.
- [x] 2. Datapath commit: `DatapathConfig::default` 0, `tests/timer_slack.rs`, the crate docs.
- [x] 3. Agent commit in coordinator style: the agent's tests and settings line, the Agent page, the Transport sentence.
- [x] 4. Checks, PR, CI, review.

## Done and verified

- `cargo test -p fps-datapath --test timer_slack`: 4 passed on this branch. The same test file at f331ae73: `the_default_slack_is_0_which_sets_none` fails (left 1, right 0) and the no-flag read back fails (`timer_slack_ns: 1`, left 1, right 70000, the lane read 1); at cfaadc75 (main before the package) it does not build (`DatapathConfig` has no field `lane_timer_slack_ns`, `LoopStats` no field `timer_slack_ns`).
- `cargo test -p fps-agent`: lib 199 passed, main 4, stack_second 5, datapath_run, datapath_transport, memory_guard, etc. pass. Failures only in `afxdp_dhcp`, `afxdp_router`, `afxdp_veth` (XDP permission, sandbox), which fail the same at cfaadc75. `session`, `run_control`, `standalone` and `tls` failed once on a first run under load and passed three times after, and pass at cfaadc75.
- `cargo test -p fps-datapath`: unit and in-memory suites pass; the veth/router/DHCP/DNS-on-veth tests fail in the sandbox (no XDP/netns permission; `router` hangs without it).
- `cargo clippy -p fps-datapath -p fps-agent --all-targets -- -D warnings` clean; `cargo fmt --all -- --check` clean; `plan.py check`, `render --check`, `lint` ok.

## Remaining

- Deliverable 5 (the guest session) and acceptance item 3 (its figures under `engine/fps-datapath/results/trn44/`) are the coordinator's, after the merge. The package closes only after that session.

## Host test (the guest session, the coordinator's)

Levels and run length proposed by the worker for the session of deliverable 5; the coordinator may adjust them before the session starts. Session B of 2026-12-19 (`bench/qa06/results/2026-12-19-fps-qa06-e810-16vcpu`) held 186,340 sessions a second with the AF_XDP backend on the 16 vCPU E810 guest.

| Level | Share of 186,340/s | Sessions a second |
|---|---|---|
| low | none (fixed) | 5,000 |
| middle 1 | 10% | 18,600 |
| middle 2 | 25% | 46,600 |
| middle 3 | about a third | 62,100 |
| middle 4 | 50% | 93,200 |
| middle 5 | 75% | 139,800 |

- Run length: 60 s of steady phase at every level.
- Arms (vetting of 2026-12-20, S1 to S5): M is the parent on main of the commit that merges #842 (cfaadc75 only if main has not moved), no flag. P (no flag) and S (`--lane-timer-slack-ns 1`) are one binary built at that merge commit. The sha256 of both binaries is recorded.
- Order: levels interleaved by round as in TRN-42. Round 1 P, S; round 2 S, P, M (M once per level, directly after P in round 2); round 3 P, S. One discarded run of 60 s at 93,200 with P first; steal.sh running; binaries built before the session, no build during it.
- Window: seconds 15 to 58 of the jsonl with the TRN-41 `analyze.py`, as TRN-42.
- Count: 6 levels x (1 M + 3 P + 3 S) = 42 runs of 60 s plus the discarded run, about 75 minutes with the pauses. 62,100 (a third of 186,340) is added because the client p99 rise of TRN-41 and TRN-42 sat at 21 to 32% of the held level of that shape.
- The completed rate is read from the server count (decision of 2026-12-19T1000). Runs with the flag are diagnostic (AGT-32), no cell of QA-06.

## Decisions taken in this package

- Conflicts of the cherry-pick: `docs/handoff/TRN-41.md` conflicted in two commits (main has a later version); kept main's, since a TRN-41 handoff is outside this package's paths. `docs/wiki/log/2026-12-13T2350-ingest-trn-41-step-4-lane-timer-slack.md` (added by f50f7d9b) is dropped: it describes the default of 1, and this package's log entry replaces it.
- The test sets the slack of the starting thread with `libc::prctl` in the test (`libc` is already a dev-dependency), not through the crate under test, and also cross-checks `/proc/<tid>/timerslack_ns` where readable.

## Pitfalls

- The workspace test of `fps-agent` has AF_XDP integration tests (`afxdp_dhcp`, `afxdp_router`, `afxdp_veth`) that fail in this sandbox at main too (no XDP permission).

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-20 | worker | claim and cherry-pick | 82376109 | branch from cfaadc75 |
