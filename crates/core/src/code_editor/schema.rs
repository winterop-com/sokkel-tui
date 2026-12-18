//! The code editor's JSON Schema: the check of a JSON or YAML document as it is typed, said in the
//! spec's words (sokkel-ui's `CodeSchemaWords`), where the caret stands in the document's structure
//! for completion, the keys and values a schema offers there, and what it says of a key.
//!
//! The check reads the keywords sokkel-tui's schema form reads (`type`, `enum`, `const`, the
//! bounds, the lengths and counts, `uniqueItems`, `pattern`, the formats, `required`,
//! `additionalProperties`, `propertyNames`, `deprecated`) and follows `$ref` and `$dynamicRef`,
//! `allOf`, `if` with its `then` or
//! `else`, and `anyOf` and `oneOf` as
//! sokkel-ui's `validate` reads them: a value passes `anyOf` when a branch passes and `oneOf` when
//! exactly one does; a failed choice says the issues of the branch that fits the value (the one
//! whose `const` properties match it, else the one with the fewest issues, a branch of the
//! value's type first), and a `oneOf` more than one branch passes is an issue of its own.

use super::read::{Read, Span};
use crate::schema_form::check::{compiled, format_fits, limit, type_fits};
use crate::schema_form::read::{field_schema, given, literal, pointer, properties, types};
use crate::text::Plural;
use serde_json::Value;
use std::collections::HashMap;

/// The words a schema check says, with sokkel-ui's English defaults, each under its message id
/// (`schema.required`, ...). `{property}`, `{a}` and `{expected}`, `{values}`, `{value}`,
/// `{limit}`, `{count}`, `{pattern}`, `{format}`, `{reason}`, `{message}` and `{language}` are
/// written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeSchemaWords {
    /// `schema.required`.
    pub required: String,
    /// `schema.additional`.
    pub additional: String,
    /// `schema.type`: `{a}` is `an` before array, object and integer, else `a`.
    pub r#type: String,
    /// `schema.enum`.
    pub r#enum: String,
    /// `schema.const`.
    pub r#const: String,
    pub minimum: String,
    pub exclusive_minimum: String,
    pub maximum: String,
    pub exclusive_maximum: String,
    pub min_length: Plural,
    pub max_length: Plural,
    pub pattern: String,
    pub format: String,
    pub min_items: Plural,
    pub max_items: Plural,
    pub unique_items: String,
    /// `schema.deprecatedKey`: a deprecated key in the document.
    pub deprecated_key: String,
    pub unchecked: String,
    pub other: String,
    /// `schema.syntax`: `{language}` is JSON or YAML.
    pub syntax: String,
    /// `schema.deprecated`: beside a deprecated key in the completion list.
    pub deprecated: String,
}

impl Default for CodeSchemaWords {
    fn default() -> CodeSchemaWords {
        CodeSchemaWords {
            required: "Missing the property {property}".into(),
            additional: "{property} is not a known property".into(),
            r#type: "Expected {a} {expected}".into(),
            r#enum: "Expected one of {values}".into(),
            r#const: "Expected {value}".into(),
            minimum: "Must be at least {limit}".into(),
            exclusive_minimum: "Must be more than {limit}".into(),
            maximum: "Must be at most {limit}".into(),
            exclusive_maximum: "Must be less than {limit}".into(),
            min_length: Plural::new("Use at least {count} character", "Use at least {count} characters"),
            max_length: Plural::new("Use at most {count} character", "Use at most {count} characters"),
            pattern: "Must match {pattern}".into(),
            format: "Expected the {format} format".into(),
            min_items: Plural::new("Needs at least {count} item", "Needs at least {count} items"),
            max_items: Plural::new("Holds at most {count} item", "Holds at most {count} items"),
            unique_items: "Each item only once".into(),
            deprecated_key: "Deprecated: still accepted, and may be removed in a later version".into(),
            unchecked: "The schema cannot be checked: {reason}".into(),
            other: "{message}".into(),
            syntax: "Not valid {language}".into(),
            deprecated: "deprecated".into(),
        }
    }
}

/// What is wrong, by rule.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Kind {
    Required,
    Additional(String),
    Type(Vec<String>),
    Enum(Vec<Value>),
    Const(Value),
    Minimum(f64, bool),
    Maximum(f64, bool),
    MinLength(usize),
    MaxLength(usize),
    Pattern(String),
    Format(String),
    MinItems(usize),
    MaxItems(usize),
    Unique,
    Deprecated,
    Unchecked(String),
    Other(String),
}

/// One thing a schema finds: where, how bad (a deprecated key is a warning), which rule.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Found {
    pub kind: Kind,
    pub path: Vec<String>,
    pub critical: bool,
}

