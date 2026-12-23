# Note of 2026-12-23: these figures are of a glibc build

Every result in this directory up to 2026-12-23 was measured with an agent built by `cargo build --release`, which links glibc. The agent that ships in the release, the image and the container is a static musl build. On 2026-12-23 that build did not reach tier T1 on fps-qa06: it held 40,000 new sessions a second, failed 98% of its sessions at 100,000, and did not hold 2,000,000 concurrent sessions ([#915](https://github.com/alrawi/FixingPointSystem/issues/915)). AGT-33 gives the shipped agent another allocator, and since then `bench/qa06` and the T1 stage of Gate 3 measure the shipped build and name it in their records.

The files stay as they were measured. A result with no line on the target of the agent is of a glibc build.
