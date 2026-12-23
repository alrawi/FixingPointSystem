## [2026-12-23] ingest | Bug #927, first part: CI checks that the agent sets jemalloc as its allocator

The start line of the agent reads its figures from jemalloc and prints them also when the agent allocates with the C library. A build for #921 without the attribute `#[global_allocator]` showed it. The workflow `shipped-agent` now checks the attribute in the source too. The line itself is repaired after the tag of v1, because that changes the shipped binary. The record of Gate 3 stands: its commit has the attribute, and the static build without jemalloc fails at the rates of the record.

## Shared page notes

none
