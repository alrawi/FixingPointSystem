## [2026-12-20] ingest | bug-839 open file limit of the kernel arm (524,288 sessions)

The concurrency stop at 524,288 live sessions is 2^20 descriptors (the runner NOFILE) over two sides, not a port or plan limit. The agent now raises RLIMIT_NOFILE for a kernel plan and refuses it with numbers when the host cannot; qa06 raises nr_open, file-max and NOFILE to 4,194,304.

### Shared page notes

none

Host test by the coordinator on 2026-12-20, fps-qa06 (16 vCPU, 128 GiB, the E810 ports, kernel backend, head `56a8272f`, `bench/qa06/run.sh --backends kernel --benchmarks concurrency --repeat 1 --max-extensions 0 --levels concurrency=N`): 600,000 and 1,000,000 passed with 0 failed; 2,000,000 passed with failed_ratio 0.000015, client peak live 2,000,000 and server peak live 1,999,990, memory guard refused 0, least available 51.9 GiB. Before the change the same row stopped at about 524,224 live sessions (#838). The kernel backend now reaches the T1 concurrency target of 2,000,000 on this guest; AF_XDP stops earlier for another reason (#840).
