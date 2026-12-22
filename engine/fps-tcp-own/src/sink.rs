// SPDX-License-Identifier: GPL-3.0-only
//! The hand-over of accepted connections to a sink, on the thread of the lane
//! (TRN-46).
//!
//! [`OwnStack::accept`](crate::OwnStack::accept) wakes a task, which takes the
//! stack lock to pop one connection. A listener that is made with
//! [`OwnStack::listen_sink`](crate::OwnStack::listen_sink) has no task: the
//! thread that pumps the stack offers every connection that finished its
//! handshake to its [`AcceptSink`] in its own pass, in the lock hold that
//! receives the frames.
//!
//! The offer has two steps, so that the delivery runs with the stack lock
//! released. [`AcceptSink::reserve`] runs under the lock and must not block:
//! it answers whether the sink has room for a connection of the host
//! `local` and, when it has, keeps that room. The pass then takes the
//! connection off the accept queue, drops the lock, builds the session, and
//! calls [`AcceptPermit::send`], which cannot fail.
//!
//! A connection that the sink has no room for stays in the accept queue of
//! its listener and counts in its backlog, as a kernel with
//! `tcp_abort_on_overflow` 0 keeps it. It is held per local host, in arrival
//! order: a host without room holds back no connection of another host of the
//! same listener, and a pass that finds the sink full for a host asks once for
//! that host and does not scan the connections behind it. A pass that hands
//! nothing over and refuses nothing moves nothing, so a lane that holds only
//! such connections stays idle.

use std::net::SocketAddr;

use crate::OwnSession;

/// What a sink answers to an offer.
pub enum Reserve {
    /// The sink kept room for the connection: the pass takes the connection
    /// off the queue and delivers it through the permit.
    Room(Box<dyn AcceptPermit>),
    /// The sink has no room for a connection of this host now. The connection
    /// stays in the accept queue and is offered again in a later pass.
    Full,
    /// The sink takes no connection of this host and keeps none: the pass
    /// resets the connection, as a closed port resets it.
    Refuse,
}

impl std::fmt::Debug for Reserve {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Room(_) => "Room",
            Self::Full => "Full",
            Self::Refuse => "Refuse",
        })
    }
}

/// Room that a sink kept for one connection.
pub trait AcceptPermit: Send {
    /// Delivers the session, which the pass built after it let go of the
    /// stack lock, with the address of its peer. It cannot fail: a sink whose
    /// consumer is gone drops the session, which closes it.
    fn send(self: Box<Self>, session: OwnSession, peer: SocketAddr);
}

/// The consumer of the connections of a listener.
pub trait AcceptSink: Send + Sync {
    /// Asks for room for a connection that arrived at `local` from `peer`. It
    /// runs on the lane thread with the lock of the stack held, so it takes no
    /// lock that a caller of the stack holds while it calls the stack, and it
    /// does not wait.
    fn reserve(&self, local: SocketAddr, peer: SocketAddr) -> Reserve;
}
