## [2026-12-23] ingest | BUG-889: the closed loop smoke levels of bench/qa06 are at least the number of workers

`bench/qa06/run.sh --smoke` split 4 throughput flows over one worker a vCPU, so a host with more than 4 vCPUs got workers with a target of 0, which the agent refuses. Concurrency had the same fault above 200 workers. A smoke level of a closed loop benchmark is now the larger of its own value and the number of workers. A level that `--levels` names stays as named. The open loop smoke levels and every ladder of a run without `--smoke` are unchanged: the plans and the printed plan list of 49 dry runs (1 to 64 vCPUs, seven option sets) are byte for byte those of main at 812289da. Gate 3 is not affected, because its small profile names its own levels.

A smoke run on a guest with more than 4 vCPUs was not made.

## Shared page notes

none
