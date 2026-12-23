## [2026-12-23] ingest | BUG-866: a session held past TIME-WAIT reads the end of the stream

In the own TCP stack, the end of TIME-WAIT (1 s by default) and a new SYN that replaced a TIME-WAIT tuple both freed the connection slot of a session that was still held, so its next read returned `NotConnected` where a closed connection returns the end of the stream. `fps-interp` counts that as `internal`. Both paths now only close the connection; the drop of the session frees the slot, as after every other close. The unread data stays readable.

A unit test reproduced the fault on main at ffb564c5, which confirms the path that issue #866 called not proven. Whether it is the path of all 39 failed sessions of the AF_XDP close of 2,000,000 sessions was not measured again.

Memory: a slot is kept only while the application holds the session, so the slots of this kind never exceed the sessions held, the same bound that holds for a session after a reset or a passive close. Nothing changes on the path of a segment: the two changed branches run when a TIME-WAIT timer expires and when a SYN hits a TIME-WAIT tuple.

## Shared page notes

none
