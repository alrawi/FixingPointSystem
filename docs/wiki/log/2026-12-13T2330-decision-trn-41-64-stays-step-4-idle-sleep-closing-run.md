## [2026-12-13] decision | TRN-41: spin 64 stays; step 4 sets the lane timer slack and sweeps idle_sleep; closing conditions

The vetting agent read the ladder at main (`81405bcf`, code equal to main `c93c1106`) and the post-merge session of 2026-12-13 on fps-qa06 (figures provisional until the raw files land; `engine/fps-datapath/results/trn41/guest-2026-12-13-l64/`).

- **No overload up to 140,000.** All 18 runs of 60 s at 105,000 to 140,000 held, 0 failed, 0 refused, no hub reset at a full queue; the client offered every level in full.
- **Low-rate regression of 64.** At 5,000 the client p50 is 348 to 349 µs at 64 against 204 to 205 at 256 in both pairs, which tripped the 10% rule. The server p50 (174 to 176) is the same floor 64 shows at 45,000. Client p99 at 5,000 is lower at 64. Throughput within 1%.
- **The cause is the sleep, not the spin.** A lane at 64 spins less than a hop takes, so it sleeps once per hop. A sleep lasts about 86 µs at `idle_sleep` 30 and about 55 µs at 1 (an upper estimate from 8 s less lane CPU and run queue wait, over the sleeps); the 55 is the default 50 µs timer slack plus the wake up, so the existing flag is already at the floor.
- **Diagnostic `lane-idle-sleep-us=1` at 90,000:** client p50 6.6 to 7.6% lower in all three pairs, p99 within 5% in two.

Decision:
- 64 stays the default; no revert.
- Step 4 of round 4: one PR that sets each lane thread's timer slack (1 ns by default, `lane-timer-slack-ns`) and records the measured sleep, and one session sweeping `idle_sleep` 30, 10 and 3 with the rule in the plan. A yield is not chosen (lanes are unpinned); a spin budget in time is the fallback if step 4 trips.
- The cause item is restated: no new fall is asked for at 90,000 or 100,000; the results state what the falls showed, what removed them, what is ruled out, the episodes that did not fall, and the limit read from the closing run. The first mover inside a fall was never measured and the text says so.
- The hub trigger has fired (busy 0.64 to 0.65 at 90,000); with no fall to 140,000 the package changes nothing in the hub.
- T1 is not said to be met on this 8 vCPU guest; T1 belongs to QA-07 on 16 vCPU.
- The closing run is the next full QA-06 run (both backends, one session, after step 4) with runner round 5; it is also the deciding run of TRN-31. Steps 5 and 6 leave the package unless the closing run asks for them. Change 3 stays unmerged; PR #804 is closed with its branch kept.
- The 120,000 reset burst at 256 stays a note; an AGT bug is filed only if `reset_queue_full` is above 0 in step 4 or the closing run.
- New method item: a change to the lane loop also runs three pairs at 5,000 and 45,000 against its parent.
- 15 plan items that YAML cut at ` #` or `: ` are requoted in this PR; a bug asks `plan.py check` to refuse a non-string item.
