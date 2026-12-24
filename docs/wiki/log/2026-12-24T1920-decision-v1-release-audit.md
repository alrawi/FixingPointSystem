## [2026-12-24] decision | v1 is not ready to tag: the release audit adds CTL-57, IMG-11 and OPS-09

- The coordinator told the owner on 2026-12-23 that v1 was ready to tag. That looked at the performance record only. An audit by an agent that had not seen the work compared the specification with main and with the files of a dry run, and the coordinator confirmed its main points.
- Missing against the specification: the web UI is served by nothing, the command line tool is in no release file, the image holds 2 of the 14 application modules, and the modules are not signed although the specification says so. The programs report 0.0.1 and 0.1.0, and README.md describes Phase 0.
- CTL-57 (the controller serves the UI), IMG-11 (the image and its formats) and OPS-09 (contents, versions and text of the release) are critical for v1. None changes the hot path of the agent. #930 and #932 merge first. The tag comes last, on a commit that holds all of it, and creates a draft that the owner publishes.
- Two questions are the owner's: whether v1 signs its modules or names it as a known limit, and whether the strike module is in the release, because the specification says that v1 delivers nothing for attacks.

## Shared page notes

none
