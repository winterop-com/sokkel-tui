//! NotificationInbox, from sokkel-design `parts/notification-inbox` (preview).
//!
//! What the app has told the viewer, behind a bell that counts the unread: a list of notices, each
//! with its tone, title, a line and when it came, the unread marked, with Mark all as read. The bell
//! is drawn where the app puts it (the top bar's end, a page's head); the panel is a layer the app
//! draws last, over what is under it ([`crate::app::ShellApp::layer`]), with no scrim.
//!
//! In cells (the part carries no `cells` note yet; sokkel-tui's reading, in its proposal, c9):
//! - The bell is a ghost icon button ([`crate::Button::icon`]), three columns. With any unread,
//!   parts' Count stands in its end pad: the digits (`99+` past 99) in the badge role, in
//!   `critical-foreground` on `critical`, then the pad, so the bell grows by the count's width. A
//!   cell cannot hang a badge over a glyph's corner, and the count's 4 px padding is left out so the
//!   digits sit against the bell.
//! - The panel is a box 320 px wide (38 columns, at most the window less 4) in `border` on
//!   `popover`, its corners by `radius-surface`, its end level with the bell's end, under it (over
//!   it where there is more room there). It is unpadded.
//! - The head is one row (its 8 px down is no row), padded a column across (12 px): the title in
//!   the head role, and while any is unread and the app wants it ([`NotificationInbox::mark_all_read`])
//!   Mark all as read, an extra-small ghost button, at its end. Under it a rule row in `border`,
//!   teed into the box's sides.
//! - The list is padded a column across (4 px rounds up to one); its 4 px down and the notices'
//!   10 px apart are no rows. A notice is padded a column across (10 px): the tone's dot (8 px,
//!   one column), a column, then its title, its line and when it came, each a row of its own. When
//!   does not share the title's row: with 30 columns left for words a title and a time side by side
//!   cut the title, and the spec stacks them in one column. An unread notice is on the unread ground
//!   with the status dot in `primary` at its title row's end, its title in the body role (450, medium,
//!   is not bold in a cell), as a read one's is. The line and when are in the help role in
//!   `muted-foreground`.
//! - No taller than 384 px is read as the list's room in rows at the 18 px a row the settings
//!   dialog reads (704 px, 39 rows): 21 rows, then it scrolls ([`crate::Scroll`]).
//! - Keyboard focus on a notice is `focus-mark` in `ring` at its start, down its rows; hover is
//!   the hover ground. Without color the focus mark and the unread dot still say which is which.
//! - Empty, the bell (no struck-through bell glyph yet) over the empty words, both in
//!   `muted-foreground`, centered, with a blank row above and below at regular (32 px), none at
//!   compact.
//!
//! What the contract does not settle here: the notice paints carry only `flat` over `background`,
//! but the panel stands on `popover` (`standsOn.panel`) and the contract has no `flatOn.popover`
//! for them; sokkel-tui draws the `flat` form as it is, never mixing its own. The neutral dot is
//! `muted-foreground` at 50 percent, which a cell cannot draw: it is drawn in the opaque token. A
//! read title is `foreground` at 90 percent: drawn in `popover-foreground`. The bell struck through
//! has no glyph in glyphs.json; the bell is sokkel-tui's own stand-in until it holds one.
//!
//! Keys (the spec's `keyboard`): Enter or Space on the bell opens the inbox, Escape closes it.
//! Open, it is a layer: Tab and Shift+Tab move between Mark all as read and the notices, round;
//! Up and Down move between the notices, Home and End to the first and the last; Enter or Space
//! opens the notice with focus (the app marks it read) or marks all read. PageUp and PageDown move
//! the list. Opening puts focus on the first notice, the reason the inbox is opened. Unread said
//! in words goes to the status line ([`NotificationInbox::tip`]), since the dot alone carries it.

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::cells::{cols, gap_rows};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::scroll::Scroll;
use crate::table::StatusTone;
use crate::text::{self, Plural, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Clear, StatefulWidget, Widget};

