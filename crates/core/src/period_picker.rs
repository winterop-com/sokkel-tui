//! PeriodPicker, from sokkel-design `parts/period-picker`.
//!
//! The period a report is made for: a select offering the recent periods of one type, newest
//! first, each named by its label with its id after it, then a separator and Other period last.
//! Other period opens a text input under the select where any id is typed; the value changes only
//! once the typed id names a period of the type, while text that does not is refused at once by the
//! issue mark at the input's end. A value the list does not hold opens on the typed input with its
//! id. Ids are written `20261108` (a day), `2026W45` (an ISO week), `202611` (a month), `202611B`
//! (two months from an odd month), `2026Q4`, `2026S2` and `2026`.
//!
//! In cells (the spec's `cells` note) the trigger, each row and the typed input are one row, the
//! 6 px between the trigger and the input no blank row. The trigger is the select's field trigger:
//! its edge in its pad cells, the chosen label and its id two columns after it, the chevron at its
//! end, keyboard focus as the ring beside it. The list is a box in its edge under the trigger, as
//! wide as it, at most the window less two rows, then it scrolls; a row is the check's gutter, the
//! label and the id two columns after it; the separator a row of the rule glyph. The typed input
//! is the text field's control with the issue mark a column from its end, its words said in the
//! status line while it has focus ([`PeriodPicker::tip`]). The terminal has one face: the ids draw
//! as the rest do.

use crate::date_field::Day;
use crate::field_frame::{self, Frame, LineEdit, LineInput};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use crate::text_field::{Issue, RequiredMark, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// The type of period a report is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeriodType {
    Daily,
    Weekly,
    Monthly,
    Bimonthly,
    Quarterly,
    Sixmonthly,
    Yearly,
}

impl PeriodType {
    pub const ALL: [PeriodType; 7] = [
        PeriodType::Daily,
        PeriodType::Weekly,
        PeriodType::Monthly,
        PeriodType::Bimonthly,
        PeriodType::Quarterly,
        PeriodType::Sixmonthly,
        PeriodType::Yearly,
    ];

    fn index(self) -> usize {
        PeriodType::ALL.iter().position(|&t| t == self).unwrap_or(0)
    }

    /// How many recent periods the list holds when the app gives no count.
    pub fn recent(self) -> usize {
        match self {
            PeriodType::Daily | PeriodType::Weekly | PeriodType::Monthly => 13,
            PeriodType::Yearly => 6,
            _ => 9,
        }
    }

    /// An id of the type's shape, for its placeholder and its issue.
    pub fn example(self) -> &'static str {
        match self {
            PeriodType::Daily => "20261108",
            PeriodType::Weekly => "2026W45",
            PeriodType::Monthly => "202611",
            PeriodType::Bimonthly => "202611B",
            PeriodType::Quarterly => "2026Q4",
            PeriodType::Sixmonthly => "2026S2",
            PeriodType::Yearly => "2026",
        }
    }
}

/// The words a period picker says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodWords {
    pub empty: String,
    /// `{id}`, `{its}`, `{wanted}` and `{example}` written in.
    pub other_type: String,
    /// `{text}`, `{wanted}` and `{example}` written in.
    pub not_period: String,
    pub month_names: [String; 12],
    pub short_month_names: [String; 12],
    /// By [`PeriodType::ALL`]'s order.
    pub types: [String; 7],
    pub day: String,
    pub week: String,
    pub month: String,
    pub months: String,
    pub year: String,
    pub issue_critical: String,
    pub issue_warning: String,
    pub other: String,
    pub typed: String,
    pub placeholder: String,
}

fn strings<const N: usize>(v: [&str; N]) -> [String; N] {
    v.map(String::from)
}

