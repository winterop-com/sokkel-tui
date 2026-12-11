//! Board item panel, from sokkel-design `parts/board-item-panel`.
//!
//! One work item of a board as a side panel's tab holds it: a head with the item's code over its
//! title and a line of its column's chip and its labels, then its description, its fields, its
//! checklist and its activity, each a section of its own, drawn only when given. The checklist
//! (BoardChecklist in the web) is headed by the steps done of the steps in all, a bar filled as
//! far, and each step a box that ticks it, a done step's words struck through and quiet. The steps
//! are held by the app: a tick is an event ([`BoardItemEvent::Step`]); without
//! [`BoardItemPanel::editable`] they are read only. It has no ground of its own: it stands on the
//! side panel's. Taller than its room, it scrolls in the room's [`crate::Scroll`], measured by
//! [`BoardItemPanel::height`].
//!
//! In cells (no `cells` note yet; sokkel-tui's reading, proposal c13): the head pads two columns
//! across (16 px) and a blank row above and below at regular (12 px), none at compact, its pieces
//! (8 px apart) with no row between: the code in `muted-foreground`, the title in the detail-title
//! role in its paint's ink, wrapping, then the chips a column apart (6 px), wrapping. A chip is its
//! words padded a column each side on `secondary` in `secondary-foreground`, the badge role, the
//! column's icon a column before its label; labels are drawn as the same chip until the public
//! chip lands. A rule in `border` under the head. Each section is parts/detail-pane's: padded as
//! the head, its heading `text.badge` upper case in its paint's ink (`muted-foreground`), a rule
//! under every section but the last. The description wraps in the body role; the fields are terms in `muted-foreground` in one
//! column (the longest, at most 40 percent) and their values two columns on, a missing one the
//! quiet dash. The checklist's bar is one row of `rule-heavy`: `primary` as far as the share done,
//! the track's `muted` past it, the light `rule` past it without color. A step is a row a column
//! into the padding at each side (the -4 px inset rounds out to a column), the box (`checkbox-off`,
//! `checkbox-on` in `primary` when done) where the heading starts, its words a
//! column after it (10 px), wrapping under themselves; done, in `muted-foreground` struck through.
//! Hover puts the row on its hover paint. Keyboard focus is `focus-ring-start` and
//! `focus-ring-end` in `ring` beside the box. Read only, the box is in `faint` and the words in
//! `muted-foreground`: the step's `readOnly` fade has no colors to draw (proposal c13). The
//! activity is a row an event, oldest first: a `status-dot` in `muted-foreground`, the title, the
//! time at the row's end in `muted-foreground`, its detail under the title in `muted-foreground`.

use crate::cells::gap_rows;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::table::count;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The panel's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardItemWords {
    pub description: String,
    pub fields: String,
    pub activity: String,
    /// The checklist's heading: `{done}` and `{total}` written in.
    pub checklist_title: String,
    /// The checklist's bar's name.
    pub checklist_progress: String,
}

impl Default for BoardItemWords {
    fn default() -> BoardItemWords {
        BoardItemWords {
            description: "Description".into(),
            fields: "Fields".into(),
            activity: "Activity".into(),
            checklist_title: "Checklist {done}/{total}".into(),
            checklist_progress: "Checklist done".into(),
        }
    }
}

impl BoardItemWords {
    /// `Checklist 2/4`.
    pub fn checklist(&self, done: usize, total: usize) -> String {
        self.checklist_title
            .replace("{done}", &count(done))
            .replace("{total}", &count(total))
    }
}

/// One step of the checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistStep {
    pub text: String,
    pub done: bool,
}

impl ChecklistStep {
    pub fn new(text: impl Into<String>, done: bool) -> ChecklistStep {
        ChecklistStep {
            text: text.into(),
            done,
        }
    }
}

/// One thing that happened to the item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityEvent {
    pub title: String,
    pub time: String,
    pub detail: Option<String>,
}

impl ActivityEvent {
    pub fn new(title: impl Into<String>, time: impl Into<String>) -> ActivityEvent {
        ActivityEvent {
            title: title.into(),
            time: time.into(),
            detail: None,
        }
    }

    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardItemEvent {
    Ignored,
    /// Focus moved to another step, by its place.
    Moved(usize),
    /// A step was ticked (true) or unticked, by its place: the app changes it.
    Step(usize, bool),
}

/// The sections, in the order drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Description,
    Fields,
    Checklist,
    Activity,
}

