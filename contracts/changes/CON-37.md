# CON-37 The plan carries the place of the agent among the agents of its run

Contract. Agent control protocol `proto/fps/agent/v1/agent.proto`. The change is issue #882, for bug #875. The vetting agent specified and approved it under decision D13 on 2026-12-22, as an additive contract change.

Problem. Every agent of a run derives its generators from the run seed, the worker id, and the session id, and worker ids count from 0 in every agent. All agents of a run therefore draw the same streams and send their load in step.

## The field

| Field | Number | Meaning |
|---|---|---|
| `Plan.agent_index` | 19 | A `uint32`. The place of the agent among the agents of the run, ordered by the UTF-8 bytes of their agent ids and counted from 0. The controller sets it, and no two plans of a run carry the same index |

The agent derives the seed of its generators from `Plan.seed` and the index. Index 0 leaves the seed as it is. An absent field is 0, and canonical JSON leaves it out, so the plan bytes and the streams of a run on one agent stay as they are. `seed` stays the run seed and is equal in every plan of a run. The authority of the TLS certificates of a run derives from `seed` alone, because the two sides of a session may run on different agents. Plan rule 6 of `contracts/README.md` states the derivation.

## Why an index

We rejected four other ways.

| Way | Why not |
|---|---|
| A derived seed in each plan | It breaks the rule of one seed in the split of a run (`split.go`), the seed of record in the orchestrator, and the TLS authority of older agents |
| Mixing the agent id | It changes every run on one agent |
| Worker ids unique in the run | It caps a run at 256 workers |
| Mixing the offset of the host slice | Pinned pools of two agents both have offset 0 |

## Versions

The agent protocol moves from 0.2.7 to 0.2.8. The change adds one field and no command, so it takes a patch number: the controller admits agents by the major and minor part of `Capabilities.engine_api`. The header comment of the proto file, `buf.yaml`, `contracts/README.md`, and `docs/wiki/Contracts.md` name the new version, and the Rust agent reports `ENGINE_API` 0.2.8. No other contract moves, and no file under `contracts/examples/` changes.

## Compatibility

The change is additive, and no field or enum value is removed, renumbered, or retyped. An agent of 0.2.7 or earlier skips the field over gRPC and draws the streams of index 0, as it does today, and the controller refuses nothing. The plan file reader of such an agent rejects unknown fields, so it refuses a plan file that carries `agentIndex`.

## Consumers

The order is the order of the work.

| Step | Consumer | What it does with the change |
|---|---|---|
| 1 | Agent, `engine/fps-agent` (bug #875) | In this pull request, because it does not compile against the new message without it. It carries the field through both conversions and derives its own seed from it |
| 2 | Generated Go code, `controller/internal/agents/agentpb` | The coordinator renews it with the `regen-agentpb` workflow in this pull request |
| 3 | Controller compiler, CTL-56 | Sets the index in `Compile` and refuses a split in which two plans carry one index |
| 4 | Gate 3 suite, QA-16 | Fails the multi agent stage when the agents send in step. Bug #875 closes after it passes |
