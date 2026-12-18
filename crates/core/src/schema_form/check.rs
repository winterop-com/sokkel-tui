//! Checking a value against its schema, each issue at its field's pointer, said in the words of
//! sokkel-ui's `SCHEMA_ISSUE_WORDS`.
//!
//! sokkel-tui's checker reads the keywords a form's fields draw: `required`, `type`, `enum`,
//! `const`, `minimum`, `maximum` and their exclusive forms, `minLength`, `maxLength`, `minItems`,
//! `maxItems`, `uniqueItems`, `additionalProperties: false`, `deprecated`, and the formats
//! `email`, `date`, `date-time`, `time`, `uuid`, `ipv4`, `uri`, `uri-reference` and `regex`, and
//! `pattern` (proposal c81): read by
//! the `regex` crate, whose matching takes time linear in the text, so no pattern can stall a form
//! (sokkel-ui guards its backtracking engine by the text's length for the same end). A pattern the
//! engine cannot read (a look-around, a back-reference) leaves the value unchecked: one issue at
//! the root, said in the form's banner, and the form fails closed, as sokkel-ui's does when its
//! checker cannot compile a schema.

use super::read::{SchemaPath, field_schema, given, literal, pointer, properties, scalar_union, types};
use crate::text_field::{Issue, Tone};
use regex::Regex;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

/// ajv-formats' `uri` and `uri-reference` (RFC 3986, case ignored), an IP literal read as hex
/// digits, colons and dots between its brackets.
static URI: LazyLock<(Regex, Regex)> = LazyLock::new(|| {
    let pct = "%[0-9a-f]{2}";
    let made = |extra: &str, optional_scheme: bool| {
        let pchar = format!("(?:[a-z0-9\\-._~!$&'{extra}()*+,;=:@]|{pct})");
        let reg = format!("(?:[a-z0-9\\-._~!$&'{extra}()*+,;=]|{pct})*");
        let user = format!("(?:(?:[a-z0-9\\-._~!$&'()*+,;=:]|{pct})*@)?");
        let ip = "\\[(?:[0-9a-f:.]+|v[0-9a-f]+\\.[a-z0-9\\-._~!$&'()*+,;=:]+)\\]";
        let tail = format!("(?:[a-z0-9\\-._~!$&'{extra}()*+,;=:@/?]|{pct})*");
        let hier = format!(
            "(?:/?/{user}(?:{ip}|{reg})(?::\\d*)?(?:/{pchar}*)*|/(?:{pchar}+(?:/{pchar}*)*)?|{pchar}+(?:/{pchar}*)*)"
        );
        let scheme = if optional_scheme {
            "(?:[a-z][a-z0-9+\\-.]*:)?"
        } else {
            "(?:[a-z][a-z0-9+\\-.]*:)"
        };
        let hier = if optional_scheme { format!("{hier}?") } else { hier };
        Regex::new(&format!("(?i)^{scheme}{hier}(?:\\?{tail})?(?:#{tail})?$")).expect("the URI pattern reads")
    };
    (made("", false), made("\"", true))
});

thread_local! {
    static PATTERNS: RefCell<HashMap<String, Result<Regex, String>>> = RefCell::new(HashMap::new());
}

/// A schema's `pattern` read as a regular expression, or why it cannot be (the engine's last
/// line); each pattern is read once.
pub fn compiled(pattern: &str) -> Result<Regex, String> {
    PATTERNS.with(|p| {
        p.borrow_mut()
            .entry(pattern.to_string())
            .or_insert_with(|| {
                Regex::new(pattern).map_err(|e| {
                    let said = e.to_string();
                    let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(&said);
                    last.trim().trim_start_matches("error: ").to_string()
                })
            })
            .clone()
    })
}

