## [2026-12-25] decision | Version 1.1: modules by other developers, and an easy install

The owner set the order on 2026-12-25 (UTC): #945, AGT-34, the documentation for agents of other developers, and an install for people of very different technical background. Signing comes later.

Two agents without knowledge of the project tried v1.0.0 first. The one that wrote a module got it to work after about 20,000 words, and met mistakes that every check accepts: a placeholder in `expect.pattern`, a stored `03` that is sent as `3`, a parameter without a variable, a comment on the version line. The one that installed the release passed a first test in about 19 commands, and found that the README starts with a build from source, that the starter test of the web UI cannot run, and that everything ends with the terminal.

The vetting agent approved twelve packages and cut the rest. Known problems become rules of one checker, `fps-agent module check`, and not a second set in `validate.py`. `fps up` without root comes before `fps setup` with root. Failure samples in the report, module trees sent by the controller, one test across two agents, and HTTPS for the REST API are a second wave that waits for the owner.

## Shared page notes

none
