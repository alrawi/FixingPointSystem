# Handoff TRN-19 AF_XDP frame rate on a KVM guest

| Field | Value |
|---|---|
| Issue | #573 |
| Branch | `wp/TRN-19` |
| Pull request | #771 |
| Status | ready for review |
| Progress | 100% (guest run is the coordinator's) |
| Current holder | claude-t19a7c, see the status card on #573 |
| Last verified commit | 4f3f14b4 |

## Goal

A host test for the frame layer alone (no TCP stack): frames of 64 and 1,500 bytes from `eth1` to `eth2` of the guest fps-qa06 through `fps-backend-afxdp`, one and four transmit queues, a socket on every receive queue after the attach, rings of 2,048 and 4,096, busy polling against the datapath idle sleep. Every frame sent is received or in a named drop counter. The coordinator runs it and commits the results.

## Plan

- [x] 1. Claim commit, handoff.
- [x] 2. The example `frame_rate` with its logic generic over `FrameIo`, unit tests on `memory::spread_pair`.
- [x] 3. Run on a veth pair here if root allows, fix, clippy, fmt.
- [ ] 4. Transport page, log entry, PR, CI, Host test section.

## Done and verified

- `cargo test -p fps-backend-afxdp --example frame_rate`: 8 unit tests on `memory::spread_pair`, no root (frame header and classifier, every frame received with 1 and 4 senders over 8 receive queues, the bug 746 shape with four unread queues shows up as unexplained frames, overlap of counters, `/proc/stat` and `/proc/self/stat` parsing, S3 rows read from RESULTS.md, the recommendation rules, the whole 16 row matrix).
- Clippy `-D warnings` and fmt clean on the crate.
- A full matrix on a veth pair with 4 queues in a scratch namespace (this sandbox, 2 vCPUs, root): 16 rows, every row residual 0, exit 0; `--window 0` shows kernel and device counters naming the same drops (391,021 each) and residual 0. Restore lines print.

## Remaining

The guest run and its results file (coordinator).

## Next action

Coordinator runs the Host test and commits the output as `engine/fps-backend-afxdp/results/frame_rate-fps-qa06.txt` in this PR; then read the `recommend` lines and set the defaults they name (a follow up, not this package: the paths here are only the crate, and the datapath default is in `engine/fps-datapath`).

## Blockers and open questions

none

## Decisions taken in this package

- The receive side reads every queue of `eth2` (the bound queue and all receive only queues) on one thread each, so no frame waits in a ring nobody reads. A receive queue count that differs from the sockets fails the row.
- The kernel socket counters and the device counters are views of the same drops: on veth, `kernel_rx_dropped`, `kernel_rx_fill_ring_empty` and `device_rx_dropped` all showed the same 391,021 frames. The row counts the largest view, not the sum. Everything else (send failures, `kernel_rx_invalid`, device tx counters) adds up. Residual above 0 fails the row; below 0 means counters overlapped further and is printed.
- `--window 1024` (closed loop) is the primary measurement: the rate the receivers sustain, with no overrun of the vhost queues. `--window 0` sends flat out and is the accounting stress. Both are in Host test.
- Busy polling here means pass again at once on every thread (senders and receivers). `sleep` is the lane loop of `run_lane` with `spin_passes` and `idle_sleep` as arguments (256 and 30 us by default). `SO_PREFER_BUSY_POLL` is not tested: the question the Transport page left is whether polling harder than the 30 us sleep pays, and this answers it for the frame layer.
- The recommendation rule is 10% more frames per second (mean over the paired rows) to change a default, or half the named drops for the ring size. The thresholds are printed; S3 saw about 20% noise between runs, so the coordinator should read the raw pairs before changing a default.
- Threads are not pinned (the crate's pin helper is private). With 4 senders and up to 16 receivers on the guest, busy rows oversubscribe the vCPUs; that is a result, and `cores_used` and `steal_pct` show it.

## Fix after the first guest run (2026-11-29, a65fd9cd)

All 32 rows failed with a positive residual (at most the window in run 1, about 12,000 in run 2) and every named counter 0, `window_stalls=0`. `window_stalls=0` means no frame was lost during the run, so the frames were lost at the end: the sender threads returned and closed their sockets right after one `flush`, and frames in the last batches still sat in the transmit ring (a copy mode `sendto` stops on EBUSY or ENOBUFS and leaves them for the next call). The senders now stay alive and keep flushing until the receivers have drained, the row waits for every sender to finish before it counts frames in flight, and frames that still sit in a transmit ring at the end are a named counter `tx_unsent_at_end` (ring size minus free transmit frames after a flush). A frame lost anywhere else still fails the row (residual above 0). I could not reproduce the guest failure (a veth pair delivers synchronously); the cause above is from the evidence, so if run 1 still fails, read `tx_unsent_at_end`: above 0 means the kernel never took the frames, residual above 0 with it at 0 means frames vanished after the kernel took them. The recommendation now needs every repeat to agree.

## Pitfalls

- Closing a port releases its queues in a work queue, so the next `open_port` can fail with EBUSY; the example retries for 5 s.
- A frame lost anywhere that no counter names (a bridge or vhost queue) makes the window stall; the sender gives up the wait after 100 ms (`window_stalls`) and the row shows the frames as `residual` above 0.

## Host test

Where: the guest fps-qa06, as root. It touches only `eth1` and `eth2`: the XDP program attaches to each for the length of a row and detaches when the row's ports close, `--combined 4` runs `ethtool -L combined 4` on both ports, and at the end the example puts both channel counts and the link state back and prints `trn19 restore` lines (`combined_before` equal to `combined_now`, `up_before` equal to `up_now`). It boots nothing and starts no namespace. If it is killed hard, restore by hand with `ethtool -L ethN combined <before>` and `ip link set ethN up`; the XDP programs go with the process.

Build (any user, then run the binary as root):

```
cargo build --release -p fps-backend-afxdp --example frame_rate
```

Run 1, closed loop, the measurement (16 rows, repeated 3 times by default: 48 rows, about 7 to 12 minutes, timeout 1800 s):

```
target/release/examples/frame_rate --sender eth1 --receiver eth2 --combined 4 --seconds 5 --window 1024
```

Run 2, flat out, the accounting stress (same grid, repeats and timeout; read the ring size from run 1, because flat out the sender overruns the receivers and rewards a bigger ring on any device):

```
target/release/examples/frame_rate --sender eth1 --receiver eth2 --combined 4 --seconds 5 --window 0
```

Optional, one row at a time: `--tx-queues 4 --frames 1500 --rings 4096 --idle sleep` (every list option takes a comma list).

Expected output: lines starting `trn19 `. `host` (kernel, vCPUs), `s3` (16 rows), `ports` (driver, channels, link state before), then per row `queues` for the sender and the receiver (`rx_before`, `rx_after`, `sockets` equal to `rx_after`, the bound mode of every queue and receive only queue), `row`, `account` (every named counter, `residual`, `verdict`), `rxq`, and at the end `restore` lines, a `table` of 16 rows per repeat with frames per second, percent of 813,000 and the S3 range of the same frame length and queue count, and two `recommend` lines for the ring size and the idle behavior. A default changes only when every repeat agrees; one repeat is printed as INDICATIVE ONLY and disagreeing repeats as INCONCLUSIVE (`--repeats N`, 3 by default). Pass: exit status 0, every `verdict=ok` with `residual` of 0 or less and `receive_sockets_complete=true`. Run 1 is expected to show kernel and device drop counters of 0; run 2 is expected to show them non zero for the rows the receivers cannot keep up with, and still `residual` 0 or less. A `FAIL` row, `error` line, or a nonzero residual is the finding: return the whole output.

Post the full output as a file in the PR: `engine/fps-backend-afxdp/results/frame_rate-fps-qa06.txt` (run 1), and `frame_rate-fps-qa06-open-loop.txt` (run 2). The table lines carry the rows the acceptance asks for.

## Verify the current state

```bash
cargo build -p fps-backend-afxdp --examples
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-11-29T05:3x | claude-t19a7c | claim | | claimed #573 |
| 2026-11-29T06:1x | claude-t19a7c | checkpoint | | example, unit tests, veth run, docs |
| 2026-11-29T09:3x | claude-t19b2d | takeover | | guest run failed on residual; drain fix, repeats |
