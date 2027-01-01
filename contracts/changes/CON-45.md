# CON-45 What the first failed sessions saw

Contract. Agent protocol from 0.2.15 to 0.2.16 and the REST API from 0.21.0 to 0.22.0. Additive.

Problem. A run said how many sessions failed and for which reason, such as `pattern_mismatch`. It did not say at which action or what the peer had sent, so a person had to record the traffic and read it. The engine had the answer since ENG-33 (`FailureDetail`), and nothing asked for it.

## What changes

| Place | Change |
|---|---|
| `Heartbeat.failure_samples`, message `FailureSample` | New. One entry for each kind of failure of a mix entry: flow, side, action, reason, one line of detail, and a count |
| `AgentRun.failure_samples`, schema `FailureSample` | New. The same over REST, in a run and in its report |
| Reports | The text report and the HTML report have the section "Why sessions failed", the CSV rows of kind `failure`, and the web UI the same table on the page of a run and of a report |

## Bounds

Each worker of the agent runs one side of one mix entry and looks at its first 32 failed sessions, so the failures of the servers cannot use up what the clients may report. The agent keeps 8 kinds for a mix entry and sends at most 24 in a heartbeat, each with a detail of at most 400 bytes. The controller applies the bound of 24 again and cuts a text at 512 bytes. A session that passes copies at most 64 bytes for each `expect bytes` while its worker has looked at fewer than 32 failures, which in a run without failures is the whole run, and keeps them until it ends.

## What the detail can hold

Text of the scenario, the values that an `assert` compared, the host of a failed connection, and up to 64 bytes that the peer of a session sent. The last is the traffic of the test itself and can hold what a device under test answers. The bytes outside printable ASCII are escaped, the controller removes control characters, and a reader shows the text as text.

## Compatibility

A field and a message, and an optional property. An agent before 0.2.16 sends none, and every reader shows nothing then.
