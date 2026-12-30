## [2026-12-30] ingest | CLI-capture `fps run start --capture FILE` records the traffic of a run

- Captures existed only in the REST API. The command starts one as soon as the run is running, follows the run, downloads the file at the end, and prints the note of the capture.
- The default port is that of the clients, because a client session has both directions. A test with clients on more than one port must name one.
- The flags are checked against the test before the run starts, so a typing error costs no run. A capture that fails later never hides how the run ended.
- Measured on one computer with the sample test: 1048 of 1048 sessions are in the file.
- Updated [CLI](../CLI.md#recording-the-traffic-of-a-run). No contract change.

### Shared page notes

- None.
