## [2026-12-25] ingest | A timing test of the own TCP stack that failed on a busy runner

`the_loss_switches_keep_the_retransmissions_near_the_kernels` failed on a pull request that changes no Rust code: 23 retransmissions as the best of three runs, with a bound of 18. HyStart misses its exit when a busy host spreads the acknowledgments, and the misses come together. The test now takes up to 12 runs until one is within the same bound. With the switches off, which the test guards against, all 12 miss it.

## Shared page notes

none
