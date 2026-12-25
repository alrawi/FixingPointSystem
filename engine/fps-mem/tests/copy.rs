// SPDX-License-Identifier: GPL-3.0-only
//! The routine against a byte by byte model: every length up to 600 at every
//! alignment, overlaps in both directions, and guard bytes around the target.
#![cfg(target_arch = "x86_64")]

use std::ffi::c_void;

use fps_mem as _;
use proptest::prelude::*;

extern "C" {
    fn fps_memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
}

fn pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 131 + (i >> 8) * 7 + 1) as u8).collect()
}

/// Moves `n` bytes inside one buffer and compares all of it with the model.
fn check(buf_len: usize, src: usize, dst: usize, n: usize) {
    let mut got = pattern(buf_len);
    let mut want = got.clone();
    let copied: Vec<u8> = want[src..src + n].to_vec();
    for (i, b) in copied.iter().enumerate() {
        want[dst + i] = *b;
    }
    assert!(src + n <= buf_len && dst + n <= buf_len);
    let p = got.as_mut_ptr();
    // SAFETY: both ranges lie inside `got`, checked above.
    let r = unsafe { fps_memmove(p.add(dst), p.add(src), n) };
    // SAFETY: `dst` lies inside `got`.
    assert_eq!(r, unsafe { p.add(dst) }, "return value");
    assert!(got == want, "src {src} dst {dst} n {n}");
}

#[test]
fn every_length_and_alignment_without_overlap() {
    for n in 0..=600 {
        for a in 0..16 {
            check(2 * 700, a, 700 + (a * 7 + n) % 16, n);
            check(2 * 700, 700 + a, (a * 5 + n) % 16, n);
        }
    }
}

#[test]
fn every_overlap_of_short_and_long_moves() {
    for n in [
        1, 3, 7, 15, 16, 17, 31, 33, 63, 64, 65, 127, 128, 129, 130, 143, 144, 191, 192, 193, 255,
        257, 320, 511, 1460, 2047, 2048, 2049, 4096, 5001,
    ] {
        for shift in 0..=(n + 2).min(300) {
            for base in 0..3 {
                check(base + n + 310, base, base + shift, n);
                check(base + n + 310, base + shift, base, n);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]
    #[test]
    fn any_move(n in 0usize..20_000, src in 0usize..5_000, dst in 0usize..5_000) {
        check(25_000, src, dst, n);
    }
}

#[test]
fn the_musl_build_uses_the_routine_as_memcpy() {
    extern "C" {
        fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
        fn memmove(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    }
    let same = memcpy as *const () == fps_memmove as *const ()
        && memmove as *const () == fps_memmove as *const ();
    assert_eq!(same, fps_mem::REPLACES_LIBC);
}
