// SPDX-License-Identifier: GPL-3.0-only
//! A number that a `set` binds costs no allocation (ENG-32).
//!
//! This file has its own test binary with a counting global allocator. The
//! counter is per thread, so the test harness does not disturb it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use fps_flow::Value;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

fn count() {
    // The cell has no destructor, so the access works at any time.
    ALLOCATIONS.with(|c| c.set(c.get() + 1));
}

// SAFETY: every method forwards to `System` with the arguments it received
// and only adds to a counter, so the layout contract of `GlobalAlloc` holds
// exactly as it does for `System`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller upholds the contract of `alloc` for `layout`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from this allocator with `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        // SAFETY: `ptr` came from this allocator with `layout`, and the
        // caller guarantees `new_size` is valid for `layout.align()`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn allocations(bytes: &[u8]) -> (Value, usize) {
    let before = ALLOCATIONS.with(Cell::get);
    let value = Value::from_rendered(bytes);
    (value, ALLOCATIONS.with(Cell::get) - before)
}

#[test]
fn a_canonical_number_or_boolean_allocates_nothing() {
    for text in [
        "0",
        "3",
        "-7",
        "65535",
        "9223372036854775807",
        "-9223372036854775808",
        "0.4",
        "100000000000000000000",
        "inf",
        "NaN",
        "true",
        "false",
    ] {
        let (value, n) = allocations(text.as_bytes());
        assert!(!matches!(value, Value::Str(_) | Value::Bytes(_)), "{text}");
        assert_eq!(n, 0, "{text}");
    }
}

#[test]
fn the_check_of_text_adds_no_allocation_to_its_copy() {
    // Text that spells a number is stored as text: one copy, and nothing for
    // the check that found it not canonical.
    for text in ["03", ".4", "2.", "+5", "1e3", "-0", "nan", "word"] {
        let (value, n) = allocations(text.as_bytes());
        assert_eq!(value, Value::Str(text.into()), "{text}");
        assert_eq!(n, 1, "{text}");
    }
    let (_, n) = allocations(b"");
    assert_eq!(n, 0, "the empty string");
}
