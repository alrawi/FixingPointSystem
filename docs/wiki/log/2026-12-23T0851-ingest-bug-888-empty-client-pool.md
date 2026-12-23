## [2026-12-23] ingest | BUG-888: the compiler names no client pool that a plan does not list

A mix entry that an agent carries only for its servers kept the client pool name of the test configuration, although the agent holds no slice of that pool. `check_plans.py` and `Plan::check` of the agent both refused the plan (`unknown pool`), so the case `pinned_port` could not start on two agents. `Compile` now clears the name. An empty name reads as the default pool of the role, which does nothing without a worker rate (`contracts/README.md`, plan rule 3; [Controller](../Controller.md)). Only `pinned_port/agent-b.json` changed among the goldens. A new Rust test loads every compiler golden through `Plan::check`.

A server port pinned to one agent still compiles to a refused plan, because the clients need the prefix of the server pool. It is bug #904.

## Shared page notes

For the coordinator, in `.github/workflows/ci.yml`, job that runs `check_plans.py`, after the step "Validate example plans against the JSON mapping":

```yaml
      - name: Validate the golden plans of the compiler
        run: python tools/contracts/check_plans.py --modules contracts/examples/modules controller/internal/compiler/testdata/*/*.json
```
