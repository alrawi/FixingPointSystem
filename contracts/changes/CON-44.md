# CON-44 The action assert

Contract. Scenario contract v0.7, which also holds CON-43 and has no release yet. Additive.

Problem. An `expect` waits for bytes and cannot judge them. A client that got the page of a firewall, such as a 403 with a text, read it to the end and counted the session as a success.

## What changes

`assert: { value, equals | not_equals | contains }`. All are templates. The engine renders both and compares the bytes. The side fails when the comparison does not hold, with the reason `pattern_mismatch`, which already stands for received data that is not what the scenario asked for. The detail of the failure shows both values.

```yaml
- expect: { bytes: 12, timeout_ms: 5000 }
- assert: { value: "{{ last }}", equals: "HTTP/1.1 200" }
```

## Compatibility

No scenario that exists changes. An older agent refuses the action when it loads the scenario, and the controller refuses the test before that with `ErrAgentTooOld`, as for CON-43.

## Consumers

- **Engine.** `Op::Assert` of `fps-flow`, `FailureKind::Assertion` and `Cause::Assertion` of `fps-interp`.
- **Controller.** The template checks of the registry and the gate of the compiler.
- **Modules.** `web` asserts the status of every response.
