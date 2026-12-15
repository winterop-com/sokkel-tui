//! A JSON or YAML document read into a value, with where each value is written (sokkel-ui's
//! `readDocument`): each value's bytes and its key's, by its JSON Pointer, and where the text stops
//! being the language when it does. JSON is read whole. YAML is read as the block and flow
//! collections, plain, quoted and block scalars, anchors and aliases, tags (read past, as the web
//! reads the value under one), explicit `?` keys and a stream's documents, each with its own
//! places, that a document of settings is written in; its plain scalars by YAML 1.2's core schema
//! or YAML 1.1's ([`YamlVersion`]). What this reader does not know is where the text stops being
//! YAML.

use crate::schema_form::read::pointer;
use serde_json::{Map, Number, Value};
use std::collections::HashMap;

/// Where a value is written, and its key when it has one: byte offsets into the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub from: usize,
    pub to: usize,
    pub key: Option<(usize, usize)>,
}

/// A document read: its value and the spans of its values by pointer; a YAML stream of more than
/// one document gives each, the first included, with its own spans.
#[derive(Debug, Clone, Default)]
pub(crate) struct Read {
    pub value: Value,
    pub spans: HashMap<String, Span>,
    pub documents: Option<Vec<(Value, HashMap<String, Span>)>>,
}

impl Read {
    /// Each document with its spans: the one, or each of a stream's.
    pub(crate) fn each(&self) -> Vec<(&Value, &HashMap<String, Span>)> {
        match &self.documents {
            Some(all) => all.iter().map(|(v, s)| (v, s)).collect(),
            None => vec![(&self.value, &self.spans)],
        }
    }
}

/// The YAML version a plain scalar is read by (`yamlVersion`): 1.2's core schema, or 1.1's types
/// as a YAML 1.1 server reads them (yes, no, on and off as booleans, `010` as octal, `0b101` as
/// binary, `1_000` as a thousand, `1:30` as ninety).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YamlVersion {
    #[default]
    V1_2,
    V1_1,
}

/// Where the text stops being the language: its bytes.
pub(crate) type Broken = (usize, usize);

/// A JSON document read.
pub(crate) fn json(text: &str) -> Result<Read, Broken> {
    let mut p = Json {
        s: text.as_bytes(),
        text,
        at: 0,
        spans: HashMap::new(),
    };
    p.space();
    let mut path = Vec::new();
    let value = p.value(&mut path, None)?;
    p.space();
    if p.at < p.s.len() {
        return Err(p.broken());
    }
    Ok(Read {
        value,
        spans: p.spans,
        documents: None,
    })
}

struct Json<'t> {
    s: &'t [u8],
    text: &'t str,
    at: usize,
    spans: HashMap<String, Span>,
}

impl Json<'_> {
    fn space(&mut self) {
        while self.at < self.s.len() && matches!(self.s[self.at], b' ' | b'\t' | b'\n' | b'\r') {
            self.at += 1;
        }
    }

    /// The bytes that break the text: the character at the reader, or the end.
    fn broken(&self) -> Broken {
        let to = self.text[self.at.min(self.text.len())..]
            .chars()
            .next()
            .map_or(self.at, |c| self.at + c.len_utf8());
        (self.at.min(self.text.len()), to)
    }

    fn value(&mut self, path: &mut Vec<String>, key: Option<(usize, usize)>) -> Result<Value, Broken> {
        let from = self.at;
        let v = match self.s.get(self.at) {
            Some(b'{') => {
                self.at += 1;
                let mut map = Map::new();
                self.space();
                if self.s.get(self.at) == Some(&b'}') {
                    self.at += 1;
                } else {
                    loop {
                        self.space();
                        if self.s.get(self.at) != Some(&b'"') {
                            return Err(self.broken());
                        }
                        let ks = self.at;
                        let k = self.string()?;
                        let kspan = (ks, self.at);
                        self.space();
                        if self.s.get(self.at) != Some(&b':') {
                            return Err(self.broken());
                        }
                        self.at += 1;
                        self.space();
                        path.push(k.clone());
                        let v = self.value(path, Some(kspan))?;
                        path.pop();
                        map.insert(k, v);
                        self.space();
                        match self.s.get(self.at) {
                            Some(b',') => self.at += 1,
                            Some(b'}') => {
                                self.at += 1;
                                break;
                            }
                            _ => return Err(self.broken()),
                        }
                    }
                }
                Value::Object(map)
            }
            Some(b'[') => {
                self.at += 1;
                let mut list = Vec::new();
                self.space();
                if self.s.get(self.at) == Some(&b']') {
                    self.at += 1;
                } else {
                    loop {
                        self.space();
                        path.push(list.len().to_string());
                        let v = self.value(path, None)?;
                        path.pop();
                        list.push(v);
                        self.space();
                        match self.s.get(self.at) {
                            Some(b',') => self.at += 1,
                            Some(b']') => {
                                self.at += 1;
                                break;
                            }
                            _ => return Err(self.broken()),
                        }
                    }
                }
                Value::Array(list)
            }
            Some(b'"') => Value::String(self.string()?),
            Some(c) if c.is_ascii_digit() || *c == b'-' => {
                let start = self.at;
                self.at += 1;
                while self.at < self.s.len()
                    && matches!(self.s[self.at], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
                {
                    self.at += 1;
                }
                let word = &self.text[start..self.at];
                match serde_json::from_str::<Number>(word) {
                    Ok(n) => Value::Number(n),
                    Err(_) => {
                        self.at = start;
                        return Err(self.broken());
                    }
                }
            }
            _ => {
                let rest = &self.text[self.at..];
                let (v, n) = if rest.starts_with("true") {
                    (Value::Bool(true), 4)
                } else if rest.starts_with("false") {
                    (Value::Bool(false), 5)
                } else if rest.starts_with("null") {
                    (Value::Null, 4)
                } else {
                    return Err(self.broken());
                };
                self.at += n;
                v
            }
        };
        self.spans.insert(pointer(path), Span { from, to: self.at, key });
        Ok(v)
    }

    fn string(&mut self) -> Result<String, Broken> {
        let start = self.at;
        self.at += 1;
        while self.at < self.s.len() {
            match self.s[self.at] {
                b'\\' => self.at += 2,
                b'"' => {
                    self.at += 1;
                    return serde_json::from_str(&self.text[start..self.at]).map_err(|_| (start, self.at));
                }
                b'\n' => break,
                _ => self.at += 1,
            }
        }
        self.at = self.at.min(self.s.len());
        Err(self.broken())
    }
}

