# Module Development

**Write your first module with the short guide and not with this page.** `fps module guide` prints it, and in a checkout it is [`modules/AGENTS.md`](https://github.com/alrawi/FixingPointSystem/blob/main/modules/AGENTS.md). It has 1,500 words at most, and it holds the commands from an empty directory to a run that a protocol decoder has judged.

This page is the reference for a module that lives outside the project. It holds every field, action, and rule, what a third party can and cannot do today, how a module is packaged, signed, uploaded, and loaded, and the [problems that the project has already solved](#watch-out-for). Every statement names the file that it rests on, so you can check it and so a later change to that file shows which statement to update.

[Modules](Modules.md) catalogs the first party modules and is the place to look for worked examples, `modules/dns/` being the fullest. [Contracts](Contracts.md) summarizes the contracts that this page uses, and the [contracts README](https://github.com/alrawi/FixingPointSystem/blob/main/contracts/README.md) is the normative text. [SDK](SDK.md) describes the Python client of the controller REST API. A pull request that changes how a module is written updates this page in the same pull request, as the Modules section of [Coding Standards](Coding-Standards.md#modules) requires.

## From a rule to its section

`fps module check` names the rule of each finding. `fps module check --rules` (or `fps-agent module check --rules`) prints each rule with its reason and its remedy. The table leads from the rule to the section that explains the subject. A test compares it with the output of `--rules` (`cli/e2e/guide_test.go`).

| Rule | Level | Section |
|---|---|---|
| `load-error` | error | [How the agent loads a module](#how-the-agent-loads-a-module), [Actions](#actions), and [Templates](#templates) |
| `contract-schema` | error | [The manifest](#the-manifest) and [Actions](#actions) |
| `missing-module` | error | [Check and test](#check-and-test) |
| `missing-scenario-file` | error | [Module layout](#module-layout) |
| `pattern-placeholder` | error | [Actions](#actions) |
| `unknown-parameter` | error | [The manifest](#the-manifest) |
| `function-not-run` | error | [Template functions of your own](#template-functions-of-your-own) |
| `other-side-variable` | warning | [Templates](#templates) |
| `missing-expected-bytes` | warning | [`expected_bytes`](#expected_bytes-bytes-per-session-of-each-scenario) |
| `default-not-used` | warning | [The manifest](#the-manifest) |
| `literal-backslash` | warning | [Lengths and text](#lengths-and-text) |

`fps module test` names what it finds in the same form.

| Kind | Level | Section |
|---|---|---|
| `expected-bytes` | warning | [`expected_bytes`](#expected_bytes-bytes-per-session-of-each-scenario) |
| `parameter-bound` | warning | [Check and test](#check-and-test) |
| `late-data` | warning | [Timing and pacing](#timing-and-pacing) |
| `unread-bytes` | error | [Lengths and text](#lengths-and-text) |

## What you can do today

The table separates what works from what does not. The sections below give the detail, and the last section lists the gaps.

| You want to | Today | Rests on |
|---|---|---|
| Write scenarios that use the core functions, profiles, distributions, loops, branches, spawned flows, and TLS upgrades | Works. A module like this needs no Rust crate and no WebAssembly component. | `contracts/schemas/scenario.schema.json`, `engine/fps-agent/src/modules.rs` |
| Call template functions of a first party module such as `content` | Works through `requires`, when that module is installed in the controller and in every agent. | `engine/fps-agent/src/modules.rs` (`add_required`) |
| Write your own template functions in Rust | First party only. A crate is linked into the agent at build time, and decision D10 (status Proposed) admits only modules of this repository. | `docs/decisions/0010-native-extensions.md`, `engine/fps-agent/src/modules.rs` (`REGISTRY`) |
| Write your own template functions as a WebAssembly component | The agent loads `extension.wasm` and serves the `render` and `on-close` hooks. The repository ships no guest SDK, no build instructions, and no example component. | `docs/wiki/Agent.md`, `docs/wiki/Engine.md`, `contracts/extension/README.md` |
| Give a module settings | Not for a module outside the repository. The agent refuses settings for a module without native functions in its registry. | `engine/fps-agent/src/modules.rs` (`for_modules`) |
| Publish to a shared registry | Not supported. A registry is one local directory of one controller, and an operator uploads a module to it. | `controller/internal/registry/doc.go` |
| Sign a module | Works with any Ed25519 library, and the procedure is below. The repository has no signing command. | `controller/internal/registry/signing/`, `docs/wiki/Controller.md` |
| Have the controller send a module to the agents | Works since 1.3.0 for a module without native functions and without an `extension.wasm`: an agent gets it with the plan, and nobody copies anything. Any other module, and an agent of 1.2.0 or earlier, needs a copy, and `fps module install` prints the command. | `contracts/changes/CON-46.md`, `docs/wiki/Agent.md`, `docs/wiki/CLI.md` |
| Use the types `tunnel`, `evasion`, and `fuzzer` | Not supported. The schema accepts the types, and the specification reserves them. | `docs/spec/specification.md`, `tools/contracts/validate.py` |
| Write bytes without templating with the `raw` action | Works in a module of type `strike` or `fuzzer`, see [Module types](#module-types). Any other module type fails to load. | `engine/fps-flow/src/check.rs`, `engine/fps-flow/src/program.rs` |

## The contracts at a glance

Three contracts define a module, and the validator enforces the first two.

| Contract | Version | File |
|---|---|---|
| Module manifest | v0.5 | `contracts/schemas/module-manifest.schema.json` |
| Scenario | v0.7 | `contracts/schemas/scenario.schema.json` |
| Extension interface | `fps:extension@0.1.0` | `contracts/extension/fps-extension.wit` and `contracts/extension/README.md` |

The versions come from the `description` of each schema and from [Contracts](Contracts.md#contract-files). A field is never removed or renamed in a minor version, and deprecation lasts two minor releases (Coding Standards, [Contracts section](Coding-Standards.md)).

## Module layout

A module is a directory whose name equals the module name. The file `manifest.yaml` sits at its root. Everything else is optional or named by the manifest.

```text
acme_ping/
  manifest.yaml        identity, parameters, scenario list, byte estimates, provenance
  scenarios/*.yaml     flow programs, listed in the manifest
  scenarios-pending/   scenarios that use syntax the engine does not compile yet (not listed, still checked)
  extension.wasm       optional WebAssembly component, see "Template functions of your own"
  fixtures/            optional capture and expected labels
  README.md            parameters, scenarios, and results, for your readers
```

The layout follows the Modules section of [Coding Standards](Coding-Standards.md#modules). Three rules come from the code.

1. The directory name must equal `name` in the manifest, or `tools/contracts/validate.py` reports an error (`check_module_dir`). The agent reads a module from `<modules directory>/<name>` (`engine/fps-agent/src/modules.rs`, `load_module`).
2. Every path that the manifest names is relative, has no `..` segment, and uses only letters, digits, `_`, `.`, `/`, and `-` (the `relpath` definition of the manifest schema). The registry holds every file of the tree to the same rule, not only the named files (`controller/internal/registry/archive.go`, `entryPath`), so a file with a space in its name is refused at install, and `validate.py` refuses it as well (CON-30).
3. The tree holds no symbolic link and no special file. The registry, the digest, and the agent refuse one (`registry/digest.go`, `registry/archive.go`, `modules.rs`), and `validate.py` reports one (`tree_problems`). A link as the module directory itself is fine for the validator, which is how the first party targets validate a module.

The directory `scenarios-pending/` holds scenarios that use syntax the engine does not compile yet. The validator checks each file against the scenario schema and indexes none (`check_module_dir`), the registry checks the same way (`registry.go`, `checkTree`), and the manifest does not list them.

## Start from the template

With a download of a release you need no checkout, no Python, and no Rust. `fps module new NAME` writes a module that passes as it is, and the [short guide](https://github.com/alrawi/FixingPointSystem/blob/main/modules/AGENTS.md) has the loop of `new`, `check`, `test`, `install`, and run. [CLI](CLI.md#modules) has the options, the permanent install, and a controller on another computer. The files come from [`modules/_template/`](https://github.com/alrawi/FixingPointSystem/tree/main/modules/_template), which holds a manifest and two scenarios:

- `request_response`: a request and an answer of given sizes.
- `length_prefix`: a body after its length, which each side reads by the length that came. Start from this one when a message of your protocol carries a length. Its form is the ECHO command of redis, so tshark decodes it.

In a checkout you can copy the directory by hand. Name the copy after your module, delete `native/` (the Rust crate serves first party modules only) and the README, and replace `template` in the lines `name:` and `protocol:` of the manifest and `module:` of each scenario. `make lint-mod-template` validates the template on every change (`mk/mod-template.mk`).

### Starting from a capture

The compiler under `capture/` turns a capture of your own traffic into a module directory. `python3 -m capture sessions`, `scrub`, and `scenario` run in that order (`docs/wiki/Capture.md`, [Scenario command](Capture.md#scenario-command)). A module that comes from a capture validates only when its provenance carries a consent note and `scrubbed: true`, which `scrub` writes, see [Provenance](#provenance).

## The manifest

The manifest is `manifest.yaml` at the root. The schema sets `additionalProperties: false` on the root, so an unknown key is an error. `apiVersion`, `kind`, `name`, `version`, `type`, `engine_api`, `license`, and `provenance` are required.

| Field | Meaning and rules | Consumed by |
|---|---|---|
| `apiVersion` | The constant `fixingpoint.dev/v1alpha1` | Schema |
| `kind` | The constant `Module` | Schema |
| `name` | An identifier, `^[a-z][a-z0-9_]{0,62}$`. It equals the directory name. The names `vars`, `session`, `last`, `profiles`, `dist`, `true`, `false`, and `all` are reserved, see [Names](#names). | Schema, `validate.py`, registry, agent |
| `version` | A semantic version, with optional pre-release and build parts. A version in a registry is immutable. | Schema, registry (`ErrModuleExists`), agent |
| `type` | One of `app`, `transport`, `host`, `content`, `tunnel`, `strike`, `evasion`, `fuzzer`, see [Module types](#module-types). | Schema, `validate.py` (`raw` rule) |
| `summary` | Up to 200 characters. It appears in the module list of the controller. | Registry index |
| `engine_api` | A semver range such as `">=0.2, <0.3"`. We found no code that compares it with the engine version, see [Gaps](#gaps). | Schema only |
| `license` | An SPDX expression, see [Licenses](#licenses). The schema checks the length, and `validate.py` and the registry check the expression. | Schema (length), `validate.py`, registry |
| `provides` | Items with `protocol`, `transport` (`tcp`, `udp`, or `sctp`), and an optional `port`. It documents the module. | Schema only |
| `requires` | Items with `module` and `version`. A scenario may call the functions of a module that it requires. | `validate.py`, agent |
| `parameters` | A JSON Schema (draft 2020-12) with an object root. A test sets it per mix entry in `profile.mix[].params`. | `validate.py`, controller compiler, agent |
| `settings` | A JSON Schema with an object root. A test sets it once per module under `modules.<name>.settings`. A module without it accepts no settings. | Controller compiler |
| `scenarios` | Scenario files relative to the manifest, unique, each of which must exist. | `validate.py`, registry, agent |
| `expected_bytes` | Application payload bytes per session in both directions with default parameters, keyed by scenario name, each an integer of at least 1. The controller reads it into the scenario catalog (CTL-47), see [below](#expected_bytes-bytes-per-session-of-each-scenario). The registry and `validate.py` reject a key that names no scenario of `scenarios`. | Controller compiler, registry (keys), `validate.py` (keys) |
| `assets` | Items with a `name` and exactly one of `path` and `generator` (`module.function`). | Existence check only |
| `functions` | The template function catalog, see [Template functions](#what-the-manifest-says). | `validate.py`, agent, registry |
| `extension` | `wasm`, which must be the text `extension.wasm` because the agent loads only that file at the module root, and `hooks` (a non empty list from `on_open`, `on_data`, `on_timer`, `on_close`, `render`). | Schema, `validate.py`, registry, agent |
| `fixtures` | Items with a `capture` path and an `expect` object with `ndpi` or `zeek` name lists. | Existence check only |
| `provenance` | Where the content comes from, see [Provenance](#provenance). | Schema |

The first column names fields of `contracts/schemas/module-manifest.schema.json`. The last column comes from the readers: `tools/contracts/validate.py`, the registry in `controller/internal/registry/` (`manifest.go`, `registry.go`), the controller compiler (`controller/internal/compiler/settings.go`, `controller/internal/mixcontrol/`, `controller/internal/runs/calibrate/`), and the agent (`engine/fps-agent/src/modules.rs`).

Three details need care. The next subsection explains `expected_bytes`.

- **The version line.** The agent reads the top level `version` as YAML (AGT-35), so quotes and a comment on its line are no part of the version.
- **Parameters name variables.** An entry of `profile.mix[].params` overrides a scenario variable, and the engine refuses a parameter that names no variable of the scenario (`engine/fps-flow/src/program.rs`, `override_vars`). Give every property of `parameters` the name of a `vars` entry. The validator checks a test configuration against the `parameters` schema (`check_test_config`), and it does not check that the names agree. `fps module check` reports a parameter that names no `vars` entry of any scenario. A parameter that names a variable of some scenarios only is correct, and a test sets it only on a mix entry of one of those.
- **A `default` changes nothing.** A run without a value for a parameter uses the value under `vars`, and nothing reads the `default` of the manifest for a run. `fps module check` warns with `default-not-used` when no scenario has the default as its value (AGT-41). It says nothing when only one of several scenarios differs, because that is often on purpose, so compare those yourself.

#### `expected_bytes`: bytes per session of each scenario

`expected_bytes` maps the name of each scenario to the estimated application payload bytes that one session of the scenario moves, in both directions together, with the default parameters of the scenario. A session is one run of the entry flow, and every other flow of the instance, spawned or ordered with `after`, belongs to it, so the estimate counts the bytes of all of them (see [Spawned flows, profiles, and TLS](#spawned-flows-profiles-and-tls)). Each value is an integer of at least 1, and each key follows the identifier pattern of scenario names (`contracts/schemas/module-manifest.schema.json`, key `expected_bytes`). Each key must also be the name of a scenario that `scenarios` lists, and both the registry and `validate.py` report a key that is not, with the finding `/expected_bytes/<key>` at install. The files of `scenarios-pending/` do not count. The schema marks the field as optional, but give each scenario an entry.

```yaml
scenarios:
  - scenarios/web_get.yaml
  - scenarios/web_browse.yaml
expected_bytes:
  web_get: 17244
  web_browse: 70279
```

**What the controller does with it.** The controller reads the field into the scenario catalog (`controller/internal/wiring/adapters.go`, `registry.Manifest.ExpectedBytes`) and uses it in two places of the compiler (`controller/internal/compiler/`, see the Test compiler section of [Controller](Controller.md)):

- `profile.basis: bytes`. The test configuration gives byte weights, and the compiler turns them into session shares with `share_i = (weight_i / bytes_i) / sum_j (weight_j / bytes_j)`, where `bytes_i` is your estimate. Sessions at these shares then carry the byte weights.
- `load.objective.type: throughput_bps`. The session rate is `objective / (8 * mean bytes per session)`, with the mean taken over the mix. A wrong estimate makes the run miss the objective by the same ratio until the calibration of the run loop corrects it.

**What happens without it.** A scenario without an entry has no estimate. A test that uses the bytes basis, or the `throughput_bps` objective, and mixes that scenario fails to compile with the error `no bytes per session estimate` (`ErrNoByteEstimate`), and the message names the scenario as `<module>/<scenario>`. The controller never falls back to session shares, because that would run another mix than the one the test asks for. A test with the `sessions` basis and a session rate or concurrency objective does not need the field.

**The estimate is a starting point.** During a run the controller measures the real bytes per session and replaces the manifest estimate of a scenario after 20 pooled sessions (`controller/internal/runs/calibrate/`, the Throughput rate calibration section of [Controller](Controller.md)). A good estimate keeps the first seconds of a run on target, so measure it and do not guess it.

**What the run counts.** The contract defines one session for each start of the entry flow, with `bytes.tx` and `bytes.rx` holding the bytes of all its flows under the labels of the entry flow, so the controller measures bytes per session in the same unit as your estimate. The engine counts this way since ENG-30.

**How to measure it.** `fps module test DIR` runs many sessions of each scenario with the default parameters, takes the mean of their payload bytes, and warns when the manifest is more than 5 percent away. `fps module test DIR --write-expected-bytes` writes the mean into `manifest.yaml`. The scenario needs an entry with any number first, because the command replaces a number and adds no line. The measurement counts what the contract counts:

- every connection of the session in both directions, and with it every run of a spawned flow and every flow that `after` orders, such as the three data connections of an FTP session with three transfers or the RTP media of `sip_rtp`,
- a datagram with its whole payload,
- the plaintext of a session over TLS, without the handshake and the record overhead, and with the plaintext before a STARTTLS upgrade.

A scenario whose sizes come from the session generator, such as a file with `file_min` and `file_max`, moves a different number of bytes in every session. In the first party `ftp` module the `retr_epsv` scenario moved between 46000 and 413000 bytes over 100 sessions, so one session says little about the mean.

A first party module has a guard as well. The test `default_parameters_move_the_expected_bytes` of its Rust crate reads `expected_bytes` from the manifest, runs 10 to 100 sessions of each scenario (`ESTIMATE_SESSIONS`), and fails when the mean differs by 2 percent or more, or when a key names no scenario. With `--nocapture` it prints each mean, minimum, and maximum as `MEASURED` lines (`modules/ftp/tests/scenarios.rs`, `modules/smtp/tests/scenarios.rs`, and `modules/hls/tests/scenarios.rs` for the form with one session). The first party manifests keep three significant digits from 1000 bytes up, which stays within 0.5 percent of the measurement (MOD-25).

The schema defines the estimate as application payload bytes. It holds for the default parameters, so a test configuration that sets a size parameter such as `body_size` moves more or fewer bytes than the estimate says, and the calibration absorbs the difference. The Gate 2 suite sets such parameters, and it stages its module trees with the estimates of its own `mix.yaml` for them (`tests/gates/gate2/mix_config.py`, `stage_modules`), which replace the manifest value for the scenarios of the mix only.

### Names

A module name must not collide with a template root. The grammar reserves `vars`, `session`, `last`, `profiles`, `dist`, `true`, and `false`, and the metric catalog reserves `all` as the label value that totals every application (`contracts/README.md`, `tools/contracts/validate.py`, `RESERVED_ROOTS` and `ALL_APPLICATIONS`). Both the registry (`controller/internal/registry/manifest.go`, `reservedModuleNames`) and the validator refuse all eight, so a module with one of these names fails at install with the finding `/name` and fails the validator.

Choose a name that no first party module uses. The agent hands a module the native functions of its own registry when the module has the name of a first party module and a manifest catalog that equals the catalog of that crate (`modules.rs`, `NativeFunctions::for_modules`), so a module named `dns` with the catalog of `dns` runs the code of the agent and not yours.

### Module types

The specification defines eight types (`docs/spec/specification.md`, Module types).

| Type | Status in the specification | What a third party can do with it today |
|---|---|---|
| `app` | v1 | Write scenarios. This is the type of every module that you can build without the project. |
| `transport` | v1 (TLS) | The TLS profiles belong to the agent, see [Transport](Transport.md). A scenario names a profile in `tls_upgrade`. |
| `host` | v1 | Host behavior belongs to the project, see [Hosts](Hosts.md). |
| `content` | v1 | The first party `content` module renders bodies with a native crate. A module outside the repository has no way to add native functions. |
| `tunnel`, `evasion` | Reserved | Not supported. |
| `strike`, `fuzzer` | Reserved | Write scenarios that use the `raw` action. The engine runs no other behavior for these types. |

The schema description names `tunnel`, `strike`, `evasion`, and `fuzzer` as reserved. The schema accepts them and no reader rejects them, so a manifest of such a type validates and installs. The one rule that depends on the type is the `raw` action, which the validator and the contract check of the engine admit only in `strike` and `fuzzer` modules (`tools/contracts/validate.py`, `RESERVED_ACTION_TYPES`, and `engine/fps-flow/src/check.rs`). A module of any other type that uses `raw`, in a loop or a branch arm as well, fails to load with the error `ReservedAction`, which names the action and the two types that may use it, for example `flow 'a': client: action 2: 'raw' is reserved for module types ["fuzzer", "strike"]`. In a `strike` or `fuzzer` module the engine runs the action: it decodes `hex` once at load time and writes the bytes on the session exactly as given (`engine/fps-flow/src/program.rs`, ENG-29). The bytes are not a template, so `{{` and `}}` in them stay as written, and the engine draws nothing from the session generator for them. On a TCP flow the bytes join the stream, and on a UDP flow they form one datagram of at most 65,507 bytes, as with `send`. The action writes on the session socket of the flow and nothing more. It does not send stateless packets such as a SYN flood, and it does not forge source addresses, so a scenario that needs either of them cannot be written yet.

### Licenses

The registry parses `license` as an SPDX expression and accepts it only when the content may be distributed with GPL-3.0 code. Every AND operand must be allowed, at least one operand of each OR must be allowed, and every identifier and exception in the expression must be on the list, so `MIT OR LicenseRef-acme` fails as unknown (`controller/internal/registry/license.go`, `docs/wiki/Controller.md`, Allowed licenses). The allowed identifiers are the following.

- Copyleft licenses GPL-3.0-only, GPL-3.0-or-later, GPL-2.0-or-later, LGPL-3.0-only, LGPL-3.0-or-later, LGPL-2.1-only, LGPL-2.1-or-later, AGPL-3.0-only, AGPL-3.0-or-later, and MPL-2.0.
- Permissive licenses Apache-2.0, MIT, MIT-0, X11, ISC, 0BSD, Zlib, BSL-1.0, BSD-2-Clause, BSD-3-Clause, Artistic-2.0, Unicode-3.0, Unicode-DFS-2016, and CDLA-Permissive-2.0.
- Content licenses Unlicense, CC0-1.0, CC-BY-4.0, and CC-BY-SA-4.0.

The exceptions `LLVM-exception`, `Classpath-exception-2.0`, and `GCC-exception-3.1` may follow `WITH`. Identifiers match without regard to case, the operators `AND`, `OR`, and `WITH` must be upper case, and the bare `GPL-3.0` and the `+` suffix are unknown. The validator applies the same parser and the same lists (`tools/contracts/validate.py`, `license_problem`), and a test compares them with the Go source, so a module with an unlisted license fails the validator and not only the install.

### Provenance

`provenance.source` is required and takes `synthetic`, `capture`, or `specification`. Content that you wrote is `synthetic`, and content that follows a public specification is `specification`. A module whose source is `capture` must also carry a `consent` note and `scrubbed: true`, and the schema rejects it otherwise (the `if` and `then` of `provenance`). The optional fields `capture_sha256`, `scrub_rules`, and `scrubbed_at` record the scrub, and `python3 -m capture scrub` writes them (`capture/scenario.py`, `provenance_record`). The project rule is that module content is synthetic or carries a documented license in the provenance field (Coding Standards, Modules).

## Scenarios

A scenario is a YAML file with the keys `scenario` (an identifier), `description`, `vars`, `profiles`, and `flows` (`contracts/schemas/scenario.schema.json`). A scenario name is unique within its module (`check_module_dir`), and a test configuration names a scenario as `<module>/<scenario>` or as a bare name that is unique among the installed modules (`contracts/schemas/test-config.schema.json`, `profile.mix[].scenario`). The controller resolves a scenario against the latest installed version of each module (`controller/internal/wiring/adapters.go`).

`vars` holds strings, numbers, and booleans, and a template reads them as `vars.<name>`. A test overrides them through the manifest `parameters`.

### Flows

Each flow has a client side and a server side that each run their action list in order. A flow fails when an action fails or times out (`contracts/README.md`, Flow program semantics). A session is one run of the first flow of the scenario, which is the entry flow, and every other flow of the scenario instance belongs to that session (see [Spawned flows, profiles, and TLS](#spawned-flows-profiles-and-tls)).

| Key | Meaning | Rule |
|---|---|---|
| `id` | Identifier, unique in the scenario | `validate.py` |
| `module` | The module that owns the flow | It is this module or a module in `requires` |
| `l4` | `tcp` (default) or `udp` | |
| `after` | A flow id or a list of ids that must complete first | No cycle, no unknown id, and the flow sees the variables that the earlier flows bound |
| `spawned` | True when the flow starts only through a `spawn` action | A spawned flow no `spawn` names is a warning |
| `transport` | `{module: tls, profile, server_name?}`, TCP only | Sugar for a `tls_upgrade` after the opener, for a flow without a server side. With a server side, write a `tls_upgrade` on each side |
| `client`, `server` | Action lists. `client` is required. | A client list starts with `connect` and a server list with `accept` |

### Actions

An action is a mapping with exactly one key.

| Action | Fields | Notes |
|---|---|---|
| `connect` | `port` (integer or template), `host` (template, optional) | Without `host` the engine picks an address from the server pool |
| `accept` | `port` | Listens and accepts one session |
| `send` | A template | Renders and writes the bytes |
| `expect` | One of `pattern`, `bytes`, `min_bytes`, plus `timeout_ms` and, for UDP, `max_datagram` | `pattern` is literal text: placeholders are not rendered in it, so `{{ vars.x }}` waits for those very characters. It consumes through the first match, `bytes` consumes exactly N, `min_bytes` waits for N and consumes everything buffered. `bytes` and `min_bytes` may be templates. The default timeout is 10,000 ms. The consumed bytes become `last`. |
| `delay` | `ms`, or `dist` with `exponential`, `uniform`, `lognormal`, or `pareto` and their parameters | `lognormal` parameters apply to the natural log of the delay in `unit`, which defaults to seconds |
| `set` | A mapping from variable names to templates | The variable keeps the rendered bytes. It is an `int`, `float`, or `boolean` only when that value renders back to the same bytes, so `42` binds an integer. `03`, `.4`, `2.`, and `+5` stay text, and bytes that are not UTF-8 stay bytes. Text such as `03` still reads as 3 in a count, in a core function, and in an `int` or `float` parameter that takes the variable. White space around an integer in digits does not matter in a count and in an `int` argument of a core function, so a length that was read with its CR LF is a count (MOD-33). A float form, such as `2.` or `1e3`, must stand without white space there. A parameter of a module function gets such text as it is. Command line overrides and test parameters read `03` as the integer 3 |
| `assert` | `value`, and one of `equals`, `not_equals`, `contains`, all templates | Fails the session with the reason `pattern_mismatch` when the bytes do not compare. Use it for the status of a response: without it, the page of a firewall that blocks the request counts as a success. Needs agents of `engine_api` 0.2.15 |
| `loop` | `count` (integer or template) and `do` | |
| `branch` | A list of at least two arms with `p` and `do` | The probabilities must sum to 1 |
| `spawn` | `flow` | The named flow must declare `spawned: true` |
| `tls_upgrade` | `profile` (required), `role`, `server_name` | TCP only. `server_name` is a template. The agent must know its values before the run, so use text, a variable, or `pick()`, and no module function. Wraps the running session in TLS, and every later action runs over TLS. |
| `close` | `fin`, `rst`, or `half` | `fin` shuts down the write side and drains until the peer closes. `rst` aborts. `half` shuts down the write side and goes on. |
| `raw` | `hex` | Only in `strike` and `fuzzer` modules. Writes the decoded bytes without templating. `hex` is an even number of hexadecimal digits with no spaces, and at least one byte. Any other module type fails to load with `ReservedAction`. |

The sources are `contracts/schemas/scenario.schema.json` for the fields and `contracts/README.md` for the semantics. The validator adds the semantic rules that the schema cannot express (`check_scenario`). It reports a duplicate flow id, an unknown or cyclic `after`, a spawn of a flow that is not `spawned`, a branch whose probabilities do not sum to 1, a uniform delay with `min_ms` above `max_ms`, a side that does not start with its opener, and `tls_upgrade` or `transport` in a UDP flow.

UDP flows follow six datagram rules (`contracts/README.md`, Datagram rules for UDP). Each `send` writes one datagram of at most 65,507 bytes, and each `expect` reads exactly one datagram and consumes all of it. The stop rule checks that one datagram, and `max_datagram` bounds its size. `timeout_ms` bounds the wait for one datagram, and a session receives only the datagrams of its peer. The engine never reorders, deduplicates, or retransmits. The validator rejects `max_datagram` on a TCP flow and a fixed size that exceeds the limit on a UDP flow (`_check_expect`).

### Templates

A template is a string with zero or more `{{ expression }}` placeholders, and the engine copies the text outside them byte for byte. The grammar is in `contracts/README.md` (Template grammar). The rules that cause most mistakes follow.

1. A placeholder ends at the first `}}`, so a string literal cannot contain `}}` or a single quote, and strings have no escape sequences. Use `hex('...')` for binary content.
2. Positional arguments come before keyword arguments, and a trailing comma is a syntax error.
3. Calls nest at most 8 levels deep (`MAX_CALL_DEPTH`).
4. A function name with a module prefix calls a template function of a module. The module must be the one that ships the scenario or one in its `requires` list.
5. A template may refer to `last` only when an `expect` always runs earlier on the same side. An `expect` inside a `loop` counts only when `count` is a positive integer literal, and an `expect` inside a `branch` counts only when every arm has one.

The references and the core functions are these (`contracts/README.md`, `tools/contracts/validate.py`, `CORE_FUNCTIONS` and `DIST_FUNCTIONS`).

| Name | Type | Value |
|---|---|---|
| `vars.<name>` | type of the variable | A scenario variable, after the parameter overrides |
| `session.id`, `session.flow` | int, text | The number of the run of the flow that renders the template, shared by both sides and different for every flow and every run of a spawned flow, and the flow id |
| `session.server_ip` | text | The address of the server of the connection, for a server that must name itself, such as a DNS or an FTP server. Not in `connect` or `accept`. Needs agents of `engine_api` 0.2.15 |
| `last` | bytes | The bytes that the previous `expect` of the same side consumed |
| `profiles.<name>` | text | The entries of a scenario profile, rendered as `Name: value` lines that end with CRLF, in declaration order |
| `fill(n)` | text | `n` printable bytes from the seeded generator |
| `hex(s)` | bytes | The bytes that the hexadecimal string `s` encodes, which needs an even number of digits |
| `rand_int(a, b)` | int | A uniform integer in the range `a` to `b` from the seeded generator |
| `int_bytes(value, width, endianness)` | bytes | An unsigned integer as exactly `width` bytes (1 to 8), `'big'` by default or `'little'` |
| `pick(list)` | text | One name of a list with commas, such as `'a.test, www[1-40].b.test'`, from the seeded generator. Bind it with `set` to use the same name twice. Needs agents of `engine_api` 0.2.15 |
| `now(format)` | text or int | The wall clock as `'http_date'`, `'epoch_s'`, or `'epoch_ms'`. Golden tests must pin the clock. |
| `dist.pareto`, `dist.lognormal`, `dist.exponential`, `dist.uniform` | int | A draw from the seeded generator, limited by `cap` |

`fill(n)` draws printable bytes from letters, digits, the space, the characters `.,;:-_<>/="'`, and the line feed (LF). It never draws a carriage return (CR), so a `fill` body never holds CR LF, but it does hold lines that end with a bare LF. A protocol that ends a message with a line of its own, such as `.` in SMTP and POP3, needs a check for bare LF lines if the peer splits on LF.

The core functions hold no arithmetic, no length of a text, and no number from binary bytes. First party modules have such functions, and your module may call them when it names the module in `requires`: the agent holds their native code, and every download holds their trees (MOD-33).

| You need | Function | Module |
|---|---|---|
| The number of bytes of a text or of bytes | `ftp.length(data)` | `ftp` |
| The last decimal number in a line, such as `12:` or `{12}` | `ftp.number(line)` | `ftp` |
| A sum, or a difference when `b` is negative | `smb2.add(a, b)` | `smb2` |
| A number rounded up to a count of parts | `smb2.chunks(total, size)` | `smb2` |
| The number in 4 bytes, big endian, with a first byte of 0, so below 16 MiB | `smb2.message_length(header)` | `smb2` |
| The number in 2 bytes, big endian | `dns.tcp_length(prefix)` | `dns` |
| The variable byte integer of MQTT, and its number | `mqtt.varint(value)`, `mqtt.varint_value(data)` | `mqtt` |

A module call gives bytes. Store the result with `set` before you use it as a count or as an `int` argument.

Values have the types `int`, `float`, `boolean`, `text`, `bytes`, and `any`. An argument binds a parameter of the same type, a `float` parameter also takes an `int`, a `bytes` parameter also takes `text`, and `any` matches everything. A variable that only a `set` action binds has the type `any`.

A variable that a `set` action binds lives in the scenario instance. A flow that runs `after` another sees its variables, and the client sides and the server sides do not share variables during a run, so each role binds a value that both need from its own `last` (`contracts/README.md`, Variables across `after`).

### Spawned flows, profiles, and TLS

A flow that declares `spawned: true` starts through a `spawn` action. The first party `ftp` scenarios use it for their data connections (`modules/ftp/`, `docs/wiki/Modules.md`). The agent runs a scenario with several flows as an instance, and the entry flow, which is the first flow, must not be spawned (`docs/wiki/Agent.md`, Scenarios with several flows).

**How spawned flows count.** A session is one run of the entry flow of a scenario instance. A flow that the entry flow spawns, and a flow that `after` orders, belongs to that session and is never a session of its own. It adds its payload bytes to the bytes of the session, every time it runs, and its failure fails the session. An `ftp` scenario with three transfers is one session that holds one control connection and three data connections, and a `sip_rtp` call is one session that holds the SIP dialog and the RTP media stream. A capture still shows every flow as its own connection. The session ends when its last flow ends, and a session fails with the reason of the first flow that failed (`contracts/README.md`, Sessions and flows, CON-31).

A `profiles` block holds named header sets, which a template reads as `profiles.<name>` (`contracts/examples/modules/http1/scenarios/web_profile.yaml` shows one). The validator reports a reference to an undeclared profile.

A flow gets TLS with the `transport` keyword or with `tls_upgrade`. The profile names a TLS profile that the run builds, such as a browser profile, and the scenario cannot define one. The profile names that exist belong to the agent ([Transport](Transport.md#browser-profiles-and-ja4) and [Agent](Agent.md#tls-profiles)). The agent has no profile name that serves both roles, and `transport` names one profile for both sides, so a flow with a server side cannot use it: `module check` and a run both refuse it (BUG-992). Write a `tls_upgrade` on each side.

## Template functions of your own

A scenario that needs computation which templates cannot express, such as a checksum or a key exchange, calls a function that a module implements. This is where a third party meets the limits of the project.

### What the manifest says

A module lists its functions under `functions`, each with a `name`, a `summary` of 1 to 200 characters, and `params` in positional order. A parameter has a `name`, a `type`, and an optional `default`, and a parameter without a default is required. A `bytes` default is a string of hexadecimal digit pairs. The validator reads this list to check every call without running code, and it reports an unknown function, a missing required parameter, an unknown or repeated keyword, too many positional arguments, and an argument whose type cannot bind its parameter (`tools/contracts/validate.py`, `_check_call`). The manifest is the single catalog, and the engine rejects a module whose implementation returns another catalog (`contracts/README.md`, Template function catalog).

A manifest that declares `functions` together with an `extension` must list the `render` hook, and both the validator and the registry report an error otherwise (`check_functions`, `ParseManifest`).

### Rust crates are first party only

Decision D10 lets a first party module implement its functions as a Rust crate in `native/` that the agent links at build time. The record has the status Proposed. It says that only modules in this repository qualify, that the owner approves each addition to the module table, and that every other module, and any module installed from the registry, runs as a WebAssembly component (`docs/decisions/0010-native-extensions.md`). The agent follows it. A module gets native functions only when its name is in the static `REGISTRY` of `engine/fps-agent/src/modules.rs` and its manifest catalog equals the catalog of the crate in names, parameter order, types, and required parameters. A call into any other module that has no extension fails the session, and the run reports the module on standard error (`docs/wiki/Agent.md`, Standalone mode).

A third party therefore cannot add native functions. A module outside the repository that declares `functions` and ships no `extension.wasm` has calls that fail, so declare none unless you ship a component.

### WebAssembly extensions

The agent does load a WebAssembly component for a module. The component targets the world `extension` of `contracts/extension/fps-extension.wit`, which imports the engine calls `send`, `set-timer`, `cancel-timer`, `log`, `random-u64`, and `random-bytes`, and exports the catalog and the hooks (`contracts/extension/README.md`). Decision D3 chose WebAssembly so that faulty community code cannot crash an agent (`docs/decisions/0003-extension-sandbox.md`). What runs today is narrower than the interface.

| Point | Behavior | Rests on |
|---|---|---|
| File name | The agent compiles the file `extension.wasm` at the root of the module tree. The schema allows no other value for `extension.wasm` in the manifest (CON-30), and a module that ships the file needs no `extension` key for the agent to load it | `engine/fps-runtime/src/extension.rs` (`EXTENSION_FILE`), `modules.rs`, `contracts/schemas/module-manifest.schema.json` |
| Verification order | The tree digest and the signature are checked first, and the component compiles only afterwards, from the bytes that the digest covered | `docs/wiki/Agent.md`, WebAssembly extensions |
| Catalog check | The function names, parameter names and order, types, and required flags must equal the manifest, or `prepare` fails. Defaults are not compared. | `docs/wiki/Engine.md`, WebAssembly extensions in sessions |
| Hooks called | `render` and `on-close` only. `on-data` and `on-timer` are never called, and `send` and `set-timer` return `not-allowed` to the guest. | `docs/wiki/Engine.md`, Limits of this step |
| Limits | 20 million fuel units per hook call and 16 MiB of memory, with no setting to change them | `docs/wiki/Agent.md`, Cost |
| Failure | A trap, a hook error, or a limit ends only the calling session, with the failure reason `extension_error` | `docs/wiki/Engine.md`, Failures |
| Features | SIMD, relaxed SIMD, multiple memories, and 64 bit memories are off | `docs/wiki/Engine.md`, The WebAssembly extension host |

The repository ships no guest SDK, no build instructions for a component, and no example component. The only component in the tree is a hand written WAT test file (`engine/fps-wasm/tests/support/mod.rs`). We have not verified that an authoring toolchain produces a component that the host accepts, so this page gives no procedure. A module with an extension is a module that you must build and test against the WIT file yourself.

### Settings

A third party module cannot receive settings today. The controller validates `modules.<name>.settings` against the `settings` schema of the manifest (`controller/internal/compiler/settings.go`), and the agent then refuses settings for every module that has no native functions in its registry, whether or not the module ships an extension (`modules.rs`, `for_modules` and `refuse_settings`, and `docs/wiki/Agent.md`, Module settings). Leave `settings` out of the manifest, and use `parameters` for values that a test sets.

## Fixtures and realism

A fixture is a capture of the traffic that a module generates, together with the labels that say what the traffic is meant to be. The realism runner scores it against the checks of [Realism](Realism.md).

The manifest field `fixtures` lists a `capture` file and the classifier names that are expected. The validator checks that the capture exists, and nothing reads `expect` (`check_module_dir`, and a search of `realism/` and `tools/`). The expectation that counts is the labels file, which first party modules keep as `fixtures/expected.yaml`. This is the file of the `dns` module, which `realism/schema/labels.schema.json` defines.

```yaml
labels: fps-realism-labels
version: 1
threshold: 0.99
sessions:
  - application: dns
    match: {transport: udp, server_port: 53}
  - application: dns
    match: {transport: tcp, server_port: 53}
applications:
  dns: {ndpi: [DNS]}
```

Each session rule names the intended application of the sessions that its `match` fields select, and `applications` maps the application to the names that nDPI may report. A section turns on a further check when the labels file has it, as the table shows (`docs/wiki/Realism.md`, `realism/README.md`).

| Section | Check | What it needs |
|---|---|---|
| (always) | `conformance` | At least 99 percent of the labelled sessions carry the intended nDPI label |
| (always, `--parsers`) | `parser_errors` | tshark or Zeek reports no parser error |
| `tls` | `encryption` | Sessions decrypt with the embedded keys, and each ClientHello has the JA4 of its profile |
| `content` | `content` | No application repeats more than 1 percent of its payloads |
| `structure` | `session_structure` | The connections of each instance follow the `after` and `spawn` edges of the scenario |
| `temporal` | `temporal` | Arrival times, sizes, packet gaps, and the bytes per rung of a playback agree with their targets, with a KS test for a distribution and a tolerance for a constant |
| `mix` | `mix_accuracy` | The achieved mix matches the configured weights |
| `transport` | `transport_behavior` | The SYN options match the OS profile of the sending host |
| `messages` | `messages` | Sessions show the expected number of requests, responses, commands, or messages |
| `hosts` | `host_identity` | The host count and the address and MAC pairs make sense |

For a module whose traffic is paced, such as audio or video with a fixed packet time, write the pacing as a `temporal.packets` target in the labels, and do not write a timing script for the fixture. The check reads the gaps between consecutive packets with payload in one direction of a session, judges each such stream on its own, and fails a call with jittered packets even among many good calls. The `sip_rtp` module labels its RTP media like this, where `ms` lists the packet times that its scenarios use, `tolerance_ms` is the lateness that a loaded host may add, and `within` is the share of the gaps of a stream that must be on time (`modules/sip_rtp/fixtures/expected.yaml`, `realism/README.md`, Temporal distribution check).

```yaml
temporal:
  packets:
    applications:
      rtp: {dist: constant, ms: [20, 30], tolerance_ms: 8, within: 0.9}
```

A stream needs at least `min_samples` gaps (30 by default) to be judged, so record enough packets per stream, or give the target its own `min_samples` when a stream is short. A target of the client direction of an HTTP application can select the requests of one kind with `path`, a regular expression on the request target, so that a keepalive connection that alternates playlist and segment requests keeps the cadence of its segments apart from its playlist refreshes. `join_ms` makes the matching requests of the sessions that follow each other one stream, for a playback whose segments each use a connection, and `mean_tolerance_ms` also bounds the mean gap, so a cadence that drifts inside `tolerance_ms` fails. The bytes of an adaptive bit rate playback go in a `temporal.rungs` entry of the application. It gives the request path of a segment (its first group is the rung number), `duration_ms` of media per response, and `bits_per_second` of each rung. Every stream of requests with at least `min_samples` requests then needs the body of each response within `body_tolerance_bytes` of `rate * duration / 8` (188 by default), the share of each rung in the bytes within `share_tolerance` (5% by default), and the bit rate of the stream within `rate_tolerance` (5%). `walk: up` asks for rungs that rise through the whole ladder, and `streams` for the number of playbacks that the capture must hold (`realism/README.md`, Temporal distribution check, RLM-22). The labels read HTTP/1.1 `GET` requests whose responses have a `Content-Length`, and fail a session that they cannot follow, so a module that answers with chunked bodies cannot use `path` or `rungs`. A stream with fewer requests than `min_samples` is counted as too short and not failed, so give `streams` the number of playbacks that your peers run, or a playback that goes missing passes unnoticed. The `hls` module labels its three playback scenarios like this, one entry per application, and its labels replaced a script that read the same numbers (`modules/hls/fixtures/expected.yaml`, MOD-31).

```yaml
temporal:
  packets:
    applications:
      hls_vod: {direction: client, path: '/v\d+/seg\d+\.ts$', dist: constant, ms: 400, tolerance_ms: 40, within: 0.9, mean_tolerance_ms: 20, min_samples: 3}
  rungs:
    applications:
      hls_vod: {path: '/v(\d+)/seg\d+\.ts$', duration_ms: 400, bits_per_second: [160000, 320000, 640000], walk: up, streams: 3, min_samples: 4}
```

A property that no label expresses still needs a small check script next to the fixture. Test the labels with a capture that you change on purpose, as `modules/sip_rtp/fixtures/test_packet_labels.py` does, so that you know they can fail. `modules/hls/fixtures/test_temporal_labels.py` goes further: it stretches the time of the committed capture to show that a slow, a fast, and a drifting cadence fail, it writes small playbacks with the wrong bit rate, a burst, or a missing playback, and it compares the labels with `params.json`, because the ladder, the segment duration, the playback counts, and the ports are written in the labels and in the parameters of the capture, and a change to one of them must not leave the other behind. Run such tests with `python3 -m unittest discover -s modules/<name>/fixtures`, which needs neither tshark nor nDPI.

For a module whose sessions run inside TLS, `python3 -m realism decrypted` scores the decrypted view with a labels file whose session rules match the server ports of the TLS sessions (`realism/README.md`, Decrypted view, RLM-18). Name the real server port of every TLS session, and give a STARTTLS port with `--starttls-port`, see [TLS](#tls).

You score a capture that you recorded yourself with the runner of the checkout. It needs `ndpiReader` and tshark, and Zeek is optional.

```bash
python3 -m pip install ./fps/realism
python3 -m realism score --pcap run.pcapng --labels expected.yaml --parsers tshark --output report.json
```

The exit code is 0 when every check passes, 1 when a check fails, and 2 when the capture, the labels, or a tool cannot be read or run (`realism/README.md`, Command).

A fixture score can list a tshark finding as not counted, because the client port of its session belongs to the dissector of another protocol, see [Classifiers and parsers](#classifiers-and-parsers). The `parser_errors` entry lists it under `not_counted` with the rule `port_collision` and the dissector, and it changes neither `errors_total` nor the verdict. You do not change your traffic or your labels for it. Findings of Zeek, findings in a session whose client port is free, findings of a session whose server port is bound to the same dissector, and findings that belong to no session always count. A runner older than report format 0.18.0 counts them all (`realism/README.md`, Parser errors).

A module whose traffic is malformed on purpose, such as a scenario that sends an invalid request line, produces parser findings that you want, and the check must not count them as faults. Declare them in the label rule of the session. A rule takes `expect_findings`, which lists per parser the items that its sessions must produce.

```yaml
sessions:
  - application: http1
    match: {transport: tcp, server_port: 8080}
    expect_findings:
      zeek: [bad_HTTP_request]
      tshark: ["http: Illegal characters"]
```

A Zeek item is the name of a weird, as `weird.log` prints it in its `name` column. A tshark item is the protocol of the frame with the expert item, which is the last name in the `frame.protocols` field of that frame (`http`, `dns`, `tcp`), and optionally a colon, a space, and a part of the expert message, which the first expert item of error severity of the frame must contain. List exactly what a recording of your scenario shows: take the items from the `errors` of the `parser_errors` entry of a first score that has no declaration, and check each against the traffic that you meant to send. A declared finding does not count, and the entry lists it under `expected_findings`. A declared item that no session of the rule produced fails the check and is listed under `missing_findings`, so a scenario that stops being malformed fails, and a finding that no rule declares fails as before, so a second fault in the same scenario does not hide behind the first. The first rule that matches a session applies, so declare the items on the rule that the sessions of the malformed scenario match first, and keep well formed scenarios on their own rules. Unless the rule sets `expect_every_session`, one finding of any session of the rule meets an item. When a parser is not installed, its items are listed under `unchecked_expectations` and do not fail the check, so score with `--parsers tshark,zeek` to require both (`realism/README.md`, Parser errors).

When every session of a scenario must be malformed, set `expect_every_session: true` on its rule, which needs `expect_findings` in the same rule. Every session that the rule matches first must then show every declared item of a parser that ran, and `missing_findings` names each session that lacks one (`session`, `transport`, `client`, `server`). Give each malformed scenario its own server port and its own rule, see [Classifiers and parsers](#classifiers-and-parsers).

```yaml
sessions:
  - application: http1
    match: {transport: tcp, server_port: 8080}
    expect_findings:
      tshark: ["http: Illegal characters"]
    expect_every_session: true
```

What the repository does for first party modules goes further than what it does for yours. A first party module records its capture with `fixtures/capture.sh` in the QA-01 namespace harness (`tests/harness/netns.sh`), which needs root, a checkout, and a peer program built from the native crate (`modules/dns/fixtures/capture.sh`). The `realism` workflow runs a module only when it has `native/Cargo.toml`, `fixtures/capture.sh`, and `fixtures/expected.yaml` (`realism/modules.py`, `docs/wiki/Realism.md`, Module realism job). A module outside the repository therefore gets no recording in CI, and the project rule that fixtures come from harness runs and never from third party captures (Coding Standards, Modules) applies to modules that join the repository. The template has no `fixtures/` directory for this reason, and its native crate is not selected by the job.

## Check and test

`fps module check DIR` loads and compiles your module as a run does and reports what would fail, with no controller and no Python. `fps module test DIR` then runs each scenario, client against server, in memory. Run both after every edit, in this order. They call `fps-agent module check` and `fps-agent module test`, which take the same options ([Agent](Agent.md#module-check)). Both exit with 0 for a clean module or warnings, 1 for an error or a failed session, and 2 for a wrong command line. The test runs the check first. It prints its seed, and `--seed N` repeats a run, and `--json` gives the findings to a program. The modules of `requires` come from the installed modules, or from `--modules DIR`.

**What the test runs.** It runs each scenario with its `vars`, and then with each integer parameter alone at `minimum`, `minimum` + 1, `default`, and `maximum`, or at each value of its `enum`. So the bounds of the manifest are the sizes that the test proves. Bytes that a side never read are an error, except at a side that looks for a marker in the middle of a line and hangs up. It runs up to 4,096 sessions for each of these sets, so a fault that depends on the random data has a chance to show. A value above 4 MiB is skipped and named. A value that a module function refuses, or that passes the 16 MiB that `expect` with `pattern` buffers, is a `parameter-bound` warning: narrow `minimum` or `maximum`.

**What the test cannot know.** Both sides have one author, so a pass proves that they agree and not that they speak the protocol. The test finds a wrong length only when a side reads by that length, see [Lengths and text](#lengths-and-text). Prove the rest with a capture of a run and a protocol decoder, as the short guide shows. `--transcript DIR` writes the bytes of one session of each scenario with the default parameters.

## Validate

The Python validator of a checkout checks a tree by the rules that the registry applies at an upload, and it checks test configurations. It needs Python 3 with the packages of `tools/contracts/requirements.txt` (CI runs Python 3.12), and it reads the schemas from `contracts/` next to it (`tools/contracts/validate.py`, `REPO`). Your module does not have to live in the checkout. This command checks the modules below `mods/`:

```bash
git clone https://github.com/alrawi/FixingPointSystem.git fps
python3 -m pip install -r fps/tools/contracts/requirements.txt
python3 fps/tools/contracts/validate.py --modules mods --tests --no-openapi
```

It prints `contracts: 0 error(s), 0 warning(s)` and exits with 0, or with 1 when a finding has the severity error. `--modules` names the directory that holds module directories and not a module itself, so the first party targets validate through a parent directory with a link (`mk/mod-dns.mk`). `--tests` with no file switches off the example configurations of `contracts/examples/tests/`, which would report their scenarios as unknown, and `--no-openapi` skips a document that a module author does not need.

The validator checks three things (`tools/contracts/validate.py`).

1. **Schemas.** The manifest and every scenario that it lists validate against their JSON Schemas, and the `parameters` value is itself a valid JSON Schema (`check_module_dir`).
2. **Module rules.** The directory name equals `name`, the name is not reserved, the license is on the allow list, every file and directory of the tree has a path of letters, digits, `_`, `.`, and `-`, the tree holds no symbolic link, no module requires itself, function and parameter names are unique, parameter defaults match their types, every path that `scenarios`, `assets`, `fixtures`, and `extension.wasm` names is a regular file of the tree, and every key of `expected_bytes` names a scenario of `scenarios`.
3. **Scenario rules.** The rules of [Actions](#actions) and [Templates](#templates), including each module call against the catalog of its manifest. A call into a required module whose manifest the run does not hold is a warning and stays unchecked (`_resolve_call`).

The validator applies the rules that the registry applies to a tree: the license, the file names, links, and named files (`tools/contracts/validate.py`, `license_problem`, `tree_problems`, `names_regular_file`). It applies the same rules for the reserved names and for the keys of `expected_bytes`, and it does not check the `settings` schema or the signature, and it never runs extension code. Check these by hand before you package.

## Package

`fps module pack DIR` writes the archive and prints its tree digest. It leaves out dot files, editor backups, `target/`, and the `AGENTS.md` at the root, which `fps module new` writes for the agent that works on the module. The rules of the archive follow.

A module package is a tar archive, optionally gzip compressed, with `manifest.yaml` at its root (`controller/internal/registry/archive.go`, `unpack`). The rules follow.

- Only directories and regular files are allowed, and every path is relative, uses only `relpath` characters, has no `.` or `..` segment, and appears once.
- The unpacked size is at most 256 MiB and the file count at most 10,000 by default (`DefaultLimits`).

To pack by hand, make the module directory the working directory, because the registry wants the manifest at the root and not below a directory.

```bash
tar -C mods/acme_ping -czf acme_ping-0.1.0.tar.gz .
```

The entry `./manifest.yaml` is accepted because the registry strips a leading `./` (`unpack`).

### The tree digest

A module is identified by its tree digest, the value that plans carry and that a signature covers (`contracts/README.md`, Plan rules, rule 1). Every regular file contributes the line `<sha256 hex of the file>  <relative POSIX path>` and a newline, the lines sort by the bytes of the path, and the digest is `sha256:` followed by the SHA-256 of their concatenation. The digest covers file names and contents. It does not cover modes, owners, times, or empty directories (`controller/internal/registry/signing/archive.go`, `ArchiveDigest`). The checkout prints it for a directory.

```bash
python3 fps/tools/contracts/check_plans.py --modules mods --print-digests
```

The agent computes the same digest of the directory that it loads (`modules.rs`, `tree_digest`), so the controller, the agent, and your command agree when the trees are the same files.

## Sign

A controller that has a trust store refuses a module without a verified signature, unless the operator also sets `allow_unsigned_modules`. A controller without a trust store installs every module that passes validation and logs a warning (`controller/internal/registry/trust.go`, `TrustPolicy`; `docs/wiki/Controller.md`, Signature checks at install and in plans). Signing is therefore the operator's decision, and a signature helps you only when the operator has your public key in the trust store.

The repository has no command that generates keys or signs a module, and `docs/wiki/Controller.md` lists that as a follow up. The format is simple enough to follow with any Ed25519 library.

1. Compute the tree digest, as above.
2. Sign the UTF-8 bytes of the digest string, including the `sha256:` prefix, with an Ed25519 private key. The signature is 64 bytes (`signing/keys.go`, `SignDigest`).
3. Derive the key id. It is `ed25519:` followed by the hex of the first 16 bytes of the SHA-256 of the 32 byte raw public key, so it has 40 characters (`signing/keys.go`, `KeyID`).
4. Send the public key to the operator. The trust store is a JSON file with `version` 1 and a list of keys, each with `key_id`, `public_key` (standard base64 of the 32 raw bytes), and `status` (`active`, `retired` with `retired_after`, or `revoked`) (`signing/truststore.go`, `docs/wiki/Controller.md`, Trust store).

The signature is not part of the module tree, so signing changes no digest. Keep the private key out of the module directory and out of every repository.

## Upload

`fps module install DIR` checks, packs, and uploads a module and gives its tree to the agent of the same computer. With `--run` it then runs the test of the module. The section explains what it does, and the request that a signed upload needs.

The controller keeps modules in a local registry, a directory with `index.json` and one tree per installed module (`controller/internal/registry/doc.go`). An operator installs a module with `POST /v1/modules`, the operation `installModule`. It needs a token with the scope `admin` (`contracts/openapi/fps-api-v1.yaml`). The body is the archive. The contract names the content type `application/octet-stream`, and the controller takes `application/gzip` as well, which `fps` sends.

```bash
curl -sS -X POST "$FPS_URL/v1/modules" \
  -H "Authorization: Bearer $FPS_TOKEN" \
  -H "Content-Type: application/octet-stream" \
  -H "X-Module-Signature-Key-Id: $KEY_ID" \
  -H "X-Module-Signature: $SIGNATURE_B64" \
  --data-binary @acme_ping-0.1.0.tar.gz
```

The two signature headers go together or not at all, and the signature is standard base64 of the 64 byte value (`controller/internal/registry/http.go`, `InstallModule`). The generated Python client sends only the body, because its `install_module` method has no header parameters (`sdk/python/fixingpoint/_generated.py`, and [SDK](SDK.md)), so use curl or another HTTP client for a signed upload.

| Status | Meaning |
|---|---|
| 201 | Installed. The `Location` header names `/v1/modules/<name>/<version>`. |
| 400 | One signature header is missing, the signature is not base64, or the archive is broken |
| 403 | The signature is refused or missing under a trust store, or the token lacks the scope |
| 409 | The name and version are already installed. A version is immutable, so a new build needs a new version. |
| 413 | The archive exceeds the limits |
| 422 | The manifest or the tree is invalid. The problem lists each finding with a pointer. |

The registry checks an install in a fixed order (`registry.go`, `checkTree`, and `docs/wiki/Controller.md`, Install).

1. **Archive.** Only files and directories, with `relpath` paths, within the size limits.
2. **Manifest schema.** `manifest.yaml` validates against an embedded copy of `module-manifest.schema.json`.
3. **License.** The expression is on the allow list.
4. **Semantic rules.** Function names are unique, `render` is listed when functions and an extension exist, and the name is not reserved. `validate.py` reports each of them.
5. **Files.** Every named scenario, asset path, extension, and fixture capture exists as a regular file.
6. **Scenarios.** Each scenario file, and each file of `scenarios-pending/`, validates against the scenario schema, and its `profiles` and `dist` references follow the rules (`controller/internal/registry/scenario.go`). The registry does not check module function calls, which the validator and the agent own.
7. **Digest.** The registry computes the tree digest and records it in the index, with the signature when the install had one.

`GET /v1/modules` lists the installed modules, `GET /v1/modules/{name}/{version}` returns a manifest, and `DELETE /v1/modules/{name}/{version}` removes one.

### Publishing

The repository supports no publication outside one controller. `fps module install` uploads to one controller. We found no remote registry, no index that a controller fetches, and no publishing step. The registry code can sign an index, which lets a client trust a list of modules, but it stores no serials, and the publisher tooling that would build and sign one is a follow up (`docs/wiki/Controller.md`, Signed index and Publisher tooling). If you want others to use your module, give them the archive, its digest, and your public key, and have each operator upload it to their own controller and copy it to their agents.

## How the agent loads a module

The agent never reads an archive. The controller compiles a plan that lists each module by name, version, and tree digest, with the signature and the settings, and the agent holds the module tree in its modules directory (`contracts/README.md`, Plan rules; `docs/wiki/Agent.md`, Signed modules). An agent since 1.3.0 that does not hold it uses the manifest that comes with the plan, unless the module has native functions or an extension ([Agent](Agent.md#modules-from-the-controller)). Otherwise placing the tree there is the operator's step, and `fps module install` does it for an agent on the same computer. On a local install (`fps up`) the agent reads `~/.local/state/fixingpoint/modules/<name>/`. `fps up` installs a module of the download that the controller does not hold at that version, and leaves the tree of an installed version as it is. The end to end test installs the same trees in the controller and in the agent directory for this reason (`docs/wiki/Agent.md`, end to end level).

`modules::load` in `engine/fps-agent/src/modules.rs` runs these steps for each module of a plan, in the standalone mode and for a `prepare` command alike.

1. **Read the tree once.** It reads every file of `<modules directory>/<name>` in one pass, computes the tree digest, and keeps the bytes of `manifest.yaml` and `extension.wasm`. A symbolic link or a path that is not UTF-8 fails the module. When this step, step 2, or step 3 fails, a manifest that came with the plan and that fits the digest takes the place of the tree.
2. **Compare name and version.** The manifest must carry the name and the top level `version` that the plan names.
3. **Compare the digest.** The digest of the tree must equal the plan digest. No setting waives this.
4. **Judge the signature.** With `--module-trust-store FILE`, a module needs a valid signature over the digest, and a failure ends `prepare` with `ERROR_CODE_FAILED_PRECONDITION`. `--dev-modules` lets a failing module through with a warning. Without a trust store the agent checks nothing and logs one warning per plan.
5. **Compile the extension.** Only after steps 3 and 4 does the agent compile `extension.wasm`, when the module has one, and check its catalog against the manifest.
6. **Register native functions.** A module gets native functions only if its name is in the agent registry and its catalog equals the crate catalog. Settings for any other module end the run. The agent also registers the modules that a plan module requires and the plan leaves out, when its registry knows them.
7. **Compile the scenarios.** Each scenario source of the plan must match its digest and compile in the call scope of its module, and its `scenario` name must equal the reference. Mix parameters then override the variables, and constants fold.

A module that fails a step fails the plan, because a run without it would measure another test. The failure reasons are in [Agent](Agent.md#standalone-mode).

You can run a plan without a controller with `fps-agent run --plan FILE --modules DIR` (`docs/wiki/Agent.md`, Standalone mode). The plan is JSON in the canonical mapping of `fps.agent.v1.Plan` and carries your module digest, which `check_plans.py --print-digests` prints. The example `contracts/examples/plans/http_dns_smoke.json` shows the shape, and `check_plans.py` validates a plan file.

## Watch out for

These are problems that the project has already met while it built modules, with what you see, why it happens, and what to do. Most of them cost a package a day or more to find. Read this section before you write a fixture peer or record a fixture, and check a failure against it before you debug. Each entry names the package whose log entry or handoff holds the evidence. A package that resolves a problem that a module author could meet adds it here (see [Coding Standards](Coding-Standards.md), Modules).

### Lengths and text

**A wrong length passes the test and the run.** You see 100 percent passed sessions, and a decoder, or a real peer, reads the messages wrongly. A header said `$65` before 64 bytes, and 3 bytes followed a body, and both passed. The cause is a side that reads the body by its own parameter: it never looks at the length that came. Read the length first, store it with `set`, and give the variable to `expect` with `bytes`, as `length_prefix` of the template does. A length that is wrong by one then fails `fps module test`, with `unread-bytes` when it is too small (MOD-33).

**A length inside a message that has a length of its own.** You see a pass in `check`, `test`, and a run, and tshark marks nothing, although the outer length is wrong. A side can read the bytes by one of the two lengths only, so nothing uses the other. A blind trial met it with the DataRow message of PostgreSQL, whose length was one too large. Read the field by its own length, then read what the outer length leaves after the header and the field, which is 0 bytes: `set` a variable to `-{{ vars.field_size }}`, add it to the outer length with `smb2.add`, and use the result in `expect: { bytes: ... }`. An outer length that is too large waits for bytes of the next message, and one that is too small fails with `expect bytes is negative` (QA-18).

**Filler under a type that the decoder reads.** You see hundreds of malformed marks in tshark, and a pass in `check` and `test`. The headers named a type that the decoder dissects, such as `Content-Type: application/sdp`, and the body was `fill(n)`. Name `text/plain`, or write a real body of that type. A blind trial met it with RTSP (QA-18).

**A pattern takes what precedes it.** You see a pass, although a reply is longer than its header says and bytes stand between the body and its line end. `pattern` consumes everything up to its match, surplus bytes too. Read a body with `bytes`, and the line end after it as well, such as `bytes: 2` for a CR LF, and check the capture with a decoder (AGT-36, MOD-33).

**A length that is no plain number in the text.** You want to read a binary length, or one that ends with a character other than white space, such as `12:`, or to write one that counts a header as well as the body. The core functions cannot do it, and a constant is right for one size only. Call the functions of `ftp` and `smb2` in the table of [Templates](#templates), so the length still follows the message at every size and the other side still reads by it (MOD-33).

**A line end that comes twice.** You see an `unread-bytes` error that starts with `\r\n`. A variable that was read up to the line end holds the line end, and a `send` writes it again. Leave the `\r\n` out after such a variable (MOD-33).

**Single quotes send a backslash.** You see a protocol error in the decoder and a pass in the test. YAML reads `\r\n` as CR LF only in double quotes. In single quotes it is four characters, and both sides agree on them. `fps module check` warns with `literal-backslash` (AGT-41, MOD-33).

**`fill` is not a word.** You see a key or a name that the decoder cuts in two, in some sessions only. `fill(n)` draws spaces, quotes, and LF. Use it for a body, and use `key{{ rand_int(100000, 999999) }}` for a word: it always has the same length, so the length can stand in the message as a constant. Store it with `set` before you send it twice, because each call draws a new value (MOD-33).

**A pattern is literal text (AGT-35).** You see `expect_timeout` in every session, although the module validates and installs. A `{{ }}` placeholder in `expect.pattern` is not rendered, so the session waits for the braces. Use `expect.bytes` with a template, or a literal pattern, and run `fps module check`.

**Each side has its own variables (AGT-35).** You see a reply that carries the value under `vars` instead of the one that the other side chose, or `template_error` when `vars` has none. The client and the server share no variables. Read the value from `last` with `set` on the side that needs it, and run `fps module check`, which warns about such a read.

**A stored number is text when it is not written as the engine writes it (ENG-32).** You see a module function fail with `argument 'value' of 'next' ...`, or a text comparison that gets `007` where it got `7` before. `set` keeps the bytes that it rendered. Declare a parameter that needs a number as `int` or `float`, which reads such text, and do not declare it `any` when the function expects an integer.

**A parameter at its bound (AGT-36).** You see `parameter-bound` in `fps module test`, or a failure for one value only. The `minimum` or `maximum` of the manifest allows a value that the scenario or a function cannot take, such as more fetches than messages. Narrow the bound, or make the scenario handle it.

### Upload and load

**An edited module under the same version.** You see an upload that is refused with 409, or a run that fails because the digest differs from the plan. A version never changes, and an agent runs only the files of the upload. Run `fps module install DIR --bump` (CLI-06).

**The default of a parameter has no effect.** You change `default` in the manifest, and the run sends the old size. A run uses the value under `vars` when the test sets none. Change both. `fps module check` warns with `default-not-used` when no scenario has the default (AGT-41, MOD-33).

### Listeners, ports, and spawned flows

**Concurrent spawned flows on one fixed port.** You see a connect that fails with `ECONNRESET` right after the handshake (SYN, SYN-ACK, then RST), for some of the children only. It gets worse on a slow or cold machine, and under `strace` every child fails. The cause is a peer that gives each spawned server flow a listener of its own, which binds the port, accepts one connection, and closes: the next child's SYN lands in the queue of a listener that then closes, and the kernel resets every connection still queued on it. A missing listener looks different, because Linux answers that SYN with an RST that the client reports as `ECONNREFUSED`. Do what the engine does. Keep one listener per port open for as long as any flow waits on it and for a moment after (the engine takes 250 ms), because a close also resets a connection whose handshake is half open (the same RST, 5 µs after the ACK). Hand each accepted connection to the oldest waiting flow, and hold a connection that arrives before its waiter for up to 2 s (`engine/fps-runtime/src/data_ports.rs`, `rendezvous.rs`, `PENDING_GRACE`). On the client side retry a connect only when it is refused, from 2 ms doubling up to 50 ms within 2 s (`instance.rs`, `OPEN_GRACE`). Never retry a reset, which would hide a real fault. Do not narrow the window with a delay before the first spawn or a warm up run, which only moves the race (AGT-18, ENG-26, the strike module of issue #491, bug-1009).

**A spawned flow whose port is bound too late.** A UDP spawned flow loses its first datagram, and the call fails with a port unreachable, when the peer sends before the receiving side has bound the port. Spawn the receiving side before the other side sends, for example before the ring time of a call rather than after it. UDP has no handshake and no retry to save you (MOD-14).

**A spawned flow whose peer dials as its listener closes.** You see a server flow that fails with `connect_timeout`, while the client of that connection had connected or saw a reset. A data port closes its listener as soon as no flow waits on it and nothing is queued. Connections that are queued then are kept for a flow that binds within 1.9 s (bug #914 on the kernel backend, #807 on AF_XDP). On the kernel backend a handshake that is half open at the close is still lost, a window of one round trip of the path, and UDP ports were not examined. On a long path, spawn every accepting flow before the peer dials, for example by sending the message that starts the dialing after the spawns (BUG-914).

**Drawn ports repeat.** `rand_int` is seeded, so concurrent instances and repeated runs draw the same values, and a narrow range makes two instances meet on one data port. Draw data ports from a wide range, as the ftp tests do with 53000 to 62999 (AGT-18, ENG-26).

**The kernel reuses a client source port.** Clients bind with `IP_BIND_ADDRESS_NO_PORT`, so the kernel picks the source port at connect time and may give one host the same port twice. Two sessions then share one 5-tuple: the capture holds fewer sessions than ran, the parsers report errors for the joined stream, and Zeek raises `premature_connection_reuse` (MOD-21, QA-09). Give every session of a fixture peer its own source port, make `capture.sh` fail with the cause when the capture holds fewer sessions than ran, and key connections in tests by the four tuple, never by source host and port alone (ENG-28). The realism runner splits a reused port the way tshark does: a SYN without ACK on a four tuple whose connection has seen a FIN or an RST starts a new session, and a repeated SYN of an open connection stays in its session, so a fixture that reuses a port still counts every connection (RLM-24). The tshark findings and the nDPI verdict of such a four tuple are one result for both sessions, so a parser error or a mislabel cannot be tied to one of them, and the way to a clean per session result is still a source port of its own.

**Two sessions on one client port counted their messages twice.** You saw a message count of 14 in a session that should hold 7 in the `messages` check, while the capture has two connections on one client port, so the `module (http2)` job failed on a correct capture whenever the kernel reused an ephemeral port. Two things joined the sessions: a view that gave every session the same initial sequence numbers (a repeated SYN to a dissector), and a count that tshark reported per four tuple and the check looked up by four tuple. The realism runner now gives every session of a decrypted view its own initial sequence numbers (`realism.decrypted.initial_sequence_numbers`, RLM-24), starts a new session on a SYN after a FIN or an RST, and counts messages per frame and attributes each frame to its connection (bug 618). A capture that reuses a client port therefore passes with the right count per session; if you write a view or a capture by hand, give each connection its own initial sequence number and close a connection with a FIN or an RST before the next one starts on the same ports.

**Spawned flows from one host are interchangeable.** The runtime matches an arriving session to a waiting flow by the source host, so it cannot tell apart two concurrent instances whose clients dial from the same host, and the oldest waiter takes the first session. Write spawned flows so that any child may get any connection, or give the client pool more hosts than concurrent sessions (ENG-26).

**The accept timeout is 5 s, and flows have no arithmetic of their own.** The k-th server spawn pairs with the k-th client spawn and waits at most 5 s. A count derived from others, such as segments as stages times segments per stage, goes into the scenario variables, and every place that uses it must agree (MOD-15, AGT-21).

**A server timeout that a client pause passes.** You see a session that fails with `expect_timeout` on the server, always for a large value of a pause parameter, or in a fraction of a percent of the sessions when the client pause is a random `delay` (`module test` warns with `late-data`). `timeout_ms` is a plain number and no template, so a server cannot raise it with a parameter. Give the server read that follows a random delay a timeout far above its tail, such as 30 s for a median of 2 s. Where a parameter without a maximum sets the pause, let the server sit out the part that the timeout does not cover with a `delay` of its own, from a module function that returns 0 for the default, as `ntp.idle_ms` does. A `delay` is at most one hour on either side (BUG-992).

**`close: fin` waits for the peer.** A side that closes with `fin` waits until the peer closes too, so a test listener that never closes its side makes the session fail with `expect_timeout` (ENG-29).

**A test fails with `EADDRNOTAVAIL` on a fixed local port.** A test that needs exact local ports in an `IP_LOCAL_PORT_RANGE` must pick a free block inside `ip_local_port_range` at run time and retry with a new block on `EADDRNOTAVAIL`. A fixed block can be taken by any other socket, and the kernel ignores a range outside `ip_local_port_range` (bug 669).

### Timing and pacing

**A delay can pass a timeout (AGT-36).** You see `late-data` in `fps module test`, or a rare `expect_timeout` in a run. A `lognormal` delay has a long tail. Give the `timeout_ms` of the other side room for it.

**Sleeps drift.** A plain `delay` of the packet time after every packet drifts, because every sleep wakes late and the delays add up: the harness showed 21.5 ms for a 20 ms packet time. Keep an absolute due time per flow side, so that a late wake shortens the next sleep, as `sip_rtp.pace` does (MOD-14).

**A real capture is never exactly paced.** The committed sip_rtp fixture has gaps from 0.09 ms to 63.7 ms in a 20 ms stream. A paced `constant` target needs a `tolerance_ms` and a `within` share, and it tests no mean unless you give `mean_tolerance_ms`, so a slow drift inside the tolerance passes without it (RLM-15, MOD-24, RLM-22). Test your labels with a capture that you retime or jitter on purpose, so that you know they can fail (`modules/hls/fixtures/test_temporal_labels.py` retimes by 1.15, 0.8, and 1.06).

**A packet gap target needs enough gaps, and one kind of gap.** A stream is judged only with at least `min_samples` gaps (30 by default). A keepalive connection that alternates two kinds of request, such as playlists and segments, gives gaps of two populations, so a third to a half of them are under a millisecond and a single target fails. Select one kind of request with `path` (RLM-22, MOD-24).

**Numbers that the labels and the capture parameters both hold drift apart.** The ladder, the segment duration, the playback counts, and the server ports are in `params.json` (which `capture.sh` and the fixture peer read) and again in `expected.yaml`, because labels carry no variables. Change a count in one and the check fails with a `streams` message, or, worse, still passes with a weaker target. Keep a test that reads both files and compares them (`modules/hls/fixtures/test_temporal_labels.py`, `LabelsMatchParamsTest`; MOD-31).

**The arrival check sees session starts only.** The `arrivals` labels compare the gaps between the starts of sessions. Pacing inside a session needs `temporal.packets` (RLM-15).

**A pause that hides a push from the response time.** You see `sessions.response_time` of a protocol with server push that is as long as the server's push interval. The client reads the answer of a request and then, with no send between, data that the server sends later, so the engine takes all of it for one answer. Put `delay: { ms: 1 }` in the client between the last expect of the answer and the first expect of the pushed data. The pause ends the transaction, and pushed data then counts nowhere. A greeting needs none, and neither does a wait after a `delay`. See `imap/idle_push` and `mqtt/subscribe` (BUG-1036).

### Classifiers and parsers

**nDPI needs the standard port or a full dialogue.** nDPI 4.2 classifies NTP only when one side uses port 123, and called every flow on port 5123 `Unknown`, so the ntp fixture records on port 123 (MOD-16). It never identifies a POP3 session that logs in with `APOP` alone, because its stage counter is a two bit field, so the pop3 fixture leaves `apop_login` out (MOD-09). Check the classification of every scenario in your first capture, not only the total.

**nDPI 4.2 differs from the CI's nDPI 4.14.** The Ubuntu package is 4.2.0 and has no HTTP/2, so CI builds the pinned 4.14 (`realism/ci/ndpi.version`). A local result with 4.2 is not the CI result (RLM-12).

**STARTTLS sessions keep their plain label.** nDPI 4.2 labels an smtp STARTTLS session `SMTP` and an imap one `IMAPS`. Accept both forms in the labels of such a scenario (MOD-20).

**A session without payload is `Unknown`.** nDPI cannot classify a connection that carries no application bytes. Give such sessions no conformance rule in the labels, so that they are not held to a label, and judge them with the session structure check instead.

**tshark checks the payload formats inside your protocol.** A synthetic payload must still be well framed. A random first byte of an Opus packet gave one parser error per packet, and MPEG-TS segments whose continuity counters restarted in every segment gave "missing TS frames" (MOD-14, MOD-15).

**A random client port can collide with a tshark dissector.** tshark binds about 900 TCP and UDP ports to a dissector, among them UDP 41170 (Manolito) and TCP 44322 (Performance Co-Pilot), so a clean session whose client draws such a port gets findings by chance. The runner lists them under `not_counted` and leaves them out of the verdict, but a real fault in such a session is listed there too, so read that list when a count looks wrong (QA-11, RLM-19).

**Traffic that is malformed on purpose.** Declare the findings each rule must produce in `expect_findings`, and take their names from the `errors` of a first score without declarations, because a guessed weird name will not match (RLM-20).

**Malformed scenarios that share a server port share one rule.** A label rule matches on the transport, addresses, and ports only, so every scenario on one port falls under the first rule for that port. Its declared items then form one pool: the check cannot require that each malformed scenario produced its own finding, and a finding of a well formed scenario on the same port is excused when it happens to be in the pool. Give each malformed scenario its own server port through a scenario variable in the capture script, and write one rule per port, declaring findings only on the malformed ones (issue #513).

**A declared item is met by one session.** An item of `expect_findings` counts as present when any one session of its rule shows it, so a scenario that comes out malformed in only some of its sessions still passes. Set `expect_every_session: true` on the rule of a scenario whose sessions must all be malformed: every session of the rule must then show every declared item, and `missing_findings` names each session that lacks one. The setting cannot tell scenarios apart that share a server port, so give each malformed scenario its own port and rule first (RLM-20, RLM-23).

**Zeek can overflow at the end of a large capture.** A Gate 2 mix run failed on the weird `event_queue_overflow_drain` at the last instant of a 141 s capture, with no session, and passed on rerun. Zeek raises it when its event queue exceeds `max_event_queue_size`, which happens when many connections end at once, and the weird names no connection, so the parser error check counts it. It is a resource limit of Zeek and not a fault of the traffic. For a large capture of your own, run Zeek with `max_event_queue_size=0` on its command line, as `tests/gates/gate2/zeek-gate2.sh` does for the mix (QA-13).

### TLS

**TLS on a port that is not 443.** tshark finds TLS on another port only by a heuristic, which misses a session whose ClientHello the sender split after its first bytes. Name the real server port of every TLS session in a rule of the decrypted labels, so the runner decodes it as TLS (MOD-23, RLM-18).

**STARTTLS ports.** Never decode a STARTTLS port as TLS from its first byte, because the dialogue starts in clear text. Pass `--starttls-port PORT:smtp` (or `imap`, `pop`) to `python3 -m realism decrypted`, in the workflow and in the capture script, and name the capture port, not the view port (RLM-21). tshark then starts TLS after the STARTTLS reply, so a ClientHello that is split after its first bytes still counts. You need this when the labels use `--view-port`, or when the capture port is not the standard one of the protocol. The `capture.sh` scripts and fixture tests of the first party `smtp` and `imap` modules do this with `5587:smtp` and `1143:imap` (MOD-30).

**Zeek does not decrypt TLS.** Checks of the dialogue inside TLS run on the decrypted view of `python3 -m realism decrypted` (MOD-04, RLM-12).

### Captures and the harness

**A wrong length is no error for tshark.** You see no malformed frame and no expert item, although the length in a header is wrong: a decoder that expects more data waits for it and says nothing. Print the length field of every message and compare it with the size that the test set, as the short guide does. Then break a length on purpose, and look whether your check shows it (MOD-33).

**A capture of the agent cuts a large session.** You see requests without replies in the file of `startCapture`, for sessions with large bodies only, while `dropped` is 0. The agent keeps the first 1 MiB of each session, and `sessions_truncated` and the note of the file say that it cut one (bug #986). Ask for more with `max_session_bytes` in the body of `startCapture`, up to 33554432 (bug #1046), use a smaller size, or capture the interface with tcpdump as root (MOD-33).

**Sessions still open at the capture stop count as dropped.** Quiesce a run before you stop its capture (AGT-18, ENG-27).

**Namespaces inherit the host's TCP buffers.** A new network namespace copies `net.ipv4.tcp_rmem` of the host, so a fixture recorded without an OS profile shows window scale 10 where the `linux6` profile says 7. Record with the profile that the transport check expects, or expect the host's value (TRN-16, RLM-09).

**A capture script should fail with its cause.** Count what the capture holds against what the peers ran, and print the difference, so that a short capture names itself instead of failing a later check (MOD-21, MOD-23).

**A capture check loses a session on one client port in a run.** tshark decodes a port with `-d` and offers a segment that the first dissector rejects to the dissector of the other port of the pair, and Wireshark registers protocols on ephemeral ports (40000 is SAP NI). A STARTTLS session, whose clear text start TLS rejects, then showed no ClientHello and the encryption check decrypted 7 of 8 sessions only in runs that used that port. The check now decodes the client ports of the sampled sessions as TLS as well. If you write a tshark based check, bind both ports of a session or list the registered ports with `tshark -G decodes` (bug 712).

**A capture check reports a session cut in the middle when tcpdump drops frames.** tcpdump in immediate mode holds buffer / snaplen frames in its ring, so `-s 0` with the default 2 MB leaves about 30 slots, and a tcpdump that is not scheduled for a few milliseconds drops a burst. One TLS session then lacked its Finished messages and the encryption check decrypted 79 of 80 sessions. Use a snaplen near the frame size and `-B` of tens of MB, and fail the run when tcpdump reports dropped packets (bug 735). `tests/harness/netns.sh capture start` uses these options, and `capture stop` fails with the drop count (bug 738), so a module's capture.sh needs no options of its own.

### Byte estimates and sessions

**Measure the estimate, never write it by hand.** Four hand written sip_rtp estimates were 12 to 21 percent too high. Sizes drawn by the session generator vary five to tenfold between sessions, so a guard test averages over 10 to 100 session ids (MOD-25).

**A session holds all its flows.** The bytes of spawned and `after` flows belong to the session of the entry flow, every time they run (CON-31, ENG-30). A run that counted them as sessions of their own halved the bytes per session of ftp and sip_rtp and moved the Gate 2 mix by 7.8 points (MOD-25, CTL-49).

**The estimate is plaintext, nDPI counts the wire.** `expected_bytes` counts application bytes above TLS, while the classifier measures the bytes on the wire, which include the TLS records. A mix with much TLS has its thinnest margin there (QA-05).

**A TCP flow that follows another on the same port is reset on AF_XDP.** You see a session fail with `unexpected_reset`, and a capture with SYN, SYN-ACK, ACK, the first data segment, and an `RST` from the server, in about 1 session of 24 of a scenario like `dns/tcp_fallback` (a UDP leg, then a TCP leg on the same port with `after`) or in a long playback of `hls/vod_segments` (33 spawned flows on one port). The datapath listener of a port stays open after the first flow bound it, and the hub resets a connection that arrives while no flow waits, after the handshake, which the client does not retry as it retries a refused connect. A kernel answers that SYN with an RST, and the client retries. The hub of the agent now holds such a connection for 2 s (`PENDING_GRACE`, bug #688) and gives it to the flow that binds the port, so these scenarios run on AF_XDP. A server side that binds later than 2 s after its client dialed still sees the reset; bind the port earlier or start the client later with `after`.

**Two mix entries cannot share one server port.** A plan listens once for each port of each server host, so two scenarios of one module that both listen on 8080 fail with an address in use error when a plan runs them as two mix entries, although a fixture peer that runs the scenarios one after another meets no clash. Give each mix entry its own `server_port` parameter, as `engine/fps-datapath/realism/http1-afxdp.sh` does for the plain http1 scenarios (TRN-12). `tools/contracts/validate.py` reports the clash for a test configuration whose scenarios accept on a literal port or a single `{{ vars.<name> }}`, such as `server_port` or `sip_port` (bugs 692 and 705). The controller refuses such a configuration too, at compile time and in configuration validation, with an error at `/profile/mix/<i>` (bug 704).

### Native code (first party modules)

A first party module needs an entry in `engine/fps-datapath/realism/profiles.yaml` with the sessions, variables, and ports of its `fixtures/capture.sh`. `test_every_first_party_module_has_a_profile` fails without it, and the AF_XDP realism job (`engine/fps-datapath/realism/module-afxdp.sh MODULE AGENT OUT`) runs the module from it. A scenario that the agent cannot run on AF_XDP yet goes under `excluded` with its reason (TRN-36). The list is empty today.

**Libraries with their own event loop do not fit.** The interpreter drives a protocol one message at a time. A full library such as `russh` runs its own async session loop, so the ssh module builds the packet layer on primitives, and the ldap module writes its own BER codec (MOD-11, MOD-17).

**rustfmt follows the stable toolchain.** CI installs `stable`, and a new rustfmt changed how it formats macro arguments, which stopped the `rust` job at its format step on every pull request, so clippy and the tests did not run until it was fixed (PR #533). Run `cargo fmt --all -- --check` with the current stable before you push.

**clippy follows the stable toolchain too.** You see the `rust` job fail at clippy on code that passed clippy on your machine, at a loop such as `for word in data.chunks_exact(4)`. The clippy of the current stable (0.1.97 in November 2026) rejects `chunks_exact` with a constant chunk size and asks for `as_chunks`, which gives arrays and the remainder in one call: `let (words, tail) = data.as_chunks::<4>();`, then use `*word` as a `[u8; 4]` and handle `tail` on its own. Run `cargo clippy --all-targets -- -D warnings` with the current stable before you push. CI met this twice in one batch (TRN-18).

**Local tests skip without the tools.** Tests that need tshark, Zeek, or nDPI 4.14 skip themselves when the tool is missing. Set `FPS_REQUIRE_CAPTURE_TOOLS=1` in the module workflow, so that they cannot skip in CI (MOD-12).

### The user space backend (AF_XDP)

**A datagram above 1,472 bytes (IPv4) or 1,452 bytes (IPv6) of payload is not heard on the AF_XDP backend.** You see a UDP scenario pass on the kernel backend and time out on the AF_XDP backend, when one message is larger than the MTU allows. The user space UDP layer (TRN-29, TRN-30) splits a large datagram into IP fragments when it sends, but it does not reassemble fragments it receives. It drops and counts them (`rx_fragments`). Keep each datagram of a scenario at or below the MTU minus the IP and UDP headers (1,472 bytes over IPv4 and 1,452 over IPv6 on a 1,500 byte MTU), or test on the kernel backend.

**Sessions longer than 30 s.** You see a run of your scenario fail, and every failed session is `aborted`. The agent gives the sessions still open at the end of the load 30 s and then resets them. Set `load.drain_s` in the test to more than the length of a session, or make the default pauses of the scenario shorter (BUG-1007).

**Ports 67 and 68 never reach a module on the AF_XDP backend.** The datapath sends UDP traffic on those ports to the DHCP clients of the hosts, so a module that listens on them sees nothing. Use other ports.

**No ICMP on the AF_XDP backend.** The datapath sends and reads no ICMP, so a UDP scenario that waits for `ConnectionRefused` from a closed port times out there instead.

## Before you publish

Work through this list for a new version.

- The directory name equals `name`, and `version` is new.
- `fps module check` and `fps module test` report no error and no warning.
- A protocol decoder accepts a capture of a run at the smallest and at the largest size, and shows the right length for each.
- `license` is on the allow list, which `validate.py` checks, and `provenance` states the real source.
- The manifest declares `functions` only when the module ships `extension.wasm`, and it declares no `settings`.
- The tree holds no symbolic link and no file name outside the `relpath` characters, which `validate.py` checks.
- The README names the scenarios, the parameters, and the results that you measured.
- The fixture shows none of the symptoms of [Watch out for](#watch-out-for).

## Gaps

The table in [What you can do today](#what-you-can-do-today) names what does not work for a third party: a shared registry, a signing command, the distribution to agents, settings, native crates, and the authoring of a WebAssembly component. These gaps come on top.

1. **No signed upload in the SDK, and no tool for a registry index.** `install_module` of the Python SDK cannot send the signature headers (`sdk/python/fixingpoint/_generated.py`), and no tooling builds or signs an index (`docs/wiki/Controller.md`).
2. **Decision D10 still has the status Proposed** (`docs/decisions/0010-native-extensions.md`).
3. **Declared and not enforced.** `engine_api` is read by nothing that compares it with an engine version, `assets` and `fixtures[].expect` are never read beyond the existence of a file, and `provides` and the version of `requires` document only (`controller/internal/registry/manifest.go`, `tools/contracts/validate.py`). The module types `tunnel`, `strike`, `evasion`, and `fuzzer` are reserved in the schema text and no reader rejects them.
4. **No check of a flow with `transport` and a server side.** The profile names of the client and of the server do not overlap, so such a flow does not pass `fps module check`, and `fps module test` cannot run it (AGT-36). Use `tls_upgrade` on each side.
5. **No realism job for third party modules.** The job selects modules that have a native crate and a recording script, and the harness records only the traffic of first party peers (`realism/modules.py`).
6. **No arithmetic among the core functions.** A sum, the length of a text, and the number in binary bytes come from first party modules, see [Templates](#templates). No function reads a little endian number.

## Sources

The files below are the sources of this page. When one of them changes, the change updates this page.

| Topic | Source |
|---|---|
| Manifest and scenario contracts | `contracts/schemas/module-manifest.schema.json`, `contracts/schemas/scenario.schema.json`, `contracts/README.md` |
| Extension interface | `contracts/extension/fps-extension.wit`, `contracts/extension/README.md` |
| Commands and checks | `cli/internal/fpscli/`, `engine/fps-agent/src/check.rs`, `engine/fps-agent/src/module_test/`, [CLI](CLI.md) |
| Validation | `tools/contracts/validate.py`, `tools/contracts/check_plans.py`, `tools/contracts/requirements.txt` |
| Registry, upload, digest | `controller/internal/registry/` (`registry.go`, `archive.go`, `digest.go`, `http.go`, `manifest.go`, `license.go`, `scenario.go`), `contracts/openapi/fps-api-v1.yaml` |
| Signing and trust | `controller/internal/registry/signing/`, `controller/internal/registry/trust.go`, [Controller](Controller.md) |
| Agent loading | `engine/fps-agent/src/modules.rs`, [Agent](Agent.md) |
| Native crates and the sandbox | `docs/decisions/0010-native-extensions.md`, `docs/decisions/0003-extension-sandbox.md`, [Engine](Engine.md) |
| Fixtures and labels | `realism/README.md`, `realism/schema/labels.schema.json`, [Realism](Realism.md), `modules/dns/fixtures/` |
| First party examples | [Modules](Modules.md), `modules/dns/`, `contracts/examples/modules/` |
| Starting point | `modules/AGENTS.md`, `modules/_template/`, `mk/mod-template.mk` |
| Related pages | [Contracts](Contracts.md), [SDK](SDK.md), [Coding Standards](Coding-Standards.md), [Testing](Testing.md) |
