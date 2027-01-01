// SPDX-License-Identifier: GPL-3.0-only
//! `fps-agent module check`: what a run would refuse, and what a run would
//! accept and still be wrong (AGT-35).
//!
//! The module is read, and its scenarios are compiled, by the functions that a
//! run uses ([`crate::modules`], [`crate::assemble`], [`crate::tls`]). The
//! rules on top of the loader live only here, each in [`RULES`] with a stable
//! identifier. The check starts no process and opens no socket.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error as _;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

use fps_flow::location::FlowRef;
use fps_flow::{Location, Manifest, ModuleSet, Side, Step, Template};
use serde::de::{self, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{json, Value as Json};
use serde_norway::Value as Yaml;

use crate::assemble::{check_flows, constant_port};
use crate::modules::{
    compile_source, load_extension, read_module, with_params, ModuleError, NativeFunctions,
};
use crate::plan::ModuleRef;
use crate::schema::{Schema, MANIFEST_SCHEMA, SCENARIO_SCHEMA};

/// How much a finding matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// A run refuses the module, or its sessions fail.
    Error,
    /// A run accepts the module, and something will not work as meant.
    Warning,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
        }
    }
}

/// One rule of the check. The identifier is stable, because guides and CI
/// name it.
#[derive(Debug, PartialEq, Eq)]
pub struct Rule {
    /// The identifier, such as `pattern-placeholder`.
    pub id: &'static str,
    /// The level of its findings.
    pub level: Level,
    /// What is wrong, in one sentence.
    pub sentence: &'static str,
    /// What to do instead, in one sentence.
    pub advice: &'static str,
}

const LOAD: Rule = Rule {
    id: "load-error",
    level: Level::Error,
    sentence: "The loader of a run refuses the module.",
    advice: "Correct the place that the message names.",
};
const SCHEMA: Rule = Rule {
    id: "contract-schema",
    level: Level::Error,
    sentence: "The manifest or a scenario breaks the schema of the contract, so the controller refuses the upload.",
    advice: "Correct the place that the message names.",
};
const MISSING_MODULE: Rule = Rule {
    id: "missing-module",
    level: Level::Error,
    sentence: "A module that `requires` names is not there, so its calls cannot be checked.",
    advice: "Pass --modules DIR with the directory that holds the required module.",
};
const PATTERN: Rule = Rule {
    id: "pattern-placeholder",
    level: Level::Error,
    sentence: "`expect.pattern` holds a {{ }} placeholder, but a pattern is literal text, so the session waits for the braces.",
    advice: "Use `expect.bytes` with a template when the length is known, or a literal pattern such as \"\\r\\n\".",
};
const PARAMETER: Rule = Rule {
    id: "unknown-parameter",
    level: Level::Error,
    sentence: "A parameter of the manifest names no variable of any scenario, so a run that sets it is refused.",
    advice: "Give the parameter the name of a `vars` entry, or remove it from `parameters`.",
};
const OTHER_SIDE: Rule = Rule {
    id: "other-side-variable",
    level: Level::Warning,
    sentence: "A side reads a variable that only the other side sets, and the two sides share no variables in a run.",
    advice: "Set the variable on this side too, from its own `last`, or give both sides the value as a parameter.",
};
const FUNCTION: Rule = Rule {
    id: "function-not-run",
    level: Level::Error,
    sentence: "A scenario calls a template function that no agent runs for this module, so the session fails.",
    advice: "Use the core functions such as fill() and hex(), or ship the function in the extension.wasm of this module.",
};
const EXPECTED_BYTES: Rule = Rule {
    id: "missing-expected-bytes",
    level: Level::Warning,
    sentence: "A scenario has no entry in `expected_bytes`, so a test with a byte objective cannot use it.",
    advice: "Add the scenario under `expected_bytes` with the payload bytes of one session, both directions together.",
};
const SCENARIO_FILE: Rule = Rule {
    id: "missing-scenario-file",
    level: Level::Error,
    sentence: "The manifest lists a scenario file that does not exist.",
    advice: "Create the file, or remove its line from `scenarios`.",
};

