# CON-43 Site names

Contract. Scenario contract `contracts/schemas/scenario.schema.json` and `contracts/README.md` from v0.6 to v0.7, and the agent protocol from 0.2.14 to 0.2.15 (comments only). Additive. Issue #1058.

Problem. Every session of a scenario asked for one host name, and the name in the TLS handshake was fixed text that no parameter reached. A device that filters by name saw one name. A capture of another generator shows many names, and a lookup of each before the connection.

## What changes

| Place | Change |
|---|---|
| `tls_upgrade.server_name`, `transport.server_name` | A template. Text without a placeholder keeps its meaning |
| `session.server_ip` | New. The address of the server of the connection, for the answer of a DNS server that names its own address |
| `pick(list)` | New core function. One name of a list, with ranges such as `www[1-40].example.test` |

## Why this shape

- The name comes first and the address follows, as in a real client. The other order, a name made from the address, would tie the number of names to the number of servers.
- The agent issues one certificate before the run, as now, so a handshake costs what it did. The names come from the scenario, and a range becomes a wildcard.
- No scenario that exists changes. A new function in the catalog of a module would make older agents refuse the whole module, so the functions are in the core.

## Compatibility

A scenario that was valid stays valid and renders the same bytes. An older agent refuses `pick()` and `session.server_ip` itself, but sends a template in `server_name` as it stands. The controller therefore refuses the test with `ErrAgentTooOld` when an agent reports an `engine_api` below 0.2.15.

## Consumers

- **Engine.** `fps-flow`, `fps-interp` (`Opener::server_ip`), the openers of `fps-runtime`, `fps-agent`, and `fps-backend-kernel`, and the certificate names of `fps-agent`.
- **Controller.** The checks of the registry and `SiteNamesEngineAPI` of the compiler.
- **Modules.** The module `web`.
