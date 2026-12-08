//! The mention list, from sokkel-design `parts/composer` (`mentions`, `mentionList`) and
//! `parts/message-composer` (`mentions`, `mentionList`, "as parts/composer's suggestion list draws
//! them"): the people suggested at the caret as an `@` is typed, one piece both composers share.
//!
//! A mention is `@` and a person's handle (`@ada`), read as sokkel-ui's `lib/mentions` reads it:
//! an `@` after the text's start, a space or an opening mark starts one (an `@` inside a word, an
//! address such as `ada@example.org`, starts none), and what follows it up to the caret (letters,
//! digits, `.`, `_` and `-`, at most 48) is the query. The people come from the app's list,
//! matched by name and handle as it is typed (a handle or name that starts with the query first,
//! then a name with a word that starts with it, then one that holds it, each in the list's order;
//! all of them for an empty query; at most `limit`, 8 by default), or from its search
//! ([`Mentions::search`]): the app reads each query once from [`MentionState::asked`] and answers
//! with [`MentionState::answer`]; an answer to an older query is dropped.
//!
//! In cells, as parts/composer's `cells.pieces.mentionList` note says (sokkel-design e5af65b, from
//! proposal c16, item 9; parts/message-composer's points to it):
//! - The list is the popup's box (the dropdown menu's paints: `popup`, the `item` rows, the
//!   highlighted row on `accent` in `accent-foreground` as every list of choices wears it), 256 px
//!   (30 columns) wide or the composer's width less two columns, and at most 256 px (15 rows)
//!   tall, scrolling to keep the chosen row in view. It stands over the caret's line, its last row
//!   touching it (the 4 px offset is no row), or under the line where the window has no room
//!   above; its words start under the `@`, kept inside the composer's width.
//! - A person is a row: the name in the body role, their detail (a role) beside it in the quiet
//!   ink, the web's second line in one row, and `@handle` at the row's end in the help role, the
//!   web's monospace small text. The avatar is left out: its picture is the app's, and sokkel-tui
//!   draws no avatar part.
//! - With no one to show, a row says `No one by that name` (`mentions.empty`), or `Searching` with
//!   the spinner while the app's search answers (`mentions.searching`).
//!
//! Keys (the composer's `keyboard`), while the list is open: Down and Up move through the people,
//! stopping at the first and last; Home and End reach them, as every list of choices does, the
//! caret staying where it is (the keyboard list since sokkel-design e5af65b); Enter or Tab puts the
//! one chosen in as `@handle` with a space after it (unless one follows) and the caret after that
//! space, Enter never sending; while the app's search has not answered what is typed, Enter and
//! Tab pick no one and are held. Escape closes the list until the next `@`. Every other key edits
//! the text and the list follows it. The pointer: a row under it is chosen, a press puts it in,
//! and a press anywhere on the list keeps the focus in the text.

use crate::chat::Draft;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::Look;
use crate::popup::{Item, Popup, PopupKind, PopupRow};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// The list's width: 256 px.
const LIST_WIDTH_PX: f64 = 256.0;
/// The list's most height: 256 px, its box included.
const LIST_HEIGHT_PX: f64 = 256.0;
/// The longest handle a query reads before it gives up on the `@`.
const LONGEST: usize = 48;

/// A person a composer can mention, and a markdown view draws mentions of (`mentions.people`):
/// their id, name, handle and a detail such as their role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionPerson {
    pub id: String,
    /// The name shown in the suggestions: "Ada Lovelace".
    pub name: String,
    /// What follows the `@` in the text: letters, digits, `.`, `_` and `-`.
    pub handle: String,
    /// Beside the name in the suggestions, such as their role.
    pub detail: Option<String>,
}

impl MentionPerson {
    pub fn new(id: impl Into<String>, name: impl Into<String>, handle: impl Into<String>) -> MentionPerson {
        MentionPerson {
            id: id.into(),
            name: name.into(),
            handle: handle.into(),
            detail: None,
        }
    }

    /// Beside the name in the suggestions, such as their role.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// The words the suggestions say, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionWords {
    /// The list's name: said in the status line with the person chosen.
    pub label: String,
    /// Said when no one matches what is typed.
    pub empty: String,
    /// Said while the app's search answers.
    pub searching: String,
}

impl Default for MentionWords {
    fn default() -> MentionWords {
        MentionWords {
            label: "People to mention".into(),
            empty: "No one by that name".into(),
            searching: "Searching".into(),
        }
    }
}

