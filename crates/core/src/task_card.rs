//! Task card, from sokkel-design `parts/task-card`.
//!
//! One task on a board: what it is and its state as a chip in its tone, its elapsed time at the head's end,
//! a line from who does it to what it is done to, optional facts, and a row of actions; an action
//! that asks first opens a confirm dialog ([`TaskCard::confirm_dialog`]) whose Cancel says Keep.
//!
//! In cells (no `cells` note yet; sokkel-tui's reading, proposal c13): the card is a box in its
//! paint's edge (`border`), rounded by `radius-surface`, on `card`, padded a column inside the edge
//! (12 px) and a blank row above and below at regular (12 px), none at compact; its pieces (8 px
//! apart) stand with no row between. The head is one row: the title in the body role (450 is not
//! bold in a cell) cut first, its id a column after it in `muted-foreground`, the state a column
//! after that as a status chip ([`Chip`] with its dot, on `card`'s `flatOn` grounds), and the
//! elapsed time at the row's end in its paint's `muted-foreground` as a clock (`4:07`, `1:04:07`).
//! The chip's tone is the state's: paused `warning`, done `good`, failed `critical`, executing
//! `info` (`status-running` and its ink are `info`'s in every theme), pending `neutral` (the
//! contract resolves no chip paint for `status-pending`'s wash: asked); its dot is the state's
//! color (`status-pending`, `status-running`, `warning`, `good`, `critical`). Executing's dot is
//! drawn still: a held pulse (principle 21). The line is the
//! from end's glyph and name, `chevron-right` in `muted-foreground` a column either side, the to
//! end's (glyphs.json has no arrow across). The facts are one wrapping line of terms in
//! `muted-foreground` each a column before its value, two columns between facts. The actions are
//! small buttons a column apart, wrapping (the 4 px above them is no row): outline, a primary one
//! filled, a destructive one destructive. Selected draws the edge in `primary` (the 1 px ring is
//! the edge itself in a cell).

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::cells::gap_rows;
use crate::chip::{Chip, ChipTone};
use crate::dialog::{Confirm, Dialog, DialogWords};
use crate::item_card::frame;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::Look;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// A task's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TaskState {
    #[default]
    Pending,
    Executing,
    Paused,
    Done,
    Failed,
}

impl TaskState {
    /// The state's chip tone and the color token of its dot.
    pub fn chip(self) -> (ChipTone, &'static str) {
        match self {
            TaskState::Pending => (ChipTone::Neutral, "status-pending"),
            TaskState::Executing => (ChipTone::Info, "status-running"),
            TaskState::Paused => (ChipTone::Warning, "warning"),
            TaskState::Done => (ChipTone::Good, "good"),
            TaskState::Failed => (ChipTone::Critical, "critical"),
        }
    }
}

/// A task card's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskCardWords {
    pub pending: String,
    pub executing: String,
    pub paused: String,
    pub done: String,
    pub failed: String,
    /// The elapsed time's name.
    pub elapsed: String,
    /// Between the line's ends, for the status line.
    pub to: String,
    /// The confirm dialog's Cancel.
    pub keep: String,
}

impl Default for TaskCardWords {
    fn default() -> TaskCardWords {
        TaskCardWords {
            pending: "pending".into(),
            executing: "executing".into(),
            paused: "paused".into(),
            done: "done".into(),
            failed: "failed".into(),
            elapsed: "Elapsed".into(),
            to: "to".into(),
            keep: "Keep".into(),
        }
    }
}

impl TaskCardWords {
    pub fn state(&self, state: TaskState) -> &str {
        match state {
            TaskState::Pending => &self.pending,
            TaskState::Executing => &self.executing,
            TaskState::Paused => &self.paused,
            TaskState::Done => &self.done,
            TaskState::Failed => &self.failed,
        }
    }
}

/// One of the card's actions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskAction {
    pub label: String,
    pub primary: bool,
    pub destructive: bool,
    /// Asks first: the question and its detail.
    pub confirm: Option<(String, Option<String>)>,
    /// Why it cannot act now.
    pub reason: Option<String>,
    pub busy: bool,
}

