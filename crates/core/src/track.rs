//! A track drawn outside the map, from sokkel-design `parts/track-glyph`, `parts/track-card` and
//! `parts/track-roster`.
//!
//! None of these specs has a `cells` note yet; this is sokkel-tui's reading (proposal c17):
//!
//! - **Track glyph.** One cell at every size (sm, md, lg are 14 to 20 px, one glyph): the kind's
//!   glyph ([`TrackKind::glyph`]) in `track-<affiliation>`, or the ink around it with none, on the
//!   cell's ground.
//! - **Track card.** Two rows: the head (the glyph, a column, the name, a column, the id in
//!   `muted-foreground` giving way first, the freshness at the end), then the chips (the
//!   affiliation as a chip with a dot in its color, each state a chip, then the detail in
//!   `muted-foreground`, cut where it does not fit: a card's rows do not wrap). Framed, a box round
//!   them in `border` on `card` (10 px of padding is a column across and no row down: the box's own
//!   lines); selected, the box in `primary`; keyboard focus the box in `ring`; under the pointer the
//!   inside on the hover's flat ground. A thumbnail is the app's picture (proposal c10, 0) in 5
//!   columns (40 px) over both rows, on `muted` until the app draws it. With an affiliation menu the
//!   chip ends in `chevron-down` and is a stop of its own; its menu is a [`DropdownMenu`] of the
//!   five, radio rows, the app opening it on [`TrackCardEvent::OpenAffiliations`].
//! - **Track roster.** A list in the table's look ([`crate::Table`]'s rows are one row; a card is
//!   two, so the roster draws its own): a box in the table's frame, the bar (the search with its
//!   glyph, the count, the sort button that opens a menu of the four orders), a rule teed into the
//!   box, then the groups. A group head is one row on `groupHead`'s ground: `chevron-down` open or
//!   `chevron-right` folded, the affiliation's dot, its name and its count. Each track is an
//!   unframed card, two rows on the row's ground, a column in; the picked track on the chosen
//!   row's ground; the active row `focus-mark` in `ring` at its start while the list has focus.
//!   Under the bar's first row, the filter bar ([`crate::FilterBar`], proposal c31) on the
//!   affiliation (each value with its dot), the kinds there are (each with its shape) and, when a
//!   track has one, the states, a column in and wrapping onto more rows as it needs; its menus
//!   are drawn over the list. Tab goes the search, the sort, the filter bar's stops, the list.
//!
//! The freshness is the app's words (`12 s ago`, [`TrackEntry::updated`]) in the freshness's rest
//! ink: [`crate::Freshness`] counts from a clock the card is not handed. The chips are drawn with
//! [`crate::Chip`]'s ground and ends (a column of padding each side on the chip's flat ground,
//! `flatOn.card` on a card, an outline chip's edge in its pad cells, typed brackets without color),
//! the dot before the word in the affiliation's color, which a chip's icon cannot take.

use crate::button::{Button, ButtonVariant, IconPlace};
use crate::filter_bar::{FilterBar, FilterBarEvent, FilterBarState, FilterBarWords, FilterField, FilterOption};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::map::{Affiliation, TrackKind, TrackWords};
use crate::map_controls::field_control;
use crate::menu::DropdownMenu;
use crate::popup::{Item, PopupRow};
use crate::table::{StatusTone, count};
use crate::text::{self, TextRole};
use crate::text_field::{FieldEvent, FieldFocus, FieldState, TextField};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, StatefulWidget, Widget};
use std::collections::BTreeSet;

/// What a tracked thing is, as a list, a card and a task's line show it: its kind's glyph in its
/// affiliation's color, turned to its heading where the glyph turns.
#[derive(Debug, Clone)]
pub struct TrackGlyph<'a> {
    look: &'a Look,
    kind: TrackKind,
    affiliation: Option<Affiliation>,
    heading: Option<f64>,
    label: Option<String>,
    words: TrackWords,
}

impl<'a> TrackGlyph<'a> {
    pub fn new(look: &'a Look, kind: TrackKind) -> TrackGlyph<'a> {
        TrackGlyph {
            look,
            kind,
            affiliation: None,
            heading: None,
            label: None,
            words: TrackWords::default(),
        }
    }

    pub fn affiliation(mut self, a: Affiliation) -> Self {
        self.affiliation = Some(a);
        self
    }

    pub fn heading(mut self, heading: f64) -> Self {
        self.heading = Some(heading);
        self
    }

    /// Names it as an image; without a label it is decoration.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Names it by its affiliation and kind: `Hostile vessel`.
    pub fn named(mut self) -> Self {
        let a = self.affiliation.unwrap_or(Affiliation::Unknown);
        self.label = Some(self.words.name(a, self.kind));
        self
    }

    pub fn words(mut self, words: TrackWords) -> Self {
        self.words = words;
        self
    }

    /// Its name, said in the status line where it has one.
    pub fn name(&self) -> Option<&str> {
        self.label.as_deref()
    }

    pub fn glyph(&self) -> &'static str {
        self.kind.glyph(self.look, self.heading)
    }

    pub fn ink(&self) -> Rgba {
        self.affiliation
            .map_or_else(|| self.look.color("foreground"), |a| a.color(self.look))
    }

    pub fn width(&self) -> u16 {
        1
    }
}

impl Widget for &TrackGlyph<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        buf[(area.x, area.y)]
            .set_symbol(self.glyph())
            .set_fg(self.look.terminal(self.ink()));
    }
}

/// A state a track is in, as a chip: a word, or a word in a tone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFlag {
    pub word: String,
    pub tone: Option<StatusTone>,
}

impl TrackFlag {
    /// An outline chip.
    pub fn new(word: impl Into<String>) -> TrackFlag {
        TrackFlag {
            word: word.into(),
            tone: None,
        }
    }