/// Every `pattern` in a schema, its `$defs` and its branches, with whether each is read.
fn patterns(at: &Value, out: &mut Vec<String>) {
    match at {
        Value::Object(m) => {
            for (k, v) in m {
                if k == "pattern"
                    && let Some(p) = v.as_str()
                {
                    out.push(p.to_string());
                } else if k != "enum" && k != "const" && k != "default" && k != "examples" {
                    patterns(v, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| patterns(v, out)),
        _ => {}
    }
}

/// Whether a color field carries its alpha (`#rrggbbaa`): `x-alpha` says so, else a `pattern`
/// that takes eight hex digits.
pub fn color_alpha(at: &Value) -> bool {
    if let Some(a) = at.get("x-alpha").and_then(Value::as_bool) {
        return a;
    }
    at.get("pattern")
        .and_then(Value::as_str)
        .and_then(|p| compiled(p).ok())
        .is_some_and(|r| r.is_match("#00000000"))
}

/// The words an issue is said in, with sokkel-ui's English defaults. `{limit}`, `{count}`,
/// `{value}`, `{type}`, `{format}` and `{property}` are written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaIssueWords {
    pub choose: String,
    pub enter: String,
    pub whole_number: String,
    pub number: String,
    pub r#type: String,
    pub one_of: String,
    pub must: String,
    pub at_least: String,
    pub more_than: String,
    pub at_most: String,
    pub less_than: String,
    pub min_length: crate::text::Plural,
    pub max_length: crate::text::Plural,
    pub min_items: crate::text::Plural,
    pub max_items: crate::text::Plural,
    pub format: String,
    pub email: (String, String),
    pub date: (String, String),
    pub date_time: (String, String),
    pub time: (String, String),
    pub uuid: (String, String),
    pub ipv4: (String, String),
    pub unique: String,
    pub deprecated: (String, String),
    pub additional: String,
    /// A string not in its pattern's form; the detail names the pattern (`{pattern}`) where the
    /// field has no description to say it.
    pub pattern: (String, String),
    /// The value cannot be checked (a pattern the engine cannot read): said in the banner, the
    /// reason its detail.
    pub unchecked: String,
    /// A map's key given twice.
    pub repeated_key: String,
}

impl Default for SchemaIssueWords {
    fn default() -> SchemaIssueWords {
        use crate::text::Plural;
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        SchemaIssueWords {
            choose: "Choose a value".into(),
            enter: "Enter a value".into(),
            whole_number: "Enter a whole number".into(),
            number: "Enter a number".into(),
            r#type: "Enter a value of type {type}".into(),
            one_of: "Choose one of the values".into(),
            must: "Must be {value}".into(),
            at_least: "Must be at least {limit}".into(),
            more_than: "Must be more than {limit}".into(),
            at_most: "Must be at most {limit}".into(),
            less_than: "Must be less than {limit}".into(),
            min_length: Plural::new("Use at least {count} character", "Use at least {count} characters"),
            max_length: Plural::new("Use at most {count} character", "Use at most {count} characters"),
            min_items: Plural::new("Add at least {count} item", "Add at least {count} items"),
            max_items: Plural::new("Keep at most {count} item", "Keep at most {count} items"),
            format: "Enter a value in the {format} format".into(),
            email: pair("Enter an email address", "As in ada@example.org."),
            date: pair("Enter a date", "As in 2026-11-05."),
            date_time: pair("Enter a date and time", "As in 2026-11-05T09:30:00Z."),
            time: pair("Enter a time", "As in 09:30:00."),
            uuid: pair("Enter a UUID", "As in 0b6f4c1e-2f6a-4c9e-9d3b-6f1d2e8a7c55."),
            ipv4: pair("Enter an IPv4 address", "As in 192.0.2.10."),
            unique: "Each value only once".into(),
            deprecated: pair("Deprecated", "Still accepted, and may be removed in a later version."),
            additional: "No field {property} is allowed here".into(),
            pattern: pair("Not in the expected form", "It must match {pattern}."),
            unchecked: "The values cannot be checked, so the form cannot be sent".into(),
            repeated_key: "Each key only once".into(),
        }
    }
}

/// One thing the schema finds wrong, at a field.
#[derive(Debug, Clone, PartialEq)]
pub struct SchemaIssue {
    /// The field's pointer (`/retry/attempts`).
    pub at: String,
    pub tone: Tone,
    pub text: String,
    pub detail: Option<String>,
    /// The value that puts it right, where it is plain (a bound passed).
    pub fix: Option<Value>,
    /// The field was required and is missing: said only once the form is submitted.
    pub missing: bool,
}

impl SchemaIssue {
    /// As a field's issue, its fix an action (`Use 30`) in `use_words`.
    pub fn issue(&self, use_words: &str) -> Issue {
        let mut i = match self.tone {
            Tone::Critical => Issue::critical(self.text.clone()),
            Tone::Warning => Issue::warning(self.text.clone()),
        };
        if let Some(d) = &self.detail {
            i = i.detail(d.clone());
        }
        if let Some(fix) = &self.fix {
            let shown = fix.as_str().map_or_else(|| write(fix), String::from);
            i = i.action(use_words.replace("{fix}", &shown));
        }
        i
    }
}

fn write(v: &Value) -> String {
    match v.as_f64() {
        Some(n) => crate::number_field::write_number(n),
        None => literal(v),
    }
}

/// A limit written as en-US writes it: its thousands apart.
pub(crate) fn limit(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        let s = crate::chat::thousands(n.abs() as u64);
        if n < 0.0 { format!("-{s}") } else { s }
    } else {
        crate::number_field::write_number(n)
    }
}

pub(crate) fn type_fits(t: &str, v: &Value) -> bool {
    match t {
        "string" => v.is_string(),
        "number" => v.is_number(),
        "integer" => v.as_f64().is_some_and(|n| n.fract() == 0.0),
        "boolean" => v.is_boolean(),
        "object" => v.is_object(),
        "array" => v.is_array(),
        "null" => v.is_null(),
        _ => true,
    }
}

fn digits(s: &str, n: usize) -> bool {
    s.len() == n && s.chars().all(|c| c.is_ascii_digit())
}

fn is_date(s: &str) -> bool {
    let p: Vec<&str> = s.split('-').collect();
    p.len() == 3
        && digits(p[0], 4)
        && digits(p[1], 2)
        && digits(p[2], 2)
        && (1..=12).contains(&p[1].parse::<u32>().unwrap_or(0))
        && (1..=31).contains(&p[2].parse::<u32>().unwrap_or(0))
}

fn is_time(s: &str) -> bool {
    let s = s.trim_end_matches('Z');
    let s = s.split(['+', '-']).next().unwrap_or(s);
    let s = s.split('.').next().unwrap_or(s);
    let p: Vec<&str> = s.split(':').collect();
    p.len() == 3
        && p.iter().all(|x| digits(x, 2))
        && p[0].parse::<u32>().is_ok_and(|h| h < 24)
        && p[1].parse::<u32>().is_ok_and(|m| m < 60)
        && p[2].parse::<u32>().is_ok_and(|s| s < 61)
}

/// Whether a string is in a format the form knows; one it does not know passes.
pub(crate) fn format_fits(format: &str, s: &str) -> bool {
    match format {
        "email" => s.split_once('@').is_some_and(|(a, b)| {
            !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.') && !s.contains(' ')
        }),
        "date" => is_date(s),
        "time" => is_time(s),
        "date-time" => s.split_once(['T', 't']).is_some_and(|(d, t)| is_date(d) && is_time(t)),
        "uuid" => {
            let p: Vec<&str> = s.split('-').collect();
            p.len() == 5
                && [8, 4, 4, 4, 12]
                    .iter()
                    .zip(&p)
                    .all(|(n, x)| x.len() == *n && x.chars().all(|c| c.is_ascii_hexdigit()))
        }
        "uri" => (s.contains('/') || s.contains(':')) && URI.0.is_match(s),
        "uri-reference" => URI.1.is_match(s),
        // ajv-formats' `regex`: no `\Z`, and read as ECMAScript reads a pattern (look-arounds and
        // back-references included).
        "regex" => {
            !s.as_bytes()
                .windows(3)
                .any(|w| w[0] != b'\\' && w[1] == b'\\' && w[2] == b'Z')
                && fancy_regex::Regex::new(s).is_ok()
        }
        "ipv4" => {
            let p: Vec<&str> = s.split('.').collect();
            p.len() == 4
                && p.iter()
                    .all(|x| !x.is_empty() && x.len() <= 3 && x.parse::<u16>().is_ok_and(|n| n < 256))
        }
        _ => true,
    }
}

struct Checker<'w> {
    root: Value,
    words: &'w SchemaIssueWords,
    out: Vec<SchemaIssue>,
}

