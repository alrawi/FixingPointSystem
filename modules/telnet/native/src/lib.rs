// SPDX-License-Identifier: GPL-3.0-only
//! Native template functions of the `telnet` module.
//!
//! Decision D10 lets first party modules implement their template functions in
//! Rust. A Telnet client sends each keystroke in a packet of its own, and the
//! server echoes it. The functions give a scenario the lines that a user types
//! ([`catalog::CREDENTIAL`], [`catalog::COMMAND`]), take them apart into
//! keystrokes ([`catalog::KEY`]), and print what the system answers
//! ([`catalog::OUTPUT`]). The option negotiation of RFC 854 and its
//! extensions has fixed bytes, so the scenarios write it with `hex()`.
//!
//! [`FUNCTIONS`] is the catalog that `modules/telnet/manifest.yaml` lists under
//! `functions`. The catalog test compares the two, so the manifest stays the
//! single catalog that the validator and the controller read.
#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod args;
pub mod catalog;
mod console;
mod rng;

use fps_flow::{FnCall, FnError, FnErrorKind, TemplateFn};
use rand::RngCore;

use console::System;

pub use catalog::{DefaultValue, FunctionSpec, ParamSpec, FUNCTIONS};

/// Name of the module that this crate implements.
pub const MODULE_NAME: &str = "telnet";

/// The largest number of lines that `output` renders for a list.
const MAX_LINES: i64 = 500;

/// The template functions of the `telnet` module for one session.
///
/// The functions keep no state between calls, so one value may serve any
/// number of sessions.
#[derive(Clone, Copy, Debug, Default)]
pub struct Telnet;

fn invalid(message: String) -> FnError {
    FnError::new(FnErrorKind::InvalidArgument, message)
}

/// Returns `value` when it lies between `least` and `most`.
fn within(
    function: &str,
    param: &str,
    value: i64,
    least: usize,
    most: usize,
) -> Result<usize, FnError> {
    usize::try_from(value)
        .ok()
        .filter(|v| (least..=most).contains(v))
        .ok_or_else(|| {
            invalid(format!(
                "'{param}' of '{function}' must lie between {least} and {most}, not {value}"
            ))
        })
}

fn system(function: &str, name: &str) -> Result<System, FnError> {
    match name {
        "unix" => Ok(System::Unix),
        "router" => Ok(System::Router),
        other => Err(invalid(format!(
            "'system' of '{function}' must be unix or router, not '{other}'"
        ))),
    }
}

