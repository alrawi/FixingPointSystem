// SPDX-License-Identifier: GPL-3.0-only
//! The start line of a binary that links jemalloc and does not allocate with
//! it (#927). This test binary has no `#[global_allocator]`, so it is such a
//! binary.

#[path = "../src/allocator.rs"]
mod allocator;

#[test]
fn a_binary_that_jemalloc_does_not_serve_says_system() {
    assert_eq!(allocator::start_line(), "fps-agent: allocator system");
}
