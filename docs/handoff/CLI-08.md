# Handoff CLI-08 One file joins a second computer

| Field | Value |
|---|---|
| Issue | #1021 |
| Branch | `wp/CLI-08` |
| Pull request | not yet |
| Status | in progress |
| Progress | 33% (1 of 3 packages) |
| Current holder | none: `fps_swarm.py claim` refuses the issue (`status:ready`, `type:followup`, no catalog entry) |
| Last verified commit | see the session log |

## Goal

`sudo fps agent add NAME --address ADDR` on computer A writes one file; `sudo ./fps setup --join FILE` on computer B installs only the agent. The work order is in issue #1021.

## Plan

- [x] 1. P1, computer A: `agent add`, `agent remove`, the join file type, the config editor.
- [ ] 2. P2, computer B: `setup --join`, upgrade, status, the hint of uninstall.
- [ ] 3. P3, tests and pages: e2e, the guide job, Two-Machines, CLI, Install-Guide.

## Done and verified

- P1: `cd cli && GOWORK=off GOPROXY=off go test ./... && golangci-lint run` passes.
- Real trial on the isolated test computer (published 1.1.0, address of its own network card): dry run; `add` (ports on 0.0.0.0, REST on 127.0.0.1, file 0600 of the calling user); `fps-agent` enrolled with the token and CA of the file and was online; `add` of that name refused; `add` of another name restarted nothing; `remove` ended the session; `demo` passed; a controller that refused the new file (an `ExecStartPre` drop-in) left `controller.yaml` with the same sha256; `uninstall --purge` removed everything.

## Remaining

P2 and P3. Until P2, `add` names a command (`setup --join`) that does not exist. Not tried on a real host: the refusal while a run is active, and a second physical computer.

## Next action

P2: `decodeJoin`, `checkVersion`, `checkExpiry` of `join.go`, then the handshake with `dialController`, then the agent only install in `cmd_setup.go`.

## Blockers and open questions

The pull request is not merged before release 1.1.1 is tagged, and needs a security review.

## Decisions taken in this package

- `ca_sha256` is the SHA-256 of the first certificate (DER), as `CAFingerprint` of the controller.
- `--out` must end in `.fpsjoin`, so that a typing error replaces no other file.
- `add` waits for the agent `local` after the restart only when it was online before.
- `controller.yaml.fps-before` is there only while a change is not checked. It is not in the record; `uninstall` removes a left over one by name.
- The three host questions of `add` (addresses, state of the controller, TLS dial) are in `hostOps`.

## Pitfalls

- The fake controller of `setup_test.go` writes a CA that is not a certificate; the agent tests write a real one.

## Verify the current state

```bash
cd cli && GOWORK=off GOPROXY=off go test ./internal/fpscli/...   # passes
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-3e5e2c | start, P1 done | first commit of the branch | no lease |
| 2026-12-25 | claude-3e5e2c | security review changes | second commit | P2 waits for the coordinator; its review points are in the work order |
