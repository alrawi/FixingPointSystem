## [2026-11-29] ingest | TRN-19 frame rate host test

Issue #573, rescoped by the vetting agent on 2026-11-28. The package adds the example `frame_rate` to `fps-backend-afxdp`, a host test for the frame layer alone between `eth1` and `eth2` of the guest fps-qa06 (1 and 4 transmit queues, a socket on every receive queue after the attach, rings of 2,048 and 4,096, frames of 64 and 1,500 bytes, busy polling against the datapath idle sleep). The accounting, the row grid, the S3 comparison, and the recommendation are generic over `FrameIo` and covered by unit tests on the in memory port; a veth pair in a namespace ran the whole matrix here. The coordinator runs it on the guest and commits the results file; the Transport page limits "No busy polling" and `ring_size` stay as they are until those results name the defaults.

### Shared page notes

- **Testing page:** none.
- **Module-Development:** no entry.
