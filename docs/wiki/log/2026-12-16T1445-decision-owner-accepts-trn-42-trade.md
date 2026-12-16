## [2026-12-16] decision | Owner accepts the TRN-42 trade for the lane sleep

The owner answered the question that the vetting of 2026-12-14 (`2026-12-14T0530-decision-trn-41-step-4-returned.md`) left to him: a client p99 up to 10% above main at a middle rate is accepted for a median at least 10% lower at the same level.

- TRN-42 is created with the stub of that vetting: one guest session with the rule in the plan before it runs; arms A (main) and B (#812 rebased, lane timer slack 1 ns, no flag) and any new candidate; three rotating rounds of 60 s at 5,000, 15,000, 30,000, 45,000, 60,000 and 100,000 and 120 s at 90,000; for the arm that would merge, the ladder of 3 x 60 s at 105,000 to 140,000 and the throughput row twice alternating with A.
- The bars change by the owner's decision: at a middle level the client p99 of B may be up to 10% above A when its client p50 there is at least 10% below A. The other bars of the method items stand (no lower completed rate, no failed session, no fall, no hub reset at a full queue, the ladder and the throughput row hold).
- The plan entry for TRN-42 is written and vetted in the next coordinator session; #812 stays open and is rebased then.
