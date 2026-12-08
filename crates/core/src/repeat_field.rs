//! RepeatField, from sokkel-design `parts/repeat-field` (preview).
//!
//! How an event repeats, as an event's form asks it: a choice named from the event's first day
//! (does not repeat, every day, every weekday, every week on its weekday, every month on its date,
//! every year on its day, or custom); a custom rule's every so many days, weeks, months or years
//! and, weekly, the weekdays toggled; then when it ends (never, on a last day, or after a number of
//! times), and the rule said in a line under it. Its value is a [`RepeatRule`], or none for an
//! event that does not repeat.
//!
//! In cells (the spec's `cells` note, and sokkel-tui's reading where it says nothing, proposal
//! c21):
//! - The choice is a select field ([`Select`]) under its label, as wide as the field. Its pieces
//!   stand a blank row apart at regular and none at compact (`layout.gap`, 12 px).
//! - Custom: Every, a number field (a [`TextField`] taking digits, 1 to 99; its stepper is Up and
//!   Down, a cell having no stepper buttons), beside Period, a select of days, weeks, months or
//!   years said in the count chosen: two columns a column apart from the small width (640 px, 76
//!   columns), one under the other below it.
//! - Weekly: On in the label role, then a toggle a weekday from the week's first, each its short
//!   name between the edge glyphs, 4 columns (32 px), a column apart (6 px): a pressed one on
//!   `primary` in `primary-foreground`, one not pressed on `field` with its `input` edge. Round has
//!   no cell form. The last weekday pressed stays pressed. Focus is the ring in the cells beside it.
//! - Ends: a select of Never, On a day and After a number of times, beside the last day's date
//!   field ([`DateField`], no earlier than the first day) or the times' number field (1 to 999),
//!   two columns or one as Every and Period.
//! - The summary: the rule said in a line in `muted-foreground` (its paint), cut with an ellipsis:
//!   `describe` without its end, the end after it in `withEnd` (`endsCount`, or `endsUntil` over
//!   `lastDay`), [`RepeatField::summary`].
//!
//! Keys (the spec's `keyboard`): Tab reaches the choice, then each field and weekday toggle in
//! turn, handing on past the ends ([`RepeatEvent::Ignored`]); Enter or Space toggles a weekday. The
//! selects and the date field answer their own keys; their lists and the calendar are drawn last
//! ([`RepeatField::render_layer`]).

use crate::cells::cols;
use crate::chat::{self, Face, Ring};
use crate::date_field::{DateEvent, DateField, DateFocus, DateState, Day};
use crate::field_frame::Frame;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::select::{Select, SelectEvent, SelectOption, SelectState};
use crate::text::{self, Plural, TextRole};
use crate::text_field::{FieldEvent, FieldFocus, FieldState, TextField};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use ratatui::widgets::StatefulWidget;

/// The width from which Every and Period, and Ends and its field, stand side by side.
const TWO_COLUMNS_PX: f64 = 640.0;
/// A weekday toggle's columns and the gap between toggles (`layout.toggle`, `layout.toggleGap`).
const TOGGLE_PX: f64 = 32.0;
const TOGGLE_GAP_PX: f64 = 6.0;
/// The pieces' gap (`layout.gap`).
const GAP_PX: f64 = 12.0;

/// How often a rule falls: its period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Frequency {
    Daily,
    #[default]
    Weekly,
    Monthly,
    Yearly,
}

impl Frequency {
    const ALL: [Frequency; 4] = [
        Frequency::Daily,
        Frequency::Weekly,
        Frequency::Monthly,
        Frequency::Yearly,
    ];
}

/// When a rule ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatEnd {
    #[default]
    Never,
    /// On this last day, kept.
    Until(Day),
    /// After this many times.
    Count(u32),
}

/// How an event repeats: every `interval` periods, on these weekdays (0 Monday to 6 Sunday, for a
/// weekly rule), ending as `end` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatRule {
    pub frequency: Frequency,
    pub interval: u32,
    pub weekdays: Vec<u32>,
    pub end: RepeatEnd,
}

impl RepeatRule {
    pub fn new(frequency: Frequency) -> RepeatRule {
        RepeatRule {
            frequency,
            interval: 1,
            weekdays: Vec::new(),
            end: RepeatEnd::Never,
        }
    }

    pub fn every(mut self, interval: u32) -> Self {
        self.interval = interval.clamp(1, 99);
        self
    }

    /// On these weekdays, 0 Monday to 6 Sunday.
    pub fn on(mut self, weekdays: impl IntoIterator<Item = u32>) -> Self {
        let mut v: Vec<u32> = weekdays.into_iter().filter(|&d| d < 7).collect();
        v.sort_unstable();
        v.dedup();
        self.weekdays = v;
        self
    }

    pub fn ends(mut self, end: RepeatEnd) -> Self {
        self.end = end;
        self
    }

    /// The same rule, its end aside: what a ready rule is matched by.
    fn shape(&self) -> (Frequency, u32, Vec<u32>) {
        (self.frequency, self.interval, self.weekdays.clone())
    }
}

/// The choice's ready rules, in order, then Custom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ready {
    Never,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    Yearly,
    Custom,
}

const READY: [Ready; 7] = [
    Ready::Never,
    Ready::Daily,
    Ready::Weekdays,
    Ready::Weekly,
    Ready::Monthly,
    Ready::Yearly,
    Ready::Custom,
];