    pub fn toned(word: impl Into<String>, tone: StatusTone) -> TrackFlag {
        TrackFlag {
            word: word.into(),
            tone: Some(tone),
        }
    }
}

/// One tracked thing as a card and a roster show it.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackEntry {
    pub id: String,
    pub name: String,
    /// Its id as shown after the name; none to leave it out.
    pub code: Option<String>,
    pub kind: TrackKind,
    pub affiliation: Affiliation,
    pub heading: Option<f64>,
    pub flags: Vec<TrackFlag>,
    pub detail: Option<String>,
    /// When it was last heard from, as the app writes it (`12 s ago`); the freshness is drawn only
    /// with it.
    pub updated: Option<String>,
    /// When it was last heard from, in ms, for the roster's freshest order.
    pub heard: Option<i64>,
    /// A picture at the start: the app draws it in [`TrackCard::thumbnail_area`].
    pub thumbnail: bool,
}

impl TrackEntry {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: TrackKind,
        affiliation: Affiliation,
    ) -> TrackEntry {
        TrackEntry {
            id: id.into(),
            name: name.into(),
            code: None,
            kind,
            affiliation,
            heading: None,
            flags: Vec::new(),
            detail: None,
            updated: None,
            heard: None,
            thumbnail: false,
        }
    }

    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    pub fn heading(mut self, heading: f64) -> Self {
        self.heading = Some(heading);
        self
    }

    pub fn flag(mut self, flag: TrackFlag) -> Self {
        self.flags.push(flag);
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Last heard: the words, and the time in ms for sorting.
    pub fn updated(mut self, words: impl Into<String>, at_ms: i64) -> Self {
        self.updated = Some(words.into());
        self.heard = Some(at_ms);
        self
    }

    pub fn thumbnail(mut self, on: bool) -> Self {
        self.thumbnail = on;
        self
    }
}

/// The card's words, with the spec's English default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackCardWords {
    /// `{affiliation}` written in.
    pub change_affiliation: String,
}

impl Default for TrackCardWords {
    fn default() -> TrackCardWords {
        TrackCardWords {
            change_affiliation: "Affiliation: {affiliation}. Change".into(),
        }
    }
}

/// Which of the card's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackCardFocus {
    #[default]
    None,
    /// The card, a control with `onSelect`.
    Card,
    /// The affiliation chip, a menu with `onAffiliationChange`.
    Affiliation,
}

/// What a key or a press did to a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackCardEvent {
    Ignored,
    Moved,
    /// The card pressed (`onSelect`).
    Select,
    /// Open the affiliation menu ([`TrackCard::affiliation_menu`]) under the chip.
    OpenAffiliations,
}

/// A surface's chips stand on: `card` inside a framed card or a roster, the page's otherwise.
fn chip_ground(look: &Look, key: &str, on_card: bool) -> Option<Rgba> {
    if on_card {
        look.paint_on(key, "ground", "card")
    } else {
        look.paint(key, "ground")
    }
}

/// Draw a chip at `x`: a column of padding, an optional dot, the word, an optional trailing
/// glyph, a column of padding. Its width.
#[allow(clippy::too_many_arguments)]
fn draw_chip(
    look: &Look,
    buf: &mut Buffer,
    x: u16,
    y: u16,
    end: u16,
    word: &str,
    tone: Option<StatusTone>,
    dot: Option<Rgba>,
    trail: Option<&str>,
    on_card: bool,
) -> u16 {
    let g = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let key = match tone {
        None if dot.is_some() => "chip.neutral.rest.container",
        None => "chip.outline.rest.container",
        Some(StatusTone::Good) => "chip.good.rest.container",
        Some(StatusTone::Warning) => "chip.warning.rest.container",
        Some(StatusTone::Critical) => "chip.critical.rest.container",
        Some(StatusTone::Info) => "chip.info.rest.container",
        Some(StatusTone::Quiet) => "chip.neutral.rest.container",
    };
    let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("foreground"));
    let ground = chip_ground(look, key, on_card);
    let edge = look.shows(key, "edge").then(|| look.paint(key, "edge")).flatten();
    let w = text::width(word) as u16 + 2 + if dot.is_some() { 2 } else { 0 } + if trail.is_some() { 2 } else { 0 };
    if x + w > end {
        return 0;
    }
    let mut st = Style::new();
    if let Some(gr) = ground {
        st = st.bg(t(gr));
    }
    crate::chip::ends(look, buf, Rect::new(x, y, w, 1), ground, edge);
    let mut cx = x + 1;
    if let Some(d) = dot {
        buf[(cx, y)].set_symbol(g.status_dot).set_style(st.fg(t(d)));
        buf[(cx + 1, y)].set_symbol(" ").set_style(st);
        cx += 2;
    }
    buf.set_string(cx, y, word, TextRole::Badge.style(look).patch(st).fg(t(ink)));
    cx += text::width(word) as u16;
    if let Some(tr) = trail {
        buf[(cx, y)].set_symbol(" ").set_style(st);
        buf[(cx + 1, y)].set_symbol(tr).set_style(st.fg(t(ink)));
        cx += 2;
    }
    debug_assert_eq!(cx + 1, x + w);
    w
}

/// One tracked thing, densely: a card, or unframed, a list's row.
#[derive(Debug, Clone)]
pub struct TrackCard<'a> {
    look: &'a Look,
    entry: &'a TrackEntry,
    framed: bool,
    selected: bool,
    hovered: bool,
    focus: TrackCardFocus,
    selectable: bool,
    menu: bool,
    on_card: bool,
    words: TrackCardWords,
    track_words: TrackWords,
}

