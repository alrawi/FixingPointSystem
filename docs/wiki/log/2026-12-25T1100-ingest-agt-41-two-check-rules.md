## [2026-12-25] ingest | AGT-41 two more rules for the module check

`fps-agent module check` has the rules `default-not-used` and `literal-backslash`. [Agent](../Agent.md#module-check) describes them. The first party modules and the template have no finding of either.

`default-not-used` is narrower than the package text says. A warning for every scenario whose value differs from the default gives 43 findings in `dns`, `hls`, `http1`, `http2`, `imap`, `mqtt`, and `smtp`, all of scenarios that differ on purpose, such as a port of their own. The rule therefore warns when no scenario has the default. It misses a module where one of several scenarios differs by mistake.

### Shared page notes

`docs/wiki/Module-Development.md`, two rows for the table of rules in "## Check":

| Rule | Level | What is wrong | What to do instead |
|---|---|---|---|
| `default-not-used` | warning | The `default` of a parameter is the value under `vars` of no scenario, and a run uses the value under `vars`, never the default. | Give `default` and `vars` the same value, or remove `default`. |
| `literal-backslash` | warning | A `send` or a `pattern` holds a backslash followed by r or n, which goes on the wire as those two characters. | Write the text in double quotes, where YAML reads \r\n as CR LF. |
