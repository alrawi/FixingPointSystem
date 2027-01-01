# CON-46 An agent takes a module from its controller

Contract. Agent protocol from 0.2.16 to 0.2.17 and the REST API from 0.22.0 to 0.23.0. Additive.

Problem. An agent ran a module only when its own directory held the tree that the plan names. Someone had to copy every new version of a module to every agent.

## What changes

| Place | Change |
|---|---|
| `PrepareCommand.module_trees`, message `ModuleTree` | New. The manifest of a module, and the lines that its tree digest covers |
| `Capabilities.takes_modules` | New. The agent uses them |
| `Agent.takes_modules` | New. The same over REST |

## Why the manifest is enough

The plan carries the scenario sources. Of the tree of a module without an extension and without native functions, an agent reads the manifest and nothing else. The lines are the text that plan rule 1 hashes, so their SHA-256 is the digest of the plan, and the line of `manifest.yaml` holds the SHA-256 of the manifest. The agent checks both, and a signature over the digest covers them. No file is written.

## What an agent does not take

- A module with an `extension.wasm`, because that is code. The controller does not send it, and the agent refuses it.
- A module with native functions in the agent, such as `http1`, because its crate can read other files of the tree.
- Anything, when its operator started it with `--installed-modules-only`. It then reports `takes_modules` false.

A module trust store of the agent judges a sent module like an installed one. The tree in the directory comes first when it has the digest of the plan.

## Bounds

The controller leaves out a module whose manifest and lines are larger than 1 MiB, and sends at most 2 MiB with a plan, or what the plan leaves of a message of 4 MiB.

## Compatibility

A field in a command, a message, and two optional properties. An agent before 0.2.17 does not report `takes_modules`, so the controller sends it nothing, and it needs every module in its directory as before. An agent of 0.2.17 with an older controller does too.
