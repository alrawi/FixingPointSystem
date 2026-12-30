// SPDX-License-Identifier: GPL-3.0-only
//! Run time control of a started plan: the rates of `UpdateRates` and the
//! captures of `StartCapture` and `StopCapture`.
//!
//! [`Rates`] joins the two rate registries of a run. `fps-runtime` registers
//! the handles of the TCP client workers, and the UDP workers of this crate
//! register theirs in a registry of their own, so one update spans both and
//! still applies completely or not at all. [`CaptureCell`] is the cell that
//! the workers read when a session begins, so a capture that starts in the
//! middle of a run reaches every worker without a restart. [`Captures`] owns
//! the captures of one plan and the files they leave on the agent.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use fps_capture::pcapng::{
    decryption_secrets, interface_description, section_header, truncated_bytes, EPB_TYPE, IDB_TYPE,
};
use fps_capture::{
    Capture, CaptureConfig, FlowFilter, KeyLogMode, RingConfig, SamplePolicy, SystemClock,
    DEFAULT_MEMORY_BUDGET,
};
use fps_sched::{Objective, RateControl};
use sha2::{Digest, Sha256};

use crate::memory;
use crate::portfilter::{PortFilter, PortNets};
use crate::tls::{KeyLines, KeyTap};

/// Why an `UpdateRates` command was refused. Each variant but `Internal`
/// maps to `ERROR_CODE_INVALID_ARGUMENT`, and nothing is applied.
#[derive(Debug, thiserror::Error)]
pub enum RatesError {
    /// The command names no mix entry of the plan.
    #[error("mix entry {0:?} is not a mix entry of the plan")]
    Unknown(String),
    /// The plan has the entry, but no client worker of this agent runs it.
    #[error("mix entry {0:?} has no client worker with a rate on this agent")]
    NotDriven(String),
    /// The command names one entry twice.
    #[error("mix entry {0:?} is named twice")]
    Duplicate(String),
    /// The target is not of the kind of the load objective of the entry.
    #[error("mix entry {entry:?} runs {expected}, and the target is of the other kind")]
    Kind {
        /// The mix entry.
        entry: String,
        /// What the entry runs, `sessions_per_second` or `concurrent_sessions`.
        expected: &'static str,
    },
    /// The target is below zero or not finite.
    #[error("mix entry {entry:?}: the rate {value} is not a finite number of at least 0")]
    Invalid {
        /// The mix entry.
        entry: String,
        /// The offending value.
        value: f64,
    },
    /// A registry refused an update that the checks accepted.
    #[error("rate registry: {0}")]
    Internal(String),
}

/// The rate registries of one started plan.
#[derive(Debug, Clone)]
pub struct Rates {
    tcp: Option<Arc<RateControl>>,
    udp: Option<Arc<RateControl>>,
    /// The mix entries of the plan, to tell an unknown entry from one that
    /// this agent does not drive.
    entries: BTreeSet<String>,
}

impl Rates {
    /// Returns the registries of the TCP and UDP client workers of a run of
    /// a plan with the mix entries `entries`.
    pub fn new(
        tcp: Option<Arc<RateControl>>,
        udp: Option<Arc<RateControl>>,
        entries: BTreeSet<String>,
    ) -> Self {
        Self { tcp, udp, entries }
    }

    /// Returns the current total target of `entry` on this agent.
    pub fn total(&self, entry: &str) -> Option<Objective> {
        self.tcp
            .iter()
            .chain(self.udp.iter())
            .find_map(|r| r.total(entry))
    }

    /// Sets the total target of the whole agent for each named mix entry.
    ///
    /// Every entry, kind, and value is checked before anything is stored, so
    /// the update applies completely or not at all. A registry divides a
    /// total among its workers in proportion to their current targets, and an
    /// entry that the update does not name keeps its targets.
    pub fn update(&self, updates: &[(String, Objective)]) -> Result<(), RatesError> {
        let mut seen = BTreeSet::new();
        let mut tcp: Vec<(&str, Objective)> = Vec::new();
        let mut udp: Vec<(&str, Objective)> = Vec::new();
        for (entry, target) in updates {
            if !seen.insert(entry.as_str()) {
                return Err(RatesError::Duplicate(entry.clone()));
            }
            let (current, bucket) = if let Some(c) = self.tcp.as_ref().and_then(|r| r.total(entry))
            {
                (c, &mut tcp)
            } else if let Some(c) = self.udp.as_ref().and_then(|r| r.total(entry)) {
                (c, &mut udp)
            } else if self.entries.contains(entry) {
                return Err(RatesError::NotDriven(entry.clone()));
            } else {
                return Err(RatesError::Unknown(entry.clone()));
            };
            match (current, target) {
                (Objective::SessionsPerSecond(_), Objective::SessionsPerSecond(r)) => {
                    if !(r.is_finite() && *r >= 0.0) {
                        return Err(RatesError::Invalid {
                            entry: entry.clone(),
                            value: *r,
                        });
                    }
                }
                (Objective::ConcurrentSessions(_), Objective::ConcurrentSessions(_)) => {}
                (Objective::SessionsPerSecond(_), _) => {
                    return Err(RatesError::Kind {
                        entry: entry.clone(),
                        expected: "sessions_per_second",
                    })
                }
                (Objective::ConcurrentSessions(_), _) => {
                    return Err(RatesError::Kind {
                        entry: entry.clone(),
                        expected: "concurrent_sessions",
                    })
                }
            }
            bucket.push((entry.as_str(), *target));
        }
        // Everything is checked, so a registry cannot refuse its share.
        for (registry, list) in [(&self.tcp, &tcp), (&self.udp, &udp)] {
            if let (Some(r), false) = (registry, list.is_empty()) {
                r.update(list)
                    .map_err(|e| RatesError::Internal(e.to_string()))?;
            }
        }
        Ok(())
    }
}

/// The cell that new sessions are tapped into, shared by the TCP workers of
/// `fps-runtime` and the UDP workers of this crate.
pub use fps_capture::CaptureCell;

/// Where the captures of the agent live and how large a ring may grow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSettings {
    /// The directory of all captures. Each plan gets a subdirectory and each
    /// capture a file `<capture_id>.pcapng` in it.
    pub dir: PathBuf,
    /// The size at which the ring of a capture starts a new file.
    pub file_bytes: u64,
    /// The number of ring files that a capture keeps, which bounds its size
    /// to `file_bytes * max_files` plus the framing.
    pub max_files: usize,
    /// How long a finished capture file stays on the agent, counted from the
    /// moment the file was written, or `None` to keep every file. A file with
    /// an upload in flight stays until the upload ends, whatever its age.
    pub retention: Option<Duration>,
    /// The most payload bytes that a capture records of one session. The
    /// agent has no option for it: tests lower it.
    pub session_bytes: usize,
    /// The memory budget of a capture, or `None` for the smaller of 256 MiB
    /// and an eighth of the available memory when the capture starts. The
    /// agent has no option for it: tests lower it.
    pub memory_bytes: Option<u64>,
}