impl Default for PeriodWords {
    fn default() -> PeriodWords {
        PeriodWords {
            empty: "Type a period id.".into(),
            other_type: "{id} is a {its} period; this one is {wanted}, such as {example}.".into(),
            not_period: "{text} is not a period id. A {wanted} period is written like {example}.".into(),
            month_names: strings([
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
            ]),
            short_month_names: strings([
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ]),
            types: strings([
                "Daily",
                "Weekly",
                "Monthly",
                "Two-monthly",
                "Quarterly",
                "Six-monthly",
                "Yearly",
            ]),
            day: "{month} {date}, {year}".into(),
            week: "Week {week}, {year} (from Mon, {startMonth} {startDate})".into(),
            month: "{month} {year}".into(),
            months: "{first} to {last} {year}".into(),
            year: "{year}".into(),
            issue_critical: "Error: ".into(),
            issue_warning: "Warning: ".into(),
            other: "Other period".into(),
            typed: "Period id".into(),
            placeholder: "Choose a period".into(),
        }
    }
}

/// A period: its type, its id, its label, its first day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    pub kind: PeriodType,
    pub id: String,
    pub label: String,
    pub start: Day,
}

/// The Monday that starts ISO week 1 of `year`: the week holding the year's fourth of January.
fn week_one(year: i32) -> Day {
    let fourth = Day { year, month: 1, day: 4 };
    fourth.plus(-i64::from(fourth.weekday()))
}

fn weeks_in(year: i32) -> i64 {
    (week_one(year + 1).number() - week_one(year).number()) / 7
}

impl PeriodWords {
    fn weekly(&self, year: i32, week: i64) -> Period {
        let start = week_one(year).plus((week - 1) * 7);
        Period {
            kind: PeriodType::Weekly,
            id: format!("{year}W{week}"),
            label: self
                .week
                .replace("{week}", &week.to_string())
                .replace("{year}", &year.to_string())
                .replace("{startMonth}", &self.short_month_names[(start.month - 1) as usize])
                .replace("{startDate}", &start.day.to_string()),
            start,
        }
    }

    fn span(&self, kind: PeriodType, year: i32, first: u32, months: u32) -> Period {
        let last = first + months - 1;
        let id = match kind {
            PeriodType::Bimonthly => format!("{year}{first:02}B"),
            PeriodType::Quarterly => format!("{year}Q{}", (first - 1) / 3 + 1),
            _ => format!("{year}S{}", (first - 1) / 6 + 1),
        };
        Period {
            kind,
            id,
            label: self
                .months
                .replace("{first}", &self.month_names[(first - 1) as usize])
                .replace("{last}", &self.month_names[(last - 1) as usize])
                .replace("{year}", &year.to_string()),
            start: Day {
                year,
                month: first,
                day: 1,
            },
        }
    }

    /// The period of `kind` that holds `day`.
    pub fn holding(&self, kind: PeriodType, day: Day) -> Period {
        let (y, m) = (day.year, day.month);
        let month_name = &self.month_names[(m - 1) as usize];
        match kind {
            PeriodType::Daily => Period {
                kind,
                id: format!("{y:04}{m:02}{:02}", day.day),
                label: self
                    .day
                    .replace("{month}", month_name)
                    .replace("{date}", &day.day.to_string())
                    .replace("{year}", &y.to_string()),
                start: day,
            },
            PeriodType::Weekly => {
                let thursday = day.plus(3 - i64::from(day.weekday()));
                let week = (thursday.number() - week_one(thursday.year).number()) / 7 + 1;
                self.weekly(thursday.year, week)
            }
            PeriodType::Monthly => Period {
                kind,
                id: format!("{y:04}{m:02}"),
                label: self
                    .month
                    .replace("{month}", month_name)
                    .replace("{year}", &y.to_string()),
                start: Day {
                    year: y,
                    month: m,
                    day: 1,
                },
            },
            PeriodType::Bimonthly => self.span(kind, y, m - (m - 1) % 2, 2),
            PeriodType::Quarterly => self.span(kind, y, m - (m - 1) % 3, 3),
            PeriodType::Sixmonthly => self.span(kind, y, if m <= 6 { 1 } else { 7 }, 6),
            PeriodType::Yearly => Period {
                kind,
                id: format!("{y}"),
                label: self.year.replace("{year}", &y.to_string()),
                start: Day {
                    year: y,
                    month: 1,
                    day: 1,
                },
            },
        }
    }

