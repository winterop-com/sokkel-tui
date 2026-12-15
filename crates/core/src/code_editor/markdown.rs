//! Markdown in the code editor, a line at a time, as sokkel-ui's markdown stream parser reads it:
//! headings, quotes and list markers at a line's start, a fenced block kept open across lines, and
//! inside a line `[[links]]` and `![[embeds]]`, code between backticks, links and addresses,
//! `==highlights==`, HTML comments, `#tags` and escapes. Strong and emphasized words keep the text's
//! ink: a cell has no weight of its own to give them (a text role sets it).

use super::Token;

/// Which lines stand inside a fenced block (its fences included), as a stream parser carries the
/// fence from line to line.
pub(super) fn fenced(lines: &[String]) -> Vec<bool> {
    let mut fence: Option<(char, usize)> = None;
    lines
        .iter()
        .map(|line| {
            let t = line.trim_start_matches(' ');
            let indent = line.len() - t.len();
            let mark = t.chars().next().filter(|c| *c == '`' || *c == '~');
            let run = mark.map_or(0, |m| t.chars().take_while(|c| *c == m).count());
            match fence {
                None if indent <= 3 && run >= 3 => {
                    fence = mark.map(|m| (m, run));
                    true
                }
                Some((m, n)) => {
                    if mark == Some(m) && run >= n && t.trim_end().chars().all(|c| c == m) {
                        fence = None;
                    }
                    true
                }
                None => false,
            }
        })
        .collect()
}

/// One line of markdown outside a fence split into tokens.
pub(super) fn scan(line: &str) -> Vec<(usize, usize, Token)> {
    let mut out = Vec::new();
    let t = line.trim_start_matches(' ');
    let indent = line.len() - t.len();
    if indent <= 3 {
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].chars().next().is_none_or(|c| c == ' ') {
            out.push((0, line.len(), Token::Heading));
            return out;
        }
        let bare = t.trim_end();
        if bare.len() >= 3
            && let Some(m) = bare.chars().next().filter(|c| matches!(c, '-' | '*' | '_'))
            && bare.chars().all(|c| c == m || c == ' ')
            && bare.chars().filter(|c| *c == m).count() >= 3
        {
            out.push((0, line.len(), Token::Punctuation));
            return out;
        }
    }
    let b = line.as_bytes();
    let mut i = 0;
    // The quote markers, then a list's marker.
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    if i > 0 {
        out.push((0, i, Token::Plain));
    }
    while i < b.len() && b[i] == b'>' {
        let s = i;
        i += 1;
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        out.push((s, i, Token::Comment));
    }
    let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let marker = if matches!(b.get(i), Some(b'-' | b'*' | b'+')) {
        1
    } else if digits > 0 && matches!(b.get(i + digits), Some(b'.' | b')')) {
        digits + 1
    } else {
        0
    };
    if marker > 0 && b.get(i + marker).is_none_or(|c| *c == b' ') {
        out.push((i, i + marker, Token::Punctuation));
        i += marker;
    }
    let mut address = false;
    while i < b.len() {
        let rest = &line[i..];
        let before = line[..i].chars().next_back();
        if address && rest.starts_with('(') {
            address = false;
            if let Some(e) = rest.find(')') {
                out.push((i, i + e + 1, Token::Link));
                i += e + 1;
                continue;
            }
        }
        address = false;
        let wiki = usize::from(rest.starts_with("![["));
        if rest[wiki..].starts_with("[[")
            && let Some(e) = rest[wiki + 2..].find("]]")
            && e > 0
            && !rest[wiki + 2..wiki + 2 + e].contains(['[', ']'])
        {
            let end = i + wiki + 2 + e + 2;
            out.push((i, end, Token::Link));
            i = end;
            continue;
        }
        if let Some(inside) = rest.strip_prefix("<!--") {
            let end = inside.find("-->").map_or(line.len(), |e| i + 4 + e + 3);
            out.push((i, end, Token::Comment));
            i = end;
            continue;
        }
        if rest.starts_with('`') {
            let ticks = rest.chars().take_while(|c| *c == '`').count();
            let close = "`".repeat(ticks);
            if let Some(e) = rest[ticks..].find(&close)
                && e > 0
            {
                let end = i + ticks + e + ticks;
                out.push((i, end, Token::String));
                i = end;
                continue;
            }
        }
        if rest.starts_with("==")
            && rest[2..].chars().next().is_some_and(|c| !c.is_whitespace() && c != '=')
            && let Some(e) = rest[3..].find("==")
        {
            let end = i + 3 + e + 2;
            out.push((i, end, Token::Inserted));
            i = end;
            continue;
        }
        let opens = if rest.starts_with('[') {
            Some(0)
        } else if rest.starts_with("![") {
            Some(1)
        } else {
            None
        };
        if let Some(o) = opens
            && let Some(e) = rest[o + 1..].find(']')
            && rest[o + 1 + e + 1..].starts_with('(')
        {
            let end = i + o + 1 + e + 1;
            out.push((i, end, Token::Link));
            address = true;
            i = end;
            continue;
        }
        if rest.starts_with("http://") || rest.starts_with("https://") {
            let e = rest.find([' ', ')', '<']).unwrap_or(rest.len());
            out.push((i, i + e, Token::Link));
            i += e;
            continue;
        }
        if rest.starts_with('#') && before.is_none_or(|c| c.is_whitespace() || "([{\"'".contains(c)) {
            let tag: usize = rest[1..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '/'))
                .map(char::len_utf8)
                .sum();
            if tag > 0 && !rest[1..1 + tag].chars().all(|c| c.is_ascii_digit()) {
                out.push((i, i + 1 + tag, Token::Tag));
                i += 1 + tag;
                continue;
            }
        }
        if rest.starts_with('\\') && rest.len() > 1 {
            let w = 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            out.push((i, i + w, Token::Escape));
            i += w;
            continue;
        }
        let w = rest.chars().next().map_or(1, char::len_utf8);
        out.push((i, i + w, Token::Plain));
        i += w;
    }
    out
}

/// A `[[link]]` in a document: the note it names, the heading after `#`, the words shown after
/// `|` (sokkel-ui's `WikiLink`), and where it stands: its line and its bytes, `[[` to `]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLink {
    pub target: String,
    pub heading: Option<String>,
    pub label: Option<String>,
    /// The line, from 0.
    pub line: usize,
    pub from: usize,
    pub to: usize,
}

/// The `[[links]]` on one line outside code, a link to nowhere (`[[#Heading]]`) left out.
pub(super) fn links(line: &str, at: usize) -> Vec<WikiLink> {
    scan(line)
        .into_iter()
        .filter(|&(a, b, k)| k == Token::Link && line[a..b].ends_with("]]"))
        .filter_map(|(a, b, _)| {
            let from = a + line[a..b].find("[[")?;
            let inside = &line[from + 2..b - 2];
            let (name, label) = match inside.split_once('|') {
                Some((n, l)) => (n, Some(l.trim()).filter(|l| !l.is_empty())),
                None => (inside, None),
            };
            let (target, heading) = match name.split_once('#') {
                Some((t, h)) => (t.trim(), Some(h.trim()).filter(|h| !h.is_empty())),
                None => (name.trim(), None),
            };
            (!target.is_empty()).then(|| WikiLink {
                target: target.to_string(),
                heading: heading.map(String::from),
                label: label.map(String::from),
                line: at,
                from,
                to: b,
            })
        })
        .collect()
}
