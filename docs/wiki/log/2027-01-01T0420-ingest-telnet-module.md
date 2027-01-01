## [2027-01-01] ingest | The telnet module

- New module `telnet` with the scenarios `shell_session`, `router_console`, and `login_failed`. The owner asked for Telnet on 2026-12-31.
- Each keystroke is one packet and comes back, except for the password, which is the trait that a device knows Telnet by.
- The engine has no loop that ends at a byte, so both sides read the lengths of the lines from the parameters. An action that reads until a byte and runs a block for each byte before it would let the lengths vary. It needs a contract change and waits for a second module that needs it.
- The module joins the realism job, the AF_XDP module job, and the release by its directory. `mk/mod-telnet.mk` and the workflow `mod-telnet` are new.
- Updated [Modules](../Modules.md) and the README of the repository.

### Shared page notes

- None.
