// SPDX-License-Identifier: GPL-3.0-only
//! Where a failed session side failed, and what had arrived.
//!
//! A [`Failure`](crate::Failure) and a [`SideRecord`](crate::SideRecord) keep
//! a [`Reason`](crate::Reason) for every failed side. A [`FailureDetail`] adds
//! the failing action and what it saw. It costs memory, so a side fills one
//! only when its caller attached a [`DetailBudget`] that is not used up. A
//! caller keeps one budget per worker, which bounds the details of that worker
//! however many sessions fail. Without a budget, the default, no side makes a
//! detail.
//!
//! The detail holds raw bytes and values. Whoever reads it formats and escapes
//! them. It holds nothing that grows with the traffic, because every byte
//! string and message is cut off.

use std::io;
use std::sync::atomic::{AtomicU32, Ordering};

use fps_flow::program::Op;
use fps_flow::{Location, Step, TemplateError};

use crate::failure::FailureKind;
use crate::rng::Side;

/// Largest number of received bytes that a detail holds.
pub const HEAD_BYTES: usize = 64;

/// Largest number of bytes of a message, a host, or a value in a detail.
pub const TEXT_BYTES: usize = 256;

/// The number of details that the sides which share it may still make.
///
/// Each worker of an engine owns one. Only failing sides touch it.
#[derive(Debug, Default)]
pub struct DetailBudget(AtomicU32);

impl DetailBudget {
    /// A budget for `details` failed sides.
    pub fn new(details: u32) -> Self {
        DetailBudget(AtomicU32::new(details))
    }

    /// Returns the number of details that are left.
    pub fn remaining(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    /// Takes one detail from the budget, or returns false when none is left.
    pub(crate) fn take(&self) -> bool {
        // A loop, because the atomic helper for this has two names across the
        // toolchains that build the engine.
        let mut left = self.remaining();
        while left > 0 {
            match self
                .0
                .compare_exchange_weak(left, left - 1, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => return true,
                Err(now) => left = now,
            }
        }
        false
    }
}

/// The stop rule that an `expect` waited for, with its rendered count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waited {
    /// The bytes of `pattern`, as the scenario gives them.
    Pattern(Vec<u8>),
    /// The count of `bytes`.
    Bytes(usize),
    /// The count of `min_bytes`.
    MinBytes(usize),
}

/// What the failing action saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// An `expect` failed while it waited for data.
    Expect {
        /// The stop rule.
        waited: Waited,
        /// Bytes that had arrived for the action. For `pattern` and
        /// `min_bytes` these are the bytes in the read buffer, and for
        /// `bytes` those that count toward it. For a UDP flow this is the
        /// length of the rejected datagram, and 0 after a timeout.
        received: usize,
        /// The first of those bytes, at most [`HEAD_BYTES`].
        head: Vec<u8>,
    },
    /// `connect` or `accept` failed.
    Open {
        /// The host as the scenario rendered it, when the action has one.
        host: Option<Vec<u8>>,
        /// The port.
        port: u16,
    },
    /// A template failed to render, which includes a failed module function.
    Template(Box<TemplateError>),
    /// A value was out of range, or the action cannot run here.
    Invalid(String),
    /// An `assert` did not hold, with both values, cut short.
    Assertion(String),
    /// Any other failure, such as a write that met a closed peer.
    Transport {
        /// The kind of the transport error, when there was one.
        io: Option<io::ErrorKind>,
    },
}

impl Cause {
    /// Makes the cause of a failure that is not an `expect` waiting for data.
    pub(crate) fn of(kind: &FailureKind) -> Self {
        match kind {
            FailureKind::Render { source } => Cause::Template(Box::new(clip_template(source))),
            FailureKind::Invalid(text) => Cause::Invalid(clip(text)),
            FailureKind::Assertion(text) => Cause::Assertion(text.clone()),
            FailureKind::Refused { source }
            | FailureKind::Reset { source }
            | FailureKind::BrokenPipe { source }
            | FailureKind::Tls { source }
            | FailureKind::Io { source } => Cause::Transport {
                io: Some(source.kind()),
            },
            _ => Cause::Transport { io: None },
        }
    }
}

