//! TimeRangePicker, from sokkel-design `parts/time-range-picker`.
//!
//! The range a dashboard covers. A trigger names the current range and opens a popover: a column
//! of presets beside a calendar for a custom span. A preset applies at once; a custom span applies
//! with Apply. A relative preset ends on today, or on `max` where that falls before today, and
//! keeps its length; an absolute one covers its own days. With `times` a custom span starts and
//! ends at a time of day typed or picked in two time fields under the calendar. `min`, `max` and
//! `max_days` hold a range to the days an app can show: the calendar offers no day outside them,
//! the heading says the longest span, once a first day is picked no day further from it is
//! offered, and a preset that would reach outside them is turned off, never shortened.
//!
//! The spec has no `cells` note; sokkel-tui's reading (proposals c130 to c133):
//! - The trigger is parts/button outline at sm: the range's name, then `chevron-down` in
//!   `muted-foreground`. glyphs.json has no `calendar-range` icon, so the trigger leads with none.
//! - The popover is a box on `popover` with its `border-strong` edge at `radius-surface`, its end
//!   level with the trigger's end, under it (over it where the window has no room under). Inside:
//!   the presets column, 19 columns (160 px) with the `rule` in `border` down its last, a preset a
//!   row padded a column, the chosen one on `secondary` in the label role (reverse video without
//!   color), a hovered one on `hover`, focus the focus ring in the row's own end columns, one
//!   turned off in `faint`, still a stop.
//! - The custom column beside it from sm (76 columns of window): the heading row (`custom` in the
//!   label role at its start and `longest` at its end, both `muted-foreground`), the two months
//!   (side by side two columns apart from md, else one over the other a row apart), each the date
//!   field's calendar of 22 columns (the month's name, the weekdays, a row a week, a day two
//!   columns with a column between); the paging chevrons at the months' top corners. The span's
//!   ends on `primary` in `primary-foreground`, the days between on `muted` in `foreground`,
//!   today on the calendar's today ground, a shut day in `faint`. With times, a `rule` row and the
//!   two time fields side by side a column apart; then the foot: a `rule` row and Apply (button
//!   default at sm) at its end, faded while it waits yet a stop.
//! - The keys are the spec's: Tab and Shift+Tab through the presets, the month chevrons, the
//!   day, the time fields' stops and Apply, round again past either end while the popover is
//!   open; the calendar's keys on the day (the arrows a day or a week, PageUp and PageDown a
//!   month, Home and End the week's ends, Enter or Space picking); Escape closing without
//!   applying, focus back on the trigger.
//! - The calendar is never fetched in a terminal, so there is nothing to wait for: `loading` is
//!   there for an app that reads its limits late, the spinner in `muted-foreground` in the
//!   months' place.

use crate::button::{Button, ButtonSize, ButtonVariant, IconPlace};
use crate::cells;
use crate::date_field::{DateWords, Day, days_in};
use crate::field_frame;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, Plural, TextRole};
use crate::text_field::RequiredMark;
use crate::time_field::{Clock, TimeEvent, TimeField, TimeFocus, TimeState, TimeWords};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// A moment on the wall clock: a day and the seconds since its midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment {
    pub day: Day,
    pub secs: u32,
}

impl Moment {
    /// A day at midnight.
    pub fn midnight(day: Day) -> Moment {
        Moment { day, secs: 0 }
    }

    /// A day at a time of day, `HH:mm` or `HH:mm:ss`; midnight where it does not read.
    pub fn at(day: Day, time: &str) -> Moment {
        Moment {
            day,
            secs: secs_of(time).unwrap_or(0),
        }
    }

    /// Its time of day, `HH:mm`.
    pub fn time_of_day(self) -> String {
        format!("{:02}:{:02}", self.secs / 3600, self.secs / 60 % 60)
    }
}

fn secs_of(time: &str) -> Option<u32> {
    let n: Vec<u32> = time.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let (h, m, s) = (
        *n.first()?,
        n.get(1).copied().unwrap_or(0),
        n.get(2).copied().unwrap_or(0),
    );
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

/// What a dashboard covers: a preset by its id, or a custom span from and to (days at midnight,
/// or moments with times).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeRangeValue {
    Preset(String),
    Custom { from: Moment, to: Moment },
}

/// A named range: relative, ending on today (or on `max` where that falls before today), or
/// absolute, with its own days.
#[derive(Debug, Clone, PartialEq)]
pub struct RangePreset {
    pub id: String,
    pub label: String,
    /// How many days a relative preset reaches back, a part of one for hours (1/24 the last hour).
    pub days: Option<f64>,
    /// The first and last day an absolute preset covers.
    pub from: Option<Day>,
    pub to: Option<Day>,
    /// A default preset's name in the words: last hours or last days, by how many.
    named: Option<(Last, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    Hours,
    Days,
}

impl RangePreset {
    /// A relative preset `days` long (a part of one for hours), named `label`.
    pub fn relative(id: impl Into<String>, label: impl Into<String>, days: f64) -> RangePreset {
        RangePreset {
            id: id.into(),
            label: label.into(),
            days: Some(days),
            from: None,
            to: None,
            named: None,
        }
    }

    /// An absolute preset covering `from` to `to`, both whole.
    pub fn absolute(id: impl Into<String>, label: impl Into<String>, from: Day, to: Day) -> RangePreset {
        RangePreset {
            id: id.into(),
            label: label.into(),
            days: None,
            from: Some(from),
            to: Some(to),
            named: None,
        }
    }

    /// A preset of the app's own whose days are not known: never turned off.
    pub fn named(id: impl Into<String>, label: impl Into<String>) -> RangePreset {
        RangePreset {
            id: id.into(),
            label: label.into(),
            days: None,
            from: None,
            to: None,
            named: None,
        }
    }

    /// The default presets (`DEFAULT_PRESETS`): the last hour, 24 hours, 7, 30 and 90 days, named
    /// by the words.
    pub fn defaults() -> Vec<RangePreset> {
        let p = |id: &str, last: Last, count: usize, days: f64, label: &str| RangePreset {
            id: id.into(),
            label: label.into(),
            days: Some(days),
            from: None,
            to: None,
            named: Some((last, count)),
        };
        vec![
            p("1h", Last::Hours, 1, 1.0 / 24.0, "Last hour"),
            p("24h", Last::Hours, 24, 1.0, "Last 24 hours"),
            p("7d", Last::Days, 7, 7.0, "Last 7 days"),
            p("30d", Last::Days, 30, 30.0, "Last 30 days"),
            p("90d", Last::Days, 90, 90.0, "Last 90 days"),
        ]
    }

    /// How many days it covers: an absolute one's, both ends whole; a relative one's own.
    pub fn span_days(&self) -> Option<f64> {
        match (self.from, self.to) {
            (Some(f), Some(t)) => Some(days_spanned(f, t) as f64),
            _ => self.days,
        }
    }

