## [2026-12-13] ingest | TRN-41: round 4, change 3b part 1 (callers other than the pass publish only what their call changed), and the vetting fixes of change 3

Issue #774, branch `wp/TRN-41-c3b`. The vetting of 2026-12-13 held change 3 because the client p99 was above the parent in two of three pairs and the worker CPU per session rose 8 to 10%, and named `Inner::publish` (run by every caller at each unlock, with the mutex held) as the likely site. This is the first part of the change 3b that the order of that decision allows.

- **Merge.** Main (#800, #803, #796, #797, #799, #801) is merged into change 3 as `86683898`, with no conflict in the code: only the handoff, `Agent.md` and `Transport.md`, where both sides are kept. This commit alone is arm B of the guest session, change 3 at main.
- **The change.** The pass recomputes `work` and `deadline` of the `Wake` cache from the hosts at its own release, as before. Every other caller adds what its call changed: `work` when it marked a connection dirty or queued a frame, `deadline` when it armed an earlier timer than the cached one. The hosts note both (a flag, and the earliest deadline pushed onto a timer heap), and the lock records which hosts a call reached, so the end of a call reads those flags and nothing else; a call that reached no host reads and writes nothing. A call never clears `work` or raises `deadline`.
- **Tests without root.** A session call that changes nothing makes no scan of the hosts and writes nothing (a `cfg(test)` counter in `Inner::publish`); a call that marks a connection dirty sets `work` without a scan; calls that arm earlier and later timers lower the deadline or leave it. The cache equals the hosts' view after each. Disabling either branch of the new code fails a test.
- **Vetting fixes of change 3.** `kick` stores `wake.work` before it notifies (the drive mode hazard). A test of the reset that abort and unlisten queue with no connection dirty. The time of the receive outside the lock next to `send_ns` (`recv_calls`, `recv_ns`, `recv_max_ns`, on the stack second line and each lane line). The bug #732 clock test takes its baseline after the connect. `dns_scenarios.rs` waits, bounded, for the lane counters. `lock_from` is removed and its stale docs corrected. `Agent.md`: `lk_pass_calls` no longer counts empty passes.
- **Not measured.** Nothing ran on the guest. The handoff holds the host test: one session, three arms (main, change 3 at main, 3b part 1), three rounds of 120 s at 90,000 in rotated order, `--max-extensions 0`, with `steal.sh`, judged by the method item against main.

### Shared page notes

- **Agent page:** the `recv_*` rows and the `lk_pass_calls` sentence are in this pull request (workstream page).
- **Transport page:** the paragraph of round 4, change 3b part 1 is in this pull request.
- **Testing page:** no new test file; four tests in `engine/fps-tcp-own/src/lib.rs`.
