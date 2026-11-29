//! TagsField, from sokkel-design `parts/tags-field` (preview).
//!
//! Several short values typed into one field, each a chip: Enter or a comma adds one, Backspace in
//! an empty input takes the last off, and suggestions are offered as the viewer types. The field
//! frame is the one every field shares (label, hint, description, control, help, issue mark), its
//! pieces in the field's paints (`text-field.base.*`); a refused tag is said by the mark, never by
//! a line inserted under the control.
//!
//! In cells (its spec's `cells` note, from sokkel-tui's proposal c9) the
//! control is one row while the chips and the input fit, wrapping to more rows when they do not;
//! the 4 px between rows is no blank row. Each row draws the frame's edge at its ends, in its pad
//! cells, as a text area's rows do. The chips stand a column apart (4 px rounds up to one) and the
//! input takes the rest of the last row, never narrower than 96 px (11 columns); its own 4 px
//! padding is no cell, as a popup's is. A chip is its label and the remove button (`x`) a column
//! after it, padded a column each side, on the neutral chip's ground flattened over the field
//! (`flatOn.field`, the chip's `alsoStandsOn`). The remove button
//! takes no stop of its own: Backspace takes tags off from the keyboard, and a press on the `x`
//! takes that one. Its ink is the chip tone's remove at 70 percent, folded over the chip
//! (`solidOn.field`); under the pointer it wears the remove's hover ground over the field, and its name is
//! said in the status line ([`TagsField::tip`]). Keyboard focus is the focus edge and the ring
//! beside each row's ends; without color, the control in reverse video. The issue mark is a column
//! at the last row's end and takes its room from the input, so an issue never changes the rows.
//! The suggestions are a box under the control (the 4 px above it is no row), at the control's
//! width, rounded by `radius-control`, without its shadow; the marked one (by the arrows or under the
//! pointer) on the option's `marked` ground, reversed without color. A refused tag edges the frame
//! in its `refused` paint; a warning paints nothing on the frame. Draw them last,
//! over what lies below, with [`TagsField::list`].

use crate::cells;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, Plural, TextRole};
use crate::text_field::{FieldWords, Issue, RequiredMark, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, StatefulWidget, Widget};

/// The most suggestions the list shows.
pub const MAX_SUGGESTIONS: usize = 6;

/// The words a tags field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagsWords {
    /// A remove button's name, `{tag}` written in.
    pub remove: String,
    /// A tag refused as in already, `{tag}` written in.
    pub duplicate: String,
    /// A tag refused past `max`, `{count}` written in.
    /// `{count}` written in: one or several.
    pub full: Plural,
    /// The suggestions list's name.
    pub suggestions: String,
}

impl Default for TagsWords {
    fn default() -> TagsWords {
        TagsWords {
            remove: "Remove {tag}".into(),
            duplicate: "{tag} is in already".into(),
            full: Plural::new("Up to {count} tag", "Up to {count} tags"),
            suggestions: "Suggestions".into(),
        }
    }
}

/// Why a tag was not added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The tag is in already.
    Duplicate(String),
    /// The field holds `max` tags.
    Full(usize),
}

/// What a key or a press did to the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagsEvent {
    /// The field does not answer this; the app may.
    Ignored,
    /// The typed text changed.
    Edited,
    /// The cursor moved in the input.
    Moved,
    /// A suggestion was marked.
    Marked,
    /// The pointer came onto or left a remove button.
    Hovered,
    /// Escape: the typed text cleared, the suggestions closed.
    Cleared,
    /// A press on the control gave the input focus.
    Focused,
    /// This tag is to be added at the end (`onValueChange`).
    Added(String),
    /// The tag at this index is to be taken off (`onValueChange`).
    Removed(usize),
    /// Not added; the issue is said through the field's mark.
    Refused(Refusal),
}

impl TagsEvent {
    /// The change applied to the app's tags; whether they changed.
    pub fn apply(&self, tags: &mut Vec<String>) -> bool {
        match self {
            TagsEvent::Added(t) => {
                tags.push(t.clone());
                true
            }
            TagsEvent::Removed(k) if *k < tags.len() => {
                tags.remove(*k);
                true
            }
            _ => false,
        }
    }
}

