//! MoneyChoiceField, from sokkel-design `parts/money-choice-field` (preview).
//!
//! A sum of money chosen from a few or typed: the sums offered as one segmented choice with Other
//! last, which opens a money field under the choices with the focus in it. The value is in whole
//! minor units either way; nothing is chosen until a press unless a value is given, and a value none
//! of the sums offered opens Other with it.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c66):
//!
//! - **The frame.** The text field's: the label row (hint, required mark), the description, and
//!   the help under the choices while Other is not chosen.
//! - **The choices.** The segmented control at md with `fill` (proposal c43): one row a line,
//!   wrapping onto even rows where the field is narrower than the options; each sum written as money
//!   writes it with `trim` (`50 kr`, `$100`), then `words.other`.
//! - **Other.** While Other is chosen the money field (proposal c65) stands under the choices,
//!   12 px apart: one blank row at regular, none at compact. It is labeled `words.amount`, holds the
//!   value within `min` and `max`, and takes the help under it. Enter or Space on Other moves the
//!   focus to its input, as the press moves it on the web.
//! - **Keys.** Tab moves through the options and on into the typed field while Other is chosen;
//!   Shift+Tab from the field goes back to Other.

use crate::field_frame::Frame;
use crate::glyphs::Charset;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::Look;
use crate::money::{MoneyDisplay, MoneyLocale, MoneyStyle};
use crate::money_field::{MoneyEvent, MoneyField};
use crate::number_field::{NumberFocus, NumberState};
use crate::segmented::{Segment, Segmented, SegmentedEvent, SegmentedSize, SegmentedState, SegmentedVariant};
use crate::text_field::{IssuePopover, RequiredMark};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::StatefulWidget;

/// The words a money choice field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoneyChoiceWords {
    /// The last option (`moneyChoiceField.other`).
    pub other: String,
    /// The typed field's label (`moneyChoiceField.amount`).
    pub amount: String,
}

impl Default for MoneyChoiceWords {
    fn default() -> MoneyChoiceWords {
        MoneyChoiceWords {
            other: "Other".into(),
            amount: "Other amount".into(),
        }
    }
}

impl MoneyChoiceWords {
    /// A word by its message id's key (`moneyChoiceField.other` is `other`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        match id.strip_prefix("moneyChoiceField.").unwrap_or(id) {
            "other" => Some(&self.other),
            "amount" => Some(&self.amount),
            _ => None,
        }
    }
}

/// Where the field has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MoneyChoiceFocus {
    #[default]
    None,
    /// An option, by its place (Other is the last).
    Option(usize),
    /// A stop of the typed field.
    Field(NumberFocus),
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyChoiceEvent {
    /// Not the field's; Tab past its last stop is one.
    Ignored,
    Moved,
    Hovered,
    /// The sum to keep, in whole minor units (`onValueChange`).
    ValueChange(Option<i64>),
    /// Other was chosen: the typed field shows, the focus in it.
    OtherChosen,
    /// Something else the typed field did.
    Field(MoneyEvent),
}

/// The options' and the typed field's states, and whether Other is chosen.
#[derive(Debug, Clone, Default)]
pub struct MoneyChoiceState {
    pub options: SegmentedState,
    pub field: NumberState,
    other: bool,
    basis: Option<Option<i64>>,
}

impl MoneyChoiceState {
    pub fn new() -> MoneyChoiceState {
        MoneyChoiceState::default()
    }

    /// Whether Other is chosen: the typed field shows.
    pub fn other(&self) -> bool {
        self.other
    }

    pub fn focus(&self) -> MoneyChoiceFocus {
        if self.other && self.field.focus != NumberFocus::None {
            MoneyChoiceFocus::Field(self.field.focus)
        } else {
            self.options
                .focus
                .map_or(MoneyChoiceFocus::None, MoneyChoiceFocus::Option)
        }
    }

    pub fn set_focus(&mut self, focus: MoneyChoiceFocus) {
        match focus {
            MoneyChoiceFocus::None => {
                self.options.focus = None;
                self.field.focus = NumberFocus::None;
            }
            MoneyChoiceFocus::Option(k) => {
                self.options.focus = Some(k);
                self.field.focus = NumberFocus::None;
            }
            MoneyChoiceFocus::Field(f) => {
                self.options.focus = None;
                self.field.focus = f;
            }
        }
    }

