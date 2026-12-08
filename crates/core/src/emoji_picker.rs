//! EmojiPicker, from sokkel-design `parts/emoji-picker`.
//!
//! The full list of emoji to pick one from: a search over their English names and keywords with a
//! skin tone button beside it, a grid of 8 to a row grouped by kind under headings that stay at the
//! top as it scrolls, Recent first, and a tab per group along the foot. The emoji and their names
//! are the app's data ([`EmojiGroup`]): a terminal library carries no emoji data set, and the app
//! knows which emoji its readers' terminals draw.
//!
//! In cells (sokkel-tui's reading, proposal c16; the spec has no `cells` note yet):
//! - The box is 320 px (38 columns, never wider than its room) by 384 px (21 rows, as the
//!   notification inbox reads 384), on `popover` in a `border` box rounded by `radius-surface`
//!   when framed ([`EmojiPicker::framed`], the popover's frame); unframed it stands on what holds it.
//! - The head is one row: the search (the field's control, its edge in its pad cells, the search
//!   glyph, the query or Search, the clear `x` once there is a query), a column, then the tone
//!   button, four columns (a pad, the raised hand in the chosen tone, a pad). Its 8 px over and 6 px
//!   under are no rows. Open, the tone choice takes the row: the six hands spread across it, the
//!   chosen on `muted`.
//! - The grid is padded a column across (8 px). A heading is a row in the badge role in
//!   `muted-foreground`, padded a column; its 6 px over and 4 px under are no rows. A cell is four
//!   columns (a pad, the emoji measured, two columns for most, a pad), eight to a row, the rows
//!   touching. The heading of the section under the grid's top row stays drawn on that row.
//! - The tabs are a rule row in `border` over a row of tabs spread across the box: the clock for
//!   Recent, a group's first emoji for its tab (the web's group icons have no cell form). The
//!   current tab is the rule over it drawn heavy (`rule-heavy`) in `primary`, the bar standing
//!   over the tab rather than under it, so the tabs keep two rows.
//! - Focus on a cell or a tone hand is the ring in its own pad cells, the cell on the hover wash;
//!   on a tab or the tone button, the ring in the cells beside it; without color, reverse video.
//! - Loading is the spinner and its words, centered, from 250 ms; failed, the words and Try again
//!   (an outline button); empty, the words.
//!
//! Keys (the spec's `keyboard`): typing goes to the search, Down enters the grid at the cell last
//! reached, Enter in the search picks the first found; in the grid the arrows move by cell and by
//! row across sections, Up from the first row back to the search, Home and End to the ends, Enter
//! or Space picks; on the tabs Left and Right move, Enter or Space scrolls to the group; Escape
//! clears the search, then closes ([`PickerEvent::OpenChange(false)`]); Tab and Shift+Tab go round the search,
//! the tone button, the grid and the tabs. The focused cell's, tab's or hand's name is said in the
//! status line ([`EmojiPicker::tip`]).

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::cells::cols;
use crate::chat::{self, Face, Ring, legible};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Clear, StatefulWidget, Widget};

/// The box's width and height in px (`layout.boxWidth`, `layout.boxHeight`).
const BOX_PX: f64 = 320.0;
/// 384 px read at 18 px a row, as the notification inbox reads it.
const BOX_ROWS: u16 = 21;
/// Emoji to a row (`layout.columns`).
pub const COLUMNS: usize = 8;
/// The columns a cell takes: a pad, the emoji, a pad.
const CELL_COLS: u16 = 4;
/// The spinner shows once the load has taken this long.
const SPINNER_AFTER_MS: u64 = 250;
/// How many recent emoji are kept (`recentLimit`).
pub const RECENT_LIMIT: usize = 24;
/// The raised hand, which the tone button and the tone choice show in each tone.
const HAND: &str = "\u{270B}";

/// The kinds of group the list holds, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmojiGroupKind {
    Smileys,
    People,
    Animals,
    Food,
    Activities,
    Travel,
    Objects,
    Symbols,
    Flags,
}

/// One emoji: as drawn, its English name, its keywords, and whether it takes a skin tone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emoji {
    pub emoji: String,
    pub name: String,
    pub keywords: Vec<String>,
    pub tones: bool,
}

impl Emoji {
    pub fn new(emoji: impl Into<String>, name: impl Into<String>) -> Emoji {
        Emoji {
            emoji: emoji.into(),
            name: name.into(),
            keywords: Vec::new(),
            tones: false,
        }
    }

    pub fn keywords(mut self, words: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.keywords = words.into_iter().map(Into::into).collect();
        self
    }

    /// It takes a skin tone: listed and picked in the chosen one.
    pub fn tones(mut self, on: bool) -> Self {
        self.tones = on;
        self
    }

    /// As drawn in skin tone `tone`.
    pub fn in_tone(&self, tone: u8) -> String {
        if self.tones {
            chat::toned(&self.emoji, tone)
        } else {
            self.emoji.clone()
        }
    }
}

/// A group of the list: its kind and its emoji.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiGroup {
    pub kind: EmojiGroupKind,
    pub emoji: Vec<Emoji>,
}

impl EmojiGroup {
    pub fn new(kind: EmojiGroupKind, emoji: impl IntoIterator<Item = Emoji>) -> EmojiGroup {
        EmojiGroup {
            kind,
            emoji: emoji.into_iter().collect(),
        }
    }
}

