# kvm-fps-qa06-8vcpu-run2-kernel-session-rate: INTERIM QA-06 result

**INTERIM.** Published by `bench/qa06/publish.py`. Issue #569 stays open.

## Runs

- kernel: recorded 2026-11-29T07:46:06Z, commit `574d93ae49c20ee5e9a4f05ac2b5d34cbf7ca37e`,
  argv `qa06.py /tmp/qa06-kx --backends kernel --benchmarks session_rate --levels session_rate=105000,110000,115000,121000,127000,133000,140000 --repeat 3`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-43-generic).

Published at commit `574d93ae49c20ee5e9a4f05ac2b5d34cbf7ca37e` of the checkout.

## Caveats

- This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.
- Measured on 8 vCPU; tier T1 is defined for 16 vCPU and nothing is scaled.
- Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.
- A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.
- Suspect level: kernel session_rate 121000 (vcpu, repeat 1), exit codes {'client': 1, 'server': -9}, failed {'connect_refused': 235365, 'internal': 141377, 'unexpected_reset': 78399}. Killed: bug #772.
- Suspect level: kernel session_rate 127000 (vcpu, repeat 1), exit codes {'client': -9, 'server': 1}, failed {'internal': 195904, 'unexpected_reset': 386}. Killed: bug #772.
- Suspect level: kernel session_rate 133000 (vcpu, repeat 1), exit codes {'client': -9, 'server': 1}, failed {}. Killed: bug #772.
- Suspect level: kernel session_rate 140000 (vcpu, repeat 1), exit codes {'client': -9, 'server': 1}, failed {}. Killed: bug #772.
- Suspect level: kernel session_rate 121000 (vcpu, repeat 2), exit codes {'client': -9, 'server': 1}, failed {}. Killed: bug #772.
- Suspect level: kernel session_rate 127000 (vcpu, repeat 2), exit codes {'client': -9, 'server': 1}, failed {}. Killed: bug #772.
- Suspect level: kernel session_rate 133000 (vcpu, repeat 2), exit codes {'client': 1, 'server': -9}, failed {'connect_refused': 271569, 'internal': 414605, 'peer_closed': 7753, 'unexpected_reset': 118072}. Killed: bug #772.
- Suspect level: kernel session_rate 140000 (vcpu, repeat 2), exit codes {'client': 1, 'server': -9}, failed {'connect_refused': 471904, 'internal': 401767, 'peer_closed': 2516, 'unexpected_reset': 127429}. Killed: bug #772.
- Suspect level: kernel session_rate 127000 (vcpu, repeat 3), exit codes {'client': -9, 'server': 1}, failed {}. Killed: bug #772.
- Suspect level: kernel session_rate 133000 (vcpu, repeat 3), exit codes {'client': -9, 'server': 1}, failed {}. Killed: bug #772.
- Suspect level: kernel session_rate 140000 (vcpu, repeat 3), exit codes {'client': 1, 'server': -9}, failed {'connect_refused': 492051, 'internal': 394203, 'peer_closed': 1994, 'unexpected_reset': 128719}. Killed: bug #772.
- kernel: 14 of 21 levels did not pass.
- No AF_XDP document: the AF_XDP backend is not measured in this result.

## Files

- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.
- `summary.md`, `summary.json`: the two backends against each other and against tier T1.
- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm).

## Session rate row

The session rate row of `summary.md` in this directory is not the comparison of record. It takes the best level of any one repeat, and the kernel levels from 121,000 up ended in killed agents (bug #772), so they are no limit of the backend. The comparison of record is the reading in `../2026-11-29-fps-qa06/README.md` ("Reading of record").
