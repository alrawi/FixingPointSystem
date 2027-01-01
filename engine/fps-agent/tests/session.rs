// SPDX-License-Identifier: GPL-3.0-only
//! Component tests of the controller session against an in process fake
//! controller.
//!
//! The fake serves the generated `ControllerService` stub on a loopback
//! port. It hands every message of the agent to the test and lets the test
//! send commands, end the stream, or fall silent. The plans derive from
//! `contracts/examples/plans/http_dns_smoke.json` with loopback pools and
//! ports above 1024, as in `tests/standalone.rs`.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fps_agent::convert::plan_to_pb;
use fps_agent::modules::sha256_digest;
use fps_agent::pb::controller_service_server::{ControllerService, ControllerServiceServer};
use fps_agent::pb::{self, session_request, session_response, AgentState, ErrorCode};
use fps_agent::plan::Plan;
use fps_agent::session::{serve, Backoff, Config};
use fps_agent::SystemRoot;
use fps_backend_afxdp::BackendKind;
use serde_json::Value as Json;
use tokio::sync::{mpsc, oneshot};
use tokio_stream::wrappers::{ReceiverStream, TcpListenerStream};
use tokio_stream::Stream;
use tonic::{Request, Response, Status, Streaming};

mod common;

const WAIT: Duration = Duration::from_secs(20);

fn contracts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts")
}

/// Returns the example plan on loopback pools with the given phases.
fn loopback_plan(c: u8, s: u8, http_port: u16, dns_port: u16, phases: Json) -> pb::Plan {
    let text = std::fs::read_to_string(contracts().join("examples/plans/http_dns_smoke.json"))
        .expect("example plan");
    let mut plan: Json = serde_json::from_str(&text).expect("example plan JSON");
    for sc in plan["scenarios"].as_array_mut().expect("scenarios") {
        let src = sc["source"].as_str().expect("source");
        let src = src
            .replace("server_port: 8080", &format!("server_port: {http_port}"))
            .replace("server_port: 53", &format!("server_port: {dns_port}"));
        sc["digest"] = sha256_digest(src.as_bytes()).into();
        sc["source"] = src.into();
    }
    plan["hostPools"][0]["ipv4Prefix"] = format!("127.{c}.0.0/24").into();
    plan["hostPools"][1]["ipv4Prefix"] = format!("127.{s}.0.0/24").into();
    for w in plan["workers"].as_array_mut().expect("workers") {
        w["rates"][0]["sessionsPerSecond"] = 40.into();
        w["rates"][1]["sessionsPerSecond"] = 10.into();
    }
    plan["load"]["phases"] = phases;
    plan["warmup"] = "0s".into();
    let plan = Plan::parse(&plan.to_string()).expect("loopback plan");
    plan_to_pb(&plan)
}

fn phases(ramp: u32, steady: u32) -> Json {
    serde_json::json!([
        { "name": "ramp_up", "duration": format!("{ramp}s"), "shape": "PHASE_SHAPE_LINEAR", "endFraction": 1 },
        { "name": "steady", "duration": format!("{steady}s"), "shape": "PHASE_SHAPE_HOLD",
          "startFraction": 1, "endFraction": 1 }
    ])
}

type Outbound = mpsc::Sender<Result<pb::SessionResponse, Status>>;

/// What the fake controller shares with the test.
#[derive(Default)]
struct Shared {
    registrations: Mutex<Vec<pb::RegisterRequest>>,
    /// The sender of the current session.
    outbound: Mutex<Option<Outbound>>,
    /// The test end of the agent messages, tagged with the session number.
    inbound: Mutex<Option<mpsc::UnboundedSender<(u64, pb::SessionRequest)>>>,
    sessions: Mutex<u64>,
    /// While true, the fake neither acknowledges heartbeats nor reads.
    silent: AtomicBool,
}

#[derive(Clone)]
struct Fake(Arc<Shared>);

