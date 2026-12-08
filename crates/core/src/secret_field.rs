//! SecretField, from sokkel-design `parts/secret-field`.
//!
//! A secret a form sets but never reads back (a connection's token, a password). With nothing set
//! it is a masked input with a reveal that shows what is typed. With a secret already set (sealed)
//! it says so, masked, with when it was set, and leaves it as it is unless Replace is pressed:
//! Replace opens an empty input for the new secret, and Cancel or Escape seals it again, dropping
//! what was typed. The value is the new secret, or none, so a form tells a secret left unchanged
//! from a new one. The label, help and issue mark are the text field's.
//!
//! In cells (the spec's `cells` note) the label and the control are one row each. Open, each
//! character typed is one mask glyph until revealed; the reveal is a column at the control's end (a
//! column before it), the eye while hidden and the crossed eye while shown, a stop of its own whose
//! word is said in the status line with its keys ([`SecretField::tip`]); Cancel, while a sealed
//! field is open for a new secret, is the button's ghost a column before the reveal. Sealed, the
//! row is the key, a column, eight mask glyphs, a column and the set note cut short, with Replace
//! at the row's end. A paste lands at the cursor, its control characters and newlines left out.
//! The terminal has one face: `mono` draws as the rest do.

use crate::button::{Button, ButtonSize, ButtonVariant, Tip};
use crate::field_frame::{self, ButtonLook, Frame, LineEdit, LineInput};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use crate::text_field::{FieldWords, Issue, RequiredMark};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::{StatefulWidget, Widget};

/// The words a secret field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretWords {
    pub set: String,
    /// `Set {when}` (`secretField.setWhen`): when the secret was set, said relative to now.
    pub set_when: String,
    pub replace: String,
    /// Replace's name: `{label}` written in.
    pub replace_label: String,
    pub cancel: String,
    pub show: String,
    pub hide: String,
}

impl Default for SecretWords {
    fn default() -> SecretWords {
        SecretWords {
            set: "Set".into(),
            set_when: "Set {when}".into(),
            replace: "Replace".into(),
            replace_label: "Replace {label}".into(),
            cancel: "Cancel".into(),
            show: "Show".into(),
            hide: "Hide".into(),
        }
    }
}

/// Which of the field's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SecretFocus {
    #[default]
    None,
    Input,
    Reveal,
    Cancel,
    /// A sealed field's one stop.
    Replace,
    Mark,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretEvent {
    /// Not the field's; the app may answer it (Enter in the input, Tab past the last stop).
    Ignored,
    Moved,
    Hovered,
    /// What is typed changed (`onValueChange`): the value is [`SecretState::typed`].
    ValueChange,
    /// The reveal: the secret typed shows (true) or is masked again.
    Shown(bool),
    /// Replace: the sealed field is open for a new secret.
    Replacing,
    /// Cancel or Escape: sealed again, what was typed dropped, the value none.
    Sealed,
    IssuesOpened,
    IssuesClosed,
}

/// What is typed, whether it shows, the focus: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct SecretState {
    input: LineInput,
    replacing: bool,
    shown: bool,
    pub focus: SecretFocus,
    pub hover: Option<SecretFocus>,
    pub issue_open: bool,
    cursor_at: Option<Position>,
    areas: Vec<(SecretFocus, Rect)>,
}

impl SecretState {
    pub fn new() -> SecretState {
        SecretState::default()
    }

    /// A sealed field open for a new secret from the start (`defaultReplacing`).
    pub fn replacing() -> SecretState {
        SecretState {
            replacing: true,
            ..SecretState::default()
        }
    }

    pub fn focused(mut self, focus: SecretFocus) -> SecretState {
        self.focus = focus;
        self
    }

    /// What is typed, whatever the field shows.
    pub fn typed(&self) -> &str {
        self.input.value()
    }

