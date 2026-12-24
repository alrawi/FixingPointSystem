## [2026-12-24] decision | The owner signs off Gate 3 on the record of the shipped build, and AGT-34 comes after v1

- The owner on 2026-12-24: "gate3 good to go, fixed after". He was told before that throughput with 16 flows is about 10% below the glibc build, and that T1 is met.
- Gate 3 is signed off on the [second record](https://github.com/alrawi/FixingPointSystem/tree/main/tests/gates/gate3/results/2026-12-23-fps-qa06-shipped-build) at commit `5154aeee`, of the build that ships. The sign-off of 2026-12-23 was on a build that does not.
- AGT-34, the copy of memory in the shipped build, comes after the tag of v1.
- The tag of v1 is the owner's. Until then nothing merges that changes the hot path of the shipped binary. At the tag the hash of the release file is recorded and the small profile runs on that file.

## Shared page notes

none