#[tonic::async_trait]
impl ControllerService for Fake {
    async fn register(
        &self,
        req: Request<pb::RegisterRequest>,
    ) -> Result<Response<pb::RegisterResponse>, Status> {
        let req = req.into_inner();
        let id = req.agent_id.clone();
        let mut regs = self.0.registrations.lock().unwrap();
        regs.push(req);
        Ok(Response::new(pb::RegisterResponse {
            controller_id: "fake".into(),
            agent_id: id,
            session_token: format!("token-{}", regs.len()),
            heartbeat_interval: Some(prost_types::Duration {
                seconds: 0,
                nanos: 200_000_000,
            }),
            heartbeat_timeout: Some(prost_types::Duration {
                seconds: 1,
                nanos: 0,
            }),
        }))
    }

    async fn upload_capture(
        &self,
        _req: Request<Streaming<pb::UploadCaptureRequest>>,
    ) -> Result<Response<pb::UploadCaptureResponse>, Status> {
        Err(Status::unimplemented(
            "the fake controller takes no uploads",
        ))
    }

    type SessionStream =
        Pin<Box<dyn Stream<Item = Result<pb::SessionResponse, Status>> + Send + 'static>>;

    async fn session(
        &self,
        req: Request<Streaming<pb::SessionRequest>>,
    ) -> Result<Response<Self::SessionStream>, Status> {
        let mut stream = req.into_inner();
        let first = stream.message().await?;
        let token = format!("token-{}", self.0.registrations.lock().unwrap().len());
        match first.and_then(|m| m.body) {
            Some(session_request::Body::Open(o)) if o.session_token == token => {}
            _ => return Err(Status::unauthenticated("open with the latest token first")),
        }
        let number = {
            let mut n = self.0.sessions.lock().unwrap();
            *n += 1;
            *n
        };
        let (tx, rx) = mpsc::channel(64);
        *self.0.outbound.lock().unwrap() = Some(tx.clone());
        let shared = Arc::clone(&self.0);
        tokio::spawn(async move {
            while let Ok(Some(msg)) = stream.message().await {
                if shared.silent.load(Ordering::SeqCst) {
                    continue;
                }
                if let Some(session_request::Body::Heartbeat(hb)) = &msg.body {
                    let ack = pb::SessionResponse {
                        command_id: 0,
                        body: Some(session_response::Body::HeartbeatAck(pb::HeartbeatAck {
                            sequence: hb.sequence,
                            controller_time: None,
                        })),
                    };
                    if tx.send(Ok(ack)).await.is_err() {
                        return;
                    }
                }
                if let Some(t) = shared.inbound.lock().unwrap().as_ref() {
                    let _ = t.send((number, msg));
                }
            }
        });
        Ok(Response::new(Box::pin(ReceiverStream::new(rx))))
    }
}

/// The test side of the fake controller and the agent under test.
struct Harness {
    shared: Arc<Shared>,
    inbound: mpsc::UnboundedReceiver<(u64, pb::SessionRequest)>,
    next_command: u64,
    /// Every heartbeat state and snapshot seen, in order.
    heartbeats: Vec<pb::Heartbeat>,
    snapshots: Vec<pb::CounterSnapshot>,
    stop_agent: Option<oneshot::Sender<()>>,
    agent: Option<tokio::task::JoinHandle<()>>,
}

impl Harness {
    async fn start(agent_id: &str) -> Self {
        Self::start_on(agent_id, None).await
    }

    /// Starts an agent that selected `backend` at boot (AGT-24), or one that
    /// leaves the backend to the plan.
    async fn start_on(agent_id: &str, backend: Option<fps_backend_afxdp::BackendKind>) -> Self {
        Self::start_with(agent_id, backend, false).await
    }

    /// Like [`Harness::start_on`], and `fall_back` says that the selection
    /// chose the backend by its rules and nobody forced it (AGT-29).
    async fn start_with(
        agent_id: &str,
        backend: Option<fps_backend_afxdp::BackendKind>,
        fall_back: bool,
    ) -> Self {
        Self::start_checking_ports(agent_id, backend, fall_back, None).await
    }

