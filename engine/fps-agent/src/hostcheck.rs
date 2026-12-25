// SPDX-License-Identifier: GPL-3.0-only
//! What the host lacks for a run on the kernel backend (AGT-40).
//!
//! The kernel backend uses the addresses and routes of the host, and the agent
//! changes neither. [`check`] looks at the first and the last address of each
//! host pool before a run starts, so that its work does not grow with the
//! number of addresses, and puts every fault into one answer: the causes on the
//! first line, and on the second line the commands that repair them.
//!
//! - A pool that this process serves or dials from must be local: the routing
//!   table has to say so, and a socket has to bind the address. The table
//!   decides, because with `ip_nonlocal_bind` a bind passes for an address
//!   that nothing answers.
//! - A pool on another agent (a slice of `count` 0, CON-41) needs a route, and
//!   the route has to leave through the interface of the plan port, or through
//!   a VLAN or a bond on top of it. Otherwise the traffic passes by the device
//!   under test.
//! - The same holds for the way back, when the clients of this plan's servers
//!   run on other agents (a client slice of `count` 0, bug #1006). A missing
//!   route is no fault there: it cannot let the answers pass by the device, and
//!   with address translation on the device nothing needs it.
//!
//! A pool in the loopback range is not looked up, because agents that share one
//! host reach each other through `lo`. A look up that the host does not answer
//! is not a fault: the run then reports what it meets.

use std::io::{self, Read};
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use socket2::{Domain, Protocol, Socket, Type};

use crate::assemble::{Pools, Sides};
use crate::plan::{HostPoolSlice, HostRole, Plan, Topology};
use crate::run::RunError;

/// What the routing table says about an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    /// The address is an address of this host.
    Local,
    /// Packets leave through the interface of this index.
    Through(u32),
    /// There is no route, or one that drops the packets.
    Missing,
}

/// One network interface.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Link {
    index: u32,
    name: String,
    /// The interface that a VLAN, macvlan, or ipvlan interface sits on.
    under: Option<u32>,
    /// The bond or bridge that the interface is a member of.
    master: Option<u32>,
}

/// The questions that the check asks the host.
trait Host {
    fn route(&self, dst: IpAddr, src: Option<IpAddr>) -> io::Result<Route>;
    fn binds(&self, address: IpAddr) -> bool;
    fn links(&self) -> io::Result<Vec<Link>>;
}

/// Checks that the host has the addresses and routes that `plan` needs for
/// `sides` on the kernel backend.
///
/// # Errors
///
/// Returns [`RunError::Host`] with every fault of the host.
pub fn check(plan: &Plan, sides: Sides) -> Result<(), RunError> {
    check_on(&Kernel, plan, sides)
}

/// The faults of one check, as causes and commands.
#[derive(Default)]
struct Faults {
    causes: Vec<String>,
    commands: Vec<String>,
    /// Sentences that follow the `run:` line.
    notes: Vec<String>,
}

impl Faults {
    fn add(&mut self, cause: String, commands: impl IntoIterator<Item = String>) {
        self.causes.push(cause);
        for c in commands {
            if !self.commands.contains(&c) {
                self.commands.push(c);
            }
        }
    }

    fn into_result(self) -> Result<(), RunError> {
        if self.causes.is_empty() {
            return Ok(());
        }
        let mut text = self.causes.join("; ");
        if !self.commands.is_empty() {
            text.push_str("\nrun: ");
            text.push_str(&self.commands.join(" && "));
        }
        for note in &self.notes {
            text.push('\n');
            text.push_str(note);
        }
        Err(RunError::Host(text))
    }
}

/// A pool that this process uses, with the lowest and the highest index.
struct Use<'p> {
    slice: &'p HostPoolSlice,
    first: u32,
    last: u32,
}

fn widen<'p>(uses: &mut Vec<Use<'p>>, slice: &'p HostPoolSlice, first: u32, last: u32) {
    match uses.iter_mut().find(|u| u.slice.name == slice.name) {
        Some(u) => {
            u.first = u.first.min(first);
            u.last = u.last.max(last);
        }
        None => uses.push(Use { slice, first, last }),
    }
}

