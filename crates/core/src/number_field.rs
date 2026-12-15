//! NumberField, from sokkel-design `parts/number-field`.
//!
//! A number typed in, written in one format with its unit before or after it, stepped by the
//! arrow keys or a stepper, and scrubbed by a drag on its label. What is typed is read at once:
//! text that reads is the value, text that does not keeps the value as it was and is said once
//! the field is left ([`NumberField::leave`], Tab or Enter), when what reads is written again in
//! the field's format. A number outside `min` and `max` is kept and said, with an action that puts
//! in the bound. The label, help and issue mark are the text field's; `bare` draws the control
//! alone, for a property row or a table cell that names it, its own issue then going to the app
//! alone ([`NumberField::own_issue`]).
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c43):
//!
//! - The label and the control are one row each at every size (`xs`, `sm` and `md` differ in px
//!   alone). The control is the text field's: the prefix and a column, the number, then the suffix
//!   a column before the buttons, both in `muted-foreground`; with `stepper` the minus and the plus
//!   at the control's end, a column each with a column before it, as the time field's frame
//!   buttons stand, shut (faded, no press) at the bound they reach. They are never stops; their
//!   words are said in the status line while the pointer is on them.
//! - `scrub`: the label is the handle, underlined while it scrubs. A press on it and a drag
//!   sideways moves the number a step a column (a pixel is under a column); the drag starts once
//!   the pointer leaves the column it pressed, so a press and a release in place focuses the
//!   input. A pointer carries no Shift in a terminal, so the tenth of a step is not reached by the
//!   pointer. Drawn bare in a property row, the row's label is the handle
//!   ([`NumberState::handle`]).
//! - The issue mark's action (`Use {bound}`) is Enter on the mark while its popover is open;
//!   Space opens and closes it.
//! - `mono` draws as the rest do: a terminal has one face.

use crate::button::Tip;
use crate::field_frame::{self, ButtonLook, Frame, LineEdit, LineInput};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, Plural, TextRole};
use crate::text_field::{FieldWords, Issue, IssuePopover, RequiredMark};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use ratatui::widgets::StatefulWidget;
use std::fmt;
use std::sync::Arc;

/// A field's size: its height, inset and text on the web; one row in cells at each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldSize {
    Xs,
    Sm,
    #[default]
    Md,
}

/// The words a number field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberWords {
    pub unreadable: String,
    pub whole: String,
    /// More decimals than `places` (`numberField.places`), the count written in.
    pub places: Plural,
    /// `{sample}` written in.
    pub example: String,
    /// `{min}` written in.
    pub under: String,
    /// `{max}` written in.
    pub over: String,
    /// `{bound}` written in.
    pub r#use: String,
    pub increase: String,
    pub decrease: String,
}

impl Default for NumberWords {
    fn default() -> NumberWords {
        NumberWords {
            unreadable: "Enter a number".into(),
            whole: "Enter a whole number".into(),
            places: Plural::new("Enter at most {count} decimal", "Enter at most {count} decimals"),
            example: "As in {sample}.".into(),
            under: "Enter {min} or more".into(),
            over: "Enter {max} or less".into(),
            r#use: "Use {bound}".into(),
            increase: "Increase".into(),
            decrease: "Decrease".into(),
        }
    }
}

impl NumberWords {
    /// A word by its message id's key (`numberField.unreadable` is `unreadable`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("numberField.").unwrap_or(id) {
            "unreadable" => &self.unreadable,
            "whole" => &self.whole,
            "places" => &self.places.other,
            "example" => &self.example,
            "under" => &self.under,
            "over" => &self.over,
            "use" => &self.r#use,
            "increase" => &self.increase,
            "decrease" => &self.decrease,
            _ => return None,
        })
    }
}

/// The number typed in `text`, or none where it is not a finite one: digits with an optional sign,
/// a point before the decimals and an exponent (`1e-7`). Spaces and underscores between the digits
/// are dropped, and a leading minus sign (U+2212) reads as a hyphen.
pub fn read_number(text: &str) -> Option<f64> {
    let typed: String = text.chars().filter(|c| !c.is_whitespace() && *c != '_').collect();
    let typed = match typed.strip_prefix('\u{2212}') {
        Some(rest) => format!("-{rest}"),
        None => typed,
    };
    let body = typed.strip_prefix(['+', '-']).unwrap_or(&typed);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (mantissa, None),
    };
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    let ok_mantissa =
        digits(whole) && fraction.is_none_or(digits) && (!whole.is_empty() || fraction.is_some_and(|f| !f.is_empty()));
    let ok_exponent = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    if !ok_mantissa || !ok_exponent {
        return None;
    }
    typed.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A number written plainly, with a point before its decimals and no digit groups.
