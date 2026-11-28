## [2026-11-28] decision | QA-06 first full run: TRN-31 deferred to the owner; TRN-39 and TRN-40

The vetting agent decided this under D13 on 2026-11-28. It read the first full run of both backends on the guest fps-qa06 (8 vCPUs, virtio_net, native XDP in copy mode, main with AGT-31).

**The result is mixed:**
- **Throughput:** AF_XDP is at 0.30 of the kernel with 8 workers, and 0.24 with one. That is behind.
- **Session rate:** 0.98, a tie at the 50k rung.
- **Concurrency:** AF_XDP held 100k, and the kernel arm failed for setup reasons.
- TLS is a Spike S2 proposal and outside the rule.

Under TRN-31's owner action, the flip goes to the owner and is not dispatched. The owner is asked to choose between three options, and the vetting agent recommends C:
- **A:** keep the rule as written;
- **B:** switch now;
- **C:** hold, fix, measure again, then switch under a restated rule.

**QA-06 stays open.** The run is published as an interim result under `bench/qa06/results/`, not `bench/baselines/`. New acceptance items:
- no cell from a level that failed for setup reasons;
- a signal death never counts as a pass;
- the server-namespace sysctls are recorded;
- ladders fine enough that no row reads 0;
- three repetitions;
- one 120 s run per backend.

**New packages:**
- **TRN-39:** no frame lost between lanes under bulk load, plus the socket kernel counters. It is a package, not a bug.
- **TRN-40:** AF_XDP bulk throughput on a virtio guest, after TRN-19 and TRN-39. It is not on TRN-31's path unless the owner picks A.

A bug was filed for the agents killed at overload.

**Owner answer (2026-11-28): option C.** TRN-31 now depends on TRN-39. Its owner action states the restated rule. The flip proceeds when a new QA-06 run, with the kernel arm repaired, shows all of:
- AF_XDP within 10% of the kernel or better on session rate and on concurrency;
- AF_XDP throughput of at least 10 Gbit/s on fps-qa06 (both directions added), with no frames dropped between lanes;
- no AF_XDP level ending with a killed agent (bug #754).

The throughput gap is then accepted and documented, and the kernel backend is recommended for bulk throughput on virtio. The vetting agent decides the new run under this rule.