impl Checker<'_> {
    fn put(&mut self, path: &SchemaPath, tone: Tone, text: String, detail: Option<String>, fix: Option<Value>) {
        self.out.push(SchemaIssue {
            at: pointer(path),
            tone,
            text,
            detail,
            fix,
            missing: false,
        });
    }

    fn check(&mut self, schema: &Value, value: &Value, path: &mut SchemaPath) {
        let at = field_schema(schema, &self.root);
        let w = self.words;
        if value.is_null() || value.as_str() == Some("") {
            return;
        }
        if at.get("deprecated").and_then(Value::as_bool) == Some(true) {
            let (t, d) = &w.deprecated;
            self.put(path, Tone::Warning, t.clone(), Some(d.clone()), None);
        }
        if let Some(kinds) = scalar_union(&at, &self.root)
            && !kinds.iter().any(|t| type_fits(t, value))
        {
            let text = w.r#type.replace("{type}", &kinds.join(" or "));
            self.put(path, Tone::Critical, text, None, None);
            return;
        }
        let (main, _) = types(&at);
        if !main.is_empty() && !main.iter().any(|t| type_fits(t, value)) {
            let text = match main[0].as_str() {
                "integer" => w.whole_number.clone(),
                "number" => w.number.clone(),
                t => w.r#type.replace("{type}", t),
            };
            self.put(path, Tone::Critical, text, None, None);
            return;
        }
        if let Some(Value::Array(list)) = at.get("enum")
            && !list.contains(value)
        {
            let detail = list.iter().map(literal).collect::<Vec<_>>().join(", ");
            self.put(path, Tone::Critical, w.one_of.clone(), Some(detail), None);
        }
        if let Some(c) = at.get("const")
            && c != value
        {
            self.put(path, Tone::Critical, w.must.replace("{value}", &literal(c)), None, None);
        }
        if let Some(n) = value.as_f64() {
            let num = |k: &str| at.get(k).and_then(Value::as_f64);
            if let Some(m) = num("minimum")
                && n < m
            {
                let fix = super::read::number_value(m, false);
                self.put(
                    path,
                    Tone::Critical,
                    w.at_least.replace("{limit}", &limit(m)),
                    None,
                    Some(fix),
                );
            }
            if let Some(m) = num("exclusiveMinimum")
                && n <= m
            {
                self.put(
                    path,
                    Tone::Critical,
                    w.more_than.replace("{limit}", &limit(m)),
                    None,
                    None,
                );
            }
            if let Some(m) = num("maximum")
                && n > m
            {
                let fix = super::read::number_value(m, false);
                self.put(
                    path,
                    Tone::Critical,
                    w.at_most.replace("{limit}", &limit(m)),
                    None,
                    Some(fix),
                );
            }
            if let Some(m) = num("exclusiveMaximum")
                && n >= m
            {
                self.put(
                    path,
                    Tone::Critical,
                    w.less_than.replace("{limit}", &limit(m)),
                    None,
                    None,
                );
            }
        }
        if let Some(s) = value.as_str() {
            let count = s.chars().count();
            let len = |k: &str| at.get(k).and_then(Value::as_u64).map(|n| n as usize);
            if let Some(m) = len("minLength")
                && count < m
            {
                self.put(path, Tone::Critical, w.min_length.say(m), None, None);
            }
            if let Some(m) = len("maxLength")
                && count > m
            {
                let cut: String = s.chars().take(m).collect();
                self.put(
                    path,
                    Tone::Critical,
                    w.max_length.say(m),
                    None,
                    Some(Value::String(cut)),
                );
            }
            if let Some(f) = at.get("format").and_then(Value::as_str)
                && !format_fits(f, s)
            {
                let (text, detail) = match f {
                    "email" => w.email.clone(),
                    "date" => w.date.clone(),
                    "date-time" => w.date_time.clone(),
                    "time" => w.time.clone(),
                    "uuid" => w.uuid.clone(),
                    "ipv4" => w.ipv4.clone(),
                    _ => (w.format.replace("{format}", f), String::new()),
                };
                self.put(path, Tone::Critical, text, (!detail.is_empty()).then_some(detail), None);
            } else if let Some(p) = at.get("pattern").and_then(Value::as_str)
                && compiled(p).is_ok_and(|r| !r.is_match(s))
            {
                // Said once: a failed format says it before the pattern does.
                let (text, detail) = &w.pattern;
                let detail = at
                    .get("description")
                    .and_then(Value::as_str)
                    .map_or_else(|| detail.replace("{pattern}", p), String::from);
                self.put(path, Tone::Critical, text.clone(), Some(detail), None);
            }
        }
        if let Some(list) = value.as_array() {
            let len = |k: &str| at.get(k).and_then(Value::as_u64).map(|n| n as usize);
            if let Some(m) = len("minItems")
                && list.len() < m
            {
                self.put(path, Tone::Critical, w.min_items.say(m), None, None);
            }
            if let Some(m) = len("maxItems")
                && list.len() > m
            {
                self.put(path, Tone::Critical, w.max_items.say(m), None, None);
            }
            if at.get("uniqueItems").and_then(Value::as_bool) == Some(true)
                && list.iter().enumerate().any(|(i, a)| list[..i].contains(a))
            {
                self.put(path, Tone::Critical, w.unique.clone(), None, None);
            }
            if let Some(items) = at.get("items").filter(|i| i.is_object()) {
                for (i, item) in list.iter().enumerate() {
                    path.push(i.to_string());
                    self.check(items, item, path);
                    path.pop();
                }
            }
        }
        if let Some(map) = value.as_object() {
            for (k, s, required) in properties(&at) {
                path.push(k.clone());
                match map.get(&k) {
                    Some(v) if given(Some(v)) => self.check(&s, v, path),
                    _ if required => {
                        let s = field_schema(&s, &self.root);
                        let text = if s.get("enum").is_some() { &w.choose } else { &w.enter };
                        self.out.push(SchemaIssue {
                            at: pointer(path),
                            tone: Tone::Critical,
                            text: text.clone(),
                            detail: None,
                            fix: None,
                            missing: true,
                        });
                    }
                    _ => {}
                }
                path.pop();
            }
            if let Some(extra) = at.get("additionalProperties").filter(|a| a.is_object()) {
                let known = at.get("properties").and_then(Value::as_object);
                for (k, v) in map {
                    if !known.is_some_and(|p| p.contains_key(k)) && given(Some(v)) {
                        path.push(k.clone());
                        self.check(extra, v, path);
                        path.pop();
                    }
                }
            }
            if at.get("additionalProperties") == Some(&Value::Bool(false)) {
                let known = at.get("properties").and_then(Value::as_object);
                for k in map.keys() {
                    if !known.is_some_and(|p| p.contains_key(k)) {
                        let text = w.additional.replace("{property}", k);
                        self.put(path, Tone::Critical, text, None, None);
                    }
                }
            }
        }
    }
}

