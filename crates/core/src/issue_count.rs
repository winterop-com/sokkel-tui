//! IssueCount, from sokkel-design `parts/issue-count`.
//!
//! A form's issues as one control beside its verb: a figure for each kind, on the tint of the
//! worst. Pressing it opens the issues; choosing one goes to its field. Nothing is drawn at zero.
//!
//! In cells (sokkel-tui's reading, proposal c11) the face is one row: the face's edge as `edge-start`
//! and `edge-end` in its end cells, each figure its mark (`circle-alert`, `triangle-alert`), a
//! column (4 px rounds up to one) and the count in the body role (`text.xs` at 450 is not bold in a
//! cell), grouped by thousands; the warnings' figure follows the errors' behind a column, the box's
//! upright line in the face's own edge color (the rule at 25 percent of the warning ink is a blend
//! no cell draws) and a column, as the figures' 8 px padding rounds to one. Its ground and edge are
//! the face's `flat` paints, warning's where there are warnings only; hover and open wash it.
//! Keyboard focus is the ring beside its ends (`ring` at 50 percent, its `flat` form). The list is a
//! box on `popover` above the face at its start (under it where there is no room above), at most
//! 352 px wide (42 columns) and the window's width less 4; each issue two rows padded a column (6 px
//! and 8 px both round to one): its mark, a column, the field's label in `muted-foreground`, and
//! under it the issue's words, cut to the row. The marked entry, by the arrows or under the pointer,
//! is on the entry's hover ground; without color, reversed. Draw the list last, with
//! [`IssueCount::list`].

use crate::chip::{ends, put, ring, wash};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, Plural, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Clear, Widget};

/// The words an issue count says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueCountWords {
    pub errors: Plural,
    pub warnings: Plural,
}

impl Default for IssueCountWords {
    fn default() -> IssueCountWords {
        IssueCountWords {
            errors: Plural::new("{count} error", "{count} errors"),
            warnings: Plural::new("{count} warning", "{count} warnings"),
        }
    }
}

/// A count grouped by thousands, as the samples write it: `1,200`.
pub fn grouped(n: usize) -> String {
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

fn say(p: &Plural, n: usize) -> String {
    let form = if n == 1 { &p.one } else { &p.other };
    form.replace("{count}", &grouped(n))
}

/// One issue in the list: the field's label, its words, and whether it stops the submit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueEntry {
    pub label: String,
    pub issue: String,
    pub critical: bool,
}

impl IssueEntry {
    pub fn critical(label: impl Into<String>, issue: impl Into<String>) -> IssueEntry {
        IssueEntry {
            label: label.into(),
            issue: issue.into(),
            critical: true,
        }
    }

    pub fn warning(label: impl Into<String>, issue: impl Into<String>) -> IssueEntry {
        IssueEntry {
            label: label.into(),
            issue: issue.into(),
            critical: false,
        }
    }
}

/// What the app keeps of an issue count between frames.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IssueCountState {
    pub open: bool,
    /// The entry marked in the open list.
    pub marked: usize,
    pub focused: bool,
    pub hovered: bool,
    /// The entry under the pointer.
    pub hovered_entry: Option<usize>,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueCountEvent {
    Opened,
    Shut,
    Moved,
    /// Go to entry `k`'s field and open its mark; the list has shut.
    Go(usize),
}

/// An issue count. Build it each frame, draw it, and hand it keys and presses with its state.
#[derive(Debug, Clone)]
pub struct IssueCount<'a> {
    look: &'a Look,
    critical: usize,
    warning: usize,
    list: Vec<IssueEntry>,
    words: IssueCountWords,
    surface: Option<&'a str>,
}

