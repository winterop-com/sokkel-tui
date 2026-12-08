//! TimeField, from sokkel-design `parts/time-field`.
//!
//! A time of day typed on a 24 or a 12-hour clock, with a list of times to pick from. The value is
//! a wall-clock time with no zone, `HH:mm` (or `HH:mm:ss` with seconds), on either clock. `930`,
//! `9.30` and `9:30 pm` all read, and what reads is written again in the field's clock once the
//! field is left ([`TimeField::leave`]) or Enter is pressed; text that is not a time keeps the value
//! as it was and is said by the issue mark. A time outside `min` and `max` is kept and said at
//! once, and the list offers only the times between them, every `step` minutes.
//!
//! In cells (the spec's `cells` note) the label and the control are one row each. The control is
//! the text field's: the input, the zone a column before the buttons in `muted-foreground`, then
//! Clear (`x`) and the pick (the clock), a column each with a column before it, an icon alone whose
//! word is said in the status line ([`TimeField::tip`]). The list is a box under the control, lined
//! up with its start, 16 columns inside its edge and up to 8 rows, then it scrolls: one time a row,
//! the chosen one on its ground and bold, the focused one with the focus mark at its start.
//!
//! The spec opens the list with Alt+Down; a terminal part answers no Alt chord, so Down in the
//! input opens it (sokkel-tui's reading, proposal c12).

use crate::field_frame::{self, ButtonLook, Frame, LineEdit, LineInput};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use crate::text_field::{FieldWords, Issue, RequiredMark};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// The rows the list shows before it scrolls (256 px of 32 px rows).
pub const LIST_ROWS: u16 = 8;

/// How a time is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Clock {
    /// `14:30`.
    #[default]
    H24,
    /// `2:30 PM`.
    H12,
}

/// The words a time field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeWords {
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
    pub am: String,
    pub pm: String,
}

impl Default for TimeWords {
    fn default() -> TimeWords {
        TimeWords {
            unreadable: "Enter a time".into(),
            example: "As in {sample}.".into(),
            under: "Enter {min} or later".into(),
            over: "Enter {max} or earlier".into(),
            r#use: "Use {bound}".into(),
            pick: "Choose a time".into(),
            clear: "Clear".into(),
            am: "AM".into(),
            pm: "PM".into(),
        }
    }
}

/// Which of the field's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeFocus {
    #[default]
    None,
    Input,
    Clear,
    Pick,
    Mark,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeEvent {
    /// Not the field's; the app may answer it (Tab past the last stop).
    Ignored,
    Moved,
    Hovered,
    /// What is typed changed; the value is kept until the field is left.
    Edited,
    /// The value to keep (`onValueChange`): `HH:mm` or `HH:mm:ss`, or none once emptied.
    ValueChange(Option<String>),
    Opened,
    Closed,
    /// The list's focus moved.
    Marked,
    /// What is typed is no time: the field's own issue shows.
    Unreadable,
    IssuesOpened,
    IssuesClosed,
}

/// Seconds since midnight.
type Secs = u32;

/// A time as `HH:mm` or `HH:mm:ss`, as the value is kept.
fn parse_value(v: &str) -> Option<Secs> {
    let parts: Vec<&str> = v.split(':').collect();
    if !(2..=3).contains(&parts.len()) || parts.iter().any(|p| p.len() != 2) {
        return None;
    }
    let n: Vec<u32> = parts.iter().map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let s = n.get(2).copied().unwrap_or(0);
    (n[0] < 24 && n[1] < 60 && s < 60).then_some(n[0] * 3600 + n[1] * 60 + s)
}

fn value_of(t: Secs, seconds: bool) -> String {
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if seconds {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}")
    }
}

/// The focus, what is typed, the list: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct TimeState {
    /// What is typed since the field was last written; none shows the value as written.
    typed: Option<LineInput>,
    pub focus: TimeFocus,
    pub hover: Option<TimeFocus>,
    pub open: bool,
    pub issue_open: bool,
    /// The list's focused time and its first row in view.
    highlight: usize,
    top: usize,
    hover_row: Option<usize>,
    unreadable: bool,
    cursor_at: Option<Position>,
    control_at: Option<Rect>,
    areas: Vec<(TimeFocus, Rect)>,
}

impl TimeState {
    pub fn new() -> TimeState {
        TimeState::default()
    }

    pub fn focused(mut self, focus: TimeFocus) -> TimeState {
        self.focus = focus;
        self
    }