impl Ready {
    /// The rule it stands for, from the first day; none for Never and Custom.
    fn rule(self, first: Day) -> Option<RepeatRule> {
        Some(match self {
            Ready::Daily => RepeatRule::new(Frequency::Daily),
            Ready::Weekdays => RepeatRule::new(Frequency::Weekly).on(0..5),
            Ready::Weekly => RepeatRule::new(Frequency::Weekly).on([first.weekday()]),
            Ready::Monthly => RepeatRule::new(Frequency::Monthly),
            Ready::Yearly => RepeatRule::new(Frequency::Yearly),
            Ready::Never | Ready::Custom => return None,
        })
    }
}

/// The field's words, with the spec's English defaults (its catalog messages' en). `{weekday}`,
/// `{ordinal}` and `{date}` are written in; the weekday and month names are en-US's, a date
/// written as the messages write it there (`December 3`, `March 3, 2027`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatWords {
    pub label: String,
    pub never: String,
    pub daily: String,
    pub weekdays: String,
    /// `Every week on {weekday}` (`repeatField.weekly`).
    pub weekly: String,
    /// `Every month on the {ordinal}`.
    pub monthly: String,
    /// `Every year on {date}` (`repeatField.yearly`): `Every year on December 3`.
    pub yearly: String,
    pub custom: String,
    pub every: String,
    pub period: String,
    pub days: Plural,
    pub weeks: Plural,
    pub months: Plural,
    pub years: Plural,
    pub on: String,
    /// The weekdays' short names, Monday first (`repeatField.weekday`).
    pub weekday: [String; 7],
    /// The weekdays' names, Monday first (`repeatField.weekdayName`).
    pub weekday_name: [String; 7],
    pub month_name: [String; 12],
    pub ends: String,
    pub ends_never: String,
    pub ends_on: String,
    pub ends_after: String,
    pub until: String,
    pub count: String,
    /// The end by a count (`endsCount`): `once`, `{count} times`.
    pub ends_count: Plural,
    /// The end by a last day (`endsUntil`): `until {day}`, the day as [`RepeatField::last_day`]
    /// says it.
    pub ends_until: String,
    /// The rule and its end (`withEnd`): `{line}, {end}`.
    pub with_end: String,
}

