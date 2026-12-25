# Handoff AGT-40 The agent says which address or route is missing before a run

| Field | Value |
|---|---|
| Issue | #973 |
| Branch | `wp/AGT-40` |
| Pull request | #1000 |
| Status | ready for review |
| Progress | 100% (4 of 4 plan steps) |
| Current holder | see the lease on the card |
| Last verified commit | 7f85c574 |

## Goal

On the kernel backend, prepare (and `fps-agent run`) says which local address or route to a pool on another agent is missing, with the command that repairs it, and changes nothing on the host.

## Plan

- [x] 1. `src/hostcheck.rs` with unit tests, seen to fail first
- [x] 2. Netlink lookups, wired into the session and the standalone run
- [x] 3. `tests/netns_check.sh` as root, CI step, Agent page, log entry
- [x] 4. Pull request, CI, review

## Done and verified

- `cargo test -p fps-agent --lib hostcheck` 14 passed, 10 of them seen to fail against a stub.
- `tests/netns_check.sh`, `netns_split.sh`, and `netns_smoke.sh` passed as root. The sandbox skips the VLAN and IPv6 cases.
- `cargo test -p fps-agent --no-fail-fast` as root: 454 passed, 7 ignored, 6 failed. The 6 are in afxdp_dhcp, afxdp_router, and afxdp_veth: the sandbox refuses to create the XSK map (`Operation not permitted`), and these runs use AF_XDP, which is not checked.
- `run` checks the flags before the host (CI job `rust` failed on the first order). `run_control` has a test of `prepare` with a client pool that is not local.

## Remaining

Merge of #1000.

## Next action

Wait for CI on #1000.

## Blockers and open questions

none

## Decisions taken in this package

- Local is what the routing table says, and a bind is tried as well.
- The check is called by the session and by `run`, not inside `prepare`, so that tests which only prepare a plan do not depend on the host.
- A pool on another agent in the loopback range is not looked up.
- A wrong interface gives `ip route replace`, because `add` fails when a route exists.

## Pitfalls

- The sandbox kernel has no IPv6.
- `cargo test` stops at the first test binary that fails. Use `--no-fail-fast` before a push that changes what every run does.

## Verify the current state

```bash
cargo test -p fps-agent --lib hostcheck
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | AGT-39 worker | claim | 7f85c574 | |