/// A board item panel.
#[derive(Debug, Clone)]
pub struct BoardItemPanel<'a> {
    look: &'a Look,
    code: Option<String>,
    title: String,
    state: Option<(String, Option<&'a str>)>,
    labels: Vec<String>,
    description: Option<String>,
    fields: Vec<(String, Option<String>)>,
    checklist: Vec<ChecklistStep>,
    editable: bool,
    activity: Vec<ActivityEvent>,
    focus: Option<usize>,
    hovered: Option<usize>,
    words: BoardItemWords,
}

impl<'a> BoardItemPanel<'a> {
    pub fn new(look: &'a Look, title: impl Into<String>) -> BoardItemPanel<'a> {
        BoardItemPanel {
            look,
            code: None,
            title: title.into(),
            state: None,
            labels: Vec::new(),
            description: None,
            fields: Vec::new(),
            checklist: Vec::new(),
            editable: false,
            activity: Vec::new(),
            focus: None,
            hovered: None,
            words: BoardItemWords::default(),
        }
    }

    /// The item's code over its title (`HRB-142`).
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// The column it stands in: its label, and its icon before it.
    pub fn state(mut self, label: impl Into<String>, icon: Option<&'a str>) -> Self {
        self.state = Some((label.into(), icon));
        self
    }

    pub fn labels<S: Into<String>>(mut self, labels: impl IntoIterator<Item = S>) -> Self {
        self.labels = labels.into_iter().map(Into::into).collect();
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Its fields as terms beside values; `None` is the quiet dash.
    pub fn fields<T: Into<String>, V: Into<String>>(
        mut self,
        fields: impl IntoIterator<Item = (T, Option<V>)>,
    ) -> Self {
        self.fields = fields.into_iter().map(|(t, v)| (t.into(), v.map(Into::into))).collect();
        self
    }

    pub fn checklist(mut self, steps: impl IntoIterator<Item = ChecklistStep>) -> Self {
        self.checklist = steps.into_iter().collect();
        self
    }

    /// The app hears a tick (onChecklistChange): the steps take keys and presses. Without it they
    /// are read only.
    pub fn editable(mut self, on: bool) -> Self {
        self.editable = on;
        self
    }

    /// What happened to it, oldest first.
    pub fn activity(mut self, events: impl IntoIterator<Item = ActivityEvent>) -> Self {
        self.activity = events.into_iter().collect();
        self
    }

    /// Keyboard focus on a step's box, by its place.
    pub fn focus(mut self, step: Option<usize>) -> Self {
        self.focus = step;
        self
    }

    /// The pointer over a step, by its place.
    pub fn hovered(mut self, step: Option<usize>) -> Self {
        self.hovered = step;
        self
    }

    pub fn words(mut self, words: BoardItemWords) -> Self {
        self.words = words;
        self
    }

    /// The steps done.
    pub fn done(&self) -> usize {
        self.checklist.iter().filter(|s| s.done).count()
    }

    /// The share of steps done, 0 to 1.
    pub fn share(&self) -> f64 {
        if self.checklist.is_empty() {
            0.0
        } else {
            self.done() as f64 / self.checklist.len() as f64
        }
    }

    fn parts(&self) -> Vec<Part> {
        let mut p = Vec::new();
        if self.description.as_ref().is_some_and(|d| !d.trim().is_empty()) {
            p.push(Part::Description);
        }
        if !self.fields.is_empty() {
            p.push(Part::Fields);
        }
        if !self.checklist.is_empty() {
            p.push(Part::Checklist);
        }
        if !self.activity.is_empty() {
            p.push(Part::Activity);
        }
        p
    }

    fn pad_y(&self) -> u16 {
        gap_rows(self.look, 12.0)
    }

    fn room(width: u16) -> u16 {
        width.saturating_sub(4).max(1)
    }

    fn title_lines(&self, width: u16) -> Vec<String> {
        text::wrap(&self.title, BoardItemPanel::room(width) as usize)
    }

    /// The chips: the column's, then the labels; each one's words.
    fn chips(&self) -> Vec<String> {
        let mut c = Vec::new();
        if let Some((label, icon)) = &self.state {
            c.push(match icon {
                Some(i) => format!("{i} {label}"),
                None => label.clone(),
            });
        }
        c.extend(self.labels.iter().cloned());
        c
    }

    /// The chips laid out at `width`, a column apart, wrapping: each one's (column, line).
    fn chip_places(&self, width: u16) -> Vec<(u16, u16)> {
        let room = BoardItemPanel::room(width);
        let (mut x, mut line) = (0u16, 0u16);
        let mut out = Vec::new();
        for c in self.chips() {
            let w = (text::width(&c) + 2) as u16;
            if x > 0 && x + w > room {
                x = 0;
                line += 1;
            }
            out.push((x, line));
            x += w + 1;
        }
        out
    }

    fn head_rows(&self, width: u16) -> u16 {
        let chips = self.chip_places(width).last().map_or(0, |p| p.1 + 1);
        2 * self.pad_y() + u16::from(self.code.is_some()) + self.title_lines(width).len() as u16 + chips
    }

    fn term_w(&self, width: u16) -> u16 {
        let w = BoardItemPanel::room(width);
        (self.fields.iter().map(|(t, _)| text::width(t)).max().unwrap_or(0) as u16).min(w * 2 / 5)
    }

    fn field_lines(&self, width: u16) -> Vec<Vec<String>> {
        let room = BoardItemPanel::room(width)
            .saturating_sub(2 + self.term_w(width))
            .max(1);
        self.fields
            .iter()
            .map(|(_, v)| match v {
                Some(v) => text::wrap(v, room as usize),
                None => vec![String::new()],
            })
            .collect()
    }

    fn box_w(&self) -> u16 {
        text::width(self.look.glyphs().checkbox_off) as u16
    }

    /// A step's words wrapped beside its box.
    fn step_lines(&self, step: &ChecklistStep, width: u16) -> Vec<String> {
        let room = BoardItemPanel::room(width).saturating_sub(self.box_w() + 1).max(1);
        text::wrap(&step.text, room as usize)
    }

    fn activity_lines(&self, e: &ActivityEvent, width: u16) -> Vec<String> {
        let room = BoardItemPanel::room(width).saturating_sub(2).max(1);
        e.detail
            .as_ref()
            .map_or_else(Vec::new, |d| text::wrap(d, room as usize))
    }

    /// A section's rows inside its padding, its heading included.
    fn part_rows(&self, p: Part, width: u16) -> u16 {
        1 + match p {
            Part::Description => text::wrap(
                self.description.as_deref().unwrap_or(""),
                BoardItemPanel::room(width) as usize,
            )
            .len() as u16,
            Part::Fields => self.field_lines(width).iter().map(|l| l.len().max(1) as u16).sum(),
            Part::Checklist => {
                1 + self
                    .checklist
                    .iter()
                    .map(|s| self.step_lines(s, width).len() as u16)
                    .sum::<u16>()
            }
            Part::Activity => self
                .activity
                .iter()
                .map(|e| 1 + self.activity_lines(e, width).len() as u16)
                .sum(),
        }
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        let parts = self.parts();
        let mut h = self.head_rows(width) + 1;
        for (i, &p) in parts.iter().enumerate() {
            h += 2 * self.pad_y() + self.part_rows(p, width) + u16::from(i + 1 < parts.len());
        }
        h
    }

    /// Each step's row when drawn at `area`, by its place: the whole row, a column into the
    /// padding at each side.
    pub fn step_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        let mut y = area.y + self.head_rows(area.width) + 1;
        let parts = self.parts();
        for (i, &p) in parts.iter().enumerate() {
            y += self.pad_y();
            if p == Part::Checklist {
                y += 2;
                let mut out = Vec::new();
                for (k, s) in self.checklist.iter().enumerate() {
                    let h = self.step_lines(s, area.width).len() as u16;
                    out.push((k, Rect::new(area.x + 1, y, area.width.saturating_sub(2), h)));
                    y += h;
                }
                return out;
            }
            y += self.part_rows(p, area.width) + self.pad_y() + u16::from(i + 1 < parts.len());
        }
        Vec::new()
    }

    /// What the status line says while a step has focus: the bar's name and the share done.
    pub fn tip(&self) -> Option<String> {
        self.focus?;
        Some(format!(
            "{} {}%",
            self.words.checklist_progress,
            (self.share() * 100.0).round() as i64
        ))
    }

    /// A key while a step has focus. Tab and Shift+Tab (and Down and Up) move from one step's box
    /// to the next and pass on at the ends (Ignored); Space or Enter ticks or unticks it. Read
    /// only, nothing.
    pub fn handle(&self, key: KeyPress) -> BoardItemEvent {
        let n = self.checklist.len();
        if !self.editable || key.ctrl || key.alt || n == 0 {
            return BoardItemEvent::Ignored;
        }
        match (key.key, self.focus) {
            (Key::Tab | Key::Down, None) => BoardItemEvent::Moved(0),
            (Key::BackTab | Key::Up, None) => BoardItemEvent::Moved(n - 1),
            (Key::Tab | Key::Down, Some(k)) if k + 1 < n => BoardItemEvent::Moved(k + 1),
            (Key::BackTab | Key::Up, Some(k)) if k > 0 => BoardItemEvent::Moved(k - 1),
            (Key::Enter | Key::Char(' '), Some(k)) if k < n => BoardItemEvent::Step(k, !self.checklist[k].done),
            _ => BoardItemEvent::Ignored,
        }
    }

    /// The step under `at` in the panel drawn at `area`.
    pub fn step_at(&self, area: Rect, at: Position) -> Option<usize> {
        self.step_areas(area)
            .into_iter()
            .find(|(_, r)| r.contains(at))
            .map(|(k, _)| k)
    }

    /// A press anywhere on a step's row ticks or unticks it.
    pub fn pointer(&self, area: Rect, p: Pointer) -> BoardItemEvent {
        if !self.editable || p.kind != PointerKind::Press {
            return BoardItemEvent::Ignored;
        }
        self.step_at(area, p.at).map_or(BoardItemEvent::Ignored, |k| {
            BoardItemEvent::Step(k, !self.checklist[k].done)
        })
    }

    fn paint(&self, key: &str, field: &str, or: &str) -> Rgba {
        self.look
            .paint(&format!("board-item-panel.base.{key}"), field)
            .unwrap_or_else(|| self.look.color(or))
    }
}

impl Widget for &BoardItemPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 10 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let pad = self.pad_y();
        let (x, right) = (area.x + 2, area.right().saturating_sub(2));
        let put = |buf: &mut Buffer, x: u16, y: u16, s: &str, st: Style| -> u16 {
            if y < area.bottom() && x < right {
                buf.set_stringn(x, y, s, (right - x) as usize, st).0
            } else {
                x
            }
        };
        let rule_at = |buf: &mut Buffer, y: u16, c: Rgba| {
            if y < area.bottom() {
                for rx in area.x..area.right() {
                    buf[(rx, y)].set_symbol(glyphs.rule).set_fg(t(c));
                }
            }
        };
        let ink = look.color("foreground");
        let quiet = look.color("muted-foreground");
        let body = TextRole::Body.style(look).fg(t(ink));
        let mut y = area.y + pad;

