## [2026-12-25] ingest | QA-19 A test on two machines through a kernel firewall

`tests/gates/split/run.sh` runs one test over two agents with nftables between them, every first party scenario once, and, in CI, the commands of the new page [Two Machines](../Two-Machines.md) (`guide.sh`, with `fps setup` on the runner). Workflow `qa-split.yml`.

### Found

- Bug #1006: when the servers' computer has no route to the clients and a default route through another network, the answers go around the device under test, and `fps preflight` and the run both report success (case `noway-default`). The page's `unreachable` route prevents it.
- `strike/conn_churn` fails on one computer and on two: no session finishes on the server side (`tests/gates/split/scenarios.tsv`).
- Bug #1007: the wait after the load is fixed at 10 seconds, so `hls`, `ntp` poll scenarios and `mqtt/keepalive` fail a full run with their default parameters.
- A second agent takes an edit of `controller.yaml`, a token, two copied files, and a long command that runs in the foreground.

### Shared page notes

- `docs/wiki/Home.md`, add in the list of pages: `- [Two Machines](Two-Machines.md): test a firewall with two computers, from the cables to the report.`
- `docs/wiki/_Sidebar.md`, add: `- [Two Machines](Two-Machines)`
- `docs/wiki/Operations.md` or `Testing.md`: the workflow `qa-split.yml` runs `tests/gates/split/run.sh` on hosted runners.
