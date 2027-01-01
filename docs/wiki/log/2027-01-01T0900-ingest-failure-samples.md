## [2027-01-01] ingest | What the first failed sessions saw

- A run says why its sessions failed: the flow, the side, the action, the reason, and what the session saw, for the first failures of each mix entry (CON-45, agent protocol 0.2.16, REST 0.22.0).
- `fps run start --watch`, the text, HTML, and CSV reports, and the web UI show it.
- Checked on two agents with a web server that answers 403: `64 x web/visit_plain, client, flow page, action 4: assert: pattern_mismatch`, `the value is "HTTP/1.1 403" and must equal "HTTP/1.1 200"`.
- `fps preflight` adds the line `The first failure on the clients: ...` to a finding, and `first_failure` to its JSON.
- Updated [Engine](../Engine.md) and [CLI](../CLI.md).

### Shared page notes

- Controller and Web-UI can name the section in their descriptions of the reports.
