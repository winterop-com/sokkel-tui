//! What the chat and call parts share (proposal c16): a control's face in cells, emoji drawn by
//! their measured width, and the draft a composer edits.
//!
//! An emoji is the app's data (a reaction, a pick): it is drawn grapheme by grapheme as ratatui
//! measures it, two columns for most, never counted in characters.

use crate::look::{Depth, Look, Rgba};
use crate::text;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;

/// A control's paints: its ground (none where the contract leaves it transparent), its ink and
/// its edge, drawn in its pad cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Face {
    pub ground: Option<Rgba>,
    pub ink: Rgba,
    pub edge: Option<Rgba>,
}

/// Where keyboard focus draws its ring on a control: in its own pad cells (an inset outline) or in
/// the cell beside each end (a ring with an offset, or none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ring {
    Inside(Rgba),
    Outside(Rgba),
}

/// A style of `ink` on `ground`. In sixteen colors an ink on a wash of its own index (a pressed
/// control's primary wash under primary ink, a muted microphone's critical wash under critical
/// ink) is made legible by [`Look::finish`] (`colorDepth.ansi16.legibility`), never here.
pub(crate) fn legible(look: &Look, ground: Option<Rgba>, ink: Rgba) -> Style {
    let st = Style::new().fg(look.terminal(ink));
    match ground {
        Some(g) => st.bg(look.terminal(g)),
        None => st,
    }
}

/// Draw `words` from `x` on row `y`, at most `max` columns, grapheme by grapheme as measured: the
/// columns taken.
pub(crate) fn put(buf: &mut Buffer, x: u16, y: u16, words: &str, max: u16, st: Style) -> u16 {
    let area = buf.area;
    if y < area.y || y >= area.bottom() || x >= area.right() || max == 0 {
        return 0;
    }
    let max = max.min(area.right() - x);
    let (end, _) = buf.set_stringn(x, y, words, max as usize, st);
    end - x
}

/// A control one row tall and `width` columns wide at `(x, y)`: a pad column at each end (its edge
/// there, where it has one) and `content` centered between them, in `st` over its face.
#[allow(clippy::too_many_arguments)]
pub(crate) fn control(
    look: &Look,
    buf: &mut Buffer,
    x: u16,
    y: u16,
    width: u16,
    content: &str,
    st: Style,
    face: Face,
    ring: Option<Ring>,
) {
    let whole = buf.area;
    if width < 2 || y < whole.y || y >= whole.bottom() || x >= whole.right() {
        return;
    }
    let glyphs = look.glyphs();
    let bare = look.depth() == Depth::None;
    let base = legible(look, face.ground, face.ink);
    let row = Rect::new(x, y, width, 1).intersection(whole);
    buf.set_style(row, base);
    for cx in row.x..row.right() {
        buf[(cx, y)].set_symbol(" ");
    }
    let inner = width - 2;
    let w = text::width(content) as u16;
    let cx = x + 1 + inner.saturating_sub(w) / 2;
    put(
        buf,
        cx,
        y,
        content,
        inner.min(row.right().saturating_sub(cx)),
        base.patch(st),
    );
    let end = x + width - 1;
    let pads = |buf: &mut Buffer, start: &str, stop: &str, c: Rgba| {
        let st = legible(look, face.ground, c);
        buf[(x, y)].set_symbol(start).set_style(st);
        if end < whole.right() {
            buf[(end, y)].set_symbol(stop).set_style(st);
        }
    };
    if bare {
        if face.edge.is_some() {
            pads(buf, glyphs.bare_start, glyphs.bare_end, face.ink);
        }
        if ring.is_some() {
            for cx in row.x..row.right() {
                buf[(cx, y)].modifier.insert(Modifier::REVERSED);
            }
        }
        return;
    }
    if let Some(edge) = face.edge {
        pads(buf, glyphs.edge_start, glyphs.edge_end, edge);
    }
    match ring {
        Some(Ring::Inside(c)) => pads(buf, glyphs.ring_start, glyphs.ring_end, c),
        Some(Ring::Outside(c)) => {
            let fg = look.terminal(c);
            if x > whole.x {
                buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_fg(fg);
            }
            if end + 1 < whole.right() {
                buf[(end + 1, y)].set_symbol(glyphs.ring_end).set_fg(fg);
            }
        }
        None => {}
    }
}