    /// Text typed into the input, not yet read.
    pub fn set_typed(&mut self, text: impl Into<String>) {
        self.typed = Some(LineInput::new(text));
    }

    /// What is typed and not yet read, if anything.
    pub fn typed(&self) -> Option<&str> {
        self.typed.as_ref().map(LineInput::value)
    }

    /// Whether the field's own issue (a time it cannot read) shows.
    pub fn is_unreadable(&self) -> bool {
        self.unreadable
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// Where the control was drawn: the list's anchor.
    pub fn control_area(&self) -> Option<Rect> {
        self.control_at
    }

    pub fn areas(&self) -> &[(TimeFocus, Rect)] {
        &self.areas
    }

    /// The list's focused time, by its place in [`TimeField::times`].
    pub fn highlight(&self) -> usize {
        self.highlight
    }
}

/// A time field. Build it each frame with the app's value; draw it with its [`TimeState`], and
/// its list last ([`TimeField::list`]).
#[derive(Debug, Clone)]
pub struct TimeField<'a> {
    frame: Frame<'a>,
    value: Option<Secs>,
    clock: Clock,
    seconds: bool,
    step: u32,
    zone: Option<String>,
    min: Option<Secs>,
    max: Option<Secs>,
    placeholder: Option<String>,
    read_only: bool,
    words: TimeWords,
}

impl<'a> TimeField<'a> {
    /// `value` as `HH:mm` or `HH:mm:ss`; one that does not read is none.
    pub fn new(look: &'a Look, label: impl Into<String>, value: Option<&str>) -> TimeField<'a> {
        TimeField {
            frame: Frame::new(look, label),
            value: value.and_then(parse_value),
            clock: Clock::H24,
            seconds: false,
            step: 30,
            zone: None,
            min: None,
            max: None,
            placeholder: None,
            read_only: false,
            words: TimeWords::default(),
        }
    }

    pub fn clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// The time takes seconds: `HH:mm:ss`, read and written.
    pub fn seconds(mut self, on: bool) -> Self {
        self.seconds = on;
        self
    }

    /// The minutes between the times the list offers; 30 by default.
    pub fn step(mut self, minutes: u32) -> Self {
        self.step = minutes.max(1);
        self
    }

    /// The zone the time is read in, written after the input; the value carries none.
    pub fn zone(mut self, zone: impl Into<String>) -> Self {
        self.zone = Some(zone.into());
        self
    }

    /// The earliest time allowed, as `HH:mm`.
    pub fn min(mut self, min: &str) -> Self {
        self.min = parse_value(min);
        self
    }

    /// The latest time allowed, as `HH:mm`.
    pub fn max(mut self, max: &str) -> Self {
        self.max = parse_value(max);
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

    /// Marks the label and takes Clear away.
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

    /// Shows the time with no buttons; still a stop.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.frame.disabled = disabled;
        self
    }

    pub fn words(mut self, words: TimeWords) -> Self {
        self.words = words;
        self
    }

    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.frame.words = words;
        self
    }

    /// The value, as `HH:mm` or `HH:mm:ss`.
    pub fn value(&self) -> Option<String> {
        self.value.map(|t| value_of(t, self.seconds))
    }

    fn changeable(&self) -> bool {
        !self.read_only && !self.frame.disabled
    }

    fn has_clear(&self, state: &TimeState) -> bool {
        let holds = state
            .typed
            .as_ref()
            .map_or(self.value.is_some(), |t| !t.value().is_empty());
        self.changeable() && self.frame.required.is_none() && holds
    }

    /// A time written on the field's clock: `14:30`, `2:30 PM`; `seconds` with its seconds.
    pub fn write(&self, t: u32, seconds: bool) -> String {
        let (h, m, s) = (t / 3600 % 24, t / 60 % 60, t % 60);
        let secs = if seconds { format!(":{s:02}") } else { String::new() };
        match self.clock {
            Clock::H24 => format!("{h:02}:{m:02}{secs}"),
            Clock::H12 => {
                let period = if h < 12 { &self.words.am } else { &self.words.pm };
                let h12 = if h % 12 == 0 { 12 } else { h % 12 };
                format!("{h12}:{m:02}{secs} {period}")
            }
        }
    }

