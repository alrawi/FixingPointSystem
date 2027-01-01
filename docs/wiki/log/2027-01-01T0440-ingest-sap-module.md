## [2027-01-01] ingest | The sap module

- New module `sap` with the scenarios `announce_audio` and `announce_video`, after RFC 2974 and RFC 8866. The owner asked for session announcements on 2026-12-31.
- It is the first application module without a native crate. `int_bytes` writes the header.
- Checked with tshark on a run of two agents: 24 sessions, 96 datagrams, no malformed message and no note of the decoder, and every field as written.
- nDPI has no name for the protocol, so the module has no fixture and does not join the realism job.
- Updated [Modules](../Modules.md) and the README of the repository.

### Shared page notes

- None.