const DEFAULT: Rule = Rule {
    id: "default-not-used",
    level: Level::Warning,
    sentence: "The `default` of a parameter is the value under `vars` of no scenario, and a run uses the value under `vars`, never the default.",
    advice: "Give `default` and `vars` the same value, or remove `default`.",
};
const BACKSLASH: Rule = Rule {
    id: "literal-backslash",
    level: Level::Warning,
    sentence: "A `send` or a `pattern` holds a backslash followed by r or n, which goes on the wire as those two characters.",
    advice: "Write the text in double quotes, where YAML reads \\r\\n as CR LF.",
};

/// Every rule of the check, in the order that `--rules` prints them.
pub const RULES: &[Rule] = &[
    LOAD,
    SCHEMA,
    MISSING_MODULE,
    SCENARIO_FILE,
    PATTERN,
    PARAMETER,
    FUNCTION,
    OTHER_SIDE,
    EXPECTED_BYTES,
    DEFAULT,
    BACKSLASH,
];

/// The table of rules as `--rules` prints it.
pub fn rules_text() -> String {
    let mut out = String::new();
    for r in RULES {
        let _ = writeln!(
            out,
            "{} ({})\n  {}\n  fix: {}",
            r.id,
            r.level.name(),
            r.sentence,
            r.advice
        );
    }
    out
}

/// The table of rules as `--rules --json` prints it.
pub fn rules_json() -> Json {
    RULES
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "level": r.level.name(),
                "sentence": r.sentence,
                "advice": r.advice,
            })
        })
        .collect()
}

/// One finding in one file.
#[derive(Debug)]
struct Finding {
    rule: &'static Rule,
    file: PathBuf,
    line: Option<usize>,
    at: Location,
    message: String,
    advice: String,
}

/// What the check found.
#[derive(Debug, Default)]
pub struct Report {
    findings: Vec<Finding>,
    /// What the loader of a run would tell the operator.
    notes: Vec<String>,
    /// Scenario files that loaded and compiled.
    compiled: usize,
    /// The module directory as the caller named it.
    dir: PathBuf,
}

impl Report {
    fn count(&self, level: Level) -> usize {
        self.findings
            .iter()
            .filter(|f| f.rule.level == level)
            .count()
    }

    /// True when a finding is an error.
    pub fn failed(&self) -> bool {
        self.count(Level::Error) > 0
    }

    fn add(&mut self, rule: &'static Rule, file: &Path, message: String) -> &mut Finding {
        self.findings.push(Finding {
            rule,
            file: file.to_path_buf(),
            line: None,
            at: Location::default(),
            message,
            advice: rule.advice.to_owned(),
        });
        let last = self.findings.len() - 1;
        &mut self.findings[last]
    }

    /// True when a finding is a warning.
    pub fn warned(&self) -> bool {
        self.count(Level::Warning) > 0
    }

    /// The findings and notes as `text` prints them, without the last line.
    pub fn findings_text(&self) -> String {
        let text = self.text();
        let body = text.trim_end().rsplit_once('\n').map_or("", |(a, _)| a);
        body.to_owned()
    }