pub fn write_number(value: f64) -> String {
    format!("{value}")
}

fn decimals(value: f64) -> usize {
    let w = write_number(value);
    w.find('.').map_or(0, |p| w.len() - p - 1)
}

/// A number kept within `min` and `max`, either of which may be missing.
pub fn clamp_number(value: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    value
        .max(min.unwrap_or(f64::NEG_INFINITY))
        .min(max.unwrap_or(f64::INFINITY))
}

/// The number `by` steps of `step` from `value`, on the grid of steps from `min` (or 0), kept
/// within the bounds. A value between two steps moves to the next one in that direction; no
/// value starts from 0.
pub fn step_number(value: Option<f64>, by: i64, step: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    let Some(value) = value else {
        return clamp_number(0.0, min, max);
    };
    let origin = min.unwrap_or(0.0);
    let at = (value - origin) / step;
    let near = at.round();
    let steps = if (at - near).abs() < 1e-9 {
        near + by as f64
    } else if by > 0 {
        at.floor() + by as f64
    } else {
        at.ceil() + by as f64
    };
    let places = decimals(step).max(decimals(origin)) as i32;
    let scale = 10f64.powi(places);
    let raw = origin + steps * step;
    clamp_number((raw * scale).round() / scale, min, max)
}

type Writer = Arc<dyn Fn(f64) -> String + Send + Sync>;
type Reader = Arc<dyn Fn(&str) -> Option<f64> + Send + Sync>;

/// How a number field writes its value and reads back what is typed.
#[derive(Clone)]
pub struct NumberFormat {
    format: Writer,
    parse: Reader,
}

impl NumberFormat {
    /// Plain digits with a point: [`write_number`] and [`read_number`].
    pub fn plain() -> NumberFormat {
        NumberFormat::new(write_number, read_number)
    }

    /// The app's own: `parse` reads what `format` writes.
    pub fn new(
        format: impl Fn(f64) -> String + Send + Sync + 'static,
        parse: impl Fn(&str) -> Option<f64> + Send + Sync + 'static,
    ) -> NumberFormat {
        NumberFormat {
            format: Arc::new(format),
            parse: Arc::new(parse),
        }
    }

    pub fn write(&self, value: f64) -> String {
        (self.format)(value)
    }

    pub fn read(&self, text: &str) -> Option<f64> {
        (self.parse)(text)
    }
}

impl Default for NumberFormat {
    fn default() -> NumberFormat {
        NumberFormat::plain()
    }
}

impl fmt::Debug for NumberFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NumberFormat")
    }
}

/// Where the field takes focus and presses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumberFocus {
    #[default]
    None,
    Input,
    /// The issue mark, the stop after the input while an issue shows.
    Mark,
}

/// A place the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberHit {
    Input,
    Decrease,
    Increase,
    Mark,
    /// The scrub handle: the label, or a property row's.
    Handle,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumberEvent {
    /// Not the field's; the app may answer it (Tab past the last stop).
    Ignored,
    Moved,
    Hovered,
    /// What is typed changed and reads as no new value.
    Edited,
    /// The value to keep (`onValueChange`): typed, stepped, scrubbed or the bound put in.
    ValueChange(Option<f64>),
    /// The field was left with text that is no number: its own issue shows.
    Unreadable,
    /// A drag on the handle began.
    ScrubStarted,
    IssuesOpened,
    IssuesClosed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Scrub {
    from: u16,
    value: Option<f64>,
    moved: bool,
}

/// What is typed, the focus and the pointer: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct NumberState {
    typed: Option<LineInput>,
    pub focus: NumberFocus,
    pub hover: Option<NumberHit>,
    pub issue_open: bool,
    /// The value last seen, to tell one given from outside.
    basis: Option<Option<f64>>,
    /// Whether the field's own problem is said now.
    told: bool,
    scrub: Option<Scrub>,
    handle: Option<Rect>,
    cursor_at: Option<Position>,
    control_at: Option<Rect>,
    areas: Vec<(NumberHit, Rect)>,
}

