//! ReferenceField, from sokkel-design `parts/reference-field`.
//!
//! Points at one object or asset (a texture, a clip, a job's export): its icon and name in a field,
//! a button that clears it, and a pick button that opens a search list of the things it can point
//! at, narrowed to the kinds it accepts. A thing of a kind it takes, carried over it, is said with
//! its dashed edge and `Drop to set {item}`.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c45):
//!
//! - **The field.** One row at every size, the text field's control: `edge-start`, the thing's icon
//!   and a column, its name cut with the ellipsis (`None` in `muted-foreground` while it points at
//!   nothing), then Clear (`x`) while set and the pick (`crosshair`) at its end, a column each with
//!   a column before it, as the time field's frame buttons stand; `edge-end`. The field itself is
//!   no stop; Clear and the pick are, their words said in the status line.
//! - **The list.** A box under the field, at least as wide as it, in the select's list paints
//!   (`radius-surface`): the search on its first row (`search`, a column, what is typed), a rule
//!   row, then up to 8 things a row, each its icon and its name, the chosen one with `check` at the
//!   row's end; the highlighted one on the highlighted row's ground with `focus-mark` in `ring` at its
//!   start. Typing narrows the things (every word typed in its name); Up and Down move, Enter
//!   chooses, Escape closes and gives focus back to the pick.
//! - **A drop.** A terminal has no drag between parts: the app says what is carried over the field
//!   ([`ReferenceField::drop_over`], a board's or a listing's carried row), and the field draws its
//!   drop-over paint with `dashed-down` for its ends and `Drop to set {item}`; [`ReferenceField::takes`]
//!   tells the app whether a thing's kind is accepted.
//! - **loadOptions** (proposal c78). A terminal app answers a search itself, between frames: with
//!   [`ReferenceField::load`] the field asks ([`ReferenceEvent::Load`]) as the list opens and as
//!   the search changes (the 250 ms wait is the app's), and draws what the app last answered
//!   ([`ReferenceAnswer`]), the things it takes, unnarrowed. Highlighting the last thing while a
//!   next page is there asks for it. A note row ends the list, as the async select's note: the
//!   spinner and `Searching` while the first page loads, the spinner and `Loading more` while the
//!   next does, `Nothing matches.` with nothing to show (with `options` too), each in
//!   `muted-foreground`; failed, `The search did not answer.` in `critical-ink` with `retry` and
//!   `Try again` at the row's end in `foreground`, which a press, or Enter with nothing listed (or
//!   Down on the last thing), asks again.

use crate::button::Tip;
use crate::field_frame::{self, ButtonLook, LineEdit, LineInput};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::number_field::FieldSize;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// The things the list shows before it scrolls.
pub const REFERENCE_ROWS: u16 = 8;

/// A thing a reference points at: its id, what it is called, its kind and its icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub id: String,
    pub label: String,
    pub kind: Option<String>,
    /// Its icon (`renderIcon`), a glyph the app gives.
    pub icon: Option<String>,
}

impl Reference {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Reference {
        Reference {
            id: id.into(),
            label: label.into(),
            kind: None,
            icon: None,
        }
    }

    pub fn kind(mut self, kind: impl Into<String>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }
}

/// What the app's search last answered (`loadOptions`): the things found, and where it stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReferenceAnswer {
    pub items: Vec<Reference>,
    /// The first page is being searched for.
    pub searching: bool,
    /// A next page is there to ask for.
    pub more: bool,
    /// The next page is being fetched.
    pub loading_more: bool,
    /// The search did not answer: the first page, or the next where things are listed.
    pub failed: bool,
}

impl ReferenceAnswer {
    /// The things found, the last page.
    pub fn new(items: impl IntoIterator<Item = Reference>) -> ReferenceAnswer {
        ReferenceAnswer {
            items: items.into_iter().collect(),
            ..ReferenceAnswer::default()
        }
    }

    /// The first page is being searched for.
    pub fn searching() -> ReferenceAnswer {
        ReferenceAnswer {
            searching: true,
            ..ReferenceAnswer::default()
        }
    }

    /// The search did not answer.
    pub fn failed() -> ReferenceAnswer {
        ReferenceAnswer {
            failed: true,
            ..ReferenceAnswer::default()
        }
    }

    pub fn more(mut self, on: bool) -> Self {
        self.more = on;
        self
    }

