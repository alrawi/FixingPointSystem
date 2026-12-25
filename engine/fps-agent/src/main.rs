// SPDX-License-Identifier: GPL-3.0-only
//! The `fps-agent` binary.
//!
//! The binary runs these commands.
//!
//! - `fps-agent capabilities [--root DIR]` detects the host capabilities and
//!   prints them, one fact per line.
//! - `fps-agent run --plan FILE --modules DIR [--side both|client|server]
//!   [--linger SECONDS]` (and, for a measurement on the AF_XDP backend,
//!   `--lane-spin-passes N`, `--lane-idle-sleep-us N`,
//!   `--lane-timer-slack-ns N`, `--tcp-backlog N`, `--tcp-rto-ms N`, `--lanes N`, each with today's value as its default,
//!   see [`fps_agent::backend::Tuning`]) runs a plan without a controller and prints one
//!   counter snapshot per second as JSON lines. It exits with
//!   [`EXIT_PASS`] when every criterion holds, [`EXIT_FAIL`] when one fails,
//!   and [`EXIT_ERROR`] on any error.
//! - `fps-agent connect --controller URI --agent-id ID --modules DIR
//!   [--redial-limit SECONDS]` serves a controller. It exits with
//!   [`EXIT_REDIAL`] when the dials fail for the redial limit, and with
//!   [`EXIT_ERROR`] on a failure that redialing cannot fix, such as an
//!   `UNAUTHENTICATED` answer or a failed TLS handshake. An `https://`
//!   controller needs `--cert-dir` and a CA, see [`fps_agent::identity`].
//!   `--backend kernel|af_xdp` forces the transport backend. A forced backend
//!   that the host cannot run ends the process with [`EXIT_ERROR`] before the
//!   agent dials, and the agent never falls back to the other backend
//!   (AGT-22, see [`fps_agent::select`]).
//! - `fps-agent module test DIR [--modules DIR] [--scenario NAME]
//!   [--transcript DIR] [--write-expected-bytes] [--seed N] [--json]` checks a
//!   module and then runs its scenarios, client against server, in memory
//!   (AGT-36, see [`fps_agent::module_test`]). It exits with [`EXIT_PASS`]
//!   when every session passes, [`EXIT_FAIL`] when one fails or the check
//!   finds an error, and [`EXIT_ERROR`] for a wrong command line.
//! - `fps-agent module check DIR [--modules DIR] [--json]` tells the author of
//!   a module what a run would refuse or get wrong, and `fps-agent module
//!   check --rules [--json]` prints its rules (AGT-35, see [`fps_agent::check`]).
//!   It exits with [`EXIT_PASS`] for a clean module or warnings, [`EXIT_FAIL`]
//!   for an error, and [`EXIT_ERROR`] for a wrong command line.
//!
//! On x86_64 Linux the binary allocates with jemalloc, with the decay times that
//! `.cargo/config.toml` fixes at build time, and on other targets with the
//! system allocator. `run` and `connect` say which in one line on standard error.
//!
//! `run` and `connect` refuse to start on a kernel older than Linux 6.3,
//! which lacks the `IP_LOCAL_PORT_RANGE` socket option.
#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use fps_agent::assemble::Sides;
use fps_agent::capabilities::{AfXdpSupport, HostCapabilities};
use fps_agent::check;
use fps_agent::identity::{parse_fingerprint, TlsConfig, TokenSource, DEFAULT_ENROLL_PORT};
use fps_agent::module_test;
use fps_agent::session::Config;
use fps_agent::session::SessionError;
use fps_agent::trust::{ModulePolicy, TrustStore};
use fps_agent::{detect, require_kernel, Outcome, RunOptions, SystemRoot};
use fps_backend_afxdp::BackendKind;

/// The allocator of the binary (AGT-33). The library, its tests, and the other
/// binaries keep the system allocator.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

const CHECK_USAGE: &str = "usage: fps-agent module check DIR [--modules DIR] [--json]
       fps-agent module check --rules [--json]
       fps-agent module test DIR [--modules DIR] [--scenario NAME] [--transcript DIR] [--write-expected-bytes] [--seed N] [--json]";