/// The most bytes of one session that a `StartCapture` may ask for, 32 MiB:
/// half a ring file, so that a session of that size still fits with the
/// framing of ordinary reads.
pub const MAX_SESSION_BYTES: u64 = 32 << 20;

/// The default retention of a finished capture file, 24 hours.
pub const DEFAULT_CAPTURE_RETENTION: Duration = Duration::from_secs(24 * 60 * 60);

impl Default for CaptureSettings {
    fn default() -> Self {
        Self {
            dir: std::env::temp_dir().join("fps-agent-captures"),
            file_bytes: 64 << 20,
            max_files: 8,
            retention: Some(DEFAULT_CAPTURE_RETENTION),
            session_bytes: fps_capture::DEFAULT_SESSION_BYTES,
            memory_bytes: None,
        }
    }
}

/// What a finished capture left on the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// The number of packets in the file.
    pub packets: u64,
    /// The size of the file in bytes.
    pub bytes: u64,
    /// The number of sessions that the capture could not record: the sum of
    /// `dropped_overflow`, `dropped_oversize`, `cut_at_stop`, `dropped_memory`
    /// and `dropped_evicted` (CON-24, BUG-1024). The agent cannot know how
    /// many packets they held.
    pub dropped: u64,
    /// Sessions lost because the writer queue was full.
    pub dropped_overflow: u64,
    /// Sessions that did not fit a ring file.
    pub dropped_oversize: u64,
    /// Sessions still open when the capture stopped, counted when the file
    /// is assembled; a session that ends later is not in the count.
    pub cut_at_stop: u64,
    /// Sessions not recorded because the memory budget was full.
    pub dropped_memory: u64,
    /// Sessions written and then removed with the oldest ring file.
    pub dropped_evicted: u64,
    /// What ended the capture, `None` for a capture that a caller finished
    /// without [`Entry::end_by`].
    pub ended_by: Option<EndedBy>,
    /// Sessions in the file that carried more payload than
    /// `session_limit_bytes`. They are no part of `dropped`.
    pub sessions_truncated: u64,
    /// Payload bytes that those sessions carried and the file lacks.
    pub bytes_truncated: u64,
    /// The most payload bytes that the capture recorded of one session.
    pub session_limit_bytes: u64,
    /// `sha256:` and the lowercase hex digest of the bytes of the file.
    pub digest: String,
    /// The file.
    pub path: PathBuf,
}

/// What ended a capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndedBy {
    /// A `StopCapture` command.
    Stop,
    /// The capture reached `max_bytes`.
    MaxBytes,
    /// The capture reached `max_duration`.
    MaxDuration,
    /// The run ended.
    RunEnd,
}

/// Why a capture command failed. `Invalid`, `Precondition`, and
/// `Unimplemented` map to the codes of the same name, and `Io` to
/// `ERROR_CODE_RESOURCE_EXHAUSTED`, because `ERROR_CODE_INTERNAL` would move
/// a healthy run to `FAILED`.
#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    /// The command breaks a rule of the contract.
    #[error("{0}")]
    Invalid(String),
    /// The command is out of order.
    #[error("{0}")]
    Precondition(String),
    /// The agent does not implement what the command asks for.
    #[error("{0}")]
    Unimplemented(String),
    /// The agent could not read or write the capture files.
    #[error("{0}")]
    Io(String),
    /// The plan or capture is unknown, or the retention removed the file.
    #[error("{0}")]
    NotFound(String),
    /// The agent already serves a transfer.
    #[error("{0}")]
    Busy(String),
}

/// How far a capture is.
enum Stage {
    /// The capture runs, or is being ended.
    Running,
    /// The capture ended without a file.
    NoFile,
    /// The file is written and does not change any more.
    Ready(Done),
}

/// What the download and the retention need to know about a capture. A
/// mutex of its own guards it, because `Entry::done` stays locked while the
/// ring is joined and the command loop must never wait for that.
struct Life {
    stage: Stage,
    /// When the file became ready.
    ready_at: Option<Instant>,
    /// The number of downloads that read the file.
    in_flight: usize,
    /// Set once the retention deleted the file, or a new capture replaced it.
    removed: bool,
}

