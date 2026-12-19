// SPDX-License-Identifier: GPL-3.0-only
//! Opening a port: one XSK map, one socket per queue, and the XDP program.

use std::sync::Arc;

use crate::config::{ConfigError, PortConfig, MAX_RX_QUEUES};
use crate::error::AfXdpError;
use crate::queue::{AfXdpQueue, QueueInfo};
use crate::sys::{self, Promiscuous, XdpMode, XskMap};

/// What [`open_port`] did, as the kernel reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortInfo {
    /// The interface name.
    pub interface: String,
    /// The interface index.
    pub ifindex: u32,
    /// Whether the XDP program runs in the driver or in the generic hook.
    pub xdp_mode: XdpMode,
    /// One entry per queue, in the order of [`PortConfig::queues`], with the
    /// bind mode read from each socket.
    pub queues: Vec<QueueInfo>,
    /// The receive queues of the device before the program attached.
    pub rx_queues_before: u32,
    /// The transmit queues of the device before the program attached.
    pub tx_queues_before: u32,
    /// The receive queues of the device after the program attached. A
    /// virtio_net device raises the count by one per CPU at that moment
    /// (8 become 16), and the queues that the port did not ask for are bound
    /// for receive only, see [`PortInfo::rx_only`].
    pub rx_queues_after: u32,
    /// The transmit queues of the device after the program attached.
    pub tx_queues_after: u32,
    /// One entry per receive only queue, in queue order: a queue that
    /// [`PortConfig::queues`] does not list and that the device has after the
    /// attach.
    pub rx_only: Vec<QueueInfo>,
    /// Whether the port holds a reference on the promiscuous mode of the
    /// interface, see [`PortConfig::promiscuous`]. The interface may be
    /// promiscuous for another reason when this is `false`.
    pub promiscuous: bool,
}

/// An open port and its queues. Dropping the last queue detaches the XDP
/// program, so the kernel stack sees every frame again.
#[derive(Debug)]
pub struct OpenedPort {
    /// What was opened.
    pub info: PortInfo,
    /// One queue per entry of [`PortConfig::queues`], in the same order. Give
    /// each to its own worker, see [`crate::Workers`].
    pub queues: Vec<AfXdpQueue>,
    /// One queue per entry of [`PortInfo::rx_only`], in the same order. A
    /// frame reaches a socket only on the queue it arrived on, so these
    /// sockets take the frames that the device spreads over queues that no
    /// lane serves. Receive from them and never send on them: the device may
    /// have no transmit queue of that number. `fps_datapath::RxOnly` takes
    /// them.
    pub rx_only: Vec<AfXdpQueue>,
}

/// Counts the receive and transmit queues of `interface` from sysfs. Inside a
/// network namespace this needs the sysfs of that namespace, which
/// `ip netns exec` mounts.
fn queue_counts(interface: &str) -> std::io::Result<(u32, u32)> {
    let (mut rx, mut tx) = (0u32, 0u32);
    for entry in std::fs::read_dir(format!("/sys/class/net/{interface}/queues"))? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("rx-") {
            rx += 1;
        } else if name.starts_with("tx-") {
            tx += 1;
        }
    }
    Ok((rx, tx))
}