const USAGE: &str = "usage: fps-agent capabilities [--root DIR]
       fps-agent module check DIR [--modules DIR] [--json] | module check --rules [--json]
       fps-agent module test DIR [--modules DIR] [--scenario NAME] [--transcript DIR] [--write-expected-bytes] [--seed N] [--json]
       fps-agent run --plan FILE --modules DIR [--side both|client|server] [--linger SECONDS] [--keylog FILE] [--memory-limit auto|off|SIZE] [--module-trust-store FILE] [--dev-modules]
                      [--lane-spin-passes N] [--lane-idle-sleep-us N] [--lane-timer-slack-ns N] [--tcp-backlog N] [--tcp-rto-ms N] [--lanes N]   (settings for measurement, AF_XDP only)
       fps-agent connect --controller URI --agent-id ID --modules DIR [--root DIR] [--side both|client|server] [--backend kernel|af_xdp] [--label KEY=VALUE]... [--redial-limit SECONDS] [--capture-dir DIR] [--capture-retention SECONDS] [--memory-limit auto|off|SIZE]
                          [--module-trust-store FILE] [--dev-modules]
                          [--cert-dir DIR [--tls-ca FILE] [--tls-ca-sha256 HEX] [--enroll-address HOST:PORT]
                           [--enroll-token-file FILE | --enroll-token-env NAME]]   (https:// controllers)";

/// The exit code of a run whose criteria hold.
const EXIT_PASS: u8 = 0;
/// The exit code of a run with a failed criterion.
const EXIT_FAIL: u8 = 1;
/// The exit code of a usage error, an invalid plan or module, or a failed
/// worker.
const EXIT_ERROR: u8 = 2;
/// The exit code of an agent that gave up redialing the controller.
const EXIT_REDIAL: u8 = 3;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("module") {
        return module(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("run") {
        return run(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("connect") {
        return connect(&args[1..]);
    }
    let root = match parse_args(&args) {
        Ok(root) => root,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(EXIT_ERROR);
        }
    };
    match detect(&root) {
        Ok(host) => {
            print!("{}", render(&host));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("capability detection failed: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `fps-agent module check` and `module test`.
fn module(args: &[String]) -> ExitCode {
    let result = match args.first().map(String::as_str) {
        Some("test") => module_test(&args[1..]),
        _ => module_check(args),
    };
    match result {
        Ok((text, failed)) => {
            // A reader that closes the pipe early, such as `head`, is no
            // failure of the check.
            let _ = std::io::stdout().write_all(text.as_bytes());
            ExitCode::from(if failed { EXIT_FAIL } else { EXIT_PASS })
        }
        Err(message) => {
            eprintln!("{message}\n{CHECK_USAGE}");
            ExitCode::from(EXIT_ERROR)
        }
    }
}

/// Returns the output of `module check` and whether it found an error. An
/// `Err` is a wrong command line.
fn module_check(args: &[String]) -> Result<(String, bool), String> {
    let mut args = args.iter();
    if args.next().map(String::as_str) != Some("check") {
        return Err("fps-agent module takes the commands check and test".to_owned());
    }
    let (mut dir, mut modules, mut rules, mut json) = (None, None, false, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--rules" => rules = true,
            "--json" => json = true,
            "--modules" => {
                let value = args.next().ok_or("--modules needs a directory")?;
                modules = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') => return Err(format!("unknown option {other}")),
            other if dir.is_none() => dir = Some(PathBuf::from(other)),
            other => return Err(format!("one module at a time: unexpected {other}")),
        }
    }
    if rules {
        if dir.is_some() || modules.is_some() {
            return Err("--rules takes no directory".to_owned());
        }
        let text = if json {
            format!("{:#}\n", check::rules_json())
        } else {
            check::rules_text()
        };
        return Ok((text, false));
    }
    let dir = dir.ok_or("fps-agent module check needs the directory of a module")?;
    for d in std::iter::once(&dir).chain(modules.as_ref()) {
        if !d.is_dir() {
            return Err(format!("{} is not a directory", d.display()));
        }
    }
    let modules = required_modules(&dir, modules)?;
    let report = check::check_module(&dir, &modules);
    let text = if json {
        format!("{:#}\n", report.json())
    } else {
        report.text()
    };
    Ok((text, report.failed()))
}

/// The directory of the required modules. They lie beside the module by
/// default.
fn required_modules(dir: &Path, given: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(modules) = given {
        return Ok(modules);
    }
    let real = dir
        .canonicalize()
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(real.parent().map_or(real.clone(), Path::to_path_buf))
}

/// Returns the output of `module test` and whether it failed. An `Err` is a
/// wrong command line, or a module that could not run.
fn module_test(args: &[String]) -> Result<(String, bool), String> {
    let (mut dir, mut modules, mut scenario, mut transcript) = (None, None, None, None);
    let (mut json, mut write_expected_bytes, mut seed) = (false, false, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |what: &str| args.next().ok_or_else(|| format!("{arg} needs {what}"));
        match arg.as_str() {
            "--json" => json = true,
            "--write-expected-bytes" => write_expected_bytes = true,
            "--modules" => modules = Some(PathBuf::from(value("a directory")?)),
            "--transcript" => transcript = Some(PathBuf::from(value("a directory")?)),
            "--scenario" => scenario = Some(value("a name")?.clone()),
            "--seed" => {
                let text = value("a number")?;
                let number: u64 = text
                    .parse()
                    .map_err(|_| format!("invalid --seed {text:?}"))?;
                seed = Some(number);
            }
            other if other.starts_with('-') => return Err(format!("unknown option {other}")),
            other if dir.is_none() => dir = Some(PathBuf::from(other)),
            other => return Err(format!("one module at a time: unexpected {other}")),
        }
    }
    let dir = dir.ok_or("fps-agent module test needs the directory of a module")?;
    for d in std::iter::once(&dir).chain(modules.as_ref()) {
        if !d.is_dir() {
            return Err(format!("{} is not a directory", d.display()));
        }
    }
    let modules = required_modules(&dir, modules)?;
    let checked = check::check_module(&dir, &modules);
    if checked.failed() {
        let text = if json {
            format!("{:#}\n", checked.json())
        } else {
            checked.text()
        };
        return Ok((text, true));
    }
    let options = module_test::Options {
        dir,
        modules,
        scenario,
        transcript,
        write_expected_bytes,
        // A new seed each time finds more, and the report names it.
        seed: seed.unwrap_or_else(|| clock_seed() % 1_000_000_000),
        work: module_test::CASE_COST,
        session_bytes: module_test::MAX_SESSION_BYTES,
    };
    let report = module_test::run(&options)?;
    let text = if json {
        let mut all = report.json();
        all["check"] = checked.json();
        format!("{all:#}\n")
    } else if checked.warned() {
        format!("{}\n{}", checked.findings_text(), report.text())
    } else {
        report.text()
    };
    Ok((text, report.failed()))
}

/// The start line that names the allocator and the settings that it runs with,
/// as jemalloc itself reports them.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn allocator_line() -> String {
    use tikv_jemalloc_ctl::{version, Access, AsName};
    let decay = |name: &[u8]| -> String {
        let value: Result<isize, _> = name.name().read();
        value.map_or_else(|e| format!("unread ({e})"), |ms| format!("{ms} ms"))
    };
    format!(
        "fps-agent: allocator jemalloc {}, dirty decay {}, muzzy decay {}",
        version::read().map_or("of unread version", |v| v.trim_end_matches('\0')),
        decay(b"opt.dirty_decay_ms\0"),
        decay(b"opt.muzzy_decay_ms\0"),
    )
}

/// The start line of a target that keeps the system allocator.
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn allocator_line() -> String {
    "fps-agent: allocator system".to_string()
}

fn run(args: &[String]) -> ExitCode {
    let opts = match parse_run_args(args) {
        Ok(o) => o,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(EXIT_ERROR);
        }
    };
    eprintln!("{}", allocator_line());
    if let Err(e) = require_kernel(&SystemRoot::host()) {
        eprintln!("fps-agent: error: {}", chain(&e));
        return ExitCode::from(EXIT_ERROR);
    }
    let mut out = std::io::stdout().lock();
    let mut log = std::io::stderr();
    match fps_agent::run(&opts, &mut out, &mut log) {
        Ok(summary) => match summary.outcome {
            Outcome::Pass => ExitCode::from(EXIT_PASS),
            Outcome::Fail => ExitCode::from(EXIT_FAIL),
        },
        Err(e) => {
            eprintln!("fps-agent: error: {}", chain(&e));
            ExitCode::from(EXIT_ERROR)
        }
    }
}

fn connect(args: &[String]) -> ExitCode {
    let (cfg, root, forced) = match parse_connect_args(args) {
        Ok(c) => c,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(EXIT_ERROR);
        }
    };
    eprintln!("{}", allocator_line());
    tracing_subscriber::fmt()
        .json()
        .with_writer(std::io::stderr)
        .with_current_span(false)
        .init();
    let mut cfg = cfg;
    // The check comes first, so a kernel without IP_LOCAL_PORT_RANGE never
    // registers with the controller.
    if let Err(e) = require_kernel(&root) {
        eprintln!("fps-agent: error: {}", chain(&e));
        return ExitCode::from(EXIT_ERROR);
    }
    cfg.jitter_seed = clock_seed();
    match detect(&root) {
        Ok(host) => {
            // The selection comes before the first dial, so a forced backend
            // that this host cannot run never registers with the controller.
            let selection = match fps_agent::select::select(&host, forced) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("fps-agent: error: backend selection failed: {}", chain(&e));
                    return ExitCode::from(EXIT_ERROR);
                }
            };
            tracing::info!(
                backend = selection.backend.name(),
                reason = %fps_agent::select::reason_text(selection.reason),
                kernel = %host.kernel.release,
                "selected the transport backend"
            );
            // The runs of this agent start the backend that it selected, and
            // a plan for another backend is refused (AGT-24).
            cfg.backend = Some(selection.backend);
            // An agent that nobody forced runs a plan that its AF_XDP datapath
            // refuses on the kernel backend and reports that (AGT-29). A forced
            // agent refuses the plan with the cause.
            cfg.fall_back = selection.reason != fps_backend_afxdp::SelectionReason::Forced;
            cfg.ports_root = Some(root.clone());
            let mut caps = host.capabilities_for(&selection);
            caps.modules = fps_agent::modules::installed(&cfg.modules)
                .into_iter()
                .map(|m| fps_agent::proto::ModuleRef {
                    name: m.name,
                    version: m.version,
                    digest: m.digest,
                    ..Default::default()
                })
                .collect();
            caps.labels = std::mem::take(&mut cfg.capabilities.labels)
                .into_iter()
                .collect();
            cfg.capabilities = fps_agent::convert::capabilities_to_pb(&caps);
        }
        Err(e) => {
            eprintln!(
                "fps-agent: error: capability detection failed: {}",
                chain(&e)
            );
            return ExitCode::from(EXIT_ERROR);
        }
    }
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("fps-agent: error: start the async runtime: {e}");
            return ExitCode::from(EXIT_ERROR);
        }
    };
    let result = rt.block_on(fps_agent::session::serve(cfg, shutdown()));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e @ SessionError::RedialLimit { .. }) => {
            eprintln!("fps-agent: error: {}", chain(&e));
            ExitCode::from(EXIT_REDIAL)
        }
        Err(e) => {
            eprintln!("fps-agent: error: {}", chain(&e));
            ExitCode::from(EXIT_ERROR)
        }
    }
}