    /// Typed text read as a time: `930`, `9.30`, `9:30 pm`, `14:30`, `21:05:30`. None when it is
    /// no time.
    pub fn read(&self, typed: &str) -> Option<u32> {
        let lower = typed.trim().to_lowercase();
        let (am, pm) = (self.words.am.to_lowercase(), self.words.pm.to_lowercase());
        let (body, period) = if let Some(b) = lower.strip_suffix(&pm) {
            (b.trim().to_string(), Some(true))
        } else if let Some(b) = lower.strip_suffix(&am) {
            (b.trim().to_string(), Some(false))
        } else {
            (lower.clone(), None)
        };
        if body.is_empty() {
            return None;
        }
        let parts: Vec<&str> = if body.contains(':') || body.contains('.') {
            body.split([':', '.']).collect()
        } else if body.chars().all(|c| c.is_ascii_digit()) {
            match body.len() {
                1 | 2 => vec![&body[..]],
                3 => vec![&body[..1], &body[1..]],
                4 => vec![&body[..2], &body[2..]],
                5 => vec![&body[..1], &body[1..3], &body[3..]],
                6 => vec![&body[..2], &body[2..4], &body[4..]],
                _ => return None,
            }
        } else {
            return None;
        };
        if parts.is_empty() || parts.len() > 3 || parts.iter().any(|p| p.is_empty() || p.len() > 2) {
            return None;
        }
        let n: Vec<u32> = parts.iter().map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let (mut h, m, s) = (n[0], n.get(1).copied().unwrap_or(0), n.get(2).copied().unwrap_or(0));
        if parts.len() > 1 && parts[1].len() != 2 || m > 59 || s > 59 {
            return None;
        }
        match period {
            Some(p) => {
                if !(1..=12).contains(&h) {
                    return None;
                }
                h = h % 12 + if p { 12 } else { 0 };
            }
            None if h > 23 => return None,
            None => {}
        }
        let s = if self.seconds { s } else { 0 };
        Some(h * 3600 + m * 60 + s)
    }

    /// The times the list offers: every `step` minutes from midnight, between `min` and `max`.
    pub fn times(&self) -> Vec<u32> {
        let step = self.step * 60;
        (0..86_400)
            .step_by(step as usize)
            .filter(|&t| self.min.is_none_or(|m| t >= m) && self.max.is_none_or(|m| t <= m))
            .collect()
    }

