## [2026-12-14] decision | TRN-41: the SYN timeout of 1 s is not named; the overload step at 140,000 fell in 3 of 7 runs; no further run

Vetted by Fable 5.2 under D13, on the coordinator's figures (fps-qa06, 11:52 to 12:25 UTC, the binary of main `b4426cc8`, no build, `steal.sh`, a discarded run of 60 s at 90,000, then nine invocations of the overload step alone; the result files are in `~/qa-diag` on the guest and are not yet committed). A is 140,000 with no flag, F is 140,000 with `--agent-flag tcp-rto-ms=1000`, L is 130,000 with no flag. Each run is the level for 30 s, 1.25 times the level for 2 s and the level for 60 s, and 44 seconds are checked from 15 s after the step. The verdicts are the `overload_step` field that the runner wrote in each `af_xdp.json`; a recomputation from the snapshot files agrees. No process ended from a signal (exit codes 0, and 1 for the two fails).

| Run | Returned | Seconds below 90%, of 44 | Least share | Hub resets at a full queue | SYNs dropped at a full backlog | Guard refusals | Back at 90% for good |
|---|---|---|---|---|---|---|---|
| r1-A | no | 41 | 0.06 | 1,036,114 | 18,204,145 | 1,604,723 (peak live 359,607) | 56 s after the step |
| r1-F | yes | 0 | 0.99 | 0 | 0 | 0 (peak live 3,171) | never below |
| r1-L | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r2-F | yes | 0 | 0.99 | 0 | 0 | 0 (peak live 3,184) | never below |
| r2-L | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r2-A | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r3-L | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r3-A | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r3-F | no | 44 | 0.47 | 1,068,794 | 13,369,701 | 482,037 (peak live 359,099) | not within the load |

- **Outcome: the third case of the rule.** A 2 of 3, F 2 of 3, L 3 of 3. With the step of the morning (37 of 44 seconds low, back at about 52 s) the step at 140,000 with no flag returned in 2 of 4 runs of the day, and 3 of the 7 steps at 140,000 fell.
- **The step starts a fall or leaves no trace.** The runs that returned show no reset, no dropped SYN and a least share of 0.99. The runs that did not return fell in the second of the step. No run fell and came back within 15 s.
- **The SYN timeout is not named.** F returned as often as A. Its two returns are runs in which nothing fell and no SYN was dropped. Its one fall (r3-F) had not come back when the load ended 60 s after the step, against about 52 and 56 s with no flag. TRN-43 is not opened, the default stays 200 ms, and step 6 of the order leaves the package. Not stated: that 1 s lengthens the fall (one run).
- **L decides nothing.** 3 of 3 at 130,000 does not differ from 4 of 7 at 140,000, so it is not stated that the step returns at 130,000.
- **Unchanged.** The level of record is 140,000 (the hold runs fix it, and no run at 140,000 fell before its step). The item on the overload step stays not met and restated as a limit. TRN-31 stays met and not mixed, 1.71 and 1.56. The seventh part of the cause item gains the first event times of r1-A and r3-F and says for how many of the four falls each sentence holds.
- **No further run** on the guest for TRN-41 or QA-06. Runs for #815 wait for a package of its own.
- **To close TRN-41 and QA-06.** The raw files and `SHA256SUMS` of 2026-12-14 after the owner's sign-in, READMEs no longer provisional, the checks in the files (no signal exit, `handoff_dropped` 0, no guard refusal and flat state in the hold runs, clean seconds before each step, the verdicts that the runner wrote equal to this table). Then the dispatch of TRN-31.
- **Returns to the vetting agent** only on a signal exit of an AF_XDP process in the files of the day, a hold figure or a verdict that differs, or a fall before the step of a run at 140,000.
- **Reported to the owner, not deferred.** After the flip a step of 2 s to 1.25 times the held level starts a fall in about 3 of 7 runs on this guest. With the default the rate is back after 52 to 56 s, and a SYN timeout of 1 s does not help. A load that stays above the level falls for as long as it lasts (#815).
