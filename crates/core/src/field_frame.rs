//! What the second batch of fields shares with parts/text-field: the frame (label row,
//! description, help), the control's one row with its edge in its pad cells, the issue mark at its
//! end, the focus ring beside a control, a one-line input that edits a value, and a popup's box.
//!
//! The text field draws its own frame; these are the same pieces in the same paints
//! (`text-field.base.*`), so a yes-no field, a time field or a secret field stands in a form as
//! a text field does.

use crate::keys::{Key, KeyPress};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use crate::text_field::{FieldWords, Issue, RequiredMark, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Widget};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// A glyph or icon of glyphs.json by its name, in the look's character set: the icons the field
/// parts draw that [`crate::glyphs::Glyphs`] does not name (eraser, clock, eye, key-round).
pub(crate) fn icon(look: &Look, name: &str) -> &'static str {
    static CACHE: OnceLock<Mutex<HashMap<(String, bool), &'static str>>> = OnceLock::new();
    let ascii = look.charset() == crate::glyphs::Charset::Ascii;
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(g) = map.get(&(name.to_string(), ascii)) {
        return g;
    }
    let file = crate::tokens::glyphs();
    let form = if ascii { "ascii" } else { "unicode" };
    let found = file["icons"]
        .get(name)
        .or_else(|| file["glyphs"].get(name))
        .and_then(|g| g.get(form))
        .and_then(|g| g.as_str())
        .unwrap_or_else(|| panic!("glyphs.json has no {name}"));
    let leaked: &'static str = Box::leak(found.to_string().into_boxed_str());
    map.insert((name.to_string(), ascii), leaked);
    leaked
}

/// A paint's faded form for a state other than disabled (`faded.<state>`, a shut button's), opaque.
/// [`Look::faded`] reads `faded.disabled` alone.
pub(crate) fn faded_as(look: &Look, key: &str, field: &str, state: &str) -> Option<Rgba> {
    let scheme = match look.scheme() {
        crate::tokens::Scheme::Light => "light",
        crate::tokens::Scheme::Dark => "dark",
    };
    let hex = crate::tokens::resolved()["paints"][look.theme()][scheme][key]["faded"][state][field].as_str()?;
    Rgba::parse(hex)
}

/// The frame's pieces as a field gives them: what stands around its control.
#[derive(Debug, Clone)]
pub(crate) struct Frame<'a> {
    pub look: &'a Look,
    pub label: String,
    pub hint: Option<String>,
    /// The hint's paint, when the part has its own (the computed field's).
    pub hint_ink: Option<Rgba>,
    pub description: Option<String>,
    pub help: Option<String>,
    pub required: Option<RequiredMark>,
    pub issues: Vec<Issue>,
    pub disabled: bool,
    pub words: FieldWords,
}

