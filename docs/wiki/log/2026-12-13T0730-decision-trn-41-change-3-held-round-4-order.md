## [2026-12-13] decision | TRN-41: change 3 held, round 4 goes on with the first event times and the spin default

The vetting agent read the guest A/B of round 4, change 3 (PR #798, `engine/fps-datapath/results/trn41/guest-2026-12-13-c3/` on its branch) on 2026-12-13.

- **The lock figures moved as planned.** Pass lock calls fell from 9.3M to 0.44M a second, the pass hold from 2.0 to 1.33 s a second, and the hub's busy time from 0.58 to 0.49. Throughput was within 1%.
- **The sessions did not get faster.** The client p99 was 7.2% and 9.4% above the parent in pairs 1 and 2, so the method item's bar is tripped. The client mean was 5 to 6% higher and the server mean 9 to 11% higher.
- **Lane sleeps are not the cause.** The lanes slept 15% more often with change 3. A diagnostic run with `lane-spin-passes=352` made them sleep less often than the parent's, at the same lane CPU, and the sessions were slower still (client mean +13%).
- **Worker cost is the likely cause.** The worker CPU per session rose 8 to 10% in every run with change 3 (15.6–16.4 µs to 17.1–17.5 µs). Lock contention per call fell and the wait per call stayed flat. The likely site is `Inner::publish`, which every caller now runs at each unlock with the mutex held.
- **Guest kernel.** 7.0.0-44-generic, with lazy preemption.

Decision:
- Change 3 is not merged and not dropped. It returns, unchanged, after the default of `spin_passes` is settled. All the earlier logs show the default of 256 slower at the tail than 32, and the budget counts passes, so every cheaper pass is confounded with spin time.
- The round 4 order in `plan/work-packages.yaml` (TRN-41) is now:
  1. the commit of first event times at the head of main, then its 18 runs of 60 s at 100,000;
  2. the spin default compared at 256 and 32;
  3. change 3 again;
  4. a change 3b only if step 3 trips the bar;
  5. the cheaper empty pass;
  6. the SYN timeout.
