// SPDX-License-Identifier: GPL-3.0-only
//! The port filter of a capture (AGT-12).
//!
//! `StartCaptureCommand.port` is empty to capture every session of the plan.
//! Otherwise it names what the capture keeps, in one of two forms.
//!
//! 1. The name of a port of the plan (`network.ports[].name` of the test
//!    configuration), which is what the REST contract of `startCapture`
//!    requires. The capture keeps the sessions that run between hosts of the
//!    pools that sit on that port: a session matches when its client or its
//!    server address lies in the prefix of such a pool.
//! 2. A server port of TCP and UDP: one port (`53`), a comma separated list
//!    (`80,443`), a range (`8000-8999`), or a list of both (`53,8000-8999`).
//!    The capture keeps the sessions whose server port is in the set, for TCP
//!    and for UDP alike.
//!
//! A name wins over a number, so a plan port that is called `53` is a name.
//! A text that is neither is [`InvalidPort`], which the session reports as
//! `ERROR_CODE_INVALID_ARGUMENT`.
//!
//! # Where the filter acts
//!
//! The taps of the TCP sessions live in `fps-runtime`, which hands every
//! session of a worker to the capture of the shared cell. The agent gives the
//! capture this filter, which the capture asks once when a session begins, with
//! the client and server end of the session. A session that does not match is
//! never recorded, so it takes no memory and does not count towards the limits
//! of the capture, see `docs/wiki/Agent.md`.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex, PoisonError};

use fps_hosts::{Ipv4Prefix, Ipv6Prefix};
use fps_tcp_own::LeaseBoard;

use crate::plan::Plan;

/// The most items that a list of server ports may have.
const MAX_ITEMS: usize = 64;

/// A text that names neither a port of the plan nor a set of server ports.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct InvalidPort(String);

/// An address prefix of a host pool.
#[derive(Debug, Clone, Copy)]
enum Net {
    V4(Ipv4Prefix),
    V6(Ipv6Prefix),
}

impl Net {
    fn contains(&self, ip: IpAddr) -> bool {
        match (self, ip) {
            (Net::V4(n), IpAddr::V4(a)) => n.contains(a),
            (Net::V6(n), IpAddr::V6(a)) => n.contains(a),
            _ => false,
        }
    }
}

/// The live lease boards of the pools that lease, which the agent hands to the
/// capture filter after the backend started (AGT-23). Clones share the boards.
///
/// The boards are the ones that the DHCP clients of the datapath publish to,
/// so a filter that reads them sees the address that a host holds now. Until
/// [`LeaseCell::set`] runs the cell holds none, and a filter that reads it
/// keeps no session.
#[derive(Clone, Default)]
pub struct LeaseCell(Arc<Mutex<Vec<PoolBoard>>>);

/// A lease board with the name of its pool.
type PoolBoard = (String, Arc<dyn LeaseIndex>);

impl fmt::Debug for LeaseCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LeaseCell")
    }
}

/// The host that holds an address now, as a lease board answers it.
pub trait LeaseIndex: Send + Sync {
    /// The pool index of the host that holds `addr`.
    fn index_of(&self, addr: Ipv4Addr) -> Option<u32>;
}

impl LeaseIndex for LeaseBoard {
    fn index_of(&self, addr: Ipv4Addr) -> Option<u32> {
        LeaseBoard::index_of(self, addr)
    }
}

impl LeaseCell {
    /// Hands the live boards, each with the name of its pool, to every reader.
    pub fn set(&self, boards: Vec<PoolBoard>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = boards;
    }

    /// Whether a host of one of `pools` holds `ip` now.
    fn is_leased(&self, pools: &[String], ip: IpAddr) -> bool {
        let IpAddr::V4(a) = ip else {
            return false;
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|(pool, board)| pools.contains(pool) && board.index_of(a).is_some())
    }
}

/// The address prefixes of the host pools that sit on one port of the plan.
#[derive(Debug, Clone)]
pub struct PortNets {
    port: String,
    nets: Vec<Net>,
    /// The pools on the port that lease their addresses through DHCP
    /// (CON-34), so the prefixes do not name every host of the port.
    leased: Vec<String>,
    /// Where the live boards of those pools arrive.
    cell: LeaseCell,
}

impl PortNets {
    /// Whether a pool on the port leases its addresses.
    pub fn is_leased(&self) -> bool {
        !self.leased.is_empty()
    }

    /// The cell that the live lease boards go to.
    pub fn lease_cell(&self) -> &LeaseCell {
        &self.cell
    }
}

