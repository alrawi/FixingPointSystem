// SPDX-License-Identifier: GPL-3.0-only
//! The start line that names the allocator (AGT-33, #927). The binary and
//! `tests/allocator_system.rs` compile this file.

/// The start line that names the allocator that serves the memory of this
/// process and the settings that it runs with, as jemalloc itself reports
/// them. A binary can link jemalloc and allocate with another allocator, so
/// the line says `system` when an allocation does not come from jemalloc.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub fn start_line() -> String {
    use tikv_jemalloc_ctl::{version, Access, AsName};
    if !served() {
        return "fps-agent: allocator system".to_string();
    }
    let decay = |name: &[u8]| -> String {
        let value: Result<isize, _> = name.name().read();
        value.map_or_else(|e| format!("unread ({e})"), |ms| format!("{ms} ms"))
    };
    format!(
        "fps-agent: allocator jemalloc {}, dirty decay {}, muzzy decay {}",
        version::read().map_or("of unread version", |v| v.trim_end_matches('\0')),
        decay(b"opt.dirty_decay_ms\0"),
        decay(b"opt.muzzy_decay_ms\0"),
    )
}

/// The start line of a target that keeps the system allocator.
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
pub fn start_line() -> String {
    "fps-agent: allocator system".to_string()
}

/// Whether jemalloc serves an allocation: its count of active pages has to
/// grow by the size of a block that is taken and held. The block is large, so
/// that no thread cache answers it, and it is never written, so it costs no
/// memory. The count needs no `--enable-stats`.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn served() -> bool {
    use tikv_jemalloc_ctl::{epoch, Access, AsName};
    const BLOCK: usize = 8 << 20;
    const PAGE: usize = 4096;
    // 4096 in the name is MALLCTL_ARENAS_ALL, the sum of all arenas. The
    // counts are a cache that an epoch advance refreshes.
    let active = || -> usize {
        let pages: Result<usize, _> =
            epoch::advance().and_then(|_| b"stats.arenas.4096.pactive\0".name().read());
        pages.unwrap_or(0)
    };
    let before = active();
    let block = std::hint::black_box(Vec::<u8>::with_capacity(BLOCK));
    let after = active();
    drop(block);
    after.saturating_sub(before) >= BLOCK / PAGE
}
