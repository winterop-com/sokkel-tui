//! Agenda, from sokkel-design `parts/agenda` (preview).
//!
//! Several days' events as one list, a calendar's agenda: each day under a head that stays at the
//! top while its events scroll under it, Today or Tomorrow said beside the date, then its events as
//! a day's list draws them (all-day ones first, then each timed one with its times, its calendar's
//! color bar, title and detail, the line at now on today). Days with nothing on them are left out,
//! or listed and said to be empty; when no day has anything, one line says so.
//!
//! In cells (the spec's `cells` note, which says what sokkel-tui drew as proposal c21):
//! - A day's head is a row: the date in the action role, Today's in `primary-ink`, then Today or
//!   Tomorrow a column after it in `muted-foreground`; its rule in `border` is the row under it,
//!   the `rule` glyph across. Days stand a blank row apart at regular, none at compact (the head's
//!   12 px above).
//! - An event is a row: a column for the focus mark, the times (`09:00-10:00`, the start and end
//!   in the 24-hour form `calendar.time` gives, or the day's list's `All day`) in a column as wide
//!   as the widest, a column, its calendar's color as `rule-start` in that color (an opaque color
//!   token the app names, `primary` without one), a column, the title in the body role in
//!   `foreground`, then two columns and its detail in `muted-foreground`, cut with an ellipsis.
//!   All-day events stand first, then the timed ones by their start.
//! - On today, the line at now is a row at its place among the timed events: the time in
//!   `critical-ink` in the times' column, then the `rule` glyph across in `critical`.
//! - Empty: the words centered in `muted-foreground`, for the whole list or under a day listed
//!   with nothing on it.
//! - The heads stay at the top: scrolled into a day's events, its head and rule are drawn over the
//!   top two rows, the day's events passing under them.
//! - The date's words (`Thursday, December 3`, the catalog's `agenda.day`) and the day's
//!   list's `All day` (`calendar.allDay`) are [`AgendaWords`]' with English defaults.
//!
//! Keys (the spec's `keyboard`): Tab and Shift+Tab reach each event in turn, handing on past the
//! ends ([`AgendaEvent::Ignored`]); Enter or Space opens its details ([`AgendaEvent::Open`], the
//! app drawing them by [`Agenda::event_area`]) or, with no details, says it was pressed
//! ([`AgendaEvent::Select`]). The list scrolls itself from [`AgendaState::top`], keeping the focused
//! event in sight; Up, Down, Page Up, Page Down, Home and End scroll it, as a scrolling container's
//! keys do. Keyboard focus is `focus-mark` in `ring` at the row's start.

use crate::date_field::Day;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::StatefulWidget;

/// When an event happens: a whole day (or days), or from a time to a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgendaTime {
    /// All day, from the first day to the last, both kept.
    AllDay { first: Day, last: Day },
    /// From `start` minutes after midnight on `day` to `end` minutes after it (past 1440 the next
    /// day).
    Timed { day: Day, start: u32, end: u32 },
}

/// One event (`events`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgendaItem {
    pub id: String,
    pub title: String,
    pub detail: Option<String>,
    pub time: AgendaTime,
    /// Its calendar's color, an opaque color token (`kind-blue`); `primary` without one.
    pub color: Option<String>,
}

impl AgendaItem {
    /// A timed event on `day`, from `start` to `end` minutes after midnight.
    pub fn timed(id: impl Into<String>, title: impl Into<String>, day: Day, start: u32, end: u32) -> AgendaItem {
        AgendaItem {
            id: id.into(),
            title: title.into(),
            detail: None,
            time: AgendaTime::Timed { day, start, end },
            color: None,
        }
    }

    /// An all-day event on `day`.
    pub fn all_day(id: impl Into<String>, title: impl Into<String>, day: Day) -> AgendaItem {
        AgendaItem {
            id: id.into(),
            title: title.into(),
            detail: None,
            time: AgendaTime::AllDay { first: day, last: day },
            color: None,
        }
    }

    /// An all-day event's last day, for one over several days.
    pub fn until(mut self, last: Day) -> Self {
        if let AgendaTime::AllDay { first, .. } = self.time {
            self.time = AgendaTime::AllDay {
                first,
                last: last.max(first),
            };
        }
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn color(mut self, token: impl Into<String>) -> Self {
        self.color = Some(token.into());
        self
    }

    fn on(&self, day: Day) -> bool {
        match self.time {
            AgendaTime::AllDay { first, last } => first <= day && day <= last,
            AgendaTime::Timed { day: d, .. } => d == day,
        }
    }

    /// Its order within a day: all-day ones first, then by start.
    fn order(&self) -> (u8, u32) {
        match self.time {
            AgendaTime::AllDay { .. } => (0, 0),
            AgendaTime::Timed { start, .. } => (1, start),
        }
    }
}

/// Days with nothing on them (`emptyDays`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmptyDays {
    #[default]
    Hide,
    Show,
}

