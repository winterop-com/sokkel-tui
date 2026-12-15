//! Jinja colored as sokkel-ui colors it, by CodeMirror's jinja2 stream parser
//! (`@codemirror/legacy-modes/mode/jinja2`), followed step by step: `{{`, `{%` and their closes in
//! the tag color, `{# comments #}` and `##` lines, inside a tag its keywords, `true` and `false`,
//! numbers, strings and operators, the rest of a tag in the text's ink, and a line statement from a
//! `#` to the line's end. The text outside the tags keeps the text's ink.

use std::sync::LazyLock;

use super::Token;
use super::stream::{Stream, tokens};

/// Where the reader is, carried from line to line.
#[derive(Debug, Clone, Default)]
pub(super) struct Jinja {
    in_comment: bool,
    /// Inside a tag: the character before the `}` that closes it (`}` or `%`), or a line statement.
    in_tag: Option<char>,
    line_tag: bool,
    in_string: Option<char>,
    in_braces: usize,
    in_brackets: usize,
    operator: bool,
    sign: bool,
}

/// A line statement, which no `}` closes.
const LINE: char = '\n';

const KEYWORDS: &[&str] = &[
    "and",
    "as",
    "block",
    "endblock",
    "by",
    "cycle",
    "debug",
    "else",
    "elif",
    "extends",
    "filter",
    "endfilter",
    "firstof",
    "do",
    "for",
    "endfor",
    "if",
    "endif",
    "ifchanged",
    "endifchanged",
    "ifequal",
    "endifequal",
    "ifnotequal",
    "set",
    "raw",
    "endraw",
    "endifnotequal",
    "in",
    "include",
    "load",
    "not",
    "now",
    "or",
    "parsed",
    "regroup",
    "reversed",
    "spaceless",
    "call",
    "endcall",
    "macro",
    "endmacro",
    "endspaceless",
    "ssi",
    "templatetag",
    "openblock",
    "closeblock",
    "openvariable",
    "closevariable",
    "without",
    "context",
    "openbrace",
    "closebrace",
    "opencomment",
    "closecomment",
    "widthratio",
    "url",
    "with",
    "endwith",
    "get_current_language",
    "trans",
    "endtrans",
    "noop",
    "blocktrans",
    "endblocktrans",
    "get_available_languages",
    "get_current_language_bidi",
    "pluralize",
    "autoescape",
    "endautoescape",
];

fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("a jinja pattern")
}

static ATOM: LazyLock<regex::Regex> = LazyLock::new(|| re(r"^(?:true|false)\b"));
static NUMBER: LazyLock<regex::Regex> = LazyLock::new(|| re(r"^(?:\d[+\-*/])?\d+(?:\.\d+)?"));

fn is_operator(c: char) -> bool {
    "+-*&%=<>!?|~^".contains(c)
}

fn is_sign(c: char) -> bool {
    ":[({".contains(c)
}

/// A keyword as the parser's `((and)|(as)|...)\b` finds one: the first in its list that starts
/// here and ends at a word's end.
fn keyword(s: &mut Stream) -> bool {
    let rest = s.rest();
    let ends = |k: &str| {
        rest[k.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
    };
    match KEYWORDS.iter().find(|k| rest.starts_with(**k) && ends(k)) {
        Some(k) => {
            s.pos += k.len();
            true
        }
        None => false,
    }
}

fn base(s: &mut Stream, st: &mut Jinja) -> Option<Token> {
    let ch = s.peek();
    if st.in_comment {
        if s.skip_to("#}") {
            s.eat_while(|c| c == '#' || c == '}');
            st.in_comment = false;
        } else {
            s.skip_to_end();
        }
        return Some(Token::Comment);
    }
    if let Some(tag) = st.in_tag {
        let after_operator = std::mem::take(&mut st.operator);
        let after_sign = std::mem::take(&mut st.sign);
        if after_operator || after_sign {
            if s.take_re(&ATOM) {
                return Some(Token::Constant);
            }
            if s.take_re(&NUMBER) {
                return Some(Token::Number);
            }
        }
        if let Some(q) = st.in_string {
            if ch == Some(q) {
                st.in_string = None;
            }
            s.next();
            return Some(Token::String);
        }
        let close = |s: &mut Stream| {
            let end = format!("{tag}}}");
            s.take(&end) || s.eat('-') && s.take(&end)
        };
        match ch {
            Some(q @ ('\'' | '"')) => {
                st.in_string = Some(q);
                s.next();
                return Some(Token::String);
            }
            Some(')') if st.in_braces > 0 => {
                s.next();
                st.in_braces -= 1;
            }
            Some('(') => {
                s.next();
                st.in_braces += 1;
            }
            Some(']') if st.in_brackets > 0 => {
                s.next();
                st.in_brackets -= 1;
            }
            Some('[') => {
                s.next();
                st.in_brackets += 1;
            }
            _ if !st.line_tag && close(s) => {
                st.in_tag = None;
                return Some(Token::Element);
            }
            _ if s.eat_if(is_operator).is_some() => {
                st.operator = true;
                return Some(Token::Operator);
            }
            _ if s.eat_if(is_sign).is_some() => st.sign = true,
            _ => {
                if s.column() == 1 && st.line_tag && keyword(s) {
                    return Some(Token::Keyword);
                }
                if s.eat(' ') || s.sol() {
                    if keyword(s) {
                        return Some(Token::Keyword);
                    }
                    if s.take_re(&ATOM) {
                        return Some(Token::Constant);
                    }
                    if s.take_re(&NUMBER) {
                        return Some(Token::Number);
                    }
                    if s.sol() {
                        s.next();
                    }
                } else {
                    s.next();
                }
            }
        }
        return None;
    }
    if s.eat('{') {
        if s.eat('#') {
            st.in_comment = true;
            if s.skip_to("#}") {
                s.eat_while(|c| c == '#' || c == '}');
                st.in_comment = false;
            } else {
                s.skip_to_end();
            }
            return Some(Token::Comment);
        }
        if let Some(c) = s.eat_if(|c| c == '{' || c == '%') {
            st.in_tag = Some(if c == '{' { '}' } else { '%' });
            st.in_braces = 0;
            st.in_brackets = 0;
            s.eat('-');
            return Some(Token::Element);
        }
    } else if s.eat('#') {
        if s.peek() == Some('#') {
            s.skip_to_end();
            return Some(Token::Comment);
        }
        if !s.eol() {
            st.in_tag = Some(LINE);
            st.line_tag = true;
            st.in_braces = 0;
            st.in_brackets = 0;
            return Some(Token::Element);
        }
    }
    s.next();
    None
}

/// One line of Jinja split into tokens, the reader's state carried on; a line statement ends
/// with its line.
pub(super) fn scan(line: &str, state: &mut Jinja) -> Vec<(usize, usize, Token)> {
    tokens(line, state, Token::Plain, |s, st| {
        let kind = base(s, st);
        if s.eol() && st.line_tag && st.in_string.is_none() && st.in_braces == 0 && st.in_brackets == 0 {
            st.in_tag = None;
            st.line_tag = false;
        }
        kind
    })
}