impl<'a> Frame<'a> {
    pub fn new(look: &'a Look, label: impl Into<String>) -> Frame<'a> {
        Frame {
            look,
            label: label.into(),
            hint: None,
            hint_ink: None,
            description: None,
            help: None,
            required: None,
            issues: Vec::new(),
            disabled: false,
            words: FieldWords::default(),
        }
    }

    /// A frame piece's color (`text-field.base.rest.<piece>`), faded while disabled.
    pub fn piece(&self, piece: &str, field: &str) -> Rgba {
        let key = format!("text-field.base.rest.{piece}");
        let c = if self.disabled {
            self.look.faded(&key, field).or_else(|| self.look.paint(&key, field))
        } else {
            self.look.paint(&key, field)
        };
        c.unwrap_or_else(|| self.look.color("foreground"))
    }

    pub fn worst_of(issues: &[Issue]) -> Option<Tone> {
        issues.iter().map(|i| i.tone).max()
    }

    /// Every issue said as one sentence, each after its tone's word: the mark's name and the
    /// status line's words (principle 23).
    pub fn said(&self, issues: &[Issue]) -> Option<String> {
        if issues.is_empty() {
            return None;
        }
        let said: Vec<String> = issues
            .iter()
            .map(|i| {
                let lead = match i.tone {
                    Tone::Critical => &self.words.issue_critical,
                    Tone::Warning => &self.words.issue_warning,
                };
                format!("{lead}{}", i.text)
            })
            .collect();
        Some(said.join(" "))
    }

    fn lines_of(t: &Option<String>, width: u16) -> u16 {
        t.as_ref().map_or(0, |t| text::wrap(t, width as usize).len() as u16)
    }

    /// The rows over the control: the label row and the description's lines.
    pub fn head_rows(&self, width: u16) -> u16 {
        1 + Self::lines_of(&self.description, width)
    }

    /// The rows under the control: the help's lines.
    pub fn foot_rows(&self, width: u16) -> u16 {
        Self::lines_of(&self.help, width)
    }

    /// The label row and the description, from `area.y`: the row the control stands on.
    pub fn draw_head(&self, buf: &mut Buffer, area: Rect) -> u16 {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let mut y = area.y;
        let label_style = TextRole::Label.style(look).fg(t(self.piece("label", "ink")));
        let mut spans = vec![Span::styled(self.label.clone(), label_style)];
        match self.required {
            Some(RequiredMark::Star) => spans.push(Span::styled(
                glyphs.required,
                Style::new().fg(t(self.piece("requiredStar", "ink"))),
            )),
            Some(RequiredMark::Word) => spans.push(Span::styled(
                format!(" {}", self.words.required),
                TextRole::Help.style(look).fg(t(self.piece("requiredWord", "ink"))),
            )),
            None => {}
        }
        if let Some(hint) = &self.hint {
            let ink = self.hint_ink.unwrap_or_else(|| self.piece("hint", "ink"));
            spans.push(Span::raw(" "));
            spans.push(Span::styled(hint.clone(), TextRole::Help.style(look).fg(t(ink))));
        }
        if y < area.bottom() {
            buf.set_line(area.x, y, &Line::from(spans), area.width);
            y += 1;
        }
        self.put_lines(buf, area, &mut y, &self.description, "description", TextRole::Body);
        y
    }

    /// The help under the control, from `y`.
    pub fn draw_foot(&self, buf: &mut Buffer, area: Rect, mut y: u16) -> u16 {
        self.put_lines(buf, area, &mut y, &self.help, "help", TextRole::Help);
        y
    }

    pub fn put_lines(
        &self,
        buf: &mut Buffer,
        area: Rect,
        y: &mut u16,
        words: &Option<String>,
        piece: &str,
        role: TextRole,
    ) {
        let Some(words) = words else { return };
        let style = role.style(self.look).fg(self.look.terminal(self.piece(piece, "ink")));
        for line in text::wrap(words, area.width as usize) {
            if *y >= area.bottom() {
                return;
            }
            buf.set_stringn(area.x, *y, line, area.width as usize, style);
            *y += 1;
        }
    }
}

/// A control's state as its paints name it: disabled, invalid or warning by the worst issue, and
/// focus.
pub(crate) fn control_state(disabled: bool, worst: Option<Tone>, focus: bool) -> &'static str {
    if disabled {
        return "disabled";
    }
    match (worst, focus) {
        (Some(Tone::Critical), true) => "invalid+focus",
        (Some(Tone::Critical), false) => "invalid",
        (Some(Tone::Warning), true) => "warning+focus",
        (Some(Tone::Warning), false) => "warning",
        (None, true) => "focus",
        (None, false) => "rest",
    }
}

/// A control's colors: ground, edge, ink and placeholder.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ControlColors {
    pub ground: Rgba,
    pub edge: Rgba,
    pub ink: Rgba,
    pub quiet: Rgba,
}

/// The colors of `<part>.base.<state>.<piece>`: faded while `state` is disabled, else flat; a
/// piece without an ink or a placeholder takes the text field's control's.
pub(crate) fn control_colors(look: &Look, part: &str, piece: &str, state: &str) -> ControlColors {
    let key = format!("{part}.base.{state}.{piece}");
    let field = format!("text-field.base.{state}.control");
    let disabled = state == "disabled";
    let pick = |f: &str| {
        if disabled {
            look.faded(&key, f)
                .or_else(|| look.faded(&field, f))
                .or_else(|| look.paint(&key, f))
        } else {
            look.paint(&key, f).or_else(|| look.paint(&field, f))
        }
    };
    let page = look.color("background");
    let ground = pick("ground").unwrap_or(page);
    ControlColors {
        ground,
        edge: pick("edge").unwrap_or(ground),
        ink: pick("ink").unwrap_or_else(|| look.color("foreground")),
        quiet: pick("placeholder").unwrap_or_else(|| look.color("muted-foreground")),
    }
}

/// A one-row control's ground over `row`, its edge at its ends in its pad cells.
pub(crate) fn draw_control(look: &Look, buf: &mut Buffer, row: Rect, c: ControlColors) -> Style {
    let glyphs = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let base = Style::new().bg(t(c.ground));
    buf.set_style(row, base);
    let edge = base.fg(t(c.edge));
    buf[(row.x, row.y)].set_symbol(glyphs.edge_start).set_style(edge);
    buf[(row.right() - 1, row.y)]
        .set_symbol(glyphs.edge_end)
        .set_style(edge);
    base
}

