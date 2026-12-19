// SPDX-License-Identifier: GPL-3.0-only
//! Bug 828: a port holds its interface in promiscuous mode while it is open.
//!
//! A physical NIC drops the unicast frames for MACs that it does not own, and
//! the agent's hosts use synthetic MACs, so `open_port` takes a reference on
//! the promiscuous mode of the kernel (`PACKET_ADD_MEMBERSHIP`). These tests
//! read `IFF_PROMISC` from `/sys/class/net/<if>/flags` on a veth pair:
//!
//! * `an_open_port_holds_promiscuous_mode_until_the_last_queue_drops`: the
//!   flag is set after `open_port`, stays while one of two queues lives, and
//!   is clear after the last one dropped. `PortInfo::promiscuous` is true.
//! * `a_port_without_promiscuous_mode_leaves_the_flag_clear`: with
//!   `promiscuous: false` the flag stays clear and `PortInfo::promiscuous` is
//!   false.
//! * `a_promiscuous_mode_that_someone_else_set_survives_the_port`: the port
//!   never clears a mode that `ip link set promisc on` set.
//!
//! They need root (`sudo -n` otherwise) and `ip`. `CI=true` or
//! `FPS_REQUIRE_AFXDP=1` turns a skip into a failure.

use std::process::Command;
use std::time::{Duration, Instant};

use fps_backend_afxdp::{open_port, OpenedPort, PortConfig};

const IFF_PROMISC: u32 = 0x100;

fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "{cmd} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

fn required() -> bool {
    std::env::var("CI").is_ok_and(|v| v == "true")
        || std::env::var("FPS_REQUIRE_AFXDP").is_ok_and(|v| v == "1")
}

fn skip(why: &str) {
    assert!(
        !required(),
        "the promiscuous mode test cannot run here and CI requires it: {why}"
    );
    eprintln!("skipping the promiscuous mode test: {why}");
}

/// Whether the kernel can create an AF_XDP socket at all.
fn kernel_has_af_xdp() -> bool {
    const AF_XDP: libc::c_int = 44;
    // SAFETY: `socket` takes no pointers, and the descriptor that it returns
    // is closed at once.
    let fd = unsafe { libc::socket(AF_XDP, libc::SOCK_RAW, 0) };
    if fd >= 0 {
        // SAFETY: `fd` is the descriptor from above, which nothing else owns.
        unsafe { libc::close(fd) };
    }
    fd >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EAFNOSUPPORT)
}

/// Becomes root through `sudo -n` when needed. Returns `true` when the caller
/// should go on, and `false` when the test already ran (or skipped).
fn as_root(test: &str) -> bool {
    if run("id", &["-u"]).is_ok_and(|s| s.trim() == "0") {
        if let Err(e) = run("ip", &["-V"]) {
            skip(&e);
            return false;
        }
        if !kernel_has_af_xdp() {
            skip("the kernel has no AF_XDP sockets");
            return false;
        }
        return true;
    }
    if run("sudo", &["-n", "true"]).is_err() {
        skip("not root and no passwordless sudo");
        return false;
    }
    let exe = std::env::current_exe().unwrap();
    let mut cmd = Command::new("sudo");
    cmd.args(["-n", "env"]);
    for key in ["CI", "FPS_REQUIRE_AFXDP"] {
        if let Ok(v) = std::env::var(key) {
            cmd.arg(format!("{key}={v}"));
        }
    }
    let status = cmd
        .arg(exe)
        .args(["--exact", test, "--nocapture"])
        .status()
        .unwrap();
    assert!(status.success(), "the test failed under sudo");
    false
}

/// A veth pair with two queues on each end, which `Drop` deletes.
struct Pair {
    a: String,
}

impl Pair {
    fn new(tag: &str) -> Result<Self, String> {
        let a = format!("fpsp{tag}a");
        let b = format!("fpsp{tag}b");
        let _ = run("ip", &["link", "del", &a]);
        run(
            "ip",
            &[
                "link",
                "add",
                &a,
                "numrxqueues",
                "2",
                "numtxqueues",
                "2",
                "type",
                "veth",
                "peer",
                "name",
                &b,
                "numrxqueues",
                "2",
                "numtxqueues",
                "2",
            ],
        )?;
        let pair = Self { a };
        for d in [&pair.a, &b] {
            run("ip", &["link", "set", d, "up"])?;
        }
        Ok(pair)
    }

    fn flags(&self) -> u32 {
        let text = std::fs::read_to_string(format!("/sys/class/net/{}/flags", self.a)).unwrap();
        u32::from_str_radix(text.trim().trim_start_matches("0x"), 16).unwrap()
    }

    fn promisc(&self) -> bool {
        self.flags() & IFF_PROMISC != 0
    }

    /// Waits for the flag to reach `want`, because the kernel may close a
    /// socket a moment after the last descriptor dropped.
    fn promisc_becomes(&self, want: bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(2);
        while self.promisc() != want && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.promisc() == want
    }

    fn open(&self, promiscuous: bool) -> OpenedPort {
        let config = PortConfig {
            queues: vec![0, 1],
            promiscuous,
            ..PortConfig::new(self.a.clone())
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match open_port(&config) {
                Ok(p) => return p,
                // A queue of a port that closed is released a moment later.
                Err(e) if e.raw_os_error() == Some(16) && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("opening {}: {e:?}", self.a),
            }
        }
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = run("ip", &["link", "del", &self.a]);
    }
}

const T1: &str = "an_open_port_holds_promiscuous_mode_until_the_last_queue_drops";

#[test]
fn an_open_port_holds_promiscuous_mode_until_the_last_queue_drops() {
    if !as_root(T1) {
        return;
    }
    let pair = Pair::new("1").unwrap();
    assert!(!pair.promisc(), "a new veth is not promiscuous");
    let mut port = pair.open(true);
    assert!(port.info.promiscuous);
    assert!(pair.promisc(), "the port must set IFF_PROMISC");
    // The flag belongs to the port, not to one queue.
    drop(port.queues.remove(0));
    assert!(pair.promisc(), "one queue is still open");
    drop(port);
    assert!(
        pair.promisc_becomes(false),
        "the last queue dropped, so the port must release promiscuous mode"
    );
}

const T2: &str = "a_port_without_promiscuous_mode_leaves_the_flag_clear";

#[test]
fn a_port_without_promiscuous_mode_leaves_the_flag_clear() {
    if !as_root(T2) {
        return;
    }
    let pair = Pair::new("2").unwrap();
    let port = pair.open(false);
    assert!(!port.info.promiscuous);
    assert!(
        !pair.promisc(),
        "promiscuous: false must not set IFF_PROMISC"
    );
    drop(port);
    assert!(!pair.promisc());
}

const T3: &str = "a_promiscuous_mode_that_someone_else_set_survives_the_port";

#[test]
fn a_promiscuous_mode_that_someone_else_set_survives_the_port() {
    if !as_root(T3) {
        return;
    }
    let pair = Pair::new("3").unwrap();
    run("ip", &["link", "set", &pair.a, "promisc", "on"]).unwrap();
    let port = pair.open(true);
    assert!(pair.promisc());
    drop(port);
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        pair.promisc(),
        "the port must not clear the mode of someone else"
    );
}