impl<'a> IssueCount<'a> {
    pub fn new(look: &'a Look, critical: usize, warning: usize) -> IssueCount<'a> {
        IssueCount {
            look,
            critical,
            warning,
            list: Vec::new(),
            words: IssueCountWords::default(),
            surface: None,
        }
    }

    /// The issues to open; empty, the face is a status with nothing to open.
    pub fn list(mut self, list: impl IntoIterator<Item = IssueEntry>) -> Self {
        self.list = list.into_iter().collect();
        self
    }

    pub fn words(mut self, words: IssueCountWords) -> Self {
        self.words = words;
        self
    }

    /// The surface it stands on, other than the page (`popover`, `card`).
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    /// Whether anything is drawn: a count above zero.
    pub fn shows(&self) -> bool {
        self.critical + self.warning > 0
    }

    /// Whether it is a button, a stop that opens a list.
    pub fn focusable(&self) -> bool {
        self.shows() && !self.list.is_empty()
    }

    pub fn entries(&self) -> &[IssueEntry] {
        &self.list
    }

    /// Its name: every count in words, joined by a comma.
    pub fn name(&self) -> String {
        let mut parts = Vec::new();
        if self.critical > 0 {
            parts.push(say(&self.words.errors, self.critical));
        }
        if self.warning > 0 {
            parts.push(say(&self.words.warnings, self.warning));
        }
        parts.join(", ")
    }

    pub fn width(&self) -> u16 {
        if !self.shows() {
            return 0;
        }
        let g = self.look.glyphs();
        let fig = |mark: &str, n: usize| (text::width(mark) + 1 + grouped(n).len()) as u16;
        let mut w = 2;
        if self.critical > 0 {
            w += fig(g.issue_critical, self.critical);
        }
        if self.warning > 0 {
            w += fig(g.issue_warning, self.warning);
        }
        if self.critical > 0 && self.warning > 0 {
            w += 3;
        }
        w
    }

    fn face_key(&self, state: &IssueCountState) -> String {
        let warn = self.critical == 0;
        let s = match (warn, state.open, state.hovered) {
            (false, true, _) => "open",
            (false, false, true) => "hover",
            (false, false, false) => "rest",
            (true, true, _) => "warning+open",
            (true, false, true) => "warning+hover",
            (true, false, false) => "warning",
        };
        format!("issue-count.base.{s}.face")
    }

    fn paint(&self, key: &str, field: &str) -> Option<Rgba> {
        match self.surface {
            Some(s) => self.look.paint_on(key, field, s),
            None => self.look.paint(key, field),
        }
    }

    /// What the status line says while the face or an entry has focus.
    pub fn tip(&self, state: &IssueCountState) -> Option<String> {
        if state.open {
            let e = self.list.get(state.marked)?;
            return Some(format!("{}: {}", e.label, e.issue));
        }
        (state.focused && self.shows()).then(|| self.name())
    }

    /// A key while the face or the open list has focus.
    pub fn handle(&self, state: &mut IssueCountState, key: KeyPress) -> Option<IssueCountEvent> {
        if !self.focusable() || key.ctrl || key.alt {
            return None;
        }
        let press = matches!(key.key, Key::Enter | Key::Char(' '));
        if !state.open {
            if press && state.focused {
                state.open = true;
                state.marked = 0;
                return Some(IssueCountEvent::Opened);
            }
            return None;
        }
        let n = self.list.len();
        match key.key {
            Key::Escape => {
                state.open = false;
                state.focused = true;
                Some(IssueCountEvent::Shut)
            }
            Key::Down if state.marked + 1 < n => {
                state.marked += 1;
                Some(IssueCountEvent::Moved)
            }
            Key::Up if state.marked > 0 => {
                state.marked -= 1;
                Some(IssueCountEvent::Moved)
            }
            Key::Home => {
                state.marked = 0;
                Some(IssueCountEvent::Moved)
            }
            Key::End => {
                state.marked = n - 1;
                Some(IssueCountEvent::Moved)
            }
            _ if press => {
                state.open = false;
                Some(IssueCountEvent::Go(state.marked.min(n - 1)))
            }
            _ => None,
        }
    }

    /// A pointer event: `face` where the face was drawn, `window` the list's room.
    pub fn pointer(
        &self,
        state: &mut IssueCountState,
        face: Rect,
        window: Rect,
        p: Pointer,
    ) -> Option<IssueCountEvent> {
        if !self.focusable() {
            return None;
        }
        let face = Rect::new(face.x, face.y, self.width().min(face.width), 1);
        let entry = state
            .open
            .then(|| self.list_area(face, window))
            .and_then(|a| self.entry_at(a, p.at));
        match p.kind {
            PointerKind::Move => {
                state.hovered = face.contains(p.at);
                state.hovered_entry = entry;
                if let Some(k) = entry {
                    state.marked = k;
                }
                None
            }
            PointerKind::Press if face.contains(p.at) => {
                state.open = !state.open;
                state.marked = 0;
                Some(if state.open {
                    IssueCountEvent::Opened
                } else {
                    IssueCountEvent::Shut
                })
            }
            PointerKind::Press if entry.is_some() => {
                state.open = false;
                entry.map(IssueCountEvent::Go)
            }
            PointerKind::Press if state.open => {
                state.open = false;
                Some(IssueCountEvent::Shut)
            }
            _ => None,
        }
    }

    /// Where the list lands for a face at `face` in `window`.
    pub fn list_area(&self, face: Rect, window: Rect) -> Rect {
        let w = crate::cells::cols(352.0)
            .min(window.width.saturating_sub(4))
            .max(10)
            .min(window.width);
        let h = (2 * self.list.len() as u16 + 2).min(window.height);
        let x = face.x.min(window.right().saturating_sub(w)).max(window.x);
        let y = if face.y >= window.y + h {
            face.y - h
        } else if face.bottom() + h <= window.bottom() {
            face.bottom()
        } else {
            window.y
        };
        Rect::new(x, y, w, h)
    }

    fn entry_at(&self, list: Rect, at: ratatui::layout::Position) -> Option<usize> {
        let inner = Rect::new(
            list.x + 1,
            list.y + 1,
            list.width.saturating_sub(2),
            list.height.saturating_sub(2),
        );
        if !inner.contains(at) {
            return None;
        }
        let k = ((at.y - inner.y) / 2) as usize;
        (k < self.list.len()).then_some(k)
    }

    /// The open list, to draw last over what lies below: `face` where the face was drawn.
    pub fn popup<'s>(&'s self, state: &'s IssueCountState, face: Rect) -> Option<IssueList<'s, 'a>> {
        (state.open && self.focusable()).then_some(IssueList {
            count: self,
            state,
            face,
        })
    }
}