    /// The report for people. The last line counts the errors and warnings.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for f in &self.findings {
            let line = f.line.map_or(String::new(), |l| format!(":{l}"));
            // The message of a loader error names its place itself.
            let at = if f.rule == &LOAD || f.at == Location::default() {
                String::new()
            } else {
                format!("{}: ", f.at)
            };
            let _ = writeln!(
                out,
                "{}{line}: {}[{}]: {at}{}\n  fix: {}",
                f.file.display(),
                f.rule.level.name(),
                f.rule.id,
                f.message,
                f.advice
            );
        }
        for note in &self.notes {
            let _ = writeln!(out, "note: {note}");
        }
        let (errors, warnings) = (self.count(Level::Error), self.count(Level::Warning));
        let _ = write!(
            out,
            "{errors} {}, {warnings} {}",
            plural("error", errors),
            plural("warning", warnings)
        );
        if errors == 0 && warnings == 0 {
            let _ = write!(
                out,
                ": loaded the module and compiled {} {} as a run does, and checked {} rules",
                self.compiled,
                plural("scenario", self.compiled),
                RULES.len()
            );
        }
        if errors == 0 {
            let _ = write!(out, ". Next: fps-agent module test {}", self.dir.display());
        }
        out.push('\n');
        out
    }

    /// The report for programs. `action` counts from 0, as the JSON pointer
    /// does.
    pub fn json(&self) -> Json {
        let findings: Vec<Json> = self
            .findings
            .iter()
            .map(|f| {
                let pointer = f.at.pointer();
                json!({
                    "rule": f.rule.id,
                    "level": f.rule.level.name(),
                    "file": f.file.display().to_string(),
                    "line": f.line,
                    "flow": f.at.flow.as_ref().and_then(|r| r.id.clone()),
                    "side": f.at.side.map(Side::key),
                    "action": f.at.action_index(),
                    "pointer": (!pointer.is_empty()).then_some(pointer),
                    "message": f.message,
                    "advice": f.advice,
                })
            })
            .collect();
        json!({
            "errors": self.count(Level::Error),
            "warnings": self.count(Level::Warning),
            "scenarios": self.compiled,
            "findings": findings,
            "notes": self.notes,
        })
    }
}

fn plural(word: &str, n: usize) -> String {
    format!("{word}{}", if n == 1 { "" } else { "s" })
}

/// An error with its causes on one line. A cause that the text already holds
/// is not repeated.
fn chain(e: &ModuleError) -> String {
    let mut out = e.to_string();
    let mut cause = e.source();
    while let Some(c) = cause {
        let text = c.to_string();
        if !out.contains(&text) {
            let _ = write!(out, ": {text}");
        }
        cause = c.source();
    }
    out
}

/// What the scenarios of a module say about their variables and calls.
#[derive(Default)]
struct Seen {
    /// The names under `vars` of any scenario.
    vars: BTreeSet<String>,
    /// The value of each variable, with the scenario file that declares it.
    values: BTreeMap<String, Vec<(String, Yaml)>>,
    /// False when a listed scenario file could not be read as YAML, so `vars`
    /// may be incomplete.
    complete: bool,
    /// The module calls of every template, with the first place of each.
    calls: BTreeMap<(String, String), (PathBuf, Location, Option<usize>)>,
}

