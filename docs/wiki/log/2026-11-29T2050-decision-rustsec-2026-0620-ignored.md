## [2026-11-29] decision | RUSTSEC-2026-0620 (curve25519-dalek AVX-512) is ignored in cargo-deny

- **Advisory and status:** a new advisory, RUSTSEC-2026-0620, made the `licenses` job (cargo-deny advisories) fail on every pull request from 2026-11-29.
- **Where the crate comes from:** curve25519-dalek 4.1.3 comes in through `ssh-key` (ed25519-dalek 2.2.0) and x25519-dalek 2.0.1 in fps-module-ssh. Both require `^4`, and no 4.x release is fixed.
- **Why we are not affected:** the advisory affects only the AVX-512 backend. In 4.0.0 to 4.1.3 that backend is selected only when the crate is built with a nightly compiler. Every workflow builds with `dtolnay/rust-toolchain@stable`, and the guest builds use stable.
- **What changes:** `deny.toml` ignores this one ID, with its reason. The entry comes out when ed25519-dalek and x25519-dalek allow a fixed curve25519-dalek.
- **Who decided:** Jev flagged the change as a weakened check (test_weakened, 0.85), so it went to the vetting agent under D13. Its verdict is recorded below.
