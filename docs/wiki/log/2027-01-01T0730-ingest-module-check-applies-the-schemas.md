## [2027-01-01] ingest | The module check applies the schemas of the contract

- `fps module check` has the new rule `contract-schema`. It compares the manifest and every scenario with the two JSON Schemas that the controller uses at the upload, so a module that passes on the machine of its author is not refused there for its form (#1063).
- The reader in `engine/fps-agent/src/schema.rs` knows the keywords that the two schemas use. A test fails when a schema brings another keyword or a pattern that the reader cannot compile.
- New dependency of the agent: `regex` without its Unicode tables, which the lock file held already for a development tool.
- Every first party module and every example passes.

### Shared page notes

- None.
