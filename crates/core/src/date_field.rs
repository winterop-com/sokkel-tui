//! DateField, from sokkel-design `parts/date-field`.
//!
//! A date typed in one format, with a calendar to pick from. The value is a day with no time and
//! no zone, `YYYY-MM-DD`, whatever format the field is written in. What is typed is read by that
//! format alone (a pasted ISO date always reads) and written in it again once the field is left
//! ([`DateField::leave`]) or Enter is pressed; text that is not a date keeps the value as it was
//! and is said by the issue mark. A date outside `min` and `max` is kept and said at once, and the
//! calendar shuts the days beyond them.
//!
//! In cells the label and the control are one row each; the control is the time field's: the
//! input, then Clear (`x`) and the pick, a column each with a column before it. The spec has no
//! `cells` note; sokkel-tui's reading (proposal c12): glyphs.json has no calendar icon, so the pick
//! is `chevron-down`, the glyph of a control that opens a popup. The calendar is a box under the
//! control lined up with its start: the month's name between the chevrons that page it, the
//! weekdays' short names in `muted-foreground`, then a row a week, each day two columns right
//! aligned with a column between them (28 px rounds to three columns, a day and its gap), which
//! holds the focused day's ring. The chosen day on its fill, today on its ground, a shut day in
//! `faint` (its paint is an opacity, which has no faded form). The month and weekday names are
//! sokkel-tui's words: the spec has none yet.
//!
//! The spec opens the calendar with Alt+Down; a terminal part answers no Alt chord, so Down in the
//! input opens it.

use crate::field_frame::{self, ButtonLook, Frame, LineEdit, LineInput};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use crate::text_field::{FieldWords, Issue, RequiredMark};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// A day: year, month (1 to 12), day of the month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Day {
    /// A day that exists, or none.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Day> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in(year, month)).then_some(Day { year, month, day })
    }

    /// A `YYYY-MM-DD` day.
    pub fn parse(iso: &str) -> Option<Day> {
        let p: Vec<&str> = iso.trim().split('-').collect();
        if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
            return None;
        }
        Day::new(p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?)
    }

    /// As the value is kept: `2026-11-30`.
    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Days since 1970-01-01.
    pub fn number(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.month);
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The day `n` days after 1970-01-01.
    pub fn from_number(n: i64) -> Day {
        let z = n + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
        Day {
            year: y,
            month: m,
            day: d,
        }
    }

    pub fn plus(self, days: i64) -> Day {
        Day::from_number(self.number() + days)
    }

    /// 0 Monday to 6 Sunday.
    pub fn weekday(self) -> u32 {
        (self.number() + 3).rem_euclid(7) as u32
    }

    /// The same day `months` months on, the month's last where it is shorter.
    pub fn plus_months(self, months: i32) -> Day {
        let k = self.year * 12 + self.month as i32 - 1 + months;
        let (y, m) = (k.div_euclid(12), k.rem_euclid(12) as u32 + 1);
        Day {
            year: y,
            month: m,
            day: self.day.min(days_in(y, m)),
        }
    }

    /// Today by the system clock, in UTC.
    pub fn today() -> Day {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Day::from_number((secs / 86_400) as i64)
    }
}

/// The days in a month.
pub fn days_in(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        _ => 28,
    }
}

/// The words a date field says, with the spec's English defaults; the month and weekday names are
/// sokkel-tui's (the spec has none yet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateWords {
    pub unreadable: String,
    /// `{sample}` written in.
    pub example: String,
    /// `{min}` written in.
    pub under: String,
    /// `{max}` written in.
    pub over: String,
    /// `{bound}` written in.
    pub r#use: String,
    pub pick: String,
    pub clear: String,
    pub months: [String; 12],
    /// Monday first.
    pub weekdays: [String; 7],
}

