// SPDX-License-Identifier: GPL-3.0-only
//! TRN-38 (bug 746) on veth ports with more receive queues than lanes.
//!
//! * `every_receive_queue_has_a_socket_and_none_reaches_the_stack`: a veth pair
//!   with eight receive queues, four lane queues on `dpa`. A frame sent on each
//!   of the eight transmit queues of `dpb` arrives on the same receive queue of
//!   `dpa` and reaches a socket there, and an AF_PACKET socket on `dpa` sees
//!   none, so none went to the kernel stack.
//! * `lanes_complete_sessions_when_the_kernel_changes_the_receive_queue`: the
//!   ports are joined through a bridge in a third namespace whose ports set
//!   the queue of each TCP frame from the low bits of the client port (`tc`
//!   `skbedit queue_mapping`), so frames arrive on other queues than the one
//!   that sent them, and on queues that no lane serves. The helper first
//!   shows from the counters that this happened, then runs the sessions with
//!   four lanes and with one.
//!
//! Both need root (`sudo -n` otherwise), `ip`, and for the second `tc` with
//! `act_skbedit`. `CI=true` or `FPS_REQUIRE_AFXDP=1` turns a skip into a
//! failure. `FPS_RXQ_SESSIONS` (2000) sets the sessions of the second test.

use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fps_backend_afxdp::{open_port, BindMode, OpenedPort, PortConfig, QueueConfig};
use fps_backend_afxdp::{AfXdpQueue, FrameIo};
use fps_datapath::{split_pools, Datapath, DatapathConfig, DatapathError, Lane, RxOnly};
use fps_tcp_own::Pools;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const MARK: &str = "fps-rxq ";
const QUEUES: u32 = 8;
const PORT: u16 = 8080;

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
        "the receive queue test cannot run here and CI requires it: {why}"
    );
    eprintln!("skipping the receive queue test: {why}");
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

fn say(msg: &str) {
    println!("{MARK}{msg}");
    let _ = std::io::stdout().flush();
}

/// Removes the namespaces again.
struct Namespaces(Vec<String>);

impl Drop for Namespaces {
    fn drop(&mut self) {
        for n in &self.0 {
            let _ = run("ip", &["netns", "del", n]);
        }
    }
}

fn ip_n(ns: &str, args: &[&str]) -> Result<String, String> {
    let mut a = vec!["-n", ns];
    a.extend_from_slice(args);
    run("ip", &a)
}

