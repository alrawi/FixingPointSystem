# Diagnostic run, spin_passes 32, 2026-11-30 (DIAGNOSTIC, NOT A RESULT)

These are fps-qa06 runs with the agent at 1b7d4754 (AGT-32) and `--agent-flag lane-spin-passes=32`. The logs say `diagnostic 1`, and the summaries start with `DIAGNOSTIC RUN`. They are never compared or published. They are read only next to the AGT-32 runs with no flag (`engine/fps-agent/results/agt-32-guest-2026-11-30/`).

The figures are per second over seconds 20 to 115 of the 120 s runs at 90,000:

| Figure | No flag (3 runs) | Spin 32 (3 runs) |
|---|---|---|
| Lane CPU | 5.88–5.91 vCPU | 4.32–4.37 vCPU |
| Hub run queue wait | 0.30–0.31 s | 0.20–0.21 s |
| Server and client worker run queue wait | 1.21–1.22, 1.44–1.45 s | 1.22–1.24, 1.42–1.46 s |
| lock_contended | 369k–382k | 431k–433k |
| Hub busy | 0.83–0.84 s | 0.93–0.94 s |
| Slow passes | 10–14 | 0.3–1.0 |
| Longest pass (max) | 3.8–5.3 ms | 2.0–2.5 ms |

Every run at 90,000 passed with 0 failed. The 60 s run at 100,000 also passed (6,253,449, 0 failed). One such run decides nothing.
