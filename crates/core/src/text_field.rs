//! TextField, from sokkel-design `parts/text-field`.
//!
//! A labeled text input: the field frame every field shares (label, hint, description, control,
//! help, fallback, issue mark) around a one-line input. A problem is said by a mark at the
//! control's end, never by a line inserted under it, so a form never changes height.
//!
//! In cells (the part's `cells` note) the label, the control and the help are one row each, with no
//! blank rows between them. The control's edge is drawn in its pad cells as a button's is. The
//! issue mark is one column, one from the control's end, and a stop of its own after the control;
//! the value's room ends three columns before the end while it shows. Its issues are said in the
//! status line while the field has focus ([`TextField::tip`]); the popover the mark opens is drawn
//! last, over what lies below, with [`TextField::popover`]. With `issuePlacement` below
//! ([`IssuePlacement::Below`]) there is no mark: each issue is a line under the control, its tone's
//! mark and a column before its words in the tone's ink, its detail in `muted-foreground` and its
//! actions underlined in `foreground` on the lines under it, indented to the words, all in the help
//! role; the help and the fallback after them. A `reason` shuts the field as disabled draws it, its
//! words on the rows under the label (and the description) in the help's ink, as the switch
//! field's and the one-time code field's reason are; the control stays a stop that says the reason
//! in the status line, its focus the ring beside the control. The terminal shows one face, so
//! `mono` and `numeric` draw as the rest do.

use crate::keys::{Key, KeyPress};
use crate::look::{Look, Rgba};
use crate::text::{self, Plural, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, StatefulWidget, Widget};

/// How bad an issue is: critical stops the submit, a warning does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tone {
    Warning,
    Critical,
}

/// One issue, in sokkel-api's issue shape: its text, a detail, and the actions that put it right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub tone: Tone,
    pub text: String,
    pub detail: Option<String>,
    pub actions: Vec<String>,
}

impl Issue {
    pub fn critical(text: impl Into<String>) -> Issue {
        Issue {
            tone: Tone::Critical,
            text: text.into(),
            detail: None,
            actions: Vec::new(),
        }
    }

    pub fn warning(text: impl Into<String>) -> Issue {
        Issue {
            tone: Tone::Warning,
            ..Issue::critical(text)
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Issue {
        self.detail = Some(detail.into());
        self
    }

    pub fn action(mut self, label: impl Into<String>) -> Issue {
        self.actions.push(label.into());
        self
    }
}

/// The words a field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldWords {
    pub required: String,
    pub issue_critical: String,
    pub issue_warning: String,
    pub errors: Plural,
    pub warnings: Plural,
}

impl Default for FieldWords {
    fn default() -> FieldWords {
        FieldWords {
            required: "required".into(),
            issue_critical: "Error: ".into(),
            issue_warning: "Warning: ".into(),
            errors: Plural::new("{count} error", "{count} errors"),
            warnings: Plural::new("{count} warning", "{count} warnings"),
        }
    }
}

/// How required is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RequiredMark {
    #[default]
    Star,
    Word,
}

/// Where a field's issues are said (`issuePlacement`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IssuePlacement {
    /// The issue mark at the control's end with its popover, so a form never changes height.
    #[default]
    Mark,
    /// Each issue a line under the control, for a narrow place where the mark has no room.
    Below,
}

/// Which of the field's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldFocus {
    #[default]
    None,
    Control,
    /// The issue mark, the stop after the control while an issue shows.
    Mark,
}

/// What a key did to the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldEvent {
    /// The field does not answer this key; the app may.
    Ignored,
    /// The cursor moved.
    Moved,
    /// The value changed.
    Edited,
    /// Enter in the control: the app's `onEnter`.
    Enter,
    /// Escape in the control: the app's `onEscape`.
    Escape,
    IssuesOpened,
    IssuesClosed,
}

/// The value, the cursor and the focus: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct FieldState {
    value: String,
    /// The cursor, a byte offset on a char boundary.
    cursor: usize,
    /// The first column of the value the control shows.
    scroll: usize,
    pub focus: FieldFocus,
    pub issue_open: bool,
    cursor_at: Option<Position>,
    mark_at: Option<Rect>,
    /// A text area's first line in view, and the columns its lines wrap at (from the last frame).
    top: usize,
    wrap: usize,
}

/// A text area's lines as drawn: each a byte range of the value, a paragraph broken where it
/// reaches `width` columns. A line ends before its newline.
fn visual_lines(value: &str, width: usize) -> Vec<(usize, usize)> {
    let width = width.max(1);
    let mut out = Vec::new();
    let mut start = 0;
    let mut used = 0;
    for (i, c) in value.char_indices() {
        if c == '\n' {
            out.push((start, i));
            start = i + 1;
            used = 0;
            continue;
        }
        let w = text::char_width(c);
        if used + w > width {
            out.push((start, i));
            start = i;
            used = 0;
        }
        used += w;
    }
    out.push((start, value.len()));
    out
}

/// The line the cursor at byte `at` stands on: at a wrapped line's end it is the next line's start.
fn line_of(lines: &[(usize, usize)], at: usize) -> usize {
    let mut found = 0;
    for (k, &(a, b)) in lines.iter().enumerate() {
        if at >= a && (at < b || (at == b && lines.get(k + 1).is_none_or(|n| n.0 > b))) {
            return k;
        }
        if at >= a {
            found = k;
        }
    }
    found
}