/// Everything the schema finds wrong with the value, each at its field's pointer, in the order of
/// the schema's fields. Empty strings are read as absent, the way a form leaves a cleared field.
pub fn schema_issues(schema: &Value, value: &Value, words: &SchemaIssueWords) -> Vec<SchemaIssue> {
    let mut found = Vec::new();
    patterns(schema, &mut found);
    if let Some(reason) = found
        .iter()
        .find_map(|p| compiled(p).err().map(|e| format!("{p}: {e}")))
    {
        return vec![SchemaIssue {
            at: String::new(),
            tone: Tone::Critical,
            text: words.unchecked.clone(),
            detail: Some(reason),
            fix: None,
            missing: false,
        }];
    }
    let mut c = Checker {
        root: schema.clone(),
        words,
        out: Vec::new(),
    };
    c.check(schema, value, &mut Vec::new());
    c.out
}

#[cfg(test)]
mod tests {
    use super::format_fits;

    #[test]
    fn uris_are_read_as_ajv_formats_reads_them() {
        for s in [
            "https://example.org/jobs/nightly-export?run=4#log",
            "urn:isbn:0451450523",
            "mailto:ada@example.org",
            "HTTP://[::1]:8080/",
            "https://json-schema.org/draft/2020-12/schema",
        ] {
            assert!(format_fits("uri", s), "{s}");
            assert!(format_fits("uri-reference", s), "{s}");
        }
        for s in ["example.org/jobs", "/jobs/sync-inventory", "#/$defs/run", "", "?q=1"] {
            assert!(!format_fits("uri", s), "{s}");
            assert!(format_fits("uri-reference", s), "{s}");
        }
        for s in ["https://example.org/a b", "https://example.org/%zz", "a b"] {
            assert!(!format_fits("uri", s), "{s}");
            assert!(!format_fits("uri-reference", s), "{s}");
        }
    }

    #[test]
    fn a_regex_is_one_ecmascript_reads() {
        assert!(format_fits("regex", "^[a-z]+(?=-)"));
        assert!(format_fits("regex", "(a)\\1"));
        assert!(!format_fits("regex", "("));
        assert!(!format_fits("regex", "a\\Z"));
    }
}
