// SPDX-License-Identifier: GPL-3.0-only
//! `fps-agent module check` (AGT-35). Every rule has one module that fails and
//! one that passes under `tests/module_check/<rule>/`, and the first party
//! modules and the template give no error.

use std::path::{Path, PathBuf};
use std::process::Command;

use fps_agent::modules::{self, sha256_digest, tree_digest, ModuleError, SentTree};
use fps_agent::trust::ModulePolicy;
use serde_json::{json, Value as Json};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/module_check")
        .join(path)
}

/// Runs `fps-agent module check` and returns the exit code, standard output,
/// and standard error.
fn check(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_fps-agent"))
        .args(["module", "check"])
        .args(args)
        .output()
        .expect("run fps-agent");
    (
        out.status.code().expect("exit code"),
        String::from_utf8(out.stdout).expect("stdout"),
        String::from_utf8(out.stderr).expect("stderr"),
    )
}

/// The exit code and the parsed `--json` report of the module at `dir`.
fn report(dir: &Path) -> (i32, Json) {
    let (code, out, err) = check(&[dir.to_str().expect("path"), "--json"]);
    let json = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
    (code, json)
}

fn findings(report: &Json) -> &[Json] {
    report["findings"].as_array().expect("findings")
}

/// Checks the failing and the passing module of `rule`, and returns the one
/// finding of the failing module.
fn pair(rule: &str, level: &str, passing: &str) -> Json {
    let (code, fail) = report(&fixture(&format!("{rule}/fail")));
    let found = findings(&fail);
    assert_eq!(found.len(), 1, "{rule}: {fail}");
    assert_eq!(found[0]["rule"], rule, "{fail}");
    assert_eq!(found[0]["level"], level, "{fail}");
    assert_eq!(code, i32::from(level == "error"), "{fail}");
    for key in ["file", "message", "advice"] {
        assert!(!found[0][key].as_str().expect(key).is_empty(), "{fail}");
    }
    let (code, pass) = report(&fixture(&format!("{rule}/{passing}")));
    assert!(findings(&pass).is_empty(), "{rule}: {pass}");
    assert_eq!(code, 0, "{pass}");
    found[0].clone()
}

/// Bug 1063. The controller refuses a number in `set`, so the check does too.
#[test]
fn what_the_contract_schema_refuses_is_an_error() {
    let f = pair("contract-schema", "error", "pass");
    let message = f["message"].as_str().expect("message");
    assert!(
        message.contains("/flows/0/client/1/set/seen must be text"),
        "{f}"
    );
    assert_eq!(f["line"], 11, "{f}");
    assert!(f["advice"].as_str().expect("advice").contains("quotes"));
}

#[test]
fn a_placeholder_in_a_pattern_is_an_error() {
    let f = pair("pattern-placeholder", "error", "pass");
    assert_eq!(f["flow"], "exchange");
    assert_eq!(f["side"], "client");
    // The action inside the loop: /flows/0/client/2/loop/do/0.
    assert_eq!(f["pointer"], "/flows/0/client/2/loop/do/0/expect/pattern");
    assert_eq!(f["action"], 0);
    let file = fixture("pattern-placeholder/fail/scenarios/echo.yaml");
    let text = std::fs::read_to_string(file).expect("scenario");
    let line = text
        .lines()
        .position(|l| l.contains("pattern: \"${{"))
        .expect("line");
    assert_eq!(f["line"], line + 1);
}

#[test]
fn a_parameter_without_a_variable_is_an_error_that_names_the_variables() {
    let f = pair("unknown-parameter", "error", "pass");
    let message = f["message"].as_str().expect("message");
    assert!(message.contains("pipeline_depth"), "{message}");
    assert!(message.contains("port, size"), "{message}");
    assert!(f["file"].as_str().expect("file").ends_with("manifest.yaml"));
}

#[test]
fn a_variable_of_the_other_side_is_a_warning() {
    let f = pair("other-side-variable", "warning", "pass");
    assert_eq!(f["side"], "server");
    let message = f["message"].as_str().expect("message");
    assert!(message.contains("vars.key_id"), "{message}");
    assert!(message.contains("client"), "{message}");
}

#[test]
fn a_scenario_without_expected_bytes_is_a_warning() {
    let f = pair("missing-expected-bytes", "warning", "pass");
    assert!(f["message"].as_str().expect("message").contains("echo"));
}

#[test]
fn a_listed_scenario_that_is_missing_is_an_error() {
    let f = pair("missing-scenario-file", "error", "pass");
    assert!(f["message"]
        .as_str()
        .expect("message")
        .contains("scenarios/gone.yaml"));
}