impl TaskAction {
    pub fn new(label: impl Into<String>) -> TaskAction {
        TaskAction {
            label: label.into(),
            ..TaskAction::default()
        }
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// Asks `question` first, with an optional detail under it.
    pub fn confirm(mut self, question: impl Into<String>, detail: Option<&str>) -> Self {
        self.confirm = Some((question.into(), detail.map(str::to_string)));
        self
    }

    pub fn reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    pub fn busy(mut self, on: bool) -> Self {
        self.busy = on;
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskEvent {
    Ignored,
    /// Focus moved to another action, by its place.
    Moved(usize),
    /// An action runs, by its place.
    Run(usize),
    /// An action that asks first: open [`TaskCard::confirm_dialog`] for it.
    Confirm(usize),
}

/// A task card. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct TaskCard<'a> {
    look: &'a Look,
    title: String,
    code: Option<String>,
    state: Option<TaskState>,
    elapsed_ms: Option<u64>,
    from: Option<(String, String)>,
    to: Option<(String, String)>,
    facts: Vec<(String, String)>,
    actions: Vec<TaskAction>,
    selected: bool,
    focus: Option<usize>,
    hovered: Option<usize>,
    words: TaskCardWords,
}

impl<'a> TaskCard<'a> {
    pub fn new(look: &'a Look, title: impl Into<String>) -> TaskCard<'a> {
        TaskCard {
            look,
            title: title.into(),
            code: None,
            state: None,
            elapsed_ms: None,
            from: None,
            to: None,
            facts: Vec::new(),
            actions: Vec::new(),
            selected: false,
            focus: None,
            hovered: None,
            words: TaskCardWords::default(),
        }
    }

    /// Its id.
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    pub fn state(mut self, state: TaskState) -> Self {
        self.state = Some(state);
        self
    }

    /// How long it has run, in ms: the app counts it from its start to its end, or to now while
    /// it runs.
    pub fn elapsed(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }

    /// Who or what does it: a glyph and a name.
    pub fn from(mut self, glyph: impl Into<String>, name: impl Into<String>) -> Self {
        self.from = Some((glyph.into(), name.into()));
        self
    }

    /// What it is done to: a glyph and a name.
    pub fn to(mut self, glyph: impl Into<String>, name: impl Into<String>) -> Self {
        self.to = Some((glyph.into(), name.into()));
        self
    }

    pub fn facts<T: Into<String>, V: Into<String>>(mut self, facts: impl IntoIterator<Item = (T, V)>) -> Self {
        self.facts = facts.into_iter().map(|(t, v)| (t.into(), v.into())).collect();
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = TaskAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    /// Keyboard focus on an action, by its place.
    pub fn focus(mut self, action: Option<usize>) -> Self {
        self.focus = action;
        self
    }

    /// The pointer over an action, by its place.
    pub fn hovered(mut self, action: Option<usize>) -> Self {
        self.hovered = action;
        self
    }

    pub fn words(mut self, words: TaskCardWords) -> Self {
        self.words = words;
        self
    }

    /// The elapsed time as a clock: `4:07`, `1:04:07`.
    pub fn clock(ms: u64) -> String {
        let s = ms / 1000;
        let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
        if h > 0 {
            format!("{h}:{m:02}:{s:02}")
        } else {
            format!("{m}:{s:02}")
        }
    }

    fn button(&self, k: usize) -> Button<'a> {
        let a = &self.actions[k];
        let variant = if a.destructive {
            ButtonVariant::Destructive
        } else if a.primary {
            ButtonVariant::Default
        } else {
            ButtonVariant::Outline
        };
        Button::new(self.look, a.label.clone())
            .size(ButtonSize::Sm)
            .variant(variant)
            .busy(a.busy, 0)
            .reason(a.reason.clone())
            .disabled(a.reason.is_some())
            .focused(self.focus == Some(k))
            .hovered(self.hovered == Some(k))
    }

    /// The state as its status chip, standing on the card.
    pub fn state_chip(&self) -> Option<Chip<'a>> {
        let state = self.state?;
        let (tone, dot) = state.chip();
        Some(
            Chip::new(self.look, self.words.state(state))
                .tone(tone)
                .dot(self.look.color(dot))
                .on("card"),
        )
    }

    /// The body's room across, inside the edge and the padding.
    fn room(width: u16) -> u16 {
        width.saturating_sub(4)
    }

    /// The actions laid out at `width`, a column apart, wrapping: each one's (column, line).
    fn action_places(&self, width: u16) -> Vec<(u16, u16)> {
        let room = TaskCard::room(width);
        let (mut x, mut line) = (0u16, 0u16);
        let mut out = Vec::new();
        for k in 0..self.actions.len() {
            let w = self.button(k).width();
            if x > 0 && x + w > room {
                x = 0;
                line += 1;
            }
            out.push((x, line));
            x += w + 1;
        }
        out
    }

    /// The facts laid out at `width`, two columns apart, wrapping: each one's (column, line).
    fn fact_places(&self, width: u16) -> Vec<(u16, u16)> {
        let room = TaskCard::room(width);
        let (mut x, mut line) = (0u16, 0u16);
        let mut out = Vec::new();
        for (t, v) in &self.facts {
            let w = (text::width(t) + 1 + text::width(v)) as u16;
            if x > 0 && x + w > room {
                x = 0;
                line += 1;
            }
            out.push((x, line));
            x += w + 2;
        }
        out
    }

    fn has_line(&self) -> bool {
        self.from.is_some() || self.to.is_some()
    }

    /// The rows it takes at `width` columns, its edge included.
    pub fn height(&self, width: u16) -> u16 {
        let pad = gap_rows(self.look, 12.0);
        let facts = self.fact_places(width).last().map_or(0, |p| p.1 + 1);
        let actions = self.action_places(width).last().map_or(0, |p| p.1 + 1);
        2 + 2 * pad + 1 + u16::from(self.has_line()) + facts + actions
    }

    /// Each action's place when drawn at `area`, by its index.
    pub fn action_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        let pad = gap_rows(self.look, 12.0);
        let facts = self.fact_places(area.width).last().map_or(0, |p| p.1 + 1);
        let y = area.y + 1 + pad + 1 + u16::from(self.has_line()) + facts;
        self.action_places(area.width)
            .into_iter()
            .enumerate()
            .map(|(k, (dx, line))| (k, Rect::new(area.x + 2 + dx, y + line, self.button(k).width(), 1)))
            .filter(|(_, r)| r.bottom() < area.bottom())
            .collect()
    }

    /// The actions Tab reaches, in order: each but one disabled without a reason.
    fn stops(&self) -> Vec<usize> {
        (0..self.actions.len())
            .filter(|&k| self.button(k).focusable())
            .collect()
    }

    /// What the status line says while an action has focus: its reason, where it cannot act.
    pub fn tip(&self) -> Option<String> {
        let k = self.focus?;
        self.actions.get(k)?.reason.clone()
    }

    /// The line's words for the status line: `ada to harbor`.
    pub fn line_words(&self) -> Option<String> {
        match (&self.from, &self.to) {
            (Some((_, f)), Some((_, t))) => Some(format!("{f} {} {t}", self.words.to)),
            (Some((_, f)), None) => Some(f.clone()),
            (None, Some((_, t))) => Some(format!("{} {t}", self.words.to)),
            _ => None,
        }
    }

    /// The press of action `k`: it runs, or asks first.
    fn press(&self, k: usize) -> TaskEvent {
        let Some(a) = self.actions.get(k) else {
            return TaskEvent::Ignored;
        };
        if !self.button(k).presses(KeyPress::new(Key::Enter)) {
            return TaskEvent::Ignored;
        }
        if a.confirm.is_some() {
            TaskEvent::Confirm(k)
        } else {
            TaskEvent::Run(k)
        }
    }

    /// A key while the card's actions have focus. Tab and Shift+Tab move between them and pass on
    /// at the ends (Ignored); Enter or Space runs the focused one, or asks first.
    pub fn handle(&self, key: KeyPress) -> TaskEvent {
        if key.ctrl || key.alt {
            return TaskEvent::Ignored;
        }
        let stops = self.stops();
        let at = self.focus.and_then(|f| stops.iter().position(|&s| s == f));
        match key.key {
            Key::Tab => match at {
                None if !stops.is_empty() => TaskEvent::Moved(stops[0]),
                Some(a) if a + 1 < stops.len() => TaskEvent::Moved(stops[a + 1]),
                _ => TaskEvent::Ignored,
            },
            Key::BackTab => match at {
                None if !stops.is_empty() => TaskEvent::Moved(stops[stops.len() - 1]),
                Some(a) if a > 0 => TaskEvent::Moved(stops[a - 1]),
                _ => TaskEvent::Ignored,
            },
            Key::Enter | Key::Char(' ') => self.focus.map_or(TaskEvent::Ignored, |k| self.press(k)),
            _ => TaskEvent::Ignored,
        }
    }

    /// A press on an action of the card drawn at `area`.
    pub fn pointer(&self, area: Rect, p: Pointer) -> TaskEvent {
        if p.kind != PointerKind::Press {
            return TaskEvent::Ignored;
        }
        self.action_areas(area)
            .into_iter()
            .find(|(_, r)| r.contains(p.at))
            .map_or(TaskEvent::Ignored, |(k, _)| self.press(k))
    }

    /// The action under `at` in the card drawn at `area`, for its hover.
    pub fn action_at(&self, area: Rect, at: ratatui::layout::Position) -> Option<usize> {
        self.action_areas(area)
            .into_iter()
            .find(|(_, r)| r.contains(at))
            .map(|(k, _)| k)
    }

    /// The confirm dialog for action `k` that asks first: its question, its detail, its answer
    /// (destructive for a destructive action) and Keep for Cancel.
    pub fn confirm_dialog(&self, k: usize) -> Option<Dialog<'a>> {
        let a = self.actions.get(k)?;
        let (question, detail) = a.confirm.as_ref()?;
        let mut confirm = Confirm::new(a.label.clone());
        if a.destructive {
            confirm = confirm.destructive();
        }
        let mut d = Dialog::new(self.look, question.clone())
            .confirm(confirm)
            .words(DialogWords {
                cancel: self.words.keep.clone(),
                ..DialogWords::default()
            });
        if let Some(detail) = detail {
            d = d.description(detail.clone());
        }
        Some(d)
    }
}

