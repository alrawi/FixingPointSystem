// SPDX-License-Identifier: GPL-3.0-only
//! `fps-agent module test`: every scenario of a module, client against server,
//! in memory (AGT-36).
//!
//! The module is loaded and its scenarios are compiled by the functions that a
//! run uses, and each session is a scenario instance of the interpreter with
//! the native functions, the extension, and the TLS profiles of a run. The
//! test opens no socket and starts no process. Time is paused, so a `delay`
//! and a timeout cost nothing.
//!
//! # What runs
//!
//! Each scenario runs once with its `vars`, and then with each integer
//! parameter of the manifest alone at `minimum`, `minimum + 1`, `default`, and
//! `maximum`. A parameter without `minimum` starts at 1, or at its default
//! when that is below 1, and one without `maximum` ends at ten times its
//! default. A parameter with `enum` takes each of its values. When a value of
//! `*_min` passes `*_max`, or the other way round, the partner gets the same
//! value. A value above [`VALUE_BOUND`], and a value whose session passes the
//! limits of [`net`], is skipped and named.
//!
//! When the defaults pass and a session of another set fails because a module
//! function refuses its argument, or because an `expect pattern` passes the
//! buffer limit of a run, the set is a warning that names the bound. Any other
//! failure is a failure.
//!
//! Each of these sets runs many sessions, 32 at a time, more when a session is
//! small, so a fault that depends on the random data has a chance to show.

mod net;

pub use net::MAX_SESSION_BYTES;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::future::{poll_fn, Future};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use fps_flow::program::{Op, StopRule, L4};
use fps_flow::template::Filler;
use fps_flow::{FnErrorKind, ModuleSet, Scenario, TemplateError, Value};
use fps_interp::{
    Cause, DetailBudget, FailureDetail, FailureKind, InstanceConfig, InstanceError, Limits, Reason,
    ScenarioInstance, Side, SideRecord, Sides, Waited,
};
use serde_json::{json, Value as Json};
use serde_norway::Value as Yaml;
use sha2::{Digest, Sha256};

use crate::assemble::check_flows;
use crate::check::line_of;
use crate::modules::{
    compile_source, load_extension, read_module, with_params, ModuleError, NativeFunctions,
};
use crate::plan::ModuleRef;
use crate::tls::KeyTap;
use net::{Engine, Env, Net};

/// The largest parameter value that runs. Templates build a message in memory
/// before they send it, and a session with messages of many MiB takes minutes.
pub const VALUE_BOUND: i64 = 4 << 20;

/// Sessions that run at the same time.
const BATCH: u64 = 32;

/// The most sessions of one parameter set.
const MAX_SESSIONS: u64 = 4096;

/// The work of one parameter set, in bytes. A session counts its payload, 512
/// bytes for each `send`, [`SESSION_COST`], and [`TLS_COST`] for a handshake.
pub const CASE_COST: u64 = 12 << 20;
const SESSION_COST: u64 = 2 << 10;
const TLS_COST: u64 = 96 << 10;

/// The most bytes that the sessions of one batch move together.
const BATCH_BYTES: u64 = 256 << 20;

/// Virtual time after which a session without any progress is given up.
const STUCK: Duration = Duration::from_secs(365 * 24 * 3600);

/// How far `expected_bytes` may be from the measured payload, as a share.
const BYTES_TOLERANCE: f64 = 0.05;

/// The largest share that the chance of drawn sizes adds to it.
const SPREAD_LIMIT: f64 = 0.25;

/// What a test runs.
#[derive(Debug)]
pub struct Options {
    /// The module tree.
    pub dir: PathBuf,
    /// The directory of the required modules.
    pub modules: PathBuf,
    /// The one scenario to run, by name.
    pub scenario: Option<String>,
    /// Where to write one session of each scenario.
    pub transcript: Option<PathBuf>,
    /// Write the measured figures into `expected_bytes`.
    pub write_expected_bytes: bool,
    /// The run seed.
    pub seed: u64,
    /// The work of one parameter set, [`CASE_COST`] for the command. It sets
    /// how many sessions a set runs.
    pub work: u64,
    /// The most bytes of one session of a parameter set other than the
    /// defaults, [`MAX_SESSION_BYTES`] for the command.
    pub session_bytes: u64,
}

/// What a test found.
#[derive(Debug)]
pub struct Report {
    module: String,
    seed: u64,
    dir: PathBuf,
    scenarios: Vec<ScenarioReport>,
    failures: Vec<Failed>,
    warnings: Vec<Warning>,
    /// Findings of sessions that completed, which fail the test.
    errors: Vec<Warning>,
    skipped: Vec<Skipped>,
    notes: Vec<String>,
}

#[derive(Debug)]
struct ScenarioReport {
    name: String,
    sets: usize,
    sessions: u64,
    /// The mean payload of a session with the defaults.
    bytes: Option<u64>,
    /// How far that mean can be off by chance, see [`spread`].
    spread: f64,
    expected: Option<f64>,
    failed: bool,
}

#[derive(Debug)]
struct Failed {
    scenario: String,
    parameters: String,
    flow: String,
    side: Side,
    action: String,
    reason: Reason,
    waited: Option<String>,
    received: Option<usize>,
    head: Option<String>,
    message: String,
    hint: Option<String>,
    /// True when a run refuses the session for the size of a value and not
    /// for what the scenario does.
    bound: bool,
    /// True when the session passes with longer timeouts.
    late: bool,
    failed_sessions: u64,
    sessions: u64,
    also: Vec<String>,
}

#[derive(Debug)]
struct Warning {
    kind: &'static str,
    scenario: String,
    message: String,
}

#[derive(Debug)]
struct Skipped {
    scenario: Option<String>,
    parameters: Option<String>,
    reason: String,
}

