## [2026-11-29] ingest | bug 764 persist timer in the own stack

Issue #764, found by bug 762. The own stack armed no timer for a sender with a closed window and nothing in flight, so one lost window update deadlocked the session. The stack now probes with the Linux form (ACK at `snd_una - 1`, no data) on a persist timer that backs off from the retransmission timeout to its maximum and stops when the window opens; the receiver answers such a probe. The Transport page states the rules. Unit tests drop the window update for ESTABLISHED, a FIN behind data, and CLOSE-WAIT, and show the backoff, the silent peer, and that a probe leaves the timeout alone.

### Shared page notes

- **Testing page:** none.
- **Module-Development:** no entry.
