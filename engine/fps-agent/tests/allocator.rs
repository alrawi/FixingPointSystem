// SPDX-License-Identifier: GPL-3.0-only
//! The allocator of the `fps-agent` binary and the settings that it runs with
//! (AGT-33), as the binary reports them when it starts.

use std::process::Command;

/// The settings equal the defaults of jemalloc 5, so the decay times of the
/// start line do not show that the build took them. This string does: a build
/// without `.cargo/config.toml` holds an empty one.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn the_build_compiled_the_settings_into_jemalloc() {
    let compiled = tikv_jemalloc_ctl::config::malloc_conf::read().expect("jemalloc answers");
    assert_eq!(
        compiled.trim_end_matches('\0'),
        "dirty_decay_ms:10000,muzzy_decay_ms:0"
    );
}

#[test]
fn the_start_line_names_the_allocator_and_the_settings_in_force() {
    // The plan does not exist: the line comes before the run reads it.
    let done = Command::new(env!("CARGO_BIN_EXE_fps-agent"))
        .args(["run", "--plan", "/nonexistent", "--modules", "/nonexistent"])
        .env_remove("_RJEM_MALLOC_CONF")
        .output()
        .expect("the agent starts");
    let log = String::from_utf8_lossy(&done.stderr);
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.starts_with("fps-agent: allocator "))
        .collect();
    assert_eq!(lines.len(), 1, "{log}");
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        assert!(
            lines[0].starts_with("fps-agent: allocator jemalloc 5."),
            "{log}"
        );
        assert!(
            lines[0].ends_with(", dirty decay 10000 ms, muzzy decay 0 ms"),
            "{log}"
        );
    } else {
        assert_eq!(lines[0], "fps-agent: allocator system");
    }
}

#[test]
fn version_prints_the_version_and_succeeds() {
    for flag in ["--version", "-V"] {
        let done = Command::new(env!("CARGO_BIN_EXE_fps-agent"))
            .arg(flag)
            .output()
            .expect("the agent starts");
        assert!(done.status.success(), "{flag}: {done:?}");
        assert_eq!(
            String::from_utf8_lossy(&done.stdout),
            format!("fps-agent {}\n", env!("CARGO_PKG_VERSION")),
            "{flag}"
        );
    }
}
