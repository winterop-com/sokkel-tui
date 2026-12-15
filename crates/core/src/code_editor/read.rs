//! A JSON or YAML document read into a value, with where each value is written (sokkel-ui's
//! `readDocument`): each value's bytes and its key's, by its JSON Pointer, and where the text stops
//! being the language when it does. JSON is read whole. YAML is read as the block and flow
//! collections, plain, quoted and block scalars, anchors and aliases that a document of settings
//! is written in, its plain scalars by YAML 1.2's core schema; what this reader does not know is
//! where the text stops being YAML.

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

/// A document read: its value and the spans of its values by pointer.
#[derive(Debug, Clone, Default)]
pub(crate) struct Read {
    pub value: Value,
    pub spans: HashMap<String, Span>,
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
    Ok(Read { value, spans: p.spans })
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

/// A plain YAML scalar as YAML 1.2's core schema reads it: null, a boolean, a number, else the
/// string.
pub(crate) fn yaml_scalar(plain: &str) -> Value {
    match plain {
        "" | "~" | "null" | "Null" | "NULL" => return Value::Null,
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

/// A YAML document read, as far as this reader knows YAML.
pub(crate) fn yaml(text: &str) -> Result<Read, Broken> {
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
    };
    y.skip();
    // A document marker.
    if y.row < lines.len() && lines[y.row].trim_end() == "---" {
        y.row += 1;
        y.skip();
    }
    if y.row >= lines.len() {
        return Ok(Read::default());
    }
    let mut path = Vec::new();
    let indent = y.indent(y.row);
    let value = y.block(indent, &mut path, None)?;
    y.skip();
    if y.row < lines.len() {
        return Err(y.line_broken(y.row));
    }
    Ok(Read { value, spans: y.spans })
}

struct Yaml<'l> {
    lines: &'l [&'l str],
    starts: &'l [usize],
    spans: HashMap<String, Span>,
    anchors: HashMap<String, Value>,
    row: usize,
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

    /// The node whose lines stand at `indent` from the current row.
    fn block(&mut self, indent: usize, path: &mut Vec<String>, key: Option<(usize, usize)>) -> Result<Value, Broken> {
        let row = self.row;
        let content = uncommented(self.lines[row]);
        let text = &content[indent..];
        if text == "-" || text.starts_with("- ") {
            return self.sequence(indent, path, key);
        }
        if key_colon(text).is_some() {
            return self.mapping(indent, path, key);
        }
        // A scalar or a flow collection on its own line.
        let from = self.starts[row] + indent;
        self.row += 1;
        self.inline(text, from, path, key, row)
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
            if self.row >= self.lines.len() || !first && self.indent(self.row) != indent {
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
            let v = if rest.is_empty() {
                self.row += 1;
                self.skip();
                if self.row < self.lines.len() && self.indent(self.row) > indent {
                    let i = self.indent(self.row);
                    self.block(i, path, None)?
                } else {
                    let at = self.starts[row] + indent;
                    self.put(path, at, at + 1, None);
                    Value::Null
                }
            } else if rest == "-" || rest.starts_with("- ") {
                // A list in a list, on the dash's line.
                self.sequence(col, path, None)?
            } else if key_colon(rest).is_some() {
                self.mapping(col, path, None)?
            } else {
                let at = self.starts[row] + col;
                self.row += 1;
                self.inline(rest, at, path, None, row)?
            };
            to = self.spans.get(&pointer(path)).map_or(to, |s| s.to);
            path.pop();
            list.push(v);
        }
        self.put(path, from, to, key);
        Ok(Value::Array(list))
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
            if self.row >= self.lines.len() {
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
            let Some(c) = key_colon(text) else {
                return Err(self.line_broken(row));
            };
            let raw = text[..c].trim_end();
            let name = match raw.as_bytes().first() {
                Some(b'"') => serde_json::from_str::<String>(raw).map_err(|_| self.line_broken(row))?,
                Some(b'\'') => raw.trim_matches('\'').replace("''", "'"),
                _ => raw.to_string(),
            };
            let kspan = (self.starts[row] + col, self.starts[row] + col + raw.len());
            let rest = text[c + 1..].trim_start();
            let vcol = col + c + 1 + (text[c + 1..].len() - rest.len());
            path.push(name.clone());
            let v = if name == "<<" {
                // A merge key: the mappings it names fill the keys this one does not set.
                self.row += 1;
                let v = self.alias(rest).unwrap_or(Value::Null);
                path.pop();
                if let Value::Object(m) = v {
                    for (k, x) in m {
                        map.entry(k).or_insert(x);
                    }
                }
                continue;
            } else if rest.is_empty() || rest.starts_with('&') && !rest.contains(' ') {
                let anchor = rest.strip_prefix('&').map(String::from);
                self.row += 1;
                self.skip();
                let v = if self.row < self.lines.len()
                    && (self.indent(self.row) > col
                        || self.indent(self.row) == col && {
                            let t = &uncommented(self.lines[self.row])[col..];
                            t == "-" || t.starts_with("- ")
                        }) {
                    let i = self.indent(self.row);
                    self.block(i, path, Some(kspan))?
                } else {
                    self.put(path, kspan.1, kspan.1, Some(kspan));
                    Value::Null
                };
                if let Some(a) = anchor {
                    self.anchors.insert(a, v.clone());
                }
                v
            } else if matches!(rest, "|" | ">" | "|-" | ">-" | "|+" | ">+") {
                self.row += 1;
                let fold = rest.starts_with('>');
                let mut body = Vec::new();
                let mut end = self.starts[row] + content.len();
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
                    if i <= col || i < need {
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
                if !rest.ends_with('-') {
                    s.push('\n');
                }
                let at = self.starts[row] + vcol;
                self.put(path, at, end, Some(kspan));
                Value::String(s)
            } else {
                let at = self.starts[row] + vcol;
                self.row += 1;
                self.inline(rest, at, path, Some(kspan), row)?
            };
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
            let v = scalar(text).ok_or_else(|| self.line_broken(row))?;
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
fn scalar(text: &str) -> Option<Value> {
    if text.starts_with('"') {
        return serde_json::from_str::<String>(text).ok().map(Value::String);
    }
    if let Some(inner) = text.strip_prefix('\'') {
        return inner.strip_suffix('\'').map(|s| Value::String(s.replace("''", "'")));
    }
    Some(yaml_scalar(text))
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
                    let name = match scalar(k.trim()) {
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
            scalar(w).ok_or(())?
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
        let r = yaml(y).unwrap();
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
        assert!(yaml("job: a\n  bad: b\n").is_err());
        assert_eq!(
            yaml("- - a\n  - b\n- c").unwrap().value,
            serde_json::json!([["a", "b"], "c"])
        );
    }
}
