## [2026-12-25] decision | One test with the clients on one machine and the servers on another

The owner took this into version 1.1 on 2026-12-25. It is how people test a firewall that stands between two machines, and v1.0.0 needs two runs with `--side` for it.

**The form.** A user writes the two locations, for example `agent-a/eth1` and `agent-b/eth1`, and no new key. The plan of a client agent names the server pool with a slice of count 0, the form that #904 discussed. Eight packages: CON-41, CTL-62, CTL-63, AGT-39, AGT-40, CLI-07, QA-19 and UI-11.

**Limits in 1.1.** Only the kernel backend can do it, because the AF_XDP backend holds both sides in one process. One machine with two ports drives a device between them at full speed as before. The agent checks addresses and routes and prints the command that repairs them, and it changes nothing on the host. The limit of 10 ms between the clocks stays the default and becomes a setting. A device that translates destination addresses has no syntax yet.

A device that blocks everything gives a failed verdict and no error. The report says how many sessions arrived at the servers.

## Shared page notes

none