impl Default for RepeatWords {
    fn default() -> RepeatWords {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        RepeatWords {
            label: "Repeats".into(),
            never: "Does not repeat".into(),
            daily: "Every day".into(),
            weekdays: "Every weekday".into(),
            weekly: "Every week on {weekday}".into(),
            monthly: "Every month on the {ordinal}".into(),
            yearly: "Every year on {date}".into(),
            custom: "Custom".into(),
            every: "Every".into(),
            period: "Period".into(),
            days: Plural::new("day", "days"),
            weeks: Plural::new("week", "weeks"),
            months: Plural::new("month", "months"),
            years: Plural::new("year", "years"),
            on: "On".into(),
            weekday: s(&["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"])
                .try_into()
                .unwrap_or_default(),
            weekday_name: s(&[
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
            month_name: s(&[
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
            ends: "Ends".into(),
            ends_never: "Never".into(),
            ends_on: "On a day".into(),
            ends_after: "After a number of times".into(),
            until: "Last day".into(),
            count: "Times".into(),
            ends_count: Plural::new("once", "{count} times"),
            ends_until: "until {day}".into(),
            with_end: "{line}, {end}".into(),
        }
    }
}

/// English's ordinal of `n`: 1st, 2nd, 3rd, 4th, 11th, 21st.
pub fn ordinal(n: u32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Names joined as en-US's conjunction list joins them: `Monday`, `Monday and Thursday`,
/// `Monday, Wednesday, and Friday`.
fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// One of the field's stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatStop {
    #[default]
    Choice,
    Every,
    Period,
    /// A weekday's toggle, 0 Monday to 6 Sunday.
    Weekday(u32),
    Ends,
    Until,
    Count,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepeatEvent {
    /// Not the field's: Tab past its ends.
    Ignored,
    Moved,
    /// The rule changed (`onValueChange`): the app keeps it.
    ValueChange(Option<RepeatRule>),
    /// A list or the calendar opened or closed.
    Opened,
    Closed,
}

/// What lives between frames: the stop with focus, Custom chosen, and its pieces' states.
#[derive(Debug, Clone, Default)]
pub struct RepeatState {
    pub focus: Option<RepeatStop>,
    /// Custom was chosen, though the rule may be a ready one.
    pub custom: bool,
    /// Focus was reached by the keyboard.
    pub keyboard: bool,
    pub choice: SelectState,
    pub period: SelectState,
    pub ends: SelectState,
    pub every: FieldState,
    pub count: FieldState,
    pub until: DateState,
    areas: Vec<(RepeatStop, Rect)>,
}

impl RepeatState {
    pub fn new() -> RepeatState {
        RepeatState::default()
    }

    /// Where each stop was last drawn.
    pub fn areas(&self) -> &[(RepeatStop, Rect)] {
        &self.areas
    }

    /// Where the cursor of the focused number or date field stands, for the app to set.
    pub fn cursor_position(&self) -> Option<Position> {
        match self.focus? {
            RepeatStop::Every => self.every.cursor_position(),
            RepeatStop::Count => self.count.cursor_position(),
            RepeatStop::Until => self.until.cursor_position(),
            _ => None,
        }
    }

    fn area(&self, s: RepeatStop) -> Option<Rect> {
        self.areas.iter().find(|(k, _)| *k == s).map(|(_, r)| *r)
    }
}

/// A repeat field. Build it each frame with the event's first day and the app's rule.
#[derive(Debug, Clone)]
pub struct RepeatField<'a> {
    look: &'a Look,
    first: Day,
    value: Option<RepeatRule>,
    week_starts_on: u32,
    today: Option<Day>,
    disabled: bool,
    focused: bool,
    words: RepeatWords,
}

/// Where the pieces stand.
#[derive(Debug, Clone, Default)]
struct Placed {
    label: Rect,
    choice: Rect,
    every: Option<Rect>,
    period: Option<(Rect, Rect)>,
    on: Option<Rect>,
    toggles: Vec<(u32, Rect)>,
    ends: Option<(Rect, Rect)>,
    until: Option<Rect>,
    count: Option<Rect>,
    summary: Option<Rect>,
    height: u16,
}

impl<'a> RepeatField<'a> {
    /// The field for an event whose first start is `first`, its rule `value` (none: it does not
    /// repeat).
    pub fn new(look: &'a Look, first: Day, value: Option<RepeatRule>) -> RepeatField<'a> {
        RepeatField {
            look,
            first,
            value,
            week_starts_on: 1,
            today: None,
            disabled: false,
            focused: false,
            words: RepeatWords::default(),
        }
    }

    /// The weekday the toggles and the last day's calendar start on: 1 Monday, 0 Sunday.
    pub fn week_starts_on(mut self, weekday: u32) -> Self {
        self.week_starts_on = if weekday == 0 { 0 } else { 1 };
        self
    }

    /// The day the last day's calendar marks as today.
    pub fn today(mut self, today: Day) -> Self {
        self.today = Some(today);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn words(mut self, words: RepeatWords) -> Self {
        self.words = words;
        self
    }

    /// The ready rule the value is, if any.
    fn ready_of(&self) -> Option<Ready> {
        let Some(v) = &self.value else {
            return Some(Ready::Never);
        };
        READY
            .into_iter()
            .find(|r| r.rule(self.first).is_some_and(|rule| rule.shape() == v.shape()))
    }

    /// Whether Custom shows: chosen, or a rule no ready rule is.
    fn custom(&self, state: &RepeatState) -> bool {
        self.value.is_some() && (state.custom || self.ready_of().is_none())
    }

    /// A ready rule's name, from the first day.
    fn ready_words(&self, r: Ready) -> String {
        let w = &self.words;
        let f = self.first;
        match r {
            Ready::Never => w.never.clone(),
            Ready::Daily => w.daily.clone(),
            Ready::Weekdays => w.weekdays.clone(),
            Ready::Weekly => w.weekly.replace("{weekday}", &w.weekday_name[f.weekday() as usize]),
            Ready::Monthly => w.monthly.replace("{ordinal}", &ordinal(f.day)),
            Ready::Yearly => w.yearly.replace("{date}", &self.date_words(f, false)),
            Ready::Custom => w.custom.clone(),
        }
    }

    /// A day as the rule says it (`::MMMMd`): `December 3`, with its year (`::MMMMdyyyy`)
    /// `December 3, 2027`.
    fn date_words(&self, d: Day, year: bool) -> String {
        let m = &self.words.month_name[(d.month - 1) as usize];
        if year {
            format!("{m} {}, {}", d.day, d.year)
        } else {
            format!("{m} {}", d.day)
        }
    }

    /// The last day as the rule's end says it (`repeatField.lastDay`): `March 3, 2027`.
    pub fn last_day(&self, day: Day) -> String {
        self.date_words(day, true)
    }

    /// The rule's end in words (`endsCount`, or `endsUntil` over `lastDay`); none for never.
    pub fn end_words(&self, end: RepeatEnd) -> Option<String> {
        let w = &self.words;
        match end {
            RepeatEnd::Never => None,
            RepeatEnd::Count(k) => Some(w.ends_count.say(k as usize)),
            RepeatEnd::Until(d) => Some(w.ends_until.replace("{day}", &self.last_day(d))),
        }
    }

    /// The summary's line: the rule said ([`RepeatField::describe`]), its end after it in
    /// `withEnd`: `Every 2 weeks on Monday and Thursday, 10 times`.
    pub fn summary(&self, rule: &RepeatRule) -> String {
        let line = self.describe(rule);
        match self.end_words(rule.end) {
            Some(end) => self.words.with_end.replace("{line}", &line).replace("{end}", &end),
            None => line,
        }
    }

    /// The rule said in one line without its end (`repeatField.describe`, given the rule worked
    /// out): `Every 2 weeks on Monday and Thursday`, `Every week on Monday, Wednesday, and
    /// Friday`.
    pub fn describe(&self, rule: &RepeatRule) -> String {
        let w = &self.words;
        let f = self.first;
        let n = rule.interval.max(1);
        let unit = |p: &Plural| {
            if n == 1 {
                p.say(1)
            } else {
                format!("{n} {}", p.say(n as usize))
            }
        };
        let s = match rule.frequency {
            Frequency::Daily => format!("{} {}", w.every, unit(&w.days)),
            Frequency::Weekly => {
                let days = if rule.weekdays.is_empty() {
                    vec![f.weekday()]
                } else {
                    rule.weekdays.clone()
                };
                if n == 1 && days == [0, 1, 2, 3, 4] {
                    w.weekdays.clone()
                } else {
                    let names: Vec<&str> = days.iter().map(|&d| w.weekday_name[d as usize].as_str()).collect();
                    format!("{} {} on {}", w.every, unit(&w.weeks), listed(&names))
                }
            }
            Frequency::Monthly => format!("{} {} on the {}", w.every, unit(&w.months), ordinal(f.day)),
            Frequency::Yearly => format!("{} {} on {}", w.every, unit(&w.years), self.date_words(f, false)),
        };
        // A sentence's first word in capitals, the rest as the words are.
        let mut cs = s.chars();
        match cs.next() {
            Some(c) => c.to_uppercase().chain(cs).collect(),
            None => s,
        }
    }

    /// The weekdays in the toggles' order, from the week's first.
    fn week(&self) -> Vec<u32> {
        if self.week_starts_on == 0 {
            vec![6, 0, 1, 2, 3, 4, 5]
        } else {
            (0..7).collect()
        }
    }

    fn period_words(&self, f: Frequency) -> String {
        let n = self.value.as_ref().map_or(1, |r| r.interval.max(1)) as usize;
        let w = &self.words;
        match f {
            Frequency::Daily => w.days.say(n),
            Frequency::Weekly => w.weeks.say(n),
            Frequency::Monthly => w.months.say(n),
            Frequency::Yearly => w.years.say(n),
        }
    }

    fn choice_select(&self, state: &RepeatState) -> Select<'a> {
        let at = if self.custom(state) {
            Some(READY.len() - 1)
        } else {
            self.ready_of().and_then(|r| READY.iter().position(|&x| x == r))
        };
        Select::new(self.look, READY.iter().map(|&r| SelectOption::new(self.ready_words(r))))
            .value(at)
            .focused(self.has(state, RepeatStop::Choice))
            .disabled(self.disabled)
    }

    fn period_select(&self, state: &RepeatState) -> Select<'a> {
        let f = self.value.as_ref().map_or(Frequency::Weekly, |r| r.frequency);
        Select::new(
            self.look,
            Frequency::ALL.iter().map(|&f| SelectOption::new(self.period_words(f))),
        )
        .value(Frequency::ALL.iter().position(|&x| x == f))
        .focused(self.has(state, RepeatStop::Period))
        .disabled(self.disabled)
    }

    fn ends_select(&self, state: &RepeatState) -> Select<'a> {
        let at = match self.value.as_ref().map(|r| r.end) {
            Some(RepeatEnd::Until(_)) => 1,
            Some(RepeatEnd::Count(_)) => 2,
            _ => 0,
        };
        let w = &self.words;
        Select::new(
            self.look,
            [&w.ends_never, &w.ends_on, &w.ends_after].map(|s| SelectOption::new(s.clone())),
        )
        .value(Some(at))
        .focused(self.has(state, RepeatStop::Ends))
        .disabled(self.disabled)
    }

    fn every_field(&self) -> TextField<'a> {
        TextField::new(self.look, self.words.every.clone()).disabled(self.disabled)
    }

    fn count_field(&self) -> TextField<'a> {
        TextField::new(self.look, self.words.count.clone()).disabled(self.disabled)
    }

    fn until_field(&self) -> DateField<'a> {
        let v = match self.value.as_ref().map(|r| r.end) {
            Some(RepeatEnd::Until(d)) => Some(d.iso()),
            _ => None,
        };
        let mut f = DateField::new(self.look, self.words.until.clone(), v.as_deref())
            .min(&self.first.iso())
            .week_starts_on(self.week_starts_on)
            .disabled(self.disabled);
        if let Some(t) = self.today {
            f = f.today(&t.iso());
        }
        f
    }

