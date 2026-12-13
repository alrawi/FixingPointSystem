## [2026-12-13] ingest | TRN-41 round 4, step 2: the default of spin_passes is 32

Issue #774. Step 2 of the round 4 order of `2026-12-13T0730-decision-trn-41-change-3-held-round-4-order.md`, as the vetting of `2026-12-13T1000-decision-trn-41-step-1-read-step-2-spin-default.md` set it: `DatapathConfig::default().spin_passes` goes from 256 to 32, in one commit, compared with its parent with no agent flag on either arm.

The branch is based on `a77f02e4` (change 2 and step 1). Three commits: the TRN commit (the constant, the comments, the Transport page, and `tests/spin_default.rs`, which runs an idle lane on memory ports and checks that it sleeps after 32 empty passes by the loop stats `passes`, `busy_passes` and `sleeps`, and fails at 256); a coordinator style commit (the agent tests that pinned 256 and the `stack settings` line of `Agent.md`, which reads `lane_spin_passes 32 ... diagnostic 0` with no flag); and the handoff with `ab_spin.sh`, the host test.

Not measured yet: the pairs and the ladder on the guest. The decision rule is in the plan (TRN-41) and in the handoff. If 32 does not pass it, this pull request is not merged and step 3 runs against main.

### Shared page notes

- **Agent page:** the settings line and the flag table default of `docs/wiki/Agent.md` are in this pull request (the coordinator style commit).
- **Testing page:** one new test file, `engine/fps-datapath/tests/spin_default.rs` (no root).
- **Module-Development:** nothing, no module interface changed.
