## [2026-12-25] ingest | MOD-33 The module guide for agents of other developers

- `modules/AGENTS.md` is the page that an author with a download reads, 1,500 words at most. `fps module guide` prints it from a copy inside `fps`, and `fps module new` writes a short `AGENTS.md` that points to it. [Module Development](../Module-Development.md) is now the reference and starts with a table from each rule of the check to its section.
- The template has a second scenario, `length_prefix`, in which each side reads by the length that came. A length that is wrong by one then fails `fps module test`. In the first trial such a length passed every check.
- `set` followed by a count reads `64\r\n` as 64, because the engine trims white space around a number. The template and the guide rest on this. `contracts/README.md` does not say it yet.
- A module of another developer can call `ftp.length`, `ftp.number`, `smb2.add`, `smb2.message_length`, `dns.tcp_length`, and `mqtt.varint` through `requires`. With them a length can follow a message in every form that we tried: text, 2 and 4 bytes big endian, and lengths that count a header.
- `cli/e2e/guide_test.go` runs every command block of the guide against a real controller and a real agent, decodes the captures with tshark from 1 byte to 1 MiB, compares the table of rules with `module check --rules`, and checks the anchors. It found one link of Module-Development.md that led nowhere.
- Known problems found on the way are in [Watch out for](../Module-Development.md#watch-out-for): the `default` of a parameter has no effect in a run, a capture of the agent cuts a session after 1 MiB and does not say so, tshark shows a wrong length without an error, and single quotes send a backslash.

## Shared page notes

**`README.md`**, table "Repository layout", row of `modules/`: "One directory for each module. To write one of your own, read `modules/AGENTS.md`, which `fps module guide` prints; it starts from `modules/_template/`."

**`AGENTS.md`** (root), first section: "If you write a module with a download of a release and do not develop this repository, read `modules/AGENTS.md` instead."

**`contracts/README.md`**, Variables across `after`, after "Text that spells a number, such as `03`, still reads as that number where one is asked for": "White space around it does not matter there, so `64\r\n`, which an `expect` with a pattern consumed, is the count 64."

**Workflows** (the coordinator changes them):

- `mod-template.yml` needs no change: `lint-mod-template` checks both scenarios.
- `cli-go.yml`, paths of `push` and `pull_request`: add `modules/AGENTS.md`, `modules/_template/**`, and `docs/wiki/Module-Development.md`, so that a stale copy or a dead anchor shows on the pull request that makes it.
- A job that builds the agent, for `TestModuleLoop` (CLI-06) and the tests of this package: `cargo build --release -p fps-agent`, `tools/ci/apt-install.sh tshark tcpdump`, then in `cli/`: `FPS_E2E_AGENT=<target>/release/fps-agent FPS_REQUIRE_AGENT=1 FPS_REQUIRE_MODULE_TEST=1 FPS_REQUIRE_DECODER=1 go test -count=1 -v -run '^TestModule' ./e2e/`. The user of the job needs `sudo` without a password for tcpdump. It takes about one minute after the build.