    /// The field's own issues, after the app's: a time it cannot read, a time out of bounds.
    pub fn all_issues(&self, state: &TimeState) -> Vec<Issue> {
        let mut out = self.frame.issues.clone();
        if state.unreadable {
            let sample = self.write(self.value.unwrap_or(14 * 3600 + 30 * 60), false);
            out.push(
                Issue::critical(self.words.unreadable.clone()).detail(self.words.example.replace("{sample}", &sample)),
            );
        } else if let Some(v) = self.value {
            if let Some(m) = self.min.filter(|&m| v < m) {
                let b = self.write(m, self.seconds);
                out.push(
                    Issue::critical(self.words.under.replace("{min}", &b))
                        .action(self.words.r#use.replace("{bound}", &b)),
                );
            } else if let Some(m) = self.max.filter(|&m| v > m) {
                let b = self.write(m, self.seconds);
                out.push(
                    Issue::critical(self.words.over.replace("{max}", &b))
                        .action(self.words.r#use.replace("{bound}", &b)),
                );
            }
        }
        out
    }

    /// The stops Tab makes, in order: the input, Clear, the pick, the mark.
    pub fn stops(&self, state: &TimeState) -> Vec<TimeFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        let mut out = vec![TimeFocus::Input];
        if self.has_clear(state) {
            out.push(TimeFocus::Clear);
        }
        if self.changeable() {
            out.push(TimeFocus::Pick);
        }
        if !self.all_issues(state).is_empty() {
            out.push(TimeFocus::Mark);
        }
        out
    }

    /// The rows it takes at `width` columns; the list is a layer and takes none.
    pub fn height(&self, width: u16) -> u16 {
        self.frame.head_rows(width) + 1 + self.frame.foot_rows(width)
    }

    /// What the status line says: the list's focused time, a frame button's word, else the issues.
    pub fn tip(&self, state: &TimeState) -> Option<String> {
        if state.open {
            let times = self.times();
            return times
                .get(state.highlight)
                .map(|&t| format!("{}, {}", self.words.pick, self.write(t, false)));
        }
        match state.focus {
            TimeFocus::None => None,
            TimeFocus::Clear => Some(self.words.clear.clone()),
            TimeFocus::Pick => Some(self.words.pick.clone()),
            _ => self.frame.said(&self.all_issues(state)),
        }
    }

    /// What the input shows: what is typed, else the value as written.
    pub fn shown(&self, state: &TimeState) -> String {
        match &state.typed {
            Some(t) => t.value().to_string(),
            None => self.value.map_or(String::new(), |v| self.write(v, self.seconds)),
        }
    }

    /// Read what is typed, as on leaving the field or Enter: a time is written in the field's
    /// clock and kept; empty text empties the value; anything else is said by the issue mark.
    pub fn leave(&self, state: &mut TimeState) -> TimeEvent {
        let Some(typed) = state.typed.as_ref().map(|t| t.value().to_string()) else {
            return TimeEvent::Ignored;
        };
        if typed.trim().is_empty() {
            state.typed = None;
            state.unreadable = false;
            return if self.value.is_some() {
                TimeEvent::ValueChange(None)
            } else {
                TimeEvent::Ignored
            };
        }
        match self.read(&typed) {
            Some(t) => {
                state.typed = None;
                state.unreadable = false;
                TimeEvent::ValueChange(Some(value_of(t, self.seconds)))
            }
            None => {
                state.unreadable = true;
                TimeEvent::Unreadable
            }
        }
    }

    fn open(&self, state: &mut TimeState) -> TimeEvent {
        let times = self.times();
        if times.is_empty() {
            return TimeEvent::Ignored;
        }
        state.open = true;
        let at = self.value.unwrap_or(0);
        state.highlight = times.iter().position(|&t| t >= at).unwrap_or(times.len() - 1);
        state.top = state.highlight.saturating_sub(LIST_ROWS as usize / 2);
        TimeEvent::Opened
    }

    /// Answer a key: the open list's first, else the focused stop's.
    pub fn handle(&self, state: &mut TimeState, key: KeyPress) -> TimeEvent {
        if self.frame.disabled || key.alt {
            return TimeEvent::Ignored;
        }
        if state.open {
            return self.handle_list(state, key);
        }
        if state.issue_open && key.is(Key::Escape) {
            state.issue_open = false;
            return TimeEvent::IssuesClosed;
        }
        let stops = self.stops(state);
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab if !key.ctrl => {
                return match at {
                    Some(k) if k + 1 < stops.len() => {
                        state.focus = stops[k + 1];
                        TimeEvent::Moved
                    }
                    _ => TimeEvent::Ignored,
                };
            }
            Key::BackTab => {
                return match at {
                    Some(k) if k > 0 => {
                        state.focus = stops[k - 1];
                        TimeEvent::Moved
                    }
                    _ => TimeEvent::Ignored,
                };
            }
            _ if key.ctrl => return TimeEvent::Ignored,
            _ => {}
        }
        match state.focus {
            TimeFocus::Input => match key.key {
                Key::Enter => self.leave(state),
                Key::Down if self.changeable() => self.open(state),
                _ => {
                    let shown = self.shown(state);
                    let input = state.typed.get_or_insert_with(|| LineInput::new(shown));
                    match input.key(key, self.changeable()) {
                        LineEdit::Edited => {
                            state.unreadable = false;
                            TimeEvent::Edited
                        }
                        LineEdit::Moved => TimeEvent::Moved,
                        LineEdit::Ignored => TimeEvent::Ignored,
                    }
                }
            },
            focus if key.is_press() => self.press(state, focus),
            _ => TimeEvent::Ignored,
        }
    }

    fn press(&self, state: &mut TimeState, on: TimeFocus) -> TimeEvent {
        match on {
            TimeFocus::Clear if self.has_clear(state) => {
                state.typed = None;
                state.unreadable = false;
                state.focus = TimeFocus::Input;
                TimeEvent::ValueChange(None)
            }
            TimeFocus::Pick if self.changeable() => self.open(state),
            TimeFocus::Mark => {
                state.issue_open = !state.issue_open;
                if state.issue_open {
                    TimeEvent::IssuesOpened
                } else {
                    TimeEvent::IssuesClosed
                }
            }
            _ => TimeEvent::Ignored,
        }
    }

    fn pick(&self, state: &mut TimeState, k: usize) -> TimeEvent {
        let times = self.times();
        let Some(&t) = times.get(k) else {
            return TimeEvent::Ignored;
        };
        state.open = false;
        state.typed = None;
        state.unreadable = false;
        state.focus = TimeFocus::Pick;
        // A picked time takes :00 when the field takes seconds.
        TimeEvent::ValueChange(Some(value_of(t - t % 60, self.seconds)))
    }