/// Returns the prefixes of the host pools of `plan`, by the port that they sit
/// on. A prefix that does not parse is left out, because the run path refused
/// such a plan before. A pool with `dhcp4` has no prefix, so it adds no net and
/// marks its port as leased. All entries share one [`LeaseCell`].
pub fn port_nets(plan: &Plan) -> Vec<PortNets> {
    let mut out: Vec<PortNets> = Vec::new();
    let cell = LeaseCell::default();
    for pool in &plan.host_pools {
        let mut nets = Vec::new();
        let leased: Vec<String> = pool
            .dhcp4
            .is_some()
            .then(|| pool.name.clone())
            .into_iter()
            .collect();
        if let Ok(p) = pool.ipv4_prefix.parse::<Ipv4Prefix>() {
            nets.push(Net::V4(p));
        }
        if let Ok(p) = pool.ipv6_prefix.parse::<Ipv6Prefix>() {
            nets.push(Net::V6(p));
        }
        match out.iter_mut().find(|n| n.port == pool.port) {
            Some(n) => {
                n.nets.extend(nets);
                n.leased.extend(leased);
            }
            None => out.push(PortNets {
                port: pool.port.clone(),
                nets,
                leased,
                cell: cell.clone(),
            }),
        }
    }
    out
}

/// What a capture keeps.
#[derive(Debug, Clone, Default)]
pub struct PortFilter {
    kind: Kind,
}

#[derive(Debug, Clone, Default)]
enum Kind {
    /// Every session.
    #[default]
    All,
    /// The sessions whose server port lies in one of the ranges.
    ServerPorts(Vec<RangeInclusive<u16>>),
    /// The sessions with a client or server host in the prefixes, or with a
    /// host that holds an address of a pool that leases.
    Hosts {
        nets: Vec<Net>,
        leased: Option<(LeaseCell, Vec<String>)>,
    },
}

impl PortFilter {
    /// Returns the filter that keeps every session.
    pub fn all() -> Self {
        Self::default()
    }

    /// Parses the `port` of a `StartCaptureCommand`. `plan_ports` are the port
    /// names of the plan and `pools` the pools on them.
    ///
    /// # Errors
    ///
    /// [`InvalidPort`] when `spec` is neither empty, nor the name of a port of
    /// the plan, nor a valid set of server ports.
    pub fn parse(
        spec: &str,
        plan_ports: &[String],
        pools: &[PortNets],
    ) -> Result<Self, InvalidPort> {
        if spec.is_empty() {
            return Ok(Self::all());
        }
        if plan_ports.iter().any(|p| p == spec) {
            // The leased addresses of a DHCP pool lie in no prefix of the plan,
            // so the filter reads the live lease boards for them (AGT-23).
            let nets = pools
                .iter()
                .filter(|p| p.port == spec)
                .flat_map(|p| p.nets.iter().copied())
                .collect();
            let leased: Vec<String> = pools
                .iter()
                .filter(|p| p.port == spec)
                .flat_map(|p| p.leased.iter().cloned())
                .collect();
            let cell = pools
                .iter()
                .find(|p| p.port == spec)
                .map(|p| p.cell.clone());
            return Ok(Self {
                kind: Kind::Hosts {
                    nets,
                    leased: cell.filter(|_| !leased.is_empty()).map(|c| (c, leased)),
                },
            });
        }
        match parse_ports(spec) {
            Ok(ranges) => Ok(Self {
                kind: Kind::ServerPorts(ranges),
            }),
            Err(why) => Err(InvalidPort(format!(
                "port {spec:?} is not a port of the plan ({}) and not a server port, a list such as 80,443, or a range such as 8000-8999: {why}",
                if plan_ports.is_empty() {
                    "the plan has none".to_owned()
                } else {
                    plan_ports.join(", ")
                }
            ))),
        }
    }

    /// Returns true when the filter keeps every session.
    pub fn is_all(&self) -> bool {
        matches!(self.kind, Kind::All)
    }

    pub(crate) fn matches(&self, client: IpAddr, server: IpAddr, server_port: u16) -> bool {
        match &self.kind {
            Kind::All => true,
            Kind::ServerPorts(ranges) => ranges.iter().any(|r| r.contains(&server_port)),
            Kind::Hosts { nets, leased } => {
                nets.iter()
                    .any(|n| n.contains(client) || n.contains(server))
                    || leased.as_ref().is_some_and(|(cell, pools)| {
                        cell.is_leased(pools, client) || cell.is_leased(pools, server)
                    })
            }
        }
    }
}