    /// The recent periods of `kind`, newest first: the one holding `today` and `count - 1` before.
    pub fn recent(&self, kind: PeriodType, today: Day, count: usize) -> Vec<Period> {
        let mut out: Vec<Period> = Vec::with_capacity(count);
        if count == 0 {
            return out;
        }
        out.push(self.holding(kind, today));
        while out.len() < count {
            let before = out[out.len() - 1].start.plus(-1);
            out.push(self.holding(kind, before));
        }
        out
    }

    /// The period an id names, read by its shape; none when it names none.
    pub fn parse(&self, id: &str) -> Option<Period> {
        let s = id.trim();
        let digits = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
        let year = |t: &str| -> Option<i32> { (t.len() == 4 && digits(t)).then(|| t.parse().ok()).flatten() };
        if s.len() == 8 && digits(s) {
            let d = Day::new(s[..4].parse().ok()?, s[4..6].parse().ok()?, s[6..].parse().ok()?)?;
            return Some(self.holding(PeriodType::Daily, d));
        }
        if let Some((y, w)) = s.split_once('W') {
            let y = year(y)?;
            if !digits(w) || w.len() > 2 || w.starts_with('0') {
                return None;
            }
            let w: i64 = w.parse().ok()?;
            return (1..=weeks_in(y)).contains(&w).then(|| self.weekly(y, w));
        }
        if let Some(b) = s.strip_suffix('B') {
            if b.len() != 6 || !digits(b) {
                return None;
            }
            let m: u32 = b[4..].parse().ok()?;
            return ((1..=11).contains(&m) && m % 2 == 1)
                .then(|| self.span(PeriodType::Bimonthly, b[..4].parse().unwrap_or(0), m, 2));
        }
        if s.len() == 6 && digits(s) {
            let m: u32 = s[4..].parse().ok()?;
            return (1..=12).contains(&m).then(|| {
                self.holding(
                    PeriodType::Monthly,
                    Day {
                        year: s[..4].parse().unwrap_or(0),
                        month: m,
                        day: 1,
                    },
                )
            });
        }
        if let Some((y, q)) = s.split_once('Q') {
            let y = year(y)?;
            let q: u32 = (q.len() == 1).then(|| q.parse().ok()).flatten()?;
            return (1..=4)
                .contains(&q)
                .then(|| self.span(PeriodType::Quarterly, y, (q - 1) * 3 + 1, 3));
        }
        if let Some((y, h)) = s.split_once('S') {
            let y = year(y)?;
            return match h {
                "1" => Some(self.span(PeriodType::Sixmonthly, y, 1, 6)),
                "2" => Some(self.span(PeriodType::Sixmonthly, y, 7, 6)),
                _ => None,
            };
        }
        let y = year(s)?;
        Some(self.holding(
            PeriodType::Yearly,
            Day {
                year: y,
                month: 1,
                day: 1,
            },
        ))
    }

    fn named(&self, kind: PeriodType) -> String {
        self.types[kind.index()].to_lowercase()
    }

    /// What is wrong with a typed id for `kind`, or none when it names a period of it.
    pub fn issue(&self, typed: &str, kind: PeriodType) -> Option<String> {
        let s = typed.trim();
        if s.is_empty() {
            return Some(self.empty.clone());
        }
        match self.parse(s) {
            Some(p) if p.kind == kind => None,
            Some(p) => Some(
                self.other_type
                    .replace("{id}", s)
                    .replace("{its}", &self.named(p.kind))
                    .replace("{wanted}", &self.named(kind))
                    .replace("{example}", kind.example()),
            ),
            None => Some(
                self.not_period
                    .replace("{text}", s)
                    .replace("{wanted}", &self.named(kind))
                    .replace("{example}", kind.example()),
            ),
        }
    }
}

