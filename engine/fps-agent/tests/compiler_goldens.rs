// SPDX-License-Identifier: GPL-3.0-only
//! Loads every golden plan of the controller's compiler through
//! `Plan::check`, so the compiler cannot write a plan that the agent refuses
//! by the reference and range rules (bug #888).

use std::path::PathBuf;

use fps_agent::plan::Plan;

#[test]
fn every_compiler_golden_passes_the_plan_check() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../controller/internal/compiler/testdata");
    let entries = |dir: &PathBuf| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
            .map(|e| e.expect("directory entry").path())
            .collect()
    };
    let mut plans: Vec<PathBuf> = entries(&root)
        .iter()
        .filter(|p| p.is_dir())
        .flat_map(entries)
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    plans.sort();
    // The two agents of bug #888 must be among them, so a moved directory
    // cannot make this test pass on nothing.
    for agent in ["agent-a", "agent-b"] {
        let want = root.join("pinned_port").join(format!("{agent}.json"));
        assert!(plans.contains(&want), "{} is missing", want.display());
    }
    let failures: Vec<String> = plans
        .iter()
        .filter_map(|p| {
            Plan::load(p)
                .and_then(|plan| plan.check())
                .err()
                .map(|e| format!("{}: {e}", p.display()))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
