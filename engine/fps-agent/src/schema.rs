// SPDX-License-Identifier: GPL-3.0-only
//! Compares a module manifest and its scenarios with the JSON Schemas of the
//! contract, as the controller does at the upload (bug 1063).
//!
//! The loader of a run is more lenient than the schemas: it takes a number in
//! `set`, for example. A module that only the loader accepts passes on the
//! machine of its author and is refused by the controller. The reader here
//! knows the keywords that the two schemas use and no other, and a test fails
//! when a schema brings a new one.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value as Json;
use serde_norway::Value as Yaml;

const MANIFEST: &str = include_str!("../../../contracts/schemas/module-manifest.schema.json");
const SCENARIO: &str = include_str!("../../../contracts/schemas/scenario.schema.json");

/// The start of the pattern for a path in the module, which `regex` cannot
/// read because it looks ahead: no leading slash and no `..` component.
const INSIDE: &str = r"(?!/)(?!.*(?:^|/)\.\.(?:/|$))";

/// One schema of the contract with its patterns compiled.
pub struct Schema {
    root: Json,
    patterns: BTreeMap<String, Option<Regex>>,
}

/// The schema of `manifest.yaml`.
pub static MANIFEST_SCHEMA: LazyLock<Schema> = LazyLock::new(|| Schema::new(MANIFEST));
/// The schema of a scenario file.
pub static SCENARIO_SCHEMA: LazyLock<Schema> = LazyLock::new(|| Schema::new(SCENARIO));

/// One place of a document that the schema refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Breach {
    /// JSON pointer of the place.
    pub pointer: String,
    /// What the schema asks for there.
    pub message: String,
    kind: Kind,
}

/// What a breach says about the form of a `oneOf` that it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The place has another type.
    Type,
    /// The place has another fixed value.
    Const,
    /// A key is missing.
    Missing,
    /// Anything else, which a value of this very form can have.
    Other,
}

/// The patterns of the contract are ASCII patterns, and `regex` without its
/// Unicode tables has no `\d` and no `\s`.
fn compile(pattern: &str) -> Option<Regex> {
    let plain = pattern
        .replace(INSIDE, "")
        .replace(r"\d", "[0-9]")
        .replace(r"\s", r"[ \t\r\n\x0B\x0C]");
    Regex::new(&plain).ok()
}

fn collect(schema: &Json, patterns: &mut BTreeMap<String, Option<Regex>>) {
    match schema {
        Json::Object(map) => {
            if let Some(Json::String(p)) = map.get("pattern") {
                patterns.insert(p.clone(), compile(p));
            }
            map.values().for_each(|v| collect(v, patterns));
        }
        Json::Array(list) => list.iter().for_each(|v| collect(v, patterns)),
        _ => {}
    }
}

fn type_of(v: &Yaml) -> &'static str {
    match v {
        Yaml::Null => "null",
        Yaml::Bool(_) => "boolean",
        Yaml::Number(n) if n.as_i64().is_some() || n.as_u64().is_some() => "integer",
        Yaml::Number(n) if n.as_f64().is_some_and(|f| f.fract() == 0.0) => "integer",
        Yaml::Number(_) => "number",
        Yaml::String(_) => "string",
        Yaml::Sequence(_) => "array",
        Yaml::Mapping(_) => "object",
        Yaml::Tagged(_) => "tagged value",
    }
}

/// The name of a type as the messages give it.
fn named(ty: &str) -> &str {
    match ty {
        "string" => "text",
        "integer" => "a whole number",
        "number" => "a number",
        "boolean" => "true or false",
        "array" => "a list",
        "object" => "a mapping",
        "null" => "empty",
        other => other,
    }
}

fn shown(v: &Yaml) -> String {
    match v {
        Yaml::Number(n) => format!("the number {n}"),
        Yaml::Bool(b) => format!("the value {b}"),
        Yaml::String(s) => {
            let head: String = s.chars().take(40).collect();
            let more = if head.len() < s.len() { "..." } else { "" };
            format!("'{}{more}'", head.escape_debug())
        }
        other => named(type_of(other)).to_owned(),
    }
}

