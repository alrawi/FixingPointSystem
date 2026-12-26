## [2026-12-26] decision | Version 1.1.1, the repairs of 1.1.0

The release holds #1015, #1013, #1007, #943 and #927. The [Install guide](../Install-Guide.md) has new pictures, and [Two machines](../Two-Machines.md) uses `load.drain_s` in place of shorter parameters.

### Findings

- Trial on a clean Ubuntu 24.04 with systemd: an install of 1.1.0 with a locked out agent `local` was offline for good, and `sudo ./fps setup` of 1.1.1 brought it back with its tests and runs. Under 1.1.1 an agent with an expired certificate renewed it by itself. An update of the trial with `fps up` kept its tests.
- A build of `release.yml` from a branch calls itself `0.0.0-dryrun`, so `fps setup` takes it for an older version and refuses the update. The trial used the agent of that build with a controller and an `fps` built with the version 1.1.1.
- `wget` keeps an older download and saves the new one as `.tar.gz.1`, so the pages use `wget -O`.
- With real values the reports showed a rate with 17 digits and the command line a throughput as `3.72e+06`. Both print short numbers now, and an observed value keeps its digits when rounding would contradict its rule.
- A revoked agent could register again on an open connection (#1034, found in #1031). `pki.Authority.Revoked` answers for each call. A certificate that expired in a long run and was replaced is no longer on record, and it is not a revoked one, so the check looks at the identity then.

### Shared page notes

none