/// One capture of the plan.
pub struct Entry {
    id: String,
    out: PathBuf,
    ring: PathBuf,
    prefix: String,
    capture: Capture,
    /// True when the controller asked for the TLS key log lines in the file.
    export_tls_keys: bool,
    session_limit_bytes: u64,
    started: Instant,
    started_at: SystemTime,
    max_bytes: u64,
    max_duration: Option<Duration>,
    /// What ended the capture, as the first that ended it said.
    ended_by: OnceLock<EndedBy>,
    /// Set once something started to end the capture, so a limit ends it once.
    finishing: AtomicBool,
    /// Set once the capture ended, and the lock serializes the finishing.
    done: Mutex<Option<Result<Done, String>>>,
    life: Mutex<Life>,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Entry {
    /// Names what ends the capture. The first call wins.
    pub fn end_by(&self, cause: EndedBy) {
        let _ = self.ended_by.set(cause);
    }

    /// The time at which the capture began.
    pub fn started_at(&self) -> SystemTime {
        self.started_at
    }

    /// The limit that the capture reached, if it reached one.
    fn limit_reached(&self) -> Option<EndedBy> {
        if self.max_bytes > 0 && self.capture.stats().bytes >= self.max_bytes {
            Some(EndedBy::MaxBytes)
        } else if self
            .max_duration
            .is_some_and(|d| self.started.elapsed() >= d)
        {
            Some(EndedBy::MaxDuration)
        } else {
            None
        }
    }
}

#[derive(Default)]
struct Book {
    plan_id: String,
    entries: Vec<Arc<Entry>>,
    /// The finished captures of earlier plans, whose files the retention
    /// still owns.
    retired: Vec<Arc<Entry>>,
    /// The id of the capture that the cell feeds.
    active: Option<String>,
}

/// The captures of the loaded plan.
pub struct Captures {
    settings: CaptureSettings,
    cell: CaptureCell,
    /// Receives the secrets of the TLS handshakes of the plan while a capture
    /// that exports keys runs, see [`Captures::key_tap`].
    keys: KeyTap,
    book: Mutex<Book>,
    /// Set while a transfer holds the agent, which serves one at a time.
    busy: Arc<AtomicBool>,
}

impl std::fmt::Debug for Captures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Captures")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// The memory budget of a capture that starts while `available` bytes are
/// free: an eighth of them and at most 256 MiB, which is also the answer on a
/// host that does not say what is free. The budget comes beside the sessions
/// of the run, whose memory guard does not know of it.
fn memory_budget(available: Option<u64>) -> u64 {
    available.map_or(DEFAULT_MEMORY_BUDGET, |a| {
        (a / 8).min(DEFAULT_MEMORY_BUDGET)
    })
}

/// Returns the directory of the captures of `plan_id` below `dir`.
///
/// A plan id such as `run-0001/agent-a` can hold a path separator, so the
/// name keeps its letters, digits, dots, underscores, and hyphens, turns every
/// other byte into an underscore, and ends with eight hex digits of the
/// SHA-256 of the whole id, so two ids never share a directory.
pub fn plan_dir(dir: &Path, plan_id: &str) -> PathBuf {
    let readable: String = plan_id
        .chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let digest = hex(&Sha256::digest(plan_id.as_bytes()));
    dir.join(format!(
        "{}-{}",
        readable.trim_start_matches('.'),
        &digest[..8]
    ))
}

/// Returns the file that the capture `capture_id` of plan `plan_id` leaves
/// below `dir`, once `StopCaptureResult` has been sent. The controller knows
/// all three values, so it can locate the file without a field in the result.
pub fn capture_path(dir: &Path, plan_id: &str, capture_id: &str) -> PathBuf {
    plan_dir(dir, plan_id).join(format!("{capture_id}.pcapng"))
}

/// A name that is safe as a path component and as a file name prefix.
fn plain_name(what: &str, s: &str) -> Result<(), CaptureError> {
    let ok = !s.is_empty()
        && s.len() <= 128
        && !s.starts_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if ok {
        Ok(())
    } else {
        Err(CaptureError::Invalid(format!(
            "{what} {s:?} must have 1 to 128 characters of letters, digits, dots, underscores, and hyphens, and not start with a dot"
        )))
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Captures {
    /// Returns the captures of an agent with `settings`.
    pub fn new(settings: CaptureSettings) -> Self {
        Self {
            settings,
            cell: CaptureCell::new(),
            keys: KeyTap::new(),
            book: Mutex::new(Book::default()),
            busy: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Returns the cell that the workers read.
    pub fn cell(&self) -> CaptureCell {
        self.cell.clone()
    }

    /// Returns the tap that the TLS profiles of the plan write their secrets
    /// to. Pass it to [`crate::run::prepare_with`]. A capture that was started
    /// with `export_tls_keys` keeps the lines that arrive while it runs and
    /// puts them into its file as a decryption secrets block.
    pub fn key_tap(&self) -> KeyTap {
        self.keys.clone()
    }

    /// Forgets the captures of an earlier plan and names the plan that is
    /// loaded now. The files stay on the agent until the retention removes
    /// them, but no command finds them any more.
    pub fn reset(&self, plan_id: &str) {
        self.cell.clear();
        // Lines of a capture that never ended must not reach the next one.
        let _ = self.keys.end();
        let mut book = lock(&self.book);
        book.plan_id = plan_id.to_owned();
        let old = std::mem::take(&mut book.entries);
        book.retired.extend(old.into_iter().filter(|e| {
            let life = lock(&e.life);
            !life.removed && matches!(life.stage, Stage::Ready(_))
        }));
        book.active = None;
    }

    /// Starts a capture of the sessions of the agent that `port` selects, or
    /// of every session when `port` is empty.
    ///
    /// The engine sees sessions and no packets, so the capture records the
    /// sessions that the workers tap, with synthesized frames. `port` is the
    /// name of a port of the plan or a server port, a list, or a range, see
    /// [`PortFilter`]; the file keeps the matching sessions only. A filter
    /// expression or a snap length would narrow what the capture keeps in a
    /// way that the agent cannot do yet, so it refuses them instead of
    /// recording more than the controller asked for. `max_session_bytes` is
    /// how much of each session the file keeps, 0 for the setting of the agent.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &self,
        plan_id: &str,
        capture_id: &str,
        port: &str,
        filter: &str,
        snap_length: u32,
        max_bytes: u64,
        max_duration: Option<Duration>,
        max_session_bytes: u64,
        plan_ports: &[String],
        pools: &[PortNets],
        seed: u64,
        export_tls_keys: bool,
    ) -> Result<Arc<Entry>, CaptureError> {
        plain_name("capture_id", capture_id)?;
        let port_filter = PortFilter::parse(port, plan_ports, pools)
            .map_err(|e| CaptureError::Invalid(e.to_string()))?;
        if !filter.is_empty() {
            return Err(CaptureError::Invalid(format!(
                "filter {filter:?}: this agent has no pcap-filter compiler, so it accepts only an empty filter"
            )));
        }
        if snap_length != 0 {
            return Err(CaptureError::Unimplemented(
                "snap_length: this agent keeps whole sessions, so it accepts only a snap length of 0"
                    .into(),
            ));
        }
        if max_session_bytes > MAX_SESSION_BYTES {
            return Err(CaptureError::Invalid(format!(
                "max_session_bytes: {max_session_bytes} is above {MAX_SESSION_BYTES}"
            )));
        }
        let session_bytes = match max_session_bytes {
            0 => self.settings.session_bytes,
            n => n as usize,
        };
        let mut book = lock(&self.book);
        if book.plan_id != plan_id {
            return Err(CaptureError::Precondition(format!(
                "plan {plan_id} is not loaded"
            )));
        }
        if book.entries.iter().any(|e| e.id == capture_id) {
            return Err(CaptureError::Precondition(format!(
                "capture {capture_id} already exists in plan {plan_id}"
            )));
        }
        if let Some(active) = &book.active {
            return Err(CaptureError::Precondition(format!(
                "capture {active} is running, and the agent runs one capture at a time"
            )));
        }
        let io = |what: &str, p: &Path, e: io::Error| {
            CaptureError::Io(format!("{what} {}: {e}", p.display()))
        };
        let plan_dir = plan_dir(&self.settings.dir, plan_id);
        create_private_dir(&plan_dir).map_err(|e| io("create", &plan_dir, e))?;
        let ring = plan_dir.join(format!("{capture_id}.ring"));
        let out = capture_path(&self.settings.dir, plan_id, capture_id);
        // The new capture replaces the file of an earlier run of the same
        // plan, which must not happen under an upload.
        for old in book.retired.iter().filter(|e| e.out == out) {
            let mut life = lock(&old.life);
            if life.in_flight > 0 {
                return Err(CaptureError::Precondition(format!(
                    "capture {capture_id} of an earlier run of plan {plan_id} is being downloaded"
                )));
            }
            life.removed = true;
        }
        // A capture of an earlier plan with the same names would otherwise
        // join this one, because a ring adopts the files of its prefix.
        if ring.exists() {
            fs::remove_dir_all(&ring).map_err(|e| io("remove", &ring, e))?;
        }
        if out.exists() {
            fs::remove_file(&out).map_err(|e| io("remove", &out, e))?;
        }
        let mut ring_cfg = RingConfig::new(&ring);
        ring_cfg.prefix = capture_id.to_owned();
        ring_cfg.file_bytes = self.settings.file_bytes;
        ring_cfg.max_files = self.settings.max_files;
        let mut cfg = CaptureConfig::new(ring_cfg);
        cfg.sample = SamplePolicy::EveryNth(1);
        cfg.seed = seed;
        // One file that decrypts alone, with no key log beside it. The ring
        // holds no key lines, because the TLS layer does not know the session
        // that its handshake belongs to. `assemble` adds the lines of the
        // plan to every section of the joined file instead.
        cfg.key_log = KeyLogMode::Embedded;
        cfg.max_session_bytes = session_bytes;
        // A session that the file would not keep is not recorded, so it takes
        // no memory and does not count towards `max_bytes`.
        if !port_filter.is_all() {
            cfg.filter = Some(FlowFilter::new(move |flow| {
                let (client, server) = (flow.client(), flow.server());
                port_filter.matches(client.ip(), server.ip(), server.port())
            }));
        }
        cfg.memory_budget = self.settings.memory_bytes.unwrap_or_else(|| {
            // Below 8 budgets the exact headroom matters, see `available_bytes`.
            memory_budget(memory::available_bytes(8 * DEFAULT_MEMORY_BUDGET))
        });
        let capture = Capture::start(cfg, Arc::new(SystemClock))
            .map_err(|e| CaptureError::Io(format!("start the capture: {e}")))?;
        let entry = Arc::new(Entry {
            id: capture_id.to_owned(),
            out,
            ring,
            prefix: capture_id.to_owned(),
            capture: capture.clone(),
            export_tls_keys,
            session_limit_bytes: session_bytes as u64,
            started: Instant::now(),
            started_at: SystemTime::now(),
            max_bytes,
            max_duration,
            ended_by: OnceLock::new(),
            finishing: AtomicBool::new(false),
            done: Mutex::new(None),
            life: Mutex::new(Life {
                stage: Stage::Running,
                ready_at: None,
                in_flight: 0,
                removed: false,
            }),
        });
        book.entries.push(Arc::clone(&entry));
        book.active = Some(capture_id.to_owned());
        drop(book);
        if export_tls_keys {
            self.keys.begin();
        }
        self.cell.set(capture);
        Ok(entry)
    }

    /// Returns the capture `capture_id` of plan `plan_id`.
    pub fn find(&self, plan_id: &str, capture_id: &str) -> Option<Arc<Entry>> {
        let book = lock(&self.book);
        if book.plan_id != plan_id {
            return None;
        }
        book.entries.iter().find(|e| e.id == capture_id).cloned()
    }

    /// Returns each capture that reached its byte or time limit and that
    /// nothing is ending yet, once. The caller ends it.
    pub fn over_limit(&self) -> Vec<Arc<Entry>> {
        let book = lock(&self.book);
        book.entries
            .iter()
            .filter(|e| {
                if e.finishing.load(Ordering::Acquire) {
                    return false;
                }
                let Some(limit) = e.limit_reached() else {
                    return false;
                };
                let first = !e.finishing.swap(true, Ordering::AcqRel);
                if first {
                    e.end_by(limit);
                }
                first
            })
            .cloned()
            .collect()
    }

    /// Ends the capture and returns what it left. Calling it again returns
    /// the same answer, and concurrent calls wait for the first one.
    pub fn finish(&self, entry: &Arc<Entry>) -> Result<Done, String> {
        entry.finishing.store(true, Ordering::Release);
        let mut done = lock(&entry.done);
        if let Some(r) = done.as_ref() {
            return r.clone();
        }
        // New sessions stop at once, and sessions that are open keep their
        // recorder and reach the writer when they end, or are dropped after
        // the stop and counted.
        {
            let mut book = lock(&self.book);
            if book.active.as_deref() == Some(entry.id.as_str()) {
                book.active = None;
                self.cell.clear();
            }
        }
        let stats = entry.capture.stop();
        let keys = if entry.export_tls_keys {
            self.keys.end()
        } else {
            KeyLines::default()
        };
        if keys.truncated {
            tracing::warn!(
                capture_id = %entry.id,
                limit = crate::tls::MAX_KEY_BYTES,
                "the TLS key log of the capture hit its limit, so later handshakes will not decrypt"
            );
        }
        // Sessions open at the stop end after it; read them as late as the
        // file allows (ENG-27).
        let late = entry.capture.stats();
        let drops = Drops {
            overflow: stats.sessions_dropped_overflow,
            oversize: stats.sessions_dropped_oversize,
            cut_at_stop: late.sessions_cut_at_stop,
            memory: late.sessions_dropped_memory,
            evicted: stats.sessions_evicted,
        };
        let result = assemble(entry, drops, &keys.text);
        if let Err(e) = &result {
            tracing::warn!(capture_id = %entry.id, error = %e, "capture ended without a file");
        } else if let Ok(d) = &result {
            tracing::info!(
                capture_id = %entry.id,
                path = %d.path.display(),
                packets = d.packets,
                bytes = d.bytes,
                dropped = d.dropped,
                digest = %d.digest,
                "capture file ready"
            );
        }
        {
            let mut life = lock(&entry.life);
            match &result {
                Ok(d) => {
                    life.stage = Stage::Ready(d.clone());
                    life.ready_at = Some(Instant::now());
                }
                Err(_) => life.stage = Stage::NoFile,
            }
        }
        *done = Some(result.clone());
        result
    }

    /// Opens the finished capture `capture_id` of plan `plan_id` for a
    /// download from `start_offset` on.
    ///
    /// The agent serves one transfer at a time. The returned [`Transfer`]
    /// keeps the retention from deleting the file until it is dropped.
    ///
    /// # Errors
    ///
    /// `NotFound` for an unknown capture, a capture without a file, or a file
    /// that the retention removed. `Precondition` for a capture that has not
    /// ended. `Invalid` for an offset beyond the size. `Busy` while another
    /// transfer runs.
    pub fn open_transfer(
        &self,
        plan_id: &str,
        capture_id: &str,
        start_offset: u64,
    ) -> Result<Transfer, CaptureError> {
        let entry = self.find(plan_id, capture_id).ok_or_else(|| {
            CaptureError::NotFound(format!(
                "capture {capture_id:?} is not known in plan {plan_id}"
            ))
        })?;
        let mut life = lock(&entry.life);
        let done = match &life.stage {
            _ if life.removed => {
                return Err(CaptureError::NotFound(format!(
                    "the file of capture {capture_id:?} is gone, because the retention removed it"
                )))
            }
            Stage::Running => {
                return Err(CaptureError::Precondition(format!(
                    "capture {capture_id:?} has not ended"
                )))
            }
            Stage::NoFile => {
                return Err(CaptureError::NotFound(format!(
                    "capture {capture_id:?} ended without a file"
                )))
            }
            Stage::Ready(d) => d.clone(),
        };
        if start_offset > done.bytes {
            return Err(CaptureError::Invalid(format!(
                "start_offset {start_offset} is beyond the {} bytes of capture {capture_id:?}",
                done.bytes
            )));
        }
        if self
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(CaptureError::Busy(
                "the agent already serves a capture transfer".into(),
            ));
        }
        // From here the guard releases the slot, and the count keeps the file.
        life.in_flight += 1;
        drop(life);
        let guard = TransferGuard {
            entry: Arc::clone(&entry),
            busy: Arc::clone(&self.busy),
        };
        let gone = |e: &dyn std::fmt::Display| {
            CaptureError::NotFound(format!("the file of capture {capture_id:?} is gone: {e}"))
        };
        let file = File::open(&done.path).map_err(|e| gone(&e))?;
        let len = file.metadata().map_err(|e| gone(&e))?.len();
        if len != done.bytes {
            return Err(gone(&format!(
                "it holds {len} bytes and the capture ended with {}",
                done.bytes
            )));
        }
        Ok(Transfer {
            done,
            start_offset,
            file: Mutex::new(file),
            _guard: guard,
        })
    }

    /// Deletes the files of finished captures that outlived the retention and
    /// that no transfer reads, and returns how many it deleted. The agent
    /// calls it from time to time.
    pub fn sweep(&self) -> usize {
        let Some(retention) = self.settings.retention else {
            return 0;
        };
        let mut book = lock(&self.book);
        let mut deleted = 0;
        for entry in book.entries.iter().chain(book.retired.iter()) {
            let mut life = lock(&entry.life);
            if life.removed || life.in_flight > 0 {
                continue;
            }
            let Stage::Ready(done) = &life.stage else {
                continue;
            };
            if life.ready_at.is_none_or(|t| t.elapsed() < retention) {
                continue;
            }
            match fs::remove_file(&done.path) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => {
                    tracing::warn!(capture_id = %entry.id, path = %done.path.display(), error = %e, "could not remove an expired capture file");
                    continue;
                }
            }
            tracing::info!(capture_id = %entry.id, path = %done.path.display(), "capture file removed after its retention");
            life.removed = true;
            deleted += 1;
        }
        book.retired.retain(|e| !lock(&e.life).removed);
        deleted
    }

    /// Ends every capture that still runs, for the end of the run.
    pub fn finish_all(&self) {
        let entries: Vec<_> = lock(&self.book).entries.clone();
        for e in entries {
            e.end_by(EndedBy::RunEnd);
            let _ = self.finish(&e);
        }
    }
}

/// Releases a transfer slot and its hold on the file when it is dropped.
struct TransferGuard {
    entry: Arc<Entry>,
    busy: Arc<AtomicBool>,
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        {
            let mut life = lock(&self.entry.life);
            life.in_flight = life.in_flight.saturating_sub(1);
        }
        self.busy.store(false, Ordering::Release);
    }
}

/// A finished capture file open for a download. The retention leaves the file
/// alone while the value lives, and no second transfer starts.
pub struct Transfer {
    done: Done,
    start_offset: u64,
    file: Mutex<File>,
    _guard: TransferGuard,
}

impl std::fmt::Debug for Transfer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Transfer")
            .field("start_offset", &self.start_offset)
            .field("bytes", &self.done.bytes)
            .finish_non_exhaustive()
    }
}