impl CodeSchemaWords {
    /// An issue in a few words, by its kind's phrase (`sayIssue`).
    pub(super) fn say(&self, found: &Found) -> String {
        let lim = |w: &str, n: f64| w.replace("{limit}", &limit(n));
        match &found.kind {
            Kind::Required => self
                .required
                .replace("{property}", found.path.last().map_or("", String::as_str)),
            Kind::Additional(p) => self.additional.replace("{property}", p),
            Kind::Type(t) => {
                let expected = t.join(" or ");
                let a = if matches!(t.first().map(String::as_str), Some("array" | "object" | "integer")) {
                    "an"
                } else {
                    "a"
                };
                self.r#type.replace("{a}", a).replace("{expected}", &expected)
            }
            Kind::Enum(v) => self
                .r#enum
                .replace("{values}", &v.iter().map(literal).collect::<Vec<_>>().join(", ")),
            Kind::Const(v) => self.r#const.replace("{value}", &literal(v)),
            Kind::Minimum(n, false) => lim(&self.minimum, *n),
            Kind::Minimum(n, true) => lim(&self.exclusive_minimum, *n),
            Kind::Maximum(n, false) => lim(&self.maximum, *n),
            Kind::Maximum(n, true) => lim(&self.exclusive_maximum, *n),
            Kind::MinLength(n) => self.min_length.say(*n),
            Kind::MaxLength(n) => self.max_length.say(*n),
            Kind::Pattern(p) => self.pattern.replace("{pattern}", p),
            Kind::Format(f) => self.format.replace("{format}", f),
            Kind::MinItems(n) => self.min_items.say(*n),
            Kind::MaxItems(n) => self.max_items.say(*n),
            Kind::Unique => self.unique_items.clone(),
            Kind::Deprecated => self.deprecated_key.clone(),
            Kind::Unchecked(r) => self.unchecked.replace("{reason}", r),
            Kind::Other(m) => {
                let mut cs = m.chars();
                let m = cs
                    .next()
                    .map_or(String::new(), |c| c.to_uppercase().chain(cs).collect());
                self.other.replace("{message}", &m)
            }
        }
    }
}

/// Every `pattern` a schema holds, for the check that fails closed when one does not read.
fn unread_pattern(at: &Value) -> Option<String> {
    match at {
        Value::Object(m) => m.iter().find_map(|(k, v)| {
            if k == "pattern"
                && let Some(p) = v.as_str()
            {
                compiled(p).err().map(|e| format!("{p}: {e}"))
            } else if !matches!(k.as_str(), "enum" | "const" | "default" | "examples") {
                unread_pattern(v)
            } else {
                None
            }
        }),
        Value::Array(a) => a.iter().find_map(unread_pattern),
        _ => None,
    }
}

/// What a schema finds wrong with a value.
pub(super) fn check(schema: &Value, value: &Value) -> Vec<Found> {
    if let Some(reason) = unread_pattern(schema) {
        return vec![Found {
            kind: Kind::Unchecked(reason),
            path: Vec::new(),
            critical: true,
        }];
    }
    let mut out = Vec::new();
    walk(schema, schema, value, &mut Vec::new(), &mut out);
    // A value that is not null is not said to be: the other branch says what is wrong with it.
    out.retain(|f| f.kind != Kind::Type(vec!["null".into()]));
    explained(out)
}

/// The issues without a `pattern` where a `format` failed on the same value: the format names
/// what the raw pattern only spells out.
fn explained(found: Vec<Found>) -> Vec<Found> {
    let formats: Vec<Vec<String>> = found
        .iter()
        .filter(|f| matches!(f.kind, Kind::Format(_)))
        .map(|f| f.path.clone())
        .collect();
    found
        .into_iter()
        .filter(|f| !matches!(f.kind, Kind::Pattern(_)) || !formats.contains(&f.path))
        .collect()
}

