# Handoff CLI-09 fps setup --join on the second computer (package P2)

| Field | Value |
|---|---|
| Issue | #1021 |
| Branch | `wp/CLI-09`, stands on `wp/CLI-08` (#1022) |
| Pull request | open against `main`, holds #1022 until that is merged |
| Status | ready for review |
| Progress | 100% of P2 (P3 is open) |
| Current holder | none: `fps_swarm.py claim` refuses the issue |

## Done and verified

- `cd cli && GOWORK=off GOPROXY=off go test ./... && golangci-lint run` passes. The existing tests of setup are not changed.
- Trial with two computers (two systemd containers on one bridge; published 1.1.0 programs, fps built from this branch as 1.2.0 and 1.2.1): dry run, wrong version, expired file, stopped controller on A each left every file of B as it was; join; `status` with and without root; restart of the unit and reboot of B without the file; upgrade with `setup` without `--join` kept the key; join again with the programs in place; a used token left B as it was; `uninstall` left only `/etc/passwd-` and `/etc/group-` (backups of shadow-utils); `uninstall --purge`.

## Behaviour that P3 needs for the guide and the pages

- A: `sudo fps agent add agent-b --address ADDR` writes `agent-b.fpsjoin` in the current folder and prints the fingerprint that B shows. Copy, then B: `sudo ./fps setup --join ~/agent-b.fpsjoin` in the unpacked download of the same version. B deletes the file after success.
- The file must be in a folder, with all folders above it, that only root and the caller can change. `/tmp` itself is refused. In a container guide, put it in a home folder.
- B needs systemd and a journal (`journalctl`). A reboot of the guide's B can be `systemctl restart fps-agent`.
- `fps status` on B: name, unit state, computer A reachable, end of the certificate (needs sudo). Exit 1 when the agent does not run, A is not reachable, A does not know the agent, or there is no usable certificate.
- Upgrade: A first, then `sudo ./fps setup` (no `--join`) on B.
- `fps uninstall` on B removes the program, the key, the certificate and the account. Test captures stay until `--purge`. Then on A: `sudo fps agent remove agent-b`.
- A finished join is finished without the file by `sudo ./fps setup`. A new join of an agent that is online needs `sudo systemctl stop fps-agent` on B first, because `agent add` refuses an online name.
- Row "A does not know this agent" (see below): on A, when no test runs, `sudo systemctl restart fps-controller`.

## Finding for the controller (not in this package)

The controller adds an agent to its inventory when it makes a token, but keeps that only in memory. If it restarts between `agent add` and `setup --join`, the enrollment succeeds and the controller then refuses the agent ("agent agent-b is not enrolled") until it restarts once more. A second `agent add` with a new address restarts it too. Seen in the trial. B now detects this and says what to do, in `setup` and in `status`. The repair belongs in the controller.

## Decisions taken in this package

- The unit passes `--agent-id NAME` as two words, not `--agent-id=NAME` as the security review says: fps-agent does not read the `=` form ("unknown flag"). The name starts with a letter or digit and holds only letters, digits, `-` and `_`.
- An upgrade of an agent install makes no restore point: it changes no data. Its steps are taken back one by one; a killed one is finished by running `setup` again.
- `uninstall` without `--purge` removes the key and certificate of an agent install, unlike the data of a controller.
- `add` now prints the fingerprint, so that there is something to compare with what B shows.

## Verify the current state

```bash
cd cli && GOWORK=off GOPROXY=off go test ./internal/fpscli/...
```
