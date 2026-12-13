## [2026-12-13] decision | TRN-41: step 2 sets the spin default to 64

The vetting agent read step 2 of round 4 on 2026-12-13 (#802, `engine/fps-datapath/results/trn41/guest-2026-12-13-s2/`).

- **32 is held.** The first A/B, 32 against 256, tripped the rule: the client p50 was 7.5 to 8.4% higher in all three pairs, and the hub was busy 0.66 to 0.67.
- **The sweep picked 64.** The vetting set a flag sweep with a pick rule fixed in advance; it picked 64 as the smaller of 64 and 128 that met the rule.
- **64 passed every session clause.** The formal A/B, 64 against 256 at `d0934edd`, passed in all nine pairs:
  - client p50 6 to 7% lower at 90,000, 17% lower at 100,000 and 1 to 4% lower at 45,000;
  - client p99 15 to 64% lower;
  - the same completed rate, and no fall.
- **The hub clause is set aside.** Both arms are at 0.60 or above at 90,000 (0.61 to 0.62 for main), so it does not separate them. The summary's hub trigger is read on the step 3 session.
- **The server-side median rose** at 90,000 and 45,000 and fell at 100,000. The README explains why.
- **No overload was found.** The ladders at 256 and 32 held 105,000 to 120,000 with no fall. One warm-up overflow of the hub's queue at 120,000 (6,225 resets, all accounted for by the hub) belongs to the cause item.

Decision: 64 merges. Step 3 compares change 3 (#804, without 3b part 1, which had no measured effect) with main at 64, together with an arm at 128. Its runs and its rule are in `plan/work-packages.yaml`.