/// The properties a branch fixes to one value, by `const` or a one-value `enum`, in it or its
/// `allOf`.
fn discriminators(root: &Value, branch: &Value) -> Vec<(String, Value)> {
    fn visit(root: &Value, node: &Value, depth: usize, out: &mut Vec<(String, Value)>) {
        if depth > 4 || !node.is_object() {
            return;
        }
        let at = field_schema(node, root);
        if let Some(props) = at.get("properties").and_then(Value::as_object) {
            for (k, p) in props {
                let fixed = field_schema(p, root);
                if let Some(c) = fixed.get("const") {
                    out.push((k.clone(), c.clone()));
                } else if let Some(Value::Array(e)) = fixed.get("enum")
                    && e.len() == 1
                {
                    out.push((k.clone(), e[0].clone()));
                }
            }
        }
        if let Some(Value::Array(all)) = at.get("allOf") {
            for part in all {
                visit(root, part, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    visit(root, branch, 0, &mut out);
    out
}

/// A failed choice's issues: the branch that fits the value, as sokkel-ui's `narrowed` picks it.
fn narrowed(branches: &[Value], found: &[Vec<Found>], root: &Value, value: &Value, path: &[String]) -> Vec<Found> {
    let fixed: Vec<Vec<(String, Value)>> = branches.iter().map(|b| discriminators(root, b)).collect();
    let record = value.as_object();
    let fits: Vec<usize> = (0..branches.len())
        .filter(|&i| {
            record.is_some_and(|r| !fixed[i].is_empty() && fixed[i].iter().all(|(k, want)| r.get(k) == Some(want)))
        })
        .collect();
    if fits.is_empty()
        && let Some(r) = record
        && let Some(shared) = fixed[0]
            .iter()
            .map(|(k, _)| k)
            .find(|k| fixed.iter().all(|f| f.iter().any(|(x, _)| x == *k)) && r.contains_key(k.as_str()))
    {
        // A fixed property every branch has, set to a value none takes: the values it takes.
        let mut allowed: Vec<Value> = Vec::new();
        for f in &fixed {
            if let Some((_, want)) = f.iter().find(|(x, _)| x == shared)
                && !allowed.contains(want)
            {
                allowed.push(want.clone());
            }
        }
        let mut at = path.to_vec();
        at.push(shared.clone());
        return vec![Found {
            kind: Kind::Enum(allowed),
            path: at,
            critical: true,
        }];
    }
    let candidates: Vec<usize> = if fits.is_empty() {
        (0..branches.len()).collect()
    } else {
        fits
    };
    let rank = |i: usize| {
        let wrong_type = found[i]
            .iter()
            .any(|f| matches!(f.kind, Kind::Type(_)) && f.path == path);
        usize::from(wrong_type) * 1_000_000 + explained(found[i].clone()).len()
    };
    let best = candidates
        .iter()
        .copied()
        .reduce(|pick, i| if rank(i) < rank(pick) { i } else { pick })
        .unwrap_or(0);
    found[best].clone()
}

fn walk(schema: &Value, root: &Value, value: &Value, path: &mut Vec<String>, out: &mut Vec<Found>) {
    let at = field_schema(schema, root);
    let put = |out: &mut Vec<Found>, path: &[String], kind: Kind| {
        out.push(Found {
            critical: kind != Kind::Deprecated,
            kind,
            path: path.to_vec(),
        })
    };
    if at.get("deprecated").and_then(Value::as_bool) == Some(true) {
        put(out, path, Kind::Deprecated);
    }
    if let Some(Value::Array(all)) = at.get("allOf") {
        for part in all {
            walk(part, root, value, path, out);
        }
    }
    // `if` decides between `then` and `else`; the branch says what is wrong, the `if` nothing of
    // its own.
    if let Some(cond) = at.get("if") {
        let mut found = Vec::new();
        walk(cond, root, value, &mut path.clone(), &mut found);
        let branch = if found.iter().all(|f| !f.critical) {
            "then"
        } else {
            "else"
        };
        if let Some(b) = at.get(branch) {
            walk(b, root, value, path, out);
        }
    }
    // A choice's own issue, said only where nothing else is said of the value.
    let start = out.len();
    let mut own = Vec::new();
    for choice in ["anyOf", "oneOf"] {
        if let Some(Value::Array(branches)) = at.get(choice) {
            let found: Vec<Vec<Found>> = branches
                .iter()
                .map(|b| {
                    let mut found = Vec::new();
                    walk(b, root, value, &mut path.clone(), &mut found);
                    found.retain(|f| f.critical);
                    found
                })
                .collect();
            let passing = found.iter().filter(|f| f.is_empty()).count();
            if passing == 1 || choice == "anyOf" && passing > 0 {
                continue;
            }
            if passing > 1 {
                own.push(Found {
                    kind: Kind::Other("must match exactly one schema in oneOf".into()),
                    path: path.clone(),
                    critical: true,
                });
                continue;
            }
            let kept = narrowed(branches, &found, root, value, path);
            if kept.is_empty() {
                own.push(Found {
                    kind: Kind::Other(format!("must match a schema in {choice}")),
                    path: path.clone(),
                    critical: true,
                });
            }
            out.extend(kept);
        }
    }
    keywords(&at, root, value, path, out);
    if !out[start..].iter().any(|f| f.critical && &f.path == path) {
        out.extend(own);
    }
}

/// The keywords of one schema, past its choices.
fn keywords(at: &Value, root: &Value, value: &Value, path: &mut Vec<String>, out: &mut Vec<Found>) {
    let put = |out: &mut Vec<Found>, path: &[String], kind: Kind| {
        out.push(Found {
            critical: kind != Kind::Deprecated,
            kind,
            path: path.to_vec(),
        })
    };
    let (main, nullable) = types(at);
    if value.is_null() && nullable {
        return;
    }
    if !main.is_empty() && !main.iter().any(|t| type_fits(t, value)) {
        put(out, path, Kind::Type(main));
        return;
    }
    // A schema that takes null alone, given something else.
    if main.is_empty() && nullable && !value.is_null() {
        put(out, path, Kind::Type(vec!["null".into()]));
        return;
    }
    if let Some(Value::Array(list)) = at.get("enum")
        && !list.contains(value)
    {
        put(out, path, Kind::Enum(list.clone()));
    }
    if let Some(c) = at.get("const")
        && c != value
    {
        put(out, path, Kind::Const(c.clone()));
    }
    if let Some(n) = value.as_f64() {
        let num = |k: &str| at.get(k).and_then(Value::as_f64);
        if let Some(m) = num("minimum").filter(|m| n < *m) {
            put(out, path, Kind::Minimum(m, false));
        }
        if let Some(m) = num("exclusiveMinimum").filter(|m| n <= *m) {
            put(out, path, Kind::Minimum(m, true));
        }
        if let Some(m) = num("maximum").filter(|m| n > *m) {
            put(out, path, Kind::Maximum(m, false));
        }
        if let Some(m) = num("exclusiveMaximum").filter(|m| n >= *m) {
            put(out, path, Kind::Maximum(m, true));
        }
    }
    let count = |k: &str| at.get(k).and_then(Value::as_u64).map(|n| n as usize);
    if let Some(s) = value.as_str() {
        let n = s.chars().count();
        if let Some(m) = count("minLength").filter(|m| n < *m) {
            put(out, path, Kind::MinLength(m));
        }
        if let Some(m) = count("maxLength").filter(|m| n > *m) {
            put(out, path, Kind::MaxLength(m));
        }
        if let Some(p) = at.get("pattern").and_then(Value::as_str)
            && compiled(p).is_ok_and(|r| !r.is_match(s))
        {
            put(out, path, Kind::Pattern(p.to_string()));
        }
        if let Some(f) = at.get("format").and_then(Value::as_str)
            && !format_fits(f, s)
        {
            put(out, path, Kind::Format(f.to_string()));
        }
    }
    if let Some(list) = value.as_array() {
        if let Some(m) = count("minItems").filter(|m| list.len() < *m) {
            put(out, path, Kind::MinItems(m));
        }
        if let Some(m) = count("maxItems").filter(|m| list.len() > *m) {
            put(out, path, Kind::MaxItems(m));
        }
        if at.get("uniqueItems").and_then(Value::as_bool) == Some(true)
            && list.iter().enumerate().any(|(i, a)| list[..i].contains(a))
        {
            put(out, path, Kind::Unique);
        }
        if let Some(items) = at.get("items").filter(|i| i.is_object()) {
            for (i, item) in list.iter().enumerate() {
                path.push(i.to_string());
                walk(items, root, item, path, out);
                path.pop();
            }
        }
    }
    if let Some(map) = value.as_object() {
        let known = at.get("properties").and_then(Value::as_object);
        for (k, s, required) in properties(at) {
            path.push(k.clone());
            match map.get(&k) {
                Some(v) => walk(&s, root, v, path, out),
                None if required => put(out, path, Kind::Required),
                None => {}
            }
            path.pop();
        }
        // A required key the schema does not describe, as in a `then` that only requires it.
        for k in at.get("required").and_then(Value::as_array).into_iter().flatten() {
            if let Some(k) = k.as_str()
                && !known.is_some_and(|p| p.contains_key(k))
                && !map.contains_key(k)
            {
                path.push(k.to_string());
                put(out, path, Kind::Required);
                path.pop();
            }
        }
        for (k, v) in map {
            if known.is_some_and(|p| p.contains_key(k)) {
                continue;
            }
            match at.get("additionalProperties") {
                Some(Value::Bool(false)) => put(out, path, Kind::Additional(k.clone())),
                Some(extra @ Value::Object(_)) => {
                    path.push(k.clone());
                    walk(extra, root, v, path, out);
                    path.pop();
                }
                _ => {}
            }
        }
        // Each key read as a string against `propertyNames`; a key that fails says what is wrong
        // at the object, then ajv's own words, as the web says them.
        if let Some(names) = at.get("propertyNames").filter(|n| n.is_object()) {
            for k in map.keys() {
                let mut found = Vec::new();
                walk(names, root, &Value::String(k.clone()), &mut path.clone(), &mut found);
                found.retain(|f| f.critical);
                if !found.is_empty() {
                    out.extend(found);
                    put(out, path, Kind::Other("property name must be valid".into()));
                }
            }
        }
    }
    let _ = given;
}

/// Where an issue sits in the text, as bytes: the value it names when that is one line and not an
/// object or a list, else its key, else the first line of the nearest value written above it.
pub(super) fn place(found: &Found, spans: &HashMap<String, Span>, text: &str) -> (usize, usize) {
    let mut target = found.path.clone();
    match &found.kind {
        Kind::Additional(p) => target.push(p.clone()),
        Kind::Required => {
            target.pop();
        }
        _ => {}
    }
    let whole = !matches!(found.kind, Kind::Additional(_) | Kind::Required);
    let line_end = |at: usize| text[at..].find('\n').map_or(text.len(), |i| at + i);
    for depth in (0..=target.len()).rev() {
        let Some(span) = spans.get(&pointer(&target[..depth])) else {
            continue;
        };
        let end = line_end(span.from);
        let opens = matches!(text.as_bytes().get(span.from), Some(b'[' | b'{'));
        if whole && depth == target.len() && span.to <= end && !opens && span.to > span.from {
            return (span.from, span.to);
        }
        if let Some(k) = span.key {
            return k;
        }
        return (span.from, span.to.min(end).max(span.from));
    }
    (0, line_end(0))
}

/// The schemas a value at a path may follow: one, each branch of a choice, each part of an
/// `allOf` (`schemasAt`); `if` decided by the document where it is given.
pub(super) fn schemas_at(schema: &Value, path: &[String], root: &Value, doc: Option<&Value>) -> Vec<Value> {
    let mut here = vec![field_schema(schema, root)];
    let mut value = doc;
    for key in path {
        let mut next = Vec::new();
        for s in spread(&here, root, value) {
            if let Some(p) = s.get("properties").and_then(|p| p.get(key)) {
                next.push(field_schema(p, root));
            } else if key.parse::<usize>().is_ok()
                && let Some(items) = s.get("items").filter(|i| i.is_object())
            {
                next.push(field_schema(items, root));
            } else if let Some(extra) = s.get("additionalProperties").filter(|a| a.is_object()) {
                next.push(field_schema(extra, root));
            }
        }
        value = value.and_then(|v| match v {
            Value::Object(m) => m.get(key),
            Value::Array(a) => key.parse::<usize>().ok().and_then(|i| a.get(i)),
            _ => None,
        });
        here = next;
    }
    spread(&here, root, value)
}

/// Schemas with their `allOf` parts, choices' branches and the conditional's branch beside them.
fn spread(list: &[Value], root: &Value, value: Option<&Value>) -> Vec<Value> {
    let mut out = Vec::new();
    let mut todo: Vec<Value> = list.to_vec();
    let mut n = 0;
    while let Some(s) = todo.pop() {
        n += 1;
        if n > 64 {
            break;
        }
        for k in ["allOf", "anyOf", "oneOf"] {
            if let Some(Value::Array(parts)) = s.get(k) {
                todo.extend(parts.iter().map(|p| field_schema(p, root)));
            }
        }
        if let Some(cond) = s.get("if") {
            let fits = value.is_none_or(|v| check(cond, v).iter().all(|f| !f.critical));
            let both = value.is_none();
            for (k, take) in [("then", fits || both), ("else", !fits || both)] {
                if take && let Some(b) = s.get(k) {
                    todo.push(field_schema(b, root));
                }
            }
        }
        out.insert(0, s);
    }
    out
}

/// A schema's kind in a few words, as the completion's detail and the hover's say it
/// (`typeLabel`).
pub(super) fn type_label(schema: &Value, root: &Value) -> String {
    let name = schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|r| r.rsplit('/').next())
        .map(String::from);
    let at = field_schema(schema, root);
    if at.get("const").is_some() {
        return "constant".into();
    }
    if at.get("enum").is_some() {
        return "one of the values".into();
    }
    for (k, word) in [("oneOf", "one"), ("anyOf", "any")] {
        if let Some(Value::Array(b)) = at.get(k) {
            let labels: Vec<String> = b.iter().map(|x| type_label(x, root)).collect();
            return format!("{word} of {}", labels.join(", "));
        }
    }
    let (main, nullable) = types(&at);
    let label = if main.is_empty() {
        if at.get("properties").is_some() {
            "object".into()
        } else {
            "any".into()
        }
    } else if main.len() > 1 {
        main.join(" or ")
    } else if main[0] == "array" {
        match at.get("items") {
            Some(items) => format!("array of {}", type_label(items, root)),
            None => "array".into(),
        }
    } else if main[0] == "object"
        && let Some(n) = name
    {
        n
    } else if main[0] == "string"
        && let Some(f) = at.get("format").and_then(Value::as_str)
    {
        format!("string, {f}")
    } else {
        main[0].clone()
    };
    if nullable { format!("{label} or null") } else { label }
}

/// Where the caret stands in a document's structure: the path to the object or list it is in,
/// whether at a key or a value, the key whose value is written, where the word being completed
/// starts (a byte on the caret's line) and whether it is inside a JSON string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Slot {
    pub path: Vec<String>,
    pub at_key: bool,
    pub key: Option<String>,
    pub from: usize,
    pub quoted: bool,
}

enum Frame {
    Object { key: Option<String>, value: bool },
    Array(usize),
}

/// The slot at byte `pos` of a JSON text, read by scanning the text before it, so a half-written
/// document works (`jsonSlot`). `from` is a byte of the text.
pub(super) fn json_slot(text: &str, pos: usize) -> Option<Slot> {
    let b = text.as_bytes();
    let mut stack: Vec<Frame> = Vec::new();
    let mut string: Option<usize> = None;
    let mut i = 0;
    while i < pos {
        let c = b[i];
        if let Some(start) = string {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                if let Some(Frame::Object { key, value: false }) = stack.last_mut() {
                    *key = serde_json::from_str(&text[start..=i]).ok();
                }
                string = None;
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => string = Some(i),
            b'{' => stack.push(Frame::Object {
                key: None,
                value: false,
            }),
            b'[' => stack.push(Frame::Array(0)),
            b'}' | b']' => {
                stack.pop();
            }
            b':' => {
                if let Some(Frame::Object { value, .. }) = stack.last_mut() {
                    *value = true;
                }
            }
            b',' => match stack.last_mut() {
                Some(Frame::Object { key, value }) => {
                    *value = false;
                    *key = None;
                }
                Some(Frame::Array(n)) => *n += 1,
                None => {}
            },
            _ => {}
        }
        i += 1;
    }
    let top = stack.last()?;
    let path: Vec<String> = stack[..stack.len() - 1]
        .iter()
        .map(|f| match f {
            Frame::Object { key, .. } => key.clone().unwrap_or_default(),
            Frame::Array(n) => n.to_string(),
        })
        .collect();
    let quoted = string.is_some();
    let from = match string {
        Some(s) => s + 1,
        None => {
            let word: usize = text[..pos]
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .map(char::len_utf8)
                .sum();
            pos - word
        }
    };
    Some(match top {
        Frame::Array(n) => Slot {
            path: [path, vec![n.to_string()]].concat(),
            at_key: false,
            key: None,
            from,
            quoted,
        },
        Frame::Object { value: false, .. } => Slot {
            path,
            at_key: true,
            key: None,
            from,
            quoted,
        },
        Frame::Object { key, value: true } => Slot {
            path,
            at_key: false,
            key: key.clone(),
            from,
            quoted,
        },
    })
}

/// A YAML line's dashes and key, each with the column it starts at, and where its content starts.
fn yaml_line(line: &str) -> (Vec<usize>, Option<(String, usize, bool)>, usize) {
    let mut dashes = Vec::new();
    let mut col = line.len() - line.trim_start_matches(' ').len();
    while line[col..].starts_with('-') && (line.len() == col + 1 || line[col + 1..].starts_with(' ')) {
        dashes.push(col);
        col += 1;
        col += line[col..].len() - line[col..].trim_start_matches(' ').len();
    }
    let rest = &line[col..];
    let key = super::read::key_colon(rest).map(|c| {
        let raw = rest[..c].trim_end();
        let name = if raw.starts_with('"') {
            serde_json::from_str(raw).unwrap_or_else(|_| raw.to_string())
        } else {
            raw.trim_matches('\'').to_string()
        };
        let after = rest[c + 1..].split(" #").next().unwrap_or("").trim();
        (name, col, after.is_empty())
    });
    (dashes, key, col)
}

fn items_before(lines: &[String], row: usize, col: usize) -> usize {
    let mut n = 0;
    for l in lines[..row].iter().rev() {
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        let (dashes, _, content) = yaml_line(l);
        let start = dashes.first().copied().unwrap_or(content);
        if start < col {
            break;
        }
        if dashes.first() == Some(&col) {
            n += 1;
        }
    }
    n
}

/// The slot at a place in YAML, read from the indentation of the lines above it (`yamlSlot`).
/// `from` is a byte on the caret's line.
pub(super) fn yaml_slot(lines: &[String], row: usize, col: usize) -> Slot {
    let before = &lines[row][..col];
    let (dashes, key, content) = yaml_line(before);
    let word: usize = before
        .chars()
        .rev()
        .take_while(|c| !c.is_whitespace() && *c != ':')
        .map(char::len_utf8)
        .sum();
    let from = col - word;
    let tail: Vec<String> = dashes
        .iter()
        .enumerate()
        .map(|(i, &d)| if i == 0 { items_before(lines, row, d) } else { 0 }.to_string())
        .collect();
    let mut target = dashes.first().copied().unwrap_or(content);
    let mut path: Vec<Vec<String>> = Vec::new();
    for r in (0..row).rev() {
        if target == 0 {
            break;
        }
        let above = &lines[r];
        if above.trim().is_empty() || above.trim_start().starts_with('#') {
            continue;
        }
        let (ds, k, _) = yaml_line(above);
        let mut found: Vec<String> = Vec::new();
        if let Some((name, c, open)) = k
            && c < target
            && open
        {
            found.insert(0, name);
            target = c;
        }
        for &d in ds.iter().rev() {
            if d < target {
                let n = if Some(&d) == ds.first() {
                    items_before(lines, r, d)
                } else {
                    0
                };
                found.insert(0, n.to_string());
                target = d;
            }
        }
        if !found.is_empty() {
            path.insert(0, found);
        }
    }
    let at: Vec<String> = path.into_iter().flatten().chain(tail).collect();
    match key {
        Some((name, c, _)) if col > c + name.len() => Slot {
            path: at,
            at_key: false,
            key: Some(name),
            from,
            quoted: false,
        },
        _ => Slot {
            path: at,
            at_key: true,
            key: None,
            from,
            quoted: false,
        },
    }
}

/// The address a document names its schema by (sokkel-ui's `namedSchema`): in YAML a
/// `# yaml-language-server: $schema=` line, else a top-level `$schema` key; in JSON the string of
/// a `"$schema"` key at the top.
pub(super) fn named(source: &str, json: bool) -> Option<String> {
    if !json {
        for line in source.lines() {
            if let Some(rest) = line.strip_prefix('#')
                && let Some(rest) = rest.trim_start().strip_prefix("yaml-language-server:")
                && let Some(address) = rest.trim_start().strip_prefix("$schema=")
                && let Some(address) = address.split_whitespace().next()
            {
                return Some(address.to_string());
            }
        }
        for line in source.lines() {
            let Some(rest) = ["$schema", "\"$schema\"", "'$schema'"]
                .iter()
                .find_map(|k| line.strip_prefix(k))
            else {
                continue;
            };
            let Some(rest) = rest.trim_start().strip_prefix(':') else {
                continue;
            };
            let rest = rest.trim_start();
            let rest = rest.strip_prefix(['"', '\'']).unwrap_or(rest);
            let end = rest
                .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '#'))
                .unwrap_or(rest.len());
            if end > 0 {
                return Some(rest[..end].to_string());
            }
        }
        return None;
    }
    let b = source.as_bytes();
    let mut depth = 0i32;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'"' => {
                let mut end = i + 1;
                while end < b.len() && b[end] != b'"' && b[end] != b'\n' {
                    end += if b[end] == b'\\' { 2 } else { 1 };
                }
                let end = if b.get(end) == Some(&b'"') {
                    end + 1
                } else {
                    end.min(b.len())
                };
                let name = &source[i..end];
                i = end;
                if depth != 1 || name != "\"$schema\"" {
                    continue;
                }
                let rest = source[end..].trim_start();
                if let Some(rest) = rest.strip_prefix(':') {
                    let rest = rest.trim_start();
                    if rest.starts_with('"')
                        && let Ok(Value::String(s)) = serde_json::Deserializer::from_str(rest)
                            .into_iter::<Value>()
                            .next()
                            .unwrap_or(Ok(Value::Null))
                    {
                        return Some(s);
                    }
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// A value written in YAML, a string quoted where a plain scalar would read as something else
/// by either version (`yes` is a boolean to YAML 1.1, `0o10` a number to 1.2).
pub(super) fn yaml_literal(v: &Value) -> String {
    use super::read::{YamlVersion, yaml_scalar};
    match v {
        Value::String(s) => {
            let plain = Value::String(s.clone());
            if yaml_scalar(s, YamlVersion::V1_2) == plain
                && yaml_scalar(s, YamlVersion::V1_1) == plain
                && !s.is_empty()
                && !s.starts_with([' ', '-', '[', '{', '&', '*', '!', '"', '\'', '#', '|', '>'])
                && !s.contains(": ")
                && !s.contains(" #")
            {
                s.clone()
            } else {
                literal(v)
            }
        }
        _ => literal(v),
    }
}

/// The keys already written in the JSON object around byte `pos`, the key being written left out
/// (`jsonKeys`).
pub(super) fn json_keys(text: &str, pos: usize) -> Vec<String> {
    let b = text.as_bytes();
    // Back to the object's opening brace.
    let mut depth = 0i32;
    let mut i = pos;
    let mut start = None;
    while i > 0 {
        i -= 1;
        match b[i] {
            b'}' | b']' => depth += 1,
            b'{' if depth == 0 => {
                start = Some(i);
                break;
            }
            b'[' if depth == 0 => return Vec::new(),
            b'{' | b'[' => depth -= 1,
            _ => {}
        }
    }
    let Some(start) = start else {
        return Vec::new();
    };
    let mut keys = Vec::new();
    let mut i = start + 1;
    let mut depth = 0;
    let mut expect_key = true;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let s = i;
                i += 1;
                while i < b.len() && b[i] != b'"' && b[i] != b'\n' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                let end = (i + 1).min(b.len());
                if depth == 0
                    && expect_key
                    && !(s < pos && pos <= end)
                    && let Ok(k) = serde_json::from_str::<String>(&text[s..end])
                {
                    keys.push(k);
                }
                expect_key = false;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' if depth == 0 => break,
            b'}' | b']' => depth -= 1,
            b',' if depth == 0 => expect_key = true,
            _ => {}
        }
        i += 1;
    }
    keys
}

/// The keys a YAML mapping holds beside row `row`, read from the lines whose keys stand at `col`
/// (`yamlKeys`).
pub(super) fn yaml_keys(lines: &[String], row: usize, col: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut scan = |r: usize| -> bool {
        let l = &lines[r];
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            return true;
        }
        let (ds, k, content) = yaml_line(l);
        let start = ds.first().copied().unwrap_or(content);
        if let Some((name, c, _)) = k
            && c == col
        {
            out.push(name);
            return ds.first().is_none_or(|d| *d >= col);
        }
        start > col
    };
    for r in (0..row).rev() {
        if !scan(r) {
            break;
        }
    }
    for r in row + 1..lines.len() {
        if !scan(r) {
            break;
        }
    }
    out
}

