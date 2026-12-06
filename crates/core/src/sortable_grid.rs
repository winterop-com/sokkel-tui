//! Sortable grid, from sokkel-design `parts/sortable-grid`.
//!
//! Cards the reader puts in order, as many across as the room holds. With a card focused, the
//! arrows move it a place, the focus following it; Space or Enter picks it up to move it further,
//! and again lets it go; Escape puts a picked-up card back. A press picks a card up and a drag
//! moves it over the others, letting go where it is let go. The grid draws the order it is given:
//! each move is an event ([`SortEvent::Move`]) the app applies to its list. The app draws each
//! card's content in the cell the grid gives it ([`SortableGrid::cells`]).
//!
//! In cells (no `cells` note yet; sokkel-tui's reading, proposal c13): the grid keeps a column at
//! each side for the focus ring, then as many equal columns as fit, each at least `min_item_width`
//! (192 px, 23 columns) or the whole width when narrower, a column apart (12 px), and rows of
//! cards a blank row apart at regular (12 px), none at compact. Keyboard focus on a card is
//! `focus-ring-start` and `focus-ring-end` in `ring` down each side of its cell, in the columns
//! between cards. A cell cannot be drawn at 40 percent, and no copy can follow the pointer: a
//! picked-up card moves through the grid itself as the others move aside, the ring drawn in its
//! `grip-vertical` glyph while it is held, and the cell says it is held ([`SortCell::lifted`]) so
//! the app may draw it as it likes. What a screen reader hears (`Move harbor`, `harbor moved to 2
//! of 3`) is the status line's tip ([`SortableGrid::tip`]).

use crate::cells::{cols, gap_rows};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look};
use crate::table::count;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// Move the `len` items at `from` so the first of them stands at `to`, the others shifting a place
/// to make room: what a part's move reports, applied to a list (a rail group's entries with a
/// parent's children, a table's rows or its columns). Nothing moves when either end is out of range.
pub fn move_span<T>(items: &mut [T], from: usize, to: usize, len: usize) {
    if to < from && from + len <= items.len() {
        items[to..from + len].rotate_right(len);
    } else if to > from && to + len <= items.len() {
        items[from..to + len].rotate_left(len);
    }
}

/// Move the item at `from` to `to`, the others shifting a place ([`move_span`] of one).
pub fn move_item<T>(items: &mut [T], from: usize, to: usize) {
    move_span(items, from, to, 1);
}

/// Where the item at `index` stands after [`move_item`] from `from` to `to`: what an index kept
/// beside the list (a selection, an open row) becomes.
pub fn moved_index(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        to
    } else if from < to && (from + 1..=to).contains(&index) {
        index - 1
    } else if to < from && (to..from).contains(&index) {
        index + 1
    } else {
        index
    }
}

/// A sortable grid's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortableWords {
    /// A card's grip: `{item}` written in.
    pub r#move: String,
    /// After a move: `{item}`, `{place}` and `{count}` written in.
    pub moved: String,
}

impl Default for SortableWords {
    fn default() -> SortableWords {
        SortableWords {
            r#move: "Move {item}".into(),
            moved: "{item} moved to {place} of {count}".into(),
        }
    }
}

impl SortableWords {
    pub fn move_item(&self, item: &str) -> String {
        self.r#move.replace("{item}", item)
    }

    pub fn moved(&self, item: &str, place: usize, of: usize) -> String {
        self.moved
            .replace("{item}", item)
            .replace("{place}", &count(place))
            .replace("{count}", &count(of))
    }
}

/// A grid's state, kept by the app between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SortState {
    /// The card with focus, by its place.
    pub focus: Option<usize>,
    /// Focus was reached by the keyboard: the ring shows.
    pub keyboard: bool,
    /// A card is picked up: the place it was picked up from, where Escape puts it back.
    pub lifted: Option<usize>,
    /// The words the last move said, until the next key.
    pub said: Option<String>,
    /// Where it was last drawn.
    pub area: Rect,
}

impl SortState {
    pub fn new() -> SortState {
        SortState::default()
    }

    /// Keyboard focus on the first card.
    pub fn focused(mut self, on: bool) -> Self {
        self.focus = on.then_some(0);
        self.keyboard = on;
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortEvent {
    Ignored,
    /// Focus moved to another card, by its place.
    Focused(usize),
    /// Move the card at `from` to `to`: the app moves it in its list.
    Move {
        from: usize,
        to: usize,
    },
    /// A card was picked up, by its place.
    Picked(usize),
    /// The card picked up was let go where it is now.
    Dropped(usize),
}

/// One card's cell as drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortCell {
    /// The card's place in the order.
    pub index: usize,
    pub area: Rect,
    /// It is picked up and moving.
    pub lifted: bool,
}

/// A sortable grid. Build it each frame over the cards' labels, in their order.
#[derive(Debug, Clone)]
pub struct SortableGrid<'a> {
    look: &'a Look,
    labels: Vec<String>,
    heights: Vec<u16>,
    min_item_width: f64,
    disabled: bool,
    words: SortableWords,
}

