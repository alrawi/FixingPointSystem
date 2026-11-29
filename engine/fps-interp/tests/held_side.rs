// SPDX-License-Identifier: GPL-3.0-only
//! The heap that one held session side owns (bug 759).
//!
//! A side that waits in `expect bytes` or in the drain of `close: fin` must
//! not keep a bulk-sized scratch buffer: the memory guard of the agent
//! divides its budget by the cost of a held side, and bug 754 measured 64 of
//! the 72 to 75 KiB of a held side in the zero-filled 64 KiB scratch. The
//! bulk path keeps its 64 KiB reads (Spike S1), which the last test checks.
//!
//! This file has its own test binary with a counting global allocator, so
//! every test in it runs one at a time (`serial`) and reads live heap bytes.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::future::{poll_fn, Future};
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::task::Poll;
use std::time::Duration;

use common::{compile, OneShot};
use fps_flow::function::NoFunctions;
use fps_flow::template::Filler;
use fps_interp::{session_rng, Limits, Session, SessionCtx, Side};
use fps_io::memory::duplex;
use tokio::io::AsyncWriteExt;

/// Live heap bytes of the whole process.
static LIVE: AtomicUsize = AtomicUsize::new(0);

struct Counting;

// SAFETY: every method forwards to `System` with the arguments it received
// and only adds to or subtracts from a counter, so the layout contract of
// `GlobalAlloc` holds exactly as it does for `System`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds the contract of `alloc` for `layout`.
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `alloc` or `realloc` of this allocator with `layout`.
        unsafe { System.dealloc(ptr, layout) };
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds the contract of `alloc_zeroed` for `layout`.
        let p = unsafe { System.alloc_zeroed(layout) };
        if !p.is_null() {
            LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        }
        p
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: `ptr` came from this allocator with `layout`, and the
        // caller guarantees `new_size` is valid for `layout.align()`.
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if !p.is_null() {
            LIVE.fetch_add(new_size, Ordering::Relaxed);
            LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        }
        p
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Tests share the counter, so they take turns.
static SERIAL: Mutex<()> = Mutex::new(());

/// What one side may hold while it waits, besides its two 16 KiB I/O
/// buffers (`READ_CHUNK`): a scratch of a few KiB and the state of the run.
/// With the 64 KiB scratch a held side owns more than 96 KiB.
const HELD_SIDE_LIMIT: usize = 32 * 1024 + 8 * 1024;

const HELD_EXPECT: &str = r#"
scenario: held
flows:
  - id: h
    module: m
    client:
      - connect: { host: "10.0.0.1", port: 80 }
      - expect: { bytes: 16, timeout_ms: 600000 }
    server:
      - accept: { port: 80 }
"#;

const HELD_DRAIN: &str = r#"
scenario: held
flows:
  - id: h
    module: m
    client:
      - connect: { host: "10.0.0.1", port: 80 }
      - close: fin
    server:
      - accept: { port: 80 }
"#;

const BULK_THEN_HELD: &str = r#"
scenario: held
flows:
  - id: h
    module: m
    client:
      - connect: { host: "10.0.0.1", port: 80 }
      - expect: { bytes: 1048576, timeout_ms: 600000 }
      - expect: { bytes: 16, timeout_ms: 600000 }
    server:
      - accept: { port: 80 }
"#;

/// Runs the client of `text` against a peer that sends `preload` bytes and
/// then stays silent, polls it until it waits, and returns the live heap
/// bytes that building and running the side added, as the peer writes them.
async fn held_cost(text: &str, preload: usize) -> usize {
    let scenario = compile(text);
    let flow = &scenario.flows[0];
    let filler = Filler::new(1);
    let mut functions = NoFunctions;
    let (a, mut b) = duplex(2 * 1024 * 1024);
    if preload > 0 {
        b.write_all(&vec![7_u8; preload]).await.unwrap();
    }
    let mut opener = OneShot::new(a);
    let before = LIVE.load(Ordering::Relaxed);
    let mut session = Session::new(SessionCtx {
        vars: &scenario.vars,
        filler: &filler,
        flow: &flow.id,
        side: Side::Client,
        session_id: 1,
        rng: session_rng(1, 1, Side::Client),
        functions: &mut functions,
        limits: Limits {
            drain_timeout: Duration::from_secs(600),
            ..Limits::default()
        },
    });
    let mut run = pin!(session.run_program(&mut opener, &flow.client, std::future::pending()));
    // The side must wait and not finish: poll until the first pending.
    let finished = poll_fn(|cx| Poll::Ready(run.as_mut().poll(cx).is_ready())).await;
    assert!(!finished, "the side was meant to wait for the peer");
    // A second poll lets a side that read in the first poll settle.
    let finished = poll_fn(|cx| Poll::Ready(run.as_mut().poll(cx).is_ready())).await;
    assert!(!finished);
    let held = LIVE.load(Ordering::Relaxed).saturating_sub(before);
    drop(b);
    held
}

/// Runs `held_cost` on its own runtime while it holds the turn.
fn held_cost_serial(text: &str, preload: usize) -> usize {
    let _turn = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(held_cost(text, preload))
}

#[test]
fn a_held_expect_bytes_of_16_keeps_no_bulk_scratch() {
    let held = held_cost_serial(HELD_EXPECT, 0);
    assert!(
        held <= HELD_SIDE_LIMIT,
        "a side that waits for 16 bytes holds {held} bytes of heap, above {HELD_SIDE_LIMIT}"
    );
}

#[test]
fn a_held_drain_of_close_fin_keeps_no_bulk_scratch() {
    let held = held_cost_serial(HELD_DRAIN, 0);
    assert!(
        held <= HELD_SIDE_LIMIT,
        "a side that drains after close: fin holds {held} bytes of heap, above {HELD_SIDE_LIMIT}"
    );
}

#[test]
fn a_bulk_body_still_reads_in_64_kib_pieces() {
    // After a 1 MiB body the side holds the widened scratch, so the test
    // proves that the growth happens, which keeps the bulk rate of Spike S1.
    let held = held_cost_serial(BULK_THEN_HELD, 1024 * 1024);
    assert!(
        held >= HELD_SIDE_LIMIT + 16 * 1024,
        "a side that read 1 MiB holds only {held} bytes, so the scratch did not widen"
    );
}