        // The head: the code, the title, the chips.
        if let Some(c) = &self.code {
            let c = text::truncate(c, BoardItemPanel::room(area.width) as usize, glyphs.ellipsis);
            put(
                buf,
                x,
                y,
                &c,
                TextRole::Help
                    .style(look)
                    .fg(t(self.paint("rest.code", "ink", "muted-foreground"))),
            );
            y += 1;
        }
        let title_ink = self.paint("rest.title", "ink", "foreground");
        for line in self.title_lines(area.width) {
            put(buf, x, y, &line, TextRole::DetailTitle.style(look).fg(t(title_ink)));
            y += 1;
        }
        let chip = TextRole::Badge
            .style(look)
            .bg(t(self.paint("rest.stateChip", "ground", "secondary")))
            .fg(t(self.paint("rest.stateChip", "ink", "secondary-foreground")));
        let places = self.chip_places(area.width);
        for (words, (dx, line)) in self.chips().iter().zip(&places) {
            put(buf, x + dx, y + line, &format!(" {words} "), chip);
        }
        y += places.last().map_or(0, |p| p.1 + 1) + pad;
        rule_at(buf, y, self.paint("rest.head", "rule", "border"));
        y += 1;

        // The sections.
        let heading = TextRole::Badge
            .style(look)
            .fg(t(self.paint("rest.heading", "ink", "faint")));
        let parts = self.parts();
        for (i, &p) in parts.iter().enumerate() {
            y += pad;
            let title = match p {
                Part::Description => self.words.description.clone(),
                Part::Fields => self.words.fields.clone(),
                Part::Checklist => self.words.checklist(self.done(), self.checklist.len()),
                Part::Activity => self.words.activity.clone(),
            };
            let room = BoardItemPanel::room(area.width) as usize;
            put(
                buf,
                x,
                y,
                &text::truncate(&title.to_uppercase(), room, glyphs.ellipsis),
                heading,
            );
            y += 1;
            match p {
                Part::Description => {
                    for line in text::wrap(self.description.as_deref().unwrap_or(""), room) {
                        put(buf, x, y, &line, body);
                        y += 1;
                    }
                }
                Part::Fields => {
                    let tw = self.term_w(area.width);
                    let term = TextRole::Help.style(look).fg(t(quiet));
                    for ((k, v), lines) in self.fields.iter().zip(self.field_lines(area.width)) {
                        put(buf, x, y, &text::truncate(k, tw as usize, glyphs.ellipsis), term);
                        let vx = x + tw + 2;
                        match v {
                            Some(_) => {
                                for (n, line) in lines.iter().enumerate() {
                                    put(buf, vx, y + n as u16, line, body);
                                }
                                y += lines.len().max(1) as u16;
                            }
                            None => {
                                put(buf, vx, y, glyphs.missing, Style::new().fg(t(look.color("faint"))));
                                y += 1;
                            }
                        }
                    }
                }
                Part::Checklist => {
                    // The bar: the fill as far as the share done, the track past it.
                    let w = right.saturating_sub(x);
                    let filled = (self.share() * w as f64).round() as u16;
                    let fill = self.paint("rest.fill", "ground", "primary");
                    let track = self.paint("rest.progress", "ground", "muted");
                    if y < area.bottom() {
                        for k in 0..w {
                            let (g, c) = if k < filled {
                                (glyphs.heavy_rule, fill)
                            } else if bare {
                                (glyphs.rule, track)
                            } else {
                                (glyphs.heavy_rule, track)
                            };
                            buf[(x + k, y)].set_symbol(g).set_fg(t(c));
                        }
                    }
                    y += 1;
                    for (k, s) in self.checklist.iter().enumerate() {
                        let lines = self.step_lines(s, area.width);
                        let h = lines.len() as u16;
                        if self.editable && self.hovered == Some(k) && !bare {
                            let row = Rect::new(area.x + 1, y, area.width.saturating_sub(2), h).intersection(area);
                            buf.set_style(row, Style::new().bg(t(self.paint("hover.step", "ground", "muted"))));
                        }
                        let (g, c) = match (s.done, self.editable) {
                            (true, true) => (glyphs.checkbox_on, self.paint("checked.box", "ground", "primary")),
                            (false, true) => (glyphs.checkbox_off, look.color("muted-foreground")),
                            (true, false) => (glyphs.checkbox_on, look.color("faint")),
                            (false, false) => (glyphs.checkbox_off, look.color("faint")),
                        };
                        put(buf, x, y, g, Style::new().fg(t(c)));
                        let label_ink = if s.done || !self.editable {
                            self.paint("checked.stepLabel", "ink", "muted-foreground")
                        } else {
                            ink
                        };
                        let mut st = TextRole::Body.style(look).fg(t(label_ink));
                        if s.done {
                            st = st.add_modifier(Modifier::CROSSED_OUT);
                        }
                        let lx = x + self.box_w() + 1;
                        for (n, line) in lines.iter().enumerate() {
                            put(buf, lx, y + n as u16, line, st);
                        }
                        if self.editable && self.focus == Some(k) && y < area.bottom() {
                            if bare {
                                buf.set_style(
                                    Rect::new(x, y, self.box_w(), 1),
                                    Style::new().add_modifier(Modifier::REVERSED),
                                );
                            } else {
                                let ring = look
                                    .ring("board-item-panel.base.focus.box", "outline")
                                    .unwrap_or_else(|| look.color("ring"));
                                buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                                buf[(x + self.box_w(), y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                            }
                        }
                        y += h;
                    }
                }
                Part::Activity => {
                    let help = TextRole::Help.style(look).fg(t(quiet));
                    for e in &self.activity {
                        put(buf, x, y, glyphs.status_dot, Style::new().fg(t(quiet)));
                        let tw = text::width(&e.time) as u16;
                        let title_room = right.saturating_sub(x + 2).saturating_sub(tw + 1) as usize;
                        put(
                            buf,
                            x + 2,
                            y,
                            &text::truncate(&e.title, title_room, glyphs.ellipsis),
                            body,
                        );
                        put(buf, right.saturating_sub(tw), y, &e.time, help);
                        y += 1;
                        for line in self.activity_lines(e, area.width) {
                            put(buf, x + 2, y, &line, help);
                            y += 1;
                        }
                    }
                }
            }
            y += pad;
            if i + 1 < parts.len() {
                rule_at(buf, y, self.paint("rest.section", "rule", "border"));
                y += 1;
            }
        }
    }
}
