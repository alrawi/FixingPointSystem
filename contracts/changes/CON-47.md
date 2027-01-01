# CON-47 The flow keyword `transport` is for a flow without a server side

Contract. The scenario contract stays at v0.7. The text changes, and no schema rule does. Issue #996.

## Why

`contracts/README.md` and the schema said that `transport: {module: tls, profile}` applies one profile to the client and to the server of a flow. The agent has client profiles and server profiles, and no name is in both lists. So every run and `fps module check` refused such a flow, and only the module guide said so.

## What changes

The contract and the schema say that the agent accepts the keyword only in a flow without a server side, and that a flow with one writes a `tls_upgrade` on each side. No file that ran before is refused, and no file that was refused runs now.

## Why not a second profile

A field for the profile of the server would make the keyword work for both sides. It would save one line of a scenario, and every older agent would refuse the field. `tls_upgrade` on each side already says the same, and every first party module uses it.

## Consumers

None. The embedded schema of the controller is the same text. Vetted under D13.