impl FieldState {
    /// A state holding `value`, the cursor at its end.
    pub fn new(value: impl Into<String>) -> FieldState {
        let value = value.into();
        FieldState {
            cursor: value.len(),
            value,
            ..FieldState::default()
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    /// The cursor, a byte offset into the value on a char boundary.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set_value(&mut self, value: impl Into<String>) {
        self.value = value.into();
        self.cursor = self.value.len();
    }

    pub fn focused(mut self, focus: FieldFocus) -> FieldState {
        self.focus = focus;
        self
    }

    /// The issue popover open (held from outside, as `issueOpen` is).
    pub fn issue_open(mut self, open: bool) -> FieldState {
        self.issue_open = open;
        self
    }

    /// Where the terminal's cursor goes after the field is drawn, while the control has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// Where the issue mark was drawn, while an issue shows.
    pub fn mark_area(&self) -> Option<Rect> {
        self.mark_at
    }

    fn prev_boundary(&self) -> usize {
        self.value[..self.cursor].char_indices().last().map_or(0, |(i, _)| i)
    }

    fn next_boundary(&self) -> usize {
        self.value[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |c| self.cursor + c.len_utf8())
    }

    /// Answer a key the field's focused stop received.
    pub fn handle(&mut self, field: &TextField, key: KeyPress) -> FieldEvent {
        if key.alt {
            return FieldEvent::Ignored;
        }
        if self.issue_open && key.is(Key::Escape) {
            self.issue_open = false;
            return FieldEvent::IssuesClosed;
        }
        match self.focus {
            FieldFocus::None => FieldEvent::Ignored,
            FieldFocus::Mark if key.is_press() && field.marked() => {
                self.issue_open = !self.issue_open;
                if self.issue_open {
                    FieldEvent::IssuesOpened
                } else {
                    FieldEvent::IssuesClosed
                }
            }
            FieldFocus::Mark => FieldEvent::Ignored,
            FieldFocus::Control if field.shut() || key.ctrl => FieldEvent::Ignored,
            // Busy: Enter and Escape call nothing until the work is done.
            FieldFocus::Control if field.busy.is_some() && (key.is(Key::Enter) || key.is(Key::Escape)) => {
                FieldEvent::Ignored
            }
            FieldFocus::Control if field.multiline.is_some() => self.handle_area(field, key),
            FieldFocus::Control => match key.key {
                Key::Enter => FieldEvent::Enter,
                Key::Escape => FieldEvent::Escape,
                Key::Left => {
                    self.cursor = self.prev_boundary();
                    FieldEvent::Moved
                }
                Key::Right => {
                    self.cursor = self.next_boundary();
                    FieldEvent::Moved
                }
                Key::Home => {
                    self.cursor = 0;
                    FieldEvent::Moved
                }
                Key::End => {
                    self.cursor = self.value.len();
                    FieldEvent::Moved
                }
                _ if field.holds() => FieldEvent::Ignored,
                Key::Char(c) => {
                    self.value.insert(self.cursor, c);
                    self.cursor += c.len_utf8();
                    FieldEvent::Edited
                }
                Key::Backspace if self.cursor > 0 => {
                    let from = self.prev_boundary();
                    self.value.replace_range(from..self.cursor, "");
                    self.cursor = from;
                    FieldEvent::Edited
                }
                Key::Delete if self.cursor < self.value.len() => {
                    let to = self.next_boundary();
                    self.value.replace_range(self.cursor..to, "");
                    FieldEvent::Edited
                }
                _ => FieldEvent::Ignored,
            },
        }
    }
}

impl FieldState {
    /// Text pasted at the cursor: control characters left out, and newlines too in a one-line
    /// input (a text area keeps them).
    pub fn paste(&mut self, field: &TextField, text: &str) -> FieldEvent {
        if field.shut() || field.holds() || self.focus != FieldFocus::Control {
            return FieldEvent::Ignored;
        }
        let keep = |c: char| !c.is_control() || (c == '\n' && field.multiline.is_some());
        let text: String = text.replace("\r\n", "\n").chars().filter(|&c| keep(c)).collect();
        if text.is_empty() {
            return FieldEvent::Ignored;
        }
        self.value.insert_str(self.cursor, &text);
        self.cursor += text.len();
        FieldEvent::Edited
    }