/// `dpa` and `dpb` with eight queues each in `x`, directly paired, or each
/// paired with a port of a bridge in `y`.
fn build(x: &str, y: Option<&str>) -> Result<Namespaces, String> {
    run("ip", &["netns", "add", x])?;
    let mut spaces = Namespaces(vec![x.to_owned()]);
    let q = ["numtxqueues", "8", "numrxqueues", "8"];
    match y {
        None => {
            let mut a = vec!["link", "add", "name", "dpa"];
            a.extend_from_slice(&q);
            a.extend_from_slice(&["type", "veth", "peer", "name", "dpb"]);
            a.extend_from_slice(&q);
            ip_n(x, &a)?;
        }
        Some(y) => {
            run("ip", &["netns", "add", y])?;
            spaces.0.push(y.to_owned());
            for (inner, outer) in [("dpa", "bra"), ("dpb", "brb")] {
                let mut a = vec!["link", "add", "name", inner];
                a.extend_from_slice(&q);
                a.extend_from_slice(&["type", "veth", "peer", "name", outer]);
                a.extend_from_slice(&q);
                a.extend_from_slice(&["netns", y]);
                ip_n(x, &a)?;
            }
            ip_n(y, &["link", "add", "br0", "type", "bridge"])?;
            for p in ["bra", "brb"] {
                ip_n(y, &["link", "set", p, "master", "br0"])?;
            }
            for d in ["br0", "bra", "brb"] {
                ip_n(y, &["link", "set", d, "up"])?;
            }
            // The queue of a TCP frame is the low three bits of the client
            // port: the source port toward the server, the destination port
            // toward the client.
            // FPS_RXQ_NO_TC=1 leaves the choice of the queue to the bridge,
            // for a kernel without act_skbedit (a debugging aid).
            let tc_pairs: &[(&str, &str)] = if std::env::var("FPS_RXQ_NO_TC").is_ok() {
                &[]
            } else {
                &[("brb", "sport"), ("bra", "dport")]
            };
            let mut tc_ok = true;
            'tc: for &(dev, field) in tc_pairs {
                let add = [
                    "netns", "exec", y, "tc", "qdisc", "add", "dev", dev, "clsact",
                ];
                if let Err(e) = run("ip", &add) {
                    eprintln!("{MARK}tc is not usable ({e}); the bridge chooses the queues");
                    tc_ok = false;
                    break;
                }
                for r in 0..QUEUES {
                    let (r, mask) = (r.to_string(), "0x7");
                    let filter = [
                        "netns",
                        "exec",
                        y,
                        "tc",
                        "filter",
                        "add",
                        "dev",
                        dev,
                        "egress",
                        "protocol",
                        "ip",
                        "prio",
                        "1",
                        "u32",
                        "match",
                        "ip",
                        field,
                        &r,
                        mask,
                        "action",
                        "skbedit",
                        "queue_mapping",
                        &r,
                    ];
                    if let Err(e) = run("ip", &filter) {
                        // The helper proves from the counters that frames
                        // arrived on foreign and receive only queues, so a
                        // bridge that spreads them on its own is enough.
                        eprintln!("{MARK}tc is not usable ({e}); the bridge chooses the queues");
                        tc_ok = false;
                        break 'tc;
                    }
                }
            }
            eprintln!("{MARK}queue mapping by tc skbedit: {tc_ok}");
        }
    }
    for d in ["dpa", "dpb"] {
        ip_n(x, &["link", "set", d, "up"])?;
    }
    Ok(spaces)
}

fn open(interface: &str, queues: Vec<u32>) -> OpenedPort {
    let config = PortConfig {
        interface: interface.to_owned(),
        queues,
        queue: QueueConfig {
            mode: BindMode::Auto,
            ..QueueConfig::default()
        },
        promiscuous: true,
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match open_port(&config) {
            Ok(p) => return p,
            Err(e) if e.raw_os_error() == Some(16) && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => panic!("opening {interface}: {e:?}"),
        }
    }
}