fn check_on(host: &dyn Host, plan: &Plan, sides: Sides) -> Result<(), RunError> {
    let clients = sides.client() && plan.topology != Topology::ServerSim;
    let servers = sides.server() && plan.topology != Topology::ClientSim;
    let pools = Pools::new(plan)?;
    // The pools with addresses here, as `assemble` gives them to the workers,
    // and the pairs of a client pool and a server pool that the clients dial.
    let mut own: Vec<Use<'_>> = Vec::new();
    let mut dials: Vec<(&str, &HostPoolSlice)> = Vec::new();
    for w in &plan.workers {
        if clients {
            for rate in &w.rates {
                let Some(entry) = plan.mix.iter().find(|e| e.id == rate.mix_entry) else {
                    continue;
                };
                let (client, _) = pools.get(&entry.client_pool, HostRole::Client)?;
                if let Some(r) = Pools::range(w, client).and_then(ends) {
                    widen(&mut own, client, r.0, r.1);
                }
                if plan.topology == Topology::AppSim {
                    let (server, _) = pools.get(&entry.server_pool, HostRole::Server)?;
                    dials.push((&client.name, server));
                }
            }
        }
        if servers {
            for entry in &plan.mix {
                let (server, _) = pools.get(&entry.server_pool, HostRole::Server)?;
                if let Some(r) = Pools::range(w, server).and_then(ends) {
                    widen(&mut own, server, r.0, r.1);
                }
            }
        }
    }

    let mut faults = Faults::default();
    // The first address of each own pool that passed, the source of the route
    // lookups.
    let mut sources: Vec<(&str, IpAddr)> = Vec::new();
    for u in own.iter().filter(|u| u.slice.dhcp4.is_none()) {
        let pool = pools.get(&u.slice.name, u.slice.role)?.1;
        let ends = [
            Pools::address(pool, u.first)?,
            Pools::address(pool, u.last)?,
        ];
        let name = named(u.slice);
        let mut passed = true;
        for address in ends {
            let binds = host.binds(address);
            let local = match host.route(address, None) {
                Ok(route) => route == Route::Local,
                Err(_) => binds,
            };
            if local && (binds || address.is_ipv4()) {
                continue;
            }
            let add =
                (!local).then(|| format!("sudo ip route add local {} dev lo", prefix(u.slice)));
            // A local route alone does not make an IPv6 address bindable.
            let sysctl = (!binds && address.is_ipv6())
                .then(|| "sudo sysctl -w net.ipv6.ip_nonlocal_bind=1".to_owned());
            let port = port_of(plan, u.slice)
                .map(|i| format!(" of port {} on {i}", u.slice.port))
                .unwrap_or_default();
            faults.add(
                format!("{name}{port} is not on this host"),
                add.into_iter().chain(sysctl),
            );
            passed = false;
            break;
        }
        if passed {
            sources.push((&u.slice.name, ends[0]));
        }
    }

    // The pools on other agents: the servers that the clients here dial, and the
    // clients that the servers here answer, when the plan holds their pool.
    let mut remote: Vec<(&HostPoolSlice, Vec<IpAddr>)> = Vec::new();
    for slice in &plan.host_pools {
        if slice.count != 0 || slice.dhcp4.is_some() {
            continue;
        }
        let from: Vec<&str> = match slice.role {
            HostRole::Server => dials
                .iter()
                .filter(|(_, s)| s.name == slice.name)
                .map(|(c, _)| *c)
                .collect(),
            // The answers leave from the servers of the port that the slice
            // names.
            HostRole::Client if servers => plan
                .host_pools
                .iter()
                .filter(|p| p.role == HostRole::Server && p.port == slice.port)
                .map(|p| p.name.as_str())
                .collect(),
            _ => continue,
        };
        if from.is_empty() || slice.pool_count == 0 {
            continue;
        }
        let mut addresses: Vec<IpAddr> = sources
            .iter()
            .filter(|(n, _)| from.contains(n))
            .map(|(_, a)| *a)
            .collect();
        addresses.dedup();
        remote.push((slice, addresses));
    }
    let mut links = None;
    for (slice, from) in remote {
        let pool = pools.get(&slice.name, slice.role)?.1;
        let ends = [
            Pools::address(pool, 0)?,
            Pools::address(pool, slice.pool_count - 1)?,
        ];
        if ends.iter().all(IpAddr::is_loopback) {
            continue;
        }
        let from: Vec<Option<IpAddr>> = if from.is_empty() {
            vec![None]
        } else {
            from.into_iter().map(Some).collect()
        };
        let lookups = from.iter().flat_map(|s| ends.iter().map(move |d| (*d, *s)));
        for (dst, src) in lookups {
            let Ok(route) = host.route(dst, src) else {
                continue;
            };
            let links = match &links {
                Some(l) => l,
                None => links.insert(host.links().unwrap_or_default()),
            };
            if let Some((cause, command)) = judge(plan, slice, route, links) {
                faults.add(cause, command);
                if slice.role == HostRole::Client && matches!(route, Route::Through(_)) {
                    faults.notes.push(translation_note(slice));
                }
                break;
            }
        }
    }
    faults.into_result()
}

