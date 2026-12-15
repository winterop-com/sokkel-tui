//! jq colored as sokkel-ui's jq stream parser reads it (`components/code/jq.ts`), a line at a
//! time with strings and their `\(...)` kept open across lines: keywords, `and`, `or` and `not`,
//! strings and their interpolation, `@formats`, numbers, `.fields`, `true`, `false` and `null`,
//! built-ins and calls, operators and brackets. A `$variable` and a name a `def` defines keep the
//! text's ink, as the web's highlighting gives them no color.

use std::sync::LazyLock;

use super::Token;
use super::complete::{Completion, CompletionKind};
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

/// jq's built-in filters, each with its arguments and what it does, as sokkel-ui offers them
/// (`JQ_BUILTINS`).
const BUILTINS: &[(&str, &str)] = &[
    (
        "length",
        "The length of a string, array or object; the absolute value of a number.",
    ),
    ("keys", "An object's keys, sorted, or an array's indexes."),
    ("keys_unsorted", "An object's keys in their order."),
    ("values", "The input unless it is null."),
    ("has(key)", "Whether the input has the key or index."),
    ("in(object)", "Whether the input is a key of the object."),
    ("map(f)", "Runs f on each item of an array and collects the results."),
    (
        "map_values(f)",
        "Runs f on each value of an object or array, keeping the keys.",
    ),
    ("path(f)", "The paths f selects, as arrays."),
    ("paths", "Every path in the input."),
    ("getpath(path)", "The value at the path."),
    ("setpath(path; value)", "The input with the value at the path set."),
    ("del(f)", "The input without what f selects."),
    ("to_entries", "An object as an array of {key, value}."),
    ("from_entries", "An array of {key, value} as an object."),
    ("with_entries(f)", "Runs f on each {key, value} of an object."),
    ("select(f)", "The input when f is true, else nothing."),
    ("empty", "No output at all."),
    ("error(message)", "Stops with an error carrying the message."),
    ("add", "Adds the items of an array together."),
    ("any", "Whether any item of an array is true."),
    ("all", "Whether every item of an array is true."),
    ("flatten", "An array of arrays as one array."),
    ("range(n)", "The numbers from 0 up to n."),
    ("floor", "A number rounded down."),
    ("sqrt", "A number's square root."),
    ("tostring", "The input as a string."),
    ("tonumber", "A string read as a number."),
    ("type", "The type of the input, as a string."),
    ("sort", "An array sorted."),
    ("sort_by(f)", "An array sorted by what f gives for each item."),
    ("group_by(f)", "An array grouped by what f gives for each item."),
    ("unique", "An array sorted with duplicates removed."),
    ("unique_by(f)", "An array with one item for each value f gives."),
    ("min", "The smallest item of an array."),
    ("max", "The largest item of an array."),
    ("min_by(f)", "The item for which f gives the smallest value."),
    ("max_by(f)", "The item for which f gives the largest value."),
    ("reverse", "An array or string in reverse."),
    ("contains(x)", "Whether the input contains x."),
    ("inside(x)", "Whether x contains the input."),
    ("startswith(s)", "Whether a string starts with s."),
    ("endswith(s)", "Whether a string ends with s."),
    ("ltrimstr(s)", "A string without s at its start."),
    ("rtrimstr(s)", "A string without s at its end."),
    ("split(s)", "A string split at each s."),
    ("join(s)", "The strings of an array joined with s between."),
    ("ascii_downcase", "A string in lowercase."),
    ("ascii_upcase", "A string in uppercase."),
    ("test(regex)", "Whether a string matches the regular expression."),
    ("match(regex)", "The matches of the regular expression."),
    ("capture(regex)", "The regular expression's named groups as an object."),
    ("sub(regex; s)", "A string with the first match replaced by s."),
    ("gsub(regex; s)", "A string with every match replaced by s."),
    ("recurse", "The input and everything inside it."),
    ("env", "The environment variables as an object."),
    ("input", "The next input."),
    ("inputs", "Every remaining input."),
    ("debug", "The input, also written to the error stream."),
    ("tojson", "The input as JSON text."),
    ("fromjson", "JSON text read as a value."),
    ("now", "The current time in seconds since the epoch."),
    ("todate", "Seconds since the epoch as an ISO 8601 date."),
    ("fromdate", "An ISO 8601 date as seconds since the epoch."),
    ("limit(n; f)", "The first n outputs of f."),
    ("first", "The first item of an array."),
    ("last", "The last item of an array."),
    ("nth(n)", "The nth item of an array."),
    ("indices(s)", "The indexes at which s occurs."),
    ("isempty(f)", "Whether f gives no output."),
    ("objects", "The input when it is an object."),
    ("arrays", "The input when it is an array."),
    ("strings", "The input when it is a string."),
    ("numbers", "The input when it is a number."),
    ("tostream", "The input as a stream of path and leaf pairs."),
    ("fromstream(f)", "A value built from a stream of path and leaf pairs."),
    ("splits(regex)", "The parts of a string between the matches."),
    ("ascii", "The character of a code point."),
    ("explode", "A string as an array of code points."),
    ("implode", "An array of code points as a string."),
    ("abs", "A number's absolute value."),
];

/// jq's own words (`languageWords`): the built-in filters, their arguments beside them, then the
/// keywords, `def`, the control words and `and`, `or` and `not`.
pub(super) fn words() -> Vec<Completion> {
    let mut out: Vec<Completion> = BUILTINS
        .iter()
        .map(|&(signature, docs)| {
            let (label, detail) = match signature.find('(') {
                Some(i) => (&signature[..i], Some(&signature[i..])),
                None => (signature, None),
            };
            let c = Completion::new(label).docs(docs).kind(CompletionKind::Function);
            match detail {
                Some(d) => c.detail(d),
                None => c,
            }
        })
        .collect();
    out.extend(
        std::iter::once("def")
            .chain(CONTROL.iter().copied().filter(|w| *w != "__loc__"))
            .chain(["and", "or", "not"])
            .map(|w| Completion::new(w).kind(CompletionKind::Keyword)),
    );
    out
}

/// Where a jq word being typed starts, where jq's words are offered (sokkel-ui's `completeJq`):
/// at a name outside strings and comments, not one after `.`, `$` or `@`; with `explicit` (Ctrl+Space)
/// where no word is typed yet. `tokens` is the caret's line as the reader split it.
pub(super) fn word_start(line: &str, col: usize, tokens: &[(usize, usize, Token)], explicit: bool) -> Option<usize> {
    if col > 0
        && tokens
            .iter()
            .find(|t| t.0 < col && col <= t.1)
            .is_some_and(|t| matches!(t.2, Token::String | Token::Comment | Token::Escape))
    {
        return None;
    }
    let before = &line[..col];
    let name = before
        .bytes()
        .rev()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    // A name starts with a letter or an underscore.
    let skip = before[col - name..].bytes().take_while(|b| b.is_ascii_digit()).count();
    let from = col - name + skip;
    if from == col && !explicit {
        return None;
    }
    if before[..from].ends_with(['.', '$', '@']) && from < col {
        return None;
    }
    Some(from)
}
