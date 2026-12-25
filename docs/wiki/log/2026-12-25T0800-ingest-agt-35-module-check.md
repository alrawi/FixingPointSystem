## [2026-12-25] ingest | AGT-35 fps-agent module check

`fps-agent module check DIR` loads and compiles a module with the loader of a run and applies eight rules with stable identifiers. [Agent](../Agent.md#module-check) describes it. The agent now reads the `version` of a manifest as YAML, so a comment on its line no longer refuses a run.

### Shared page notes

`docs/wiki/Module-Development.md` needs five changes.

1. In "The manifest", replace the bullet "**The version line.**" with:

   - **The version line.** The agent reads the top level `version` as YAML (AGT-35), so quotes and a comment on its line are no part of the version.

2. In the bullet "**Parameters name variables.**", add at the end: `fps-agent module check` reports a parameter that names no `vars` entry of any scenario. A parameter that names a variable of some scenarios only is correct, and a test sets it only on a mix entry of one of those.

3. Add this section before "## Validate":

   ## Check

   `fps-agent module check modules/<name>` loads and compiles your module as a run does and reports what would fail, with no controller and no Python. It reads the modules of `requires` from the directory beside your module, or from `--modules DIR`. Run it after every edit. It exits with 0 for a clean module or warnings, 1 for an error, and 2 for a wrong command line, and `--json` gives the findings to a program.

   | Rule | Level | What is wrong | What to do instead |
   |---|---|---|---|
   | `load-error` | error | The loader of a run refuses the module. | Correct the place that the message names. |
   | `missing-module` | error | A module that `requires` names is not there, so its calls cannot be checked. | Pass --modules DIR with the directory that holds the required module. |
   | `missing-scenario-file` | error | The manifest lists a scenario file that does not exist. | Create the file, or remove its line from `scenarios`. |
   | `pattern-placeholder` | error | `expect.pattern` holds a {{ }} placeholder, but a pattern is literal text, so the session waits for the braces. | Use `expect.bytes` with a template when the length is known, or a literal pattern such as "\r\n". |
   | `unknown-parameter` | error | A parameter of the manifest names no variable of any scenario, so a run that sets it is refused. | Give the parameter the name of a `vars` entry, or remove it from `parameters`. |
   | `function-not-run` | error | A scenario calls a template function that no agent runs for this module, so the session fails. | Use the core functions such as fill() and hex(), or ship the function in the extension.wasm of this module. |
   | `other-side-variable` | warning | A side reads a variable that only the other side sets, and the two sides share no variables in a run. | Set the variable on this side too, from its own `last`, or give both sides the value as a parameter. |
   | `missing-expected-bytes` | warning | A scenario has no entry in `expected_bytes`, so a test with a byte objective cannot use it. | Add the scenario under `expected_bytes` with the payload bytes of one session, both directions together. |

   A clean check does not prove the protocol. It runs nothing, so a wrong length or a wrong `expected_bytes` value still passes.

4. Add to "Watch out for":

   - **A pattern is literal text (AGT-35).** You see `expect_timeout` in every session, although the module validates and installs. A `{{ }}` placeholder in `expect.pattern` is not rendered, so the session waits for the braces. Use `expect.bytes` with a template, or a literal pattern, and run `fps-agent module check`.
   - **Each side has its own variables (AGT-35).** You see a reply that carries the value under `vars` instead of the one that the other side chose, or `template_error` when `vars` has none. The client and the server share no variables. Read the value from `last` with `set` on the side that needs it, and run `fps-agent module check`, which warns about such a read.

5. In "Gaps", delete item 9, "**The agent reads `version` by line.**", and renumber the items after it. AGT-35 closes it.
