# QA-17: the run of record of Gate 3 on the build that ships, 2026-12-23

**A gate result, signed off by the owner on 2026-12-24.** Every one of the 46 checks passes, at one commit of main, `5154aeee`. The owner signed off Gate 3 on 2026-12-23 on the [first record](../2026-12-23-fps-qa06-record/README.md). Its T1 rows are of a glibc build that does not ship, and the build that shipped then failed 98% of its sessions at the T1 rate ([#915](https://github.com/alrawi/FixingPointSystem/issues/915)). This record is of the static musl build that `release.yml`, the image and the container make since AGT-33, and it is the record of the sign-off. The repair of the 16 flow row (AGT-34) comes after v1, by his answer of the same day.

| Stage | Where it ran | Result |
|---|---|---|
| `t1`, gate profile | fps-qa06, the reference host that the plan names: KVM guest, 16 vCPUs, 125.8 GiB, kernel 7.0.0-48-generic, two E810 ports at 10G, 18:02 to 18:29 UTC | pass |
| `multiagent`, `images`, `ui` | workflow run 51397761896 of `qa-gate3`, attempt 1, the push of the commit to main, GitHub hosted runner | pass |

The agent of `t1` and of `multiagent` is `x86_64 static musl` with jemalloc 5.3.0, as each of their start lines says (29 logs of t1 and three of `multiagent`). The images hold a build of the same commit and target, made in their own job; the start line of a booted agent is in no artifact, and jemalloc shows there only in the build log, which is not committed.

`report.md` is the report of the four stages and `summary.json` its data, written by `run.sh --report` from a checkout of the commit. `small/` is the small profile of the t1 stage, run on fps-qa06 just before the gate profile: it passes and says NOT A GATE RESULT, as it does on every host.

## Tier T1, one AF_XDP agent with both sides

| Row | Bar | Shipped build, this record | First record, glibc build |
|---|---|---|---|
| Throughput, both directions added | 10 Gbit/s | 17.92, 17.98, 17.85 Gbit/s | 17.78, 17.78, 17.79 |
| of it, the level of 16 flows | none of its own | **15.32, 15.16, 15.19** | 16.43 to 16.91 |
| New sessions | 100,000 a second, held | 100,040, 100,037 and 100,038 a second for 120 s, 99,996 for 600 s | 100,041, 100,041, 100,038; 100,008 |
| Concurrent sessions | 2,000,000 for 60 s | 2,000,000 at the lowest in three of three | the same |
| HTTP/1.1 throughput, one direction (no bar) | none | 9.41 Gbit/s | 9.47 |

No session failed in any run and no frame was dropped between lanes in a throughput run. No run was void: steal was at most 0.02%, against a limit of 1%. Every run counted at its first attempt.

## What a reader should know

- **With 16 flows the shipped build is about 10% slower than the glibc build.** The cause is the copy routine of musl (24.5% of all samples in a profile of the runs of AGT-33). T1 is met at every level of the ladder. AGT-34 carries the repair. With more flows both builds end at about 17.9 Gbit/s, which looks like the limit of the ports, so a faster link may show the gap there too. This was not measured.
- **Nothing that changes the hot path of the shipped binary merges between this record and the tag of v1.** Otherwise the record would again be of a build that nobody gets.
- **The measured agent file is the one that `cargo` wrote,** 149.5 MB with its symbols, sha256 `d5554cee…`. `release.yml` makes the same build and removes the symbols, so the release file has another hash. At the tag that hash is to be recorded and the small profile run on that file.
- **The kernel backend is in no T1 row.** The acceptance runs of AGT-33 held 100,000 a second for 120 s with it, three of three.
- **The first level after an idle time is slower:** the discarded warm up run gave 7.99 Gbit/s at 16 flows (10.19 in the first record). The cause is frame loss between the two ports in the switch after some minutes without traffic (#891), and not the agent.
- **Concurrency in its first steady second.** The server side held 1,997,967, 1,997,950 and 1,998,283 there, so two runs were under the bar of 1,998,000 in that second. The rule of QA-14 leaves the first 2 s out, and after them every line holds 2,000,000.
- **Single seconds of the session rate.** The client completed fewer than 99,000 in 2, 3, 1 and 15 seconds of the four holds (4, 4, 0 and 7 in the first record). The lowest is 87,472, followed by 111,946. The attempts move with it, so it is the tick of the offer and not a loss. The hold of 600 s averages 99,996, just under the level, against 100,008 before.
- **Memory at 2,000,000 sessions:** the process grew by 46.8 GiB, against 59.75 GiB in the first record (12.0 against 15.3 KiB a session side).
- **Not covered by any stage:** the kernel backend at T1, clients and servers on separate agents (#904), HTTP/1.1 messages in the bar runs, a hypervisor other than KVM, a device under test.
- **The other readings of the first record hold here too:** both directions are added, the bar runs send fill bytes and no HTTP/1.1 message, one agent carries both sides, a concurrency level opens at 100,000 sessions a second, no device under test is between the ports, the runs of a row have one seed, `multiagent` proves the split and the sums and not load (the kernel backend, 90 sessions a second on a hosted runner), `ui` runs against fake agents, and no image was booted on Hyper-V, VMware or Azure.
- **What was checked again.** The vetting agent recomputed every value of the four stages from the raw files and the captures with code of its own, compared the artifacts byte for byte with those of the workflow run, and found no difference in a number.

## Files

- `t1/` and `small/` hold the files of the two t1 runs. `t1_run.py publish` left out the copies of the module tree and `t1.done` and removed the MAC addresses of the ports and the `macBase` of every plan. After it the home directory, the CPU model, and the bus address and firmware of the ports were replaced; a comparison line by line of this second step showed no other change. `report.md` and `summary.json` come out byte for byte the same from the files before and after it.
- `multiagent/`, `images/` and `ui/` hold the result files of the workflow artifacts. The name and address of the commit author are removed from `ui/report.json`. The captures, run archives and logs are not committed; `NOT-COMMITTED.sha256` lists them.
- The full set is kept by the project and not published: the raw t1 files, `record2-raw.tgz`, sha256 `f46a267f90cfd9f777b76b1fc0af50aafe88fa3dea30f9492d870dd27e4e2e4f`, and the three workflow stages, `gate3-record2-workflow-stages.tgz`, sha256 `6c12eb942af37baa6917fca59fc7fb88cc262e52c15e23f434377a7ed932fe7c`.
- The report that the guest wrote says NOT A GATE RESULT, because t1 ran alone there. The gate result is the joined report here.
