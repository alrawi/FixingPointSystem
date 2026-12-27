# Handoff CLI-09 fps setup --join on the second computer (package P2)

| Field | Value |
|---|---|
| Issue | #1021 |
| Branch | `wp/CLI-09`, stands on `wp/CLI-08` (#1022) |
| Pull request | #1029 (draft), holds #1022 until that is merged |
| Status | ready for review |
| Progress | 100% of P2 (P3 is open) |
| Current holder | none: `fps_swarm.py claim` refuses the issue |

## Done and verified

- `cd cli && GOWORK=off GOPROXY=off go test ./... && golangci-lint run` passes. The existing tests of setup are not changed.
- Trial with two computers (two systemd containers on one bridge; published 1.1.0 programs, fps built from this branch as 1.2.0 and 1.2.1): dry run, wrong version, expired file, stopped controller on A each left every file of B as it was; join; `status` with and without root; restart of the unit and reboot of B without the file; upgrade with `setup` without `--join` kept the key; after the review, again on two containers: mode 0644, no terminal, wrong code and answer `n` left B unchanged; answer `y` and `--code` joined; an upgrade with A stopped went back; join to other names; blind uninstall named `agent remove`; join again with the programs in place; a used token left B as it was; `uninstall` left only `/etc/passwd-` and `/etc/group-` (backups of shadow-utils); `uninstall --purge`.

## Behaviour that P3 needs for the guide and the pages

- A: `sudo fps agent add agent-b --address ADDR` writes `agent-b.fpsjoin` in the current folder and prints `Code: ...`, the first 32 hex digits of `ca_sha256`. Copy, then B: `sudo ./fps setup --join ~/agent-b.fpsjoin` in the unpacked download of the same version. B shows the code and asks `[y/N]`; without a terminal it refuses unless `--code CODE` is given. B deletes the file after success.
- B refuses a join file that others can read: `chmod 600` after a copy that keeps mode 0644.
- The file must be in a folder, with all folders above it, that only root and the caller can change. `/tmp` itself is refused. In a container guide, put it in a home folder.
- B needs systemd and a journal (`journalctl`). A reboot of the guide's B can be `systemctl restart fps-agent`.
- `fps status` on B: name, unit state, computer A reachable, end of the certificate (needs sudo). Exit 1 when the agent does not run, A is not reachable, A does not know the agent, or there is no usable certificate.
- Upgrade: A first, then `sudo ./fps setup` (no `--join`) on B.
- `fps uninstall` on B removes the program, the key, the certificate and the account. Test captures stay until `--purge`. Then on A: `sudo fps agent remove agent-b`.
- A finished join is finished without the file by `sudo ./fps setup`. A new join of an agent that is online needs `sudo systemctl stop fps-agent` on B first, because `agent add` refuses an online name.
- Row "A does not know this agent" (see below): on A, when no test runs, `sudo systemctl restart fps-controller`.

## Finding for the controller (not in this package)

The controller adds an agent to its inventory when it makes a token, but keeps that only in memory. If it restarts between `agent add` and `setup --join`, the enrollment succeeds and the controller then refuses the agent ("agent agent-b is not enrolled") until it restarts once more. A second `agent add` with a new address restarts it too. Seen in the trial. B detects this and says what to do, in `setup` and in `status`; `setup` without the file finishes afterwards. The repair is #1031.

## Decisions taken in this package

- The unit passes `--agent-id NAME` as two words, not `--agent-id=NAME` as the security review says: fps-agent does not read the `=` form ("unknown flag"). The name starts with a letter or digit and holds only letters, digits, `-` and `_`.
- An upgrade of an agent install makes no restore point: it changes no data. Its steps are taken back one by one; a killed one is finished by running `setup` again.
- `uninstall` without `--purge` removes the key and certificate of an agent install, unlike the data of a controller.
- `add` prints the code, so that there is something to compare with what B shows.

## Changes after the security review of #1029

All findings reproduced first with a failing test (`cli/internal/fpscli/review_test.go`).

- Joined means: the certificate verifies against `/etc/fps/ca.crt` and its name is that of the record, or a token is still there. Success of a join and of an upgrade waits for `session open` in the log of this start of the unit (90 s).
- The code, `--code`, and the question (decision of the coordinator).
- A join file that others can read is refused.
- B gets `fps`, `fps-agent`, the modules, the licence and the notices, not `fps-controller`.
- "another build" now says to uninstall and then join again with a new file.
- Version is checked before the fields; a hostile format string is cut; the authority must be a CA; a blind uninstall on B names `agent remove`.
- A blind uninstall leaves `/opt/fixingpoint/modules`, as it does after a controller install.

## Verify the current state

```bash
cd cli && GOWORK=off GOPROXY=off go test ./internal/fpscli/...
```
