## [2026-12-24] ingest | BUG-945 Finished runs survive a restart of the controller

With `data_dir`, the controller keeps finished runs in `data_dir/runs.db`: the record, the metrics, and the realism report. The setting `kept_runs` (default 100) bounds them. [Controller](../Controller.md#stored-runs) describes what is stored, when, and how large it is.

### Shared page notes

- The next release notes: the known limit "Finished runs are kept in memory" of v1.0.0 no longer holds with a `data_dir`. Two limits remain: capture records are still lost at a restart while their files stay, and a run that was open when the controller crashed or was killed is `failed` without metrics. An orderly stop ends an open run as `aborted` with `controller shutdown`, as in v1.0.0.
