## [2026-12-16] ingest | Bug #806: kick wakes the driver for a reset queued without a dirty connection

`OwnStack::kick` in `engine/fps-tcp-own/src/lib.rs` woke the driver of `OwnStack::drive` only when a connection was dirty. An abort, an unlisten with connections waiting in the accept queue, and the drop of a session with unread data queue a reset at the host at once and mark no connection dirty, so under `drive()` the reset left only at the driver's next timer (up to 1 s). Now `kick` tests `Inner::has_work()`, which is true for dirty connections or a non empty output queue at either host (the same definition as PR #804, TRN-41 change 3). Only the fps-tcp harnesses use `drive()`; the lanes use `pump()`, which is unchanged, so the bench path is not affected. Test: `tests::kick_wakes_the_driver_for_a_reset_that_marks_nothing_dirty` in `engine/fps-tcp-own/src/lib.rs`, which covers the three calls with a manual clock and failed at the abort before the change.

### Shared page notes

- **Testing page:** no entry; the test is in an existing file.