fn parse_ports(spec: &str) -> Result<Vec<RangeInclusive<u16>>, String> {
    let port = |s: &str| -> Result<u16, String> {
        let s = s.trim();
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("{s:?} is not a port number"));
        }
        match s.parse::<u16>() {
            Ok(0) | Err(_) => Err(format!("{s:?} is not a port from 1 to 65535")),
            Ok(p) => Ok(p),
        }
    };
    let items: Vec<&str> = spec.split(',').collect();
    if items.len() > MAX_ITEMS {
        return Err(format!("more than {MAX_ITEMS} items"));
    }
    items
        .into_iter()
        .map(|item| match item.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (port(a)?, port(b)?);
                if a > b {
                    return Err(format!("the range {item:?} ends before it starts"));
                }
                Ok(a..=b)
            }
            None => port(item).map(|p| p..=p),
        })
        .collect()
}

impl fmt::Display for PortFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            Kind::All => f.write_str("every session"),
            Kind::ServerPorts(r) => {
                let items: Vec<String> = r
                    .iter()
                    .map(|r| {
                        if r.start() == r.end() {
                            r.start().to_string()
                        } else {
                            format!("{}-{}", r.start(), r.end())
                        }
                    })
                    .collect();
                write!(f, "server ports {}", items.join(","))
            }
            Kind::Hosts { nets, leased } => match leased {
                Some(_) => write!(
                    f,
                    "the hosts of {} pool prefixes and the leased hosts",
                    nets.len()
                ),
                None => write!(f, "the hosts of {} pool prefixes", nets.len()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nets(port: &str, prefixes: &[&str]) -> PortNets {
        PortNets {
            port: port.into(),
            nets: prefixes
                .iter()
                .map(|p| Net::V4(p.parse().expect("prefix")))
                .collect(),
            leased: Vec::new(),
            cell: LeaseCell::default(),
        }
    }

    fn plan_ports() -> Vec<String> {
        vec!["client0".into(), "server0".into(), "53".into()]
    }

    fn pools() -> Vec<PortNets> {
        vec![
            nets("client0", &["10.1.0.0/24"]),
            nets("server0", &["10.2.0.0/24"]),
        ]
    }

    fn parse(spec: &str) -> Result<PortFilter, InvalidPort> {
        PortFilter::parse(spec, &plan_ports(), &pools())
    }

    /// Whether the filter keeps the session from `client` to `server`.
    fn keeps(f: &PortFilter, client: ([u8; 4], u16), server: ([u8; 4], u16)) -> bool {
        f.matches(client.0.into(), server.0.into(), server.1)
    }

    #[test]
    fn a_dhcp_pool_adds_no_prefix_and_marks_its_port_as_leased() {
        use crate::plan::{Dhcp4, HostPoolSlice};
        let plan = Plan {
            host_pools: vec![
                HostPoolSlice {
                    name: "clients".into(),
                    port: "client0".into(),
                    dhcp4: Some(Dhcp4 {}),
                    ..HostPoolSlice::default()
                },
                HostPoolSlice {
                    name: "servers".into(),
                    port: "server0".into(),
                    ipv4_prefix: "10.2.0.0/24".into(),
                    ..HostPoolSlice::default()
                },
            ],
            ..Plan::default()
        };
        let pools = port_nets(&plan);
        assert_eq!(pools.len(), 2);
        assert!(pools[0].nets.is_empty() && pools[0].is_leased());
        assert_eq!(pools[1].nets.len(), 1);
        assert!(!pools[1].is_leased());
        let ports = plan_ports();
        let client = PortFilter::parse("client0", &ports, &pools).unwrap();
        assert!(!client.is_all(), "a leased port filters by the live boards");
        // Before the boards are set the filter keeps no session.
        assert!(!client.matches([10, 201, 0, 100].into(), [10, 2, 0, 1].into(), 80));
        let server = PortFilter::parse("server0", &ports, &pools).unwrap();
        assert!(!server.is_all());
    }

    /// A board that holds one address, which the test can change.
    struct Held(Mutex<Option<Ipv4Addr>>);

    impl LeaseIndex for Held {
        fn index_of(&self, addr: Ipv4Addr) -> Option<u32> {
            (*self.0.lock().unwrap() == Some(addr)).then_some(0)
        }
    }

    #[test]
    fn a_leased_port_keeps_a_session_only_when_an_address_of_it_is_leased_now() {
        let mut pools = vec![nets("client0", &[])];
        pools[0].leased = vec!["clients".into()];
        let held = Arc::new(Held(Mutex::new(Some(Ipv4Addr::new(10, 201, 0, 100)))));
        let filter = PortFilter::parse("client0", &plan_ports(), &pools).unwrap();
        let leased = |c: [u8; 4]| filter.matches(c.into(), [10, 2, 0, 1].into(), 80);
        assert!(!leased([10, 201, 0, 100]), "no boards are set yet");
        pools[0].lease_cell().set(vec![(
            "clients".into(),
            held.clone() as Arc<dyn LeaseIndex>,
        )]);
        assert!(leased([10, 201, 0, 100]), "a leased address is kept");
        assert!(
            !leased([10, 201, 0, 7]),
            "an address nobody holds is dropped"
        );
        // The lease moves, and the same filter follows it.
        *held.0.lock().unwrap() = Some(Ipv4Addr::new(10, 201, 0, 7));
        assert!(leased([10, 201, 0, 7]) && !leased([10, 201, 0, 100]));
    }

    #[test]
    fn a_capture_of_a_leased_port_drops_a_session_whose_addresses_are_not_leased() {
        let mut pools = vec![nets("client0", &[])];
        pools[0].leased = vec!["clients".into()];
        pools[0].lease_cell().set(vec![(
            "clients".into(),
            Arc::new(Held(Mutex::new(Some(Ipv4Addr::new(10, 201, 0, 100))))) as Arc<dyn LeaseIndex>,
        )]);
        let f = PortFilter::parse("client0", &plan_ports(), &pools).unwrap();
        let server = ([48, 0, 0, 1], 80);
        assert!(keeps(&f, ([10, 201, 0, 100], 40000), server));
        assert!(!keeps(&f, ([10, 201, 0, 77], 40001), server));
    }

    #[test]
    fn an_empty_port_keeps_everything() {
        let f = parse("").unwrap();
        assert!(f.is_all());
        assert!(keeps(&f, ([1, 1, 1, 1], 1), ([2, 2, 2, 2], 2)));
    }

    #[test]
    fn a_name_beats_a_number_and_a_number_is_a_server_port() {
        assert!(
            matches!(parse("server0").unwrap().kind, Kind::Hosts { nets, .. } if nets.len() == 1)
        );
        assert!(matches!(parse("53").unwrap().kind, Kind::Hosts { .. }));
        let Kind::ServerPorts(r) = parse("80").unwrap().kind else {
            panic!("80 is a server port");
        };
        assert_eq!(
            r.iter().map(|r| (*r.start(), *r.end())).collect::<Vec<_>>(),
            [(80, 80)]
        );
        let Kind::ServerPorts(r) = parse("53, 8000-8999,443").unwrap().kind else {
            panic!("a list");
        };
        assert_eq!(
            r.iter().map(|r| (*r.start(), *r.end())).collect::<Vec<_>>(),
            [(53, 53), (8000, 8999), (443, 443)]
        );
        assert!(parse("65535").is_ok());
    }

    #[test]
    fn what_is_no_port_is_refused() {
        for bad in [
            "nope",
            "0",
            "65536",
            "-1",
            "80-",
            "-80",
            "90-80",
            "80,,81",
            "80,",
            ",80",
            "8 0",
            "0x50",
            "+80",
            "tcp/80",
            "80-90-100",
            "１２",
        ] {
            let e = parse(bad).expect_err(bad);
            assert!(e.to_string().contains("client0, server0"), "{bad}: {e}");
        }
        let many = vec!["1"; MAX_ITEMS + 1].join(",");
        assert!(parse(&many).is_err());
        assert!(PortFilter::parse("nope", &[], &[])
            .unwrap_err()
            .to_string()
            .contains("the plan has none"));
    }

    #[test]
    fn a_server_port_filter_judges_a_session_by_its_server_end() {
        let f = parse("80,9000-9100").unwrap();
        let (c, s) = ([10, 1, 0, 1], [10, 2, 0, 1]);
        assert!(keeps(&f, (c, 40000), (s, 80)));
        assert!(!keeps(&f, (c, 40001), (s, 81)));
        // A client port of the filter does not count: only the server end does.
        assert!(!keeps(&f, (c, 80), (s, 8080)));
        assert!(keeps(&f, (c, 80), (s, 9050)));
    }

    #[test]
    fn a_port_name_keeps_the_sessions_of_its_pools() {
        let f = parse("server0").unwrap();
        // The server host sits in 10.2.0.0/24.
        assert!(keeps(&f, ([10, 9, 0, 1], 4000), ([10, 2, 0, 7], 80)));
        assert!(!keeps(&f, ([10, 9, 0, 1], 4001), ([10, 8, 0, 7], 80)));
        // So does the client host of the other port.
        let f = parse("client0").unwrap();
        assert!(keeps(&f, ([10, 1, 0, 5], 4000), ([10, 8, 0, 7], 53)));
        assert!(!keeps(&f, ([10, 7, 0, 5], 4000), ([10, 8, 0, 7], 53)));
    }
}