    /// The days it covers, each whole (`presetSpan`): an absolute preset's own; a relative one's
    /// ending on `today`, or on `max` where that falls before today.
    pub fn span(&self, today: Day, max: Option<Day>) -> Option<(Day, Day)> {
        if let (Some(f), Some(t)) = (self.from, self.to) {
            return Some((f, t));
        }
        let days = self.span_days()?;
        let end = max.filter(|m| *m < today).unwrap_or(today);
        Some((end.plus(1 - (days.ceil() as i64).max(1)), end))
    }
}

/// How many days a span touches, its first and last day each counted whole.
pub fn days_spanned(from: Day, to: Day) -> i64 {
    to.number() - from.number() + 1
}

/// The days a custom range may cover: from `min` to `max`, at most `max_days` of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RangeLimits {
    pub min: Option<Day>,
    pub max: Option<Day>,
    pub max_days: Option<u32>,
}

impl RangeLimits {
    /// Whether a span keeps to the limits (`rangeFits`).
    pub fn fits(&self, from: Day, to: Day) -> bool {
        self.min.is_none_or(|m| from >= m)
            && self.max.is_none_or(|m| to <= m)
            && self.max_days.is_none_or(|n| days_spanned(from, to) <= i64::from(n))
    }

    /// Whether the calendar shuts `d` (`closedDays`): before `min`, after `max`, and once a first
    /// day is picked alone, further from it than `max_days` reach on either side.
    pub fn shuts(&self, first: Option<Day>, d: Day) -> bool {
        if self.min.is_some_and(|m| d < m) || self.max.is_some_and(|m| d > m) {
            return true;
        }
        match (first, self.max_days) {
            (Some(f), Some(n)) if n >= 1 => {
                let reach = i64::from(n) - 1;
                d < f.plus(-reach) || d > f.plus(reach)
            }
            _ => false,
        }
    }
}

/// The words a time range picker says, with the spec's English defaults. The short month names
/// that write a custom span and the paging chevrons' names are sokkel-tui's (the spec leaves the
/// span to the app's locale and the chevrons to the calendar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeRangeWords {
    pub custom: String,
    pub apply: String,
    pub start: String,
    pub end: String,
    /// `{from}` and `{to}` written in.
    pub between: String,
    pub last_hours: Plural,
    pub last_days: Plural,
    pub longest: Plural,
    pub short_months: [String; 12],
    pub previous_month: String,
    pub next_month: String,
    /// The calendar's month and weekday names.
    pub date: DateWords,
    /// The time fields' words.
    pub time: TimeWords,
}

impl Default for TimeRangeWords {
    fn default() -> TimeRangeWords {
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
        .map(String::from);
        TimeRangeWords {
            custom: "Custom range".into(),
            apply: "Apply".into(),
            start: "Start time".into(),
            end: "End time".into(),
            between: "{from} to {to}".into(),
            last_hours: Plural::new("Last hour", "Last {count} hours"),
            last_days: Plural::new("Last day", "Last {count} days"),
            longest: Plural::new("At most {count} day", "At most {count} days"),
            short_months: months,
            previous_month: "Previous month".into(),
            next_month: "Next month".into(),
            date: DateWords::default(),
            time: TimeWords::default(),
        }
    }
}

impl TimeRangeWords {
    fn between(&self, from: &str, to: &str) -> String {
        self.between.replace("{from}", from).replace("{to}", to)
    }
}

/// Which stop has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RangeFocus {
    #[default]
    None,
    Trigger,
    Preset(usize),
    /// The chevron paging back a month.
    Back,
    /// The chevron paging on a month.
    Next,
    /// The calendar's focused day.
    Day,
    /// The start time's field (its own stop inside in [`TimeState::focus`]).
    Start,
    End,
    Apply,
}

/// What the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeHover {
    Trigger,
    Preset(usize),
    Back,
    Next,
    Day(Day),
    Apply,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeRangeEvent {
    Ignored,
    Moved,
    Hovered,
    Opened,
    /// Closed without applying.
    Closed,
    /// The calendar's focused day or month moved.
    Marked,
    /// The span being picked changed.
    Picked,
    /// A time changed, or is being typed.
    Edited,
    /// The value to keep (`onValueChange`): a preset chosen or a custom span applied; the popover
    /// closed.
    Change(TimeRangeValue),
}

/// What lives between frames: the popover, the focus, the span being picked and its times.
#[derive(Debug, Clone, Default)]
pub struct TimeRangeState {
    pub open: bool,
    pub focus: RangeFocus,
    pub hover: Option<RangeHover>,
    draft: Option<(Day, Option<Day>)>,
    start: String,
    end: String,
    start_state: TimeState,
    end_state: TimeState,
    /// The first month shown.
    month: Option<Day>,
    /// The calendar's focused day.
    day: Option<Day>,
    basis: Option<TimeRangeValue>,
    trigger_at: Option<Rect>,
}

impl TimeRangeState {
    pub fn new() -> TimeRangeState {
        TimeRangeState::default()
    }

    pub fn focused(mut self, focus: RangeFocus) -> TimeRangeState {
        self.focus = focus;
        self
    }

    /// The span being picked: its first day and its last, once picked.
    pub fn draft(&self) -> Option<(Day, Option<Day>)> {
        self.draft
    }

    /// The custom span's times, `HH:mm`.
    pub fn times(&self) -> (&str, &str) {
        (&self.start, &self.end)
    }

    /// The calendar's focused day, while the popover is open.
    pub fn focused_day(&self) -> Option<Day> {
        self.day.filter(|_| self.open)
    }

    /// The first month the calendar shows.
    pub fn month(&self) -> Option<Day> {
        self.month
    }

    /// Where the trigger was drawn last.
    pub fn trigger_area(&self) -> Option<Rect> {
        self.trigger_at
    }

    /// The cursor of a time field being typed in.
    pub fn cursor_position(&self) -> Option<Position> {
        match self.focus {
            RangeFocus::Start if self.open => self.start_state.cursor_position(),
            RangeFocus::End if self.open => self.end_state.cursor_position(),
            _ => None,
        }
    }
}

/// The presets column's width: 160 px.
const PRESETS_W: u16 = 19;
/// A month: seven days of two, six gaps, a column each side for the focus ring.
const MONTH_W: u16 = 22;
/// The least room a time field takes.
const TIME_W: u16 = 14;

/// Where the pieces of the open popover stand.
#[derive(Debug, Clone)]
struct Layout {
    popover: Rect,
    presets: Vec<Rect>,
    rule_x: Option<u16>,
    custom: Option<Custom>,
}

#[derive(Debug, Clone)]
struct Custom {
    area: Rect,
    heading: u16,
    /// Each month's area: its title row, the weekdays, its weeks.
    months: [Rect; 2],
    back: Position,
    next: Position,
    times: Option<(u16, Rect, Rect)>,
    foot: u16,
    apply: Rect,
}

/// A time range picker. Build it each frame with the app's value; draw the trigger with its
/// [`TimeRangeState`], and the popover last ([`TimeRangePicker::render_popover`]).
#[derive(Debug, Clone)]
pub struct TimeRangePicker<'a> {
    look: &'a Look,
    value: TimeRangeValue,
    presets: Vec<RangePreset>,
    default_month: Option<Day>,
    today: Option<Day>,
    times: bool,
    clock: Clock,
    limits: RangeLimits,
    week_starts_on: u32,
    range_label: Option<String>,
    loading: Option<u64>,
    words: TimeRangeWords,
}

