// SPDX-License-Identifier: GPL-3.0-only
//! The scheduler times of the hub thread and of the worker threads of the
//! agent (AGT-32), read from `/proc/self/task` by thread name.
//!
//! The `stack second` line needs to say which thread of the agent falls
//! behind. The lane threads report themselves ([`fps_datapath::LoopStats`]).
//! The hub thread ([`crate::transport::HUB_THREAD`]) and the worker threads
//! (`fps-worker-<id>` of `fps-runtime`, `fps-udp-<id>` of [`crate::udp`]) do
//! not, and no task may run on their runtimes to do it, so the thread that
//! writes the line reads the `schedstat` file of each of them once a second.
//! A read of a few dozen small files costs far less than a millisecond.
//!
//! # Which side a worker serves
//!
//! The engine worker id is `plan worker << 8 | mix entry << 1 | side`, with
//! the side 1 for a server ([`crate::assemble::engine_worker_id`]), so the
//! lowest bit of the number in the thread name names the side. Linux keeps 15
//! characters of a thread name, so `fps-worker-` leaves four digits. A name
//! with 15 characters may be a longer one that was cut, which happens for a
//! plan worker numbered 39 or more: its thread is counted under the side that
//! its cut name gives, which can be wrong. Plans of the guest have eight
//! workers.

use std::path::Path;

use fps_datapath::{parse_schedstat, ThreadTimes};

use crate::transport::HUB_THREAD;

/// What Linux keeps of a thread name.
const COMM_MAX: usize = 15;

/// The sum of the scheduler times of a group of threads, in nanoseconds,
/// since each thread started.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GroupTimes {
    /// The threads of the group that were read.
    pub threads: u64,
    /// Time on a CPU.
    pub cpu_ns: u64,
    /// Time that the threads were runnable and waited for a CPU.
    pub runq_wait_ns: u64,
    /// The times that a thread of the group was put on a CPU.
    pub slices: u64,
}

impl GroupTimes {
    fn add(&mut self, t: ThreadTimes) {
        self.threads += 1;
        self.cpu_ns = self.cpu_ns.saturating_add(t.cpu_ns);
        self.runq_wait_ns = self.runq_wait_ns.saturating_add(t.runq_wait_ns);
        self.slices = self.slices.saturating_add(t.slices);
    }
}

/// The times of the threads that the lanes do not report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ThreadFigures {
    /// The hub thread.
    pub hub: GroupTimes,
    /// The server workers, TCP and UDP.
    pub server_workers: GroupTimes,
    /// The client workers, TCP and UDP.
    pub client_workers: GroupTimes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Hub,
    ServerWorker,
    ClientWorker,
}

/// The group of a thread, from the name in `/proc/<pid>/task/<tid>/comm`.
fn classify(name: &str) -> Option<Kind> {
    if name == HUB_THREAD {
        return Some(Kind::Hub);
    }
    let id = name
        .strip_prefix("fps-worker-")
        .or_else(|| name.strip_prefix("fps-udp-"))?;
    let id: u32 = id.parse().ok()?;
    Some(if id & 1 == 1 {
        Kind::ServerWorker
    } else {
        Kind::ClientWorker
    })
}

/// Reads the threads of a process from `task_dir` (`/proc/self/task`).
/// A thread that ends while it is read, or whose `schedstat` is missing
/// (a kernel without `CONFIG_SCHEDSTATS`), adds nothing.
#[must_use]
pub fn read_threads(task_dir: &Path) -> ThreadFigures {
    let mut figures = ThreadFigures::default();
    let Ok(entries) = std::fs::read_dir(task_dir) else {
        return figures;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(comm) = std::fs::read_to_string(dir.join("comm")) else {
            continue;
        };
        let name = comm.trim_end_matches('\n');
        debug_assert!(name.len() <= COMM_MAX);
        let Some(kind) = classify(name) else {
            continue;
        };
        let Some(times) = std::fs::read_to_string(dir.join("schedstat"))
            .ok()
            .and_then(|t| parse_schedstat(&t))
        else {
            continue;
        };
        match kind {
            Kind::Hub => figures.hub.add(times),
            Kind::ServerWorker => figures.server_workers.add(times),
            Kind::ClientWorker => figures.client_workers.add(times),
        }
    }
    figures
}