/// A plain YAML scalar as YAML 1.2's core schema reads it, or YAML 1.1's: null, a boolean, a
/// number, else the string.
pub(crate) fn yaml_scalar(plain: &str, version: YamlVersion) -> Value {
    if matches!(plain, "" | "~" | "null" | "Null" | "NULL") {
        return Value::Null;
    }
    if version == YamlVersion::V1_1 {
        return yaml11(plain);
    }
    match plain {
        "true" | "True" | "TRUE" => return Value::Bool(true),
        "false" | "False" | "FALSE" => return Value::Bool(false),
        _ => {}
    }
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let unsigned = plain.trim_start_matches(['-', '+']);
    if plain.len() - unsigned.len() <= 1
        && digits(unsigned)
        && let Ok(n) = plain.trim_start_matches('+').parse::<i64>()
    {
        return Value::from(n);
    }
    if let Some(hex) = plain.strip_prefix("0x")
        && let Ok(n) = i64::from_str_radix(hex, 16)
    {
        return Value::from(n);
    }
    if let Some(oct) = plain.strip_prefix("0o")
        && let Ok(n) = i64::from_str_radix(oct, 8)
    {
        return Value::from(n);
    }
    let float = {
        let (mant, exp) = match unsigned.find(['e', 'E']) {
            Some(i) => (&unsigned[..i], Some(&unsigned[i + 1..])),
            None => (unsigned, None),
        };
        let mant_ok = match mant.split_once('.') {
            Some((a, b)) => {
                (a.is_empty() || digits(a)) && (b.is_empty() || digits(b)) && !(a.is_empty() && b.is_empty())
            }
            None => digits(mant),
        };
        let exp_ok = exp.is_none_or(|e| digits(e.trim_start_matches(['-', '+'])));
        plain.len() - unsigned.len() <= 1 && mant_ok && exp_ok
    };
    if float
        && let Ok(n) = plain.parse::<f64>()
        && let Some(n) = Number::from_f64(n)
    {
        return Value::Number(n);
    }
    Value::String(plain.to_string())
}

/// A number written as a JSON number: whole where it is whole and fits, else a float.
fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 {
        Value::from(n as i64)
    } else {
        Number::from_f64(n).map_or(Value::Null, Value::Number)
    }
}

/// Whether a plain scalar is written as a pattern says, each pattern read once.
fn fits(pattern: &'static str, plain: &str) -> bool {
    use std::sync::{LazyLock, Mutex};
    static READ: LazyLock<Mutex<HashMap<&'static str, regex::Regex>>> = LazyLock::new(Default::default);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    read.entry(pattern)
        .or_insert_with(|| regex::Regex::new(pattern).expect("a YAML 1.1 pattern"))
        .is_match(plain)
}

