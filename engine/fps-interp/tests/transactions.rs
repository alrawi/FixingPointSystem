// SPDX-License-Identifier: GPL-3.0-only
//! Transactions and their response time (BUG-1036).
//!
//! The clock of a transaction starts at the first `send` while none is open,
//! and its value ends at the last successful `expect`. The pauses of the side
//! only decide when a transaction is recorded. Every test runs on a paused
//! Tokio clock, so the values are exact.

mod common;

use std::cell::RefCell;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use common::{compile, OneShot};
use fps_flow::function::NoFunctions;
use fps_flow::template::Filler;
use fps_interp::{
    session_rng, Failure, Limits, Reason, Session, SessionCtx, Side, TransactionSink,
};
use fps_io::memory::{datagram_pair, duplex, MemoryIo};
use fps_io::{DatagramIo, SessionIo};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// Collects what the client side reports, in microseconds.
#[derive(Default)]
struct Seen(RefCell<Vec<Option<u64>>>);

impl TransactionSink for Seen {
    fn transaction(&self, response_us: Option<u64>) {
        self.0.borrow_mut().push(response_us);
    }
}

/// A transport whose writes fail after the first `good` ones.
struct FailingWrites {
    inner: MemoryIo,
    good: usize,
}

impl AsyncRead for FailingWrites {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for FailingWrites {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this.good == 0 {
            return Poll::Ready(Err(io::ErrorKind::ConnectionReset.into()));
        }
        this.good -= 1;
        Pin::new(&mut this.inner).poll_write(cx, data)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

impl SessionIo for FailingWrites {
    fn abort(&mut self) {
        self.inner.abort();
    }
}

struct Run {
    client: Result<(), Failure>,
    seen: Vec<Option<u64>>,
    server_seen: Vec<Option<u64>>,
}

/// The settings of one run of the first flow of a scenario.
struct Setup {
    capacity: usize,
    /// Writes of the client that succeed.
    good_writes: usize,
    stop_after: Option<Duration>,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            capacity: 8192,
            good_writes: usize::MAX,
            stop_after: None,
        }
    }
}

async fn run(client: &str, server: &str, setup: Setup) -> Run {
    let text = format!(
        "scenario: t\nflows:\n  - id: f\n    module: m\n    client:\n      - connect: {{ port: 1 }}\n{}    server:\n      - accept: {{ port: 1 }}\n{}",
        actions(client),
        actions(server)
    );
    let s = compile(&text);
    let flow = &s.flows[0];
    let filler = Filler::new(1);
    let (a, b) = duplex(setup.capacity);
    let (mut client_functions, mut server_functions) = (NoFunctions, NoFunctions);
    let (seen, server_seen) = (Seen::default(), Seen::default());
    let ctx = |side, functions| SessionCtx {
        vars: &s.vars,
        filler: &filler,
        flow: &flow.id,
        side,
        session_id: 1,
        rng: session_rng(1, 1, side),
        functions,
        limits: Limits::default(),
    };
    let mut c = Session::new(ctx(Side::Client, &mut client_functions));
    c.set_transaction_sink(&seen);
    let mut sv = Session::new(ctx(Side::Server, &mut server_functions));
    // A server side counts nothing, even with a sink.
    sv.set_transaction_sink(&server_seen);
    let io = FailingWrites {
        inner: a,
        good: setup.good_writes,
    };
    let stop = async {
        match setup.stop_after {
            Some(d) => tokio::time::sleep(d).await,
            None => std::future::pending().await,
        }
    };
    let mut client_opener = OneShot::new(io);
    let mut server_opener = OneShot::new(b);
    let server_program = flow.server.as_ref().unwrap();
    let (client, _) = tokio::join!(
        c.run_program(&mut client_opener, &flow.client, stop),
        sv.run_program(&mut server_opener, server_program, std::future::pending()),
    );
    drop((c, sv));
    Run {
        client,
        seen: seen.0.into_inner(),
        server_seen: server_seen.0.into_inner(),
    }
}

/// Puts one action a line under a flow side.
fn actions(lines: &str) -> String {
    lines
        .split(';')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| format!("      - {l}\n"))
        .collect()
}

const SEND: &str = "send: \"ask\\r\\n\"";
const EXPECT: &str = "expect: { pattern: \"\\r\\n\", timeout_ms: 1000 }";
const REPLY: &str = "send: \"ok\\r\\n\"";

fn wait(ms: u64) -> String {
    format!("delay: {{ ms: {ms} }}")
}