/// What the schema says of the key at byte `pos`: its span, its kind and its description.
pub(super) fn hover(schema: &Value, read: &Read, pos: usize) -> Option<((usize, usize), String, Option<String>)> {
    let (path, span): (&String, &Span) = read
        .spans
        .iter()
        .find(|(_, s)| s.key.is_some_and(|(a, b)| a <= pos && pos < b))?;
    let parts: Vec<String> = path
        .split('/')
        .skip(1)
        .map(|p| p.replace("~1", "/").replace("~0", "~"))
        .collect();
    let found = schemas_at(schema, &parts, schema, Some(&read.value));
    let typed = found.iter().find(|s| {
        ["type", "anyOf", "oneOf", "enum", "const", "properties"]
            .iter()
            .any(|k| s.get(k).is_some())
    });
    let described = found
        .iter()
        .find_map(|s| s.get("description").and_then(Value::as_str).map(String::from));
    if typed.is_none() && described.is_none() {
        return None;
    }
    let kind = type_label(typed.unwrap_or(&Value::Object(Default::default())), schema);
    Some((span.key?, kind, described))
}

/// A key's whole object as a snippet (`requiredSnippet`): each required key with its default, its
/// constant or first choice, or a field for the type it takes. The text, with each field's bytes;
/// `None` where the key's object requires nothing.
pub(super) fn required_snippet(
    name: &str,
    property: &Value,
    root: &Value,
    json: bool,
    column: usize,
    indent: usize,
) -> Option<(String, Vec<(usize, usize)>)> {
    let at = field_schema(property, root);
    let (main, _) = types(&at);
    let required: Vec<String> = at
        .get("required")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    if main != ["object"] || required.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut fields = Vec::new();
    let write = |v: &Value| if json { literal(v) } else { yaml_literal(v) };
    let value = |key: &str, out: &mut String, fields: &mut Vec<(usize, usize)>| {
        let p = at
            .get("properties")
            .and_then(|p| p.get(key))
            .map(|p| field_schema(p, root))
            .unwrap_or_default();
        let given = p
            .get("default")
            .or_else(|| p.get("const"))
            .or_else(|| p.get("enum").and_then(|e| e.get(0)))
            .cloned();
        let mut field = |out: &mut String, text: &str| {
            fields.push((out.len(), out.len() + text.len()));
            out.push_str(text);
        };
        if let Some(g) = given {
            field(out, &write(&g));
            return;
        }
        let (t, _) = types(&p);
        match t.first().map(String::as_str).filter(|_| t.len() == 1) {
            Some("string") if json => {
                out.push('"');
                field(out, "");
                out.push('"');
            }
            Some("number" | "integer") => field(out, "0"),
            Some("boolean") => field(out, "false"),
            Some("object") => {
                out.push('{');
                field(out, "");
                out.push('}');
            }
            Some("array") => {
                out.push('[');
                field(out, "");
                out.push(']');
            }
            Some("null") => out.push_str("null"),
            _ => field(out, ""),
        }
    };
    let pad = " ".repeat(indent);
    if json {
        out.push_str(&format!("{}: {{\n", literal(&Value::String(name.into()))));
        for (i, k) in required.iter().enumerate() {
            out.push_str(&format!("{pad}  {}: ", literal(&Value::String(k.clone()))));
            value(k, &mut out, &mut fields);
            out.push_str(if i + 1 < required.len() { ",\n" } else { "\n" });
        }
        out.push_str(&format!("{pad}}}"));
    } else {
        let inner = " ".repeat(column + 2);
        out.push_str(&format!("{name}:"));
        for k in &required {
            out.push_str(&format!("\n{inner}{k}: "));
            value(k, &mut out, &mut fields);
        }
    }
    Some((out, fields))
}

