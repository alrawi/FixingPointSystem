## [2026-12-30] ingest | CTL-headline the HTML report begins with a plain sentence

- A reader who does not know the metrics had to find the result in a badge and a table. The page now begins with a sentence such as "The test passed: all 2 rules were met. 1048 sessions succeeded, and none failed."
- `Report.Headline` words it, from the state, the results of the criteria, and the session counts. It says when a test has no rules, when a rule could not be checked, and when a run failed although no rule was broken.
- Updated [Controller](../Controller.md). No contract change.

### Shared page notes

- None.
