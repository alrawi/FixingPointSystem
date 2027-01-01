// SPDX-License-Identifier: GPL-3.0-only
//! Synthetic names, the commands that a user types, and what a Linux server or
//! a router prints for them.
//!
//! A flow cannot end a loop at a byte that it reads, so a server that echoes
//! each keystroke must know how many will come. Names and commands therefore
//! have an exact length, which the scenario fixes for both sides, and their
//! content comes from the session generator.

use crate::rng::Rng;

const ONSETS: &[&str] = &[
    "b", "d", "f", "g", "h", "k", "l", "m", "n", "p", "r", "s", "t", "v", "z",
];
const VOWELS: &[&str] = &["a", "e", "i", "o", "u"];

/// The shortest and the longest command that [`command`] makes.
pub(crate) const COMMAND_LENGTH: (usize, usize) = (6, 26);

/// The operating system that a server plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum System {
    /// A Linux server with a shell.
    Unix,
    /// A router with a command line in the style of Cisco IOS.
    Router,
}

/// Returns an invented word of exactly `length` lower case letters.
pub(crate) fn word(r: &mut Rng, length: usize) -> String {
    let letters = [ONSETS, VOWELS].into_iter().cycle().take(length);
    letters.map(|set| *r.pick(set)).collect()
}

/// Returns a password of `length` bytes, such as `Tst-kamuri82`. The mark
/// `Tst-` shows that it is no secret of anyone.
pub(crate) fn password(r: &mut Rng, length: usize) -> String {
    format!(
        "Tst-{}{:02}",
        word(r, length.saturating_sub(6)),
        r.below(100)
    )
}

/// Returns the host name of a system, such as `srv-kamur` or `edge-tolin`.
pub(crate) fn host(r: &mut Rng, system: System) -> String {
    let kind = match system {
        System::Unix => *r.pick(&["srv", "app", "db", "build"]),
        System::Router => *r.pick(&["edge", "core", "dist", "acc"]),
    };
    format!("{kind}-{}", word(r, 5))
}

/// Returns an IPv4 address in 10.0.0.0/8 whose text has exactly `length`
/// bytes, 8 to 14.
fn address(r: &mut Rng, length: usize) -> String {
    let mut digits = [1usize; 3];
    let mut left = length.saturating_sub(8);
    while left > 0 {
        let i = r.below(3);
        if digits[i] < 3 {
            digits[i] += 1;
            left -= 1;
        }
        if digits == [3; 3] {
            break;
        }
    }
    let part = |r: &mut Rng, d: usize| match d {
        1 => r.range(1, 9),
        2 => r.range(10, 99),
        _ => r.range(100, 254),
    };
    let [a, b, c] = digits;
    format!("10.{}.{}.{}", part(r, a), part(r, b), part(r, c))
}

/// Whole commands, and commands that end in a name or an address that fills
/// the rest of the length.
struct Commands {
    whole: &'static [&'static str],
    open: &'static [&'static str],
    /// The shortest and the longest text that an open command takes.
    fill: (usize, usize),
}

const UNIX: Commands = Commands {
    whole: &[
        "uptime",
        "ps aux",
        "free -m",
        "ls -la /",
        "uname -a",
        "ip route",
        "last -n 9",
        "netstat -rn",
        "df -h /home",
    ],
    open: &[
        "ls -l ",
        "cat ",
        "tail ",
        "head ",
        "ls -la /home/",
        "cat /var/log/",
    ],
    fill: (2, 14),
};

const ROUTER: Commands = Commands {
    whole: &[
        "sh ver",
        "sh arp",
        "sh clock",
        "show arp",
        "sh logg",
        "sh ip arp",
        "show clock",
        "show users",
        "sh ip route",
        "show version",
        "sh ip int br",
        "show logging",
        "show ip route",
        "show inventory",
        "show processes",
        "show vlan brief",
        "show ip bgp summary",
        "show interfaces status",
        "show mac address-table",
        "show ip interface brief",
    ],
    open: &["ping ", "sh ip ro ", "traceroute ", "show ip route "],
    fill: (8, 14),
};

/// Returns a command of exactly `length` bytes, which must lie within
/// [`COMMAND_LENGTH`].
pub(crate) fn command(r: &mut Rng, system: System, length: usize) -> String {
    let c = match system {
        System::Unix => &UNIX,
        System::Router => &ROUTER,
    };
    let (least, most) = c.fill;
    let fits = |o: &&&str| (least..=most).contains(&length.saturating_sub(o.len()));
    let whole: Vec<&&str> = c.whole.iter().filter(|w| w.len() == length).collect();
    let open: Vec<&&str> = c.open.iter().filter(fits).collect();
    let n = r.below((whole.len() + open.len()).max(1));
    if let Some(w) = whole.get(n) {
        return (**w).to_string();
    }
    let Some(o) = open.get(n - whole.len()) else {
        return word(r, length);
    };
    let rest = length - o.len();
    let name = match system {
        System::Router => address(r, rest),
        System::Unix if rest > 5 => format!("{}.{}", word(r, rest - 4), r.pick(&["log", "txt"])),
        System::Unix => word(r, rest),
    };
    format!("{o}{name}")
}

