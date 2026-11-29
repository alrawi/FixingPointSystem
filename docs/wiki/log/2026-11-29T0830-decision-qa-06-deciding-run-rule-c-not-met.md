## [2026-11-29] decision | QA-06 run of 2026-11-29: the owner's rule is not met on session rate; TRN-31 held; TRN-41

Vetted by Fable 5.2 under D13, on the coordinator's figures (the result files are not yet committed).

- **Rule C: not met, and not mixed.**
  - Met: concurrency is equal (308,442), throughput is 20.82 Gbit/s with handoff_dropped 0, and no AF_XDP level ended from a signal.
  - Not met: session rate. AF_XDP passed 90k (3 of 3), against the kernel's 100k (3 of 3, top of the ladder) and 110k/115k (at least 2 of 3).
  - Over 120 s, AF_XDP at 90k gave 33,019/s with 63% failed; the kernel held 100k with 0 failed.
  - TRN-31 stays held, and the owner gets no question.
- **Comparison point.** The level passed in every repeat with no signal exit, for both backends. The kernel's 121k is no result (bug #772).
- **Next.** TRN-41 (new), bug #772 and QA-06 round 4, then a new deciding run. TRN-31 depends on TRN-41.
- **QA-06 stays open.** The three directories are published as interim. It closes on the first full run after round 4 and bug #772.
- **What makes the next run mixed:**
  - the ratio straddles 0.90 across the repeats;
  - or the kernel level is bounded by a bug or by memory while AF_XDP is within 10%;
  - or TRN-41 shows the rest is the price of copy mode.
