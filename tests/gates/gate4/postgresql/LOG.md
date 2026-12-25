# Usability trial log: PostgreSQL 3.0 module for FixingPointSystem 0.0.0-dryrun.d83049c
Date 2026-12-25 (07:16-07:20 EST). Tags: BLOCKER / SLOW / MINOR.
Honesty note: only the header was written when work began. The entries below were written at the end
of the session from the commands and outputs, not one by one while working.

## Reading (wc -w)
| # | document / help | words | running total |
|---|---|---|---|
| 1 | README.txt | 163 | 163 |
| 2 | fps --help | 402 | 565 |
| 3 | fps module guide | 1463 | 2028 |
| 4 | fps module --help | 102 | 2130 |
| 5 | fps up -h | 111 | 2241 |
| 6 | pgwire/AGENTS.md (skeleton) | 72 | 2313 |
| 7 | skeleton manifest.yaml | 523 | 2836 |
| 8 | skeleton length_prefix.yaml | 365 | 3201 |
| 9 | skeleton request_response.yaml | 248 | 3449 |
| 10 | modules/ftp/README.md, matching lines | 83 | 3532 |
| 11 | modules/smb2/README.md, matching lines | 293 | 3825 |
| 12 | wiki Module-Development: opening 600 characters | 94 | 3919 |
| 13 | wiki: headings | 179 | 4098 |
| 14 | wiki: rule table, Actions, Templates, Lengths and text | 2309 | 6407 (first passing test of my module) |
| 15 | pgwire-test.yaml | 145 | 6552 (end) |
The PostgreSQL message formats came from my own knowledge of the specification; no page was fetched for them.

## Product commands
Total 31 (./fps down included). Up to the first passing test of my module: 14 (the skeleton passed at 12).
List: cmds.txt. Wrapper ./f adds the non-root uid and a private HOME. ./fps inside $(...) is counted.

## Problems, in order of cost
1. SLOW (the most serious). An outer length that no expect reads by passes check, test and a run, and
   tshark's "_ws.malformed || _ws.expert.severity == error" prints nothing for it.
   Wanted: proof that the DataRow message length is right. Done: copy bad_row with length+1
   (smb2.add(vars.size, 11)). check: 0 errors 0 warnings. test: passed, 19142 sessions. run: passed,
   225/225. tshark filter: 0 lines. Caught only by comparing decoded fields (check.py on tshark pdml:
   428 mismatches; tshark shows the following CommandComplete as type "Unknown").
   The guide's length lists would show the column length as right; only pgsql.length shows it.
   PostgreSQL nests a column length in a message length, and a side can read by only one of them.
   I found no assert action in the wiki's Actions table.
   What would save it: an action such as "assert: {equal: [a, b]}", or an expect that fails unless the
   next bytes are exactly a rendered template; and a guide sentence: "An empty malformed filter does
   not prove lengths; compare every length field, outer and inner."
2. SLOW. Wanted: the exact characters of fill(n), to put it in an SQL literal. The guide says "spaces,
   quotes, and LF, but no CR". The full set is only in the wiki (no $, so $$...$$ is safe).
   Cost: reading 2309 words of the wiki. Fix: give the set in the guide.
3. MINOR. ./fps up as root: "fps up does not run as root: run it as your own user, without sudo. For a
   permanent install as root use: fps setup". The message is clear and the README says "without root".
   setup would have changed the machine, so I ran under setpriv uid 65500 with HOME in this folder.
4. MINOR. A login handshake shared by two scenarios must be written twice (I generated both files with
   a script). An include or a common prologue would help.
5. MINOR. Binary lengths need smb2 and ftp in "requires" (arithmetic, text length, 4-byte number),
   which reads oddly in a PostgreSQL module and adds "runs the native functions of this agent" notes to
   check, test and install.
6. MINOR. A test failure names "client, action 23: loop: action 5", no file line. Counting actions is
   needed to find the place. The rest of that message (bytes waited for, bytes that came) was good.

## Wrong statements in the documents
None found. The guide's section 3 is right that a length that is read by is tested. Section 5's "The
first command must print nothing" is necessary but not sufficient (problem 1).

## Results
- check: 0 errors, 0 warnings. test: passed, 14 parameter sets, 19142 sessions (2 expected-bytes warnings,
  then fixed with --write-expected-bytes, which re-ran and passed).
- installed pgwire 0.1.0; run_d55a8db2dbb218d8497c7a23: 64/64. sizes run run_a5c010e1f9207daeec5fecbb: 225/225.
- check.py cap/run.pcap 9001: 225 streams, 2464 messages, 9587 values, 0 mismatches. Malformed filter: 0 lines.
- bad_row: see problem 1 (decoder-output-bad.txt). bad_col (column length+1): check passed, module test FAILED
  (test-bad_col.txt), 1579 of 1579 sessions expect_timeout.
