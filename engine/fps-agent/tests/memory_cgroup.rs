// SPDX-License-Identifier: GPL-3.0-only
//! The memory guard in a cgroup whose limit the page cache has filled (bug
//! 765).
//!
//! It needs root and a memory cgroup that it may create, v1 or v2, and a
//! filesystem with a page cache of its own (not tmpfs) under the target
//! directory with 400 MiB free. Without them it says why and passes:
//!
//! ```text
//! sudo -E cargo test -p fps-agent --test memory_cgroup -- --nocapture
//! ```
//!
//! The test makes the cgroup, starts itself again as a child that joins it,
//! and removes it afterwards.

#![allow(clippy::expect_used, clippy::panic)]

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fps_agent::assemble::Sides;
use fps_agent::memory::{parse_memory_stat, MemorySetting, PROBE_INTERVAL};
use fps_backend_afxdp::BackendKind;

/// The environment variable that names the cgroup to the child.
const CHILD: &str = "FPS_TEST_CGROUP";
const TEST: &str = "a_cgroup_full_of_page_cache_still_admits_sessions";
const MIB: u64 = 1024 * 1024;
const LIMIT: u64 = 320 * MIB;

/// A memory cgroup that is removed when the value drops.
struct Cgroup(PathBuf);

impl Drop for Cgroup {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir(&self.0) {
            say(&format!("cannot remove {}: {e}", self.0.display()));
        }
    }
}

/// Writes past the capture of the test harness, so a skip is always seen.
fn say(text: &str) {
    let _ = writeln!(std::io::stderr(), "{TEST}: {text}");
}

/// Whether `path` is on a tmpfs, whose pages the kernel cannot reclaim
/// without swap, so the child would be killed.
fn on_tmpfs(path: &Path) -> bool {
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    mounts
        .lines()
        .filter_map(|line| {
            let mut parts = line.split(' ').skip(1);
            let (point, kind) = (parts.next()?, parts.next()?);
            path.starts_with(point).then_some((point.len(), kind))
        })
        .max_by_key(|(len, _)| *len)
        .is_some_and(|(_, kind)| kind == "tmpfs")
}

/// Makes a cgroup with a limit of [`LIMIT`], or says why it cannot.
fn make_cgroup() -> Result<Cgroup, String> {
    let own = fs::read_to_string("/proc/self/cgroup").map_err(|e| e.to_string())?;
    let v1 = own.lines().find_map(|line| {
        let mut parts = line.splitn(3, ':');
        let (_, controllers, path) = (parts.next()?, parts.next()?, parts.next()?);
        controllers
            .split(',')
            .any(|c| c == "memory")
            .then(|| path.trim_end_matches('/').to_owned())
    });
    let name = format!("fps-test-{}", std::process::id());
    let (dir, limit) = match v1 {
        Some(path) => (
            format!("/sys/fs/cgroup/memory{path}/{name}"),
            "memory.limit_in_bytes",
        ),
        None => (format!("/sys/fs/cgroup/{name}"), "memory.max"),
    };
    fs::create_dir(&dir).map_err(|e| format!("cannot create {dir}: {e}"))?;
    let group = Cgroup(PathBuf::from(dir));
    let file = group.0.join(limit);
    if !file.exists() {
        return Err("the memory controller is not enabled for a new cgroup".into());
    }
    fs::write(&file, LIMIT.to_string()).map_err(|e| format!("cannot set the limit: {e}"))?;
    Ok(group)
}

/// Reads one number of the cgroup, whichever version names it.
fn number(group: &Path, names: [&str; 2]) -> u64 {
    names
        .iter()
        .find_map(|n| fs::read_to_string(group.join(n)).ok())
        .and_then(|t| t.trim().parse().ok())
        .expect("a number of the cgroup")
}

/// Writes and reads a file larger than the limit, so that the page cache
/// fills the cgroup.
fn fill_page_cache(path: &Path) {
    let block = vec![0x5au8; MIB as usize];
    let mut file = File::create(path).expect("create the cache file");
    for i in 0..384 {
        file.write_all(&block).expect("write the cache file");
        // Clean pages are reclaimed at once, dirty ones are not.
        if i % 16 == 15 {
            file.sync_data().expect("sync the cache file");
        }
    }
    file.sync_all().expect("sync the cache file");
    let mut file = File::open(path).expect("open the cache file");
    let mut sink = vec![0u8; MIB as usize];
    while file.read(&mut sink).expect("read the cache file") > 0 {}
}

fn child(group: &Path) {
    fs::write(group.join("cgroup.procs"), std::process::id().to_string()).expect("join the cgroup");
    let build = || {
        MemorySetting::Auto
            .build(BackendKind::AfXdp, Sides::Both)
            .expect("a guard")
    };
    let guard = build();
    let floor = guard.limits().floor;
    assert!(
        guard.limits().available <= LIMIT,
        "the limit does not count"
    );

    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cache-{}", std::process::id()));
    fill_page_cache(&path);
    std::thread::sleep(PROBE_INTERVAL * 20);

    let usage = number(group, ["memory.current", "memory.usage_in_bytes"]);
    let stat = fs::read_to_string(group.join("memory.stat")).expect("memory.stat");
    let cache = parse_memory_stat(&stat, "total_inactive_file")
        .or_else(|| parse_memory_stat(&stat, "inactive_file"))
        .expect("the inactive file pages");
    let sides: Vec<_> = (0..16).map(|_| guard.admit(false)).collect();
    let late = build();
    std::thread::sleep(Duration::from_millis(100));
    let report = guard.report();
    let removed = fs::remove_file(&path);

    say(&format!(
        "limit {} MiB, usage {} MiB, inactive file {} MiB, floor {} MiB, available to a guard \
         built now {} MiB",
        LIMIT / MIB,
        usage / MIB,
        cache / MIB,
        floor / MIB,
        late.limits().available / MIB
    ));
    removed.expect("remove the cache file");
    assert!(
        LIMIT.saturating_sub(usage) < floor,
        "the page cache did not fill the cgroup"
    );
    assert!(sides.iter().all(Result::is_ok), "{}", report.line());
    assert_eq!(report.refused(), 0, "{}", report.line());
    // A run that starts while the cache is full gets a budget too.
    assert!(late.limits().available > LIMIT / 2, "{:?}", late.limits());
}

#[test]
fn a_cgroup_full_of_page_cache_still_admits_sessions() {
    if let Some(group) = std::env::var_os(CHILD) {
        return child(Path::new(&group));
    }
    if on_tmpfs(Path::new(env!("CARGO_TARGET_TMPDIR"))) {
        return say("skipped, the target directory is on a tmpfs");
    }
    let group = match make_cgroup() {
        Ok(group) => group,
        Err(why) => {
            return say(&format!(
                "skipped, it needs root and a memory cgroup: {why}"
            ))
        }
    };
    let status = Command::new(std::env::current_exe().expect("the test binary"))
        .args([TEST, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, &group.0)
        .status()
        .expect("start the child");
    assert!(status.success(), "the child failed in the cgroup: {status}");
}