impl<'a> TrackCard<'a> {
    pub fn new(look: &'a Look, entry: &'a TrackEntry) -> TrackCard<'a> {
        TrackCard {
            look,
            entry,
            framed: true,
            selected: false,
            hovered: false,
            focus: TrackCardFocus::None,
            selectable: false,
            menu: false,
            on_card: false,
            words: TrackCardWords::default(),
            track_words: TrackWords::default(),
        }
    }

    /// `false` drops the edge, the ground and the padding for a list's row.
    pub fn framed(mut self, on: bool) -> Self {
        self.framed = on;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn focus(mut self, focus: TrackCardFocus) -> Self {
        self.focus = focus;
        self
    }

    /// The whole card one control (`onSelect`).
    pub fn selectable(mut self, on: bool) -> Self {
        self.selectable = on;
        self
    }

    /// The affiliation chip a menu of the affiliations (`onAffiliationChange`).
    pub fn affiliation_menu_on(mut self, on: bool) -> Self {
        self.menu = on;
        self
    }

    /// Unframed, it stands on `card` (a roster's row) rather than the page.
    pub fn on_card(mut self, on: bool) -> Self {
        self.on_card = on;
        self
    }

    pub fn words(mut self, words: TrackCardWords, track_words: TrackWords) -> Self {
        self.words = words;
        self.track_words = track_words;
        self
    }

    /// Its rows: two, and the box's two framed.
    pub fn height(&self) -> u16 {
        if self.framed { 4 } else { 2 }
    }

    fn inner(&self, area: Rect) -> Rect {
        if self.framed {
            Rect::new(
                area.x + 2,
                area.y + 1,
                area.width.saturating_sub(4),
                area.height.saturating_sub(2).min(2),
            )
        } else {
            Rect::new(area.x, area.y, area.width, area.height.min(2))
        }
    }

    /// The thumbnail's cells, for the app's picture: 5 columns over both rows.
    pub fn thumbnail_area(&self, area: Rect) -> Option<Rect> {
        self.entry.thumbnail.then(|| {
            let inner = self.inner(area);
            Rect::new(inner.x, inner.y, 5.min(inner.width), inner.height)
        })
    }

    fn content(&self, area: Rect) -> Rect {
        let inner = self.inner(area);
        if self.entry.thumbnail && inner.width > 6 {
            Rect::new(inner.x + 6, inner.y, inner.width - 6, inner.height)
        } else {
            inner
        }
    }

    fn affiliation_word(&self) -> &str {
        self.track_words.affiliation(self.entry.affiliation)
    }

    /// The affiliation chip's cells in the card at `area`.
    pub fn affiliation_area(&self, area: Rect) -> Rect {
        let c = self.content(area);
        let w = text::width(self.affiliation_word()) as u16 + 4 + if self.menu { 2 } else { 0 };
        Rect::new(c.x, c.y + 1, w.min(c.width), 1)
    }

    /// The menu of the five affiliations, the track's checked.
    pub fn affiliation_menu(&self) -> DropdownMenu<'a> {
        let rows: Vec<PopupRow> = Affiliation::ALL
            .iter()
            .map(|a| {
                Item::new(self.track_words.affiliation(*a))
                    .radio(*a == self.entry.affiliation)
                    .into()
            })
            .collect();
        DropdownMenu::new(self.look, rows)
    }

    /// What the status line says while a stop has focus.
    pub fn tip(&self) -> Option<String> {
        match self.focus {
            TrackCardFocus::Affiliation => Some(
                self.words
                    .change_affiliation
                    .replace("{affiliation}", self.affiliation_word()),
            ),
            TrackCardFocus::Card => Some(self.entry.name.clone()),
            TrackCardFocus::None => None,
        }
    }

    /// A key while a stop has focus: Enter on the card selects it, Enter or Space on the chip
    /// opens its menu; Tab moves from the card to the chip, Shift+Tab back.
    pub fn handle(&self, focus: &mut TrackCardFocus, key: KeyPress) -> TrackCardEvent {
        match *focus {
            TrackCardFocus::Card if key.is(Key::Enter) && self.selectable => TrackCardEvent::Select,
            TrackCardFocus::Card if key.is(Key::Tab) && self.menu => {
                *focus = TrackCardFocus::Affiliation;
                TrackCardEvent::Moved
            }
            TrackCardFocus::Affiliation if key.is_press() => TrackCardEvent::OpenAffiliations,
            TrackCardFocus::Affiliation if key.is(Key::BackTab) && self.selectable => {
                *focus = TrackCardFocus::Card;
                TrackCardEvent::Moved
            }
            _ => TrackCardEvent::Ignored,
        }
    }

    /// A press in the card at `area`: on the chip its menu, elsewhere the card.
    pub fn pointer(&self, area: Rect, p: Pointer) -> TrackCardEvent {
        if p.kind != PointerKind::Press || !area.contains(p.at) {
            return TrackCardEvent::Ignored;
        }
        if self.menu && self.affiliation_area(area).contains(p.at) {
            return TrackCardEvent::OpenAffiliations;
        }
        if self.selectable {
            TrackCardEvent::Select
        } else {
            TrackCardEvent::Ignored
        }
    }
}

