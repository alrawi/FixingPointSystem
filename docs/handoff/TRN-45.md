# Handoff TRN-45 The lane timer slack of 1 ns becomes the default

| Field | Value |
|---|---|
| Issue | #845 |
| Branch | `wp/TRN-45` |
| Pull request | #859 |
| Status | ready for review |
| Progress | 100% (3 of 3 plan steps) |
| Current holder | claude worker, lease per the card on #845 |
| Last verified commit | 5d287b73 |

The pull request stays open and unmerged until the vetting agent has read the guest session.

## Goal

Deliverables 1 and 2 of TRN-45: `DatapathConfig::default` sets `lane_timer_slack_ns` to 1, and the agent's tests and settings line follow. 0 still means that no lane thread sets a slack.

## Plan

- [x] 1. Datapath commit: default, `tests/timer_slack.rs`, crate docs.
- [x] 2. Agent commit in coordinator style: flag help, settings line, tests.
- [x] 3. Wiki text drafts, log entry, checks, PR.

## Done and verified

- `cargo test -p fps-datapath --test timer_slack`: 5 passed. With `engine/fps-datapath/src/lib.rs` of main (caec9189) and the test file of this branch, 2 fail: `the_default_slack_is_1_ns` (left 0, right 1) and `with_the_default_the_lane_thread_reads_back_a_slack_of_1_ns` (left 70000, the slack of the starting thread, right 1). The retry of the thread listing (bug #851) is unchanged.
- `cargo test -p fps-datapath`: `--lib` and every test file without XDP pass (`threaded_rate` has only an ignored test). `dhcp_harness`, `dns_scenarios` and `router` cannot run here (XSK map creation: permission denied; `router` then hangs).
- `cargo test -p fps-agent`, one file at a time: `--lib` 204, `--bins` 4 and every test file pass except `afxdp_dhcp`, `afxdp_router` and `afxdp_veth`, which cannot create an XSK map here (permission denied).
- `cargo fmt --all -- --check`, `cargo clippy -p fps-datapath -p fps-agent --all-targets -- -D warnings`, `plan.py check`, `render --check`, `lint`: clean.
- `bench/qa06` needs no edit: the runner only lists the flag name (`qa06.py`), its test passes the value 1 (`test_qa06.py`), and neither reads the settings line or assumes a default of the slack.

## Remaining

- The guest session (deliverables 3 and 4), which the coordinator runs under the rule of the plan.
- The wiki text below, only after the vetting passes the session.

## Wiki text to apply after the session passes

`docs/wiki/Agent.md`, row `tests/stack_second.rs` (AGT-32): replace "(the slack of the thread that started the lane with no flag, the flag value with `--lane-timer-slack-ns`)" with "(1 ns with no flag, the flag value with `--lane-timer-slack-ns`, the slack of the thread that started the lane with 0)".

`docs/wiki/Agent.md`, the paragraph of the measurement flags: in the quoted settings line write `lane_timer_slack_ns 1`, and replace "its default 0 is the inherited slack" with "its default is 1 ns since TRN-45, and 0 keeps the inherited slack".

`docs/wiki/Agent.md`, the row of `--lane-timer-slack-ns N`, whole:

> | `--lane-timer-slack-ns N` | `DatapathConfig::lane_timer_slack_ns`, the timer slack that each lane thread sets for itself at its start (`PR_SET_TIMERSLACK`), in nanoseconds. 1 by default since TRN-45; 0 sets none and leaves the thread with the slack it inherits (50 µs by default on Linux), which is a diagnostic value | 1 | 0 to 10,000,000 |

`docs/wiki/Transport.md`, the figure row of the medians at 5,000 per second: replace "with the default (`spin_passes` 64, `idle_sleep` 30 µs, inherited timer slack)" with "with `spin_passes` 64, `idle_sleep` 30 µs and the inherited timer slack, the default until TRN-45".

`docs/wiki/Transport.md`, the lane thread paragraph: replace the text from "Each lane thread sets its timer slack to" up to and including "because a sleep of 30 µs with the default slack lasted about 86 µs on the guest." with:

> Each lane thread sets its timer slack to `DatapathConfig::lane_timer_slack_ns` when it starts (`PR_SET_TIMERSLACK` from the `sys` module of `fps-backend-afxdp`), 1 ns by default since TRN-45, because a sleep of 30 µs with the inherited slack of 50 µs lasted about 86 µs on the guest. With 0 it sets none and keeps the inherited slack.

and at the end of the same paragraph replace "TRN-44 brought it to main as a flag with default 0" with "TRN-44 brought it to main as a flag with default 0, TRN-45 made 1 ns the default".

After the round 4 step 4 paragraph of `docs/wiki/Transport.md`, add a paragraph with the figures of the TRN-45 session, written from `engine/fps-datapath/results/trn45/` once it exists, opening with: "TRN-45 made a slack of 1 ns the default, after a session on the 16 vCPU E810 guest under the rule of the plan."

## Next action

The coordinator runs the guest session.

## Blockers and open questions

none

## Host test

The session and its rule are the first acceptance item of TRN-45 in `plan/work-packages.yaml`. Arm A is main at the commit this branch is rebased on, arm B the head of this branch, both with no flag.

## Verify the current state

```bash
cargo test -p fps-datapath --test timer_slack   # 5 passed
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-22T03:22 | worker | claim | caec9189 | branch from main |
| 2026-12-22T03:35 | worker | deliverables 1 and 2, checks | 5d287b73 | |
| 2026-12-22T03:50 | worker | PR #859, CI green | 6f26518e | afxdp job included |
