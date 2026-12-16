## [2026-12-16] ingest | Bug #750 and #810: plan check refuses cut and non-string text items

`yaml.safe_load` ends an unquoted (plain) scalar at ` #`, so the rest of the line became a comment and the rendered wiki pages and issue bodies carried cut text, and it reads an unquoted list item with `: ` as a mapping. The coordinator requoted 15 such list items on 2026-12-13; three `owner_action` lines remained, MOD-27, MOD-28 and MOD-29, which rendered as `The owner implements this package by hand (issue`. They are now `>-` blocks and Phase 2 is regenerated. `tools/plan/plan.py check` (and so `render` and `lint`, which run it first) now fails when `title`, `summary` or `owner_action` is not a string or any `deliverables` or `acceptance` item is not a string (`check`), and when one of those scalars is plain and followed on its line by a comment, or is not a scalar at all (`check_source`, which walks the node tree from `yaml.compose` to see styles and source positions). Quoted and block scalars are never flagged. Tests: `test_mapping_item_fails`, `test_non_string_owner_action_fails`, `test_check_source_finds_cut_and_mapping_items` and `test_catalog_source_has_no_cut_or_mapping_items` in `tools/plan/test_plan.py`; all four failed before the change.

### Shared page notes

- **Work packages Phase 2:** regenerated; the MOD-27, MOD-28 and MOD-29 owner actions are whole again.
- **Testing page:** no entry; the tests are in the existing file.
