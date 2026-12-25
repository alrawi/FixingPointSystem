// SPDX-License-Identifier: GPL-3.0-only
//! The [`FailureDetail`] of a failed side (ENG-33): the action, what it
//! waited for, the first bytes that came, and the bound of the budget.

mod common;

use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::sync::Arc;

use common::{compile, OneShot, Upper};
use fps_flow::function::NoFunctions;
use fps_flow::program::Flow;
use fps_flow::template::Filler;
use fps_flow::{Scenario, TemplateError, TemplateFn};
use fps_interp::{
    session_rng, BoxedIo, Cause, DatagramOpener, DetailBudget, Failure, FailureDetail, FlowEnv,
    InstanceConfig, Limits, OpenRequest, Reason, ScenarioInstance, Session, SessionCtx, Side,
    Sides, TlsUpgrader, UpgradeFuture, UpgradeRequest, Waited,
};
use fps_io::memory::{datagram_pair, duplex, MemoryDatagram, MemoryIo};

/// The outcome of one side.
struct Ran {
    result: Result<(), Failure>,
    detail: Option<Box<FailureDetail>>,
}

impl Ran {
    #[track_caller]
    fn detail(&self) -> &FailureDetail {
        self.detail
            .as_deref()
            .expect("the side should give a detail")
    }

    /// The path as the loader prints it, without the flow and the side.
    fn at(&self) -> String {
        let text = self.detail().location().to_string();
        let side = self.detail().side.to_string();
        let prefix = format!("flow 'f': {side}: ");
        text.strip_prefix(&prefix).expect("the prefix").to_string()
    }
}

fn scenario(client: &str, server: &str) -> Scenario {
    compile(&format!(
        "scenario: t\nflows:\n  - id: f\n    module: m\n    client: [ {{ connect: {{ port: 80 }} }}, {client} ]\n    server: [ {{ accept: {{ port: 80 }} }}, {server} ]\n"
    ))
}

/// Runs both sides over one duplex, each with its own budget when given.
async fn run(s: &Scenario, budget: Option<&DetailBudget>, limits: Limits) -> (Ran, Ran) {
    let filler = Filler::new(1);
    let flow = &s.flows[0];
    let (a, b) = duplex(1 << 16);
    let side = |side: Side, functions| {
        let mut session = Session::new(SessionCtx {
            vars: &s.vars,
            filler: &filler,
            flow: &flow.id,
            side,
            session_id: 1,
            rng: session_rng(1, 1, side),
            functions,
            limits,
        });
        if let Some(budget) = budget {
            session.set_detail_budget(budget);
        }
        session
    };
    let (mut upper, mut none) = (Upper, NoFunctions);
    let mut client = side(Side::Client, &mut upper as &mut dyn TemplateFn);
    let mut server = side(Side::Server, &mut none as &mut dyn TemplateFn);
    let (mut a, mut b) = (OneShot::new(a), OneShot::new(b));
    let (c, sv) = tokio::join!(
        client.run_program(&mut a, &flow.client, std::future::pending()),
        server.run_program(
            &mut b,
            flow.server.as_ref().expect("a server"),
            std::future::pending()
        ),
    );
    (
        Ran {
            result: c,
            detail: client.take_detail(),
        },
        Ran {
            result: sv,
            detail: server.take_detail(),
        },
    )
}

/// Runs both sides with a budget that no test uses up.
async fn detailed(client: &str, server: &str) -> (Ran, Ran) {
    let budget = DetailBudget::new(100);
    run(&scenario(client, server), Some(&budget), Limits::default()).await
}

fn expected(waited: Waited, received: usize, head: &[u8]) -> Cause {
    Cause::Expect {
        waited,
        received,
        head: head.to_vec(),
    }
}

/// A server that answers with `reply` and then stays open for a long time.
fn replies(reply: &str) -> String {
    format!("{{ send: \"{reply}\" }}, {{ delay: {{ ms: 60000 }} }}")
}