    fn has(&self, state: &RepeatState, s: RepeatStop) -> bool {
        self.focused && state.focus == Some(s)
    }

    /// The stops in Tab's order, as the field stands now.
    pub fn stops(&self, state: &RepeatState) -> Vec<RepeatStop> {
        if self.disabled {
            return Vec::new();
        }
        let mut out = vec![RepeatStop::Choice];
        let Some(rule) = &self.value else {
            return out;
        };
        if self.custom(state) {
            out.push(RepeatStop::Every);
            out.push(RepeatStop::Period);
            if rule.frequency == Frequency::Weekly {
                out.extend(self.week().into_iter().map(RepeatStop::Weekday));
            }
        }
        out.push(RepeatStop::Ends);
        match rule.end {
            RepeatEnd::Until(_) => out.push(RepeatStop::Until),
            RepeatEnd::Count(_) => out.push(RepeatStop::Count),
            RepeatEnd::Never => {}
        }
        out
    }

    fn gap(&self) -> u16 {
        crate::cells::gap_rows(self.look, GAP_PX)
    }

    fn place(&self, area: Rect, state: &RepeatState) -> Placed {
        let mut p = Placed::default();
        let (x, w) = (area.x, area.width);
        let mut y = area.y;
        p.label = Rect::new(x, y, w, 1);
        p.choice = Rect::new(x, y + 1, w, 1);
        y += 2;
        let two = w >= cols(TWO_COLUMNS_PX);
        let half = w.saturating_sub(1) / 2;
        let gap = self.gap();
        let Some(rule) = &self.value else {
            p.height = y - area.y;
            return p;
        };
        if self.custom(state) {
            y += gap;
            if two {
                p.every = Some(Rect::new(x, y, half, 2));
                p.period = Some((
                    Rect::new(x + half + 1, y, half, 1),
                    Rect::new(x + half + 1, y + 1, half, 1),
                ));
                y += 2;
            } else {
                p.every = Some(Rect::new(x, y, w, 2));
                y += 2 + gap;
                p.period = Some((Rect::new(x, y, w, 1), Rect::new(x, y + 1, w, 1)));
                y += 2;
            }
            if rule.frequency == Frequency::Weekly {
                y += gap;
                p.on = Some(Rect::new(x, y, w, 1));
                let tw = cols(TOGGLE_PX);
                let tg = cols(TOGGLE_GAP_PX);
                let mut tx = x + 1;
                for d in self.week() {
                    p.toggles.push((d, Rect::new(tx, y + 1, tw, 1)));
                    tx += tw + tg;
                }
                y += 2;
            }
        }
        y += gap;
        let field_rect = |r: Rect| Some(r);
        let end_field = !matches!(rule.end, RepeatEnd::Never);
        if two || !end_field {
            let ew = if two { half } else { w };
            p.ends = Some((Rect::new(x, y, ew, 1), Rect::new(x, y + 1, ew, 1)));
            let r = Rect::new(x + half + 1, y, half, 2);
            match rule.end {
                RepeatEnd::Until(_) => p.until = field_rect(r),
                RepeatEnd::Count(_) => p.count = field_rect(r),
                RepeatEnd::Never => {}
            }
            y += 2;
        } else {
            p.ends = Some((Rect::new(x, y, w, 1), Rect::new(x, y + 1, w, 1)));
            y += 2 + gap;
            let r = Rect::new(x, y, w, 2);
            match rule.end {
                RepeatEnd::Until(_) => p.until = field_rect(r),
                RepeatEnd::Count(_) => p.count = field_rect(r),
                RepeatEnd::Never => {}
            }
            y += 2;
        }
        y += gap;
        p.summary = Some(Rect::new(x, y, w, 1));
        y += 1;
        p.height = y - area.y;
        p
    }

