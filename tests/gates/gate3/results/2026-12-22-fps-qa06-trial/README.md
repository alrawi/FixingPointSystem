# QA-07: the trial of the Gate 3 suite, 2026-12-22

**NOT A GATE RESULT.** The plan names no reference host yet. This is the one run of the whole suite that QA-07 asks for before the run of record. Every one of its 42 checks passes, at one commit of main, `6a41b7ac`.

| Stage | Where it ran | Result |
|---|---|---|
| `t1`, gate profile | fps-qa06: KVM guest, 16 vCPUs, 125.8 GiB, kernel 7.0.0-48-generic, two E810 ports at 10G in zero copy mode (16 of 16 queues each) | pass |
| `multiagent`, `images`, `ui` | workflow run 51080424595 of `qa-gate3`, attempt 1, the push of the commit to main, GitHub hosted runner | pass |

`report.md` is the report of the four stages and `summary.json` its data, written by `run.sh --report` from a checkout of the commit. `small/` is the small profile of the t1 stage, run on fps-qa06 in the same session before the gate profile: it passes and says NOT A GATE RESULT.

## Tier T1, one AF_XDP agent with both sides

| Row | Bar | Runs | HTTP/1.1 figure (no bar) |
|---|---|---|---|
| Throughput, both directions added | 10 Gbit/s | 17.80, 17.83, 17.84 Gbit/s | 9.47 Gbit/s in one direction |
| New sessions | 100,000 a second, held | 100,038, 100,037 and 100,040 a second for 120 s, 100,007 a second for 600 s | 100,040 a second for 120 s |
| Concurrent sessions | 2,000,000 for 60 s | 2,000,000 at the lowest in three of three | none, no scenario of the module fits |

No session failed in any run and no frame was dropped between lanes in a throughput run. No run was void: steal was at most 0.10%, against a limit of 1%. Every run counted at its first attempt.

## What a reader should know

- **The readings that the sign-off carries** are listed in `report.md`: both directions are added, the bar runs send fill bytes and no HTTP/1.1 message, one agent carries both sides, and a concurrency level opens at 100,000 sessions a second.
- **The first level of the first run is slower.** 16 flows gave 10.13 Gbit/s in run 1 and 16.91 and 16.82 in runs 2 and 3. A rehearsal of the same profile earlier that day (commit `bf73b4a6`) had 9.84, 16.60 and 16.59. 10.13 is just above the bar of 10, and the 9.84 of the rehearsal was below it; the row passes on its other levels, because it takes the best level. The cause is not known. QA-16 adds a discarded warm up run before the run of record.
- **The three agents of `multiagent` sent equal final counters** and opened their sessions in step (bug #875). The stage does not check that yet; QA-16 adds the check before the run of record.
- **No format was booted on Hyper-V, VMware or Azure.** The images booted under QEMU with KVM.
- **What was checked again.** The vetting agent recomputed the three rows of tier T1 from the snapshot lines and the steal file, and its figures equal those of the records. It did not recompute the checks of the other three stages.
- **Nothing here proves that the guest was alone on its host.** Steal is the only measure of it.

## Files

- `t1/` holds every file of the stage as `t1_run.py publish` wrote it: logs and snapshot lines gzipped, the copies of the module tree left out, MAC addresses replaced by `<removed>`.
- `multiagent/`, `images/` and `ui/` hold the result files of the workflow artifacts. The captures, run archives and logs are not committed; `NOT-COMMITTED.sha256` lists them, and the artifacts stay at the workflow run as long as GitHub keeps them. So `report.md` cannot be written again from this directory alone: the checks of the captures need the capture files.
- The archive of the t1 files as published is `trial.tgz`, sha256 `5e0d2cfa28f366636b50a72aa40eafbcc66fb7e29124d448739033091cdbe0e1`, and of the unchanged files `mnt-trialraw.tgz`, sha256 `6af13c460aad8bd463d07baf6e6060394351ddd05e8bbc0f373264f58955363d`. Both are on the guest and not published.