/// Which of the picker's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeriodFocus {
    #[default]
    None,
    Trigger,
    Typed,
    /// The typed input's issue mark.
    Mark,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeriodEvent {
    Ignored,
    Moved,
    Hovered,
    Opened,
    Closed,
    /// The list's highlight moved.
    Marked,
    /// What is typed changed, the value with it or not.
    Edited,
    /// The value to keep (`onValueChange`): a period's id, or none while a typed id does not read.
    ValueChange(Option<String>),
}

/// The focus, the list, what is typed: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct PeriodState {
    pub focus: PeriodFocus,
    pub open: bool,
    highlight: usize,
    top: usize,
    hover_row: Option<usize>,
    /// Other period is chosen: the typed input shows.
    typing: bool,
    typed: LineInput,
    cursor_at: Option<Position>,
    trigger_at: Option<Rect>,
    areas: Vec<(PeriodFocus, Rect)>,
}

impl PeriodState {
    pub fn new() -> PeriodState {
        PeriodState::default()
    }

    pub fn focused(mut self, focus: PeriodFocus) -> PeriodState {
        self.focus = focus;
        self
    }

    /// Whether Other period is chosen and the typed input shows.
    pub fn is_typing(&self) -> bool {
        self.typing
    }

    /// What is typed in the input.
    pub fn typed(&self) -> &str {
        self.typed.value()
    }

    /// Other period chosen with this typed.
    pub fn set_typed(&mut self, text: impl Into<String>) {
        self.typing = true;
        self.typed.set(text);
    }

    pub fn highlight(&self) -> usize {
        self.highlight
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    pub fn trigger_area(&self) -> Option<Rect> {
        self.trigger_at
    }
}

/// One row of the open list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    Period(Period),
    Separator,
    Other,
}

/// A period picker. Build it each frame with the app's value; draw it with its [`PeriodState`],
/// and its list last ([`PeriodPicker::list`]).
#[derive(Debug, Clone)]
pub struct PeriodPicker<'a> {
    frame: Frame<'a>,
    kind: PeriodType,
    value: Option<String>,
    today: Option<Day>,
    count: Option<usize>,
    words: PeriodWords,
}

impl<'a> PeriodPicker<'a> {
    pub fn new(look: &'a Look, label: impl Into<String>, kind: PeriodType, value: Option<&str>) -> PeriodPicker<'a> {
        PeriodPicker {
            frame: Frame::new(look, label),
            kind,
            value: value.map(String::from),
            today: None,
            count: None,
            words: PeriodWords::default(),
        }
    }

    /// The day the recent periods count back from, as `YYYY-MM-DD`; the clock's when not given.
    pub fn today(mut self, today: &str) -> Self {
        self.today = Day::parse(today);
        self
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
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

    /// The field's own issues (the app's): the trigger wears the critical edge with one.
    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.frame.issues.extend(issues);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.frame.disabled = disabled;
        self
    }

    pub fn words(mut self, words: PeriodWords) -> Self {
        self.words = words;
        self
    }

    /// The recent periods the list offers, newest first.
    pub fn periods(&self) -> Vec<Period> {
        let today = self.today.unwrap_or_else(Day::today);
        self.words
            .recent(self.kind, today, self.count.unwrap_or_else(|| self.kind.recent()))
    }

    fn rows(&self) -> Vec<Row> {
        let mut out: Vec<Row> = self.periods().into_iter().map(Row::Period).collect();
        out.push(Row::Separator);
        out.push(Row::Other);
        out
    }

    /// The typed input's issue: what is wrong with a typed id, none while it reads or is empty.
    pub fn typed_issue(&self, state: &PeriodState) -> Option<String> {
        let t = state.typed.value();
        if !state.typing || t.trim().is_empty() {
            return None;
        }
        self.words.issue(t, self.kind)
    }

    /// Whether the value is one the list holds; else the typed input shows it.
    fn listed(&self) -> bool {
        self.value
            .as_ref()
            .is_none_or(|v| self.periods().iter().any(|p| &p.id == v))
    }

    /// The typed input shows: Other period chosen, or a value the list does not hold.
    pub fn typing(&self, state: &PeriodState) -> bool {
        state.typing || !self.listed()
    }

    pub fn stops(&self, state: &PeriodState) -> Vec<PeriodFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        let mut out = vec![PeriodFocus::Trigger];
        if self.typing(state) {
            out.push(PeriodFocus::Typed);
            if self.typed_issue(state).is_some() {
                out.push(PeriodFocus::Mark);
            }
        }
        out
    }