#[test]
fn a_scenario_that_the_loader_refuses_is_an_error() {
    let f = pair("load-error", "error", "pass");
    let message = f["message"].as_str().expect("message");
    assert!(message.contains("nothing"), "{message}");
    assert_eq!(f["side"], "client");
}

#[test]
fn a_call_of_a_function_that_no_agent_runs_is_an_error() {
    let f = pair("function-not-run", "error", "pass");
    assert!(f["message"].as_str().expect("message").contains("m.greet"));
}

#[test]
fn a_required_module_that_is_missing_is_an_error() {
    let f = pair("missing-module", "error", "pass/m");
    let message = f["message"].as_str().expect("message");
    assert!(message.contains("helper"), "{message}");
    assert!(f["advice"].as_str().expect("advice").contains("--modules"));
    // The option names the directory that holds it.
    let dir = fixture("missing-module/fail");
    let others = fixture("missing-module/pass");
    let (code, out, _) = check(&[
        dir.to_str().expect("path"),
        "--modules",
        others.to_str().expect("path"),
    ]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn the_table_of_rules_has_every_identifier() {
    let (code, out, _) = check(&["--rules", "--json"]);
    assert_eq!(code, 0);
    let rules: Json = serde_json::from_str(&out).expect("JSON");
    let ids: Vec<&str> = rules
        .as_array()
        .expect("array")
        .iter()
        .map(|r| {
            assert!(matches!(r["level"].as_str(), Some("error" | "warning")));
            for key in ["sentence", "advice"] {
                assert!(!r[key].as_str().expect(key).is_empty(), "{r}");
            }
            r["id"].as_str().expect("id")
        })
        .collect();
    let mut with_fixtures: Vec<String> = std::fs::read_dir(fixture(""))
        .expect("fixtures")
        .map(|e| e.expect("entry").file_name().into_string().expect("name"))
        .collect();
    with_fixtures.sort();
    let mut sorted: Vec<&str> = ids.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, with_fixtures, "every rule has its two modules");
    let (code, table, _) = check(&["--rules"]);
    assert_eq!(code, 0);
    for id in ids {
        assert!(table.contains(id), "{table}");
    }
}

#[test]
fn the_last_line_counts_and_says_what_was_checked() {
    let dir = fixture("pattern-placeholder/fail");
    let (code, out, _) = check(&[dir.to_str().expect("path")]);
    assert_eq!(code, 1);
    assert!(
        out.contains("error[pattern-placeholder]") && out.contains("echo.yaml:"),
        "{out}"
    );
    assert_eq!(out.lines().last(), Some("1 error, 0 warnings"), "{out}");
    assert!(out.is_ascii() && !out.contains('\u{1b}'), "{out}");
    let dir = fixture("pattern-placeholder/pass");
    let (code, out, _) = check(&[dir.to_str().expect("path")]);
    assert_eq!(code, 0);
    let last = out.lines().last().expect("last line");
    assert!(last.starts_with("0 errors, 0 warnings"), "{out}");
    assert!(last.contains("1 scenario"), "{out}");
}

#[test]
fn a_wrong_command_line_exits_2() {
    let dir = fixture("load-error/pass");
    let dir = dir.to_str().expect("path");
    for args in [
        &[][..],
        &["--nope"],
        &[dir, dir],
        &[dir, "--modules"],
        &[dir, "--modules", "/no/such/dir"],
        &["/no/such/dir"],
        &["--rules", dir],
    ] {
        let (code, out, err) = check(args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert!(err.contains("fps-agent module check"), "{args:?}: {err}");
    }
}

#[test]
fn first_party_modules_and_the_template_have_no_error() {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(repo().join("modules"))
        .expect("modules")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.join("manifest.yaml").is_file())
        .collect();
    dirs.sort();
    assert!(dirs.iter().any(|d| d.ends_with("_template")), "{dirs:?}");
    // strike runs open loop attacks and gives no byte estimate. No other first
    // party module has a finding.
    for dir in dirs {
        let (code, report) = report(&dir);
        assert_eq!(code, 0, "{}: {report}", dir.display());
        let found: Vec<&str> = findings(&report)
            .iter()
            .filter(|_| !dir.ends_with("strike"))
            .filter_map(|f| f["rule"].as_str())
            .collect();
        assert!(found.is_empty(), "{}: {report}", dir.display());
    }
}

/// A module tree with one scenario and the given manifest `version` line, and
/// a plan that asks for version 0.1.0 of it.
fn versioned(name: &str, line: &str) -> (PathBuf, fps_agent::plan::Plan) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("fps-agent-version")
        .join(name);
    let dir = root.join("m");
    std::fs::create_dir_all(&dir).expect("module dir");
    let manifest = format!("name: m\n{line}\ntype: app\n");
    std::fs::write(dir.join("manifest.yaml"), manifest).expect("manifest");
    let source = "scenario: s\nflows:\n  - id: a\n    module: m\n    client:\n      - connect: { port: 9000 }\n";
    let example =
        std::fs::read_to_string(repo().join("contracts/examples/plans/http_dns_smoke.json"))
            .expect("plan");
    let mut plan: Json = serde_json::from_str(&example).expect("plan JSON");
    plan["modules"] = json!([{
        "name": "m",
        "version": "0.1.0",
        "digest": tree_digest("m", &dir).expect("digest"),
    }]);
    plan["scenarios"] = json!([{
        "ref": "m/s",
        "module": "m",
        "digest": sha256_digest(source.as_bytes()),
        "source": source,
    }]);
    let entry = plan["mix"][0]["id"].clone();
    plan["mix"][0]["scenario"] = "m/s".into();
    plan["mix"][0]["params"] = json!({});
    plan["mix"] = json!([plan["mix"][0]]);
    for w in plan["workers"].as_array_mut().expect("workers") {
        let mut rate = w["rates"][0].clone();
        rate["mixEntry"] = entry.clone();
        w["rates"] = json!([rate]);
    }
    let path = root.join("plan.json");
    std::fs::write(&path, plan.to_string()).expect("write plan");
    (root, fps_agent::plan::Plan::load(&path).expect("plan"))
}

