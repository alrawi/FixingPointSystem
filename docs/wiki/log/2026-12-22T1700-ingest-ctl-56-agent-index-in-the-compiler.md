## [2026-12-22] ingest | CTL-56 the compiler gives each agent of a run its index

CTL-56 (issue #883) sets `Plan.agent_index` in `compiler.Compile` to the position of the agent in the sorted agent ids, and `multiagent.Split` refuses two plans with one index. With the agent part of bug #875 (CON-37) the agents of a run draw different streams. The plans and streams of a run on one agent do not change. The bug stays open until QA-16 proves that the agents do not send in step. The paragraph on the agent index is in [Controller](../Controller.md#test-compiler).

### Shared page notes

- none
