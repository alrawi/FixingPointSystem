## [2026-12-13] decision | TRN-41: step 1 read, first event times reset each second, step 2 is the spin default

The vetting agent read step 1 of round 4 on 2026-12-13 (#800, merged).

- **What the 18 runs settle.** The runs were 60 s each at 100,000, at change 2 with the first event times (`engine/fps-datapath/results/trn41/guest-2026-12-13-s1/`). They had no fall, 0 failed sessions, and steal of at most 8 jiffies a second. That closes the 60 s fall at 100,000 and no acceptance item of TRN-41.
- **The first event times are not usable yet.** They latch once a run, and in every run normal running spent them; the steady seconds already have passes of 6 to 11 ms and pass holds of 2.5 to 4.4 ms. A follow-up with no change of behavior:
  - resets them each second;
  - reads CLOCK_MONOTONIC through `fps-backend-afxdp::sys`;
  - uses thresholds of 16 ms for a pass, 4 ms for a pass hold, 10 ms for the hub, 256 for the accept queue, and 2, 4 or 8 ms for the waits, chosen from the raw logs.
- **The round 4 order stands.** Step 2 sets the default of `spin_passes` to 32 in one commit and compares it with its parent with no agent flag. Its rule is in `plan/work-packages.yaml` (TRN-41). The runs at 105,000 to 120,000 at the winner give the overload of the cause item.
- **QA-06 waits.** Its published run comes after step 3, once its runner can produce three runs plus one and detect a fall on the server side.
