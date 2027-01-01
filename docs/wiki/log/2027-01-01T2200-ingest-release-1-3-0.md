## [2027-01-01] ingest | Version 1.3.0

- The version, the notes in `docs/release/v1.3.0.md`, and the contracts of v1.3.
- Eleven modules had changed since 1.2.0 and still had the version 0.1.0. `fps up` and `fps setup` keep the files of a version that the controller holds, so an update to 1.3.0 would have kept the old modules, with the product name on the wire and the slow `imap/mailbox_sync`. `dns`, `hls`, `http1`, `http2`, `imap`, `ldap`, `mqtt`, `pop3`, `sip_rtp`, `smb2`, and `smtp` are 0.1.1 now.
- `tools/release/module_versions.py` compares the modules with those of the last release, and the job `ops` runs it.
- Corrected in [CLI](../CLI.md): a member of the group `fps` can give the agent of a permanent install a module without root, when the module has no native functions and no extension.
- Updated [Operations](../Operations.md), [Agent](../Agent.md), [Controller](../Controller.md), [Image](../Image.md), and [Module Development](../Module-Development.md).