/// Checks the module tree `dir`. Required modules are read from
/// `<modules>/<name>`.
pub fn check_module(dir: &Path, modules: &Path) -> Report {
    let mut report = Report {
        dir: dir.to_path_buf(),
        ..Report::default()
    };
    let manifest_path = dir.join("manifest.yaml");
    let label = dir
        .canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| dir.display().to_string());
    let source = match read_module(&label, dir) {
        Ok(s) => s,
        Err(e) => {
            report.add(&LOAD, &manifest_path, chain(&e));
            return report;
        }
    };
    let manifest = source.manifest;
    let name = manifest.name.clone();
    // The loader has parsed the same text.
    let doc: Yaml = serde_norway::from_str(&source.manifest_text).unwrap_or(Yaml::Null);
    if source.version.is_empty() {
        report.add(
            &LOAD,
            &manifest_path,
            "the manifest has no `version`, and a plan names one".to_owned(),
        );
    }

    let mut extensions = None;
    let extended = match load_extension(&name, &manifest, source.extension, &mut extensions) {
        Ok(true) => vec![name.clone()],
        Ok(false) => Vec::new(),
        Err(e) => {
            report.add(&LOAD, &dir.join("extension.wasm"), chain(&e));
            Vec::new()
        }
    };

    // The manifests that the scenarios may call. A run checks calls into a
    // required module only when its plan lists that module, so this check is
    // the stricter one.
    let mut set = ModuleSet::default();
    let mut missing = BTreeSet::new();
    for required in &manifest.requires {
        let path = modules.join(required).join("manifest.yaml");
        if !path.is_file() {
            missing.insert(required.clone());
            report.add(
                &MISSING_MODULE,
                &manifest_path,
                format!(
                    "module {name} requires module {required}, and {} does not exist",
                    path.display()
                ),
            );
            continue;
        }
        match Manifest::load(&path) {
            Ok(m) if m.name == *required => set.insert(m),
            Ok(m) => {
                report.add(
                    &LOAD,
                    &path,
                    format!("the manifest names module {}, not {required}", m.name),
                );
            }
            Err(e) => {
                report.add(&LOAD, &path, e.to_string());
            }
        }
    }
    let scenarios = manifest.scenarios.clone();
    set.insert(manifest.clone());

    // The native functions that a run of this module gets.
    let mut run_set = ModuleSet::default();
    run_set.insert(manifest);
    let listed = [ModuleRef {
        name: name.clone(),
        ..ModuleRef::default()
    }];
    let natives = match NativeFunctions::for_modules(
        &run_set,
        &listed,
        modules,
        &extended,
        &mut report.notes,
    ) {
        Ok(n) => n.modules(),
        Err(e) => {
            report.add(&LOAD, &manifest_path, chain(&e));
            Vec::new()
        }
    };
    report.notes.sort();

    let mut seen = Seen {
        complete: true,
        ..Seen::default()
    };
    let mut names: BTreeMap<String, PathBuf> = BTreeMap::new();
    for (i, listed) in scenarios.iter().enumerate() {
        let path = dir.join(listed);
        let line = line_of(&source.manifest_text, &format!("/scenarios/{i}"));
        let inside = listed
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        if !inside {
            report
                .add(
                    &LOAD,
                    &manifest_path,
                    format!(
                        "scenario file {} is not inside the module",
                        listed.display()
                    ),
                )
                .line = line;
            seen.complete = false;
            continue;
        }
        if !path.is_file() {
            report
                .add(
                    &SCENARIO_FILE,
                    &manifest_path,
                    format!(
                        "`scenarios` lists {}, which does not exist",
                        listed.display()
                    ),
                )
                .line = line;
            seen.complete = false;
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                report.add(&LOAD, &path, format!("cannot read the file: {e}"));
                seen.complete = false;
                continue;
            }
        };
        let yaml: Option<Yaml> = serde_norway::from_str(&text).ok();
        seen.complete &= yaml.is_some();
        let scenario_name = yaml
            .as_ref()
            .and_then(|y| y.get("scenario"))
            .and_then(Yaml::as_str)
            .map(str::to_owned);
        if let Some(n) = &scenario_name {
            if let Some(first) = names.insert(n.clone(), path.clone()) {
                report.add(
                    &LOAD,
                    &path,
                    format!("scenario name {n} is also used by {}", first.display()),
                );
            }
        }
        compile(
            &mut report,
            &name,
            &path,
            &text,
            scenario_name.as_deref(),
            &set,
        );
        if let Some(yaml) = &yaml {
            breaches(&mut report, &SCENARIO_SCHEMA, &path, &text, yaml);
            walk_scenario(&mut report, &mut seen, &path, &text, yaml);
        }
    }

    breaches(
        &mut report,
        &MANIFEST_SCHEMA,
        &manifest_path,
        &source.manifest_text,
        &doc,
    );
    defaults(
        &mut report,
        &seen,
        &doc,
        &manifest_path,
        &source.manifest_text,
    );
    parameters(
        &mut report,
        &seen,
        &doc,
        &manifest_path,
        &source.manifest_text,
    );

    for ((module, function), (path, at, line)) in &seen.calls {
        let runs = natives.iter().any(|n| n == module) || extended.contains(module);
        if runs || missing.contains(module) {
            continue;
        }
        let finding = report.add(
            &FUNCTION,
            path,
            format!("no agent runs the function {module}.{function}"),
        );
        finding.at = at.clone();
        finding.line = *line;
    }

    let estimates = doc.get("expected_bytes");
    for (scenario, path) in &names {
        if estimates.and_then(|e| e.get(scenario.as_str())).is_none() {
            report
                .add(
                    &EXPECTED_BYTES,
                    &manifest_path,
                    format!(
                        "`expected_bytes` has no entry for scenario {scenario} ({})",
                        path.display()
                    ),
                )
                .line = line_of(&source.manifest_text, "/expected_bytes");
        }
    }
    report
}

