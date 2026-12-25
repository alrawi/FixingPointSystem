## [2026-12-25] ingest | AGT-36 fps-agent module test

`fps-agent module test DIR` runs every scenario of a module, client against server, in memory, and says why a session fails. [Agent](../Agent.md#module-test) describes it. A flow with the keyword `transport` now reports the action index of the file in its failure detail.

### Shared page notes

`docs/wiki/Module-Development.md` needs four changes.

1. Add this section after "## Check":

   ## Test

   `fps-agent module test modules/<name>` runs your scenarios with no controller, no root, and no socket. It runs the check first, then each scenario with its `vars`, then each integer parameter alone at its smallest, default, and largest value, in many sessions with different random data. Bytes that a side never read are an error, except at a side that looks for a marker in the middle of a line and hangs up. A failure names the flow, the side, the action, what it waited for, and usually the cause. The seed is printed, and `--seed N` repeats a run. `--transcript DIR` shows the bytes that each side sent. `--write-expected-bytes` writes the measured figures into `expected_bytes`. It exits with 0 for a pass, 1 for a failure, and 2 for a wrong command line, and `--json` gives the report to a program.

   A pass does not prove the protocol, because both sides have one author. A header length that no `expect` reads by can be wrong and pass. Take a capture of a run and read it with a protocol decoder, such as tshark.

2. Add to "Watch out for":

   - **A pattern takes what precedes it (AGT-36).** You see a pass although a reply is longer than its header says. `expect.pattern` consumes everything up to the pattern, surplus bytes too. Read a body with `expect.bytes`, and check the capture with a decoder.
   - **A parameter at its bound (AGT-36).** You see `parameter-bound` in `module test`, or a failure for one value only. The `minimum` or `maximum` of the manifest allows a value that the scenario or a function cannot take, such as more fetches than messages. Narrow the bound, or make the scenario handle it.
   - **A delay can pass a timeout (AGT-36).** You see `late-data`, or a rare `expect_timeout` in a run. A `lognormal` delay has a long tail. Give the `timeout_ms` of the other side room for it.

3. In "Validate", name `fps-agent module test` as the step after `fps-agent module check`.

4. A flow with `transport` and a server side does not pass the check, because the client and server profile names do not overlap, so `module test` cannot run it.

### Findings in first party modules

The command finds these faults. The modules are outside the paths of AGT-36.

- `pop3`: with `messages` below `fetches` (defaults 3 and 6), every session fails on a timeout.
- `ntp`: `poll_interval_ms` at its maximum (640000) is longer than a timeout of the server side, and every session fails.
- `ldap`: in `directory_browse` and `failed_bind`, about 0.25 percent of the sessions fail, because a `lognormal` think time of the client passes the 10 s of the server.
- `ldap`: with `size_limit` 1, every session of `directory_browse` fails with `extension_error`.
- `sip_rtp`: `rtp_port_min` 65535 overflows a `u16` in `sip_rtp.port`. A release build wraps and draws a port outside the range, and a debug build panics.
- `mqtt`, `hls`, `ftp`, `http1`, `imap`, `sip_rtp`: manifest bounds allow values that a module function refuses or that pass the buffer limit of a pattern. The command reports them as `parameter-bound`.
- `ftp`, `imap`, `pop3`, `smtp`: some `expected_bytes` differ by more than 5 percent from the measured payload.
