//! jq colored as sokkel-ui's jq stream parser reads it (`components/code/jq.ts`), a line at a
//! time with strings and their `\(...)` kept open across lines: keywords, `and`, `or` and `not`,
//! strings and their interpolation, `@formats`, numbers, `.fields`, `true`, `false` and `null`,
//! built-ins and calls, operators and brackets. A `$variable` and a name a `def` defines keep the
//! text's ink, as the web's highlighting gives them no color.

use std::sync::LazyLock;

use super::Token;
use super::stream::{Stream, tokens};

#[derive(Debug, Clone, Copy)]
enum Frame {
    String,
    /// A string's `\(...)`, which holds code again, and how many brackets are open in it.
    Interpolation(usize),
}

/// Where the reader is, carried from line to line.
#[derive(Debug, Clone, Default)]
pub(super) struct Jq {
    stack: Vec<Frame>,
    /// The last word was `def`, so the next name is a definition.
    defining: bool,
}

const CONTROL: &[&str] = &[
    "if", "then", "elif", "else", "end", "reduce", "foreach", "try", "catch", "label", "import", "include", "as",
    "__loc__",
];

fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("a jq pattern")
}

static OPERATOR: LazyLock<regex::Regex> =
    LazyLock::new(|| re(r"^(?:\?//|//=|\|=|\+=|-=|\*=|/=|%=|//|==|!=|<=|>=|[|,+\-*/%<>=?])"));
static NUMBER: LazyLock<regex::Regex> = LazyLock::new(|| re(r"^(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"));
static NAME: LazyLock<regex::Regex> = LazyLock::new(|| re(r"^[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*"));
static FORMAT: LazyLock<regex::Regex> = LazyLock::new(|| re(r"^@[A-Za-z0-9_]+"));
static VARIABLE: LazyLock<regex::Regex> =
    LazyLock::new(|| re(r"^\$(?:__loc__|[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)"));
static FIELD: LazyLock<regex::Regex> = LazyLock::new(|| re(r"^\.[A-Za-z_][A-Za-z0-9_]*"));
static QUOTED_FIELD: LazyLock<regex::Regex> = LazyLock::new(|| re(r#"^\."(?:[^"\\]|\\[^(])*""#));

fn in_string(s: &mut Stream, st: &mut Jq) -> Token {
    if s.take("\\(") {
        st.stack.push(Frame::Interpolation(0));
        return Token::String;
    }
    if s.peek() == Some('\\') && s.rest().chars().nth(1).is_some() {
        s.next();
        s.next();
        return Token::Escape;
    }
    if s.eat('"') {
        st.stack.pop();
        return Token::String;
    }
    s.eat_while(|c| c != '"' && c != '\\');
    Token::String
}

fn in_code(s: &mut Stream, st: &mut Jq) -> Option<Token> {
    if s.eat_space() {
        return None;
    }
    if let Some(Frame::Interpolation(depth)) = st.stack.last_mut() {
        match s.peek() {
            Some('(') => *depth += 1,
            Some(')') if *depth == 0 => {
                s.next();
                st.stack.pop();
                return Some(Token::String);
            }
            Some(')') => *depth -= 1,
            _ => {}
        }
    }
    let defining = std::mem::take(&mut st.defining);
    if s.eat('#') {
        s.skip_to_end();
        return Some(Token::Comment);
    }
    if s.eat('"') {
        st.stack.push(Frame::String);
        return Some(Token::String);
    }
    if s.take_re(&FORMAT) {
        return Some(Token::String);
    }
    if s.take_re(&VARIABLE) {
        return None;
    }
    if s.take_re(&NUMBER) {
        return Some(Token::Number);
    }
    if s.take("..") {
        return Some(Token::Operator);
    }
    if s.take_re(&FIELD) || s.take_re(&QUOTED_FIELD) {
        return Some(Token::Property);
    }
    if s.eat('.') {
        return Some(Token::Operator);
    }
    let at = s.pos;
    if s.take_re(&NAME) {
        let word = &s.line[at..s.pos];
        return match word {
            "def" => {
                st.defining = true;
                Some(Token::Keyword)
            }
            w if CONTROL.contains(&w) => Some(Token::Keyword),
            "and" | "or" | "not" => Some(Token::Operator),
            "true" | "false" | "null" => Some(Token::Constant),
            _ if defining => None,
            _ => Some(Token::Function),
        };
    }
    if s.take_re(&OPERATOR) {
        return Some(Token::Operator);
    }
    if s.eat_if(|c| "()[]{}:;".contains(c)).is_some() {
        return Some(Token::Punctuation);
    }
    s.next();
    Some(Token::Invalid)
}

/// One line of jq split into tokens, the reader's state carried on.
pub(super) fn scan(line: &str, state: &mut Jq) -> Vec<(usize, usize, Token)> {
    tokens(line, state, Token::Plain, |s, st| {
        if matches!(st.stack.last(), Some(Frame::String)) {
            Some(in_string(s, st))
        } else {
            in_code(s, st)
        }
    })
}