impl Default for DateWords {
    fn default() -> DateWords {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        DateWords {
            unreadable: "Enter a date".into(),
            example: "As in {sample}.".into(),
            under: "Enter {min} or later".into(),
            over: "Enter {max} or earlier".into(),
            r#use: "Use {bound}".into(),
            pick: "Choose a date".into(),
            clear: "Clear".into(),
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
            weekdays: s(&["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"])
                .try_into()
                .unwrap_or_default(),
        }
    }
}

/// Which of the field's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DateFocus {
    #[default]
    None,
    Input,
    Clear,
    Pick,
    Mark,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DateEvent {
    Ignored,
    Moved,
    Hovered,
    Edited,
    /// The value to keep (`onValueChange`): `YYYY-MM-DD`, or none once emptied.
    ValueChange(Option<String>),
    Opened,
    Closed,
    /// The calendar's focused day moved.
    Marked,
    Unreadable,
    IssuesOpened,
    IssuesClosed,
}

/// The focus, what is typed, the calendar: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct DateState {
    typed: Option<LineInput>,
    pub focus: DateFocus,
    pub hover: Option<DateFocus>,
    pub open: bool,
    pub issue_open: bool,
    /// The calendar's focused day.
    day: Option<Day>,
    hover_day: Option<Day>,
    unreadable: bool,
    cursor_at: Option<Position>,
    control_at: Option<Rect>,
    areas: Vec<(DateFocus, Rect)>,
}

impl DateState {
    pub fn new() -> DateState {
        DateState::default()
    }

    pub fn focused(mut self, focus: DateFocus) -> DateState {
        self.focus = focus;
        self
    }

    pub fn set_typed(&mut self, text: impl Into<String>) {
        self.typed = Some(LineInput::new(text));
    }

    pub fn typed(&self) -> Option<&str> {
        self.typed.as_ref().map(LineInput::value)
    }

    pub fn is_unreadable(&self) -> bool {
        self.unreadable
    }

    /// The calendar's focused day, while it is open.
    pub fn focused_day(&self) -> Option<Day> {
        self.day.filter(|_| self.open)
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    pub fn control_area(&self) -> Option<Rect> {
        self.control_at
    }

    pub fn areas(&self) -> &[(DateFocus, Rect)] {
        &self.areas
    }

    /// Where the calendar opens under, for a field drawn by another part (a table's cell editor).
    pub(crate) fn set_anchor(&mut self, at: Rect) {
        self.control_at = Some(at);
    }

    /// Draw what is typed (else `shown`) at `x`, `y` in `room` columns, as the field draws its
    /// input, for a field drawn by another part; where the cursor stands.
    pub(crate) fn draw_input(
        &mut self,
        buf: &mut Buffer,
        (x, y): (u16, u16),
        room: usize,
        style: Style,
        shown: String,
    ) -> Position {
        let mut input = self.typed.clone().unwrap_or_else(|| LineInput::new(shown));
        let at = input.draw(buf, x, y, room, style, None);
        if self.typed.is_some() {
            self.typed = Some(input);
        }
        at
    }
}

/// A date field. Build it each frame with the app's value; draw it with its [`DateState`], and its
/// calendar last ([`DateField::calendar`]).
#[derive(Debug, Clone)]
pub struct DateField<'a> {
    frame: Frame<'a>,
    value: Option<Day>,
    format: String,
    min: Option<Day>,
    max: Option<Day>,
    today: Option<Day>,
    week_starts_on: u32,
    placeholder: Option<String>,
    read_only: bool,
    words: DateWords,
}