/// Returns the seed of the backoff jitter. The clock and the process id are
/// read here, at the edge, so the library stays deterministic.
fn clock_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    nanos ^ (u64::from(std::process::id()) << 32)
}

/// Completes on SIGINT or SIGTERM.
async fn shutdown() {
    use tokio::signal::unix::{signal, SignalKind};
    match signal(SignalKind::terminate()) {
        Ok(mut term) => {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
        }
        Err(_) => {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
}

fn parse_connect_args(
    args: &[String],
) -> Result<(Config, SystemRoot, Option<BackendKind>), String> {
    let (mut controller, mut id, mut modules) = (None, None, None);
    let mut forced = None;
    let (mut root, mut sides) = (SystemRoot::host(), Sides::Both);
    let mut labels = std::collections::HashMap::new();
    let mut redial_limit = Some(fps_agent::session::DEFAULT_REDIAL_LIMIT);
    let mut capture_dir = None;
    let mut retention = Some(fps_agent::control::DEFAULT_CAPTURE_RETENTION);
    let mut tls = TlsFlags::default();
    let mut signing = SigningFlags::default();
    let mut memory = fps_agent::memory::MemorySetting::Auto;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if flag == "--dev-modules" {
            signing.dev_modules = true;
            continue;
        }
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--memory-limit" => {
                memory = fps_agent::memory::MemorySetting::parse(value)
                    .ok_or_else(|| format!("invalid --memory-limit {value:?}"))?;
            }
            "--module-trust-store" => signing.store = Some(PathBuf::from(value)),
            "--controller" => controller = Some(value.clone()),
            "--agent-id" => id = Some(value.clone()),
            "--modules" => modules = Some(PathBuf::from(value)),
            "--root" => root = SystemRoot::new(value),
            "--capture-dir" => capture_dir = Some(PathBuf::from(value)),
            "--capture-retention" => {
                let secs: f64 = value
                    .parse()
                    .ok()
                    .filter(|s: &f64| s.is_finite() && *s >= 0.0)
                    .ok_or_else(|| format!("invalid --capture-retention {value:?}"))?;
                // Zero keeps every finished capture file.
                retention = (secs > 0.0).then(|| Duration::from_secs_f64(secs));
            }
            "--cert-dir" => tls.dir = Some(PathBuf::from(value)),
            "--tls-ca" => tls.ca_file = Some(PathBuf::from(value)),
            "--tls-ca-sha256" => {
                tls.ca_sha256 =
                    Some(parse_fingerprint(value).map_err(|e| format!("--tls-ca-sha256: {e}"))?);
            }
            "--enroll-address" => tls.enroll_address = Some(value.clone()),
            "--enroll-token-file" | "--enroll-token-env" if tls.token.is_some() => {
                return Err(
                    "give at most one of --enroll-token-file and --enroll-token-env".to_owned(),
                );
            }
            "--enroll-token-file" => tls.token = Some(TokenSource::File(PathBuf::from(value))),
            "--enroll-token-env" => tls.token = Some(TokenSource::Env(value.clone())),
            "--side" => {
                sides = Sides::parse(value).ok_or_else(|| format!("unknown side {value:?}"))?;
            }
            "--backend" => {
                forced = Some(fps_agent::select::parse_backend(value).ok_or_else(|| {
                    format!("unknown backend {value:?}, expected kernel or af_xdp")
                })?);
            }
            "--redial-limit" => {
                let secs: f64 = value
                    .parse()
                    .ok()
                    .filter(|s: &f64| s.is_finite() && *s >= 0.0)
                    .ok_or_else(|| format!("invalid --redial-limit {value:?}"))?;
                // Zero means no limit, so the agent redials forever.
                redial_limit = (secs > 0.0).then(|| Duration::from_secs_f64(secs));
            }
            "--label" => {
                let (k, v) = value
                    .split_once('=')
                    .ok_or_else(|| format!("--label {value:?} is not KEY=VALUE"))?;
                labels.insert(k.to_owned(), v.to_owned());
            }
            other => return Err(format!("unknown flag {other}")),
        }
    }
    let controller: String = controller.ok_or("missing --controller")?;
    let tls = tls.finish(&controller)?;
    let mut cfg = Config::new(
        controller,
        id.ok_or("missing --agent-id")?,
        modules.ok_or("missing --modules")?,
    );
    cfg.tls = tls;
    cfg.policy = signing.policy()?;
    cfg.sides = sides;
    cfg.memory = memory;
    cfg.capabilities.labels = labels;
    cfg.redial_limit = redial_limit;
    cfg.captures.retention = retention;
    if let Some(dir) = capture_dir {
        cfg.captures.dir = dir;
    }
    Ok((cfg, root, forced))
}