/// The detail of one failed session side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureDetail {
    /// Flow id.
    pub flow: String,
    /// The side that failed.
    pub side: Side,
    /// The failing action, as the path of indices from the action list of the
    /// side, the same steps that a [`Location`] of the loader holds. The
    /// opening `connect` or `accept` is action 0.
    pub path: Vec<Step>,
    /// The `action_type` label of the failing action.
    pub action_type: &'static str,
    /// What the action saw.
    pub cause: Cause,
}

impl FailureDetail {
    /// Returns the path of the failing action with its type, for example
    /// `action 3: loop: action 1: send`. Actions count from 1, and the opening
    /// action is the first.
    pub fn action(&self) -> String {
        let at = Location {
            actions: self.path.clone(),
            ..Location::default()
        }
        .to_string();
        if at.ends_with(self.action_type) || at.ends_with("transport") {
            at
        } else {
            format!("{at}: {}", self.action_type)
        }
    }

    /// Returns the path as a loader [`Location`], whose `Display` prints for
    /// example `flow 'page': client: action 3: loop: action 1`.
    ///
    /// The location has no flow index, because the flows of a compiled
    /// scenario stand in execution order and not in file order.
    pub fn location(&self) -> Location {
        Location {
            flow: Some(fps_flow::location::FlowRef {
                index: None,
                id: Some(self.flow.clone()),
            }),
            side: Some(match self.side {
                Side::Client => fps_flow::Side::Client,
                Side::Server => fps_flow::Side::Server,
            }),
            actions: self.path.clone(),
            ..Location::default()
        }
    }
}

/// The path of the opening action of a side.
pub(crate) fn opener_path(side: Side) -> Vec<Step> {
    vec![step(0, side.opener())]
}

/// Returns the path of the action that the op at `pc` belongs to.
///
/// The compiled program holds no opening action, so the top level starts at
/// index 1. A `LoopEnd` belongs to its loop. A failure of the handshake of the
/// flow keyword `transport` is `transport` at the opening action.
pub(crate) fn path(ops: &[Op], pc: usize) -> Vec<Step> {
    let first = implicit_ops(ops);
    if pc < first {
        return vec![step(0, "transport")];
    }
    let mut steps = Vec::new();
    descend(ops, first, ops.len(), 1, pc, &mut steps);
    steps
}

/// The number of leading ops that the loader added and the author did not
/// write.
pub(crate) fn implicit_ops(ops: &[Op]) -> usize {
    usize::from(matches!(ops.first(), Some(Op::UpgradeTls(u)) if u.from_transport))
}

/// Appends the steps to `pc` within the action list `ops[at..end]`, whose
/// first action has index `index`.
fn descend(
    ops: &[Op],
    mut at: usize,
    end: usize,
    mut index: usize,
    pc: usize,
    steps: &mut Vec<Step>,
) {
    while at < end {
        let next = after(ops, at);
        match ops.get(at) {
            Some(Op::LoopStart { end: last, .. }) if (at..next).contains(&pc) => {
                steps.push(step(index, "loop"));
                if pc > at && pc < *last {
                    descend(ops, at + 1, *last, 0, pc, steps);
                }
                return;
            }
            Some(Op::Branch { arms }) if (at..next).contains(&pc) => {
                steps.push(step(index, "branch"));
                // Each arm ends with a jump, which is not an action.
                for (j, &(_, first)) in arms.iter().enumerate() {
                    let jump = arms.get(j + 1).map_or(next, |a| a.1).saturating_sub(1);
                    if (first..jump).contains(&pc) {
                        steps.push(Step::Arm(j));
                        descend(ops, first, jump, 0, pc, steps);
                    }
                }
                return;
            }
            Some(op) if at == pc => {
                steps.push(step(index, name(op)));
                return;
            }
            _ => {}
        }
        at = next;
        index += 1;
    }
}

/// Returns the index of the first op after the action that starts at `at`.
fn after(ops: &[Op], at: usize) -> usize {
    match ops.get(at) {
        Some(Op::LoopStart { end, .. }) => end + 1,
        Some(Op::Branch { arms }) => {
            // The jump that ends the last arm names the end of the branch.
            let mut i = arms.last().map_or(at + 1, |a| a.1);
            loop {
                match ops.get(i) {
                    Some(Op::Jump(to)) => return *to,
                    Some(_) => i = after(ops, i),
                    None => return ops.len(),
                }
            }
        }
        _ => at + 1,
    }
}

