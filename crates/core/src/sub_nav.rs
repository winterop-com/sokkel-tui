//! SubNav, from sokkel-design `parts/sub-nav`.
//!
//! The second column beside the rail: what the app's section holds, such as a tree of folders, a
//! section's pages or a month to pick a day from. It stands on the rail's ground with a strong rule
//! at its end, holds a title (a group label) or a search at its top with actions beside them, and
//! the app's content under them. Its end edge resizes it, and where the app hears it fold
//! ([`SubNav::folds`]) a drag well past its narrowest or a further step from the keyboard folds it
//! away; the app's toggle brings it back at its last width.
//!
//! In cells (sokkel-tui's reading, proposals c126 to c129):
//!
//! - The column is `size` in columns (240 px is 29; 192 to 400 px, 23 to 48), on the column's
//!   `sidebar` ground in `sidebar-foreground`. Its last column is the edge: `scroll-track` in the
//!   column's `border-strong` edge, as the rail's edge is drawn, and `scroll-thumb` in `primary`
//!   (the edge's ground) while hovered, focused or dragged.
//! - A column of padding at each side (padX 8), a blank row over the top row and between it and
//!   the content at regular, none at compact (`cells.rules`, padY and gap 12).
//! - The top row: the title as [`GroupLabel`] two columns in (its own 4 inside the row's 4); a
//!   search's room ([`SubNav::search`]) the app draws its field in, sharing the room with a title;
//!   the actions' columns ([`SubNav::actions`]) at the row's end, the app's buttons.
//! - The content ([`SubNavLayout::content`]) is the app's: it draws and scrolls it.
//! - The edge's keys: Left and Right two columns (16 px), Home and End the narrowest and the
//!   widest, Enter the default width; a double click on it puts the default back too. With
//!   [`SubNav::folds`], Left at the narrowest folds the column, unless it is a held key's repeat:
//!   a terminal reports repeats as presses, so a Left within [`REPEAT_MS`] of the one before it
//!   stops at the narrowest.
//! - A drag of the edge sets the width under the pointer; below `foldBelow` (96 px, 11 columns)
//!   the column stays at its narrowest and fades (`faded.folding`, [`SubNav::finish`] over the
//!   app's content), and a release there folds it at the width it had before the drag.
//! - Folded, the column is its closed edge alone: one column, the track glyph in `border-strong`,
//!   a stop whose Enter, Space or Right opens it again. The pointer passes it by.
//! - What a fold or an opening by the edge says (`words.folded`, `words.unfolded`) goes to the
//!   status line once ([`SubNavEvent::said`]); the edge says `words.resize`, the closed edge
//!   `words.show`, while it has focus ([`SubNav::tip`]).
//! - Below `from` the column is not drawn and the page has the whole room
//!   ([`SubNav::window`]).

use crate::cells::{self, LG_COLS, MD_COLS, XL_COLS};
use crate::group_label::GroupLabel;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{StatefulWidget, Widget};

/// Two Lefts closer than this are a held key's repeats: the second does not fold the column.
pub const REPEAT_MS: u64 = 400;

/// The words a sub navigation column says (`subNav.*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubNavWords {
    /// The edge's name: "Resize the column".
    pub resize: String,
    /// The closed edge's name: "Show the column".
    pub show: String,
    /// Said as the edge folds the column: "Column hidden".
    pub folded: String,
    /// Said as the closed edge opens it: "Column shown".
    pub unfolded: String,
}

impl Default for SubNavWords {
    fn default() -> Self {
        SubNavWords {
            resize: "Resize the column".into(),
            show: "Show the column".into(),
            folded: "Column hidden".into(),
            unfolded: "Column shown".into(),
        }
    }
}

/// The breakpoint the column is drawn from (`from`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubNavFrom {
    Always,
    Md,
    #[default]
    Lg,
    Xl,
}