/// A plain scalar, not null, as YAML 1.1's types read it; an underscore in a number is only a
/// separator (sokkel-ui's `yaml11Scalar`).
fn yaml11(plain: &str) -> Value {
    if matches!(
        plain,
        "y" | "Y" | "yes" | "Yes" | "YES" | "on" | "On" | "ON" | "true" | "True" | "TRUE"
    ) {
        return Value::Bool(true);
    }
    if matches!(
        plain,
        "n" | "N" | "no" | "No" | "NO" | "off" | "Off" | "OFF" | "false" | "False" | "FALSE"
    ) {
        return Value::Bool(false);
    }
    let sign = if plain.starts_with('-') { -1.0 } else { 1.0 };
    let digits = plain.trim_start_matches(['-', '+']);
    let digits = if plain.len() - digits.len() <= 1 { digits } else { plain };
    let digits = digits.replace('_', "");
    let radix = |d: &str, r: u32| i64::from_str_radix(d, r).ok().map(|n| number(sign * n as f64));
    if fits(r"^[-+]?0b[01_]+$", plain)
        && let Some(v) = radix(&digits[2..], 2)
    {
        return v;
    }
    if fits(r"^[-+]?0x[0-9a-fA-F_]+$", plain)
        && let Some(v) = radix(&digits[2..], 16)
    {
        return v;
    }
    if fits(r"^[-+]?0[0-7_]+$", plain)
        && let Some(v) = radix(&digits, 8)
    {
        return v;
    }
    if fits(r"^[-+]?(?:0|[1-9][\d_]*)$", plain)
        && let Ok(n) = digits.parse::<f64>()
    {
        return number(sign * n);
    }
    // Sexagesimal, base 60: 1:30 is 90, and 1:30.5 is 90.5.
    if fits(r"^[-+]?[1-9][\d_]*(?::[0-5]?\d)+$", plain) || fits(r"^[-+]?\d[\d_]*(?::[0-5]?\d)+\.[\d_]*$", plain) {
        let n = digits
            .split(':')
            .try_fold(0.0, |sum, part| part.parse::<f64>().map(|p| sum * 60.0 + p));
        if let Ok(n) = n {
            return number(sign * n);
        }
    }
    if fits(r"^[-+]?(?:\d[\d_]*\.[\d_]*|\.\d[\d_]*)(?:[eE][-+]?\d+)?$", plain)
        && let Ok(n) = digits.parse::<f64>()
    {
        return Number::from_f64(sign * n).map_or(Value::Null, Value::Number);
    }
    // Infinity and not a number have no JSON form: they stay the words they are.
    Value::String(plain.to_string())
}

/// A row that opens an explicit key: `?` alone or before a space.
fn explicit(text: &str) -> bool {
    text == "?" || text.starts_with("? ")
}

/// A row that ends a document: `---` starting the next or `...` ending this one.
fn marker(line: &str) -> bool {
    let t = line.trim_end();
    t == "---" || t == "..." || t.starts_with("--- ") || t.starts_with("... ")
}

/// A YAML stream read, as far as this reader knows YAML: its first document as the value, and
/// with more than one, each document with its own spans.
pub(crate) fn yaml(text: &str, version: YamlVersion) -> Result<Read, Broken> {
    let mut starts = Vec::new();
    let mut at = 0;
    let mut lines = Vec::new();
    for line in text.split('\n') {
        starts.push(at);
        at += line.len() + 1;
        lines.push(line);
    }
    let mut y = Yaml {
        lines: &lines,
        starts: &starts,
        spans: HashMap::new(),
        anchors: HashMap::new(),
        row: 0,
        version,
    };
    let mut documents = Vec::new();
    loop {
        y.skip();
        // Directives (`%YAML 1.2`) stand before a document's `---`.
        let mut directives = false;
        while y.row < lines.len() && lines[y.row].starts_with('%') {
            directives = true;
            y.row += 1;
            y.skip();
        }
        if y.row >= lines.len() {
            if directives {
                return Err(y.line_broken(y.row - 1));
            }
            break;
        }
        y.spans = HashMap::new();
        y.anchors = HashMap::new();
        let line = lines[y.row].trim_end();
        let mut started = false;
        let value = if line == "..." {
            y.row += 1;
            continue;
        } else if let Some(rest) = line.strip_prefix("---") {
            // A document's start, and what follows it on the row.
            started = true;
            let rest = rest.trim_start();
            let row = y.row;
            y.row += 1;
            let content = uncommented(rest);
            if content.is_empty() || y.props_only(content) {
                y.document()?
            } else if matches!(content, "|" | ">" | "|-" | ">-" | "|+" | ">+") {
                let at = starts[row] + (line.len() - rest.len());
                y.block_scalar(content, at, None, &[], None, starts[row] + line.len())?
            } else {
                let at = starts[row] + (line.len() - rest.len());
                y.inline(content, at, &mut Vec::new(), None, row)?
            }
        } else if directives {
            return Err(y.line_broken(y.row));
        } else {
            y.document()?
        };
        let _ = started;
        documents.push((value, std::mem::take(&mut y.spans)));
        y.skip();
        if y.row >= lines.len() {
            break;
        }
        if !marker(lines[y.row]) {
            return Err(y.line_broken(y.row));
        }
    }
    let mut first = documents.first().cloned().unwrap_or_default();
    if documents.len() > 1 {
        Ok(Read {
            value: std::mem::take(&mut first.0),
            spans: std::mem::take(&mut first.1),
            documents: Some(documents),
        })
    } else {
        Ok(Read {
            value: first.0,
            spans: first.1,
            documents: None,
        })
    }
}