    fn handle_list(&self, state: &mut TimeState, key: KeyPress) -> TimeEvent {
        let n = self.times().len();
        if n == 0 || key.ctrl {
            return TimeEvent::Ignored;
        }
        let page = LIST_ROWS as usize;
        let to = match key.key {
            Key::Down => (state.highlight + 1).min(n - 1),
            Key::Up => state.highlight.saturating_sub(1),
            Key::Home => 0,
            Key::End => n - 1,
            Key::PageDown => (state.highlight + page).min(n - 1),
            Key::PageUp => state.highlight.saturating_sub(page),
            Key::Escape => {
                state.open = false;
                state.focus = TimeFocus::Pick;
                return TimeEvent::Closed;
            }
            _ if key.is_press() => return self.pick(state, state.highlight),
            _ => return TimeEvent::Ignored,
        };
        state.highlight = to;
        TimeEvent::Marked
    }

    /// Text pasted at the input's cursor.
    pub fn paste(&self, state: &mut TimeState, text: &str) -> TimeEvent {
        if !self.changeable() || state.focus != TimeFocus::Input {
            return TimeEvent::Ignored;
        }
        let shown = self.shown(state);
        let input = state.typed.get_or_insert_with(|| LineInput::new(shown));
        if input.paste(text) {
            state.unreadable = false;
            TimeEvent::Edited
        } else {
            TimeEvent::Ignored
        }
    }

    /// A pointer event, the field drawn last frame in a window of `window`: a press on a frame
    /// button presses it, on the control focuses the input, on a time in the list picks it; a move
    /// marks what is under it.
    pub fn pointer(&self, state: &mut TimeState, window: Rect, p: Pointer) -> TimeEvent {
        if self.frame.disabled {
            return TimeEvent::Ignored;
        }
        if let Some(list) = self.list(state) {
            let inner = list.rows_area(window);
            if inner.contains(p.at) {
                let k = list.top + (p.at.y - inner.y) as usize;
                return match p.kind {
                    PointerKind::Move if state.hover_row != Some(k) => {
                        state.hover_row = Some(k);
                        TimeEvent::Hovered
                    }
                    PointerKind::Press => self.pick(state, k),
                    _ => TimeEvent::Ignored,
                };
            }
            if p.kind == PointerKind::Press {
                state.open = false;
                return TimeEvent::Closed;
            }
        }
        let under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                TimeEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(TimeFocus::Input) | None if state.control_at.is_some_and(|r| r.contains(p.at)) => {
                    state.focus = TimeFocus::Input;
                    TimeEvent::Moved
                }
                Some(s) => {
                    state.focus = s;
                    self.press(state, s)
                }
                None => TimeEvent::Ignored,
            },
            _ => TimeEvent::Ignored,
        }
    }

    /// The list, while it is open: draw it after everything else.
    pub fn list<'f>(&'f self, state: &TimeState) -> Option<TimeList<'f, 'a>> {
        let anchor = state.control_at?;
        if !state.open {
            return None;
        }
        let times = self.times();
        let n = times.len();
        let rows = (LIST_ROWS as usize).min(n);
        let mut top = state.top.min(n.saturating_sub(rows));
        if state.highlight < top {
            top = state.highlight;
        } else if state.highlight >= top + rows {
            top = state.highlight + 1 - rows;
        }
        Some(TimeList {
            field: self,
            times,
            highlight: state.highlight,
            hover: state.hover_row,
            top,
            anchor,
        })
    }
}