    /// Its rows at `width` columns.
    pub fn height(&self, width: u16, state: &RepeatState) -> u16 {
        self.place(Rect::new(0, 0, width, u16::MAX / 2), state).height
    }

    /// What the status line says: the focused toggle's weekday and whether it is pressed, or the
    /// focused piece's own tip.
    pub fn tip(&self, state: &RepeatState) -> Option<String> {
        match state.focus? {
            RepeatStop::Weekday(d) => Some(self.words.weekday_name[d as usize].clone()),
            RepeatStop::Until => self.until_field().tip(&state.until),
            RepeatStop::Choice => Some(self.words.label.clone()),
            RepeatStop::Ends => Some(self.words.ends.clone()),
            RepeatStop::Every => Some(self.words.every.clone()),
            RepeatStop::Period => Some(self.words.period.clone()),
            RepeatStop::Count => Some(self.words.count.clone()),
        }
    }

    /// The rule with `f` applied to it (a rule from the first day where there is none).
    fn changed(&self, f: impl FnOnce(&mut RepeatRule)) -> RepeatEvent {
        let mut rule = self
            .value
            .clone()
            .unwrap_or_else(|| RepeatRule::new(Frequency::Weekly).on([self.first.weekday()]));
        f(&mut rule);
        RepeatEvent::ValueChange(Some(rule))
    }

    fn choose_ready(&self, state: &mut RepeatState, k: usize) -> RepeatEvent {
        let r = READY[k.min(READY.len() - 1)];
        let end = self.value.as_ref().map_or(RepeatEnd::Never, |v| v.end);
        match r {
            Ready::Never => {
                state.custom = false;
                RepeatEvent::ValueChange(None)
            }
            Ready::Custom => {
                state.custom = true;
                self.changed(|_| {})
            }
            _ => {
                state.custom = false;
                RepeatEvent::ValueChange(r.rule(self.first).map(|rule| rule.ends(end)))
            }
        }
    }

    fn toggle(&self, d: u32) -> RepeatEvent {
        let first = self.first.weekday();
        self.changed(|rule| {
            let mut days = if rule.weekdays.is_empty() {
                vec![first]
            } else {
                rule.weekdays.clone()
            };
            if let Some(i) = days.iter().position(|&x| x == d) {
                // The last weekday pressed stays pressed.
                if days.len() > 1 {
                    days.remove(i);
                }
            } else {
                days.push(d);
            }
            *rule = rule.clone().on(days);
        })
    }

    /// A number field's key: digits typed, Up and Down stepping between `min` and `max`.
    fn number(&self, field: &TextField, fs: &mut FieldState, key: KeyPress, now: u32, max: u32) -> Option<u32> {
        fs.focus = FieldFocus::Control;
        match key.key {
            Key::Up => return Some((now + 1).min(max)),
            Key::Down => return Some(now.saturating_sub(1).max(1)),
            Key::Char(c) if !c.is_ascii_digit() => return None,
            _ => {}
        }
        if fs.handle(field, key) == FieldEvent::Edited {
            return fs.value().parse::<u32>().ok().filter(|n| *n >= 1).map(|n| n.min(max));
        }
        None
    }