#[test]
fn a_run_reads_the_version_as_yaml() {
    for (name, line) in [
        ("comment", "version: 0.1.0 # first release"),
        ("quoted", "version: \"0.1.0\" # first release"),
        ("single", "version: '0.1.0'"),
        ("plain", "version: 0.1.0"),
        ("next_line", "version:\n  0.1.0"),
    ] {
        let (root, plan) = versioned(name, line);
        modules::load(&plan, &root, &ModulePolicy::default())
            .unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(modules::installed(&root)[0].version, "0.1.0", "{line}");
    }
    let (root, plan) = versioned("other", "version: 0.2.0 # 0.1.0");
    let err = modules::load(&plan, &root, &ModulePolicy::default()).expect_err("another version");
    assert!(matches!(err, ModuleError::Mismatch { .. }), "{err}");
}

/// The entry of a module tree with the given files, in the order given.
fn sent(files: &[(&str, &[u8])]) -> SentTree {
    let lines: String = files
        .iter()
        .map(|(path, data)| format!("{}  {path}\n", &sha256_digest(data)[7..]))
        .collect();
    SentTree {
        digest: sha256_digest(lines.as_bytes()),
        files: lines,
        manifest: files
            .iter()
            .find(|(path, _)| *path == "manifest.yaml")
            .map(|(_, data)| data.to_vec())
            .unwrap_or_default(),
    }
}

/// CON-46: a module that is not in the directory, or is there with other files,
/// runs from the manifest that the controller sent, and the digest of the plan
/// decides that the manifest is the right one.
#[test]
fn a_module_that_is_not_in_the_directory_runs_from_the_manifest_of_the_controller() {
    let (root, mut plan) = versioned("sent", "version: 0.2.0");
    let manifest: &[u8] = b"name: m\nversion: 0.1.0\ntype: app\n";
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).expect("empty directory");
    let good = sent(&[("manifest.yaml", manifest), ("scenarios/s.yaml", b"x")]);
    plan.modules[0].digest.clone_from(&good.digest);
    let policy = |sent: SentTree| ModulePolicy {
        sent: vec![sent],
        ..ModulePolicy::default()
    };
    for dir in [&empty, &root] {
        let err = modules::load(&plan, dir, &ModulePolicy::default()).expect_err("no module");
        assert!(!matches!(err, ModuleError::Sent { .. }), "{err}");
        let loaded = modules::load(&plan, dir, &policy(good.clone())).expect("sent");
        assert!(loaded.scenarios.contains_key("m/s"));
        assert!(
            loaded
                .notes
                .iter()
                .any(|n| n.contains("does not hold the files of module m ")
                    && n.contains("its manifest comes from the controller")),
            "{:?}",
            loaded.notes
        );
    }

    let refuse = |name: &str, entry: SentTree, want: &str| {
        let mut plan = plan.clone();
        plan.modules[0].name = name.into();
        plan.modules[0].digest.clone_from(&entry.digest);
        let err = modules::load(&plan, &empty, &policy(entry)).expect_err(want);
        assert!(matches!(err, ModuleError::Sent { .. }), "{err}");
        assert!(err.to_string().contains(want), "{err}");
    };
    let other = b"name: m\nversion: 0.1.0\ntype: app\n# other\n".to_vec();
    refuse(
        "m",
        SentTree {
            manifest: other,
            ..good.clone()
        },
        "the manifest is not the one in its list of files",
    );
    refuse(
        "m",
        SentTree {
            files: good.files.replace("s.yaml", "t.yaml"),
            ..good.clone()
        },
        "does not have the digest of the plan",
    );
    refuse(
        "m",
        sent(&[("scenarios/s.yaml", b"x"), ("manifest.yaml", manifest)]),
        "out of order",
    );
    refuse(
        "m",
        sent(&[("manifest.yaml", manifest), ("manifest.yaml", b"x")]),
        "out of order",
    );
    refuse(
        "m",
        sent(&[("manifest.yaml\r", manifest)]),
        "its list of files has the line",
    );
    let with = |files: String| SentTree {
        digest: sha256_digest(files.as_bytes()),
        files,
        manifest: manifest.to_vec(),
    };
    refuse(
        "m",
        with(good.files.trim_end().to_owned()),
        "does not end with a line",
    );
    refuse(
        "m",
        with(
            good.files
                .to_uppercase()
                .replace("MANIFEST.YAML", "manifest.yaml"),
        ),
        "its list of files has the line",
    );
    refuse("m", with(String::new()), "does not end with a line");
    refuse(
        "m",
        sent(&[("scenarios/s.yaml", b"x")]),
        "the manifest is not the one in its list of files",
    );
    refuse(
        "m",
        sent(&[("extension.wasm", b"x"), ("manifest.yaml", manifest)]),
        "extension.wasm must be in the modules directory",
    );
    refuse(
        "m",
        sent(&[("manifest.yaml", b"name: m\nversion: 0.2.0\ntype: app\n")]),
        "that of m 0.2.0, and the plan wants m 0.1.0",
    );
    refuse(
        "http1",
        sent(&[("manifest.yaml", b"name: http1\nversion: 0.1.0\ntype: app\n")]),
        "native functions must be in the modules directory",
    );
}