impl MentionWords {
    /// A word by its message id (`mention.label`, `mention.empty`, `mention.searching`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "mention.label" => &self.label,
            "mention.empty" => &self.empty,
            "mention.searching" => &self.searching,
            _ => return None,
        })
    }
}

/// Whether a character belongs to a handle.
fn handle_char(c: char) -> bool {
    c.is_alphanumeric() || c == '.' || c == '_' || c == '-'
}

/// Whether the character before an `@` lets it start a mention: the start, a space, or an opening
/// mark.
fn opens(before: Option<char>) -> bool {
    before.is_none_or(|p| p.is_whitespace() || "([{\"'\u{201c}\u{2018}".contains(p))
}

/// The mention being typed at the caret (a byte offset), if any: where its `@` is (a byte offset)
/// and what follows it up to the caret.
pub fn mention_query(text: &str, caret: usize) -> Option<(usize, String)> {
    let caret = caret.min(text.len());
    if !text.is_char_boundary(caret) {
        return None;
    }
    let head = &text[..caret];
    for (n, (i, c)) in head.char_indices().rev().enumerate() {
        if n > LONGEST {
            return None;
        }
        if c == '@' {
            return opens(head[..i].chars().next_back()).then(|| (i, head[i + 1..].to_string()));
        }
        if !handle_char(c) {
            return None;
        }
    }
    None
}

/// The text with the mention typed from `start` to `caret` (byte offsets) made into `@handle` and
/// a space after it (unless one follows already), and the caret after that space. A handle the
/// caret stands inside is replaced whole.
pub fn insert_mention(text: &str, start: usize, caret: usize, handle: &str) -> (String, usize) {
    let caret = caret.min(text.len());
    let end = caret
        + text[caret..]
            .chars()
            .take_while(|&c| handle_char(c))
            .map(char::len_utf8)
            .sum::<usize>();
    let after = &text[end..];
    let token = format!("@{handle}");
    let space = if after.starts_with(char::is_whitespace) {
        ""
    } else {
        " "
    };
    let value = format!("{}{token}{space}{after}", &text[..start]);
    (value, start + token.len() + 1)
}

/// The people a query suggests, best first: a handle or a name that starts with it, then a name
/// with a word that starts with it, then one that holds it, each in the list's order; all of them,
/// up to `limit`, for an empty query.
pub fn match_people(people: &[MentionPerson], query: &str, limit: usize) -> Vec<MentionPerson> {
    let wanted = query.trim().to_lowercase();
    if wanted.is_empty() {
        return people.iter().take(limit).cloned().collect();
    }
    let rank = |p: &MentionPerson| -> Option<u8> {
        let handle = p.handle.to_lowercase();
        let name = p.name.to_lowercase();
        if handle.starts_with(&wanted) || name.starts_with(&wanted) {
            Some(0)
        } else if name
            .split(|c: char| c.is_whitespace() || ".-_".contains(c))
            .any(|w| w.starts_with(&wanted))
        {
            Some(1)
        } else if handle.contains(&wanted) || name.contains(&wanted) {
            Some(2)
        } else {
            None
        }
    };
    let mut ranked: Vec<(u8, usize, &MentionPerson)> = people
        .iter()
        .enumerate()
        .filter_map(|(k, p)| rank(p).map(|r| (r, k, p)))
        .collect();
    ranked.sort_by_key(|&(r, k, _)| (r, k));
    ranked.into_iter().take(limit).map(|(_, _, p)| p.clone()).collect()
}

/// Where `s` mentions one of `people`, as lib/mentions reads them: `@` after the start, a space or
/// an opening mark, then a handle matched in any case, a full stop after it not its own. Each its
/// bytes' start and end and the person.
pub(crate) fn find_mentions<'p>(s: &str, people: &'p [MentionPerson]) -> Vec<(usize, usize, &'p MentionPerson)> {
    let mut out = Vec::new();
    let mut prev: Option<char> = None;
    let mut it = s.char_indices().peekable();
    while let Some((i, ch)) = it.next() {
        if ch == '@' && opens(prev) {
            let rest = &s[i + 1..];
            let len: usize = rest.chars().take_while(|&c| handle_char(c)).map(char::len_utf8).sum();
            let mut handle = &rest[..len];
            while let Some(h) = handle.strip_suffix(['.', '-', '_']) {
                handle = h;
            }
            if let Some(p) = people
                .iter()
                .find(|p| !handle.is_empty() && p.handle.to_lowercase() == handle.to_lowercase())
            {
                let end = i + 1 + handle.len();
                out.push((i, end, p));
                while it.peek().is_some_and(|&(j, _)| j < end) {
                    it.next();
                }
                prev = s[..end].chars().next_back();
                continue;
            }
        }
        prev = Some(ch);
    }
    out
}