/// Bytes that one side of a flow sent and the other side never read.
#[derive(Debug)]
struct Unread {
    flow: String,
    writer: usize,
    udp: bool,
    count: usize,
    head: Vec<u8>,
    sessions: u64,
    parameters: String,
}

/// A module as the loader of a run sees it.
struct Loaded {
    name: String,
    doc: Yaml,
    manifest_text: String,
    engine: Engine,
    scenarios: Vec<Scenario>,
}

fn chain(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut cause = e.source();
    while let Some(c) = cause {
        let text = c.to_string();
        if !out.contains(&text) {
            let _ = write!(out, ": {text}");
        }
        cause = c.source();
    }
    out
}

/// Loads the module at `dir` with the functions of a run.
fn load(options: &Options, notes: &mut Vec<String>) -> Result<Loaded, String> {
    let label = options.dir.display().to_string();
    let fail = |e: ModuleError| chain(&e);
    let source = read_module(&label, &options.dir).map_err(fail)?;
    let manifest = source.manifest;
    let name = manifest.name.clone();
    let doc: Yaml = serde_norway::from_str(&source.manifest_text).unwrap_or(Yaml::Null);
    let mut extensions = None;
    let extended =
        match load_extension(&name, &manifest, source.extension, &mut extensions).map_err(fail)? {
            true => vec![name.clone()],
            false => Vec::new(),
        };
    let mut set = ModuleSet::default();
    for required in &manifest.requires {
        let path = options.modules.join(required).join("manifest.yaml");
        set.insert(fps_flow::Manifest::load(&path).map_err(|e| chain(&e))?);
    }
    let listed_scenarios = manifest.scenarios.clone();
    set.insert(manifest.clone());
    let mut run_set = ModuleSet::default();
    run_set.insert(manifest);
    let listed = [ModuleRef {
        name: name.clone(),
        ..ModuleRef::default()
    }];
    let functions =
        NativeFunctions::for_modules(&run_set, &listed, &options.modules, &extended, notes)
            .map_err(fail)?;
    let mut scenarios = Vec::new();
    for file in &listed_scenarios {
        let path = options.dir.join(file);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let scenario = serde_norway::from_str::<Yaml>(&text)
            .ok()
            .and_then(|y| y.get("scenario").and_then(Yaml::as_str).map(str::to_owned))
            .unwrap_or_default();
        scenarios
            .push(compile_source(&format!("{name}/{scenario}"), &name, &text, &set).map_err(fail)?);
    }
    Ok(Loaded {
        name,
        doc,
        manifest_text: source.manifest_text,
        engine: Engine {
            functions,
            extensions: extensions.map(Arc::new),
            tls: None,
        },
        scenarios,
    })
}

/// One set of parameters.
#[derive(Debug, Clone)]
struct Set {
    params: BTreeMap<String, Json>,
    label: String,
}

impl Set {
    fn new(params: BTreeMap<String, Json>) -> Self {
        let label = if params.is_empty() {
            "defaults".to_owned()
        } else {
            params
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        Set { params, label }
    }
}

fn var_int(scenario: &Scenario, name: &str) -> Option<i64> {
    match scenario.vars.get(name) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    }
}

/// The name of the other end of a `min` and `max` pair, and true when `name`
/// is the lower end.
fn partner(name: &str) -> Option<(String, bool)> {
    let parts: Vec<&str> = name.split('_').collect();
    let at = parts.iter().position(|p| *p == "min" || *p == "max")?;
    let lower = parts[at] == "min";
    let mut other = parts.clone();
    other[at] = if lower { "max" } else { "min" };
    Some((other.join("_"), lower))
}

/// The parameter sets of one scenario, the defaults first, and the values that
/// are too large to run.
fn sets(doc: &Yaml, scenario: &Scenario) -> (Vec<Set>, Vec<(String, i64)>) {
    let mut sets = vec![Set::new(BTreeMap::new())];
    let mut large = Vec::new();
    let properties = doc
        .get("parameters")
        .and_then(|p| p.get("properties"))
        .and_then(Yaml::as_mapping);
    for (name, spec) in properties.into_iter().flatten() {
        let Some(name) = name.as_str() else { continue };
        let integer = spec.get("type").and_then(Yaml::as_str) == Some("integer");
        if !integer || !scenario.vars.contains_key(name) {
            continue;
        }
        let number = |key: &str| spec.get(key).and_then(Yaml::as_i64);
        let used = var_int(scenario, name);
        let default = number("default").or(used).unwrap_or(1);
        let values: Vec<i64> = match spec.get("enum").and_then(Yaml::as_sequence) {
            Some(all) => all.iter().filter_map(Yaml::as_i64).collect(),
            None => {
                let low = number("minimum").unwrap_or(default.min(1));
                let high = number("maximum").unwrap_or(default.max(1).saturating_mul(10));
                vec![low, low.saturating_add(1).min(high), default, high]
            }
        };
        let mut seen = BTreeSet::new();
        for value in values {
            if Some(value) == used || !seen.insert(value) {
                continue;
            }
            if value > VALUE_BOUND {
                large.push((name.to_owned(), value));
                continue;
            }
            let mut params = BTreeMap::from([(name.to_owned(), Json::from(value))]);
            if let Some((other, lower)) = partner(name) {
                let crosses = var_int(scenario, &other).is_some_and(|o| {
                    if lower {
                        value > o
                    } else {
                        value < o
                    }
                });
                if crosses {
                    params.insert(other, Json::from(value));
                }
            }
            sets.push(Set::new(params));
        }
    }
    (sets, large)
}

/// What one session gave.
struct Ran {
    result: Result<(), InstanceError>,
    records: Vec<SideRecord>,
    net: Net,
    /// The message of a panic in a module function, which ended the session.
    panic: Option<String>,
}