    /// Text typed in, the cursor at its end.
    pub fn set_typed(&mut self, value: impl Into<String>) {
        self.input.set(value);
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn is_replacing(&self) -> bool {
        self.replacing
    }

    /// Where the terminal's cursor goes, while the input has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// Where each stop was drawn last frame.
    pub fn areas(&self) -> &[(SecretFocus, Rect)] {
        &self.areas
    }

    fn seal(&mut self) {
        self.input.set("");
        self.replacing = false;
        self.shown = false;
        self.focus = SecretFocus::Replace;
    }
}

/// A secret field. Build it each frame; draw it with its [`SecretState`].
#[derive(Debug, Clone)]
pub struct SecretField<'a> {
    frame: Frame<'a>,
    sealed: bool,
    set_when: Option<String>,
    placeholder: Option<String>,
    read_only: bool,
    bare: bool,
    words: SecretWords,
}

impl<'a> SecretField<'a> {
    pub fn new(look: &'a Look, label: impl Into<String>) -> SecretField<'a> {
        SecretField {
            frame: Frame::new(look, label),
            sealed: false,
            set_when: None,
            placeholder: None,
            read_only: false,
            bare: false,
            words: SecretWords::default(),
        }
    }

    /// A secret is already set where the app keeps it: shown as set until Replace.
    pub fn sealed(mut self, sealed: bool) -> Self {
        self.sealed = sealed;
        self
    }

    /// When it was set, as the app says it relative to now (`3 days ago`), after the set words.
    pub fn set_when(mut self, when: impl Into<String>) -> Self {
        self.set_when = Some(when.into());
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

    /// No reveal, no Cancel and no Replace.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.frame.disabled = disabled;
        self
    }

    /// The control alone, without the label and the issue mark: the issues color its edge.
    pub fn bare(mut self, bare: bool) -> Self {
        self.bare = bare;
        self
    }

    pub fn words(mut self, words: SecretWords) -> Self {
        self.words = words;
        self
    }

    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.frame.words = words;
        self
    }

    fn changeable(&self) -> bool {
        !self.read_only && !self.frame.disabled
    }

    /// Whether it draws the sealed line now.
    pub fn is_sealed(&self, state: &SecretState) -> bool {
        self.sealed && !state.replacing
    }

