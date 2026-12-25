# The blind trials of version 1.1

On 2026-12-25 three agents that had never seen the project got only the bundle of a trial release and a task (QA-18). They were not allowed to read the source, the issues, or other folders. The files here are what they left: their logs, unedited, and for the modules the tree, the test, and the output of the decoder. The first trials, with v1.0.0, are the measure.

| Trial | v1.0.0 | 1.1, first | 1.1, second | Target |
|---|---|---|---|---|
| Protocol of the module | redis | PostgreSQL 3.0 | RTSP 1.0 | not redis |
| Build | v1.0.0 | `d83049c9` | `10738a88` | |
| Words read before the first pass of the own module | about 20,000 | 6,407 | **3,965** | at most 5,000 |
| Product commands before that | none existed | 14 | 10 | |
| Failed sessions of the run with every size | | 0 of 225 | 0 of 115 | 0 |
| Lengths right on the wire, 1 byte to 1 MiB | wrong replies had passed | yes | yes | yes |
| A wrong length is caught | no | yes, one of two by the decoder only | yes | yes |

| Trial of the install | v1.0.0 | 1.1 | Target |
|---|---|---|---|
| Files to download | 25 | 1 | |
| Commands to a report | about 19 | **4** | at most 5 |
| Both services back after a restart, with the earlier runs | no units in the release | yes | yes |

The coordinator checked each result again: the value lengths of both captures with tshark, the bytes of the RTSP bodies as TCP payload, the four commands, and the restart.

## What the trials changed

- **The first module trial** read 2,309 words of the reference only for the characters of `fill`, and found that a wrong outer length around a right inner one passes every tool. The guide has both since #997, with a test.
- **The second module trial** found that a run and the commands of the decoder pass a body longer than its length, which `fps module test` finds, and that filler under the type SDP is marked as malformed (#1001).
- **The install trial** found nine faults in what `up`, `demo`, `setup`, and `uninstall` say (#998), corrected in #999.

## Limits

- The authors were agents, not people. One model of one vendor wrote all of them.
- The computer of the install trial was a container with its own systemd, on Ubuntu 24.04. Its restart is a restart of the system in the container, not of hardware. The first attempt had no network card, which the log says.
- Nobody saw the web page or the report in a browser during the install trial.
- Neither module met a real client or server of its protocol. Both authors wrote the messages from what they knew of the specification.
- The log of the first module trial was written mostly at its end, as it says.
- In the RTSP module, `Session` headers stand without a `SETUP`, and the client does not compare the CSeq of the last reply. Neither module is part of the product.

## Files

| Path | Content |
|---|---|
| `postgresql/` | Log, module `pgwire`, test with every size, decoder output |
| `rtsp/` | Log, module `rtsp`, test with every size, decoder output |
| `install/` | Log of the network engineer and of the administrator |