impl Widget for &TrackCard<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 6 || area.height < 2 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let e = self.entry;
        let on_card = self.framed || self.on_card;
        let surface = if on_card {
            look.color("card")
        } else {
            look.color("background")
        };
        if self.framed && area.height >= 4 {
            let st = if self.selected {
                "selected"
            } else if self.hovered && self.selectable {
                "hover"
            } else {
                "rest"
            };
            let key = format!("track-card.base.{st}.container");
            let ground = look.paint(&key, "ground").unwrap_or(surface);
            let edge = if self.focus == TrackCardFocus::Card && look.depth() != Depth::None {
                look.ring("track-card.base.focus.container", "outline")
                    .unwrap_or_else(|| look.color("ring"))
            } else {
                look.paint(&key, "edge").unwrap_or(ground)
            };
            let page = look.color("background");
            let block = Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(edge)).bg(t(page)));
            let r = Rect::new(area.x, area.y, area.width, 4);
            let inner = block.inner(r);
            block.render(r, buf);
            buf.set_style(inner, Style::new().bg(t(ground)));
            for y in inner.y..inner.bottom() {
                for x in inner.x..inner.right() {
                    buf[(x, y)].set_symbol(" ");
                }
            }
            if self.focus == TrackCardFocus::Card && look.depth() == Depth::None {
                buf[(r.x, r.y + 1)].set_symbol(g.focus_mark);
            }
        }
        if let Some(th) = self.thumbnail_area(area) {
            let muted = look.color("muted");
            buf.set_style(th, Style::new().bg(t(muted)));
        }
        let c = self.content(area);
        if c.width < 3 {
            return;
        }
        let ink = look
            .paint("track-card.base.rest.container", "ink")
            .unwrap_or_else(|| look.color("card-foreground"));
        let quiet = look
            .paint("track-card.base.rest.code", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let end = c.right();

        // The head: glyph, name, id, and the freshness at the end.
        let y = c.y;
        let mut glyph = TrackGlyph::new(look, e.kind).affiliation(e.affiliation);
        if let Some(h) = e.heading {
            glyph = glyph.heading(h);
        }
        (&glyph).render(Rect::new(c.x, y, 1, 1), buf);
        let fresh = e.updated.as_deref().unwrap_or("");
        let fresh_w = if fresh.is_empty() {
            0
        } else {
            text::width(fresh) as u16 + 1
        };
        let x = c.x + 2;
        let room = end.saturating_sub(x + fresh_w) as usize;
        let name_w = text::width(&e.name).min(room);
        let name = text::truncate(&e.name, room, g.ellipsis);
        // The name at 450: not bold in a cell.
        buf.set_string(x, y, &name, TextRole::Body.style(look).fg(t(ink)));
        if let Some(code) = &e.code {
            let left = room.saturating_sub(name_w + 1);
            if left >= 4 {
                let code = text::truncate(code, left, g.ellipsis);
                buf.set_string(x + name_w as u16 + 1, y, code, TextRole::Help.style(look).fg(t(quiet)));
            }
        }
        if !fresh.is_empty() && end > fresh_w {
            let fink = look.paint("freshness.base.rest.words", "ink").unwrap_or(quiet);
            buf.set_string(end - fresh_w + 1, y, fresh, TextRole::Help.style(look).fg(t(fink)));
        }
        if c.height < 2 {
            return;
        }

        // The chips: the affiliation, each state, then the detail.
        let y = c.y + 1;
        let mut x = c.x;
        let aw = draw_chip(
            look,
            buf,
            x,
            y,
            end,
            self.affiliation_word(),
            None,
            Some(e.affiliation.color(look)),
            self.menu.then_some(g.chevron_down),
            on_card,
        );
        if self.focus == TrackCardFocus::Affiliation && aw > 0 {
            if look.depth() == Depth::None {
                for k in 0..aw {
                    buf[(x + k, y)].modifier.insert(Modifier::REVERSED);
                }
            } else {
                let ring = look.color("ring");
                if x > buf.area.x {
                    buf[(x - 1, y)].set_symbol(g.ring_start).set_fg(t(ring));
                }
                if x + aw < buf.area.right() {
                    buf[(x + aw, y)].set_symbol(g.ring_end).set_fg(t(ring));
                }
            }
        }
        x += aw + 1;
        for f in &e.flags {
            let w = draw_chip(look, buf, x, y, end, &f.word, f.tone, None, None, on_card);
            if w == 0 {
                break;
            }
            x += w + 1;
        }
        if let Some(d) = &e.detail
            && x + 2 < end
        {
            let dink = look.paint("track-card.base.rest.detail", "ink").unwrap_or(quiet);
            // A speed and a course (`12 kn, 040°`) in the look's glyphs, as the map writes them.
            let d = text::truncate(&crate::map::map_words(look, d), (end - x) as usize, g.ellipsis);
            buf.set_string(x, y, d, TextRole::Help.style(look).fg(t(dink)));
        }
    }
}

/// The order a roster lists its tracks in, under their groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RosterSort {
    #[default]
    Name,
    Affiliation,
    Kind,
    /// Last heard: the freshest first.
    Freshest,
}

impl RosterSort {
    pub const ALL: [RosterSort; 4] = [
        RosterSort::Name,
        RosterSort::Affiliation,
        RosterSort::Kind,
        RosterSort::Freshest,
    ];
}

/// The roster's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterWords {
    pub search: String,
    pub affiliation: String,
    pub kind: String,
    pub state: String,
    pub name: String,
    pub freshest: String,
    pub empty: String,
}

impl Default for RosterWords {
    fn default() -> RosterWords {
        RosterWords {
            search: "Search".into(),
            affiliation: "Affiliation".into(),
            kind: "Kind".into(),
            state: "State".into(),
            name: "Name".into(),
            freshest: "Last heard".into(),
            empty: "No tracks.".into(),
        }
    }
}

impl RosterWords {
    pub fn sort(&self, s: RosterSort) -> &str {
        match s {
            RosterSort::Name => &self.name,
            RosterSort::Affiliation => &self.affiliation,
            RosterSort::Kind => &self.kind,
            RosterSort::Freshest => &self.freshest,
        }
    }
}

/// Which of the roster's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RosterFocus {
    #[default]
    None,
    Search,
    Sort,
    /// The filter bar: which of its stops, its state's `focus`.
    Filters,
    List,
}

/// One line of the roster: a group's head or a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RosterLine {
    Head(Affiliation, usize),
    Track(usize),
}