/// The picker's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiWords {
    pub search: String,
    pub search_label: String,
    pub recent: String,
    pub smileys: String,
    pub people: String,
    pub animals: String,
    pub food: String,
    pub activities: String,
    pub travel: String,
    pub objects: String,
    pub symbols: String,
    pub flags: String,
    pub results: String,
    pub empty: String,
    pub loading: String,
    pub failed: String,
    pub retry: String,
    pub skin_tone: String,
    /// The tones' names, the default first, then light to dark.
    pub tones: [String; 6],
    pub tabs: String,
    pub label: String,
}

impl Default for EmojiWords {
    fn default() -> EmojiWords {
        EmojiWords {
            search: "Search".into(),
            search_label: "Search emoji".into(),
            recent: "Recent".into(),
            smileys: "Smileys and emotion".into(),
            people: "People and body".into(),
            animals: "Animals and nature".into(),
            food: "Food and drink".into(),
            activities: "Activities".into(),
            travel: "Travel and places".into(),
            objects: "Objects".into(),
            symbols: "Symbols".into(),
            flags: "Flags".into(),
            results: "Search results".into(),
            empty: "No emoji found".into(),
            loading: "Loading emoji".into(),
            failed: "The emoji could not be loaded".into(),
            retry: "Try again".into(),
            skin_tone: "Skin tone".into(),
            tones: [
                "Default".into(),
                "Light".into(),
                "Medium-light".into(),
                "Medium".into(),
                "Medium-dark".into(),
                "Dark".into(),
            ],
            tabs: "Emoji groups".into(),
            label: "Emoji".into(),
        }
    }
}

impl EmojiWords {
    /// A group's words.
    pub fn group(&self, kind: EmojiGroupKind) -> &str {
        match kind {
            EmojiGroupKind::Smileys => &self.smileys,
            EmojiGroupKind::People => &self.people,
            EmojiGroupKind::Animals => &self.animals,
            EmojiGroupKind::Food => &self.food,
            EmojiGroupKind::Activities => &self.activities,
            EmojiGroupKind::Travel => &self.travel,
            EmojiGroupKind::Objects => &self.objects,
            EmojiGroupKind::Symbols => &self.symbols,
            EmojiGroupKind::Flags => &self.flags,
        }
    }
}

/// Which stop of the picker has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerFocus {
    #[default]
    Search,
    ToneButton,
    /// A hand of the open tone choice, 0 to 5.
    Tone(u8),
    /// The cell the arrows last reached ([`PickerState::cell`]).
    Cell,
    /// A tab, by its place along the foot.
    Tab(usize),
    /// Try again, after a failed load.
    Retry,
}

/// What the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerHit {
    Search,
    Clear,
    ToneButton,
    Tone(u8),
    Cell(usize),
    Tab(usize),
    Retry,
}

/// The picker's state, kept by the app between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickerState {
    /// The search.
    pub query: String,
    /// The skin tone, 0 the default, 1 to 5 light to dark (`skinTone`).
    pub tone: u8,
    pub focus: PickerFocus,
    /// The cell the arrows last reached, by its place in the grid.
    pub cell: usize,
    /// The tone choice is open in the head's place.
    pub tone_open: bool,
    /// The grid's top row.
    pub scroll: u16,
    pub hover: Option<PickerHit>,
    /// Focus was reached by the keyboard: the ring shows.
    pub keyboard: bool,
    hits: Vec<(PickerHit, Rect)>,
    grid: Rect,
    area: Rect,
}

impl PickerState {
    /// A picker opened with `query` (`defaultQuery`), focus in the search.
    pub fn new(query: impl Into<String>) -> PickerState {
        PickerState {
            query: query.into(),
            keyboard: true,
            ..PickerState::default()
        }
    }

    /// Where the picker was last drawn.
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Where the caret goes while the search has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        if self.focus != PickerFocus::Search || self.tone_open {
            return None;
        }
        let r = self.hits.iter().find(|(h, _)| *h == PickerHit::Search)?.1;
        let room = r.width.saturating_sub(4 + if self.query.is_empty() { 0 } else { 2 });
        let at = r.x + 3 + (text::width(&self.query) as u16).min(room.saturating_sub(1));
        Some(Position::new(at, r.y))
    }
}

/// What a key or the pointer did to the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerEvent {
    Ignored,
    /// Focus, the hover, the grid's scroll or the tone choice moved.
    Moved,
    /// The search changed.
    Searched,
    /// An emoji picked (`onSelect`): as drawn in the chosen tone, and its English name.
    Select {
        emoji: String,
        name: String,
    },
    /// The skin tone chosen (`onSkinToneChange`).
    Tone(u8),
    /// Try again pressed: the app loads the list again.
    Retry,
    /// Escape with the search empty (`onOpenChange(false)`): the popover closes, focus back on its trigger.
    OpenChange(bool),
}

/// One section of the grid: its heading, where its emoji start in the grid, how many, its tab.
#[derive(Debug, Clone)]
struct Section {
    title: String,
    start: usize,
    len: usize,
}

/// The grid as drawn: its sections, each emoji as drawn and its name.
#[derive(Debug, Clone, Default)]
struct Grid {
    sections: Vec<Section>,
    items: Vec<(String, String)>,
}

impl Grid {
    /// The first content row of each section (its heading), and the rows in all.
    fn rows(&self) -> (Vec<u16>, u16) {
        let mut y = 0u16;
        let tops = self
            .sections
            .iter()
            .map(|s| {
                let at = y;
                y += 1 + s.len.div_ceil(COLUMNS) as u16;
                at
            })
            .collect();
        (tops, y)
    }

    /// The section a cell is in, and its place in it.
    fn locate(&self, cell: usize) -> Option<(usize, usize)> {
        self.sections
            .iter()
            .position(|s| cell >= s.start && cell < s.start + s.len)
            .map(|k| (k, cell - self.sections[k].start))
    }

