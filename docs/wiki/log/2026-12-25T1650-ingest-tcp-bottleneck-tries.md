## [2026-12-25] ingest | A timing test of the own TCP stack that failed on a busy runner

`the_loss_switches_keep_the_retransmissions_near_the_kernels` failed on a pull request that changes no Rust code: 23 retransmissions as the best of three runs, with a bound of 18. About one run in ten misses the bound on an idle host (3 of 24 here), so the best of three fails about once in a thousand tests, which is what the CI has run by now. The test now takes 12 runs, and at most 5 may miss the same bound. The old form saw a fault that hits every second run once in eight tests, and the new form sees it more often than not. The change was vetted. The cause of the misses is not known: the test now prints the HyStart exits, and two runs that missed had one exit, as every good run had.

## Shared page notes

none