impl Transfer {
    /// The size of the whole file.
    pub fn total_bytes(&self) -> u64 {
        self.done.bytes
    }

    /// The `sha256:` digest of the whole file, as `StopCaptureResult` said.
    pub fn digest(&self) -> &str {
        &self.done.digest
    }

    /// The offset of the first byte to send.
    pub fn start_offset(&self) -> u64 {
        self.start_offset
    }

    /// Reads up to `len` bytes at `offset`. The result is shorter than `len`
    /// only at the end of the file.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read, and when it ends before the size
    /// that the capture reported, which means that something changed it.
    pub fn read_at(&self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        use std::io::{Seek, SeekFrom};
        let want = len.min(usize::try_from(self.done.bytes.saturating_sub(offset)).unwrap_or(len));
        let mut buf = vec![0u8; want];
        let mut file = lock(&self.file);
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(&mut buf)?;
        Ok(buf)
    }
}

#[cfg(unix)]
fn create_private_dir(p: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(p)
}

#[cfg(not(unix))]
fn create_private_dir(p: &Path) -> io::Result<()> {
    fs::create_dir_all(p)
}

/// Joins the ring files into one pcapng file and returns its digest.
///
/// The ring files are sections of one format, so concatenating them oldest
/// first gives one valid pcapng file with several sections. A ring with no
/// session gives a file with the section header and the interface description
/// only. The packets are counted from the blocks, which also checks every
/// block length.
///
/// A non empty `keys` goes into every section as one decryption secrets block
/// of pcapng (type 0x0A), right after the interface description, so the lines
/// stand ahead of every packet that they decrypt and the file decrypts with no
/// key log beside it. Wireshark and tshark read such a block like the
/// `tls.keylog_file` preference.
/// The sessions that a capture could not record, by cause (CON-24).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Drops {
    overflow: u64,
    oversize: u64,
    cut_at_stop: u64,
    memory: u64,
    evicted: u64,
}

