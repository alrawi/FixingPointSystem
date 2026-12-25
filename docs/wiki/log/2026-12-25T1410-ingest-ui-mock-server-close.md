## [2026-12-25] ingest | A UI test that failed on a slow runner

`TwoMachines.test.tsx` failed on main at 327ae508, although it had passed on the pull request. `close()` of the mock server waited for the connection of a page that still polled, until the hook timed out, and the next test then found the old page. `close()` now also closes the open connections. The limits of the UI tests are longer, so that a slow runner is not a failure. With ten busy loops on two processors the file failed 6 of 6 times before, and 0 of 6 after.

## Shared page notes

none
