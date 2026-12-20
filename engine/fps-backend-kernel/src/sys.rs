// SPDX-License-Identifier: GPL-3.0-only
//! Socket options that `socket2` does not expose.
//!
//! `socket2` 0.6 has no setter for `IP_BIND_ADDRESS_NO_PORT`,
//! `IP_LOCAL_PORT_RANGE`, or `TCP_WINDOW_CLAMP`, so this module calls
//! `setsockopt` through `libc`. Neither `socket2` nor Tokio receives into an
//! initialized `&mut [u8]` with `MSG_TRUNC`, so the module also casts the
//! buffer of [`crate::KernelDatagram`] receives for `socket2`. It is the only module
//! of the crate that contains `unsafe` code.

use std::io;

use socket2::Socket;

use crate::PortRange;

/// `IP_LOCAL_PORT_RANGE` from `linux/in.h`, added in Linux 6.3. The `libc`
/// crate does not define it yet.
#[cfg(target_os = "linux")]
const IP_LOCAL_PORT_RANGE: libc::c_int = 51;

/// Defers the choice of the source port from `bind` to `connect`, so a port is
/// shared by sessions with different destinations.
pub(crate) fn set_bind_address_no_port(sock: &Socket) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        set_u32(sock, libc::IPPROTO_IP, libc::IP_BIND_ADDRESS_NO_PORT, 1)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = sock;
        Err(unsupported("IP_BIND_ADDRESS_NO_PORT"))
    }
}

/// Limits the source port that the kernel picks for this socket to `range`.
///
/// Kernels before 6.3 reject the option with `ENOPROTOOPT`.
pub(crate) fn set_local_port_range(sock: &Socket, range: PortRange) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        set_u32(sock, libc::IPPROTO_IP, IP_LOCAL_PORT_RANGE, range.encode())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (sock, range);
        Err(unsupported("IP_LOCAL_PORT_RANGE"))
    }
}

/// Bounds the receive window of the socket, and with it the window scale
/// that the handshake advertises, to `clamp` bytes.
pub(crate) fn set_window_clamp(sock: &Socket, clamp: u32) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        set_u32(sock, libc::IPPROTO_TCP, libc::TCP_WINDOW_CLAMP, clamp)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (sock, clamp);
        Err(unsupported("TCP_WINDOW_CLAMP"))
    }
}

/// Returns the `TCP_WINDOW_CLAMP` of the socket, for the tests of the crate.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn window_clamp(sock: &Socket) -> io::Result<u32> {
    use std::os::fd::AsRawFd;

    let mut value: u32 = 0;
    let mut len = LEN_U32;
    let ptr: *mut libc::c_void = std::ptr::from_mut(&mut value).cast();
    // SAFETY: `sock` owns the open socket `fd` for the duration of the call,
    // `ptr` points to `value`, which lives on the stack until the call
    // returns, and `len` tells the kernel that it may write at most the 4
    // bytes of `value`. The kernel writes a 32 bit integer for this option.
    let rc = unsafe {
        libc::getsockopt(
            sock.as_raw_fd(),
            libc::IPPROTO_TCP,
            libc::TCP_WINDOW_CLAMP,
            ptr,
            &mut len,
        )
    };
    if rc == 0 {
        Ok(value)
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Receives one datagram into `buf` and returns its full length and its
/// source address.
///
/// On Linux the call passes `MSG_TRUNC`, so the length names the whole
/// datagram even when it exceeds `buf.len()`. `MSG_PEEK` in `flags` leaves
/// the datagram queued. The socket must be nonblocking, so an empty queue
/// fails with [`io::ErrorKind::WouldBlock`] for the readiness loop of Tokio.
pub(crate) fn recv_from(
    sock: &Socket,
    buf: &mut [u8],
    flags: libc::c_int,
) -> io::Result<(usize, std::net::SocketAddr)> {
    #[cfg(target_os = "linux")]
    let flags = flags | libc::MSG_TRUNC;
    let ptr: *mut [u8] = buf;
    // SAFETY: `MaybeUninit<u8>` has the size, alignment, and validity of
    // `u8`, so the cast keeps the length and the exclusive borrow of `buf`.
    // Every byte of `buf` is initialized, and `recv_from_with_flags` writes
    // only bytes that the kernel received, so `buf` holds only initialized
    // bytes when the borrow ends, as its type requires.
    let uninit = unsafe { &mut *(ptr as *mut [std::mem::MaybeUninit<u8>]) };
    let (n, from) = sock.recv_from_with_flags(uninit, flags)?;
    let from = from
        .as_socket()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "source is not an IP address"))?;
    Ok((n, from))
}

/// The soft and the hard limit on open files of this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NofileLimit {
    /// The limit that the kernel enforces (`RLIMIT_NOFILE`, soft).
    pub soft: u64,
    /// The ceiling for the soft limit, which a privileged process may raise up
    /// to `fs.nr_open`.
    pub hard: u64,
}

/// Reads the open file limits of this process. `RLIM_INFINITY` reads as
/// `u64::MAX`.
#[cfg(target_os = "linux")]
pub fn nofile_limit() -> io::Result<NofileLimit> {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `lim` is a valid, writable `rlimit` on the stack for the whole
    // call, which only writes its two fields.
    let rc = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) };
    if rc == 0 {
        Ok(NofileLimit {
            soft: lim.rlim_cur,
            hard: lim.rlim_max,
        })
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Sets the open file limits of this process. Raising `hard` needs
/// `CAP_SYS_RESOURCE`, and the kernel refuses a value above `fs.nr_open`.
#[cfg(target_os = "linux")]
pub fn set_nofile_limit(limit: NofileLimit) -> io::Result<()> {
    let lim = libc::rlimit {
        rlim_cur: limit.soft,
        rlim_max: limit.hard,
    };
    // SAFETY: `lim` is a valid `rlimit` on the stack that the call only reads.
    let rc = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &lim) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Reads the open file limits of this process (Linux only).
#[cfg(not(target_os = "linux"))]
pub fn nofile_limit() -> io::Result<NofileLimit> {
    Err(unsupported("RLIMIT_NOFILE"))
}

/// Sets the open file limits of this process (Linux only).
#[cfg(not(target_os = "linux"))]
pub fn set_nofile_limit(limit: NofileLimit) -> io::Result<()> {
    let _ = limit;
    Err(unsupported("RLIMIT_NOFILE"))
}

/// The length of a 32 bit option value, which always fits `socklen_t`.
#[cfg(target_os = "linux")]
const LEN_U32: libc::socklen_t = std::mem::size_of::<u32>() as libc::socklen_t;

#[cfg(not(target_os = "linux"))]
fn unsupported(option: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        format!("{option} exists only on Linux"),
    )
}

#[cfg(target_os = "linux")]
fn set_u32(sock: &Socket, level: libc::c_int, name: libc::c_int, value: u32) -> io::Result<()> {
    use std::os::fd::AsRawFd;

    // Every option of this module takes a 32 bit integer.
    const LEN: libc::socklen_t = LEN_U32;
    let fd = sock.as_raw_fd();
    let ptr: *const libc::c_void = std::ptr::from_ref(&value).cast();
    // SAFETY: `fd` is an open socket because `sock` owns it for the duration
    // of the call, `ptr` points to `value`, which lives on the stack until the
    // call returns, and `LEN` equals the size of `value`, so the kernel reads
    // only initialized memory that this function owns.
    let rc = unsafe { libc::setsockopt(fd, level, name, ptr, LEN) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