/// Adds what the schema of the contract refuses in one file. The loader names
/// some of the same mistakes in its own words, so a file that it refuses gets
/// no second finding.
fn breaches(report: &mut Report, schema: &Schema, path: &Path, text: &str, doc: &Yaml) {
    let refused = |f: &Finding| f.rule == &LOAD && f.file == path;
    if report.findings.iter().any(refused) {
        return;
    }
    for b in schema.check(doc) {
        let place = if b.pointer.is_empty() {
            "the file"
        } else {
            &b.pointer
        };
        let advice = if b.message.starts_with("must be text") {
            "Put the value in quotes."
        } else {
            SCHEMA.advice
        };
        let finding = report.add(&SCHEMA, path, format!("{place} {}", b.message));
        finding.line = line_of(text, &b.pointer);
        finding.advice = advice.to_owned();
    }
}

/// Compiles one scenario as a run does, and applies what a run applies after
/// the loader: the variables, the flows, the server port and the TLS profiles.
fn compile(
    report: &mut Report,
    module: &str,
    path: &Path,
    text: &str,
    scenario_name: Option<&str>,
    set: &ModuleSet,
) {
    let reference = format!("{module}/{}", scenario_name.unwrap_or_default());
    let compiled = match compile_source(&reference, module, text, set) {
        Ok(s) => s,
        Err(e) => {
            // The finding names the file, so the message of the compiler
            // needs no scenario reference in front.
            let (at, message) = match &e {
                ModuleError::Scenario { source, .. } => {
                    (source.location().cloned(), source.to_string())
                }
                _ => (None, chain(&e)),
            };
            let finding = report.add(&LOAD, path, message);
            if let Some(mut at) = at {
                number_flow(&mut at, text);
                finding.line = line_of(text, &at.pointer());
                finding.at = at;
            }
            return;
        }
    };
    let folded = match with_params(&reference, &compiled, &BTreeMap::new()) {
        Ok(s) => s,
        Err(e) => {
            report.add(&LOAD, path, chain(&e));
            return;
        }
    };
    if let Err(e) = check_flows(&reference, &folded) {
        report.add(&LOAD, path, e.to_string());
        return;
    }
    let server = folded.flows.first().and_then(|f| f.server.as_ref());
    if server.is_some_and(|s| constant_port(s).is_none()) {
        report.add(
            &LOAD,
            path,
            format!("scenario {reference}: the accept port is not a constant port"),
        );
        return;
    }
    if let Err(e) = crate::tls::scan([(reference.as_str(), &folded)]) {
        report.add(&LOAD, path, e.to_string());
        return;
    }
    report.compiled += 1;
}

/// Gives a flow that a loader error names only by id its index, which the
/// JSON pointer needs.
fn number_flow(at: &mut Location, text: &str) {
    let Some(flow) = at.flow.as_mut().filter(|f| f.index.is_none()) else {
        return;
    };
    let doc: Option<Yaml> = serde_norway::from_str(text).ok();
    flow.index = doc
        .as_ref()
        .and_then(|d| d.get("flows"))
        .and_then(Yaml::as_sequence)
        .and_then(|flows| {
            flows
                .iter()
                .position(|f| f.get("id").and_then(Yaml::as_str) == flow.id.as_deref())
        });
}

/// One scenario file while the rules walk it.
struct Walk<'a> {
    path: &'a Path,
    text: &'a str,
    /// The variables that the `set` actions of each side bind, in any flow.
    sets: [BTreeSet<String>; 2],
    /// The first place where each side reads each variable.
    reads: [BTreeMap<String, Location>; 2],
}

fn index(side: Side) -> usize {
    match side {
        Side::Client => 0,
        Side::Server => 1,
    }
}