/// What a user with address translation on the device needs to know about the
/// route back to the clients.
fn translation_note(slice: &HostPoolSlice) -> String {
    format!(
        "If the device under test translates the addresses of the clients, the route to {} is \
         not used, and adding it does no harm.",
        prefix(slice)
    )
}

/// The fault of the route `route` to the remote pool `slice`, if it has one.
fn judge(
    plan: &Plan,
    slice: &HostPoolSlice,
    route: Route,
    links: &[Link],
) -> Option<(String, Option<String>)> {
    let name = named(slice);
    let prefix = prefix(slice);
    let interface = port_of(plan, slice);
    let clients = slice.role == HostRole::Client;
    let via = |verb: &str| {
        let device = interface.map(|i| format!(" dev {i}")).unwrap_or_default();
        Some(format!(
            "sudo ip route {verb} {prefix} via <address of the device under test>{device}"
        ))
    };
    match route {
        Route::Local => Some((
            format!(
                "{name} runs on another agent, but its addresses are local on this host, so {}",
                if clients {
                    "the answers would not reach the device under test"
                } else {
                    "the test would not leave this machine"
                }
            ),
            Some(format!("sudo ip route del local {prefix} dev lo")),
        )),
        // No answer can leave, so the run fails by itself.
        Route::Missing if clients => None,
        Route::Missing => {
            let port = interface
                .map(|i| format!(", which port {} on {i} has to reach", slice.port))
                .unwrap_or_default();
            Some((
                format!("no route to {name} on another agent{port}"),
                via("add"),
            ))
        }
        Route::Through(out) => {
            let interface = interface?;
            // Without the list of the interfaces nothing can be said.
            if links.is_empty() {
                return None;
            }
            let Some(port) = links.iter().find(|l| l.name == interface) else {
                return Some((
                    format!(
                        "this host has no interface {interface}, which port {} of the plan names",
                        slice.port
                    ),
                    None,
                ));
            };
            if on_port(links, port.index, out) {
                return None;
            }
            let other = links
                .iter()
                .find(|l| l.index == out)
                .map_or("another interface", |l| l.name.as_str());
            let what = if clients { "answers" } else { "test" };
            Some((
                format!(
                    "the route to {name} goes through {other} and not through {interface} of port \
                     {}, so the {what} would pass by the device under test",
                    slice.port
                ),
                via("replace"),
            ))
        }
    }
}

/// Tells whether packets that leave through `out` cross the interface `port`:
/// `out` is the port itself, or a VLAN, a bond, or a bridge on top of it.
fn on_port(links: &[Link], port: u32, out: u32) -> bool {
    let mut on = vec![port];
    let mut next = 0;
    while let Some(&below) = on.get(next) {
        let over = links
            .iter()
            .filter(|l| l.under == Some(below))
            .map(|l| l.index);
        let master = links
            .iter()
            .find(|l| l.index == below)
            .and_then(|l| l.master);
        for index in over.chain(master).collect::<Vec<_>>() {
            if !on.contains(&index) {
                on.push(index);
            }
        }
        next += 1;
    }
    on.contains(&out)
}

/// The lowest and the highest index of a range that holds hosts.
fn ends(range: fps_hosts::HostRange) -> Option<(u32, u32)> {
    let mut indexes = range.indexes();
    let first = indexes.next()?;
    Some((first, indexes.last().unwrap_or(first)))
}

fn prefix(slice: &HostPoolSlice) -> &str {
    if slice.ipv4_prefix.is_empty() {
        &slice.ipv6_prefix
    } else {
        &slice.ipv4_prefix
    }
}

fn named(slice: &HostPoolSlice) -> String {
    format!("host pool {} ({})", slice.name, prefix(slice))
}

/// The interface of the port of the pool, when the plan names one.
fn port_of<'p>(plan: &'p Plan, slice: &HostPoolSlice) -> Option<&'p str> {
    plan.ports
        .iter()
        .find(|p| p.name == slice.port)
        .map(|p| p.interface_name.as_str())
        .filter(|i| !i.is_empty())
}

