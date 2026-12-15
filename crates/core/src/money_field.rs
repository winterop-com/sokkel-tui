//! MoneyField, from sokkel-design `parts/money-field` (preview).
//!
//! A sum of money typed in and held in whole minor units of its currency: the number field in
//! minor units, written in the locale's marks with exactly the currency's decimals (`1,250.50` in
//! en-US, `1 250,50` in nb-NO, `1,250` for JPY), its symbol or code before or after the number as
//! the locale writes a sum. A sum finer than one minor unit is said (`numberField.places`, or
//! `numberField.whole` for a currency without decimals) and not taken; a bound is said with its
//! currency (`Enter $500.00 or less`, `Use $500.00`).
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c65). Everything is the
//! number field's in cells (proposal c43): one row for the control at every size, the stepper a
//! column each at its end, the issue mark's `Use {bound}` on Enter. The currency's mark is its
//! prefix or suffix, in the part's `mark` paint (`muted-foreground`), a column from the number; a
//! negative sum takes the minus sign (U+2212, `-` in ASCII). The locale is [`crate::MoneyLocale`]'s
//! (proposal c64). What is typed reads in the locale's marks: its decimal mark, its group mark
//! between groups of three (any space for a spaced group), and a minus or a hyphen.

use crate::button::Tip;
use crate::glyphs::Charset;
use crate::keys::{KeyPress, Pointer};
use crate::look::Look;
use crate::money::{MoneyDisplay, MoneyLocale, MoneyStyle};
use crate::number_field::{FieldSize, NumberEvent, NumberField, NumberFocus, NumberState, NumberWords};
use crate::text_field::{FieldWords, Issue, IssuePopover, RequiredMark};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::StatefulWidget;

/// What a key or a press did, as [`NumberEvent`] says it with the value in minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyEvent {
    Ignored,
    Moved,
    Hovered,
    Edited,
    /// The sum to keep, in whole minor units, or none (`onValueChange`).
    ValueChange(Option<i64>),
    Unreadable,
    ScrubStarted,
    IssuesOpened,
    IssuesClosed,
}

/// A money field. Build it each frame with the app's value; draw it with a [`NumberState`].
#[derive(Debug, Clone)]
pub struct MoneyField<'a> {
    field: NumberField<'a>,
    value: Option<i64>,
    style: MoneyStyle,
    min: Option<i64>,
    max: Option<i64>,
    step: Option<i64>,
}