/// Runs this test binary again as the helper `name` in the namespace `ns`, and
/// returns the lines that it printed.
fn helper(ns: &str, name: &str, env: &[(&str, String)]) -> Vec<String> {
    let exe = std::env::current_exe().unwrap();
    let mut cmd = Command::new("ip");
    cmd.args(["netns", "exec", ns])
        .arg(exe)
        .args(["--ignored", "--exact", name, "--nocapture"])
        .env("FPS_RXQ_ROLE", "run")
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let lines: Vec<String> = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| l.strip_prefix(MARK).map(str::to_owned))
        .collect();
    let status = child.wait().unwrap();
    for l in &lines {
        eprintln!("{MARK}{l}");
    }
    assert!(status.success(), "the helper {name} failed: {lines:?}");
    lines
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
    cmd.args(["-n", "env", "FPS_AFXDP_UNDER_SUDO=1"]);
    for key in ["CI", "FPS_REQUIRE_AFXDP", "FPS_RXQ_SESSIONS"] {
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

fn number(line: &str, key: &str) -> u64 {
    line.split_whitespace()
        .find_map(|w| w.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("no number {key} in {line:?}"))
}

// ---------------------------------------------------------------------------
// Test 1: every receive queue has a socket
// ---------------------------------------------------------------------------

const T1: &str = "every_receive_queue_has_a_socket_and_none_reaches_the_stack";

#[test]
fn every_receive_queue_has_a_socket_and_none_reaches_the_stack() {
    if !as_root(T1) {
        return;
    }
    let name = format!("rq{}", std::process::id() % 100_000);
    let spaces = match build(&name, None) {
        Ok(s) => s,
        Err(e) => return skip(&format!("the namespace did not come up: {e}")),
    };
    let lines = helper(&name, "helper_every_queue", &[]);
    drop(spaces);
    let r = lines
        .iter()
        .find(|l| l.starts_with("queues "))
        .expect("a queues line");
    assert_eq!(number(r, "rx_before"), 8, "{r}");
    assert_eq!(number(r, "rx_after"), 8, "{r}");
    assert_eq!(number(r, "rx_only"), 4, "{r}");
    assert_eq!(number(r, "received"), 8, "{r}");
    assert_eq!(number(r, "stack"), 0, "{r}");
}

/// An AF_PACKET socket on `interface` that sees what the kernel stack sees.
fn packet_socket(interface: &str) -> libc::c_int {
    let proto = i32::from((libc::ETH_P_ALL as u16).to_be());
    // SAFETY: `socket` takes no pointers.
    let fd = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW | libc::SOCK_NONBLOCK, proto) };
    assert!(
        fd >= 0,
        "AF_PACKET socket: {}",
        std::io::Error::last_os_error()
    );
    let name = std::ffi::CString::new(interface).unwrap();
    // SAFETY: `name` is a valid C string.
    let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
    // SAFETY: an all zero `sockaddr_ll` is a valid value.
    let mut addr: libc::sockaddr_ll = unsafe { std::mem::zeroed() };
    addr.sll_family = libc::AF_PACKET as u16;
    addr.sll_protocol = (libc::ETH_P_ALL as u16).to_be();
    addr.sll_ifindex = i32::try_from(index).unwrap();
    // SAFETY: `addr` is a valid `sockaddr_ll` of the size that is passed.
    let rc = unsafe {
        libc::bind(
            fd,
            std::ptr::addr_of!(addr).cast(),
            std::mem::size_of::<libc::sockaddr_ll>() as u32,
        )
    };
    assert_eq!(rc, 0, "bind AF_PACKET: {}", std::io::Error::last_os_error());
    fd
}

fn probe(queue: u8) -> Vec<u8> {
    let mut f = vec![0xff; 6];
    f.extend_from_slice(&[0x02, 0, 0, 0, 0x38, queue]);
    f.extend_from_slice(&0x88b5u16.to_be_bytes());
    f.extend_from_slice(&[0x74, 0x6e, queue]);
    f.resize(60, 0);
    f
}

#[test]
#[ignore = "started by the receive queue test inside a namespace"]
fn helper_every_queue() {
    if std::env::var("FPS_RXQ_ROLE").is_err() {
        return;
    }
    let mut a = open("dpa", vec![0, 1, 2, 3]);
    let mut b = open("dpb", (0..QUEUES).collect());
    let info = &a.info;
    let sock = packet_socket("dpa");
    let mut received = 0;
    for q in 0..QUEUES {
        let frame = probe(u8::try_from(q).unwrap());
        let tx: &mut AfXdpQueue = &mut b.queues[q as usize];
        assert_eq!(tx.send_batch(&[&frame]).unwrap(), 1);
        tx.flush().unwrap();
        let rx: &mut AfXdpQueue = if q < 4 {
            &mut a.queues[q as usize]
        } else {
            &mut a.rx_only[q as usize - 4]
        };
        assert_eq!(rx.queue_id(), q);
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut got = false;
        while !got && Instant::now() < deadline {
            rx.recv_batch(16, &mut |f| got |= f == frame.as_slice())
                .unwrap();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            got,
            "the probe of queue {q} did not reach the socket of queue {q}"
        );
        received += 1;
    }
    // Whatever reached the kernel stack shows on the packet socket.
    let mut stack = 0;
    let mut buf = [0u8; 2048];
    loop {
        // SAFETY: `buf` is valid for `buf.len()` bytes.
        let n = unsafe { libc::recv(sock, buf.as_mut_ptr().cast(), buf.len(), 0) };
        if n <= 0 {
            break;
        }
        if buf[12..14] == 0x88b5u16.to_be_bytes() {
            stack += 1;
        }
    }
    say(&format!(
        "queues rx_before={} tx_before={} rx_after={} tx_after={} rx_only={} received={received} stack={stack}",
        info.rx_queues_before,
        info.tx_queues_before,
        info.rx_queues_after,
        info.tx_queues_after,
        info.rx_only.len()
    ));
}

