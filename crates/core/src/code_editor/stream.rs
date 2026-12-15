//! A line read a token at a time, as CodeMirror's `StringStream` reads it for a stream parser:
//! the token's start, the place reached, and the steps a parser takes (`peek`, `next`, `eat`,
//! `match`, `skipTo`).

pub(super) struct Stream<'a> {
    pub line: &'a str,
    pub start: usize,
    pub pos: usize,
}

impl<'a> Stream<'a> {
    pub fn new(line: &'a str) -> Stream<'a> {
        Stream { line, start: 0, pos: 0 }
    }

    pub fn rest(&self) -> &'a str {
        &self.line[self.pos..]
    }

    pub fn eol(&self) -> bool {
        self.pos >= self.line.len()
    }

    pub fn sol(&self) -> bool {
        self.pos == 0
    }

    pub fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    pub fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// Takes the next character if it is `c`.
    pub fn eat(&mut self, c: char) -> bool {
        self.eat_if(|x| x == c).is_some()
    }

    /// Takes the next character if it passes.
    pub fn eat_if(&mut self, ok: impl Fn(char) -> bool) -> Option<char> {
        let c = self.peek().filter(|c| ok(*c))?;
        self.pos += c.len_utf8();
        Some(c)
    }

    pub fn eat_while(&mut self, ok: impl Fn(char) -> bool) -> bool {
        let at = self.pos;
        while self.eat_if(&ok).is_some() {}
        self.pos > at
    }

    pub fn eat_space(&mut self) -> bool {
        self.eat_while(|c| c == ' ' || c == '\t' || c == '\u{a0}')
    }

    /// Takes `s` if the rest starts with it.
    pub fn take(&mut self, s: &str) -> bool {
        if self.rest().starts_with(s) {
            self.pos += s.len();
            true
        } else {
            false
        }
    }

    /// Takes what a pattern finds at the place reached, as `match` with a regular expression.
    pub fn take_re(&mut self, re: &regex::Regex) -> bool {
        match re.find(self.rest()) {
            Some(m) if m.start() == 0 => {
                self.pos += m.end();
                true
            }
            _ => false,
        }
    }

    /// Moves to where `s` next starts, if it does on this line.
    pub fn skip_to(&mut self, s: &str) -> bool {
        match self.rest().find(s) {
            Some(i) => {
                self.pos += i;
                true
            }
            None => false,
        }
    }

    pub fn skip_to_end(&mut self) {
        self.pos = self.line.len();
    }

    /// The column the token starts at.
    pub fn column(&self) -> usize {
        self.line[..self.start].chars().count()
    }
}

/// A line read by a stream parser's `token`: each token a byte range and what it is, the parser's
/// state carried on to the next line. A token that takes nothing takes one character, as a stream
/// parser must move on.
pub(super) fn tokens<S, K: Copy>(
    line: &str,
    state: &mut S,
    plain: K,
    mut token: impl FnMut(&mut Stream, &mut S) -> Option<K>,
) -> Vec<(usize, usize, K)> {
    let mut s = Stream::new(line);
    let mut out = Vec::new();
    while !s.eol() {
        s.start = s.pos;
        let kind = token(&mut s, state);
        if s.pos == s.start {
            s.next();
        }
        out.push((s.start, s.pos, kind.unwrap_or(plain)));
    }
    out
}
