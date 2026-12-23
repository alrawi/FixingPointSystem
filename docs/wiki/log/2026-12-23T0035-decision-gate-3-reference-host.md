## [2026-12-23] decision | The owner names fps-qa06 as the reference host of Gate 3, and allows the raw benchmark archives to be published without identifying data

- **Reference host.** On 2026-12-22 (local time) the owner chose fps-qa06, the KVM guest with 16 vCPUs on rtx4k-01, as it is. The other options were the same guest with its 16 CPUs reserved for it, and another host. `REFERENCE_HOST` in `tests/gates/gate3/gate3_report.py` and the QA-07 entry carry the answer.
- **What it means.** The vCPUs are pinned and shared with the other work of the host. The suite covers this with its steal rule: a run with more than 1% steal is void and runs again. In the trial and in the two other sessions of the day the highest steal of a run was 0.10%.
- **Next.** The run of record at the commit of main that carries this change: stage `t1` on fps-qa06, and the stages `multiagent`, `images` and `ui` from the `qa-gate3` run of the push of the same commit. The owner signs off Gate 3 on its report.
- **Raw archives.** The owner allows a public GitHub release of the raw benchmark archives after identifying data is removed: user names, machine names, addresses and the like.
