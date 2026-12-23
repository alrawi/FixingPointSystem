## [2026-12-23] decision | The shipped agent does not reach T1, jemalloc repairs it, and the T1 stage of Gate 3 runs again on the shipped build

- **Finding.** The T1 stage of the run of record of Gate 3 measured the glibc build of the agent. The release, the image and the container ship a static musl build. At 100,000 new sessions a second for 120 s on fps-qa06 the shipped build completed about 50 sessions a second and failed 98% in three of three runs, and at 2,000,000 concurrent sessions it held 609,999 at its lowest. The glibc build and the static build with jemalloc completed all sessions (issue #915).
- **How it was found.** A diagnostic of bug #815 showed that the glibc build keeps its memory after an overload. The vetting of the repair compared the build that ships with the build that is measured. No review of the gate had compared them.
- **What it means for Gate 3.** The record of 2026-12-23 stays as it is and is correct for the glibc build that `t1.sh` built. It does not show that the shipped agent reaches T1. The owner signed off without that fact and was told on 2026-12-23. Of the other stages, `images` boots the static build in the image, and `multiagent` runs a debug build of the host; they check what a run does and give no figure of T1. The published figures of `bench/qa06` are all of the glibc build too and get a note, not a new value. Gates 1 and 2 are not run again: their criteria are functional and none is a rate, and they ran debug builds of the host.
- **Decision.** jemalloc becomes the allocator of the agent binary on x86_64 Linux, and the benchmarks and the gate measure the shipped build (AGT-33). The rule for the figures was written before the steady figures were read. QA-17 then runs the T1 stage and the multi agent stage again on the shipped build, and the owner gets the new record to sign. Until he answers, the wiki shows that Gate 3 runs again. v1 is not tagged before that. QA-07 stays closed: it met its acceptance, which asked for the wrong build.
- **Closed with it.** Bug #815: falls at 140,000 and 186,340 return, six of six. A second fall at 220,000 is bug #915 and is part of AGT-33.

## Shared page notes

none