impl Ran {
    /// The payload of the session, both directions together.
    fn payload(&self) -> u64 {
        self.records.iter().map(|r| r.stats.bytes_tx).sum()
    }
}

/// What every session of a module needs.
struct Runner<'a> {
    engine: &'a Engine,
    filler: Filler,
    seed: u64,
}

impl Runner<'_> {
    async fn session(
        &self,
        scenario: &Arc<Scenario>,
        id: u64,
        exact: bool,
        record: bool,
        most: u64,
    ) -> Ran {
        let net = Net::shared(record, most);
        let mut env = Env::new(
            self.engine,
            Arc::clone(scenario),
            Arc::clone(&net),
            self.seed,
            id,
            exact,
        );
        let mut instance = ScenarioInstance::new(
            scenario,
            InstanceConfig {
                sides: Sides::Both,
                run_seed: self.seed,
                first_session_id: id,
                limits: Limits::default(),
            },
        );
        instance.set_detail_budget(Arc::new(DetailBudget::new(u32::MAX)));
        let ended =
            unpanicked(instance.run(&mut env, &self.filler, tokio::time::sleep(STUCK))).await;
        let (result, panic) = match ended {
            Ok(result) => (result, None),
            Err(message) => (Ok(()), Some(message)),
        };
        env.finish();
        let records = instance.records().to_vec();
        let net = std::mem::take(
            &mut *net
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        Ran {
            result,
            records,
            net,
            panic,
        }
    }
}

/// The output of `future`, or the message of the panic that ended it. A native
/// function of a module can panic, and the report names the module's fault.
async fn unpanicked<F: Future>(future: F) -> Result<F::Output, String> {
    let mut future = std::pin::pin!(future);
    poll_fn(
        |cx| match catch_unwind(AssertUnwindSafe(|| future.as_mut().poll(cx))) {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(value)) => Poll::Ready(Ok(value)),
            Err(panic) => Poll::Ready(Err(panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_default())),
        },
    )
    .await
}

/// The failure of a session that a panic ended.
fn panicked(scenario: &Scenario, message: &str) -> Failed {
    Failed {
        scenario: scenario.name.clone(),
        parameters: String::new(),
        flow: "unknown".to_owned(),
        side: Side::Client,
        action: "a module function".to_owned(),
        reason: Reason::Aborted,
        waited: None,
        received: None,
        head: None,
        message: format!("a module function panicked: {message}"),
        hint: None,
        bound: false,
        late: false,
        failed_sessions: 1,
        sessions: 0,
        also: Vec::new(),
    }
}

/// Runs the futures together and returns their results in order.
async fn together<'a, T>(mut all: Vec<Pin<Box<dyn Future<Output = T> + 'a>>>) -> Vec<T> {
    let mut done: Vec<Option<T>> = all.iter().map(|_| None).collect();
    poll_fn(|cx| {
        for (future, slot) in all.iter_mut().zip(&mut done) {
            if slot.is_none() {
                if let Poll::Ready(value) = future.as_mut().poll(cx) {
                    *slot = Some(value);
                }
            }
        }
        if done.iter().all(Option::is_some) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    done.into_iter().flatten().collect()
}

/// The first session id of the sessions of one parameter set. It depends on
/// the names only, so `--scenario` repeats the same sessions.
fn first_id(scenario: &str, set: &str) -> u64 {
    let digest = Sha256::digest(format!("{scenario}\0{set}").as_bytes());
    u64::from(u32::from_le_bytes([
        digest[0], digest[1], digest[2], digest[3],
    ])) << 32
}

fn escape(bytes: &[u8]) -> String {
    format!("\"{}\"", bytes.escape_ascii())
}

fn waited_text(waited: &Waited) -> String {
    match waited {
        Waited::Pattern(p) => format!("pattern {}", escape(p)),
        Waited::Bytes(n) => format!("bytes {n}"),
        Waited::MinBytes(n) => format!("min_bytes {n}"),
    }
}

fn action_text(detail: &FailureDetail) -> String {
    let at = detail.location().to_string();
    let at = at
        .split_once(&format!(": {}: ", side_name(detail.side)))
        .map_or(at.as_str(), |(_, a)| a)
        .to_owned();
    if at.ends_with(detail.action_type) || at.ends_with("transport") {
        at
    } else {
        format!("{at}: {}", detail.action_type)
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Client => "client",
        Side::Server => "server",
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Client => Side::Server,
        Side::Server => Side::Client,
    }
}

/// The record of the side that failed the session.
fn failed_record<'r>(ran: &'r Ran, error: &InstanceError) -> Option<&'r SideRecord> {
    ran.records.iter().find(|r| {
        r.flow == error.failure.flow && r.side == error.failure.side && r.detail.is_some()
    })
}

/// True when the other side of the flow of `record` completed before it.
fn peer_had_ended(ran: &Ran, record: &SideRecord) -> bool {
    ran.records
        .iter()
        .take_while(|r| !std::ptr::eq(*r, record))
        .any(|r| r.flow == record.flow && r.session_id == record.session_id && r.failed.is_none())
}

fn ended_sentence(side: Side) -> String {
    format!(
        "The {} of this flow had already ended, so nothing more could come: it sends less than the {} expects.",
        side_name(other(side)),
        side_name(side)
    )
}

/// The hint of a session that passes with longer timeouts.
const LATE: &str =
    "The data came after the timeout: the other side sends it later than timeout_ms allows.";

/// Late data in at most one session of this many is a warning.
const LATE_SHARE: u64 = 100;

