// SPDX-License-Identifier: GPL-3.0-only
//! `fps-agent module test` (AGT-36). Each fixture is a small module with one
//! fault that an author makes, and the first party modules pass or say what
//! they skip.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fps_agent::module_test::{self, Options};
use serde_json::Value as Json;

/// The client and the server of the plain fixture: a request line and a reply
/// of `vars.size` bytes.
const CLIENT: &str = r#"
      - connect: { port: 9000 }
      - send: "REQ\r\n"
      - expect: { bytes: "{{ vars.size }}", timeout_ms: 1000 }
      - close: fin
"#;
const SERVER: &str = r#"
      - accept: { port: 9000 }
      - expect: { pattern: "\r\n", timeout_ms: 2000 }
      - send: "{{ fill(vars.size) }}"
      - close: fin
"#;

struct Module {
    dir: PathBuf,
}

/// Writes a module with one scenario `s` of one flow `f`. `size` is its one
/// parameter, from 1 to 64 KiB.
fn module(name: &str, size: u64, expected: u64, client: &str, server: &str) -> Module {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("module_test");
    let dir = root.join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("scenarios")).expect("directory");
    let manifest = format!(
        r#"# A fixture of the module test.
apiVersion: fixingpoint.dev/v1alpha1
kind: Module
name: {name}
version: 0.1.0
type: app
summary: A fixture.
engine_api: ">=0.2, <0.3"
license: GPL-3.0-only
provides:
  - {{ protocol: fixture, transport: tcp, port: 9000 }}
parameters:
  type: object
  additionalProperties: false
  properties:
    size: {{ type: integer, minimum: 1, maximum: 65536, default: {size} }}
scenarios:
  - scenarios/s.yaml
expected_bytes:
  s: {expected}   # payload of one session
provenance: {{ source: synthetic }}
"#
    );
    fs::write(dir.join("manifest.yaml"), manifest).expect("manifest");
    let server = if server.is_empty() {
        String::new()
    } else {
        format!("    server:{server}")
    };
    let scenario = format!(
        "scenario: s\nvars:\n  size: {size}\nflows:\n  - id: f\n    module: {name}\n    client:{client}{server}"
    );
    fs::write(dir.join("scenarios/s.yaml"), scenario).expect("scenario");
    Module { dir }
}

/// Runs `fps-agent module` and returns the exit code and both outputs.
fn agent(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_fps-agent"))
        .arg("module")
        .args(args)
        .output()
        .expect("run fps-agent");
    (
        out.status.code().expect("exit code"),
        String::from_utf8(out.stdout).expect("stdout"),
        String::from_utf8(out.stderr).expect("stderr"),
    )
}

fn test(m: &Module, more: &[&str]) -> (i32, String) {
    let dir = m.dir.to_str().expect("path");
    let mut args = vec!["test", dir, "--seed", "7"];
    args.extend_from_slice(more);
    let (code, out, err) = agent(&args);
    (code, format!("{out}{err}"))
}

fn has(out: &str, parts: &[&str]) {
    for part in parts {
        assert!(out.contains(part), "no {part:?} in:\n{out}");
    }
}

#[test]
fn a_right_module_passes_and_says_what_ran() {
    let m = module("right", 64, 69, CLIENT, SERVER);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 0, "{out}");
    has(&out, &["seed 7", "ok: scenario s", "69 bytes per session"]);
    // What a pass does not prove, and last what was run.
    has(&out, &["one author", "tshark"]);
    let last = out.trim_end().lines().last().expect("a line");
    assert!(last.starts_with("passed: ran 1 scenarios"), "{out}");
    assert!(!out.contains("warning["), "{out}");
}

#[test]
fn a_reply_one_byte_short_fails() {
    let server = SERVER.replace("fill(vars.size)", "fill(63)");
    let m = module("short", 64, 69, CLIENT, &server);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 1, "{out}");
    has(
        &out,
        &[
            "scenario s, defaults",
            "flow 'f', client, action 3: expect",
            "waited for bytes 64; 63 bytes came",
            "it sends less than the client expects",
            "--scenario s --seed 7",
        ],
    );
}