/// The typed text, the cursor, the marked suggestion and the focus: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct TagsState {
    input: String,
    /// The cursor, a byte offset on a char boundary.
    cursor: usize,
    scroll: usize,
    /// The input has focus.
    pub focused: bool,
    marked: Option<usize>,
    refusal: Option<String>,
    hover_remove: Option<usize>,
    cursor_at: Option<Position>,
    frame_at: Option<Rect>,
    removes: Vec<(usize, Rect)>,
}

impl TagsState {
    pub fn new() -> TagsState {
        TagsState::default()
    }

    pub fn focused(mut self, focused: bool) -> TagsState {
        self.focused = focused;
        self
    }

    /// What is typed.
    pub fn input(&self) -> &str {
        &self.input
    }

    /// Typed text, the cursor at its end.
    pub fn set_input(&mut self, text: impl Into<String>) {
        self.input = text.into();
        self.cursor = self.input.len();
        self.marked = None;
        self.refusal = None;
    }

    /// The marked suggestion, by its place in the list.
    pub fn marked(&self) -> Option<usize> {
        self.marked
    }

    /// The last refusal's words, until the next edit.
    pub fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    /// The remove button under the pointer, by its tag's index.
    pub fn hovered_remove(&self) -> Option<usize> {
        self.hover_remove
    }

    /// Where the terminal's cursor goes after the field is drawn, while the input has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// Where the control was drawn: the suggestions' anchor.
    pub fn control_area(&self) -> Option<Rect> {
        self.frame_at
    }

    /// Where each remove button was drawn, by its tag's index.
    pub fn remove_areas(&self) -> &[(usize, Rect)] {
        &self.removes
    }

    fn edited(&mut self) -> TagsEvent {
        self.marked = None;
        self.refusal = None;
        TagsEvent::Edited
    }

    fn prev_boundary(&self) -> usize {
        self.input[..self.cursor].char_indices().last().map_or(0, |(i, _)| i)
    }

    fn next_boundary(&self) -> usize {
        self.input[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |c| self.cursor + c.len_utf8())
    }
}

/// Where the pieces of the control stand: rows, and columns from the content's start.
#[derive(Debug, Clone, Default)]
struct Placed {
    rows: u16,
    /// Each chip's row, column and width.
    chips: Vec<(u16, u16, u16)>,
    /// The input's row, column and width.
    input: Option<(u16, u16, u16)>,
}

/// Trimmed: the default `normalize`.
fn trim(s: &str) -> String {
    s.trim().to_string()
}

/// A tags field. Build it each frame from the app's tags and draw it with its [`TagsState`].
#[derive(Debug, Clone)]
pub struct TagsField<'a> {
    look: &'a Look,
    label: String,
    tags: Vec<String>,
    suggestions: Vec<String>,
    max: Option<usize>,
    normalize: fn(&str) -> String,
    disabled: bool,
    placeholder: Option<String>,
    hint: Option<String>,
    description: Option<String>,
    help: Option<String>,
    required: bool,
    required_mark: RequiredMark,
    issues: Vec<Issue>,
    words: TagsWords,
    field_words: FieldWords,
}