/// The times of the threads of this process.
#[must_use]
pub fn read_self() -> ThreadFigures {
    read_threads(Path::new("/proc/self/task"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(dir: &Path, tid: u32, name: &str, schedstat: Option<&str>) {
        let d = dir.join(tid.to_string());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("comm"), format!("{name}\n")).unwrap();
        if let Some(s) = schedstat {
            std::fs::write(d.join("schedstat"), s).unwrap();
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn names_pick_the_hub_and_the_side_of_a_worker() {
        assert_eq!(classify("fps-dp-hub"), Some(Kind::Hub));
        // Plan worker 0, mix 0: client 0, server 1.
        assert_eq!(classify("fps-worker-0"), Some(Kind::ClientWorker));
        assert_eq!(classify("fps-worker-1"), Some(Kind::ServerWorker));
        assert_eq!(classify("fps-worker-258"), Some(Kind::ClientWorker));
        assert_eq!(classify("fps-worker-1793"), Some(Kind::ServerWorker));
        assert_eq!(classify("fps-udp-3"), Some(Kind::ServerWorker));
        // Lane threads, the main thread, and other names are not read here.
        assert_eq!(classify("fps-dp0"), None);
        assert_eq!(classify("fps-agent"), None);
        assert_eq!(classify("fps-worker-x"), None);
        assert_eq!(classify("tokio-runtime-w"), None);
    }

    #[test]
    fn the_times_of_each_group_are_summed_from_the_task_files() {
        let dir = scratch("agt32-threads-sum");
        thread(&dir, 1, "fps-agent", Some("999 999 9\n"));
        thread(&dir, 2, "fps-dp-hub", Some("100 20 3\n"));
        thread(&dir, 3, "fps-worker-0", Some("1000 200 30\n"));
        thread(&dir, 4, "fps-worker-2", Some("2000 400 60\n"));
        thread(&dir, 5, "fps-worker-1", Some("500 50 5\n"));
        thread(&dir, 6, "fps-udp-3", Some("70 7 1\n"));
        thread(&dir, 7, "fps-dp0", Some("5 5 5\n"));
        // No schedstat: not counted.
        thread(&dir, 8, "fps-worker-4", None);
        let f = read_threads(&dir);
        assert_eq!(
            f.hub,
            GroupTimes {
                threads: 1,
                cpu_ns: 100,
                runq_wait_ns: 20,
                slices: 3
            }
        );
        assert_eq!(
            f.client_workers,
            GroupTimes {
                threads: 2,
                cpu_ns: 3000,
                runq_wait_ns: 600,
                slices: 90
            }
        );
        assert_eq!(
            f.server_workers,
            GroupTimes {
                threads: 2,
                cpu_ns: 570,
                runq_wait_ns: 57,
                slices: 6
            }
        );
    }

    #[test]
    fn a_missing_directory_reads_as_zero() {
        let f = read_threads(Path::new("/nonexistent/agt32"));
        assert_eq!(f, ThreadFigures::default());
    }

    /// The threads of this process, by name, through the real `/proc`.
    #[test]
    fn a_named_thread_of_this_process_is_read_by_its_name() {
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let (up_tx, up_rx) = std::sync::mpsc::channel::<()>();
        let t = std::thread::Builder::new()
            .name("fps-worker-9".to_owned())
            .spawn(move || {
                // Burn a little CPU so the times are not all zero.
                let began = std::time::Instant::now();
                let mut x = 0u64;
                while began.elapsed() < std::time::Duration::from_millis(30) {
                    x = x.wrapping_add(1);
                }
                std::hint::black_box(x);
                let _ = up_tx.send(());
                let _ = stop_rx.recv();
            })
            .unwrap();
        up_rx.recv().unwrap();
        let f = read_self();
        let _ = stop_tx.send(());
        t.join().unwrap();
        if std::path::Path::new("/proc/thread-self/schedstat").exists() {
            assert!(f.server_workers.threads >= 1, "{f:?}");
            assert!(f.server_workers.cpu_ns > 0, "{f:?}");
        }
    }
}