impl SubNavFrom {
    /// Whether a window `cols` wide draws the column.
    pub fn shows_at(self, cols: u16) -> bool {
        match self {
            SubNavFrom::Always => true,
            SubNavFrom::Md => cols >= MD_COLS,
            SubNavFrom::Lg => cols >= LG_COLS,
            SubNavFrom::Xl => cols >= XL_COLS,
        }
    }
}

/// A drag of the edge under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    /// The width when the drag began, which a fold keeps.
    from: u16,
}

/// What the column keeps between frames: its width, whether it is open, the edge's drag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubNavState {
    /// The width in columns as the edge left it; `None` for the default.
    pub size: Option<u16>,
    /// Shown, or folded away (`open`). The app may set it: its toggle opens the column.
    pub open: bool,
    /// The pointer over the edge.
    pub edge_hovered: bool,
    drag: Option<Drag>,
    folding: bool,
    last_left: Option<u64>,
}

impl Default for SubNavState {
    fn default() -> Self {
        SubNavState {
            size: None,
            open: true,
            edge_hovered: false,
            drag: None,
            folding: false,
            last_left: None,
        }
    }
}

impl SubNavState {
    pub fn new() -> SubNavState {
        SubNavState::default()
    }

    /// Starts folded (`defaultOpen` false).
    pub fn folded(mut self) -> Self {
        self.open = false;
        self
    }

    /// The edge is being dragged.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// A drag past `foldBelow`: a release folds the column.
    pub fn folding(&self) -> bool {
        self.folding
    }
}

/// What a key or the pointer did to the column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubNavEvent {
    /// Not the column's.
    Ignored,
    /// Taken with nothing to tell (hover, a drag under way).
    Handled,
    /// The width moved to this many columns.
    Resized(u16),
    /// Folded by the edge (`onOpenChange(false)`).
    Folded,
    /// Opened by the closed edge (`onOpenChange(true)`).
    Unfolded,
}

impl SubNavEvent {
    /// What the status line says once for it: the fold and the opening, else nothing.
    pub fn said(self, words: &SubNavWords) -> Option<&str> {
        match self {
            SubNavEvent::Folded => Some(&words.folded),
            SubNavEvent::Unfolded => Some(&words.unfolded),
            _ => None,
        }
    }
}

/// Where the column's pieces stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SubNavLayout {
    /// The column with its edge; zero wide below `from`, the closed edge alone while folded.
    pub column: Rect,
    /// The top row, with a title, a search or actions.
    pub top: Option<Rect>,
    /// The title's cells.
    pub title: Option<Rect>,
    /// The search's room: the app draws its field here.
    pub search: Option<Rect>,
    /// The actions' room at the top row's end: the app draws its buttons here.
    pub actions: Option<Rect>,
    /// The app's content, under the top row.
    pub content: Rect,
    /// The edge (or the closed edge): a stop of the app's focus.
    pub edge: Option<Rect>,
    /// What is left of the area for the page, after the column.
    pub rest: Rect,
}

/// A sub navigation column. Build it each frame, lay it out, draw it, then draw the content into
/// [`SubNavLayout::content`] and call [`SubNav::finish`].
#[derive(Debug, Clone)]
pub struct SubNav<'a> {
    look: &'a Look,
    title: Option<String>,
    label: Option<String>,
    search: bool,
    actions: u16,
    from: SubNavFrom,
    window: Option<u16>,
    resizable: bool,
    folds: bool,
    default_size: u16,
    min: u16,
    min_px: f64,
    max: u16,
    edge_focused: bool,
    words: SubNavWords,
}

