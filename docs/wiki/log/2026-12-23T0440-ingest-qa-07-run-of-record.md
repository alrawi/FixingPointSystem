## [2026-12-23] ingest | QA-07: the run of record of Gate 3 passes at main 79a805c8; it waits for the owner's sign-off

Stage `t1` ran its gate profile on fps-qa06, the reference host, and `multiagent`, `images` and `ui` come from workflow run 51213587048, the push of the same commit. All 46 checks pass, and the joined report is the first that is a gate result. Files and readings: `tests/gates/gate3/results/2026-12-23-fps-qa06-record/`.

- **Tier T1.** 17.78, 17.78 and 17.79 Gbit/s with both directions added; 100,000 new sessions a second held for 120, 120, 120 and 600 s; 2,000,000 sessions held in three of three; no failed session; steal at most 0.04%; every run at its first attempt.
- **Small profile.** It passed on fps-qa06 just before, at the same commit, and says NOT A GATE RESULT.
- **Vetted.** The vetting agent recomputed every value of the four stages from the raw files and found no difference in a number. Its caveats are in the README of the results.
- **Identifying data.** The committed files have no login name, home directory, CPU model, bus address or firmware string. The host name stays, because the gate compares it with the plan.
- **Still open in QA-07.** The sign-off of the owner.
