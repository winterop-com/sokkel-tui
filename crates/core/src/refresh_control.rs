//! Refresh control, from sokkel-design `parts/refresh-control`.
//!
//! Refreshing a dashboard: when it last refreshed, already written for a reader, then one group of
//! a button that refreshes now, a pause that holds refreshing by itself without losing the
//! interval (where the app offers one and an interval is set), and a menu choosing how often it
//! refreshes by itself, Off or an interval, closing on a choice.
//!
//! The spec has no `cells` note yet; sokkel-tui reads it as its parts' cells read a button group
//! (proposal c119):
//!
//! - **One row.** The updated words in the help role and `muted-foreground`, left out below
//!   `updatedFrom` (sm) as the app gives the window's width ([`RefreshControl::window`]), then a
//!   column, then the group.
//! - **The group.** A [`ButtonGroup`] of ghost buttons at sm: Refresh (`rotate-cw`, the
//!   catalog's refresh mark), the pause (sokkel-tui's own pause glyph, or `play` while paused,
//!   pressed while paused), and the interval written (`Off`, `30s`, `5m`) with `chevron-down` in
//!   `muted-foreground` after it, the interval in `muted-foreground` while paused. The buttons
//!   touch, their dividers in the group's `border`, and `edge-start` and `edge-end` in the group's
//!   edge close it at its ends.
//! - **Refreshing.** A glyph does not turn in a cell: the refresh mark gives way to the spinner's
//!   frames, as a busy button's does.
//! - **The menu.** A [`DropdownMenu`] at the interval's end, its intervals as radio rows, the one
//!   set chosen; a choice closes it.
//! - **Words.** Each button's name in the status line while it has focus ([`RefreshControl::tip`]),
//!   the cells form of its title.

use crate::button::{Button, ButtonGroup, ButtonSize, ButtonVariant, IconPlace};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{Item, MenuAlign, PopupRow};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// The window's width in px from which the updated words show (`layout.updatedFrom`, sm).
const UPDATED_FROM_PX: f64 = 640.0;

/// The intervals the menu offers by default, in seconds, 0 for never (`REFRESH_INTERVALS`).
pub const REFRESH_INTERVALS: [u32; 5] = [0, 10, 30, 60, 300];

/// The words a refresh control says, with the catalog's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshWords {
    pub refresh: String,
    pub every: String,
    pub off: String,
    pub pause: String,
    pub resume: String,
    /// `{value}s`: an interval under a minute.
    pub seconds: String,
    /// `{value}m`: an interval of a minute or more.
    pub minutes: String,
}

impl Default for RefreshWords {
    fn default() -> RefreshWords {
        RefreshWords {
            refresh: "Refresh".into(),
            every: "Refresh every".into(),
            off: "Off".into(),
            pause: "Pause".into(),
            resume: "Resume".into(),
            seconds: "{value}s".into(),
            minutes: "{value}m".into(),
        }
    }
}

impl RefreshWords {
    /// An interval written for a reader: `Off`, `30s`, `5m` (seconds under a minute, minutes from
    /// one).
    pub fn interval(&self, seconds: u32) -> String {
        if seconds == 0 {
            return self.off.clone();
        }
        let (value, form) = if seconds < 60 {
            (seconds.to_string(), &self.seconds)
        } else {
            let m = seconds as f64 / 60.0;
            let v = if m.fract() == 0.0 {
                format!("{}", m as u64)
            } else {
                format!("{}", (m * 10.0).round() / 10.0)
            };
            (v, &self.minutes)
        };
        form.replace("{value}", &value)
    }
}

/// A stop of the control's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshFocus {
    Refresh,
    Pause,
    Interval,
}

/// What the control keeps between frames: its focus, the pointer's button and the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RefreshState {
    pub focus: Option<RefreshFocus>,
    pub hovered: Option<RefreshFocus>,
    pub menu: MenuState,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshEvent {
    Ignored,
    /// Refresh now (`onRefresh`).
    Refresh,
    /// Hold refreshing by itself (`true`) or resume it (`onPausedChange`).
    Paused(bool),
    /// An interval chosen, in seconds (`onIntervalChange`); the menu closed.
    Interval(u32),
    /// The menu opened, moved or closed without a choice.
    Menu,
}

