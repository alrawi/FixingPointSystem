## [2026-12-13] ingest | TRN-41: PR #804 becomes the change 3 pull request; 3b part 1 is reverted, the kick fix has a test that fails before it

Issue #774, branch `wp/TRN-41-c3b`. The vetting of 2026-12-13 (`2026-12-13T1545-decision-trn-41-step-3-session-rule.md`, PR #805) read the three arm session on this branch: 3b part 1 equalled change 3 on every figure, including the worker CPU per session (17.4 to 17.6 us against 16.4 for main), and is dropped. This branch keeps the merge of main, the vetting fixes and the test helpers, and awaits the step 3 session.

- **Revert.** `5d52358c` reverts the stack code of `ceca4c9a` and its three publish tests (the commit stays in history). `Inner::publish` runs at every unlock again, as in change 3. The `work_changed` assert of the reset test depended on 3b part 1 and is gone. The vetting fixes of `da824498` stay: the `recv_*` figures, the bug #732 baseline after the connect, the bounded wait in `dns_scenarios.rs`, `lock_from` removed, the docs and the queued-reset test.
- **The kick fix on change 3's code.** `kick` stores `wake.work` (only when it is false) before it notifies, under `has_work()`. The test `kick_stores_work_before_it_notifies_and_before_the_hold_ends` holds the lock, marks work through the host, calls `kick`, and asserts that `wake.work` is set before the guard drops. It fails on the code without the fix and passes with it.
- **The next suspect, recorded and not changed.** `shared_field_offsets_are_printed` prints the offsets of the fields of `Shared`. `wake.work` and `wake.deadline` share a line with `links.max_gap_us` at three of the four possible starts of `Shared` (written only when a gap is a new largest); `clock`, `last_look`, `pass_free` and `pumped` never share the line of `wake.work`. The `Notify` shares a line with `pass_free` or `pumped` (both written at every pass). The handoff has the table. No layout change.
- **Docs.** The handoff header and its change 3 sections, the Transport paragraph (no stale "not merged" or "not measured yet"), `Agent.md` needed no change (its `recv_*` and `lk_pass_calls` text is that of the kept fixes). The three arm host test is gone with the arms.
- **Not measured.** Nothing ran on the guest. The step 3 session is next.

### Shared page notes

- **Transport page:** the paragraph of 3b part 1 and the change 3 sentence are in this pull request.
- **Testing page:** no new test file; two tests in `engine/fps-tcp-own/src/lib.rs`.