    /// The value: the new secret typed, or none (nothing typed, or the set secret left as it is).
    pub fn value<'s>(&self, state: &'s SecretState) -> Option<&'s str> {
        (!self.is_sealed(state) && !state.input.value().is_empty()).then(|| state.input.value())
    }

    fn mark_shows(&self) -> bool {
        !self.bare && !self.frame.issues.is_empty()
    }

    /// The stops Tab makes, in order.
    pub fn stops(&self, state: &SecretState) -> Vec<SecretFocus> {
        if self.frame.disabled {
            return Vec::new();
        }
        let mut out = Vec::new();
        if self.is_sealed(state) {
            if self.changeable() {
                out.push(SecretFocus::Replace);
            }
        } else {
            out.push(SecretFocus::Input);
            if self.changeable() {
                out.push(SecretFocus::Reveal);
                if self.sealed {
                    out.push(SecretFocus::Cancel);
                }
            }
        }
        if self.mark_shows() {
            out.push(SecretFocus::Mark);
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

    /// The set note: `Set`, or `Set 3 days ago`.
    pub fn set_note(&self) -> String {
        match &self.set_when {
            Some(w) => self.words.set_when.replace("{when}", w),
            None => self.words.set.clone(),
        }
    }

    /// What the status line says: the reveal's word with its keys, Replace's name with the set
    /// note, else the issues while a stop has focus.
    pub fn tip(&self, state: &SecretState) -> Option<Tip> {
        let keys = Some("Enter Space".to_string());
        match state.focus {
            SecretFocus::Reveal => Some(Tip {
                words: if state.shown {
                    self.words.hide.clone()
                } else {
                    self.words.show.clone()
                },
                shortcut: keys,
            }),
            SecretFocus::Replace => Some(Tip {
                words: format!(
                    "{}, {}",
                    self.words.replace_label.replace("{label}", &self.frame.label),
                    self.set_note()
                ),
                shortcut: keys,
            }),
            SecretFocus::None => None,
            _ => self
                .frame
                .said(&self.frame.issues)
                .map(|words| Tip { words, shortcut: None }),
        }
    }

    /// Answer a key on the focused stop.
    pub fn handle(&self, state: &mut SecretState, key: KeyPress) -> SecretEvent {
        if self.frame.disabled || key.alt {
            return SecretEvent::Ignored;
        }
        if state.issue_open && key.is(Key::Escape) {
            state.issue_open = false;
            return SecretEvent::IssuesClosed;
        }
        let stops = self.stops(state);
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab if !key.ctrl => {
                return match at {
                    Some(k) if k + 1 < stops.len() => {
                        state.focus = stops[k + 1];
                        SecretEvent::Moved
                    }
                    _ => SecretEvent::Ignored,
                };
            }
            Key::BackTab => {
                return match at {
                    Some(k) if k > 0 => {
                        state.focus = stops[k - 1];
                        SecretEvent::Moved
                    }
                    _ => SecretEvent::Ignored,
                };
            }
            _ => {}
        }
        if key.ctrl {
            return SecretEvent::Ignored;
        }
        match state.focus {
            SecretFocus::Input => {
                if key.is(Key::Escape) && self.sealed && self.changeable() {
                    state.seal();
                    return SecretEvent::Sealed;
                }
                match state.input.key(key, !self.read_only) {
                    LineEdit::Edited => SecretEvent::ValueChange,
                    LineEdit::Moved => SecretEvent::Moved,
                    LineEdit::Ignored => SecretEvent::Ignored,
                }
            }
            focus if key.is_press() => self.press(state, focus),
            _ => SecretEvent::Ignored,
        }
    }

    fn press(&self, state: &mut SecretState, on: SecretFocus) -> SecretEvent {
        match on {
            SecretFocus::Reveal if self.changeable() => {
                state.shown = !state.shown;
                SecretEvent::Shown(state.shown)
            }
            SecretFocus::Cancel if self.changeable() && self.sealed => {
                state.seal();
                SecretEvent::Sealed
            }
            SecretFocus::Replace if self.changeable() && self.sealed => {
                state.replacing = true;
                state.input.set("");
                state.focus = SecretFocus::Input;
                SecretEvent::Replacing
            }
            SecretFocus::Mark if self.mark_shows() => {
                state.issue_open = !state.issue_open;
                if state.issue_open {
                    SecretEvent::IssuesOpened
                } else {
                    SecretEvent::IssuesClosed
                }
            }
            _ => SecretEvent::Ignored,
        }
    }

    /// Text pasted at the cursor, while the input has focus.
    pub fn paste(&self, state: &mut SecretState, text: &str) -> SecretEvent {
        if !self.changeable() || state.focus != SecretFocus::Input || self.is_sealed(state) {
            return SecretEvent::Ignored;
        }
        if state.input.paste(text) {
            SecretEvent::ValueChange
        } else {
            SecretEvent::Ignored
        }
    }

    /// A pointer event: a press on a button presses it, on the open control focuses the input; a
    /// move marks the button under it.
    pub fn pointer(&self, state: &mut SecretState, p: Pointer) -> SecretEvent {
        if self.frame.disabled {
            return SecretEvent::Ignored;
        }
        let under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                SecretEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(SecretFocus::Input) => {
                    state.focus = SecretFocus::Input;
                    SecretEvent::Moved
                }
                Some(s) => {
                    state.focus = s;
                    self.press(state, s)
                }
                None => SecretEvent::Ignored,
            },
            _ => SecretEvent::Ignored,
        }
    }

    fn ghost(&self, words: &str, focus: bool, hover: bool) -> Button<'a> {
        Button::new(self.frame.look, words.to_string())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Xs)
            .focused(focus)
            .hovered(hover)
    }
}