impl NumberState {
    pub fn new() -> NumberState {
        NumberState::default()
    }

    pub fn focused(mut self, focus: NumberFocus) -> NumberState {
        self.focus = focus;
        self
    }

    /// Text typed into the input, not yet written again.
    pub fn set_typed(&mut self, text: impl Into<String>) {
        self.typed = Some(LineInput::new(text));
    }

    pub fn typed(&self) -> Option<&str> {
        self.typed.as_ref().map(LineInput::value)
    }

    /// The scrub handle a property row gives a bare field: its label's cells.
    pub fn handle(&mut self, area: Option<Rect>) {
        self.handle = area;
    }

    pub fn handle_area(&self) -> Option<Rect> {
        self.handle
    }

    /// Whether the handle is pressed: a drag on it may follow.
    pub fn scrub_active(&self) -> bool {
        self.scrub.is_some()
    }

    /// Whether a drag on the handle is under way.
    pub fn is_scrubbing(&self) -> bool {
        self.scrub.is_some_and(|s| s.moved)
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// Where the control was drawn.
    pub fn control_area(&self) -> Option<Rect> {
        self.control_at
    }

    /// Where the issue mark was drawn, while it shows.
    pub fn mark_area(&self) -> Option<Rect> {
        self.areas.iter().find(|(h, _)| *h == NumberHit::Mark).map(|&(_, r)| r)
    }

    pub fn areas(&self) -> &[(NumberHit, Rect)] {
        &self.areas
    }

    fn hit(&self, at: Position) -> Option<NumberHit> {
        if self.handle.is_some_and(|h| h.contains(at)) {
            return Some(NumberHit::Handle);
        }
        self.areas.iter().find(|(_, r)| r.contains(at)).map(|&(h, _)| h)
    }
}

/// A number field. Build it each frame with the app's value; draw it with its [`NumberState`].
#[derive(Debug, Clone)]
pub struct NumberField<'a> {
    frame: Frame<'a>,
    value: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    step: f64,
    integer: bool,
    stepper: bool,
    prefix: Option<String>,
    suffix: Option<String>,
    format: NumberFormat,
    mono: bool,
    scrub: bool,
    size: FieldSize,
    placeholder: Option<String>,
    bare: bool,
    read_only: bool,
    /// Drawn after a tag that squares its start: no start edge (a vector field's axis).
    joined: bool,
    /// Emptied text keeps the number, written again once left (a vector field's axis).
    keep_on_empty: bool,
    /// The most decimals a number may have (`places`); 0 is whole numbers.
    places: Option<u32>,
    /// How a bound is written in the words that say it, when not as the input writes it (a sum
    /// with its currency's mark, parts/money-field).
    bound_words: Option<NumberFormat>,
    /// The part whose paints the control and the prefix and suffix take: `number-field`, or a
    /// part built over it (`money-field`, whose prefix and suffix are its `mark`).
    paints: (&'static str, Option<&'static str>),
    words: NumberWords,
}