#[test]
fn a_reply_three_bytes_long_is_an_error() {
    let server = SERVER.replace("{{ fill(vars.size) }}", "{{ fill(vars.size) }}XY\\n");
    let m = module("long", 64, 72, CLIENT, &server);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 1, "{out}");
    has(
        &out,
        &[
            "error[unread-bytes]",
            "the server sent 3 bytes that the client never read",
            "\"XY\\n\"",
        ],
    );
}

#[test]
fn a_long_reply_over_tls_is_an_error() {
    let client = CLIENT.replace(
        "      - send",
        "      - tls_upgrade: { profile: chrome-136, server_name: www.example.test }\n      - send",
    );
    let server = SERVER
        .replace(
            "      - expect",
            "      - tls_upgrade: { profile: server-tls13 }\n      - expect",
        )
        .replace("{{ fill(vars.size) }}", "{{ fill(vars.size) }}XY\\n");
    let m = module("tls", 64, 72, &client, &server);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 1, "{out}");
    has(
        &out,
        &["the server sent 3 bytes that the client never read"],
    );
    assert!(!out.contains("warning[expected-bytes]"), "{out}");
}

#[test]
fn an_echo_of_a_stored_value_passes_at_every_size() {
    // A value such as `03` once came back one byte short (ENG-32).
    let client = r#"
      - connect: { port: 9000 }
      - send: "{{ fill(vars.size) }}"
      - expect: { bytes: "{{ vars.size }}", timeout_ms: 1000 }
      - close: fin
"#;
    let server = r#"
      - accept: { port: 9000 }
      - expect: { bytes: "{{ vars.size }}", timeout_ms: 1000 }
      - set: { stored: "{{ last }}" }
      - send: "{{ vars.stored }}"
      - close: fin
"#;
    let m = module("echo", 64, 128, client, server);
    let (code, out) = test(&m, &["--json"]);
    assert_eq!(code, 0, "{out}");
    let json: Json = serde_json::from_str(&out).expect("json");
    assert_eq!(json["passed"], true);
    // 1, 2, the default, and 65536.
    assert_eq!(json["scenarios"][0]["parameter_sets"], 4, "{out}");
    assert!(
        json["scenarios"][0]["sessions"].as_u64().expect("sessions") > 4000,
        "{out}"
    );
}

#[test]
fn a_wrong_expected_bytes_is_a_warning_and_written_only_when_asked() {
    let m = module("bytes", 269, 5, CLIENT, SERVER);
    let manifest = m.dir.join("manifest.yaml");
    let before = fs::read_to_string(&manifest).expect("manifest");
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 0, "{out}");
    has(
        &out,
        &["expected_bytes.s is 5, and a session with the defaults moves 274 bytes"],
    );
    assert_eq!(fs::read_to_string(&manifest).expect("manifest"), before);
    let (code, out) = test(&m, &["--write-expected-bytes"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        fs::read_to_string(&manifest).expect("manifest"),
        before.replace("  s: 5   #", "  s: 274   #")
    );
    let (_, out) = test(&m, &[]);
    assert!(!out.contains("warning["), "{out}");
}

#[test]
fn both_sides_waiting_names_both_actions() {
    let client = r#"
      - connect: { port: 9000 }
      - expect: { pattern: "HELLO\r\n", timeout_ms: 1000 }
      - close: fin
"#;
    let server = r#"
      - accept: { port: 9000 }
      - expect: { pattern: "REQ\r\n", timeout_ms: 1000 }
      - close: fin
"#;
    let m = module("waiting", 64, 69, client, server);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 1, "{out}");
    has(
        &out,
        &[
            "Both sides wait",
            "pattern \"HELLO\\r\\n\"",
            "pattern \"REQ\\r\\n\"",
        ],
    );
    has(&out, &["the other parameter sets did not run"]);
}