    pub fn loading_more(mut self, on: bool) -> Self {
        self.loading_more = on;
        self
    }

    pub fn with_failed(mut self, on: bool) -> Self {
        self.failed = on;
        self
    }
}

/// The note row that ends the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Note {
    Searching,
    LoadingMore,
    Failed,
    Empty,
}

/// The words a reference field says, with the spec's English defaults (its list's are the async
/// select's, `asyncSelect.*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceWords {
    pub none: String,
    pub pick: String,
    pub clear: String,
    /// `{item}` written in.
    pub drop: String,
    /// While the first page is searched for (`asyncSelect.loading`).
    pub searching: String,
    pub empty: String,
    pub failed: String,
    pub retry: String,
    pub loading_more: String,
}

impl Default for ReferenceWords {
    fn default() -> ReferenceWords {
        ReferenceWords {
            none: "None".into(),
            pick: "Pick".into(),
            clear: "Clear".into(),
            drop: "Drop to set {item}".into(),
            searching: "Searching".into(),
            empty: "Nothing matches.".into(),
            failed: "The search did not answer.".into(),
            retry: "Try again".into(),
            loading_more: "Loading more".into(),
        }
    }
}

impl ReferenceWords {
    /// A word by its message id's key (`referenceField.drop` is `drop`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        let key = id
            .strip_prefix("referenceField.")
            .or_else(|| id.strip_prefix("asyncSelect."))
            .unwrap_or(id);
        Some(match key {
            "none" => &self.none,
            "pick" => &self.pick,
            "clear" => &self.clear,
            "drop" => &self.drop,
            "loading" => &self.searching,
            "empty" => &self.empty,
            "failed" => &self.failed,
            "retry" => &self.retry,
            "loadingMore" => &self.loading_more,
            _ => return None,
        })
    }
}

/// Which of the field's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReferenceFocus {
    #[default]
    None,
    Clear,
    Pick,
    /// The open list's search.
    Search,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceEvent {
    /// Not the field's; Tab past the last stop is one.
    Ignored,
    Moved,
    Hovered,
    /// What it points at (`onValueChange`): chosen from the list, or none from Clear.
    ValueChange(Option<Reference>),
    Opened,
    Closed,
    /// The list's highlight moved.
    Marked,
    /// What is typed in the search changed.
    Searched,
    /// With [`ReferenceField::load`]: search for `query` (`loadOptions`), the first page, or with
    /// `more` the next one after those answered. The app answers in [`ReferenceAnswer`].
    Load {
        query: String,
        more: bool,
    },
}

/// The focus, the open list and its search: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct ReferenceState {
    pub focus: ReferenceFocus,
    pub hover: Option<ReferenceFocus>,
    open: bool,
    query: LineInput,
    highlight: usize,
    top: usize,
    hover_row: Option<usize>,
    control_at: Option<Rect>,
    cursor_at: Option<Position>,
    areas: Vec<(ReferenceFocus, Rect)>,
    list_at: Option<Rect>,
}

impl ReferenceState {
    pub fn new() -> ReferenceState {
        ReferenceState::default()
    }

    pub fn focused(mut self, focus: ReferenceFocus) -> ReferenceState {
        self.focus = focus;
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn query(&self) -> &str {
        self.query.value()
    }

    /// The list's highlighted thing, by its place among the matches.
    pub fn highlight(&self) -> usize {
        self.highlight
    }

    pub fn control_area(&self) -> Option<Rect> {
        self.control_at
    }

    /// Where the terminal's cursor goes while the search has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    pub fn areas(&self) -> &[(ReferenceFocus, Rect)] {
        &self.areas
    }
}

/// A reference field. Build it each frame with the app's value and things; draw it with its
/// [`ReferenceState`], and its list last ([`ReferenceField::render_list`]).
#[derive(Debug, Clone)]
pub struct ReferenceField<'a> {
    look: &'a Look,
    value: Option<Reference>,
    options: Vec<Reference>,
    accept: Vec<String>,
    label: Option<String>,
    size: FieldSize,
    disabled: bool,
    invalid: bool,
    drop_over: Option<Reference>,
    words: ReferenceWords,
    load: Option<ReferenceAnswer>,
    elapsed_ms: u64,
}