/// The ids of the people the text mentions, each once, in the order first mentioned.
pub fn mentions_in(text: &str, people: &[MentionPerson]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for (_, _, p) in find_mentions(text, people) {
        if !ids.contains(&p.id) {
            ids.push(p.id.clone());
        }
    }
    ids
}

/// Where the people come from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    List(Vec<MentionPerson>),
    Search,
}

/// How a composer suggests people as an `@` is typed (`mentions`). Give it to
/// [`crate::Composer::mentions`] or [`crate::MessageComposer::mentions`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mentions {
    source: Source,
    limit: usize,
    elapsed_ms: u64,
    words: MentionWords,
}

impl Mentions {
    /// The app's people, matched by name and handle as the query is typed.
    pub fn list(people: impl IntoIterator<Item = MentionPerson>) -> Mentions {
        Mentions {
            source: Source::List(people.into_iter().collect()),
            limit: 8,
            elapsed_ms: 0,
            words: MentionWords::default(),
        }
    }

    /// The app's own search: it reads each query from [`MentionState::asked`] and answers with
    /// [`MentionState::answer`].
    pub fn search() -> Mentions {
        Mentions {
            source: Source::Search,
            ..Mentions::list([])
        }
    }

    /// How many suggestions show at once; 8 by default.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(1);
        self
    }

    /// The spinner's frame while the search answers, after `elapsed_ms`.
    pub fn elapsed(mut self, elapsed_ms: u64) -> Self {
        self.elapsed_ms = elapsed_ms;
        self
    }

    pub fn words(mut self, words: MentionWords) -> Self {
        self.words = words;
        self
    }

    /// The people suggested now: matched from the list, or the search's answer to the query.
    pub fn found(&self, state: &MentionState) -> Vec<MentionPerson> {
        let Some(q) = &state.query else {
            return Vec::new();
        };
        match &self.source {
            Source::List(people) => match_people(people, &q.1, self.limit),
            Source::Search => state
                .answer
                .as_ref()
                .filter(|(asked, _)| *asked == q.1)
                .map(|(_, people)| people.iter().take(self.limit).cloned().collect())
                .unwrap_or_default(),
        }
    }

    /// The app's search has not answered what is typed.
    pub fn searching(&self, state: &MentionState) -> bool {
        self.source == Source::Search
            && state
                .query
                .as_ref()
                .is_some_and(|q| state.answer.as_ref().is_none_or(|(a, _)| *a != q.1))
    }

    /// The people the composer knows: the list's and those picked from a search.
    pub(crate) fn known(&self, state: &MentionState) -> Vec<MentionPerson> {
        let mut people = match &self.source {
            Source::List(p) => p.clone(),
            Source::Search => Vec::new(),
        };
        people.extend(state.known.iter().cloned());
        people
    }

    /// The ids of the people the text mentions, each once (`onMentionedChange`): the list's and those
    /// picked from a search.
    pub fn ids(&self, state: &MentionState, text: &str) -> Vec<String> {
        mentions_in(text, &self.known(state))
    }

    /// The list's words and the person chosen, for the status line while it is open.
    pub fn tip(&self, state: &MentionState) -> Option<String> {
        if !state.is_open() {
            return None;
        }
        let found = self.found(state);
        Some(match found.get(state.active.min(found.len().saturating_sub(1))) {
            Some(p) => format!("{}  {} @{}", self.words.label, p.name, p.handle),
            None if self.searching(state) => format!("{}  {}", self.words.label, self.words.searching),
            None => format!("{}  {}", self.words.label, self.words.empty),
        })
    }

    /// Follow the text after an edit or a move of the caret: open, move or close the list.
    pub(crate) fn follow(&self, state: &mut MentionState, draft: &Draft) {
        state.search = self.source == Source::Search;
        let next = mention_query(&draft.value, draft.cursor);
        if next.as_ref().is_none_or(|n| Some(n.0) != state.dismissed) {
            state.dismissed = None;
        }
        let shown = if state.dismissed.is_none() { next } else { None };
        if shown.as_ref().map(|s| &s.1) != state.query.as_ref().map(|q| &q.1) {
            state.active = 0;
            state.offset = 0;
        }
        state.query = shown;
    }

    /// Put an `@` in at the caret and open the list, as the mention button does: a space before
    /// it unless the caret follows one or stands at the start.
    pub(crate) fn start(&self, state: &mut MentionState, draft: &mut Draft) {
        let before = &draft.value[..draft.cursor];
        let lead = if before.is_empty() || before.ends_with(char::is_whitespace) {
            "@"
        } else {
            " @"
        };
        draft.insert(lead);
        state.dismissed = None;
        self.follow(state, draft);
    }

    fn pick(&self, state: &mut MentionState, draft: &mut Draft, person: MentionPerson) {
        let Some((start, _)) = state.query.take() else {
            return;
        };
        let (value, caret) = insert_mention(&draft.value, start, draft.cursor, &person.handle);
        draft.value = value;
        draft.cursor = caret.min(draft.value.len());
        if !state.known.iter().any(|p| p.id == person.id) {
            state.known.push(person);
        }
        state.active = 0;
        state.offset = 0;
    }

    /// Answer a key while the text has focus. [`Took::No`] while the list is closed or the key is
    /// not its own.
    pub(crate) fn key(&self, state: &mut MentionState, draft: &mut Draft, key: KeyPress) -> Took {
        if !state.is_open() || key.ctrl || key.alt {
            return Took::No;
        }
        let found = self.found(state);
        let n = found.len();
        match key.key {
            Key::Escape => {
                state.dismissed = state.query.take().map(|q| q.0);
                Took::Closed
            }
            Key::Enter | Key::Tab if self.searching(state) => Took::Held,
            _ if n == 0 => Took::No,
            Key::Down => {
                state.active = (state.active + 1).min(n - 1);
                Took::Moved
            }
            Key::Up => {
                state.active = state.active.min(n - 1).saturating_sub(1);
                Took::Moved
            }
            Key::Home => {
                state.active = 0;
                Took::Moved
            }
            Key::End => {
                state.active = n - 1;
                Took::Moved
            }
            Key::Enter | Key::Tab => {
                let person = found[state.active.min(n - 1)].clone();
                self.pick(state, draft, person);
                Took::Edited
            }
            _ => Took::No,
        }
    }

    /// A pointer event where the list was last drawn: a row under it is chosen, a press puts it
    /// in. [`Took::No`] off the list.
    pub(crate) fn pointer(&self, state: &mut MentionState, draft: &mut Draft, p: Pointer) -> Took {
        let Some(area) = state.drawn.filter(|r| r.contains(p.at)) else {
            return Took::No;
        };
        let found = self.found(state);
        let inner_top = area.y + 1;
        let row = (p.at.y >= inner_top && p.at.y + 1 < area.bottom() && p.at.x > area.x && p.at.x + 1 < area.right())
            .then(|| (p.at.y - inner_top) as usize + state.offset)
            .filter(|&k| k < found.len());
        match (p.kind, row) {
            (PointerKind::Move, Some(k)) => {
                if state.active == k {
                    return Took::Held;
                }
                state.active = k;
                Took::Moved
            }
            (PointerKind::Press, Some(k)) => {
                self.pick(state, draft, found[k].clone());
                Took::Edited
            }
            _ => Took::Held,
        }
    }

    fn rows(&self, look: &Look, state: &MentionState) -> Vec<PopupRow> {
        let found = self.found(state);
        if found.is_empty() {
            let words = if self.searching(state) {
                format!("{} {}", look.spinner_frame(self.elapsed_ms), self.words.searching)
            } else {
                self.words.empty.clone()
            };
            return vec![PopupRow::Label(words)];
        }
        found
            .into_iter()
            .map(|p| {
                let mut item = Item::new(p.name).shortcut(format!("@{}", p.handle));
                if let Some(d) = p.detail {
                    item = item.aside(d);
                }
                PopupRow::Item(item)
            })
            .collect()
    }

    /// Draw the list over everything, last, where the composer last drew its text: at the `@`, in
    /// `window`.
    pub(crate) fn render(&self, look: &Look, window: Rect, buf: &mut Buffer, state: &mut MentionState, draft: &Draft) {
        state.drawn = None;
        let Some((start, _)) = state.query.clone() else {
            return;
        };
        if !state.shown {
            return;
        }
        let Some(at) = draft.position(state.text, start) else {
            return;
        };
        let rows = self.rows(look, state);
        let within = state.within;
        let most_rows = ((LIST_HEIGHT_PX / crate::cells::PX_PER_ROW) as u16).max(3);
        let w = crate::cells::cols(LIST_WIDTH_PX)
            .min(within.width.saturating_sub(2))
            .min(window.width)
            .max(8);
        let h = (rows.len() as u16 + 2).min(most_rows).min(window.height);
        // Over the caret's line where the window has room, else under it.
        let y = if at.y >= window.y + h {
            at.y - h
        } else {
            (at.y + 1).min(window.bottom().saturating_sub(h))
        };
        // The words under the `@`, the box inside the composer's width.
        let x =
            at.x.saturating_sub(2)
                .min(within.right().saturating_sub(w))
                .max(within.x)
                .min(window.right().saturating_sub(w))
                .max(window.x);
        let area = Rect::new(x, y, w, h);
        let n = rows.len();
        state.active = state.active.min(n.saturating_sub(1));
        let has_people = matches!(rows.first(), Some(PopupRow::Item(_)));
        let popup = Popup::new(look, PopupKind::Menu, &rows);
        let view = h.saturating_sub(2).max(1) as usize;
        if state.active < state.offset {
            state.offset = state.active;
        } else if state.active >= state.offset + view {
            state.offset = state.active + 1 - view;
        }
        state.offset = state.offset.min(n.saturating_sub(view));
        let popup = popup.offset(state.offset).highlight(has_people.then_some(state.active));
        (&popup).render(area, buf);
        state.drawn = Some(area);
    }
}

