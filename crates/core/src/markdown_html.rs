//! Raw HTML a markdown view allows (`allowHtml`), read into markdown's own looks (sokkel-design
//! decision 13, proposal f93): a terminal has no HTML layout of its own.
//!
//! A script and a style are dropped with their content. An element markdown has a look for is
//! drawn in it: `b`, `strong` bold; `i`, `em` italic; `del`, `s`, `strike` struck; `code`, `kbd`,
//! `samp`, `tt` code; `mark` highlighted; `a` with an `href` a link (held to the view's schemes);
//! `img` with a `src` an image; `h1` to `h6` headings; `hr` a rule; `ul`, `ol`, `li` a list; an
//! `input` checkbox a task's box; `blockquote` a quote; `pre` a code block; `table` a table; `br`
//! a line break. Any other element is its words, a block element's a block of their own.

use crate::glyphs::Glyphs;
use crate::markdown_tree::{Block, Inline, ListItem, plain};

/// Elements that hold no content.
const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr",
];

/// Elements that stand as blocks.
const BLOCK: [&str; 37] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
    "details",
    "dialog",
    "dd",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "summary",
    "table",
    "caption",
    "ul",
    "tr",
    "menu",
];

/// What a piece of HTML is read into before it is drawn.
#[derive(Debug, Clone)]
enum Node {
    El(String, Vec<(String, String)>, Vec<Node>),
    /// Words written in the HTML, their entities read.
    Text(String),
    /// What markdown read between the tags of HTML in a sentence.
    Md(Inline),
}

/// One piece of a tag stream.
#[derive(Debug)]
enum Piece {
    Open(String, Vec<(String, String)>, bool),
    Close(String),
    Text(String),
    Md(Inline),
}

/// HTML in blocks (an HTML block of the text) as markdown's blocks.
pub(crate) fn blocks(h: &str, glyphs: &Glyphs) -> Vec<Block> {
    let mut pieces = Vec::new();
    tokenize(h, &mut pieces);
    to_blocks(&build(pieces), glyphs)
}

/// A sentence holding HTML: its tags read into markdown's own looks.
pub(crate) fn inlines(inl: &[Inline], glyphs: &Glyphs) -> Vec<Inline> {
    let mut pieces = Vec::new();
    for i in inl {
        match i {
            Inline::Html(h) => tokenize(h, &mut pieces),
            other => pieces.push(Piece::Md(other.clone())),
        }
    }
    to_inlines(&build(pieces), glyphs, false)
}

/// Whether a sentence holds HTML.
pub(crate) fn has_html(inl: &[Inline]) -> bool {
    inl.iter().any(|i| matches!(i, Inline::Html(_)))
}

fn tokenize(s: &str, out: &mut Vec<Piece>) {
    let b = s.as_bytes();
    let mut text = String::new();
    let mut i = 0;
    let flush = |text: &mut String, out: &mut Vec<Piece>| {
        if !text.is_empty() {
            out.push(Piece::Text(entities(text)));
            text.clear();
        }
    };
    while i < s.len() {
        let rest = &s[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            flush(&mut text, out);
            i += 4 + r.find("-->").map_or(r.len(), |k| k + 3);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            flush(&mut text, out);
            i += rest.find('>').map_or(rest.len(), |k| k + 1);
            continue;
        }
        let next = b.get(i + 1).copied().unwrap_or(b' ');
        if b[i] == b'<'
            && (next.is_ascii_alphabetic() || next == b'/')
            && let Some((piece, len)) = tag(rest)
        {
            flush(&mut text, out);
            i += len;
            // A script's and a style's content is not HTML: read as words up to its close.
            if let Piece::Open(name, _, false) = &piece
                && matches!(name.as_str(), "script" | "style" | "textarea" | "title")
            {
                let close = format!("</{name}");
                let lower = s[i..].to_ascii_lowercase();
                let end = lower.find(&close).unwrap_or(lower.len());
                let raw = s[i..i + end].to_string();
                out.push(piece);
                out.push(Piece::Text(raw));
                i += end;
                continue;
            }
            out.push(piece);
            continue;
        }
        let ch = rest.chars().next().unwrap_or(' ');
        text.push(ch);
        i += ch.len_utf8();
    }
    flush(&mut text, out);
}

