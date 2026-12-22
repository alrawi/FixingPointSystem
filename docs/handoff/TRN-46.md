# Handoff TRN-46 The thread of a lane hands its accepted sessions to the listen call, and a full call queue holds a session back in place of the reset

| Field | Value |
|---|---|
| Issue | #847 |
| Branch | `wp/TRN-46` |
| Pull request | #848 |
| Status | ready for review |
| Progress | 100% (6 of 6 plan steps) |
| Current holder | claude-t46a1f, lease per the card on #847 |
| Last verified commit | the head of this branch before the handoff commit (085f0b1c) |

## Goal

Bug #840: take the single hub thread out of the accept path. The thread of each lane hands every session that finished its handshake to the queue of the listen call that holds its host, and a session whose call queue is full stays in the accept queue of its lane in place of the reset. Contract: the TRN-46 entry of `plan/work-packages.yaml`, `docs/handoff/bug-840.md`, log `2026-12-20T2100`. Deliverables 1 to 4 and the code and document parts of 5 are in this PR; the guest session, the parse of the new fields in `bench/qa06`, the raw files of the host test of 2026-12-20 and the results are the coordinator's.

## Plan

- [x] 1. fps-tcp-own: the sink and its pass (`sink.rs`, `host.rs`, `lib.rs`).
- [x] 2. fps-datapath: `Datapath::listen_sink`, tests (b), (c), (d) and two more.
- [x] 3. fps-agent, coordinator style commit: `DatapathTransport` listens through the sink, the figures, tests (a), (e).
- [x] 4. Module text of transport.rs; the page text drafted below.
- [x] 5. Checks.
- [x] 6. PR and CI (all checks of #848 green).

## What changed

Two commits and a fmt commit, as TRN-44 split.

1. `[TRN-46] The lane thread offers accepted sessions to a sink (Datapath::listen_sink)` (fps-tcp-own, fps-datapath).
   - `fps-tcp-own/src/sink.rs`: `AcceptSink::reserve(local, peer) -> Reserve::{Room(permit), Full, Refuse}` and `AcceptPermit::send(session, peer)`.
   - `OwnStack::listen_sink(port, sink)`; `Host::take_offers`. In `Pumper::run`, after `gather` and in the same `LockCaller::Pass` hold, the server host offers the connections of its sink listeners. `reserve` runs under the lock; the pass takes the connection off the queue (`O_BACKLOG` cleared, `pending` decremented), lets go of the lock, builds the session and delivers (before it sends the frames). A pass that handed over or reset something counts as moved; a pass that only finds `Full` is `untimed` and moves nothing, so the lane spins up to `spin_passes` and then sleeps as an idle lane does.
   - Connections without room are held in the listener (`held`: per local host, FIFO). A new arrival of a host that holds some goes behind them; each pass asks once per held host with its oldest connection (one `addrs` read and one `reserve`), so a stuck host costs O(hosts held) a pass and no scan of the queue. They stay in `accept_queued` and `backlog_pending` (`HostSizes`), keep `O_BACKLOG`, so `unlisten` (TRN-33) resets them with the queue.
   - `Datapath::listen_sink` returns a `SinkListener`; its drop unlistens on every lane. `Datapath::listen` and `Listener::accept` are untouched.
   - `HostCounters::accept_handed` and `accept_full`.
2. `[TRN-46] DatapathTransport listens through the sink: no TCP session passes through the hub` (fps-agent).
   - `transport.rs`: `Port::reserve` (under the stack lock: one hash lookup in `PortState::by_host` and `try_reserve_owned` on the call's channel; `Slot::{Call, Park, Full, Refuse}`), `Port::deliver` (after the lock). `TcpSink`/`TcpPermit` implement the datapath traits. `serve_tcp` no longer accepts: it holds the `SinkListener` and the grace timers (`Port::parked` wakes it when a lane parked a session). The module text no longer says that the kernel resets at a full accept queue and describes the lane hand-over.
   - `run.rs`: `accept_handed accept_full` appended at the end of the `stack second` line (after `rss_kib`) and of each `stack lock lane` line (after `lk_pass_hold_b15`).
3. `[TRN-46] fmt`.

## Done and verified

Environment: this sandbox, no root, no XDP. `CARGO_TARGET_DIR=/home/claude/wt-TRN-46/target CARGO_BUILD_JOBS=2`.

- `cargo test -p fps-tcp-own`: all pass (258 lib tests, among them the new `a_pass_offers_accepted_connections_to_the_sink_and_keeps_the_rest`, and the integration tests).
- `cargo test -p fps-datapath`: lib 24 passed; every integration test file passes (`listener` 8, `memory`, `handoff`, `handoff_bulk`, `dhcp_memory`, `lock_figures`, `next_hop`, `spin_default`, `threaded_rate`, `timer_slack`, `udp_memory`) except the ones that need root and are environmental: `dhcp_harness`, `dns_scenarios` (XSK map: `PermissionDenied`, netns reference invalid) and `router` (needs XDP, hangs: killed by `timeout 300`).
- `cargo test -p fps-agent`: lib 203 passed; every integration test file passes (`datapath_transport` 12, `stack_second` 6, `datapath_run`, `memory_guard`, `memory_overload`, `session`, `run_control`, `standalone`, `tls`, `mtls`, ...) except `afxdp_dhcp`, `afxdp_router`, `afxdp_veth` (XSK map `PermissionDenied`, environmental, as in the TRN-44 handoff).
- `cargo clippy -p fps-tcp-own -p fps-datapath -p fps-agent --all-targets -- -D warnings`: clean. `cargo fmt --all -- --check`: clean after the fmt commit. `plan.py check`, `render --check`, `lint`: ok.
- The tests of bug #688 (`a_session_that_arrives_before_its_call_goes_to_the_call_that_comes_next`, `a_hundred_flows_that_dial_before_their_call_all_complete`, the park unit tests) and of TRN-33 (`a_port_is_free_again_when_its_listener_is_dropped`, `a_second_listener_fails_and_leaves_the_first_one_its_port`) pass unchanged. `the_1025th_session_for_a_call_that_takes_none_is_reset_for_a_full_queue` is replaced by test (a). The settings test of AGT-32 (`backend.rs`, no flag equals main) passes; no flag default changed.

### Tests (a) to (e) at the commit before (72fcfbe1, `origin/main`)

| Test | At 72fcfbe1 |
|---|---|
| (a) `transport::tests::the_1025th_session_for_a_call_that_takes_none_is_not_reset_and_arrives_after_room` | Does not build: it uses `Port::reserve`, `Port::deliver` and `Slot`, which are absent there (`git show 72fcfbe1:engine/fps-agent/src/transport.rs` has none; the test it replaces asserted the reset, `Err(1025)` and `reset_queue_full` 1). Not run at the parent: the test sits inside `transport.rs`, so I could not graft it onto the old file |
| (b) `listener::sessions_on_two_lanes_reach_the_sink_on_the_thread_of_their_lane` | Does not build: `error[E0432]: unresolved imports fps_datapath::AcceptPermit, AcceptSink, Reserve` (run: `cargo test -p fps-datapath --test listener --no-run` with the three `src` trees of the parent) |
| (c) `listener::a_host_without_room_does_not_hold_back_another_host_of_its_lane` | Same build error (same file) |
| (d) `listener::a_lane_that_holds_sessions_is_idle_and_hands_over_when_room_appears` | Same build error (same file) |
| (e) `datapath_transport::a_call_that_stalls_for_200_ms_under_a_full_queue_loses_no_session` | Builds with the two `accept_full`/`accept_handed` assertions removed (the fields do not exist there) and fails: `accept took longer than 5 seconds` (`within("accept", ...)`): the connects complete, the sessions past the 1,024th are never delivered because the hub reset them. I did not count the resets at the parent |

Method: `git checkout 72fcfbe1 -- engine/{fps-agent,fps-datapath,fps-tcp-own}/src` in the worktree with the new tests in place, build and run, then `git checkout HEAD --` of the same paths (the tree is back at 085f0b1c).

## Design notes (as the vetting asked)

- Hand-over on the lane's own thread in its pass, no second thread (`Pumper::run`; `listen_sink` needs no Tokio runtime; test (b) checks the thread name `fps-dp<n>` and that `Handle::try_current()` fails there, and that the `accept` lock caller counts 0 calls after the listen).
- Delivery outside the stack lock: `reserve` under the lock, `send` after it. What the lane does under the lock is `addrs` read, the port's mutex for a hash lookup, `try_reserve_owned`. No session is dropped while the port mutex is held (a session's drop takes a stack lock, and a lane holds a stack lock while it takes the port mutex; `Port::clear` and the park take care of it).
- A sink without room for one host holds back no other host (test (c): 1,100 sessions to the slow host, 200 to the fast one on the same lane; the fast one's 200 are delivered while the slow one holds 1,024 and 76 wait, and the 76 follow in order when room appears).
- A lane that holds only not-taken connections is idle: test (d) reads `busy_passes` unchanged over 200 ms with 3 held sessions and the sleeps rising; the next session arrives in less than 10 ms after room (best of three, each must arrive in 5 s; a loaded machine can delay one thread by 10 ms).
- #688 park and grace, TRN-33 listener drop: kept, tested.

## Figures

`accept_handed` (sessions that the lanes handed to a call) and `accept_full` appended at the end of the `stack second` line and of each `stack lock lane` line. `accept_full` counts each connection once, when it first waits in the accept queue because its call had no room (or because an earlier one of its host waits), not each offer: a lane polls a held host every pass, so counting offers would measure the idle sleep. If the coordinator wants offers, it is one counter at `Host::offer`. `hub_routed` counts at the send, `hub_queue_depth_max` at the reservation (it includes reserved room), `hub_reset_queue_full` is 0 for TCP (the code path that incremented it is the generic `Port::route`, now used by UDP only, whose port keeps no figures). `lk_accept_*` now count the listen calls only for a TCP port. `server_accept_queued` and `server_backlog_pending` include the held sessions.

## Remaining

- PR, CI.
- The coordinator's: (the parse and the hold-table column in `bench/qa06` are in the revision below); the raw files of the host test of 2026-12-20 under `engine/fps-datapath/results/trn46/guest-2026-12-20-lanes8/`; the guest session; the Agent/Transport pages after the vetting.

## Host test

None added by this package (the session runs `bench/qa06` as the plan rule says; nothing new needs a script under `tests/host/`).

## Not verified

- Any performance figure. The change adds work to the lane's pass (the reservation under the stack lock, the cross-thread wake of the worker) and removes the hub thread's; the net effect at 16 lanes is what the session reads. The latency bars at 5,000 and the middle levels are the ones to watch: the wake of the call's task now happens on the lane thread.
- Everything that needs XDP or namespaces (`afxdp_*`, `router`, `dhcp_harness`, `dns_scenarios`): environmental failures here, run in CI/guest.
- A `Slot::Park` that races a subscribe is handled (delivered to the call that subscribed in between, parked if its queue is full) but the race window is microseconds and is unit tested only through the sequence reserve, subscribe, deliver.
- Whether a held session with a client that sends data accumulates correctly in the stack's receive buffer for the whole hold (same code as a queued connection before this change; not tested for a long hold).

## Pitfalls

- A tuple `(state.sub_of(host), item.take())` takes the item even when the host has no call: the park unit test found it. 
- The lane holds a stack lock while it asks the port, so nothing may hold the port mutex and wait for a stack lock (dropping a `StreamSession` does). `Port::clear` takes its sessions out and drops them after the lock.
- The `target` directory of a full `cargo test -p fps-agent` run is 14 GB here with the disk at 19 GB: I deleted `target/debug/incremental` and the finished test binaries of fps-datapath twice. Run the agent tests one file at a time.

## Page text (to apply when the vetting passes the session; not on the pages)

**Agent page, the paragraph "The datapath serves a port once for all server hosts of all lanes" (Workers on the datapath).** Replace its last sentences about the hub with:

> The datapath serves a port once for all server hosts of all lanes, while the agent starts one server worker per plan worker and mix entry on the same port. The transport therefore listens to a TCP port through `Datapath::listen_sink` (TRN-46): the thread of each lane, in its pass, offers every session that finished its handshake to the port, which reserves room in the queue of the call that holds the session's host (1,024 sessions) and, after the lane let go of its stack lock, sends the session into it. No TCP session passes through the hub. A call whose queue is full has no room for its own hosts only: the session stays in the accept queue of its lane and counts in the backlog (4,096 per lane), and the lane offers it again each pass, so an overload is absorbed by the backlog and the SYN retransmission of the client as with a kernel that has `tcp_abort_on_overflow` 0, and the agent resets no session for a full call queue. The hub runtime on its own thread keeps the datapath listeners for the run, the timers of the grace of parked sessions, and the UDP routing.

**Agent page, the bullet "A port that a worker asked for by number stays open until the run ends".** Replace "The hub keeps the TCP session for `PENDING_GRACE` (2 s, bug #688) and gives it to the next call that holds its host" with "The lane parks the TCP session in the port for `PENDING_GRACE` (2 s, bug #688) and the port gives it to the next call that holds its host"; "after the grace it resets the session" stays (the hub's timer resets it).

**Agent page, field table.** Replace the rows:

| `hub_routed` | TCP sessions that a lane handed to the queue of a `listen` call, a total |
| `hub_reset_queue_full` | TCP sessions reset because the queue of their call was full. A full queue holds the session in the accept queue of its lane since TRN-46, so it reads 0 for TCP |

and add after `rss_kib`:

| `accept_handed` | Sessions that the lane threads handed to the queue of a call, a total (the sum over the lanes; the `stack lock lane` line has the lane's own) |
| `accept_full` | Sessions that waited in the accept queue of their lane because the queue of their call was full (or an earlier session of their host waited), each counted once, a total |

In the `lk_<kind>_*` row, `accept` is "a task that waits in `accept` of a stack (the hub before TRN-46; since then only the calls of `Datapath::listen`)". Add to the sentence on the `stack lock lane` line that it ends with `accept_handed` and `accept_full`, and to the row of `tests/stack_second.rs` the test `the_lines_end_with_the_sessions_handed_over_and_the_offers_at_a_full_queue` and, for `transport.rs`, "the 1,025th session of a call that takes none is not reset and arrives after the call took one, in order".

**Transport page, the row "What an open loop above the held level does".** Append: "Since TRN-46 the hub resets no session at a full call queue: the session waits in the accept queue of its lane (the readings above are of the hub that reset)."

## Revision after the return of 2026-12-20

The vetting returned `9de2203b` (log `2026-12-20T2330`, clause (1) missed on the client p99 at 93,200 and 139,800) and asked for exactly three changes and no change of behaviour. They are new commits on this branch (no force push; `origin/main` had not moved, still `72fcfbe1`).

1. **The reserve of a lane takes no lock that the reserve of another lane can hold** (`engine/fps-agent/src/transport.rs`, coordinator style). `Port::reserve` no longer takes `Mutex<PortState>`. The port keeps a `LaneView`: the senders of the calls by host behind an `RwLock` (read by `reserve`, rebuilt by `PortState::reindex` with the mutex held, so listen, unlisten and the end of a port are the writers), `parks_reserved` as an `AtomicUsize`, and `pending_len` (the length of `pending`, set by every code that changes it with the mutex held) as an `AtomicUsize`. A reserve takes the read side for one hash lookup and the clone of the sender, lets go, then calls `try_reserve_owned`. The depth figure is computed from the sender (`max_capacity - capacity + 1`, the same number as after the reservation) and noted after the read lock is gone; `HubStats::depth` reads before it does `fetch_max`, so a depth that is not a new maximum writes nothing to the atomic that the lanes share. The park decision (`pending_len + parks_reserved >= PENDING_MAX`, or no grace) is the same arithmetic on atomics. `route`, `subscribe`, `expire`, `park`, `clear` and the drop of a call keep the mutex and update the mirrors. Lock order: mutex of the port, then the write side of the senders; the read side is taken alone. Not done: the `Box<TcpPermit>` still comes from `TcpSink::reserve` under the stack lock. Taking it out means a change of the `AcceptSink`/`Reserve` contract in fps-tcp-own (an unboxed permit or a two step offer), which is more than "no change of behaviour"; one small allocation per session remains under the lock. Say if you want it.
2. **`Host::take_offers` leaves the listener in its map when nothing waits** (`engine/fps-tcp-own/src/host.rs`): a listener is removed and inserted only when it has a sink and connections wait (`l.sink.is_some() && l.waiting() > 0`); otherwise a pass does one map lookup and moves on.
3. **The pass sends its frames before it delivers its sessions** (`engine/fps-tcp-own/src/lib.rs`, `Pumper::run`): `links.send()` runs, then the sessions of `self.offers` are given to their permits, both with the stack lock released.

No default, figure, field or flag changes. Tests (a) to (e) are unchanged and pass.

### New tests, and where they fail

- (1) `transport::tests::a_reserve_waits_for_no_lock_that_another_reserve_holds` holds the mutex of the port and the read side of the senders on one thread (as another lane inside its reserve held the mutex at `9de2203b`) and runs a reserve for a host that a call holds and one for a host that none holds on two other threads; both must answer within 2 s. **At `9de2203b` it fails**: I ran the version of it that uses only `lock(&port.state)` (the `LaneView` does not exist there) against that file, and both reserves time out (`the reserve finished while the locks were held: Timeout`, 4.00 s). With the revision it passes.
- (3) `a_pass_sends_its_frames_before_it_delivers_its_sessions` (fps-tcp-own `lib.rs`): a connection waits in the accept queue (sink without room), then room appears in the same pass in which the client wrote, so the pass has a frame to send and a session to deliver. The permit reads `shared.send.frames` when the session arrives and must see more frames than before the pass. **With the two blocks in the order of `9de2203b` it fails**: `the frames of the pass reached the link first: 3 frames before, 3 when the sink saw the session`. With the revision it passes.
- No test of change (2) was asked for; it is covered by the listener tests (a), (b), (c), (d) and the pass test, which pass.

### The coordinator's open item (separate commit, coordinator-owned path `bench/`)

`bench/qa06/qa06_parse.py` reads `accept_handed` and `accept_full` of the stack second line as totals (`STACK_TOTALS`, largest value over the lines; an agent from before TRN-46 prints none, so they stay out of the record), `hold_row` carries them, and the hold table has two columns, "Sessions handed over" and "Offers at a full queue" (`n/a` for older records). Tests: `test_the_accept_figures_of_the_lanes_are_parsed_and_listed_in_the_hold_table`, and the fake agent of the hold test prints the two fields and the table row asserts them. `bench/README.md` says so. `ruff format`, `ruff check` and `python3 -m pytest bench/qa06/test_qa06.py -q` (111 passed, 1 skipped) are clean. Note for the coordinator: `accept_full` counts each connection once when it first waits (see Figures), not each offer.

### Still open for the session

The raw files of the host test of 2026-12-20 and of the session land under `engine/fps-datapath/results/trn46/` (the coordinator's). I could not measure anything: the effect on the client p99 is for the guest session.

## Next action

Vetting agent: read the PR, then the coordinator runs the guest session under the rule of the plan entry.

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-20T20:14Z | claude-t46a1f | claim | a2641ef9 | worktree from origin/main 72fcfbe1 |
| 2026-12-20T20:45Z | claude-t46a1f | checkpoint | 085f0b1c | code, tests, checks; PR next |
| 2026-12-20T21:25Z | claude-t46a1f | review | 8f486120 | PR #848, CI green |
| 2026-12-20T23:59Z | claude-trn46rev | revision | (this commit) | three changes after the return of 2026-12-20; bench/qa06 parse |

## Results committed (2026-12-21, results only)

The raw files that the plan deliverable "Raw files, changed 2026-12-22" names, with a README for each of the three sessions, are under `engine/fps-datapath/results/trn46/`: `guest-2026-12-20-lanes8/`, `guest-2026-12-20/` (returned head `9de2203b`) and `guest-2026-12-21/` (`2b411f30`, put to the owner, not merged). `extract.py` beside them writes the tables. No code changed. Open: the log entry of the results deliverable is not part of this step; the archives stay outside the repository until a release the owner publishes or allows.


## Accepted (2026-12-22)

The owner accepted the client p99 at 93,200 and 139,800 as measured (log 2026-12-22T0221). The page text above is applied to the Agent and Transport pages, main is merged into the branch, and the vetting agent reads the raw files before the merge.
