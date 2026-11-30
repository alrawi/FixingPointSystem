# TRN-41 round 3 on the guest, 2026-11-30

These are fps-qa06 runs with forced AF_XDP, 8 workers, the memory guard at its default, and `--max-extensions 0`:

- `trn41-c1-*`: change 1 alone (6307026c, session addresses without the stack lock), with no flag;
- `trn41-c1s32-*`: change 1 alone with `--agent-flag lane-spin-passes=32` (diagnostic);
- `trn41-lk-*`: the PR head ee2bd80a (change 1, the lock figures and the agent's lock fields), with no flag and with spin 32.

Every run passed with 0 failed, including both runs of 60 s at 100,000. One such run decides nothing.

## Change 1 against the runs before it

The figures are per second over seconds 20 to 115 of each 120 s run at 90,000. The runs before change 1 are the AGT-32 runs with no flag and the spin 32 diagnostic (`../guest-2026-11-30-spin32/`).

| | Lane CPU | Hub runq | Worker runq (server, client) | lock_contended | Hub busy | Slow passes |
|---|---|---|---|---|---|---|
| Before, no flag | 5.88–5.91 | 0.30–0.31 | 1.21–1.22, 1.44–1.45 | 369k–382k | 0.83–0.84 | 10–14 |
| Change 1, no flag | 5.72–5.81 | 0.24–0.26 | 1.28–1.31, 1.62–1.70 | 335k–366k | 0.82–0.84 | 12–31 |
| Before, spin 32 | 4.32–4.37 | 0.20–0.21 | 1.22–1.24, 1.42–1.46 | 431k–433k | 0.93–0.94 | 0.3–1.0 |
| Change 1, spin 32 | 4.35–4.39 | 0.20 | 1.27–1.28, 1.45–1.46 | 378k–384k | 0.89 | 0.5–0.9 |

Change 1 lowers `lock_contended` by about 8% with no flag and 12% with spin 32, and the hub's busy time by up to 0.05 s. The hub is still busy most of each second.

### What this comparison can and cannot say

The runs before change 1 (AGT-32) and the runs of change 1 were made in two sessions, so the table compares across sessions. Some figures moved the wrong way with no flag, in all three repeats:

| | Before, no flag | Change 1, no flag |
|---|---|---|
| Lock wait (`lock_wait_ns`, s/s) | 4.7–4.9 | 6.3–7.0 |
| Lane run queue wait (s/s) | 1.45–1.48 | 1.62–1.72 |
| Lane passes (a second) | 9.0M–9.2M | 7.9M–8.2M |

Repeat 3 of change 1 also had a pass of 17.7 ms, a hub lag of 23.7 ms and a server accept queue of 314 (the other repeats: 3.7–3.9 ms, 8.8–15.2 ms, 59–69); no other no flag run here or before has such figures. It passed with 0 failed.

The spin 32 pair is flat across the same two sessions: lock wait 7.1–7.2 before and 7.2–7.3 with change 1 (+2%), lane run queue wait 1.71–1.73 and 1.75, and passes 3.4M–3.5M and 3.4M. A diagnostic that did not change between the sessions and a no flag figure that did point to drift between the sessions (the host, or the guest's neighbors), and not to change 1: this README reads the rise of the lock wait and of the run queue wait as session drift. The fall of `lock_contended` (8% and 12%) is the one figure of change 1 that the spin 32 pair does not contradict, and it is one session against one session. Three repeats in one session do not make three sessions.

The head with the counters used 5.59 vCPU of lane CPU against 5.72–5.81 for change 1 alone, so the counters cost no measurable lane CPU. They did cost passes and contended calls, one run each: the lane made 7.30M passes a second against 7.87M–8.20M for change 1 alone (7–11% fewer), and `lock_contended` was 308k against 335k–366k (8–16% fewer). With spin 32 the head made 3.17M passes against 3.38M–3.40M (6–7% fewer) and 325k contended calls against 378k–384k (14–15% fewer). One run of the head cannot separate this from the drift above.

## Who holds the lock (head, 120 s at 90,000, no flag)

The figures are per second, summed over the 8 stacks. "Mean wait per call" divides the wait by all calls, and most calls do not wait, so it hides the cost of a call that did: "wait per contended call" divides it by the contended calls only. The mean hold is per timed hold.

| Caller | Calls | Contended | Wait | Hold | Mean wait per call | Wait per contended call | Mean hold |
|---|---|---|---|---|---|---|---|
| Lane pass | 7,300,288 | 110,203 | 0.84 s | 3.48 s | 0.12 us | 7.6 us | 9.1 us |
| Accept (the hub) | 111,947 | 45,796 | 0.70 s | 0.02 s | 6.2 us | 15.2 us | 0.19 us |
| Connect | 269,625 | 36,109 | 1.27 s | 0.03 s | 4.7 us | 35.1 us | 0.12 us |
| Session (workers) | 1,100,725 | 116,110 | 3.91 s | 0.10 s | 3.6 us | 33.6 us | 0.09 us |
| Monitor | 32 | 18 | 0.001 s | 0.001 s | 29 us | 53 us | 34 us |

- **The lane passes hold each stack about 0.44 s of every second**, and every other caller together holds it about 0.02 s. In the same second the workers' session calls wait 3.9 s, connects 1.3 s and the hub 0.7 s.
- **The hub waits about the same at every lane**: 0.077–0.090 s a second per lane, against a pass hold of 0.41–0.44 s per lane. So the hub waits for the ordinary passes of all lanes in turn, and not for a few long ones: the longest accept wait of a second (2.9 ms) is about 0.4% of the 0.70 s a second of accept wait. Spin 32 removes the long passes (longest pass hold 1.9 ms against 4.9 ms) and not the wait (0.70 s with spin 32 as well).
- **Most pass holds are short**, with a tail of a few milliseconds:
  - the longest pass hold in a second was 4.9 ms (1.9 ms with spin 32);
  - the longest hub wait was 2.9 ms;
  - the longest session wait was 5.2 ms.
- **The histogram** of the pass hold (`lk_pass_hold_b0` to `b15`) is in the stack second lines.

With spin 32 the same table gives pass holds of 3.55 s and session waits of 3.92 s: the hold pattern does not change. The figures name the lane pass as the holder of the lock.

MAC addresses are removed.