impl StatefulWidget for &SecretField<'_> {
    type State = SecretState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut SecretState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        state.cursor_at = None;
        if area.width < 8 || area.height == 0 {
            return;
        }
        let frame = &self.frame;
        let look = frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let y = if self.bare { area.y } else { frame.draw_head(buf, area) };
        if y >= area.bottom() {
            return;
        }
        let sealed = self.is_sealed(state);
        let worst = Frame::worst_of(&frame.issues);
        let focus = state.focus == SecretFocus::Input && !frame.disabled;
        let st = if sealed && !frame.disabled {
            "sealed"
        } else {
            field_frame::control_state(frame.disabled, worst, focus)
        };
        let c = field_frame::control_colors(look, "secret-field", "control", st);
        let row = Rect::new(area.x, y, area.width, 1);
        let base = field_frame::draw_control(look, buf, row, c);
        let body = TextRole::Body.style(look).patch(base);
        let quiet = look
            .paint("secret-field.base.rest.dots", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));

        // From the end: the mark, then the buttons.
        let mut end = row.right() - 1;
        if self.mark_shows()
            && let Some(w) = worst
        {
            let r = field_frame::draw_mark(look, buf, row, w, c.ground, state.focus == SecretFocus::Mark);
            state.areas.push((SecretFocus::Mark, r));
            end = r.x;
        }
        if sealed {
            let mut x = row.x + 1;
            buf.set_string(
                x,
                y,
                field_frame::icon(look, "key-round"),
                base.fg(t(look
                    .paint("secret-field.base.rest.sealedMark", "ink")
                    .unwrap_or(quiet))),
            );
            x += 2;
            if x + 8 <= end {
                buf.set_string(x, y, glyphs.mask.repeat(8), body.fg(t(quiet)));
            }
            x += 9;
            let mut note_end = end;
            if self.changeable() {
                let b = self.ghost(
                    &self.words.replace,
                    state.focus == SecretFocus::Replace,
                    state.hover == Some(SecretFocus::Replace),
                );
                let bw = b.width();
                // A column before the edge holds its focus ring.
                if end > x + bw + 1 {
                    let r = Rect::new(end - 1 - bw, y, bw, 1);
                    b.render(r, buf);
                    state.areas.push((SecretFocus::Replace, r));
                    note_end = r.x.saturating_sub(1);
                }
            }
            if note_end > x {
                let room = (note_end - x) as usize;
                let ink = look.paint("secret-field.base.rest.setNote", "ink").unwrap_or(quiet);
                let note = text::truncate(&self.set_note(), room, glyphs.ellipsis);
                buf.set_stringn(x, y, note, room, TextRole::Help.style(look).patch(base).fg(t(ink)));
            }
        } else {
            let mut input_end = end;
            if self.changeable() {
                let rx = end - 1;
                let look_of = if state.focus == SecretFocus::Reveal {
                    ButtonLook::Focus
                } else if state.hover == Some(SecretFocus::Reveal) {
                    ButtonLook::Hover
                } else {
                    ButtonLook::Rest
                };
                let g = field_frame::icon(look, if state.shown { "eye-off" } else { "eye" });
                field_frame::draw_frame_button(
                    look,
                    buf,
                    rx,
                    y,
                    g,
                    |s| format!("secret-field.base.{s}.reveal"),
                    c.ground,
                    look_of,
                );
                state.areas.push((SecretFocus::Reveal, Rect::new(rx, y, 1, 1)));
                input_end = rx.saturating_sub(1);
                if self.sealed {
                    let b = self.ghost(
                        &self.words.cancel,
                        state.focus == SecretFocus::Cancel,
                        state.hover == Some(SecretFocus::Cancel),
                    );
                    let bw = b.width();
                    if input_end > row.x + 2 + bw {
                        let r = Rect::new(input_end - bw, y, bw, 1);
                        b.render(r, buf);
                        state.areas.push((SecretFocus::Cancel, r));
                        input_end = r.x.saturating_sub(1);
                    }
                }
            }
            let start = row.x + 1;
            let room = input_end.saturating_sub(start) as usize;
            state
                .areas
                .push((SecretFocus::Input, Rect::new(start, y, room as u16, 1)));
            if state.input.value().is_empty()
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
            let mask = (!state.shown).then_some(glyphs.mask);
            let at = state.input.draw(buf, start, y, room, body.fg(t(c.ink)), mask);
            if focus {
                state.cursor_at = Some(at);
            }
        }
        if !self.bare {
            frame.draw_foot(buf, area, y + 1);
        }
    }
}