impl<'a> DateField<'a> {
    /// `value` as `YYYY-MM-DD`; one that does not read is none.
    pub fn new(look: &'a Look, label: impl Into<String>, value: Option<&str>) -> DateField<'a> {
        DateField {
            frame: Frame::new(look, label),
            value: value.and_then(Day::parse),
            format: "YYYY-MM-DD".into(),
            min: None,
            max: None,
            today: None,
            week_starts_on: 1,
            placeholder: None,
            read_only: false,
            words: DateWords::default(),
        }
    }

    /// How the date is written and read: `YYYY-MM-DD`, `DD.MM.YYYY`, `MM/DD/YYYY`.
    pub fn format(mut self, format: impl Into<String>) -> Self {
        self.format = format.into();
        self
    }

    pub fn min(mut self, min: &str) -> Self {
        self.min = Day::parse(min);
        self
    }

    pub fn max(mut self, max: &str) -> Self {
        self.max = Day::parse(max);
        self
    }

    /// The day the calendar marks as today, as `YYYY-MM-DD`; the clock's day when not given.
    pub fn today(mut self, today: &str) -> Self {
        self.today = Day::parse(today);
        self
    }

    /// The weekday the calendar's weeks start on: 1 Monday (the default), 0 Sunday.
    pub fn week_starts_on(mut self, weekday: u32) -> Self {
        self.week_starts_on = weekday.min(1);
        self
    }

    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = Some(words.into());
        self
    }

    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.frame.hint = Some(words.into());
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.frame.description = Some(words.into());
        self
    }

    pub fn help(mut self, words: impl Into<String>) -> Self {
        self.frame.help = Some(words.into());
        self
    }

    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.frame.required = Some(mark);
        self
    }

    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        if let Some(e) = error {
            self.frame.issues.push(Issue::critical(e));
        }
        self
    }

    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.frame.issues.extend(issues);
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.frame.disabled = disabled;
        self
    }

    pub fn words(mut self, words: DateWords) -> Self {
        self.words = words;
        self
    }

    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.frame.words = words;
        self
    }

    pub fn value(&self) -> Option<String> {
        self.value.map(Day::iso)
    }

    fn today_day(&self) -> Day {
        self.today.unwrap_or_else(Day::today)
    }

    fn changeable(&self) -> bool {
        !self.read_only && !self.frame.disabled
    }

    fn has_clear(&self, state: &DateState) -> bool {
        let holds = state
            .typed
            .as_ref()
            .map_or(self.value.is_some(), |t| !t.value().is_empty());
        self.changeable() && self.frame.required.is_none() && holds
    }

    /// Whether a day lies outside the bounds.
    pub fn is_shut(&self, d: Day) -> bool {
        self.min.is_some_and(|m| d < m) || self.max.is_some_and(|m| d > m)
    }

    fn clamp(&self, d: Day) -> Day {
        let d = self.min.map_or(d, |m| d.max(m));
        self.max.map_or(d, |m| d.min(m))
    }

    /// A day written in the field's format.
    pub fn write(&self, d: Day) -> String {
        self.format
            .replace("YYYY", &format!("{:04}", d.year))
            .replace("MM", &format!("{:02}", d.month))
            .replace("DD", &format!("{:02}", d.day))
    }

    /// Typed text read by the field's format, or as an ISO date.
    pub fn read(&self, typed: &str) -> Option<Day> {
        let typed = typed.trim();
        if let Some(d) = Day::parse(typed) {
            return Some(d);
        }
        let order: Vec<char> = {
            let f = self.format.as_str();
            let mut v: Vec<(usize, char)> = ["YYYY", "MM", "DD"]
                .iter()
                .filter_map(|t| f.find(t).map(|i| (i, t.chars().next().unwrap_or('Y'))))
                .collect();
            v.sort();
            v.into_iter().map(|(_, c)| c).collect()
        };
        let seps: Vec<char> = self.format.chars().filter(|c| !matches!(c, 'Y' | 'M' | 'D')).collect();
        let parts: Vec<&str> = typed.split(|c: char| seps.contains(&c)).collect();
        if parts.len() != 3
            || order.len() != 3
            || parts
                .iter()
                .any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()))
        {
            return None;
        }
        let (mut y, mut m, mut d) = (None, None, None);
        for (p, c) in parts.iter().zip(&order) {
            match c {
                'Y' if p.len() == 4 => y = p.parse::<i32>().ok(),
                'M' if p.len() <= 2 => m = p.parse::<u32>().ok(),
                'D' if p.len() <= 2 => d = p.parse::<u32>().ok(),
                _ => return None,
            }
        }
        Day::new(y?, m?, d?)
    }

    /// The field's own issues, after the app's: a date it cannot read, a date out of bounds.
    pub fn all_issues(&self, state: &DateState) -> Vec<Issue> {
        let mut out = self.frame.issues.clone();
        if state.unreadable {
            let sample = self.write(self.value.unwrap_or_else(|| self.clamp(self.today_day())));
            out.push(
                Issue::critical(self.words.unreadable.clone()).detail(self.words.example.replace("{sample}", &sample)),
            );
        } else if let Some(v) = self.value {
            if let Some(m) = self.min.filter(|&m| v < m) {
                let b = self.write(m);
                out.push(
                    Issue::critical(self.words.under.replace("{min}", &b))
                        .action(self.words.r#use.replace("{bound}", &b)),
                );
            } else if let Some(m) = self.max.filter(|&m| v > m) {
                let b = self.write(m);
                out.push(
                    Issue::critical(self.words.over.replace("{max}", &b))
                        .action(self.words.r#use.replace("{bound}", &b)),
                );
            }
        }
        out
    }

    pub fn stops(&self, state: &DateState) -> Vec<DateFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        let mut out = vec![DateFocus::Input];
        if self.has_clear(state) {
            out.push(DateFocus::Clear);
        }
        if self.changeable() {
            out.push(DateFocus::Pick);
        }
        if !self.all_issues(state).is_empty() {
            out.push(DateFocus::Mark);
        }
        out
    }

    pub fn height(&self, width: u16) -> u16 {
        self.frame.head_rows(width) + 1 + self.frame.foot_rows(width)
    }

    /// The calendar's focused day said in words: `Monday, November 30, 2026` is the web's; here
    /// the month's name, the day and the year.
    fn say(&self, d: Day) -> String {
        format!("{} {}, {}", self.words.months[(d.month - 1) as usize], d.day, d.year)
    }

    pub fn tip(&self, state: &DateState) -> Option<String> {
        if let Some(d) = state.focused_day() {
            return Some(format!("{}, {}", self.words.pick, self.say(d)));
        }
        match state.focus {
            DateFocus::None => None,
            DateFocus::Clear => Some(self.words.clear.clone()),
            DateFocus::Pick => Some(self.words.pick.clone()),
            _ => self.frame.said(&self.all_issues(state)),
        }
    }

    /// What an empty input says: the placeholder, else the format in lower case.
    pub(crate) fn placeholder_words(&self) -> String {
        self.placeholder.clone().unwrap_or_else(|| self.format.to_lowercase())
    }

    pub fn shown(&self, state: &DateState) -> String {
        match &state.typed {
            Some(t) => t.value().to_string(),
            None => self.value.map_or(String::new(), |v| self.write(v)),
        }
    }

    /// Read what is typed, as on leaving the field or Enter.
    pub fn leave(&self, state: &mut DateState) -> DateEvent {
        let Some(typed) = state.typed.as_ref().map(|t| t.value().to_string()) else {
            return DateEvent::Ignored;
        };
        if typed.trim().is_empty() {
            state.typed = None;
            state.unreadable = false;
            return if self.value.is_some() {
                DateEvent::ValueChange(None)
            } else {
                DateEvent::Ignored
            };
        }
        match self.read(&typed) {
            Some(d) => {
                state.typed = None;
                state.unreadable = false;
                DateEvent::ValueChange(Some(d.iso()))
            }
            None => {
                state.unreadable = true;
                DateEvent::Unreadable
            }
        }
    }

    fn open(&self, state: &mut DateState) -> DateEvent {
        state.open = true;
        state.day = Some(self.clamp(self.value.unwrap_or_else(|| self.today_day())));
        DateEvent::Opened
    }

    pub fn handle(&self, state: &mut DateState, key: KeyPress) -> DateEvent {
        if self.frame.disabled || key.alt {
            return DateEvent::Ignored;
        }
        if state.open {
            return self.handle_calendar(state, key);
        }
        if state.issue_open && key.is(Key::Escape) {
            state.issue_open = false;
            return DateEvent::IssuesClosed;
        }
        let stops = self.stops(state);
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab if !key.ctrl => {
                return match at {
                    Some(k) if k + 1 < stops.len() => {
                        state.focus = stops[k + 1];
                        DateEvent::Moved
                    }
                    _ => DateEvent::Ignored,
                };
            }
            Key::BackTab => {
                return match at {
                    Some(k) if k > 0 => {
                        state.focus = stops[k - 1];
                        DateEvent::Moved
                    }
                    _ => DateEvent::Ignored,
                };
            }
            _ if key.ctrl => return DateEvent::Ignored,
            _ => {}
        }
        match state.focus {
            DateFocus::Input => match key.key {
                Key::Enter => self.leave(state),
                Key::Down if self.changeable() => self.open(state),
                _ => {
                    let shown = self.shown(state);
                    let input = state.typed.get_or_insert_with(|| LineInput::new(shown));
                    match input.key(key, self.changeable()) {
                        LineEdit::Edited => {
                            state.unreadable = false;
                            DateEvent::Edited
                        }
                        LineEdit::Moved => DateEvent::Moved,
                        LineEdit::Ignored => DateEvent::Ignored,
                    }
                }
            },
            focus if key.is_press() => self.press(state, focus),
            _ => DateEvent::Ignored,
        }
    }

    fn press(&self, state: &mut DateState, on: DateFocus) -> DateEvent {
        match on {
            DateFocus::Clear if self.has_clear(state) => {
                state.typed = None;
                state.unreadable = false;
                state.focus = DateFocus::Input;
                DateEvent::ValueChange(None)
            }
            DateFocus::Pick if self.changeable() => self.open(state),
            DateFocus::Mark => {
                state.issue_open = !state.issue_open;
                if state.issue_open {
                    DateEvent::IssuesOpened
                } else {
                    DateEvent::IssuesClosed
                }
            }
            _ => DateEvent::Ignored,
        }
    }

    /// A day pressed in the open calendar, or a month paged, for a field drawn by another part.
    pub(crate) fn press_calendar(&self, state: &mut DateState, hit: CalendarHit) -> DateEvent {
        match hit {
            CalendarHit::Day(d) => self.pick(state, d),
            CalendarHit::Month(n) => {
                state.day = state.day.map(|d| self.clamp(d.plus_months(n)));
                DateEvent::Marked
            }
        }
    }

    fn pick(&self, state: &mut DateState, d: Day) -> DateEvent {
        if self.is_shut(d) {
            return DateEvent::Ignored;
        }
        state.open = false;
        state.typed = None;
        state.unreadable = false;
        state.focus = DateFocus::Pick;
        DateEvent::ValueChange(Some(d.iso()))
    }

    fn handle_calendar(&self, state: &mut DateState, key: KeyPress) -> DateEvent {
        let Some(d) = state.day else {
            return DateEvent::Ignored;
        };
        if key.ctrl {
            return DateEvent::Ignored;
        }
        let start = (self.week_starts_on + 6) % 7;
        let col = (d.weekday() + 7 - start) % 7;
        let to = match key.key {
            Key::Left => d.plus(-1),
            Key::Right => d.plus(1),
            Key::Up => d.plus(-7),
            Key::Down => d.plus(7),
            Key::PageUp => d.plus_months(-1),
            Key::PageDown => d.plus_months(1),
            Key::Home => d.plus(-i64::from(col)),
            Key::End => d.plus(6 - i64::from(col)),
            Key::Escape => {
                state.open = false;
                state.focus = DateFocus::Pick;
                return DateEvent::Closed;
            }
            _ if key.is_press() => return self.pick(state, d),
            _ => return DateEvent::Ignored,
        };
        // Past the shut days: the focus stops at a bound.
        state.day = Some(self.clamp(to));
        DateEvent::Marked
    }

    pub fn paste(&self, state: &mut DateState, text: &str) -> DateEvent {
        if !self.changeable() || state.focus != DateFocus::Input {
            return DateEvent::Ignored;
        }
        let shown = self.shown(state);
        let input = state.typed.get_or_insert_with(|| LineInput::new(shown));
        if input.paste(text) {
            state.unreadable = false;
            DateEvent::Edited
        } else {
            DateEvent::Ignored
        }
    }

    /// A pointer event, the field drawn last frame in a window of `window`: a press on a day picks
    /// it, on a chevron pages the month, on a frame button presses it.
    pub fn pointer(&self, state: &mut DateState, window: Rect, p: Pointer) -> DateEvent {
        if self.frame.disabled {
            return DateEvent::Ignored;
        }
        if let Some(cal) = self.calendar(state) {
            let area = cal.area(window);
            if area.contains(p.at) {
                if let Some(hit) = cal.hit(window, p.at) {
                    return match (hit, p.kind) {
                        (CalendarHit::Day(d), PointerKind::Move) if state.hover_day != Some(d) => {
                            state.hover_day = Some(d);
                            DateEvent::Hovered
                        }
                        (CalendarHit::Day(d), PointerKind::Press) => self.pick(state, d),
                        (CalendarHit::Month(n), PointerKind::Press) => {
                            state.day = state.day.map(|d| self.clamp(d.plus_months(n)));
                            DateEvent::Marked
                        }
                        _ => DateEvent::Ignored,
                    };
                }
                return DateEvent::Ignored;
            }
            if p.kind == PointerKind::Press {
                state.open = false;
                return DateEvent::Closed;
            }
        }
        let under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                DateEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(DateFocus::Input) | None if state.control_at.is_some_and(|r| r.contains(p.at)) => {
                    state.focus = DateFocus::Input;
                    DateEvent::Moved
                }
                Some(s) => {
                    state.focus = s;
                    self.press(state, s)
                }
                None => DateEvent::Ignored,
            },
            _ => DateEvent::Ignored,
        }
    }

    /// The calendar, while it is open: draw it after everything else.
    pub fn calendar<'f>(&'f self, state: &DateState) -> Option<Calendar<'f, 'a>> {
        let anchor = state.control_at?;
        let focus = state.day.filter(|_| state.open)?;
        Some(Calendar {
            field: self,
            focus,
            hover: state.hover_day,
            anchor,
        })
    }
}

