## [2026-12-25] ingest | A permanent install loses its agent after a night switched off

Bug #1015, found while the simple setup of a second computer was designed: an agent whose certificate expired while it was off cannot renew it, and its one time token is used up. The certificate lasts 24 hours and is renewed with 8 hours left, so more than 8 hours off can be enough. [Install guide](Install-Guide.md) and [CLI](CLI.md) name the way out, which was run with the published 1.1.0. [Two-Machines](Two-Machines.md) now gives the right time that sessions have to finish, 30 seconds and not 10 (#1007).

## Shared page notes

none