    /// A key in a text area: Enter starts a line, Up and Down move between lines, Home and End go
    /// to a line's ends; the rest as in a one-line input.
    fn handle_area(&mut self, field: &TextField, key: KeyPress) -> FieldEvent {
        let lines = visual_lines(&self.value, self.wrap.max(1));
        let at = line_of(&lines, self.cursor);
        let col = text::width(&self.value[lines[at].0..self.cursor]);
        let to_col = |s: &FieldState, line: (usize, usize), col: usize| {
            let mut used = 0;
            for (i, c) in s.value[line.0..line.1].char_indices() {
                let w = text::char_width(c);
                if used + w > col {
                    return line.0 + i;
                }
                used += w;
            }
            line.1
        };
        match key.key {
            Key::Escape => FieldEvent::Escape,
            Key::Up if at > 0 => {
                self.cursor = to_col(self, lines[at - 1], col);
                FieldEvent::Moved
            }
            Key::Down if at + 1 < lines.len() => {
                self.cursor = to_col(self, lines[at + 1], col);
                FieldEvent::Moved
            }
            Key::Up | Key::Down => FieldEvent::Ignored,
            Key::Home => {
                self.cursor = lines[at].0;
                FieldEvent::Moved
            }
            Key::End => {
                self.cursor = lines[at].1;
                FieldEvent::Moved
            }
            Key::Enter if !field.holds() => {
                self.value.insert(self.cursor, '\n');
                self.cursor += 1;
                FieldEvent::Edited
            }
            Key::Left => {
                self.cursor = self.prev_boundary();
                FieldEvent::Moved
            }
            Key::Right => {
                self.cursor = self.next_boundary();
                FieldEvent::Moved
            }
            _ if field.holds() => FieldEvent::Ignored,
            Key::Char(c) => {
                self.value.insert(self.cursor, c);
                self.cursor += c.len_utf8();
                FieldEvent::Edited
            }
            Key::Backspace if self.cursor > 0 => {
                let from = self.prev_boundary();
                self.value.replace_range(from..self.cursor, "");
                self.cursor = from;
                FieldEvent::Edited
            }
            Key::Delete if self.cursor < self.value.len() => {
                let to = self.next_boundary();
                self.value.replace_range(self.cursor..to, "");
                FieldEvent::Edited
            }
            _ => FieldEvent::Ignored,
        }
    }
}

/// What a line of the issues under the control says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BelowLine {
    Text(Tone),
    Detail,
    Actions,
}

/// A labeled text input. Build it each frame and draw it with its [`FieldState`].
#[derive(Debug, Clone)]
pub struct TextField<'a> {
    look: &'a Look,
    label: String,
    hint: Option<String>,
    key_hint: bool,
    description: Option<String>,
    help: Option<String>,
    fallback: Option<String>,
    required: bool,
    required_mark: RequiredMark,
    issues: Vec<Issue>,
    placeholder: Option<String>,
    read_only: bool,
    /// Work on the value under way, for this many ms: its text held, a spinner at the end.
    busy: Option<u64>,
    disabled: bool,
    /// Why it cannot be used now: shut, yet a stop that says it.
    reason: Option<String>,
    placement: IssuePlacement,
    words: FieldWords,
    multiline: Option<(u16, u16)>,
    masked: bool,
    /// In a row of fields: the description rows the row gives each, so their controls stand level.
    in_row: Option<u16>,
    /// The control alone, for a row that names it.
    bare: bool,
}

impl<'a> TextField<'a> {
    pub fn new(look: &'a Look, label: impl Into<String>) -> TextField<'a> {
        TextField {
            look,
            label: label.into(),
            hint: None,
            key_hint: false,
            description: None,
            help: None,
            fallback: None,
            required: false,
            required_mark: RequiredMark::Star,
            issues: Vec::new(),
            placeholder: None,
            read_only: false,
            busy: None,
            disabled: false,
            reason: None,
            placement: IssuePlacement::Mark,
            words: FieldWords::default(),
            multiline: None,
            masked: false,
            in_row: None,
            bare: false,
        }
    }

    /// Beside the label: a unit, a format, a default.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// The hint is a setting's key, never translated.
    pub fn key_hint(mut self, key: impl Into<String>) -> Self {
        self.hint = Some(key.into());
        self.key_hint = true;
        self
    }

    /// Between label and control: what the question asks.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Under the control: what a right answer looks like.
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Under the help: what applies when the field is left empty.
    pub fn fallback(mut self, fallback: impl Into<String>) -> Self {
        self.fallback = Some(fallback.into());
        self
    }

    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.required = true;
        self.required_mark = mark;
        self
    }