    pub fn focused(mut self, focus: MoneyChoiceFocus) -> MoneyChoiceState {
        self.set_focus(focus);
        self
    }
}

/// A money choice field. Build it each frame with the app's value; draw it with its
/// [`MoneyChoiceState`].
#[derive(Debug, Clone)]
pub struct MoneyChoiceField<'a> {
    frame: Frame<'a>,
    value: Option<i64>,
    amounts: Vec<i64>,
    style: MoneyStyle,
    min: Option<i64>,
    max: Option<i64>,
    variant: SegmentedVariant,
    placeholder: Option<String>,
    words: MoneyChoiceWords,
}

const OTHER: &str = "other";

impl<'a> MoneyChoiceField<'a> {
    /// `amounts` offered in whole minor units of `currency`, in order; `value` the sum chosen or
    /// typed.
    pub fn new(
        look: &'a Look,
        label: impl Into<String>,
        amounts: impl IntoIterator<Item = i64>,
        currency: &str,
        value: Option<i64>,
    ) -> MoneyChoiceField<'a> {
        let mut style = MoneyStyle::new(currency);
        style.ascii = look.charset() == Charset::Ascii;
        MoneyChoiceField {
            frame: Frame::new(look, label),
            value,
            amounts: amounts.into_iter().collect(),
            style,
            min: None,
            max: None,
            variant: SegmentedVariant::Track,
            placeholder: None,
            words: MoneyChoiceWords::default(),
        }
    }

    pub fn exponent(mut self, exponent: u32) -> Self {
        self.style.exponent = Some(exponent);
        self
    }

    /// How the currency is named in the choices and the typed field; a name reads as the symbol.
    pub fn display(mut self, display: MoneyDisplay) -> Self {
        self.style.display = if display == MoneyDisplay::Name {
            MoneyDisplay::Symbol
        } else {
            display
        };
        self
    }

    pub fn locale(mut self, tag: &str) -> Self {
        self.style.locale = MoneyLocale::of(tag);
        self
    }

    pub fn money_locale(mut self, locale: MoneyLocale) -> Self {
        self.style.locale = locale;
        self
    }

    /// The least sum that may be typed, in minor units.
    pub fn min(mut self, min: i64) -> Self {
        self.min = Some(min);
        self
    }

    pub fn max(mut self, max: i64) -> Self {
        self.max = Some(max);
        self
    }

    /// The segmented control's look.
    pub fn variant(mut self, variant: SegmentedVariant) -> Self {
        self.variant = variant;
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

    /// Marks the label, and the typed field's.
    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.frame.required = Some(mark);
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.frame.disabled = on;
        self
    }

    pub fn words(mut self, words: MoneyChoiceWords) -> Self {
        self.words = words;
        self
    }

    pub fn value(&self) -> Option<i64> {
        self.value
    }

    fn offered(&self, sum: Option<i64>) -> bool {
        sum.is_some_and(|s| self.amounts.contains(&s))
    }

    /// A value given from outside that none of the sums offered is opens Other with it.
    fn sync(&self, state: &mut MoneyChoiceState) {
        if state.basis != Some(self.value) {
            state.basis = Some(self.value);
            if self.value.is_some() && !self.offered(self.value) {
                state.other = true;
            }
        }
    }

    /// The choices: each sum written with `trim`, then Other.
    pub fn options(&self) -> Segmented<'a> {
        let trimmed = MoneyStyle {
            trim: true,
            ..self.style.clone()
        };
        let mut options: Vec<Segment> = self
            .amounts
            .iter()
            .map(|&a| Segment::new(a.to_string(), trimmed.write(a)))
            .collect();
        options.push(Segment::new(OTHER, self.words.other.clone()));
        Segmented::new(self.frame.look, self.frame.label.clone(), options)
            .size(SegmentedSize::Md)
            .fill(true)
            .variant(self.variant)
            .disabled(self.frame.disabled)
    }

    fn chosen(&self, state: &MoneyChoiceState) -> Option<String> {
        if state.other {
            Some(OTHER.into())
        } else if self.offered(self.value) {
            self.value.map(|v| v.to_string())
        } else {
            None
        }
    }

    /// The typed field, while Other is chosen.
    pub fn typed(&self) -> MoneyField<'a> {
        let mut f = MoneyField::new(
            self.frame.look,
            self.words.amount.clone(),
            self.value,
            &self.style.currency,
        )
        .money_locale(self.style.locale.clone())
        .exponent(self.style.exponent())
        .display(self.style.display)
        .disabled(self.frame.disabled);
        if let Some(m) = self.min {
            f = f.min(m);
        }
        if let Some(m) = self.max {
            f = f.max(m);
        }
        if let Some(r) = self.frame.required {
            f = f.required(r);
        }
        if let Some(p) = &self.placeholder {
            f = f.placeholder(p.clone());
        }
        if let Some(h) = &self.frame.help {
            f = f.help(h.clone());
        }
        f
    }

    /// The blank rows between the choices and the typed field: 12 px.
    fn gap(&self) -> u16 {
        crate::cells::gap_rows(self.frame.look, 12.0)
    }

    /// The rows it takes at `width` columns, with Other chosen or not.
    pub fn height(&self, width: u16, state: &MoneyChoiceState) -> u16 {
        let mut st = state.clone();
        self.sync(&mut st);
        let head = self.frame.head_rows(width) + self.options().height(width);
        if st.other {
            head + self.gap() + self.typed().height(width)
        } else {
            head + self.frame.foot_rows(width)
        }
    }

    /// The stops Tab makes, in order: every option, then the typed field's while Other is chosen.
    pub fn stops(&self, state: &MoneyChoiceState) -> Vec<MoneyChoiceFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        let mut st = state.clone();
        self.sync(&mut st);
        let mut out: Vec<MoneyChoiceFocus> = (0..=self.amounts.len()).map(MoneyChoiceFocus::Option).collect();
        if st.other {
            out.extend(self.typed().stops(&st.field).into_iter().map(MoneyChoiceFocus::Field));
        }
        out
    }

    /// What the status line says: the focused option, or the typed field's tip.
    pub fn tip(&self, state: &MoneyChoiceState) -> Option<String> {
        let mut options = state.options.clone();
        match state.focus() {
            MoneyChoiceFocus::Option(k) => {
                options.focus = Some(k);
                self.options().tip(&options)
            }
            MoneyChoiceFocus::Field(_) => self.typed().tip(&state.field).map(|t| t.words),
            MoneyChoiceFocus::None => None,
        }
    }

    fn choose(&self, state: &mut MoneyChoiceState, value: &str) -> MoneyChoiceEvent {
        if value == OTHER {
            state.other = true;
            state.set_focus(MoneyChoiceFocus::Field(NumberFocus::Input));
            return MoneyChoiceEvent::OtherChosen;
        }
        state.other = false;
        let next = value.parse::<i64>().ok();
        if next == self.value {
            MoneyChoiceEvent::Moved
        } else {
            state.basis = Some(next);
            MoneyChoiceEvent::ValueChange(next)
        }
    }

    fn field_event(&self, state: &mut MoneyChoiceState, e: MoneyEvent) -> MoneyChoiceEvent {
        match e {
            MoneyEvent::ValueChange(v) => {
                state.basis = Some(v);
                MoneyChoiceEvent::ValueChange(v)
            }
            MoneyEvent::Ignored => MoneyChoiceEvent::Ignored,
            MoneyEvent::Moved => MoneyChoiceEvent::Moved,
            MoneyEvent::Hovered => MoneyChoiceEvent::Hovered,
            e => MoneyChoiceEvent::Field(e),
        }
    }

    /// Answer a key on the focused stop.
    pub fn handle(&self, state: &mut MoneyChoiceState, key: KeyPress) -> MoneyChoiceEvent {
        self.sync(state);
        if self.frame.disabled {
            return MoneyChoiceEvent::Ignored;
        }
        let last = self.amounts.len();
        match state.focus() {
            MoneyChoiceFocus::Option(k) => {
                if key.is(Key::Tab) && k == last && state.other {
                    state.set_focus(MoneyChoiceFocus::Field(NumberFocus::Input));
                    return MoneyChoiceEvent::Moved;
                }
                match self.options().handle(&mut state.options, key) {
                    SegmentedEvent::ValueChange(v) => self.choose(state, &v),
                    SegmentedEvent::Moved => MoneyChoiceEvent::Moved,
                    SegmentedEvent::Hovered => MoneyChoiceEvent::Hovered,
                    SegmentedEvent::Ignored => MoneyChoiceEvent::Ignored,
                }
            }
            MoneyChoiceFocus::Field(f) => {
                let typed = self.typed();
                let first = typed.stops(&state.field).first() == Some(&f);
                let e = typed.handle(&mut state.field, key);
                if e == MoneyEvent::Ignored && key.is(Key::BackTab) && first {
                    state.set_focus(MoneyChoiceFocus::Option(last));
                    return MoneyChoiceEvent::Moved;
                }
                self.field_event(state, e)
            }
            MoneyChoiceFocus::None => MoneyChoiceEvent::Ignored,
        }
    }

    /// The field left (focus gone): the typed field writes its sum again.
    pub fn leave(&self, state: &mut MoneyChoiceState) -> MoneyChoiceEvent {
        if state.other {
            let e = self.typed().leave(&mut state.field);
            return self.field_event(state, e);
        }
        MoneyChoiceEvent::Ignored
    }

    /// Text pasted into the typed field.
    pub fn paste(&self, state: &mut MoneyChoiceState, text: &str) -> MoneyChoiceEvent {
        self.sync(state);
        if !state.other {
            return MoneyChoiceEvent::Ignored;
        }
        let e = self.typed().paste(&mut state.field, text);
        self.field_event(state, e)
    }

    /// A pointer event: a press on an option focuses and chooses it; on the typed field, the
    /// field's.
    pub fn pointer(&self, state: &mut MoneyChoiceState, p: Pointer) -> MoneyChoiceEvent {
        self.sync(state);
        if self.frame.disabled {
            return MoneyChoiceEvent::Ignored;
        }
        let on_option = state.options.option_at(p.at).is_some();
        if on_option || p.kind == PointerKind::Move {
            match self.options().pointer(&mut state.options, p) {
                SegmentedEvent::ValueChange(v) => {
                    state.field.focus = NumberFocus::None;
                    return self.choose(state, &v);
                }
                SegmentedEvent::Hovered if !state.other => return MoneyChoiceEvent::Hovered,
                SegmentedEvent::Hovered => {}
                _ if on_option => return MoneyChoiceEvent::Ignored,
                _ => {}
            }
        }
        if state.other {
            let before = state.field.focus;
            let e = self.typed().pointer(&mut state.field, p);
            if state.field.focus != before && state.field.focus != NumberFocus::None {
                state.options.focus = None;
            }
            return self.field_event(state, e);
        }
        MoneyChoiceEvent::Ignored
    }

    /// The typed field's issue popover, while it is open: draw it after everything else.
    pub fn popover(&self, state: &MoneyChoiceState) -> Option<IssuePopover<'static, 'a>> {
        if !state.other {
            return None;
        }
        self.typed().popover(&state.field)
    }

    /// Where the typed field's cursor stands, while it has focus.
    pub fn cursor_position(&self, state: &MoneyChoiceState) -> Option<ratatui::layout::Position> {
        state.other.then(|| state.field.cursor_position()).flatten()
    }
}

impl StatefulWidget for &MoneyChoiceField<'_> {
    type State = MoneyChoiceState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut MoneyChoiceState) {
        let area = area.intersection(buf.area);
        self.sync(state);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let frame = &self.frame;
        let mut y = frame.draw_head(buf, area);
        let options = self.options().value(self.chosen(state));
        let h = options.height(area.width);
        if y < area.bottom() {
            let r = Rect::new(area.x, y, area.width, h.min(area.bottom() - y));
            (&options).render(r, buf, &mut state.options);
        }
        y += h;
        if state.other {
            y += self.gap();
            if y < area.bottom() {
                let typed = self.typed();
                let r = Rect::new(area.x, y, area.width, area.bottom() - y);
                (&typed).render(r, buf, &mut state.field);
            }
        } else {
            state.field = NumberState::default();
            frame.draw_foot(buf, area, y);
        }
    }
}