    fn leave(&self, state: &mut RepeatState) {
        match state.focus {
            Some(RepeatStop::Until) => {
                self.until_field().leave(&mut state.until);
                state.until.focus = DateFocus::None;
            }
            Some(RepeatStop::Every) => state.every.focus = FieldFocus::None,
            Some(RepeatStop::Count) => state.count.focus = FieldFocus::None,
            _ => {}
        }
        state.choice.open = false;
        state.period.open = false;
        state.ends.open = false;
    }

    fn enter(&self, state: &mut RepeatState, s: RepeatStop, back: bool) {
        state.focus = Some(s);
        match s {
            RepeatStop::Until => {
                let stops = self.until_field().stops(&state.until);
                state.until.focus = if back {
                    stops.last().copied().unwrap_or(DateFocus::Input)
                } else {
                    DateFocus::Input
                };
            }
            RepeatStop::Every => state.every.focus = FieldFocus::Control,
            RepeatStop::Count => state.count.focus = FieldFocus::Control,
            _ => {}
        }
    }

    fn select_event(&self, ev: SelectEvent, on: impl FnOnce(usize) -> RepeatEvent) -> RepeatEvent {
        match ev {
            SelectEvent::ValueChange(k) => on(k),
            SelectEvent::Opened => RepeatEvent::Opened,
            SelectEvent::Closed => RepeatEvent::Closed,
            SelectEvent::Moved => RepeatEvent::Moved,
            SelectEvent::Ignored => RepeatEvent::Ignored,
        }
    }

    fn choose_end(&self, k: usize) -> RepeatEvent {
        let first = self.first;
        self.changed(|rule| {
            rule.end = match k {
                1 => match rule.end {
                    RepeatEnd::Until(d) => RepeatEnd::Until(d),
                    _ => RepeatEnd::Until(first.plus_months(1)),
                },
                2 => match rule.end {
                    RepeatEnd::Count(n) => RepeatEnd::Count(n),
                    _ => RepeatEnd::Count(10),
                },
                _ => RepeatEnd::Never,
            }
        })
    }

    /// Answer a key while focus is in the field.
    pub fn handle(&self, state: &mut RepeatState, key: KeyPress) -> RepeatEvent {
        if self.disabled || key.alt {
            return RepeatEvent::Ignored;
        }
        state.keyboard = true;
        let stops = self.stops(state);
        let focus = state.focus.filter(|f| stops.contains(f));
        // A select's open list takes the keys first.
        let open = state.choice.open || state.period.open || state.ends.open;
        if let (Key::Tab | Key::BackTab, false) = (key.key, open || state.until.open) {
            if focus == Some(RepeatStop::Until)
                && self.until_field().handle(&mut state.until, key) != DateEvent::Ignored
            {
                return RepeatEvent::Moved;
            }
            let at = focus.and_then(|f| stops.iter().position(|&s| s == f));
            let to = match (at, key.key) {
                (None, Key::Tab) => stops.first().copied(),
                (None, _) => stops.last().copied(),
                (Some(a), Key::Tab) => stops.get(a + 1).copied(),
                (Some(a), _) => a.checked_sub(1).and_then(|a| stops.get(a).copied()),
            };
            return match to {
                Some(s) => {
                    self.leave(state);
                    self.enter(state, s, key.key == Key::BackTab);
                    RepeatEvent::Moved
                }
                None => {
                    self.leave(state);
                    state.focus = None;
                    RepeatEvent::Ignored
                }
            };
        }
        let rule = self.value.clone();
        match focus {
            None => RepeatEvent::Ignored,
            Some(RepeatStop::Choice) => {
                let ev = self.choice_select(state).handle(&mut state.choice, key);
                self.select_event(ev, |k| self.choose_ready(state, k))
            }
            Some(RepeatStop::Period) => {
                let ev = self.period_select(state).handle(&mut state.period, key);
                let first = self.first.weekday();
                self.select_event(ev, |k| {
                    self.changed(|r| {
                        r.frequency = Frequency::ALL[k.min(3)];
                        if r.frequency == Frequency::Weekly && r.weekdays.is_empty() {
                            r.weekdays = vec![first];
                        }
                    })
                })
            }
            Some(RepeatStop::Ends) => {
                let ev = self.ends_select(state).handle(&mut state.ends, key);
                self.select_event(ev, |k| self.choose_end(k))
            }
            Some(RepeatStop::Weekday(d)) if key.is_press() && !key.ctrl => self.toggle(d),
            Some(RepeatStop::Weekday(_)) => RepeatEvent::Ignored,
            Some(RepeatStop::Every) => {
                let now = rule.as_ref().map_or(1, |r| r.interval);
                match self.number(&self.every_field(), &mut state.every, key, now, 99) {
                    Some(n) => {
                        state.every.set_value(n.to_string());
                        self.changed(|r| r.interval = n)
                    }
                    None => RepeatEvent::Moved,
                }
            }
            Some(RepeatStop::Count) => {
                let now = match rule.as_ref().map(|r| r.end) {
                    Some(RepeatEnd::Count(n)) => n,
                    _ => 1,
                };
                match self.number(&self.count_field(), &mut state.count, key, now, 999) {
                    Some(n) => {
                        state.count.set_value(n.to_string());
                        self.changed(|r| r.end = RepeatEnd::Count(n))
                    }
                    None => RepeatEvent::Moved,
                }
            }
            Some(RepeatStop::Until) => match self.until_field().handle(&mut state.until, key) {
                DateEvent::ValueChange(Some(iso)) => match Day::parse(&iso) {
                    Some(d) => self.changed(|r| r.end = RepeatEnd::Until(d.max(self.first))),
                    None => RepeatEvent::Moved,
                },
                DateEvent::Opened => RepeatEvent::Opened,
                DateEvent::Closed => RepeatEvent::Closed,
                DateEvent::Ignored => RepeatEvent::Ignored,
                _ => RepeatEvent::Moved,
            },
        }
    }

