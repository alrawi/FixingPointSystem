# QA log: RTSP module trial

## Entries
- READ README.txt (163 words), why: task says start there. Running total: 163. It points to `./fps module guide`.
- READ `./fps module guide` (saved guide.txt, 1499 words), why: README says it is how to write a module. Running total: 1662.
- READ `./fps --help` (help.txt, 405 words), why: find commands, port flags. Running total: 2067.
- Product commands so far: 2 (`module guide`, `--help`).
- Note: my `ps aux | grep fps` printed other users' process command lines (a cargo build of the project). I opened none of their folders or files.
- Run as unused uid 47318, HOME in my folder (./as.sh), because the guide says "as a user that is not root".
- `./fps up` and `module new rtsp` worked first time as uid 47318. Template check/test passed.
- READ rtsp/manifest.yaml (523), rtsp/AGENTS.md (72), scenarios/length_prefix.yaml (365), request_response.yaml (248) = 1208 words, why: the template to change. Running total: 3275.
- READ `module test -h` (about 25 words). Running total: 3300.
- READ modules/pop3/scenarios/retrieve_all.yaml and part of sip_rtp/scenarios/busy.yaml (to find a conditional/assert; found `branch` is by probability only). (words counted below) 
- MINOR: template scenario comments point to `docs/wiki/Module-Development.md`, a path that is not in the download (the manifest and guide give the URL). Fix: print the URL.
- MINOR: guide section 2 says "Delete acme_kv-test.yaml too", but `module new` wrote no such file (ls after `new`: only AGENTS.md, manifest.yaml, scenarios/). Reader looks for a missing file. Fix: "if `install` already wrote acme_kv-test.yaml, delete it".
- READ for totals: retrieve_all.yaml 582 words, busy.yaml head 83 words. Running total: 3965.
- Wrote rtsp (2 scenarios, requires ftp not yet used). `check` and `test --write-expected-bytes` PASSED first time (describe 999 B, announce 641 B).
- >>> FIRST PASSING TEST OF MY OWN MODULE. Words read: 3965. Product commands: 10 (module guide, --help, up, status, module new, check, test [template], test -h, check, test).
- MINOR: the two `warning[expected-bytes]` lines after `--write-expected-bytes` read like faults although the flag fixed them. Fix: print them as notes.
- Mutation trial with `module test` (copies in mut/): ANNOUNCE body 1 byte longer than declared -> caught, error[unread-bytes] (very good message). DESCRIBE body 1 byte longer -> PASSED, 0 warnings (client skipped the extra byte with the pattern of the TEARDOWN reply).
- MINOR: tried `fill(n) | truncate(0)` to make a mutant; no filter syntax. My own guess. Error was clear.
- SLOW: guide section 3 says "Read what follows the body with `bytes`, not with `pattern`", but `bytes` compares nothing, so I lose the check of the status line and CSeq of the reply after a body. The guide does not say this or how to get both. What works: `expect: {bytes: <exact length of the next reply>}` so that extra bytes stay unread and `test` reports unread-bytes. Fix: say exactly that in the guide, or give `expect` an anchored form (`equals:`/`starts_with:`).
- Mutants where a length declares more bytes than sent: both FAIL in `module test` with a clear expect_timeout report ("Both sides wait ..."). Very good messages.
- Fix for DESCRIBE verified: with `expect: {bytes: 28}` the 1-byte-longer mutant is now error[unread-bytes].
- `module install` (wrote rtsp-test.yaml) and `run start ... --watch`: passed, 64 sessions, 0 failed, run_2507d0f1e85f764cfa9d4f6c. Product commands so far: 24 counted below at the end.
- MINOR: rtsp-test.yaml uses ports 20554/20555 instead of the module's default 554, with no comment why.
- First captured run (run.pcap, sizes.yaml, ports 29101-29114 to avoid clashing with others on the guide's 9001-9007): 115 sessions passed. BUT tshark marked packets: "Invalid SDP line (no '=' delimiter)", group Malformed, 1187 times, and `_ws.malformed` matched. Cause: my filler body under Content-Type application/sdp. `fps` check/test cannot see this.
- SLOW: guide section 4 says "Use fill(n) for bodies only" but does not warn that a body with a typed Content-Type is dissected, and filler then shows as malformed (the task's proof would fail). Fix: one sentence: "if the decoder reads the body by its Content-Type, name a type it does not parse, e.g. text/plain, or write a valid body".
- Fix chosen: Content-Type text/plain, bump version with `install --bump`.
- Slip of mine (not the product): a stray `cp rtsp-test.yaml /tmp/x` hit an existing directory /tmp/x (outside my folder). The file was new there (birth time = my command); I removed exactly that file. Nothing else changed.
- `install --bump` -> 0.1.1, good message. Second capture with text/plain: 115 sessions, 0 failed, 0 packets dropped.
- Proof on run.pcap: 0 malformed/error marks; verify.py 115 sessions, 462 messages, 0 mismatches.
- MINOR: tshark has no rtsp field for CSeq (guide's recipe only counts one length field with -T fields); I had to parse `-T pdml`. Not a product fault.
- MINOR: `module install` accepted rtsp_bad although `module test` fails it (install runs only `check`). The guide's order implies test first; a warning from install would help.
- MUTANT (rtsp_bad: DESCRIBE body 1 byte longer than Content-Length): `module test` FAILS (error[unread-bytes]). `module install` accepts it. A real run PASSES: 115/115 succeeded, verdict passed (run_0324c42c88cf2244e95a0401). Guide section 5's tshark commands show nothing wrong (0 marks, every Content-Length value right). verify.py (tshark's decode, body and byte totals vs expected) catches it: 116 mismatches.
- BLOCKER for anyone who trusts the guide's proof: section 5 counts only the header VALUES, never the body that follows, so a body longer than its header passes all three commands. The guide says "List every length field, because the first command misses wrong lengths" but listing fields does not help here. Fix: add a command that compares the bytes TCP carried with what the decoder accounts for (or the body size with the header), and say that a run verdict does not report unread bytes (only `module test` does) - or make runs count them.
- READ rtsp-test.yaml (145 words), why: basis of sizes.yaml. No web pages, no wiki, no module README, no source. RFC 2326 taken from memory (allowed by the task; NOT re-checked against the text).
- `module pack` (rtsp-0.1.1.tar.gz), `down`, `status`. MINOR/unsure: `ps` right after `down` still listed fps-controller and fps-agent; 5 s later both were gone.

## What the documents said that was wrong or misleading
1. Guide sec. 5: its three tshark commands are offered as the proof; they pass a body longer than its Content-Length (verified with rtsp_bad).
2. Guide sec. 2: "Delete acme_kv-test.yaml too" - `module new` writes none.
3. Template scenario comment: path docs/wiki/Module-Development.md is not in the download.

## Totals
- Words read up to first passing test of my module: 3965. To the end: 4110 (documents and help only; program diagnostics not counted).
- Product commands (./fps): 10 up to first passing test; 40 in total (10 first pass; 10 mutant/fix checks; 6 check/test/install/upload/run/list; 2 capture 1; 3 version bump; 2 capture 2; 2 mutant test/install; 2 mutant capture; pack, down, status).