/// The host that the agent runs on, asked over rtnetlink.
struct Kernel;

const AF_NETLINK: i32 = 16;
const AF_INET: u8 = 2;
const AF_INET6: u8 = 10;
const NETLINK_ROUTE: i32 = 0;
const NLMSG_ERROR: u16 = 2;
const NLMSG_DONE: u16 = 3;
const RTM_NEWLINK: u16 = 16;
const RTM_GETLINK: u16 = 18;
const RTM_NEWROUTE: u16 = 24;
const RTM_GETROUTE: u16 = 26;
const NLM_F_REQUEST: u16 = 1;
const NLM_F_DUMP: u16 = 0x300;
const RTA_DST: u16 = 1;
const RTA_SRC: u16 = 2;
const RTA_OIF: u16 = 4;
const RTN_UNICAST: u8 = 1;
const RTN_LOCAL: u8 = 2;
const IFLA_IFNAME: u16 = 3;
const IFLA_LINK: u16 = 5;
const IFLA_MASTER: u16 = 10;
const IFLA_LINKINFO: u16 = 18;
const IFLA_INFO_KIND: u16 = 1;
const ENETUNREACH: i32 = 101;
const EHOSTUNREACH: i32 = 113;
const EACCES: i32 = 13;
const EINVAL: i32 = 22;

impl Host for Kernel {
    fn route(&self, dst: IpAddr, src: Option<IpAddr>) -> io::Result<Route> {
        let octets = |a: IpAddr| match a {
            IpAddr::V4(a) => a.octets().to_vec(),
            IpAddr::V6(a) => a.octets().to_vec(),
        };
        let bits = if dst.is_ipv4() { 32 } else { 128 };
        let src = src.filter(|s| s.is_ipv4() == dst.is_ipv4());
        let mut body = vec![0_u8; 12];
        body[0] = if dst.is_ipv4() { AF_INET } else { AF_INET6 };
        body[1] = bits;
        body[2] = if src.is_some() { bits } else { 0 };
        attribute(&mut body, RTA_DST, &octets(dst));
        if let Some(s) = src {
            attribute(&mut body, RTA_SRC, &octets(s));
        }
        let socket = netlink()?;
        socket.send(&message(RTM_GETROUTE, NLM_F_REQUEST, &body))?;
        let mut buffer = vec![0_u8; 8192];
        let n = (&socket).read(&mut buffer)?;
        read_route(&buffer[..n])
    }

    fn binds(&self, address: IpAddr) -> bool {
        match std::net::UdpSocket::bind(SocketAddr::new(address, 0)) {
            Ok(_) => true,
            // Only a missing address counts. Another error shows at the start.
            Err(e) => e.kind() != io::ErrorKind::AddrNotAvailable,
        }
    }

    fn links(&self) -> io::Result<Vec<Link>> {
        let socket = netlink()?;
        socket.send(&message(RTM_GETLINK, NLM_F_REQUEST | NLM_F_DUMP, &[0; 16]))?;
        let mut links = Vec::new();
        let mut buffer = vec![0_u8; 64 * 1024];
        loop {
            let n = (&socket).read(&mut buffer)?;
            if n == 0 {
                return Ok(links);
            }
            for (kind, body) in messages(&buffer[..n]) {
                match kind {
                    RTM_NEWLINK => links.extend(read_link(body)),
                    NLMSG_DONE => return Ok(links),
                    NLMSG_ERROR => return Err(io::Error::other("the link dump failed")),
                    _ => {}
                }
            }
        }
    }
}

/// A netlink route socket. It is not connected, so it sends to the kernel.
fn netlink() -> io::Result<Socket> {
    let socket = Socket::new(
        Domain::from(AF_NETLINK),
        Type::RAW,
        Some(Protocol::from(NETLINK_ROUTE)),
    )?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    Ok(socket)
}

/// One netlink request in the byte order of the host.
fn message(kind: u16, flags: u16, body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(16 + body.len()).unwrap_or(u32::MAX);
    let mut out = Vec::new();
    out.extend_from_slice(&length.to_ne_bytes());
    out.extend_from_slice(&kind.to_ne_bytes());
    out.extend_from_slice(&flags.to_ne_bytes());
    out.extend_from_slice(&[0; 8]);
    out.extend_from_slice(body);
    out
}