/// The usual cause of an `expect` that got too little, when the session shows
/// it.
async fn hint(
    runner: &Runner<'_>,
    scenario: &Arc<Scenario>,
    ran: &Ran,
    record: &SideRecord,
    reason: Reason,
    id: u64,
    exact: bool,
) -> Option<String> {
    let detail = record.detail.as_deref()?;
    let side = record.side;
    match &detail.cause {
        Cause::Open { port, .. } if side == Side::Server => {
            let connected: Vec<String> = ran.net.connects.iter().map(u16::to_string).collect();
            return Some(format!(
                "No client connected to port {port}; the connects of this session went to: {}.",
                if connected.is_empty() {
                    "none".to_owned()
                } else {
                    connected.join(", ")
                }
            ));
        }
        Cause::Expect { .. } => {}
        _ => return None,
    }
    if peer_had_ended(ran, record) {
        return Some(ended_sentence(side));
    }
    if reason == Reason::PeerClosed {
        return Some(format!(
            "The {} closed the connection first: it sends less than the {} expects.",
            side_name(other(side)),
            side_name(side)
        ));
    }
    if reason != Reason::ExpectTimeout {
        return None;
    }
    // The peer still ran. With longer timeouts on this side, the same session
    // shows what the peer does.
    let mut patient = Scenario::clone(scenario);
    for flow in patient.flows.iter_mut().filter(|f| f.id == record.flow) {
        let program = match side {
            Side::Client => Some(&mut flow.client),
            Side::Server => flow.server.as_mut(),
        };
        for op in program.into_iter().flat_map(|p| p.ops.iter_mut()) {
            if let Op::Expect { timeout, .. } = op {
                *timeout = *timeout * 4 + Duration::from_secs(600);
            }
        }
    }
    let patient = Arc::new(patient);
    let again = runner
        .session(&patient, id, exact, false, MAX_SESSION_BYTES)
        .await;
    let Err(error) = &again.result else {
        return Some(LATE.to_owned());
    };
    let next = failed_record(&again, error)?;
    let peer = next.detail.as_deref()?;
    if next.side == side {
        return peer_had_ended(&again, next).then(|| ended_sentence(side));
    }
    let mine = match &detail.cause {
        Cause::Expect { waited, .. } => waited_text(waited),
        _ => return None,
    };
    let theirs = match &peer.cause {
        Cause::Expect { waited, .. } => format!("for {}", waited_text(waited)),
        Cause::Open { port, .. } => format!("for a connection to port {port}"),
        _ => return None,
    };
    Some(format!(
        "Both sides wait: the {} at {} for {mine}, and the {} of flow '{}' at {} {theirs}. Neither sends what the other expects.",
        side_name(side),
        action_text(detail),
        side_name(next.side),
        next.flow,
        action_text(peer),
    ))
}

/// True for a failure that a limit causes: a module function that refuses its
/// argument, or an `expect pattern` that buffered more than a run keeps.
fn is_bound(kind: &FailureKind) -> bool {
    matches!(
        kind,
        FailureKind::PatternOverflow { .. }
            | FailureKind::Render {
                source: TemplateError::Function {
                    kind: FnErrorKind::InvalidArgument,
                    ..
                },
            }
    )
}

/// Describes the failure of one session.
async fn describe(
    runner: &Runner<'_>,
    scenario: &Arc<Scenario>,
    ran: &Ran,
    id: u64,
    exact: bool,
) -> Option<Failed> {
    let error = ran.result.as_ref().err()?;
    let failure = &error.failure;
    let record = failed_record(ran, error);
    let mut out = Failed {
        scenario: scenario.name.clone(),
        parameters: String::new(),
        flow: failure.flow.clone(),
        side: failure.side,
        action: format!(
            "action {}: {}",
            failure.action_index + 1,
            failure.action_type
        ),
        reason: failure.reason,
        waited: None,
        received: None,
        head: None,
        message: chain(failure.kind.as_ref()),
        hint: None,
        bound: is_bound(&failure.kind),
        late: false,
        failed_sessions: 1,
        sessions: 0,
        also: Vec::new(),
    };
    if failure.reason == Reason::Aborted {
        out.message =
            "no side made progress: both sides block in a send, or a loop never ends".to_owned();
    }
    if let Some(record) = record {
        if let Some(detail) = record.detail.as_deref() {
            out.action = action_text(detail);
            if let Cause::Expect {
                waited,
                received,
                head,
            } = &detail.cause
            {
                out.waited = Some(waited_text(waited));
                out.received = Some(*received);
                out.head = Some(escape(head));
            }
        }
        out.hint = hint(runner, scenario, ran, record, failure.reason, id, exact).await;
        out.late = out.hint.as_deref() == Some(LATE);
    }
    Some(out)
}

/// What the sessions of one parameter set gave.
#[derive(Default)]
struct SetResult {
    sessions: u64,
    /// The failures, one for each place and reason.
    failures: Vec<Failed>,
    /// The payload of each session that passed.
    payload: Vec<u64>,
    over_limit: bool,
}

/// How many sessions a set runs, and how many at a time, after its first one.
fn plan_sessions(first: &Ran, tls: bool, defaults: bool, work: u64) -> (u64, u64) {
    let payload = first.payload();
    let cost = payload + 512 * first.net.messages + SESSION_COST + if tls { TLS_COST } else { 0 };
    let least = if defaults { BATCH } else { 1 };
    let count = (work / cost).clamp(least, MAX_SESSIONS);
    let batch = (BATCH_BYTES / payload.max(1)).clamp(1, BATCH);
    (count, batch)
}