    /// Like [`Harness::start_with`], and prepare reads the ports of the host
    /// under `ports_root` (bug #823).
    async fn start_checking_ports(
        agent_id: &str,
        backend: Option<fps_backend_afxdp::BackendKind>,
        fall_back: bool,
        ports_root: Option<SystemRoot>,
    ) -> Self {
        Self::start_configured(agent_id, |cfg| {
            cfg.backend = backend;
            cfg.fall_back = fall_back;
            cfg.ports_root = ports_root;
        })
        .await
    }

    async fn start_configured(agent_id: &str, change: impl FnOnce(&mut Config)) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let shared = Arc::new(Shared::default());
        let (tx, inbound) = mpsc::unbounded_channel();
        *shared.inbound.lock().unwrap() = Some(tx);
        let svc = ControllerServiceServer::new(Fake(Arc::clone(&shared)));
        tokio::spawn(async move {
            tonic::transport::Server::builder()
                .add_service(svc)
                .serve_with_incoming(TcpListenerStream::new(listener))
                .await
                .unwrap();
        });
        let mut cfg = Config::new(
            format!("http://{addr}"),
            agent_id.into(),
            contracts().join("examples/modules"),
        );
        cfg.backoff = Backoff {
            initial: Duration::from_millis(50),
            max: Duration::from_millis(400),
        };
        cfg.capabilities.engine_api = "0.1.0".into();
        change(&mut cfg);
        let (stop_agent, rx) = oneshot::channel::<()>();
        let agent = tokio::spawn(async move {
            serve(cfg, async {
                let _ = rx.await;
            })
            .await
            .unwrap();
        });
        Self {
            shared,
            inbound,
            next_command: 0,
            heartbeats: Vec::new(),
            snapshots: Vec::new(),
            stop_agent: Some(stop_agent),
            agent: Some(agent),
        }
    }

    /// Receives the next agent message and records heartbeats and
    /// snapshots.
    async fn recv(&mut self) -> (u64, session_request::Body) {
        let (n, msg) = tokio::time::timeout(WAIT, self.inbound.recv())
            .await
            .expect("an agent message within the wait")
            .expect("the fake is alive");
        let body = msg.body.expect("a message body");
        match &body {
            session_request::Body::Heartbeat(hb) => self.heartbeats.push(hb.clone()),
            session_request::Body::Snapshot(s) => self.snapshots.push(s.clone()),
            _ => {}
        }
        (n, body)
    }

    /// Waits for a heartbeat that reports `state`.
    async fn wait_state(&mut self, state: AgentState) -> pb::Heartbeat {
        let deadline = Instant::now() + WAIT;
        loop {
            assert!(Instant::now() < deadline, "no heartbeat with {state:?}");
            if let (_, session_request::Body::Heartbeat(hb)) = self.recv().await {
                if hb.state == state as i32 {
                    return hb;
                }
            }
        }
    }

    /// Sends one command on the current session and waits for its result.
    async fn command(&mut self, body: session_response::Body) -> pb::CommandResult {
        self.next_command += 1;
        let id = self.next_command;
        let tx = self
            .shared
            .outbound
            .lock()
            .unwrap()
            .clone()
            .expect("a session");
        tx.send(Ok(pb::SessionResponse {
            command_id: id,
            body: Some(body),
        }))
        .await
        .unwrap();
        loop {
            if let (_, session_request::Body::Result(r)) = self.recv().await {
                if r.command_id == id {
                    return r;
                }
            }
        }
    }

    /// Ends the current session with a status, as a controller restart does.
    fn drop_session(&self) {
        let tx = self
            .shared
            .outbound
            .lock()
            .unwrap()
            .take()
            .expect("a session");
        let _ = tx.try_send(Err(Status::unavailable("the controller shuts down")));
    }

    fn registrations(&self) -> Vec<pb::RegisterRequest> {
        self.shared.registrations.lock().unwrap().clone()
    }

    async fn shutdown(mut self) {
        if let Some(s) = self.stop_agent.take() {
            let _ = s.send(());
        }
        if let Some(a) = self.agent.take() {
            tokio::time::timeout(WAIT, a).await.unwrap().unwrap();
        }
    }
}

