# AGT-32 guest acceptance, 2026-11-30

These runs are on fps-qa06, with the agent at fc901b6d (wp/AGT-32). They use forced AF_XDP, 8 workers, the memory guard at its default, no agent flag, and `--max-extensions 0`.

| Run | Attempted | Failed | Peak live sides | Verdict | Lane CPU (vCPU, s 20–115) |
|---|---|---|---|---|---|
| 120 s at 90,000, repeat 1 | 11,028,574 | 0 | 1,353 | pass | 5.879 |
| 120 s at 90,000, repeat 2 | 11,028,574 | 0 | 768 | pass | 5.883 |
| 120 s at 90,000, repeat 3 | 11,028,574 | 0 | 786 | pass | 5.907 |
| 60 s at 100,000 | 5,853,794 | 994,987 | 334,114 | fail | |

At f52d1fe2 (`../../../fps-datapath/results/trn41/guest-2026-11-29b/`) the lane CPU of the three 120 s runs was 5.908, 5.905 and 5.900. The new runs differ by 0.5% at most, and the completed sessions are within 0.04% (11,028,574 in each new run; 11,028,574, 11,028,574 and 11,024,112 at f52d1fe2, whose repeat 3 had an event). The new figures therefore cost nothing measurable. Each 120 s run printed 125 stack second lines, one a second.

**The run at 100,000 fell into the overload event at second 41.** `a32-first.txt` shows it (the output of `engine/fps-agent/tests/host/first_mover.py`). In the steady seconds 33 to 40 each figure sits in its steady band:

| Figure | Steady band (s 33–40) | Second 41 |
|---|---|---|
| Server accept queue | 2–105 | 23,340 |
| Hub lag, longest | 5.2–7.9 ms | 26.1 ms |
| Deepest call queue of the hub | 52–71 | 1,024 (full) |
| Longest lane pass | 4,060 us | 11,849 us |
| Slow lane passes | 18–44 a second | 391 |
| Hub run queue wait | 0.26–0.31 s/s | 0.20 s/s |
| Server worker run queue wait | 1.23–1.31 s/s | 0.75 s/s |
| Lane CPU | 5.72–5.87 vCPU | 5.46 vCPU |
| Resets at a full call queue | 0 | 469 |

The thresholds of `first_mover.py` already trip in second 33, the start of the window, because the run queue waits are high at steady load. So its "first at second 33" is the threshold, not the event.

Within the one-second resolution, the lane passes (longest and slow count) and the hub lag jump in the same second as the accept queue. The run queue waits of the hub and the workers fall. That reading goes to the vetting agent (AGT-32, last acceptance item).

MAC addresses are removed.