impl TemplateFn for Telnet {
    fn render(
        &mut self,
        call: &FnCall<'_>,
        rng: &mut dyn RngCore,
        out: &mut Vec<u8>,
    ) -> Result<(), FnError> {
        if call.module != MODULE_NAME {
            return Err(FnError::new(
                FnErrorKind::Unsupported,
                format!("module '{}' is not telnet", call.module),
            ));
        }
        match call.function {
            "credential" => {
                let a = args::bind(&catalog::CREDENTIAL, &call.args)?;
                let seed = match a.int("seed")? {
                    s if s >= 0 => s as u64,
                    _ => rng.next_u64(),
                };
                let n = a.int("length")?;
                // The field is mixed in, so that the user and the password of
                // one seed differ.
                let (text, salt) = match a.text("field")? {
                    "user" => (
                        console::word as fn(&mut rng::Rng, usize) -> String,
                        within("credential", "length", n, 2, 16)? as u64,
                    ),
                    "password" => {
                        within("credential", "length", n, 8, 24)?;
                        (
                            console::password as fn(&mut rng::Rng, usize) -> String,
                            0x5A5A_0000,
                        )
                    }
                    other => {
                        return Err(invalid(format!(
                        "field '{other}' of 'credential' is not supported, use user or password"
                    )))
                    }
                };
                let mut r = rng::Rng::new(seed ^ salt);
                out.extend_from_slice(text(&mut r, n as usize).as_bytes());
            }
            "host" => {
                let a = args::bind(&catalog::HOST, &call.args)?;
                let system = system("host", a.text("system")?)?;
                let mut r = rng::Rng::new(rng.next_u64());
                out.extend_from_slice(console::host(&mut r, system).as_bytes());
            }
            "item" => {
                let a = args::bind(&catalog::ITEM, &call.args)?;
                let list = a.text("list")?;
                let numbers: Result<Vec<u32>, _> =
                    list.split(',').map(|n| n.trim().parse::<u32>()).collect();
                let numbers = numbers.map_err(|_| {
                    invalid(format!(
                        "'list' of 'item' must be numbers with commas between them, not '{list}'"
                    ))
                })?;
                // The list starts again at its end, so a loop may be longer.
                let i = within("item", "index", a.int("index")?, 0, 1_000_000)?;
                if let Some(n) = numbers.get(i % numbers.len().max(1)) {
                    out.extend_from_slice(n.to_string().as_bytes());
                }
            }
            "next" => {
                let a = args::bind(&catalog::NEXT, &call.args)?;
                let n = a.int("value")?;
                let n = n
                    .checked_add(1)
                    .ok_or_else(|| invalid("'value' of 'next' is too large".into()))?;
                out.extend_from_slice(n.to_string().as_bytes());
            }
            "length" => {
                let a = args::bind(&catalog::LENGTH, &call.args)?;
                out.extend_from_slice(a.bytes("data")?.len().to_string().as_bytes());
            }
            "key" => {
                let a = args::bind(&catalog::KEY, &call.args)?;
                let text = a.bytes("line")?;
                let most = text.len().saturating_sub(1);
                let i = within("key", "index", a.int("index")?, 0, most)?;
                let b = text
                    .get(i)
                    .ok_or_else(|| invalid("'line' of 'key' is empty".into()))?;
                out.push(*b);
            }
            "command" => {
                let a = args::bind(&catalog::COMMAND, &call.args)?;
                let system = system("command", a.text("system")?)?;
                let (least, most) = console::COMMAND_LENGTH;
                let n = within("command", "length", a.int("length")?, least, most)?;
                let mut r = rng::Rng::new(rng.next_u64());
                out.extend_from_slice(console::command(&mut r, system, n).as_bytes());
            }
            "output" => {
                let a = args::bind(&catalog::OUTPUT, &call.args)?;
                let system = system("output", a.text("system")?)?;
                let command = std::str::from_utf8(a.bytes("command")?)
                    .map_err(|_| invalid("'command' of 'output' must be UTF-8 text".into()))?;
                let n = a.int("lines")?;
                let lines = within("output", "lines", n, 1, MAX_LINES as usize)?;
                let mut r = rng::Rng::new(rng.next_u64());
                console::output(&mut r, system, command.trim_end(), lines, out);
            }
            other => {
                return Err(FnError::new(
                    FnErrorKind::Unsupported,
                    format!("telnet has no function '{other}'"),
                ))
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fps_flow::{ArgValue, CallArgs};

    fn render(function: &'static str, positional: &[ArgValue<'_>]) -> Result<String, FnError> {
        let mut rng = rand_pcg::Pcg64Mcg::new(42);
        let mut out = Vec::new();
        let c = FnCall {
            module: "telnet",
            function,
            args: CallArgs {
                positional,
                named: &[],
            },
        };
        Telnet
            .render(&c, &mut rng, &mut out)
            .map(|()| String::from_utf8(out).unwrap())
    }

    use ArgValue::{Int, Text};

    #[test]
    fn rejects_other_modules_functions_and_systems() {
        let c = FnCall {
            module: "dns",
            function: "length",
            args: CallArgs {
                positional: &[],
                named: &[],
            },
        };
        let mut rng = rand_pcg::Pcg64Mcg::new(1);
        let e = Telnet.render(&c, &mut rng, &mut Vec::new()).unwrap_err();
        assert_eq!(e.kind, FnErrorKind::Unsupported);
        assert_eq!(
            render("naws", &[]).unwrap_err().kind,
            FnErrorKind::Unsupported
        );
        for (f, a) in [
            ("host", vec![Text("vms")]),
            ("command", vec![Text("vms"), Int(9)]),
            ("command", vec![Text("unix"), Int(5)]),
            ("command", vec![Text("unix"), Int(27)]),
            ("output", vec![Text("unix"), Text("ls"), Int(0)]),
            ("output", vec![Text("unix"), Text("ls"), Int(501)]),
            ("credential", vec![Text("token"), Int(9)]),
            ("credential", vec![Text("password"), Int(7)]),
            ("credential", vec![Text("user"), Int(17)]),
            ("item", vec![Text("3,x"), Int(0)]),
            ("item", vec![Text("3"), Int(-1)]),
            ("key", vec![Text("abc"), Int(3)]),
            ("key", vec![Text(""), Int(0)]),
            ("next", vec![Int(i64::MAX)]),
        ] {
            let e = render(f, &a).unwrap_err();
            assert_eq!(e.kind, FnErrorKind::InvalidArgument, "{f} {a:?}");
        }
    }

    #[test]
    fn a_line_comes_apart_into_keys() {
        let line = "sh ver";
        let n: usize = render("length", &[Text(line)]).unwrap().parse().unwrap();
        let mut typed = String::new();
        let mut i = "0".to_string();
        for _ in 0..n {
            typed += &render("key", &[Text(line), Int(i.parse().unwrap())]).unwrap();
            i = render("next", &[Int(i.parse().unwrap())]).unwrap();
        }
        assert_eq!(typed, line);
    }

    #[test]
    fn a_list_starts_again_at_its_end() {
        let at = |i| render("item", &[Text("6, 12,9"), Int(i)]).unwrap();
        assert_eq!([at(0), at(1), at(2), at(3)], ["6", "12", "9", "6"]);
    }

    #[test]
    fn credentials_follow_the_session_unless_seeded() {
        let user = render("credential", &[Text("user"), Int(7)]).unwrap();
        assert_eq!(user.len(), 7);
        let fixed = [Text("password"), Int(12), Int(5)];
        let p = render("credential", &fixed).unwrap();
        assert!(p.starts_with("Tst-") && p.len() == 12, "{p}");
        assert_eq!(p, render("credential", &fixed).unwrap());
    }
}
