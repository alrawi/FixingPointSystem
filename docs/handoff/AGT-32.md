# Handoff AGT-32 The agent shows which thread falls behind and takes the lane and stack settings as flags

| Field | Value |
|---|---|
| Issue | #786 |
| Branch | `wp/AGT-32` |
| Pull request | #788 |
| Status | ready for review |
| Progress | 100% (5 of 5 plan steps) |
| Current holder | claude-a32c01, lease until 2026-11-30T16:57:45Z |
| Last verified commit | see the session log |

Status takes one of five values, which are in progress, paused, blocked, ready for review, and done.

## Goal

Add the figures that name the thread that falls behind in a forced AF_XDP run (a stack second line for every second, passes, thread times of the hub and the workers, hub counters with lag and busy time) and the flags for the lane and stack settings, with today's values as defaults. No default and no behavior changes. The guest run that reads the figures is the coordinator's host test.

## Plan

- [x] 1. Stack second line every second, with passes.
- [x] 2. Thread times of the hub and the workers from /proc/self/task.
- [x] 3. Hub counters, lag, and busy time in transport.rs.
- [x] 4. Flags and the settings line, with the equality test.
- [x] 5. Handoff (Host test, Shared page notes), Agent page, log entry, checks, PR, CI.

## Done and verified

Deliverables, one by one (all in `engine/fps-agent/`):