/// An emoji in skin tone `tone` (1 to 5, light to dark; 0 leaves it): the tone's modifier after
/// its first character, the emoji presentation selector there given up for it.
pub(crate) fn toned(emoji: &str, tone: u8) -> String {
    if !(1..=5).contains(&tone) {
        return emoji.to_string();
    }
    let modifier = char::from_u32(0x1F3FA + tone as u32).unwrap_or('\u{1F3FB}');
    let mut chars = emoji.chars();
    let mut out = String::new();
    if let Some(first) = chars.next() {
        out.push(first);
        out.push(modifier);
    }
    let rest: String = chars.collect();
    out += rest.strip_prefix('\u{FE0F}').unwrap_or(&rest);
    out
}

/// A count with its thousands set apart by commas, as English writes them: `1,200`.
pub(crate) fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (k, c) in s.chars().enumerate() {
        if k > 0 && (s.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Text a composer holds: the value, the caret (a byte offset on a grapheme's boundary), the first
/// line in view and the columns it last wrapped at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Draft {
    pub value: String,
    pub cursor: usize,
    pub top: usize,
    pub wrap: usize,
}

/// Each grapheme of a line with no line break in it: its byte offset in `s` and its columns.
fn graphemes(s: &str) -> Vec<(usize, &str, usize)> {
    let span = Span::raw(s);
    let base = s.as_ptr() as usize;
    let at: Vec<(usize, usize, usize)> = span
        .styled_graphemes(Style::new())
        .map(|g| (g.symbol.as_ptr() as usize - base, g.symbol.len(), text::width(g.symbol)))
        .collect();
    at.into_iter().map(|(o, n, w)| (o, &s[o..o + n], w)).collect()
}

/// The lines a value draws as at `width` columns: each a byte range, a paragraph broken between
/// words where it reaches the width (a word longer than a line where it reaches the end). A line
/// ends before its newline.
pub(crate) fn lines(value: &str, width: usize) -> Vec<(usize, usize)> {
    let width = width.max(1);
    let mut out = Vec::new();
    for par in value.split('\n') {
        let at = par.as_ptr() as usize - value.as_ptr() as usize;
        let mut s = at;
        let mut used = 0;
        let mut brk: Option<(usize, usize)> = None;
        for (o, g, w) in graphemes(par) {
            let o = at + o;
            if used + w > width && used > 0 {
                match brk {
                    Some((b, ub)) if b > s => {
                        out.push((s, b));
                        s = b;
                        used -= ub;
                    }
                    _ => {
                        out.push((s, o));
                        s = o;
                        used = 0;
                    }
                }
                brk = None;
            }
            used += w;
            if g == " " {
                brk = Some((o + 1, used));
            }
        }
        out.push((s, at + par.len()));
    }
    out
}

/// The line the caret at byte `at` stands on: at a wrapped line's end, the next line's start.
pub(crate) fn line_of(lines: &[(usize, usize)], at: usize) -> usize {
    let mut found = 0;
    for (k, &(a, b)) in lines.iter().enumerate() {
        if at >= a && (at < b || (at == b && lines.get(k + 1).is_none_or(|n| n.0 > b))) {
            return k;
        }
        if at >= a {
            found = k;
        }
    }
    found
}

impl Draft {
    pub fn new(value: impl Into<String>) -> Draft {
        let value = value.into();
        Draft {
            cursor: value.len(),
            value,
            ..Draft::default()
        }
    }

    pub fn set(&mut self, value: impl Into<String>) {
        self.value = value.into();
        self.cursor = self.value.len();
        self.top = 0;
    }

    /// Whether it holds anything but spaces.
    pub fn is_blank(&self) -> bool {
        self.value.trim().is_empty()
    }

    fn prev(&self) -> usize {
        let head = &self.value[..self.cursor];
        if head.ends_with('\n') {
            return self.cursor - 1;
        }
        let line_start = head.rfind('\n').map_or(0, |i| i + 1);
        graphemes(&head[line_start..])
            .last()
            .map_or(self.cursor, |(o, _, _)| line_start + o)
    }

    fn next(&self) -> usize {
        let tail = &self.value[self.cursor..];
        if tail.starts_with('\n') {
            return self.cursor + 1;
        }
        let line = tail.split('\n').next().unwrap_or("");
        graphemes(line)
            .first()
            .map_or(self.cursor, |(_, g, _)| self.cursor + g.len())
    }

    /// Words typed or pasted at the caret, control characters but the line break left out.
    pub fn insert(&mut self, words: &str) -> bool {
        let words: String = words
            .replace("\r\n", "\n")
            .chars()
            .filter(|&c| !c.is_control() || c == '\n')
            .collect();
        if words.is_empty() {
            return false;
        }
        self.value.insert_str(self.cursor, &words);
        self.cursor += words.len();
        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let from = self.prev();
        self.value.replace_range(from..self.cursor, "");
        self.cursor = from;
        true
    }

    pub fn delete(&mut self) -> bool {
        if self.cursor >= self.value.len() {
            return false;
        }
        let to = self.next();
        self.value.replace_range(self.cursor..to, "");
        true
    }

    pub fn left(&mut self) -> bool {
        let to = self.prev();
        let moved = to != self.cursor;
        self.cursor = to;
        moved
    }

    pub fn right(&mut self) -> bool {
        let to = self.next();
        let moved = to != self.cursor;
        self.cursor = to;
        moved
    }

    /// Up (`-1`) or down (`1`) a drawn line, at the same column or the line's end.
    pub fn vertical(&mut self, by: isize) -> bool {
        let ls = lines(&self.value, self.wrap.max(1));
        let at = line_of(&ls, self.cursor);
        let to = at as isize + by;
        if to < 0 || to as usize >= ls.len() {
            return false;
        }
        let col = text::width(&self.value[ls[at].0..self.cursor]);
        let (a, b) = ls[to as usize];
        let mut used = 0;
        let mut pos = b;
        for (o, _, w) in graphemes(&self.value[a..b]) {
            if used + w > col {
                pos = a + o;
                break;
            }
            used += w;
        }
        self.cursor = pos;
        true
    }

    /// To the start or the end of the drawn line.
    pub fn line_end(&mut self, end: bool) -> bool {
        let ls = lines(&self.value, self.wrap.max(1));
        let (a, b) = ls[line_of(&ls, self.cursor)];
        let to = if end { b } else { a };
        let moved = to != self.cursor;
        self.cursor = to;
        moved
    }

    /// Where the byte `at` was drawn in `area` at the last [`Draft::render`]: nothing while its
    /// line is scrolled out of view.
    pub fn position(&self, area: Rect, at: usize) -> Option<Position> {
        if area.width == 0 || area.height == 0 || at > self.value.len() {
            return None;
        }
        let ls = lines(&self.value, self.wrap.max(1));
        let k = line_of(&ls, at);
        if k < self.top || k >= self.top + area.height as usize {
            return None;
        }
        let col = text::width(&self.value[ls[k].0..at.max(ls[k].0)]) as u16;
        Some(Position::new(
            area.x + col.min(area.width - 1),
            area.y + (k - self.top) as u16,
        ))
    }

    /// The rows it draws in at `width` columns (a column kept for the caret), from `min` to `max`.
    pub fn rows(&self, width: u16, min: u16, max: u16) -> u16 {
        let n = lines(&self.value, width.saturating_sub(1).max(1) as usize).len() as u16;
        n.clamp(min, max.max(min))
    }

    /// Draw it in `area`, the caret's line kept in view; `placeholder` while it is empty. The
    /// caret's place while it has focus.
    pub fn render(
        &mut self,
        buf: &mut Buffer,
        area: Rect,
        st: Style,
        placeholder: Option<(&str, Style)>,
        focus: bool,
    ) -> Option<Position> {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return None;
        }
        self.wrap = area.width.saturating_sub(1).max(1) as usize;
        if self.value.is_empty() {
            self.top = 0;
            if let Some((p, pst)) = placeholder {
                let p = text::truncate(p, area.width as usize, "\u{2026}");
                put(buf, area.x, area.y, &p, area.width, pst);
            }
            return focus.then_some(Position::new(area.x, area.y));
        }
        let ls = lines(&self.value, self.wrap);
        let at = line_of(&ls, self.cursor);
        let rows = area.height as usize;
        if at < self.top {
            self.top = at;
        } else if at >= self.top + rows {
            self.top = at + 1 - rows;
        }
        self.top = self.top.min(ls.len().saturating_sub(1));
        for (k, &(a, b)) in ls.iter().enumerate().skip(self.top).take(rows) {
            let y = area.y + (k - self.top) as u16;
            put(buf, area.x, y, &self.value[a..b], area.width, st);
        }
        focus.then(|| {
            let col = text::width(&self.value[ls[at].0..self.cursor]) as u16;
            Position::new(area.x + col.min(area.width - 1), area.y + (at - self.top) as u16)
        })
    }
}