impl<'a> SortableGrid<'a> {
    /// The cards by their labels (what a screen reader and a grip call each), each `item_rows`
    /// tall ([`SortableGrid::heights`] gives each its own).
    pub fn new<S: Into<String>>(
        look: &'a Look,
        labels: impl IntoIterator<Item = S>,
        item_rows: u16,
    ) -> SortableGrid<'a> {
        let labels: Vec<String> = labels.into_iter().map(Into::into).collect();
        SortableGrid {
            look,
            heights: vec![item_rows.max(1); labels.len()],
            labels,
            min_item_width: 192.0,
            disabled: false,
            words: SortableWords::default(),
        }
    }

    /// Each card's own rows, in the order given: a row of cards is as tall as its tallest, each
    /// card's cell its own height at the row's top.
    pub fn heights(mut self, rows: impl IntoIterator<Item = u16>) -> Self {
        let rows: Vec<u16> = rows.into_iter().collect();
        for (h, r) in self.heights.iter_mut().zip(rows) {
            *h = r.max(1);
        }
        self
    }

    /// Each row of cards' height at `width`.
    fn row_heights(&self, width: u16) -> Vec<u16> {
        self.heights
            .chunks(self.columns(width))
            .map(|r| r.iter().copied().max().unwrap_or(1))
            .collect()
    }

    /// The least width of a cell, in px (192 by default).
    pub fn min_item_width(mut self, px: f64) -> Self {
        self.min_item_width = px;
        self
    }

    /// Nothing moves.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn words(mut self, words: SortableWords) -> Self {
        self.words = words;
        self
    }

    /// How many columns of cards fit across `width`.
    pub fn columns(&self, width: u16) -> usize {
        let room = width.saturating_sub(2);
        let min = cols(self.min_item_width).max(1);
        (((room + 1) / (min + 1)) as usize).clamp(1, self.labels.len().max(1))
    }

    fn row_gap(&self) -> u16 {
        gap_rows(self.look, 12.0)
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        let rows = self.row_heights(width);
        rows.iter().sum::<u16>() + (rows.len() as u16).saturating_sub(1) * self.row_gap()
    }

    /// Each card's cell when drawn at `area`, in the order given.
    pub fn cells(&self, area: Rect, state: &SortState) -> Vec<SortCell> {
        let n = self.columns(area.width) as u16;
        let room = area.width.saturating_sub(2);
        let w = (room + 1) / n - 1;
        let rows = self.row_heights(area.width);
        let tops: Vec<u16> = rows
            .iter()
            .scan(area.y, |y, h| {
                let top = *y;
                *y += h + self.row_gap();
                Some(top)
            })
            .collect();
        (0..self.labels.len())
            .map(|i| {
                let (c, r) = (i as u16 % n, i / n as usize);
                let x = area.x + 1 + c * (w + 1);
                SortCell {
                    index: i,
                    area: Rect::new(x, tops[r], w, self.heights[i]).intersection(area),
                    lifted: state.lifted.is_some() && state.focus == Some(i),
                }
            })
            .collect()
    }

    /// The card drawn at `at`, by its place.
    pub fn card_at(&self, state: &SortState, at: Position) -> Option<usize> {
        self.cells(state.area, state)
            .into_iter()
            .find(|c| c.area.contains(at))
            .map(|c| c.index)
    }

    /// What the status line says: the last move's words, else the focused card's grip.
    pub fn tip(&self, state: &SortState) -> Option<String> {
        if let Some(s) = &state.said {
            return Some(s.clone());
        }
        let f = state.focus?;
        Some(self.words.move_item(self.labels.get(f)?))
    }

    /// Move the focused card a place back or on.
    fn step(&self, state: &mut SortState, from: usize, to: usize) -> SortEvent {
        state.focus = Some(to);
        state.keyboard = true;
        let label = self.labels.get(from).cloned().unwrap_or_default();
        state.said = Some(self.words.moved(&label, to + 1, self.labels.len()));
        SortEvent::Move { from, to }
    }

    /// A key while the grid has focus. Tab and Shift+Tab move through the cards and pass on at the
    /// ends (Ignored); Up and Left move the focused card a place back, Down and Right a place on;
    /// Space or Enter picks it up, and again lets it go; Escape puts a picked-up card back.
    pub fn handle(&self, state: &mut SortState, key: KeyPress) -> SortEvent {
        let n = self.labels.len();
        if key.ctrl || key.alt || n == 0 {
            return SortEvent::Ignored;
        }
        state.said = None;
        let at = state.focus.map(|f| f.min(n - 1));
        let focus = |state: &mut SortState, to: usize| {
            state.focus = Some(to);
            state.keyboard = true;
            SortEvent::Focused(to)
        };
        match key.key {
            Key::Tab => match at {
                None => focus(state, 0),
                Some(a) if a + 1 < n && state.lifted.is_none() => focus(state, a + 1),
                _ => SortEvent::Ignored,
            },
            Key::BackTab => match at {
                None => focus(state, n - 1),
                Some(a) if a > 0 && state.lifted.is_none() => focus(state, a - 1),
                _ => SortEvent::Ignored,
            },
            _ if self.disabled => SortEvent::Ignored,
            Key::Up | Key::Left => match at {
                Some(a) if a > 0 => self.step(state, a, a - 1),
                _ => SortEvent::Ignored,
            },
            Key::Down | Key::Right => match at {
                Some(a) if a + 1 < n => self.step(state, a, a + 1),
                _ => SortEvent::Ignored,
            },
            Key::Enter | Key::Char(' ') => match (at, state.lifted) {
                (Some(a), Some(_)) => {
                    state.lifted = None;
                    SortEvent::Dropped(a)
                }
                (Some(a), None) => {
                    state.lifted = Some(a);
                    state.keyboard = true;
                    SortEvent::Picked(a)
                }
                _ => SortEvent::Ignored,
            },
            Key::Escape => match (at, state.lifted) {
                (Some(a), Some(from)) => {
                    state.lifted = None;
                    if a == from {
                        return SortEvent::Dropped(a);
                    }
                    let ev = self.step(state, a, from);
                    state.said = None;
                    ev
                }
                _ => SortEvent::Ignored,
            },
            _ => SortEvent::Ignored,
        }
    }

    /// A pointer event where it was last drawn: a press picks a card up (focus on it, no ring), a
    /// drag over another card moves it there, and letting go drops it.
    pub fn pointer(&self, state: &mut SortState, p: Pointer) -> SortEvent {
        if self.disabled {
            return SortEvent::Ignored;
        }
        match p.kind {
            PointerKind::Press => {
                let Some(i) = self.card_at(state, p.at) else {
                    return SortEvent::Ignored;
                };
                state.focus = Some(i);
                state.keyboard = false;
                state.lifted = Some(i);
                state.said = None;
                SortEvent::Picked(i)
            }
            PointerKind::Drag => {
                let (Some(f), Some(_)) = (state.focus, state.lifted) else {
                    return SortEvent::Ignored;
                };
                match self.card_at(state, p.at) {
                    Some(to) if to != f => self.step(state, f, to),
                    _ => SortEvent::Ignored,
                }
            }
            PointerKind::Release => match (state.focus, state.lifted.take()) {
                (Some(f), Some(_)) => SortEvent::Dropped(f),
                _ => SortEvent::Ignored,
            },
            _ => SortEvent::Ignored,
        }
    }
}