    /// Text pasted: into the focused number or date field.
    pub fn paste(&self, state: &mut RepeatState, words: &str) -> RepeatEvent {
        if self.disabled {
            return RepeatEvent::Ignored;
        }
        match state.focus {
            Some(RepeatStop::Until) => match self.until_field().paste(&mut state.until, words) {
                DateEvent::ValueChange(Some(iso)) => match Day::parse(&iso) {
                    Some(d) => self.changed(|r| r.end = RepeatEnd::Until(d.max(self.first))),
                    None => RepeatEvent::Moved,
                },
                DateEvent::Ignored => RepeatEvent::Ignored,
                _ => RepeatEvent::Moved,
            },
            _ => RepeatEvent::Ignored,
        }
    }

    /// A pointer event, the field drawn last frame in a window of `window`.
    pub fn pointer(&self, state: &mut RepeatState, window: Rect, p: Pointer) -> RepeatEvent {
        if self.disabled {
            return RepeatEvent::Ignored;
        }
        // An open list or calendar first.
        for (s, open) in [
            (RepeatStop::Choice, state.choice.open),
            (RepeatStop::Period, state.period.open),
            (RepeatStop::Ends, state.ends.open),
        ] {
            if !open {
                continue;
            }
            let Some(anchor) = state.area(s) else { continue };
            return match s {
                RepeatStop::Choice => {
                    let ev = self.choice_select(state).pointer(&mut state.choice, window, anchor, p);
                    self.select_event(ev, |k| self.choose_ready(state, k))
                }
                RepeatStop::Period => {
                    let ev = self.period_select(state).pointer(&mut state.period, window, anchor, p);
                    self.select_event(ev, |k| self.changed(|r| r.frequency = Frequency::ALL[k.min(3)]))
                }
                _ => {
                    let ev = self.ends_select(state).pointer(&mut state.ends, window, anchor, p);
                    self.select_event(ev, |k| self.choose_end(k))
                }
            };
        }
        if state.until.open || state.area(RepeatStop::Until).is_some_and(|r| r.contains(p.at)) {
            let ev = self.until_field().pointer(&mut state.until, window, p);
            if p.kind == PointerKind::Press && ev != DateEvent::Ignored {
                state.focus = Some(RepeatStop::Until);
            }
            return match ev {
                DateEvent::ValueChange(Some(iso)) => match Day::parse(&iso) {
                    Some(d) => self.changed(|r| r.end = RepeatEnd::Until(d.max(self.first))),
                    None => RepeatEvent::Moved,
                },
                DateEvent::Ignored => RepeatEvent::Ignored,
                _ => RepeatEvent::Moved,
            };
        }
        if p.kind != PointerKind::Press {
            return RepeatEvent::Ignored;
        }
        let Some(&(s, anchor)) = state.areas.iter().find(|(_, r)| r.contains(p.at)) else {
            return RepeatEvent::Ignored;
        };
        state.keyboard = false;
        if state.focus != Some(s) {
            self.leave(state);
            self.enter(state, s, false);
        }
        match s {
            RepeatStop::Weekday(d) => self.toggle(d),
            RepeatStop::Choice => {
                let ev = self.choice_select(state).pointer(&mut state.choice, window, anchor, p);
                self.select_event(ev, |k| self.choose_ready(state, k))
            }
            RepeatStop::Period => {
                let ev = self.period_select(state).pointer(&mut state.period, window, anchor, p);
                self.select_event(ev, |_| RepeatEvent::Moved)
            }
            RepeatStop::Ends => {
                let ev = self.ends_select(state).pointer(&mut state.ends, window, anchor, p);
                self.select_event(ev, |k| self.choose_end(k))
            }
            _ => RepeatEvent::Moved,
        }
    }

    /// Draw the open list or the last day's calendar over everything, last.
    pub fn render_layer(&self, window: Rect, buf: &mut Buffer, state: &RepeatState) {
        if let Some(a) = state.area(RepeatStop::Choice) {
            self.choice_select(state).render_list(window, a, buf, &state.choice);
        }
        if let Some(a) = state.area(RepeatStop::Period) {
            self.period_select(state).render_list(window, a, buf, &state.period);
        }
        if let Some(a) = state.area(RepeatStop::Ends) {
            self.ends_select(state).render_list(window, a, buf, &state.ends);
        }
        if state.area(RepeatStop::Until).is_some() {
            let f = self.until_field();
            if let Some(cal) = f.calendar(&state.until) {
                ratatui::widgets::Widget::render(cal, window, buf);
            }
        }
    }

