# TRN-31: the default selects AF_XDP through the real controller on fps-qa06 (P3, 2026-12-14)

The run that the vetting of 2026-12-14 asked for before #820 merges (P3). The real `fps-controller` (built from main `48b9279e`, with the fix of bug #821) and an unforced `fps-agent` (built from `wp/TRN-31` `70b8d5a4`, run as root with no `--backend`) on the guest fps-qa06 (8 vCPU, kernel 7.0.0-44-generic, virtio_net eth0, eth1 and eth2). `p3.sh` is the script; `binaries.sha256` the two binaries. MAC addresses are replaced by `<removed>`.

The test is the mix of `contracts/examples/tests/enterprise_mix_10g.yaml` with four changes and nothing else (vetting of 2026-12-14): the scenarios are `http1/keepalive_browse`, `http1/single_fetch` without `requests`, and `dns/lookup_a` (the first party modules that the controller installs); the host pools name no gateway (eth1 and eth2 share a bridge without a router); the phases are 10, 60 and 10 s with a warm up of 10 s; the objective is 100,000,000 bit/s. `test.yaml` is the file sent.

| Pass condition | Result |
|---|---|
| Selection | `agent.log`: `selected the transport backend`, backend `af_xdp`, reason `AF_XDP is the fastest backend that works`; the command line has no `--backend` |
| Inventory | `agents.json`: agent-a online, backend `af_xdp` |
| Validate | `validate.json`: valid, no finding |
| Run | `run.json`: state `completed`, verdict passed; `sessions.failed_ratio` observed 0 (`mix.max_abs_error_pp`: the run reported no value, as expected without a realism report) |
| Backend of the run | `run.json` agents: backend `af_xdp`, selected_backend `af_xdp`; client0 on eth1 and server0 on eth2, each `xdp_mode` native |
| Binding | `agent.log`: `bound the AF_XDP queues of a port` for client0 on eth1 and server0 on eth2 (`XDP_MODE_NATIVE`) for this plan; no line that the datapath refuses the plan |
| Traffic | `metrics.json`: 22,103 sessions succeeded, 0 failed (http1 11,441, dns 10,662) |
| After | `agents-after.json`: agent-a online |

The run completed in 81 s. The memory guard refused nothing (peak live 70 session sides).
