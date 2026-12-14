# Handoff TRN-31 The AF_XDP transport becomes available

| Field | Value |
|---|---|
| Issue | #632 |
| Branch | `wp/TRN-31` |
| Pull request | #820 |
| Status | in progress |
| Progress | 80% (4 of 5 plan steps) |
| Current holder | claude-trn31, lease until 2026-12-14T16:24:15Z |
| Last verified commit | 3df3f5f |

Status takes one of five values, which are in progress, paused, blocked, ready for review, and done.

## Goal

Set `fps_backend_afxdp::TRANSPORT_AVAILABLE` to `true`, so an agent that nobody forced selects AF_XDP on every host with AF_XDP sockets and native XDP, with the fallback rule of AGT-29. The tests that pin the constant follow the flip, the harnesses that measure the kernel backend pass `--backend kernel`, and the Agent and Transport pages state the selection and fallback rule and the limits of the default that the vetting of 2026-12-14 names.

## Plan

- [x] 1. A test that fails with the constant `false` (`engine/fps-backend-afxdp/tests/select.rs`), then the flip
- [x] 2. The tests of `engine/fps-agent` that pin the constant (`src/select.rs`, `tests/select.rs`, `tests/fallback.rs`, `tests/detect.rs`)
- [x] 3. `--backend kernel` in the kernel harnesses (Gate 1, Gate 2 mix, controller end to end)
- [x] 4. Transport and Agent pages, log entry, checks
- [ ] 5. Pull request and CI

## Done and verified

- With the constant `false` the three new tests of `engine/fps-backend-afxdp/tests/select.rs` fail (`the_transport_constant_is_set_since_trn_31`, `a_host_with_native_xdp_selects_af_xdp_with_the_default_transport_fact`, `a_forced_af_xdp_on_a_capable_host_is_honoured_with_the_default_transport_fact`); with `true` all 16 pass (3 of 16 fail before; the fourth new test, `a_forced_af_xdp_without_a_transport_is_refused_with_the_cause`, holds on both sides).
- Checks run locally: `cargo fmt --all -- --check`, `cargo clippy -p fps-backend-afxdp -p fps-agent --all-targets -- -D warnings`, `cargo test -p fps-backend-afxdp` and `cargo test -p fps-agent --no-fail-fast` (every test binary passes; the veth tests ran as root), `plan.py check`, `render --check`, `lint`, `bash -n` and `shellcheck` of the three harness scripts (no new finding).

## Remaining

Step 5.

## Next action

The coordinator applies F10 and F11 of the vetting, and the image jobs pass once the fix of bug #821 (#822) merges.

## Blockers and open questions

- **CI of #820 at 14c584d: `Build, boot, and run` and `image` fail on a controller bug that the flip exposes.** In the image VM the agent selects AF_XDP (virtio_net ports with native XDP on kernel 6.8.0-147, `selected the transport backend ... af_xdp`), and `GET /v1/capabilities` lists `backend af_xdp`. The run then fails at prepare: `the plan asks for backend kernel, and this agent runs af_xdp`. The run orchestrator (`controller/internal/runs/orchestrator.go`, `compile`) and the multi agent path (`controller/internal/multiagent/run.go`) build `compiler.Agent.Backend` from the first entry of `Capabilities.backends` (always `kernel`) and not from `selected_backend`, as `wiring.Inventory` and `agents.ToAPI` already do (the follow-up noted in the CTL-53 log entry). Fix: take `selected_backend` when it is set and fall back to the first known entry of `backends` otherwise. Those paths are not paths of TRN-31, so this package does not edit them. The coordinator filed it as bug #821, fixed by #822.

- The image (`image/files/usr/libexec/fps/fps-agent-start`) starts the agent without `--backend`, so an image agent on a virtio-net VM with AF_XDP sockets selects AF_XDP. `image/` is not a path of this package; the log entry hands the question of the VM test to the coordinator.

## Decisions taken in this package

- Only the constant moves. The selection rules, the fallback of AGT-29 and the forced paths are unchanged.
- The new tests read the transport fact through `AfXdpFacts::default()`, so they fail at run time with the constant `false` (a `const` assertion would fail the build instead).
- The limits on the pages use only figures of the committed files of 2026-12-14 (`bench/qa06/results/2026-12-14-fps-qa06/`, `engine/fps-datapath/results/trn41/guest-2026-12-14-closing/`) and the vetting entries of that day.

## Pitfalls

- The fake root `two-numa` (kernel 6.1, igb and two ice ports, AF_XDP from `kallsyms`) selects AF_XDP by default now, with the igb port deciding `Native`.
- The headings `Limits` repeat on the Transport page, so the new section names the Limits table in words and does not link a numbered anchor.

## Verify the current state

```bash
cargo test -p fps-backend-afxdp --test select
cargo test -p fps-agent --lib select:: --test select --test fallback
# expected: every test passes
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-14T14:50Z | claude-trn31 | claim | none | Claimed #632 with a 90 minute lease. |
| 2026-12-14T15:30Z | claude-trn31 | checkpoint | 3df3f5f | Flip, tests, harnesses, pages, log entry. Pull request #820 opened. |
| 2026-12-14T15:45Z | claude-trn31 | checkpoint | 14c584d | CI: the image jobs fail on the controller compiling a kernel plan for an AF_XDP agent (orchestrator reads backends[0]); outside the paths, reported to the coordinator. |
| 2026-12-14T15:55Z | claude-trn31 | checkpoint | pending | Vetting fixes F1 to F9 applied. |
