## [2026-12-23] ingest | QA-17: Gate 3 passes on the build that ships, 46 of 46 checks, and waits for the owner

- The [run of record](https://github.com/alrawi/FixingPointSystem/tree/main/tests/gates/gate3/results/2026-12-23-fps-qa06-shipped-build) is of commit `5154aeee` with the static musl agent and jemalloc: 17.85 to 17.98 Gbit/s, 100,000 new sessions a second held for three times 120 s and once 600 s, 2,000,000 concurrent sessions held in three of three, no failed session. The stages `multiagent`, `images` and `ui` come from workflow run 51397761896 of the same commit. The vetting agent recomputed it: the record stands.
- With 16 flows it moves 15.2 to 15.3 Gbit/s, about 10% less than the glibc build of the first record. T1 is met; AGT-34 carries the repair.
- Until the tag of v1 nothing merges that changes the hot path of the shipped binary. At the tag the hash of the release file is recorded and the small profile runs on that file.
- The owner's sign-off of 2026-12-23 was on the first record, of a build that did not ship. He answers on this one.

## Shared page notes

none
