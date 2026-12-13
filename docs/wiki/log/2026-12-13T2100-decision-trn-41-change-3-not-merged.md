## [2026-12-13] decision | TRN-41: change 3 does not merge in round 4; no variant gets a session

The vetting agent read the step 3 session of 2026-12-13 (19:44 to 20:30 UTC, fps-qa06, `steal.sh`, no build during the runs; main `81405bcf` at spin 64 as A, the head of #804 `6fdb1412` as B, B with `lane-spin-passes 128` as B128; 25 runs, 0 failed, no server-side second below 85%). Figures: `engine/fps-datapath/results/trn41/guest-2026-12-13-st3/README.md` (provisional: the raw files are on the guest in `~/trn41-st3`, `SHA256SUMS` to follow).

- **The rule trips for both variants.** At 90,000, B has client p50 +11 to +13% and p99 +14 to +18% against A, and B128 has p99 +38 to +41%. At 100,000 B is slower on the same figures (client p50 528 to 530 against 465 to 473 µs).
- **The client p99 rises with the spin count in every run of change 3.** The lock figures that change 3 was built to lower did fall (pass hold 2.31 to 2.33 against 1.51 s/s, hub busy 0.64 against 0.52), and the sessions are slower.
- **Main at 64 reproduces step 2's 64 arm within 1%,** so the guest pause (15:39 to 19:39 UTC, host disk full) left no mark.
- **The mechanism is not settled.** Leading inference: the workers run through instead of blocking on the lock, client and server worker i share a vCPU, and a lane sleep costs about 80 to 90 µs with the default 50 µs timer slack.

Decision:
- Change 3 does not merge in round 4, and no variant gets a session. PR #804 stays unmerged and its branch `wp/TRN-41-c3b` is kept.
- 3b part 2 is void. The cache-line suspect closes with no layout change.
- Bugs filed: #806 (`kick` on main tests `has_dirty` only, drive mode) and #807 (`datapath_run` flaky under load).
- The records of change 3 come onto main without code: the guest figures of the c3 and st3 sessions, the handoff sections, the ingest entries, the Transport paragraph, and the bounded wait of `engine/fps-datapath/tests/dns_scenarios.rs`.
