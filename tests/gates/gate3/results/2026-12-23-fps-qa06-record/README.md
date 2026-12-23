# QA-07: the run of record of Gate 3, 2026-12-23

**A gate result, waiting for the owner's sign-off.** Every one of the 46 checks passes, at one commit of main, `79a805c8`. The owner signs off Gate 3; this directory is what he signs off on.

| Stage | Where it ran | Result |
|---|---|---|
| `t1`, gate profile | fps-qa06, the reference host that the plan names: KVM guest, 16 vCPUs, 125.8 GiB, kernel 7.0.0-48-generic, two E810 ports at 10G, 03:38 to 04:05 UTC | pass |
| `multiagent`, `images`, `ui` | workflow run 51213587048 of `qa-gate3`, attempt 1, the push of the commit to main, GitHub hosted runner | pass |

`report.md` is the report of the four stages and `summary.json` its data, written by `run.sh --report` from a checkout of the commit. `small/` is the small profile of the t1 stage, run on fps-qa06 just before the gate profile: it passes and says NOT A GATE RESULT, as it does on every host.

## Tier T1, one AF_XDP agent with both sides

| Row | Bar | Runs | HTTP/1.1 figure (no bar) |
|---|---|---|---|
| Throughput, both directions added | 10 Gbit/s | 17.78, 17.78, 17.79 Gbit/s | 9.47 Gbit/s in one direction |
| New sessions | 100,000 a second, held | 100,041, 100,041 and 100,038 a second for 120 s, 100,008 a second for 600 s | 100,042 a second for 120 s |
| Concurrent sessions | 2,000,000 for 60 s | 2,000,000 at the lowest in three of three | none, no scenario of the module fits |

No session failed in any run and no frame was dropped between lanes in a throughput run. No run was void: steal was at most 0.04%, against a limit of 1%. Every run counted at its first attempt. The discarded warm up run gave 10.19 Gbit/s at 16 flows.

## What a reader should know

- **The readings that the sign-off carries** are listed in `report.md`: both directions are added, the bar runs send fill bytes and no HTTP/1.1 message, one agent carries both sides, and a concurrency level opens at 100,000 sessions a second.
- **Throughput meets 10 Gbit/s only with both directions added.** Each direction carries about 8.9 Gbit/s on a 10G port. The value of a run is its best level, 256 flows, and a level is measured over 9 s.
- **The first level after an idle time is slower, and the cause is not known.** The discarded warm up run gave 10.19 Gbit/s at 16 flows; the same level gave 16.43 to 16.91 in the three runs after it. The trial had 10.13 in its first counted run. The row takes the best level, so it would also pass without the warm up.
- **The repeats show that the result repeats, not how it varies.** The runs of a row have one seed, so the three holds of 120 s attempted exactly the same number of sessions.
- **Holds are read between the first and the last steady line:** 119.0 s of the 120 and 599.0 s of the 600. The lowest held number of a concurrency run is read over 58 lines, after the first 2 s of its steady minute.
- **No device under test.** The two ports are joined through a switch. Other work shares the physical host; steal is the only measure of it.
- **`multiagent` proves the split and the sums, not load.** The agents have the kernel backend, 90 sessions a second in all, and both sides of their own slices in their own namespace.
- **No format was booted on Hyper-V, VMware or Azure.** The images booted under QEMU with KVM, and the run inside the VM has the kernel backend. The five runs have equal totals, because plan and seed are the same.
- **The session counts in the files `vm-run.out` are too high.** `image/tests/vm-run.sh` adds the samples of the run, which are running totals (2,111 http1 sessions for 349). Its check asks for more than none, and the report reads the totals of the run, so no verdict changes.
- **`ui` runs against a real controller with fake agents.**
- **Against the trial** of 2026-12-22: 17.80 to 17.84 Gbit/s there and 17.78 to 17.79 here; new sessions and concurrent sessions are the same to four digits.
- **What was checked again.** The vetting agent recomputed every value of the four stages from the raw files with code of its own, compared the three artifacts byte for byte with those of the workflow run, and found no difference in a number. It did not recompute the final counters of the agents from the recorded gRPC traffic, the hashes of the disk images (the disks are not in the artifact), or the build of the agent on the guest.

## Files

- `t1/` and `small/` hold every file of the two t1 runs as `t1_run.py publish` wrote it: logs and snapshot lines gzipped, the copies of the module tree left out, MAC addresses replaced. Then the home directory, the CPU model, and the bus address and firmware of the ports were replaced, and nothing else; a comparison line by line showed no other change. The host name stays, because the gate compares it with the plan. `report.md` and `summary.json` come out byte for byte the same from the files before and after this.
- `multiagent/`, `images/` and `ui/` hold the result files of the workflow artifacts. The name and address of the commit author are removed from `ui/report.json`. The captures, run archives and logs are not committed; `NOT-COMMITTED.sha256` lists them. So `report.md` cannot be written again from this directory alone: the checks of the captures need the capture files.
- The full set is kept by the project and not published: the raw t1 files, `record-raw.tgz`, sha256 `d7c207defd063b397b7034b439f860a36f1a3416f7e3beb9237bf56d9af15337`, and the three workflow stages, `gate3-record-workflow-stages.tgz`, sha256 `580fdac2f370fe82c442da61815b9835c88b8517fb5154dcf0a01dd8bb6758a4`. The artifacts also stay at the workflow run as long as GitHub keeps them.
- The report that the guest wrote says NOT A GATE RESULT, because t1 ran alone there. The gate result is the joined report here.