#[test]
fn a_failure_in_a_loop_in_a_branch_names_the_path() {
    let client = r#"
      - connect: { port: 9000 }
      - branch:
          - p: 0.999999
            do:
              - loop:
                  count: 2
                  do:
                    - send: "x\n"
                    - expect: { bytes: 3, timeout_ms: 1000 }
          - p: 0.000001
            do:
              - send: "x\n"
              - expect: { bytes: 3, timeout_ms: 1000 }
              - send: "x\n"
              - expect: { bytes: 1, timeout_ms: 1000 }
      - close: fin
"#;
    let server = r#"
      - accept: { port: 9000 }
      - expect: { pattern: "\n", timeout_ms: 1000 }
      - send: "abc"
      - expect: { pattern: "\n", timeout_ms: 1000 }
      - send: "a"
      - close: fin
"#;
    let m = module("nested", 64, 69, client, server);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 1, "{out}");
    has(
        &out,
        &[
            "action 2: branch arm 1: action 1: loop: action 2: expect",
            "waited for bytes 3; 1 bytes came, starting \"a\"",
        ],
    );
}

#[test]
fn a_flow_without_a_server_is_named_as_skipped() {
    let client = r#"
      - connect: { port: 443 }
      - send: "x"
"#;
    let m = module("alone", 64, 1, client, "");
    // `transport` stands for the handshake of a client with no server here:
    // no agent has one profile name for both sides.
    let path = m.dir.join("scenarios/s.yaml");
    let text = fs::read_to_string(&path).expect("scenario").replace(
        "    client:",
        "    transport: { module: tls, profile: chrome-136 }\n    client:",
    );
    fs::write(path, text).expect("scenario");
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 0, "{out}");
    has(
        &out,
        &[
            "skipped: scenario s: flow 'f' has no server side",
            "ran 0 scenarios",
        ],
    );
}

#[test]
fn the_transcript_has_both_directions_and_the_seed_repeats_it() {
    let m = module("transcript", 64, 69, CLIENT, SERVER);
    let read = |seed: &str, out_dir: &str| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(out_dir);
        let _ = fs::remove_dir_all(&dir);
        let (code, out, err) = agent(&[
            "test",
            m.dir.to_str().expect("path"),
            "--seed",
            seed,
            "--transcript",
            dir.to_str().expect("path"),
        ]);
        assert_eq!(code, 0, "{out}{err}");
        assert_eq!(
            fs::read(dir.join("s.f.client-to-server.bin")).expect("requests"),
            b"REQ\r\n"
        );
        let order = fs::read_to_string(dir.join("s.sends.txt")).expect("order");
        has(
            &order,
            &[
                "1 s.f client 5 bytes \"REQ\\r\\n\"",
                "2 s.f server 64 bytes",
            ],
        );
        fs::read(dir.join("s.f.server-to-client.bin")).expect("replies")
    };
    let first = read("11", "transcript-a");
    assert_eq!(first.len(), 64);
    assert_eq!(read("11", "transcript-b"), first);
    assert_ne!(read("12", "transcript-c"), first);
}

#[test]
fn an_error_of_the_check_stops_the_test_and_a_clean_check_names_it() {
    let client = CLIENT.replace("bytes: \"{{ vars.size }}\"", "pattern: \"{{ vars.size }}\"");
    let m = module("unclean", 64, 69, &client, SERVER);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 1, "{out}");
    has(&out, &["error[pattern-placeholder]", "1 error"]);
    assert!(!out.contains("seed"), "{out}");

    let m = module("clean", 64, 69, CLIENT, SERVER);
    let dir = m.dir.to_str().expect("path");
    let (code, out, _) = agent(&["check", dir]);
    assert_eq!(code, 0, "{out}");
    let last = out.trim_end().lines().last().expect("a line");
    assert!(
        last.ends_with(&format!("fps-agent module test {dir}")),
        "{out}"
    );
}

#[test]
fn a_delay_that_rarely_passes_a_timeout_is_a_warning() {
    let server = SERVER.replace(
        "      - send:",
        "      - delay: { dist: lognormal, mu: 7.8, sigma: 0.5, unit: ms }\n      - send:",
    );
    let client = CLIENT.replace("timeout_ms: 1000", "timeout_ms: 10000");
    let m = module("late", 64, 69, &client, &server);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 0, "{out}");
    has(&out, &["warning[late-data]", "pass with longer timeouts"]);
}