impl<'a> ReferenceField<'a> {
    pub fn new(look: &'a Look, value: Option<Reference>) -> ReferenceField<'a> {
        ReferenceField {
            look,
            value,
            options: Vec::new(),
            accept: Vec::new(),
            label: None,
            size: FieldSize::Md,
            disabled: false,
            invalid: false,
            drop_over: None,
            words: ReferenceWords::default(),
            load: None,
            elapsed_ms: 0,
        }
    }

    /// The app searches (`loadOptions`): the list asks with [`ReferenceEvent::Load`] and shows
    /// what the app last answered, in place of `options`.
    pub fn load(mut self, answer: ReferenceAnswer) -> Self {
        self.load = Some(answer);
        self
    }

    /// The spinner's frame while the app's search runs, after `elapsed_ms`.
    pub fn elapsed(mut self, elapsed_ms: u64) -> Self {
        self.elapsed_ms = elapsed_ms;
        self
    }

    fn note(&self, state: &ReferenceState) -> Option<Note> {
        match &self.load {
            Some(a) if a.failed => Some(Note::Failed),
            Some(a) if a.searching => Some(Note::Searching),
            Some(a) if a.loading_more => Some(Note::LoadingMore),
            _ if self.matches(state).is_empty() => Some(Note::Empty),
            _ => None,
        }
    }

    fn ask(&self, state: &ReferenceState, more: bool) -> ReferenceEvent {
        ReferenceEvent::Load {
            query: state.query().to_string(),
            more,
        }
    }

    /// Whether the next page is asked for: there is one, none is loading, nothing failed.
    fn wants_more(&self) -> bool {
        self.load
            .as_ref()
            .is_some_and(|a| a.more && !a.loading_more && !a.searching && !a.failed)
    }

    /// Asked again after a failure: the next page where things are listed, else the first.
    fn retry(&self, state: &ReferenceState) -> ReferenceEvent {
        let more = self.load.as_ref().is_some_and(|a| !a.items.is_empty() && a.more);
        self.ask(state, more)
    }

    /// Every thing it can point at, narrowed as the search is typed.
    pub fn options(mut self, options: impl IntoIterator<Item = Reference>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// The kinds it takes, from the list and a drop; every kind without it.
    pub fn accept(mut self, kinds: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.accept = kinds.into_iter().map(Into::into).collect();
        self
    }

    /// What it is called, where no label names it: said in the status line.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// A thing carried over the field: drawn as the drop it would be, where the field takes it.
    pub fn drop_over(mut self, item: Option<Reference>) -> Self {
        self.drop_over = item;
        self
    }

    pub fn words(mut self, words: ReferenceWords) -> Self {
        self.words = words;
        self
    }

    pub fn value(&self) -> Option<&Reference> {
        self.value.as_ref()
    }

    /// Whether it takes a thing: its kind is accepted (every kind without `accept`).
    pub fn takes(&self, item: &Reference) -> bool {
        self.accept.is_empty() || item.kind.as_ref().is_some_and(|k| self.accept.contains(k))
    }

    /// What a drop of `item` sets, where the field takes it.
    pub fn dropped(&self, item: &Reference) -> ReferenceEvent {
        if self.disabled || !self.takes(item) {
            ReferenceEvent::Ignored
        } else {
            ReferenceEvent::ValueChange(Some(item.clone()))
        }
    }

    /// The things the list shows: those it takes, with every word typed in their name.
    pub fn matches(&self, state: &ReferenceState) -> Vec<&Reference> {
        if let Some(a) = &self.load {
            return a.items.iter().filter(|o| self.takes(o)).collect();
        }
        let words: Vec<String> = state.query().split_whitespace().map(str::to_lowercase).collect();
        self.options
            .iter()
            .filter(|o| self.takes(o))
            .filter(|o| {
                let name = o.label.to_lowercase();
                words.iter().all(|w| name.contains(w))
            })
            .collect()
    }

    fn has_clear(&self) -> bool {
        self.value.is_some() && !self.disabled
    }

    /// The stops Tab makes: Clear while it points at something, then the pick.
    pub fn stops(&self) -> Vec<ReferenceFocus> {
        if self.disabled {
            return Vec::new();
        }
        let mut out = Vec::new();
        if self.has_clear() {
            out.push(ReferenceFocus::Clear);
        }
        out.push(ReferenceFocus::Pick);
        out
    }

    pub fn height(&self) -> u16 {
        1
    }

    /// What the status line says: a button's word and what it points at, or the list's thing.
    pub fn tip(&self, state: &ReferenceState) -> Option<Tip> {
        let what = self
            .value
            .as_ref()
            .map_or(self.words.none.as_str(), |v| v.label.as_str());
        let named = |w: &str| match &self.label {
            Some(l) => format!("{w} {l}, {what}"),
            None => format!("{w}, {what}"),
        };
        match state.focus {
            ReferenceFocus::Clear => Some(Tip {
                words: named(&self.words.clear),
                shortcut: Some("Enter Space".into()),
            }),
            ReferenceFocus::Pick => Some(Tip {
                words: named(&self.words.pick),
                shortcut: Some("Enter Space".into()),
            }),
            ReferenceFocus::Search if self.note(state) == Some(Note::Failed) && self.matches(state).is_empty() => {
                Some(Tip {
                    words: format!("{} {}", self.words.failed, self.words.retry),
                    shortcut: Some("Enter".into()),
                })
            }
            ReferenceFocus::Search => self.matches(state).get(state.highlight).map(|r| Tip {
                words: format!("{}: {}", self.words.pick, r.label),
                shortcut: None,
            }),
            ReferenceFocus::None => None,
        }
    }

    fn open(&self, state: &mut ReferenceState) -> ReferenceEvent {
        state.open = true;
        state.focus = ReferenceFocus::Search;
        state.query = LineInput::default();
        let matches = self.matches(state);
        state.highlight = self
            .value
            .as_ref()
            .and_then(|v| matches.iter().position(|m| m.id == v.id))
            .unwrap_or(0);
        state.top = state.highlight.saturating_sub(REFERENCE_ROWS as usize - 1);
        if self.load.is_some() {
            return self.ask(state, false);
        }
        ReferenceEvent::Opened
    }

    fn close(&self, state: &mut ReferenceState) -> ReferenceEvent {
        state.open = false;
        state.focus = ReferenceFocus::Pick;
        ReferenceEvent::Closed
    }

    fn choose(&self, state: &mut ReferenceState, k: usize) -> ReferenceEvent {
        let Some(r) = self.matches(state).get(k).map(|r| (*r).clone()) else {
            return ReferenceEvent::Ignored;
        };
        self.close(state);
        if self.value.as_ref() == Some(&r) {
            ReferenceEvent::Closed
        } else {
            ReferenceEvent::ValueChange(Some(r))
        }
    }

    fn press(&self, state: &mut ReferenceState, on: ReferenceFocus) -> ReferenceEvent {
        match on {
            ReferenceFocus::Clear if self.has_clear() => {
                state.focus = ReferenceFocus::Pick;
                ReferenceEvent::ValueChange(None)
            }
            ReferenceFocus::Pick if !self.disabled => self.open(state),
            _ => ReferenceEvent::Ignored,
        }
    }

    /// Answer a key: the open list's first, else the focused button's.
    pub fn handle(&self, state: &mut ReferenceState, key: KeyPress) -> ReferenceEvent {
        if self.disabled || key.alt || key.ctrl {
            return ReferenceEvent::Ignored;
        }
        if state.open {
            return self.handle_list(state, key);
        }
        let stops = self.stops();
        let at = stops.iter().position(|&s| s == state.focus);
        match key.key {
            Key::Tab => match at {
                Some(k) if k + 1 < stops.len() => {
                    state.focus = stops[k + 1];
                    ReferenceEvent::Moved
                }
                _ => ReferenceEvent::Ignored,
            },
            Key::BackTab => match at {
                Some(k) if k > 0 => {
                    state.focus = stops[k - 1];
                    ReferenceEvent::Moved
                }
                _ => ReferenceEvent::Ignored,
            },
            _ if key.is_press() => self.press(state, state.focus),
            _ => ReferenceEvent::Ignored,
        }
    }

    fn handle_list(&self, state: &mut ReferenceState, key: KeyPress) -> ReferenceEvent {
        let n = self.matches(state).len();
        let rows = REFERENCE_ROWS as usize;
        let to = match key.key {
            Key::Escape | Key::Tab | Key::BackTab => return self.close(state),
            Key::Enter if n == 0 && self.note(state) == Some(Note::Failed) => return self.retry(state),
            Key::Enter => return self.choose(state, state.highlight),
            Key::Down if n > 0 && state.highlight + 1 == n && self.note(state) == Some(Note::Failed) => {
                return self.retry(state);
            }
            Key::Down if n > 0 => (state.highlight + 1).min(n - 1),
            Key::Up => state.highlight.saturating_sub(1),
            Key::PageDown if n > 0 => (state.highlight + rows).min(n - 1),
            Key::PageUp => state.highlight.saturating_sub(rows),
            _ => {
                return match state.query.key(key, true) {
                    LineEdit::Edited => {
                        state.highlight = 0;
                        state.top = 0;
                        if self.load.is_some() {
                            return self.ask(state, false);
                        }
                        ReferenceEvent::Searched
                    }
                    LineEdit::Moved => ReferenceEvent::Moved,
                    LineEdit::Ignored => ReferenceEvent::Ignored,
                };
            }
        };
        state.highlight = to;
        if to < state.top {
            state.top = to;
        } else if to >= state.top + rows {
            state.top = to + 1 - rows;
        }
        // The last thing highlighted while a next page is there: ask for it.
        if n > 0 && to + 1 == n && self.wants_more() {
            return self.ask(state, true);
        }
        ReferenceEvent::Marked
    }

    /// Text pasted into the open list's search.
    pub fn paste(&self, state: &mut ReferenceState, text: &str) -> ReferenceEvent {
        if state.open && state.query.paste(text) {
            state.highlight = 0;
            state.top = 0;
            if self.load.is_some() {
                return self.ask(state, false);
            }
            ReferenceEvent::Searched
        } else {
            ReferenceEvent::Ignored
        }
    }

    /// Where the list lands in a window of `window`, under the field.
    pub fn list_area(&self, state: &ReferenceState, window: Rect) -> Option<Rect> {
        let anchor = state.control_at?;
        let n = self.matches(state).len().min(REFERENCE_ROWS as usize) as u16;
        let note = u16::from(self.note(state).is_some());
        let w = anchor.width.max(crate::cells::cols(192.0) + 2);
        Some(field_frame::place_under(anchor, window, w, (n + note).max(1) + 4))
    }

    /// A pointer event, the field drawn last frame in a window of `window`: a press on a button
    /// presses it, on a thing in the list chooses it, outside the open list closes it.
    pub fn pointer(&self, state: &mut ReferenceState, window: Rect, p: Pointer) -> ReferenceEvent {
        if self.disabled {
            return ReferenceEvent::Ignored;
        }
        if state.open
            && let Some(list) = self.list_area(state, window)
        {
            let note = self.note(state);
            let rows = Rect::new(
                list.x + 1,
                list.y + 3,
                list.width.saturating_sub(2),
                list.height.saturating_sub(4 + u16::from(note.is_some())),
            );
            // A press on the failed note's row asks again.
            if note == Some(Note::Failed)
                && p.kind == PointerKind::Press
                && p.at.y == rows.bottom()
                && p.at.x >= rows.x
                && p.at.x < rows.right()
            {
                return self.retry(state);
            }
            if rows.contains(p.at) && state.top + ((p.at.y - rows.y) as usize) < self.matches(state).len() {
                let k = state.top + (p.at.y - rows.y) as usize;
                return match p.kind {
                    PointerKind::Move if state.hover_row != Some(k) => {
                        state.hover_row = Some(k);
                        ReferenceEvent::Hovered
                    }
                    PointerKind::Press => self.choose(state, k),
                    _ => ReferenceEvent::Ignored,
                };
            }
            if p.kind == PointerKind::Press && !list.contains(p.at) {
                return self.close(state);
            }
            return ReferenceEvent::Ignored;
        }
        let under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                ReferenceEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(s) => {
                    state.focus = s;
                    self.press(state, s)
                }
                None => ReferenceEvent::Ignored,
            },
            _ => ReferenceEvent::Ignored,
        }
    }

