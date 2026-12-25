// SPDX-License-Identifier: GPL-3.0-only
//! What the failure detail of ENG-33 costs, as counted heap allocations of
//! whole sessions: nothing without a budget or with a used up budget.
//!
//! This file has its own test binary with a counting global allocator and
//! one test, so nothing else allocates while it counts.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{compile, OneShot};
use fps_flow::function::NoFunctions;
use fps_flow::template::Filler;
use fps_flow::Scenario;
use fps_interp::{session_rng, DetailBudget, Limits, Session, SessionCtx, Side};
use fps_io::memory::duplex;

/// Allocations and reallocations of the whole process.
static CALLS: AtomicUsize = AtomicUsize::new(0);

struct Counting;

// SAFETY: every method forwards to `System` with the arguments it received
// and only adds to a counter, so the layout contract of `GlobalAlloc` holds
// exactly as it does for `System`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller upholds the contract of `alloc` for `layout`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from this allocator with `layout`.
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        CALLS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: `ptr` came from this allocator with `layout`, and the
        // caller guarantees `new_size` is valid for `layout.align()`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Runs both sides once and returns the allocations of the sessions.
async fn allocations(s: &Scenario, filler: &Filler, budget: Option<&DetailBudget>) -> usize {
    let flow = &s.flows[0];
    let (a, b) = duplex(4096);
    let (mut a, mut b) = (OneShot::new(a), OneShot::new(b));
    let (mut f, mut g) = (NoFunctions, NoFunctions);
    let before = CALLS.load(Ordering::Relaxed);
    let side = |side, functions| {
        let mut session = Session::new(SessionCtx {
            vars: &s.vars,
            filler,
            flow: &flow.id,
            side,
            session_id: 1,
            rng: session_rng(1, 1, side),
            functions,
            limits: Limits::default(),
        });
        if let Some(budget) = budget {
            session.set_detail_budget(budget);
        }
        session
    };
    let mut client = side(Side::Client, &mut f);
    let mut server = side(Side::Server, &mut g);
    let results = tokio::join!(
        client.run_program(&mut a, &flow.client, std::future::pending()),
        server.run_program(
            &mut b,
            flow.server.as_ref().expect("a server"),
            std::future::pending()
        ),
    );
    drop((client.take_detail(), server.take_detail()));
    drop(results);
    CALLS.load(Ordering::Relaxed) - before
}

#[tokio::test(start_paused = true)]
async fn a_detail_costs_allocations_only_while_the_budget_lasts() {
    let filler = Filler::new(1);
    let flow = |client: &str, server: &str| {
        compile(&format!(
            "scenario: t\nflows:\n  - id: f\n    module: m\n    client: [ {{ connect: {{ port: 80 }} }}, {client} ]\n    server: [ {{ accept: {{ port: 80 }} }}, {server} ]\n"
        ))
    };
    let passes = flow(
        r#"{ send: "a" }, { expect: { bytes: 100 } }"#,
        r#"{ expect: { pattern: "a" } }, { send: "{{ fill(100) }}" }"#,
    );
    let fails = flow(
        r#"{ expect: { bytes: 100, timeout_ms: 100 } }"#,
        r#"{ send: "abc" }, { delay: { ms: 60000 } }"#,
    );
    let used_up = DetailBudget::new(0);
    for (name, s) in [("passes", &passes), ("fails", &fails)] {
        // The first run grows what the runtime keeps.
        allocations(s, &filler, None).await;
        let none = allocations(s, &filler, None).await;
        let spent = allocations(s, &filler, Some(&used_up)).await;
        let live = allocations(s, &filler, Some(&DetailBudget::new(100))).await;
        println!("{name}: {none} without a budget, {spent} used up, {live} with a budget");
        assert_eq!(none, spent, "{name}");
        if name == "passes" {
            // The head of the one `expect bytes`.
            assert_eq!(live, none + 1);
        } else {
            assert!(live > none);
        }
    }
}
