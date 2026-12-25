## [2026-12-25] ingest | The module guide shows how to prove a length inside a message that has a length of its own

The first blind trial of QA-18 wrote a PostgreSQL module from the download alone. The module was right, and the trial found one fault that no tool saw: an outer length that was one too large passed `check`, `test`, a run, and the filter for malformed packets of tshark. The guide now has three lines that read what the outer length leaves, and `TestModuleGuideLengths` runs them with a right and with two wrong lengths. The guide also names the characters of `fill`, for which the author had to open the reference.

## Shared page notes

none
