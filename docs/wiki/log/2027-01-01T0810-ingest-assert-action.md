## [2027-01-01] ingest | The action assert

- Scenario contract v0.7 has the action `assert` (CON-44). It compares a value with `equals`, `not_equals`, or `contains` and fails the session with `pattern_mismatch`. The transaction of that answer counts as failed too.
- `web` asserts the status of every response, so the page of a firewall no longer counts as a success. The older modules do not use it yet, because their scenarios would then need agents of `engine_api` 0.2.15.
- Checked on two agents: 976 visits at 100 a second, none failed.

### Shared page notes

- None.