impl<'a> MoneyField<'a> {
    /// `value` in whole minor units of `currency` (7250 is 72.50 NOK), or none.
    pub fn new(look: &'a Look, label: impl Into<String>, value: Option<i64>, currency: &str) -> MoneyField<'a> {
        let mut style = MoneyStyle::new(currency);
        style.ascii = look.charset() == Charset::Ascii;
        MoneyField {
            field: NumberField::new(look, label, None),
            value,
            style,
            min: None,
            max: None,
            step: None,
        }
    }

    /// The digits after the decimal mark; the currency's own by default.
    pub fn exponent(mut self, exponent: u32) -> Self {
        self.style.exponent = Some(exponent);
        self
    }

    /// How the currency is named beside the number; a name is no field's, so it reads as the symbol.
    pub fn display(mut self, display: MoneyDisplay) -> Self {
        self.style.display = if display == MoneyDisplay::Name {
            MoneyDisplay::Symbol
        } else {
            display
        };
        self
    }

    /// The locale by its tag (`nb-NO`); en-US by default.
    pub fn locale(mut self, tag: &str) -> Self {
        self.style.locale = MoneyLocale::of(tag);
        self
    }

    pub fn money_locale(mut self, locale: MoneyLocale) -> Self {
        self.style.locale = locale;
        self
    }

    /// The least sum, in minor units.
    pub fn min(mut self, min: i64) -> Self {
        self.min = Some(min);
        self
    }

    /// The most, in minor units.
    pub fn max(mut self, max: i64) -> Self {
        self.max = Some(max);
        self
    }

    /// How far a key, the stepper and a column of scrub move the sum, in minor units; one whole
    /// unit by default (100 for NOK).
    pub fn step(mut self, step: i64) -> Self {
        if step > 0 {
            self.step = Some(step);
        }
        self
    }

    pub fn stepper(mut self, on: bool) -> Self {
        self.field = self.field.stepper(on);
        self
    }

    pub fn scrub(mut self, on: bool) -> Self {
        self.field = self.field.scrub(on);
        self
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.field = self.field.size(size);
        self
    }

    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.field = self.field.placeholder(words);
        self
    }

    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.field = self.field.hint(words);
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.field = self.field.description(words);
        self
    }

    pub fn help(mut self, words: impl Into<String>) -> Self {
        self.field = self.field.help(words);
        self
    }

    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.field = self.field.required(mark);
        self
    }

    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        self.field = self.field.error(error);
        self
    }

    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.field = self.field.issues(issues);
        self
    }

    pub fn bare(mut self, on: bool) -> Self {
        self.field = self.field.bare(on);
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.field = self.field.disabled(on);
        self
    }

    pub fn read_only(mut self, on: bool) -> Self {
        self.field = self.field.read_only(on);
        self
    }

    /// The number field's words, under their message ids (`numberField.*`).
    pub fn words(mut self, words: NumberWords) -> Self {
        self.field = self.field.words(words);
        self
    }

    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.field = self.field.field_words(words);
        self
    }

    /// The sum, in minor units.
    pub fn value(&self) -> Option<i64> {
        self.value
    }

    pub fn money_style(&self) -> &MoneyStyle {
        &self.style
    }

    fn major(&self, minor: i64) -> f64 {
        minor as f64 / 10f64.powi(self.style.exponent() as i32)
    }

    fn minor(&self, major: f64) -> i64 {
        (major * 10f64.powi(self.style.exponent() as i32)).round() as i64
    }

    /// The number field it is: major units, the currency's decimals, its mark, its bounds.
    pub fn number(&self) -> NumberField<'a> {
        let e = self.style.exponent();
        let mut f = self
            .field
            .clone()
            .with_value(self.value.map(|v| self.major(v)))
            .paints_of("money-field", Some("mark"))
            .format(self.style.number_format())
            .places(e)
            .step(self.major(self.step.unwrap_or(10i64.pow(e))));
        if let Some(m) = self.min {
            f = f.min(self.major(m));
        }
        if let Some(m) = self.max {
            f = f.max(self.major(m));
        }
        if let Some((mark, before)) = self.style.mark() {
            f = if before { f.prefix(mark) } else { f.suffix(mark) };
        }
        let said = MoneyStyle {
            sign: crate::money::MoneySign::Auto,
            trim: false,
            ..self.style.clone()
        };
        f.bound_words(move |major| said.write((major * 10f64.powi(e as i32)).round() as i64))
    }

    fn event(&self, e: NumberEvent) -> MoneyEvent {
        match e {
            NumberEvent::Ignored => MoneyEvent::Ignored,
            NumberEvent::Moved => MoneyEvent::Moved,
            NumberEvent::Hovered => MoneyEvent::Hovered,
            NumberEvent::Edited => MoneyEvent::Edited,
            NumberEvent::ValueChange(v) => MoneyEvent::ValueChange(v.map(|v| self.minor(v))),
            NumberEvent::Unreadable => MoneyEvent::Unreadable,
            NumberEvent::ScrubStarted => MoneyEvent::ScrubStarted,
            NumberEvent::IssuesOpened => MoneyEvent::IssuesOpened,
            NumberEvent::IssuesClosed => MoneyEvent::IssuesClosed,
        }
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        self.field.height(width)
    }

    /// The stops Tab makes: the input, then the mark while an issue shows.
    pub fn stops(&self, state: &NumberState) -> Vec<NumberFocus> {
        self.number().stops(state)
    }

    /// What the input shows.
    pub fn shown(&self, state: &NumberState) -> String {
        self.number().shown(state)
    }

    /// The field's own issue: text that is no sum, a sum finer than a minor unit, a bound passed.
    pub fn own_issue(&self, state: &NumberState) -> Option<Issue> {
        self.number().own_issue(state)
    }

    pub fn all_issues(&self, state: &NumberState) -> Vec<Issue> {
        self.number().all_issues(state)
    }

    pub fn tip(&self, state: &NumberState) -> Option<Tip> {
        self.number().tip(state)
    }

    pub fn handle(&self, state: &mut NumberState, key: KeyPress) -> MoneyEvent {
        self.event(self.number().handle(state, key))
    }

    pub fn leave(&self, state: &mut NumberState) -> MoneyEvent {
        self.event(self.number().leave(state))
    }

    pub fn paste(&self, state: &mut NumberState, text: &str) -> MoneyEvent {
        self.event(self.number().paste(state, text))
    }

    pub fn pointer(&self, state: &mut NumberState, p: Pointer) -> MoneyEvent {
        self.event(self.number().pointer(state, p))
    }

    /// The issue's action: the bound the sum passed put in.
    pub fn use_bound(&self, state: &mut NumberState) -> MoneyEvent {
        self.event(self.number().use_bound(state))
    }

    /// The issue popover, while it is open: draw it after everything else.
    pub fn popover(&self, state: &NumberState) -> Option<IssuePopover<'static, 'a>> {
        self.number().popover(state)
    }
}

impl StatefulWidget for &MoneyField<'_> {
    type State = NumberState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut NumberState) {
        (&self.number()).render(area, buf, state);
    }
}