/// The module signature flags of `run` and `connect` (AGT-04).
#[derive(Default)]
struct SigningFlags {
    store: Option<PathBuf>,
    dev_modules: bool,
}

impl SigningFlags {
    /// Reads the trust store file, so a malformed file stops the agent at
    /// startup and not at the first plan. Without a file the policy asks for
    /// no signature, like a controller without a trust store.
    fn policy(self) -> Result<ModulePolicy, String> {
        let store = match self.store {
            Some(path) => Some(
                TrustStore::load(&path)
                    .map_err(|e| format!("--module-trust-store: {}", chain(&e)))?,
            ),
            None => None,
        };
        Ok(ModulePolicy {
            store,
            dev_modules: self.dev_modules,
            ..ModulePolicy::default()
        })
    }
}

/// The TLS flags of `connect`, before they meet the controller address.
#[derive(Default)]
struct TlsFlags {
    dir: Option<PathBuf>,
    ca_file: Option<PathBuf>,
    ca_sha256: Option<[u8; 32]>,
    enroll_address: Option<String>,
    token: Option<TokenSource>,
}

impl TlsFlags {
    /// Checks the flags against the scheme of the controller address. An
    /// `http://` address takes none of them, and an `https://` address needs
    /// a directory and a trust anchor.
    fn finish(self, controller: &str) -> Result<Option<TlsConfig>, String> {
        let any = self.dir.is_some()
            || self.ca_file.is_some()
            || self.ca_sha256.is_some()
            || self.enroll_address.is_some()
            || self.token.is_some();
        if controller.starts_with("http://") {
            return if any {
                Err("the TLS flags need an https:// --controller, and http:// serves a controller with insecure_plain_grpc only".to_owned())
            } else {
                Ok(None)
            };
        }
        if !controller.starts_with("https://") {
            // Leave the address check to the dial, which names the error.
            return Ok(None);
        }
        let dir = self
            .dir
            .ok_or("an https:// --controller needs --cert-dir, the directory of the key and the certificate")?;
        if self.ca_file.is_none()
            && self.ca_sha256.is_none()
            && !dir.join(fps_agent::identity::CA_FILE).exists()
        {
            return Err("an https:// --controller needs --tls-ca FILE or --tls-ca-sha256 HEX to trust the controller".to_owned());
        }
        let enroll_address = match self.enroll_address {
            Some(a) => a,
            None => {
                let uri: tonic::transport::Uri = controller
                    .parse()
                    .map_err(|e| format!("invalid --controller {controller:?}: {e}"))?;
                let host = uri.host().ok_or("the --controller address has no host")?;
                // A literal IPv6 address keeps its brackets in the URI host.
                format!("{host}:{DEFAULT_ENROLL_PORT}")
            }
        };
        Ok(Some(TlsConfig {
            ca_file: self.ca_file,
            ca_sha256: self.ca_sha256,
            token: self.token,
            enroll_address,
            dir,
        }))
    }
}