    /// The rows it takes at `width` columns with `state`: the typed input adds one.
    pub fn height(&self, width: u16, state: &PeriodState) -> u16 {
        self.frame.head_rows(width) + 1 + u16::from(self.typing(state)) + self.frame.foot_rows(width)
    }

    pub fn tip(&self, state: &PeriodState) -> Option<String> {
        match state.focus {
            PeriodFocus::Typed | PeriodFocus::Mark => self
                .typed_issue(state)
                .map(|i| format!("{}{i}", self.words.issue_critical)),
            PeriodFocus::Trigger => self.frame.said(&self.frame.issues),
            PeriodFocus::None => None,
        }
    }

    /// The typed text read: a period of the type is the value, anything else none.
    fn read_typed(&self, state: &PeriodState) -> Option<String> {
        self.words
            .parse(state.typed.value())
            .filter(|p| p.kind == self.kind)
            .map(|p| p.id)
    }

    fn sync(&self, state: &mut PeriodState) {
        // A value the list does not hold opens on the typed input with its id.
        if !self.listed() && !state.typing {
            state.typing = true;
            state.typed.set(self.value.clone().unwrap_or_default());
        }
    }

    fn open(&self, state: &mut PeriodState) -> PeriodEvent {
        let rows = self.rows();
        state.open = true;
        state.highlight = if self.typing(state) {
            rows.len() - 1
        } else {
            self.value
                .as_ref()
                .and_then(|v| rows.iter().position(|r| matches!(r, Row::Period(p) if &p.id == v)))
                .unwrap_or(0)
        };
        PeriodEvent::Opened
    }

    fn choose(&self, state: &mut PeriodState, k: usize) -> PeriodEvent {
        let rows = self.rows();
        state.open = false;
        match rows.get(k) {
            Some(Row::Period(p)) => {
                state.typing = false;
                PeriodEvent::ValueChange(Some(p.id.clone()))
            }
            Some(Row::Other) => {
                state.typing = true;
                state.focus = PeriodFocus::Typed;
                let read = self.read_typed(state);
                if read != self.value {
                    PeriodEvent::ValueChange(read)
                } else {
                    PeriodEvent::Closed
                }
            }
            _ => PeriodEvent::Closed,
        }
    }