#[test]
fn a_client_that_hangs_up_at_a_marker_is_a_warning() {
    let client = r#"
      - connect: { port: 9000 }
      - send: "REQ\r\n"
      - expect: { pattern: "HTTP 200", timeout_ms: 1000 }
      - close: fin
"#;
    let server = r#"
      - accept: { port: 9000 }
      - expect: { pattern: "REQ\r\n", timeout_ms: 1000 }
      - send: "HTTP 200 OK\r\n"
      - close: fin
"#;
    let m = module("marker", 64, 18, client, server);
    let (code, out) = test(&m, &[]);
    assert_eq!(code, 0, "{out}");
    has(&out, &["warning[unread-bytes]", "hung up"]);
}

#[test]
fn a_wrong_command_line_exits_with_two() {
    let m = module("usage", 64, 69, CLIENT, SERVER);
    assert_eq!(test(&m, &["--what"]).0, 2);
    let (code, out) = test(&m, &["--scenario", "none"]);
    assert_eq!(code, 2, "{out}");
    has(&out, &["has no scenario none; it has: s"]);
    assert_eq!(test(&m, &["--scenario", "s"]).0, 0);
}

/// The full run of the command takes a release build, so this one is smaller:
/// 32 sessions with the defaults, one for each other value, and at most 1 MiB
/// in a session of another value.
#[test]
fn the_first_party_modules_pass_or_say_what_they_skip() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules");
    let mut dirs: Vec<PathBuf> = fs::read_dir(&root)
        .expect("modules")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.join("manifest.yaml").is_file())
        .collect();
    dirs.sort();
    let mut skipped = BTreeSet::new();
    for dir in dirs {
        let name = dir
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let report = module_test::run(&Options {
            dir,
            modules: root.clone(),
            scenario: None,
            transcript: None,
            write_expected_bytes: false,
            seed: 1,
            work: 0,
            session_bytes: 1 << 20,
        })
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        let json = report.json();
        assert_eq!(json["errors"], serde_json::json!([]), "{name}");
        assert_eq!(
            json["failures"],
            serde_json::json!([]),
            "{name}:\n{}",
            report.text()
        );
        for warning in json["warnings"].as_array().expect("warnings") {
            let kind = warning["kind"].as_str().expect("kind");
            assert!(
                [
                    "parameter-bound",
                    "expected-bytes",
                    "late-data",
                    "unread-bytes"
                ]
                .contains(&kind),
                "{name}: {warning}"
            );
        }
        for skip in json["skipped"].as_array().expect("skipped") {
            assert!(!skip["reason"].as_str().expect("reason").is_empty());
            // A scenario that did not run at all.
            let reason = skip["reason"].as_str().expect("reason");
            if skip["parameters"].is_null() && !reason.starts_with("the other parameter sets") {
                skipped.insert(format!(
                    "{name}: {}",
                    skip["reason"].as_str().expect("reason")
                ));
            }
        }
    }
    let skipped: Vec<String> = skipped.into_iter().collect();
    assert_eq!(
        skipped,
        ["content: the module lists no scenario, so there is nothing to run"],
        "every other scenario runs"
    );
}