/// What the roster holds between frames.
#[derive(Debug, Clone, Default)]
pub struct RosterState {
    pub query: FieldState,
    pub focus: RosterFocus,
    pub sort: RosterSort,
    pub folded: BTreeSet<Affiliation>,
    /// The filters (`affiliation`, `kind`, `state`), the filter bar's focus and its open menu.
    pub filter: FilterBarState,
    /// The active track, by its id.
    pub active: Option<String>,
    /// The first row of the list in view.
    pub top: u16,
    cursor_at: Option<Position>,
    lines_at: Vec<(Rect, RosterLine)>,
    sort_at: Option<Rect>,
    search_at: Option<Rect>,
}

impl RosterState {
    /// Where the terminal's cursor goes while the search has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// The sort button's cells, from the last frame: where its menu opens.
    pub fn sort_area(&self) -> Option<Rect> {
        self.sort_at
    }
}

/// What a key or a press did to the roster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RosterEvent {
    Ignored,
    Moved,
    Edited,
    /// A track picked (`onSelect`).
    Select(String),
    /// A group folded or unfolded.
    Folded(Affiliation),
    /// Open the sort menu ([`TrackRoster::sort_menu`]) under its button.
    OpenSort,
    /// A filter bar's menu opened or closed.
    FilterMenu,
    /// The filters changed.
    Filtered,
}

/// The tracks a console watches as one list, gathered under their affiliations' heads.
#[derive(Debug, Clone)]
pub struct TrackRoster<'a> {
    look: &'a Look,
    tracks: &'a [TrackEntry],
    selected: Option<String>,
    framed: bool,
    words: RosterWords,
    track_words: TrackWords,
    filter_words: FilterBarWords,
}

