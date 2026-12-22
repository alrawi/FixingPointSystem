## [2026-12-22] ingest | QA-14: concurrency levels open at 100,000 sessions a second and count only when the server side holds them

`bench/qa06` gives every concurrency level its own ramp (the level over 100,000, at least `--ramp`), reads `held_low`, the seconds to held and the share started at the end of the ramp, and adds the rungs 800,000, 1,600,000 and 2,000,000. The engine does not change. The Benchmarks page says how a level opens and what counts as held. The guest session of the package has not run, and the pull request stays unmerged until the vetting agent has read it.

Tried on the raw lines of the TRN-46 session of 2026-12-21 (fixed ramp of 3 s): 2,000,000 reads as not held (server gauge 1,559,606 at second 10, lowest 714,511 in the window, 19.0% started at the first steady line), 1,000,000 as not held (822,198 and 49.3%), and 484,000 as held (484,000 and 99.9%).

### Shared page notes

- `bench/README.md`, the QA-06 suite (outside the paths of QA-14): add "`--concurrency-open-rate N` (default 100,000, 0 for the fixed ramp of `--ramp`): a concurrency level ramps for the level over N seconds, at least `--ramp`; it passes only when the server side holds 99.9% of it through the steady phase after its first 2 s and it is offer bound when the client had started less than 97% of what its ramp asked one second before the first steady snapshot. See the Benchmarks page."