/// A refresh control. Build it each frame with the app's values and draw it.
#[derive(Debug, Clone)]
pub struct RefreshControl<'a> {
    look: &'a Look,
    interval: u32,
    intervals: Vec<u32>,
    refreshing: bool,
    elapsed_ms: u64,
    paused: Option<bool>,
    updated: Option<String>,
    window: Option<u16>,
    words: RefreshWords,
}

impl<'a> RefreshControl<'a> {
    /// `interval` seconds between refreshes by itself; 0 is never.
    pub fn new(look: &'a Look, interval: u32) -> RefreshControl<'a> {
        RefreshControl {
            look,
            interval,
            intervals: REFRESH_INTERVALS.to_vec(),
            refreshing: false,
            elapsed_ms: 0,
            paused: None,
            updated: None,
            window: None,
            words: RefreshWords::default(),
        }
    }

    /// The intervals the menu offers, in seconds, 0 for never.
    pub fn intervals(mut self, seconds: impl IntoIterator<Item = u32>) -> Self {
        self.intervals = seconds.into_iter().collect();
        self
    }

    /// A refresh runs: the mark turns, `elapsed_ms` into it.
    pub fn refreshing(mut self, on: bool, elapsed_ms: u64) -> Self {
        self.refreshing = on;
        self.elapsed_ms = elapsed_ms;
        self
    }

    /// The app offers a pause (`onPausedChange`), and whether refreshing by itself is held: the
    /// pause button shows while an interval is set.
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = Some(paused);
        self
    }

    /// When it last refreshed, already written for a reader (`updated 2 min ago`).
    pub fn updated(mut self, words: impl Into<String>) -> Self {
        self.updated = Some(words.into());
        self
    }

    /// The window's width in columns: the updated words show from `updatedFrom` (sm).
    pub fn window(mut self, cols: u16) -> Self {
        self.window = Some(cols);
        self
    }

    pub fn words(mut self, words: RefreshWords) -> Self {
        self.words = words;
        self
    }

    fn pausable(&self) -> bool {
        self.paused.is_some() && self.interval > 0
    }

    fn is_paused(&self) -> bool {
        self.pausable() && self.paused == Some(true)
    }

    fn shows_updated(&self) -> bool {
        self.updated.is_some() && self.window.is_none_or(|w| w >= crate::cells::cols(UPDATED_FROM_PX))
    }

    /// Its stops in Tab's order: refresh, the pause where shown, the interval.
    pub fn stops(&self) -> Vec<RefreshFocus> {
        let mut s = vec![RefreshFocus::Refresh];
        if self.pausable() {
            s.push(RefreshFocus::Pause);
        }
        s.push(RefreshFocus::Interval);
        s
    }

    fn interval_label(&self) -> String {
        self.words.interval(self.interval)
    }

