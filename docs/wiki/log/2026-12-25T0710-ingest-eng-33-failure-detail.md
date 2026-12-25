## [2026-12-25] ingest | ENG-33: a failed session side says where it failed

`SideRecord` carries an optional `FailureDetail`: the path of the failing action as a loader location, what an `expect` waited for, the count of bytes and the first 64 of them, the address of a failed open, or the error of a render. A side makes it only after a failure and while its `DetailBudget` lasts. `fps-runtime` attaches none, so a run behaves as before. [Engine](../Engine.md) describes it.

## Shared page notes

None for module authors: how a module is written does not change.

**For AGT-36.** Attach a `DetailBudget` with `ScenarioInstance::set_detail_budget`, print `detail.location()`, and escape `head` and `Waited::Pattern`.

**For a package in `fps-flow`.** The loader does not mark the `tls_upgrade` that the flow keyword `transport` inserts, so a detail cannot leave it out of the path. A count of inserted ops on `Program` would fix it.