fn assemble(entry: &Entry, drops: Drops, keys: &str) -> Result<Done, String> {
    let err =
        |what: &str, p: &Path, e: &dyn std::fmt::Display| format!("{what} {}: {e}", p.display());
    let mut files: Vec<(u64, PathBuf)> = Vec::new();
    if entry.ring.exists() {
        let read = fs::read_dir(&entry.ring).map_err(|e| err("read", &entry.ring, &e))?;
        for f in read.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if let Some(i) = name
                .strip_prefix(&format!("{}-", entry.prefix))
                .and_then(|r| r.strip_suffix(".pcapng"))
                .and_then(|n| n.parse::<u64>().ok())
            {
                files.push((i, f.path()));
            }
        }
    }
    files.sort();
    let tmp = entry.out.with_extension("pcapng.part");
    let mut out = BufWriter::new(File::create(&tmp).map_err(|e| err("create", &tmp, &e))?);
    let mut hasher = Sha256::new();
    let mut bytes = 0u64;
    let mut packets = 0u64;
    let (mut sessions_truncated, mut bytes_truncated) = (0u64, 0u64);
    let mut emit = |chunk: &[u8], out: &mut BufWriter<File>| -> io::Result<()> {
        hasher.update(chunk);
        bytes += chunk.len() as u64;
        out.write_all(chunk)
    };
    if files.is_empty() {
        let mut header = section_header(concat!("fps-agent ", env!("CARGO_PKG_VERSION")));
        header.extend_from_slice(&interface_description("fps-synthetic"));
        emit(&header, &mut out).map_err(|e| err("write", &tmp, &e))?;
    }
    for (_, path) in &files {
        let mut input = BufReader::new(File::open(path).map_err(|e| err("open", path, &e))?);
        // Each ring file is one section with one interface description.
        let mut secrets_done = false;
        loop {
            let mut head = [0u8; 8];
            match read_full(&mut input, &mut head) {
                Ok(0) => break,
                Ok(8) => {}
                Ok(_) => return Err(err("read", path, &"a block header is cut")),
                Err(e) => return Err(err("read", path, &e)),
            }
            let kind = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
            let total = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            if total < 12 || !total.is_multiple_of(4) || total > (16 << 20) {
                return Err(err(
                    "read",
                    path,
                    &format!("block length {total} is invalid"),
                ));
            }
            let mut block = vec![0u8; total];
            block[..8].copy_from_slice(&head);
            input
                .read_exact(&mut block[8..])
                .map_err(|e| err("read", path, &e))?;
            if kind == EPB_TYPE {
                packets += 1;
                // Only a frame of the file counts, not one that was evicted.
                if let Some(missing) = truncated_bytes(&block) {
                    sessions_truncated += 1;
                    bytes_truncated += missing;
                }
            }
            emit(&block, &mut out).map_err(|e| err("write", &tmp, &e))?;
            if kind == IDB_TYPE && !keys.is_empty() && !secrets_done {
                secrets_done = true;
                emit(&decryption_secrets(keys.as_bytes()), &mut out)
                    .map_err(|e| err("write", &tmp, &e))?;
            }
        }
    }
    out.flush().map_err(|e| err("write", &tmp, &e))?;
    drop(out);
    fs::rename(&tmp, &entry.out).map_err(|e| err("rename", &tmp, &e))?;
    // The ring is spent. A failure to remove it leaves files and no wrong answer.
    let _ = fs::remove_dir_all(&entry.ring);
    Ok(Done {
        packets,
        bytes,
        dropped: drops.overflow + drops.oversize + drops.cut_at_stop + drops.memory + drops.evicted,
        dropped_overflow: drops.overflow,
        dropped_oversize: drops.oversize,
        cut_at_stop: drops.cut_at_stop,
        dropped_memory: drops.memory,
        dropped_evicted: drops.evicted,
        ended_by: entry.ended_by.get().copied(),
        sessions_truncated,
        bytes_truncated,
        session_limit_bytes: entry.session_limit_bytes,
        digest: format!("sha256:{}", hex(&hasher.finalize())),
        path: entry.out.clone(),
    })
}