impl<'a> TrackRoster<'a> {
    pub fn new(look: &'a Look, tracks: &'a [TrackEntry]) -> TrackRoster<'a> {
        TrackRoster {
            look,
            tracks,
            selected: None,
            framed: true,
            words: RosterWords::default(),
            track_words: TrackWords::default(),
            filter_words: FilterBarWords::default(),
        }
    }

    /// The track picked, shared with a map.
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(str::to_string);
        self
    }

    pub fn framed(mut self, on: bool) -> Self {
        self.framed = on;
        self
    }

    pub fn words(mut self, words: RosterWords, track_words: TrackWords) -> Self {
        self.words = words;
        self.track_words = track_words;
        self
    }

    /// The filter bar's words.
    pub fn filter_words(mut self, words: FilterBarWords) -> Self {
        self.filter_words = words;
        self
    }

    /// The fields it filters on: the affiliation (`affiliation`, the five, each with its dot), the
    /// kind (`kind`, those a track has, each with its shape) and, when any track has one, the
    /// states (`state`, the flags' words). A filter's values are the affiliations' and kinds'
    /// keys (`friend`, `vessel`) and the states' words.
    pub fn filter_fields(&self) -> Vec<FilterField> {
        let look = self.look;
        let w = &self.track_words;
        let affiliations = Affiliation::ALL
            .iter()
            .map(|a| {
                FilterOption::new(a.key(), w.affiliation(*a))
                    .icon(look.glyphs().status_dot)
                    .icon_color(a.token(look))
            })
            .collect();
        let kinds = TrackKind::ALL
            .iter()
            .filter(|k| self.tracks.iter().any(|e| e.kind == **k))
            .map(|k| FilterOption::new(k.key(), w.kind(*k)).icon(k.glyph(look, None)))
            .collect();
        let states: BTreeSet<&str> = self
            .tracks
            .iter()
            .flat_map(|e| e.flags.iter().map(|f| f.word.as_str()))
            .collect();
        let mut out = vec![
            FilterField::new("affiliation", self.words.affiliation.clone(), affiliations),
            FilterField::new("kind", self.words.kind.clone(), kinds),
        ];
        if !states.is_empty() {
            let options = states.into_iter().map(|s| FilterOption::new(s, s)).collect();
            out.push(FilterField::new("state", self.words.state.clone(), options));
        }
        out
    }

    /// The filter bar, on the roster's fields.
    pub fn filter_bar(&self) -> FilterBar<'a> {
        FilterBar::new(self.look, self.filter_fields())
            .words(self.filter_words.clone())
            .on("card")
    }

    fn kept(&self, state: &RosterState, e: &TrackEntry) -> bool {
        let q = state.query.value().to_lowercase();
        let found = q.is_empty()
            || e.name.to_lowercase().contains(&q)
            || e.code.as_deref().is_some_and(|c| c.to_lowercase().contains(&q))
            || e.id.to_lowercase().contains(&q);
        found
            && state.filter.active().all(|f| match f.field.as_str() {
                "affiliation" => f.keeps([e.affiliation.key()]),
                "kind" => f.keeps([e.kind.key()]),
                "state" => f.keeps(e.flags.iter().map(|x| x.word.as_str())),
                _ => true,
            })
    }

    /// The active track kept in view of the list: the first left where it was filtered away.
    fn keep_active(&self, state: &mut RosterState) {
        let stops = self.stops(state);
        if state
            .active
            .as_ref()
            .is_none_or(|a| !stops.iter().any(|&i| &self.tracks[i].id == a))
        {
            state.active = stops.first().map(|&i| self.tracks[i].id.clone());
        }
    }

    fn filter_event(&self, state: &mut RosterState, ev: FilterBarEvent) -> RosterEvent {
        match ev {
            FilterBarEvent::Ignored => RosterEvent::Ignored,
            FilterBarEvent::Moved => RosterEvent::Moved,
            FilterBarEvent::Opened | FilterBarEvent::Closed => RosterEvent::FilterMenu,
            FilterBarEvent::Changed => {
                self.keep_active(state);
                RosterEvent::Filtered
            }
        }
    }

    /// The tracks kept, in their order: by group (friend first), then by the sort.
    pub fn order(&self, state: &RosterState) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.tracks.len())
            .filter(|&i| self.kept(state, &self.tracks[i]))
            .collect();
        let name = |i: usize| self.tracks[i].name.to_lowercase();
        out.sort_by(|&a, &b| {
            let (ta, tb) = (&self.tracks[a], &self.tracks[b]);
            ta.affiliation.cmp(&tb.affiliation).then_with(|| match state.sort {
                RosterSort::Name | RosterSort::Affiliation => name(a).cmp(&name(b)),
                RosterSort::Kind => ta.kind.cmp(&tb.kind).then_with(|| name(a).cmp(&name(b))),
                RosterSort::Freshest => tb.heard.cmp(&ta.heard).then_with(|| name(a).cmp(&name(b))),
            })
        });
        out
    }

    /// The lines drawn: each group's head, then its tracks unless it is folded.
    pub fn lines(&self, state: &RosterState) -> Vec<RosterLine> {
        let order = self.order(state);
        let mut out = Vec::new();
        for a in Affiliation::ALL {
            let group: Vec<usize> = order
                .iter()
                .copied()
                .filter(|&i| self.tracks[i].affiliation == a)
                .collect();
            if group.is_empty() {
                continue;
            }
            out.push(RosterLine::Head(a, group.len()));
            if !state.folded.contains(&a) {
                out.extend(group.into_iter().map(RosterLine::Track));
            }
        }
        out
    }

    /// The tracks that are stops of the list, in order: those not folded away.
    fn stops(&self, state: &RosterState) -> Vec<usize> {
        self.lines(state)
            .into_iter()
            .filter_map(|l| match l {
                RosterLine::Track(i) => Some(i),
                RosterLine::Head(..) => None,
            })
            .collect()
    }

    /// The sort menu: the four orders, the one in use checked.
    pub fn sort_menu(&self, state: &RosterState) -> DropdownMenu<'a> {
        let rows: Vec<PopupRow> = RosterSort::ALL
            .iter()
            .map(|s| Item::new(self.words.sort(*s)).radio(*s == state.sort).into())
            .collect();
        DropdownMenu::new(self.look, rows)
    }

    /// A track picked from outside: its group unfolds and its row is the active one, the focus
    /// staying where it was.
    pub fn reveal(&self, state: &mut RosterState, id: &str) {
        if let Some(e) = self.tracks.iter().find(|e| e.id == id) {
            state.folded.remove(&e.affiliation);
            state.active = Some(id.to_string());
        }
    }

    fn search_field(&self) -> TextField<'a> {
        TextField::new(self.look, self.words.search.clone()).placeholder(self.words.search.clone())
    }

    /// What the status line says while a stop has focus.
    pub fn tip(&self, state: &RosterState) -> Option<String> {
        match state.focus {
            RosterFocus::Search => Some(self.words.search.clone()),
            RosterFocus::Sort => Some(self.words.sort(state.sort).to_string()),
            RosterFocus::Filters => self.filter_bar().tip(&state.filter),
            RosterFocus::List => {
                let id = state.active.as_deref()?;
                let e = self.tracks.iter().find(|e| e.id == id)?;
                Some(format!("{}, {}", e.name, self.track_words.name(e.affiliation, e.kind)))
            }
            RosterFocus::None => None,
        }
    }

    /// A key while a stop has focus. `/` focuses the search; Up and Down move the active track,
    /// the heads no stops of theirs; Enter picks it. Tab moves search, sort, list; past them it
    /// is the app's. In the filter bar, Tab goes round its stops first, and its open menu takes
    /// every key.
    pub fn handle(&self, state: &mut RosterState, key: KeyPress) -> RosterEvent {
        let order = [
            RosterFocus::Search,
            RosterFocus::Sort,
            RosterFocus::Filters,
            RosterFocus::List,
        ];
        let at = order.iter().position(|f| *f == state.focus);
        if state.focus == RosterFocus::Filters {
            let bar = self.filter_bar();
            let open = state.filter.open.is_some();
            let ev = bar.handle(&mut state.filter, key);
            if ev != FilterBarEvent::Ignored || open {
                return self.filter_event(state, ev);
            }
        }
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let Some(k) = at else { return RosterEvent::Ignored };
            let forward = key.is(Key::Tab);
            let next = if forward { k.checked_add(1) } else { k.checked_sub(1) };
            return match next.and_then(|n| order.get(n)) {
                Some(f) => {
                    state.focus = *f;
                    state.query.focus = if *f == RosterFocus::Search {
                        FieldFocus::Control
                    } else {
                        FieldFocus::None
                    };
                    state.filter.focus = None;
                    if *f == RosterFocus::Filters {
                        self.filter_bar().enter(&mut state.filter, forward);
                    }
                    RosterEvent::Moved
                }
                None => RosterEvent::Ignored,
            };
        }
        match state.focus {
            RosterFocus::None => RosterEvent::Ignored,
            RosterFocus::Search => {
                if key.is(Key::Down) || key.is(Key::Escape) {
                    state.focus = RosterFocus::List;
                    state.query.focus = FieldFocus::None;
                    return RosterEvent::Moved;
                }
                state.query.focus = FieldFocus::Control;
                match state.query.handle(&self.search_field(), key) {
                    FieldEvent::Enter => {
                        state.focus = RosterFocus::List;
                        state.query.focus = FieldFocus::None;
                        RosterEvent::Moved
                    }
                    FieldEvent::Edited => {
                        self.keep_active(state);
                        RosterEvent::Edited
                    }
                    FieldEvent::Moved => RosterEvent::Moved,
                    _ => RosterEvent::Ignored,
                }
            }
            RosterFocus::Sort if key.is_press() || key.is(Key::Down) => RosterEvent::OpenSort,
            RosterFocus::Sort | RosterFocus::Filters => RosterEvent::Ignored,
            RosterFocus::List => {
                if key.is(Key::Char('/')) {
                    state.focus = RosterFocus::Search;
                    state.query.focus = FieldFocus::Control;
                    return RosterEvent::Moved;
                }
                let stops = self.stops(state);
                if stops.is_empty() {
                    return RosterEvent::Ignored;
                }
                let k = state
                    .active
                    .as_ref()
                    .and_then(|a| stops.iter().position(|&i| &self.tracks[i].id == a));
                let to = match key.key {
                    _ if key.ctrl || key.alt => return RosterEvent::Ignored,
                    Key::Down => k.map_or(0, |k| (k + 1).min(stops.len() - 1)),
                    Key::Up => k.map_or(0, |k| k.saturating_sub(1)),
                    Key::Home => 0,
                    Key::End => stops.len() - 1,
                    Key::Enter => {
                        let i = stops[k.unwrap_or(0)];
                        state.active = Some(self.tracks[i].id.clone());
                        return RosterEvent::Select(self.tracks[i].id.clone());
                    }
                    _ => return RosterEvent::Ignored,
                };
                state.active = Some(self.tracks[stops[to]].id.clone());
                RosterEvent::Moved
            }
        }
    }

    /// A press: a head folds its group, a track's rows pick it, the search and the sort take
    /// focus, the filter bar's stops answer as its own. Read from where the last frame drew them.
    pub fn pointer(&self, state: &mut RosterState, p: Pointer) -> RosterEvent {
        // The filter bar's open menu takes the pointer first; a press on a stop of the bar is its.
        let open = state.filter.open.is_some();
        // Motion over the bar washes the stop under the pointer.
        if !open && p.kind == PointerKind::Move {
            return match self.filter_bar().pointer(&mut state.filter, p) {
                FilterBarEvent::Moved => RosterEvent::Moved,
                _ => RosterEvent::Ignored,
            };
        }
        if open || p.kind == PointerKind::Press {
            let ev = self.filter_bar().pointer(&mut state.filter, p);
            if ev != FilterBarEvent::Ignored {
                state.focus = RosterFocus::Filters;
                state.query.focus = FieldFocus::None;
                return self.filter_event(state, ev);
            }
            if open {
                return RosterEvent::Ignored;
            }
        }
        match p.kind {
            PointerKind::ScrollDown => {
                state.top = state.top.saturating_add(2);
                return RosterEvent::Moved;
            }
            PointerKind::ScrollUp => {
                state.top = state.top.saturating_sub(2);
                return RosterEvent::Moved;
            }
            PointerKind::Press => {}
            _ => return RosterEvent::Ignored,
        }
        if state.search_at.is_some_and(|r| r.contains(p.at)) {
            state.filter.focus = None;
            state.focus = RosterFocus::Search;
            state.query.focus = FieldFocus::Control;
            return RosterEvent::Moved;
        }
        if state.sort_at.is_some_and(|r| r.contains(p.at)) {
            state.filter.focus = None;
            state.focus = RosterFocus::Sort;
            return RosterEvent::OpenSort;
        }
        let hit = state.lines_at.iter().find(|(r, _)| r.contains(p.at)).map(|(_, l)| *l);
        match hit {
            Some(RosterLine::Head(a, _)) => {
                if !state.folded.remove(&a) {
                    state.folded.insert(a);
                }
                RosterEvent::Folded(a)
            }
            Some(RosterLine::Track(i)) => {
                let id = self.tracks[i].id.clone();
                state.active = Some(id.clone());
                state.focus = RosterFocus::List;
                state.query.focus = FieldFocus::None;
                state.filter.focus = None;
                RosterEvent::Select(id)
            }
            None => RosterEvent::Ignored,
        }
    }
}