    /// One critical issue: the value is refused.
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        if let Some(e) = error {
            self.issues.push(Issue::critical(e));
        }
        self
    }

    /// Several issues; the worst sets the control's look.
    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.issues.extend(issues);
        self
    }

    /// An example in the empty control; never instead of a label.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Work on the value under way (a save, a check), for `elapsed_ms` so far (`busy`): its text
    /// held as read only holds it, a spinner at the control's end in its `spinner` paint, focus
    /// kept; Enter and Escape call nothing until it is done.
    pub fn busy(mut self, busy: bool, elapsed_ms: u64) -> Self {
        self.busy = busy.then_some(elapsed_ms);
        self
    }

    /// Whether the value is held from edits: read only, or busy.
    fn holds(&self) -> bool {
        self.read_only || self.busy.is_some()
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Why it cannot be used now, in the app's words (`reason`): the field is shut as disabled
    /// draws it, its words on the rows under the label, and the control stays a stop that says
    /// them in the status line. Prefer it to [`TextField::disabled`], which leaves the tab order.
    pub fn reason(mut self, reason: Option<impl Into<String>>) -> Self {
        self.reason = reason.map(Into::into);
        self
    }

    /// Where the issues are said: the mark at the control's end (the default), or each a line
    /// under the control.
    pub fn issue_placement(mut self, placement: IssuePlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Shut: disabled, or by a reason.
    fn shut(&self) -> bool {
        self.disabled || self.reason.is_some()
    }

    /// Whether the issues stand behind the mark: an issue, placed at the mark.
    fn marked(&self) -> bool {
        self.has_issues() && self.placement == IssuePlacement::Mark
    }

    /// The reason's lines at `width` columns.
    fn reason_lines(&self, width: u16) -> Vec<String> {
        self.reason
            .as_ref()
            .map_or_else(Vec::new, |r| text::wrap(r, width.max(1) as usize))
    }

    /// The issues' lines under the control with `issuePlacement` below, at `width` columns: each
    /// its tone (on the line its mark leads), whether it is an action's line, and its words.
    fn below_lines(&self, width: u16) -> Vec<(Option<Tone>, BelowLine, String)> {
        if self.placement != IssuePlacement::Below {
            return Vec::new();
        }
        let room = width.saturating_sub(2).max(1) as usize;
        let mut out = Vec::new();
        for issue in &self.issues {
            for (k, line) in text::wrap(&issue.text, room).into_iter().enumerate() {
                out.push(((k == 0).then_some(issue.tone), BelowLine::Text(issue.tone), line));
            }
            if let Some(d) = &issue.detail {
                for line in text::wrap(d, room) {
                    out.push((None, BelowLine::Detail, line));
                }
            }
            // The actions two columns apart, as many to a line as fit.
            let mut line = String::new();
            for a in &issue.actions {
                let a = text::truncate(a, room, self.look.glyphs().ellipsis);
                if !line.is_empty() && text::width(&line) + 2 + text::width(&a) > room {
                    out.push((None, BelowLine::Actions, std::mem::take(&mut line)));
                }
                if !line.is_empty() {
                    line.push_str("  ");
                }
                line.push_str(&a);
            }
            if !line.is_empty() {
                out.push((None, BelowLine::Actions, line));
            }
        }
        out
    }

    /// A secret (a token, a password): each character drawn as the bullet, one column each, the
    /// value itself never on screen. One line. sokkel-tui's reading (proposal c6): the contract's
    /// text field has no masked input yet.
    pub fn masked(mut self, on: bool) -> Self {
        self.masked = on;
        self
    }

    /// In a row of fields (`inRow`): the field takes `description_rows` rows for its description,
    /// the most any field in the row needs ([`TextField::level`]), so the controls stand level.
    pub fn in_row(mut self, description_rows: u16) -> Self {
        self.in_row = Some(description_rows);
        self
    }

    /// The control alone, with no label row, description, help or fallback: for a property row, a
    /// schema form's inline row or a table cell that names the input itself. The label still names
    /// it (its issues are said after it in the status line), and the issue mark stays at the
    /// control's end. sokkel-tui's reading (proposal c46): the contract's text field has no bare
    /// form yet, as the number field's `bare` is.
    pub fn bare(mut self, on: bool) -> Self {
        self.bare = on;
        self
    }

    pub fn is_bare(&self) -> bool {
        self.bare
    }

    /// The same field's words on parts/secret-field: its label, hint, description, help,
    /// placeholder, required mark, issues, words and read only or disabled, for a part that asks
    /// for a secret where it would ask for text (the prompt's `secret`).
    pub(crate) fn as_secret(&self) -> crate::secret_field::SecretField<'a> {
        let mut s = crate::secret_field::SecretField::new(self.look, self.label.clone())
            .issues(self.issues.clone())
            .read_only(self.holds())
            .disabled(self.shut())
            .bare(self.bare)
            .field_words(self.words.clone());
        if let Some(h) = &self.hint {
            s = s.hint(h.clone());
        }
        if let Some(d) = &self.description {
            s = s.description(d.clone());
        }
        if let Some(h) = &self.help {
            s = s.help(h.clone());
        }
        if let Some(p) = &self.placeholder {
            s = s.placeholder(p.clone());
        }
        if self.required {
            s = s.required(self.required_mark);
        }
        s
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// The rows its description wraps to at `width` columns.
    pub fn description_rows(&self, width: u16) -> u16 {
        self.description
            .as_ref()
            .map_or(0, |t| text::wrap(t, width as usize).len() as u16)
    }

    /// The description rows a row of fields shares: the most any of them needs at its width.
    pub fn level<'f>(fields: impl IntoIterator<Item = (&'f TextField<'f>, u16)>) -> u16 {
        fields
            .into_iter()
            .map(|(f, w)| f.description_rows(w))
            .max()
            .unwrap_or(0)
    }

    /// A text area: at least `rows` lines, growing with its text up to `max_rows`, then
    /// scrolling. Enter starts a new line.
    pub fn multiline(mut self, rows: u16, max_rows: u16) -> Self {
        self.multiline = Some((rows.max(1), max_rows.max(rows.max(1))));
        self
    }

    pub fn words(mut self, words: FieldWords) -> Self {
        self.words = words;
        self
    }

    pub fn has_issues(&self) -> bool {
        !self.issues.is_empty()
    }

    /// The worst issue's tone.
    pub fn worst(&self) -> Option<Tone> {
        self.issues.iter().map(|i| i.tone).max()
    }

    /// How many stops Tab makes in it: none disabled, the control (shut by a reason, still a stop
    /// that says it), and the mark with an issue behind it.
    pub fn stops(&self) -> usize {
        if self.disabled {
            0
        } else {
            1 + usize::from(self.marked() && self.reason.is_none())
        }
    }

    /// Every issue said as one sentence, each after its tone's word: the mark's name.
    pub fn mark_name(&self) -> Option<String> {
        if self.issues.is_empty() {
            return None;
        }
        let said: Vec<String> = self
            .issues
            .iter()
            .map(|i| {
                let lead = match i.tone {
                    Tone::Critical => &self.words.issue_critical,
                    Tone::Warning => &self.words.issue_warning,
                };
                format!("{lead}{}", i.text)
            })
            .collect();
        Some(said.join(" "))
    }

    /// What the status line says while the field has focus: its issues, on the control or the
    /// mark (principle 23).
    pub fn tip(&self, state: &FieldState) -> Option<String> {
        if state.focus == FieldFocus::None {
            return None;
        }
        self.reason.clone().or_else(|| self.mark_name())
    }

    /// The rows it takes at `width` columns, a text area at its fewest.
    pub fn height(&self, width: u16) -> u16 {
        if self.bare {
            return self.multiline.map_or(1, |(rows, _)| rows);
        }
        let w = width as usize;
        let lines = |t: &Option<String>| t.as_ref().map_or(0, |t| text::wrap(t, w).len());
        let control = self.multiline.map_or(1, |(rows, _)| rows);
        let description = self.in_row.map_or(lines(&self.description), |r| r as usize);
        let reason = self.reason_lines(width).len();
        let below = self.below_lines(width).len();
        (1 + description + reason + control as usize + below + lines(&self.help) + lines(&self.fallback)) as u16
    }

    /// The rows it takes at `width` columns holding `state`'s value: a text area grows with it.
    pub fn height_with(&self, width: u16, state: &FieldState) -> u16 {
        self.height(width) - self.multiline.map_or(1, |(r, _)| r) + self.control_rows(width, state)
    }

    fn area_room(&self, width: u16) -> usize {
        width.saturating_sub(2 + if self.marked() { 2 } else { 0 }) as usize
    }

    fn control_rows(&self, width: u16, state: &FieldState) -> u16 {
        match self.multiline {
            None => 1,
            Some((rows, max)) => {
                let n = visual_lines(&state.value, self.area_room(width)).len() as u16;
                n.clamp(rows, max)
            }
        }
    }

    /// The issue popover, while it is open: draw it after everything else.
    pub fn popover<'f>(&'f self, state: &FieldState) -> Option<IssuePopover<'f, 'a>> {
        let anchor = state.mark_at?;
        (state.issue_open && self.marked()).then(|| IssuePopover::new(self.look, &self.issues[..], anchor))
    }

    fn control_state(&self, focus: bool) -> &'static str {
        if self.shut() {
            return "disabled";
        }
        match (self.worst(), focus) {
            (Some(Tone::Critical), true) => "invalid+focus",
            (Some(Tone::Critical), false) => "invalid",
            (Some(Tone::Warning), true) => "warning+focus",
            (Some(Tone::Warning), false) => "warning",
            (None, true) => "focus",
            (None, false) => "rest",
        }
    }

    /// A piece's color at rest, or faded while the field is disabled (a reason shuts the control
    /// alone: the label, the reason and the help stay legible).
    fn piece(&self, piece: &str, field: &str) -> Rgba {
        let key = format!("text-field.base.rest.{piece}");
        let c = if self.disabled {
            self.look.faded(&key, field).or_else(|| self.look.paint(&key, field))
        } else {
            self.look.paint(&key, field)
        };
        c.unwrap_or_else(|| panic!("the contract paints no {field} for the text field's {piece}"))
    }

    /// The columns `value` takes as drawn: a masked one a column a character.
    fn shown_width(&self, value: &str) -> usize {
        if self.masked {
            value.chars().count()
        } else {
            text::width(value)
        }
    }

    /// A text area: each row with the edge at its ends, the value's lines wrapped at its room, the
    /// cursor's line kept in view.
    fn draw_area(
        &self,
        buf: &mut Buffer,
        rect: Rect,
        state: &mut FieldState,
        focus: bool,
        c: (Rgba, Rgba, Rgba, Rgba),
    ) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let (ground, edge, ink, quiet) = c;
        buf.set_style(rect, Style::new().bg(t(ground)));
        let edge_style = Style::new().bg(t(ground)).fg(t(edge));
        for y in rect.y..rect.bottom() {
            buf[(rect.x, y)].set_symbol(glyphs.edge_start).set_style(edge_style);
            buf[(rect.right() - 1, y)]
                .set_symbol(glyphs.edge_end)
                .set_style(edge_style);
        }
        let room = self.area_room(rect.width);
        state.wrap = room;
        let body = TextRole::Body.style(look);
        let start = rect.x + 1;
        if state.value.is_empty() {
            if let Some(p) = &self.placeholder {
                for (k, line) in text::wrap(p, room).into_iter().take(rect.height as usize).enumerate() {
                    buf.set_stringn(start, rect.y + k as u16, line, room, body.fg(t(quiet)));
                }
            }
            state.top = 0;
        }
        let lines = visual_lines(&state.value, room);
        let at = line_of(&lines, state.cursor);
        let view = rect.height as usize;
        if at < state.top {
            state.top = at;
        } else if at >= state.top + view {
            state.top = at + 1 - view;
        }
        if !state.value.is_empty() {
            for (k, &(a, b)) in lines.iter().enumerate().skip(state.top).take(view) {
                let y = rect.y + (k - state.top) as u16;
                buf.set_stringn(start, y, &state.value[a..b], room, body.fg(t(ink)));
            }
        }
        if focus {
            let col = text::width(&state.value[lines[at].0..state.cursor]) as u16;
            state.cursor_at = Some(Position::new(start + col, rect.y + (at - state.top) as u16));
        }
        // The issue mark, in the first row's end.
        if let Some(worst) = self.worst().filter(|_| self.marked()) {
            let mx = rect.right() - 3;
            let key = if worst == Tone::Warning { "warning" } else { "rest" };
            let mi = look
                .paint(&format!("text-field.base.{key}.issueMark"), "ink")
                .unwrap_or(ink);
            let g = match worst {
                Tone::Critical => glyphs.issue_critical,
                Tone::Warning => glyphs.issue_warning,
            };
            buf[(mx + 1, rect.y)]
                .set_symbol(g)
                .set_style(Style::new().fg(t(mi)).bg(t(ground)).add_modifier(Modifier::BOLD));
            state.mark_at = Some(Rect::new(mx, rect.y, 3, 1));
        }
    }

    /// The control's rows from `*y`, which moves past them.
    fn draw_control(&self, buf: &mut Buffer, area: Rect, y: &mut u16, state: &mut FieldState) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        // The control.
        if *y < area.bottom() {
            let focus = state.focus == FieldFocus::Control && !self.shut();
            let key = format!("text-field.base.{}.control", self.control_state(focus));
            let page = look.color("background");
            let field = |f: &str| {
                let c = if self.shut() {
                    look.faded(&key, f)
                } else {
                    look.paint(&key, f)
                };
                c.unwrap_or(page)
            };
            let (ground, edge, ink, quiet) = (field("ground"), field("edge"), field("ink"), field("placeholder"));
            if self.multiline.is_some() {
                let rows = self.control_rows(area.width, state).min(area.bottom() - *y);
                let rect = Rect {
                    y: *y,
                    height: rows,
                    ..area
                };
                self.draw_area(buf, rect, state, focus, (ground, edge, ink, quiet));
                *y += rows;
                return;
            }
            let row = Rect {
                y: *y,
                height: 1,
                ..area
            };
            let y = row.y;
            buf.set_style(row, Style::new().bg(t(ground)));
            let edge_style = Style::new().bg(t(ground)).fg(t(edge));
            buf[(row.x, y)].set_symbol(glyphs.edge_start).set_style(edge_style);
            buf[(row.right() - 1, y)]
                .set_symbol(glyphs.edge_end)
                .set_style(edge_style);

            // The mark: one column, one from the control's end; the value's room ends three
            // columns before the end while an issue shows.
            let mark_w: u16 = if self.marked() { 2 } else { 0 };
            let busy_w: u16 = if self.busy.is_some() { 2 } else { 0 };
            let start = row.x + 1;
            let room = row.width.saturating_sub(2 + mark_w + busy_w) as usize;
            let body = TextRole::Body.style(look);
            if state.value.is_empty() {
                if let Some(p) = &self.placeholder {
                    let p = text::truncate(p, room, glyphs.ellipsis);
                    buf.set_stringn(start, y, p, room, body.fg(t(quiet)));
                }
                state.scroll = 0;
            } else {
                // Keep the cursor in view: the window follows it. A masked value is drawn as one
                // bullet a character.
                let shown: String = if self.masked {
                    glyphs.mask.repeat(state.value.chars().count())
                } else {
                    state.value.clone()
                };
                let at = self.shown_width(&state.value[..state.cursor]);
                if at < state.scroll {
                    state.scroll = at;
                } else if room > 0 && at >= state.scroll + room {
                    state.scroll = at + 1 - room;
                }
                let mut col = 0;
                let mut x = start;
                for c in shown.chars() {
                    let w = text::char_width(c);
                    if col >= state.scroll && col + w <= state.scroll + room {
                        let mut b = [0u8; 4];
                        buf[(x, y)].set_symbol(c.encode_utf8(&mut b)).set_style(body.fg(t(ink)));
                        x += w as u16;
                    }
                    col += w;
                }
            }
            if focus {
                let at = self.shown_width(&state.value[..state.cursor]);
                state.cursor_at = Some(Position::new(start + (at - state.scroll) as u16, y));
            }

            // Busy: the spinner at the control's end, before the issue mark where one shows.
            if let Some(ms) = self.busy {
                let sx = row.right().saturating_sub(2 + if mark_w > 0 { 3 } else { 0 });
                let ink = look
                    .paint("text-field.base.rest.spinner", "ink")
                    .unwrap_or_else(|| look.color("muted-foreground"));
                buf.set_string(sx, y, look.spinner_frame(ms), Style::new().bg(t(ground)).fg(t(ink)));
            }

            // The issue mark, inside the control's end.
            if let Some(worst) = self.worst().filter(|_| self.marked()) {
                // The glyph one column in from the end; the cells either side are its ring's.
                let mx = row.right() - 3;
                let mark_rest = if worst == Tone::Warning { "warning" } else { "rest" };
                let mark_ground = if state.issue_open {
                    look.paint("text-field.base.issueOpen.issueMark", "ground")
                        .unwrap_or(ground)
                } else {
                    ground
                };
                let mark_ink = look
                    .paint(&format!("text-field.base.{mark_rest}.issueMark"), "ink")
                    .unwrap_or(ink);
                let glyph = match worst {
                    Tone::Critical => glyphs.issue_critical,
                    Tone::Warning => glyphs.issue_warning,
                };
                let mark_style = Style::new().bg(t(mark_ground)).fg(t(mark_ink));
                buf[(mx + 1, y)]
                    .set_symbol(glyph)
                    .set_style(mark_style.add_modifier(Modifier::BOLD));
                if state.focus == FieldFocus::Mark {
                    let ring = look.ring("text-field.base.focus.issueMark", "ring").unwrap_or(mark_ink);
                    let ring_style = Style::new().bg(t(ground)).fg(t(ring));
                    buf[(mx, y)].set_symbol(glyphs.edge_end).set_style(ring_style);
                    buf[(mx + 2, y)].set_symbol(glyphs.edge_start).set_style(ring_style);
                }
                state.mark_at = Some(Rect::new(mx, y, 3, 1));
            }
        }
        if self.multiline.is_none() && *y < area.bottom() {
            *y += 1;
        }
    }

    /// The issues as lines under the control (`issuePlacement` below), from `*y`.
    fn draw_below(&self, buf: &mut Buffer, area: Rect, y: &mut u16) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let role = TextRole::Help.style(look);
        let tone_ink = |tone: Tone| {
            look.color(match tone {
                Tone::Critical => "critical-ink",
                Tone::Warning => "warning-ink",
            })
        };
        for (lead, kind, line) in self.below_lines(area.width) {
            if *y >= area.bottom() {
                return;
            }
            if let Some(tone) = lead {
                let g = match tone {
                    Tone::Critical => glyphs.issue_critical,
                    Tone::Warning => glyphs.issue_warning,
                };
                buf.set_string(area.x, *y, g, Style::new().fg(t(tone_ink(tone))));
            }
            let style = match kind {
                BelowLine::Text(tone) => role.fg(t(tone_ink(tone))),
                BelowLine::Detail => role.fg(t(self.piece("help", "ink"))),
                BelowLine::Actions => role.fg(t(look.color("foreground"))).add_modifier(Modifier::UNDERLINED),
            };
            let room = area.width.saturating_sub(2) as usize;
            if kind == BelowLine::Actions {
                // Each action underlined on its own, the columns between them plain.
                let mut x = area.x + 2;
                for (k, part) in line.split("  ").enumerate() {
                    if k > 0 {
                        x += 2;
                    }
                    buf.set_stringn(x, *y, part, area.right().saturating_sub(x) as usize, style);
                    x += text::width(part) as u16;
                }
            } else {
                buf.set_stringn(area.x + 2, *y, line, room, style);
            }
            *y += 1;
        }
    }

    fn put_lines(
        &self,
        buf: &mut Buffer,
        area: Rect,
        y: &mut u16,
        words: &Option<String>,
        piece: &str,
        role: TextRole,
    ) {
        let Some(words) = words else { return };
        let look = self.look;
        let style = role.style(look).fg(look.terminal(self.piece(piece, "ink")));
        for line in text::wrap(words, area.width as usize) {
            if *y >= area.bottom() {
                return;
            }
            buf.set_stringn(area.x, *y, line, area.width as usize, style);
            *y += 1;
        }
    }
}