fn key_text(k: &Yaml) -> String {
    match k {
        Yaml::String(s) => s.clone(),
        other => shown(other),
    }
}

fn equal(json: &Json, yaml: &Yaml) -> bool {
    match (json, yaml) {
        (Json::String(a), Yaml::String(b)) => a == b,
        (Json::Bool(a), Yaml::Bool(b)) => a == b,
        (Json::Number(a), Yaml::Number(b)) => a.as_f64() == b.as_f64(),
        _ => false,
    }
}

impl Schema {
    fn new(text: &str) -> Self {
        let root: Json = serde_json::from_str(text).unwrap_or(Json::Null);
        let mut patterns = BTreeMap::new();
        collect(&root, &mut patterns);
        Self { root, patterns }
    }

    /// Returns every place of `doc` that the schema refuses.
    pub fn check(&self, doc: &Yaml) -> Vec<Breach> {
        let mut out = Vec::new();
        self.node(&self.root, doc, "", &mut out);
        out
    }

    fn node(&self, schema: &Json, v: &Yaml, at: &str, out: &mut Vec<Breach>) {
        let Some(schema) = schema.as_object() else {
            if *schema == Json::Bool(false) {
                out.push(breach(at, "is not allowed here"));
            }
            return;
        };
        if let Some(to) = schema.get("$ref").and_then(Json::as_str) {
            if let Some(target) = to.strip_prefix('#').and_then(|p| self.root.pointer(p)) {
                self.node(target, v, at, out);
            }
        }
        let ty = type_of(v);
        if let Some(wanted) = schema.get("type") {
            let wanted: Vec<&str> = match wanted {
                Json::String(s) => vec![s],
                Json::Array(l) => l.iter().filter_map(Json::as_str).collect(),
                _ => Vec::new(),
            };
            let fits = wanted.contains(&ty) || (ty == "integer" && wanted.contains(&"number"));
            if !fits {
                let names: Vec<&str> = wanted.iter().map(|w| named(w)).collect();
                out.push(Breach {
                    pointer: at.to_owned(),
                    message: format!("must be {}, and it is {}", names.join(" or "), shown(v)),
                    kind: Kind::Type,
                });
                // The other rules are for a value of the right type.
                return;
            }
        }
        if let Some(c) = schema.get("const") {
            if !equal(c, v) {
                out.push(Breach {
                    kind: Kind::Const,
                    ..breach(at, &format!("must be {c}, and it is {}", shown(v)))
                });
            }
        }
        if let Some(list) = schema.get("enum").and_then(Json::as_array) {
            if !list.iter().any(|e| equal(e, v)) {
                let all: Vec<String> = list
                    .iter()
                    .map(|e| e.as_str().map_or_else(|| e.to_string(), str::to_owned))
                    .collect();
                let text = format!("must be one of {}, and it is {}", all.join(", "), shown(v));
                out.push(breach(at, &text));
            }
        }
        match v {
            Yaml::String(s) => self.text(schema, s, at, out),
            Yaml::Number(n) => number(schema, n.as_f64().unwrap_or(f64::NAN), at, out),
            Yaml::Sequence(l) => self.list(schema, l, at, out),
            Yaml::Mapping(m) => self.mapping(schema, m, at, out),
            _ => {}
        }
        if let Some(forms) = schema.get("oneOf").and_then(Json::as_array) {
            self.one_of(forms, v, at, out);
        }
        if let (Some(when), Some(then)) = (schema.get("if"), schema.get("then")) {
            let mut no = Vec::new();
            self.node(when, v, at, &mut no);
            if no.is_empty() {
                self.node(then, v, at, out);
            }
        }
    }