/// Applies the rules that read the actions of a scenario.
fn walk_scenario(report: &mut Report, seen: &mut Seen, path: &Path, text: &str, doc: &Yaml) {
    if let Some(vars) = doc.get("vars").and_then(Yaml::as_mapping) {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        for (name, value) in vars {
            let Some(name) = name.as_str() else { continue };
            seen.vars.insert(name.to_owned());
            seen.values
                .entry(name.to_owned())
                .or_default()
                .push((file.clone(), value.clone()));
        }
    }
    let mut walk = Walk {
        path,
        text,
        sets: Default::default(),
        reads: Default::default(),
    };
    let flows = doc.get("flows").and_then(Yaml::as_sequence);
    for (i, flow) in flows.into_iter().flatten().enumerate() {
        for side in [Side::Client, Side::Server] {
            let Some(actions) = flow.get(side.key()).and_then(Yaml::as_sequence) else {
                continue;
            };
            let at = Location {
                flow: Some(FlowRef {
                    index: Some(i),
                    id: flow.get("id").and_then(Yaml::as_str).map(str::to_owned),
                }),
                side: Some(side),
                ..Location::default()
            };
            walk.actions(report, seen, side, actions, &at);
        }
    }
    for (side, other) in [(Side::Client, Side::Server), (Side::Server, Side::Client)] {
        for (var, at) in &walk.reads[index(side)] {
            if walk.sets[index(side)].contains(var) || !walk.sets[index(other)].contains(var) {
                continue;
            }
            let value = if doc.get("vars").and_then(|v| v.get(var.as_str())).is_some() {
                "sees the value under `vars`"
            } else {
                "has no value for it, so the session fails"
            };
            let finding = report.add(
                &OTHER_SIDE,
                path,
                format!(
                    "the {side} reads vars.{var}, which only the {other} sets; the {side} {value}"
                ),
            );
            finding.at = at.clone();
            finding.line = line_of(text, &at.pointer());
        }
    }
}

