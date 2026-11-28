## [2026-11-28] decision | Decision record 0014: update after SPK-05

- The vetting agent amended decision record 0014 under D13 (issue #742) with a dated section, "Update after SPK-05". The record's order, decision D1, and the tier targets are unchanged, and neither open question for the owner is answered.
- The smoltcp fallback of item 3 is verified as a mechanism (one socket per set, driven by our own flow table and timer wheel). Its memory per socket (about 4.0 KB at 1 KiB buffers, against 229 B for the own stack) and its cost at the T1 socket count are not.
- Before TRN-12 could switch to the fallback, a package measures the memory per socket with T1 buffers and returns to the vetting agent. If that bears on the 2,000,000 session target, the switch goes to the owner with open question 2.
- The worker's suggested text was rejected as written: it left out that the cost grows with connections, gave the memory figure without its buffer size, and rewrote item 3 in place.

### Shared page notes

None.