impl StatefulWidget for &SortableGrid<'_> {
    type State = SortState;

    /// Lays the grid out and draws the focus ring; the app draws each card in its cell
    /// ([`SortableGrid::cells`]) before or after.
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut SortState) {
        let area = area.intersection(buf.area);
        state.area = area;
        let look = self.look;
        let glyphs = look.glyphs();
        let Some(f) = state.focus else {
            return;
        };
        let lifted = state.lifted.is_some();
        if !state.keyboard && !lifted {
            return;
        }
        let Some(cell) = self.cells(area, state).into_iter().find(|c| c.index == f) else {
            return;
        };
        let r = cell.area;
        if look.depth() == Depth::None {
            buf.set_style(r, Style::new().add_modifier(Modifier::REVERSED));
            return;
        }
        let ring = look
            .ring("sortable-grid.base.focus.item", "outline")
            .unwrap_or_else(|| look.color("ring"));
        let st = Style::new().fg(look.terminal(ring));
        let (start, end) = if lifted {
            (glyphs.grip, glyphs.grip)
        } else {
            (glyphs.ring_start, glyphs.ring_end)
        };
        for y in r.y..r.bottom() {
            if r.x > area.x {
                buf[(r.x - 1, y)].set_symbol(start).set_style(st);
            }
            if r.right() < area.right() {
                buf[(r.right(), y)].set_symbol(end).set_style(st);
            }
        }
    }
}
