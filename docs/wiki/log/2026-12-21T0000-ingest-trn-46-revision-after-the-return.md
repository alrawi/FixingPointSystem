## [2026-12-21] ingest | TRN-46: revision after the return of 2026-12-20: the reserve of a lane takes no shared lock, the listener stays in its map, the pass sends before it delivers

The decision of `2026-12-20T2330` returned `9de2203b` on the client p99 at 93,200 and 139,800 and read the lane lines of B above those of A. The revised head makes exactly three changes and no change of behaviour. (1) `Port::reserve` (`engine/fps-agent/src/transport.rs`) no longer takes the mutex of the port: it reads the senders of the calls by host through an `RwLock` (the writers are listen, unlisten and the end of a port), keeps the reserved parks and the length of the park as atomics, and notes the depth figure after the read lock is gone, reading before it writes. (2) `Host::take_offers` (fps-tcp-own) leaves a listener in its map when nothing waits at it. (3) `Pumper::run` sends its frames (`links.send()`) before it delivers the sessions it took (`permit.send`). The `Box` of the permit still comes from the sink under the stack lock: moving it needs a change of the sink contract, which the revision does not make.

Tests (a) to (e) pass unchanged. Two new tests fail at `9de2203b` and pass now: `a_reserve_waits_for_no_lock_that_another_reserve_holds` (fps-agent `transport.rs`; at `9de2203b` the reserve waits for the mutex and times out) and `a_pass_sends_its_frames_before_it_delivers_its_sessions` (fps-tcp-own; the sink sees the session with 3 frames sent, as before the pass, in the old order). A separate commit on a coordinator-owned path adds the parse of `accept_handed` and `accept_full` of the stack second line to `bench/qa06` and two columns to the hold table. No figure was measured: the session reads the effect.

### Shared page notes

- None beyond the page text already drafted in `docs/handoff/TRN-46.md`; the Agent and Transport pages stay unchanged until the vetting passes the session.
- Module-Development "Watch out for": none.
