// SPDX-License-Identifier: GPL-3.0-only
//! The `connect` and `accept` seam.
//!
//! The interpreter renders the host and port of the opening action and asks
//! an [`Opener`] for the session transport. A transport backend implements
//! the trait over its sockets, and tests hand out ends of the in memory
//! duplex of `fps-io`. UDP flows open through a [`DatagramOpener`] in
//! place of an [`Opener`].

use std::future::Future;
use std::io;
use std::net::IpAddr;

use fps_io::{DatagramIo, SessionIo};

/// The action that opens a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenKind {
    /// The client side dials the peer.
    Connect,
    /// The server side accepts one session.
    Accept,
}

/// A rendered `connect` or `accept` action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenRequest<'a> {
    /// The opening action.
    pub kind: OpenKind,
    /// The rendered host of `connect`, or `None` when the engine picks an
    /// address from the server pool.
    pub host: Option<&'a [u8]>,
    /// The rendered port.
    pub port: u16,
}

/// Opens the transport of one session side.
///
/// The interpreter bounds the returned future with its open timeout and
/// classifies errors by kind. [`io::ErrorKind::ConnectionRefused`] fails the
/// session with reason `connect_refused`, and [`io::ErrorKind::TimedOut`]
/// with reason `connect_timeout`.
pub trait Opener {
    /// The transport of an opened session.
    type Io: SessionIo;

    /// Opens the session that `request` describes.
    fn open(&mut self, request: OpenRequest<'_>) -> impl Future<Output = io::Result<Self::Io>>;

    /// Returns the address of the server of the connection that
    /// [`Opener::open`] will open for `request`: the peer on the client side
    /// and the own address on the server side. `None`, the default, is for a
    /// transport that knows no address. The interpreter asks before it opens,
    /// and only for a program that reads `session.server_ip`.
    fn server_ip(&self, _request: &OpenRequest<'_>) -> Option<IpAddr> {
        None
    }
}

/// Opens the datagram socket of one UDP session side.
///
/// For `connect`, the opener returns a socket connected to the peer
/// address. For `accept`, it binds the port, waits for the first datagram,
/// binds the session to the source address of that datagram, and returns a
/// socket on which that datagram stays queued for the first `expect`, as
/// the datagram rules of `contracts/README.md` require. The interpreter
/// bounds the returned future with its open timeout and classifies errors
/// as [`Opener`] describes.
pub trait DatagramOpener {
    /// The socket of an opened session.
    type Io: DatagramIo;

    /// Opens the session that `request` describes.
    fn open(&mut self, request: OpenRequest<'_>) -> impl Future<Output = io::Result<Self::Io>>;

    /// Returns the address of the server, see [`Opener::server_ip`].
    fn server_ip(&self, _request: &OpenRequest<'_>) -> Option<IpAddr> {
        None
    }
}
