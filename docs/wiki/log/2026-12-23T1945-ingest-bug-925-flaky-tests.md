## [2026-12-23] ingest | Bug #925: two flaky tests, test code only

- The UDP batch test of bug #911 stopped its worker from another thread. A late stop let sessions end at their timeout of 2 s, and the closed loop started others in their place. Its sessions now wait 60 s, longer than the stop can take. With a stop made 3 s late the old test fails (10,824 starts for 5,000) and the new one passes.
- `a_capture_started_mid_run_holds_the_sampled_client_sessions` let tshark choose a protocol from the client port in its three strict filters. Port 34980 belongs to EtherCAT, so HTTP from it reads as a malformed packet. The filters now pass the same `-d` rule as the other calls. With client ports limited to 34950 to 35010 the old test failed on that filter in 23 of 25 runs and the new one in none.
- The shipped binary does not change, so the freeze before the tag of v1 is not touched.

## Shared page notes

none