struct Yaml<'l> {
    lines: &'l [&'l str],
    starts: &'l [usize],
    spans: HashMap<String, Span>,
    anchors: HashMap<String, Value>,
    row: usize,
    version: YamlVersion,
}

/// A line's content without its comment: a `#` at its start or after a space, outside quotes.
fn uncommented(line: &str) -> &str {
    let b = line.as_bytes();
    let mut quote = None;
    for (i, &c) in b.iter().enumerate() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if c == b'#' && (i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t') => {
                return line[..i].trim_end();
            }
            None => {}
        }
    }
    line.trim_end()
}

/// Where a key's colon stands in a line's content from `col`: a `:` followed by a space or the
/// line's end, outside quotes and brackets.
pub(super) fn key_colon(content: &str) -> Option<usize> {
    let b = content.as_bytes();
    if matches!(b.first(), Some(b'[' | b'{')) {
        return None;
    }
    let mut quote = None;
    for (i, &c) in b.iter().enumerate() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if (c == b'"' || c == b'\'') && i == 0 => quote = Some(c),
            None if c == b':' && (i + 1 == b.len() || b[i + 1] == b' ') => return Some(i),
            None => {}
        }
    }
    None
}

impl Yaml<'_> {
    fn indent(&self, row: usize) -> usize {
        let l = self.lines[row];
        l.len() - l.trim_start_matches(' ').len()
    }

    fn blank(&self, row: usize) -> bool {
        uncommented(self.lines[row]).trim().is_empty()
    }

    /// Past blank and comment lines.
    fn skip(&mut self) {
        while self.row < self.lines.len() && self.blank(self.row) {
            self.row += 1;
        }
    }

    fn line_broken(&self, row: usize) -> Broken {
        let l = self.lines[row];
        let i = self.indent(row);
        (self.starts[row] + i, self.starts[row] + l.len().max(i + 1))
    }

    fn put(&mut self, path: &[String], from: usize, to: usize, key: Option<(usize, usize)>) {
        self.spans.insert(pointer(path), Span { from, to, key });
    }

    /// Past the document: the stream's end, or a row that starts or ends a document.
    fn ended(&self) -> bool {
        self.row >= self.lines.len() || marker(self.lines[self.row])
    }

    /// A document's node from the current row, null where it holds none.
    fn document(&mut self) -> Result<Value, Broken> {
        self.skip();
        if self.ended() {
            return Ok(Value::Null);
        }
        let indent = self.indent(self.row);
        self.block(indent, &mut Vec::new(), None)
    }

    /// Whether a value's text is its properties alone: tags and anchors, the node on the rows
    /// under it.
    fn props_only(&self, text: &str) -> bool {
        !text.is_empty()
            && text
                .split_whitespace()
                .all(|w| w.starts_with('!') || w.starts_with('&'))
    }

    /// A value's properties (tags, read past as the web reads the value under one, and its
    /// anchor) and the text after them.
    fn props<'t>(&self, text: &'t str) -> (Option<String>, &'t str) {
        let mut text = text;
        let mut anchor = None;
        while let Some(c) = text.chars().next().filter(|c| *c == '&' || *c == '!') {
            let end = text.find(' ').unwrap_or(text.len());
            if c == '&' {
                anchor = Some(text[1..end].to_string());
            }
            text = text[end..].trim_start();
        }
        (anchor, text)
    }

    /// The node whose lines stand at `indent` from the current row.
    fn block(&mut self, indent: usize, path: &mut Vec<String>, key: Option<(usize, usize)>) -> Result<Value, Broken> {
        let row = self.row;
        let content = uncommented(self.lines[row]);
        let text = &content[indent..];
        if text == "-" || text.starts_with("- ") {
            return self.sequence(indent, path, key);
        }
        if explicit(text) || key_colon(text).is_some() {
            return self.mapping(indent, path, key);
        }
        if self.props_only(text) {
            // A node's tag or anchor on a row of its own, the node under it.
            let (anchor, _) = self.props(text);
            self.row += 1;
            let v = self.under(indent, row, path, key, true)?;
            if let Some(a) = anchor {
                self.anchors.insert(a, v.clone());
            }
            return Ok(v);
        }
        // A scalar or a flow collection on its own line.
        let from = self.starts[row] + indent;
        self.row += 1;
        self.inline(text, from, path, key, row)
    }

    /// The node on the rows under a key or a dash at `col` (deeper, or a list at the key's own
    /// column), else null where the key or the dash is written.
    fn under(
        &mut self,
        col: usize,
        row: usize,
        path: &mut Vec<String>,
        key: Option<(usize, usize)>,
        list_beside: bool,
    ) -> Result<Value, Broken> {
        self.skip();
        let deeper = !self.ended()
            && (self.indent(self.row) > col
                || list_beside && self.indent(self.row) == col && {
                    let t = &uncommented(self.lines[self.row])[col..];
                    t == "-" || t.starts_with("- ")
                });
        if deeper {
            let i = self.indent(self.row);
            self.block(i, path, key)
        } else {
            let at = key.map_or(self.starts[row] + col, |k| k.1);
            self.put(path, at, key.map_or(at + 1, |k| k.1), key);
            Ok(Value::Null)
        }
    }

    /// A block scalar (`|`, `>` and their chomping) written from byte `at`, its header ending at
    /// `header_end`, its lines deeper than the column `above` (a document's own, any).
    fn block_scalar(
        &mut self,
        header: &str,
        at: usize,
        above: Option<usize>,
        path: &[String],
        key: Option<(usize, usize)>,
        header_end: usize,
    ) -> Result<Value, Broken> {
        let fold = header.starts_with('>');
        let mut body = Vec::new();
        let mut end = header_end;
        let mut inner = None;
        while self.row < self.lines.len() {
            let l = self.lines[self.row];
            if l.trim().is_empty() {
                body.push(String::new());
                self.row += 1;
                continue;
            }
            let i = self.indent(self.row);
            let need = *inner.get_or_insert(i);
            if above.is_some_and(|c| i <= c) || i < need || marker(l) {
                break;
            }
            body.push(l[need..].to_string());
            end = self.starts[self.row] + l.len();
            self.row += 1;
        }
        while body.last().is_some_and(String::is_empty) {
            body.pop();
        }
        let mut s = if fold { body.join(" ") } else { body.join("\n") };
        if !header.ends_with('-') {
            s.push('\n');
        }
        self.put(path, at, end, key);
        Ok(Value::String(s))
    }

    /// The value after a key's colon or a dash, written from column `vcol` of row `row`: its
    /// properties, then nothing (the node under it), a block scalar, or a value on the row.
    #[allow(clippy::too_many_arguments)]
    fn value_after(
        &mut self,
        row: usize,
        col: usize,
        vcol: usize,
        rest: &str,
        path: &mut Vec<String>,
        key: Option<(usize, usize)>,
        list_beside: bool,
    ) -> Result<Value, Broken> {
        let (anchor, after) = self.props(rest);
        let vcol = vcol + (rest.len() - after.len());
        let v = if after.is_empty() {
            self.row += 1;
            self.under(col, row, path, key, list_beside)?
        } else if matches!(after, "|" | ">" | "|-" | ">-" | "|+" | ">+") {
            self.row += 1;
            let content = uncommented(self.lines[row]);
            let at = self.starts[row] + vcol;
            self.block_scalar(after, at, Some(col), path, key, self.starts[row] + content.len())?
        } else {
            let at = self.starts[row] + vcol;
            self.row += 1;
            self.inline(after, at, path, key, row)?
        };
        if let Some(a) = anchor {
            self.anchors.insert(a, v.clone());
        }
        Ok(v)
    }

    fn sequence(
        &mut self,
        indent: usize,
        path: &mut Vec<String>,
        key: Option<(usize, usize)>,
    ) -> Result<Value, Broken> {
        let from = self.starts[self.row] + indent;
        let mut list = Vec::new();
        let mut to = from;
        let mut first = true;
        loop {
            self.skip();
            if self.ended() || !first && self.indent(self.row) != indent {
                break;
            }
            first = false;
            let row = self.row;
            let content = uncommented(self.lines[row]);
            let text = &content[indent..];
            if !(text == "-" || text.starts_with("- ")) {
                break;
            }
            path.push(list.len().to_string());
            let rest = text[1..].trim_start();
            let col = indent + (text.len() - rest.len());
            let v = if rest == "-" || rest.starts_with("- ") {
                // A list in a list, on the dash's line.
                self.sequence(col, path, None)?
            } else if explicit(rest) || key_colon(rest).is_some() {
                self.mapping(col, path, None)?
            } else {
                self.value_after(row, indent, col, rest, path, None, false)?
            };
            to = self.spans.get(&pointer(path)).map_or(to, |s| s.to);
            path.pop();
            list.push(v);
        }
        self.put(path, from, to, key);
        Ok(Value::Array(list))
    }

    /// An explicit key (`? key`, its node on the rows under it deeper than `col`) and its value
    /// (`: value` at `col`), from the current row: the key's words with their spaces made one, as
    /// the web names a key it reads whole, and where it is written.
    fn explicit_key(&mut self, col: usize) -> Result<(String, (usize, usize)), Broken> {
        let row = self.row;
        let text = &uncommented(self.lines[row])[col..];
        let first = text[1..].trim_start();
        let kcol = col + (text.len() - first.len());
        let mut words = vec![first.to_string()];
        self.row += 1;
        while self.row < self.lines.len() && !self.ended() && (self.blank(self.row) || self.indent(self.row) > col) {
            words.push(uncommented(self.lines[self.row]).trim().to_string());
            self.row += 1;
        }
        let joined = words.join(" ");
        let label = joined.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = match scalar(&label, self.version) {
            Some(Value::String(s)) if label.starts_with(['"', '\'']) => s,
            _ => label,
        };
        let at = self.starts[row] + kcol;
        let kspan = if first.is_empty() {
            (self.starts[row] + col, self.starts[row] + col + 1)
        } else {
            (at, at + first.len())
        };
        Ok((name, kspan))
    }

    /// A mapping whose keys stand at `col`; its first key may share a row with a dash, the rows
    /// after it standing at `col`.
    fn mapping(&mut self, col: usize, path: &mut Vec<String>, key: Option<(usize, usize)>) -> Result<Value, Broken> {
        let from = self.starts[self.row] + col;
        let mut map = Map::new();
        let mut to = from;
        let mut first = true;
        loop {
            self.skip();
            if self.ended() {
                break;
            }
            let row = self.row;
            let content = uncommented(self.lines[row]);
            if !first && self.indent(row) != col {
                if self.indent(row) > col {
                    return Err(self.line_broken(row));
                }
                break;
            }
            first = false;
            let text = &content[col..];
            if explicit(text) {
                // `? key`, then `: value` at the key's column, or no value.
                let (name, kspan) = self.explicit_key(col)?;
                self.skip();
                path.push(name.clone());
                let at_value = !self.ended() && self.indent(self.row) == col && {
                    let t = &uncommented(self.lines[self.row])[col..];
                    t == ":" || t.starts_with(": ")
                };
                let v = if at_value {
                    let vrow = self.row;
                    let t = &uncommented(self.lines[vrow])[col..];
                    let rest = t[1..].trim_start();
                    let vcol = col + (t.len() - rest.len());
                    if explicit(rest) || key_colon(rest).is_some() {
                        self.mapping(vcol, path, Some(kspan))?
                    } else if rest == "-" || rest.starts_with("- ") {
                        self.sequence(vcol, path, Some(kspan))?
                    } else {
                        self.value_after(vrow, col, vcol, rest, path, Some(kspan), true)?
                    }
                } else {
                    self.put(path, kspan.0, kspan.1, Some(kspan));
                    Value::Null
                };
                to = self.spans.get(&pointer(path)).map_or(to, |s| s.to);
                path.pop();
                map.insert(name, v);
                continue;
            }
            let Some(c) = key_colon(text) else {
                return Err(self.line_broken(row));
            };
            let raw = text[..c].trim_end();
            // A key's own tag or anchor is read past.
            let (_, bare) = self.props(raw);
            let kcol = col + (raw.len() - bare.len());
            let name = match bare.as_bytes().first() {
                Some(b'"') => serde_json::from_str::<String>(bare).map_err(|_| self.line_broken(row))?,
                Some(b'\'') => bare.trim_matches('\'').replace("''", "'"),
                _ => bare.to_string(),
            };
            let kspan = (self.starts[row] + kcol, self.starts[row] + kcol + bare.len());
            let rest = text[c + 1..].trim_start();
            let vcol = col + c + 1 + (text[c + 1..].len() - rest.len());
            if name == "<<" {
                // A merge key: the mappings it names fill the keys this one does not set.
                self.row += 1;
                let v = self.alias(rest).unwrap_or(Value::Null);
                if let Value::Object(m) = v {
                    for (k, x) in m {
                        map.entry(k).or_insert(x);
                    }
                }
                continue;
            }
            path.push(name.clone());
            let v = self.value_after(row, col, vcol, rest, path, Some(kspan), true)?;
            to = self.spans.get(&pointer(path)).map_or(to, |s| s.to);
            path.pop();
            map.insert(name, v);
        }
        self.put(path, from, to, key);
        Ok(Value::Object(map))
    }

    fn alias(&self, word: &str) -> Option<Value> {
        self.anchors.get(word.strip_prefix('*')?.trim()).cloned()
    }

    /// A value written on one line from byte `from`: a flow collection, a quoted or plain scalar,
    /// an alias, with an anchor or a tag before it.
    fn inline(
        &mut self,
        text: &str,
        from: usize,
        path: &mut Vec<String>,
        key: Option<(usize, usize)>,
        row: usize,
    ) -> Result<Value, Broken> {
        let mut text = text;
        let mut from = from;
        let mut anchor = None;
        while let Some(c) = text.chars().next().filter(|c| *c == '&' || *c == '!') {
            let end = text.find(' ').unwrap_or(text.len());
            if c == '&' {
                anchor = Some(text[1..end].to_string());
            }
            let rest = text[end..].trim_start();
            from += text.len() - rest.len();
            text = rest;
        }
        let v = if let Some(v) = text.starts_with('*').then(|| self.alias(text)).flatten() {
            self.put(path, from, from + text.len(), key);
            v
        } else if text.starts_with('[') || text.starts_with('{') {
            let mut f = Flow {
                text,
                at: 0,
                base: from,
            };
            let v = f.value(self, path, key).map_err(|_| self.line_broken(row))?;
            f.space();
            if f.at < text.len() {
                return Err(self.line_broken(row));
            }
            v
        } else {
            let v = scalar(text, self.version).ok_or_else(|| self.line_broken(row))?;
            self.put(path, from, from + text.len(), key);
            v
        };
        if let Some(a) = anchor {
            self.anchors.insert(a, v.clone());
        }
        Ok(v)
    }
}