fn line(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(b"\r\n");
}

/// Renders the output of `command` in lines that end in CRLF. Lists have
/// `lines` entries. The text never holds `$` or `#`, which end a prompt.
pub(crate) fn output(r: &mut Rng, system: System, command: &str, lines: usize, out: &mut Vec<u8>) {
    match system {
        System::Unix => unix(r, command, lines, out),
        System::Router => router(r, command, lines, out),
    }
}

fn clock(r: &mut Rng) -> String {
    format!("{:02}:{:02}:{:02}", r.below(24), r.below(60), r.below(60))
}

fn unix(r: &mut Rng, command: &str, lines: usize, out: &mut Vec<u8>) {
    let first = command.split(' ').next().unwrap_or_default();
    match first {
        "uptime" => {
            let text = format!(
                " {} up {} days, {:2}:{:02},  {} users,  load average: 0.{:02}, 0.{:02}, 0.{:02}",
                clock(r),
                r.range(2, 400),
                r.below(24),
                r.below(60),
                r.range(2, 9),
                r.below(100),
                r.below(100),
                r.below(100)
            );
            line(out, &text);
        }
        "uname" => {
            let name = word(r, 6);
            line(
                out,
                &format!(
                    "Linux {name} 5.15.0-{}-generic x86_64 GNU/Linux",
                    r.range(60, 130)
                ),
            );
        }
        "free" => {
            line(
                out,
                "               total        used        free      shared  buff/cache   available",
            );
            let total = r.range(4, 64) * 1000;
            let used = r.range(900, total / 2);
            line(
                out,
                &format!(
                    "Mem:     {total:>11} {used:>11} {:>11} {:>11} {:>11} {:>11}",
                    total / 4,
                    r.range(1, 400),
                    total / 5,
                    total - used
                ),
            );
            line(
                out,
                &format!("Swap:    {:>11} {:>11} {:>11}", 2047, 0, 2047),
            );
        }
        "df" => {
            line(out, "Filesystem      Size  Used Avail Use% Mounted on");
            let used = r.range(5, 95);
            line(
                out,
                &format!(
                    "/dev/sda2       100G  {used:>3}G  {:>3}G  {used:>2}% /home",
                    100 - used
                ),
            );
        }
        "ps" => {
            line(
                out,
                "USER         PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND",
            );
            for _ in 0..lines {
                let (user, name) = (word(r, 6), word(r, 7));
                line(out, &format!(
                    "{user:<8} {:>7}  {}.{}  {}.{} {:>6} {:>5} ?        Ss   {:02}:{:02}   0:{:02} /usr/sbin/{name}",
                    r.range(1, 99_999), r.below(9), r.below(10), r.below(9), r.below(10),
                    r.range(1000, 900_000), r.range(500, 60_000), r.below(24), r.below(60), r.below(60)
                ));
            }
        }
        "ip" | "netstat" | "last" => {
            for _ in 0..lines {
                let (net, via) = (r.range(1, 250), r.range(1, 250));
                line(
                    out,
                    &format!(
                        "10.{net}.0.0/16 via 10.0.0.{via} dev eth{} proto static metric {}",
                        r.below(3),
                        r.range(1, 9) * 100
                    ),
                );
            }
        }
        "cat" | "tail" | "head" => {
            for _ in 0..lines {
                let (host, name, what) = (word(r, 5), word(r, 6), word(r, 8));
                line(
                    out,
                    &format!(
                        "Dec {:>2} {} {host} {name}[{}]: {what} {} after {} ms",
                        r.range(1, 28),
                        clock(r),
                        r.range(300, 32_000),
                        r.pick(&["finished", "started", "closed", "accepted"]),
                        r.range(1, 900)
                    ),
                );
            }
        }
        _ => {
            line(out, &format!("total {}", r.range(8, 9000)));
            for _ in 0..lines {
                let (owner, n) = (word(r, 6), r.range(4, 12));
                let name = word(r, n);
                line(
                    out,
                    &format!(
                        "-rw-r--r-- 1 {owner} users {:>8} Dec {:>2} {:02}:{:02} {name}.{}",
                        r.range(20, 9_000_000),
                        r.range(1, 28),
                        r.below(24),
                        r.below(60),
                        r.pick(&["log", "txt", "conf", "gz"])
                    ),
                );
            }
        }
    }
}