/// Notes what the other side of a connection never read.
fn unread(all: &mut Vec<Unread>, ran: &Ran, set: &str, notes: &mut BTreeSet<String>) {
    for conn in &ran.net.conns {
        let mut seen = Vec::new();
        for (writer, direction) in conn.dir.iter().enumerate() {
            let count: usize = if conn.udp {
                direction.datagrams.iter().sum()
            } else {
                direction.unread.len()
            };
            if conn.takes_all[1 - writer] {
                notes.insert(format!(
                    "flow '{}': the {} reads with expect min_bytes, which takes whatever has arrived, so a reply that is too long cannot be found there",
                    conn.flow,
                    ["client", "server"][1 - writer]
                ));
            } else if count > 0 {
                seen.push((writer, count));
            }
        }
        for (writer, count) in seen {
            let found = all
                .iter_mut()
                .find(|u| u.flow == conn.flow && u.writer == writer);
            match found {
                Some(u) => u.sessions += 1,
                None => {
                    let bytes = &conn.dir[writer].unread;
                    let skip = bytes.len() - count.min(bytes.len());
                    all.push(Unread {
                        flow: conn.flow.clone(),
                        writer,
                        udp: conn.udp,
                        count,
                        head: bytes.iter().skip(skip).take(32).copied().collect(),
                        sessions: 1,
                        parameters: set.to_owned(),
                    });
                }
            }
        }
    }
}

/// True when the last read of the `reader` side of `flow` (0 is the client) is
/// a pattern that ends in the middle of a line, and only `delay` and `close`
/// follow. Such a side looks for a marker, such as a status code, and hangs up
/// without reading the rest.
fn hangs_up(scenario: &Scenario, flow: &str, reader: usize) -> bool {
    let program = scenario
        .flows
        .iter()
        .find(|f| f.id == flow)
        .and_then(|f| match reader {
            0 => Some(&f.client),
            _ => f.server.as_ref(),
        });
    let last = program.and_then(|p| {
        p.ops
            .iter()
            .rev()
            .find(|op| !matches!(op, Op::Close(_) | Op::Delay(_)))
    });
    matches!(last, Some(Op::Expect { rule: StopRule::Pattern(p), .. }) if !p.ends_with(b"\n"))
}

/// Writes the bytes of one session.
fn write_transcript(dir: &Path, scenario: &str, net: &Net) -> Result<(), String> {
    let fail = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
    let file = |name: &str| -> String {
        name.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    let names: Vec<String> = net
        .conns
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let same = |other: &&net::Conn| other.flow == c.flow;
            let mut name = format!("{}.{}", file(scenario), file(&c.flow));
            if net.conns.iter().filter(same).count() > 1 {
                let _ = write!(name, ".{}", net.conns[..i].iter().filter(same).count() + 1);
            }
            name
        })
        .collect();
    for (conn, name) in net.conns.iter().zip(&names) {
        for (side, direction) in ["client-to-server", "server-to-client"].iter().enumerate() {
            let path = dir.join(format!("{name}.{direction}.bin"));
            std::fs::write(&path, &conn.dir[side].transcript).map_err(|e| fail(&path, e))?;
        }
    }
    let mut order = String::new();
    for (n, sent) in net.sends.iter().enumerate() {
        let shown = &sent.bytes[..sent.bytes.len().min(96)];
        let _ = writeln!(
            order,
            "{} {} {} {} bytes {}{}",
            n + 1,
            names.get(sent.conn).map_or("?", String::as_str),
            ["client", "server"][sent.side],
            sent.bytes.len(),
            escape(shown),
            if shown.len() < sent.bytes.len() {
                "..."
            } else {
                ""
            }
        );
    }
    let path = dir.join(format!("{}.sends.txt", file(scenario)));
    std::fs::write(&path, order).map_err(|e| fail(&path, e))
}