/// The sap module has no native crate, so its messages are checked here, field
/// by field after section 6 of RFC 2974.
#[test]
fn sap_messages_follow_rfc_2974() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("sap-transcript");
    let _ = fs::remove_dir_all(&out);
    let report = module_test::run(&Options {
        dir: root.join("sap"),
        modules: root.clone(),
        scenario: None,
        transcript: Some(out.clone()),
        write_expected_bytes: false,
        seed: 1,
        work: 0,
        session_bytes: 1 << 20,
    })
    .expect("sap runs");
    assert_eq!(report.json()["failures"], serde_json::json!([]));
    for (scenario, media) in [("announce_audio", 1), ("announce_video", 2)] {
        let file = out.join(format!("{scenario}.announce.client-to-server.bin"));
        let bytes = fs::read(file).expect("a transcript");
        let silent = out.join(format!("{scenario}.announce.server-to-client.bin"));
        assert!(
            fs::read(silent).expect("a transcript").is_empty(),
            "a receiver never answers"
        );
        // Three announcements and a deletion, each with the type of its payload.
        let kind = b"application/sdp\0";
        let at: Vec<usize> = (0..bytes.len())
            .filter(|i| bytes[*i..].starts_with(kind))
            .collect();
        assert_eq!(at.len(), 4, "{scenario}");
        let head = |i: usize| &bytes[at[i] - 8..at[i]];
        let (hash, source) = (&head(0)[2..4], &head(0)[4..8]);
        let address = source.iter().map(u8::to_string).collect::<Vec<_>>();
        let origin = format!(" 1 IN IP4 {}\r\n", address.join("."));
        for i in 0..4 {
            // Version 1, and the bit T for the deletion. No authentication data.
            let flags = if i == 3 { 0b0010_0100 } else { 0b0010_0000 };
            assert_eq!(head(i)[..2], [flags, 0], "{scenario} {i}");
            assert_eq!((&head(i)[2..4], &head(i)[4..8]), (hash, source));
            let end = at.get(i + 1).map_or(bytes.len(), |next| next - 8);
            let sdp = std::str::from_utf8(&bytes[at[i] + kind.len()..end]).expect("SDP");
            assert!(sdp.contains(&origin), "{scenario} {i}: {sdp}");
            let want = if i == 3 { 0 } else { media };
            assert_eq!(sdp.matches("\r\nm=").count(), want, "{scenario} {i}");
            assert_eq!(sdp.starts_with("v=0\r\no=- "), i != 3, "{sdp}");
        }
    }
}

fn lines_after<'t>(text: &'t str, name: &str) -> Vec<&'t str> {
    text.split("\r\n")
        .filter_map(|l| l.strip_prefix(name))
        .collect()
}

/// CON-43. One visit asks the DNS server, the TLS handshake, and the web
/// server for the same site, the answer names the web server, and the visits
/// of a run go to many sites with more than one browser.
#[test]
fn a_web_visit_asks_everywhere_for_the_site_that_it_looked_up() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules");
    let (mut sites, mut agents) = (BTreeSet::new(), BTreeSet::new());
    for seed in 1..=12 {
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("web-{seed}"));
        let _ = fs::remove_dir_all(&out);
        let report = module_test::run(&Options {
            dir: root.join("web"),
            modules: root.clone(),
            scenario: Some("visit_plain".into()),
            transcript: Some(out.clone()),
            write_expected_bytes: false,
            seed,
            work: 1,
            session_bytes: 1 << 20,
        })
        .expect("web runs");
        assert_eq!(report.json()["failures"], serde_json::json!([]));
        let read = |name: &str| fs::read(out.join(format!("visit_plain.{name}.bin"))).unwrap();

        let request = String::from_utf8(read("page.client-to-server")).expect("text");
        let hosts = lines_after(&request, "Host: ");
        assert_eq!(hosts.len(), 7, "a page and six images");
        let site = hosts[0];
        assert!(hosts.iter().all(|h| *h == site), "{hosts:?}");
        let referers = lines_after(&request, "Referer: ");
        assert_eq!(referers, vec![format!("http://{site}/"); 6]);

        // The question holds the site as labels, each after its length.
        let query = read("lookup.client-to-server");
        let labels: Vec<u8> = site
            .split('.')
            .flat_map(|l| [&[l.len() as u8][..], l.as_bytes()].concat())
            .collect();
        assert!(query[12..].starts_with(&labels), "{site}");
        // The last four octets of the answer are the address of the server.
        let answer = read("lookup.server-to-client");
        assert!(answer.ends_with(&[192, 0, 2, 10]), "{answer:?}");

        sites.insert(site.to_owned());
        agents.insert(lines_after(&request, "User-Agent: ")[0].to_owned());
    }
    assert!(sites.len() >= 8, "{sites:?}");
    assert!(agents.len() >= 2, "{agents:?}");
}
