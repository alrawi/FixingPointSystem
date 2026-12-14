// SPDX-License-Identifier: GPL-3.0-only
//! Backend selection on the hosts that the plan names: a virtio-net KVM guest
//! with and without zero copy support, and the hosts around it.

use fps_backend_afxdp::{
    select_backend, AfXdpFacts, BackendKind, KernelFacts, SelectError, Selection, SelectionInput,
    SelectionReason, Unavailable, XdpSupport, TRANSPORT_AVAILABLE,
};

/// A virtio-net guest on a recent kernel. virtio-net runs XDP in the driver
/// with copy mode sockets, and offers zero copy only when the guest kernel and
/// the driver support it. `transport` says whether TCP over AF_XDP exists.
fn virtio_guest(zero_copy: bool, transport: bool) -> SelectionInput {
    SelectionInput {
        forced: None,
        kernel: KernelFacts::default(),
        af_xdp: AfXdpFacts {
            kernel_support: true,
            transport_available: transport,
            driver: if zero_copy {
                XdpSupport::ZeroCopy
            } else {
                XdpSupport::Native
            },
        },
    }
}

#[test]
fn virtio_net_guest_without_zero_copy_selects_af_xdp_in_native_mode() {
    let got = select_backend(&virtio_guest(false, true)).unwrap();
    assert_eq!(
        got,
        Selection {
            backend: BackendKind::AfXdp,
            reason: SelectionReason::Fastest,
            xdp: Some(XdpSupport::Native),
        }
    );
}

#[test]
fn virtio_net_guest_with_zero_copy_selects_af_xdp_in_zero_copy_mode() {
    let got = select_backend(&virtio_guest(true, true)).unwrap();
    assert_eq!(
        got,
        Selection {
            backend: BackendKind::AfXdp,
            reason: SelectionReason::Fastest,
            xdp: Some(XdpSupport::ZeroCopy),
        }
    );
}

#[test]
fn virtio_net_guest_stays_on_the_kernel_while_no_transport_carries_tcp() {
    for zero_copy in [false, true] {
        let got = select_backend(&virtio_guest(zero_copy, false)).unwrap();
        assert_eq!(got.backend, BackendKind::Kernel);
        assert_eq!(
            got.reason,
            SelectionReason::Default(Unavailable::NoTransport)
        );
        assert_eq!(got.xdp, None);
    }
}

#[test]
fn the_default_input_selects_the_kernel_backend() {
    let got = select_backend(&SelectionInput::default()).unwrap();
    assert_eq!(got.backend, BackendKind::Kernel);
    assert_eq!(
        got.reason,
        SelectionReason::Default(Unavailable::NoKernelSupport)
    );
    // The default of the transport fact follows the constant, which TRN-31
    // set.
    assert_eq!(
        AfXdpFacts::default().transport_available,
        TRANSPORT_AVAILABLE
    );
}

#[test]
fn the_transport_constant_is_set_since_trn_31() {
    // TRN-31 turned AF_XDP on as the default of every host with native XDP,
    // after the QA-06 run of 2026-12-14 met the rule of the owner.
    assert!(
        AfXdpFacts::default().transport_available,
        "fps_backend_afxdp::TRANSPORT_AVAILABLE is false"
    );
}

#[test]
fn a_host_with_native_xdp_selects_af_xdp_with_the_default_transport_fact() {
    // Facts as the agent builds them: the transport fact comes from
    // `AfXdpFacts::default()`, so the constant decides. A virtio-net guest
    // without zero copy (native XDP, copy mode) and one with zero copy both
    // select AF_XDP without a forced backend.
    for (zero_copy, xdp) in [(false, XdpSupport::Native), (true, XdpSupport::ZeroCopy)] {
        let input = SelectionInput {
            forced: None,
            kernel: KernelFacts::default(),
            af_xdp: AfXdpFacts {
                kernel_support: true,
                driver: xdp,
                ..AfXdpFacts::default()
            },
        };
        assert_eq!(
            select_backend(&input).unwrap(),
            Selection {
                backend: BackendKind::AfXdp,
                reason: SelectionReason::Fastest,
                xdp: Some(xdp),
            },
            "zero copy {zero_copy}"
        );
    }
}

#[test]
fn a_forced_af_xdp_on_a_capable_host_is_honoured_with_the_default_transport_fact() {
    let mut input = virtio_guest(true, AfXdpFacts::default().transport_available);
    input.forced = Some(BackendKind::AfXdp);
    assert_eq!(
        select_backend(&input),
        Ok(Selection {
            backend: BackendKind::AfXdp,
            reason: SelectionReason::Forced,
            xdp: Some(XdpSupport::ZeroCopy),
        })
    );
    // The kernel backend can still be forced on the same host.
    input.forced = Some(BackendKind::Kernel);
    assert_eq!(
        select_backend(&input).unwrap().reason,
        SelectionReason::Forced
    );
}