/// CON-46: the trust store of the agent judges a module that the controller
/// sent like one of the directory.
#[test]
fn a_sent_manifest_needs_the_signature_that_the_agent_requires() {
    let (root, mut plan) = versioned("sent-signed", "version: 0.2.0");
    let entry = sent(&[("manifest.yaml", b"name: m\nversion: 0.1.0\ntype: app\n")]);
    plan.modules[0].digest.clone_from(&entry.digest);
    let store =
        fps_agent::trust::TrustStore::parse(br#"{"version": 1, "keys": []}"#).expect("trust store");
    let policy = ModulePolicy {
        sent: vec![entry],
        ..ModulePolicy::with_store(store)
    };
    let err = modules::load(&plan, &root, &policy).expect_err("unsigned");
    assert!(matches!(err, ModuleError::Untrusted { .. }), "{err}");
}

#[test]
fn a_version_that_yaml_types_as_a_number_stays_the_text_of_its_line() {
    let (root, _) = versioned("number", "version: 1.10");
    assert_eq!(modules::installed(&root)[0].version, "1.10");
}

#[test]
fn a_default_that_no_run_uses_is_a_warning() {
    let f = pair("default-not-used", "warning", "pass");
    let message = f["message"].as_str().expect("message");
    assert!(message.contains("vars.size is 4"), "{message}");
    assert!(message.contains("default: 64"), "{message}");
    assert!(f["file"].as_str().expect("file").ends_with("manifest.yaml"));
    // One scenario with the default is enough, because another may differ on
    // purpose.
    let (code, two) = report(&fixture("default-not-used/pass-two"));
    assert_eq!(code, 0, "{two}");
    assert!(findings(&two).is_empty(), "{two}");
}

#[test]
fn a_literal_backslash_is_a_warning() {
    let f = pair("literal-backslash", "warning", "pass");
    assert_eq!(f["side"], "server");
    let (code, pattern) = report(&fixture("literal-backslash/fail-pattern"));
    assert_eq!(code, 0, "{pattern}");
    let found = findings(&pattern);
    assert_eq!(found.len(), 1, "{pattern}");
    assert_eq!(found[0]["rule"], "literal-backslash", "{pattern}");
    assert!(found[0]["message"]
        .as_str()
        .expect("message")
        .contains("pattern"));
}

/// Neither rule of AGT-41 finds anything in the first party modules or the
/// template.
#[test]
fn the_first_party_modules_have_one_value_and_real_line_breaks() {
    for dir in std::fs::read_dir(repo().join("modules")).expect("modules") {
        let dir = dir.expect("entry").path();
        if !dir.join("manifest.yaml").is_file() {
            continue;
        }
        let (_, report) = report(&dir);
        for f in findings(&report) {
            let rule = f["rule"].as_str().expect("rule");
            assert!(
                !["default-not-used", "literal-backslash"].contains(&rule),
                "{}: {f}",
                dir.display()
            );
        }
    }
}
