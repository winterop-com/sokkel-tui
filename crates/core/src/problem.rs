//! Problem, from sokkel-design `parts/problem`.
//!
//! Something that went wrong, said for a person in a box of its own: what happened after the
//! tone's mark, where and what a right value looks like (backticked parts in the code face), the
//! raw message folded away under Technical details, and the app's actions.
//!
//! In cells (its spec's `cells` note) each row is on the tone's flat ground, `rule-start` in the
//! tone's rule color in its first column, then a column of padding; no box glyphs. The mark is one
//! column and a gap before the title, on its first line; the title is bold (`text.action`) and
//! wraps under its own start. The detail is 2 columns in, under the title's start, and wraps there,
//! its code on the code chip's ground. The technical details are one row 2 columns in:
//! `chevron-right` (`chevron-down` while open), a gap, then words.technical; while open, the raw
//! message under it 2 columns further in, on the muted flat ground, its own line breaks kept and
//! long lines wrapped anywhere. The actions are buttons, one row each, after one blank row, 2
//! columns in, a column apart. Nothing changes with density. Keyboard focus on the technical row
//! is the ring inside it (`focus-ring-start` before the chevron, `focus-ring-end` after the
//! words), as an unfoldable row's; without color, its words in reverse video. Under the pointer
//! the row's chevron and words take `foreground` (proposal c105): the web's wash
//! (`unfoldable.base.hover.row`) is resolved over the page, the card, the popover and the sidebar,
//! not over the box's tint, and a cell does not mix it there.

use crate::button::Button;
use crate::chip::put;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The words a problem says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProblemWords {
    pub technical: String,
}

impl Default for ProblemWords {
    fn default() -> ProblemWords {
        ProblemWords {
            technical: "Technical details".into(),
        }
    }
}

/// error: it failed; warning: it went through with something held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProblemTone {
    #[default]
    Error,
    Warning,
}

/// The columns before the title, the detail, the technical row and the actions: the rule, its pad,
/// the mark and its gap.
pub const INDENT: u16 = 4;

/// A problem. Build it each frame, draw it, and hand it keys and presses for its technical row;
/// its actions are the app's buttons, laid out by [`Problem::action_areas`].
#[derive(Debug, Clone)]
pub struct Problem<'a> {
    look: &'a Look,
    title: String,
    detail: Option<String>,
    technical: Option<String>,
    technical_open: bool,
    technical_focused: bool,
    technical_hovered: bool,
    actions: Vec<Button<'a>>,
    tone: ProblemTone,
    words: ProblemWords,
    surface: Option<&'a str>,
}

impl<'a> Problem<'a> {
    pub fn new(look: &'a Look, title: impl Into<String>) -> Problem<'a> {
        Problem {
            look,
            title: title.into(),
            detail: None,
            technical: None,
            technical_open: false,
            technical_focused: false,
            technical_hovered: false,
            actions: Vec::new(),
            tone: ProblemTone::Error,
            words: ProblemWords::default(),
            surface: None,
        }
    }

    /// Where and how to fix it; its backticked parts are code.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The raw message a program produced, shut until the reader opens it.
    pub fn technical(mut self, raw: impl Into<String>) -> Self {
        self.technical = Some(raw.into());
        self
    }

    pub fn technical_open(mut self, open: bool) -> Self {
        self.technical_open = open;
        self
    }

    pub fn technical_focused(mut self, focused: bool) -> Self {
        self.technical_focused = focused;
        self
    }

    /// The pointer is over the technical row: its chevron and words in `foreground`.
    pub fn technical_hovered(mut self, hovered: bool) -> Self {
        self.technical_hovered = hovered;
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = Button<'a>>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    pub fn tone(mut self, tone: ProblemTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn words(mut self, words: ProblemWords) -> Self {
        self.words = words;
        self
    }

    /// The surface it stands on, other than the page (`card`, `popover`).
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    fn state(&self) -> &'static str {
        match self.tone {
            ProblemTone::Error => "rest",
            ProblemTone::Warning => "warning",
        }
    }