    fn text(&self, schema: &Object, s: &str, at: &str, out: &mut Vec<Breach>) {
        let n = s.chars().count() as u64;
        if schema.get("minLength").and_then(Json::as_u64) > Some(n) {
            out.push(breach(at, "is too short"));
        }
        if let Some(max) = schema.get("maxLength").and_then(Json::as_u64) {
            if n > max {
                let text = format!("has {n} characters, and {max} is the most");
                out.push(breach(at, &text));
            }
        }
        if let Some(p) = schema.get("pattern").and_then(Json::as_str) {
            let known = self.patterns.get(p).and_then(Option::as_ref);
            let inside = !p.contains(INSIDE)
                || !(s.starts_with('/') || s.split('/').any(|part| part == ".."));
            if !inside || known.is_some_and(|r| !r.is_match(s)) {
                let text = format!("does not match the pattern {p}: {}", shown(&s.into()));
                out.push(breach(at, &text));
            }
        }
    }

    fn list(&self, schema: &Object, list: &[Yaml], at: &str, out: &mut Vec<Breach>) {
        if let Some(min) = schema.get("minItems").and_then(Json::as_u64) {
            if (list.len() as u64) < min {
                let text = format!("has {} entries and needs at least {min}", list.len());
                out.push(breach(at, &text));
            }
        }
        if schema.get("uniqueItems") == Some(&Json::Bool(true)) {
            for (i, e) in list.iter().enumerate() {
                if list[..i].contains(e) {
                    out.push(breach(&format!("{at}/{i}"), "is in the list twice"));
                }
            }
        }
        if let Some(each) = schema.get("items") {
            for (i, e) in list.iter().enumerate() {
                self.node(each, e, &format!("{at}/{i}"), out);
            }
        }
    }

    fn mapping(
        &self,
        schema: &Object,
        map: &serde_norway::Mapping,
        at: &str,
        out: &mut Vec<Breach>,
    ) {
        for name in strings(schema.get("required")) {
            if !map.contains_key(name) {
                out.push(Breach {
                    kind: Kind::Missing,
                    ..breach(at, &format!("needs the key {name}"))
                });
            }
        }
        for (word, bad) in [("minProperties", false), ("maxProperties", true)] {
            if let Some(limit) = schema.get(word).and_then(Json::as_u64) {
                let n = map.len() as u64;
                if (bad && n > limit) || (!bad && n < limit) {
                    let side = if bad { "at most" } else { "at least" };
                    let text = format!("has {n} keys, and {side} {limit} is allowed");
                    out.push(breach(at, &text));
                }
            }
        }
        let known = schema.get("properties").and_then(Json::as_object);
        for (k, v) in map {
            let name = key_text(k);
            let place = format!("{at}/{}", name.replace('~', "~0").replace('/', "~1"));
            if let Some(rule) = schema.get("propertyNames") {
                self.node(rule, k, &place, out);
            }
            match known.and_then(|p| p.get(&name)) {
                Some(rule) => self.node(rule, v, &place, out),
                None => match schema.get("additionalProperties") {
                    Some(Json::Bool(false)) => {
                        let names: Vec<&str> = known
                            .map(|p| p.keys().map(String::as_str).collect())
                            .unwrap_or_default();
                        let text = format!("is not a key here; the keys are {}", names.join(", "));
                        out.push(breach(&place, &text));
                    }
                    Some(rule) => self.node(rule, v, &place, out),
                    None => {}
                },
            }
        }
    }

    /// Reports the breaches of the form that `v` has, which is the only one
    /// whose type, keys, and fixed values it has, or else the forms there are.
    fn one_of(&self, forms: &[Json], v: &Yaml, at: &str, out: &mut Vec<Breach>) {
        let tried: Vec<Vec<Breach>> = forms
            .iter()
            .map(|f| {
                let mut found = Vec::new();
                self.node(f, v, at, &mut found);
                found
            })
            .collect();
        let fits = tried.iter().filter(|t| t.is_empty()).count();
        if fits == 1 {
            return;
        }
        if fits > 1 {
            let text = "has more than one of the keys that exclude each other";
            out.push(breach(at, text));
            return;
        }
        let another = |b: &Breach| match b.kind {
            Kind::Type | Kind::Missing => b.pointer == at,
            Kind::Const => b.pointer.rsplit_once('/').is_some_and(|(up, _)| up == at),
            Kind::Other => false,
        };
        let mut near = tried.iter().filter(|t| !t.iter().any(another));
        if let (Some(one), None) = (near.next(), near.next()) {
            out.extend(one.iter().cloned());
            return;
        }
        let wrong_type = |b: &&Breach| b.kind == Kind::Type && b.pointer == at;
        let types: Vec<&str> = tried
            .iter()
            .filter_map(|t| t.iter().find(wrong_type))
            .filter_map(|b| b.message.strip_prefix("must be ")?.split(", and").next())
            .collect();
        if types.len() == tried.len() {
            out.push(Breach {
                pointer: at.to_owned(),
                message: format!("must be {}, and it is {}", types.join(" or "), shown(v)),
                kind: Kind::Type,
            });
            return;
        }
        let forms: Vec<String> = forms.iter().map(form).collect();
        let text = format!("fits none of these forms: {}", forms.join("; "));
        out.push(breach(at, &text));
    }
}