    pub fn handle(&self, state: &mut PeriodState, key: KeyPress) -> PeriodEvent {
        if self.frame.disabled || key.alt || key.ctrl {
            return PeriodEvent::Ignored;
        }
        self.sync(state);
        if state.open {
            let rows = self.rows();
            let stops: Vec<usize> = (0..rows.len()).filter(|&k| rows[k] != Row::Separator).collect();
            let at = stops.iter().position(|&s| s == state.highlight).unwrap_or(0);
            let to = match key.key {
                Key::Down => stops[(at + 1).min(stops.len() - 1)],
                Key::Up => stops[at.saturating_sub(1)],
                Key::Home => stops[0],
                Key::End => stops[stops.len() - 1],
                Key::Escape => {
                    state.open = false;
                    state.focus = PeriodFocus::Trigger;
                    return PeriodEvent::Closed;
                }
                _ if key.is_press() => return self.choose(state, state.highlight),
                _ => return PeriodEvent::Ignored,
            };
            state.highlight = to;
            return PeriodEvent::Marked;
        }
        let stops = self.stops(state);
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab => {
                return match at {
                    Some(k) if k + 1 < stops.len() => {
                        state.focus = stops[k + 1];
                        PeriodEvent::Moved
                    }
                    _ => PeriodEvent::Ignored,
                };
            }
            Key::BackTab => {
                return match at {
                    Some(k) if k > 0 => {
                        state.focus = stops[k - 1];
                        PeriodEvent::Moved
                    }
                    _ => PeriodEvent::Ignored,
                };
            }
            _ => {}
        }
        match state.focus {
            PeriodFocus::Trigger => match key.key {
                Key::Enter | Key::Char(' ') | Key::Down | Key::Up => self.open(state),
                _ => PeriodEvent::Ignored,
            },
            PeriodFocus::Typed => {
                let before = self.read_typed(state);
                match state.typed.key(key, true) {
                    LineEdit::Edited => {
                        let after = self.read_typed(state);
                        if after != before || after != self.value {
                            PeriodEvent::ValueChange(after)
                        } else {
                            PeriodEvent::Edited
                        }
                    }
                    LineEdit::Moved => PeriodEvent::Moved,
                    LineEdit::Ignored => PeriodEvent::Ignored,
                }
            }
            _ => PeriodEvent::Ignored,
        }
    }

    /// Text pasted into the typed input.
    pub fn paste(&self, state: &mut PeriodState, text: &str) -> PeriodEvent {
        if self.frame.disabled || state.focus != PeriodFocus::Typed {
            return PeriodEvent::Ignored;
        }
        if state.typed.paste(text) {
            PeriodEvent::ValueChange(self.read_typed(state))
        } else {
            PeriodEvent::Ignored
        }
    }

    /// A pointer event: a press on the trigger opens or closes the list, on a row chooses it, on
    /// the typed input focuses it.
    pub fn pointer(&self, state: &mut PeriodState, window: Rect, p: Pointer) -> PeriodEvent {
        if self.frame.disabled {
            return PeriodEvent::Ignored;
        }
        if let Some(list) = self.list(state) {
            let inner = list.rows_area(window);
            if inner.contains(p.at) {
                let k = list.top + (p.at.y - inner.y) as usize;
                if list.rows.get(k) == Some(&Row::Separator) {
                    return PeriodEvent::Ignored;
                }
                return match p.kind {
                    PointerKind::Move if state.hover_row != Some(k) => {
                        state.hover_row = Some(k);
                        state.highlight = k;
                        PeriodEvent::Hovered
                    }
                    PointerKind::Press => self.choose(state, k),
                    _ => PeriodEvent::Ignored,
                };
            }
        }
        if p.kind != PointerKind::Press {
            return PeriodEvent::Ignored;
        }
        if state.trigger_at.is_some_and(|r| r.contains(p.at)) {
            state.focus = PeriodFocus::Trigger;
            if state.open {
                state.open = false;
                return PeriodEvent::Closed;
            }
            return self.open(state);
        }
        if state.open {
            state.open = false;
            return PeriodEvent::Closed;
        }
        match state.areas.iter().find(|(_, r)| r.contains(p.at)) {
            Some(&(f, _)) => {
                state.focus = f;
                PeriodEvent::Moved
            }
            None => PeriodEvent::Ignored,
        }
    }

    pub fn list<'f>(&'f self, state: &PeriodState) -> Option<PeriodList<'f, 'a>> {
        let anchor = state.trigger_at?;
        state.open.then(|| PeriodList {
            picker: self,
            rows: self.rows(),
            highlight: state.highlight,
            top: state.top,
            typing: self.typing(state),
            anchor,
        })
    }

    /// The label and the id two columns after it, the id never cut short.
    #[allow(clippy::too_many_arguments)]
    fn put_period(&self, buf: &mut Buffer, x: u16, y: u16, room: usize, p: &Period, label: Style, id: Style) {
        let iw = text::width(&p.id);
        let lw = room.saturating_sub(iw + 2);
        let shown = text::truncate(&p.label, lw, self.frame.look.glyphs().ellipsis);
        let sw = text::width(&shown) as u16;
        buf.set_string(x, y, &shown, label);
        if room >= iw {
            buf.set_string(x + sw + 2, y, &p.id, id);
        }
    }
}