    /// A weekday toggle's face: pressed on primary, else a field with its edge; faded while
    /// disabled.
    fn toggle_face(&self, pressed: bool) -> Face {
        let look = self.look;
        let key = if pressed {
            "repeat-field.base.pressed.weekdays"
        } else {
            "repeat-field.base.rest.weekdays"
        };
        let get = |field: &str, or: &str| {
            let c = if self.disabled {
                look.faded(key, field).or_else(|| look.paint(key, field))
            } else {
                look.paint(key, field)
            };
            c.unwrap_or_else(|| look.color(or))
        };
        // Without color only a pressed toggle keeps its edge glyphs, which tell it apart.
        let edge = (pressed || look.depth() != Depth::None).then(|| get("edge", "input"));
        Face {
            ground: Some(get("ground", "field")),
            ink: get("ink", "foreground"),
            edge,
        }
    }
}

impl StatefulWidget for &RepeatField<'_> {
    type State = RepeatState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut RepeatState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        if area.width < 12 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let p = self.place(area, state);
        let fits = |r: Rect| r.bottom() <= area.bottom();
        let label = |buf: &mut Buffer, r: Rect, words: &str| {
            let mut frame = Frame::new(look, words.to_string());
            frame.disabled = self.disabled;
            frame.draw_head(buf, r);
        };
        // The choice.
        if fits(p.choice) {
            label(buf, p.label, &self.words.label);
            self.choice_select(state).render_trigger(p.choice, buf, &state.choice);
            state.areas.push((RepeatStop::Choice, p.choice));
        }
        let Some(rule) = self.value.clone() else {
            return;
        };
        // Every and the period.
        if let Some(r) = p.every.filter(|r| fits(*r)) {
            if state.focus != Some(RepeatStop::Every) {
                state.every.set_value(rule.interval.to_string());
            }
            state.every.focus = if self.has(state, RepeatStop::Every) {
                FieldFocus::Control
            } else {
                FieldFocus::None
            };
            StatefulWidget::render(&self.every_field(), r, buf, &mut state.every);
            state
                .areas
                .push((RepeatStop::Every, Rect::new(r.x, r.y + 1, r.width, 1)));
        }
        if let Some((l, c)) = p.period.filter(|(_, c)| fits(*c)) {
            label(buf, l, &self.words.period);
            self.period_select(state).render_trigger(c, buf, &state.period);
            state.areas.push((RepeatStop::Period, c));
        }
        // On and the weekday toggles.
        if let Some(on) = p.on.filter(|r| fits(Rect { height: 2, ..*r })) {
            label(buf, on, &self.words.on);
            let days = if rule.weekdays.is_empty() {
                vec![self.first.weekday()]
            } else {
                rule.weekdays.clone()
            };
            for &(d, r) in &p.toggles {
                if r.right() > area.right() {
                    break;
                }
                let pressed = days.contains(&d);
                let focus = self.has(state, RepeatStop::Weekday(d)) && state.keyboard;
                let ring = (focus && look.depth() != Depth::None).then(|| Ring::Outside(look.color("ring")));
                let mut st = TextRole::Body.style(look);
                if focus && look.depth() == Depth::None {
                    st = st.add_modifier(Modifier::REVERSED);
                }
                chat::control(
                    look,
                    buf,
                    r.x,
                    r.y,
                    r.width,
                    &self.words.weekday[d as usize],
                    st,
                    self.toggle_face(pressed),
                    ring,
                );
                state.areas.push((RepeatStop::Weekday(d), r));
            }
        }
        // Ends, and its last day or times.
        if let Some((l, c)) = p.ends.filter(|(_, c)| fits(*c)) {
            label(buf, l, &self.words.ends);
            self.ends_select(state).render_trigger(c, buf, &state.ends);
            state.areas.push((RepeatStop::Ends, c));
        }
        if let Some(r) = p.until.filter(|r| fits(*r)) {
            if !self.has(state, RepeatStop::Until) {
                state.until.focus = DateFocus::None;
            }
            StatefulWidget::render(&self.until_field(), r, buf, &mut state.until);
            state
                .areas
                .push((RepeatStop::Until, Rect::new(r.x, r.y + 1, r.width, 1)));
        }
        if let Some(r) = p.count.filter(|r| fits(*r)) {
            if state.focus != Some(RepeatStop::Count)
                && let RepeatEnd::Count(n) = rule.end
            {
                state.count.set_value(n.to_string());
            }
            state.count.focus = if self.has(state, RepeatStop::Count) {
                FieldFocus::Control
            } else {
                FieldFocus::None
            };
            StatefulWidget::render(&self.count_field(), r, buf, &mut state.count);
            state
                .areas
                .push((RepeatStop::Count, Rect::new(r.x, r.y + 1, r.width, 1)));
        }
        // The rule said.
        if let Some(r) = p.summary.filter(|r| fits(*r)) {
            let ink = look
                .paint("repeat-field.base.rest.summary", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            let s = text::truncate(&self.summary(&rule), r.width as usize, glyphs.ellipsis);
            buf.set_stringn(r.x, r.y, s, r.width as usize, TextRole::Help.style(look).fg(t(ink)));
        }
    }
}