/// The panel's width, in px (`sizes.panel.width`).
const PANEL_PX: f64 = 320.0;
/// The list's most rows: 384 px at 18 px a row.
const LIST_ROWS: u16 = 21;
/// The empty state's padding down, in px.
const EMPTY_PAD_PX: f64 = 32.0;
/// The count's most, past which it says `99+`.
const COUNT_MAX: usize = 99;

/// One notice in the inbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub id: String,
    pub title: String,
    /// A line under the title; none takes no row.
    pub line: Option<String>,
    /// When it came, as the app writes it (`2 min ago`).
    pub when: String,
    /// Its dot's tone: [`StatusTone::Quiet`] is the spec's neutral.
    pub tone: StatusTone,
    /// Not read yet: on the unread ground with a dot, and counted on the bell.
    pub unread: bool,
}

impl Notice {
    pub fn new(id: impl Into<String>, title: impl Into<String>, when: impl Into<String>) -> Notice {
        Notice {
            id: id.into(),
            title: title.into(),
            line: None,
            when: when.into(),
            tone: StatusTone::Quiet,
            unread: false,
        }
    }

    pub fn line(mut self, line: impl Into<String>) -> Self {
        self.line = Some(line.into());
        self
    }

    pub fn tone(mut self, tone: StatusTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn unread(mut self, unread: bool) -> Self {
        self.unread = unread;
        self
    }

    /// The rows it takes: the title, the line where it has one, and when.
    fn rows(&self) -> u16 {
        2 + u16::from(self.line.is_some())
    }
}

/// The inbox's words, with sokkel-ui's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxWords {
    /// The bell's name while any is unread, `{count}` written in; with none it is named by
    /// [`InboxWords::title`], as the message's `=0` form says.
    pub bell: Plural,
    pub title: String,
    pub mark_all_read: String,
    pub empty: String,
    /// Said in the status line for an unread notice with focus.
    pub unread: String,
}

impl Default for InboxWords {
    fn default() -> InboxWords {
        InboxWords {
            bell: Plural::new("Notifications, {count} unread", "Notifications, {count} unread"),
            title: "Notifications".into(),
            mark_all_read: "Mark all as read".into(),
            empty: "You are all caught up".into(),
            unread: "Unread".into(),
        }
    }
}

/// Which stop in the open panel has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InboxFocus {
    /// No stop: an empty inbox with nothing to press.
    #[default]
    None,
    MarkAllRead,
    /// A notice, by its index.
    Notice(usize),
}

/// The inbox's state, kept by the app between frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InboxState {
    /// Whether the inbox is open (`open`).
    pub open: bool,
    pub focus: InboxFocus,
    /// The list's scroll.
    pub scroll: Scroll,
    /// The notice under the pointer.
    pub hover: Option<usize>,
    /// The pointer over Mark all as read.
    pub hover_mark: bool,
    /// Focus was reached by the keyboard: the ring shows.
    keyboard: bool,
    /// Where the bell, the panel and Mark all as read were last drawn.
    bell: Rect,
    panel: Rect,
    mark: Option<Rect>,
}

impl InboxState {
    /// Where the bell was last drawn: the panel's anchor.
    pub fn bell(&self) -> Rect {
        self.bell
    }

    /// Where the panel was last drawn.
    pub fn panel(&self) -> Rect {
        self.panel
    }

    fn close(&mut self) {
        self.open = false;
        self.focus = InboxFocus::None;
        self.hover = None;
        self.hover_mark = false;
        self.keyboard = false;
        self.mark = None;
    }
}

/// What a key or the pointer did to the inbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboxEvent {
    Ignored,
    Opened,
    /// Closed: focus back on the bell.
    Closed,
    /// Focus, the hover or the list's scroll moved.
    Moved,
    /// A notice pressed, by its id: the app opens what it is about and marks it read.
    OpenNotice(String),
    MarkAllRead,
}

/// A notification inbox. Build it each frame from the app's notices; draw the bell with
/// [`StatefulWidget`] and the open panel with [`NotificationInbox::render_panel`], last.
#[derive(Debug, Clone)]
pub struct NotificationInbox<'a> {
    look: &'a Look,
    notices: Vec<Notice>,
    opens: bool,
    mark_all: bool,
    focused: bool,
    hovered: bool,
    words: InboxWords,
}