/// Runs and returns the client values of a run that must succeed.
async fn values(client: &str, server: &str) -> Vec<Option<u64>> {
    let r = run(client, server, Setup::default()).await;
    r.client.unwrap();
    assert_eq!(r.server_seen, [], "a server side records nothing");
    r.seen
}

#[tokio::test(start_paused = true)]
async fn a_server_delay_is_the_response_time() {
    let server = format!("{EXPECT}; {}; {REPLY}", wait(200));
    let got = values(&format!("{SEND}; {EXPECT}; close: fin"), &server).await;
    assert_eq!(got, [Some(200_000)]);
}

#[tokio::test(start_paused = true)]
async fn a_greeting_counts_nowhere() {
    let server = format!("{}; {REPLY}; {EXPECT}; {}; {REPLY}", wait(70), wait(20));
    let got = values(&format!("{EXPECT}; {SEND}; {EXPECT}"), &server).await;
    assert_eq!(got, [Some(20_000)]);
}

#[tokio::test(start_paused = true)]
async fn an_answer_in_parts_ends_at_its_last_expect() {
    let server = format!("{EXPECT}; {}; {REPLY}; {}; {REPLY}", wait(30), wait(50));
    let got = values(&format!("{SEND}; {EXPECT}; {EXPECT}; close: fin"), &server).await;
    assert_eq!(got, [Some(80_000)]);
}

#[tokio::test(start_paused = true)]
async fn pipelined_requests_are_one_transaction() {
    let server = format!("{EXPECT}; {}; {REPLY}; {}; {REPLY}", wait(10), wait(10));
    let client = format!("send: \"a\\r\\nb\\r\\n\"; {EXPECT}; {EXPECT}");
    assert_eq!(values(&client, &server).await, [Some(20_000)]);
}

#[tokio::test(start_paused = true)]
async fn several_sends_start_at_the_first_one() {
    // The second send blocks on the full transport until the server reads.
    let server = format!(
        "{}; expect: {{ bytes: 20, timeout_ms: 1000 }}; {REPLY}",
        wait(100)
    );
    let client = format!("send: \"0123456789\"; send: \"0123456789\"; {EXPECT}");
    let setup = Setup {
        capacity: 8,
        ..Setup::default()
    };
    let r = run(&client, &server, setup).await;
    r.client.unwrap();
    assert_eq!(r.seen, [Some(100_000)]);
}

#[tokio::test(start_paused = true)]
async fn the_pauses_of_the_client_do_not_count() {
    let server = format!(
        "{EXPECT}; {EXPECT}; {}; {REPLY}; {EXPECT}; {}; {REPLY}",
        wait(5),
        wait(5)
    );
    // A pause before any expect drops the first send, a pause after the
    // answer and before the close adds nothing, and two transactions without
    // a pause stay two.
    let client = format!(
        "{SEND}; {}; {SEND}; {EXPECT}; {}; {SEND}; {EXPECT}; {}; close: fin",
        wait(500),
        wait(500),
        wait(500)
    );
    assert_eq!(values(&client, &server).await, [Some(5_000), Some(5_000)]);
}

#[tokio::test(start_paused = true)]
async fn a_delay_of_zero_is_no_boundary() {
    let server = format!("{EXPECT}; {}; {REPLY}; {}; {REPLY}", wait(5), wait(5));
    let client = format!("{SEND}; {EXPECT}; {}; {EXPECT}", wait(0));
    assert_eq!(values(&client, &server).await, [Some(10_000)]);
}

#[tokio::test(start_paused = true)]
async fn back_to_back_transactions_are_apart() {
    let server = format!(
        "{EXPECT}; {}; {REPLY}; {EXPECT}; {}; {REPLY}",
        wait(10),
        wait(30)
    );
    let client = format!("{SEND}; {EXPECT}; {SEND}; {EXPECT}");
    assert_eq!(values(&client, &server).await, [Some(10_000), Some(30_000)]);
}

#[tokio::test(start_paused = true)]
async fn a_send_that_nothing_answers_counts_nowhere() {
    let server = EXPECT.to_string();
    for end in ["close: fin", "close: rst", "delay: { ms: 1 }"] {
        let got = run(&format!("{SEND}; {end}"), &server, Setup::default()).await;
        assert_eq!(got.seen, [], "{end}");
    }
    assert_eq!(values(SEND, &server).await, []);
}