impl<'a> TimeRangePicker<'a> {
    pub fn new(look: &'a Look, value: TimeRangeValue) -> TimeRangePicker<'a> {
        TimeRangePicker {
            look,
            value,
            presets: RangePreset::defaults(),
            default_month: None,
            today: None,
            times: false,
            clock: Clock::H24,
            limits: RangeLimits::default(),
            week_starts_on: 1,
            range_label: None,
            loading: None,
            words: TimeRangeWords::default(),
        }
    }

    /// The presets in order; the default ones when not given.
    pub fn presets(mut self, presets: impl IntoIterator<Item = RangePreset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    /// The month the calendar shows first.
    pub fn default_month(mut self, day: Day) -> Self {
        self.default_month = Some(day);
        self
    }

    /// The day marked as today, which the relative presets end on; the clock's day by default.
    pub fn today(mut self, day: Day) -> Self {
        self.today = Some(day);
        self
    }

    /// Whether a custom span takes a time of day at each end.
    pub fn times(mut self, on: bool) -> Self {
        self.times = on;
        self
    }

    /// The clock the times are written on.
    pub fn clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    pub fn min(mut self, day: Day) -> Self {
        self.limits.min = Some(day);
        self
    }

    pub fn max(mut self, day: Day) -> Self {
        self.limits.max = Some(day);
        self
    }

    /// The most days a custom span may cover, both ends whole.
    pub fn max_days(mut self, days: u32) -> Self {
        self.limits.max_days = Some(days);
        self
    }

    /// 0 for Sunday, 1 for Monday (the default, as the date field's).
    pub fn week_starts_on(mut self, weekday: u32) -> Self {
        self.week_starts_on = weekday.min(1);
        self
    }

    /// A custom span as the app writes it in its locale (`words.range`); sokkel-tui writes it in
    /// English by default (`Oct 3 to Oct 17, 2026`).
    pub fn range_label(mut self, words: impl Into<String>) -> Self {
        self.range_label = Some(words.into());
        self
    }

    /// The calendar not here yet, the spinner in its place, `elapsed_ms` turning it.
    pub fn loading(mut self, elapsed_ms: Option<u64>) -> Self {
        self.loading = elapsed_ms;
        self
    }

    pub fn words(mut self, words: TimeRangeWords) -> Self {
        self.words = words;
        self
    }

    fn today_day(&self) -> Day {
        self.today.unwrap_or_else(Day::today)
    }

    /// A preset's name: a default one's in the words, an app's own as given.
    pub fn preset_name(&self, preset: &RangePreset) -> String {
        match preset.named {
            Some((Last::Hours, n)) => self.words.last_hours.say(n),
            Some((Last::Days, n)) => self.words.last_days.say(n),
            None => preset.label.clone(),
        }
    }

    /// Whether a preset is turned off: it would reach outside the limits.
    pub fn preset_off(&self, preset: &RangePreset) -> bool {
        preset
            .span(self.today_day(), self.limits.max)
            .is_some_and(|(f, t)| !self.limits.fits(f, t))
    }

    /// Whether a preset is longer than `max_days`, which the longest span explains.
    fn too_long(&self, preset: &RangePreset) -> bool {
        match (self.limits.max_days, preset.span_days()) {
            (Some(n), Some(d)) => d.ceil() > f64::from(n),
            _ => false,
        }
    }

    fn write_time(&self, secs: u32) -> String {
        let (h, m) = (secs / 3600, secs / 60 % 60);
        match self.clock {
            Clock::H24 => format!("{h:02}:{m:02}"),
            Clock::H12 => {
                let h12 = if h % 12 == 0 { 12 } else { h % 12 };
                let half = if h < 12 {
                    &self.words.time.am
                } else {
                    &self.words.time.pm
                };
                format!("{h12:02}:{m:02} {half}")
            }
        }
    }

    /// A custom span written for a reader (`rangeLabel`): `Oct 3 to Oct 17, 2026`; with a time
    /// not at midnight, `Oct 3, 09:00 to Oct 17, 2026, 17:30`, or `Oct 3, 2026, 09:00 to 17:30`
    /// within one day.
    pub fn write_range(&self, from: Moment, to: Moment) -> String {
        let short = |d: Day| format!("{} {}", self.words.short_months[(d.month - 1) as usize], d.day);
        let year = |d: Day| format!("{}, {}", short(d), d.year);
        if from.secs == 0 && to.secs == 0 {
            return self.words.between(&short(from.day), &year(to.day));
        }
        let (tf, tt) = (self.write_time(from.secs), self.write_time(to.secs));
        if from.day == to.day {
            return format!("{}, {}", year(from.day), self.words.between(&tf, &tt));
        }
        self.words.between(
            &format!("{}, {tf}", short(from.day)),
            &format!("{}, {tt}", year(to.day)),
        )
    }

    /// The trigger's words: the chosen preset's name, or the custom span written.
    pub fn label(&self) -> String {
        match &self.value {
            TimeRangeValue::Preset(id) => self
                .presets
                .iter()
                .find(|p| &p.id == id)
                .map_or_else(|| id.clone(), |p| self.preset_name(p)),
            TimeRangeValue::Custom { from, to } => {
                self.range_label.clone().unwrap_or_else(|| self.write_range(*from, *to))
            }
        }
    }

    fn trigger(&self, state: &TimeRangeState) -> Button<'a> {
        Button::new(self.look, self.label())
            .variant(ButtonVariant::Outline)
            .size(ButtonSize::Sm)
            .with_icon(self.look.glyphs().chevron_down, IconPlace::End)
            .opens_menu(state.open)
            .focused(state.focus == RangeFocus::Trigger && !state.open)
            .hovered(state.hover == Some(RangeHover::Trigger))
    }

    /// The trigger's columns.
    pub fn width(&self) -> u16 {
        self.trigger(&TimeRangeState::default()).width()
    }

    /// The custom span picked, with its times, while it keeps to the limits (`ready`).
    pub fn picked(&self, state: &TimeRangeState) -> Option<(Moment, Moment)> {
        let (f, t) = state.draft?;
        let t = t?;
        let (from, to) = if self.times {
            (Moment::at(f, &state.start), Moment::at(t, &state.end))
        } else {
            (Moment::midnight(f), Moment::midnight(t))
        };
        (self.limits.fits(f, t) && (!self.times || from < to)).then_some((from, to))
    }

    /// The first day picked alone, from which `max_days` reach.
    fn first(&self, state: &TimeRangeState) -> Option<Day> {
        match state.draft {
            Some((f, None)) => Some(f),
            Some((f, Some(t))) if f == t => Some(f),
            _ => None,
        }
    }

    /// Whether the calendar shuts `d` now.
    pub fn is_shut(&self, state: &TimeRangeState, d: Day) -> bool {
        self.limits.shuts(self.first(state), d)
    }

    /// A range changed from outside replaces the span being picked.
    fn sync(&self, state: &mut TimeRangeState) {
        if state.basis.as_ref() == Some(&self.value) {
            return;
        }
        state.basis = Some(self.value.clone());
        match &self.value {
            TimeRangeValue::Custom { from, to } => {
                state.draft = Some((from.day, Some(to.day)));
                state.start = from.time_of_day();
                state.end = to.time_of_day();
            }
            TimeRangeValue::Preset(_) => {
                state.draft = None;
                state.start = "00:00".into();
                state.end = "23:59".into();
            }
        }
    }

    fn first_of(d: Day) -> Day {
        Day { day: 1, ..d }
    }

    fn open(&self, state: &mut TimeRangeState) -> TimeRangeEvent {
        self.sync(state);
        state.open = true;
        let chosen = match &self.value {
            TimeRangeValue::Preset(id) => self.presets.iter().position(|p| &p.id == id),
            TimeRangeValue::Custom { .. } => None,
        };
        state.focus = if self.presets.is_empty() {
            RangeFocus::Apply
        } else {
            RangeFocus::Preset(chosen.unwrap_or(0))
        };
        let today = self.today_day();
        let shown = self.default_month.or(state.draft.map(|d| d.0)).unwrap_or(today);
        state.month = Some(Self::first_of(shown));
        state.day = Some(state.draft.map_or(today, |d| d.0));
        state.start_state = TimeState::new();
        state.end_state = TimeState::new();
        TimeRangeEvent::Opened
    }

    fn close(&self, state: &mut TimeRangeState) {
        state.open = false;
        state.focus = RangeFocus::Trigger;
        state.hover = None;
        state.start_state.open = false;
        state.end_state.open = false;
    }

    /// Whether the custom column shows at a window this wide: from sm.
    fn shows_custom(window: Rect) -> bool {
        window.width >= cells::cols(640.0)
    }

    /// The stops Tab makes while the popover is open, in order.
    pub fn stops(&self, window: Rect) -> Vec<RangeFocus> {
        let mut out: Vec<RangeFocus> = (0..self.presets.len()).map(RangeFocus::Preset).collect();
        if Self::shows_custom(window) {
            if self.loading.is_none() {
                out.extend([RangeFocus::Back, RangeFocus::Next, RangeFocus::Day]);
            }
            if self.times {
                out.extend([RangeFocus::Start, RangeFocus::End]);
            }
            out.push(RangeFocus::Apply);
        }
        out
    }

    fn time_field(&self, state: &TimeRangeState, end: bool) -> TimeField<'a> {
        let (label, value) = if end {
            (self.words.end.clone(), state.end.clone())
        } else {
            (self.words.start.clone(), state.start.clone())
        };
        TimeField::new(self.look, label, Some(&value))
            .clock(self.clock)
            .required(RequiredMark::Star)
            .words(self.words.time.clone())
    }