impl<'a> NotificationInbox<'a> {
    pub fn new(look: &'a Look, notices: impl IntoIterator<Item = Notice>) -> NotificationInbox<'a> {
        NotificationInbox {
            look,
            notices: notices.into_iter().collect(),
            opens: true,
            mark_all: false,
            focused: false,
            hovered: false,
            words: InboxWords::default(),
        }
    }

    /// Each notice is a button the app opens (`onOpen`), on by default: off, the notices are
    /// read only, take no focus and no hover.
    pub fn opens(mut self, on: bool) -> Self {
        self.opens = on;
        self
    }

    /// The app marks all read (`onMarkAllRead`): Mark all as read shows while any is unread.
    pub fn mark_all_read(mut self, on: bool) -> Self {
        self.mark_all = on;
        self
    }

    /// Keyboard focus on the bell.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// The pointer over the bell.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    pub fn words(mut self, words: InboxWords) -> Self {
        self.words = words;
        self
    }

    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    /// How many are unread.
    pub fn unread(&self) -> usize {
        self.notices.iter().filter(|n| n.unread).count()
    }

    /// The bell's name: `Notifications, 3 unread`, or the title with none unread.
    pub fn bell_words(&self) -> String {
        match self.unread() {
            0 => self.words.title.clone(),
            n => self.words.bell.say(n),
        }
    }

    /// The count over the bell, while any is unread: `99+` past 99.
    pub fn count(&self) -> Option<String> {
        match self.unread() {
            0 => None,
            n if n > COUNT_MAX => Some(format!("{COUNT_MAX}+")),
            n => Some(n.to_string()),
        }
    }

    /// The bell's columns: the icon button's three, and the count's digits.
    pub fn bell_width(&self) -> u16 {
        3 + self.count().map_or(0, |c| text::width(&c) as u16)
    }

    /// Whether Mark all as read shows: the app wants it and any is unread.
    pub fn shows_mark_all(&self) -> bool {
        self.mark_all && self.unread() > 0
    }

    /// The stops of the open panel, in Tab's order: Mark all as read, then the notices.
    fn stops(&self) -> Vec<InboxFocus> {
        let mut s = Vec::new();
        if self.shows_mark_all() {
            s.push(InboxFocus::MarkAllRead);
        }
        if self.opens {
            s.extend((0..self.notices.len()).map(InboxFocus::Notice));
        }
        s
    }

    /// The stop focus goes to on opening: the first notice, else Mark all as read.
    fn first_stop(&self) -> InboxFocus {
        if self.opens && !self.notices.is_empty() {
            InboxFocus::Notice(0)
        } else if self.shows_mark_all() {
            InboxFocus::MarkAllRead
        } else {
            InboxFocus::None
        }
    }

    /// Keep focus on a stop that is still there: Mark all as read gone (all read), it moves to
    /// the first notice; a notice gone, to the last.
    fn settle(&self, state: &mut InboxState) {
        let stops = self.stops();
        state.focus = match state.focus {
            f if stops.contains(&f) => f,
            InboxFocus::Notice(_) if self.opens && !self.notices.is_empty() => {
                InboxFocus::Notice(self.notices.len() - 1)
            }
            _ => self.first_stop(),
        };
        if state.hover.is_some_and(|k| k >= self.notices.len() || !self.opens) {
            state.hover = None;
        }
    }

    /// Each notice's first row in the list, and the list's rows.
    fn offsets(&self) -> (Vec<u16>, u16) {
        let mut y = 0;
        let offs = self
            .notices
            .iter()
            .map(|n| {
                let at = y;
                y += n.rows();
                at
            })
            .collect();
        (offs, y)
    }

    /// The rows the list asks for: its notices, or the empty state.
    fn list_rows(&self) -> u16 {
        if self.notices.is_empty() {
            2 + 2 * gap_rows(self.look, EMPTY_PAD_PX)
        } else {
            self.offsets().1
        }
    }

