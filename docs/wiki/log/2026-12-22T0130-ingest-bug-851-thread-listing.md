## [2026-12-22] ingest | bug #851: a listing of /proc/self/task can miss a live lane thread, so the timer slack tests list again

`tests/timer_slack.rs` failed at times with `no thread called slack-one0`, on a pull request that changed only documents. The lane thread was alive: the test had already waited for its sleeps. The lookup read `/proc/self/task` once, and the kernel loses its place in that list when the thread it stands on exits, so a younger thread that lives can be left out. The tests of the file run in one process and start and end threads at the same time.

- Reproduced at main `b5b345eb`: 1 failure in 1,500 runs of the test file. In a program of its own that lists the threads while three older threads exit, a live thread was missing in 349 of 40,000 listings, and once in two listings in a row; with the live thread older than those that exit it was missing in none of 1.46 million.
- The lookup now lists again for at most 5 s. No assertion on the slack changed, and no code outside the test.
