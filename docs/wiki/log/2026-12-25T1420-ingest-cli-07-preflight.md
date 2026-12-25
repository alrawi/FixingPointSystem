## [2026-12-25] ingest | CLI-07 fps preflight tells a blocked path from a missing setup

`fps preflight TEST.yaml` runs a 5 second copy of a test and says for each scenario whether its traffic gets through (exit 0), is blocked (1), or whether the setup is missing something (2). [CLI](../CLI.md#preflight) has the table of findings. The text report of a run on more than one agent adds the roles and the sessions that arrived and finished at the servers.

### Shared page notes

- `Operations.md` or the page Two-Machines of QA-19, before the first full run, add: "Run `fps preflight TEST.yaml` first. It takes about ten seconds and tells a blocked path from a missing setup ([CLI](CLI.md#preflight))."
- `modules/AGENTS.md` and `Module-Development.md`: no change.
- CI: the end to end test `TestModulePreflight` needs an agent of the checkout, so it runs in the job `module-loop` through its `-run '^TestModule'`, which this package relies on for its name.

### Findings

- The API gives no cause when an agent fails after the start of a run, for example when another program holds a server port: the agent only logs it. Preflight then names the usual cause, the computer, and `ss -lntup`.
- A run of two agents that fails at its start reads `degraded`, although no agent ran.
- The metric view `scenario` cannot tell two mix entries of one scenario apart.
- On a TCP scenario, a device that drops everything from the servers looks like one that drops everything: the server accepts no connection.
- The metric view and the report sum `sessions.failed` over `reason`. Preflight reads the reasons through labeled criteria that cannot fail; a `reason` breakdown in the API would replace that.