impl StatefulWidget for &TextField<'_> {
    type State = FieldState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut FieldState) {
        let area = area.intersection(buf.area);
        state.cursor_at = None;
        state.mark_at = None;
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let mut y = area.y;
        if self.bare {
            self.draw_control(buf, area, &mut y, state);
            return;
        }

        // The label row: label, the required mark, the hint.
        let label_style = TextRole::Label.style(look).fg(t(self.piece("label", "ink")));
        let mut spans = vec![Span::styled(self.label.clone(), label_style)];
        if self.required {
            spans.push(match self.required_mark {
                RequiredMark::Star => {
                    Span::styled(glyphs.required, Style::new().fg(t(self.piece("requiredStar", "ink"))))
                }
                RequiredMark::Word => Span::styled(
                    format!(" {}", self.words.required),
                    TextRole::Help.style(look).fg(t(self.piece("requiredWord", "ink"))),
                ),
            });
        }
        if let Some(hint) = &self.hint {
            // A key hint is the code face in muted-foreground: the description's ink.
            let ink = self.piece(if self.key_hint { "description" } else { "hint" }, "ink");
            spans.push(Span::raw(" "));
            spans.push(Span::styled(hint.clone(), TextRole::Help.style(look).fg(t(ink))));
        }
        buf.set_line(area.x, y, &Line::from(spans), area.width);
        y += 1;

        let from = y;
        self.put_lines(buf, area, &mut y, &self.description, "description", TextRole::Body);
        if let Some(rows) = self.in_row {
            y = (from + rows).min(area.bottom());
        }
        let help = TextRole::Help.style(look).fg(t(self.piece("help", "ink")));
        for line in self.reason_lines(area.width) {
            if y >= area.bottom() {
                return;
            }
            buf.set_stringn(area.x, y, line, area.width as usize, help);
            y += 1;
        }

        let control_y = y;
        self.draw_control(buf, area, &mut y, state);
        // Keyboard focus on a shut control: the ring beside it, as on a shut button.
        if self.reason.is_some() && state.focus == FieldFocus::Control && control_y < area.bottom() {
            let ring = look
                .ring("text-field.base.focus.control", "ring")
                .unwrap_or_else(|| look.color("ring"));
            for row in control_y..y.max(control_y + 1).min(area.bottom()) {
                crate::field_frame::draw_ring(
                    look,
                    buf,
                    Rect {
                        y: row,
                        height: 1,
                        ..area
                    },
                    ring,
                );
            }
        }
        self.draw_below(buf, area, &mut y);
        self.put_lines(buf, area, &mut y, &self.help, "help", TextRole::Help);
        self.put_lines(buf, area, &mut y, &self.fallback, "fallback", TextRole::Help);
    }
}

