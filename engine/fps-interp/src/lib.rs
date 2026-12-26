// SPDX-License-Identifier: GPL-3.0-only
//! Flow program interpreter.
//!
//! The interpreter runs one side of one session, a compiled program from
//! `fps-flow`, over a transport that implements [`fps_io::SessionIo`]. A
//! [`Session`] renders the opening `connect` or `accept`, asks an [`Opener`]
//! for the transport, and then runs `send`, the three `expect` stop rules,
//! `delay`, `set`, `loop`, `branch`, and `close`. Every random draw comes
//! from the generator that [`session_rng`] derives from the run seed and the
//! session id, and time comes from the Tokio clock, so tests pause it.
//!
//! A failed side returns a [`Failure`], whose [`Reason`] is one value of the
//! `reason` label of `contracts/metrics/catalog.yaml`. A caller that attaches
//! a [`DetailBudget`] also gets a [`FailureDetail`] for a bounded number of
//! failed sides, see [`detail`].
//!
//! UDP flows run over [`fps_io::DatagramIo`] with
//! [`Session::run_datagram_program`] and a [`DatagramOpener`]. Each `send`
//! writes one datagram, each `expect` reads and consumes exactly one
//! datagram, which also becomes `last`, and `close` releases the socket.
//!
//! The `tls_upgrade` action hands the transport of a running session to a
//! [`TlsUpgrader`], which wraps it in TLS in place, see [`upgrade`].
//!
//! A [`ScenarioInstance`] runs every flow of one scenario that
//! [`fps_flow::Scenario::parse_instance`] compiled. It orders flows by
//! `after`, starts spawned flows at each `spawn`, shares the variables that
//! `set` binds between flows, and fails as a whole when any flow fails,
//! including a spawned one.
#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod delay;
pub mod detail;
pub mod failure;
pub mod instance;
pub mod open;
pub mod rng;
pub mod session;
pub mod upgrade;

pub use detail::{Cause, DetailBudget, FailureDetail, Waited};
pub use failure::{Failure, FailureKind, Reason};
pub use instance::{
    FlowEnv, FlowState, InstanceConfig, InstanceError, ScenarioInstance, SideRecord, Sides,
    SpawnQueue, SpawnRequest,
};
pub use open::{DatagramOpener, OpenKind, OpenRequest, Opener};
pub use rng::{session_rng, Side};
pub use session::{Limits, Session, SessionCtx, SideStats, TransactionSink, VECTORED_FILL_MIN};
pub use upgrade::{BoxedIo, TlsUpgrader, UpgradeError, UpgradeFuture, UpgradeRequest};