    /// Where the panel opens for a bell at `anchor` in `window`: 38 columns (at most the window
    /// less 4), its end level with the bell's, under it, or over it where there is more room there;
    /// as tall as its list asks, at most 21 rows of it, at most the room it has.
    pub fn panel_area(&self, window: Rect, anchor: Rect) -> Rect {
        let w = cols(PANEL_PX)
            .min(window.width.saturating_sub(4))
            .max(12.min(window.width));
        let h = 4 + self.list_rows().min(LIST_ROWS);
        let below = window.bottom().saturating_sub(anchor.bottom());
        let above = anchor.y.saturating_sub(window.y);
        let x = anchor
            .right()
            .saturating_sub(w)
            .min(window.right().saturating_sub(w))
            .max(window.x);
        if h <= below || below >= above {
            Rect::new(x, anchor.bottom(), w, h.min(below))
        } else {
            let h = h.min(above);
            Rect::new(x, anchor.y - h, w, h)
        }
    }

    /// The list's view in a panel drawn at `area`: inside the box, under the head and its rule.
    fn view(area: Rect) -> Rect {
        Rect::new(
            area.x + 1,
            area.y + 3,
            area.width.saturating_sub(2),
            area.height.saturating_sub(4),
        )
    }

    fn mark_button(&self, state: &InboxState) -> Button<'a> {
        Button::new(self.look, self.words.mark_all_read.clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Xs)
            .focused(state.focus == InboxFocus::MarkAllRead && state.keyboard)
            .hovered(state.hover_mark)
    }

    fn bell_button(&self, open: bool) -> Button<'a> {
        Button::icon(self.look, self.look.glyphs().bell, self.bell_words())
            .variant(ButtonVariant::Ghost)
            .opens_menu(open)
            .focused(self.focused && !open)
            .hovered(self.hovered)
    }

    /// Bring the focused notice into the list's view.
    fn reveal(&self, state: &mut InboxState) {
        if let InboxFocus::Notice(k) = state.focus {
            let (offs, _) = self.offsets();
            if let (Some(&y), Some(n)) = (offs.get(k), self.notices.get(k)) {
                let top = state.scroll.view().y;
                state.scroll.reveal(top + y, n.rows());
            }
        }
    }

    fn open(&self, state: &mut InboxState) -> InboxEvent {
        state.open = true;
        state.focus = self.first_stop();
        state.scroll.top = 0;
        state.hover = None;
        state.hover_mark = false;
        InboxEvent::Opened
    }

    /// Answer a key: the bell's while the inbox is closed and the bell has focus, the panel's
    /// while it is open.
    pub fn handle(&self, state: &mut InboxState, key: KeyPress) -> InboxEvent {
        if key.alt || key.ctrl {
            return InboxEvent::Ignored;
        }
        if !state.open {
            if key.is_press() {
                state.keyboard = true;
                return self.open(state);
            }
            return InboxEvent::Ignored;
        }
        self.settle(state);
        let stops = self.stops();
        let notices: Vec<InboxFocus> = stops
            .iter()
            .copied()
            .filter(|f| matches!(f, InboxFocus::Notice(_)))
            .collect();
        let at = stops.iter().position(|&f| f == state.focus);
        let go = |state: &mut InboxState, to: InboxFocus| {
            state.focus = to;
            state.keyboard = true;
            self.reveal(state);
            InboxEvent::Moved
        };
        match key.key {
            Key::Escape => {
                state.close();
                InboxEvent::Closed
            }
            Key::Tab | Key::BackTab if !stops.is_empty() => {
                let n = stops.len();
                let to = match (at, key.key) {
                    (None, Key::Tab) => 0,
                    (None, _) => n - 1,
                    (Some(a), Key::Tab) => (a + 1) % n,
                    (Some(a), _) => (a + n - 1) % n,
                };
                go(state, stops[to])
            }
            Key::Down | Key::Up if !notices.is_empty() => {
                let k = match state.focus {
                    InboxFocus::Notice(k) => k,
                    _ => {
                        return go(state, notices[0]);
                    }
                };
                let to = if key.key == Key::Down {
                    (k + 1).min(self.notices.len() - 1)
                } else {
                    k.saturating_sub(1)
                };
                go(state, InboxFocus::Notice(to))
            }
            Key::Home if !notices.is_empty() => go(state, notices[0]),
            Key::End if !notices.is_empty() => go(state, notices[notices.len() - 1]),
            Key::Enter | Key::Char(' ') => match state.focus {
                InboxFocus::Notice(k) => self
                    .notices
                    .get(k)
                    .map_or(InboxEvent::Ignored, |n| InboxEvent::OpenNotice(n.id.clone())),
                InboxFocus::MarkAllRead => InboxEvent::MarkAllRead,
                InboxFocus::None => InboxEvent::Ignored,
            },
            _ if state.scroll.key(key) => InboxEvent::Moved,
            _ => InboxEvent::Ignored,
        }
    }

    /// The notice at `at` in the open panel, by its index.
    pub fn notice_at(&self, state: &InboxState, at: Position) -> Option<usize> {
        if !state.open || self.notices.is_empty() {
            return None;
        }
        let p = state.scroll.at(at)?;
        let row = p.y.checked_sub(state.scroll.view().y)?;
        let (offs, _) = self.offsets();
        offs.iter()
            .zip(&self.notices)
            .position(|(&y, n)| row >= y && row < y + n.rows())
    }

    /// A pointer event on the bell and the open panel, where they were last drawn. Closed, a
    /// press on the bell opens it; open, a press on the bell or outside the panel closes it, a
    /// press on a notice opens the notice and one on Mark all as read marks all read; the hover
    /// follows the pointer, and the wheel moves the list.
    pub fn pointer(&self, state: &mut InboxState, p: Pointer) -> InboxEvent {
        if !state.open {
            if p.kind == PointerKind::Press && state.bell.contains(p.at) {
                state.keyboard = false;
                return self.open(state);
            }
            return InboxEvent::Ignored;
        }
        self.settle(state);
        let on_mark = state.mark.is_some_and(|m| m.contains(p.at));
        let notice = if self.opens { self.notice_at(state, p.at) } else { None };
        match p.kind {
            PointerKind::Move => {
                let changed = state.hover != notice || state.hover_mark != on_mark;
                state.hover = notice;
                state.hover_mark = on_mark;
                if changed {
                    InboxEvent::Moved
                } else {
                    InboxEvent::Ignored
                }
            }
            PointerKind::ScrollUp | PointerKind::ScrollDown => {
                if state.scroll.pointer(p) {
                    InboxEvent::Moved
                } else {
                    InboxEvent::Ignored
                }
            }
            PointerKind::Press => {
                if state.bell.contains(p.at) {
                    state.close();
                    return InboxEvent::Closed;
                }
                if on_mark {
                    state.focus = InboxFocus::MarkAllRead;
                    state.keyboard = false;
                    return InboxEvent::MarkAllRead;
                }
                if let Some(k) = notice {
                    state.focus = InboxFocus::Notice(k);
                    state.keyboard = false;
                    return InboxEvent::OpenNotice(self.notices[k].id.clone());
                }
                if state.panel.contains(p.at) {
                    InboxEvent::Ignored
                } else {
                    state.close();
                    InboxEvent::Closed
                }
            }
            _ => InboxEvent::Ignored,
        }
    }

    /// The columns a title has in a list view `width` wide: less the pads, the dot and its gap,
    /// and the unread dot and its gap.
    fn title_room(width: u16) -> usize {
        width.saturating_sub(8) as usize
    }

    /// A line's or a time's columns: the title's, less nothing at the end.
    fn line_room(width: u16) -> usize {
        width.saturating_sub(6) as usize
    }

    /// What the status line says: the bell's name while it has focus; open, for a notice with
    /// focus, its title and line where they are cut short, and Unread said in words.
    pub fn tip(&self, state: &InboxState) -> Option<String> {
        if !state.open {
            return self.focused.then(|| self.bell_words());
        }
        let InboxFocus::Notice(k) = state.focus else {
            return None;
        };
        let n = self.notices.get(k)?;
        let view = state.scroll.view();
        let width = Scroll::content_area(view, self.offsets().1).width;
        let title_cut = text::width(&n.title) > Self::title_room(width);
        let line_cut = n.line.as_ref().filter(|l| text::width(l) > Self::line_room(width));
        if !title_cut && line_cut.is_none() && !n.unread {
            return None;
        }
        let mut words = n.title.clone();
        if let Some(l) = line_cut {
            words += &format!("  {l}");
        }
        if n.unread {
            words += &format!("  {}", self.words.unread);
        }
        Some(words)
    }

    /// Draw the open panel for a bell at `anchor`, in `window`: last, over what is under it.
    pub fn render_panel(&self, window: Rect, anchor: Rect, buf: &mut Buffer, state: &mut InboxState) {
        if !state.open {
            return;
        }
        self.settle(state);
        state.bell = anchor;
        let area = self.panel_area(window, anchor).intersection(buf.area);
        state.panel = area;
        state.mark = None;
        if area.width < 6 || area.height < 4 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let ground = look.color("popover");
        let ink = look.color("popover-foreground");
        let edge = look.color("border");
        let page = look.color("background");
        let quiet = look.color("muted-foreground");

        Clear.render(area, buf);
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(page)));
        let inner = block.inner(area);
        block.render(area, buf);
        buf.set_style(inner, Style::new().bg(t(ground)).fg(t(ink)));

        // The head: the title, and Mark all as read at its end.
        let y = inner.y;
        let mut title_end = inner.right().saturating_sub(1);
        if self.shows_mark_all() {
            let b = self.mark_button(state);
            let bw = b.width().min(inner.width.saturating_sub(2));
            let r = Rect::new(inner.right().saturating_sub(1 + bw), y, bw, 1);
            (&b).render(r, buf);
            state.mark = Some(r);
            title_end = r.x.saturating_sub(1);
        }
        let room = title_end.saturating_sub(inner.x + 1) as usize;
        buf.set_string(
            inner.x + 1,
            y,
            text::truncate(&self.words.title, room, glyphs.ellipsis),
            TextRole::Head.style(look).fg(t(ink)),
        );

        // The rule under the head, teed into the box's sides.
        let bx = look.box_glyphs("radius-surface");
        let ry = y + 1;
        if ry < area.bottom() - 1 {
            let st = Style::new().fg(t(edge));
            buf[(area.x, ry)].set_symbol(bx.tee_start).set_style(st.bg(t(page)));
            for x in inner.x..inner.right() {
                buf[(x, ry)].set_symbol(bx.across).set_style(st.bg(t(ground)));
            }
            buf[(area.right() - 1, ry)]
                .set_symbol(bx.tee_end)
                .set_style(st.bg(t(page)));
        }

        let view = Self::view(area);
        if view.height == 0 {
            return;
        }
        if self.notices.is_empty() {
            let pad = gap_rows(look, EMPTY_PAD_PX);
            let st = TextRole::Body.style(look).fg(t(quiet));
            let center = |s: &str| view.x + view.width.saturating_sub(text::width(s) as u16) / 2;
            let by = view.y + pad;
            if by < view.bottom() {
                buf.set_string(center(glyphs.bell), by, glyphs.bell, st);
            }
            if by + 1 < view.bottom() {
                let words = text::truncate(&self.words.empty, view.width as usize, glyphs.ellipsis);
                buf.set_string(center(&words), by + 1, &words, st);
            }
            return;
        }
        let (offs, rows) = self.offsets();
        let mut scroll = state.scroll;
        let focus = state.focus;
        let keyboard = state.keyboard;
        let hover = if self.opens { state.hover } else { None };
        scroll.render(look, buf, view, rows, |buf, room| {
            for (k, (n, &oy)) in self.notices.iter().zip(&offs).enumerate() {
                let y0 = room.y + oy;
                self.draw_notice(
                    buf,
                    room,
                    y0,
                    n,
                    hover == Some(k),
                    keyboard && focus == InboxFocus::Notice(k),
                );
            }
        });
        state.scroll = scroll;
    }

    fn draw_notice(&self, buf: &mut Buffer, room: Rect, y0: u16, n: &Notice, hovered: bool, focused: bool) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let ink = look.color("popover-foreground");
        let quiet = look.color("muted-foreground");
        let bare = look.depth() == Depth::None;
        let rows = n.rows();
        if room.width < 8 {
            return;
        }
        // The wash: the list's column of padding left at each side.
        let state = if hovered {
            "hover"
        } else if n.unread {
            "unread"
        } else {
            "rest"
        };
        let wash = look.paint(&format!("notification-inbox.base.{state}.notice"), "ground");
        let band = Rect::new(room.x + 1, y0, room.width - 2, rows).intersection(buf.area);
        if let Some(g) = wash {
            buf.set_style(band, Style::new().bg(t(g)));
        }
        if focused {
            let ring = look
                .ring("notification-inbox.base.focus.notice", "ring")
                .unwrap_or_else(|| look.color("ring"));
            for y in y0..y0 + rows {
                buf[(room.x + 1, y)].set_symbol(glyphs.focus_mark).set_fg(t(ring));
            }
        }
        // The tone's dot, then the column: the title, the line, when.
        let dot = look.color(n.tone.tokens().0);
        buf[(room.x + 2, y0)].set_symbol(glyphs.status_dot).set_fg(t(dot));
        let x = room.x + 4;
        // An unread title is medium (450, contract 0.37.5), which a cell does not draw bold: its
        // wash and the dot at its end say it.
        let role = TextRole::Body;
        let mut title_st = role.style(look).fg(t(ink));
        if bare && focused {
            title_st = title_st.add_modifier(Modifier::REVERSED);
        }
        buf.set_string(
            x,
            y0,
            text::truncate(&n.title, Self::title_room(room.width), glyphs.ellipsis),
            title_st,
        );
        if n.unread {
            let primary = look.color("primary");
            buf[(room.right() - 3, y0)]
                .set_symbol(glyphs.status_dot)
                .set_fg(t(primary));
        }
        let help = TextRole::Help.style(look).fg(t(quiet));
        let mut y = y0 + 1;
        if let Some(l) = &n.line {
            buf.set_string(
                x,
                y,
                text::truncate(l, Self::line_room(room.width), glyphs.ellipsis),
                help,
            );
            y += 1;
        }
        buf.set_string(
            x,
            y,
            text::truncate(&n.when, Self::line_room(room.width), glyphs.ellipsis),
            help,
        );
    }
}