/// Appends an attribute, padded to four bytes.
fn attribute(body: &mut Vec<u8>, kind: u16, data: &[u8]) {
    let length = u16::try_from(4 + data.len()).unwrap_or(u16::MAX);
    body.extend_from_slice(&length.to_ne_bytes());
    body.extend_from_slice(&kind.to_ne_bytes());
    body.extend_from_slice(data);
    body.resize(body.len().next_multiple_of(4), 0);
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_ne_bytes)
}

fn half(bytes: &[u8], at: usize) -> Option<u16> {
    bytes
        .get(at..at + 2)
        .and_then(|b| b.try_into().ok())
        .map(u16::from_ne_bytes)
}

/// The type and the body of each message of one answer.
fn messages(mut bytes: &[u8]) -> Vec<(u16, &[u8])> {
    let mut out = Vec::new();
    while let (Some(length), Some(kind)) = (word(bytes, 0), half(bytes, 4)) {
        let length = length as usize;
        let Some(body) = bytes.get(16..length) else {
            break;
        };
        out.push((kind, body));
        bytes = bytes.get(length.next_multiple_of(4)..).unwrap_or(&[]);
    }
    out
}

/// The type and the data of each attribute.
fn attributes(mut bytes: &[u8]) -> Vec<(u16, &[u8])> {
    let mut out = Vec::new();
    while let (Some(length), Some(kind)) = (half(bytes, 0), half(bytes, 2)) {
        let length = usize::from(length);
        let Some(data) = bytes.get(4..length) else {
            break;
        };
        // The two high bits are flags of nested attributes.
        out.push((kind & 0x3fff, data));
        bytes = bytes.get(length.next_multiple_of(4)..).unwrap_or(&[]);
    }
    out
}

fn read_route(answer: &[u8]) -> io::Result<Route> {
    for (kind, body) in messages(answer) {
        match kind {
            NLMSG_ERROR => {
                let code = word(body, 0).map_or(0, |w| -(w as i32));
                return match code {
                    // No route, or one of the kinds unreachable, prohibit,
                    // and blackhole.
                    ENETUNREACH | EHOSTUNREACH | EACCES | EINVAL => Ok(Route::Missing),
                    _ => Err(io::Error::from_raw_os_error(code)),
                };
            }
            RTM_NEWROUTE => {
                let route_type = body.get(7).copied().unwrap_or(0);
                let out = attributes(body.get(12..).unwrap_or(&[]))
                    .into_iter()
                    .find(|(k, _)| *k == RTA_OIF)
                    .and_then(|(_, d)| word(d, 0));
                return Ok(match (route_type, out) {
                    (RTN_LOCAL, _) => Route::Local,
                    (RTN_UNICAST, Some(i)) => Route::Through(i),
                    _ => Route::Missing,
                });
            }
            _ => {}
        }
    }
    Err(io::Error::other("the kernel gave no route answer"))
}

