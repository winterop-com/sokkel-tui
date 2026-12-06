//! RepeatedGroup, from sokkel-design `parts/repeated-group`.
//!
//! A group of fields asked again for each of several things (a run's steps): a head with the
//! group's name, its required mark, the issue mark for the group as a whole and Add at its end; a
//! description under it; then each row in a box of its own, headed by its name with Move up, Move
//! down and Remove at its end, over the row's fields, which the app draws in the room the group
//! gives them ([`RepeatedState::field_areas`]). Add goes at `max` rows and Remove at `min`; Move
//! needs more than one row, and is shut on the first row (up) and the last (down).
//!
//! In cells (the spec's `cells` note) the head, a row's head and the description are one row
//! each. A row is a box in its edge's color, corners by `radius-surface`, one column of padding
//! across and, at regular, a blank row inside its edges and between its head and its fields (none
//! at compact); boxes stand edge to edge. The row's name is in the badge role; Move up and Move
//! down are three columns, the arrow with a column each side, a shut one faded; Remove is the
//! button's ghost in `muted-foreground`; Add is the button's ghost. Keyboard focus is the ring
//! beside each button, and the group's issues are said in the status line while its title has
//! focus.
//!
//! Inside a `RepeatedDrag` ([`RepeatedGroup::drags`]) each row of a group that moves its rows has
//! a grip: `grip-vertical` in the icon button's ink, a column with a column's gap before the box,
//! level with the row's head, so the boxes stand two columns in. With the grip focused, Up and
//! Down move the row a place, the focus following it; Space or Enter picks it up and puts it down;
//! Escape puts a picked-up row back where it was picked up. A press on the grip picks the row up,
//! a drag over another row's box moves it there, and letting go puts it down. As in the sortable
//! grid (proposal c13) nothing can be drawn lifted at 40 percent and no copy follows the pointer:
//! the held row moves through the group itself, the others moving aside, its box's edge drawn in
//! `ring` while it is held ([`RepeatedState::lifted`]). What a screen reader hears (`Move Item 2`,
//! `Item 2 moved to 1 of 3`) is the status line's tip ([`RepeatedGroup::tip`]).

use crate::button::{Button, ButtonSize, ButtonVariant, IconPlace};
use crate::field_frame::{self, Frame};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::sortable_grid::SortableWords;
use crate::text::{self, TextRole};
use crate::text_field::{Issue, RequiredMark, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, StatefulWidget, Widget};

/// The words a repeated group says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatedWords {
    pub add: String,
    pub remove: String,
    pub move_up: String,
    pub move_down: String,
    /// `{place}` written in, counted from 1.
    pub item: String,
    /// `{action}` and `{item}` written in: a row button's name.
    pub item_action: String,
    pub first: String,
    pub last: String,
    pub required: String,
    pub issue_critical: String,
    pub issue_warning: String,
}

impl Default for RepeatedWords {
    fn default() -> RepeatedWords {
        RepeatedWords {
            add: "Add".into(),
            remove: "Remove".into(),
            move_up: "Move up".into(),
            move_down: "Move down".into(),
            item: "Item {place}".into(),
            item_action: "{action}: {item}".into(),
            first: "Already first".into(),
            last: "Already last".into(),
            required: "required".into(),
            issue_critical: "Error: ".into(),
            issue_warning: "Warning: ".into(),
        }
    }
}

/// A stop in the group, in Tab order ([`RepeatedGroup::stops`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatedFocus {
    #[default]
    None,
    /// The title: a form's issue count goes to it; not a Tab stop.
    Title,
    Add,
    Mark,
    /// A row's drag grip, inside a `RepeatedDrag`.
    Grip(usize),
    MoveUp(usize),
    MoveDown(usize),
    Remove(usize),
    /// Where a row's own fields come in Tab order: the app's stops.
    Fields(usize),
}