/// The bell: a ghost icon button, its count in its end pad while any is unread.
impl StatefulWidget for &NotificationInbox<'_> {
    type State = InboxState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut InboxState) {
        let area = area.intersection(buf.area);
        let w = self.bell_width().min(area.width);
        state.bell = Rect::new(area.x, area.y, w, area.height.min(1));
        if area.width < 3 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let focused = self.focused && !state.open;
        let b = self.bell_button(state.open);
        let (x, y) = (area.x, area.y);
        (&b).render(Rect::new(x, y, 3, 1), buf);
        // Without color an icon button's focus is the glyph reversed (principle 22).
        if bare && focused {
            buf[(x + 1, y)].modifier.insert(Modifier::REVERSED);
        }
        let Some(count) = self.count() else {
            return;
        };
        let cw = text::width(&count) as u16;
        if 3 + cw > area.width {
            return;
        }
        let pad = buf[(x + 2, y)].clone();
        let mut st = TextRole::Badge
            .style(look)
            .fg(t(look.color("critical-foreground")))
            .bg(t(look.color("critical")));
        if bare && focused {
            st = st.add_modifier(Modifier::REVERSED);
        }
        buf.set_string(x + 2, y, &count, st);
        buf[(x + 2 + cw, y)] = pad;
        if focused && !bare {
            let ring = look
                .ring("button.ghost.focus.container", "outline")
                .unwrap_or_else(|| look.color("ring"));
            if x + 3 + cw < buf.area.right() {
                buf[(x + 3 + cw, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
    }
}