impl StatefulWidget for &DateField<'_> {
    type State = DateState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut DateState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        state.cursor_at = None;
        state.control_at = None;
        if area.width < 8 || area.height == 0 {
            return;
        }
        let frame = &self.frame;
        let look = frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let y = frame.draw_head(buf, area);
        if y >= area.bottom() {
            return;
        }
        let issues = self.all_issues(state);
        let worst = Frame::worst_of(&issues);
        let focus = state.focus == DateFocus::Input && !frame.disabled;
        let st = field_frame::control_state(frame.disabled, worst, focus);
        let c = field_frame::control_colors(look, "date-field", "control", st);
        let row = Rect::new(area.x, y, area.width, 1);
        state.control_at = Some(row);
        let base = field_frame::draw_control(look, buf, row, c);
        let body = TextRole::Body.style(look).patch(base);

        let mut end = row.right() - 1;
        if let Some(w) = worst {
            let r = field_frame::draw_mark(look, buf, row, w, c.ground, state.focus == DateFocus::Mark);
            state.areas.push((DateFocus::Mark, r));
            end = r.x;
        }
        let button = |s: &DateState, f: DateFocus, open: bool| {
            if s.focus == f && !open {
                ButtonLook::Focus
            } else if open {
                ButtonLook::Open
            } else if s.hover == Some(f) {
                ButtonLook::Hover
            } else {
                ButtonLook::Rest
            }
        };
        if self.changeable() {
            let x = end - 1;
            field_frame::draw_frame_button(
                look,
                buf,
                x,
                y,
                glyphs.chevron_down,
                |s| format!("date-field.base.{s}.pick"),
                c.ground,
                button(state, DateFocus::Pick, state.open),
            );
            state.areas.push((DateFocus::Pick, Rect::new(x, y, 1, 1)));
            end = x - 1;
        }
        if self.has_clear(state) {
            let x = end - 1;
            field_frame::draw_frame_button(
                look,
                buf,
                x,
                y,
                glyphs.close,
                |s| format!("date-field.base.{s}.clear"),
                c.ground,
                button(state, DateFocus::Clear, false),
            );
            state.areas.push((DateFocus::Clear, Rect::new(x, y, 1, 1)));
            end = x - 1;
        }
        let start = row.x + 1;
        let room = end.saturating_sub(start) as usize;
        state
            .areas
            .push((DateFocus::Input, Rect::new(start, y, room as u16, 1)));
        let shown = self.shown(state);
        if shown.is_empty() {
            let p = self.placeholder.clone().unwrap_or_else(|| self.format.to_lowercase());
            buf.set_stringn(
                start,
                y,
                text::truncate(&p, room, glyphs.ellipsis),
                room,
                body.fg(t(c.quiet)),
            );
        }
        let mut input = state.typed.clone().unwrap_or_else(|| LineInput::new(shown));
        let at = input.draw(buf, start, y, room, body.fg(t(c.ink)), None);
        if state.typed.is_some() {
            state.typed = Some(input);
        }
        if focus {
            state.cursor_at = Some(at);
        }
        frame.draw_foot(buf, area, y + 1);
    }
}