/// The issue mark's popover: each issue's text, its detail, and its actions. Drawn last, over
/// what lies below the field, below the mark and aligned to its end, or above it when there is
/// no room below.
#[derive(Debug, Clone)]
pub struct IssuePopover<'f, 'a> {
    look: &'a Look,
    issues: std::borrow::Cow<'f, [Issue]>,
    anchor: Rect,
}

impl<'f, 'a> IssuePopover<'f, 'a> {
    /// The popover of `issues` for a mark drawn at `anchor`: any field's issue mark.
    pub fn new(look: &'a Look, issues: impl Into<std::borrow::Cow<'f, [Issue]>>, anchor: Rect) -> IssuePopover<'f, 'a> {
        IssuePopover {
            look,
            issues: issues.into(),
            anchor,
        }
    }

    /// Where it lands on a screen of `screen`.
    pub fn area(&self, screen: Rect) -> Rect {
        let w = crate::cells::cols(320.0)
            .min(screen.width.saturating_sub(crate::cells::cols(32.0)))
            .max(12);
        let h = self.lines(w).len() as u16 + 2;
        let x = self.anchor.right().saturating_sub(w).max(screen.x);
        let below = self.anchor.bottom();
        let y = if below + h <= screen.bottom() {
            below
        } else {
            self.anchor.y.saturating_sub(h).max(screen.y)
        };
        Rect::new(x, y, w, h).intersection(screen)
    }