/// Opens every queue of `config` and attaches the XDP program that steers
/// frames to them.
///
/// The program sends a frame that arrives on queue `n` to the socket of queue
/// `n`, and passes it to the kernel stack when no socket serves that queue, so
/// queues that the port does not open keep working. The program attaches in
/// the driver when the device supports it and in the generic hook otherwise.
/// Each queue binds with the requested [`crate::BindMode`], and the mode that
/// the socket reports comes back in [`PortInfo::queues`].
///
/// Every receive queue of the device gets a socket. The queues of
/// [`PortConfig::queues`] bind for receive and transmit before the program
/// attaches. The program may change the queue count of the device (virtio_net
/// adds one receive queue per CPU), so the call counts the queues again after
/// the attach and binds each queue that is left for receive only
/// ([`OpenedPort::rx_only`]), which leaves no frame to the kernel stack. A
/// device with more than [`MAX_RX_QUEUES`] receive queues is refused with an
/// error that names `ethtool -L`.
///
/// While [`PortConfig::promiscuous`] is set (the default) the port also holds
/// the interface in promiscuous mode, so a physical NIC does not drop the
/// frames for the synthetic MACs of the hosts. The hold is a reference on the
/// kernel's promiscuity count, taken with an `AF_PACKET` socket that receives
/// no frame, and it ends when the last queue drops, also when the process
/// dies. It never clears a promiscuous mode that someone else set.
///
/// The call needs `CAP_NET_ADMIN`, `CAP_NET_RAW`, and `CAP_BPF` or `CAP_SYS_ADMIN`
/// in the network namespace of the interface, and it fails when the interface
/// already has an XDP program.
///
/// # Errors
///
/// Returns [`AfXdpError::Config`] for a refused setting, and
/// [`AfXdpError::Syscall`] or [`AfXdpError::Program`] for the step that the
/// kernel refused. A request for [`crate::BindMode::ZeroCopy`] on a driver
/// without zero copy fails at the step `bind`, which
/// [`AfXdpError::is_zero_copy_unsupported`] recognizes.
pub fn open_port(config: &PortConfig) -> Result<OpenedPort, AfXdpError> {
    config.validate(sys::page_size())?;
    let interface = config.interface.as_str();
    let port_fail = |step: &'static str| {
        move |source: std::io::Error| AfXdpError::Syscall {
            step,
            interface: interface.to_owned(),
            queue: None,
            source,
        }
    };
    let ifindex = sys::if_nametoindex(interface).map_err(port_fail("look up the interface"))?;
    let promisc = if config.promiscuous {
        Some(Arc::new(
            Promiscuous::acquire(ifindex).map_err(port_fail("set promiscuous mode"))?,
        ))
    } else {
        None
    };
    let (rx_before, tx_before) = queue_counts(interface).map_err(port_fail("count the queues"))?;
    let too_many = |count: u32| {
        AfXdpError::Config(ConfigError::RxQueues {
            interface: interface.to_owned(),
            count,
            max: MAX_RX_QUEUES,
        })
    };
    if rx_before > MAX_RX_QUEUES {
        return Err(too_many(rx_before));
    }
    // The map has a slot for every queue that the device may have after the
    // attach, because the program is bound to this map.
    let wanted = config
        .queues
        .iter()
        .max()
        .map_or(1, |m| m.saturating_add(1));
    let map =
        Arc::new(XskMap::new(wanted.max(MAX_RX_QUEUES)).map_err(port_fail("create the XSK map"))?);
    let mut queues = Vec::with_capacity(config.queues.len());
    let mut infos = Vec::with_capacity(config.queues.len());
    for &queue_id in &config.queues {
        let q = AfXdpQueue::open(interface, ifindex, queue_id, &config.queue, &map)?;
        infos.push(QueueInfo {
            queue_id,
            requested: config.queue.mode,
            bound: q.bind_mode().map_err(port_fail("read XDP_OPTIONS"))?,
        });
        queues.push(q);
    }
    let attached = sys::attach_redirect(ifindex, Arc::clone(&map)).map_err(|e| {
        if e.log.is_empty() {
            AfXdpError::Syscall {
                step: e.step,
                interface: interface.to_owned(),
                queue: None,
                source: e.source,
            }
        } else {
            AfXdpError::Program {
                interface: interface.to_owned(),
                detail: format!("{}: {}", e.source, e.log),
            }
        }
    })?;
    let xdp_mode = attached.mode;
    let attached = Arc::new(attached);
    // The attach may have added receive queues, so count again and bind
    // every queue that the port did not ask for.
    let (rx_after, tx_after) = queue_counts(interface).map_err(port_fail("count the queues"))?;
    if rx_after > MAX_RX_QUEUES {
        return Err(too_many(rx_after));
    }
    let mut rx_only = Vec::new();
    let mut rx_only_info = Vec::new();
    for queue_id in 0..rx_after {
        if config.queues.contains(&queue_id) {
            continue;
        }
        let mut q = AfXdpQueue::open(interface, ifindex, queue_id, &config.queue, &map)?;
        rx_only_info.push(QueueInfo {
            queue_id,
            requested: config.queue.mode,
            bound: q.bind_mode().map_err(port_fail("read XDP_OPTIONS"))?,
        });
        q.keep_attached(Arc::clone(&attached));
        q.keep_promiscuous(promisc.clone());
        rx_only.push(q);
    }
    for q in &mut queues {
        q.keep_attached(Arc::clone(&attached));
        q.keep_promiscuous(promisc.clone());
    }
    let promiscuous = promisc.is_some();
    Ok(OpenedPort {
        info: PortInfo {
            interface: interface.to_owned(),
            ifindex,
            xdp_mode,
            queues: infos,
            rx_queues_before: rx_before,
            tx_queues_before: tx_before,
            rx_queues_after: rx_after,
            tx_queues_after: tx_after,
            rx_only: rx_only_info,
            promiscuous,
        },
        queues,
        rx_only,
    })
}