/// Keyboard focus on a one-row control: the ring in the cell beside each end, outside its width;
/// without color, the control in reverse video.
pub(crate) fn draw_ring(look: &Look, buf: &mut Buffer, row: Rect, ring: Rgba) {
    let glyphs = look.glyphs();
    if look.depth() == Depth::None {
        for x in row.x..row.right() {
            buf[(x, row.y)].modifier.insert(Modifier::REVERSED);
        }
        return;
    }
    let t = look.terminal(ring);
    let whole = buf.area;
    if row.x > whole.x {
        buf[(row.x - 1, row.y)].set_symbol(glyphs.ring_start).set_fg(t);
    }
    if row.right() < whole.right() {
        buf[(row.right(), row.y)].set_symbol(glyphs.ring_end).set_fg(t);
    }
}

/// The issue mark one column in from the control's end (the cells either side are its ring's),
/// in its tone; the three columns it takes.
pub(crate) fn draw_mark(look: &Look, buf: &mut Buffer, row: Rect, worst: Tone, ground: Rgba, focused: bool) -> Rect {
    let glyphs = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let mx = row.right().saturating_sub(3);
    let rest = if worst == Tone::Warning { "warning" } else { "rest" };
    let ink = look
        .paint(&format!("text-field.base.{rest}.issueMark"), "ink")
        .unwrap_or_else(|| look.color("critical-ink"));
    let glyph = match worst {
        Tone::Critical => glyphs.issue_critical,
        Tone::Warning => glyphs.issue_warning,
    };
    let style = Style::new().bg(t(ground)).fg(t(ink));
    buf[(mx + 1, row.y)]
        .set_symbol(glyph)
        .set_style(style.add_modifier(Modifier::BOLD));
    if focused {
        let ring = look
            .ring("text-field.base.focus.issueMark", "ring")
            .unwrap_or_else(|| look.color("ring"));
        let st = Style::new().bg(t(ground)).fg(t(ring));
        buf[(mx, row.y)].set_symbol(glyphs.edge_end).set_style(st);
        buf[(mx + 2, row.y)].set_symbol(glyphs.edge_start).set_style(st);
    }
    Rect::new(mx, row.y, 3, 1)
}

/// A frame button (an icon alone in a control's end): its icon in the piece's ink, under the
/// pointer or open on its hover ground, keyboard focus as its ring's edges either side.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_frame_button(
    look: &Look,
    buf: &mut Buffer,
    x: u16,
    y: u16,
    glyph: &str,
    key_of: impl Fn(&str) -> String,
    ground: Rgba,
    state: ButtonLook,
) {
    let t = |c: Rgba| look.terminal(c);
    let glyphs = look.glyphs();
    let st = match state {
        ButtonLook::Hover => "hover",
        ButtonLook::Open => "open",
        _ => "rest",
    };
    let key = key_of(st);
    let g = if matches!(state, ButtonLook::Hover | ButtonLook::Open) {
        look.paint(&key, "ground").unwrap_or(ground)
    } else {
        ground
    };
    let ink = look
        .paint(&key, "ink")
        .unwrap_or_else(|| look.color("muted-foreground"));
    let mut style = Style::new().bg(t(g)).fg(t(ink));
    if state == ButtonLook::Focus && look.depth() == Depth::None {
        style = style.add_modifier(Modifier::REVERSED);
    }
    buf[(x, y)].set_symbol(glyph).set_style(style);
    if state == ButtonLook::Focus && look.depth() != Depth::None {
        let ring = look
            .ring(&key_of("keyFocus"), "ring")
            .unwrap_or_else(|| look.color("ring"));
        let rs = Style::new().bg(t(ground)).fg(t(ring));
        if x > 0 {
            buf[(x - 1, y)].set_symbol(glyphs.edge_end).set_style(rs);
        }
        if x + 1 < buf.area.right() {
            buf[(x + 1, y)].set_symbol(glyphs.edge_start).set_style(rs);
        }
    }
}

/// How a frame button is drawn this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ButtonLook {
    Rest,
    Hover,
    Focus,
    Open,
}

/// A popup's box: its border in `edge` on the page, its inside on `ground`; the inside.
pub(crate) fn draw_box(look: &Look, buf: &mut Buffer, area: Rect, ground: Rgba, edge: Rgba, corners: &str) -> Rect {
    let t = |c: Rgba| look.terminal(c);
    let page = look.color("background");
    Clear.render(area, buf);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_set(look.border_set(corners))
        .border_style(Style::new().fg(t(edge)).bg(t(page)));
    let inner = block.inner(area);
    block.render(area, buf);
    buf.set_style(inner, Style::new().bg(t(ground)));
    inner
}

