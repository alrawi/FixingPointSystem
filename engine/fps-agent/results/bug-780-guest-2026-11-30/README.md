# Bug #780 regression check on the guest, 2026-11-30

These runs are on fps-qa06 at main 3f47464a, which carries bug #772 (PR #778) and bug #780 (PR #782). `dmesg` shows 0 OOM lines.

**Kernel arm**, session_rate 121k, 127k, 133k and 140k, ×1. Every level fails, now with the cause named by #780:

| Level | Failed | Refused (held back by the open loop cap) |
|---|---|---|
| 121k | 188,851 | 188,565 |
| 127k | 371,080 | 266,221 |
| 133k | 408,564 | 298,586 |
| 140k | 464,380 | 334,113 |

**AF_XDP**, session_rate 90,000 for 120 s, ×1. It **fails**: 7,736,687 of 10,693,707 sessions failed. The guard refused 6,699,626 sides:
- 6,364,759 because the process grew by its budget of 12,674 MiB;
- 334,867 starts held back by the open loop cap.

Peak live was 324,669 sides, least available 2,055 MiB, and the process grew 12,682 MiB at most.

This is the overload collapse of TRN-41 at its known level: memory grows with few live sessions, as on 2026-11-29. Now the guard refuses sessions instead of the process being killed.

This main build has no `stack second` lines, because TRN-41 rounds 1 and 2 merged after it. Three runs of the same level at f52d1fe2 passed the same day (see `engine/fps-datapath/results/trn41/guest-2026-11-30/`).