fn prepare(plan: &pb::Plan) -> session_response::Body {
    prepare_sending(plan, Vec::new())
}

fn prepare_sending(plan: &pb::Plan, module_trees: Vec<pb::ModuleTree>) -> session_response::Body {
    session_response::Body::Prepare(pb::PrepareCommand {
        plan: Some(plan.clone()),
        counter_interval: Some(prost_types::Duration {
            seconds: 0,
            nanos: 500_000_000,
        }),
        per_worker: false,
        module_trees,
    })
}

fn start(plan_id: &str) -> session_response::Body {
    session_response::Body::Start(pb::StartCommand {
        plan_id: plan_id.into(),
        start_at: None,
    })
}

fn stop(plan_id: &str, mode: pb::StopMode, drain_secs: i64) -> session_response::Body {
    session_response::Body::Stop(pb::StopCommand {
        plan_id: plan_id.into(),
        mode: mode as i32,
        drain_timeout: Some(prost_types::Duration {
            seconds: drain_secs,
            nanos: 0,
        }),
    })
}

fn error_code(r: &pb::CommandResult) -> Option<ErrorCode> {
    r.error
        .as_ref()
        .map(|e| ErrorCode::try_from(e.code).expect("a known code"))
}

fn count(snap: &pb::CounterSnapshot, metric: &str) -> u64 {
    snap.counters
        .iter()
        .filter(|c| c.metric == metric)
        .map(|c| match c.value {
            Some(pb::counter_value::Value::Count(n)) => n,
            _ => 0,
        })
        .sum()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fake_controller_drives_prepare_start_and_stop_and_receives_snapshots() {
    let mut h = Harness::start("agent-a").await;
    let hb = h.wait_state(AgentState::Idle).await;
    assert_eq!(hb.plan_id, "");
    let reg = &h.registrations()[0];
    assert_eq!(reg.agent_id, "agent-a");
    assert_eq!(reg.state, AgentState::Idle as i32);

    let plan = loopback_plan(81, 82, 18_180, 15_453, phases(2, 6));
    let id = plan.plan_id.clone();

    // Out of order calls fail with the codes of the contract.
    let r = h.command(start(&id)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::FailedPrecondition), "{r:?}");
    let r = h.command(stop(&id, pb::StopMode::RampDown, 1)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::FailedPrecondition), "{r:?}");

    let r = h.command(prepare(&plan)).await;
    assert!(r.error.is_none(), "{r:?}");
    let Some(pb::command_result::Result::Prepare(p)) = r.result else {
        panic!("prepare result {r:?}")
    };
    assert_eq!(p.plan_id, id);
    assert_eq!(p.state, AgentState::Prepared as i32);
    h.wait_state(AgentState::Prepared).await;

    let r = h.command(prepare(&plan)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::FailedPrecondition), "{r:?}");
    let r = h.command(start("run-0001/other")).await;
    assert_eq!(error_code(&r), Some(ErrorCode::NotFound), "{r:?}");

    let r = h.command(start(&id)).await;
    assert!(
        matches!(r.result, Some(pb::command_result::Result::Start(_))),
        "{r:?}"
    );
    h.wait_state(AgentState::Running).await;
    while h.snapshots.len() < 3 {
        h.recv().await;
    }

    let r = h.command(stop(&id, pb::StopMode::RampDown, 2)).await;
    assert!(r.error.is_none(), "{r:?}");
    let Some(pb::command_result::Result::Stop(s)) = r.result else {
        panic!("stop result {r:?}")
    };
    assert_eq!(s.state, AgentState::Stopped as i32);
    let last = s.final_snapshot.expect("a final snapshot");
    assert!(last.is_final);
    assert_eq!(last.plan_id, id);
    assert!(h
        .heartbeats
        .iter()
        .any(|b| b.state == AgentState::Stopping as i32));
    h.wait_state(AgentState::Stopped).await;

    // Snapshots are aggregate, cumulative, and numbered from 1 without gaps.
    assert!(h.snapshots.len() >= 4, "{} snapshots", h.snapshots.len());
    for (i, snap) in h.snapshots.iter().enumerate() {
        assert_eq!(snap.sequence, i as u64 + 1);
        assert_eq!(snap.plan_id, id);
        assert!(snap.aggregate);
    }
    let fin = h.snapshots.last().unwrap();
    assert!(fin.is_final);
    assert_eq!(fin.sequence, last.sequence);
    let attempted = count(fin, "sessions.attempted");
    let succeeded = count(fin, "sessions.succeeded");
    assert!(
        succeeded > 10,
        "attempted {attempted} succeeded {succeeded}"
    );
    let mut prev = 0;
    for snap in &h.snapshots {
        let n = count(snap, "sessions.attempted");
        assert!(n >= prev, "cumulative counters");
        prev = n;
    }
    let names: Vec<(&str, u64)> = fin
        .histograms
        .iter()
        .map(|x| (x.metric.as_str(), x.count))
        .collect();
    assert!(
        fin.histograms
            .iter()
            .any(|x| x.count > 0 && !x.hdr_v2.is_empty()),
        "{names:?}"
    );

    // A repeated stop reports the same final snapshot.
    let r = h.command(stop(&id, pb::StopMode::Abort, 0)).await;
    let Some(pb::command_result::Result::Stop(s)) = r.result else {
        panic!("stop result {r:?}")
    };
    assert_eq!(s.final_snapshot.map(|f| f.sequence), Some(last.sequence));

    // A stopped agent prepares again, and stop releases an unstarted plan.
    let r = h.command(prepare(&plan)).await;
    assert!(r.error.is_none(), "{r:?}");
    let r = h.command(stop(&id, pb::StopMode::RampDown, 1)).await;
    let Some(pb::command_result::Result::Stop(s)) = r.result else {
        panic!("stop result {r:?}")
    };
    assert_eq!(s.state, AgentState::Idle as i32);
    assert!(s.final_snapshot.is_none());
    h.wait_state(AgentState::Idle).await;
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bad_plan_fails_prepare_and_leaves_the_state_unchanged() {
    let mut h = Harness::start("agent-a").await;
    h.wait_state(AgentState::Idle).await;
    let mut plan = loopback_plan(83, 84, 18_280, 15_553, phases(1, 1));
    plan.modules[0].digest = format!("sha256:{}", "0".repeat(64));
    let r = h.command(prepare(&plan)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::FailedPrecondition), "{r:?}");

    let mut plan = loopback_plan(83, 84, 18_280, 15_553, phases(1, 1));
    plan.agent_id = "agent-b".into();
    let r = h.command(prepare(&plan)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::InvalidArgument), "{r:?}");

    let mut plan = loopback_plan(83, 84, 18_280, 15_553, phases(1, 1));
    plan.backend = pb::Backend::Dpdk as i32;
    let r = h.command(prepare(&plan)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::Unimplemented), "{r:?}");

    let hb = h.wait_state(AgentState::Idle).await;
    assert_eq!(hb.plan_id, "");
    h.shutdown().await;
}