impl<'a> NumberField<'a> {
    pub fn new(look: &'a Look, label: impl Into<String>, value: Option<f64>) -> NumberField<'a> {
        NumberField {
            frame: Frame::new(look, label),
            value,
            min: None,
            max: None,
            step: 1.0,
            integer: false,
            stepper: false,
            prefix: None,
            suffix: None,
            format: NumberFormat::plain(),
            mono: false,
            scrub: false,
            size: FieldSize::Md,
            placeholder: None,
            bare: false,
            read_only: false,
            joined: false,
            keep_on_empty: false,
            places: None,
            bound_words: None,
            paints: ("number-field", None),
            words: NumberWords::default(),
        }
    }

    pub fn min(mut self, min: f64) -> Self {
        self.min = Some(min);
        self
    }

    pub fn max(mut self, max: f64) -> Self {
        self.max = Some(max);
        self
    }

    /// How far a key, the stepper and a column of scrub move the number; 1 by default.
    pub fn step(mut self, step: f64) -> Self {
        if step > 0.0 {
            self.step = step;
        }
        self
    }

    /// Whole numbers only: a fraction typed is said and not taken.
    pub fn integer(mut self, on: bool) -> Self {
        self.integer = on;
        self
    }

    /// At most `places` decimals: a number with more is said (`places`, or `whole` at 0) and not
    /// taken.
    pub fn places(mut self, places: u32) -> Self {
        self.places = Some(places);
        self
    }

    /// How a bound is written where the words say it (`under`, `over`, `use`): a sum with its
    /// currency's mark (parts/money-field). As the input writes it by default.
    pub fn bound_words(mut self, write: impl Fn(f64) -> String + Send + Sync + 'static) -> Self {
        self.bound_words = Some(NumberFormat::new(write, |_| None));
        self
    }

    /// The minus and plus buttons at the control's end.
    pub fn stepper(mut self, on: bool) -> Self {
        self.stepper = on;
        self
    }

    pub fn prefix(mut self, words: impl Into<String>) -> Self {
        self.prefix = Some(words.into());
        self
    }

    pub fn suffix(mut self, words: impl Into<String>) -> Self {
        self.suffix = Some(words.into());
        self
    }

    pub fn format(mut self, format: NumberFormat) -> Self {
        self.format = format;
        self
    }

    /// The code face on the web; a terminal has one face.
    pub fn mono(mut self, on: bool) -> Self {
        self.mono = on;
        self
    }

    /// A drag sideways on the label (or a property row's) moves the number.
    pub fn scrub(mut self, on: bool) -> Self {
        self.scrub = on;
        self
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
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

    /// The control alone: no label and no issue mark; the app's issues edge it.
    pub fn bare(mut self, on: bool) -> Self {
        self.bare = on;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.frame.disabled = on;
        self
    }

    /// Shows the number with no buttons and no scrub; still a stop.
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    /// No start edge: the control joins what stands before it (a vector field's tag).
    pub fn joined(mut self, on: bool) -> Self {
        self.joined = on;
        self
    }

    /// Emptied text keeps the number, written again once the field is left: a number that
    /// cannot be none (a vector field's axis).
    pub fn keep_on_empty(mut self, on: bool) -> Self {
        self.keep_on_empty = on;
        self
    }

    pub fn words(mut self, words: NumberWords) -> Self {
        self.words = words;
        self
    }

    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.frame.words = words;
        self
    }

    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// The part whose paints the control takes, and the piece its prefix and suffix take (a part
    /// built over this one: `money-field` and its `mark`).
    pub(crate) fn paints_of(mut self, part: &'static str, mark: Option<&'static str>) -> Self {
        self.paints = (part, mark);
        self
    }

    /// The value, given after the field is built (a field built over this one, parts/money-field).
    pub(crate) fn with_value(mut self, value: Option<f64>) -> Self {
        self.value = value;
        self
    }

    pub fn label(&self) -> &str {
        &self.frame.label
    }

    pub fn get_size(&self) -> FieldSize {
        self.size
    }

    pub fn is_bare(&self) -> bool {
        self.bare
    }

    fn changeable(&self) -> bool {
        !self.read_only && !self.frame.disabled
    }

    /// Whether the label scrubs now: `scrub`, and the field can be changed.
    pub fn scrubs(&self) -> bool {
        self.scrub && self.changeable()
    }

    /// What is typed read as a number: none where it is none, or a fraction in an integer field.
    pub fn read(&self, typed: &str) -> Option<f64> {
        self.format.read(typed.trim()).filter(|&v| self.fits(v))
    }

    fn whole_only(&self) -> bool {
        self.integer || self.places == Some(0)
    }

    /// Whether a number has no more decimals than the field takes.
    fn fits(&self, value: f64) -> bool {
        if self.whole_only() {
            return value.fract() == 0.0;
        }
        match self.places {
            Some(p) => {
                let moved = value * 10f64.powi(p as i32);
                (moved - moved.round()).abs() <= moved.abs().max(1.0) * 1e-9
            }
            None => true,
        }
    }

    /// A number as the field writes it.
    pub fn write(&self, value: f64) -> String {
        self.format.write(value)
    }

    fn unreadable(&self, state: &NumberState) -> bool {
        state
            .typed
            .as_ref()
            .is_some_and(|t| !t.value().trim().is_empty() && self.read(t.value()).is_none())
    }

    fn bound(&self) -> Option<f64> {
        let v = self.value?;
        self.min.filter(|&m| v < m).or(self.max.filter(|&m| v > m))
    }

    /// What the field finds wrong itself (`onIssueChange`): text that is no number, or a number
    /// out of its bounds with the action that puts in the bound. Told whether it is said or not.
    pub fn own_issue(&self, state: &NumberState) -> Option<Issue> {
        if self.unreadable(state) {
            let typed = state.typed().unwrap_or("").trim();
            let words = if self.format.read(typed).is_none() {
                self.words.unreadable.clone()
            } else if self.whole_only() {
                self.words.whole.clone()
            } else {
                self.words.places.say(self.places.unwrap_or(0) as usize)
            };
            let sample = self.write(if self.whole_only() { 1250.0 } else { 1250.5 });
            return Some(Issue::critical(words).detail(self.words.example.replace("{sample}", &sample)));
        }
        let b = self.bound()?;
        let w = match &self.bound_words {
            Some(f) => f.write(b),
            None => self.write(b),
        };
        let text = if self.min == Some(b) {
            self.words.under.replace("{min}", &w)
        } else {
            self.words.over.replace("{max}", &w)
        };
        Some(Issue::critical(text).action(self.words.r#use.replace("{bound}", &w)))
    }

    fn sync(&self, state: &mut NumberState) {
        if state.basis != Some(self.value) {
            // A value given from outside drops what was typed; on the first sight there is none to
            // drop but what the app typed in itself (set_typed).
            if state.basis.is_some() {
                state.typed = None;
            }
            state.basis = Some(self.value);
            state.told = true;
        }
        if self.unreadable(state) || self.bound().is_some() {
            return;
        }
        state.told = false;
    }

    /// Every issue the mark says: the field's own once said (never while bare), then the app's.
    pub fn all_issues(&self, state: &NumberState) -> Vec<Issue> {
        let mut out = Vec::new();
        if !self.bare && state.told {
            out.extend(self.own_issue(state));
        }
        out.extend(self.frame.issues.iter().cloned());
        out
    }

    /// The stops Tab makes: the input, then the mark while an issue shows.
    pub fn stops(&self, state: &NumberState) -> Vec<NumberFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        let mut out = vec![NumberFocus::Input];
        if !self.bare && !self.all_issues(state).is_empty() {
            out.push(NumberFocus::Mark);
        }
        out
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        if self.bare {
            1
        } else {
            self.frame.head_rows(width) + 1 + self.frame.foot_rows(width)
        }
    }

    /// What the input shows: what is typed, else the value as written.
    pub fn shown(&self, state: &NumberState) -> String {
        match &state.typed {
            Some(t) => t.value().to_string(),
            None => self.value.map_or(String::new(), |v| self.write(v)),
        }
    }

    /// What the status line says: a stepper button's word under the pointer, else the issues
    /// while a stop has focus.
    pub fn tip(&self, state: &NumberState) -> Option<Tip> {
        match state.hover {
            Some(NumberHit::Decrease) => {
                return Some(Tip {
                    words: self.words.decrease.clone(),
                    shortcut: Some("Down".into()),
                });
            }
            Some(NumberHit::Increase) => {
                return Some(Tip {
                    words: self.words.increase.clone(),
                    shortcut: Some("Up".into()),
                });
            }
            _ => {}
        }
        if state.focus == NumberFocus::None {
            return None;
        }
        self.frame
            .said(&self.all_issues(state))
            .map(|words| Tip { words, shortcut: None })
    }

    /// The number `steps` steps away, kept within the bounds, as the value: what a key, a stepper
    /// button and the scrub put in.
    pub fn step_by(&self, state: &mut NumberState, steps: i64) -> NumberEvent {
        if !self.changeable() {
            return NumberEvent::Ignored;
        }
        let from = state
            .typed
            .as_ref()
            .map_or(self.value, |t| self.read(t.value()).or(self.value));
        let next = step_number(from, steps, self.step, self.min, self.max);
        self.set(state, Some(next))
    }

    fn set(&self, state: &mut NumberState, value: Option<f64>) -> NumberEvent {
        state.typed = None;
        state.told = true;
        state.basis = Some(value);
        if value == self.value {
            NumberEvent::Moved
        } else {
            NumberEvent::ValueChange(value)
        }
    }

    /// The issue's action: the bound the number passed put in.
    pub fn use_bound(&self, state: &mut NumberState) -> NumberEvent {
        match self.bound() {
            Some(b) if self.changeable() => {
                state.issue_open = false;
                self.set(state, Some(b))
            }
            _ => NumberEvent::Ignored,
        }
    }

    /// The field left (focus gone, Tab, Enter): what reads is written again in the field's format,
    /// and a problem is said from now on.
    pub fn leave(&self, state: &mut NumberState) -> NumberEvent {
        state.told = true;
        let Some(typed) = state.typed.as_ref().map(|t| t.value().to_string()) else {
            return NumberEvent::Ignored;
        };
        if typed.trim().is_empty() {
            state.typed = None;
            return NumberEvent::Ignored;
        }
        match self.read(&typed) {
            Some(_) => {
                state.typed = None;
                NumberEvent::Ignored
            }
            None => NumberEvent::Unreadable,
        }
    }

    /// Answer a key on the focused stop.
    pub fn handle(&self, state: &mut NumberState, key: KeyPress) -> NumberEvent {
        self.sync(state);
        if self.frame.disabled || key.alt {
            return NumberEvent::Ignored;
        }
        if state.issue_open && key.is(Key::Escape) {
            state.issue_open = false;
            return NumberEvent::IssuesClosed;
        }
        let stops = self.stops(state);
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab if !key.ctrl => {
                if state.focus == NumberFocus::Input && self.leave(state) == NumberEvent::Unreadable {
                    // The issue shows now: the mark is the next stop.
                    let stops = self.stops(state);
                    if stops.len() > 1 {
                        state.focus = NumberFocus::Mark;
                        return NumberEvent::Unreadable;
                    }
                }
                let stops = self.stops(state);
                return match at {
                    Some(k) if k + 1 < stops.len() => {
                        state.focus = stops[k + 1];
                        NumberEvent::Moved
                    }
                    _ => NumberEvent::Ignored,
                };
            }
            Key::BackTab => {
                if state.focus == NumberFocus::Input {
                    self.leave(state);
                }
                return match at {
                    Some(k) if k > 0 => {
                        state.focus = stops[k - 1];
                        NumberEvent::Moved
                    }
                    _ => NumberEvent::Ignored,
                };
            }
            _ if key.ctrl => return NumberEvent::Ignored,
            _ => {}
        }
        match state.focus {
            NumberFocus::Input => {
                let steps = match key.key {
                    Key::Up => Some(1),
                    Key::Down => Some(-1),
                    Key::PageUp => Some(10),
                    Key::PageDown => Some(-10),
                    _ => None,
                };
                if let Some(s) = steps {
                    let s = if key.shift && matches!(key.key, Key::Up | Key::Down) {
                        s * 10
                    } else {
                        s
                    };
                    return self.step_by(state, s);
                }
                if key.is(Key::Enter) {
                    return self.leave(state);
                }
                self.type_key(state, key)
            }
            NumberFocus::Mark => {
                if key.is(Key::Enter) && state.issue_open && self.bound().is_some() {
                    return self.use_bound(state);
                }
                if key.is_press() {
                    state.issue_open = !state.issue_open;
                    return if state.issue_open {
                        NumberEvent::IssuesOpened
                    } else {
                        NumberEvent::IssuesClosed
                    };
                }
                NumberEvent::Ignored
            }
            NumberFocus::None => NumberEvent::Ignored,
        }
    }

    fn type_key(&self, state: &mut NumberState, key: KeyPress) -> NumberEvent {
        let shown = self.shown(state);
        let input = state.typed.get_or_insert_with(|| LineInput::new(shown));
        match input.key(key, self.changeable()) {
            LineEdit::Edited => self.typed_now(state),
            LineEdit::Moved => NumberEvent::Moved,
            LineEdit::Ignored => NumberEvent::Ignored,
        }
    }

    /// Text typed: the value follows when it reads (none when emptied), and stays when it does not.
    fn typed_now(&self, state: &mut NumberState) -> NumberEvent {
        let typed = state.typed().unwrap_or("").trim().to_string();
        let next = if typed.is_empty() {
            if self.keep_on_empty {
                return NumberEvent::Edited;
            }
            None
        } else {
            match self.read(&typed) {
                Some(v) => Some(v),
                None => return NumberEvent::Edited,
            }
        };
        state.basis = Some(next);
        if next == self.value {
            NumberEvent::Edited
        } else {
            NumberEvent::ValueChange(next)
        }
    }

    /// Text pasted at the input's cursor.
    pub fn paste(&self, state: &mut NumberState, text: &str) -> NumberEvent {
        self.sync(state);
        if !self.changeable() || state.focus != NumberFocus::Input {
            return NumberEvent::Ignored;
        }
        let shown = self.shown(state);
        let input = state.typed.get_or_insert_with(|| LineInput::new(shown));
        if input.paste(text) {
            self.typed_now(state)
        } else {
            NumberEvent::Ignored
        }
    }

    /// A pointer event: a press on the control focuses the input, on a stepper button steps, on
    /// the mark opens its popover; a press and a drag sideways on the handle scrubs.
    pub fn pointer(&self, state: &mut NumberState, p: Pointer) -> NumberEvent {
        self.sync(state);
        if self.frame.disabled {
            return NumberEvent::Ignored;
        }
        let under = state.hit(p.at);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                NumberEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(NumberHit::Handle) if self.scrubs() => {
                    state.scrub = Some(Scrub {
                        from: p.at.x,
                        value: self.value,
                        moved: false,
                    });
                    NumberEvent::ScrubStarted
                }
                Some(NumberHit::Handle) | Some(NumberHit::Input) => {
                    state.focus = NumberFocus::Input;
                    NumberEvent::Moved
                }
                Some(NumberHit::Decrease) => self.step_by(state, -1),
                Some(NumberHit::Increase) => self.step_by(state, 1),
                Some(NumberHit::Mark) => {
                    state.focus = NumberFocus::Mark;
                    state.issue_open = !state.issue_open;
                    if state.issue_open {
                        NumberEvent::IssuesOpened
                    } else {
                        NumberEvent::IssuesClosed
                    }
                }
                None => NumberEvent::Ignored,
            },
            PointerKind::Drag => match state.scrub {
                Some(mut s) => {
                    let by = p.at.x as i64 - s.from as i64;
                    if by == 0 && !s.moved {
                        return NumberEvent::Ignored;
                    }
                    s.moved = true;
                    state.scrub = Some(s);
                    let next = if by == 0 {
                        s.value
                    } else {
                        Some(step_number(s.value, by, self.step, self.min, self.max))
                    };
                    let ev = self.set(state, next);
                    state.scrub = Some(s);
                    ev
                }
                None => NumberEvent::Ignored,
            },
            PointerKind::Release => match state.scrub.take() {
                // A press and a release in place focuses the input; the release that ends a drag
                // does nothing.
                Some(s) if !s.moved => {
                    state.focus = NumberFocus::Input;
                    NumberEvent::Moved
                }
                _ => NumberEvent::Ignored,
            },
            _ => NumberEvent::Ignored,
        }
    }

    /// The issue popover, while it is open: draw it after everything else.
    pub fn popover(&self, state: &NumberState) -> Option<IssuePopover<'static, 'a>> {
        let anchor = state.mark_area()?;
        let issues = self.all_issues(state);
        (state.issue_open && !issues.is_empty()).then(|| IssuePopover::new(self.frame.look, issues, anchor))
    }

    /// The stepper button at a bound it cannot pass.
    fn shut(&self, up: bool) -> bool {
        match (self.value, up) {
            (Some(v), true) => self.max.is_some_and(|m| v >= m),
            (Some(v), false) => self.min.is_some_and(|m| v <= m),
            _ => false,
        }
    }
}