    /// The content row a cell stands on.
    fn row_of(&self, cell: usize) -> u16 {
        let (tops, _) = self.rows();
        self.locate(cell).map_or(0, |(s, k)| tops[s] + 1 + (k / COLUMNS) as u16)
    }

    /// The section whose rows hold content row `row`.
    fn section_at(&self, row: u16) -> Option<usize> {
        let (tops, _) = self.rows();
        tops.iter().rposition(|&t| t <= row)
    }
}

/// An emoji picker. Build it each frame from the app's list; draw it with its [`PickerState`].
#[derive(Debug, Clone)]
pub struct EmojiPicker<'a> {
    look: &'a Look,
    groups: Vec<EmojiGroup>,
    recent: Vec<String>,
    tones: bool,
    framed: bool,
    loading: Option<u64>,
    failed: bool,
    words: EmojiWords,
}

impl<'a> EmojiPicker<'a> {
    /// The same picker drawn in `look`: a part that wears a scheme draws what is inside it so.
    pub(crate) fn wearing<'b>(&self, look: &'b Look) -> EmojiPicker<'b> {
        EmojiPicker {
            look,
            groups: self.groups.clone(),
            recent: self.recent.clone(),
            tones: self.tones,
            framed: self.framed,
            loading: self.loading,
            failed: self.failed,
            words: self.words.clone(),
        }
    }

    pub fn new(look: &'a Look, groups: impl IntoIterator<Item = EmojiGroup>) -> EmojiPicker<'a> {
        EmojiPicker {
            look,
            groups: groups.into_iter().collect(),
            recent: Vec::new(),
            tones: true,
            framed: true,
            loading: None,
            failed: false,
            words: EmojiWords::default(),
        }
    }

    /// The emoji picked lately, newest first, as picked (`recent`).
    pub fn recent(mut self, recent: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.recent = recent.into_iter().map(Into::into).collect();
        self
    }

    /// Offers the skin tone button beside the search (`skinTones`), on by default.
    pub fn skin_tones(mut self, on: bool) -> Self {
        self.tones = on;
        self
    }

    /// Drawn in a box of its own, the popover's frame; on by default. Off, it stands on what holds
    /// it, as it does inline.
    pub fn framed(mut self, on: bool) -> Self {
        self.framed = on;
        self
    }

    /// The list is loading, for `elapsed_ms` so far: the spinner from 250 ms, the tabs shut.
    pub fn loading(mut self, loading: bool, elapsed_ms: u64) -> Self {
        self.loading = loading.then_some(elapsed_ms);
        self
    }

    /// The list could not be loaded: the words and Try again.
    pub fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }

    pub fn words(mut self, words: EmojiWords) -> Self {
        self.words = words;
        self
    }

    /// Its width in columns, framed: 320 px.
    pub fn width() -> u16 {
        cols(BOX_PX)
    }

    /// Its height in rows, framed: 384 px.
    pub fn height() -> u16 {
        BOX_ROWS
    }

    /// The recent list after a pick (`onRecentChange`): the emoji first, the rest after it with it
    /// taken out, cut to `limit`.
    pub fn remember(recent: &mut Vec<String>, emoji: &str, limit: usize) {
        recent.retain(|e| e != emoji);
        recent.insert(0, emoji.to_string());
        recent.truncate(limit);
    }

    /// Where the picker opens as a popover for a trigger at `anchor` in `window`: over it, its
    /// start level with the trigger's (`side` top, `align` start), under it where there is no room
    /// over it; a column from the window's edges (8 px), never wider than the window less 2.
    pub fn place(window: Rect, anchor: Rect) -> Rect {
        let w = Self::width().min(window.width.saturating_sub(2)).max(1);
        let h = Self::height().min(window.height);
        let x = anchor
            .x
            .min(window.right().saturating_sub(w + 1))
            .max(window.x + 1.min(window.width));
        let above = anchor.y.saturating_sub(window.y);
        let below = window.bottom().saturating_sub(anchor.bottom());
        let y = if above >= h || above >= below {
            anchor.y.saturating_sub(h.min(above))
        } else {
            anchor.bottom()
        };
        let h = if y < anchor.y { h.min(above) } else { h.min(below) };
        Rect::new(x, y, w, h)
    }

    /// Whether the list is there to pick from: not loading, not failed.
    fn ready(&self) -> bool {
        self.loading.is_none() && !self.failed
    }

    /// An emoji's name, by the emoji as drawn in any tone.
    fn name_of(&self, drawn: &str) -> String {
        self.groups
            .iter()
            .flat_map(|g| &g.emoji)
            .find(|e| e.emoji == drawn || (e.tones && (0..=5).any(|t| e.in_tone(t) == drawn)))
            .map_or_else(String::new, |e| e.name.clone())
    }

    /// The emoji the search finds: those whose name or keywords hold every word of it, those named
    /// by it first, then those whose name starts with it, shorter names first.
    pub fn found(&self, query: &str) -> Vec<&Emoji> {
        let q = query.trim().to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(u8, usize, usize, &Emoji)> = Vec::new();
        for (k, e) in self.groups.iter().flat_map(|g| &g.emoji).enumerate() {
            let name = e.name.to_lowercase();
            let keys: Vec<String> = e.keywords.iter().map(|w| w.to_lowercase()).collect();
            let holds = |w: &str| name.contains(w) || keys.iter().any(|kw| kw.contains(w));
            if !words.iter().all(|w| holds(w)) {
                continue;
            }
            let rank = if name == q {
                0
            } else if name.starts_with(&q) {
                1
            } else {
                2
            };
            hits.push((rank, name.len(), k, e));
        }
        hits.sort_by_key(|&(r, n, k, _)| (r, if r < 2 { n } else { 0 }, k));
        hits.into_iter().map(|h| h.3).collect()
    }

    fn grid(&self, state: &PickerState) -> Grid {
        let mut g = Grid::default();
        if !self.ready() {
            return g;
        }
        let push = |g: &mut Grid, title: String, items: Vec<(String, String)>| {
            if items.is_empty() {
                return;
            }
            g.sections.push(Section {
                title,
                start: g.items.len(),
                len: items.len(),
            });
            g.items.extend(items);
        };
        if !state.query.trim().is_empty() {
            let items = self
                .found(&state.query)
                .into_iter()
                .map(|e| (e.in_tone(state.tone), e.name.clone()))
                .collect();
            push(&mut g, self.words.results.clone(), items);
            return g;
        }
        let recent = self.recent.iter().map(|e| (e.clone(), self.name_of(e))).collect();
        push(&mut g, self.words.recent.clone(), recent);
        for grp in &self.groups {
            let items = grp
                .emoji
                .iter()
                .map(|e| (e.in_tone(state.tone), e.name.clone()))
                .collect();
            push(&mut g, self.words.group(grp.kind).to_string(), items);
        }
        g
    }

    /// The tabs along the foot: Recent while there are recent emoji, then each group with emoji;
    /// each its glyph, its words and its section.
    fn tabs(&self) -> Vec<(String, String)> {
        let mut t = Vec::new();
        if !self.recent.is_empty() {
            t.push((self.look.glyphs().clock.to_string(), self.words.recent.clone()));
        }
        for g in &self.groups {
            if let Some(first) = g.emoji.first() {
                t.push((first.emoji.clone(), self.words.group(g.kind).to_string()));
            }
        }
        t
    }

    /// The tab of the section under the grid's top row; none while searching.
    fn current_tab(&self, state: &PickerState, grid: &Grid) -> Option<usize> {
        if !state.query.trim().is_empty() || grid.sections.is_empty() {
            return None;
        }
        grid.section_at(state.scroll)
    }

    /// The stops in Tab's order.
    fn stops(&self, state: &PickerState, grid: &Grid) -> Vec<PickerFocus> {
        let mut s = vec![PickerFocus::Search];
        if self.tones {
            s.push(PickerFocus::ToneButton);
        }
        if !grid.items.is_empty() {
            s.push(PickerFocus::Cell);
        }
        if self.ready() && !self.tabs().is_empty() {
            s.push(PickerFocus::Tab(self.current_tab(state, grid).unwrap_or(0)));
        }
        if self.failed {
            s.push(PickerFocus::Retry);
        }
        s
    }

    /// The grid's view rows, from the last frame or the box's own.
    fn view_rows(&self, state: &PickerState) -> u16 {
        if state.grid.height > 0 {
            state.grid.height
        } else {
            BOX_ROWS.saturating_sub(if self.framed { 5 } else { 3 })
        }
    }

    /// Keep the focused cell in view, under the heading that stays at the top.
    fn reveal(&self, state: &mut PickerState, grid: &Grid) {
        let row = grid.row_of(state.cell);
        let h = self.view_rows(state).max(2);
        if row < state.scroll + 1 {
            state.scroll = row.saturating_sub(1);
        } else if row >= state.scroll + h {
            state.scroll = row + 1 - h;
        }
    }

    fn scroll_to(&self, state: &mut PickerState, grid: &Grid, section: usize) {
        let (tops, rows) = grid.rows();
        let h = self.view_rows(state);
        state.scroll = tops.get(section).copied().unwrap_or(0).min(rows.saturating_sub(h));
        if let Some(s) = grid.sections.get(section) {
            state.cell = s.start;
        }
    }

    fn pick(&self, grid: &Grid, cell: usize) -> PickerEvent {
        grid.items
            .get(cell)
            .map_or(PickerEvent::Ignored, |(emoji, name)| PickerEvent::Select {
                emoji: emoji.clone(),
                name: name.clone(),
            })
    }

    /// Press the tab at `k`: the search cleared, the grid scrolled to its group.
    fn press_tab(&self, state: &mut PickerState, k: usize) -> PickerEvent {
        if !self.ready() {
            return PickerEvent::Ignored;
        }
        state.query.clear();
        let grid = self.grid(state);
        self.scroll_to(state, &grid, k);
        PickerEvent::Moved
    }

    /// Answer a key while focus is in the picker.
    pub fn handle(&self, state: &mut PickerState, key: KeyPress) -> PickerEvent {
        if key.alt || key.ctrl {
            return PickerEvent::Ignored;
        }
        state.keyboard = true;
        let grid = self.grid(state);
        state.cell = state.cell.min(grid.items.len().saturating_sub(1));
        if state.tone_open {
            let PickerFocus::Tone(k) = state.focus else {
                state.focus = PickerFocus::Tone(state.tone);
                return PickerEvent::Moved;
            };
            return match key.key {
                Key::Escape => {
                    state.tone_open = false;
                    state.focus = PickerFocus::ToneButton;
                    PickerEvent::Moved
                }
                Key::Left if k > 0 => {
                    state.focus = PickerFocus::Tone(k - 1);
                    PickerEvent::Moved
                }
                Key::Right if k < 5 => {
                    state.focus = PickerFocus::Tone(k + 1);
                    PickerEvent::Moved
                }
                Key::Enter | Key::Char(' ') => {
                    state.tone = k;
                    state.tone_open = false;
                    state.focus = PickerFocus::ToneButton;
                    PickerEvent::Tone(k)
                }
                _ => PickerEvent::Ignored,
            };
        }
        if let Key::Tab | Key::BackTab = key.key {
            let stops = self.stops(state, &grid);
            let at = stops
                .iter()
                .position(|s| std::mem::discriminant(s) == std::mem::discriminant(&state.focus))
                .unwrap_or(0);
            let n = stops.len();
            let to = if key.key == Key::Tab {
                (at + 1) % n
            } else {
                (at + n - 1) % n
            };
            state.focus = stops[to];
            if state.focus == PickerFocus::Cell {
                self.reveal(state, &grid);
            }
            return PickerEvent::Moved;
        }
        if key.key == Key::Escape {
            if !state.query.is_empty() {
                state.query.clear();
                state.focus = PickerFocus::Search;
                return PickerEvent::Searched;
            }
            return PickerEvent::OpenChange(false);
        }
        match state.focus {
            PickerFocus::Search => match key.key {
                Key::Char(c) => {
                    state.query.push(c);
                    state.cell = 0;
                    state.scroll = 0;
                    PickerEvent::Searched
                }
                Key::Backspace if !state.query.is_empty() => {
                    state.query.pop();
                    state.cell = 0;
                    state.scroll = 0;
                    PickerEvent::Searched
                }
                Key::Down if !grid.items.is_empty() => {
                    state.focus = PickerFocus::Cell;
                    self.reveal(state, &grid);
                    PickerEvent::Moved
                }
                Key::Enter if !state.query.trim().is_empty() => self.pick(&grid, 0),
                _ => PickerEvent::Ignored,
            },
            PickerFocus::ToneButton if key.is_press() => {
                state.tone_open = true;
                state.focus = PickerFocus::Tone(state.tone);
                PickerEvent::Moved
            }
            PickerFocus::ToneButton | PickerFocus::Tone(_) => PickerEvent::Ignored,
            PickerFocus::Retry if key.is_press() => PickerEvent::Retry,
            PickerFocus::Retry => PickerEvent::Ignored,
            PickerFocus::Tab(k) => {
                let n = self.tabs().len();
                match key.key {
                    Key::Left if k > 0 => {
                        state.focus = PickerFocus::Tab(k - 1);
                        PickerEvent::Moved
                    }
                    Key::Right if k + 1 < n => {
                        state.focus = PickerFocus::Tab(k + 1);
                        PickerEvent::Moved
                    }
                    Key::Enter | Key::Char(' ') => self.press_tab(state, k),
                    _ => PickerEvent::Ignored,
                }
            }
            PickerFocus::Cell => {
                let n = grid.items.len();
                if n == 0 {
                    return PickerEvent::Ignored;
                }
                let Some((s, k)) = grid.locate(state.cell) else {
                    return PickerEvent::Ignored;
                };
                let col = k % COLUMNS;
                let to = match key.key {
                    Key::Left => state.cell.checked_sub(1),
                    Key::Right => (state.cell + 1 < n).then_some(state.cell + 1),
                    Key::Home => Some(0),
                    Key::End => Some(n - 1),
                    Key::Up => {
                        if k >= COLUMNS {
                            Some(state.cell - COLUMNS)
                        } else if s > 0 {
                            let p = &grid.sections[s - 1];
                            let last_row = (p.len - 1) / COLUMNS;
                            Some(p.start + (last_row * COLUMNS + col).min(p.len - 1))
                        } else {
                            state.focus = PickerFocus::Search;
                            return PickerEvent::Moved;
                        }
                    }
                    Key::Down => {
                        let sec = &grid.sections[s];
                        let row = k / COLUMNS;
                        if (row + 1) * COLUMNS < sec.len {
                            Some(sec.start + ((row + 1) * COLUMNS + col).min(sec.len - 1))
                        } else {
                            grid.sections.get(s + 1).map(|nx| nx.start + col.min(nx.len - 1))
                        }
                    }
                    Key::Enter | Key::Char(' ') => return self.pick(&grid, state.cell),
                    _ => return PickerEvent::Ignored,
                };
                match to {
                    Some(c) if c != state.cell => {
                        state.cell = c;
                        self.reveal(state, &grid);
                        PickerEvent::Moved
                    }
                    _ => PickerEvent::Ignored,
                }
            }
        }
    }

    /// Text pasted into the search.
    pub fn paste(&self, state: &mut PickerState, words: &str) -> PickerEvent {
        if state.focus != PickerFocus::Search {
            return PickerEvent::Ignored;
        }
        let words: String = words.chars().filter(|c| !c.is_control()).collect();
        if words.is_empty() {
            return PickerEvent::Ignored;
        }
        state.query += &words;
        state.scroll = 0;
        state.cell = 0;
        PickerEvent::Searched
    }

    /// What the pointer is over, where the picker was last drawn.
    pub fn hit(&self, state: &PickerState, at: Position) -> Option<PickerHit> {
        state.hits.iter().rev().find(|(_, r)| r.contains(at)).map(|(h, _)| *h)
    }

    /// A pointer event, where the picker was last drawn: a press picks a cell, presses a tab, the
    /// tone button, a hand or Try again, or clears the search; the hover follows the pointer, and
    /// the wheel scrolls the grid.
    pub fn pointer(&self, state: &mut PickerState, p: Pointer) -> PickerEvent {
        let hit = self.hit(state, p.at);
        let grid = self.grid(state);
        match p.kind {
            PointerKind::Move => {
                if state.hover == hit {
                    return PickerEvent::Ignored;
                }
                state.hover = hit;
                PickerEvent::Moved
            }
            PointerKind::ScrollDown | PointerKind::ScrollUp if state.grid.contains(p.at) => {
                let (_, rows) = grid.rows();
                let end = rows.saturating_sub(state.grid.height);
                state.scroll = if p.kind == PointerKind::ScrollDown {
                    (state.scroll + 3).min(end)
                } else {
                    state.scroll.saturating_sub(3)
                };
                PickerEvent::Moved
            }
            PointerKind::Press => {
                state.keyboard = false;
                match hit {
                    Some(PickerHit::Cell(c)) => {
                        state.cell = c;
                        state.focus = PickerFocus::Cell;
                        self.pick(&grid, c)
                    }
                    Some(PickerHit::Tab(k)) => {
                        state.focus = PickerFocus::Tab(k);
                        self.press_tab(state, k)
                    }
                    Some(PickerHit::ToneButton) => {
                        state.tone_open = true;
                        state.focus = PickerFocus::Tone(state.tone);
                        PickerEvent::Moved
                    }
                    Some(PickerHit::Tone(k)) => {
                        state.tone = k;
                        state.tone_open = false;
                        state.focus = PickerFocus::ToneButton;
                        PickerEvent::Tone(k)
                    }
                    Some(PickerHit::Clear) => {
                        state.query.clear();
                        state.focus = PickerFocus::Search;
                        PickerEvent::Searched
                    }
                    Some(PickerHit::Search) => {
                        state.focus = PickerFocus::Search;
                        PickerEvent::Moved
                    }
                    Some(PickerHit::Retry) => PickerEvent::Retry,
                    None => PickerEvent::Ignored,
                }
            }
            _ => PickerEvent::Ignored,
        }
    }

    /// What the status line says for the stop with focus: the cell's name, the tab's group, the
    /// tone button's or a hand's name.
    pub fn tip(&self, state: &PickerState) -> Option<String> {
        match state.focus {
            PickerFocus::Search => None,
            PickerFocus::ToneButton => Some(format!(
                "{}, {}",
                self.words.skin_tone,
                self.words.tones[state.tone.min(5) as usize]
            )),
            PickerFocus::Tone(k) => Some(format!(
                "{}, {}",
                self.words.skin_tone,
                self.words.tones[k.min(5) as usize]
            )),
            PickerFocus::Cell => self.grid(state).items.get(state.cell).map(|(_, n)| n.clone()),
            PickerFocus::Tab(k) => self.tabs().get(k).map(|(_, w)| w.clone()),
            PickerFocus::Retry => None,
        }
    }
}