    /// The open list, over what lies under the field: draw it after everything else.
    pub fn render_list(&self, window: Rect, buf: &mut Buffer, state: &mut ReferenceState) {
        state.cursor_at = None;
        state.list_at = None;
        if !state.open {
            return;
        }
        let window = window.intersection(buf.area);
        let Some(area) = self.list_area(state, window).map(|a| a.intersection(window)) else {
            return;
        };
        if area.width < 8 || area.height < 4 {
            return;
        }
        state.list_at = Some(area);
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let key = "select.base.rest.list";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("popover"));
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border"));
        let ink = look
            .paint(key, "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let quiet = look.color("muted-foreground");
        let inner = field_frame::draw_box(look, buf, area, ground, edge, "radius-surface");
        let base = Style::new().bg(t(ground));
        // The search, then a rule.
        let y = inner.y;
        buf.set_string(inner.x + 1, y, glyphs.search, base.fg(t(quiet)));
        let sx = inner.x + 3;
        let room = inner.right().saturating_sub(sx + 1) as usize;
        let at = state.query.draw(
            buf,
            sx,
            y,
            room,
            TextRole::Body.style(look).patch(base).fg(t(ink)),
            None,
        );
        if state.focus == ReferenceFocus::Search {
            state.cursor_at = Some(at);
        }
        let ry = y + 1;
        for x in inner.x..inner.right() {
            buf[(x, ry)].set_symbol(glyphs.rule).set_style(base.fg(t(edge)));
        }
        let matches = self.matches(state);
        let bare = look.depth() == Depth::None;
        let ring = look.color("ring");
        let note = self.note(state);
        let rows_end = inner.bottom().saturating_sub(u16::from(note.is_some()));
        for (row, k) in (state.top..matches.len()).enumerate() {
            let y = ry + 1 + row as u16;
            if y >= rows_end {
                break;
            }
            let r = matches[k];
            let lit = k == state.highlight || state.hover_row == Some(k);
            let g = if lit {
                look.paint("select.base.highlighted.row", "ground").unwrap_or(ground)
            } else {
                ground
            };
            let i = if lit {
                look.paint("select.base.highlighted.row", "ink").unwrap_or(ink)
            } else {
                ink
            };
            let mut style = TextRole::Body.style(look).bg(t(g)).fg(t(i));
            if k == state.highlight && bare {
                style = style.add_modifier(Modifier::REVERSED);
            }
            buf.set_style(Rect::new(inner.x, y, inner.width, 1), style);
            if k == state.highlight {
                buf[(inner.x, y)]
                    .set_symbol(glyphs.focus_mark)
                    .set_style(Style::new().bg(t(g)).fg(t(ring)));
            }
            let mut x = inner.x + 1;
            if let Some(icon) = &r.icon {
                buf.set_string(x, y, icon, style.fg(t(quiet)));
                x += text::width(icon) as u16 + 1;
            }
            let end = inner.right().saturating_sub(3);
            if x < end {
                let room = (end - x) as usize;
                buf.set_stringn(x, y, text::truncate(&r.label, room, glyphs.ellipsis), room, style);
            }
            if self.value.as_ref().is_some_and(|v| v.id == r.id) {
                buf.set_string(inner.right() - 2, y, glyphs.check, style);
            }
        }
        if let Some(note) = note {
            let y = rows_end;
            let help = TextRole::Help.style(look).patch(base);
            let x = inner.x + 1;
            let room = inner.right().saturating_sub(x + 1);
            let spin = format!("{} ", look.spinner_frame(self.elapsed_ms));
            let (words, ink) = match note {
                Note::Searching => (format!("{spin}{}", self.words.searching), quiet),
                Note::LoadingMore => (format!("{spin}{}", self.words.loading_more), quiet),
                Note::Empty => (self.words.empty.clone(), quiet),
                Note::Failed => (self.words.failed.clone(), look.color("critical-ink")),
            };
            let mut end = x + room;
            if note == Note::Failed {
                // The retry at the row's end: its glyph, a column, its words; its glyph alone
                // where the words would cut the failure short (its words said in the status line).
                let full = format!("{} {}", glyphs.retry, self.words.retry);
                let fits = text::width(&words) + 1 + text::width(&full) <= room as usize;
                let retry = if fits { full } else { glyphs.retry.to_string() };
                let w = text::width(&retry) as u16;
                if w + 2 < room {
                    end = x + room - w;
                    buf.set_string(end, y, &retry, help.fg(t(ink_fg(look))));
                    end = end.saturating_sub(1);
                }
            }
            let room = end.saturating_sub(x) as usize;
            buf.set_stringn(
                x,
                y,
                text::truncate(&words, room, glyphs.ellipsis),
                room,
                help.fg(t(ink)),
            );
        }
    }
}