impl StatefulWidget for &NumberField<'_> {
    type State = NumberState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut NumberState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        state.cursor_at = None;
        state.control_at = None;
        if !self.bare {
            state.handle = None;
        }
        self.sync(state);
        if area.width < 6 || area.height == 0 {
            return;
        }
        let frame = &self.frame;
        let look = frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let y = if self.bare {
            area.y
        } else {
            let y = frame.draw_head(buf, area);
            if self.scrubs() {
                let w = (text::width(&frame.label) as u16).min(area.width);
                let handle = Rect::new(area.x, area.y, w, 1);
                for x in handle.x..handle.right() {
                    buf[(x, area.y)].modifier.insert(Modifier::UNDERLINED);
                }
                state.handle = Some(handle);
            }
            y
        };
        if y >= area.bottom() {
            return;
        }
        let issues = self.all_issues(state);
        let worst = Frame::worst_of(&issues);
        let focus = state.focus == NumberFocus::Input && !frame.disabled;
        let st = field_frame::control_state(frame.disabled, worst, focus);
        // A part built over this one without a paint for the state (money-field's invalid+focus)
        // takes the number field's.
        let scheme = match look.scheme() {
            crate::tokens::Scheme::Light => "light",
            crate::tokens::Scheme::Dark => "dark",
        };
        let own = format!("{}.base.{st}.control", self.paints.0);
        let part = if crate::tokens::resolved()["paints"][look.theme()][scheme][own.as_str()].is_object() {
            self.paints.0
        } else {
            "number-field"
        };
        let c = field_frame::control_colors(look, part, "control", st);
        let row = Rect::new(area.x, y, area.width, 1);
        state.control_at = Some(row);
        let base = field_frame::draw_control(look, buf, row, c);
        if self.joined {
            buf[(row.x, y)].set_symbol(" ");
        }
        let body = TextRole::Body.style(look).patch(base);
        let quiet = |piece: &str| {
            let key = format!("{}.base.rest.{}", self.paints.0, self.paints.1.unwrap_or(piece));
            if frame.disabled {
                look.faded(&key, "ink").unwrap_or(c.ink)
            } else {
                look.paint(&key, "ink").unwrap_or(c.quiet)
            }
        };

        let mut end = row.right() - 1;
        if !self.bare
            && let Some(w) = worst
        {
            let r = field_frame::draw_mark(look, buf, row, w, c.ground, state.focus == NumberFocus::Mark);
            state.areas.push((NumberHit::Mark, r));
            end = r.x;
        }
        if self.stepper && self.changeable() {
            for (hit, glyph, up) in [
                (NumberHit::Increase, glyphs.plus, true),
                (NumberHit::Decrease, glyphs.minus, false),
            ] {
                if end < row.x + 6 {
                    break;
                }
                let x = end - 1;
                if self.shut(up) {
                    let ink = look
                        .faded("number-field.base.rest.stepper", "ink")
                        .unwrap_or_else(|| look.color("faint"));
                    buf[(x, y)].set_symbol(glyph).set_style(base.fg(t(ink)));
                } else {
                    let look_of = if state.hover == Some(hit) {
                        ButtonLook::Hover
                    } else {
                        ButtonLook::Rest
                    };
                    field_frame::draw_frame_button(
                        look,
                        buf,
                        x,
                        y,
                        glyph,
                        |s| format!("number-field.base.{s}.stepper"),
                        c.ground,
                        look_of,
                    );
                    state.areas.push((hit, Rect::new(x, y, 1, 1)));
                }
                end = x - 1;
            }
        }
        if let Some(suffix) = &self.suffix {
            let w = text::width(suffix) as u16;
            if end > row.x + 4 + w {
                let x = end - w;
                buf.set_string(x, y, suffix, body.fg(t(quiet("suffix"))));
                end = x - 1;
            }
        }
        let mut start = row.x + 1;
        if let Some(prefix) = &self.prefix {
            let w = text::width(prefix) as u16;
            if start + w + 2 < end {
                buf.set_string(start, y, prefix, body.fg(t(quiet("prefix"))));
                start += w + 1;
            }
        }
        let room = end.saturating_sub(start) as usize;
        state
            .areas
            .push((NumberHit::Input, Rect::new(start, y, room as u16, 1)));
        let shown = self.shown(state);
        if shown.is_empty()
            && let Some(p) = &self.placeholder
        {
            buf.set_stringn(
                start,
                y,
                text::truncate(p, room, glyphs.ellipsis),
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
        if !self.bare {
            frame.draw_foot(buf, area, y + 1);
        }
    }
}