/// What a pointer hits in the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarHit {
    Day(Day),
    /// A chevron: a month back (-1) or on (1).
    Month(i32),
}

/// The open calendar: a box under the control. Drawn last, over what lies below.
#[derive(Debug, Clone)]
pub struct Calendar<'f, 'a> {
    field: &'f DateField<'a>,
    focus: Day,
    hover: Option<Day>,
    anchor: Rect,
}

/// Columns inside the calendar's edge: seven days of two and the six gaps between, a pad each side.
const CAL_INNER: u16 = 7 * 2 + 6 + 2;

impl Calendar<'_, '_> {
    /// The month's weeks: each a row of seven days, none outside the month.
    pub fn weeks(&self) -> Vec<[Option<Day>; 7]> {
        let first = Day { day: 1, ..self.focus };
        let start = (self.field.week_starts_on + 6) % 7;
        let lead = (first.weekday() + 7 - start) % 7;
        let n = days_in(first.year, first.month);
        let mut weeks = Vec::new();
        let mut week = [None; 7];
        let mut col = lead as usize;
        for d in 1..=n {
            week[col] = Some(Day { day: d, ..first });
            col += 1;
            if col == 7 {
                weeks.push(week);
                week = [None; 7];
                col = 0;
            }
        }
        if col > 0 {
            weeks.push(week);
        }
        weeks
    }