/// Where a popup of `w` by `h` opens for a control at `anchor` in `window`: under it, its start
/// level with the control's; over it when there is no room under.
pub(crate) fn place_under(anchor: Rect, window: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(window.width);
    let h = h.min(window.height);
    let x = anchor.x.min(window.right().saturating_sub(w)).max(window.x);
    let y = if anchor.bottom() + h <= window.bottom() {
        anchor.bottom()
    } else if anchor.y >= window.y + h {
        anchor.y - h
    } else {
        window.bottom().saturating_sub(h)
    };
    Rect::new(x, y, w, h)
}

/// A one-line input's text and cursor: what an input in a field keeps between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineInput {
    value: String,
    /// A byte offset on a char boundary.
    cursor: usize,
    scroll: usize,
}

/// What a key did to a [`LineInput`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineEdit {
    Ignored,
    Moved,
    Edited,
}

impl LineInput {
    pub fn new(value: impl Into<String>) -> LineInput {
        let value = value.into();
        LineInput {
            cursor: value.len(),
            value,
            scroll: 0,
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set(&mut self, value: impl Into<String>) {
        self.value = value.into();
        self.cursor = self.value.len();
        self.scroll = 0;
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    fn prev(&self) -> usize {
        self.value[..self.cursor].char_indices().last().map_or(0, |(i, _)| i)
    }

    fn next(&self) -> usize {
        self.value[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |c| self.cursor + c.len_utf8())
    }

    /// Editing keys: characters, Backspace, Delete, Left, Right, Home, End.
    pub(crate) fn key(&mut self, key: KeyPress, editable: bool) -> LineEdit {
        if key.alt || key.ctrl {
            return LineEdit::Ignored;
        }
        match key.key {
            Key::Left if self.cursor > 0 => {
                self.cursor = self.prev();
                LineEdit::Moved
            }
            Key::Right if self.cursor < self.value.len() => {
                self.cursor = self.next();
                LineEdit::Moved
            }
            Key::Home if self.cursor > 0 => {
                self.cursor = 0;
                LineEdit::Moved
            }
            Key::End if self.cursor < self.value.len() => {
                self.cursor = self.value.len();
                LineEdit::Moved
            }
            _ if !editable => LineEdit::Ignored,
            Key::Char(c) if !c.is_control() => {
                self.value.insert(self.cursor, c);
                self.cursor += c.len_utf8();
                LineEdit::Edited
            }
            Key::Backspace if self.cursor > 0 => {
                let from = self.prev();
                self.value.replace_range(from..self.cursor, "");
                self.cursor = from;
                LineEdit::Edited
            }
            Key::Delete if self.cursor < self.value.len() => {
                let to = self.next();
                self.value.replace_range(self.cursor..to, "");
                LineEdit::Edited
            }
            _ => LineEdit::Ignored,
        }
    }

    /// Text pasted at the cursor, control characters and newlines left out.
    pub(crate) fn paste(&mut self, text: &str) -> bool {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        if text.is_empty() {
            return false;
        }
        self.value.insert_str(self.cursor, &text);
        self.cursor += text.len();
        true
    }

    /// Draw the value at `x`, `y` in `room` columns, the window following the cursor; masked, a
    /// mask glyph a character. Where the cursor stands.
    pub(crate) fn draw(
        &mut self,
        buf: &mut Buffer,
        x: u16,
        y: u16,
        room: usize,
        style: Style,
        mask: Option<&str>,
    ) -> Position {
        let shown: Vec<String> = match mask {
            Some(m) => self.value.chars().map(|_| m.to_string()).collect(),
            None => self.value.chars().map(|c| c.to_string()).collect(),
        };
        let width = |s: &str| -> usize {
            match mask {
                Some(_) => s.chars().count(),
                None => text::width(s),
            }
        };
        let at = width(&self.value[..self.cursor]);
        if at < self.scroll {
            self.scroll = at;
        } else if room > 0 && at >= self.scroll + room {
            self.scroll = at + 1 - room;
        }
        let mut col = 0;
        let mut cx = x;
        for g in &shown {
            let w = if mask.is_some() { 1 } else { text::width(g) };
            if col >= self.scroll && col + w <= self.scroll + room {
                buf[(cx, y)].set_symbol(g).set_style(style);
                cx += w as u16;
            }
            col += w;
        }
        Position::new(x + (at - self.scroll) as u16, y)
    }
}
