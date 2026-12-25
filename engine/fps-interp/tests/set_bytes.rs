// SPDX-License-Identifier: GPL-3.0-only
//! `set` keeps the bytes that it rendered (ENG-32).

mod common;

use common::{run_with, OneShot, Opts, Tap};
use fps_flow::manifest::{Manifest, ModuleSet};
use fps_flow::{ArgValue, FnCall, FnError, Scenario, TemplateFn, Value};
use fps_io::memory::duplex;
use proptest::prelude::*;
use rand::RngCore;

/// Runs one flow and returns the bytes that the client sent.
async fn client_bytes(s: &Scenario, opts: Opts) -> Vec<u8> {
    let (a, b) = duplex(1 << 16);
    let (a, sent) = Tap::new(a);
    let pair = run_with(s, &mut OneShot::new(a), &mut OneShot::new(b), opts).await;
    pair.client.expect("client");
    pair.server.expect("server");
    let sent = sent.lock().unwrap().clone();
    sent
}

/// The server sends `len` bytes, the client stores them twice, once from
/// `last` and once from that variable, and sends both copies back.
fn echo(len: usize) -> String {
    format!(
        r#"
scenario: echo
vars: {{ h: "" }}
flows:
  - id: f
    module: m
    client:
      - connect: {{ port: 9 }}
      - expect: {{ bytes: {len} }}
      - set: {{ one: "{{{{ last }}}}" }}
      - set: {{ two: "{{{{ vars.one }}}}" }}
      - send: "{{{{ vars.one }}}}{{{{ vars.two }}}}"
    server:
      - accept: {{ port: 9 }}
      - send: "{{{{ hex(vars.h) }}}}"
      - expect: {{ bytes: {} }}
"#,
        2 * len
    )
}

fn assert_kept(bytes: &[u8]) {
    let mut s = Scenario::parse(&echo(bytes.len())).unwrap();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    s.vars.insert("h".into(), Value::Str(hex));
    s.fold_constants().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let sent = runtime.block_on(client_bytes(&s, Opts::default()));
    assert_eq!(sent, bytes.repeat(2), "stored {}", bytes.escape_ascii());
}

/// Texts that a number or boolean parser accepts, or almost accepts.
const NEAR: [&str; 40] = [
    "03",
    "007",
    ".4",
    "2.",
    "0.4",
    "2.0",
    "1.50",
    "true",
    "True",
    "false",
    "inf",
    "-inf",
    "+inf",
    "Infinity",
    "nan",
    "NaN",
    "-NaN",
    "0",
    "-0",
    "-0.0",
    "+0",
    "1e3",
    "1E3",
    "+5",
    "-5",
    " 7",
    "7 ",
    "7\r\n",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "-9223372036854775809",
    "1234567890123456789",
    "12345678901234567890",
    "18446744073709551615",
    "100000000000000000000",
    "0000000000000000000000001",
    "0x1f",
    "1_000",
    "\u{663}",
];

#[test]
fn every_value_next_to_a_number_is_kept() {
    for text in NEAR {
        assert_kept(text.as_bytes());
    }
    assert_kept(&[0xff, 0x00, 0xfe]);
    assert_kept(b"1\xff");
}

#[tokio::test]
async fn the_empty_string_is_kept() {
    let s = common::compile(
        r#"
scenario: empty
flows:
  - id: f
    module: m
    client:
      - connect: { port: 9 }
      - set: { one: "" }
      - set: { two: "{{ vars.one }}" }
      - send: "<{{ vars.one }}{{ vars.two }}>"
    server:
      - accept: { port: 9 }
      - expect: { bytes: 2 }
"#,
    );
    assert_eq!(client_bytes(&s, Opts::default()).await, b"<>");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn set_then_send_gives_the_same_bytes(bytes in prop_oneof![
        proptest::collection::vec(any::<u8>(), 1..64),
        "[ +.0-9eE-]{1,24}".prop_map(String::into_bytes),
        "(?i)[+-]?(inf|infinity|nan|true|false|[0-9]{18,21}(\\.[0-9]{0,3})?)".prop_map(String::into_bytes),
    ]) {
        assert_kept(&bytes);
    }
}

const MANIFEST: &str = r#"
name: m
type: app
functions:
  - name: int
    params: [ { name: v, type: int } ]
  - name: float
    params: [ { name: v, type: float } ]
  - name: text
    params: [ { name: v, type: text } ]
  - name: any
    params: [ { name: v, type: any } ]
"#;

/// Renders the type and value of its argument, and refuses an argument that
/// the declared type does not take, as the native modules do.
struct Typed;