    pub fn area(&self, window: Rect) -> Rect {
        let rows = self.weeks().len() as u16 + 2;
        field_frame::place_under(self.anchor, window, CAL_INNER + 2, rows + 2)
    }

    /// What lies at `at`: a day, or a chevron.
    pub fn hit(&self, window: Rect, at: Position) -> Option<CalendarHit> {
        let a = self.area(window);
        let inner = Rect::new(a.x + 1, a.y + 1, a.width.saturating_sub(2), a.height.saturating_sub(2));
        if !inner.contains(at) {
            return None;
        }
        let ry = at.y - inner.y;
        if ry == 0 {
            if at.x <= inner.x + 1 {
                return Some(CalendarHit::Month(-1));
            }
            if at.x + 2 >= inner.right() {
                return Some(CalendarHit::Month(1));
            }
            return None;
        }
        let week = self.weeks().get(ry.checked_sub(2)? as usize).copied()?;
        let col = (at.x.checked_sub(inner.x + 1)? / 3) as usize;
        week.get(col).copied().flatten().map(CalendarHit::Day)
    }
}

impl Widget for Calendar<'_, '_> {
    fn render(self, window: Rect, buf: &mut Buffer) {
        let window = window.intersection(buf.area);
        let area = self.area(window).intersection(window);
        if area.width < CAL_INNER || area.height < 5 {
            return;
        }
        let field = self.field;
        let look = field.frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let key = "date-field.base.rest.calendar";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("popover"));
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border"));
        let ink = look
            .paint(key, "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let quiet = look.color("muted-foreground");
        let inner = field_frame::draw_box(look, buf, area, ground, edge, "radius-surface");
        let base = Style::new().bg(t(ground));

        // The month's name between the chevrons that page it.
        let title = format!(
            "{} {}",
            field.words.months[(self.focus.month - 1) as usize],
            self.focus.year
        );
        let tw = text::width(&title) as u16;
        let tx = inner.x + inner.width.saturating_sub(tw) / 2;
        buf.set_string(tx, inner.y, &title, TextRole::Label.style(look).patch(base).fg(t(ink)));
        let prev_shut = field.min.is_some_and(|m| {
            let last = Day { day: 1, ..self.focus }.plus(-1);
            last < m
        });
        let next_shut = field.max.is_some_and(|m| {
            let next = Day {
                day: days_in(self.focus.year, self.focus.month),
                ..self.focus
            }
            .plus(1);
            next > m
        });
        let chevron = |shut: bool| base.fg(t(if shut { look.color("faint") } else { quiet }));
        buf.set_string(inner.x + 1, inner.y, glyphs.back, chevron(prev_shut));
        buf.set_string(inner.right() - 2, inner.y, glyphs.chevron, chevron(next_shut));

        // The weekdays' short names.
        let start = (field.week_starts_on + 6) % 7;
        for col in 0..7u16 {
            let wd = ((start + u32::from(col)) % 7) as usize;
            let x = inner.x + 1 + col * 3;
            let name = text::truncate(&field.words.weekdays[wd], 2, "");
            buf.set_string(
                x,
                inner.y + 1,
                name,
                TextRole::Help.style(look).patch(base).fg(t(quiet)),
            );
        }

        let today = field.today_day();
        let ring = look
            .ring("date-field.base.dayFocus.day", "outline")
            .unwrap_or_else(|| look.color("ring"));
        for (w, week) in self.weeks().iter().enumerate() {
            let y = inner.y + 2 + w as u16;
            if y >= inner.bottom() {
                break;
            }
            for (col, d) in week.iter().enumerate() {
                let Some(d) = *d else { continue };
                let x = inner.x + 1 + col as u16 * 3;
                let shut = field.is_shut(d);
                let chosen = field.value == Some(d);
                let piece = if chosen {
                    "chosen"
                } else if d == today {
                    "today"
                } else {
                    "rest"
                };
                let pk = format!("date-field.base.{piece}.day");
                let mut g = if piece == "rest" {
                    ground
                } else {
                    look.paint(&pk, "ground").unwrap_or(ground)
                };
                if !chosen && self.hover == Some(d) && !shut {
                    g = look.paint("date-field.base.hover.pick", "ground").unwrap_or(g);
                }
                let di = if shut {
                    look.color("faint")
                } else {
                    look.paint(&pk, "ink").unwrap_or(ink)
                };
                let role = if chosen { TextRole::Label } else { TextRole::Body };
                let mut style = role.style(look).bg(t(g)).fg(t(di));
                if chosen && bare {
                    style = style.add_modifier(Modifier::REVERSED);
                }
                if shut && bare {
                    style = style.add_modifier(Modifier::DIM);
                }
                buf.set_string(x, y, format!("{:>2}", d.day), style);
                if d == self.focus {
                    if bare {
                        buf[(x - 1, y)].set_symbol(glyphs.ring_start);
                        buf[(x + 2, y)].set_symbol(glyphs.ring_end);
                    } else {
                        buf[(x - 1, y)]
                            .set_symbol(glyphs.ring_start)
                            .set_style(base.fg(t(ring)));
                        buf[(x + 2, y)].set_symbol(glyphs.ring_end).set_style(base.fg(t(ring)));
                    }
                }
            }
        }
    }
}