/// The keys or values a schema allows at a slot, each as an offer.
#[allow(clippy::too_many_arguments)]
pub(super) fn options(
    schema: &Value,
    json: bool,
    slot: &Slot,
    present: &[String],
    column: usize,
    indent: usize,
    doc: Option<&Value>,
    words: &CodeSchemaWords,
) -> Vec<super::complete::Offer> {
    use super::complete::Offer;
    let mut out = Vec::new();
    if slot.at_key {
        let mut seen: Vec<String> = present.to_vec();
        for each in schemas_at(schema, &slot.path, schema, doc) {
            for (name, property, required) in properties(&each) {
                if seen.contains(&name) {
                    continue;
                }
                seen.push(name.clone());
                let at = field_schema(&property, schema);
                let deprecated = at.get("deprecated").and_then(Value::as_bool) == Some(true);
                let mut o = Offer::new(&name);
                o.detail = Some(if deprecated {
                    words.deprecated.clone()
                } else {
                    type_label(&property, schema)
                });
                o.docs = at.get("description").and_then(Value::as_str).map(String::from);
                o.boost = if deprecated { -99 } else { i32::from(required) };
                let (t, _) = types(&at);
                let one = (t.len() == 1).then(|| t[0].as_str());
                if at.get("default").is_none()
                    && let Some((text, fields)) = required_snippet(&name, &property, schema, json, column, indent)
                {
                    o.insert = text;
                    o.fields = fields;
                } else if json {
                    let head = format!("{}: ", literal(&Value::String(name.clone())));
                    if let Some(d) = at.get("default") {
                        let v = literal(d);
                        o.select = Some((head.len(), head.len() + v.len()));
                        o.insert = head + &v;
                    } else {
                        let empty = match one {
                            Some("object") => Some("{}"),
                            Some("array") => Some("[]"),
                            Some("string") if at.get("enum").is_none() => Some("\"\""),
                            _ => None,
                        };
                        match empty {
                            Some(e) => {
                                o.select = Some((head.len() + 1, head.len() + 1));
                                o.insert = head + e;
                            }
                            None => o.insert = head,
                        }
                    }
                } else {
                    let head = format!("{name}:");
                    let pad = " ".repeat(column + 2);
                    if let Some(d) = at.get("default") {
                        let v = yaml_literal(d);
                        o.select = Some((head.len() + 1, head.len() + 1 + v.len()));
                        o.insert = format!("{head} {v}");
                    } else {
                        o.insert = match one {
                            Some("object") => format!("{head}\n{pad}"),
                            Some("array") => format!("{head}\n{pad}- "),
                            _ => format!("{head} "),
                        };
                    }
                }
                o.deprecated = deprecated;
                out.push(o);
            }
        }
        return out;
    }
    let mut path = slot.path.clone();
    if let Some(k) = &slot.key {
        path.push(k.clone());
    }
    let mut values: Vec<Value> = Vec::new();
    for each in schemas_at(schema, &path, schema, doc) {
        let found: Vec<Value> = if let Some(c) = each.get("const") {
            vec![c.clone()]
        } else if let Some(Value::Array(e)) = each.get("enum") {
            e.clone()
        } else if types(&each).0.iter().any(|t| t == "boolean") {
            vec![Value::Bool(true), Value::Bool(false)]
        } else {
            Vec::new()
        };
        for v in found {
            if !values.contains(&v) {
                values.push(v);
            }
        }
    }
    for v in values {
        let written = if json { literal(&v) } else { yaml_literal(&v) };
        let mut o = Offer::new(v.as_str().unwrap_or(&written));
        o.insert = written;
        o.kind = Some(super::complete::CompletionKind::Enum);
        out.push(o);
    }
    out
}
