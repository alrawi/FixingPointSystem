## [2026-12-23] ingest | BUG-893: the run scripts read the last sample of each application, not the sum of running totals

`image/tests/vm-run.sh` and `image/containers/lab/run-test.sh` summed `sessions.succeeded` over all samples of `view=application`. The samples are running totals, one a second, so both printed a count that was too high and that changed with the number of samples. Both now read the last sample of each application that carries the value. `image/tests/run-count-test.sh` covers both and runs in `make test-img`.

On the five `run-metrics.json` files of `tests/gates/gate3/results/2026-12-23-fps-qa06-record/images/boot-*/run/`, the new reading gives 349 http1 and 208 dns in each, 557 in all, as the run summaries say. The committed `vm-run.out` files keep the sums they printed (http1 2111, dns 1004 to 1113). No verdict changes: the check asks for more than 0.

## Shared page notes

none