impl StatefulWidget for &EmojiPicker<'_> {
    type State = PickerState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut PickerState) {
        let area = area.intersection(buf.area);
        state.area = area;
        state.hits.clear();
        state.grid = Rect::default();
        if area.width < 12 || area.height < 4 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let pop = look
            .paint("emoji-picker.base.rest.box", "ground")
            .unwrap_or_else(|| look.color("popover"));
        let ink = look
            .paint("emoji-picker.base.rest.box", "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let quiet = look.color("muted-foreground");

        let inner = if self.framed {
            Clear.render(area, buf);
            let block = Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(look.color("border"))).bg(t(look.color("background"))));
            let inner = block.inner(area);
            block.render(area, buf);
            inner
        } else {
            area
        };
        buf.set_style(inner, Style::new().bg(t(pop)).fg(t(ink)));
        if inner.height < 3 {
            return;
        }
        let focus_ring = |piece: &str| {
            look.ring(&format!("emoji-picker.base.focus.{piece}"), "ring")
                .unwrap_or_else(|| look.color("ring"))
        };
        let wash = |piece: &str| look.paint(&format!("emoji-picker.base.hover.{piece}"), "ground");
        let kb = state.keyboard;

        // The head: the search and the tone button, or the tone choice.
        let y = inner.y;
        if state.tone_open {
            let slot = inner.width / 6;
            for k in 0..6u8 {
                let x = inner.x + k as u16 * slot + slot.saturating_sub(CELL_COLS) / 2;
                let chosen = k == state.tone;
                let hovered = state.hover == Some(PickerHit::Tone(k));
                let ground = if chosen {
                    look.paint("emoji-picker.base.chosen.toneChoice", "ground")
                } else if hovered {
                    wash("toneChoice")
                } else {
                    None
                };
                let focused = state.focus == PickerFocus::Tone(k);
                let face = Face {
                    ground,
                    ink,
                    edge: None,
                };
                let ring = focused.then(|| Ring::Inside(focus_ring("toneChoice")));
                let hand = chat::toned(HAND, k);
                chat::control(look, buf, x, y, CELL_COLS, &hand, Style::new(), face, ring);
                state.hits.push((PickerHit::Tone(k), Rect::new(x, y, CELL_COLS, 1)));
            }
        } else {
            let tone_w = if self.tones { CELL_COLS } else { 0 };
            let search_w = inner.width.saturating_sub(tone_w + u16::from(self.tones));
            self.draw_search(buf, Rect::new(inner.x, y, search_w, 1), state);
            if self.tones {
                let x = inner.right() - tone_w;
                let hovered = state.hover == Some(PickerHit::ToneButton);
                let ground = hovered.then(|| wash("toneButton")).flatten();
                let focused = state.focus == PickerFocus::ToneButton && kb;
                let ring = focused.then(|| Ring::Inside(focus_ring("toneButton")));
                let hand = chat::toned(HAND, state.tone);
                chat::control(
                    look,
                    buf,
                    x,
                    y,
                    tone_w,
                    &hand,
                    Style::new(),
                    Face {
                        ground,
                        ink,
                        edge: None,
                    },
                    ring,
                );
                state.hits.push((PickerHit::ToneButton, Rect::new(x, y, tone_w, 1)));
            }
        }

        // The tabs: a rule row and a row of tabs at the foot.
        let tabs = self.tabs();
        let tab_rows = if tabs.is_empty() && self.ready() { 0 } else { 2 };
        let grid_area = Rect::new(
            inner.x + 1,
            y + 1,
            inner.width.saturating_sub(2),
            inner.height.saturating_sub(1 + tab_rows),
        );
        state.grid = grid_area;
        let grid = self.grid(state);
        state.cell = state.cell.min(grid.items.len().saturating_sub(1));
        let (tops, rows) = grid.rows();
        state.scroll = state.scroll.min(rows.saturating_sub(grid_area.height));

        let center = |buf: &mut Buffer, y: u16, words: &str, st: Style| {
            let words = text::truncate(words, grid_area.width as usize, glyphs.ellipsis);
            let x = grid_area.x + grid_area.width.saturating_sub(text::width(&words) as u16) / 2;
            chat::put(buf, x, y, &words, grid_area.width, st);
        };
        let mid = grid_area.y + grid_area.height.saturating_sub(1) / 2;
        let body = TextRole::Body.style(look).fg(t(quiet)).bg(t(pop));
        if let Some(ms) = self.loading {
            if ms >= SPINNER_AFTER_MS {
                let ink = look.paint("emoji-picker.base.rest.loading", "ink").unwrap_or(quiet);
                let words = format!("{} {}", look.spinner_frame(ms), self.words.loading);
                center(buf, mid, &words, body.fg(t(ink)));
            }
        } else if self.failed {
            let ink = look.paint("emoji-picker.base.rest.failed", "ink").unwrap_or(quiet);
            center(buf, mid.saturating_sub(1), &self.words.failed, body.fg(t(ink)));
            let b = Button::new(look, self.words.retry.clone())
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Sm)
                .focused(state.focus == PickerFocus::Retry && kb)
                .hovered(state.hover == Some(PickerHit::Retry));
            let w = b.width();
            let r = Rect::new(grid_area.x + grid_area.width.saturating_sub(w) / 2, mid + 1, w, 1);
            (&b).render(r, buf);
            state.hits.push((PickerHit::Retry, r));
        } else if grid.items.is_empty() {
            let ink = look.paint("emoji-picker.base.rest.empty", "ink").unwrap_or(quiet);
            center(buf, mid, &self.words.empty, body.fg(t(ink)));
        } else {
            self.draw_grid(buf, grid_area, state, &grid, &tops);
        }

        if tab_rows == 0 || inner.height < 4 {
            return;
        }
        let rule_y = inner.bottom() - 2;
        let tab_y = inner.bottom() - 1;
        let rule = look
            .paint("emoji-picker.base.rest.tabs", "rule")
            .unwrap_or_else(|| look.color("border"));
        for x in inner.x..inner.right() {
            buf[(x, rule_y)]
                .set_symbol(glyphs.rule)
                .set_style(Style::new().fg(t(rule)).bg(t(pop)));
        }
        let current = self.current_tab(state, &grid);
        let n = tabs.len().max(1) as u16;
        let shut = !self.ready();
        for (k, (icon, _)) in tabs.iter().enumerate() {
            let k16 = k as u16;
            let x0 = inner.x + k16 * inner.width / n;
            let x1 = inner.x + (k16 + 1) * inner.width / n;
            let slot = Rect::new(x0, tab_y, x1 - x0, 1);
            let hovered = !shut && state.hover == Some(PickerHit::Tab(k));
            let st_key = if shut {
                "disabled"
            } else if current == Some(k) {
                "current"
            } else if hovered {
                "hover"
            } else {
                "rest"
            };
            let key = format!("emoji-picker.base.{st_key}.tab");
            let tab_ink = if shut {
                look.faded(&key, "ink").unwrap_or(quiet)
            } else {
                look.paint(&key, "ink").unwrap_or(quiet)
            };
            let ground = if hovered { wash("tab").unwrap_or(pop) } else { pop };
            let iw = text::width(icon) as u16;
            let ix = x0 + slot.width.saturating_sub(iw + 1) / 2;
            buf.set_style(slot, legible(look, Some(ground), tab_ink));
            let icon = if shut && iw > 1 { glyphs.missing } else { icon.as_str() };
            chat::put(buf, ix, tab_y, icon, slot.width, legible(look, Some(ground), tab_ink));
            if !shut {
                state.hits.push((PickerHit::Tab(k), slot));
            }
            let mark_w = text::width(icon).max(1) as u16;
            if current == Some(k) {
                let primary = look
                    .paint("emoji-picker.base.current.tabMark", "ground")
                    .unwrap_or_else(|| look.color("primary"));
                for x in ix..(ix + mark_w).min(inner.right()) {
                    buf[(x, rule_y)]
                        .set_symbol(glyphs.heavy_rule)
                        .set_style(Style::new().fg(t(primary)).bg(t(pop)));
                }
            }
            if state.focus == PickerFocus::Tab(k) && kb {
                if bare {
                    for x in ix..(ix + mark_w).min(inner.right()) {
                        buf[(x, tab_y)].modifier.insert(Modifier::REVERSED);
                    }
                } else {
                    let ring = t(focus_ring("tab"));
                    if ix > inner.x {
                        buf[(ix - 1, tab_y)].set_symbol(glyphs.ring_start).set_fg(ring);
                    }
                    if ix + mark_w < inner.right() {
                        buf[(ix + mark_w, tab_y)].set_symbol(glyphs.ring_end).set_fg(ring);
                    }
                }
            }
        }
    }
}