/// Puts `value` in place of the number of `expected_bytes.<scenario>` and
/// leaves every other byte of the text.
fn set_expected_bytes(text: &str, scenario: &str, value: u64) -> Option<String> {
    let line = line_of(text, &format!("/expected_bytes/{scenario}"))?;
    let start: usize = text
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    let rest = &text[start..];
    // The key ends at a colon, and a flow mapping holds several on one line.
    let key = [
        format!("{scenario}:"),
        format!("\"{scenario}\":"),
        format!("'{scenario}':"),
    ]
    .iter()
    .filter_map(|k| {
        rest.match_indices(k.as_str())
            .find(|(i, _)| {
                !rest[..*i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
            })
            .map(|(i, _)| i + k.len())
    })
    .min()?;
    let from = key + rest[key..].find(|c: char| !c.is_whitespace())?;
    let to = from
        + rest[from..]
            .find(|c: char| c.is_whitespace() || c == ',' || c == '}' || c == '#')
            .unwrap_or(rest.len() - from);
    let (from, to) = (start + from, start + to);
    text[from..to].parse::<f64>().ok()?;
    Some(format!("{}{value}{}", &text[..from], &text[to..]))
}

/// Runs the test. An `Err` says why nothing could run.
///
/// The caller has checked the module with [`crate::check::check_module`].
pub fn run(options: &Options) -> Result<Report, String> {
    let mut report = Report {
        module: String::new(),
        seed: options.seed,
        dir: options.dir.clone(),
        scenarios: Vec::new(),
        failures: Vec::new(),
        warnings: Vec::new(),
        errors: Vec::new(),
        skipped: Vec::new(),
        notes: Vec::new(),
    };
    let mut loaded = load(options, &mut report.notes)?;
    report.module = loaded.name.clone();
    if let Some(wanted) = &options.scenario {
        let names: Vec<&str> = loaded.scenarios.iter().map(|s| s.name.as_str()).collect();
        if !names.contains(&wanted.as_str()) {
            return Err(format!(
                "module {} has no scenario {wanted}; it has: {}",
                loaded.name,
                names.join(", ")
            ));
        }
        loaded.scenarios.retain(|s| &s.name == wanted);
    }
    if loaded.scenarios.is_empty() {
        report.skipped.push(Skipped {
            scenario: None,
            parameters: None,
            reason: "the module lists no scenario, so there is nothing to run".to_owned(),
        });
    }
    let needs = crate::tls::scan(loaded.scenarios.iter().map(|s| (s.name.as_str(), s)))
        .map_err(|e| chain(&e))?;
    loaded.engine.tls =
        crate::tls::build(options.seed, &needs, &KeyTap::new()).map_err(|e| chain(&e))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .map_err(|e| format!("start the async runtime: {e}"))?;
    let runner = Runner {
        engine: &loaded.engine,
        filler: Filler::new(options.seed),
        seed: options.seed,
    };
    let mut manifest = loaded.manifest_text.clone();
    for scenario in &loaded.scenarios {
        runtime.block_on(one(&runner, options, &loaded.doc, scenario, &mut report))?;
        let Some(done) = report.scenarios.last() else {
            continue;
        };
        if done.name != scenario.name || done.failed {
            continue;
        }
        let (Some(bytes), Some(expected)) = (done.bytes, done.expected) else {
            continue;
        };
        #[allow(clippy::cast_precision_loss)]
        let measured = bytes as f64;
        if (measured - expected).abs()
            <= (BYTES_TOLERANCE * measured).max(done.spread.min(SPREAD_LIMIT * measured))
        {
            continue;
        }
        let mut message = format!(
            "expected_bytes.{} is {expected}, and a session with the defaults moves {bytes} bytes",
            scenario.name
        );
        if options.write_expected_bytes {
            match set_expected_bytes(&manifest, &scenario.name, bytes) {
                Some(text) => {
                    manifest = text;
                    message.push_str("; wrote the measured figure into manifest.yaml");
                }
                None => message.push_str("; could not find the number to replace"),
            }
        }
        report.warnings.push(Warning {
            kind: "expected-bytes",
            scenario: scenario.name.clone(),
            message,
        });
    }
    if manifest != loaded.manifest_text {
        let path = options.dir.join("manifest.yaml");
        std::fs::write(&path, manifest).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(report)
}

/// Returns how far the mean of `payload` can be from the mean of very many
/// sessions by chance, as three standard errors. A scenario that draws its
/// sizes has such a spread, and one that moves the same bytes each time has
/// none.
#[allow(clippy::cast_precision_loss)]
fn spread(payload: &[u64]) -> f64 {
    let n = payload.len() as f64;
    if n < 2.0 {
        return 0.0;
    }
    let mean = payload.iter().map(|b| *b as f64).sum::<f64>() / n;
    let squares = payload.iter().map(|b| (*b as f64 - mean).powi(2));
    3.0 * (squares.sum::<f64>() / (n - 1.0) / n).sqrt()
}

/// Runs every parameter set of one scenario.
async fn one(
    runner: &Runner<'_>,
    options: &Options,
    doc: &Yaml,
    scenario: &Scenario,
    report: &mut Report,
) -> Result<(), String> {
    let name = scenario.name.clone();
    let mut skip = |parameters: Option<String>, reason: String| {
        report.skipped.push(Skipped {
            scenario: Some(name.clone()),
            parameters,
            reason,
        });
    };
    if let Some(flow) = scenario.flows.iter().find(|f| f.server.is_none()) {
        skip(
            None,
            format!(
                "flow '{}' has no server side, so nothing answers it in memory",
                flow.id
            ),
        );
        return Ok(());
    }
    let (sets, large) = sets(doc, scenario);
    for (parameter, value) in large {
        skip(
            Some(format!("{parameter}={value}")),
            format!(
                "the value is above {VALUE_BOUND}, the largest that the test runs: messages of such a size take minutes and much memory"
            ),
        );
    }
    let mut summary = ScenarioReport {
        name: name.clone(),
        sets: 0,
        sessions: 0,
        bytes: None,
        spread: 0.0,
        expected: doc
            .get("expected_bytes")
            .and_then(|e| e.get(name.as_str()))
            .and_then(Yaml::as_f64),
        failed: false,
    };
    let mut failures: Vec<Failed> = Vec::new();
    let mut bounds = Vec::new();
    let mut unread_bytes = Vec::new();
    let mut notes = BTreeSet::new();
    for set in &sets {
        let defaults = set.params.is_empty();
        let reference = format!("{}/{name}", report.module);
        let folded = with_params(&reference, scenario, &set.params).and_then(|s| {
            check_flows(&reference, &s).map_err(|e| ModuleError::Settings {
                module: report.module.clone(),
                reason: e.to_string(),
            })?;
            Ok(s)
        });
        let folded = match folded {
            Ok(s) => Arc::new(s),
            Err(e) => {
                skip(
                    Some(set.label.clone()),
                    format!("a run refuses this value: {}", chain(&e)),
                );
                continue;
            }
        };
        let tls = folded.flows.iter().any(|f| {
            f.l4 == L4::Tcp && f.client.ops.iter().any(|o| matches!(o, Op::UpgradeTls(_)))
        });
        let base = first_id(&name, &set.label);
        let mut result = SetResult::default();
        let record = defaults && options.transcript.is_some();
        let most = if defaults {
            MAX_SESSION_BYTES
        } else {
            options.session_bytes
        };
        let first = runner.session(&folded, base, true, record, most).await;
        if let (true, Some(dir)) = (record, &options.transcript) {
            write_transcript(dir, &name, &first.net)?;
        }
        let (count, batch) = plan_sessions(&first, tls, defaults, options.work);
        let mut ran = vec![(base, true, first)];
        let mut next = 1;
        loop {
            for (id, exact, session) in ran {
                result.sessions += 1;
                if let Some(message) = &session.panic {
                    match result.failures.iter_mut().find(|f| f.flow == "unknown") {
                        Some(f) => f.failed_sessions += 1,
                        None => result.failures.push(panicked(&folded, message)),
                    }
                } else if session.net.over_limit {
                    result.over_limit = true;
                } else if session.result.is_ok() {
                    result.payload.push(session.payload());
                    unread(&mut unread_bytes, &session, &set.label, &mut notes);
                } else {
                    let place = session
                        .result
                        .as_ref()
                        .err()
                        .map(|e| (e.failure.flow.clone(), e.failure.side, e.failure.reason));
                    let known = result.failures.iter_mut().find(|f| {
                        place
                            .as_ref()
                            .is_some_and(|p| p.0 == f.flow && p.1 == f.side && p.2 == f.reason)
                    });
                    match known {
                        Some(f) => f.failed_sessions += 1,
                        None => result
                            .failures
                            .extend(describe(runner, &folded, &session, id, exact).await),
                    }
                }
            }
            if next >= count || result.over_limit {
                break;
            }
            let end = count.min(next + batch);
            let ids: Vec<(u64, bool)> =
                (next..end).map(|i| (base + (i << 16), i < BATCH)).collect();
            let futures = ids
                .iter()
                .map(|&(id, exact)| {
                    let folded = &folded;
                    Box::pin(async move { runner.session(folded, id, exact, false, most).await })
                        as Pin<Box<dyn Future<Output = Ran> + '_>>
                })
                .collect();
            ran = ids
                .iter()
                .zip(together(futures).await)
                .map(|(&(id, exact), r)| (id, exact, r))
                .collect();
            next = end;
        }
        if result.over_limit {
            skip(
                Some(set.label.clone()),
                format!(
                    "one session passed the limit of {} MiB or 200000 sends",
                    most >> 20
                ),
            );
            if result.failures.is_empty() {
                continue;
            }
        }
        summary.sets += 1;
        summary.sessions += result.sessions;
        if defaults && !result.payload.is_empty() {
            summary.bytes = Some(result.payload.iter().sum::<u64>() / result.payload.len() as u64);
            summary.spread = spread(&result.payload);
        }
        for mut failure in result.failures {
            // The defaults pass, so only the value of this set meets a limit.
            // That is a bound to narrow in the manifest, not a wrong scenario.
            if failure.bound && !defaults {
                bounds.push(Warning {
                    kind: "parameter-bound",
                    scenario: name.clone(),
                    message: format!(
                        "a run with {} fails, in {} of {} sessions, at flow '{}', {}, {}: {}. Narrow minimum or maximum of the manifest, or say in the description which parameters go together",
                        set.label,
                        failure.failed_sessions,
                        result.sessions,
                        failure.flow,
                        side_name(failure.side),
                        failure.action,
                        failure.message
                    ),
                });
                continue;
            }
            // A few sessions whose delay draws pass a timeout: a run fails the
            // same share of them.
            if failure.late && failure.failed_sessions * LATE_SHARE <= result.sessions {
                bounds.push(Warning {
                    kind: "late-data",
                    scenario: name.clone(),
                    message: format!(
                        "{} of {} sessions with {} fail with {}, at flow '{}', {}, {}, and pass with longer timeouts: a delay of the other side can pass timeout_ms. Raise the timeout or bound the delay",
                        failure.failed_sessions,
                        result.sessions,
                        set.label,
                        failure.reason,
                        failure.flow,
                        side_name(failure.side),
                        failure.action
                    ),
                });
                continue;
            }
            summary.failed = true;
            let known = failures.iter_mut().find(|f| {
                f.flow == failure.flow
                    && f.side == failure.side
                    && f.action == failure.action
                    && f.reason == failure.reason
            });
            match known {
                Some(f) => f.also.push(set.label.clone()),
                None => {
                    failure.parameters = set.label.clone();
                    failure.sessions = result.sessions;
                    failures.push(failure);
                }
            }
        }
        // Every other set would fail in the same way.
        if defaults && summary.failed {
            skip(
                None,
                "the other parameter sets did not run, because the defaults fail".to_owned(),
            );
            break;
        }
    }
    for u in unread_bytes {
        let hang_up = hangs_up(scenario, &u.flow, 1 - u.writer);
        let kind = if u.udp { "datagram bytes" } else { "bytes" };
        let finding = Warning {
            kind: "unread-bytes",
            scenario: name.clone(),
            message: format!(
                "flow '{}': the {} sent {} {kind} that the {} never read, starting {} (in {} sessions, first with {}): a message is longer than the other side expects{}",
                u.flow,
                ["client", "server"][u.writer],
                u.count,
                ["client", "server"][1 - u.writer],
                escape(&u.head),
                u.sessions,
                u.parameters,
                if hang_up {
                    ". The reader stopped in the middle of a line, at a marker, and hung up, so this can be meant"
                } else {
                    ""
                }
            ),
        };
        if hang_up {
            report.warnings.push(finding);
        } else {
            summary.failed = true;
            report.errors.push(finding);
        }
    }
    report.warnings.extend(bounds);
    for note in notes {
        if !report.notes.contains(&note) {
            report.notes.push(note);
        }
    }
    report.failures.extend(failures);
    report.scenarios.push(summary);
    Ok(())
}

/// What the report says about the reach of a pass.
const ONE_AUTHOR: &str = "Both sides of a scenario have one author, so a pass does not prove the protocol. A length in a header that no expect reads by can be wrong and pass. A capture of a run and a protocol decoder, such as tshark, find that.";

impl Report {
    /// True when a session failed.
    pub fn failed(&self) -> bool {
        !self.failures.is_empty() || !self.errors.is_empty()
    }

    /// The report for people. The last line says what was run.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "seed {}", self.seed);
        for s in &self.scenarios {
            let bytes = s
                .bytes
                .map_or(String::new(), |b| format!(", {b} bytes per session"));
            let _ = writeln!(
                out,
                "{}: scenario {}: {} parameter sets, {} sessions{bytes}",
                if s.failed { "FAIL" } else { "ok" },
                s.name,
                s.sets,
                s.sessions
            );
        }
        for f in &self.failures {
            let _ = writeln!(
                out,
                "\nfailure: scenario {}, {}: {} of {} sessions failed with {}\n  flow '{}', {}, {}",
                f.scenario,
                f.parameters,
                f.failed_sessions,
                f.sessions,
                f.reason,
                f.flow,
                side_name(f.side),
                f.action
            );
            match (&f.waited, f.received, &f.head) {
                (Some(waited), Some(received), Some(head)) => {
                    let _ = writeln!(
                        out,
                        "  waited for {waited}; {received} bytes came, starting {head}"
                    );
                }
                _ => {
                    let _ = writeln!(out, "  {}", f.message);
                }
            }
            if let Some(hint) = &f.hint {
                let _ = writeln!(out, "  {hint}");
            }
            if !f.also.is_empty() {
                let _ = writeln!(out, "  the same place fails with: {}", f.also.join("; "));
            }
            let _ = writeln!(
                out,
                "  repeat: fps-agent module test {} --scenario {} --seed {}",
                self.dir.display(),
                f.scenario,
                self.seed
            );
        }
        for e in &self.errors {
            let _ = writeln!(
                out,
                "error[{}]: scenario {}: {}",
                e.kind, e.scenario, e.message
            );
        }
        for w in &self.warnings {
            let _ = writeln!(
                out,
                "warning[{}]: scenario {}: {}",
                w.kind, w.scenario, w.message
            );
        }
        for s in &self.skipped {
            let scenario = s
                .scenario
                .as_ref()
                .map_or(String::new(), |n| format!("scenario {n}"));
            let parameters = s
                .parameters
                .as_ref()
                .map_or(String::new(), |p| format!(", {p}"));
            let colon = if scenario.is_empty() { "" } else { ": " };
            let _ = writeln!(out, "skipped: {scenario}{parameters}{colon}{}", s.reason);
        }
        for note in &self.notes {
            let _ = writeln!(out, "note: {note}");
        }
        let _ = writeln!(out, "note: {ONE_AUTHOR}");
        let sets: usize = self.scenarios.iter().map(|s| s.sets).sum();
        let sessions: u64 = self.scenarios.iter().map(|s| s.sessions).sum();
        let verdict = if self.failed() {
            format!(
                "FAILED, {} failures, {} errors",
                self.failures.len(),
                self.errors.len()
            )
        } else {
            "passed".to_owned()
        };
        let _ = writeln!(
            out,
            "{verdict}: ran {} scenarios of module {} with {sets} parameter sets, {sessions} sessions, client against server in memory, {} warnings, {} skipped",
            self.scenarios.len(),
            self.module,
            self.warnings.len(),
            self.skipped.len()
        );
        out
    }

    /// The report for programs.
    pub fn json(&self) -> Json {
        json!({
            "passed": !self.failed(),
            "module": self.module,
            "seed": self.seed,
            "scenarios": self.scenarios.iter().map(|s| json!({
                "name": s.name,
                "passed": !s.failed,
                "parameter_sets": s.sets,
                "sessions": s.sessions,
                "bytes_per_session": s.bytes,
                "expected_bytes": s.expected,
            })).collect::<Vec<_>>(),
            "failures": self.failures.iter().map(|f| json!({
                "scenario": f.scenario,
                "parameters": f.parameters,
                "flow": f.flow,
                "side": side_name(f.side),
                "action": f.action,
                "reason": f.reason.as_str(),
                "waited": f.waited,
                "received": f.received,
                "head": f.head,
                "message": f.message,
                "hint": f.hint,
                "failed_sessions": f.failed_sessions,
                "sessions": f.sessions,
                "also": f.also,
            })).collect::<Vec<_>>(),
            "errors": self.errors.iter().map(|e| json!({
                "kind": e.kind,
                "scenario": e.scenario,
                "message": e.message,
            })).collect::<Vec<_>>(),
            "warnings": self.warnings.iter().map(|w| json!({
                "kind": w.kind,
                "scenario": w.scenario,
                "message": w.message,
            })).collect::<Vec<_>>(),
            "skipped": self.skipped.iter().map(|s| json!({
                "scenario": s.scenario,
                "parameters": s.parameters,
                "reason": s.reason,
            })).collect::<Vec<_>>(),
            "notes": self.notes,
            "one_author": ONE_AUTHOR,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scenario that draws its sizes gets no warning for a chance result,
    /// and one with fixed sizes keeps the tolerance.
    #[test]
    fn the_spread_is_that_of_the_mean() {
        assert_eq!(spread(&[]), 0.0);
        assert_eq!(spread(&[7]), 0.0);
        assert_eq!(spread(&[500; 40]), 0.0);
        // Mean 20, standard deviation 10.05 over 100 sessions.
        let half: Vec<u64> = [10, 30].repeat(50);
        assert!((spread(&half) - 3.015).abs() < 0.001, "{}", spread(&half));
    }

    #[test]
    fn only_the_number_of_the_scenario_changes() {
        let block = "# c\nexpected_bytes:\n  ab: 7 # kept\n  b: 5   # five\n";
        assert_eq!(
            set_expected_bytes(block, "b", 274).as_deref(),
            Some("# c\nexpected_bytes:\n  ab: 7 # kept\n  b: 274   # five\n")
        );
        let flow = "expected_bytes: { ab: 7, b: 5}\n";
        assert_eq!(
            set_expected_bytes(flow, "b", 274).as_deref(),
            Some("expected_bytes: { ab: 7, b: 274}\n")
        );
        assert_eq!(set_expected_bytes(flow, "c", 1), None);
    }
}