#[tokio::test(start_paused = true)]
async fn an_expect_that_times_out_says_what_came() {
    let (client, _) = detailed(
        r#"{ send: "PING\r\n" }, { expect: { pattern: "+PONG\r\n", timeout_ms: 100 } }"#,
        &replies("-ERR no\\r\\n"),
    )
    .await;
    assert_eq!(client.at(), "action 3");
    let detail = client.detail();
    assert_eq!((detail.flow.as_str(), detail.side), ("f", Side::Client));
    assert_eq!(detail.action_type, "expect");
    assert_eq!(
        detail.cause,
        expected(Waited::Pattern(b"+PONG\r\n".to_vec()), 9, b"-ERR no\r\n")
    );
}

#[tokio::test(start_paused = true)]
async fn a_peer_that_closes_is_seen_by_min_bytes_and_bytes() {
    let (client, _) = detailed(
        r#"{ expect: { min_bytes: 10, timeout_ms: 100 } }"#,
        r#"{ send: "abc" }"#,
    )
    .await;
    assert_eq!(
        client.result.as_ref().unwrap_err().reason,
        Reason::PeerClosed
    );
    assert_eq!(
        client.detail().cause,
        expected(Waited::MinBytes(10), 3, b"abc")
    );

    let (client, _) = detailed(
        r#"{ expect: { bytes: 10, timeout_ms: 100 } }"#,
        r#"{ send: "abcd" }"#,
    )
    .await;
    assert_eq!(
        client.result.as_ref().unwrap_err().reason,
        Reason::PeerClosed
    );
    assert_eq!(
        client.detail().cause,
        expected(Waited::Bytes(10), 4, b"abcd")
    );
}

/// The head of `expect bytes` holds the bytes that an earlier read left in
/// the read buffer and those of every later read, in order.
#[tokio::test(start_paused = true)]
async fn the_head_of_expect_bytes_spans_the_buffer_and_later_reads() {
    let (client, _) = detailed(
        r#"{ expect: { pattern: "\n" } }, { expect: { bytes: 100, timeout_ms: 100 } }"#,
        r#"{ send: "HDR\nab" }, { delay: { ms: 5 } }, { send: "cd" }, { delay: { ms: 5 } },
           { send: "ef" }, { delay: { ms: 60000 } }"#,
    )
    .await;
    assert_eq!(client.at(), "action 3");
    assert_eq!(
        client.detail().cause,
        expected(Waited::Bytes(100), 6, b"abcdef")
    );
}

