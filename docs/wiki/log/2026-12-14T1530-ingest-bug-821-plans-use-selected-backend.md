## [2026-12-14] ingest | Bug #821: plans use the backend that the agent selected

`runs.Orchestrator.compile` and `multiagent.Coordinator.Start` built the compiler inventory from the first known entry of an agent's `backends`, which is always `kernel`, and ignored `Capabilities.selected_backend`. Once TRN-31 (PR #820) makes AF_XDP the default where it can run, an unforced agent that selected af_xdp received a kernel plan and failed at prepare with `the plan asks for backend kernel, and this agent runs af_xdp`. The CTL-53 entry of 2026-11-17 had flagged the same gap for `wiring.Inventory`, which CTL-54 closed; the two compile paths kept the old loop. Now `agents.SelectedBackend` holds the rule (the selected backend when known, else the first known entry of `backends`, else none), and `agents.ToAPI`, and through it `wiring.Inventory`, `compile`, and `Coordinator.Start` all use it. An agent of agent protocol 0.2.4 or earlier, which sends no selection, keeps the kernel plan. Tests: `TestPlanUsesTheSelectedBackend` in `controller/internal/runs/backend_test.go` (the prepared plan of each fake agent) and in `controller/internal/multiagent/run_test.go` (`Run.Plans`), each with an agent that selected af_xdp from `[kernel, af_xdp]` and one that selected none; both failed before the change.

### Shared page notes

- **Controller:** no change. The `wiring.Inventory` row already says the orchestrator compiles the selected backend, which is now true of both compile paths.
- **Testing page:** no entry; the tests are in existing files.