/// What a key or the pointer did to the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Took {
    /// Not the list's: the composer answers it.
    No,
    /// The list's, with nothing to show for it: a pick held while the search answers, a press on
    /// the list off its rows.
    Held,
    Moved,
    Closed,
    /// A person put in.
    Edited,
}

/// What the list keeps between frames: the query typed, the person chosen, the search's answer
/// and where it was drawn. A composer's state holds one (`mentions`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MentionState {
    /// The `@`'s byte offset and the query after it, while the list is open.
    query: Option<(usize, String)>,
    /// The person chosen, by their place in the list.
    pub active: usize,
    /// An `@` whose list Escape closed, by its byte offset: closed until the next `@`.
    dismissed: Option<usize>,
    /// The app's latest answer: the query it answers and the people found.
    answer: Option<(String, Vec<MentionPerson>)>,
    /// The last query handed to the app's search.
    asked: Option<String>,
    /// People picked from a search, to read their mentions back.
    known: Vec<MentionPerson>,
    search: bool,
    offset: usize,
    shown: bool,
    within: Rect,
    text: Rect,
    drawn: Option<Rect>,
}

impl MentionState {
    /// The list is open: an `@` is being typed and Escape has not closed it.
    pub fn is_open(&self) -> bool {
        self.query.is_some()
    }