impl StatefulWidget for &TrackRoster<'_> {
    type State = RosterState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut RosterState) {
        state.cursor_at = None;
        state.lines_at.clear();
        state.sort_at = None;
        state.search_at = None;
        let area = area.intersection(buf.area);
        if area.width < 12 || area.height < 3 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let card = look.color("card");
        let quiet = look.color("muted-foreground");
        let inner = if self.framed {
            let ground = look.paint("table.base.rest.frame", "ground").unwrap_or(card);
            let edge = look.paint("table.base.rest.frame", "edge").unwrap_or(ground);
            let page = look.color("background");
            let block = Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(edge)).bg(t(page)));
            let inner = block.inner(area);
            block.render(area, buf);
            buf.set_style(inner, Style::new().bg(t(ground)));
            inner
        } else {
            buf.set_style(area, Style::new().bg(t(card)));
            area
        };
        if inner.height < 2 {
            return;
        }

        // The bar: the search, the count, the sort button.
        let y = inner.y;
        let order = self.order(state);
        let sort = Button::new(look, self.words.sort(state.sort).to_string())
            .variant(ButtonVariant::Outline)
            .with_icon(g.chevron_down, IconPlace::End)
            .size(crate::button::ButtonSize::Sm)
            .focused(state.focus == RosterFocus::Sort);
        let sw = sort.width();
        let sort_at = Rect::new(inner.right().saturating_sub(sw + 1), y, sw, 1);
        sort.render(sort_at, buf);
        state.sort_at = Some(sort_at);
        let n = count(order.len());
        let nw = text::width(&n) as u16;
        let n_x = sort_at.x.saturating_sub(nw + 2);
        buf.set_string(n_x, y, &n, TextRole::Help.style(look).fg(t(quiet)));
        let search_w = n_x.saturating_sub(inner.x + 2).min(32);
        let search_at = Rect::new(inner.x + 1, y, search_w, 1);
        state.query.focus = if state.focus == RosterFocus::Search {
            FieldFocus::Control
        } else {
            FieldFocus::None
        };
        state.cursor_at = field_control(
            look,
            buf,
            search_at,
            &state.query,
            &self.words.search,
            Some(g.search),
            false,
        );
        state.search_at = Some(search_at);

        // The filter bar under them, a column in, wrapping onto the rows it needs.
        let bar = self.filter_bar();
        let fw = inner.width.saturating_sub(2);
        let fh = bar.height(&state.filter, fw).min(inner.height.saturating_sub(2));
        if state.focus != RosterFocus::Filters {
            state.filter.focus = None;
        }
        (&bar).render(Rect::new(inner.x + 1, y + 1, fw, fh), buf, &mut state.filter);

        // The rule under the bar, teed into the frame.
        let rule_y = y + 1 + fh;
        if rule_y >= inner.bottom() {
            return;
        }
        let rule = look
            .paint("table.base.rest.row", "rule")
            .unwrap_or_else(|| look.color("border"));
        let b = look.box_glyphs("radius-surface");
        for x in inner.x..inner.right() {
            buf[(x, rule_y)].set_symbol(b.across).set_fg(t(rule));
        }
        if self.framed {
            let edge = look.paint("table.base.rest.frame", "edge").unwrap_or(rule);
            buf[(area.x, rule_y)].set_symbol(b.tee_start).set_fg(t(edge));
            buf[(area.right() - 1, rule_y)].set_symbol(b.tee_end).set_fg(t(edge));
        }
        let body = Rect::new(
            inner.x,
            rule_y + 1,
            inner.width,
            inner.bottom().saturating_sub(rule_y + 1),
        );
        self.draw_list(body, buf, state);
        // The filter bar's open menu over the list; the cursor in its search or value's field.
        bar.render_menu(area, buf, &mut state.filter);
        if let Some(at) = state.filter.cursor_position() {
            state.cursor_at = Some(at);
        }
    }
}