    fn buttons(&self, state: &RefreshState) -> Vec<(RefreshFocus, Button<'a>)> {
        let look = self.look;
        let glyphs = look.glyphs();
        let lit = |f: RefreshFocus| (state.focus == Some(f), state.hovered == Some(f));
        let mut out = Vec::new();
        let (fo, ho) = lit(RefreshFocus::Refresh);
        out.push((
            RefreshFocus::Refresh,
            Button::icon(look, glyphs.retry, self.words.refresh.clone())
                .variant(ButtonVariant::Ghost)
                .busy(self.refreshing, self.elapsed_ms)
                .focused(fo)
                .hovered(ho),
        ));
        if self.pausable() {
            let paused = self.is_paused();
            let (fo, ho) = lit(RefreshFocus::Pause);
            let (glyph, name) = if paused {
                (glyphs.play, self.words.resume.clone())
            } else {
                (glyphs.pause, self.words.pause.clone())
            };
            out.push((
                RefreshFocus::Pause,
                Button::icon(look, glyph, name)
                    .variant(ButtonVariant::Ghost)
                    .pressed(paused)
                    .focused(fo)
                    .hovered(ho),
            ));
        }
        let (fo, ho) = lit(RefreshFocus::Interval);
        out.push((
            RefreshFocus::Interval,
            Button::new(look, self.interval_label())
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Sm)
                .with_icon(glyphs.chevron_down, IconPlace::End)
                .opens_menu(state.menu.open)
                .focused(fo)
                .hovered(ho),
        ));
        out
    }

    fn group(&self, state: &RefreshState) -> (Vec<RefreshFocus>, ButtonGroup<'a>) {
        let (stops, buttons): (Vec<_>, Vec<_>) = self.buttons(state).into_iter().unzip();
        (stops, ButtonGroup::new(self.look, buttons))
    }

    /// Its columns: the updated words and a column where they show, then the group.
    pub fn width(&self) -> u16 {
        let (_, group) = self.group(&RefreshState::default());
        let lead = if self.shows_updated() {
            text::width(self.updated.as_deref().unwrap_or("")) as u16 + 1
        } else {
            0
        };
        lead + group.width()
    }

    /// Where the group stands in a control drawn at `area`: at its end.
    fn group_area(&self, area: Rect, state: &RefreshState) -> Rect {
        let (_, group) = self.group(state);
        let w = group.width().min(area.width);
        Rect::new(area.right() - w, area.y, w, 1)
    }

    /// Each stop's cells in a control drawn at `area`.
    pub fn areas(&self, area: Rect, state: &RefreshState) -> Vec<(RefreshFocus, Rect)> {
        let (stops, group) = self.group(state);
        stops
            .into_iter()
            .zip(group.areas(self.group_area(area, state)))
            .collect()
    }

    fn menu(&self) -> DropdownMenu<'a> {
        let rows = self
            .intervals
            .iter()
            .map(|s| PopupRow::Item(Item::new(self.words.interval(*s)).radio(*s == self.interval)));
        DropdownMenu::new(self.look, rows)
            .align(MenuAlign::End)
            .min_width(crate::cells::cols(144.0))
    }

    fn anchor(&self, area: Rect, state: &RefreshState) -> Rect {
        self.areas(area, state)
            .into_iter()
            .find(|(f, _)| *f == RefreshFocus::Interval)
            .map_or(area, |(_, r)| r)
    }

    /// Answer a key on the stop that has focus; with the menu open, the menu's keys.
    pub fn handle(&self, state: &mut RefreshState, key: KeyPress) -> RefreshEvent {
        if state.menu.open {
            return self.menu_event(state, |m, s| m.handle(s, key));
        }
        match state.focus {
            Some(RefreshFocus::Refresh) if key.is_press() => RefreshEvent::Refresh,
            Some(RefreshFocus::Pause) if key.is_press() && self.pausable() => RefreshEvent::Paused(!self.is_paused()),
            Some(RefreshFocus::Interval) if key.is_press() || key.is(Key::Down) => {
                self.menu_event(state, |m, s| m.handle(s, key))
            }
            _ => RefreshEvent::Ignored,
        }
    }

    fn menu_event(
        &self,
        state: &mut RefreshState,
        f: impl FnOnce(&DropdownMenu, &mut MenuState) -> MenuEvent,
    ) -> RefreshEvent {
        match f(&self.menu(), &mut state.menu) {
            MenuEvent::Action(row, _) => {
                // A radio row keeps a menu open; here a choice closes it (`closeOnClick`).
                state.menu = MenuState::default();
                state.focus = Some(RefreshFocus::Interval);
                self.intervals
                    .get(row)
                    .map_or(RefreshEvent::Menu, |s| RefreshEvent::Interval(*s))
            }
            MenuEvent::Closed => {
                state.focus = Some(RefreshFocus::Interval);
                RefreshEvent::Menu
            }
            MenuEvent::Ignored => RefreshEvent::Ignored,
            _ => RefreshEvent::Menu,
        }
    }

    /// A pointer event on the control drawn at `area` in `window`: the hover, a press on a button,
    /// and the open menu's rows.
    pub fn pointer(&self, state: &mut RefreshState, area: Rect, window: Rect, p: Pointer) -> RefreshEvent {
        let anchor = self.anchor(area, state);
        if state.menu.open {
            return self.menu_event(state, |m, s| m.pointer(s, window, anchor, p));
        }
        let hit = self
            .areas(area, state)
            .into_iter()
            .find(|(_, r)| r.contains(p.at))
            .map(|(f, _)| f);
        match p.kind {
            PointerKind::Move => {
                state.hovered = hit;
                RefreshEvent::Ignored
            }
            PointerKind::Press => match hit {
                Some(RefreshFocus::Refresh) => RefreshEvent::Refresh,
                Some(RefreshFocus::Pause) => RefreshEvent::Paused(!self.is_paused()),
                Some(RefreshFocus::Interval) => self.menu_event(state, |m, s| m.pointer(s, window, anchor, p)),
                None => RefreshEvent::Ignored,
            },
            _ => RefreshEvent::Ignored,
        }
    }

    /// What the status line says while a stop has focus: its name (`Refresh`, `Pause`,
    /// `Refresh every`) and, on the interval, the interval set.
    pub fn tip(&self, state: &RefreshState) -> Option<String> {
        Some(match state.focus? {
            RefreshFocus::Refresh => self.words.refresh.clone(),
            RefreshFocus::Pause if self.is_paused() => self.words.resume.clone(),
            RefreshFocus::Pause => self.words.pause.clone(),
            RefreshFocus::Interval => format!("{}: {}", self.words.every, self.interval_label()),
        })
    }

    /// Draw the control at `area`, its group at the end.
    pub fn render(&self, area: Rect, buf: &mut Buffer, state: &RefreshState) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        let garea = self.group_area(area, state);
        if self.shows_updated()
            && let Some(updated) = &self.updated
        {
            let room = garea.x.saturating_sub(area.x + 1) as usize;
            let ink = look
                .paint("refresh-control.base.rest.updated", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            let w = text::truncate(updated, room, glyphs.ellipsis);
            let x = garea.x.saturating_sub(1 + text::width(&w) as u16).max(area.x);
            buf.set_string(x, area.y, w, TextRole::Help.style(look).fg(t(ink)));
        }
        let (_, group) = self.group(state);
        ratatui::widgets::Widget::render(&group, garea, buf);

        // The group's ends in its edge; the dividers in its rule.
        let edge = look
            .paint("refresh-control.base.rest.group", "edge")
            .unwrap_or_else(|| look.color("border"));
        let areas = group.areas(garea);
        if garea.width > 0 {
            buf[(garea.x, garea.y)]
                .set_symbol(glyphs.edge_start)
                .set_style(Style::new().fg(t(edge)));
        }
        if garea.width > 1 {
            buf[(garea.right() - 1, garea.y)]
                .set_symbol(glyphs.edge_end)
                .set_style(Style::new().fg(t(edge)));
        }

        // The interval's chevron always in muted-foreground, its words too while paused.
        if let Some(r) = areas.last() {
            let quiet = t(look
                .paint("refresh-control.base.rest.chevron", "ink")
                .unwrap_or_else(|| look.color("muted-foreground")));
            let end = r.right().saturating_sub(2);
            if end >= r.x && end < buf.area.right() {
                buf[(end, r.y)].set_fg(quiet);
            }
            if self.is_paused() {
                let ink = t(look
                    .paint("refresh-control.base.paused.interval", "ink")
                    .unwrap_or_else(|| look.color("muted-foreground")));
                for x in r.x + 1..end.saturating_sub(1) {
                    buf[(x, r.y)].set_fg(ink);
                }
            }
        }
    }

    /// Draw the open menu, last, over what the page drew: at the interval's end, in `window`.
    pub fn render_menu(&self, area: Rect, window: Rect, buf: &mut Buffer, state: &RefreshState) {
        if state.menu.open {
            self.menu().render(window, self.anchor(area, state), buf, &state.menu);
        }
    }
}
