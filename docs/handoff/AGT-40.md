# Handoff AGT-40 The agent says which address or route is missing before a run

| Field | Value |
|---|---|
| Issue | #973 |
| Branch | `wp/AGT-40` |
| Pull request | none yet |
| Status | in progress |
| Progress | 75% (3 of 4 plan steps) |
| Current holder | see the lease on the card |
| Last verified commit | 7f85c574 |

## Goal

On the kernel backend, prepare (and `fps-agent run`) says which local address or route to a pool on another agent is missing, with the command that repairs it, and changes nothing on the host.

## Plan

- [x] 1. `src/hostcheck.rs` with unit tests, seen to fail first
- [x] 2. Netlink lookups, wired into the session and the standalone run
- [x] 3. `tests/netns_check.sh` as root, CI step, Agent page, log entry
- [ ] 4. Pull request, CI, review

## Done and verified

- `cargo test -p fps-agent --lib hostcheck` 14 passed, 10 of them seen to fail against a stub.
- `tests/netns_check.sh`, `netns_split.sh`, and `netns_smoke.sh` passed as root. The sandbox skips the VLAN and IPv6 cases.
- The test targets exit_codes, run_control, session, split, standalone, redial, tls, mtls, first_party, contract, select, extensions passed.

## Remaining

Pull request, CI (it shows the VLAN and IPv6 cases), review.

## Next action

Open the pull request and wait for CI.

## Blockers and open questions

none

## Decisions taken in this package

- Local is what the routing table says, and a bind is tried as well.
- The check is called by the session and by `run`, not inside `prepare`, so that tests which only prepare a plan do not depend on the host.
- A pool on another agent in the loopback range is not looked up.
- A wrong interface gives `ip route replace`, because `add` fails when a route exists.

## Pitfalls

- The sandbox kernel has no IPv6.

## Verify the current state

```bash
cargo test -p fps-agent --lib hostcheck
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | AGT-39 worker | claim | 7f85c574 | |