impl TrackRoster<'_> {
    /// The groups and their tracks in `body`, under the rule.
    fn draw_list(&self, body: Rect, buf: &mut Buffer, state: &mut RosterState) {
        if body.height == 0 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let card = look.color("card");
        let quiet = look.color("muted-foreground");
        let lines = self.lines(state);
        if lines.is_empty() {
            let w = text::width(&self.words.empty) as u16;
            let x = body.x + body.width.saturating_sub(w) / 2;
            buf.set_string(
                x,
                body.y + body.height / 2,
                &self.words.empty,
                TextRole::Body.style(look).fg(t(quiet)),
            );
            return;
        }

        // Keep the active track in view.
        let height = |l: &RosterLine| if matches!(l, RosterLine::Head(..)) { 1u16 } else { 2 };
        let total: u16 = lines.iter().map(height).sum();
        let mut at = 0u16;
        for l in &lines {
            if let RosterLine::Track(i) = l
                && state.active.as_deref() == Some(self.tracks[*i].id.as_str())
            {
                if at < state.top {
                    state.top = at;
                } else if at + 2 > state.top + body.height {
                    state.top = at + 2 - body.height;
                }
            }
            at += height(l);
        }
        state.top = state.top.min(total.saturating_sub(body.height));

        let mut row = 0u16;
        for l in &lines {
            let h = height(l);
            let (from, to) = (row, row + h);
            row = to;
            if to <= state.top || from >= state.top + body.height {
                continue;
            }
            // A line cut by the view's top or bottom is left out, as a table's rows are whole.
            if from < state.top || to > state.top + body.height {
                continue;
            }
            let y = body.y + (from - state.top);
            let r = Rect::new(body.x, y, body.width, h);
            state.lines_at.push((r, *l));
            match *l {
                RosterLine::Head(a, n) => {
                    let key = "table.base.rest.groupHead";
                    let ground = look.paint(key, "ground").unwrap_or(card);
                    let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("foreground"));
                    let st = Style::new().bg(t(ground));
                    buf.set_style(r, st);
                    let fold = if state.folded.contains(&a) {
                        g.chevron
                    } else {
                        g.chevron_down
                    };
                    buf.set_string(r.x + 1, y, fold, st.fg(t(quiet)));
                    buf.set_string(r.x + 3, y, g.status_dot, st.fg(t(a.color(look))));
                    let word = self.track_words.affiliation(a);
                    buf.set_string(r.x + 5, y, word, TextRole::Label.style(look).patch(st).fg(t(ink)));
                    let cx = r.x + 6 + text::width(word) as u16;
                    buf.set_string(cx, y, count(n), TextRole::Help.style(look).patch(st).fg(t(quiet)));
                }
                RosterLine::Track(i) => {
                    let e = &self.tracks[i];
                    let picked = self.selected.as_deref() == Some(e.id.as_str());
                    let key = if picked {
                        "table.base.selected.row"
                    } else {
                        "table.base.rest.row"
                    };
                    let ground = look.paint(key, "ground").unwrap_or(card);
                    buf.set_style(r, Style::new().bg(t(ground)));
                    let active = state.active.as_deref() == Some(e.id.as_str());
                    if active && state.focus == RosterFocus::List {
                        for k in 0..h {
                            buf[(r.x, y + k)]
                                .set_symbol(g.focus_mark)
                                .set_style(Style::new().fg(look.token("ring")).bg(t(ground)));
                        }
                    }
                    let cr = Rect::new(r.x + 2, y, r.width.saturating_sub(3), 2);
                    let c = TrackCard::new(look, e)
                        .framed(false)
                        .on_card(!picked)
                        .words(TrackCardWords::default(), self.track_words.clone());
                    (&c).render(cr, buf);
                }
            }
        }
    }
}