impl ratatui::widgets::StatefulWidget for &IssueCount<'_> {
    type State = IssueCountState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut IssueCountState) {
        let area = area.intersection(buf.area);
        if !self.shows() || area.width < 3 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let rect = Rect::new(area.x, area.y, self.width().min(area.width), 1);
        let key = self.face_key(state);
        let figure_ink = |k: &str, token: &str| look.paint(k, "ink").unwrap_or_else(|| look.color(token));
        let ground = self.paint(&key, "ground");
        let ground = wash(look, ground, figure_ink("issue-count.base.rest.figure", "critical-ink"));
        let ground = wash(
            look,
            ground,
            figure_ink("issue-count.base.warning.figure", "warning-ink"),
        );
        let edge = self.paint(&key, "edge");
        ends(look, buf, rect, ground, edge);
        let mut base = Style::new();
        if let Some(g) = ground {
            base = base.bg(t(g));
        }
        let end = rect.right() - 1;
        let mut x = rect.x + 1;
        let figure = |buf: &mut Buffer, x: u16, mark: &str, n: usize, ink: Rgba| -> u16 {
            let st = TextRole::Body.style(look).patch(base).fg(t(ink));
            let x = put(buf, x, rect.y, end, mark, st) + 1;
            put(buf, x, rect.y, end, &grouped(n), st)
        };
        if self.critical > 0 {
            let ink = look
                .paint("issue-count.base.rest.figure", "ink")
                .unwrap_or_else(|| look.color("critical-ink"));
            x = figure(buf, x, glyphs.issue_critical, self.critical, ink);
        }
        if self.warning > 0 {
            if self.critical > 0 {
                let rule = look.box_glyphs("radius-control").down;
                let c = edge.unwrap_or_else(|| look.color("border"));
                put(buf, x + 1, rect.y, end, rule, base.fg(t(c)));
                x += 3;
            }
            let ink = look
                .paint("issue-count.base.warning.figure", "ink")
                .unwrap_or_else(|| look.color("warning-ink"));
            figure(buf, x, glyphs.issue_warning, self.warning, ink);
        }
        if state.focused && !state.open && self.focusable() {
            let c = look
                .ring("issue-count.base.focus.face", "ring")
                .unwrap_or_else(|| look.color("ring"));
            ring(look, buf, rect, c);
        }
    }
}