impl Widget for &TaskCard<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 10 || area.height < 3 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let key = if self.selected {
            "task-card.base.selected.container"
        } else {
            "task-card.base.rest.container"
        };
        let paint = |field: &str, or: &str| look.paint(key, field).unwrap_or_else(|| look.color(or));
        let ink = paint("ink", "card-foreground");
        let edge = paint("edge", "border");
        frame(look, buf, area, "radius-surface", edge, paint("ground", "card"), ink);

        let x = area.x + 2;
        let right = area.right().saturating_sub(2);
        let bottom = area.bottom().saturating_sub(1);
        let put = |buf: &mut Buffer, x: u16, y: u16, s: &str, st: Style| -> u16 {
            if y < bottom && x < right {
                buf.set_stringn(x, y, s, (right - x) as usize, st).0
            } else {
                x
            }
        };
        let quiet = look.color("muted-foreground");
        let mut y = area.y + 1 + gap_rows(look, 12.0);

        // The head: the title cut first, the id, the state; the elapsed time at the end.
        let elapsed = self.elapsed_ms.map(TaskCard::clock).unwrap_or_default();
        let ew = text::width(&elapsed) as u16;
        if ew > 0 {
            let e_ink = look.paint("task-card.base.rest.elapsed", "ink").unwrap_or(quiet);
            put(
                buf,
                right.saturating_sub(ew),
                y,
                &elapsed,
                TextRole::Help.style(look).fg(t(e_ink)),
            );
        }
        let code_w = self.code.as_ref().map_or(0, |c| text::width(c) as u16 + 1);
        let chip = self.state_chip();
        let state_w = chip.as_ref().map_or(0, |c| c.width() + 1);
        let room = right.saturating_sub(x).saturating_sub(if ew > 0 { ew + 1 } else { 0 });
        let title_room = room.saturating_sub(code_w + state_w).max(room.min(8));
        let title = text::truncate(&self.title, title_room as usize, glyphs.ellipsis);
        let mut hx = put(buf, x, y, &title, TextRole::Body.style(look).fg(t(ink)));
        let head_end = x + room;
        if let Some(c) = &self.code
            && hx + 1 < head_end
        {
            let c = text::truncate(c, (head_end - hx - 1) as usize, glyphs.ellipsis);
            hx = put(buf, hx + 1, y, &c, TextRole::Help.style(look).fg(t(quiet)));
        }
        if let Some(c) = &chip
            && hx + 5 < head_end
        {
            let w = c.width().min(head_end - hx - 1);
            c.render(Rect::new(hx + 1, y, w, 1), buf);
        }
        y += 1;

        // The line: from's glyph and name, the chevron, to's.
        if self.has_line() {
            let mut lx = x;
            let end = |buf: &mut Buffer, lx: u16, (g, n): &(String, String)| -> u16 {
                let mut lx = lx;
                if !g.is_empty() {
                    lx = put(buf, lx, y, g, Style::new().fg(t(quiet))) + 1;
                }
                put(buf, lx, y, n, TextRole::Body.style(look).fg(t(ink)))
            };
            if let Some(f) = &self.from {
                lx = end(buf, lx, f) + 1;
            }
            if self.to.is_some() {
                lx = put(buf, lx, y, glyphs.chevron, Style::new().fg(t(quiet))) + 1;
            }
            if let Some(to) = &self.to {
                end(buf, lx, to);
            }
            y += 1;
        }

        // The facts in one wrapping line.
        let places = self.fact_places(area.width);
        for ((term, value), (dx, line)) in self.facts.iter().zip(&places) {
            let fx = put(buf, x + dx, y + line, term, TextRole::Help.style(look).fg(t(quiet)));
            put(buf, fx + 1, y + line, value, TextRole::Body.style(look).fg(t(ink)));
        }

        // The actions.
        for (k, r) in self.action_areas(area) {
            self.button(k).render(r, buf);
        }
    }
}
