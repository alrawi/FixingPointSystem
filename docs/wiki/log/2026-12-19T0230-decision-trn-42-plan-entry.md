## [2026-12-19] decision | TRN-42: the plan entry and its rule, written before the session

The owner accepted on 2026-12-16 the trade that the vetting of 2026-12-14 left to him (log 2026-12-16T1445). This entry adds TRN-42 to `plan/work-packages.yaml` with the stub of that vetting and the rule of the session, so the rule is in the plan before the session runs.

- Arms A (main) and B (#812 rebased, no flag); any new candidate is named in the plan before the session.
- Three rotating rounds of 60 s at 5,000, 15,000, 30,000, 45,000, 60,000 and 100,000 and 120 s at 90,000; for the arm that would merge, 3 x 60 s at 105,000, 115,000, 125,000 and 140,000 and the throughput row twice, alternating with A.
- The owner's trade is clause (2) of the rule: at a middle level the client p99 may be up to 10% above A when the client p50 there is at least 10% below A, and no round may exceed +10% on p99. The other bars of the TRN-41 method items stand as clauses (3) to (5).
- The session runs on the virtio ports at 8 vCPUs, the shape of every figure of TRN-41, before the guest's vCPUs change. The physical E810 ports passed through to fps-qa06 on 2026-12-16 are used by their own sessions and not by this comparison.
