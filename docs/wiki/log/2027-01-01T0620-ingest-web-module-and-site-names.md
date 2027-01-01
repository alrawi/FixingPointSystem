## [2027-01-01] ingest | The web module and site names

- Scenario contract v0.7 (CON-43): `pick(list)`, `session.server_ip`, and a template as `server_name`. Agent protocol 0.2.15, which changes no message.
- New module `web` with `visit`, `visit_http1`, and `visit_plain`: a DNS lookup of one site out of a list, then the page and its objects from that site, by three browsers. Issue #1058.
- The controller refuses such a scenario when an agent of the test is below `engine_api` 0.2.15, because that agent would send the placeholder as SNI. Checked with a build of 0.2.14.
- `fps-agent module test` compares `expected_bytes` with the measured mean by the larger of 5% and three standard errors, because a scenario that draws its sizes differs from run to run.
- Checked on two agents with the kernel backend: 6,051 visits at 400 a second, none failed. The capture of a run at 20 a second has 371 visits, 51 sites, and no reset, and every connection followed an answer with the address of its server.
- Known limits: `http1` and `http2` still ask for one name, and a change of their `host` does not change the SNI.

### Shared page notes

- None.
