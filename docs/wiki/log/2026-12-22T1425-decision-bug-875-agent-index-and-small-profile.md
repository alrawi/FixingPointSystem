## [2026-12-22] decision | Bug #875: each agent of a run gets an index and streams of its own (CON-37, CTL-56, QA-16); the small profile of QA-07 runs on fps-qa06

Vetted by the vetting agent under D13, read only, at main `34d3e27b`. The full design with the contract wording is the design comment of 2026-12-22 on bug #875.

### Bug #875

- **The fault.** Every plan of a run carries one seed, worker ids count from 0 in every agent, and no generator knows the agent. In run 51045238544 of `qa-gate3` the three agents opened 395 connections each, the n-th ones at most 28 ms apart at a mean gap of 61 ms, and sent equal final counters.
- **The design.** An additive field `Plan.agent_index` (agent protocol 0.2.8), set by the compiler from the sorted agent ids and mixed into the seed by the agent. Index 0 keeps the streams of today, so a run on one agent and every published benchmark stay as they are. The TLS authority of a run keeps the run seed, because the two sides of a session may be on two agents.
- **Rejected.** A derived seed for each plan (breaks the rule of one seed, the seed of record and the TLS authority of older agents), the agent id as input (changes every run on one agent), worker ids unique in a run (at most 256 workers in a run), the slice offset (0 for two pinned pools).
- **Order.** CON-37 and the agent part of the bug in one pull request, then CTL-56, then QA-16, which makes the Gate 3 stage fail on agents in step. QA-16 merges before the run of record of QA-07. The exit criterion of Gate 3 does not change.
- **Found on the way and filed apart.** `contracts/README.md` promises a `session.id` that is unique in the run and shared by both sides of a flow, and the agent gives neither across agents. Ramps with constant arrivals and concurrency ramps draw nothing, so agents with equal shares still open them in step.

### The small profile of QA-07

- **Decision.** It runs on fps-qa06 and not on fat-nuc. It needs root, and the relay of fat-nuc refuses a job that needs root, because its account has no passwordless sudo. The context of D13 says otherwise, and decision 4 of D13 names fat-nuc for host tests; both are the owner's, and the coordinator reports this to him. On 2026-12-18 the owner told the coordinator to use rtx4k-01 fully for building and testing and said that the work can move off fat-nuc.
- **What is lost.** A second machine, a host with another CPU count (8), bare metal and another kernel. The case of fewer than 16 vCPUs stays covered by unit tests.
- **The run that counts.** 2026-12-22, 13:34:52 to 13:36:15 UTC, fps-qa06, 16 vCPUs, KVM, kernel 7.0.0-48-generic, commit `04c0351a` (the head of PR #876, whose tree `027e8431` is the tree of its merge commit `37b105ef` on main), agent sha256 `e17c8c57ea04207db73afbcd8bf17d199a300ccc8a236ddb116be213250ec109`. Exit 0, first line NOT A GATE RESULT, five of five runs pass: throughput 6.21 Gbit/s at 16 flows, its HTTP/1.1 figure 4.50 Gbit/s, 97 of 100 sessions a second for 10 s, its figure 96, and 200 of 200 sessions held; no failed session. It runs once more in the session of the trial.
- **Before the fix** the profile failed at `bf73b4a6`: the smoke level of 4 flows of `bench/qa06` gives 12 of 16 workers a target of 0, which the agent refuses.