impl EmojiPicker<'_> {
    /// The search: the field's control, the search glyph, the query or its words, the clear `x`.
    fn draw_search(&self, buf: &mut Buffer, r: Rect, state: &mut PickerState) {
        if r.width < 6 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let focused = state.focus == PickerFocus::Search;
        let key = if focused {
            "text-field.base.focus.control"
        } else {
            "text-field.base.rest.control"
        };
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("background"));
        let edge = look.paint(key, "edge").unwrap_or(ground);
        let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("foreground"));
        let quiet = look
            .paint(key, "placeholder")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let bare = look.depth() == Depth::None;
        buf.set_style(r, Style::new().bg(t(ground)).fg(t(ink)));
        for x in r.x..r.right() {
            buf[(x, r.y)].set_symbol(" ");
        }
        let (start, stop) = if bare {
            (glyphs.bare_start, glyphs.bare_end)
        } else {
            (glyphs.edge_start, glyphs.edge_end)
        };
        let est = Style::new().bg(t(ground)).fg(t(edge));
        buf[(r.x, r.y)].set_symbol(start).set_style(est);
        buf[(r.right() - 1, r.y)].set_symbol(stop).set_style(est);
        buf[(r.x + 1, r.y)].set_symbol(glyphs.search).set_fg(t(quiet));
        let clear = !state.query.is_empty();
        let room = r.width.saturating_sub(4 + if clear { 2 } else { 0 });
        let body = TextRole::Body.style(look).bg(t(ground));
        if state.query.is_empty() {
            let p = text::truncate(&self.words.search, room as usize, glyphs.ellipsis);
            chat::put(buf, r.x + 3, r.y, &p, room, body.fg(t(quiet)));
        } else {
            // The query's end kept in view.
            let q = &state.query;
            let mut shown = q.as_str();
            while text::width(shown) > room.saturating_sub(1) as usize && !shown.is_empty() {
                let mut it = shown.chars();
                it.next();
                shown = it.as_str();
            }
            chat::put(buf, r.x + 3, r.y, shown, room, body.fg(t(ink)));
        }
        state.hits.push((PickerHit::Search, r));
        if clear {
            let cx = r.right() - 3;
            buf[(cx, r.y)].set_symbol(glyphs.close).set_fg(t(quiet));
            state.hits.push((PickerHit::Clear, Rect::new(cx, r.y, 1, 1)));
        }
    }

    fn draw_grid(&self, buf: &mut Buffer, view: Rect, state: &mut PickerState, grid: &Grid, tops: &[u16]) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let pop = look
            .paint("emoji-picker.base.rest.box", "ground")
            .unwrap_or_else(|| look.color("popover"));
        let ink = look
            .paint("emoji-picker.base.rest.box", "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let head_ink = look
            .paint("emoji-picker.base.rest.heading", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let head_ground = look.paint("emoji-picker.base.rest.heading", "ground").unwrap_or(pop);
        let cell_w = (view.width / COLUMNS as u16).clamp(2, CELL_COLS);
        let x0 = view.x + view.width.saturating_sub(cell_w * COLUMNS as u16) / 2;
        let ring = look
            .ring("emoji-picker.base.focus.cell", "ring")
            .unwrap_or_else(|| look.color("ring"));
        let hover_ground = look.paint("emoji-picker.base.hover.cell", "ground");
        let focus_ground = look.paint("emoji-picker.base.focus.cell", "ground");
        let heading = |buf: &mut Buffer, y: u16, title: &str| {
            let st = TextRole::Badge.style(look).fg(t(head_ink)).bg(t(head_ground));
            buf.set_style(Rect::new(view.x, y, view.width, 1), st);
            for x in view.x..view.right() {
                buf[(x, y)].set_symbol(" ");
            }
            let title = text::truncate(title, view.width.saturating_sub(2) as usize, look.glyphs().ellipsis);
            chat::put(buf, view.x + 1, y, &title, view.width.saturating_sub(2), st);
        };
        for (s, sec) in grid.sections.iter().enumerate() {
            let top = tops[s];
            if top >= state.scroll && top < state.scroll + view.height {
                heading(buf, view.y + top - state.scroll, &sec.title);
            }
            for k in 0..sec.len {
                let row = top + 1 + (k / COLUMNS) as u16;
                if row < state.scroll || row >= state.scroll + view.height {
                    continue;
                }
                let y = view.y + row - state.scroll;
                let x = x0 + (k % COLUMNS) as u16 * cell_w;
                let cell = sec.start + k;
                let focused = state.focus == PickerFocus::Cell && state.cell == cell && state.keyboard;
                let hovered = state.hover == Some(PickerHit::Cell(cell));
                let ground = if focused {
                    focus_ground
                } else if hovered {
                    hover_ground
                } else {
                    None
                };
                let face = Face {
                    ground,
                    ink,
                    edge: None,
                };
                let ring = (focused && cell_w >= 4).then_some(Ring::Inside(ring));
                chat::control(look, buf, x, y, cell_w, &grid.items[cell].0, Style::new(), face, ring);
                if focused && cell_w < 4 && look.depth() != Depth::None {
                    for cx in x..x + cell_w {
                        buf[(cx, y)].modifier.insert(Modifier::REVERSED);
                    }
                }
                state.hits.push((PickerHit::Cell(cell), Rect::new(x, y, cell_w, 1)));
            }
        }
        // The heading of the section under the top row stays drawn there.
        if let Some(s) = grid.section_at(state.scroll)
            && tops[s] != state.scroll
        {
            heading(buf, view.y, &grid.sections[s].title);
            state
                .hits
                .retain(|(h, r)| !(matches!(h, PickerHit::Cell(_)) && r.y == view.y));
        }
    }
}