impl TemplateFn for Typed {
    fn render(
        &mut self,
        call: &FnCall<'_>,
        _rng: &mut dyn RngCore,
        out: &mut Vec<u8>,
    ) -> Result<(), FnError> {
        let value = match call.args.positional.first() {
            Some(v) => *v,
            None => call.args.named[0].value,
        };
        let shown = match value {
            ArgValue::Int(i) => format!("int {i};"),
            ArgValue::Float(f) => format!("float {f};"),
            ArgValue::Boolean(b) => format!("boolean {b};"),
            ArgValue::Text(t) => format!("text {t};"),
            ArgValue::Bytes(b) => format!("bytes {};", b.escape_ascii()),
        };
        out.extend_from_slice(shown.as_bytes());
        Ok(())
    }
}

/// Stores `text` with `set`, then renders `send` in a scenario of module `m`.
async fn after_set(text: &str, send: &str) -> String {
    let mut set = ModuleSet::default();
    set.insert(Manifest::parse(MANIFEST).unwrap());
    let ctx = set.context("m").unwrap();
    let yaml = format!(
        r#"
scenario: typed
flows:
  - id: f
    module: m
    client:
      - connect: {{ port: 9 }}
      - set: {{ x: "{text}" }}
      - send: "{send}"
      - close: fin
    server:
      - accept: {{ port: 9 }}
      - expect: {{ pattern: "never", timeout: 100ms }}
"#
    );
    let mut s = Scenario::parse_with(&yaml, Some(&ctx)).unwrap();
    s.fold_constants().unwrap();
    let (a, b) = duplex(1 << 16);
    let (a, sent) = Tap::new(a);
    let opts = Opts {
        client_functions: Box::new(Typed),
        ..Opts::default()
    };
    let pair = run_with(&s, &mut OneShot::new(a), &mut OneShot::new(b), opts).await;
    pair.client.expect("client");
    let sent = sent.lock().unwrap().clone();
    String::from_utf8(sent).unwrap()
}

#[tokio::test]
async fn a_typed_argument_reads_the_numbers_that_it_read_before() {
    for (text, want) in [("03", 3), ("007", 7), ("+5", 5), ("-0", 0), ("42", 42)] {
        let sent = after_set(text, "{{ m.int(vars.x) }}{{ m.int(v=vars.x) }}").await;
        assert_eq!(sent, format!("int {want};int {want};"), "{text}");
    }
    for (text, want) in [
        (".4", "float 0.4;"),
        ("2.", "float 2;"),
        ("1e3", "float 1000;"),
        ("03", "int 3;"),
    ] {
        assert_eq!(
            after_set(text, "{{ m.float(vars.x) }}").await,
            want,
            "{text}"
        );
    }
    // Text and `any` parameters get the text as it is, also in a nested call.
    let sent = after_set("03", "{{ m.text(vars.x) }}{{ m.any(vars.x) }}").await;
    assert_eq!(sent, "text 03;text 03;");
    let sent = after_set("03", "{{ m.any(m.int(vars.x)) }}").await;
    assert_eq!(sent, "bytes int 3;;");
    // Values that are no integer reach an int parameter unchanged.
    for text in [" 7", "1e3", "2.", "word"] {
        let sent = after_set(text, "{{ m.int(vars.x) }}").await;
        assert_eq!(sent, format!("text {text};"));
    }
}

#[tokio::test]
async fn core_functions_and_counts_read_the_numbers_that_they_read_before() {
    for text in ["3", "03", " 3", "+3", "3.", "3.0", "0.3e1"] {
        let sent = after_set(
            text,
            "{{ int_bytes(vars.x, 1, 'big') }}{{ rand_int(vars.x, vars.x) }}[{{ fill(vars.x) }}]",
        )
        .await;
        assert!(sent.starts_with("\u{3}3["), "{text}: {sent}");
        assert_eq!(sent.len(), 7, "{text}: {sent}");

        let s = common::compile(&format!(
            r#"
scenario: counts
flows:
  - id: f
    module: m
    client:
      - connect: {{ port: 9 }}
      - set: {{ n: "{text}" }}
      - loop: {{ count: "{{{{ vars.n }}}}", do: [ {{ send: "." }} ] }}
      - expect: {{ bytes: " {{{{ vars.n }}}} " }}
    server:
      - accept: {{ port: 9 }}
      - send: "abc"
"#
        ));
        assert_eq!(client_bytes(&s, Opts::default()).await, b"...", "{text}");
    }
}