/// CON-46: the modules directory of the agent does not hold the module, and the
/// prepare command carries its manifest.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_takes_the_manifest_of_a_module_unless_it_allows_installed_ones_only() {
    use fps_agent::modules::sha256_digest;
    let manifest = b"name: acme\nversion: 0.1.0\ntype: app\n".to_vec();
    let files = format!("{}  manifest.yaml\n", &sha256_digest(&manifest)[7..]);
    let digest = sha256_digest(files.as_bytes());
    let source = "scenario: s\nflows:\n  - id: a\n    module: acme\n    client:\n      - connect: { port: 9000 }\n";
    let mut plan = loopback_plan(85, 86, 18_281, 15_554, phases(1, 1));
    plan.modules = vec![pb::ModuleRef {
        name: "acme".into(),
        version: "0.1.0".into(),
        digest: digest.clone(),
        ..Default::default()
    }];
    plan.scenarios = vec![pb::ScenarioSource {
        r#ref: "acme/s".into(),
        module: "acme".into(),
        source: source.into(),
        digest: sha256_digest(source.as_bytes()),
    }];
    plan.mix.truncate(1);
    plan.mix[0].scenario = "acme/s".into();
    plan.mix[0].params = None;
    let entry = plan.mix[0].id.clone();
    for w in &mut plan.workers {
        w.rates.retain(|r| r.mix_entry == entry);
    }
    let tree = pb::ModuleTree {
        digest,
        files,
        manifest,
    };
    for takes in [true, false] {
        let mut h = Harness::start_configured("agent-a", |cfg| {
            cfg.capabilities.takes_modules = takes;
        })
        .await;
        h.wait_state(AgentState::Idle).await;
        let without = h.command(prepare(&plan)).await;
        assert_eq!(
            error_code(&without),
            Some(ErrorCode::FailedPrecondition),
            "{without:?}"
        );
        let with = h.command(prepare_sending(&plan, vec![tree.clone()])).await;
        let want = (!takes).then_some(ErrorCode::FailedPrecondition);
        assert_eq!(error_code(&with), want, "{with:?}");
        h.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plan_for_another_backend_than_the_selected_one_fails_prepare() {
    // An agent that selected the kernel backend refuses a plan for AF_XDP,
    // with a code that tells the controller the agent cannot run it, and it
    // still prepares a plan for the kernel backend.
    let mut h = Harness::start_on("agent-a", Some(BackendKind::Kernel)).await;
    h.wait_state(AgentState::Idle).await;
    let mut plan = loopback_plan(87, 88, 18_480, 15_753, phases(1, 1));
    plan.backend = pb::Backend::AfXdp as i32;
    let r = h.command(prepare(&plan)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::FailedPrecondition), "{r:?}");
    let message = r
        .error
        .as_ref()
        .map(|e| e.message.clone())
        .unwrap_or_default();
    assert!(
        message.contains("asks for backend af_xdp") && message.contains("runs kernel"),
        "{message}"
    );
    h.wait_state(AgentState::Idle).await;
    let plan = loopback_plan(87, 88, 18_480, 15_753, phases(1, 1));
    assert!(h.command(prepare(&plan)).await.error.is_none());
    h.shutdown().await;

    // The reverse: an agent that selected AF_XDP does not run a kernel plan
    // on kernel sockets while it reports AF_XDP.
    let mut h = Harness::start_on("agent-a", Some(BackendKind::AfXdp)).await;
    h.wait_state(AgentState::Idle).await;
    let plan = loopback_plan(89, 90, 18_580, 15_853, phases(1, 1));
    let r = h.command(prepare(&plan)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::FailedPrecondition), "{r:?}");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_continues_across_a_reconnection_and_stops_on_its_own() {
    let mut h = Harness::start("agent-a").await;
    h.wait_state(AgentState::Idle).await;
    let plan = loopback_plan(85, 86, 18_380, 15_653, phases(1, 3));
    let id = plan.plan_id.clone();
    assert!(h.command(prepare(&plan)).await.error.is_none());
    assert!(h.command(start(&id)).await.error.is_none());
    while h.snapshots.len() < 2 {
        h.recv().await;
    }
    let before = h.snapshots.last().unwrap().sequence;

    h.drop_session();
    let deadline = Instant::now() + WAIT;
    while h.registrations().len() < 2 {
        assert!(Instant::now() < deadline, "no second registration");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let reg = h.registrations()[1].clone();
    assert_eq!(reg.state, AgentState::Running as i32, "{reg:?}");
    assert_eq!(reg.plan_id, id);

    // The run ends on its own with a final snapshot and a STOPPED heartbeat
    // on the second session.
    let deadline = Instant::now() + WAIT;
    loop {
        assert!(Instant::now() < deadline, "no final snapshot");
        if let (n, session_request::Body::Snapshot(s)) = h.recv().await {
            if s.is_final {
                assert_eq!(n, 2);
                assert!(s.sequence > before);
                break;
            }
        }
    }
    h.wait_state(AgentState::Stopped).await;
    let seqs: Vec<u64> = h.snapshots.iter().map(|s| s.sequence).collect();
    assert!(seqs.windows(2).all(|w| w[1] > w[0]), "{seqs:?}");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_silent_controller_makes_the_agent_abort_and_release_the_plan() {
    let mut h = Harness::start("agent-a").await;
    h.wait_state(AgentState::Idle).await;
    let plan = loopback_plan(87, 88, 18_480, 15_753, phases(1, 30));
    let id = plan.plan_id.clone();
    assert!(h.command(prepare(&plan)).await.error.is_none());
    assert!(h.command(start(&id)).await.error.is_none());
    h.wait_state(AgentState::Running).await;

    let silent_at = Instant::now();
    h.shared.silent.store(true, Ordering::SeqCst);
    let deadline = Instant::now() + WAIT;
    while h.registrations().len() < 2 {
        assert!(
            Instant::now() < deadline,
            "no registration after the silence"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // The heartbeat timeout of the fake is one second.
    assert!(silent_at.elapsed() >= Duration::from_millis(900));
    h.shared.silent.store(false, Ordering::SeqCst);
    let reg = h.registrations()[1].clone();
    assert_eq!(reg.state, AgentState::Idle as i32, "{reg:?}");
    assert_eq!(reg.plan_id, "");
    let hb = h.wait_state(AgentState::Idle).await;
    assert_eq!(hb.plan_id, "");
    h.shutdown().await;
}

/// The plan of `contracts/examples/tests/http_smoke.yaml` as the controller
/// compiles it for one agent, on loopback pools and a port above 1024, with a
/// short run. Its two ports are both the interface `lo`.
fn http_smoke_plan(c: u8, s: u8, http_port: u16) -> pb::Plan {
    let mut plan = common::plan_of("http_smoke.yaml");
    for sc in plan["scenarios"].as_array_mut().expect("scenarios") {
        let src = sc["source"].as_str().expect("source");
        let src = src.replace("server_port: 8080", &format!("server_port: {http_port}"));
        sc["digest"] = sha256_digest(src.as_bytes()).into();
        sc["source"] = src.into();
    }
    plan["hostPools"][0]["ipv4Prefix"] = format!("127.{c}.0.0/24").into();
    plan["hostPools"][1]["ipv4Prefix"] = format!("127.{s}.0.0/24").into();
    plan["workers"][0]["rates"][0]["sessionsPerSecond"] = 40.into();
    plan["load"]["phases"] = phases(1, 1);
    plan["warmup"] = "0s".into();
    plan_to_pb(&Plan::parse(&plan.to_string()).expect("http_smoke plan"))
}

fn port_modes(hb: &pb::Heartbeat) -> Vec<(String, String, i32)> {
    hb.run_ports
        .iter()
        .map(|p| (p.name.clone(), p.interface_name.clone(), p.xdp_mode))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unforced_agent_runs_http_smoke_on_the_kernel_backend_and_reports_it() {
    // The agent selected AF_XDP by its rules, and the datapath refuses
    // http_smoke.yaml: both ports are the interface lo.
    let mut h = Harness::start_with("agent-a", Some(BackendKind::AfXdp), true).await;
    let idle = h.wait_state(AgentState::Idle).await;
    assert_eq!(idle.run_backend, pb::Backend::Unspecified as i32);
    assert!(idle.run_ports.is_empty());

    let plan = http_smoke_plan(91, 92, 18_680);
    let id = plan.plan_id.clone();
    let r = h.command(prepare(&plan)).await;
    assert!(r.error.is_none(), "the unforced agent refused: {r:?}");
    // Nothing has started, so no heartbeat names a backend yet.
    let prepared = h.wait_state(AgentState::Prepared).await;
    assert_eq!(prepared.run_backend, pb::Backend::Unspecified as i32);
    assert!(prepared.run_ports.is_empty());

    assert!(h.command(start(&id)).await.error.is_none());
    let kernel_ports = vec![
        ("client0".to_owned(), "lo".to_owned(), 0),
        ("server0".to_owned(), "lo".to_owned(), 0),
    ];
    let running = loop {
        let hb = h.wait_state(AgentState::Running).await;
        if hb.run_backend != pb::Backend::Unspecified as i32 {
            break hb;
        }
    };
    assert_eq!(running.run_backend, pb::Backend::Kernel as i32);
    assert_eq!(port_modes(&running), kernel_ports);

    // The run ends on its own, and the stopped agent still reports the
    // backend that ran the plan.
    let stopped = h.wait_state(AgentState::Stopped).await;
    assert_eq!(stopped.run_backend, pb::Backend::Kernel as i32);
    assert_eq!(port_modes(&stopped), kernel_ports);
    let snapshot = h.snapshots.last().expect("a snapshot");
    assert!(snapshot.is_final);
    assert!(count(snapshot, "sessions.succeeded") > 0, "{snapshot:?}");

    // A new plan has not started, so it releases the report.
    let next = http_smoke_plan(93, 94, 18_780);
    assert!(h.command(prepare(&next)).await.error.is_none());
    let fresh = h.wait_state(AgentState::Prepared).await;
    assert_eq!(fresh.run_backend, pb::Backend::Unspecified as i32);
    assert!(fresh.run_ports.is_empty());
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_forced_agent_refuses_http_smoke_with_the_cause() {
    let mut h = Harness::start_with("agent-a", Some(BackendKind::AfXdp), false).await;
    h.wait_state(AgentState::Idle).await;
    let r = h.command(prepare(&http_smoke_plan(95, 96, 18_880))).await;
    assert_eq!(error_code(&r), Some(ErrorCode::InvalidArgument), "{r:?}");
    let message = r.error.map(|e| e.message).unwrap_or_default();
    assert!(
        message.starts_with("backend af_xdp: ") && message.contains("same interface lo"),
        "{message}"
    );
    // The refusal leaves nothing started.
    let hb = h.wait_state(AgentState::Idle).await;
    assert_eq!(hb.run_backend, pb::Backend::Unspecified as i32);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_forced_agent_refuses_a_plan_on_a_bridge_at_prepare() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/bridge-host");
    let mut h = Harness::start_checking_ports(
        "agent-a",
        Some(BackendKind::AfXdp),
        false,
        Some(SystemRoot::new(root)),
    )
    .await;
    h.wait_state(AgentState::Idle).await;
    let mut plan = http_smoke_plan(99, 100, 19_080);
    plan.ports[0].interface_name = "br0".into();
    plan.ports[1].interface_name = "br1".into();
    let r = h.command(prepare(&plan)).await;
    assert_eq!(error_code(&r), Some(ErrorCode::Unimplemented), "{r:?}");
    let message = r.error.map(|e| e.message).unwrap_or_default();
    assert!(
        message.contains("interface br0) has no driver name"),
        "{message}"
    );
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_on_the_kernel_backend_reports_it_too() {
    let mut h = Harness::start_on("agent-a", Some(BackendKind::Kernel)).await;
    h.wait_state(AgentState::Idle).await;
    let plan = loopback_plan(97, 98, 18_980, 15_953, phases(1, 1));
    let id = plan.plan_id.clone();
    assert!(h.command(prepare(&plan)).await.error.is_none());
    assert!(h.command(start(&id)).await.error.is_none());
    let stopped = h.wait_state(AgentState::Stopped).await;
    assert_eq!(stopped.run_backend, pb::Backend::Kernel as i32);
    let ports: Vec<_> = port_modes(&stopped);
    assert_eq!(
        ports,
        [
            ("client0".to_owned(), "veth-c0".to_owned(), 0),
            ("server0".to_owned(), "veth-s0".to_owned(), 0),
        ]
    );
    h.shutdown().await;
}
