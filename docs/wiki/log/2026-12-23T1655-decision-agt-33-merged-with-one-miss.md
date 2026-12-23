## [2026-12-23] decision | AGT-33 merges with one missed figure: throughput with 16 flows is 0.89 of the glibc build

- **The miss.** The rule asked every step of the throughput ladder for 0.98 of the glibc build. With 16 flows the shipped build with jemalloc moved 14.98, 15.05 and 15.00 Gbit/s, and the glibc build 16.80, 17.06 and 16.68. With 64 and 256 flows it moved 17.87 to 17.92 against 17.62 to 17.89. The bound does not move, and the row stays a miss.
- **The cause is not the allocator.** The glibc build with jemalloc preloaded moved 16.83. In a profile with 16 flows `memcpy` of musl takes 24.5% of all samples of the shipped build, and no user symbol of the glibc build is above 3%.
- **Why it merges.** The build that main ships today moves 9.30 Gbit/s in the same row, fails 98% of its sessions at 100,000 a second and does not hold 2,000,000. The new one is better in every figure and meets T1. The copy is AGT-34, after v1 by default.
- **Caveat.** 64 and 256 flows end at about 17.9 Gbit/s for both builds, which looks like the limit of the ports. The cost of the copy may be hidden there and show on a faster link. Not verified.
- **Kernel backend.** No session failed. "Every second at 0.99 of the level" is void, because the glibc build misses it too (0.88 to 0.94 in both). One server second of 18,743 with the next at 181,370 is a late snapshot: the client side shows no dip. The client p99.9 was 5.7, 8.8 and 1.6 ms against 1.5, 1.5 and 2.1; three runs state nothing, and an issue asks for six pairs with a third arm.
- **Overload.** 315 sessions failed in one of three runs with the step of 3 times 220,000, within the overload and not in the steady part.
- **For the record of QA-17.** Nothing that changes the hot path of the shipped binary merges between that record and the tag of v1. The owner is told the 16 flow row before he signs, and may ask for AGT-34 first.

## Shared page notes

none