    fn room(width: u16) -> usize {
        width.saturating_sub(INDENT + 1).max(1) as usize
    }

    fn title_lines(&self, width: u16) -> Vec<String> {
        text::wrap(&self.title, Self::room(width))
    }

    fn detail_lines(&self, width: u16) -> Vec<Vec<text::Piece>> {
        self.detail
            .as_deref()
            .map(|d| text::wrap_code(d, Self::room(width)))
            .unwrap_or_default()
    }

    /// The raw message's lines, its own breaks kept, long lines broken anywhere.
    fn raw_lines(&self, width: u16) -> Vec<String> {
        let room = width.saturating_sub(INDENT + 2 + 1).max(1) as usize;
        let mut out = Vec::new();
        for line in self.technical.as_deref().unwrap_or("").lines() {
            let mut cur = String::new();
            let mut used = 0;
            for c in line.chars() {
                let w = text::char_width(c);
                if used + w > room {
                    out.push(std::mem::take(&mut cur));
                    used = 0;
                }
                cur.push(c);
                used += w;
            }
            out.push(cur);
        }
        out
    }

    /// The actions' rows at `width`: each button's place, from the actions' first row.
    fn action_places(&self, width: u16) -> Vec<(u16, u16)> {
        let room = width.saturating_sub(INDENT + 1);
        crate::cells::flow(self.actions.iter().map(|b| b.width()), room, 1)
    }

    fn technical_rows(&self, width: u16) -> u16 {
        match &self.technical {
            None => 0,
            Some(_) if self.technical_open => 1 + self.raw_lines(width).len() as u16,
            Some(_) => 1,
        }
    }

    /// The rows it takes at `width`.
    pub fn height(&self, width: u16) -> u16 {
        let actions = self.action_places(width).last().map_or(0, |&(_, r)| r + 2);
        self.title_lines(width).len() as u16
            + self.detail_lines(width).len() as u16
            + self.technical_rows(width)
            + actions
    }

    /// The technical details' row in `area`.
    pub fn technical_area(&self, area: Rect) -> Option<Rect> {
        self.technical.as_ref()?;
        let y = area.y + self.title_lines(area.width).len() as u16 + self.detail_lines(area.width).len() as u16;
        let w = 2 + text::width(&self.words.technical) as u16;
        Some(Rect::new(
            area.x + INDENT,
            y,
            w.min(area.width.saturating_sub(INDENT)),
            1,
        ))
    }

    /// Each action's place in `area`.
    pub fn action_areas(&self, area: Rect) -> Vec<Rect> {
        let top = area.y
            + self.title_lines(area.width).len() as u16
            + self.detail_lines(area.width).len() as u16
            + self.technical_rows(area.width)
            + 1;
        self.actions
            .iter()
            .zip(self.action_places(area.width))
            .map(|(b, (x, r))| Rect::new(area.x + INDENT + x, top + r, b.width(), 1))
            .collect()
    }

    /// A key while the technical row has focus: whether the details are open now.
    pub fn handle(&self, key: KeyPress) -> Option<bool> {
        let press = key.is(Key::Enter) || key.is(Key::Char(' '));
        (self.technical.is_some() && press).then_some(!self.technical_open)
    }

    /// A pointer event in `area`: a press on the technical row opens or shuts it.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<bool> {
        let row = self.technical_area(area)?;
        (p.kind == PointerKind::Press && row.contains(p.at)).then_some(!self.technical_open)
    }

    /// Whether the pointer is over the technical row in `area`, for a move: the app keeps it and
    /// hands it back with [`Problem::technical_hovered`].
    pub fn hovers(&self, area: Rect, p: Pointer) -> Option<bool> {
        let row = self.technical_area(area)?;
        matches!(p.kind, PointerKind::Move | PointerKind::Drag).then(|| row.contains(p.at))
    }

    /// What the status line says while the technical row has focus.
    pub fn tip(&self) -> Option<String> {
        (self.technical_focused && self.technical.is_some()).then(|| self.words.technical.clone())
    }

    fn surface_paint(&self, key: &str, field: &str) -> Option<Rgba> {
        match self.surface {
            Some(s) => self.look.paint_on(key, field, s),
            None => self.look.paint(key, field),
        }
    }
}

