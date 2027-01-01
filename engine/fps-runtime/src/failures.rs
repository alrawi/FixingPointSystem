// SPDX-License-Identifier: GPL-3.0-only
//! Samples of the sessions that failed (CON-45).
//!
//! The counters of a run say how many sessions failed and for which reason.
//! They do not say which action failed or what the peer had sent, so a person
//! had to capture the traffic to find out. A [`FailureLog`] looks at the first
//! failures of one mix entry and keeps one sample of each kind.
//!
//! The cost is bounded in two ways. The [`DetailBudget`] of the log ends the
//! looking after a fixed number of failed sides, and from then on a session
//! pays what it pays without a log. The log itself keeps a fixed number of
//! kinds. Only a failed side takes the lock.

use std::sync::{Arc, Mutex, PoisonError};

use fps_interp::detail::{Cause, DetailBudget, FailureDetail, Waited};
use fps_interp::{Reason, Side};

/// How many failed sides of one mix entry a log looks at.
pub const LOOKED_AT: u32 = 64;

/// How many kinds of failure a log keeps.
pub const KINDS: usize = 8;

/// The most bytes of [`FailureSample::detail`].
pub const DETAIL_BYTES: usize = 400;

/// One kind of failure: the same action of the same side with the same reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureSample {
    /// Flow id.
    pub flow: String,
    /// The side that failed.
    pub side: Side,
    /// The failing action, such as `action 3: loop: action 1: assert`.
    pub action: String,
    /// The catalog reason.
    pub reason: Reason,
    /// What the first failure of the kind saw, in printable ASCII or the text
    /// of an error, of at most [`DETAIL_BYTES`] bytes.
    pub detail: String,
    /// How many of the failures that the log looked at are of this kind.
    pub count: u32,
}

/// Collects the samples of one mix entry over all its workers.
#[derive(Debug)]
pub struct FailureLog {
    budget: Arc<DetailBudget>,
    kinds: Mutex<Vec<FailureSample>>,
}

impl Default for FailureLog {
    fn default() -> Self {
        Self {
            budget: Arc::new(DetailBudget::new(LOOKED_AT)),
            kinds: Mutex::default(),
        }
    }
}

impl FailureLog {
    /// The budget that the sessions of the mix entry share.
    pub fn budget(&self) -> &Arc<DetailBudget> {
        &self.budget
    }

    /// Adds the failure of one side.
    pub fn add(&self, detail: &FailureDetail, reason: Reason) {
        let action = detail.action();
        let mut kinds = self.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        let same = |k: &&mut FailureSample| {
            k.flow == detail.flow
                && k.side == detail.side
                && k.reason == reason
                && k.action == action
        };
        if let Some(k) = kinds.iter_mut().find(same) {
            k.count = k.count.saturating_add(1);
        } else if kinds.len() < KINDS {
            kinds.push(FailureSample {
                flow: detail.flow.clone(),
                side: detail.side,
                action,
                reason,
                detail: sentence(&detail.cause),
                count: 1,
            });
        }
    }

    /// Returns the samples so far, the most frequent kind first.
    pub fn samples(&self) -> Vec<FailureSample> {
        let kinds = self.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        let mut out = kinds.clone();
        // A stable sort, so kinds of one count stay in the order of arrival.
        out.sort_by_key(|k| std::cmp::Reverse(k.count));
        out
    }
}

/// Says in one line what the failing action saw.
fn sentence(cause: &Cause) -> String {
    let text = match cause {
        Cause::Expect {
            waited,
            received,
            head,
        } => {
            let waited = match waited {
                Waited::Pattern(p) => format!("the text \"{}\"", p.escape_ascii()),
                Waited::Bytes(n) => format!("{n} bytes"),
                Waited::MinBytes(n) => format!("at least {n} bytes"),
            };
            let got = match (*received, head.len()) {
                (0, _) => "nothing".to_owned(),
                (n, h) if n > h => format!("{n} bytes that begin with \"{}\"", head.escape_ascii()),
                (n, _) => format!("{n} bytes: \"{}\"", head.escape_ascii()),
            };
            format!("waited for {waited} and received {got}")
        }
        Cause::Open { host, port } => match host {
            Some(h) => format!("no connection to {} port {port}", h.escape_ascii()),
            None => format!("no connection on port {port}"),
        },
        Cause::Template(e) => e.to_string(),
        Cause::Invalid(text) | Cause::Assertion(text) => text.clone(),
        Cause::Transport { io: Some(kind) } => format!("the connection reported: {kind}"),
        Cause::Transport { io: None } => String::new(),
    };
    clip(text)
}

/// Cuts `text` at a character boundary and keeps it on one line.
fn clip(text: String) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if text.len() <= DETAIL_BYTES {
        return text;
    }
    let mut end = DETAIL_BYTES - 3;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &text[..end])
}

#[cfg(test)]
mod tests {
    use fps_flow::Step;

    use super::*;

    fn detail(index: usize, cause: Cause) -> FailureDetail {
        FailureDetail {
            flow: "page".into(),
            side: Side::Client,
            path: vec![Step::Action {
                index,
                kind: Some("expect".into()),
            }],
            action_type: "expect",
            cause,
        }
    }

    fn expect(received: usize, head: &[u8]) -> Cause {
        Cause::Expect {
            waited: Waited::Pattern(b"\r\n".to_vec()),
            received,
            head: head.to_vec(),
        }
    }

    #[test]
    fn failures_of_one_kind_share_a_sample() {
        let log = FailureLog::default();
        log.add(&detail(2, expect(0, b"")), Reason::ExpectTimeout);
        for _ in 0..3 {
            log.add(&detail(3, expect(5, b"ab\x00\r\n")), Reason::PeerClosed);
        }
        log.add(&detail(3, expect(0, b"")), Reason::ExpectTimeout);
        let got: Vec<(String, Reason, u32, String)> = log
            .samples()
            .into_iter()
            .map(|s| (s.action, s.reason, s.count, s.detail))
            .collect();
        let row = |a: &str, r, n, d: &str| (a.to_owned(), r, n, d.to_owned());
        assert_eq!(
            got,
            [
                row(
                    "action 4: expect",
                    Reason::PeerClosed,
                    3,
                    r#"waited for the text "\r\n" and received 5 bytes: "ab\x00\r\n""#
                ),
                row(
                    "action 3: expect",
                    Reason::ExpectTimeout,
                    1,
                    r#"waited for the text "\r\n" and received nothing"#
                ),
                row(
                    "action 4: expect",
                    Reason::ExpectTimeout,
                    1,
                    r#"waited for the text "\r\n" and received nothing"#
                ),
            ]
        );
    }

    #[test]
    fn a_log_has_a_bound() {
        let log = FailureLog::default();
        for i in 0..100 {
            log.add(
                &detail(i, Cause::Invalid("é".repeat(1000))),
                Reason::Internal,
            );
        }
        let samples = log.samples();
        assert_eq!(samples.len(), KINDS);
        assert!(samples.iter().all(|s| s.detail.len() <= DETAIL_BYTES));
        assert!(samples[0].detail.ends_with("..."));
        assert_eq!(log.budget().remaining(), LOOKED_AT);
    }
}