    /// The months shown: the first and the next.
    fn months(&self, state: &TimeRangeState) -> [Day; 2] {
        let m = state.month.unwrap_or_else(|| Self::first_of(self.today_day()));
        [m, m.plus_months(1)]
    }

    fn weeks(&self, month: Day) -> Vec<[Option<Day>; 7]> {
        let first = Self::first_of(month);
        let start = (self.week_starts_on + 6) % 7;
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

    fn layout(&self, state: &TimeRangeState, window: Rect) -> Option<Layout> {
        let anchor = state.trigger_at?;
        let custom = Self::shows_custom(window);
        let side = window.width >= cells::MD_COLS;
        let months = self.months(state);
        let (w0, w1) = (self.weeks(months[0]).len() as u16, self.weeks(months[1]).len() as u16);
        let block_w = if side { MONTH_W * 2 + 2 } else { MONTH_W };
        let block_h = if side { 2 + w0.max(w1) } else { 2 + w0 + 1 + 2 + w1 };
        let heading_w = text::width(&self.words.custom) as u16
            + self
                .limits
                .max_days
                .map_or(0, |n| 2 + text::width(&self.words.longest.say(n as usize)) as u16);
        let custom_w = if custom {
            block_w.max(if self.times { TIME_W * 2 + 1 } else { 0 }).max(heading_w) + 2
        } else {
            0
        };
        let custom_h = if custom {
            1 + block_h + if self.times { 3 } else { 0 } + 2
        } else {
            0
        };
        let presets_w = if custom { PRESETS_W } else { PRESETS_W - 1 };
        let inner_w = presets_w + custom_w;
        let inner_h = (self.presets.len() as u16).max(custom_h).max(1);
        let (w, h) = ((inner_w + 2).min(window.width), (inner_h + 2).min(window.height));
        let x = anchor
            .right()
            .saturating_sub(w)
            .min(window.right().saturating_sub(w))
            .max(window.x);
        let y = if anchor.bottom() + h <= window.bottom() {
            anchor.bottom()
        } else if anchor.y >= window.y + h {
            anchor.y - h
        } else {
            window.bottom().saturating_sub(h)
        };
        let popover = Rect::new(x, y, w, h);
        let inner = Rect::new(x + 1, y + 1, w.saturating_sub(2), h.saturating_sub(2));
        let presets = (0..self.presets.len() as u16)
            .map(|k| Rect::new(inner.x, inner.y + k, PRESETS_W - 1, 1).intersection(inner))
            .collect();
        let custom = custom.then(|| {
            let area = Rect::new(inner.x + PRESETS_W, inner.y, custom_w, custom_h).intersection(inner);
            let bx = area.x + 1;
            let by = area.y + 1;
            let months = if side {
                [
                    Rect::new(bx, by, MONTH_W, 2 + w0.max(w1)),
                    Rect::new(bx + MONTH_W + 2, by, MONTH_W, 2 + w0.max(w1)),
                ]
            } else {
                [
                    Rect::new(bx, by, MONTH_W, 2 + w0),
                    Rect::new(bx, by + 2 + w0 + 1, MONTH_W, 2 + w1),
                ]
            };
            let mut yy = by + block_h;
            let times = self.times.then(|| {
                let rule = yy;
                let fw = (area.width.saturating_sub(3)) / 2;
                let start = Rect::new(area.x + 1, rule + 1, fw, 2);
                let end = Rect::new(start.right() + 1, rule + 1, fw, 2);
                yy += 3;
                (rule, start, end)
            });
            let apply_w = Button::new(self.look, self.words.apply.clone())
                .size(ButtonSize::Sm)
                .width();
            Custom {
                area,
                heading: area.y,
                months,
                back: Position::new(bx + 1, by),
                next: Position::new(bx + block_w - 2, by),
                times,
                foot: yy,
                apply: Rect::new(area.right().saturating_sub(apply_w + 1), yy + 1, apply_w, 1),
            }
        });
        Some(Layout {
            popover,
            presets,
            rule_x: custom.as_ref().map(|c| c.area.x - 1),
            custom,
        })
    }

    /// Where the popover stands in `window`, while it is open.
    pub fn popover_area(&self, state: &TimeRangeState, window: Rect) -> Option<Rect> {
        state
            .open
            .then(|| self.layout(state, window))
            .flatten()
            .map(|l| l.popover)
    }

    /// The day drawn at `at`, in the open popover.
    pub fn day_at(&self, state: &TimeRangeState, window: Rect, at: Position) -> Option<Day> {
        let l = self.layout(state, window)?;
        let c = l.custom.as_ref()?;
        let months = self.months(state);
        for (k, area) in c.months.iter().enumerate() {
            if !area.contains(at) || at.y < area.y + 2 {
                continue;
            }
            let week = self.weeks(months[k]).get((at.y - area.y - 2) as usize).copied()?;
            let col = (at.x.checked_sub(area.x + 1)? / 3) as usize;
            return week.get(col).copied().flatten();
        }
        None
    }

    /// What the status line says.
    pub fn tip(&self, state: &TimeRangeState) -> Option<String> {
        if !state.open {
            return None;
        }
        let say = |d: Day| {
            format!(
                "{} {}, {}",
                self.words.date.months[(d.month - 1) as usize],
                d.day,
                d.year
            )
        };
        match state.focus {
            RangeFocus::Preset(k) => {
                let p = self.presets.get(k)?;
                (self.preset_off(p) && self.too_long(p))
                    .then(|| self.words.longest.say(self.limits.max_days.unwrap_or(0) as usize))
            }
            RangeFocus::Back => Some(self.words.previous_month.clone()),
            RangeFocus::Next => Some(self.words.next_month.clone()),
            RangeFocus::Day => state.day.map(say),
            RangeFocus::Start => self.time_field(state, false).tip(&state.start_state),
            RangeFocus::End => self.time_field(state, true).tip(&state.end_state),
            _ => None,
        }
    }

    fn show_day(&self, state: &mut TimeRangeState, d: Day, window: Rect) {
        let d = self.clamp(d);
        state.day = Some(d);
        let [a, _] = self.months(state);
        let first = Self::first_of(d);
        if first < a {
            state.month = Some(first);
        } else if first > a.plus_months(1) || (!Self::shows_custom(window) && first > a) {
            state.month = Some(first.plus_months(-1));
        }
    }

    fn clamp(&self, d: Day) -> Day {
        let d = self.limits.min.map_or(d, |m| d.max(m));
        self.limits.max.map_or(d, |m| d.min(m))
    }

    fn page_shut(&self, state: &TimeRangeState, by: i32) -> bool {
        let [a, b] = self.months(state);
        if by < 0 {
            self.limits.min.is_some_and(|m| a.plus(-1) < m)
        } else {
            self.limits.max.is_some_and(|m| {
                Day {
                    day: days_in(b.year, b.month),
                    ..b
                }
                .plus(1)
                    > m
            })
        }
    }

    fn page(&self, state: &mut TimeRangeState, by: i32) -> TimeRangeEvent {
        if self.page_shut(state, by) {
            return TimeRangeEvent::Ignored;
        }
        let m = self.months(state)[0].plus_months(by);
        state.month = Some(m);
        let [a, b] = self.months(state);
        let end = Day {
            day: days_in(b.year, b.month),
            ..b
        };
        if state.day.is_none_or(|d| d < a || d > end) {
            state.day = Some(self.clamp(a));
        }
        TimeRangeEvent::Marked
    }

    /// Pick a day as the span's first or last (react-day-picker's range: a day before the first
    /// starts it there, after it ends it there; the same day again clears; past `max_days` it
    /// starts afresh).
    fn pick(&self, state: &mut TimeRangeState, d: Day) -> TimeRangeEvent {
        if self.is_shut(state, d) {
            return TimeRangeEvent::Ignored;
        }
        let next = match state.draft {
            None => Some((d, Some(d))),
            Some((f, None)) => Some(if d < f { (d, Some(f)) } else { (f, Some(d)) }),
            Some((f, Some(t))) => {
                if f == d && t == d {
                    None
                } else if f == d {
                    Some((f, Some(d)))
                } else if t == d {
                    Some((d, Some(d)))
                } else if d < f {
                    Some((d, Some(t)))
                } else {
                    Some((f, Some(d)))
                }
            }
        };
        let reach = self.limits.max_days.map(|n| i64::from(n) - 1).filter(|n| *n > 0);
        state.draft = match next {
            Some((f, Some(t))) if reach.is_some_and(|n| t.number() - f.number() > n) => Some((d, None)),
            other => other,
        };
        state.day = Some(d);
        TimeRangeEvent::Picked
    }

    fn apply(&self, state: &mut TimeRangeState) -> TimeRangeEvent {
        let Some((from, to)) = self.picked(state) else {
            return TimeRangeEvent::Ignored;
        };
        self.close(state);
        let value = TimeRangeValue::Custom { from, to };
        state.basis = Some(value.clone());
        TimeRangeEvent::Change(value)
    }

    fn choose(&self, state: &mut TimeRangeState, k: usize) -> TimeRangeEvent {
        let Some(p) = self.presets.get(k) else {
            return TimeRangeEvent::Ignored;
        };
        if self.preset_off(p) {
            return TimeRangeEvent::Ignored;
        }
        self.close(state);
        TimeRangeEvent::Change(TimeRangeValue::Preset(p.id.clone()))
    }

    /// Move to the next (or the previous) stop, round past either end.
    fn step(&self, state: &mut TimeRangeState, window: Rect, back: bool) -> TimeRangeEvent {
        let stops = self.stops(window);
        if stops.is_empty() {
            return TimeRangeEvent::Ignored;
        }
        // A time being typed is read as it is left.
        self.leave_time(state);
        let at = stops.iter().position(|&s| s == state.focus);
        let n = stops.len();
        let to = match (at, back) {
            (Some(k), false) => (k + 1) % n,
            (Some(k), true) => (k + n - 1) % n,
            (None, false) => 0,
            (None, true) => n - 1,
        };
        state.focus = stops[to];
        let enter = |field: TimeField, s: &mut TimeState| {
            let stops = field.stops(s);
            s.focus = if back {
                stops.last().copied().unwrap_or(TimeFocus::Input)
            } else {
                TimeFocus::Input
            };
        };
        match state.focus {
            RangeFocus::Start => enter(self.time_field(state, false), &mut state.start_state),
            RangeFocus::End => enter(self.time_field(state, true), &mut state.end_state),
            RangeFocus::Day if state.day.is_none() => state.day = Some(self.clamp(self.months(state)[0])),
            _ => {}
        }
        TimeRangeEvent::Moved
    }

    fn leave_time(&self, state: &mut TimeRangeState) {
        for end in [false, true] {
            let field = self.time_field(state, end);
            let s = if end {
                &mut state.end_state
            } else {
                &mut state.start_state
            };
            if let TimeEvent::ValueChange(Some(v)) = field.leave(s) {
                if end {
                    state.end = v;
                } else {
                    state.start = v;
                }
            }
            let s = if end {
                &mut state.end_state
            } else {
                &mut state.start_state
            };
            s.focus = TimeFocus::None;
            s.open = false;
        }
    }

    fn time_event(state: &mut TimeRangeState, end: bool, ev: TimeEvent) -> TimeRangeEvent {
        match ev {
            TimeEvent::ValueChange(Some(v)) => {
                if end {
                    state.end = v;
                } else {
                    state.start = v;
                }
                TimeRangeEvent::Edited
            }
            TimeEvent::ValueChange(None) | TimeEvent::Edited | TimeEvent::Unreadable => TimeRangeEvent::Edited,
            TimeEvent::Ignored => TimeRangeEvent::Ignored,
            TimeEvent::Hovered => TimeRangeEvent::Hovered,
            _ => TimeRangeEvent::Moved,
        }
    }

    /// Answer a key, the window the popover opens in being `window`.
    pub fn handle(&self, state: &mut TimeRangeState, window: Rect, key: KeyPress) -> TimeRangeEvent {
        if key.alt {
            return TimeRangeEvent::Ignored;
        }
        if !state.open {
            if state.focus == RangeFocus::Trigger && key.is_press() {
                return self.open(state);
            }
            return TimeRangeEvent::Ignored;
        }
        // A time field's own list answers first, Escape closing it alone.
        for end in [false, true] {
            let (focus, open) = if end {
                (RangeFocus::End, state.end_state.open)
            } else {
                (RangeFocus::Start, state.start_state.open)
            };
            if state.focus == focus && open {
                let field = self.time_field(state, end);
                let s = if end {
                    &mut state.end_state
                } else {
                    &mut state.start_state
                };
                let ev = field.handle(s, key);
                return Self::time_event(state, end, ev);
            }
        }
        if key.is(Key::Escape) {
            self.close(state);
            return TimeRangeEvent::Closed;
        }
        match key.key {
            Key::Tab if !key.ctrl && !matches!(state.focus, RangeFocus::Start | RangeFocus::End) => {
                return self.step(state, window, false);
            }
            Key::BackTab if !matches!(state.focus, RangeFocus::Start | RangeFocus::End) => {
                return self.step(state, window, true);
            }
            _ => {}
        }
        if key.ctrl {
            return TimeRangeEvent::Ignored;
        }
        match state.focus {
            RangeFocus::Preset(k) if key.is_press() => self.choose(state, k),
            RangeFocus::Back if key.is_press() => self.page(state, -1),
            RangeFocus::Next if key.is_press() => self.page(state, 1),
            RangeFocus::Apply if key.is_press() => self.apply(state),
            RangeFocus::Day => {
                let Some(d) = state.day else {
                    return TimeRangeEvent::Ignored;
                };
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
                    _ if key.is_press() => return self.pick(state, d),
                    _ => return TimeRangeEvent::Ignored,
                };
                self.show_day(state, to, window);
                TimeRangeEvent::Marked
            }
            RangeFocus::Start | RangeFocus::End => {
                let end = state.focus == RangeFocus::End;
                let field = self.time_field(state, end);
                let s = if end {
                    &mut state.end_state
                } else {
                    &mut state.start_state
                };
                let ev = field.handle(s, key);
                if ev == TimeEvent::Ignored && matches!(key.key, Key::Tab | Key::BackTab) {
                    return self.step(state, window, key.key == Key::BackTab);
                }
                Self::time_event(state, end, ev)
            }
            _ => TimeRangeEvent::Ignored,
        }
    }