// ---------------------------------------------------------------------------
// Test 2: sessions with the queue changed by the kernel
// ---------------------------------------------------------------------------

const T2: &str = "lanes_complete_sessions_when_the_kernel_changes_the_receive_queue";

#[test]
fn lanes_complete_sessions_when_the_kernel_changes_the_receive_queue() {
    if !as_root(T2) {
        return;
    }
    let sessions = std::env::var("FPS_RXQ_SESSIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000u64);
    for lanes in [4u32, 1] {
        let name = format!("rx{}x{lanes}", std::process::id() % 100_000);
        let bridge = format!("{name}b");
        let spaces = match build(&name, Some(&bridge)) {
            Ok(s) => s,
            Err(e) => {
                let _ = Namespaces(vec![name.clone(), bridge.clone()]);
                assert!(!required(), "the bridge namespace did not come up: {e}");
                return skip(&format!("the bridge namespace did not come up: {e}"));
            }
        };
        let lines = helper(
            &name,
            "helper_sessions",
            &[
                ("FPS_RXQ_LANES", lanes.to_string()),
                ("FPS_RXQ_SESSIONS", sessions.to_string()),
            ],
        );
        drop(spaces);
        let proof = lines
            .iter()
            .find(|l| l.starts_with("proof "))
            .expect("a proof line");
        assert!(number(proof, "foreign") > 0 || lanes == 1, "{proof}");
        assert!(number(proof, "rx_only") > 0, "{proof}");
        let r = lines
            .iter()
            .find(|l| l.starts_with("result "))
            .expect("a result line");
        assert_eq!(number(r, "sessions"), sessions, "{r}");
        assert_eq!(number(r, "failed"), 0, "{r}");
        assert_eq!(number(r, "bad_bytes"), 0, "{r}");
        assert_eq!(number(r, "dropped"), 0, "{r}");
    }
}

fn answer(seed: u8) -> Vec<u8> {
    (0..1024)
        .map(|i| u8::try_from(i % 251).unwrap_or(0) ^ seed)
        .collect()
}

#[test]
#[ignore = "started by the receive queue test inside a namespace"]
fn helper_sessions() {
    if std::env::var("FPS_RXQ_ROLE").is_err() {
        return;
    }
    let lanes: usize = std::env::var("FPS_RXQ_LANES").unwrap().parse().unwrap();
    let sessions: u64 = std::env::var("FPS_RXQ_SESSIONS").unwrap().parse().unwrap();
    let ids: Vec<u32> = (0..u32::try_from(lanes).unwrap()).collect();
    let (mut a, mut b) = (open("dpa", ids.clone()), open("dpb", ids));
    say(&format!(
        "ports lanes={lanes} rx_before={} rx_after={} rx_only={}",
        a.info.rx_queues_before,
        a.info.rx_queues_after,
        a.info.rx_only.len()
    ));
    let pools = Pools::counts(64, 64, None).unwrap();
    let lane_list: Vec<Lane> = split_pools(&pools, lanes)
        .unwrap()
        .into_iter()
        .map(|pools| Lane {
            client: Box::new(a.queues.remove(0)),
            server: Box::new(b.queues.remove(0)),
            pools,
        })
        .collect();
    let boxed = |v: Vec<AfXdpQueue>| -> Vec<Box<dyn FrameIo>> {
        v.into_iter()
            .map(|q| Box::new(q) as Box<dyn FrameIo>)
            .collect()
    };
    let rx_only = RxOnly {
        client: boxed(std::mem::take(&mut a.rx_only)),
        server: boxed(std::mem::take(&mut b.rx_only)),
    };
    let dp = Datapath::start_on_queues(lane_list, rx_only, DatapathConfig::default()).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    let mut listener = dp.listen(PORT).unwrap();
    runtime.spawn(async move {
        while let Ok((mut session, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut request = [0u8; 64];
                if session.read_exact(&mut request).await.is_err() {
                    return;
                }
                let _ = session.write_all(&answer(request[0])).await;
                let mut rest = Vec::new();
                let _ = session.read_to_end(&mut rest).await;
            });
        }
    });
    let addrs = |s: &fps_tcp_own::HostSlice| -> Vec<IpAddr> {
        (0..s.hosts())
            .filter_map(|i| s.address(i))
            .map(|x| IpAddr::V4(Ipv4Addr::from(x)))
            .collect()
    };
    let (clients, servers) = (addrs(&pools.client), addrs(&pools.server));
    let connector = dp.connector();
    let (failed, bad, done) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
    );
    let phase = |count: u64, first: u64| {
        let next = Arc::new(AtomicU64::new(first));
        runtime.block_on(async {
            let mut workers = Vec::new();
            for _ in 0..64 {
                let (connector, next, failed, bad, done) = (
                    connector.clone(),
                    Arc::clone(&next),
                    Arc::clone(&failed),
                    Arc::clone(&bad),
                    Arc::clone(&done),
                );
                let (clients, servers) = (clients.clone(), servers.clone());
                workers.push(tokio::spawn(async move {
                    loop {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if n >= first + count {
                            return;
                        }
                        let c = usize::try_from(n % clients.len() as u64).unwrap();
                        let per = servers.len() / lanes;
                        let lane = c / (clients.len() / lanes);
                        let s = lane * per + usize::try_from(n / 7).unwrap() % per;
                        let dst = SocketAddr::new(servers[s], PORT);
                        match connector.connect(clients[c], dst).await {
                            Ok(mut session) => {
                                let seed = u8::try_from(n % 200).unwrap() + 1;
                                let mut got = vec![0u8; 1024];
                                let fine = session.write_all(&[seed; 64]).await.is_ok()
                                    && session.read_exact(&mut got).await.is_ok();
                                if !fine {
                                    failed.fetch_add(1, Ordering::Relaxed);
                                } else if got != answer(seed) {
                                    bad.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                            Err(e) => {
                                let _: &DatapathError = &e;
                                eprintln!("connect {n}: {e}");
                                failed.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        done.fetch_add(1, Ordering::Relaxed);
                    }
                }));
            }
            for w in workers {
                w.await.unwrap();
            }
        });
    };
    // The proof first: a short run, and the counters must show frames on
    // foreign queues and on receive only queues.
    phase(200, 1_000_000);
    let stats = dp.stats();
    let sum = |f: &dyn Fn(&fps_datapath::LaneStats) -> u64| stats.iter().map(f).sum::<u64>();
    let foreign = sum(&|s| s.handoff_client.handoff_out + s.handoff_server.handoff_out);
    let rx_only_frames =
        sum(&|s| s.handoff_client.rx_only_frames + s.handoff_server.rx_only_frames);
    let per_queue: Vec<String> = stats
        .iter()
        .flat_map(|s| {
            s.handoff_client
                .rx_by_queue
                .iter()
                .chain(s.handoff_server.rx_by_queue.iter())
        })
        .map(|(q, n)| format!("{q}:{n}"))
        .collect();
    say(&format!(
        "proof foreign={foreign} rx_only={rx_only_frames} queues={}",
        per_queue.join(",")
    ));
    assert!(
        rx_only_frames > 0,
        "no frame arrived on a receive only queue: the bridge did not change the queues"
    );
    if lanes > 1 {
        assert!(foreign > 0, "no frame arrived on a foreign queue");
    }
    done.store(0, Ordering::Relaxed);
    phase(sessions, 0);
    let stats = dp.stats();
    let dropped: u64 = stats
        .iter()
        .map(|s| s.handoff_client.handoff_dropped + s.handoff_server.handoff_dropped)
        .sum();
    let handoff_in: u64 = stats
        .iter()
        .map(|s| s.handoff_client.handoff_in + s.handoff_server.handoff_in)
        .sum();
    say(&format!(
        "result sessions={} failed={} bad_bytes={} dropped={dropped} handoff_in={handoff_in}",
        done.load(Ordering::Relaxed),
        failed.load(Ordering::Relaxed),
        bad.load(Ordering::Relaxed)
    ));
    drop(dp.stop());
}