1. **Every second.** `run.rs`: `next_stack_after(due, now)` advances the schedule by one second from its own value (a schedule more than a second behind restarts from `now`). The line is written from the main loop on every pass, not only on the snapshot tick, so the snapshot interval no longer matters. `run::tests::the_stack_second_schedule_advances_by_one_second_from_its_own_value`. `passes` is added next to `busy_passes`.
2. **Thread times.** `threads.rs` reads `/proc/self/task/*/comm` and `schedstat` on the main thread once a second and sums `cpu_ns`, `runq_wait_ns`, `slices` and the thread count for the hub (`fps-dp-hub`), the server workers and the client workers (`fps-worker-<id>`, `fps-udp-<id>`, side = lowest bit of the id). Fields `hub_`, `sworker_`, `cworker_` + `threads`, `cpu_ns`, `runq_wait_ns`, `slices`. No task runs on a worker runtime, and `engine/fps-runtime/` is unchanged. Tests: names, sums from a fake task directory, a missing directory, and a real named thread of the test process.
3. **Hub figures.** `transport.rs`: `HubStats` (relaxed atomics, TCP ports only) and `DatapathTransport::take_hub_figures()`. Fields `hub_routed`, `hub_reset_queue_full`, `hub_reset_no_call` (totals), `hub_queue_depth_max`, `hub_lag_max_us` (maxima of the second, taken and restarted by each read), `hub_busy_ns` (`RuntimeMetrics::worker_total_busy_duration`, stable API). The lag is a task on the hub runtime that sleeps 1 ms in a loop. Tests (the acceptance's): the 1,025th session for a call that takes none is counted as reset for a full queue with a deepest queue of 1,024 (`the_1025th_session_...`); a session that no call takes is counted after the grace and not before; a task that blocks the hub thread for 50 ms gives a lag of at least 40 ms in that second and a quiet next second.
4. **Flags.** `backend::Tuning` (`lane_spin_passes`, `lane_idle_sleep_us`, `tcp_backlog`, `tcp_rto_ms`, `lanes`), defaults read from `DatapathConfig::default()` and `OwnConfig::default()`. `main.rs` parses `--lane-spin-passes`, `--lane-idle-sleep-us`, `--tcp-backlog`, `--tcp-rto-ms`, `--lanes` for `fps-agent run` (ranges checked, see Agent page). The run logs `fps-agent: stack settings lane_spin_passes 256 lane_idle_sleep_us 30 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0` before the backend starts (AF_XDP runs only). A flag on a run that uses the kernel backend ends the run with exit code 2. `connect` takes none. Agent page: new section "Measurement figures and settings (AGT-32)" and a Tests row.
5. **bench/qa06.** Not edited (outside AGT). The exact change is in "Shared page notes" below.
6. **Tests without root for each figure and each flag.** See the table below.

| Test | Shows |
|---|---|
| `tests/stack_second.rs::a_run_of_n_seconds_prints_n_stack_second_lines_and_each_carries_the_new_fields` | The whole loop of `fps-agent run` on in memory queues (`run::run_with_backend` with `start_on_queues_tuned`): a 3 s run prints 3 lines for the seconds 0 to 2 a second apart (lines after second 3, from clients that still finish, are allowed and counted apart), each with every old and new field, no key twice, `hub_routed` above 0, thread counts of the three groups |
| `tests/stack_second.rs::the_log_names_the_settings_in_force_at_the_start` | The settings line before the first stack line, default and with two flags (`diagnostic 1`) |
| `tests/stack_second.rs::a_flag_on_the_kernel_backend_is_refused` | The refusal |
| `backend::tests::without_a_flag_the_settings_equal_those_of_main` | With `Tuning::default()` the `DatapathConfig` (Debug) and the `OwnConfig` (`PartialEq`) equal a copy of main's literal, for a static and a leasing plan, the literal values 256, 30 us, 4096, 200,000 us, the lane limit and the lane count of `start_on_queues` |
| `backend::tests::each_flag_changes_its_one_field` | Each of the four settings changes exactly its field and leaves the rest equal; `rto` leaves `min_rto_us` at 200,000 |
| `backend::tests::the_lanes_flag_limits_the_lanes_of_a_datapath_on_queues` | 4 queue pairs, 4 workers: `lanes` 0 gives 4, 2 gives 2, 1 gives 1, 9 gives 4 |
| `main.rs` tests | Flag parsing, one field each, ranges, missing value |
| `transport::tests::*` | The hub counters and the lag (see 3) |
| `threads::tests::*` | The thread times (see 2) |
| `tests/host/test_first_mover.py` | The reader below (`python3 -I -m pytest`; CI does not run it) |

Commands and results (sandbox, 2 shared CPUs, `CARGO_BUILD_JOBS=1`):

- `cargo fmt -p fps-agent -- --check`: clean.
- `cargo clippy -p fps-agent --all-targets -- -D warnings`: clean.
- `python3 tools/plan/plan.py check`, `render --check`, `lint`: exit 0.
- `python3 -m pytest bench/qa06 -q`: 88 passed, 1 skipped (nothing in bench/ edited; `qa06_parse.py` reads the new lines, checked with a sample: `stack_seconds` counts them, `stack_last` holds every new field, the settings line is ignored).
- `cargo test -p fps-agent --no-fail-fast`: 25 test binaries, all ok (189 unit tests, 3 in `stack_second`, 4 in the bin). Root tests skip without root.

## Remaining

None. The coordinator ran the Host test on 2026-11-30 (results in `engine/fps-agent/results/agt-32-guest-2026-11-30/`), and the vetting agent accepted the package the same day (`docs/wiki/log/2026-11-30T1800-decision-agt-32-accepted-stack-locks-spin-diagnostic.md`).

## Next action

Merge PR #788. The next steps belong to TRN-41: a diagnostic run with `--agent-flag lane-spin-passes=32`, then the session addresses without the stack lock, then lock wait and hold by caller, lane and second.

## Blockers and open questions

none

## Decisions taken in this package

- **`--tcp-rto-ms` sets `OwnConfig::rto_us` only**, the timeout before the first round trip sample (SYN and SYN-ACK), and not `min_rto_us`. TRN-41 section 5 names `rto_us` and `min_rto_us` together for the flag, and the acceptance says that each flag changes its one field. The lever that TRN plans (a SYN timeout of 1 s, keeping 200 ms for data) is `rto_us` alone. If the vetting agent wants `min_rto_us` too, it is a sixth flag.
- **Flags are `run` only**, because `bench/qa06` runs `fps-agent run` and the controller path has no operator.
- **A flag on the kernel backend is an error** (exit 2), so a diagnostic cell cannot be a silent kernel cell.
- **`--lane-spin-passes 0`, `--lane-idle-sleep-us 0` are allowed**; `--tcp-backlog 0` and `--tcp-rto-ms 0` are not (they refuse every SYN or retransmit at once).
- **The hub counters are TCP only.** UDP ports pass no stats. `hub_reset_no_call` also counts a session that the port could not park (park of 256 full), because that session was reset for the same reason, at once and not after the grace.
- **Lines continue after the load** until the run is done, as before. The first line is at the start of the run, so a load of N seconds has the lines of the seconds 0 to N-1.
- **The lag task costs the hub about 1,000 wake ups a second** (a few microseconds each). It is the instrument asked for by TRN-41 section 5 A.4, and it is on by default. The hub has 2.7% of the process (perf split of 2026-11-30), so the cost is below the noise, but a run with the figures is not byte identical to one without.

## Pitfalls

- Linux keeps 15 characters of a thread name: `fps-worker-` leaves 4 digits, so the side of a worker of a plan worker numbered 39 or more can be wrong in `sworker_` and `cworker_`. The guest has 8 workers. Noted on the Agent page.
- `worker_total_busy_duration` updates when the runtime thread parks, so a hub that never parks shows no growth; the lag task makes it park every millisecond, so it does not stay flat.
- `tests/first_party.rs` (smtp/imap/pop3 and ssh over loopback) failed once in a full `cargo test -p fps-agent` run while other workers built on the same two CPUs (20 of 81 client sessions failed), and passed alone and in the next run. It does not touch this package's code (kernel backend).

## Verify the current state

```bash
cargo test -p fps-agent
cargo test -p fps-agent --test stack_second
python3 -I -m pytest engine/fps-agent/tests/host/test_first_mover.py
```

## Host test

Where: the guest fps-qa06, as root (`bench/qa06/run.sh` calls `sudo -n` itself). It moves `eth1` and `eth2` into namespaces and back, as QA-06 does, and changes nothing else. Do it in a checkout of `wp/AGT-32` at the head of the pull request. The coordinator does not apply any bench change for these steps: no flag is used.

A run at 90,000 for 120 s is not deterministic. About 2 of 5 runs of 120 s or more fell into the overload event at f52d1fe2 and main 3f47464a (that main build has no stack second lines, so the 7.7M failed sessions of 2026-11-30 are such an event). A run that falls is a result: return it whole. The figures of this package are for exactly that run.

`--max-extensions 0` keeps qa06 from stepping a passing single level up by 10% (it would run 110,000 after a pass at 100,000). The dry run of the commands below (`--dry-run --no-net`) shows 3 runs of about 131 s for step 2 and one of about 71 s for step 3.

1. Build, any user, timeout 1800 s:

```
cargo build --release -p fps-agent
```

2. Acceptance item 4a: 120 s at 90,000, forced AF_XDP, no flag, three repeats like the runs of 2026-11-29 (about 7 minutes, timeout 900 s):

```
bench/qa06/run.sh /tmp/agt32-120 --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 3 --max-extensions 0
```

3. Acceptance item 4b: 60 s at 100,000, no flag (about 3 minutes, timeout 600 s):

```
bench/qa06/run.sh /tmp/agt32-100k --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0
```

4. Read the figures (any user, no root). The agent logs are `<dir>/af_xdp/session_rate-<level>.both.log` and `...r2.both.log`, `...r3.both.log` for the repeats. For each run that ends with a rise of `server_accept_queued`, and for step 3 whatever its verdict:

```
python3 -I engine/fps-agent/tests/host/first_mover.py /tmp/agt32-100k/af_xdp/session_rate-100000.both.log
python3 -I engine/fps-agent/tests/host/first_mover.py /tmp/agt32-120/af_xdp/session_rate-90000.both.log /tmp/agt32-120/af_xdp/session_rate-90000.r2.both.log /tmp/agt32-120/af_xdp/session_rate-90000.r3.both.log
```

   It prints, for the first second with `server_accept_queued` of 1,000 or more, which of these passed its threshold first in the 8 seconds before: the hub lag (20 ms), the hub run queue wait (100 ms a second), the run queue wait of the server or client workers (100 ms a second per thread), the run queue wait of the lanes, a slow lane pass, a hub reset, with the table of the seconds around it. A run that never raises the queue prints that, and the passing runs then show no first mover: for them compare the table by eye (lines `hub_lag_max_us`, `hub_queue_depth_max`).

5. Control, only if step 2 differs from the runs of 2026-11-29 at f52d1fe2 (`engine/fps-datapath/results/trn41/guest-2026-11-29b/trn41-120/`) by more than 2% in a repeat that did not fall, or falls: the same step 2 with the agent of main at the base of this branch, to separate this package from main (timeout 1800 s to build, 900 s to run):

```
git worktree add /tmp/agt32-main 48e26a71
cargo build --release -p fps-agent --manifest-path /tmp/agt32-main/Cargo.toml --target-dir /tmp/agt32-main/target
bench/qa06/run.sh /tmp/agt32-120-main --agent /tmp/agt32-main/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 3 --max-extensions 0
```

Return, as `tar czf` of each directory (`/tmp/agt32-120`, `/tmp/agt32-100k`, and `/tmp/agt32-120-main` if it ran): the logs, the plans, the `*.jsonl.gz` snapshot files and the `fps-bench/v1` documents. Plus the output of the `first_mover.py` commands of step 4 as text.

What the coordinator compares (acceptance item 4):

- **Lane CPU**: the sum over the lanes of the increase of `lane_cpu_ns` between the first and the last `stack second` line of the steady phase, per run, against the same figure of the three runs of 2026-11-29 at f52d1fe2 (their stack lines are 65% complete, so use the first and the last line that exist). Within 2%.
- **Completed rate**: `completed` of the `summary.md` of each repeat, against the same runs. Within 2%.
- **Pass**: the verdict `pass`, `refused` 0 in the guard line, `handoff_dropped` 0, no signal exit. A run with the overload event is not a failure of this package: it is the data.
- **Step 3 returns to the vetting agent with the figure that moves first**: the line of `first_mover.py` that is earliest (hub lag, hub run queue wait, worker run queue wait, or a lane counter), with its second and its value. The stack lines now exist for every second (N lines for N seconds, which is acceptance item 1 on the guest).

## Shared page notes

### bench/qa06 (the coordinator's part, to apply in this pull request; `bench/` is outside AGT)

Goal: pass flags to the agent for a diagnostic level, and never compare or publish such a cell.

1. `bench/qa06/qa06.py`, `parse_args`: add

```python
AGENT_FLAGS = ("lane-spin-passes", "lane-idle-sleep-us", "tcp-backlog", "tcp-rto-ms", "lanes")
p.add_argument(
    "--agent-flag", action="append", default=[], metavar="NAME=VALUE",
    help="diagnostic (AGT-32): pass --NAME VALUE to every AF_XDP agent process. NAME is one of "
    + ", ".join(AGENT_FLAGS) + ". A run with it is marked diagnostic and is never compared or published",
)
```

   After `parse_args`, build `args.agent_flags: dict[str, str]` from the list: each item must match `(?P<name>[a-z-]+)=(?P<value>\d+)`, the name must be in `AGENT_FLAGS`, a name must not repeat (`p.error` otherwise), and when any flag is given `backends_of(args)` must be `["af_xdp"]` only, because the agent refuses these flags on the kernel backend (exit code 2): `p.error("--agent-flag needs --backends af_xdp")`. No flag leaves `args.agent_flags == {}`.

2. `agent_argv(agent, plan, modules, side, linger, memory_limit=None, agent_flags=None)`: after the `--memory-limit` part append `["--" + name, value]` for each item of `agent_flags` in the given order. Both callers (the run at line ~577 and the dry run at line ~923) pass `args.agent_flags if backend == "af_xdp" else None`. The flags go to every agent process of the level (both sides).

3. Marking: in the `options` of the result document (the dict next to `"memory_limit"`) add `"agent_flags": args.agent_flags`, and add `"diagnostic": bool(args.agent_flags)` at the top level of the extra dict (next to `"smoke"`). Optionally cross-check from the agent log: the line `fps-agent: stack settings ... diagnostic 1` (written by the agent at the start of every AF_XDP run) marks a level diagnostic even for an agent that someone started by hand.

4. `bench/qa06/qa06_report.py`: a document with `diagnostic` true has no compared level, no sustained level, no ratio and no verdict (the same shape as "the top of its ladder": "no ratio and no verdict"). `summary()` lists it under its own key `diagnostic` with the flags; `render_markdown` starts it with `DIAGNOSTIC RUN, NOT A RESULT: agent flags lane-spin-passes=32` (the same position as the smoke line `NOT A RESULT: smoke run`). `--refine OUTDIR` refuses an OUTDIR whose `agent_flags` differ from the new run's (`p.error`), so a diagnostic ladder never refines a published one.

5. `bench/qa06/publish.py`: refuse a document with `diagnostic` true (exit 2, "a diagnostic run is never published"), and `join_documents` must not join a diagnostic document with a normal one.

6. Tests in `bench/qa06/test_qa06.py`:
   - `parse_args` accepts `--agent-flag lane-spin-passes=32 --agent-flag tcp-rto-ms=1000 --backends af_xdp` and gives `{"lane-spin-passes": "32", "tcp-rto-ms": "1000"}`; it exits with an error for an unknown name, a value that is not digits, a repeated name, and for `--backends kernel,af_xdp` or the default backends together with a flag.
   - `agent_argv(...)` without flags equals today's list (`["agent", "run", "--plan", ..., "--linger", "2"]`); with `{"lane-spin-passes": "32"}` it ends with `["--lane-spin-passes", "32"]`; a dry run prints the flag for the af_xdp line only.
   - A runner test with a fake agent script (like `test_runner_passes_the_limit_to_the_agent_and_records_the_guard`) that writes its `sys.argv` to the log: the fake agent saw `--lane-spin-passes 32` on both sides, `af_xdp.json` holds `options.agent_flags` and `diagnostic` true, and a run without the flag holds `diagnostic` false and a fake agent that saw no such argument.
   - A report test: a diagnostic document gives no compared level and no ratio in `summary()`, and the markdown starts with `DIAGNOSTIC RUN`.
   - A publish test: `publish.py` exits 2 on a diagnostic document.

`bench/qa06/qa06_parse.py` needs no change: it ignores the settings line, and the stack second lines stay `k v` pairs.

### Testing page

Add `engine/fps-agent/tests/stack_second.rs` (the loop of `fps-agent run` on in memory queues, no root, runs in the `rust` job) and `engine/fps-agent/tests/host/test_first_mover.py` (`python3 -I -m pytest`, not run by CI) to the agent tests.

### Module-Development "Watch out for"

Nothing. No module interface changes.

## Not verified

- The guest run (acceptance item 4): run by the coordinator on 2026-11-30. Three runs of 120 s at 90,000 passed, with lane CPU within 0.5% of f52d1fe2. The run of 60 s at 100,000 fell in second 41, and the new figures show the hub and the server workers blocked, not starved.
- Real AF_XDP: the tests use in memory queues. The thread times, `schedstat`, and the hub figures were read in the sandbox only; the sandbox has `/proc/thread-self/schedstat`.
- That the lag task and the per second read of `/proc/self/task` leave the lane CPU and the completed rate within 2%: that is acceptance item 4 on the guest.
- The side of a worker of a plan worker numbered 39 or more (see Pitfalls).
- `first_mover.py` was tested on synthetic lines and on lines of the format of the agent, not on a guest log.
- CI: all workflows of head 201bde1c green. `eng-capture` failed once in `fps-runtime/tests/capture.rs::a_capture_started_mid_run_holds_the_sampled_client_sessions` (tshark flags random payload bytes as a malformed IRC packet; `engine/fps-runtime/` is not in this branch) and passed on rerun of the failed job.

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-11-30T15:28Z | claude-a32c01 | claim | 00c4a6c4 | claimed #786 |
| 2026-11-30T16:25Z | claude-a32c01 | checkpoint | 201bde1c | PR #788 opened, all checks green after one rerun of `eng-capture` |
| 2026-11-30T16:30Z | claude-a32c01 | review | see PR | ready for review |
| 2026-11-30T16:45Z | coordinator | checkpoint | ec176a58 | bench/qa06 `--agent-flag`, Testing and bench README notes |
| 2026-11-30T16:55Z | coordinator | host test | 1b7d4754 | guest results committed |
| 2026-11-30T17:10Z | coordinator | accepted | see PR | vetting agent accepted AGT-32 |
