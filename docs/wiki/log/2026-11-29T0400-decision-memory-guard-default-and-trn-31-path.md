## [2026-11-29] decision | Memory guard stays on by default; bugs 759 and 764 join the TRN-31 path

The vetting agent decided under D13 on 2026-11-29, on PR #758 (bug #754) and PR #763 (bug #762).

**Memory guard default.** The guard (`--memory-limit auto`) stays on by default: it refuses sessions and fails the verdict. Rule C asks that no AF_XDP level ends with a killed agent, and that must hold for the agent a user gets. With the guard on, the 16 GiB guest holds 81k–83k AF_XDP sessions and 88k–91k kernel sessions, and none of the 3 runs per overload level ended in an OOM kill. PR #758 merges with changes C1–C6:
- controller mode takes the flag and logs refusals;
- a start line and a cause line in the log;
- measured figures in the docs.

**Bug #759 on the QA-06 path.** In fps-interp, `expect bytes` keeps a 64 KiB scratch per session side. That is 64 of the 74–76 KiB a held session side costs, on both backends.
- A concurrency cell measured before #759 is published as memory bound and is no result for TRN-31.
- QA-06's deciding run comes after bugs 759 and 764, with the guard at its default and refined rungs.
- A level where any guard refused a session never counts as sustained.

**TRN-31 also waits for bugs 759 and 764.** Bug #764 is that fps-tcp-own has no persist timer, so a lost window update deadlocks a zero-window sender.

**QA-07:** the reference host needs a memory figure as well as 16 vCPUs. That is about 332 GiB available for 2M held sessions at today's cost, restated after #759.

**PR #763:** merges as a stopgap under the Testing page's flaky rule. The original completion claim stays as an ignored test that references bug 764, and #764 is labelled `flaky`. The quarantine ends by 2026-12-06.

**Follow-ups filed:** #765 (the cgroup page cache counts as used memory) and #766 (measure the cost per side during the run; let a closed loop wait for room).
