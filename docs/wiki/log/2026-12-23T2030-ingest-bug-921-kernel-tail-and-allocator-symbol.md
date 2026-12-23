## [2026-12-23] ingest | Bug #921 closed with no difference, and the check of the allocator reads the binary

- Six rounds of three builds at `5154aeee` on fps-qa06, kernel backend, 100,000 new sessions a second for 120 s. The client p99.9 of the shipped build is above that of the glibc build with the system allocator in two of six rounds, and the highest value (25.1 ms) is of the glibc build. No session failed in 18 runs. The tails belong to the kernel backend on this host; their cause was not looked for.
- The builds of that session showed a better check for #927: an agent without `#[global_allocator]` holds no symbol `_rjem_malloc`, because the linker drops it. `shipped-agent` and `release.yml` read the symbol from the binary, before `strip`. This replaces the check of the source line.

## Shared page notes

none
