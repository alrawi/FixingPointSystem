## [2026-11-30] ingest | TRN-41 round 4, change 2: a lane pass sends without the stack lock

Issue #774. The decision of 2026-11-30 (`2026-11-30T2000-decision-trn-41-round-3-ordinary-pass-holds-the-lock.md`) asked for the link to leave the lock of the stack in two changes. This round makes the first of them, the send, in two commits so that the coordinator can measure the change against its parent: `df5229d4` is the change and its test, `a0f7c94c` adds the send figures and changes no behavior.

The links leave `Inner` for a second mutex that only the pumping thread takes. Under the stack lock a batch of a pass receives, fires timers, builds frames, and hands the out queue of each host to the lane. `send_batch` and the flush (the copy mode `sendto` and its kick) run after the release, and the lock is released between the batches of a pass. The lane thread holds the second mutex for its whole life, so a pass takes no second lock. The test `engine/fps-tcp-own/tests/send_outside_lock.rs` gives a stack a link whose send (or kick) blocks and calls `stats()`, `counters()`, `state()`, and `listen()` from other threads: they wait for the send before the change (the test fails after 12 s) and return after it. Nothing was run on the guest. The expected effect (vetting agent): `lk_pass_hold_ns` 3.48 to 2.8 to 3.0 s/s, app waits 5.87 to 4.0 to 4.7 s/s, hub busy 0.85 to 0.70 to 0.75, lane CPU within 2%. The host test is in `docs/handoff/TRN-41.md`, "Round 4".

### Shared page notes

- **Agent log lines (AGT, applied by the coordinator in this pull request):** the exact diff for `fn stack_second` in `engine/fps-agent/src/run.rs` is in `docs/handoff/TRN-41.md`, "Round 4", Shared page notes. It adds `send_calls`, `send_frames`, `send_ns`, and `send_max_ns` to the `stack second` line and the same four to each `stack lock lane N` line. `Monitor::lock_maxima()` now also resets the longest send, so `stack_second` stays its only caller.
- **Testing page:** add `engine/fps-tcp-own/tests/send_outside_lock.rs` (no root) to the TRN list.
- **Module-Development:** no entry.