#[test]
fn a_forced_af_xdp_without_a_transport_is_refused_with_the_cause() {
    // Main asserted this while the constant was false. The agent sets the
    // fact for a forced run (AGT-24), so only this input reaches it.
    let mut input = virtio_guest(true, false);
    input.forced = Some(BackendKind::AfXdp);
    assert_eq!(
        select_backend(&input),
        Err(SelectError::ForcedUnsupported {
            backend: BackendKind::AfXdp,
            why: Unavailable::NoTransport,
        })
    );
}

#[test]
fn old_kernel_without_af_xdp_uses_the_kernel_backend() {
    let mut input = virtio_guest(false, true);
    input.af_xdp.kernel_support = false;
    let got = select_backend(&input).unwrap();
    assert_eq!(got.backend, BackendKind::Kernel);
    assert_eq!(
        got.reason,
        SelectionReason::Default(Unavailable::NoKernelSupport)
    );
}

#[test]
fn generic_only_driver_does_not_win_but_can_be_forced() {
    let mut input = virtio_guest(false, true);
    input.af_xdp.driver = XdpSupport::Generic;
    let got = select_backend(&input).unwrap();
    assert_eq!(got.backend, BackendKind::Kernel);
    assert_eq!(
        got.reason,
        SelectionReason::Default(Unavailable::GenericOnly)
    );

    input.forced = Some(BackendKind::AfXdp);
    assert_eq!(
        select_backend(&input),
        Ok(Selection {
            backend: BackendKind::AfXdp,
            reason: SelectionReason::Forced,
            xdp: Some(XdpSupport::Generic),
        })
    );
}

#[test]
fn a_driver_without_xdp_is_never_selected() {
    let mut input = virtio_guest(false, true);
    input.af_xdp.driver = XdpSupport::None;
    assert_eq!(
        select_backend(&input).unwrap().reason,
        SelectionReason::Default(Unavailable::NoDriverSupport)
    );
    input.forced = Some(BackendKind::AfXdp);
    assert_eq!(
        select_backend(&input),
        Err(SelectError::ForcedUnsupported {
            backend: BackendKind::AfXdp,
            why: Unavailable::NoDriverSupport,
        })
    );
}

#[test]
fn forcing_an_unsupported_backend_is_a_typed_error_and_never_falls_back() {
    // virtio-net guest on a kernel without AF_XDP.
    let mut input = virtio_guest(false, true);
    input.af_xdp.kernel_support = false;
    input.forced = Some(BackendKind::AfXdp);
    let err = select_backend(&input).unwrap_err();
    assert_eq!(
        err,
        SelectError::ForcedUnsupported {
            backend: BackendKind::AfXdp,
            why: Unavailable::NoKernelSupport,
        }
    );
    assert_eq!(
        err.to_string(),
        "backend af_xdp was forced but is unsupported: the kernel offers no AF_XDP sockets"
    );
}

#[test]
fn forcing_the_kernel_backend_overrides_a_faster_choice() {
    let mut input = virtio_guest(true, true);
    input.forced = Some(BackendKind::Kernel);
    assert_eq!(
        select_backend(&input),
        Ok(Selection {
            backend: BackendKind::Kernel,
            reason: SelectionReason::Forced,
            xdp: None,
        })
    );
}

#[test]
fn no_working_backend_is_an_error() {
    let mut input = SelectionInput::default();
    input.kernel.transport_available = false;
    assert_eq!(select_backend(&input), Err(SelectError::NoBackend));
    input.forced = Some(BackendKind::Kernel);
    assert_eq!(
        select_backend(&input),
        Err(SelectError::ForcedUnsupported {
            backend: BackendKind::Kernel,
            why: Unavailable::NoTransport,
        })
    );
}

#[test]
fn backend_names_match_the_contract_style() {
    assert_eq!(BackendKind::Kernel.name(), "kernel");
    assert_eq!(BackendKind::AfXdp.name(), "af_xdp");
}

#[test]
fn xdp_support_orders_from_none_to_zero_copy() {
    assert!(XdpSupport::None < XdpSupport::Generic);
    assert!(XdpSupport::Generic < XdpSupport::Native);
    assert!(XdpSupport::Native < XdpSupport::ZeroCopy);
}