/// What a key or a press asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatedEvent {
    Ignored,
    Hovered,
    /// A row to add at the end (`onAdd`).
    Add,
    /// The row at this place to take out (`onRemove`).
    Remove(usize),
    /// The row at `from` to move to `to` (`onMove`); focus follows it.
    Move {
        from: usize,
        to: usize,
    },
    /// A shut Move was pressed: it says why ([`RepeatedGroup::tip`]).
    Shut,
    /// A row was picked up by its grip, by its place.
    Picked(usize),
    /// The row picked up was put down where it is now.
    Dropped(usize),
    IssuesOpened,
    IssuesClosed,
}

/// The focus, the pointer and where things landed: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct RepeatedState {
    pub focus: RepeatedFocus,
    pub hover: Option<RepeatedFocus>,
    pub issue_open: bool,
    /// A row is picked up by its grip: the place it was picked up from, where Escape puts it back.
    pub lifted: Option<usize>,
    /// The words the last move by the grip said, until the next key.
    pub said: Option<String>,
    areas: Vec<(RepeatedFocus, Rect)>,
    fields: Vec<Rect>,
    boxes: Vec<Rect>,
}

impl RepeatedState {
    pub fn new() -> RepeatedState {
        RepeatedState::default()
    }

    pub fn focused(mut self, focus: RepeatedFocus) -> RepeatedState {
        self.focus = focus;
        self
    }

    /// Where each row's fields go, from the last frame: the app draws them there.
    pub fn field_areas(&self) -> &[Rect] {
        &self.fields
    }

    /// Where each button was drawn last frame.
    pub fn areas(&self) -> &[(RepeatedFocus, Rect)] {
        &self.areas
    }

    /// Where each row's box was drawn last frame.
    pub fn boxes(&self) -> &[Rect] {
        &self.boxes
    }
}

/// A repeated group. Build it each frame from the app's rows; draw it, then each row's fields in
/// [`RepeatedState::field_areas`].
#[derive(Debug, Clone)]
pub struct RepeatedGroup<'a> {
    look: &'a Look,
    label: String,
    description: Option<String>,
    required: Option<RequiredMark>,
    issues: Vec<Issue>,
    /// Each row's fields' rows, as the app draws them.
    rows: Vec<u16>,
    can_add: bool,
    can_remove: bool,
    can_move: bool,
    min: usize,
    max: Option<usize>,
    read_only: bool,
    drags: bool,
    words: RepeatedWords,
    drag_words: SortableWords,
}