fn router(r: &mut Rng, command: &str, lines: usize, out: &mut Vec<u8>) {
    let has = |words: &[&str]| words.iter().any(|w| command.contains(w));
    if command.starts_with("ping") {
        line(out, "Type escape sequence to abort.");
        let to = command.rsplit(' ').next().unwrap_or_default();
        line(
            out,
            &format!("Sending 5, 100-byte ICMP Echos to {to}, timeout is 2 seconds:"),
        );
        line(out, "!!!!!");
        let least = r.range(1, 20);
        line(
            out,
            &format!(
                "Success rate is 100 percent (5/5), round-trip min/avg/max = {least}/{}/{} ms",
                least + 1,
                least + r.range(2, 30)
            ),
        );
    } else if has(&["clock"]) {
        line(
            out,
            &format!("{}.{:03} UTC Tue Dec 8 2026", clock(r), r.below(1000)),
        );
    } else if has(&["ver"]) {
        let name = word(r, 6);
        line(
            out,
            "Network Operating System Software, Version 15.7(3)M8, RELEASE SOFTWARE (fc1)",
        );
        line(
            out,
            &format!(
                "{name} uptime is {} weeks, {} days, {} hours",
                r.range(1, 90),
                r.below(7),
                r.below(24)
            ),
        );
        line(out, "System returned to ROM by power-on");
        line(
            out,
            &format!("Processor board ID TST{:08}", r.below(100_000_000)),
        );
        line(out, "3 Gigabit Ethernet interfaces");
        line(out, "Configuration register is 0x2102");
    } else if has(&["int", "vlan", "mac"]) {
        line(
            out,
            "Interface              IP-Address      OK? Method Status                Protocol",
        );
        for i in 0..lines {
            let up = r.below(5) != 0;
            let ip = format!("10.{}.{}.1", r.range(1, 250), r.range(1, 250));
            line(
                out,
                &format!(
                    "GigabitEthernet0/{i:<5} {ip:<15} YES NVRAM  {:<21} {}",
                    if up { "up" } else { "administratively down" },
                    if up { "up" } else { "down" }
                ),
            );
        }
    } else if has(&["arp", "users", "proc", "inv"]) {
        line(
            out,
            "Protocol  Address          Age (min)  Hardware Addr   Type   Interface",
        );
        for _ in 0..lines {
            let ip = format!(
                "10.{}.{}.{}",
                r.range(1, 250),
                r.range(1, 250),
                r.range(1, 250)
            );
            line(
                out,
                &format!(
                    "Internet  {ip:<15} {:>9}   0200.{:04x}.{:04x}  ARPA   GigabitEthernet0/{}",
                    r.range(1, 240),
                    r.below(65_536),
                    r.below(65_536),
                    r.below(8)
                ),
            );
        }
    } else if has(&["logg"]) {
        for _ in 0..lines {
            line(out, &format!(
                "Dec {:>2} {}: %LINEPROTO-5-UPDOWN: Line protocol on Interface GigabitEthernet0/{}, changed state to {}",
                r.range(1, 28), clock(r), r.below(8), r.pick(&["up", "down"])
            ));
        }
    } else {
        for _ in 0..lines {
            line(
                out,
                &format!(
                    "S        10.{}.{}.0/24 [1/0] via 10.0.{}.{}, GigabitEthernet0/{}",
                    r.range(1, 250),
                    r.range(1, 250),
                    r.range(1, 250),
                    r.range(1, 250),
                    r.below(8)
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_commands_have_the_exact_length() {
        let mut r = Rng::new(3);
        for n in 2..=16 {
            assert_eq!(word(&mut r, n).len(), n);
        }
        for n in 8..=24 {
            let p = password(&mut r, n);
            assert!(p.len() == n && p.starts_with("Tst-"), "{p}");
        }
        for n in 8..=14 {
            for _ in 0..50 {
                let a = address(&mut r, n);
                assert_eq!(a.len(), n, "{a}");
                assert!(a.parse::<std::net::Ipv4Addr>().is_ok(), "{a}");
            }
        }
    }

    #[test]
    fn every_length_has_a_real_command_on_both_systems() {
        let mut r = Rng::new(5);
        for (system, c) in [(System::Unix, &UNIX), (System::Router, &ROUTER)] {
            for n in COMMAND_LENGTH.0..=COMMAND_LENGTH.1 {
                for _ in 0..40 {
                    let text = command(&mut r, system, n);
                    assert_eq!(text.len(), n, "{text}");
                    assert!(
                        c.whole.contains(&text.as_str())
                            || c.open.iter().any(|o| text.starts_with(o)),
                        "{system:?} {n}: {text}"
                    );
                }
            }
        }
    }

    #[test]
    fn no_output_holds_the_end_of_a_prompt_or_a_bare_line_feed() {
        let mut r = Rng::new(7);
        for (system, c) in [(System::Unix, &UNIX), (System::Router, &ROUTER)] {
            for first in c.whole.iter().chain(c.open) {
                let mut out = Vec::new();
                output(&mut r, system, first, 12, &mut out);
                let text = String::from_utf8(out).expect("ASCII");
                assert!(text.is_ascii() && text.ends_with("\r\n"), "{first}");
                assert!(!text.contains(['$', '#']), "{first}: {text}");
                assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
            }
        }
    }
}
