// SPDX-License-Identifier: GPL-3.0-only
//! Interpreter tests: every telnet scenario runs with its client and server
//! against each other over the in memory duplex, and the bytes in each
//! direction parse as the Telnet dialogue that the scenario describes. The
//! parser below follows RFC 854 and RFC 855.

mod common;

use common::{run, scenarios, scenarios_with};
use fps_flow::Value;

const SE: u8 = 240;
const SB: u8 = 250;
const WILL: u8 = 251;
const DONT: u8 = 254;
const IAC: u8 = 255;

/// The commands and the data of one direction.
#[derive(Debug, Default)]
struct Stream {
    /// Option commands, as the verb and the option.
    options: Vec<(u8, u8)>,
    /// Subnegotiations, as the option and its content.
    subs: Vec<(u8, Vec<u8>)>,
    /// What is left, which the user types or reads.
    data: Vec<u8>,
}

fn parse(bytes: &[u8]) -> Stream {
    let mut s = Stream::default();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != IAC {
            s.data.push(bytes[i]);
            i += 1;
            continue;
        }
        match bytes[i + 1] {
            SB => {
                let option = bytes[i + 2];
                let end = bytes[i..]
                    .windows(2)
                    .position(|w| w == [IAC, SE])
                    .expect("IAC SE ends a subnegotiation");
                s.subs.push((option, bytes[i + 3..i + end].to_vec()));
                i += end + 2;
            }
            verb @ WILL..=DONT => {
                s.options.push((verb, bytes[i + 2]));
                i += 3;
            }
            other => panic!("unexpected command {other} at {i}"),
        }
    }
    s
}

/// Checks that `answers` holds one answer to every request of `asks`, where
/// WILL and WONT answer DO, and DO and DONT answer WILL (RFC 855).
fn answered(name: &str, asks: &Stream, answers: &Stream) {
    for (verb, option) in &asks.options {
        let want: [u8; 2] = match *verb {
            WILL => [253, 254],
            253 => [251, 252],
            _ => continue,
        };
        let n = answers
            .options
            .iter()
            .filter(|(v, o)| o == option && want.contains(v))
            .count();
        assert_eq!(n, 1, "{name}: option {option} after {verb}");
    }
}

fn text(data: &[u8]) -> &str {
    std::str::from_utf8(data).expect("the sessions are ASCII")
}

#[tokio::test(start_paused = true)]
async fn every_option_gets_one_answer() {
    for (name, s) in scenarios() {
        let r = run(&s, 42, 1).await;
        assert!(r.client.is_ok(), "{name} client: {:?}", r.client);
        assert!(r.server.is_ok(), "{name} server: {:?}", r.server);
        let (c, v) = (parse(&r.c2s), parse(&r.s2c));
        answered(&name, &v, &c);
        // The offers of a client that the server takes up by asking itself are
        // answered by that request.
        answered(&name, &c, &v);
        if name == "login_failed" {
            assert!(c.subs.is_empty(), "a scanner offers nothing");
            continue;
        }
        let (_, size) = c.subs.iter().find(|(o, _)| *o == 31).expect("NAWS");
        assert!(
            size.len() == 4 && size[1] >= 80 && size[3] >= 24,
            "{size:?}"
        );
        assert!(c.subs.contains(&(24, b"\0xterm".to_vec())), "{:?}", c.subs);
        assert!(v.subs.contains(&(24, vec![1])), "{:?}", v.subs);
    }
}

#[tokio::test(start_paused = true)]
async fn each_keystroke_is_one_write_and_comes_back() {
    for (name, s) in scenarios() {
        if name == "login_failed" {
            continue;
        }
        let r = run(&s, 7, 1).await;
        let single = |ends: &[usize]| ends.windows(2).filter(|w| w[1] - w[0] == 1).count();
        // User 7, password 12, and the commands of 8, 13, 20, and 11 keys. The
        // shell ends with Ctrl-D.
        let end = usize::from(name == "shell_session");
        assert_eq!(single(&r.c2s_ends), 7 + 12 + 52 + end, "{name}");
        assert_eq!(single(&r.s2c_ends), 7 + 52, "{name}");

        let (typed, seen) = (parse(&r.c2s).data, parse(&r.s2c).data);
        let lines: Vec<&str> = text(&typed).split("\r\0").collect();
        let seen = text(&seen);
        assert!(
            !seen.contains(lines[1]),
            "{name}: the password is not echoed"
        );
        for line in lines.iter().enumerate().filter(|(i, _)| (2..6).contains(i)) {
            let shown = format!("{}\r\n", line.1);
            assert!(seen.contains(&shown), "{name}: {shown:?}");
        }
        // The router ends with a typed line, and the shell with Ctrl-D.
        let want = if name == "shell_session" { 7 } else { 8 };
        assert_eq!(lines.len(), want, "{name}: {lines:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn sessions_differ_and_both_sides_follow_the_parameters() {
    let over = [
        ("commands", Value::Int(6)),
        ("lengths", Value::Str("6,26".into())),
        ("user_length", Value::Int(16)),
        ("password_length", Value::Int(8)),
        ("lines", Value::Int(40)),
        ("attempts", Value::Int(1)),
    ];
    for (name, s) in scenarios_with(&over) {
        let mut all = std::collections::BTreeSet::new();
        for id in 1..=20 {
            let r = run(&s, 3, id).await;
            assert!(r.client.is_ok(), "{name} client: {:?}", r.client);
            assert!(r.server.is_ok(), "{name} server: {:?}", r.server);
            assert!(all.insert(r.c2s), "{name}: two equal sessions");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_failed_login_is_refused_as_often_as_it_is_tried() {
    for attempts in [1, 3, 9] {
        for (name, s) in scenarios_with(&[("attempts", Value::Int(attempts))]) {
            if name != "login_failed" {
                continue;
            }
            let r = run(&s, 42, 1).await;
            let seen = parse(&r.s2c).data;
            let n = text(&seen).matches("Login incorrect\r\n").count();
            assert_eq!(n as i64, attempts);
            let typed = parse(&r.c2s).data;
            assert_eq!(text(&typed).matches("Tst-").count() as i64, attempts);
        }
    }
}

/// The manifest estimates the payload of a session at the default parameters,
/// which the controller uses to turn a rate in bits into sessions.
#[tokio::test(start_paused = true)]
async fn default_parameters_move_the_expected_bytes() {
    let text = std::fs::read_to_string(common::module_dir().join("manifest.yaml")).unwrap();
    let doc: serde_yaml::Value = serde_yaml::from_str(&text).unwrap();
    let all = scenarios();
    assert_eq!(doc["expected_bytes"].as_mapping().unwrap().len(), all.len());
    for (name, s) in all {
        let mut sum = 0;
        for id in 1..=200 {
            let r = run(&s, 42, id).await;
            sum += r.c2s.len() + r.s2c.len();
        }
        let (mean, want) = (
            sum as f64 / 200.0,
            doc["expected_bytes"][&name].as_f64().unwrap(),
        );
        assert!(
            (mean / want - 1.0).abs() < 0.05,
            "{name}: {mean} and {want}"
        );
    }
}