impl<'a> RepeatedGroup<'a> {
    /// `rows` holds the rows each row's fields take, one entry a row.
    pub fn new(look: &'a Look, label: impl Into<String>, rows: impl IntoIterator<Item = u16>) -> RepeatedGroup<'a> {
        RepeatedGroup {
            look,
            label: label.into(),
            description: None,
            required: None,
            issues: Vec::new(),
            rows: rows.into_iter().collect(),
            can_add: false,
            can_remove: false,
            can_move: false,
            min: 0,
            max: None,
            read_only: false,
            drags: false,
            words: RepeatedWords::default(),
            drag_words: SortableWords::default(),
        }
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.required = Some(mark);
        self
    }

    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        if let Some(e) = error {
            self.issues.push(Issue::critical(e));
        }
        self
    }

    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.issues.extend(issues);
        self
    }

    /// The app adds rows (`onAdd`): Add at the head's end.
    pub fn adds(mut self, on: bool) -> Self {
        self.can_add = on;
        self
    }

    /// The app takes rows out (`onRemove`): Remove on each row.
    pub fn removes(mut self, on: bool) -> Self {
        self.can_remove = on;
        self
    }

    /// The app moves rows (`onMove`): Move up and Move down on each row.
    pub fn moves(mut self, on: bool) -> Self {
        self.can_move = on;
        self
    }

    pub fn min(mut self, min: usize) -> Self {
        self.min = min;
        self
    }

    pub fn max(mut self, max: usize) -> Self {
        self.max = Some(max);
        self
    }

    /// Nothing can be added, removed or moved.
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    pub fn words(mut self, words: RepeatedWords) -> Self {
        self.words = words;
        self
    }

    /// Inside a `RepeatedDrag`: each row of a group that moves its rows has a drag grip, and moves
    /// by it from the keyboard and the pointer.
    pub fn drags(mut self, on: bool) -> Self {
        self.drags = on;
        self
    }

    /// The grip's words: its name and what a move says (`parts/sortable-grid`'s `move`, `moved`).
    pub fn drag_words(mut self, words: SortableWords) -> Self {
        self.drag_words = words;
        self
    }

    fn shows_grip(&self) -> bool {
        self.drags && self.shows_move()
    }

    /// The columns before each row's box: the grip and its gap.
    fn inset(&self) -> u16 {
        if self.shows_grip() { 2 } else { 0 }
    }

    fn shows_add(&self) -> bool {
        self.can_add && !self.read_only && self.max.is_none_or(|m| self.rows.len() < m)
    }

    fn shows_remove(&self) -> bool {
        self.can_remove && !self.read_only && self.rows.len() > self.min
    }

    fn shows_move(&self) -> bool {
        self.can_move && !self.read_only && self.rows.len() > 1
    }

    /// A row's name: `Item 2`.
    pub fn item(&self, k: usize) -> String {
        self.words.item.replace("{place}", &(k + 1).to_string())
    }

    /// The stops in Tab order: Add, the mark, then each row's grip, Move up, Move down, Remove and
    /// its fields (the app's own stops, where [`RepeatedFocus::Fields`] stands).
    pub fn stops(&self) -> Vec<RepeatedFocus> {
        let mut out = Vec::new();
        if self.shows_add() {
            out.push(RepeatedFocus::Add);
        }
        if !self.issues.is_empty() {
            out.push(RepeatedFocus::Mark);
        }
        for k in 0..self.rows.len() {
            if self.shows_grip() {
                out.push(RepeatedFocus::Grip(k));
            }
            if self.shows_move() {
                out.push(RepeatedFocus::MoveUp(k));
                out.push(RepeatedFocus::MoveDown(k));
            }
            if self.shows_remove() {
                out.push(RepeatedFocus::Remove(k));
            }
            out.push(RepeatedFocus::Fields(k));
        }
        out
    }

    fn pad_y(&self) -> u16 {
        crate::cells::by_density(self.look, 1, 0)
    }

    /// The rows one row's box takes around fields of `h` rows.
    fn box_rows(&self, h: u16) -> u16 {
        2 + 1 + 3 * self.pad_y() + h
    }

    pub fn height(&self, width: u16) -> u16 {
        let desc = self
            .description
            .as_ref()
            .map_or(0, |d| text::wrap(d, width as usize).len() as u16);
        1 + desc + self.rows.iter().map(|&h| self.box_rows(h)).sum::<u16>()
    }

    /// A row button's name: `Move up: Item 2`.
    pub fn action_name(&self, action: &str, k: usize) -> String {
        self.words
            .item_action
            .replace("{action}", action)
            .replace("{item}", &self.item(k))
    }

    /// What the status line says: the last move by the grip, the title's issues, a row button's
    /// name, a shut Move's reason.
    pub fn tip(&self, state: &RepeatedState) -> Option<String> {
        if let Some(s) = &state.said {
            return Some(s.clone());
        }
        let n = self.rows.len();
        match state.focus {
            RepeatedFocus::Grip(k) if k < n => Some(self.drag_words.move_item(&self.item(k))),
            RepeatedFocus::Title | RepeatedFocus::Mark => self.said(),
            RepeatedFocus::MoveUp(0) => Some(self.words.first.clone()),
            RepeatedFocus::MoveDown(k) if k + 1 == n => Some(self.words.last.clone()),
            RepeatedFocus::MoveUp(k) => Some(self.action_name(&self.words.move_up, k)),
            RepeatedFocus::MoveDown(k) => Some(self.action_name(&self.words.move_down, k)),
            RepeatedFocus::Remove(k) => Some(self.action_name(&self.words.remove, k)),
            _ => None,
        }
    }

    fn said(&self) -> Option<String> {
        if self.issues.is_empty() {
            return None;
        }
        let words: Vec<String> = self
            .issues
            .iter()
            .map(|i| {
                let lead = match i.tone {
                    Tone::Critical => &self.words.issue_critical,
                    Tone::Warning => &self.words.issue_warning,
                };
                format!("{lead}{}", i.text)
            })
            .collect();
        Some(words.join(" "))
    }

    /// Enter or Space on the focused button; on a grip, Up and Down move its row a place, Space or
    /// Enter picks it up and puts it down, and Escape puts a picked-up row back.
    pub fn handle(&self, state: &mut RepeatedState, key: KeyPress) -> RepeatedEvent {
        if key.alt || key.ctrl {
            return RepeatedEvent::Ignored;
        }
        state.said = None;
        if state.issue_open && key.is(Key::Escape) {
            state.issue_open = false;
            return RepeatedEvent::IssuesClosed;
        }
        if let RepeatedFocus::Grip(k) = state.focus
            && self.shows_grip()
            && k < self.rows.len()
        {
            return self.grip_key(state, k, key);
        }
        if key.is_press() {
            self.press(state, state.focus)
        } else {
            RepeatedEvent::Ignored
        }
    }

    /// Move the row at `from` to `to` by its grip, the focus following it, and say so.
    fn step(&self, state: &mut RepeatedState, from: usize, to: usize) -> RepeatedEvent {
        state.focus = RepeatedFocus::Grip(to);
        state.said = Some(self.drag_words.moved(&self.item(from), to + 1, self.rows.len()));
        RepeatedEvent::Move { from, to }
    }

    fn grip_key(&self, state: &mut RepeatedState, k: usize, key: KeyPress) -> RepeatedEvent {
        let n = self.rows.len();
        match key.key {
            Key::Up if k > 0 => self.step(state, k, k - 1),
            Key::Down if k + 1 < n => self.step(state, k, k + 1),
            Key::Enter | Key::Char(' ') => {
                if state.lifted.take().is_some() {
                    RepeatedEvent::Dropped(k)
                } else {
                    state.lifted = Some(k);
                    RepeatedEvent::Picked(k)
                }
            }
            Key::Escape => match state.lifted.take() {
                Some(from) if from != k && from < n => {
                    let ev = self.step(state, k, from);
                    state.said = None;
                    ev
                }
                Some(_) => RepeatedEvent::Dropped(k),
                None => RepeatedEvent::Ignored,
            },
            _ => RepeatedEvent::Ignored,
        }
    }

    fn press(&self, state: &mut RepeatedState, on: RepeatedFocus) -> RepeatedEvent {
        let n = self.rows.len();
        match on {
            RepeatedFocus::Add if self.shows_add() => RepeatedEvent::Add,
            RepeatedFocus::Mark if !self.issues.is_empty() => {
                state.issue_open = !state.issue_open;
                if state.issue_open {
                    RepeatedEvent::IssuesOpened
                } else {
                    RepeatedEvent::IssuesClosed
                }
            }
            RepeatedFocus::MoveUp(k) if self.shows_move() && k < n => {
                if k == 0 {
                    return RepeatedEvent::Shut;
                }
                state.focus = RepeatedFocus::MoveUp(k - 1);
                RepeatedEvent::Move { from: k, to: k - 1 }
            }
            RepeatedFocus::MoveDown(k) if self.shows_move() && k < n => {
                if k + 1 == n {
                    return RepeatedEvent::Shut;
                }
                state.focus = RepeatedFocus::MoveDown(k + 1);
                RepeatedEvent::Move { from: k, to: k + 1 }
            }
            RepeatedFocus::Remove(k) if self.shows_remove() && k < n => {
                // Focus goes to the row that takes its place, or the one before.
                let next = if k + 1 < n { k } else { k.saturating_sub(1) };
                state.focus = if n > 1 && self.rows.len() - 1 > self.min {
                    RepeatedFocus::Remove(next)
                } else {
                    RepeatedFocus::Fields(next)
                };
                RepeatedEvent::Remove(k)
            }
            _ => RepeatedEvent::Ignored,
        }
    }

    /// A pointer event: a press on a button presses it; a move marks the one under it. A press on
    /// a grip picks its row up, a drag over another row's box moves it there, and letting go puts
    /// it down.
    pub fn pointer(&self, state: &mut RepeatedState, p: Pointer) -> RepeatedEvent {
        let under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        if let (Some(_), RepeatedFocus::Grip(k)) = (state.lifted, state.focus) {
            match p.kind {
                PointerKind::Drag => {
                    let over = state.boxes.iter().position(|b| p.at.y >= b.y && p.at.y < b.bottom());
                    return match over {
                        Some(to) if to != k && to < self.rows.len() => self.step(state, k, to),
                        _ => RepeatedEvent::Ignored,
                    };
                }
                PointerKind::Release => {
                    state.lifted = None;
                    return RepeatedEvent::Dropped(k);
                }
                _ => {}
            }
        }
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                RepeatedEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(RepeatedFocus::Grip(k)) => {
                    state.focus = RepeatedFocus::Grip(k);
                    state.lifted = Some(k);
                    state.said = None;
                    RepeatedEvent::Picked(k)
                }
                Some(s) => {
                    state.focus = s;
                    self.press(state, s)
                }
                None => RepeatedEvent::Ignored,
            },
            _ => RepeatedEvent::Ignored,
        }
    }

    /// A move button's ink: its paint at rest or under the pointer; shut, its faded form.
    fn move_ink(&self, piece: &str, shut: bool, hover: bool) -> (Rgba, Option<Rgba>) {
        let look = self.look;
        if shut {
            let ink = field_frame::faded_as(look, &format!("repeated-group.base.shut.{piece}"), "ink", "shut")
                .or_else(|| field_frame::faded_as(look, "repeated-group.base.shut.moveUp", "ink", "shut"))
                .unwrap_or_else(|| look.color("faint"));
            return (ink, None);
        }
        let st = if hover { "hover" } else { "rest" };
        let key = format!("repeated-group.base.{st}.{piece}");
        let ink = look
            .paint(&key, "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        (ink, hover.then(|| look.paint(&key, "ground")).flatten())
    }
}

