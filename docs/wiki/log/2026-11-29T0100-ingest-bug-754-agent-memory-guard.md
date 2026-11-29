## [2026-11-29] ingest | #754 the agent is killed at overload in QA-06: memory guard

Evidence (local veth pair, release build, 2 vCPU; guest dmesg per the coordinator: 22 OOM kills of fps-agent at 15.5 GB, kernel arm pairs at 7.5 to 8.9 GB): a held session costs 72 KiB per side on the kernel backend and 150 KiB for both sides on AF_XDP. massif puts 64 KiB of each side in `Session::expect` of `fps-interp`, which zero fills `DISCARD_CHUNK` before it waits for the bytes. AF_XDP at 30,000 sessions/s on 2 vCPU grew to 5.4 GB in 6 s and was OOM killed in the sandbox cgroup, which reproduces the guest kills. Remedy in the AGT paths: `memory.rs`, a guard in front of the TCP transport of both backends with a ceiling from the available memory and a pressure brake. A refusal is a failed session, is counted, and makes the verdict fail. Guest run of the first version still OOM killed (see the handoff): the budget was too thin and a closed loop started every ask at once. The second version budgets 7/8 of the available memory less 256 MiB and caps the open sessions of a closed loop at the ceiling, counting the sessions never started.

### Shared page notes

- **Metric catalog (CON package):** add a failure reason `resource_limit` (or `memory_guard`) to `contracts/metrics/catalog.yaml`, so refusals stop being `internal`. The guard maps to `internal` until then.
- **fps-interp (INT owner):** replace the 64 KiB zero filled `scratch` of `expect bytes` with a small buffer that grows only when a read fills it, or read into the spare capacity of `rbuf`. This is the main memory per held session, and the change is what carries 400,000 held sessions on 16 GiB.
- **Testing page:** add `engine/fps-agent/tests/memory_guard.rs` (no root): an open loop overload with a one side ceiling ends with exit class fail, a counted refusal, and a final snapshot.
- **Runner (QA):** `bench/qa06/qa06.py` takes `max(codes.values())` as `exit_code`, which hides a signal death behind a 0 or 1. Use the code with the largest absolute value, or keep both.
- **Module-Development:** no entry.