/// The action key of an op.
pub(crate) fn name(op: &Op) -> &'static str {
    match op {
        Op::Send(_) => "send",
        Op::Expect { .. } => "expect",
        Op::Delay(_) => "delay",
        Op::Set(_) => "set",
        Op::LoopStart { .. } | Op::LoopEnd { .. } => "loop",
        Op::Branch { .. } | Op::Jump(_) => "branch",
        Op::Close(_) => "close",
        Op::Spawn(_) => "spawn",
        Op::UpgradeTls(_) => "tls_upgrade",
        Op::Assert { .. } => "assert",
    }
}

fn step(index: usize, kind: &str) -> Step {
    Step::Action {
        index,
        kind: Some(kind.to_string()),
    }
}

/// The first [`HEAD_BYTES`] of `bytes`.
pub(crate) fn head(bytes: &[u8]) -> Vec<u8> {
    bytes[..bytes.len().min(HEAD_BYTES)].to_vec()
}

/// Copies at most [`TEXT_BYTES`] of `text`, up to a character boundary.
fn clip(text: &str) -> String {
    let mut end = text.len().min(TEXT_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

/// Copies a template error and cuts off the values that a session computes,
/// which can be as long as the traffic that they come from.
fn clip_template(error: &TemplateError) -> TemplateError {
    use TemplateError as E;
    match error {
        E::NotInteger(v) => E::NotInteger(clip(v)),
        E::NotNumber(v) => E::NotNumber(clip(v)),
        E::UnsupportedValue(v) => E::UnsupportedValue(clip(v)),
        E::IntBytesEndianness(v) => E::IntBytesEndianness(clip(v)),
        E::NowFormat(v) => E::NowFormat(clip(v)),
        E::Function {
            module,
            function,
            kind,
            message,
        } => E::Function {
            module: module.clone(),
            function: function.clone(),
            kind: *kind,
            message: clip(message),
        },
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use fps_flow::Scenario;

    use super::*;

    fn pointer(path: Vec<Step>) -> String {
        let location = Location {
            flow: Some(fps_flow::location::FlowRef {
                index: Some(0),
                id: None,
            }),
            side: Some(fps_flow::Side::Client),
            actions: path,
            ..Location::default()
        };
        location.pointer()
    }

    /// Every op of nested loops and branches, empty lists included, maps to
    /// the pointer of the action that the author wrote.
    #[test]
    fn every_op_maps_to_the_action_of_the_author() {
        let s = Scenario::parse(
            r#"
scenario: t
flows:
  - id: a
    module: m
    client:
      - connect: { port: 1 }
      - branch:
          - p: 0.5
            do:
              - loop:
                  count: 2
                  do:
                    - branch:
                        - { p: 1.0, do: [ { send: "a" } ] }
          - p: 0.5
            do: []
      - loop: { count: 1, do: [] }
      - branch:
          - p: 1.0
            do:
              - branch:
                  - { p: 0.5, do: [] }
                  - { p: 0.5, do: [ { delay: { ms: 1 } }, { send: "b" } ] }
      - close: fin
"#,
        )
        .unwrap();
        let ops = &s.flows[0].client.ops;
        let got: Vec<String> = (0..ops.len())
            .filter(|&pc| !matches!(ops[pc], Op::Jump(_)))
            .map(|pc| pointer(path(ops, pc)))
            .collect();
        let inner = "/flows/0/client/1/branch/0/do/0/loop";
        let deep = "/flows/0/client/3/branch/0/do/0/branch";
        let want = [
            "/flows/0/client/1/branch".to_string(),
            inner.to_string(),
            format!("{inner}/do/0/branch"),
            format!("{inner}/do/0/branch/0/do/0/send"),
            inner.to_string(),
            "/flows/0/client/2/loop".to_string(),
            "/flows/0/client/2/loop".to_string(),
            "/flows/0/client/3/branch".to_string(),
            deep.to_string(),
            format!("{deep}/1/do/0/delay"),
            format!("{deep}/1/do/1/send"),
            "/flows/0/client/4/close".to_string(),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn text_is_cut_at_a_character() {
        let long = "é".repeat(TEXT_BYTES);
        assert_eq!(clip(&long).len(), TEXT_BYTES);
        let odd = format!("a{long}");
        assert_eq!(clip(&odd).len(), TEXT_BYTES - 1);
    }

    #[test]
    fn a_budget_counts_down_to_zero() {
        let budget = DetailBudget::new(2);
        assert!(budget.take() && budget.take() && !budget.take());
        assert_eq!(budget.remaining(), 0);
    }
}