    /// What is typed after the `@`, while the list is open.
    pub fn query(&self) -> Option<&str> {
        self.query.as_ref().map(|q| q.1.as_str())
    }

    /// The query the app's search is to answer, once each ([`Mentions::search`]); call after each
    /// key or paste.
    pub fn asked(&mut self) -> Option<String> {
        if !self.search {
            return None;
        }
        let q = self.query.as_ref()?.1.clone();
        if self.asked.as_ref() == Some(&q) {
            return None;
        }
        self.asked = Some(q.clone());
        Some(q)
    }

    /// The app's search answers `query` with these people; an answer to an older query is dropped.
    pub fn answer(&mut self, query: &str, people: impl IntoIterator<Item = MentionPerson>) {
        if self.query.as_ref().is_some_and(|q| q.1 == query) {
            self.answer = Some((query.to_string(), people.into_iter().collect()));
        }
    }

    /// Where the list was last drawn.
    pub fn list_area(&self) -> Option<Rect> {
        self.drawn
    }

    /// Where the composer drew its text and itself this frame, and whether the text has focus.
    pub(crate) fn place(&mut self, within: Rect, text: Rect, shown: bool) {
        self.within = within;
        self.text = text;
        self.shown = shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_starts_after_a_space_or_the_start_never_inside_a_word() {
        assert_eq!(mention_query("hi @gr", 6), Some((3, "gr".into())));
        assert_eq!(mention_query("@", 1), Some((0, String::new())));
        assert_eq!(mention_query("(@ada", 5), Some((1, "ada".into())));
        assert_eq!(mention_query("ada@example", 11), None);
        assert_eq!(mention_query("@ada x", 6), None);
    }

    #[test]
    fn a_pick_replaces_the_handle_the_caret_stands_in_and_keeps_one_space() {
        assert_eq!(insert_mention("hi @gr", 3, 6, "grace"), ("hi @grace ".into(), 10));
        assert_eq!(insert_mention("@grx there", 0, 2, "grace"), ("@grace there".into(), 7));
    }
}