/// A scalar written whole: quoted, or plain by the core schema. None where a quote is not closed.
fn scalar(text: &str, version: YamlVersion) -> Option<Value> {
    if text.starts_with('"') {
        return serde_json::from_str::<String>(text).ok().map(Value::String);
    }
    if let Some(inner) = text.strip_prefix('\'') {
        return inner.strip_suffix('\'').map(|s| Value::String(s.replace("''", "'")));
    }
    Some(yaml_scalar(text, version))
}

/// A flow collection on one line: `[a, b]`, `{a: 1}`.
struct Flow<'t> {
    text: &'t str,
    at: usize,
    base: usize,
}

impl Flow<'_> {
    fn space(&mut self) {
        while self.text[self.at..].starts_with(' ') {
            self.at += 1;
        }
    }

    fn value(&mut self, y: &mut Yaml, path: &mut Vec<String>, key: Option<(usize, usize)>) -> Result<Value, ()> {
        self.space();
        let from = self.at;
        let rest = &self.text[self.at..];
        let v = if rest.starts_with('[') || rest.starts_with('{') {
            let open = rest.as_bytes()[0];
            let close = if open == b'[' { ']' } else { '}' };
            self.at += 1;
            let mut list = Vec::new();
            let mut map = Map::new();
            loop {
                self.space();
                if self.text[self.at..].starts_with(close) {
                    self.at += 1;
                    break;
                }
                if open == b'[' {
                    path.push(list.len().to_string());
                    let v = self.value(y, path, None)?;
                    path.pop();
                    list.push(v);
                } else {
                    let ks = self.at;
                    let k = self.word(&[':', ',', '}'])?.to_string();
                    let name = match scalar(k.trim(), y.version) {
                        Some(Value::String(s)) => s,
                        Some(v) => v.to_string(),
                        None => return Err(()),
                    };
                    let kspan = (self.base + ks, self.base + ks + k.trim_end().len());
                    if !self.text[self.at..].starts_with(':') {
                        return Err(());
                    }
                    self.at += 1;
                    path.push(name.clone());
                    let v = self.value(y, path, Some(kspan))?;
                    path.pop();
                    map.insert(name, v);
                }
                self.space();
                if self.text[self.at..].starts_with(',') {
                    self.at += 1;
                } else if !self.text[self.at..].starts_with(close) {
                    return Err(());
                }
            }
            if open == b'[' {
                Value::Array(list)
            } else {
                Value::Object(map)
            }
        } else {
            let w = self.word(&[',', ']', '}'])?.to_string();
            let w = w.trim_end();
            scalar(w, y.version).ok_or(())?
        };
        let to = self.at - (self.text[from..self.at].len() - self.text[from..self.at].trim_end().len());
        y.put(path, self.base + from, self.base + to, key);
        Ok(v)
    }

    /// A scalar up to one of `ends`, quotes kept whole.
    fn word(&mut self, ends: &[char]) -> Result<&str, ()> {
        let start = self.at;
        let rest = &self.text[self.at..];
        if let Some(q) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
            let mut i = 1;
            let b = rest.as_bytes();
            while i < b.len() {
                if b[i] == b'\\' && q == '"' {
                    i += 2;
                    continue;
                }
                if b[i] as char == q {
                    break;
                }
                i += 1;
            }
            if i >= b.len() {
                return Err(());
            }
            self.at += i + 1;
            return Ok(&self.text[start..self.at]);
        }
        let end = rest.find(|c| ends.contains(&c)).unwrap_or(rest.len());
        if end == 0 {
            return Err(());
        }
        self.at += end;
        Ok(&self.text[start..self.at])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_and_yaml_read_alike_with_their_spans() {
        let j = "{\n  \"job\": \"nightly-export\",\n  \"steps\": [{ \"run\": \"export\" }],\n  \"retries\": 3\n}";
        let r = json(j).unwrap();
        assert_eq!(r.value["steps"][0]["run"], "export");
        let s = r.spans["/retries"];
        assert_eq!(&j[s.from..s.to], "3");
        assert_eq!(&j[s.key.unwrap().0..s.key.unwrap().1], "\"retries\"");
        assert_eq!(json("{\n  \"a\": tru\n}").unwrap_err().0, 9);
        let y = "job: nightly-export # the job\nsteps:\n  - run: export\n    to: db\n  - run: notify\nretries: 3\ntags: [a, \"b c\"]\nnote: |\n  two\n  lines\nowner:\n- ada\n- grace\n";
        let r = yaml(y, YamlVersion::V1_2).unwrap();
        assert_eq!(r.value["job"], "nightly-export");
        assert_eq!(r.value["steps"][0]["to"], "db");
        assert_eq!(r.value["steps"][1]["run"], "notify");
        assert_eq!(r.value["retries"], 3);
        assert_eq!(r.value["tags"][1], "b c");
        assert_eq!(r.value["note"], "two\nlines\n");
        assert_eq!(r.value["owner"][1], "grace");
        let s = r.spans["/steps/1/run"];
        assert_eq!(&y[s.from..s.to], "notify");
        let s = r.spans["/tags/1"];
        assert_eq!(&y[s.from..s.to], "\"b c\"");
        assert!(yaml("job: a\n  bad: b\n", YamlVersion::V1_2).is_err());
        assert_eq!(
            yaml("- - a\n  - b\n- c", YamlVersion::V1_2).unwrap().value,
            serde_json::json!([["a", "b"], "c"])
        );
    }

    #[test]
    fn yaml_one_point_one_and_one_point_two_read_plain_scalars_their_own_ways() {
        use serde_json::json;
        let both = |s: &str| (yaml_scalar(s, YamlVersion::V1_2), yaml_scalar(s, YamlVersion::V1_1));
        assert_eq!(both("yes"), (json!("yes"), json!(true)));
        assert_eq!(both("Off"), (json!("Off"), json!(false)));
        assert_eq!(both("010"), (json!(10), json!(8)));
        assert_eq!(both("0o10"), (json!(8), json!("0o10")));
        assert_eq!(both("0b101"), (json!("0b101"), json!(5)));
        assert_eq!(both("0x1F"), (json!(31), json!(31)));
        assert_eq!(both("1_000"), (json!("1_000"), json!(1000)));
        assert_eq!(both("-1:30"), (json!("-1:30"), json!(-90)));
        assert_eq!(both("1.5"), (json!(1.5), json!(1.5)));
        assert_eq!(both("~"), (json!(null), json!(null)));
    }

    #[test]
    fn a_yaml_stream_reads_each_document_with_its_own_places() {
        let y = "%YAML 1.2\n--- # the first\njob: harbor\n...\n---\njob: juniper\nsteps: [a]\n--- larkspur\n";
        let r = yaml(y, YamlVersion::V1_2).unwrap();
        assert_eq!(r.value["job"], "harbor");
        let all = r.documents.as_ref().unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[1].0["steps"][0], "a");
        assert_eq!(all[2].0, "larkspur");
        let s = all[1].1["/job"];
        assert_eq!(&y[s.from..s.to], "juniper");
        // A tag and an anchor on their own row, the node under them; a tagged key.
        let r = yaml(
            "--- !settings\nowner: !person &who\n  name: ada\n!!str lead: *who\n",
            YamlVersion::V1_2,
        )
        .unwrap();
        assert_eq!(r.value["lead"]["name"], "ada");
        // Explicit keys, the key's words made one.
        let r = yaml(
            "? nightly\n  export\n: [ada]\n? rebuild-index\nretries: 2\n",
            YamlVersion::V1_2,
        )
        .unwrap();
        assert_eq!(r.value["nightly export"][0], "ada");
        assert_eq!(r.value["rebuild-index"], serde_json::Value::Null);
        assert_eq!(r.value["retries"], 2);
        assert!(yaml("job: a\n--\n", YamlVersion::V1_2).is_err());
    }
}