    fn lines(&self, width: u16) -> Vec<Line<'static>> {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let pop = "text-field.base.rest.issuePopover";
        let ink = look
            .paint(pop, "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let quiet = look.color("muted-foreground");
        let room = width.saturating_sub(4) as usize;
        let mut out = Vec::new();
        for (n, issue) in self.issues.iter().enumerate() {
            if n > 0 {
                out.push(Line::raw(""));
            }
            let (glyph, tone_ink) = match issue.tone {
                Tone::Critical => (glyphs.issue_critical, "critical-ink"),
                Tone::Warning => (glyphs.issue_warning, "warning-ink"),
            };
            let lead = Style::new().fg(t(look.color(tone_ink)));
            let words = TextRole::Label.style(look).fg(t(ink));
            for (i, line) in text::wrap(&issue.text, room.saturating_sub(2)).into_iter().enumerate() {
                out.push(Line::from(vec![
                    Span::styled(if i == 0 { glyph } else { " " }, lead),
                    Span::raw(" "),
                    Span::styled(line, words),
                ]));
            }
            let help = TextRole::Help.style(look);
            if let Some(detail) = &issue.detail {
                for line in text::wrap(detail, room.saturating_sub(2)) {
                    out.push(Line::from(vec![Span::raw("  "), Span::styled(line, help.fg(t(quiet)))]));
                }
            }
            if !issue.actions.is_empty() {
                let mut spans = vec![Span::raw("  ")];
                for (i, a) in issue.actions.iter().enumerate() {
                    if i > 0 {
                        spans.push(Span::raw("  "));
                    }
                    spans.push(Span::styled(
                        a.clone(),
                        help.fg(t(ink)).add_modifier(Modifier::UNDERLINED),
                    ));
                }
                out.push(Line::from(spans));
            }
        }
        out
    }
}

impl Widget for IssuePopover<'_, '_> {
    fn render(self, screen: Rect, buf: &mut Buffer) {
        let area = self.area(screen.intersection(buf.area));
        if area.width < 4 || area.height < 3 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let pop = "text-field.base.rest.issuePopover";
        let ground = look.paint(pop, "ground").unwrap_or_else(|| look.color("popover"));
        let edge = look.paint(pop, "edge").unwrap_or(ground);
        // The border's cells stand on the page; only the inside wears the popover's ground.
        let page = look.color("background");
        Clear.render(area, buf);
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(page)));
        let inner = block.inner(area);
        block.render(area, buf);
        buf.set_style(inner, Style::new().bg(t(ground)));
        let inner = Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(2),
            ..inner
        };
        for (i, line) in self.lines(area.width).into_iter().enumerate() {
            let y = inner.y + i as u16;
            if y >= inner.bottom() {
                break;
            }
            buf.set_line(inner.x, y, &line, inner.width);
        }
    }
}
