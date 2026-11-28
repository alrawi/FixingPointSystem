## [2026-11-28] ingest | QA-06: benchmark suite for the KVM guest, kernel backend and AF_XDP backend

Issue #569. Code under `bench/qa06/`. The worker publishes no numbers, because only the coordinator reaches the guest `fps-qa06`. `bench/qa06/run.sh OUTDIR` runs four benchmarks (throughput, session rate, concurrency, TLS) through `fps-agent run` with the backend named in the plan, first kernel and then AF_XDP, and writes one `fps-bench/v1` document per backend and a summary against tier T1.

What the suite does. A run forces its backend in the plan, because `fps-agent run` has no `--backend` flag and never falls back. AF_XDP runs one agent with both sides on `eth1` and `eth2`. The kernel backend cannot use two ports of one namespace (a socket to a local address uses the loopback), so the runner moves each port into a namespace of its own for the run and back after it. Each benchmark has a ladder of offered loads, and the summary shows the best sustained level and the peak of each backend, the T1 target next to it, and the bound XDP mode that the agent reported.

Findings. The T1 targets exist for 16 vCPU and the guest has 8, so the summary prints the 8 vCPU measurement next to the unscaled target and says so. The specification has no TLS row for T1. The 19,000 both sides handshakes per second of Spike S2 is a proposal, and the summary quotes it as one. A forced `--backend` exists on `connect` only, so the benchmark uses the standalone mode. The guest port `eth1` has an XDP program that the coordinator attached, and the runner refuses to start until it is detached.

### Shared page notes

Benchmarks page (QA component page, edited in this pull request): a section "The QA-06 suite" describes the layout and the files. Testing page, table of targets: add `test-qa-bench` runs `bench/qa06/test_qa06.py` too (59 tests, no benchmark). Nothing else is needed.

Module Development, "Watch out for": none.
