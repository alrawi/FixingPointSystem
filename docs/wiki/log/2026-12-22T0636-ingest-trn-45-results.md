## [2026-12-22] ingest | TRN-45: raw files and tables of the session of 2026-12-22 (returned, the default stays)

`engine/fps-datapath/results/trn45/guest-2026-12-22/` holds the README with every clause of the rule and the raw files of parts (i) to (v) of the raw files deliverable of TRN-46, with the jsonl histograms of the 42 round runs. `results/trn45/extract.py` writes `seconds.tsv.gz` and `lines.txt.gz` from the unpacked archive and recomputes the percentiles of clauses (1) to (3) from the committed files. B returned on clause (1) alone, no default changed and PR #859 is not merged. The verdict is the decision entry of 2026-12-22T0618.

The steal ticks of a window depend on how `steal.tsv`, which has uptime, is placed against the snapshots, which have wall clock time; the head of `extract.py` states the mapping used here. With it the three windows of A at 5,000 have 38, 29 and 26 steal ticks, where the decision entry has 38, 36 and 31; B has 57, 58 and 50 in both. Bursts of steal lie at the end of the windows of rounds 2 and 3 of A, so a shift of about a second changes their counts. No clause depends on it.

### Shared page notes

- None. No wiki page changes, as no default changed.
- Module-Development "Watch out for": none.