impl Walk<'_> {
    fn actions(
        &mut self,
        report: &mut Report,
        seen: &mut Seen,
        side: Side,
        actions: &[Yaml],
        parent: &Location,
    ) {
        for (i, action) in actions.iter().enumerate() {
            let Some((kind, body)) = action
                .as_mapping()
                .and_then(|m| m.iter().next())
                .and_then(|(k, v)| Some((k.as_str()?, v)))
            else {
                continue;
            };
            let mut at = parent.clone();
            at.actions.push(Step::Action {
                index: i,
                kind: Some(kind.to_owned()),
            });
            let field = |name: &str| {
                let mut at = at.clone();
                at.field = Some(name.to_owned());
                at
            };
            match kind {
                "connect" | "accept" => {
                    for name in ["port", "host"] {
                        self.template(seen, side, body.get(name), &field(name));
                    }
                }
                "send" => {
                    self.template(seen, side, Some(body), &at);
                    if body
                        .as_str()
                        .is_some_and(|t| holds_backslash(outside_braces(t)))
                    {
                        self.backslash(report, "send", &at);
                    }
                }
                "expect" => {
                    for name in ["bytes", "min_bytes"] {
                        self.template(seen, side, body.get(name), &field(name));
                    }
                    let pattern = body.get("pattern").and_then(Yaml::as_str);
                    if pattern.is_some_and(|p| holds_backslash([p])) {
                        self.backslash(report, "`expect.pattern`", &field("pattern"));
                    }
                    if pattern.is_some_and(holds_placeholder) {
                        let at = field("pattern");
                        let finding = report.add(
                            &PATTERN,
                            self.path,
                            format!(
                                "`expect.pattern` {:?} is literal text, so the session waits for the braces",
                                pattern.unwrap_or_default()
                            ),
                        );
                        finding.line = line_of(self.text, &at.pointer());
                        finding.at = at;
                    }
                }
                "delay" => self.template(seen, side, body.get("ms"), &field("ms")),
                "set" => {
                    for (name, value) in body.as_mapping().into_iter().flatten() {
                        if let Some(name) = name.as_str() {
                            self.template(seen, side, Some(value), &field(name));
                            self.sets[index(side)].insert(name.to_owned());
                        }
                    }
                }
                "loop" => {
                    self.template(seen, side, body.get("count"), &field("count"));
                    if let Some(inner) = body.get("do").and_then(Yaml::as_sequence) {
                        self.actions(report, seen, side, inner, &at);
                    }
                }
                "branch" => {
                    for (j, arm) in body.as_sequence().into_iter().flatten().enumerate() {
                        if let Some(inner) = arm.get("do").and_then(Yaml::as_sequence) {
                            let mut at = at.clone();
                            at.actions.push(Step::Arm(j));
                            self.actions(report, seen, side, inner, &at);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn backslash(&self, report: &mut Report, what: &str, at: &Location) {
        let finding = report.add(
            &BACKSLASH,
            self.path,
            format!("{what} holds a literal backslash before r or n, not a line break"),
        );
        finding.line = line_of(self.text, &at.pointer());
        finding.at = at.clone();
    }

    /// Records the variables and module calls of one template. A template that
    /// does not compile is a finding of the loader.
    fn template(&mut self, seen: &mut Seen, side: Side, value: Option<&Yaml>, at: &Location) {
        let Some(Ok(template)) = value.and_then(Yaml::as_str).map(Template::compile) else {
            return;
        };
        for var in template.variables() {
            self.reads[index(side)]
                .entry(var.to_owned())
                .or_insert_with(|| at.clone());
        }
        for call in template.module_calls() {
            seen.calls
                .entry((call.module.to_owned(), call.function.to_owned()))
                .or_insert_with(|| {
                    (
                        self.path.to_path_buf(),
                        at.clone(),
                        line_of(self.text, &at.pointer()),
                    )
                });
        }
    }
}

/// True when `pattern` holds `{{` and a later `}}`.
fn holds_placeholder(pattern: &str) -> bool {
    pattern
        .split_once("{{")
        .is_some_and(|(_, rest)| rest.contains("}}"))
}

/// The text of a template without its `{{ }}` expressions, whose string
/// literals have escapes of their own.
fn outside_braces(text: &str) -> impl Iterator<Item = &str> {
    text.split("{{")
        .enumerate()
        .map(|(i, part)| match part.split_once("}}") {
            Some((_, rest)) if i > 0 => rest,
            _ => part,
        })
}

/// True when a part holds the two characters `\r` or `\n`.
fn holds_backslash<'a>(parts: impl IntoIterator<Item = &'a str>) -> bool {
    parts
        .into_iter()
        .any(|p| p.contains("\\r") || p.contains("\\n"))
}

/// The rule for a `default` that no run uses. A scenario may differ on
/// purpose, such as in its port, so one scenario with the default is enough.
fn defaults(report: &mut Report, seen: &Seen, doc: &Yaml, path: &Path, text: &str) {
    // With an unreadable scenario the values are not all known.
    if !seen.complete {
        return;
    }
    let properties = doc
        .get("parameters")
        .and_then(|p| p.get("properties"))
        .and_then(Yaml::as_mapping);
    for (name, spec) in properties.into_iter().flatten() {
        let Some(name) = name.as_str() else { continue };
        let (Some(default), Some(used)) = (spec.get("default"), seen.values.get(name)) else {
            continue;
        };
        if used.iter().any(|(_, value)| value == default) {
            continue;
        }
        let show = |v: &Yaml| serde_json::to_string(v).unwrap_or_default();
        let used: Vec<String> = used
            .iter()
            .map(|(file, value)| format!("vars.{name} is {} in {file}", show(value)))
            .collect();
        report
            .add(
                &DEFAULT,
                path,
                format!(
                    "`default: {}` of parameter {name} is what no run uses: {}",
                    show(default),
                    used.join(", ")
                ),
            )
            .line = line_of(text, &format!("/parameters/properties/{name}"));
    }
}

/// The rule for the parameters of the manifest.
fn parameters(report: &mut Report, seen: &Seen, doc: &Yaml, path: &Path, text: &str) {
    // Without a scenario no mix entry can set a parameter, and with an
    // unreadable one the names are not all known.
    let listed = doc
        .get("scenarios")
        .and_then(Yaml::as_sequence)
        .is_some_and(|s| !s.is_empty());
    if !listed || !seen.complete {
        return;
    }
    let properties = doc
        .get("parameters")
        .and_then(|p| p.get("properties"))
        .and_then(Yaml::as_mapping);
    let names: Vec<&str> = seen.vars.iter().map(String::as_str).collect();
    let names = if names.is_empty() {
        "no scenario declares a variable".to_owned()
    } else {
        format!("the variables are {}", names.join(", "))
    };
    for name in properties.into_iter().flatten().map(|(k, _)| k) {
        let Some(name) = name.as_str() else { continue };
        if !seen.vars.contains(name) {
            report
                .add(
                    &PARAMETER,
                    path,
                    format!("parameter {name} names no variable of any scenario; {names}"),
                )
                .line = line_of(text, &format!("/parameters/properties/{name}"));
        }
    }
}

/// The error that stops the search of [`line_of`] at its target.
const FOUND: &str = "found the place";

/// Returns the line of the node that the JSON pointer names in a YAML text.
///
/// The parser gives an error the position of the node that raised it, so the
/// search raises one at its target.
pub(crate) fn line_of(text: &str, pointer: &str) -> Option<usize> {
    let path: Vec<&str> = pointer.split('/').skip(1).collect();
    if path.is_empty() {
        return None;
    }
    let error = Seek(&path)
        .deserialize(serde_norway::Deserializer::from_str(text))
        .err()?;
    if !error.to_string().contains(FOUND) {
        return None;
    }
    error.location().map(|l| l.line())
}

/// Walks a YAML document along the remaining path.
#[derive(Clone, Copy)]
struct Seek<'p>(&'p [&'p str]);

impl<'de> DeserializeSeed<'de> for Seek<'_> {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Seek<'_> {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a YAML node")
    }

    fn visit_str<E: de::Error>(self, _: &str) -> Result<(), E> {
        self.leaf()
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> {
        self.leaf()
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> {
        self.leaf()
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> {
        self.leaf()
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> {
        self.leaf()
    }

    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        self.leaf()
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let Some((first, rest)) = self.0.split_first() else {
            return Err(de::Error::custom(FOUND));
        };
        let target: Option<usize> = first.parse().ok();
        let mut i = 0;
        loop {
            let more = if Some(i) == target {
                seq.next_element_seed(Seek(rest))?.is_some()
            } else {
                seq.next_element::<IgnoredAny>()?.is_some()
            };
            if !more {
                return Ok(());
            }
            i += 1;
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let Some((first, rest)) = self.0.split_first() else {
            return Err(de::Error::custom(FOUND));
        };
        loop {
            // The last step names a key, and its line is the line to report.
            let key = Key {
                target: first,
                stop: rest.is_empty(),
            };
            match map.next_key_seed(key)? {
                None => return Ok(()),
                Some(true) => map.next_value_seed(Seek(rest))?,
                Some(false) => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
    }
}

impl Seek<'_> {
    fn leaf<E: de::Error>(self) -> Result<(), E> {
        if self.0.is_empty() {
            Err(E::custom(FOUND))
        } else {
            Ok(())
        }
    }
}

/// Reads one mapping key and says whether it is the target.
struct Key<'p> {
    target: &'p str,
    stop: bool,
}

impl<'de> DeserializeSeed<'de> for Key<'_> {
    type Value = bool;

    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<bool, D::Error> {
        d.deserialize_str(self)
    }
}

impl<'de> Visitor<'de> for Key<'_> {
    type Value = bool;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a key")
    }

    fn visit_str<E: de::Error>(self, key: &str) -> Result<bool, E> {
        match key == self.target {
            true if self.stop => Err(E::custom(FOUND)),
            found => Ok(found),
        }
    }
}