fn chain(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut cur = e.source();
    while let Some(c) = cur {
        s.push_str(": ");
        s.push_str(&c.to_string());
        cur = c.source();
    }
    s
}

fn parse_run_args(args: &[String]) -> Result<RunOptions, String> {
    let (mut plan, mut modules, mut sides, mut linger) = (None, None, Sides::Both, None);
    let mut signing = SigningFlags::default();
    let mut keylog = None;
    let mut memory = fps_agent::memory::MemorySetting::Auto;
    let mut tuning = fps_agent::backend::Tuning::default();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if flag == "--dev-modules" {
            signing.dev_modules = true;
            continue;
        }
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            // Settings for measurement (AGT-32). Each defaults to today's value.
            "--lane-spin-passes" => {
                tuning.lane_spin_passes = number(flag, value, 0, u32::MAX.into())?
            }
            "--lane-idle-sleep-us" => {
                tuning.lane_idle_sleep_us = number(flag, value, 0, 1_000_000)?;
            }
            "--lane-timer-slack-ns" => {
                tuning.lane_timer_slack_ns = number(flag, value, 0, 10_000_000)?;
            }
            "--tcp-backlog" => tuning.tcp_backlog = number(flag, value, 1, 1_000_000)?,
            "--tcp-rto-ms" => tuning.tcp_rto_ms = number(flag, value, 1, 60_000)?,
            "--lanes" => tuning.lanes = number(flag, value, 0, 256)?,
            "--module-trust-store" => signing.store = Some(PathBuf::from(value)),
            "--plan" => plan = Some(PathBuf::from(value)),
            "--modules" => modules = Some(PathBuf::from(value)),
            "--keylog" => keylog = Some(PathBuf::from(value)),
            "--memory-limit" => {
                memory = fps_agent::memory::MemorySetting::parse(value)
                    .ok_or_else(|| format!("invalid --memory-limit {value:?}"))?;
            }
            "--side" => {
                sides = Sides::parse(value).ok_or_else(|| format!("unknown side {value:?}"))?;
            }
            "--linger" => {
                let secs: f64 = value
                    .parse()
                    .ok()
                    .filter(|s: &f64| s.is_finite() && *s >= 0.0)
                    .ok_or_else(|| format!("invalid --linger {value:?}"))?;
                linger = Some(Duration::from_secs_f64(secs));
            }
            other => return Err(format!("unknown flag {other}")),
        }
    }
    let mut opts = RunOptions::new(
        plan.ok_or("missing --plan")?,
        modules.ok_or("missing --modules")?,
    );
    opts.sides = sides;
    opts.policy = signing.policy()?;
    opts.keylog = keylog;
    opts.memory = memory;
    opts.tuning = tuning;
    if let Some(l) = linger {
        opts.linger = l;
    }
    Ok(opts)
}

