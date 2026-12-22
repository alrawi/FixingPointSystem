DIAGNOSTIC RUN, NOT A RESULT: --concurrency-open-rate 0

# QA-06 benchmark summary

No level of a diagnostic run is compared.

## Concurrency: opening and holding

A concurrency level opens at 100,000 sessions a second, the T1 figure for new sessions: its ramp is the larger of --ramp and the level over that rate, rounded up to a whole second (--concurrency-open-rate sets the rate, 0 keeps --ramp; another rate is diagnostic). A level counts as held when the server side holds at least 99.9% of it in every snapshot of the steady phase after its first 2 s, and the client had started at least 97% of it at its first snapshot of the steady phase; a level below that share is marked offer bound.

| Backend | Level | Ramp (s) | Open rate | Lowest held on the server side | Seconds to held | Started at the end of the ramp | Passed |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 2e+06 | 3 | 0 | 743,017 | never | 20.2% (offer bound) | NO |
