## [2026-11-29] ingest | #759 expect bytes keeps a 64 KiB scratch per session side

The scratch buffer of `expect bytes` and of the `close: fin` drain in `fps-interp` now starts at 4 KiB (`SMALL_SCRATCH`) and widens to the 64 KiB of Spike S1 (`DISCARD_CHUNK`) only when a read fills it. A held side owned 98,440 bytes of live heap before and stays under 40,960 now (test `engine/fps-interp/tests/held_side.rs`). The bulk benchmark stays within the baseline (interp over hand written 1.155 against 1.172). Measured on a veth pair with a release build: a held side costs 15.5 KiB of RSS plus about 4 KiB of kernel memory on the kernel backend, and 15.3 KiB on AF_XDP, against 72 plus 2 KiB and 75 KiB before.

### Shared page notes

- **Agent page, memory guard:** the coordinator sets `KERNEL_SIDE_BYTES` to 20 KiB and `AF_XDP_SIDE_BYTES` to 18 KiB and replaces the estimate sentence of the last bullet with the measured figures (exact text in `docs/handoff/bug-759.md`).
- **Testing page:** `held_side.rs` bounds the live heap of a held side with a counting allocator.
- **Module-Development:** no entry.