    /// Text pasted into a time field.
    pub fn paste(&self, state: &mut TimeRangeState, words: &str) -> TimeRangeEvent {
        let end = match state.focus {
            RangeFocus::Start => false,
            RangeFocus::End => true,
            _ => return TimeRangeEvent::Ignored,
        };
        let field = self.time_field(state, end);
        let s = if end {
            &mut state.end_state
        } else {
            &mut state.start_state
        };
        let ev = field.paste(s, words);
        Self::time_event(state, end, ev)
    }

    /// A pointer event in `window`, the picker drawn there last frame.
    pub fn pointer(&self, state: &mut TimeRangeState, window: Rect, p: Pointer) -> TimeRangeEvent {
        let on_trigger = state.trigger_at.is_some_and(|r| r.contains(p.at));
        if !state.open {
            return match p.kind {
                PointerKind::Press if on_trigger => {
                    let ev = self.open(state);
                    state.focus = RangeFocus::Trigger;
                    ev
                }
                PointerKind::Move => {
                    let h = on_trigger.then_some(RangeHover::Trigger);
                    if h != state.hover {
                        state.hover = h;
                        TimeRangeEvent::Hovered
                    } else {
                        TimeRangeEvent::Ignored
                    }
                }
                _ => TimeRangeEvent::Ignored,
            };
        }
        // A time field's open list first: it may stand past the popover.
        for end in [false, true] {
            let open = if end {
                state.end_state.open
            } else {
                state.start_state.open
            };
            if open {
                let field = self.time_field(state, end);
                let s = if end {
                    &mut state.end_state
                } else {
                    &mut state.start_state
                };
                let ev = field.pointer(s, window, p);
                if ev != TimeEvent::Ignored && ev != TimeEvent::Closed {
                    return Self::time_event(state, end, ev);
                }
            }
        }
        let Some(l) = self.layout(state, window) else {
            return TimeRangeEvent::Ignored;
        };
        if !l.popover.contains(p.at) {
            if p.kind == PointerKind::Press {
                self.close(state);
                return TimeRangeEvent::Closed;
            }
            return self.hover_to(state, None);
        }
        let mut under = l.presets.iter().position(|r| r.contains(p.at)).map(RangeHover::Preset);
        if let Some(c) = &l.custom {
            if p.at == c.back {
                under = Some(RangeHover::Back);
            } else if p.at == c.next {
                under = Some(RangeHover::Next);
            } else if c.apply.contains(p.at) {
                under = Some(RangeHover::Apply);
            } else if let Some(d) = self.day_at(state, window, p.at) {
                under = Some(RangeHover::Day(d));
            } else if let Some((_, s, e)) = c.times {
                for (end, r) in [(false, s), (true, e)] {
                    if r.contains(p.at) {
                        if p.kind == PointerKind::Press
                            && state.focus != if end { RangeFocus::End } else { RangeFocus::Start }
                        {
                            self.leave_time(state);
                        }
                        let field = self.time_field(state, end);
                        let st = if end {
                            &mut state.end_state
                        } else {
                            &mut state.start_state
                        };
                        let ev = field.pointer(st, window, p);
                        if p.kind == PointerKind::Press {
                            state.focus = if end { RangeFocus::End } else { RangeFocus::Start };
                        }
                        return Self::time_event(state, end, ev);
                    }
                }
            }
        }
        match p.kind {
            PointerKind::Move => self.hover_to(state, under),
            PointerKind::Press => {
                if matches!(state.focus, RangeFocus::Start | RangeFocus::End) {
                    self.leave_time(state);
                }
                match under {
                    Some(RangeHover::Preset(k)) => {
                        state.focus = RangeFocus::Preset(k);
                        match self.choose(state, k) {
                            TimeRangeEvent::Ignored => TimeRangeEvent::Moved,
                            ev => ev,
                        }
                    }
                    Some(RangeHover::Back) => {
                        state.focus = RangeFocus::Back;
                        self.page(state, -1)
                    }
                    Some(RangeHover::Next) => {
                        state.focus = RangeFocus::Next;
                        self.page(state, 1)
                    }
                    Some(RangeHover::Day(d)) => {
                        state.focus = RangeFocus::Day;
                        state.day = Some(d);
                        self.pick(state, d)
                    }
                    Some(RangeHover::Apply) => {
                        state.focus = RangeFocus::Apply;
                        match self.apply(state) {
                            TimeRangeEvent::Ignored => TimeRangeEvent::Moved,
                            ev => ev,
                        }
                    }
                    _ => TimeRangeEvent::Ignored,
                }
            }
            _ => TimeRangeEvent::Ignored,
        }
    }

