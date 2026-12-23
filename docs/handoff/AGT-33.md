# Handoff AGT-33 The shipped agent allocates with jemalloc

| Field | Value |
|---|---|
| Issue | #915 (not to be closed by the pull request; the host runs close it) |
| Branch | `wp/AGT-33` |
| Pull request | #918 |
| Status | ready for review |
| Progress | 100% (5 of 5 plan steps) |
| Current holder | claude-dd0092, no card: the helper refused to claim #915 (no status label) |
| Last verified commit | the head of the branch |

## Goal

The static musl build of `fps-agent` must hold 100,000 sessions/s and give memory back after an overload. The form (jemalloc in the binary only, settings at build time, bench and gate on the shipped build, a configurable overload step) was vetted by the coordinator, who writes the plan entry and the decision log.

## Plan

- [x] 1. jemalloc in `main.rs`, the settings, the start line, the lock
- [x] 2. `make` in `image/build.sh`
- [x] 3. bench/qa06 and Gate 3 t1: shipped build, target and allocator records
- [x] 4. The options of the overload step
- [x] 5. Docs, log entry, tests

## Done and verified

See the pull request.

## Remaining

- [x] The runs on the guest (comment on #920). `AF_XDP_SIDE_BYTES` stays at 18 KiB: 12.1 KiB a side were measured at 2,000,000.
- [ ] Acceptance 2, the throughput ladder: missed at 16 flows (0.89), accepted by the vetting decision of 2026-12-23, carried by AGT-34.
- The docker build of `Dockerfile.agent` was not run here.
- `Operations.md` text is in the log entry.

## Next action

Review of the pull request.

## Blockers and open questions

none

## Decisions taken in this package

- `tikv-jemallocator` and `tikv-jemalloc-ctl` 0.6.1, not 0.8.0: 0.8.0 builds, but its control API needs `unsafe` to read `opt.dirty_decay_ms`, and `main.rs` forbids it.
- The runner reads the target from the ELF file, so it can warn before a run and for any agent.

## Pitfalls

- The two settings equal the defaults of jemalloc 5.3, so the start line alone does not show that the build variable took effect. `tests/allocator.rs` reads `config.malloc_conf`.
- `cargo` moves unrelated packages in `Cargo.lock` when it adds the crates. Add only the new stanzas and check with `cargo metadata --locked`.

## Verify the current state

```bash
cargo test -p fps-agent --test allocator   # 2 pass
python3 -m pytest -q bench tests/gates/gate3
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-23T14:00 | claude-dd0092 | finish | head | |