/// The retry's ink: the list's foreground.
fn ink_fg(look: &Look) -> Rgba {
    look.paint("select.base.rest.list", "ink")
        .unwrap_or_else(|| look.color("popover-foreground"))
}

impl StatefulWidget for &ReferenceField<'_> {
    type State = ReferenceState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ReferenceState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        state.control_at = None;
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let over = self.drop_over.as_ref().filter(|d| self.takes(d) && !self.disabled);
        let row = Rect::new(area.x, area.y, area.width, 1);
        state.control_at = Some(row);
        let st = if over.is_some() { "dropOver" } else { "rest" };
        let key = format!("reference-field.base.{st}.field");
        let pick = |f: &str| {
            if self.disabled {
                look.faded(&key, f)
                    .or_else(|| look.faded("text-field.base.disabled.control", f))
                    .or_else(|| look.paint(&key, f))
            } else {
                look.paint(&key, f)
            }
        };
        let ground = pick("ground").unwrap_or_else(|| look.color("background"));
        let mut edge = pick("edge").unwrap_or(ground);
        if self.invalid && over.is_none() && !self.disabled {
            edge = look
                .paint("text-field.base.invalid.control", "edge")
                .unwrap_or_else(|| look.color("critical"));
        }
        let ink = pick("ink").unwrap_or_else(|| look.color("foreground"));
        let base = Style::new().bg(t(ground));
        buf.set_style(row, base);
        let (start_g, end_g) = if over.is_some() {
            (glyphs.dashed_down, glyphs.dashed_down)
        } else {
            (glyphs.edge_start, glyphs.edge_end)
        };
        buf[(row.x, row.y)].set_symbol(start_g).set_style(base.fg(t(edge)));
        buf[(row.right() - 1, row.y)]
            .set_symbol(end_g)
            .set_style(base.fg(t(edge)));

        let mut end = row.right() - 1;
        let button = |s: &ReferenceState, f: ReferenceFocus| {
            if s.focus == f {
                ButtonLook::Focus
            } else if s.open && f == ReferenceFocus::Pick {
                ButtonLook::Open
            } else if s.hover == Some(f) {
                ButtonLook::Hover
            } else {
                ButtonLook::Rest
            }
        };
        if !self.disabled {
            let x = end - 1;
            field_frame::draw_frame_button(
                look,
                buf,
                x,
                row.y,
                glyphs.crosshair,
                |s| format!("reference-field.base.{s}.pick"),
                ground,
                button(state, ReferenceFocus::Pick),
            );
            state.areas.push((ReferenceFocus::Pick, Rect::new(x, row.y, 1, 1)));
            end = x - 1;
            if self.has_clear() && over.is_none() {
                let x = end - 1;
                field_frame::draw_frame_button(
                    look,
                    buf,
                    x,
                    row.y,
                    glyphs.close,
                    |s| format!("reference-field.base.{s}.clear"),
                    ground,
                    button(state, ReferenceFocus::Clear),
                );
                state.areas.push((ReferenceFocus::Clear, Rect::new(x, row.y, 1, 1)));
                end = x - 1;
            }
        }
        let mut x = row.x + 1;
        let shown = over.or(self.value.as_ref());
        let icon_ink = if self.disabled {
            look.faded("reference-field.base.rest.icon", "ink").unwrap_or(ink)
        } else if over.is_some() {
            ink
        } else {
            look.paint("reference-field.base.rest.icon", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"))
        };
        if let Some(icon) = shown.and_then(|r| r.icon.as_ref())
            && x + 2 < end
        {
            buf.set_string(x, row.y, icon, base.fg(t(icon_ink)));
            x += text::width(icon) as u16 + 1;
        }
        if x < end {
            let room = (end - x) as usize;
            let (words, words_ink) = match (over, &self.value) {
                (Some(d), _) => (self.words.drop.replace("{item}", &d.label), ink),
                (None, Some(v)) => (v.label.clone(), ink),
                (None, None) => (
                    self.words.none.clone(),
                    if self.disabled {
                        ink
                    } else {
                        look.color("muted-foreground")
                    },
                ),
            };
            let words = text::truncate(&words, room, glyphs.ellipsis);
            buf.set_stringn(
                x,
                row.y,
                words,
                room,
                TextRole::Body.style(look).patch(base).fg(t(words_ink)),
            );
        }
    }
}
