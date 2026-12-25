## [2026-12-25] ingest | MOD-33 The module guide for agents of other developers

- `modules/AGENTS.md` is the page that an author with a download reads, 1,500 words at most. `fps module guide` prints it from a copy inside `fps`, and `fps module new` writes a short `AGENTS.md` that points to it. [Module Development](../Module-Development.md) is now the reference and starts with a table from each rule of the check to its section.
- The template has a second scenario, `length_prefix`, in which each side reads by the length that came. A length that is wrong by one then fails `fps module test`. In the first trial such a length passed every check.
- `set` followed by a count reads `64\r\n` as 64, because the engine trims white space around a number. The template and the guide rest on this. `contracts/README.md` now says it, and a test in `fps-flow` holds it.
- A module of another developer can call `ftp.length`, `ftp.number`, `smb2.add`, `smb2.message_length`, `dns.tcp_length`, and `mqtt.varint` through `requires`. With them a length can follow a message in every form that we tried: text, 2 and 4 bytes big endian, and lengths that count a header.
- `cli/e2e/guide_test.go` runs every command block of the guide against a real controller and a real agent, decodes the captures with tshark from 1 byte to 1 MiB, compares the table of rules with `module check --rules`, and checks the anchors. It found one link of Module-Development.md that led nowhere.
- Known problems found on the way are in [Watch out for](../Module-Development.md#watch-out-for): the `default` of a parameter has no effect in a run (rule `default-not-used` of AGT-41), a capture of the agent cuts a session after 1 MiB and does not say so (bug #986), tshark shows a wrong length without an error, and single quotes send a backslash (rule `literal-backslash` of AGT-41).

- `README.md` and the root `AGENTS.md` send an author with a download to the guide. The workflow `module-loop` runs all tests `TestModule*` with the agent of the commit and with tshark, and a change of the guide or of the reference starts it.

## Shared page notes

none