impl StatefulWidget for &TimeField<'_> {
    type State = TimeState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut TimeState) {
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
        let focus = state.focus == TimeFocus::Input && !frame.disabled;
        let st = field_frame::control_state(frame.disabled, worst, focus);
        let c = field_frame::control_colors(look, "time-field", "control", st);
        let row = Rect::new(area.x, y, area.width, 1);
        state.control_at = Some(row);
        let base = field_frame::draw_control(look, buf, row, c);
        let body = TextRole::Body.style(look).patch(base);

        let mut end = row.right() - 1;
        if let Some(w) = worst {
            let r = field_frame::draw_mark(look, buf, row, w, c.ground, state.focus == TimeFocus::Mark);
            state.areas.push((TimeFocus::Mark, r));
            end = r.x;
        }
        let button = |s: &TimeState, f: TimeFocus, open: bool| {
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
            let look_of = button(state, TimeFocus::Pick, state.open);
            field_frame::draw_frame_button(
                look,
                buf,
                x,
                y,
                field_frame::icon(look, "clock"),
                |s| format!("time-field.base.{s}.pick"),
                c.ground,
                look_of,
            );
            state.areas.push((TimeFocus::Pick, Rect::new(x, y, 1, 1)));
            end = x - 1;
        }
        if self.has_clear(state) {
            let x = end - 1;
            let look_of = button(state, TimeFocus::Clear, false);
            field_frame::draw_frame_button(
                look,
                buf,
                x,
                y,
                glyphs.close,
                |s| format!("time-field.base.{s}.clear"),
                c.ground,
                look_of,
            );
            state.areas.push((TimeFocus::Clear, Rect::new(x, y, 1, 1)));
            end = x - 1;
        }
        if let Some(zone) = &self.zone {
            let zw = text::width(zone) as u16;
            if end > row.x + 4 + zw {
                let zx = end - zw;
                let ink = if frame.disabled {
                    c.ink
                } else {
                    look.paint("time-field.base.rest.zone", "ink").unwrap_or(c.quiet)
                };
                buf.set_string(zx, y, zone, TextRole::Help.style(look).patch(base).fg(t(ink)));
                end = zx - 1;
            }
        }
        let start = row.x + 1;
        let room = end.saturating_sub(start) as usize;
        state
            .areas
            .push((TimeFocus::Input, Rect::new(start, y, room as u16, 1)));
        let shown = self.shown(state);
        if shown.is_empty() {
            let p = self
                .placeholder
                .clone()
                .unwrap_or_else(|| match (self.clock, self.seconds) {
                    (Clock::H24, false) => "hh:mm".into(),
                    (Clock::H24, true) => "hh:mm:ss".into(),
                    (Clock::H12, false) => format!("h:mm {}", self.words.am),
                    (Clock::H12, true) => format!("h:mm:ss {}", self.words.am),
                });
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

/// The open list of times: a box under the control. Drawn last, over what lies below.
#[derive(Debug, Clone)]
pub struct TimeList<'f, 'a> {
    field: &'f TimeField<'a>,
    times: Vec<u32>,
    highlight: usize,
    hover: Option<usize>,
    top: usize,
    anchor: Rect,
}

impl TimeList<'_, '_> {
    /// Where it lands in a window of `window`.
    pub fn area(&self, window: Rect) -> Rect {
        let rows = (LIST_ROWS as usize).min(self.times.len()) as u16;
        let w = crate::cells::cols(128.0) + 2;
        field_frame::place_under(self.anchor, window, w, rows + 2)
    }

    fn rows_area(&self, window: Rect) -> Rect {
        let a = self.area(window);
        Rect::new(a.x + 1, a.y + 1, a.width.saturating_sub(2), a.height.saturating_sub(2))
    }

    /// The first time in view, by its place.
    pub fn top(&self) -> usize {
        self.top
    }
}

impl Widget for TimeList<'_, '_> {
    fn render(self, window: Rect, buf: &mut Buffer) {
        let window = window.intersection(buf.area);
        let area = self.area(window).intersection(window);
        if area.width < 6 || area.height < 3 {
            return;
        }
        let field = self.field;
        let look = field.frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let key = "time-field.base.rest.list";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("popover"));
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border"));
        let ink = look
            .paint(key, "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let inner = field_frame::draw_box(look, buf, area, ground, edge, "radius-surface");
        let bare = look.depth() == Depth::None;
        let ring = look
            .ring("time-field.base.timeFocus.time", "ring")
            .unwrap_or_else(|| look.color("ring"));
        for (row, k) in (self.top..self.times.len()).enumerate() {
            let y = inner.y + row as u16;
            if y >= inner.bottom() {
                break;
            }
            let tt = self.times[k];
            let chosen = field.value.is_some_and(|v| v - v % 60 == tt);
            let g = if chosen {
                look.paint("time-field.base.chosen.time", "ground").unwrap_or(ground)
            } else if self.hover == Some(k) {
                look.paint("time-field.base.hover.time", "ground").unwrap_or(ground)
            } else {
                ground
            };
            let role = if chosen { TextRole::Label } else { TextRole::Body };
            let mut style = role.style(look).bg(t(g)).fg(t(ink));
            if chosen && bare {
                style = style.add_modifier(Modifier::REVERSED);
            }
            buf.set_style(Rect::new(inner.x, y, inner.width, 1), style);
            let words = field.write(tt, false);
            buf.set_stringn(inner.x + 1, y, words, inner.width.saturating_sub(2) as usize, style);
            if k == self.highlight {
                buf[(inner.x, y)]
                    .set_symbol(glyphs.focus_mark)
                    .set_style(Style::new().bg(t(g)).fg(t(ring)));
            }
        }
    }
}