impl<'a> TagsField<'a> {
    /// `label` names the field; `tags` are the app's (`value`).
    pub fn new(
        look: &'a Look,
        label: impl Into<String>,
        tags: impl IntoIterator<Item = impl Into<String>>,
    ) -> TagsField<'a> {
        TagsField {
            look,
            label: label.into(),
            tags: tags.into_iter().map(Into::into).collect(),
            suggestions: Vec::new(),
            max: None,
            normalize: trim,
            disabled: false,
            placeholder: None,
            hint: None,
            description: None,
            help: None,
            required: false,
            required_mark: RequiredMark::Star,
            issues: Vec::new(),
            words: TagsWords::default(),
            field_words: FieldWords::default(),
        }
    }

    /// Tags offered as the viewer types.
    pub fn suggestions(mut self, suggestions: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.suggestions = suggestions.into_iter().map(Into::into).collect();
        self
    }

    /// The most tags it takes.
    pub fn max(mut self, max: usize) -> Self {
        self.max = Some(max);
        self
    }

    /// Turns what is typed into a tag; trimmed by default. An empty result adds nothing.
    pub fn normalize(mut self, normalize: fn(&str) -> String) -> Self {
        self.normalize = normalize;
        self
    }

    /// Turned off: no input and no remove buttons.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// An example in the empty input, while there are no tags.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Beside the label: a unit, a format, a default.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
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

    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.required = true;
        self.required_mark = mark;
        self
    }

    /// One critical issue of the app's.
    pub fn error(mut self, error: Option<impl Into<String>>) -> Self {
        if let Some(e) = error {
            self.issues.push(Issue::critical(e));
        }
        self
    }

    /// The app's issues; a refusal is added to them while it stands.
    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.issues.extend(issues);
        self
    }

    pub fn words(mut self, words: TagsWords) -> Self {
        self.words = words;
        self
    }

    /// The field frame's words: the required word, the issues' lead words.
    pub fn field_words(mut self, words: FieldWords) -> Self {
        self.field_words = words;
        self
    }

    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// How many stops Tab makes in it: none disabled, else the input.
    pub fn stops(&self) -> usize {
        usize::from(!self.disabled)
    }

    /// A remove button's name: `Remove harbor`.
    pub fn remove_words(&self, tag: &str) -> String {
        self.words.remove.replace("{tag}", tag)
    }

    /// The suggestions offered for what is typed: those holding it (case aside) and not in
    /// already, up to six. None while nothing is typed.
    pub fn matches(&self, state: &TagsState) -> Vec<String> {
        let typed = state.input.trim().to_lowercase();
        if typed.is_empty() || self.disabled {
            return Vec::new();
        }
        self.suggestions
            .iter()
            .filter(|s| !self.tags.contains(s) && s.to_lowercase().contains(&typed))
            .take(MAX_SUGGESTIONS)
            .cloned()
            .collect()
    }

    /// Whether the suggestions are open: the input focused, and what is typed matching some.
    pub fn is_open(&self, state: &TagsState) -> bool {
        state.focused && !self.matches(state).is_empty()
    }

    /// The issues shown: the app's, and the refusal while it stands.
    fn all_issues(&self, state: &TagsState) -> Vec<Issue> {
        let mut all = self.issues.clone();
        if let Some(r) = &state.refusal {
            all.push(Issue::critical(r.clone()));
        }
        all
    }

    fn worst(&self, state: &TagsState) -> Option<Tone> {
        self.all_issues(state).iter().map(|i| i.tone).max()
    }

    /// What the status line says: the issues while the input has focus; else the name of the
    /// remove button under the pointer; else the marked suggestion, after the list's name.
    pub fn tip(&self, state: &TagsState) -> Option<String> {
        let issues = self.all_issues(state);
        if state.focused && !issues.is_empty() {
            let said: Vec<String> = issues
                .iter()
                .map(|i| {
                    let lead = match i.tone {
                        Tone::Critical => &self.field_words.issue_critical,
                        Tone::Warning => &self.field_words.issue_warning,
                    };
                    format!("{lead}{}", i.text)
                })
                .collect();
            return Some(said.join(" "));
        }
        if let Some(tag) = state.hover_remove.and_then(|k| self.tags.get(k))
            && !self.disabled
        {
            return Some(self.remove_words(tag));
        }
        if self.is_open(state) {
            let m = self.matches(state);
            if let Some(s) = state.marked.and_then(|k| m.get(k)) {
                return Some(format!("{}, {s}", self.words.suggestions));
            }
        }
        None
    }

    /// Where the chips and the input stand at `width` columns.
    fn place(&self, width: u16) -> Placed {
        let room = width.saturating_sub(2);
        let min_input = cells::cols(96.0);
        let mut out = Placed::default();
        let mut row = 0u16;
        let mut x = 0u16;
        for tag in &self.tags {
            let pad = if self.disabled { 2 } else { 4 };
            let w = (text::width(tag) as u16 + pad).min(room.max(1));
            if x > 0 && x + 1 + w > room {
                row += 1;
                x = 0;
            }
            let at = if x > 0 { x + 1 } else { 0 };
            out.chips.push((row, at, w));
            x = at + w;
        }
        if !self.disabled {
            let mut at = if x > 0 { x + 1 } else { 0 };
            if x > 0 && room.saturating_sub(at) < min_input {
                row += 1;
                at = 0;
            }
            out.input = Some((row, at, room.saturating_sub(at)));
        }
        out.rows = row + 1;
        out
    }

    /// The control's rows at `width` columns: one while the chips and the input fit.
    pub fn control_rows(&self, width: u16) -> u16 {
        self.place(width).rows
    }

    /// The rows it takes at `width` columns. An issue never changes it.
    pub fn height(&self, width: u16) -> u16 {
        let w = width as usize;
        let lines = |t: &Option<String>| t.as_ref().map_or(0, |t| text::wrap(t, w).len());
        (1 + lines(&self.description) + self.control_rows(width) as usize + lines(&self.help)) as u16
    }

    /// Add `raw` as a tag, or refuse it.
    fn add(&self, state: &mut TagsState, raw: &str) -> TagsEvent {
        let tag = (self.normalize)(raw);
        if tag.is_empty() {
            return TagsEvent::Ignored;
        }
        if self.tags.contains(&tag) {
            state.refusal = Some(self.words.duplicate.replace("{tag}", &tag));
            return TagsEvent::Refused(Refusal::Duplicate(tag));
        }
        if let Some(max) = self.max.filter(|&m| self.tags.len() >= m) {
            state.refusal = Some(self.words.full.say(max));
            return TagsEvent::Refused(Refusal::Full(max));
        }
        state.input.clear();
        state.cursor = 0;
        state.scroll = 0;
        state.marked = None;
        state.refusal = None;
        TagsEvent::Added(tag)
    }

    /// Answer a key while the input has focus: the spec's keyboard list, and editing the typed
    /// text.
    pub fn handle(&self, state: &mut TagsState, key: KeyPress) -> TagsEvent {
        if self.disabled || !state.focused || key.alt || key.ctrl {
            return TagsEvent::Ignored;
        }
        let matches = self.matches(state);
        let open = !matches.is_empty();
        match key.key {
            Key::Down if open => {
                state.marked = Some(state.marked.map_or(0, |m| (m + 1).min(matches.len() - 1)));
                TagsEvent::Marked
            }
            Key::Up if open => {
                state.marked = Some(state.marked.map_or(matches.len() - 1, |m| m.saturating_sub(1)));
                TagsEvent::Marked
            }
            Key::Escape if open => {
                state.input.clear();
                state.cursor = 0;
                state.scroll = 0;
                state.marked = None;
                TagsEvent::Cleared
            }
            Key::Enter => match state.marked.and_then(|m| matches.get(m)) {
                Some(s) if open => self.add(state, &s.clone()),
                _ => {
                    let typed = state.input.clone();
                    self.add(state, &typed)
                }
            },
            Key::Char(',') => {
                let typed = state.input.clone();
                self.add(state, &typed)
            }
            Key::Backspace if state.input.is_empty() => {
                if self.tags.is_empty() {
                    TagsEvent::Ignored
                } else {
                    state.refusal = None;
                    TagsEvent::Removed(self.tags.len() - 1)
                }
            }
            Key::Backspace if state.cursor > 0 => {
                let from = state.prev_boundary();
                state.input.replace_range(from..state.cursor, "");
                state.cursor = from;
                state.edited()
            }
            Key::Delete if state.cursor < state.input.len() => {
                let to = state.next_boundary();
                state.input.replace_range(state.cursor..to, "");
                state.edited()
            }
            Key::Left if state.cursor > 0 => {
                state.cursor = state.prev_boundary();
                TagsEvent::Moved
            }
            Key::Right if state.cursor < state.input.len() => {
                state.cursor = state.next_boundary();
                TagsEvent::Moved
            }
            Key::Home if state.cursor > 0 => {
                state.cursor = 0;
                TagsEvent::Moved
            }
            Key::End if state.cursor < state.input.len() => {
                state.cursor = state.input.len();
                TagsEvent::Moved
            }
            Key::Char(c) if !c.is_control() => {
                state.input.insert(state.cursor, c);
                state.cursor += c.len_utf8();
                state.edited()
            }
            _ => TagsEvent::Ignored,
        }
    }

    /// Text pasted at the cursor, control characters left out.
    pub fn paste(&self, state: &mut TagsState, text: &str) -> TagsEvent {
        if self.disabled || !state.focused {
            return TagsEvent::Ignored;
        }
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        if text.is_empty() {
            return TagsEvent::Ignored;
        }
        state.input.insert_str(state.cursor, &text);
        state.cursor += text.len();
        state.edited()
    }

    /// A pointer event, the field drawn last frame in a window of `window`: a press on a remove
    /// button takes its tag off, on a suggestion adds it, on the control gives the input focus;
    /// a move marks the suggestion under it, or the remove button.
    pub fn pointer(&self, state: &mut TagsState, window: Rect, p: Pointer) -> TagsEvent {
        if self.disabled {
            return TagsEvent::Ignored;
        }
        if let Some(list) = self.list(state) {
            let inner = list.rows_area(window);
            if inner.contains(p.at) {
                let k = (p.at.y - inner.y) as usize;
                match p.kind {
                    PointerKind::Move if state.marked != Some(k) => {
                        state.marked = Some(k);
                        return TagsEvent::Marked;
                    }
                    PointerKind::Press => {
                        let s = list.matches[k].clone();
                        return self.add(state, &s);
                    }
                    _ => return TagsEvent::Ignored,
                }
            }
        }
        let on_remove = state.removes.iter().find(|(_, r)| r.contains(p.at)).map(|&(k, _)| k);
        match p.kind {
            PointerKind::Move if on_remove != state.hover_remove => {
                state.hover_remove = on_remove;
                TagsEvent::Hovered
            }
            PointerKind::Press if on_remove.is_some_and(|k| k < self.tags.len()) => {
                state.hover_remove = None;
                state.refusal = None;
                TagsEvent::Removed(on_remove.unwrap_or(0))
            }
            PointerKind::Press if state.frame_at.is_some_and(|r| r.contains(p.at)) && !state.focused => {
                state.focused = true;
                TagsEvent::Focused
            }
            _ => TagsEvent::Ignored,
        }
    }

    /// The suggestions, while they are open: draw them after everything else.
    pub fn list<'f>(&'f self, state: &TagsState) -> Option<SuggestionList<'f, 'a>> {
        let anchor = state.frame_at?;
        let matches = self.matches(state);
        (state.focused && !matches.is_empty()).then(|| SuggestionList {
            field: self,
            marked: state.marked.filter(|&m| m < matches.len()),
            matches,
            anchor,
        })
    }

    /// A field piece's color (`text-field.base.rest.*`, the field frame's), faded while disabled.
    fn piece(&self, piece: &str, field: &str) -> Rgba {
        let key = format!("text-field.base.rest.{piece}");
        let c = if self.disabled {
            self.look.faded(&key, field).or_else(|| self.look.paint(&key, field))
        } else {
            self.look.paint(&key, field)
        };
        c.unwrap_or_else(|| self.look.color("foreground"))
    }

    /// The control's ground and edge: the tags field's frame at rest or focused, its refused edge
    /// with a critical issue; faded as a field's control while disabled (the frame's disabled paint
    /// is an opacity, which has no faded form yet).
    fn frame_colors(&self, focus: bool, worst: Option<Tone>) -> (Rgba, Rgba) {
        let look = self.look;
        let page = look.color("background");
        let frame = if focus {
            "tags-field.base.focus.frame"
        } else {
            "tags-field.base.rest.frame"
        };
        if self.disabled {
            let field = "text-field.base.disabled.control";
            let pick = |f: &str| {
                look.faded(frame, f)
                    .or_else(|| look.faded(field, f))
                    .or_else(|| look.paint(frame, f))
                    .unwrap_or(page)
            };
            return (pick("ground"), pick("edge"));
        }
        let ground = look.paint(frame, "ground").unwrap_or(page);
        let edge = match worst {
            Some(tone) => {
                // Refused (a critical issue): the frame's own refused edge. A warning paints
                // nothing on the frame; the issue mark carries it.
                if tone == Tone::Critical {
                    look.paint("tags-field.base.refused.frame", "edge")
                } else {
                    look.paint(frame, "edge")
                }
            }
            None => look.paint(frame, "edge"),
        }
        .unwrap_or(ground);
        (ground, edge)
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

impl StatefulWidget for &TagsField<'_> {
    type State = TagsState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut TagsState) {
        let area = area.intersection(buf.area);
        state.cursor_at = None;
        state.frame_at = None;
        state.removes.clear();
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let mut y = area.y;

        // The label row: label, the required mark, the hint.
        let label_style = TextRole::Label.style(look).fg(t(self.piece("label", "ink")));
        let mut spans = vec![Span::styled(self.label.clone(), label_style)];
        if self.required {
            spans.push(match self.required_mark {
                RequiredMark::Star => {
                    Span::styled(glyphs.required, Style::new().fg(t(self.piece("requiredStar", "ink"))))
                }
                RequiredMark::Word => Span::styled(
                    format!(" {}", self.field_words.required),
                    TextRole::Help.style(look).fg(t(self.piece("requiredWord", "ink"))),
                ),
            });
        }
        if let Some(hint) = &self.hint {
            spans.push(Span::raw(" "));
            spans.push(Span::styled(
                hint.clone(),
                TextRole::Help.style(look).fg(t(self.piece("hint", "ink"))),
            ));
        }
        buf.set_line(area.x, y, &Line::from(spans), area.width);
        y += 1;
        self.put_lines(buf, area, &mut y, &self.description, "description", TextRole::Body);

        if y < area.bottom() {
            let placed = self.place(area.width);
            let rows = placed.rows.min(area.bottom() - y);
            let rect = Rect {
                y,
                height: rows,
                ..area
            };
            state.frame_at = Some(rect);
            let focus = state.focused && !self.disabled;
            let worst = self.worst(state);
            let (ground, edge) = self.frame_colors(focus, worst);
            let base = Style::new().bg(t(ground));
            buf.set_style(rect, base);
            let edge_style = base.fg(t(edge));
            for ry in rect.y..rect.bottom() {
                buf[(rect.x, ry)].set_symbol(glyphs.edge_start).set_style(edge_style);
                buf[(rect.right() - 1, ry)]
                    .set_symbol(glyphs.edge_end)
                    .set_style(edge_style);
            }
            let start = rect.x + 1;

            // The chips: the label, the remove button a column after it, a pad column each side.
            let chip_key = "chip.neutral.rest.container";
            // The chip stands on the field (its `alsoStandsOn`): its ground flattened over it.
            let chip_ground = look.paint_on(chip_key, "ground", "field").unwrap_or(ground);
            let chip_ink = if self.disabled {
                look.faded(chip_key, "ink")
                    .or_else(|| look.faded("text-field.base.disabled.control", "ink"))
                    .or_else(|| look.paint(chip_key, "ink"))
            } else {
                look.paint(chip_key, "ink")
            }
            .unwrap_or_else(|| look.color("foreground"));
            // The remove button in the chip tone's own paints: at rest its ink with the 70 percent
            // folded in over the chip (`solidOn.field`), under the pointer its hover ground and ink.
            let remove_ink = look
                .solid_on("chip.neutral.rest.remove", "ink", "field")
                .unwrap_or(chip_ink);
            let hover_ground = look
                .paint_on("chip.neutral.hover.remove", "ground", "field")
                .unwrap_or(chip_ground);
            let hover_ink = look
                .solid_on("chip.neutral.hover.remove", "ink", "field")
                .unwrap_or(chip_ink);
            let chip_style = TextRole::Body.style(look).bg(t(chip_ground)).fg(t(chip_ink));
            for (k, (&(row, cx, w), tag)) in placed.chips.iter().zip(&self.tags).enumerate() {
                if row >= rows {
                    break;
                }
                let (x, cy) = (start + cx, rect.y + row);
                buf.set_style(Rect::new(x, cy, w, 1), chip_style);
                let remove = if self.disabled { 0 } else { 2 };
                let room = w.saturating_sub(2 + remove) as usize;
                buf.set_stringn(x + 1, cy, text::truncate(tag, room, glyphs.ellipsis), room, chip_style);
                if !self.disabled && w >= 3 {
                    let rx = x + w - 2;
                    let st = if state.hover_remove == Some(k) {
                        chip_style.bg(t(hover_ground)).fg(t(hover_ink))
                    } else {
                        chip_style.fg(t(remove_ink))
                    };
                    buf[(rx, cy)].set_symbol(glyphs.close).set_style(st);
                    state.removes.push((k, Rect::new(rx, cy, 2, 1)));
                }
            }

            // The input: the rest of its row; the mark takes its room from the input's end.
            let mark_w: u16 = if worst.is_some() { 2 } else { 0 };
            if let Some((row, ix, iw)) = placed.input.filter(|i| i.0 < rows) {
                let (x, iy) = (start + ix, rect.y + row);
                let room = iw.saturating_sub(mark_w) as usize;
                let ink_key = if self.disabled {
                    "text-field.base.disabled.control"
                } else {
                    "text-field.base.rest.control"
                };
                let ink = look.paint(ink_key, "ink").unwrap_or_else(|| look.color("foreground"));
                let quiet = look
                    .paint(ink_key, "placeholder")
                    .unwrap_or_else(|| look.color("muted-foreground"));
                let body = TextRole::Body.style(look).bg(t(ground));
                if state.input.is_empty() {
                    state.scroll = 0;
                    if let (Some(p), true) = (&self.placeholder, self.tags.is_empty()) {
                        let p = text::truncate(p, room, glyphs.ellipsis);
                        buf.set_stringn(x, iy, p, room, body.fg(t(quiet)));
                    }
                } else {
                    let at = text::width(&state.input[..state.cursor]);
                    if at < state.scroll {
                        state.scroll = at;
                    } else if room > 0 && at >= state.scroll + room {
                        state.scroll = at + 1 - room;
                    }
                    let mut col = 0;
                    let mut cx = x;
                    for c in state.input.chars() {
                        let w = text::char_width(c);
                        if col >= state.scroll && col + w <= state.scroll + room {
                            let mut b = [0u8; 4];
                            buf[(cx, iy)]
                                .set_symbol(c.encode_utf8(&mut b))
                                .set_style(body.fg(t(ink)));
                            cx += w as u16;
                        }
                        col += w;
                    }
                }
                if focus {
                    let at = text::width(&state.input[..state.cursor]);
                    state.cursor_at = Some(Position::new(x + (at - state.scroll) as u16, iy));
                }
            }

            // The issue mark: one column, one from the last row's end.
            if let Some(worst) = worst {
                let last = rect.bottom() - 1;
                let mx = rect.right() - 2;
                let free = placed
                    .chips
                    .iter()
                    .filter(|c| rect.y + c.0 == last)
                    .all(|c| start + c.1 + c.2 < mx);
                if free {
                    let rest = if worst == Tone::Warning { "warning" } else { "rest" };
                    let mi = look
                        .paint(&format!("text-field.base.{rest}.issueMark"), "ink")
                        .unwrap_or(edge);
                    let g = match worst {
                        Tone::Critical => glyphs.issue_critical,
                        Tone::Warning => glyphs.issue_warning,
                    };
                    buf[(mx, last)]
                        .set_symbol(g)
                        .set_style(base.fg(t(mi)).add_modifier(Modifier::BOLD));
                }
            }

            // Keyboard focus: the ring beside each row's ends; without color, reverse video.
            if focus && bare {
                for ry in rect.y..rect.bottom() {
                    for rx in rect.x..rect.right() {
                        buf[(rx, ry)].modifier.insert(Modifier::REVERSED);
                    }
                }
            } else if focus {
                let ring = look
                    .ring("tags-field.base.focus.frame", "ring")
                    .unwrap_or_else(|| look.color("ring"));
                let whole = buf.area;
                for ry in rect.y..rect.bottom() {
                    if rect.x > whole.x {
                        buf[(rect.x - 1, ry)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                    }
                    if rect.right() < whole.right() {
                        buf[(rect.right(), ry)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                    }
                }
            }
            y += rows;
        }

        self.put_lines(buf, area, &mut y, &self.help, "help", TextRole::Help);
    }
}

/// The open suggestions: a box under the control, at its width, one row each. Drawn last, over
/// what lies below the field; over the control when there is no room under it.
#[derive(Debug, Clone)]
pub struct SuggestionList<'f, 'a> {
    field: &'f TagsField<'a>,
    matches: Vec<String>,
    marked: Option<usize>,
    anchor: Rect,
}

impl SuggestionList<'_, '_> {
    /// The suggestions it shows.
    pub fn matches(&self) -> &[String] {
        &self.matches
    }

    /// Where it lands in a window of `window`.
    pub fn area(&self, window: Rect) -> Rect {
        let w = self.anchor.width.min(window.width);
        let h = (self.matches.len() as u16 + 2).min(window.height);
        let x = self.anchor.x.min(window.right().saturating_sub(w)).max(window.x);
        let y = if self.anchor.bottom() + h <= window.bottom() {
            self.anchor.bottom()
        } else if self.anchor.y >= window.y + h {
            self.anchor.y - h
        } else {
            window.bottom().saturating_sub(h)
        };
        Rect::new(x, y, w, h)
    }

    /// The rows inside its box.
    fn rows_area(&self, window: Rect) -> Rect {
        let a = self.area(window);
        Rect::new(a.x + 1, a.y + 1, a.width.saturating_sub(2), a.height.saturating_sub(2))
    }
}

impl Widget for SuggestionList<'_, '_> {
    fn render(self, window: Rect, buf: &mut Buffer) {
        let window = window.intersection(buf.area);
        let area = self.area(window).intersection(window);
        if area.width < 4 || area.height < 3 {
            return;
        }
        let look = self.field.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let key = "tags-field.base.rest.suggestions";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("popover"));
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border"));
        let ink = look.color("popover-foreground");
        let marked_ground = look.paint("tags-field.base.marked.option", "ground").unwrap_or(ground);
        let page = look.color("background");
        let bare = look.depth() == Depth::None;
        Clear.render(area, buf);
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-control"))
            .border_style(Style::new().fg(t(edge)).bg(t(page)));
        let inner = block.inner(area);
        block.render(area, buf);
        buf.set_style(inner, Style::new().bg(t(ground)));
        let body = TextRole::Body.style(look).bg(t(ground)).fg(t(ink));
        let room = inner.width.saturating_sub(2) as usize;
        for (k, s) in self.matches.iter().enumerate() {
            let y = inner.y + k as u16;
            if y >= inner.bottom() {
                break;
            }
            // The marked option (by the arrows or under the pointer) on the option's marked ground,
            // the row across; without color, reversed.
            let marked = self.marked == Some(k);
            let st = if marked && bare {
                body.add_modifier(Modifier::REVERSED)
            } else if marked {
                body.bg(t(marked_ground))
            } else {
                body
            };
            if marked && !bare {
                buf.set_style(Rect::new(inner.x, y, inner.width, 1), st);
            }
            buf.set_stringn(inner.x + 1, y, text::truncate(s, room, glyphs.ellipsis), room, st);
        }
    }
}