impl<'a> SubNav<'a> {
    pub fn new(look: &'a Look) -> SubNav<'a> {
        SubNav {
            look,
            title: None,
            label: None,
            search: false,
            actions: 0,
            from: SubNavFrom::Lg,
            window: None,
            resizable: true,
            folds: false,
            default_size: cells::cols(240.0),
            min: cells::cols(192.0),
            min_px: 192.0,
            max: cells::cols(400.0),
            edge_focused: false,
            words: SubNavWords::default(),
        }
    }

    /// A group label over the content; the column's name too.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The column's name where it has no title.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The column's name: its title, else its label.
    pub fn name(&self) -> Option<&str> {
        self.title.as_deref().or(self.label.as_deref())
    }

    /// Room in the top row for the app's search field.
    pub fn search(mut self, on: bool) -> Self {
        self.search = on;
        self
    }

    /// Columns kept at the top row's end for the app's actions.
    pub fn actions(mut self, width: u16) -> Self {
        self.actions = width;
        self
    }

    /// The breakpoint it is drawn from.
    pub fn from(mut self, from: SubNavFrom) -> Self {
        self.from = from;
        self
    }

    /// The window's width, for `from`; without it the column is drawn.
    pub fn window(mut self, cols: u16) -> Self {
        self.window = Some(cols);
        self
    }

    /// Whether the edge resizes the column (`resizable`, on by default).
    pub fn resizable(mut self, on: bool) -> Self {
        self.resizable = on;
        self
    }

    /// The app hears the column fold and open (`onOpenChange`): the edge folds it.
    pub fn folds(mut self, on: bool) -> Self {
        self.folds = on;
        self
    }

    /// The default, least and most widths in px (`defaultSize`, `minSize`, `maxSize`).
    pub fn sizes(mut self, default: f64, min: f64, max: f64) -> Self {
        self.min = cells::cols(min);
        self.min_px = min;
        self.max = cells::cols(max).max(self.min);
        self.default_size = cells::cols(default).clamp(self.min, self.max);
        self
    }

    /// Keyboard focus on the edge (or the closed edge).
    pub fn edge_focused(mut self, on: bool) -> Self {
        self.edge_focused = on;
        self
    }

    pub fn words(mut self, words: SubNavWords) -> Self {
        self.words = words;
        self
    }

    pub fn sub_nav_words(&self) -> &SubNavWords {
        &self.words
    }

    /// The least, default and most widths in columns.
    pub fn widths(&self) -> (u16, u16, u16) {
        (self.min, self.default_size, self.max)
    }

    /// The width a drag must fall under to fold the column: half the narrowest (`foldBelow`).
    pub fn fold_below(&self) -> u16 {
        cells::cols(self.min_px / 2.0)
    }

    /// Whether the column is drawn at this window's width.
    pub fn shown(&self) -> bool {
        self.window.is_none_or(|w| self.from.shows_at(w))
    }

    /// The width it is drawn at now.
    pub fn width(&self, state: &SubNavState) -> u16 {
        if !self.shown() {
            0
        } else if !state.open {
            u16::from(self.resizable && self.folds)
        } else {
            state.size.unwrap_or(self.default_size).clamp(self.min, self.max)
        }
    }

    /// What the status line says while the edge has focus.
    pub fn tip(&self, state: &SubNavState) -> &str {
        if state.open {
            &self.words.resize
        } else {
            &self.words.show
        }
    }

    /// Where its pieces stand in `area`, the page's room beside the rail.
    pub fn layout(&self, area: Rect, state: &SubNavState) -> SubNavLayout {
        let w = self.width(state).min(area.width);
        let column = Rect { width: w, ..area };
        let rest = Rect {
            x: area.x + w,
            width: area.width - w,
            ..area
        };
        let mut l = SubNavLayout {
            column,
            rest,
            content: Rect {
                width: 0,
                height: 0,
                ..column
            },
            ..SubNavLayout::default()
        };
        if w == 0 {
            return l;
        }
        let edge = Rect {
            x: column.right() - 1,
            width: 1,
            ..column
        };
        if !state.open {
            l.edge = Some(edge);
            return l;
        }
        if self.resizable {
            l.edge = Some(edge);
        }
        let pad = cells::gap_rows(self.look, 12.0);
        let inner = Rect {
            x: column.x + 1,
            y: column.y + pad.min(column.height),
            width: w.saturating_sub(3),
            height: column.height.saturating_sub(pad),
        };
        let has_top = self.title.is_some() || self.search || self.actions > 0;
        let mut y = inner.y;
        if has_top && inner.height > 0 {
            let top = Rect { height: 1, ..inner };
            l.top = Some(top);
            let actions = self.actions.min(top.width);
            if actions > 0 {
                l.actions = Some(Rect {
                    x: top.right() - actions,
                    width: actions,
                    ..top
                });
            }
            // The title and the search share what the actions leave, a column apart from them.
            let room = top.width.saturating_sub(if actions > 0 { actions + 1 } else { 0 });
            match (self.title.is_some(), self.search) {
                (true, true) => {
                    let half = room / 2;
                    l.title = Some(Rect {
                        x: top.x + 1,
                        width: half.saturating_sub(1),
                        ..top
                    });
                    l.search = Some(Rect {
                        x: top.x + half + 1,
                        width: room - half - 1,
                        ..top
                    });
                }
                (true, false) => {
                    l.title = Some(Rect {
                        x: top.x + 1,
                        width: room.saturating_sub(1),
                        ..top
                    })
                }
                (false, true) => l.search = Some(Rect { width: room, ..top }),
                (false, false) => {}
            }
            y += 1 + pad;
        }
        l.content = Rect {
            y: y.min(inner.bottom()),
            height: inner.bottom().saturating_sub(y),
            ..inner
        };
        l
    }

    fn paint(&self, key: &str, field: &str) -> Option<Rgba> {
        self.look.paint(&format!("sub-nav.base.{key}"), field)
    }

    /// Over the app's content while a drag would fold the column: every cell of it in the column's
    /// `faded.folding` ink, the cells form of its 0.4 opacity.
    pub fn finish(&self, buf: &mut Buffer, layout: &SubNavLayout, state: &SubNavState) {
        if !state.folding || layout.column.width == 0 {
            return;
        }
        let look = self.look;
        let faded = look.faded_as("sub-nav.base.rest.column", "ink", "folding");
        let Some(ink) = faded else {
            return;
        };
        let column = layout.column.intersection(buf.area);
        for y in column.top()..column.bottom() {
            for x in column.left()..column.right().saturating_sub(1) {
                buf[(x, y)].set_fg(look.terminal(ink));
            }
        }
    }

    /// A key on the edge (or the closed edge), while it has focus.
    pub fn key(&self, state: &mut SubNavState, key: KeyPress, now_ms: u64) -> SubNavEvent {
        if !self.shown() || !self.resizable {
            return SubNavEvent::Ignored;
        }
        if !state.open {
            if !self.folds {
                return SubNavEvent::Ignored;
            }
            return if key.is_press() || key.is(Key::Right) {
                state.open = true;
                SubNavEvent::Unfolded
            } else {
                SubNavEvent::Ignored
            };
        }
        let now = self.width(state);
        let to = match key.key {
            _ if key.ctrl || key.alt => return SubNavEvent::Ignored,
            Key::Left => {
                let repeat = state.last_left.is_some_and(|t| now_ms.saturating_sub(t) < REPEAT_MS);
                state.last_left = Some(now_ms);
                if now == self.min {
                    if self.folds && !repeat {
                        state.open = false;
                        return SubNavEvent::Folded;
                    }
                    return SubNavEvent::Handled;
                }
                now.saturating_sub(2).max(self.min)
            }
            Key::Right => (now + 2).min(self.max),
            Key::Home => self.min,
            Key::End => self.max,
            Key::Enter => self.default_size,
            _ => return SubNavEvent::Ignored,
        };
        if key.key != Key::Left {
            state.last_left = None;
        }
        state.size = (to != self.default_size).then_some(to);
        SubNavEvent::Resized(to)
    }

    /// The pointer over the column's edge, as laid out at `layout`.
    pub fn pointer(&self, state: &mut SubNavState, layout: &SubNavLayout, p: Pointer) -> SubNavEvent {
        let on_edge = layout.edge.is_some_and(|r| r.contains(p.at)) && state.open && self.resizable;
        match p.kind {
            PointerKind::Move => {
                let was = state.edge_hovered;
                state.edge_hovered = on_edge;
                if on_edge || was {
                    SubNavEvent::Handled
                } else {
                    SubNavEvent::Ignored
                }
            }
            PointerKind::Press if on_edge => {
                if p.is_double() {
                    state.size = None;
                    state.drag = None;
                    return SubNavEvent::Resized(self.default_size);
                }
                state.drag = Some(Drag {
                    from: self.width(state),
                });
                SubNavEvent::Handled
            }
            PointerKind::Drag => {
                if state.drag.is_none() {
                    return SubNavEvent::Ignored;
                }
                let under = (p.at.x + 1).saturating_sub(layout.column.x);
                if self.folds && under < self.fold_below() {
                    state.folding = true;
                    state.size = Some(self.min);
                    return SubNavEvent::Handled;
                }
                state.folding = false;
                let to = under.clamp(self.min, self.max);
                state.size = (to != self.default_size).then_some(to);
                SubNavEvent::Resized(to)
            }
            PointerKind::Release => {
                let Some(drag) = state.drag.take() else {
                    return SubNavEvent::Ignored;
                };
                state.edge_hovered = on_edge;
                if std::mem::take(&mut state.folding) {
                    state.size = (drag.from != self.default_size).then_some(drag.from);
                    state.open = false;
                    return SubNavEvent::Folded;
                }
                SubNavEvent::Handled
            }
            _ => SubNavEvent::Ignored,
        }
    }

    /// Whether `at` is on the column (the pointer's, not the closed edge).
    pub fn contains(&self, layout: &SubNavLayout, state: &SubNavState, at: Position) -> bool {
        state.open && layout.column.contains(at)
    }
}

impl StatefulWidget for &SubNav<'_> {
    type State = SubNavState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut SubNavState) {
        let l = self.layout(area, state);
        let column = l.column.intersection(buf.area);
        if column.width == 0 || column.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let ground = self
            .paint("rest.column", "ground")
            .unwrap_or_else(|| look.color("sidebar"));
        let ink = self
            .paint("rest.column", "ink")
            .unwrap_or_else(|| look.color("sidebar-foreground"));
        let rule = self
            .paint("rest.column", "edge")
            .unwrap_or_else(|| look.color("border-strong"));
        buf.set_style(column, Style::new().bg(t(ground)).fg(t(ink)));
        for y in column.top()..column.bottom() {
            for x in column.left()..column.right() {
                buf[(x, y)].set_symbol(" ");
            }
        }
        // The edge: the track glyph in border-strong; its line in primary while hovered, focused
        // or dragged.
        let ex = column.right() - 1;
        let lit = self.edge_focused || (state.open && (state.edge_hovered || state.drag.is_some()));
        let state_key = if state.drag.is_some() {
            "dragging"
        } else if self.edge_focused {
            "focus"
        } else {
            "hover"
        };
        let (glyph, color) = if lit && l.edge.is_some() {
            let line = self
                .paint(&format!("{state_key}.edge"), "ground")
                .unwrap_or_else(|| look.color("primary"));
            (glyphs.scroll_thumb, line)
        } else {
            (glyphs.scroll_track, rule)
        };
        for y in column.top()..column.bottom() {
            buf[(ex, y)].set_symbol(glyph).set_fg(t(color));
        }
        if let (Some(title), Some(r)) = (&self.title, l.title) {
            GroupLabel::new(look, title.clone()).render(r, buf);
        }
        if state.folding {
            self.finish(buf, &l, state);
            let faded_edge = look.faded_as("sub-nav.base.rest.column", "edge", "folding");
            if let (false, Some(c)) = (lit, faded_edge) {
                for y in column.top()..column.bottom() {
                    buf[(ex, y)].set_fg(t(c));
                }
            }
        }
    }
}
