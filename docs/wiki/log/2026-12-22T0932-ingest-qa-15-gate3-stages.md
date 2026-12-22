## [2026-12-22] ingest | QA-15: Gate 3 suite, the report and the stages that need no reference host

`tests/gates/gate3/` has `run.sh`, the report, the stages `multiagent`, `images`, and `ui`, and the negative proofs. Every report says NOT A GATE RESULT. The [Gates](../Gates.md) page has a Gate 3 section.

- **The open risk did not show a fault.** One `POST /v1/runs` on three real agents with the kernel backend completed and passed on a 2 vCPU sandbox: 2,130 sessions attempted and succeeded, 710 on each agent, and the run's sessions and bytes equal the sum of the final counters that the agents sent. No bug was filed.
- **One run with `--side both` keeps each session inside its agent.** The compiler gives every agent a slice of each host pool, so its clients talk to its own servers. The stage therefore records the loopback of each namespace, and nothing of such a run crosses a device under test.
- **The final counters of an agent are on the wire.** With `insecure_plain_grpc`, `agent_finals.py` decodes them from a capture of the control traffic, so the totals check does not compare the controller with itself.

### Shared page notes

none