impl StatefulWidget for &PeriodPicker<'_> {
    type State = PeriodState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut PeriodState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        state.cursor_at = None;
        state.trigger_at = None;
        if area.width < 10 || area.height == 0 {
            return;
        }
        self.sync(state);
        let frame = &self.frame;
        let look = frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let mut y = frame.draw_head(buf, area);
        if y >= area.bottom() {
            return;
        }
        let disabled = frame.disabled;
        let focus = state.focus == PeriodFocus::Trigger && !disabled;
        let chosen = self
            .value
            .as_ref()
            .and_then(|v| self.periods().into_iter().find(|p| &p.id == v));
        let typing = self.typing(state);
        let st = if disabled {
            "disabled"
        } else if Frame::worst_of(&frame.issues) == Some(Tone::Critical) {
            "fieldInvalid"
        } else if focus {
            "focus"
        } else if chosen.is_none() && !typing {
            "placeholder"
        } else {
            "rest"
        };
        let c = field_frame::control_colors(look, "period-picker", "trigger", st);
        let row = Rect::new(area.x, y, area.width, 1);
        state.trigger_at = Some(row);
        let base = field_frame::draw_control(look, buf, row, c);
        let body = TextRole::Body.style(look).patch(base).fg(t(c.ink));
        let room = row.width.saturating_sub(4) as usize;
        let id_key = if disabled {
            None
        } else {
            look.paint("period-picker.base.rest.periodId", "ink")
        };
        let id_style = TextRole::Help.style(look).patch(base).fg(t(id_key
            .or_else(|| field_frame::faded_as(look, "period-picker.base.rest.periodId", "ink", "disabled"))
            .unwrap_or(c.ink)));
        match (&chosen, typing) {
            (Some(p), false) => self.put_period(buf, row.x + 1, y, room, p, body, id_style),
            (_, true) => {
                buf.set_stringn(
                    row.x + 1,
                    y,
                    text::truncate(&self.words.other, room, glyphs.ellipsis),
                    room,
                    body,
                );
            }
            _ => {
                buf.set_stringn(
                    row.x + 1,
                    y,
                    text::truncate(&self.words.placeholder, room, glyphs.ellipsis),
                    room,
                    body,
                );
            }
        }
        let chevron = look
            .paint("select.base.rest.chevron", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let g = if state.open {
            field_frame::icon(look, "chevron-up")
        } else {
            glyphs.chevron_down
        };
        buf.set_string(
            row.right() - 2,
            y,
            g,
            base.fg(t(if disabled { c.ink } else { chevron })),
        );
        if focus {
            let ring = look
                .ring("period-picker.base.focus.trigger", "ring")
                .unwrap_or_else(|| look.color("ring"));
            field_frame::draw_ring(look, buf, row, ring);
        }
        state.areas.push((PeriodFocus::Trigger, row));
        y += 1;

        if typing && y < area.bottom() {
            let issue = self.typed_issue(state);
            let tfocus = state.focus == PeriodFocus::Typed && !disabled;
            let ts = match (disabled, issue.is_some(), tfocus) {
                (true, _, _) => "disabled",
                (_, true, true) => "invalid+typedFocus",
                (_, true, false) => "invalid",
                (_, false, true) => "typedFocus",
                _ => "rest",
            };
            let c = field_frame::control_colors(look, "period-picker", "typed", ts);
            let row = Rect::new(area.x, y, area.width, 1);
            let base = field_frame::draw_control(look, buf, row, c);
            let mut end = row.right() - 1;
            if issue.is_some() {
                let r = field_frame::draw_mark(
                    look,
                    buf,
                    row,
                    Tone::Critical,
                    c.ground,
                    state.focus == PeriodFocus::Mark,
                );
                state.areas.push((PeriodFocus::Mark, r));
                end = r.x;
            }
            let start = row.x + 1;
            let room = end.saturating_sub(start) as usize;
            let body = TextRole::Body.style(look).patch(base);
            if state.typed.value().is_empty() {
                buf.set_stringn(start, y, self.kind.example(), room, body.fg(t(c.quiet)));
            }
            let at = state.typed.draw(buf, start, y, room, body.fg(t(c.ink)), None);
            if tfocus {
                state.cursor_at = Some(at);
            }
            state
                .areas
                .push((PeriodFocus::Typed, Rect::new(start, y, room as u16, 1)));
            y += 1;
        }
        frame.draw_foot(buf, area, y);
    }
}