    fn hover_to(&self, state: &mut TimeRangeState, h: Option<RangeHover>) -> TimeRangeEvent {
        if state.hover == h {
            return TimeRangeEvent::Ignored;
        }
        state.hover = h;
        TimeRangeEvent::Hovered
    }

    /// Draw the open popover in `window`, last, over what lies below.
    pub fn render_popover(&self, window: Rect, buf: &mut Buffer, state: &mut TimeRangeState) {
        let window = window.intersection(buf.area);
        if !state.open {
            return;
        }
        let Some(l) = self.layout(state, window) else {
            return;
        };
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let key = |state: &str, piece: &str| format!("time-range-picker.base.{state}.{piece}");
        let ground = look
            .paint(&key("rest", "popover"), "ground")
            .unwrap_or_else(|| look.color("popover"));
        let edge = look
            .paint(&key("rest", "popover"), "edge")
            .unwrap_or_else(|| look.color("border-strong"));
        let ink = look
            .paint(&key("rest", "popover"), "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let quiet = look.color("muted-foreground");
        let faint = look.color("faint");
        let inner = field_frame::draw_box(look, buf, l.popover, ground, edge, "radius-surface");
        let base = Style::new().bg(t(ground));
        let ring = look
            .ring(&key("focus", "preset"), "ring")
            .unwrap_or_else(|| look.color("ring"));
        let put_ring = |buf: &mut Buffer, x: u16, y: u16, end: u16| {
            let st = if bare { Style::new() } else { Style::new().fg(t(ring)) };
            if inner.contains(Position::new(x, y)) {
                buf[(x, y)].set_symbol(glyphs.ring_start).set_style(st);
            }
            if inner.contains(Position::new(end, y)) {
                buf[(end, y)].set_symbol(glyphs.ring_end).set_style(st);
            }
        };

        // The presets, a row each.
        let chosen_id = match &self.value {
            TimeRangeValue::Preset(id) => Some(id.as_str()),
            TimeRangeValue::Custom { .. } => None,
        };
        for (k, (p, row)) in self.presets.iter().zip(&l.presets).enumerate() {
            if row.height == 0 {
                continue;
            }
            let off = self.preset_off(p);
            let chosen = chosen_id == Some(p.id.as_str());
            let g = if chosen {
                look.paint(&key("chosen", "preset"), "ground")
                    .unwrap_or_else(|| look.color("secondary"))
            } else if !off && state.hover == Some(RangeHover::Preset(k)) {
                look.paint(&key("hover", "preset"), "ground")
                    .unwrap_or_else(|| look.color("hover"))
            } else {
                ground
            };
            let role = if chosen { TextRole::Label } else { TextRole::Body };
            let mut st = role.style(look).bg(t(g)).fg(t(if off { faint } else { ink }));
            if bare && chosen {
                st = st.add_modifier(Modifier::REVERSED);
            }
            if bare && off {
                st = st.add_modifier(Modifier::DIM);
            }
            buf.set_style(*row, Style::new().bg(t(g)));
            let name = text::truncate(
                &self.preset_name(p),
                row.width.saturating_sub(2) as usize,
                glyphs.ellipsis,
            );
            buf.set_string(row.x + 1, row.y, &name, st);
            if state.focus == RangeFocus::Preset(k) {
                put_ring(buf, row.x, row.y, row.right().saturating_sub(1));
            }
        }
        if let Some(x) = l.rule_x {
            let rule = look
                .paint(&key("rest", "presets"), "rule")
                .unwrap_or_else(|| look.color("border"));
            for y in inner.y..inner.bottom() {
                if x < inner.right() {
                    buf[(x, y)]
                        .set_symbol(look.box_glyphs("radius-surface").down)
                        .set_style(base.fg(t(rule)));
                }
            }
        }
        let Some(c) = &l.custom else {
            return;
        };

        // The heading: what the column is for and the longest span.
        let heading_ink = look.paint(&key("rest", "heading"), "ink").unwrap_or(quiet);
        let hx = c.area.x + 1;
        let room = c.area.width.saturating_sub(2);
        buf.set_stringn(
            hx,
            c.heading,
            &self.words.custom,
            room as usize,
            TextRole::Label.style(look).patch(base).fg(t(heading_ink)),
        );
        if let Some(n) = self.limits.max_days {
            let longest = self.words.longest.say(n as usize);
            let lw = text::width(&longest) as u16;
            if lw + text::width(&self.words.custom) as u16 + 2 <= room {
                buf.set_string(
                    c.area.right() - 1 - lw,
                    c.heading,
                    &longest,
                    TextRole::Help.style(look).patch(base).fg(t(heading_ink)),
                );
            }
        }

        if let Some(ms) = self.loading {
            let spin = look.paint(&key("rest", "spinner"), "ink").unwrap_or(quiet);
            let a = c.months[0].union(c.months[1]);
            let (x, y) = (a.x + a.width / 2, a.y + a.height / 2);
            if inner.contains(Position::new(x, y)) {
                buf[(x, y)]
                    .set_symbol(look.spinner_frame(ms))
                    .set_style(base.fg(t(spin)));
            }
        } else {
            self.draw_months(buf, state, c, inner, ground, ink);
        }

        // The times, under a rule.
        let rule_row = |buf: &mut Buffer, y: u16, piece: &str| {
            if y < inner.bottom() {
                let rule = look
                    .paint(&key("rest", piece), "rule")
                    .unwrap_or_else(|| look.color("border"));
                for x in c.area.x..c.area.right() {
                    buf[(x, y)].set_symbol(glyphs.rule).set_style(base.fg(t(rule)));
                }
                // The rule meets the presets' column rule.
                if let Some(rx) = l.rule_x {
                    buf[(rx, y)].set_symbol(look.box_glyphs("radius-surface").tee_start);
                }
            }
        };
        if let Some((rule, s, e)) = c.times {
            rule_row(buf, rule, "times");
            state.start_state.focus = if state.focus == RangeFocus::Start {
                if state.start_state.focus == TimeFocus::None {
                    TimeFocus::Input
                } else {
                    state.start_state.focus
                }
            } else {
                TimeFocus::None
            };
            state.end_state.focus = if state.focus == RangeFocus::End {
                if state.end_state.focus == TimeFocus::None {
                    TimeFocus::Input
                } else {
                    state.end_state.focus
                }
            } else {
                TimeFocus::None
            };
            let sf = self.time_field(state, false);
            let ef = self.time_field(state, true);
            if s.bottom() <= inner.bottom() {
                sf.render(s, buf, &mut state.start_state);
                ef.render(e, buf, &mut state.end_state);
            }
        }

        // The foot: a rule and Apply at its end.
        rule_row(buf, c.foot, "foot");
        if c.apply.y < inner.bottom() {
            let waiting = self.picked(state).is_none();
            let apply = Button::new(look, self.words.apply.clone())
                .size(ButtonSize::Sm)
                .disabled(waiting)
                .focused(state.focus == RangeFocus::Apply)
                .hovered(state.hover == Some(RangeHover::Apply));
            (&apply).render(c.apply, buf);
        }

        // A time field's list, last.
        if let Some((_, _, _)) = c.times {
            let sf = self.time_field(state, false);
            if let Some(list) = sf.list(&state.start_state) {
                list.render(window, buf);
            }
            let ef = self.time_field(state, true);
            if let Some(list) = ef.list(&state.end_state) {
                list.render(window, buf);
            }
        }
    }

    fn draw_months(&self, buf: &mut Buffer, state: &TimeRangeState, c: &Custom, inner: Rect, ground: Rgba, ink: Rgba) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let base = Style::new().bg(t(ground));
        let quiet = look.color("muted-foreground");
        let faint = look.color("faint");
        let today = self.today_day();
        let picked_g = look
            .paint("time-range-picker.base.picked.calendar", "ground")
            .unwrap_or_else(|| look.color("primary"));
        let picked_i = look
            .paint("time-range-picker.base.picked.calendar", "ink")
            .unwrap_or_else(|| look.color("primary-foreground"));
        let between_g = look.color("muted");
        let between_i = look.color("foreground");
        let ring = look
            .ring("date-field.base.dayFocus.day", "outline")
            .unwrap_or_else(|| look.color("ring"));
        let (from, to) = match state.draft {
            Some((f, t)) => (Some(f), t),
            None => (None, None),
        };
        let months = self.months(state);
        let in_view = |x: u16, y: u16| inner.contains(Position::new(x, y));

        // The chevrons that page the months.
        for (at, by, glyph, focus, hover) in [
            (c.back, -1, glyphs.back, RangeFocus::Back, RangeHover::Back),
            (c.next, 1, glyphs.chevron, RangeFocus::Next, RangeHover::Next),
        ] {
            if !in_view(at.x, at.y) {
                continue;
            }
            let shut = self.page_shut(state, by);
            let g = if !shut && state.hover == Some(hover) {
                look.paint("date-field.base.hover.pick", "ground").unwrap_or(ground)
            } else {
                ground
            };
            buf[(at.x, at.y)]
                .set_symbol(glyph)
                .set_style(Style::new().bg(t(g)).fg(t(if shut { faint } else { quiet })));
            if state.focus == focus {
                let st = if bare { Style::new() } else { base.fg(t(ring)) };
                if in_view(at.x - 1, at.y) {
                    buf[(at.x - 1, at.y)].set_symbol(glyphs.ring_start).set_style(st);
                }
                if in_view(at.x + 1, at.y) {
                    buf[(at.x + 1, at.y)].set_symbol(glyphs.ring_end).set_style(st);
                }
            }
        }

        for (k, area) in c.months.iter().enumerate() {
            let month = months[k];
            if !in_view(area.x, area.y) {
                continue;
            }
            let title = format!("{} {}", self.words.date.months[(month.month - 1) as usize], month.year);
            let tw = text::width(&title) as u16;
            buf.set_stringn(
                area.x + area.width.saturating_sub(tw) / 2,
                area.y,
                &title,
                area.width.saturating_sub(4) as usize,
                TextRole::Label.style(look).patch(base).fg(t(ink)),
            );
            let start = (self.week_starts_on + 6) % 7;
            if in_view(area.x, area.y + 1) {
                for col in 0..7u16 {
                    let wd = ((start + u32::from(col)) % 7) as usize;
                    let name = text::truncate(&self.words.date.weekdays[wd], 2, "");
                    buf.set_string(
                        area.x + 1 + col * 3,
                        area.y + 1,
                        name,
                        TextRole::Help.style(look).patch(base).fg(t(quiet)),
                    );
                }
            }
            for (w, week) in self.weeks(month).iter().enumerate() {
                let y = area.y + 2 + w as u16;
                if !in_view(area.x, y) {
                    break;
                }
                for (col, d) in week.iter().enumerate() {
                    let Some(d) = *d else { continue };
                    let x = area.x + 1 + col as u16 * 3;
                    let shut = self.is_shut(state, d);
                    let end = from == Some(d) || to == Some(d);
                    let between = matches!((from, to), (Some(f), Some(t)) if d > f && d < t);
                    let (mut g, di, role) = if end {
                        (picked_g, picked_i, TextRole::Label)
                    } else if between {
                        (between_g, between_i, TextRole::Body)
                    } else if d == today {
                        (
                            look.paint("date-field.base.today.day", "ground").unwrap_or(ground),
                            look.paint("date-field.base.today.day", "ink").unwrap_or(ink),
                            TextRole::Body,
                        )
                    } else {
                        (ground, ink, TextRole::Body)
                    };
                    if !end && !shut && state.hover == Some(RangeHover::Day(d)) {
                        g = look.paint("date-field.base.hover.pick", "ground").unwrap_or(g);
                    }
                    let di = if shut && !end { faint } else { di };
                    let mut style = role.style(look).bg(t(g)).fg(t(di));
                    if bare && end {
                        style = style.add_modifier(Modifier::REVERSED);
                    }
                    // muted and the popover share a color in sixteen: the days between underlined too.
                    if (bare || look.depth() == Depth::Ansi16) && between {
                        style = style.add_modifier(Modifier::UNDERLINED);
                    }
                    if bare && shut {
                        style = style.add_modifier(Modifier::DIM);
                    }
                    buf.set_string(x, y, format!("{:>2}", d.day), style);
                    // The days between run on through the gap to the next day in the span.
                    let next_in = matches!((from, to), (Some(f), Some(t)) if d >= f && d < t) && col < 6;
                    if next_in && in_view(x + 2, y) {
                        buf[(x + 2, y)].set_symbol(" ").set_style(Style::new().bg(t(between_g)));
                    }
                    if state.focus == RangeFocus::Day && state.day == Some(d) {
                        let st = if bare { Style::new() } else { Style::new().fg(t(ring)) };
                        if in_view(x - 1, y) {
                            buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_style(st);
                        }
                        if in_view(x + 2, y) {
                            buf[(x + 2, y)].set_symbol(glyphs.ring_end).set_style(st);
                        }
                    }
                }
            }
        }
    }
}

impl StatefulWidget for &TimeRangePicker<'_> {
    type State = TimeRangeState;

    /// The trigger, where the popover opens from.
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut TimeRangeState) {
        let area = area.intersection(buf.area);
        if area.width < 2 || area.height == 0 {
            return;
        }
        self.sync(state);
        let b = self.trigger(state);
        let w = b.width().min(area.width);
        let at = Rect::new(area.x, area.y, w, 1);
        state.trigger_at = Some(at);
        (&b).render(at, buf);
        // The chevron in muted-foreground, before the end's pad cell.
        if w >= 3 && self.look.depth() != Depth::None {
            let x = at.right() - 2;
            buf[(x, at.y)].set_fg(self.look.terminal(self.look.color("muted-foreground")));
        }
    }
}
