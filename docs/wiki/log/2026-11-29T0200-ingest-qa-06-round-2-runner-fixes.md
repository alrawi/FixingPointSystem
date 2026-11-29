## [2026-11-29] ingest | QA-06 round 2: runner fixes after the first full run

QA-06 round 2 changed `bench/qa06/` only, from the vetting agent's list of 2026-11-28 (decision entry `2026-11-28T2359`). It publishes no result and the package stays open (Refs #569).

- The kernel arm server now starts first, outlives the longest client (40 s linger, derived), and its `ListenOverflows`, `ListenDrops`, exit code and log are recorded per level.
- A code outside 0 and 1 from any process (a signal death) fails the level, both codes are kept; the namespaces' sysctls are both recorded.
- The agent's `lane_queues` and `rx_only` are parsed, the summary prints the receive queues of each port and the lane counters.
- Ladders: finer defaults, ladders of their own for one worker, `--repeat`, `--sustain 120` (the steady mode; `--steady` keeps its meaning), `--preset trn31`, `--dry-run` with the expected runtime (about 1 h 19 min on 8 vCPU).
- `bench/qa06/publish.py OUTDIR... DEST` publishes an interim result without MAC addresses.
- `--memory-limit` is passed through to the agent, and `memory guard:` lines are recorded.

### Shared page notes

- Testing page, row `lint-qa-bench`, `test-qa-bench`: add "and `bench/qa06/publish.py`" to the list of what the QA-06 tests cover. No Module-Development.md entry: nothing here changes how a module is written.