#[tokio::test(start_paused = true)]
async fn the_head_stops_at_64_bytes() {
    let letters = "0123456789".repeat(10);
    for rule in ["pattern: \"zz\"", "bytes: 500", "min_bytes: 500"] {
        let (client, _) = detailed(
            &format!("{{ expect: {{ {rule}, timeout_ms: 100 }} }}"),
            &format!(
                "{{ send: \"{}\" }}, {{ delay: {{ ms: 5 }} }}, {{ send: \"{}\" }}, {{ delay: {{ ms: 60000 }} }}",
                &letters[..10],
                &letters[10..]
            ),
        )
        .await;
        let Cause::Expect { received, head, .. } = &client.detail().cause else {
            panic!("{rule}: {:?}", client.detail().cause);
        };
        assert_eq!(*received, 100, "{rule}");
        assert_eq!(head, &letters.as_bytes()[..64], "{rule}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_pattern_overflow_says_what_filled_the_buffer() {
    let s = scenario(
        r#"{ expect: { pattern: "END", timeout_ms: 1000 } }"#,
        &replies("0123456789abcdef"),
    );
    let budget = DetailBudget::new(10);
    let limits = Limits {
        max_pattern_buffer: 8,
        ..Limits::default()
    };
    let (client, _) = run(&s, Some(&budget), limits).await;
    assert_eq!(
        client.result.as_ref().unwrap_err().reason,
        Reason::PatternMismatch
    );
    assert_eq!(
        client.detail().cause,
        expected(Waited::Pattern(b"END".to_vec()), 16, b"0123456789abcdef")
    );
}

#[tokio::test(start_paused = true)]
async fn a_failure_inside_a_loop_names_the_action_of_the_author() {
    let (client, _) = detailed(
        r#"{ send: "go" }, { loop: { count: 3, do: [ { delay: { ms: 1 } }, { expect: { pattern: "ok", timeout_ms: 100 } } ] } }"#,
        &replies("ok"),
    )
    .await;
    assert_eq!(client.at(), "action 3: loop: action 2");
    assert_eq!(
        client.detail().cause,
        expected(Waited::Pattern(b"ok".to_vec()), 0, b"")
    );
    // The metric label keeps its own count.
    assert_eq!(client.result.as_ref().unwrap_err().action_index, 4);
}

#[tokio::test(start_paused = true)]
async fn a_failure_inside_a_branch_names_the_arm() {
    let (client, _) = detailed(
        r#"{ branch: [ { p: 0.0, do: [ { send: "a" }, { send: "b" } ] }, { p: 1.0, do: [ { expect: { bytes: 1, timeout_ms: 100 } } ] } ] }"#,
        &replies(""),
    )
    .await;
    assert_eq!(client.at(), "action 2: branch arm 2: action 1");
    assert_eq!(client.detail().cause, expected(Waited::Bytes(1), 0, b""));
}

#[tokio::test(start_paused = true)]
async fn a_render_error_and_a_module_error_give_their_text() {
    let (client, _) = detailed(
        r#"{ set: { n: -1 } }, { send: "{{ fill(vars.n) }}" }"#,
        &replies(""),
    )
    .await;
    assert_eq!(client.at(), "action 3");
    let Cause::Template(error) = &client.detail().cause else {
        panic!("{:?}", client.detail().cause);
    };
    assert!(error.to_string().contains("fill"), "{error}");

    let (client, _) = detailed(r#"{ send: "{{ text.nope('x') }}" }"#, &replies("")).await;
    let Cause::Template(error) = &client.detail().cause else {
        panic!("{:?}", client.detail().cause);
    };
    assert_eq!(client.detail().action_type, "send");
    assert_eq!(
        error.to_string(),
        "text.nope: unsupported: unknown function"
    );
}

/// A value from the traffic does not make the detail as large as the traffic.
#[tokio::test(start_paused = true)]
async fn a_long_value_in_an_error_is_cut() {
    let (client, _) = detailed(
        r#"{ expect: { bytes: 5000 } }, { set: { n: "{{ last }}" } }, { expect: { bytes: "{{ vars.n }}" } }"#,
        r#"{ send: "{{ fill(5000) }}" }, { delay: { ms: 60000 } }"#,
    )
    .await;
    let Cause::Template(error) = &client.detail().cause else {
        panic!("{:?}", client.detail().cause);
    };
    let TemplateError::NotInteger(value) = error.as_ref() else {
        panic!("{error:?}");
    };
    assert_eq!(value.len(), fps_interp::detail::TEXT_BYTES);
}

#[tokio::test(start_paused = true)]
async fn an_open_failure_gives_the_address() {
    let s = compile(
        "scenario: t\nflows:\n  - id: f\n    module: m\n    client: [ { connect: { host: db.test, port: 5432 } } ]\n",
    );
    let budget = DetailBudget::new(1);
    let filler = Filler::new(1);
    let mut functions = NoFunctions;
    let mut client = Session::new(SessionCtx {
        vars: &s.vars,
        filler: &filler,
        flow: "f",
        side: Side::Client,
        session_id: 1,
        rng: session_rng(1, 1, Side::Client),
        functions: &mut functions,
        limits: Limits::default(),
    });
    client.set_detail_budget(&budget);
    let result = client
        .run_program(
            &mut common::Failing(io::ErrorKind::ConnectionRefused),
            &s.flows[0].client,
            std::future::pending(),
        )
        .await;
    assert_eq!(result.unwrap_err().reason, Reason::ConnectRefused);
    let detail = client.take_detail().expect("a detail");
    assert_eq!(detail.location().to_string(), "flow 'f': client: action 1");
    assert_eq!(detail.action_type, "connect");
    assert_eq!(
        detail.cause,
        Cause::Open {
            host: Some(b"db.test".to_vec()),
            port: 5432
        }
    );
    assert!(client.take_detail().is_none(), "a detail is taken once");
}

#[tokio::test]
async fn a_rejected_datagram_is_in_the_detail() {
    let s = compile(
        "scenario: t\nflows:\n  - id: f\n    module: m\n    l4: udp\n    client: [ { connect: { port: 53 } }, { expect: { bytes: 4 } } ]\n",
    );
    let budget = DetailBudget::new(1);
    let filler = Filler::new(1);
    let mut functions = NoFunctions;
    let mut client = Session::new(SessionCtx {
        vars: &s.vars,
        filler: &filler,
        flow: "f",
        side: Side::Client,
        session_id: 1,
        rng: session_rng(1, 1, Side::Client),
        functions: &mut functions,
        limits: Limits::default(),
    });
    client.set_detail_budget(&budget);
    let (mut io, mut peer) = datagram_pair(4);
    fps_io::DatagramIoExt::send_datagram(&mut peer, b"toolong")
        .await
        .unwrap();
    let result = client
        .run_datagram(&mut io, &s.flows[0].client.ops, std::future::pending())
        .await;
    assert_eq!(result.unwrap_err().reason, Reason::DatagramRejected);
    let detail = client.take_detail().expect("a detail");
    assert_eq!(detail.cause, expected(Waited::Bytes(4), 7, b"toolong"));
}

#[tokio::test(start_paused = true)]
async fn no_detail_without_a_budget_or_for_a_side_that_passes() {
    let failing = scenario(r#"{ expect: { bytes: 1, timeout_ms: 100 } }"#, &replies(""));
    let (client, _) = run(&failing, None, Limits::default()).await;
    assert!(client.result.is_err() && client.detail.is_none());

    let (client, server) = detailed(r#"{ send: "a" }"#, r#"{ expect: { bytes: 1 } }"#).await;
    assert!(client.result.is_ok() && client.detail.is_none());
    assert!(server.result.is_ok() && server.detail.is_none());
}

/// The budget bounds the details of all sessions that share it.
#[tokio::test(start_paused = true)]
async fn the_budget_bounds_the_details() {
    let s = scenario(r#"{ expect: { bytes: 1, timeout_ms: 100 } }"#, &replies(""));
    let budget = DetailBudget::new(3);
    let mut details = 0;
    for _ in 0..10 {
        let (client, server) = run(&s, Some(&budget), Limits::default()).await;
        assert!(client.result.is_err());
        details += usize::from(client.detail.is_some()) + usize::from(server.detail.is_some());
    }
    assert_eq!((details, budget.remaining()), (3, 0));
}

/// Hands each side of a flow its end of one duplex.
#[derive(Default)]
struct Env {
    ends: HashMap<(String, Side), MemoryIo>,
}

/// UDP flows are not used here.
struct NoDatagrams;

impl DatagramOpener for NoDatagrams {
    type Io = MemoryDatagram;

    fn open(&mut self, _: OpenRequest<'_>) -> impl Future<Output = io::Result<MemoryDatagram>> {
        std::future::ready(Err(io::ErrorKind::Unsupported.into()))
    }
}

impl FlowEnv for Env {
    type Stream = OneShot<MemoryIo>;
    type Datagram = NoDatagrams;

    fn stream(&mut self, flow: &Flow, side: Side) -> OneShot<MemoryIo> {
        let io = self
            .ends
            .remove(&(flow.id.clone(), side))
            .unwrap_or_else(|| {
                let (client, server) = duplex(4096);
                let (mine, other, other_side) = match side {
                    Side::Client => (client, server, Side::Server),
                    Side::Server => (server, client, Side::Client),
                };
                self.ends.insert((flow.id.clone(), other_side), other);
                mine
            });
        OneShot::new(io)
    }

    fn datagram(&mut self, _: &Flow, _: Side) -> NoDatagrams {
        NoDatagrams
    }

    fn functions(&mut self, _: &Flow, _: Side) -> Box<dyn TemplateFn> {
        Box::new(NoFunctions)
    }
}

/// A wrong pattern in an instance reports the side, the index of that
/// expect, and the received bytes in the record of the side.
#[tokio::test(start_paused = true)]
async fn the_record_of_a_failed_side_carries_the_detail() {
    let s = scenario(
        r#"{ send: "GET k\r\n" }, { expect: { pattern: "$5\r\n", timeout_ms: 100 } }"#,
        r#"{ expect: { pattern: "\r\n" } }, { send: "$3\r\nabc\r\n" }, { delay: { ms: 60000 } }"#,
    );
    let config = InstanceConfig {
        sides: Sides::Both,
        run_seed: 1,
        first_session_id: 0,
        limits: Limits::default(),
    };
    let budget = Arc::new(DetailBudget::new(8));
    let mut instance = ScenarioInstance::new(&s, config);
    instance.set_detail_budget(Arc::clone(&budget));
    let filler = Filler::new(1);
    // The budget survives a rerun.
    for left in [7, 6] {
        let error = instance
            .run(&mut Env::default(), &filler, std::future::pending())
            .await
            .unwrap_err();
        assert_eq!(error.failure.reason, Reason::ExpectTimeout);
        let client = instance
            .records()
            .iter()
            .find(|r| r.side == Side::Client)
            .expect("a client record");
        let detail = client.detail.as_deref().expect("a detail");
        assert_eq!(detail.location().to_string(), "flow 'f': client: action 3");
        assert_eq!(
            detail.cause,
            expected(Waited::Pattern(b"$5\r\n".to_vec()), 9, b"$3\r\nabc\r\n")
        );
        // The server was aborted, which is no failure of its own.
        let server = instance
            .records()
            .iter()
            .find(|r| r.side == Side::Server)
            .expect("a server record");
        assert_eq!(server.failed, Some(Reason::Aborted));
        assert!(server.detail.is_none());
        assert_eq!(budget.remaining(), left);
        println!("{detail:?}");
    }
}

/// An upgrader that hands the transport back as it is.
struct PassThrough;

impl TlsUpgrader for PassThrough {
    fn upgrade<'io>(&self, io: BoxedIo<'io>, _: UpgradeRequest<'_>) -> UpgradeFuture<'io> {
        Box::pin(std::future::ready(Ok(io)))
    }
}

/// The flow keyword `transport` stands for an action that the author did not
/// write, so it takes no index of its own.
#[tokio::test(start_paused = true)]
async fn the_index_under_transport_is_the_one_in_the_file() {
    let s = Scenario::parse(
        r#"
scenario: t
flows:
  - id: f
    module: m
    transport: { module: tls, profile: p }
    client: [ { connect: { port: 1 } }, { send: "a" }, { expect: { bytes: 2, timeout_ms: 100 } } ]
"#,
    )
    .expect("scenario");
    let (filler, budget) = (Filler::new(1), DetailBudget::new(2));
    let program = &s.flows[0].client;
    for upgrader in [Some(&PassThrough as &dyn TlsUpgrader), None] {
        let mut none = NoFunctions;
        let mut session = Session::new(SessionCtx {
            vars: &s.vars,
            filler: &filler,
            flow: "f",
            side: Side::Client,
            session_id: 1,
            rng: session_rng(1, 1, Side::Client),
            functions: &mut none,
            limits: Limits::default(),
        });
        session.set_detail_budget(&budget);
        if let Some(upgrader) = upgrader {
            session.set_tls_upgrader(upgrader);
        }
        let (near, _far) = duplex(64);
        let failure = session
            .run_program(&mut OneShot::new(near), program, std::future::pending())
            .await
            .expect_err("nothing answers");
        let detail = session.take_detail().expect("a detail");
        // With no upgrader the handshake of `transport` itself fails.
        let (index, at) = match upgrader {
            Some(_) => (2, "flow 'f': client: action 3"),
            None => (0, "flow 'f': client: action 1"),
        };
        assert_eq!(failure.action_index, index, "{failure}");
        assert_eq!(detail.location().to_string(), at);
    }
}