/// The agenda's words, with the spec's English defaults; the date's names and `All day` are the
/// calendar's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgendaWords {
    pub today: String,
    pub tomorrow: String,
    pub empty: String,
    /// An all-day event's times (`calendar.allDay`).
    pub all_day: String,
    /// The weekdays' names, Monday first, for the day's words (`Thursday, December 3`).
    pub weekdays: [String; 7],
    pub months: [String; 12],
}

impl Default for AgendaWords {
    fn default() -> AgendaWords {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        AgendaWords {
            today: "Today".into(),
            tomorrow: "Tomorrow".into(),
            empty: "Nothing scheduled".into(),
            all_day: "All day".into(),
            weekdays: s(&[
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ])
            .try_into()
            .unwrap_or_default(),
            months: s(&[
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ])
            .try_into()
            .unwrap_or_default(),
        }
    }
}

impl AgendaWords {
    /// A day's words (`agenda.day`, `{date, date, ::EEEEMMMMd}` in en-US): `Thursday, December 3`.
    pub fn day(&self, d: Day) -> String {
        format!(
            "{}, {} {}",
            self.weekdays[d.weekday() as usize],
            self.months[(d.month - 1) as usize],
            d.day
        )
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgendaEvent {
    /// Not the agenda's: Tab past its ends.
    Ignored,
    /// Focus moved, or the list scrolled.
    Moved,
    /// An event's details asked for (`renderDetail`, `onOpenEventChange`): its id.
    Open(String),
    /// An event pressed with no details (`onSelectEvent`): its id.
    Select(String),
}

/// What lives between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgendaState {
    /// The first row in sight.
    pub top: u16,
    /// The event with focus, by its place in the list's order.
    pub focus: Option<usize>,
    /// Focus was reached by the keyboard: the mark shows.
    pub keyboard: bool,
    /// Where it was last drawn.
    pub area: Rect,
}

/// One row of the laid-out list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Head(usize),
    Rule(usize),
    /// An event by its index among the events, its day, and its place in the list's order.
    Event(usize, usize, usize),
    Now(usize),
    /// The empty words: for the whole list, or under a day.
    Empty,
    Blank,
}

/// An agenda. Build it each frame and draw it with its [`AgendaState`].
#[derive(Debug, Clone)]
pub struct Agenda<'a> {
    look: &'a Look,
    days: Vec<Day>,
    events: Vec<AgendaItem>,
    now: Option<(Day, u32)>,
    empty_days: EmptyDays,
    details: bool,
    focused: bool,
    words: AgendaWords,
}

