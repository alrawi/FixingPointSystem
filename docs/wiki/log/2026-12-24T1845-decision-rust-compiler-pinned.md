## [2026-12-24] decision | The Rust compiler is pinned to 1.100.1, the one of the run of record of Gate 3

- Rust 1.101.0 came out on 2026-12-24. Every workflow installed `stable`, so a tag of v1 would have been built with a compiler that no run measured, and CI failed on an unchanged line (#931).
- `rust-toolchain.toml` names 1.100.1. rustup reads it for every `cargo` call in the checkout. `release.yml` and `shipped-agent` read the compiler from the binary and refuse another one.
- A new version is a change in the repository from now on. When it touches the shipped agent, the agent is measured again.

## Shared page notes

none