/// Describes one form of a mapping by its keys and their fixed values.
fn form(schema: &Json) -> String {
    let fixed = |key: &str| {
        let value = schema.get("properties")?.get(key)?.get("const")?;
        Some(format!("{key}: {}", value.as_str()?))
    };
    strings(schema.get("required"))
        .into_iter()
        .map(|k| fixed(k).unwrap_or_else(|| k.to_owned()))
        .collect::<Vec<_>>()
        .join(", ")
}

type Object = serde_json::Map<String, Json>;

fn strings(list: Option<&Json>) -> Vec<&str> {
    list.and_then(Json::as_array)
        .map(|l| l.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default()
}

fn breach(at: &str, message: &str) -> Breach {
    Breach {
        pointer: at.to_owned(),
        message: message.to_owned(),
        kind: Kind::Other,
    }
}

fn number(schema: &Object, v: f64, at: &str, out: &mut Vec<Breach>) {
    let limit = |word: &str| schema.get(word).and_then(Json::as_f64);
    if limit("minimum").is_some_and(|m| v < m) {
        let m = limit("minimum").unwrap_or_default();
        out.push(breach(at, &format!("is {v}, and {m} is the least")));
    }
    if limit("maximum").is_some_and(|m| v > m) {
        let m = limit("maximum").unwrap_or_default();
        out.push(breach(at, &format!("is {v}, and {m} is the most")));
    }
    if limit("exclusiveMinimum").is_some_and(|m| v <= m) {
        let m = limit("exclusiveMinimum").unwrap_or_default();
        out.push(breach(at, &format!("is {v} and must be above {m}")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every keyword that [`Schema::node`] reads, and the ones without a rule.
    const KEYWORDS: &[&str] = &[
        "$defs",
        "$id",
        "$ref",
        "$schema",
        "additionalProperties",
        "const",
        "default",
        "description",
        "enum",
        "exclusiveMinimum",
        "if",
        "items",
        "maxLength",
        "maxProperties",
        "maximum",
        "minItems",
        "minLength",
        "minProperties",
        "minimum",
        "oneOf",
        "pattern",
        "properties",
        "propertyNames",
        "required",
        "then",
        "title",
        "type",
        "uniqueItems",
    ];

    fn keywords(schema: &Json, names: bool, found: &mut Vec<String>) {
        match schema {
            Json::Object(map) => {
                for (k, v) in map {
                    if !names {
                        found.push(k.clone());
                    }
                    let inner = !names && (k == "properties" || k == "$defs");
                    keywords(v, inner, found);
                }
            }
            Json::Array(list) => list.iter().for_each(|v| keywords(v, false, found)),
            _ => {}
        }
    }

    #[test]
    fn the_reader_knows_every_keyword_and_pattern_of_the_schemas() {
        for schema in [&*MANIFEST_SCHEMA, &*SCENARIO_SCHEMA] {
            assert!(schema.root.is_object());
            let mut found = Vec::new();
            keywords(&schema.root, false, &mut found);
            for k in found {
                assert!(KEYWORDS.contains(&k.as_str()), "{k} has no rule");
            }
            for (p, compiled) in &schema.patterns {
                assert!(compiled.is_some(), "{p} does not compile");
            }
        }
    }

    fn scenario(action: &str) -> Vec<(String, String)> {
        let text = format!(
            "scenario: s\nflows:\n  - id: f\n    module: m\n    client:\n      - connect: {{ port: 80 }}\n      - {action}\n"
        );
        let doc = serde_norway::from_str(&text).expect("YAML");
        SCENARIO_SCHEMA
            .check(&doc)
            .into_iter()
            .map(|b| (b.pointer, b.message))
            .collect()
    }

    #[test]
    fn a_scenario_gets_the_answer_of_the_contract() {
        let at = "/flows/0/client/1";
        for (action, place, message) in [
            (
                "set: { i: 0 }",
                "/set/i",
                "must be text, and it is the number 0",
            ),
            ("set: { I: a }", "/set/I", "does not match the pattern"),
            ("set: {}", "/set", "at least 1"),
            ("sned: x", "/sned", "is not a key here; the keys are"),
            ("delay: { ms: -1 }", "/delay/ms", "0 is the least"),
            (
                "expect: { timeout_ms: 5 }",
                "/expect",
                "fits none of these forms: pattern; bytes; min_bytes",
            ),
            (
                "expect: { bytes: 5, pattern: x }",
                "/expect",
                "more than one of the keys",
            ),
            (
                "expect: { bytes: five }",
                "/expect/bytes",
                "does not match the pattern",
            ),
            (
                "expect: { bytes: true }",
                "/expect/bytes",
                "must be a whole number or text, and it is the value true",
            ),
            (
                "{ send: a, close: fin }",
                "",
                "has 2 keys, and at most 1 is allowed",
            ),
            ("close: now", "/close", "must be one of fin, rst, half"),
            ("loop: { count: 2 }", "/loop", "needs the key do"),
        ] {
            let found = scenario(action);
            assert!(
                found
                    .iter()
                    .any(|(p, m)| *p == format!("{at}{place}") && m.contains(message)),
                "{action}: {found:?}"
            );
        }
        for action in [
            "set: { i: '0' }",
            "expect: { bytes: '{{ vars.n }}' }",
            "expect: { min_bytes: 4, timeout_ms: 5 }",
            "branch: [{ p: 0.5, do: [{ close: fin }] }, { p: 0.5, do: [{ close: rst }] }]",
        ] {
            assert_eq!(scenario(action), [], "{action}");
        }
    }

    #[test]
    fn a_manifest_gets_the_answer_of_the_contract() {
        let base = "apiVersion: fixingpoint.dev/v1alpha1\nkind: Module\nname: m\nversion: 0.1.0\ntype: app\nengine_api: '>=0.2, <0.3'\nlicense: MIT\n";
        let check = |rest: &str| -> Vec<String> {
            let doc = serde_norway::from_str(&format!("{base}{rest}")).expect("YAML");
            let found = MANIFEST_SCHEMA.check(&doc);
            found
                .into_iter()
                .map(|b| format!("{} {}", b.pointer, b.message))
                .collect()
        };
        let source = "provenance: { source: synthetic }\n";
        assert_eq!(check(source), [""; 0]);
        for (rest, want) in [
            ("", "needs the key provenance"),
            ("provenance: { source: capture }\n", "needs the key consent"),
        ] {
            let found = check(rest);
            assert!(found.iter().any(|f| f.contains(want)), "{rest}: {found:?}");
        }
        for (rest, want) in [
            (
                "fixtures: [{ capture: a.pcapng, expect: {} }]\n",
                "/fixtures/0/expect has 0 keys",
            ),
            (
                "scenarios: [a.yaml, a.yaml]\n",
                "/scenarios/1 is in the list",
            ),
            ("scenarios: [../a.yaml]\n", "/scenarios/0 does not match"),
            ("scenarios: [/a.yaml]\n", "/scenarios/0 does not match"),
            ("scenarios: [a..b.yaml]\n", ""),
            ("sumary: x\n", "/sumary is not a key here"),
        ] {
            let found = check(&format!("{source}{rest}"));
            if want.is_empty() {
                assert_eq!(found, [""; 0], "{rest}");
            } else {
                assert!(found.iter().any(|f| f.contains(want)), "{rest}: {found:?}");
            }
        }
    }
}