/// The open list: a box under the trigger, as wide as it. Drawn last, over what lies below.
#[derive(Debug, Clone)]
pub struct PeriodList<'f, 'a> {
    picker: &'f PeriodPicker<'a>,
    rows: Vec<Row>,
    highlight: usize,
    top: usize,
    typing: bool,
    anchor: Rect,
}

impl PeriodList<'_, '_> {
    /// Where it lands in a window of `window`: under the trigger, at most the window less two rows.
    pub fn area(&self, window: Rect) -> Rect {
        let h = (self.rows.len() as u16 + 2).min(window.height.saturating_sub(2).max(3));
        field_frame::place_under(self.anchor, window, self.anchor.width, h)
    }

    fn rows_area(&self, window: Rect) -> Rect {
        let a = self.area(window);
        Rect::new(a.x + 1, a.y + 1, a.width.saturating_sub(2), a.height.saturating_sub(2))
    }

    fn top_for(&self, view: usize) -> usize {
        let mut top = self.top;
        if self.highlight < top {
            top = self.highlight;
        } else if self.highlight >= top + view {
            top = self.highlight + 1 - view;
        }
        top
    }
}

impl Widget for PeriodList<'_, '_> {
    fn render(self, window: Rect, buf: &mut Buffer) {
        let window = window.intersection(buf.area);
        let area = self.area(window).intersection(window);
        if area.width < 8 || area.height < 3 {
            return;
        }
        let picker = self.picker;
        let look = picker.frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let key = "period-picker.base.rest.list";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("popover"));
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border-strong"));
        let inner = field_frame::draw_box(look, buf, area, ground, edge, "radius-surface");
        let view = inner.height as usize;
        let top = self.top_for(view);
        let chosen = picker.value.clone();
        let typing = self.typing;
        for (i, row) in self.rows.iter().enumerate().skip(top).take(view) {
            let y = inner.y + (i - top) as u16;
            let lit = i == self.highlight;
            let st = if lit { "highlighted" } else { "rest" };
            let rk = format!("period-picker.base.{st}.row");
            let g = if lit {
                look.paint(&rk, "ground").unwrap_or(ground)
            } else {
                ground
            };
            let ink = look
                .paint(&rk, "ink")
                .unwrap_or_else(|| look.color("popover-foreground"));
            let mut style = TextRole::Body.style(look).bg(t(g)).fg(t(ink));
            if lit && bare {
                style = style.add_modifier(Modifier::REVERSED);
            }
            buf.set_style(Rect::new(inner.x, y, inner.width, 1), style);
            let room = inner.width.saturating_sub(4) as usize;
            match row {
                Row::Separator => {
                    let rule = look
                        .paint("period-picker.base.rest.separator", "ground")
                        .unwrap_or(edge);
                    for x in inner.x..inner.right() {
                        buf[(x, y)]
                            .set_symbol(glyphs.rule)
                            .set_style(Style::new().bg(t(ground)).fg(t(rule)));
                    }
                }
                Row::Period(p) => {
                    if !typing && chosen.as_deref() == Some(p.id.as_str()) {
                        buf.set_string(inner.x + 1, y, glyphs.check, style);
                    }
                    let ik = format!("period-picker.base.{st}.periodId");
                    let idi = look.paint(&ik, "ink").unwrap_or(ink);
                    let id_style = TextRole::Help.style(look).bg(t(g)).fg(t(idi));
                    picker.put_period(buf, inner.x + 3, y, room, p, style, id_style);
                }
                Row::Other => {
                    if typing {
                        buf.set_string(inner.x + 1, y, glyphs.check, style);
                    }
                    buf.set_stringn(inner.x + 3, y, &picker.words.other, room, style);
                }
            }
        }
    }
}