fn read_full(r: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fps_capture::{FlowEndpoints, Side, Transport};
    use fps_sched::{LoadProfile, Phase, Schedule, ScheduleConfig, Shape};

    fn handle(objective: Objective) -> fps_sched::RateHandle {
        let profile = LoadProfile::new(vec![Phase::new(
            "steady",
            Duration::from_secs(10),
            Shape::Hold,
            1.0,
            1.0,
        )])
        .unwrap();
        Schedule::new(ScheduleConfig::new(objective, profile, 1))
            .unwrap()
            .rate_handle()
    }

    fn rates() -> Rates {
        let tcp = RateControl::new();
        tcp.register("web", handle(Objective::SessionsPerSecond(30.0)))
            .unwrap();
        tcp.register("web", handle(Objective::SessionsPerSecond(10.0)))
            .unwrap();
        tcp.register("users", handle(Objective::ConcurrentSessions(8)))
            .unwrap();
        let udp = RateControl::new();
        udp.register("dns", handle(Objective::SessionsPerSecond(5.0)))
            .unwrap();
        let entries = ["web", "users", "dns", "idle"].map(String::from).into();
        Rates::new(Some(Arc::new(tcp)), Some(Arc::new(udp)), entries)
    }

    fn sps(entry: &str, r: f64) -> (String, Objective) {
        (entry.into(), Objective::SessionsPerSecond(r))
    }

    #[test]
    fn an_update_spans_both_registries_and_keeps_unnamed_entries() {
        let r = rates();
        r.update(&[sps("web", 80.0), sps("dns", 20.0)]).unwrap();
        assert_eq!(r.total("web"), Some(Objective::SessionsPerSecond(80.0)));
        assert_eq!(r.total("dns"), Some(Objective::SessionsPerSecond(20.0)));
        assert_eq!(r.total("users"), Some(Objective::ConcurrentSessions(8)));
        r.update(&[("users".into(), Objective::ConcurrentSessions(3))])
            .unwrap();
        assert_eq!(r.total("users"), Some(Objective::ConcurrentSessions(3)));
    }

    #[test]
    fn a_refused_update_changes_nothing() {
        let r = rates();
        let before = (r.total("web"), r.total("dns"));
        let bad: [Vec<(String, Objective)>; 6] = [
            vec![sps("web", 1.0), sps("nope", 1.0)],
            vec![sps("web", 1.0), sps("idle", 1.0)],
            vec![sps("dns", 1.0), sps("dns", 2.0)],
            vec![
                sps("dns", 1.0),
                ("web".into(), Objective::ConcurrentSessions(4)),
            ],
            vec![sps("web", 1.0), sps("dns", -1.0)],
            vec![sps("web", 1.0), sps("dns", f64::NAN)],
        ];
        let kinds: Vec<_> = bad
            .iter()
            .map(|u| match r.update(u).unwrap_err() {
                RatesError::Unknown(_) => "unknown",
                RatesError::NotDriven(_) => "not driven",
                RatesError::Duplicate(_) => "duplicate",
                RatesError::Kind { .. } => "kind",
                RatesError::Invalid { .. } => "invalid",
                RatesError::Internal(_) => "internal",
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "unknown",
                "not driven",
                "duplicate",
                "kind",
                "invalid",
                "invalid"
            ]
        );
        assert_eq!((r.total("web"), r.total("dns")), before);
    }

    #[test]
    fn the_cell_is_empty_until_a_capture_is_set() {
        let cell = CaptureCell::new();
        assert!(cell.current().is_none());
        cell.set(Capture::disabled());
        assert!(cell.current().is_some());
        cell.clear();
        assert!(cell.current().is_none());
    }

    #[test]
    fn plan_ids_with_separators_get_distinct_flat_directories() {
        let base = Path::new("/captures");
        let a = plan_dir(base, "run-0001/agent-a");
        let b = plan_dir(base, "run-0001_agent-a");
        assert_ne!(a, b);
        assert_eq!(a.parent(), Some(base));
        assert!(a
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("run-0001_agent-a-"));
        assert_eq!(
            plan_dir(base, "../etc").parent(),
            Some(base),
            "a plan id cannot leave the capture directory"
        );
        assert_eq!(capture_path(base, "p", "c1").extension().unwrap(), "pcapng");
    }

    #[test]
    fn capture_names_must_be_plain() {
        assert!(plain_name("x", "cap-1.a_b").is_ok());
        for bad in ["", ".hidden", "a/b", "..", "a b", "é"] {
            assert!(plain_name("x", bad).is_err(), "{bad:?}");
        }
    }

    /// Puts a capture with a written file of `data` into the book of `caps`,
    /// as `finish` leaves it, and returns the path of the file.
    fn finished(caps: &Captures, plan: &str, id: &str, data: &[u8]) -> PathBuf {
        let path = capture_path(&caps.settings.dir, plan, id);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, data).unwrap();
        let entry = Arc::new(Entry {
            id: id.into(),
            out: path.clone(),
            ring: path.with_extension("ring"),
            prefix: id.into(),
            capture: Capture::disabled(),
            export_tls_keys: false,
            session_limit_bytes: 0,
            started: Instant::now(),
            started_at: SystemTime::now(),
            max_bytes: 0,
            max_duration: None,
            ended_by: OnceLock::new(),
            finishing: AtomicBool::new(true),
            done: Mutex::new(None),
            life: Mutex::new(Life {
                stage: Stage::Ready(Done {
                    packets: 0,
                    bytes: data.len() as u64,
                    dropped: 0,
                    dropped_overflow: 0,
                    dropped_oversize: 0,
                    cut_at_stop: 0,
                    dropped_memory: 0,
                    dropped_evicted: 0,
                    ended_by: None,
                    sessions_truncated: 0,
                    bytes_truncated: 0,
                    session_limit_bytes: 0,
                    digest: format!("sha256:{}", hex(&Sha256::digest(data))),
                    path: path.clone(),
                }),
                ready_at: Some(Instant::now()),
                in_flight: 0,
                removed: false,
            }),
        });
        lock(&caps.book).entries.push(entry);
        path
    }

    fn scratch(name: &str, retention: Option<Duration>) -> Captures {
        let dir =
            std::env::temp_dir().join(format!("fps-agent-unit-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let caps = Captures::new(CaptureSettings {
            dir,
            retention,
            ..CaptureSettings::default()
        });
        lock(&caps.book).plan_id = "p".into();
        caps
    }

    /// Runs one capture with a limit of 1000 bytes on port 80, records one
    /// session per `(server port, bytes)`, and returns what the capture left.
    fn truncating(name: &str, ring: (u64, usize), sessions: &[(u16, usize)]) -> (Captures, Done) {
        truncating_at(name, 0, ring, sessions)
    }

    /// The same for a command that asks for `asked` bytes of each session.
    fn truncating_at(
        name: &str,
        asked: u64,
        ring: (u64, usize),
        sessions: &[(u16, usize)],
    ) -> (Captures, Done) {
        let mut caps = scratch(name, None);
        caps.settings.session_bytes = 1_000;
        // The memory of the computer that runs the test does not matter.
        caps.settings.memory_bytes = Some(DEFAULT_MEMORY_BUDGET);
        (caps.settings.file_bytes, caps.settings.max_files) = ring;
        let entry = caps
            .start("p", "c1", "80", "", 0, 0, None, asked, &[], &[], 1, false)
            .unwrap();
        let capture = caps.cell().current().unwrap();
        for (id, (port, bytes)) in (1u16..).zip(sessions) {
            let flow = FlowEndpoints::new(
                ([10, 0, 0, 1], 40_000 + id).into(),
                ([10, 0, 0, 2], *port).into(),
            )
            .unwrap();
            let session = capture.begin(u64::from(id), flow, Transport::Tcp, Side::Client);
            if let Some(session) = session {
                session.record_out(&vec![7; *bytes]);
            }
        }
        let done = caps.finish(&entry).unwrap();
        (caps, done)
    }

    /// Bug #1046: the command says how much of each session the file keeps, so
    /// a session of 4 MiB can be captured whole, up to the most of the contract.
    #[test]
    fn the_command_sets_the_bytes_of_a_session() {
        const MIB: usize = 1 << 20;
        let all = (64 << 20, 8);
        let (_, done) = truncating_at("whole", 4 << 20, all, &[(80, 4 * MIB), (80, 4 * MIB + 7)]);
        assert_eq!(done.session_limit_bytes, 4 << 20);
        assert_eq!((done.sessions_truncated, done.bytes_truncated), (1, 7));
        assert!(done.bytes > 8 << 20, "{done:?}");

        let most = MAX_SESSION_BYTES as usize;
        let (_, done) = truncating_at("most", MAX_SESSION_BYTES, all, &[(80, most)]);
        assert_eq!((done.sessions_truncated, done.dropped), (0, 0), "{done:?}");
        assert!(done.bytes > MAX_SESSION_BYTES, "{done:?}");

        let caps = scratch("above", None);
        let above = caps.start(
            "p",
            "c1",
            "80",
            "",
            0,
            0,
            None,
            MAX_SESSION_BYTES + 1,
            &[],
            &[],
            1,
            false,
        );
        assert!(
            matches!(above, Err(CaptureError::Invalid(ref m)) if m.contains("max_session_bytes")),
            "{above:?}"
        );
    }

    /// Bug #986: the counts are those of the sessions that are in the file.
    #[test]
    fn only_truncated_sessions_of_the_file_count() {
        let sessions = [(80, 1_500), (81, 9_000), (80, 1_000), (80, 4_000)];
        let (caps, done) = truncating("truncated", (64 << 20, 8), &sessions);
        assert_eq!(done.sessions_truncated, 2, "{done:?}");
        assert_eq!(done.bytes_truncated, 500 + 3_000, "{done:?}");
        assert_eq!(done.session_limit_bytes, 1_000);
        assert_eq!(done.dropped, 0, "truncated sessions are not dropped");
        let file = fs::read(&done.path).unwrap();
        assert_eq!(
            done.digest,
            format!("sha256:{}", hex(&Sha256::digest(&file)))
        );
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }

    #[test]
    fn a_truncated_session_of_an_evicted_ring_file_does_not_count() {
        // Each session fills a ring file of its own, and the ring keeps one.
        let sessions = [(80, 5_000), (80, 1_200)];
        let (caps, done) = truncating("evicted", (2_500, 1), &sessions);
        assert_eq!(done.sessions_truncated, 1, "{done:?}");
        assert_eq!(done.bytes_truncated, 200, "{done:?}");
        // The evicted session is lost, and counts as such (BUG-1024).
        assert_eq!((done.dropped, done.dropped_evicted), (1, 1), "{done:?}");
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }

    /// Records one session of `bytes` to server port `port`.
    fn record(caps: &Captures, id: u16, port: u16, bytes: usize) {
        let flow = FlowEndpoints::new(
            ([10, 0, 0, 1], 40_000 + id).into(),
            ([10, 0, 0, 2], port).into(),
        )
        .unwrap();
        let capture = caps.cell().current().unwrap();
        if let Some(s) = capture.begin(u64::from(id), flow, Transport::Tcp, Side::Client) {
            s.record_out(&vec![7; bytes]);
        }
    }

    /// Starts capture `c1` with the port filter `port` and the limits.
    fn started(
        caps: &Captures,
        port: &str,
        max_bytes: u64,
        max_duration: Option<Duration>,
    ) -> Arc<Entry> {
        caps.start(
            "p",
            "c1",
            port,
            "",
            0,
            max_bytes,
            max_duration,
            0,
            &[],
            &[],
            1,
            false,
        )
        .unwrap()
    }

    /// The server or client TCP ports that the frames of the file carry to
    /// or from port 80 and 81.
    fn server_ports(path: &Path) -> BTreeSet<u16> {
        let file = fs::read(path).unwrap();
        let mut ports = BTreeSet::new();
        let mut at = 0;
        while at < file.len() {
            let word = |o: usize| u32::from_le_bytes(file[o..o + 4].try_into().unwrap());
            let total = word(at + 4) as usize;
            if word(at) == EPB_TYPE {
                // 28 bytes of block, 14 of Ethernet, 20 of IPv4, then TCP.
                let tcp = at + 28 + 34;
                for o in [tcp, tcp + 2] {
                    let port = u16::from_be_bytes([file[o], file[o + 1]]);
                    if port < 40_000 {
                        ports.insert(port);
                    }
                }
            }
            at += total;
        }
        ports
    }

    /// BUG-1024: the sessions that the filter leaves out are in no count, so
    /// a filtered capture fills to `max_bytes` with its own sessions.
    #[test]
    fn a_filtered_capture_fills_to_max_bytes_with_its_port_only() {
        let caps = scratch("filtered", None);
        let entry = started(&caps, "80", 4_096, None);
        for id in 0..4 {
            record(&caps, id, 81, 4_000);
        }
        let capture = entry.capture.clone();
        capture.flush();
        assert_eq!(capture.stats().bytes, 0);
        assert!(caps.over_limit().is_empty());
        for id in 10..14 {
            record(&caps, id, 80, 1_200);
        }
        capture.flush();
        assert_eq!(caps.over_limit().len(), 1);
        let done = caps.finish(&entry).unwrap();
        assert_eq!(done.ended_by, Some(EndedBy::MaxBytes), "{done:?}");
        assert!(done.bytes > 4_096, "{done:?}");
        assert_eq!(server_ports(&done.path), BTreeSet::from([80]));
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }

    #[test]
    fn a_capture_over_its_time_limit_says_max_duration() {
        let caps = scratch("duration", None);
        let entry = started(&caps, "", 0, Some(Duration::from_millis(1)));
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(caps.over_limit().len(), 1);
        // A stop command that comes later does not change the cause.
        entry.end_by(EndedBy::Stop);
        let done = caps.finish(&entry).unwrap();
        assert_eq!(done.ended_by, Some(EndedBy::MaxDuration), "{done:?}");
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }

    #[test]
    fn a_stopped_capture_says_stop_and_one_that_the_run_ends_says_run_end() {
        for (name, stop, expected) in [
            ("by-stop", true, EndedBy::Stop),
            ("by-run-end", false, EndedBy::RunEnd),
        ] {
            let caps = scratch(name, None);
            let entry = started(&caps, "", 0, None);
            if stop {
                entry.end_by(EndedBy::Stop);
            }
            caps.finish_all();
            let done = caps.finish(&entry).unwrap();
            assert_eq!(done.ended_by, Some(expected), "{done:?}");
            let _ = fs::remove_dir_all(&caps.settings.dir);
        }
    }

    #[test]
    fn dropped_counts_the_sessions_lost_to_memory_and_to_eviction() {
        let mut caps = scratch("losses", None);
        (caps.settings.file_bytes, caps.settings.max_files) = (4_000, 1);
        caps.settings.memory_bytes = Some(10_000);
        let entry = started(&caps, "", 0, None);
        // Larger than the budget, so it is never recorded.
        record(&caps, 0, 80, 20_000);
        // Each of these fills a ring file of its own.
        for id in 1..4 {
            record(&caps, id, 80, 3_000);
            entry.capture.flush();
        }
        let done = caps.finish(&entry).unwrap();
        assert_eq!(done.dropped_memory, 1, "{done:?}");
        assert_eq!(done.dropped_evicted, 2, "{done:?}");
        assert_eq!(done.dropped, 3, "{done:?}");
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }

    #[test]
    fn the_budget_is_an_eighth_of_the_available_memory_and_at_most_256_mib() {
        assert_eq!(memory_budget(Some(800 << 20)), 100 << 20);
        assert_eq!(memory_budget(Some(64 << 30)), 256 << 20);
        assert_eq!(memory_budget(None), 256 << 20);
    }

    #[test]
    fn a_transfer_reads_the_file_from_an_offset_and_refuses_what_it_must() {
        let caps = scratch("open", None);
        let data: Vec<u8> = (0..=255u8).cycle().take(1000).collect();
        finished(&caps, "p", "c1", &data);
        let t = caps.open_transfer("p", "c1", 600).unwrap();
        assert_eq!(t.total_bytes(), 1000);
        assert_eq!(t.start_offset(), 600);
        assert_eq!(t.read_at(600, 300).unwrap(), data[600..900]);
        assert_eq!(
            t.read_at(900, 300).unwrap(),
            data[900..],
            "short at the end"
        );
        assert!(t.read_at(1000, 10).unwrap().is_empty());
        // One transfer at a time.
        assert!(matches!(
            caps.open_transfer("p", "c1", 0),
            Err(CaptureError::Busy(_))
        ));
        drop(t);
        // An offset equal to the size is valid and sends no chunk, one beyond is not.
        assert!(caps.open_transfer("p", "c1", 1000).is_ok());
        assert!(matches!(
            caps.open_transfer("p", "c1", 1001),
            Err(CaptureError::Invalid(_))
        ));
        assert!(matches!(
            caps.open_transfer("p", "nope", 0),
            Err(CaptureError::NotFound(_))
        ));
        assert!(matches!(
            caps.open_transfer("other", "c1", 0),
            Err(CaptureError::NotFound(_))
        ));
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }

    #[test]
    fn a_capture_that_runs_cannot_be_downloaded() {
        let caps = scratch("running", None);
        let path = finished(&caps, "p", "c1", b"x");
        for e in lock(&caps.book).entries.iter() {
            lock(&e.life).stage = Stage::Running;
        }
        assert!(matches!(
            caps.open_transfer("p", "c1", 0),
            Err(CaptureError::Precondition(_))
        ));
        let _ = fs::remove_file(path);
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }

    #[test]
    fn the_retention_deletes_old_files_and_spares_a_transfer_in_flight() {
        let caps = scratch("retention", Some(Duration::from_millis(50)));
        let old = finished(&caps, "p", "old", b"old file");
        let busy = finished(&caps, "p", "busy", b"busy file");
        std::thread::sleep(Duration::from_millis(80));
        let held = caps.open_transfer("p", "busy", 0).unwrap();
        assert_eq!(caps.sweep(), 1);
        assert!(!old.exists(), "the expired file is deleted");
        assert!(busy.exists(), "a file with an upload in flight stays");
        assert_eq!(held.read_at(0, 100).unwrap(), b"busy file");
        assert!(matches!(
            caps.open_transfer("p", "old", 0),
            Err(CaptureError::NotFound(_))
        ));
        drop(held);
        assert_eq!(caps.sweep(), 1);
        assert!(!busy.exists(), "the file goes once the upload ended");
        // A new plan retires the captures that it replaces, and the retention
        // still removes their files.
        let third = finished(&caps, "p", "third", b"third file");
        caps.reset("q");
        assert!(caps.find("p", "third").is_none());
        std::thread::sleep(Duration::from_millis(80));
        assert_eq!(caps.sweep(), 1);
        assert!(!third.exists());
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }

    #[test]
    fn without_a_retention_no_file_is_deleted() {
        let caps = scratch("forever", None);
        let kept = finished(&caps, "p", "c1", b"kept");
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(caps.sweep(), 0);
        assert!(kept.exists());
        let _ = fs::remove_dir_all(&caps.settings.dir);
    }
}