/// A tag at the start of `s`, and its length.
fn tag(s: &str) -> Option<(Piece, usize)> {
    let mut quote: Option<char> = None;
    let mut end = None;
    for (k, ch) in s.char_indices().skip(1) {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, '>') => {
                end = Some(k);
                break;
            }
            (None, '<') => return None,
            _ => {}
        }
    }
    let end = end?;
    let inner = &s[1..end];
    if let Some(name) = inner.strip_prefix('/') {
        let name = name.trim().to_ascii_lowercase();
        return Some((Piece::Close(name), end + 1));
    }
    let closed = inner.trim_end().ends_with('/');
    let inner = inner.trim_end().trim_end_matches('/');
    let name_end = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
    let name = inner[..name_end].to_ascii_lowercase();
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    Some((Piece::Open(name, attributes(&inner[name_end..]), closed), end + 1))
}

/// A tag's attributes, names lowercased and values' entities read.
fn attributes(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = s.trim_start();
    while !rest.is_empty() {
        let name_end = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let mut value = String::new();
        if let Some(r) = rest.strip_prefix('=') {
            let r = r.trim_start();
            if let Some(q) = r.chars().next().filter(|c| *c == '"' || *c == '\'') {
                let body = &r[1..];
                let k = body.find(q).unwrap_or(body.len());
                value = body[..k].to_string();
                rest = body.get(k + 1..).unwrap_or("");
            } else {
                let k = r.find(char::is_whitespace).unwrap_or(r.len());
                value = r[..k].to_string();
                rest = &r[k..];
            }
        }
        if !name.is_empty() {
            out.push((name, entities(&value)));
        }
        rest = rest.trim_start();
        if name_end == 0 && value.is_empty() {
            // A stray character: step over it.
            let mut c = rest.chars();
            c.next();
            rest = c.as_str();
        }
    }
    out
}