impl<'a> Agenda<'a> {
    /// The agenda of `days`, in order (`days`), with `events` (`events`).
    pub fn new(
        look: &'a Look,
        days: impl IntoIterator<Item = Day>,
        events: impl IntoIterator<Item = AgendaItem>,
    ) -> Agenda<'a> {
        Agenda {
            look,
            days: days.into_iter().collect(),
            events: events.into_iter().collect(),
            now: None,
            empty_days: EmptyDays::Hide,
            details: false,
            focused: false,
            words: AgendaWords::default(),
        }
    }

    /// The current day and time, minutes after midnight (`now`): Today, Tomorrow and the line.
    pub fn now(mut self, day: Day, minutes: u32) -> Self {
        self.now = Some((day, minutes));
        self
    }

    pub fn empty_days(mut self, how: EmptyDays) -> Self {
        self.empty_days = how;
        self
    }

    /// The app draws an event's details when it is pressed (`renderDetail`): Enter opens them.
    pub fn details(mut self, on: bool) -> Self {
        self.details = on;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn words(mut self, words: AgendaWords) -> Self {
        self.words = words;
        self
    }

    /// A day's events in their order: all-day first, then by start.
    fn of_day(&self, day: Day) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.events.len()).filter(|&i| self.events[i].on(day)).collect();
        v.sort_by_key(|&i| self.events[i].order());
        v
    }

    fn lines(&self) -> Vec<Line> {
        let gap = u16::from(self.look.density() == crate::tokens::Density::Regular);
        let mut out = Vec::new();
        let mut place = 0;
        for (d, &day) in self.days.iter().enumerate() {
            let evs = self.of_day(day);
            if evs.is_empty() && self.empty_days == EmptyDays::Hide {
                continue;
            }
            if !out.is_empty() && gap > 0 {
                out.push(Line::Blank);
            }
            out.push(Line::Head(d));
            out.push(Line::Rule(d));
            if evs.is_empty() {
                out.push(Line::Empty);
                continue;
            }
            let now = self.now.filter(|(nd, _)| *nd == day).map(|(_, m)| m);
            let mut drawn_now = now.is_none();
            for i in evs {
                if !drawn_now
                    && let AgendaTime::Timed { start, .. } = self.events[i].time
                    && start > now.unwrap_or(0)
                {
                    out.push(Line::Now(d));
                    drawn_now = true;
                }
                out.push(Line::Event(i, d, place));
                place += 1;
            }
            if !drawn_now {
                out.push(Line::Now(d));
            }
        }
        if out.is_empty() {
            out.push(Line::Empty);
        }
        out
    }

    /// The rows it takes.
    pub fn height(&self) -> u16 {
        self.lines().len() as u16
    }

    /// How many events are listed: the stops.
    pub fn stop_count(&self) -> usize {
        self.lines().iter().filter(|l| matches!(l, Line::Event(..))).count()
    }

    fn stop(&self, place: usize) -> Option<(usize, usize)> {
        self.lines().iter().enumerate().find_map(|(row, l)| match l {
            Line::Event(i, _, p) if *p == place => Some((row, *i)),
            _ => None,
        })
    }

    /// The focused event's id.
    pub fn focused_event(&self, state: &AgendaState) -> Option<&str> {
        let (_, i) = self.stop(state.focus?)?;
        Some(&self.events[i].id)
    }

    /// Where the event with focus was drawn, for the app's popover of its details.
    pub fn event_area(&self, state: &AgendaState) -> Option<Rect> {
        let (row, _) = self.stop(state.focus?)?;
        let y = state.area.y as i32 + row as i32 - state.top as i32;
        (y >= state.area.y as i32 && y < state.area.bottom() as i32)
            .then(|| Rect::new(state.area.x, y as u16, state.area.width, 1))
    }

    /// What the status line says while an event has focus: its title, times and detail.
    pub fn tip(&self, state: &AgendaState) -> Option<String> {
        let (_, i) = self.stop(state.focus?)?;
        let e = &self.events[i];
        let mut s = format!("{}, {}", e.title, self.times(e));
        if let Some(d) = &e.detail {
            s += &format!(", {d}");
        }
        Some(s)
    }

    fn dash(&self) -> &'static str {
        match self.look.charset() {
            crate::glyphs::Charset::Ascii => "-",
            crate::glyphs::Charset::Unicode => "\u{2013}",
        }
    }

    fn times(&self, e: &AgendaItem) -> String {
        match e.time {
            AgendaTime::AllDay { .. } => self.words.all_day.clone(),
            AgendaTime::Timed { start, end, .. } => format!("{}{}{}", clock(start), self.dash(), clock(end)),
        }
    }

    /// Keep the focused event in sight.
    fn reveal(&self, state: &mut AgendaState) {
        let Some((row, _)) = state.focus.and_then(|f| self.stop(f)) else {
            return;
        };
        let row = row as u16;
        let h = state.area.height.max(1);
        // The sticking head and rule cover the top two rows.
        let covered = 2.min(h.saturating_sub(1));
        if row < state.top + covered {
            state.top = row.saturating_sub(covered);
        } else if row >= state.top + h {
            state.top = row + 1 - h;
        }
    }

    fn act(&self, state: &AgendaState) -> AgendaEvent {
        match self.focused_event(state) {
            Some(id) if self.details => AgendaEvent::Open(id.to_string()),
            Some(id) => AgendaEvent::Select(id.to_string()),
            None => AgendaEvent::Ignored,
        }
    }

    /// Answer a key while focus is in the agenda.
    pub fn handle(&self, state: &mut AgendaState, key: KeyPress) -> AgendaEvent {
        if key.ctrl || key.alt {
            return AgendaEvent::Ignored;
        }
        let n = self.stop_count();
        let at = state.focus.filter(|&f| f < n);
        let h = state.area.height.max(1);
        let end = self.height().saturating_sub(h);
        let go = |state: &mut AgendaState, to: usize| {
            state.focus = Some(to);
            state.keyboard = true;
            self.reveal(state);
            AgendaEvent::Moved
        };
        let scroll = |state: &mut AgendaState, top: u16| {
            state.top = top.min(end);
            AgendaEvent::Moved
        };
        match key.key {
            Key::Tab if n > 0 => match at {
                None => go(state, 0),
                Some(a) if a + 1 < n => go(state, a + 1),
                _ => AgendaEvent::Ignored,
            },
            Key::BackTab if n > 0 => match at {
                None => go(state, n - 1),
                Some(a) if a > 0 => go(state, a - 1),
                _ => AgendaEvent::Ignored,
            },
            Key::Enter | Key::Char(' ') if at.is_some() => self.act(state),
            Key::Down => scroll(state, state.top + 1),
            Key::Up => scroll(state, state.top.saturating_sub(1)),
            Key::PageDown | Key::Char(' ') => scroll(state, state.top + h.saturating_sub(1).max(1)),
            Key::PageUp => scroll(state, state.top.saturating_sub(h.saturating_sub(1).max(1))),
            Key::Home => scroll(state, 0),
            Key::End => scroll(state, end),
            _ => AgendaEvent::Ignored,
        }
    }

    /// A pointer event where it was last drawn: a press on an event focuses and presses it, the
    /// wheel scrolls.
    pub fn pointer(&self, state: &mut AgendaState, p: Pointer) -> AgendaEvent {
        let area = state.area;
        if !area.contains(p.at) {
            return AgendaEvent::Ignored;
        }
        let h = area.height.max(1);
        let end = self.height().saturating_sub(h);
        match p.kind {
            PointerKind::ScrollDown => {
                state.top = (state.top + 3).min(end);
                AgendaEvent::Moved
            }
            PointerKind::ScrollUp => {
                state.top = state.top.saturating_sub(3);
                AgendaEvent::Moved
            }
            PointerKind::Press => {
                let row = (p.at.y - area.y + state.top) as usize;
                // A press on the sticking head is the head's.
                if p.at.y < area.y + 2 && state.top > 0 {
                    return AgendaEvent::Ignored;
                }
                match self.lines().get(row) {
                    Some(Line::Event(_, _, place)) => {
                        state.focus = Some(*place);
                        state.keyboard = false;
                        self.act(state)
                    }
                    _ => AgendaEvent::Ignored,
                }
            }
            _ => AgendaEvent::Ignored,
        }
    }
}