fn read_link(body: &[u8]) -> Option<Link> {
    let index = word(body, 4)?;
    let mut link = Link {
        index,
        name: String::new(),
        under: None,
        master: None,
    };
    let mut lower = None;
    let mut stacked = false;
    for (kind, data) in attributes(body.get(16..).unwrap_or(&[])) {
        match kind {
            IFLA_IFNAME => {
                let name = data.split(|b| *b == 0).next().unwrap_or(&[]);
                link.name = String::from_utf8_lossy(name).into_owned();
            }
            IFLA_LINK => lower = word(data, 0),
            IFLA_MASTER => link.master = word(data, 0),
            IFLA_LINKINFO => {
                stacked = attributes(data).iter().any(|(k, d)| {
                    *k == IFLA_INFO_KIND
                        && matches!(
                            d.split(|b| *b == 0).next(),
                            Some(b"vlan" | b"macvlan" | b"ipvlan")
                        )
                });
            }
            _ => {}
        }
    }
    // A veth interface names its peer in `IFLA_LINK`, which carries nothing.
    link.under = lower.filter(|_| stacked);
    Some(link)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    use serde_json::Value;

    use super::*;

    const CLIENT: &str = include_str!("../../../contracts/examples/plans/split_client.json");
    const SERVER: &str = include_str!("../../../contracts/examples/plans/split_server.json");

    const LO: u32 = 1;
    const MGMT: u32 = 2;
    const PORT: u32 = 3;
    const VLAN_ON_PORT: u32 = 4;
    const BOND: u32 = 5;
    const SERVER_PORT: u32 = 6;

    /// A host with the local prefixes `local` and the routes `routes`, both
    /// matched by the start of the address text.
    #[derive(Default)]
    struct Fake {
        local: Vec<&'static str>,
        routes: HashMap<&'static str, u32>,
        nonlocal_bind: bool,
        ipv6_needs_sysctl: bool,
        lookups: Cell<u32>,
        /// The destination and the source of each route lookup with a source.
        asked: RefCell<Vec<(IpAddr, IpAddr)>>,
    }

    impl Host for Fake {
        fn route(&self, dst: IpAddr, src: Option<IpAddr>) -> io::Result<Route> {
            self.lookups.set(self.lookups.get() + 1);
            self.asked.borrow_mut().extend(src.map(|s| (dst, s)));
            let text = dst.to_string();
            if dst.is_loopback() || self.local.iter().any(|p| text.starts_with(p)) {
                return Ok(Route::Local);
            }
            Ok(self
                .routes
                .iter()
                .find(|(p, _)| text.starts_with(*p))
                .map_or(Route::Missing, |(_, i)| Route::Through(*i)))
        }

        fn binds(&self, address: IpAddr) -> bool {
            if address.is_ipv6() && self.ipv6_needs_sysctl {
                return false;
            }
            self.nonlocal_bind || matches!(self.route(address, None), Ok(Route::Local))
        }

        fn links(&self) -> io::Result<Vec<Link>> {
            let link = |index, name: &str| Link {
                index,
                name: name.to_owned(),
                under: None,
                master: None,
            };
            let mut links = vec![
                link(LO, "lo"),
                link(MGMT, "eth0"),
                link(PORT, "veth-c0"),
                link(VLAN_ON_PORT, "veth-c0.100"),
                link(BOND, "bond0"),
            ];
            links[3].under = Some(PORT);
            links.push(link(SERVER_PORT, "veth-s0"));
            Ok(links)
        }
    }

    fn plan(text: &str) -> Plan {
        Plan::parse(text).expect("the plan parses")
    }

    fn client_with(change: impl FnOnce(&mut Value)) -> Plan {
        let mut v: Value = serde_json::from_str(CLIENT).expect("JSON");
        change(&mut v);
        plan(&v.to_string())
    }

    fn healthy() -> Fake {
        Fake {
            local: vec!["198.18.1."],
            routes: HashMap::from([("198.19.1.", PORT)]),
            ..Fake::default()
        }
    }

    fn server_with(change: impl FnOnce(&mut Value)) -> Plan {
        let mut v: Value = serde_json::from_str(SERVER).expect("JSON");
        change(&mut v);
        plan(&v.to_string())
    }

    /// The machine of the servers, whose route to the clients leaves through
    /// `out`.
    fn serving(out: u32) -> Fake {
        Fake {
            local: vec!["198.19.1."],
            routes: HashMap::from([("198.18.1.", out)]),
            ..Fake::default()
        }
    }

    fn text(host: &Fake, plan: &Plan) -> String {
        check_on(host, plan, Sides::Both)
            .expect_err("the check fails")
            .to_string()
    }

    #[test]
    fn a_host_with_its_addresses_and_the_route_passes() {
        check_on(&healthy(), &plan(CLIENT), Sides::Both).expect("passes");
    }

    #[test]
    fn a_missing_local_route_names_the_prefix_the_interface_and_the_command() {
        let host = Fake {
            local: Vec::new(),
            ..healthy()
        };
        assert_eq!(
            text(&host, &plan(CLIENT)),
            "host pool clients (198.18.1.0/24) of port client0 on veth-c0 is not on this host\n\
             run: sudo ip route add local 198.18.1.0/24 dev lo"
        );
    }

    #[test]
    fn nonlocal_bind_does_not_hide_a_missing_local_route() {
        let host = Fake {
            local: Vec::new(),
            nonlocal_bind: true,
            ..healthy()
        };
        assert!(text(&host, &plan(CLIENT)).contains("ip route add local 198.18.1.0/24 dev lo"));
    }

    #[test]
    fn a_server_agent_checks_the_addresses_it_listens_on() {
        assert_eq!(
            text(&Fake::default(), &plan(SERVER)),
            "host pool servers (198.19.1.0/24) of port server0 on veth-s0 is not on this host\n\
             run: sudo ip route add local 198.19.1.0/24 dev lo"
        );
    }

    #[test]
    fn a_missing_route_to_a_remote_pool_gives_the_command() {
        let host = Fake {
            routes: HashMap::new(),
            ..healthy()
        };
        assert_eq!(
            text(&host, &plan(CLIENT)),
            "no route to host pool servers (198.19.1.0/24) on another agent, which port client0 on veth-c0 has to reach\n\
             run: sudo ip route add 198.19.1.0/24 via <address of the device under test> dev veth-c0"
        );
    }

    #[test]
    fn a_route_through_another_interface_names_both() {
        let host = Fake {
            routes: HashMap::from([("198.19.1.", MGMT)]),
            ..healthy()
        };
        assert_eq!(
            text(&host, &plan(CLIENT)),
            "the route to host pool servers (198.19.1.0/24) goes through eth0 and not through veth-c0 of port client0, so the test would pass by the device under test\n\
             run: sudo ip route replace 198.19.1.0/24 via <address of the device under test> dev veth-c0"
        );
    }

    #[test]
    fn a_remote_pool_that_this_host_holds_is_refused() {
        let host = Fake {
            local: vec!["198.18.1.", "198.19.1."],
            ..healthy()
        };
        assert_eq!(
            text(&host, &plan(CLIENT)),
            "host pool servers (198.19.1.0/24) runs on another agent, but its addresses are local on this host, so the test would not leave this machine\n\
             run: sudo ip route del local 198.19.1.0/24 dev lo"
        );
    }

    #[test]
    fn answers_through_another_interface_are_refused_with_the_command() {
        for sides in [Sides::Both, Sides::Server] {
            let text = check_on(&serving(MGMT), &plan(SERVER), sides)
                .expect_err("the answers pass by the device")
                .to_string();
            assert_eq!(
                text,
                "the route to host pool clients (198.18.1.0/24) goes through eth0 and not through veth-s0 of port server0, so the answers would pass by the device under test\n\
                 run: sudo ip route replace 198.18.1.0/24 via <address of the device under test> dev veth-s0\n\
                 If the device under test translates the addresses of the clients, the route to 198.18.1.0/24 is not used, and adding it does no harm."
            );
        }
    }

    #[test]
    fn a_missing_route_to_the_clients_passes() {
        // It cannot give a false pass, and with address translation on the
        // device it is right.
        let host = Fake {
            routes: HashMap::new(),
            ..serving(MGMT)
        };
        check_on(&host, &plan(SERVER), Sides::Both).expect("passes");
    }

    #[test]
    fn answers_through_the_port_or_a_vlan_on_it_pass() {
        check_on(&serving(SERVER_PORT), &plan(SERVER), Sides::Both).expect("on the link");
        let vlan = server_with(|p| p["ports"][0]["interfaceName"] = "veth-c0".into());
        check_on(&serving(VLAN_ON_PORT), &vlan, Sides::Both).expect("a VLAN on the port");
    }

    #[test]
    fn client_addresses_on_the_machine_of_the_servers_are_refused() {
        let host = Fake {
            local: vec!["198.18.1.", "198.19.1."],
            ..Fake::default()
        };
        assert_eq!(
            text(&host, &plan(SERVER)),
            "host pool clients (198.18.1.0/24) runs on another agent, but its addresses are local on this host, so the answers would not reach the device under test\n\
             run: sudo ip route del local 198.18.1.0/24 dev lo"
        );
    }

    #[test]
    fn the_way_back_is_asked_from_the_servers_of_the_named_port_only() {
        let two = server_with(|p| {
            let port = serde_json::json!({ "name": "server1", "interfaceName": "eth9" });
            p["ports"].as_array_mut().expect("ports").push(port);
            let mut other = p["hostPools"][0].clone();
            other["name"] = "others".into();
            other["port"] = "server1".into();
            other["ipv4Prefix"] = "198.19.2.0/24".into();
            p["hostPools"].as_array_mut().expect("pools").push(other);
            let mut entry = p["mix"][0].clone();
            entry["id"] = "other".into();
            entry["serverPool"] = "others".into();
            p["mix"].as_array_mut().expect("mix").push(entry);
            for w in p["workers"].as_array_mut().expect("workers") {
                let mut range = w["hosts"][0].clone();
                range["pool"] = "others".into();
                w["hosts"].as_array_mut().expect("hosts").push(range);
            }
        });
        let host = Fake {
            local: vec!["198.19."],
            ..serving(SERVER_PORT)
        };
        check_on(&host, &two, Sides::Both).expect("passes");
        let asked = host.asked.borrow();
        assert!(!asked.is_empty());
        assert!(asked
            .iter()
            .all(|(_, from)| from.to_string().starts_with("198.19.1.")));
    }

    #[test]
    fn all_faults_come_in_one_answer_of_two_lines() {
        let text = text(&Fake::default(), &plan(CLIENT));
        assert_eq!(text.lines().count(), 2, "{text}");
        assert!(text.contains(
            "run: sudo ip route add local 198.18.1.0/24 dev lo && sudo ip route add 198.19.1.0/24 via"
        ));
    }

    #[test]
    fn a_vlan_on_the_port_and_a_bond_over_it_count_as_the_port() {
        let host = Fake {
            routes: HashMap::from([("198.19.1.", VLAN_ON_PORT)]),
            ..healthy()
        };
        check_on(&host, &plan(CLIENT), Sides::Both).expect("a VLAN on the port");
        let links = [
            Link {
                index: PORT,
                name: "eth1".into(),
                under: None,
                master: Some(BOND),
            },
            Link {
                index: BOND,
                name: "bond0".into(),
                under: None,
                master: None,
            },
            Link {
                index: VLAN_ON_PORT,
                name: "bond0.7".into(),
                under: Some(BOND),
                master: None,
            },
        ];
        assert!(on_port(&links, PORT, BOND));
        assert!(on_port(&links, PORT, VLAN_ON_PORT));
        assert!(
            !on_port(&links, VLAN_ON_PORT, PORT),
            "untagged traffic is not the VLAN"
        );
        assert!(!on_port(&links, PORT, MGMT));
    }

    #[test]
    fn a_port_that_this_host_does_not_have_is_named() {
        let other = client_with(|p| p["ports"][0]["interfaceName"] = "ens9".into());
        assert_eq!(
            text(&healthy(), &other),
            "this host has no interface ens9, which port client0 of the plan names"
        );
    }

    #[test]
    fn a_loopback_pool_of_another_agent_needs_no_route() {
        let loopback = client_with(|p| p["hostPools"][1]["ipv4Prefix"] = "127.96.0.0/24".into());
        check_on(&healthy(), &loopback, Sides::Both).expect("agents on one host over loopback");
    }

    #[test]
    fn a_pool_with_both_sides_here_needs_no_route_and_a_side_limits_the_check() {
        let both = client_with(|p| p["hostPools"][1]["count"] = 2.into());
        let host = Fake {
            local: vec!["198.18.1."],
            ..Fake::default()
        };
        // The plan has no worker range in the server pool, so nothing listens.
        check_on(&host, &both, Sides::Both).expect("only the client addresses");
        check_on(&Fake::default(), &plan(SERVER), Sides::Client).expect("no server side");
    }

    #[test]
    fn an_ipv6_pool_that_does_not_bind_gets_both_commands() {
        let v6 = client_with(|p| {
            for (i, prefix) in [(0, "2001:db8:18::/64"), (1, "2001:db8:19::/64")] {
                p["hostPools"][i]["ipv4Prefix"] = "".into();
                p["hostPools"][i]["ipv6Prefix"] = prefix.into();
            }
        });
        let host = Fake {
            routes: HashMap::from([("2001:db8:19:", PORT)]),
            ipv6_needs_sysctl: true,
            ..Fake::default()
        };
        assert!(text(&host, &v6).ends_with(
            "run: sudo ip route add local 2001:db8:18::/64 dev lo && sudo sysctl -w net.ipv6.ip_nonlocal_bind=1"
        ));
    }

    #[test]
    fn the_work_does_not_grow_with_the_number_of_addresses() {
        let large = client_with(|p| {
            p["hostPools"][0]["ipv4Prefix"] = "10.0.0.0/8".into();
            p["hostPools"][0]["poolCount"] = 8_000_000.into();
            p["hostPools"][0]["count"] = 8_000_000.into();
            p["hostPools"][1]["ipv4Prefix"] = "11.0.0.0/8".into();
            p["hostPools"][1]["poolCount"] = 8_000_000.into();
            p["workers"][0]["hosts"][0]["count"] = 4_000_000.into();
            p["workers"][1]["hosts"][0]["offset"] = 4_000_000.into();
            p["workers"][1]["hosts"][0]["count"] = 4_000_000.into();
        });
        let host = Fake {
            local: vec!["10."],
            routes: HashMap::from([("11.", PORT)]),
            ..Fake::default()
        };
        check_on(&host, &large, Sides::Both).expect("passes");
        assert!(host.lookups.get() <= 8, "{} lookups", host.lookups.get());
    }
}