/// The named and numbered entities HTML's words most often hold, read; others stay as typed.
fn entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(k) = rest.find('&') {
        out += &rest[..k];
        rest = &rest[k..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let read = end.and_then(|e| {
            let name = &rest[1..e];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                n if n.starts_with("#x") || n.starts_with("#X") => {
                    char::from_u32(u32::from_str_radix(&n[2..], 16).ok()?)?
                }
                n if n.starts_with('#') => char::from_u32(n[1..].parse().ok()?)?,
                _ => return None,
            };
            Some((c, e + 1))
        });
        match read {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// The pieces read into a tree: elements nested as written, a close with no open dropped, an open
/// with no close closed at the end, and the closes HTML leaves out (`li`, `td`, `tr`, `p`) made.
fn build(pieces: Vec<Piece>) -> Vec<Node> {
    struct Open {
        name: String,
        attrs: Vec<(String, String)>,
        kids: Vec<Node>,
    }
    let mut stack = vec![Open {
        name: String::new(),
        attrs: Vec::new(),
        kids: Vec::new(),
    }];
    fn close_to(stack: &mut Vec<Open>, k: usize) {
        while stack.len() > k {
            let o = stack.pop().expect("an open element");
            if let Some(top) = stack.last_mut() {
                top.kids.push(Node::El(o.name, o.attrs, o.kids));
            }
        }
    }
    // The nearest open `name` above any of `bounds`.
    let find = |stack: &[Open], names: &[&str], bounds: &[&str]| -> Option<usize> {
        for (k, o) in stack.iter().enumerate().skip(1).rev() {
            if names.contains(&o.name.as_str()) {
                return Some(k);
            }
            if bounds.contains(&o.name.as_str()) {
                return None;
            }
        }
        None
    };
    for p in pieces {
        match p {
            Piece::Text(t) => stack.last_mut().expect("root").kids.push(Node::Text(t)),
            Piece::Md(i) => stack.last_mut().expect("root").kids.push(Node::Md(i)),
            Piece::Open(name, attrs, closed) => {
                let implied = match name.as_str() {
                    "li" => find(&stack, &["li"], &["ul", "ol", "menu"]),
                    "td" | "th" => find(&stack, &["td", "th"], &["tr", "table"]),
                    "tr" => find(&stack, &["tr"], &["table", "thead", "tbody", "tfoot"]),
                    "dt" | "dd" => find(&stack, &["dt", "dd"], &["dl"]),
                    "thead" | "tbody" | "tfoot" => find(&stack, &["thead", "tbody", "tfoot"], &["table"]),
                    n if BLOCK.contains(&n) => {
                        (stack.last().map(|o| o.name.as_str()) == Some("p")).then(|| stack.len() - 1)
                    }
                    _ => None,
                };
                if let Some(k) = implied {
                    close_to(&mut stack, k);
                }
                if closed || VOID.contains(&name.as_str()) {
                    stack
                        .last_mut()
                        .expect("root")
                        .kids
                        .push(Node::El(name, attrs, Vec::new()));
                } else {
                    stack.push(Open {
                        name,
                        attrs,
                        kids: Vec::new(),
                    });
                }
            }
            Piece::Close(name) => {
                if let Some(k) = stack.iter().skip(1).rposition(|o| o.name == name) {
                    close_to(&mut stack, k + 1);
                }
            }
        }
    }
    close_to(&mut stack, 1);
    stack.pop().map(|o| o.kids).unwrap_or_default()
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
}

/// Whether an element is dropped with its content.
fn dropped(name: &str) -> bool {
    matches!(name, "script" | "style" | "template" | "title" | "head" | "noscript")
}

/// An `input` checkbox's box, `None` for any other input.
fn checkbox(attrs: &[(String, String)]) -> Option<bool> {
    attr(attrs, "type")
        .filter(|t| t.eq_ignore_ascii_case("checkbox"))
        .map(|_| attr(attrs, "checked").is_some())
}

/// HTML's whitespace, runs of it one space.
fn collapse(s: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

/// Nodes as a sentence. `pre` keeps its whitespace.
fn to_inlines(nodes: &[Node], glyphs: &Glyphs, pre: bool) -> Vec<Inline> {
    let mut out = Vec::new();
    for n in nodes {
        match n {
            Node::Md(i) => out.push(i.clone()),
            Node::Text(t) => out.push(Inline::Text(if pre { t.clone() } else { collapse(t) })),
            Node::El(name, attrs, kids) => {
                let inner = || to_inlines(kids, glyphs, pre);
                match name.as_str() {
                    n if dropped(n) => {}
                    "br" => out.push(Inline::Break),
                    "b" | "strong" => out.push(Inline::Strong(inner())),
                    "i" | "em" => out.push(Inline::Emphasis(inner())),
                    "del" | "s" | "strike" => out.push(Inline::Delete(inner())),
                    "mark" => out.push(Inline::Highlight(inner())),
                    "code" | "kbd" | "samp" | "tt" => out.push(Inline::Code(plain(&inner()))),
                    "a" => match attr(attrs, "href") {
                        Some(url) => out.push(Inline::Link {
                            url: url.to_string(),
                            children: inner(),
                        }),
                        None => out.extend(inner()),
                    },
                    "img" => {
                        let alt = attr(attrs, "alt").unwrap_or("").to_string();
                        match attr(attrs, "src") {
                            Some(url) => out.push(Inline::Image {
                                url: url.to_string(),
                                alt,
                            }),
                            None if !alt.is_empty() => out.push(Inline::Text(alt)),
                            None => {}
                        }
                    }
                    "input" => {
                        if let Some(on) = checkbox(attrs) {
                            let g = if on { glyphs.checkbox_on } else { glyphs.checkbox_off };
                            out.push(Inline::Text(format!("{g} ")));
                        }
                    }
                    n if BLOCK.contains(&n) || matches!(n, "td" | "th") => {
                        // A block's words in a sentence stand apart from the words beside them.
                        out.push(Inline::Text(" ".into()));
                        out.extend(inner());
                        out.push(Inline::Text(" ".into()));
                    }
                    _ => out.extend(inner()),
                }
            }
        }
    }
    out
}

/// A sentence with the spaces at its ends and around its breaks left out; `None` where it has no
/// words.
fn sentence(mut inl: Vec<Inline>) -> Option<Vec<Inline>> {
    fn trim(inl: &mut [Inline], start: bool) {
        let it: Box<dyn Iterator<Item = &mut Inline>> = if start {
            Box::new(inl.iter_mut())
        } else {
            Box::new(inl.iter_mut().rev())
        };
        for i in it {
            match i {
                Inline::Text(t) => {
                    *t = if start { t.trim_start() } else { t.trim_end() }.to_string();
                    if !t.is_empty() {
                        return;
                    }
                }
                Inline::Break | Inline::SoftBreak => {}
                Inline::Strong(k) | Inline::Emphasis(k) | Inline::Delete(k) | Inline::Highlight(k) => {
                    trim(k, start);
                    return;
                }
                _ => return,
            }
        }
    }
    trim(&mut inl, true);
    trim(&mut inl, false);
    // Spaces after a break are left out, and a space twice is once.
    let mut out: Vec<Inline> = Vec::new();
    for i in inl {
        let after_break = matches!(out.last(), Some(Inline::Break));
        let after_space = matches!(out.last(), Some(Inline::Text(t)) if t.ends_with(' '));
        match i {
            Inline::Text(t) if t.is_empty() => {}
            Inline::Text(t) if after_break || after_space => {
                let t = t.trim_start().to_string();
                if !t.is_empty() {
                    out.push(Inline::Text(t));
                }
            }
            other => out.push(other),
        }
    }
    let words = plain(&out);
    let has = !words.trim().is_empty() || out.iter().any(|i| matches!(i, Inline::Image { .. }));
    has.then_some(out)
}

/// Nodes as blocks: each block element a block of its own, the words between them paragraphs.
fn to_blocks(nodes: &[Node], glyphs: &Glyphs) -> Vec<Block> {
    let mut out = Vec::new();
    let mut words: Vec<Node> = Vec::new();
    let flush = |words: &mut Vec<Node>, out: &mut Vec<Block>| {
        if let Some(s) = sentence(to_inlines(words, glyphs, false)) {
            out.push(Block::Paragraph(s));
        }
        words.clear();
    };
    for n in nodes {
        let Node::El(name, attrs, kids) = n else {
            words.push(n.clone());
            continue;
        };
        let name = name.as_str();
        if dropped(name) {
            continue;
        }
        if !BLOCK.contains(&name) {
            words.push(n.clone());
            continue;
        }
        flush(&mut words, &mut out);
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                if let Some(s) = sentence(to_inlines(kids, glyphs, false)) {
                    out.push(Block::Heading {
                        level: name[1..].parse().unwrap_or(1),
                        inlines: s,
                    });
                }
            }
            "p" => {
                if let Some(s) = sentence(to_inlines(kids, glyphs, false)) {
                    out.push(Block::Paragraph(s));
                }
            }
            "hr" => out.push(Block::Rule),
            "ul" | "ol" | "menu" => {
                let start = (name == "ol").then(|| attr(attrs, "start").and_then(|s| s.parse().ok()).unwrap_or(1));
                let items: Vec<ListItem> = kids
                    .iter()
                    .filter_map(|k| match k {
                        Node::El(n, _, kids) if n == "li" => Some(item(kids, glyphs)),
                        _ => None,
                    })
                    .collect();
                if !items.is_empty() {
                    out.push(Block::List { start, items });
                }
            }
            "blockquote" => {
                let inner = to_blocks(kids, glyphs);
                if !inner.is_empty() {
                    out.push(Block::Quote(inner));
                }
            }
            "pre" => {
                let lang = std::iter::once(attrs)
                    .chain(kids.iter().filter_map(|k| match k {
                        Node::El(n, a, _) if n == "code" => Some(a),
                        _ => None,
                    }))
                    .find_map(|a| {
                        attr(a, "class")?
                            .split_whitespace()
                            .find_map(|c| c.strip_prefix("language-").or_else(|| c.strip_prefix("lang-")))
                            .map(str::to_string)
                    });
                let code = plain(&to_inlines(kids, glyphs, true));
                let code = code
                    .strip_prefix('\n')
                    .unwrap_or(&code)
                    .trim_end_matches('\n')
                    .to_string();
                out.push(Block::Code { lang, code });
            }
            "table" => out.extend(table(kids, glyphs)),
            "li" => out.push(Block::List {
                start: None,
                items: vec![item(kids, glyphs)],
            }),
            _ => out.extend(to_blocks(kids, glyphs)),
        }
    }
    flush(&mut words, &mut out);
    out
}

/// A list item: a checkbox before its first words its task's box.
fn item(kids: &[Node], glyphs: &Glyphs) -> ListItem {
    let mut kids = kids.to_vec();
    let mut task = None;
    // The first thing in the item that is not blank, looked for inside a leading paragraph too.
    fn take_box(nodes: &mut Vec<Node>) -> Option<bool> {
        let k = nodes
            .iter()
            .position(|n| !matches!(n, Node::Text(t) if t.trim().is_empty()))?;
        match &mut nodes[k] {
            Node::El(n, a, _) if n == "input" => {
                let on = checkbox(a)?;
                nodes.remove(k);
                Some(on)
            }
            Node::El(n, _, kids) if n == "p" || n == "label" => take_box(kids),
            _ => None,
        }
    }
    if let Some(on) = take_box(&mut kids) {
        task = Some(on);
    }
    ListItem {
        task,
        blocks: to_blocks(&kids, glyphs),
    }
}

/// A table: its rows' cells as sentences, the first row its head when it is a row of `th` or in a
/// `thead`; a caption a paragraph before it.
fn table(kids: &[Node], glyphs: &Glyphs) -> Vec<Block> {
    let mut out = Vec::new();
    let mut rows: Vec<(bool, Vec<Vec<Inline>>)> = Vec::new();
    fn walk(
        nodes: &[Node],
        in_head: bool,
        glyphs: &Glyphs,
        rows: &mut Vec<(bool, Vec<Vec<Inline>>)>,
        out: &mut Vec<Block>,
    ) {
        for n in nodes {
            let Node::El(name, _, kids) = n else { continue };
            match name.as_str() {
                "caption" => out.extend(to_blocks(kids, glyphs)),
                "thead" => walk(kids, true, glyphs, rows, out),
                "tbody" | "tfoot" => walk(kids, false, glyphs, rows, out),
                "tr" => {
                    let mut head = in_head;
                    let mut cells = Vec::new();
                    let mut all_th = true;
                    for c in kids {
                        if let Node::El(cn, _, ck) = c
                            && (cn == "td" || cn == "th")
                        {
                            all_th &= cn == "th";
                            cells.push(sentence(to_inlines(ck, glyphs, false)).unwrap_or_default());
                        }
                    }
                    head |= all_th && !cells.is_empty();
                    rows.push((head, cells));
                }
                _ => {}
            }
        }
    }
    walk(kids, false, glyphs, &mut rows, &mut out);
    if rows.is_empty() {
        return out;
    }
    let head = if rows[0].0 { rows.remove(0).1 } else { Vec::new() };
    out.push(Block::Table {
        head,
        rows: rows.into_iter().map(|(_, r)| r).collect(),
    });
    out
}
