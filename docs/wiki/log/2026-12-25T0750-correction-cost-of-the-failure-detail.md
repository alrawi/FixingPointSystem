## [2026-12-25] correction | The failure detail has a small cost for sessions that pass

The section "Failure detail (ENG-33)" of [Engine](../Engine.md) said that the change costs no instruction. The binary that was measured had linked the library of the version before, because both builds shared one `CARGO_TARGET_DIR`. Measured again with separate folders, a passing session costs 1.3% more instructions in the interpreter, 226 for both sides. At 100,000 new sessions a second that is about 23 million instructions a second for the whole agent, which is less than 1% of one core. The release figures of 1.1 are measured with this change in.

To compare two versions, give each its own `CARGO_TARGET_DIR`: Cargo can take the library of one checkout as fresh for the other.