/// A word button drawn in a piece's own paints: its icon and its word with a column each side,
/// keyboard focus as the ring beside its ends.
#[allow(clippy::too_many_arguments)]
fn word_button(
    look: &Look,
    buf: &mut Buffer,
    x: u16,
    y: u16,
    icon: Option<&str>,
    words: &str,
    ink: Rgba,
    ground: Option<Rgba>,
    focus: bool,
) -> Rect {
    let t = |c: Rgba| look.terminal(c);
    let glyphs = look.glyphs();
    let w = button_width(icon, words);
    let r = Rect::new(x, y, w, 1);
    let mut st = TextRole::Badge.style(look).fg(t(ink));
    if let Some(g) = ground {
        st = st.bg(t(g));
        buf.set_style(r, Style::new().bg(t(g)));
    }
    let mut cx = x + 1;
    if let Some(i) = icon {
        buf.set_string(cx, y, i, st);
        cx += text::width(i) as u16 + 1;
    }
    buf.set_string(cx, y, words, st);
    if focus {
        if look.depth() == Depth::None {
            for c in r.x..r.right() {
                buf[(c, y)].modifier.insert(Modifier::REVERSED);
            }
        } else {
            let ring = look.color("ring");
            if x > buf.area.x {
                buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            }
            if r.right() < buf.area.right() {
                buf[(r.right(), y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
    }
    r
}

fn button_width(icon: Option<&str>, words: &str) -> u16 {
    (text::width(words) + icon.map_or(0, |i| text::width(i) + 1) + 2) as u16
}

impl StatefulWidget for &RepeatedGroup<'_> {
    type State = RepeatedState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut RepeatedState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        state.fields.clear();
        state.boxes.clear();
        if area.width < 16 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let ink = |key: &str, or: &str| look.paint(key, "ink").unwrap_or_else(|| look.color(or));
        let mut y = area.y;

        // The head: the title, the star or the word, the issue mark, Add at the end.
        let mut x = area.x;
        let title_style = TextRole::Label
            .style(look)
            .fg(t(ink("repeated-group.base.rest.title", "foreground")));
        let room = area.width.saturating_sub(12) as usize;
        let title = text::truncate(&self.label, room, glyphs.ellipsis);
        buf.set_string(x, y, &title, title_style);
        x += text::width(&title) as u16;
        match self.required {
            Some(RequiredMark::Star) => {
                buf.set_string(
                    x,
                    y,
                    glyphs.required,
                    Style::new().fg(t(ink("repeated-group.base.rest.requiredStar", "critical-ink"))),
                );
                x += 1;
            }
            Some(RequiredMark::Word) => {
                let w = format!(" {}", self.words.required);
                buf.set_string(
                    x,
                    y,
                    &w,
                    TextRole::Help
                        .style(look)
                        .fg(t(ink("repeated-group.base.rest.requiredWord", "muted-foreground"))),
                );
                x += text::width(&w) as u16;
            }
            None => {}
        }
        if let Some(worst) = Frame::worst_of(&self.issues) {
            let rest = if worst == Tone::Warning { "warning" } else { "rest" };
            let mi = look
                .paint(&format!("text-field.base.{rest}.issueMark"), "ink")
                .unwrap_or_else(|| look.color("critical-ink"));
            let g = match worst {
                Tone::Critical => glyphs.issue_critical,
                Tone::Warning => glyphs.issue_warning,
            };
            let mx = x + 1;
            buf.set_string(mx, y, g, Style::new().fg(t(mi)).add_modifier(Modifier::BOLD));
            if state.focus == RepeatedFocus::Mark {
                let ring = look.color("ring");
                buf.set_string(mx - 1, y, glyphs.ring_start, Style::new().fg(t(ring)));
                buf.set_string(mx + 1, y, glyphs.ring_end, Style::new().fg(t(ring)));
            }
            state.areas.push((RepeatedFocus::Mark, Rect::new(mx, y, 1, 1)));
        }
        if self.shows_add() {
            let b = Button::new(look, self.words.add.clone())
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Sm)
                .with_icon(field_frame::icon(look, "plus"), IconPlace::Start)
                .focused(state.focus == RepeatedFocus::Add)
                .hovered(state.hover == Some(RepeatedFocus::Add));
            let bw = b.width();
            let r = Rect::new(area.right().saturating_sub(bw + 1), y, bw, 1);
            b.render(r, buf);
            state.areas.push((RepeatedFocus::Add, r));
        }
        y += 1;

        if let Some(d) = &self.description {
            let st = TextRole::Help
                .style(look)
                .fg(t(ink("repeated-group.base.rest.description", "muted-foreground")));
            for line in text::wrap(d, area.width as usize) {
                if y >= area.bottom() {
                    return;
                }
                buf.set_stringn(area.x, y, line, area.width as usize, st);
                y += 1;
            }
        }

        // The rows, each a box.
        let edge = look
            .paint("repeated-group.base.rest.row", "edge")
            .unwrap_or_else(|| look.color("border"));
        let py = self.pad_y();
        let n = self.rows.len();
        for (k, &h) in self.rows.iter().enumerate() {
            let bh = self.box_rows(h);
            if y + bh > area.bottom() {
                break;
            }
            let inset = self.inset();
            let rect = Rect::new(area.x + inset, y, area.width - inset, bh);
            let held = self.shows_grip() && state.lifted.is_some() && state.focus == RepeatedFocus::Grip(k);
            let row_edge = if held { look.color("ring") } else { edge };
            Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(row_edge)))
                .render(rect, buf);
            state.boxes.push(rect);
            let hy = y + 1 + py;
            if self.shows_grip() {
                let f = RepeatedFocus::Grip(k);
                let hover = state.hover == Some(f) && !held;
                let key = if hover {
                    "button.icon-button.hover.container"
                } else {
                    "button.icon-button.rest.container"
                };
                let gi = ink(key, "muted-foreground");
                let mut st = Style::new().fg(t(gi));
                if hover && let Some(g) = look.paint(key, "ground") {
                    st = st.bg(t(g));
                }
                let r = Rect::new(area.x, hy, 1, 1);
                buf.set_string(r.x, hy, glyphs.grip, st);
                if state.focus == f {
                    if look.depth() == Depth::None {
                        buf[(r.x, hy)].modifier.insert(Modifier::REVERSED);
                    } else {
                        let ring = t(look.color("ring"));
                        if r.x > buf.area.x {
                            buf[(r.x - 1, hy)].set_symbol(glyphs.ring_start).set_fg(ring);
                        }
                        buf[(r.x + 1, hy)].set_symbol(glyphs.ring_end).set_fg(ring);
                    }
                }
                state.areas.push((f, r));
            }
            let cx = rect.x + 2;
            let cw = rect.width.saturating_sub(4);
            let name_style = TextRole::Badge
                .style(look)
                .fg(t(ink("repeated-group.base.rest.itemName", "muted-foreground")));
            buf.set_string(cx, hy, self.item(k), name_style);

            // From the end: Remove, then Move down and Move up, a column apart.
            let mut end = cx + cw;
            if self.shows_remove() {
                let f = RepeatedFocus::Remove(k);
                let hover = state.hover == Some(f);
                let st = if hover { "hover" } else { "rest" };
                let key = format!("repeated-group.base.{st}.remove");
                let ri = ink(&key, "muted-foreground");
                let rg = hover.then(|| look.paint(&key, "ground")).flatten();
                let icon = (look.charset() != crate::glyphs::Charset::Ascii).then_some(glyphs.close);
                let w = button_width(icon, &self.words.remove);
                let r = word_button(
                    look,
                    buf,
                    end - w,
                    hy,
                    icon,
                    &self.words.remove,
                    ri,
                    rg,
                    state.focus == f,
                );
                state.areas.push((f, r));
                end = r.x - 1;
            }
            if self.shows_move() {
                for (f, piece, glyph, shut) in [
                    (RepeatedFocus::MoveDown(k), "moveDown", glyphs.arrow_down, k + 1 == n),
                    (RepeatedFocus::MoveUp(k), "moveUp", glyphs.arrow_up, k == 0),
                ] {
                    let (mi, mg) = self.move_ink(piece, shut, state.hover == Some(f));
                    let r = Rect::new(end - 3, hy, 3, 1);
                    if let Some(g) = mg {
                        buf.set_style(r, Style::new().bg(t(g)));
                    }
                    let mut st = Style::new().fg(t(mi));
                    if shut && look.depth() == Depth::None {
                        st = st.add_modifier(Modifier::DIM);
                    }
                    buf.set_string(r.x + 1, hy, glyph, st);
                    if state.focus == f {
                        if look.depth() == Depth::None {
                            for c in r.x..r.right() {
                                buf[(c, hy)].modifier.insert(Modifier::REVERSED);
                            }
                        } else {
                            let ring = t(look.color("ring"));
                            buf[(r.x - 1, hy)].set_symbol(glyphs.ring_start).set_fg(ring);
                            buf[(r.right(), hy)].set_symbol(glyphs.ring_end).set_fg(ring);
                        }
                    }
                    state.areas.push((f, r));
                    end = r.x - 1;
                }
            }
            state.fields.push(Rect::new(cx, hy + 1 + py, cw, h));
            y += bh;
        }
    }
}