/// Parses the value of an integer flag that lies in `min..=max`.
fn number<T>(flag: &str, value: &str, min: u64, max: u64) -> Result<T, String>
where
    T: TryFrom<u64>,
{
    value
        .parse::<u64>()
        .ok()
        .filter(|n| (min..=max).contains(n))
        .and_then(|n| T::try_from(n).ok())
        .ok_or_else(|| {
            format!("invalid {flag} {value:?}, expected a whole number from {min} to {max}")
        })
}

fn parse_args(args: &[String]) -> Result<SystemRoot, String> {
    match args {
        [cmd] if cmd == "capabilities" => Ok(SystemRoot::host()),
        [cmd, flag, dir] if cmd == "capabilities" && flag == "--root" => Ok(SystemRoot::new(dir)),
        [] => Err("missing command".to_owned()),
        _ => Err(format!("unknown arguments {args:?}")),
    }
}

/// Renders the detected facts as `key value` lines.
fn render(host: &HostCapabilities) -> String {
    let caps = host.to_capabilities();
    let mut out = String::new();
    let backends: Vec<&str> = caps.backends.iter().map(|b| b.proto_name()).collect();
    let af_xdp = match host.af_xdp {
        AfXdpSupport::Supported(e) => format!("supported ({e:?})"),
        AfXdpSupport::Unsupported(e) => format!("unsupported ({e:?})"),
        AfXdpSupport::Unknown => "unknown".to_owned(),
    };
    // Writing to a String cannot fail, so the results are ignored.
    let _ = writeln!(out, "agent_version {}", caps.agent_version);
    let _ = writeln!(out, "engine_api {}", caps.engine_api);
    let _ = writeln!(out, "backends {}", backends.join(","));
    let _ = writeln!(out, "kernel_release {}", caps.kernel_release);
    let _ = writeln!(
        out,
        "selected_backend {}",
        caps.selected_backend.proto_name()
    );
    match fps_agent::select::select(host, None) {
        Ok(s) => {
            let _ = writeln!(
                out,
                "selection_reason {}",
                fps_agent::select::reason_text(s.reason)
            );
        }
        Err(e) => {
            let _ = writeln!(out, "selection_error {e}");
        }
    }
    let _ = writeln!(out, "cores {}", caps.cores);
    let _ = writeln!(out, "memory_bytes {}", caps.memory_bytes);
    let _ = writeln!(out, "memory_total_bytes {}", host.memory_total_bytes);
    let _ = writeln!(out, "kernel {}", host.kernel.release);
    let _ = writeln!(out, "af_xdp {af_xdp}");
    let _ = writeln!(out, "numa_nodes {}", host.numa_nodes.len());
    for node in &host.numa_nodes {
        let _ = writeln!(
            out,
            "numa_node {} cpus={} memory_bytes={}",
            node.id,
            node.cpus.len(),
            node.memory_bytes
        );
    }
    for port in &host.ports {
        let p = &port.info;
        let numa = port.numa_node.map_or("none".to_owned(), |n| n.to_string());
        let _ = writeln!(
            out,
            "port {} driver={} speed_mbps={} mac={} mtu={} numa_node={} xdp_native={} xdp_zero_copy={}",
            p.name,
            if p.driver.is_empty() { "none" } else { &p.driver },
            p.speed_mbps,
            p.mac,
            p.mtu,
            numa,
            port.xdp.native,
            port.xdp.zero_copy
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use fps_agent::memory::MemorySetting;

    fn connect(extra: &[&str]) -> Result<MemorySetting, String> {
        let mut args: Vec<String> = [
            "--controller",
            "http://127.0.0.1:1",
            "--agent-id",
            "a",
            "--modules",
            "m",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        args.extend(extra.iter().map(|s| (*s).to_owned()));
        parse_connect_args(&args).map(|(cfg, _, _)| cfg.memory)
    }

    #[test]
    fn connect_takes_the_memory_limit_flag() {
        assert_eq!(connect(&[]), Ok(MemorySetting::Auto));
        assert_eq!(connect(&["--memory-limit", "off"]), Ok(MemorySetting::Off));
        assert_eq!(
            connect(&["--memory-limit", "2GiB"]),
            Ok(MemorySetting::Limit(2 << 30))
        );
        let e = connect(&["--memory-limit", "many"]).unwrap_err();
        assert!(e.contains("invalid --memory-limit"), "{e}");
    }

    fn run_args(extra: &[&str]) -> Result<RunOptions, String> {
        let mut args: Vec<String> = ["--plan", "p.json", "--modules", "m"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        args.extend(extra.iter().map(|s| (*s).to_owned()));
        parse_run_args(&args)
    }

    #[test]
    fn run_without_a_measurement_flag_has_the_default_settings() {
        let opts = run_args(&[]).unwrap();
        assert!(opts.tuning.is_default());
        assert_eq!(opts.tuning, fps_agent::backend::Tuning::default());
    }

    #[test]
    fn each_measurement_flag_sets_its_one_field() {
        let base = fps_agent::backend::Tuning::default();
        let t = run_args(&["--lane-spin-passes", "128"]).unwrap().tuning;
        assert_eq!(
            t,
            fps_agent::backend::Tuning {
                lane_spin_passes: 128,
                ..base.clone()
            }
        );
        let t = run_args(&["--lane-idle-sleep-us", "200"]).unwrap().tuning;
        assert_eq!(
            t,
            fps_agent::backend::Tuning {
                lane_idle_sleep_us: 200,
                ..base.clone()
            }
        );
        let t = run_args(&["--lane-timer-slack-ns", "50000"])
            .unwrap()
            .tuning;
        assert_eq!(
            t,
            fps_agent::backend::Tuning {
                lane_timer_slack_ns: 50000,
                ..base.clone()
            }
        );
        let t = run_args(&["--tcp-backlog", "16384"]).unwrap().tuning;
        assert_eq!(
            t,
            fps_agent::backend::Tuning {
                tcp_backlog: 16384,
                ..base.clone()
            }
        );
        let t = run_args(&["--tcp-rto-ms", "1000"]).unwrap().tuning;
        assert_eq!(
            t,
            fps_agent::backend::Tuning {
                tcp_rto_ms: 1000,
                ..base.clone()
            }
        );
        let t = run_args(&["--lanes", "6"]).unwrap().tuning;
        assert_eq!(
            t,
            fps_agent::backend::Tuning {
                lanes: 6,
                ..base.clone()
            }
        );
        // All six together, in any order, next to the old flags.
        let t = run_args(&[
            "--lanes",
            "6",
            "--side",
            "both",
            "--tcp-rto-ms",
            "1000",
            "--lane-spin-passes",
            "0",
            "--tcp-backlog",
            "8192",
            "--lane-idle-sleep-us",
            "0",
            "--lane-timer-slack-ns",
            "1",
        ])
        .unwrap()
        .tuning;
        assert_eq!(
            t,
            fps_agent::backend::Tuning {
                lane_spin_passes: 0,
                lane_idle_sleep_us: 0,
                lane_timer_slack_ns: 1,
                tcp_backlog: 8192,
                tcp_rto_ms: 1000,
                lanes: 6,
            }
        );
    }

    #[test]
    fn a_measurement_flag_refuses_a_value_that_is_not_a_whole_number_in_range() {
        for (flag, bad) in [
            ("--lane-spin-passes", "-1"),
            ("--lane-spin-passes", "many"),
            ("--lane-spin-passes", "4294967296"),
            ("--lane-idle-sleep-us", "1.5"),
            ("--lane-timer-slack-ns", "-1"),
            ("--lane-timer-slack-ns", "10000001"),
            ("--tcp-backlog", "0"),
            ("--tcp-rto-ms", "0"),
            ("--tcp-rto-ms", "61000"),
            ("--lanes", "257"),
        ] {
            let e = run_args(&[flag, bad]).unwrap_err();
            assert!(e.contains(&format!("invalid {flag}")), "{flag} {bad}: {e}");
        }
        let e = run_args(&["--lanes"]).unwrap_err();
        assert!(e.contains("--lanes needs a value"), "{e}");
    }
}