impl Widget for Problem<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &Problem<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < INDENT + 2 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let state = self.state();
        let box_key = format!("problem.base.{state}.box");
        let ground = self
            .surface_paint(&box_key, "ground")
            .unwrap_or_else(|| look.color("background"));
        let rule = look.paint(&box_key, "rule").unwrap_or_else(|| look.color("critical"));
        let h = self.height(area.width).min(area.height);
        let rect = Rect::new(area.x, area.y, area.width, h);
        let base = Style::new().bg(t(ground));
        buf.set_style(rect, base);
        for y in rect.y..rect.bottom() {
            buf[(rect.x, y)]
                .set_symbol(glyphs.rule_start)
                .set_style(base.fg(t(rule)));
        }
        let end = rect.right() - 1;
        let tx = rect.x + INDENT;
        let mut y = rect.y;

        // The mark and the title.
        let (mark, mkey) = match self.tone {
            ProblemTone::Error => (glyphs.issue_critical, "problem.base.rest.mark"),
            ProblemTone::Warning => (glyphs.issue_warning, "problem.base.warning.mark"),
        };
        let mink = look.paint(mkey, "ink").unwrap_or(rule);
        put(buf, rect.x + 2, y, end, mark, base.fg(t(mink)));
        let fg = look.color("foreground");
        let title = TextRole::Action.style(look).patch(base).fg(t(fg));
        for line in self.title_lines(area.width) {
            if y >= rect.bottom() {
                return;
            }
            put(buf, tx, y, end, &line, title);
            y += 1;
        }

        // The detail, its code on the code chip's ground.
        let quiet = look
            .paint("problem.base.rest.detail", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let code_ground = look.paint("problem.base.rest.code", "ground").unwrap_or(ground);
        let body = TextRole::Body.style(look).patch(base).fg(t(quiet));
        for line in self.detail_lines(area.width) {
            if y >= rect.bottom() {
                return;
            }
            let mut x = tx;
            for (s, code) in line {
                let st = if code { body.bg(t(code_ground)).fg(t(fg)) } else { body };
                x = put(buf, x, y, end, &s, st);
            }
            y += 1;
        }

        // The technical details.
        if self.technical.is_some() && y < rect.bottom() {
            let ink = if self.technical_hovered {
                look.color("foreground")
            } else {
                look.paint("problem.base.rest.technical", "ink")
                    .unwrap_or_else(|| look.color("muted-foreground"))
            };
            let chevron = if self.technical_open {
                glyphs.chevron_down
            } else {
                glyphs.chevron
            };
            let st = TextRole::Help.style(look).patch(base).fg(t(ink));
            let x = put(buf, tx, y, end, chevron, st) + 1;
            let mut ws = st;
            if bare && self.technical_focused {
                ws = ws.add_modifier(Modifier::REVERSED);
            }
            let after = put(buf, x, y, end, &self.words.technical, ws);
            if self.technical_focused && !bare {
                let ring = look
                    .ring("unfoldable.base.focus.row", "ring")
                    .unwrap_or_else(|| look.color("ring"));
                buf[(tx - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                if after < end {
                    buf[(after, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                }
            }
            y += 1;
            if self.technical_open {
                let key = "problem.base.rest.technicalText";
                let g = look.paint(key, "ground").unwrap_or(ground);
                let ink = look.paint(key, "ink").unwrap_or(quiet);
                let st = TextRole::Help.style(look).bg(t(g)).fg(t(ink));
                for line in self.raw_lines(area.width) {
                    if y >= rect.bottom() {
                        return;
                    }
                    buf.set_style(Rect::new(tx + 2, y, end.saturating_sub(tx + 2), 1), st);
                    put(buf, tx + 2, y, end, &line, st);
                    y += 1;
                }
            }
        }

        // The actions, after a blank row.
        for (b, r) in self.actions.iter().zip(self.action_areas(area)) {
            if r.y < rect.bottom() {
                b.render(r.intersection(rect), buf);
            }
        }
    }
}