#[tokio::test(start_paused = true)]
async fn loops_branches_set_and_half_close_are_no_boundaries() {
    let server = format!("{EXPECT}; {}; {REPLY}; {}; {REPLY}", wait(10), wait(10));
    let client = format!(
        "{SEND}; set: {{ a: \"1\" }}; loop: {{ count: 1, do: [ {{ {EXPECT} }} ] }}; close: half; branch: [ {{ p: 1.0, do: [ {{ {EXPECT} }} ] }} ]"
    );
    assert_eq!(values(&client, &server).await, [Some(20_000)]);
}

#[tokio::test(start_paused = true)]
async fn close_ends_the_transaction_before_the_drain() {
    let server = format!("{EXPECT}; {}; {REPLY}; {}", wait(10), wait(300));
    for close in ["close: fin", "close: rst"] {
        let got = run(
            &format!("{SEND}; {EXPECT}; {close}"),
            &server,
            Setup::default(),
        )
        .await;
        assert_eq!(got.seen, [Some(10_000)], "{close}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_push_after_a_pause_counts_nowhere() {
    let server = format!("{EXPECT}; {}; {REPLY}; {}; {REPLY}", wait(10), wait(300));
    let client = format!("{SEND}; {EXPECT}; {}; {EXPECT}; close: fin", wait(1));
    assert_eq!(values(&client, &server).await, [Some(10_000)]);
}

#[tokio::test(start_paused = true)]
async fn a_timeout_is_attempted_and_has_no_value() {
    let server = format!("{EXPECT}; {}; {REPLY}", wait(2_000));
    let r = run(&format!("{SEND}; {EXPECT}"), &server, Setup::default()).await;
    assert_eq!(r.client.unwrap_err().reason, Reason::ExpectTimeout);
    assert_eq!(r.seen, [None]);
}

#[tokio::test(start_paused = true)]
async fn a_failure_between_two_expects_of_an_answer_fails_it() {
    let server = format!("{EXPECT}; {REPLY}; {}; {REPLY}", wait(2_000));
    let r = run(
        &format!("{SEND}; {EXPECT}; {EXPECT}"),
        &server,
        Setup::default(),
    )
    .await;
    r.client.unwrap_err();
    assert_eq!(r.seen, [None]);
}

/// CON-44. The answer arrived, and it is not the one that the client wants.
#[tokio::test(start_paused = true)]
async fn an_assert_that_does_not_hold_fails_the_answered_transaction() {
    for (wanted, want) in [("403", Some(0)), ("200", None)] {
        let judge = format!("assert: {{ value: \"{{{{ last }}}}\", equals: \"{wanted}\" }}");
        let client = format!("send: \"q\"; expect: {{ bytes: 3, timeout_ms: 1000 }}; {judge}");
        let server = "expect: { bytes: 1, timeout_ms: 1000 }; send: \"403\"";
        let r = run(&client, server, Setup::default()).await;
        assert_eq!(r.client.is_ok(), want.is_some());
        assert_eq!(r.seen, [want], "{wanted}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_failure_of_another_action_keeps_an_answered_transaction() {
    let server = format!("{EXPECT}; {}; {REPLY}", wait(10));
    let bad = "set: { x: \"x\" }; delay: { ms: \"{{ vars.x }}\" }";
    let r = run(
        &format!("{SEND}; {EXPECT}; {bad}"),
        &server,
        Setup::default(),
    )
    .await;
    r.client.unwrap_err();
    assert_eq!(r.seen, [Some(10_000)]);
    let r = run(&format!("{SEND}; {bad}"), &server, Setup::default()).await;
    r.client.unwrap_err();
    assert_eq!(r.seen, []);
}

#[tokio::test(start_paused = true)]
async fn a_tls_upgrade_is_a_boundary_even_when_it_fails() {
    // No upgrader, so the upgrade fails after the answered transaction.
    let server = format!("{EXPECT}; {}; {REPLY}", wait(10));
    let upgrade = "tls_upgrade: { profile: p }";
    let r = run(
        &format!("{SEND}; {EXPECT}; {upgrade}"),
        &server,
        Setup::default(),
    )
    .await;
    r.client.unwrap_err();
    assert_eq!(r.seen, [Some(10_000)]);
    let r = run(&format!("{SEND}; {upgrade}"), &server, Setup::default()).await;
    r.client.unwrap_err();
    assert_eq!(r.seen, []);
}

#[tokio::test(start_paused = true)]
async fn a_failed_send_closes_the_old_one_and_counts_the_new_one() {
    let server = format!("{EXPECT}; {}; {REPLY}", wait(10));
    let setup = Setup {
        good_writes: 1,
        ..Setup::default()
    };
    let r = run(&format!("{SEND}; {EXPECT}; {SEND}"), &server, setup).await;
    r.client.unwrap_err();
    assert_eq!(r.seen, [Some(10_000), None]);
    let setup = Setup {
        good_writes: 0,
        ..Setup::default()
    };
    let r = run(SEND, &server, setup).await;
    r.client.unwrap_err();
    assert_eq!(r.seen, [None]);
}

#[tokio::test(start_paused = true)]
async fn an_abort_counts_nowhere() {
    // While the first answer is awaited, and between the parts of an answer.
    for client in [
        format!("{SEND}; {EXPECT}"),
        format!("{SEND}; {EXPECT}; {EXPECT}"),
    ] {
        let server = format!("{EXPECT}; {}; {REPLY}; {}", wait(10), wait(800));
        let early = if client.matches("expect").count() == 1 {
            5
        } else {
            50
        };
        let setup = Setup {
            stop_after: Some(Duration::from_millis(early)),
            ..Setup::default()
        };
        let r = run(&client, &server, setup).await;
        assert_eq!(r.client.unwrap_err().reason, Reason::Aborted);
        assert_eq!(r.seen, [], "{client}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_second_run_of_a_session_starts_with_no_transaction() {
    let s = compile(
        "scenario: t\nflows:\n  - id: f\n    module: m\n    client:\n      - connect: { port: 1 }\n      - send: \"x\"\n      - expect: { bytes: 1, timeout_ms: 100 }\n",
    );
    let filler = Filler::new(1);
    let mut functions = NoFunctions;
    let seen = Seen::default();
    let mut c = Session::new(SessionCtx {
        vars: &s.vars,
        filler: &filler,
        flow: "f",
        side: Side::Client,
        session_id: 1,
        rng: session_rng(1, 1, Side::Client),
        functions: &mut functions,
        limits: Limits::default(),
    });
    c.set_transaction_sink(&seen);
    let ops = &s.flows[0].client.ops;
    // The first run is dropped while it waits, as a cancelled task is.
    let (mut a, _peer) = duplex(64);
    let first = c.run(&mut a, ops, std::future::pending());
    assert!(tokio::time::timeout(Duration::from_millis(1), first)
        .await
        .is_err());
    let (mut a, _peer) = duplex(64);
    c.run(&mut a, &ops[..0], std::future::pending())
        .await
        .unwrap();
    assert_eq!(*seen.0.borrow(), []);
}

#[tokio::test(start_paused = true)]
async fn udp_transactions_end_at_the_datagram() {
    let s = compile(
        "scenario: t\nflows:\n  - id: f\n    module: m\n    l4: udp\n    client:\n      - connect: { port: 1 }\n      - send: \"q\"\n      - expect: { min_bytes: 1, timeout_ms: 100 }\n      - send: \"q\"\n      - expect: { min_bytes: 1, timeout_ms: 100 }\n",
    );
    let filler = Filler::new(1);
    let mut functions = NoFunctions;
    let seen = Seen::default();
    let mut c = Session::new(SessionCtx {
        vars: &s.vars,
        filler: &filler,
        flow: "f",
        side: Side::Client,
        session_id: 1,
        rng: session_rng(1, 1, Side::Client),
        functions: &mut functions,
        limits: Limits::default(),
    });
    c.set_transaction_sink(&seen);
    let (mut a, mut b) = datagram_pair(8);
    let peer = async {
        let mut buf = [0; 16];
        std::future::poll_fn(|cx| b.poll_recv(cx, &mut buf))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(40)).await;
        std::future::poll_fn(|cx| b.poll_send(cx, b"a"))
            .await
            .unwrap();
    };
    let ops = &s.flows[0].client.ops;
    let (r, ()) = tokio::join!(c.run_datagram(&mut a, ops, std::future::pending()), peer);
    assert_eq!(r.unwrap_err().reason, Reason::ExpectTimeout);
    assert_eq!(*seen.0.borrow(), [Some(40_000), None]);
}

/// The task of an open session holds one `Session`, and the allocator rounds the
/// task up to a size class: 2560 bytes, then 3072. A larger `Session` can cost
/// 512 bytes for each open session. Measure before you raise this limit, see
/// `docs/wiki/log/2026-12-27T1910-ingest-bug-1036-memory.md`.
#[test]
fn a_session_fits_the_size_class_of_its_task() {
    assert!(std::mem::size_of::<Session<'static>>() <= 496);
}