/// The open issues: a box above the face. Drawn last.
#[derive(Debug, Clone)]
pub struct IssueList<'s, 'a> {
    count: &'s IssueCount<'a>,
    state: &'s IssueCountState,
    face: Rect,
}

impl IssueList<'_, '_> {
    pub fn area(&self, window: Rect) -> Rect {
        self.count.list_area(self.face, window)
    }
}

impl Widget for IssueList<'_, '_> {
    fn render(self, window: Rect, buf: &mut Buffer) {
        let window = window.intersection(buf.area);
        let area = self.area(window).intersection(window);
        if area.width < 6 || area.height < 4 {
            return;
        }
        let look = self.count.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let ground = look.color("popover");
        let ink = look.color("popover-foreground");
        Clear.render(area, buf);
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-control"))
            .border_style(Style::new().fg(t(look.color("border"))).bg(t(look.color("background"))));
        let inner = block.inner(area);
        block.render(area, buf);
        buf.set_style(inner, Style::new().bg(t(ground)));
        let marked_ground = look
            .paint_on("issue-count.base.hover.entry", "ground", "popover")
            .unwrap_or(ground);
        let label_ink = look.color("muted-foreground");
        for (k, e) in self.count.list.iter().enumerate() {
            let y = inner.y + 2 * k as u16;
            if y >= inner.bottom() {
                break;
            }
            let marked = self.state.marked == k;
            let mut base = Style::new().bg(t(ground));
            if marked && !bare {
                base = base.bg(t(marked_ground));
                buf.set_style(Rect::new(inner.x, y, inner.width, 2.min(inner.bottom() - y)), base);
            }
            let (mark, mink) = if e.critical {
                (
                    glyphs.issue_critical,
                    look.paint("issue-count.base.rest.figure", "ink")
                        .unwrap_or_else(|| look.color("critical-ink")),
                )
            } else {
                (
                    glyphs.issue_warning,
                    look.paint("issue-count.base.warning.figure", "ink")
                        .unwrap_or_else(|| look.color("warning-ink")),
                )
            };
            let end = inner.right() - 1;
            let mut ms = base.fg(t(mink));
            if marked && bare {
                ms = ms.add_modifier(Modifier::REVERSED);
            }
            let x = put(buf, inner.x + 1, y, end, mark, ms) + 1;
            let room = end.saturating_sub(x) as usize;
            put(
                buf,
                x,
                y,
                end,
                &text::truncate(&e.label, room, glyphs.ellipsis),
                TextRole::Body.style(look).patch(base).fg(t(label_ink)),
            );
            if y + 1 < inner.bottom() {
                put(
                    buf,
                    x,
                    y + 1,
                    end,
                    &text::truncate(&e.issue, room, glyphs.ellipsis),
                    TextRole::Body.style(look).patch(base).fg(t(ink)),
                );
            }
        }
    }
}