/// Minutes after midnight as `09:05`, past a day kept within it.
fn clock(m: u32) -> String {
    let m = m % (24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

impl StatefulWidget for &Agenda<'_> {
    type State = AgendaState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut AgendaState) {
        let area = area.intersection(buf.area);
        state.area = area;
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let lines = self.lines();
        state.top = state.top.min((lines.len() as u16).saturating_sub(area.height));
        let today = self.now.map(|(d, _)| d);
        let ground = look
            .paint("agenda.base.rest.head", "ground")
            .unwrap_or_else(|| look.color("background"));
        let fg = look.color("foreground");
        let quiet = look.color("muted-foreground");
        let empty_ink = look.paint("agenda.base.rest.empty", "ink").unwrap_or(quiet);
        let times_w = self
            .events
            .iter()
            .map(|e| text::width(&self.times(e)))
            .chain(self.now.map(|(_, m)| text::width(&clock(m))))
            .max()
            .unwrap_or(5) as u16;
        let focus = state.focus.filter(|_| self.focused && state.keyboard);
        let put = |buf: &mut Buffer, x: u16, y: u16, s: &str, max: u16, st: Style| -> u16 {
            if x >= area.right() || max == 0 {
                return 0;
            }
            let max = max.min(area.right() - x);
            let (end, _) = buf.set_stringn(x, y, s, max as usize, st);
            end - x
        };
        let draw = |buf: &mut Buffer, line: Line, y: u16| {
            for x in area.left()..area.right() {
                buf[(x, y)].set_symbol(" ").set_style(Style::new().bg(t(ground)));
            }
            let base = Style::new().bg(t(ground));
            match line {
                Line::Head(d) => {
                    let day = self.days[d];
                    let is_today = today == Some(day);
                    let key = if is_today {
                        "agenda.base.today.head"
                    } else {
                        "agenda.base.rest.head"
                    };
                    let ink = look.paint(key, "ink").unwrap_or(fg);
                    let words = self.words.day(day);
                    let w = put(
                        buf,
                        area.x,
                        y,
                        &words,
                        area.width,
                        TextRole::Action.style(look).patch(base).fg(t(ink)),
                    );
                    let said = if is_today {
                        Some(&self.words.today)
                    } else if today.is_some_and(|td| td.plus(1) == day) {
                        Some(&self.words.tomorrow)
                    } else {
                        None
                    };
                    if let Some(s) = said {
                        put(
                            buf,
                            area.x + w + 1,
                            y,
                            s,
                            area.width.saturating_sub(w + 1),
                            TextRole::Body.style(look).patch(base).fg(t(quiet)),
                        );
                    }
                }
                Line::Rule(_) => {
                    let rule = look
                        .paint("agenda.base.rest.head", "rule")
                        .unwrap_or_else(|| look.color("border"));
                    for x in area.left()..area.right() {
                        buf[(x, y)].set_symbol(glyphs.rule).set_fg(t(rule));
                    }
                }
                Line::Event(i, _, place) => {
                    let e = &self.events[i];
                    if focus == Some(place) {
                        let ring = look.color("ring");
                        buf[(area.x, y)].set_symbol(glyphs.focus_mark).set_fg(t(ring));
                    }
                    let mut x = area.x + 1;
                    let times = self.times(e);
                    put(
                        buf,
                        x,
                        y,
                        &times,
                        times_w,
                        TextRole::Body.style(look).patch(base).fg(t(quiet)),
                    );
                    x += times_w + 1;
                    let color = e
                        .color
                        .as_deref()
                        .filter(|c| look.has_color(c))
                        .map_or_else(|| look.color("primary"), |c| look.color(c));
                    put(buf, x, y, glyphs.rule_start, 1, base.fg(t(color)));
                    x += 2;
                    let room = area.right().saturating_sub(x);
                    let title = text::truncate(&e.title, room as usize, glyphs.ellipsis);
                    let tw = put(
                        buf,
                        x,
                        y,
                        &title,
                        room,
                        TextRole::Body.style(look).patch(base).fg(t(fg)),
                    );
                    if let Some(d) = &e.detail {
                        let dx = x + tw + 2;
                        let room = area.right().saturating_sub(dx);
                        if room > 2 {
                            let d = text::truncate(d, room as usize, glyphs.ellipsis);
                            put(
                                buf,
                                dx,
                                y,
                                &d,
                                room,
                                TextRole::Body.style(look).patch(base).fg(t(quiet)),
                            );
                        }
                    }
                }
                Line::Now(_) => {
                    let (_, m) = self.now.unwrap_or((Day::today(), 0));
                    let ink = look.color("critical-ink");
                    let line = look.color("critical");
                    put(
                        buf,
                        area.x + 1,
                        y,
                        &clock(m),
                        times_w,
                        TextRole::Body.style(look).patch(base).fg(t(ink)),
                    );
                    for x in (area.x + 1 + times_w + 1)..area.right() {
                        buf[(x, y)].set_symbol(glyphs.rule).set_fg(t(line));
                    }
                }
                Line::Empty => {
                    let w = text::width(&self.words.empty) as u16;
                    let x = area.x + area.width.saturating_sub(w) / 2;
                    put(
                        buf,
                        x,
                        y,
                        &self.words.empty,
                        area.width,
                        TextRole::Body.style(look).patch(base).fg(t(empty_ink)),
                    );
                }
                Line::Blank => {}
            }
        };
        for (k, &line) in lines
            .iter()
            .enumerate()
            .skip(state.top as usize)
            .take(area.height as usize)
        {
            draw(buf, line, area.y + (k as u16 - state.top));
        }
        // The head of the day scrolled into stays at the top, its rule under it.
        if state.top > 0 && area.height > 2 {
            let at = state.top as usize;
            // Not where a day's own head is in sight at the top, nor over the next one's.
            let first_is_head = matches!(lines.get(at), Some(Line::Head(_)) | Some(Line::Blank))
                || matches!(lines.get(at + 1), Some(Line::Head(_)));
            let day = lines[..=at.min(lines.len() - 1)].iter().rev().find_map(|l| match l {
                Line::Head(d) => Some(*d),
                _ => None,
            });
            if let (false, Some(d)) = (first_is_head, day) {
                draw(buf, Line::Head(d), area.y);
                draw(buf, Line::Rule(d), area.y + 1);
            }
        }
    }
}
