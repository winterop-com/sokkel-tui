//! More of the map's parts, from sokkel-design `parts/map-note`, `parts/map-layer-toggle`,
//! `parts/map-search` and `parts/map-area` (preview), over the app's own map as the map's controls
//! are ([`crate::map_controls`], proposal c17). None of these specs has a `cells` note yet; this is
//! sokkel-tui's reading:
//!
//! - [`MapNote`] (proposal c73): a box in its corner (the top left by default), one row a line of
//!   its words, wrapping at the map's width less two columns; padded a column across (8 px) and no
//!   row down (4 px is under a row), the app's icon and a column (6 px) before the words. On the
//!   note's flat ground; its 1 px ring is the one-row edge in its pad cells, down every row, in the
//!   ring's flat color, as a chip's on the map. The surface's shadow is not drawn (no elevations).
//! - [`MapLayerToggle`] (proposal c74): a map button (three columns, the layer's icon between the
//!   edge's glyphs) in its corner, the top right under the map's own by default; pressed (the
//!   layer shown) on the `on` paint, which sixteen colors draw in reverse video (`accent` is
//!   `reverse`), and without color its face in reverse video, focus then the ring's typed glyphs
//!   beside it. Enter or Space turns it; its name, the tooltip, is said in the status line under
//!   focus or the pointer.
//! - [`MapSearch`] (proposal c75): the go-to card's shape, 224 px (27 columns) at most: a column
//!   of padding, the field's one-row control with the `search` icon at its start and the clear
//!   (`x`) at its end once there is text, a column of padding. The places a row each under the
//!   field, inside the card: `words.places` in the badge role, then each place's icon (or two
//!   blank columns), its title with the words typed underlined (a cell has no highlight wash that
//!   reads in every depth), its fact (`meta`) at the row's end in `muted-foreground`; its line
//!   (`detail`) a second row in the help role. The highlighted place on `accent` with
//!   `focus-mark` in `ring` at its start, so it reads without color too. Searching (the spinner's
//!   first frame, still), nothing matches, too short and the failed search with Retry are one row
//!   each, the search's own words. The app runs the search: [`MapSearch::poll`] hands it the query
//!   once typing has paused (`debounce`), and [`MapSearchState::answer`] takes its places, an
//!   older query's dropped. The list shows as many places as the map has rows under the field,
//!   the highlighted kept in view.
//! - [`MapArea`] (proposal c76): its button a map button with `square-dashed` (a box) or
//!   `circle-dashed` (a circle), pressed while drawing: its `drawing` ground in reverse video in
//!   sixteen colors, drawing being among the states `colorDepth.ansi16.reverse` lists. The area's
//!   edge is a heavy line (2 px) in the area's `edge`, `map-selection`: a box drawn with the heavy
//!   box's corners and sides, a circle its 64 steps stepped through cells; the 4 px casing in
//!   `card` is a blend under a line and is not drawn. Its inside takes the area's flat ground in
//!   24-bit and 256 colors as a plain zone's does, and none in sixteen or without color
//!   (`colorDepth.ansi16.mapWash`). A handle is one cell on the handle's ground in its edge's ink:
//!   a box's corners `swatch` (square, radius-mini), its middle and a circle's center and edge
//!   `status-dot` (round). A handle with focus takes the ring's glyphs beside it, as a map button
//!   does; without color its cell in reverse video. A handle moves a cell a press of an arrow (4 px
//!   is under a cell, so the least step is a cell), and the larger step (24 px, Shift with an
//!   arrow) three columns across and two rows down, reached too by PageUp and PageDown up and down
//!   and Home and End left and right (`cells.rules`, a point in two axes). Enter while drawing and
//!   the map has focus draws an area in the middle of the view; a drag draws one once it leaves the
//!   cell it pressed (4 px is under a cell). The pointer's shape over a handle is the terminal's.

use crate::cells::cols;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::map::{self, Corner, LonLat, MapView, Pen};
use crate::map_controls::{BUTTON_W, field_control, pressed_button};
use crate::text::{self, TextRole};
use crate::text_field::{FieldEvent, FieldFocus, FieldState, TextField};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// A box of positions: west, south, east and north, in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl Bounds {
    pub fn new(west: f64, south: f64, east: f64, north: f64) -> Bounds {
        Bounds {
            west,
            south,
            east,
            north,
        }
    }

    /// The least box holding every position.
    pub fn of(positions: &[LonLat]) -> Bounds {
        let mut b = Bounds::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in positions {
            b.west = b.west.min(p.lon);
            b.south = b.south.min(p.lat);
            b.east = b.east.max(p.lon);
            b.north = b.north.max(p.lat);
        }
        b
    }

    pub fn south_west(&self) -> LonLat {
        LonLat::new(self.west, self.south)
    }

    pub fn north_east(&self) -> LonLat {
        LonLat::new(self.east, self.north)
    }
}

/// The map's cells shrunk by `px` each side, as a map frames bounds with padding round them.
fn padded(area: Rect, px: f64) -> Rect {
    let dx = cols(px).min(area.width.saturating_sub(1) / 2);
    let dy = ((px / map::PX_PER_ROW).round() as u16).min(area.height.saturating_sub(1) / 2);
    Rect::new(area.x + dx, area.y + dy, area.width - 2 * dx, area.height - 2 * dy)
}

// ---------------------------------------------------------------------------------------------
// The note.

/// A short instruction or state over the map, in a corner.
#[derive(Debug, Clone)]
pub struct MapNote<'a> {
    look: &'a Look,
    words: String,
    icon: Option<String>,
    corner: Corner,
    stack: u16,
}

impl<'a> MapNote<'a> {
    /// `words`: what the note says, a short instruction or state.
    pub fn new(look: &'a Look, words: impl Into<String>) -> MapNote<'a> {
        MapNote {
            look,
            words: words.into(),
            icon: None,
            corner: Corner::TopLeft,
            stack: 0,
        }
    }

    /// A mark before the words, the app's, in `muted-foreground`.
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Where it stands, `stack` rows in (under what stands there before it).
    pub fn corner(mut self, corner: Corner, stack: u16) -> Self {
        self.corner = corner;
        self.stack = stack;
        self
    }

    /// What it says: a status line or a reader may say it as it changes.
    pub fn words(&self) -> &str {
        &self.words
    }

    fn lead(&self) -> u16 {
        self.icon.as_ref().map_or(0, |i| text::width(i) as u16 + cols(6.0))
    }

    fn lines(&self, room: u16) -> Vec<String> {
        text::wrap(&map::map_words(self.look, &self.words), room.max(1) as usize)
    }

    /// Its cells in `map`: as wide as its words on one line, at most the map's width less two
    /// columns, as many rows as they wrap to.
    pub fn area(&self, map: Rect) -> Rect {
        let most = map.width.saturating_sub(2);
        let pad = 2 * cols(8.0);
        let lead = self.lead();
        let words = text::width(&map::map_words(self.look, &self.words)) as u16;
        let w = (pad + lead + words).min(most);
        let room = w.saturating_sub(pad + lead);
        let h = self.lines(room).len() as u16;
        self.corner.place(map, w, h, self.stack)
    }
}

impl Widget for &MapNote<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let key = "map-note.base.rest.note";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("card"));
        let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("card-foreground"));
        let ring = look.ring(key, "ring");
        let st = Style::new().bg(t(ground));
        buf.set_style(area, st);
        for p in area.positions() {
            buf[(p.x, p.y)].set_symbol(" ");
        }
        if let Some(ring) = ring {
            let (a, b) = if look.depth() == Depth::None {
                (g.bare_start, g.bare_end)
            } else {
                (g.edge_start, g.edge_end)
            };
            for y in area.y..area.bottom() {
                buf[(area.x, y)].set_symbol(a).set_fg(t(ring));
                buf[(area.right() - 1, y)].set_symbol(b).set_fg(t(ring));
            }
        }
        let pad = cols(8.0);
        let mut x = area.x + pad;
        if let Some(icon) = &self.icon {
            let ii = look
                .paint("map-note.base.rest.icon", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            buf.set_string(x, area.y, icon, st.fg(t(ii)));
            x += self.lead();
        }
        let room = area.right().saturating_sub(x + pad);
        let body = TextRole::Body.style(look).bg(t(ground)).fg(t(ink));
        for (k, line) in self.lines(room).iter().enumerate().take(area.height as usize) {
            buf.set_stringn(x, area.y + k as u16, line, room as usize, body);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The layer toggle.

/// A button among the map's controls that shows or hides one layer.
#[derive(Debug, Clone)]
pub struct MapLayerToggle<'a> {
    look: &'a Look,
    label: String,
    icon: String,
    visible: bool,
    corner: Corner,
    stack: u16,
    focused: bool,
    hovered: bool,
}

impl<'a> MapLayerToggle<'a> {
    /// `label`: what the layer is, its name and tooltip; `icon`: the layer's mark, one cell;
    /// `visible`: whether the layer is shown now, which the app hands the layer too.
    pub fn new(look: &'a Look, label: impl Into<String>, icon: impl Into<String>, visible: bool) -> MapLayerToggle<'a> {
        MapLayerToggle {
            look,
            label: label.into(),
            icon: icon.into(),
            visible,
            corner: Corner::TopRight,
            stack: 0,
            focused: false,
            hovered: false,
        }
    }

    /// Where it stands, `stack` rows in (under the map's own buttons).
    pub fn corner(mut self, corner: Corner, stack: u16) -> Self {
        self.corner = corner;
        self.stack = stack;
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// Its cells in `map`.
    pub fn area(&self, map: Rect) -> Rect {
        self.corner.place(map, BUTTON_W, 1, self.stack)
    }

    /// What the status line says under focus or the pointer: the layer's name.
    pub fn tip(&self) -> Option<String> {
        (self.focused || self.hovered).then(|| self.label.clone())
    }

    /// Enter or Space while it has focus: whether the layer is to be shown now
    /// (`onVisibleChange`).
    pub fn handle(&self, key: KeyPress) -> Option<bool> {
        (self.focused && key.is_press()).then_some(!self.visible)
    }

    /// A press on it at `area`: whether the layer is to be shown now.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<bool> {
        (p.kind == PointerKind::Press && area.contains(p.at)).then_some(!self.visible)
    }
}

impl Widget for &MapLayerToggle<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let look = self.look;
        let st = if self.visible {
            "on"
        } else if self.hovered {
            "hover"
        } else {
            "rest"
        };
        let key = format!("map-layer-toggle.base.{st}.button");
        let ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground"));
        let icon = text::truncate(&self.icon, 1, "");
        pressed_button(look, buf, area, &key, &icon, ink, self.focused, self.visible);
    }
}

// ---------------------------------------------------------------------------------------------
// The place search.

/// A place the app's search found: a result as a search lists it, and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPlace {
    pub id: String,
    pub title: String,
    /// Its line, under the title.
    pub detail: Option<String>,
    /// Its fact, at the row's end.
    pub meta: Option<String>,
    /// A mark before the title, one cell.
    pub icon: Option<String>,
    /// Where it stands: flown to unless it has bounds.
    pub position: Option<LonLat>,
    /// What it covers: the map frames it.
    pub bounds: Option<Bounds>,
}

impl MapPlace {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> MapPlace {
        MapPlace {
            id: id.into(),
            title: title.into(),
            detail: None,
            meta: None,
            icon: None,
            position: None,
            bounds: None,
        }
    }

    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    pub fn meta(mut self, words: impl Into<String>) -> Self {
        self.meta = Some(words.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn position(mut self, at: LonLat) -> Self {
        self.position = Some(at);
        self
    }

    pub fn bounds(mut self, bounds: Bounds) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// Its rows in the list: the title's, and the line's.
    fn rows(&self) -> u16 {
        1 + u16::from(self.detail.is_some())
    }
}

/// The words a place search says, with the spec's English defaults and the search's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSearchWords {
    /// What the field says while empty, and its name (`mapSearch.placeholder`).
    pub placeholder: String,
    /// The heading over the places (`mapSearch.places`).
    pub places: String,
    /// `search.searching`.
    pub searching: String,
    /// `{query}` written in (`search.empty`).
    pub empty: String,
    /// `search.failed`.
    pub failed: String,
    /// `search.retry`.
    pub retry: String,
    /// `search.clear`.
    pub clear: String,
    /// `{minQuery}` written in (`search.tooShort`).
    pub too_short: String,
}

impl Default for MapSearchWords {
    fn default() -> MapSearchWords {
        MapSearchWords {
            placeholder: "Search places".into(),
            places: "Places".into(),
            searching: "Searching".into(),
            empty: "Nothing matches \u{201c}{query}\u{201d}.".into(),
            failed: "The search did not answer.".into(),
            retry: "Retry".into(),
            clear: "Clear the search".into(),
            too_short: "Type {minQuery} characters or more to search.".into(),
        }
    }
}

impl MapSearchWords {
    /// A word by its message id (`mapSearch.places`, `search.retry`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "mapSearch.placeholder" => &self.placeholder,
            "mapSearch.places" => &self.places,
            "search.searching" => &self.searching,
            "search.empty" => &self.empty,
            "search.failed" => &self.failed,
            "search.retry" => &self.retry,
            "search.clear" => &self.clear,
            "search.tooShort" => &self.too_short,
            _ => return None,
        })
    }
}

/// Where the search's answer stands.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum MapSearchAnswer {
    /// Nothing asked yet.
    #[default]
    None,
    /// The query asked, its places not yet in.
    Searching(String),
    /// The places the query found.
    Found(String, Vec<MapPlace>),
    /// The search did not answer this query.
    Failed(String),
}

/// What the place search holds between frames.
#[derive(Debug, Clone, Default)]
pub struct MapSearchState {
    pub field: FieldState,
    /// Keyboard focus on the field.
    pub focused: bool,
    /// The places listed under the field.
    pub open: bool,
    /// The highlighted place, by its place in the list.
    pub highlighted: usize,
    pub answer: MapSearchAnswer,
    /// A query typed and not yet asked: when the typing was first seen to pause.
    pending: Option<Option<u64>>,
    top: usize,
    cursor_at: Option<Position>,
    clear_at: Option<Rect>,
    rows_at: Vec<(usize, Rect)>,
    retry_at: Option<Rect>,
}

impl MapSearchState {
    pub fn new() -> MapSearchState {
        MapSearchState::default()
    }

    pub fn focused(mut self, on: bool) -> MapSearchState {
        self.focused = on;
        self.field.focus = if on { FieldFocus::Control } else { FieldFocus::None };
        self
    }

    pub fn query(&self) -> &str {
        self.field.value()
    }

    /// The app's search answered `query`: its places, or none where it failed. An answer to a
    /// query other than the one asked last is an older one, and is dropped.
    pub fn answer(&mut self, query: &str, places: Option<Vec<MapPlace>>) {
        let asked = match &self.answer {
            MapSearchAnswer::Searching(q) => q.as_str(),
            _ => return,
        };
        if asked != query {
            return;
        }
        self.answer = match places {
            Some(p) => MapSearchAnswer::Found(query.to_string(), p),
            None => MapSearchAnswer::Failed(query.to_string()),
        };
        self.highlighted = 0;
        self.top = 0;
    }

    /// The places listed now.
    pub fn places(&self) -> &[MapPlace] {
        match &self.answer {
            MapSearchAnswer::Found(_, p) => p,
            _ => &[],
        }
    }

    /// Where the terminal's cursor goes after it is drawn, while the field has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }
}

/// What a key or a press did to the place search.
#[derive(Debug, Clone, PartialEq)]
pub enum MapSearchEvent {
    Ignored,
    Moved,
    /// The query changed: [`MapSearch::poll`] asks it once typing pauses.
    Edited,
    /// Ask the app's search this query now (a retry).
    Ask(String),
    Opened,
    Closed,
    Cleared,
    /// A place chosen (`onSelect`): fly there ([`MapSearch::fly`]) and hold the camera.
    Chose(MapPlace),
    /// Escape with nothing to close or clear: the app's.
    Escape,
}

/// A place search over a map.
#[derive(Debug, Clone)]
pub struct MapSearch<'a> {
    look: &'a Look,
    corner: Corner,
    zoom: f64,
    debounce_ms: u64,
    min_query: usize,
    words: MapSearchWords,
}

impl<'a> MapSearch<'a> {
    pub fn new(look: &'a Look) -> MapSearch<'a> {
        MapSearch {
            look,
            corner: Corner::TopLeft,
            zoom: 12.0,
            debounce_ms: 150,
            min_query: 2,
            words: MapSearchWords::default(),
        }
    }

    pub fn corner(mut self, corner: Corner) -> Self {
        self.corner = corner;
        self
    }

    /// The zoom it flies to for a place with a position alone, unless the map is in closer, and
    /// the deepest it frames bounds at (12).
    pub fn zoom(mut self, zoom: f64) -> Self {
        self.zoom = zoom;
        self
    }

    /// The pause in typing before the search is asked again, in ms (150, the page search's).
    pub fn debounce(mut self, ms: u64) -> Self {
        self.debounce_ms = ms;
        self
    }

    /// Characters needed before the search is asked (2).
    pub fn min_query(mut self, n: usize) -> Self {
        self.min_query = n;
        self
    }

    pub fn words(mut self, words: MapSearchWords) -> Self {
        self.words = words;
        self
    }

    fn field(&self) -> TextField<'a> {
        TextField::new(self.look, self.words.placeholder.clone()).placeholder(self.words.placeholder.clone())
    }

    fn long_enough(&self, q: &str) -> bool {
        q.trim().chars().count() >= self.min_query
    }

    /// The map flown to `place`: its bounds framed with 48 px round them, no deeper than the zoom;
    /// else its position, at the zoom unless the map is in closer. None where it has neither.
    pub fn fly(&self, view: MapView, place: &MapPlace) -> Option<MapView> {
        if let Some(b) = place.bounds {
            let fit = MapView::fit(padded(view.area(), 48.0), b.south_west(), b.north_east());
            return Some(MapView::new(view.area(), fit.center(), fit.zoom().min(self.zoom)));
        }
        place
            .position
            .map(|p| view.centered_on(p).at_zoom(view.zoom().max(self.zoom)))
    }

    /// The query to ask the app's search now, once typing has paused `debounce` ms since the
    /// last edit and it holds `minQuery` characters: the answer then waits as Searching. Call it
    /// each tick with the clock.
    pub fn poll(&self, state: &mut MapSearchState, now_ms: u64) -> Option<String> {
        let since = state.pending?;
        let Some(since) = since else {
            state.pending = Some(Some(now_ms));
            return self.poll(state, now_ms);
        };
        if now_ms.saturating_sub(since) < self.debounce_ms {
            return None;
        }
        state.pending = None;
        let q = state.query().trim().to_string();
        if !self.long_enough(&q) {
            return None;
        }
        state.answer = MapSearchAnswer::Searching(q.clone());
        Some(q)
    }

    /// Its width in a map `map_width` wide: 224 px (27 columns) at most.
    pub fn width(&self, map_width: u16) -> u16 {
        cols(224.0).min(map_width.saturating_sub(2))
    }

    /// The rows the list takes under the field while it is open.
    fn list_rows(&self, state: &MapSearchState) -> u16 {
        if !state.open {
            return 0;
        }
        let q = state.query().trim();
        if q.is_empty() {
            return 0;
        }
        if !self.long_enough(q) {
            return 1;
        }
        match &state.answer {
            MapSearchAnswer::Found(_, p) if !p.is_empty() => 1 + p.iter().map(MapPlace::rows).sum::<u16>(),
            MapSearchAnswer::None => 0,
            _ => 1,
        }
    }

    /// Its cells in `map`: the field's row, and the list under it while it is open, no taller
    /// than the map.
    pub fn area(&self, map: Rect, state: &MapSearchState) -> Rect {
        let h = 1 + self.list_rows(state);
        self.corner.place(map, self.width(map.width), h.min(map.height), 0)
    }

    /// What the status line says while the field has focus: the highlighted place, its title
    /// and its line, or the field's name.
    pub fn tip(&self, state: &MapSearchState) -> Option<String> {
        if !state.focused {
            return None;
        }
        if state.open
            && let Some(p) = state.places().get(state.highlighted)
        {
            return Some(match &p.detail {
                Some(d) => format!("{}, {d}", p.title),
                None => p.title.clone(),
            });
        }
        Some(self.words.placeholder.clone())
    }

    fn choose(&self, state: &mut MapSearchState) -> MapSearchEvent {
        let Some(p) = state.places().get(state.highlighted).cloned() else {
            return MapSearchEvent::Ignored;
        };
        state.field.set_value(p.title.clone());
        state.open = false;
        state.pending = None;
        MapSearchEvent::Chose(p)
    }

    fn retry(&self, state: &mut MapSearchState) -> MapSearchEvent {
        let q = state.query().trim().to_string();
        state.answer = MapSearchAnswer::Searching(q.clone());
        state.pending = None;
        MapSearchEvent::Ask(q)
    }

    fn clear(&self, state: &mut MapSearchState) -> MapSearchEvent {
        state.field.set_value("");
        state.open = false;
        state.pending = None;
        state.answer = MapSearchAnswer::None;
        MapSearchEvent::Cleared
    }

    /// A key while the field has focus: typing, Up and Down through the places (Down opens the
    /// list), Enter chooses the highlighted one (or retries a failed search), Escape closes the
    /// list and a second clears the field.
    pub fn handle(&self, state: &mut MapSearchState, key: KeyPress) -> MapSearchEvent {
        if !state.focused || key.alt {
            return MapSearchEvent::Ignored;
        }
        state.field.focus = FieldFocus::Control;
        let n = state.places().len();
        match key.key {
            Key::Down if !key.ctrl => {
                if !state.open {
                    if state.query().trim().is_empty() {
                        return MapSearchEvent::Ignored;
                    }
                    state.open = true;
                    return MapSearchEvent::Opened;
                }
                if n > 0 {
                    state.highlighted = (state.highlighted + 1) % n;
                }
                MapSearchEvent::Moved
            }
            Key::Up if !key.ctrl => {
                if state.open && n > 0 {
                    state.highlighted = (state.highlighted + n - 1) % n;
                    return MapSearchEvent::Moved;
                }
                MapSearchEvent::Ignored
            }
            Key::Enter if state.open && matches!(state.answer, MapSearchAnswer::Failed(_)) => self.retry(state),
            Key::Enter if state.open => self.choose(state),
            Key::Escape if state.open => {
                state.open = false;
                MapSearchEvent::Closed
            }
            Key::Escape if !state.query().is_empty() => self.clear(state),
            Key::Escape => MapSearchEvent::Escape,
            _ => match state.field.handle(&self.field(), key) {
                FieldEvent::Edited => {
                    state.pending = Some(None);
                    state.open = !state.query().trim().is_empty();
                    state.highlighted = 0;
                    state.top = 0;
                    if !self.long_enough(state.query()) {
                        state.answer = MapSearchAnswer::None;
                    }
                    MapSearchEvent::Edited
                }
                FieldEvent::Moved => MapSearchEvent::Moved,
                _ => MapSearchEvent::Ignored,
            },
        }
    }

    /// Text pasted into the field.
    pub fn paste(&self, state: &mut MapSearchState, text: &str) -> MapSearchEvent {
        if !state.focused {
            return MapSearchEvent::Ignored;
        }
        match state.field.paste(&self.field(), text) {
            FieldEvent::Edited => {
                state.pending = Some(None);
                state.open = true;
                state.highlighted = 0;
                MapSearchEvent::Edited
            }
            _ => MapSearchEvent::Ignored,
        }
    }

    /// A press: on the field it takes focus and opens the list, on the clear it clears, on a
    /// place it chooses it, on Retry it asks again. A move over a place highlights it.
    pub fn pointer(&self, state: &mut MapSearchState, area: Rect, p: Pointer) -> MapSearchEvent {
        let on_row = state.rows_at.iter().find(|(_, r)| r.contains(p.at)).map(|&(k, _)| k);
        match p.kind {
            PointerKind::Move => match on_row {
                Some(k) if k != state.highlighted => {
                    state.highlighted = k;
                    MapSearchEvent::Moved
                }
                _ => MapSearchEvent::Ignored,
            },
            PointerKind::Press => {
                if state.clear_at.is_some_and(|r| r.contains(p.at)) {
                    state.focused = true;
                    return self.clear(state);
                }
                if state.retry_at.is_some_and(|r| r.contains(p.at)) {
                    return self.retry(state);
                }
                if let Some(k) = on_row {
                    state.highlighted = k;
                    return self.choose(state);
                }
                if area.contains(p.at) && p.at.y == area.y {
                    state.focused = true;
                    state.field.focus = FieldFocus::Control;
                    if !state.open && !state.query().trim().is_empty() {
                        state.open = true;
                        return MapSearchEvent::Opened;
                    }
                    return MapSearchEvent::Moved;
                }
                if state.open {
                    state.open = false;
                    return MapSearchEvent::Closed;
                }
                MapSearchEvent::Ignored
            }
            _ => MapSearchEvent::Ignored,
        }
    }
}

/// The words of `query` found in `title`, as byte ranges: each word typed, case aside.
fn marked(title: &str, query: &str) -> Vec<(usize, usize)> {
    let low = title.to_lowercase();
    if low.len() != title.len() {
        return Vec::new();
    }
    let mut out: Vec<(usize, usize)> = Vec::new();
    for word in query.split_whitespace() {
        let w = word.to_lowercase();
        if let Some(i) = low.find(&w) {
            out.push((i, i + w.len()));
        }
    }
    out
}

impl StatefulWidget for &MapSearch<'_> {
    type State = MapSearchState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut MapSearchState) {
        state.cursor_at = None;
        state.clear_at = None;
        state.retry_at = None;
        state.rows_at.clear();
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let ground = look
            .paint("map-search.base.rest.container", "ground")
            .unwrap_or_else(|| look.color("card"));
        let quiet = look.color("muted-foreground");
        let card = Rect::new(area.x, area.y, area.width, (1 + self.list_rows(state)).min(area.height));
        let st = Style::new().bg(t(ground));
        buf.set_style(card, st);
        for p in card.positions() {
            buf[(p.x, p.y)].set_symbol(" ");
        }
        state.field.focus = if state.focused {
            FieldFocus::Control
        } else {
            FieldFocus::None
        };
        let has_text = !state.query().is_empty();
        let field = Rect::new(card.x + 1, card.y, card.width.saturating_sub(2), 1);
        let room = if has_text {
            Rect::new(field.x, field.y, field.width.saturating_sub(2), 1)
        } else {
            field
        };
        state.cursor_at = field_control(
            look,
            buf,
            room,
            &state.field,
            &self.words.placeholder,
            Some(g.search),
            false,
        );
        if has_text && field.width > 6 {
            // The clear at the field's end, inside its edge: the edge moves two columns on.
            let old = room.right() - 1;
            let edge = buf[(old, field.y)].clone();
            let fg = edge.bg;
            buf[(old, field.y)].set_symbol(" ");
            buf[(old + 1, field.y)]
                .set_symbol(g.close)
                .set_style(Style::new().bg(fg).fg(t(quiet)));
            buf[(old + 2, field.y)] = edge;
            state.clear_at = Some(Rect::new(old + 1, field.y, 1, 1));
        }
        if card.height < 2 {
            return;
        }
        let inner = Rect::new(card.x + 1, card.y + 1, card.width.saturating_sub(2), card.height - 1);
        let help = TextRole::Help.style(look).bg(t(ground)).fg(t(quiet));
        let one = |buf: &mut Buffer, words: &str| {
            buf.set_stringn(
                inner.x,
                inner.y,
                text::truncate(words, inner.width as usize, g.ellipsis),
                inner.width as usize,
                help,
            );
        };
        let q = state.query().trim().to_string();
        if !self.long_enough(&q) {
            one(
                buf,
                &self.words.too_short.replace("{minQuery}", &self.min_query.to_string()),
            );
            return;
        }
        match state.answer.clone() {
            MapSearchAnswer::None => {}
            MapSearchAnswer::Searching(_) => {
                let spinner = g.spinner.first().copied().unwrap_or("");
                buf.set_string(inner.x, inner.y, spinner, help);
                buf.set_stringn(
                    inner.x + 2,
                    inner.y,
                    &self.words.searching,
                    inner.width.saturating_sub(2) as usize,
                    help,
                );
            }
            MapSearchAnswer::Failed(_) => {
                let rw = text::width(&self.words.retry) as u16;
                let words_room = inner.width.saturating_sub(rw + 1) as usize;
                buf.set_stringn(
                    inner.x,
                    inner.y,
                    text::truncate(&self.words.failed, words_room, g.ellipsis),
                    words_room,
                    help,
                );
                let x = inner.right().saturating_sub(rw);
                let link = TextRole::Action
                    .style(look)
                    .bg(t(ground))
                    .fg(t(look.color("primary-ink")))
                    .add_modifier(Modifier::UNDERLINED);
                buf.set_string(x, inner.y, &self.words.retry, link);
                state.retry_at = Some(Rect::new(x, inner.y, rw, 1));
            }
            MapSearchAnswer::Found(asked, places) if places.is_empty() => {
                one(buf, &self.words.empty.replace("{query}", &asked));
            }
            MapSearchAnswer::Found(asked, places) => {
                let head = TextRole::Badge.style(look).bg(t(ground)).fg(t(quiet));
                buf.set_stringn(
                    inner.x,
                    inner.y,
                    text::truncate(&self.words.places, inner.width as usize, g.ellipsis),
                    inner.width as usize,
                    head,
                );
                // Keep the highlighted place in view.
                let rows = inner.height.saturating_sub(1);
                let hi = state.highlighted.min(places.len().saturating_sub(1));
                if hi < state.top {
                    state.top = hi;
                }
                loop {
                    let used: u16 = places[state.top..=hi].iter().map(MapPlace::rows).sum();
                    if used <= rows || state.top >= hi {
                        break;
                    }
                    state.top += 1;
                }
                let mut y = inner.y + 1;
                let accent = look.color("accent");
                let accent_ink = look.color("accent-foreground");
                for (k, p) in places.iter().enumerate().skip(state.top) {
                    if y + p.rows() > inner.bottom() {
                        break;
                    }
                    let active = k == hi && state.open;
                    let (rg, ri) = if active {
                        (accent, accent_ink)
                    } else {
                        (ground, look.color("card-foreground"))
                    };
                    // The row's ground from inside the pad; the pad column holds the focus
                    // mark on the card's ground, so reverse video never takes it.
                    let row = Rect::new(card.x, y, card.width, p.rows());
                    buf.set_style(
                        Rect::new(card.x + 1, y, card.width.saturating_sub(1), p.rows()),
                        Style::new().bg(t(rg)),
                    );
                    state.rows_at.push((k, row));
                    if active {
                        for yy in row.y..row.bottom() {
                            buf[(card.x, yy)].set_symbol(g.focus_mark).set_fg(t(look.color("ring")));
                        }
                    }
                    let rs = Style::new().bg(t(rg));
                    let mut x = inner.x;
                    if let Some(icon) = &p.icon {
                        buf.set_string(x, y, text::truncate(icon, 1, ""), rs.fg(t(quiet)));
                    }
                    x += 2;
                    let mut end = inner.right();
                    if let Some(meta) = &p.meta {
                        let w = (text::width(meta) as u16).min(inner.width / 3);
                        if w > 0 {
                            let m = text::truncate(meta, w as usize, g.ellipsis);
                            buf.set_string(end - w, y, m, TextRole::Help.style(look).patch(rs).fg(t(quiet)));
                            end = end.saturating_sub(w + 1);
                        }
                    }
                    let room = end.saturating_sub(x) as usize;
                    let title = text::truncate(&p.title, room, g.ellipsis);
                    let body = TextRole::Body.style(look).patch(rs).fg(t(ri));
                    buf.set_stringn(x, y, &title, room, body);
                    // The words typed, underlined where the title shows them whole.
                    for (a, b) in marked(&p.title, &asked) {
                        if b > title.len() || !title.is_char_boundary(a) || !title.is_char_boundary(b) {
                            continue;
                        }
                        let from = x + text::width(&title[..a]) as u16;
                        let w = text::width(&title[a..b]) as u16;
                        for cx in from..(from + w).min(end) {
                            buf[(cx, y)].modifier.insert(Modifier::UNDERLINED);
                        }
                    }
                    if let Some(d) = &p.detail {
                        let room = inner.right().saturating_sub(x) as usize;
                        buf.set_stringn(
                            x,
                            y + 1,
                            text::truncate(d, room, g.ellipsis),
                            room,
                            TextRole::Help
                                .style(look)
                                .patch(rs)
                                .fg(t(if active { ri } else { quiet })),
                        );
                    }
                    y += p.rows();
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The area tool.

/// What an area is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AreaShape {
    /// A box dragged corner to corner.
    #[default]
    Box,
    /// A circle dragged out from its center.
    Circle,
}

/// An area drawn on the map, as positions and as a bounding box.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnArea {
    pub shape: AreaShape,
    pub bounds: Bounds,
    /// Its outline, closed: a box's four corners from the south west, a circle's ring.
    pub positions: Vec<LonLat>,
    /// A box's middle, or a circle's center.
    pub center: LonLat,
    /// A circle's reach from its center across the ground, in meters.
    pub radius: Option<f64>,
}

/// How many steps a circle's outline takes.
const CIRCLE_STEPS: usize = 64;

impl DrawnArea {
    /// The box with two opposite corners, whichever two they are.
    pub fn boxed(one: LonLat, other: LonLat) -> DrawnArea {
        let (west, east) = (one.lon.min(other.lon), one.lon.max(other.lon));
        let (south, north) = (one.lat.min(other.lat), one.lat.max(other.lat));
        DrawnArea {
            shape: AreaShape::Box,
            bounds: Bounds::new(west, south, east, north),
            positions: vec![
                LonLat::new(west, south),
                LonLat::new(east, south),
                LonLat::new(east, north),
                LonLat::new(west, north),
                LonLat::new(west, south),
            ],
            center: LonLat::new((west + east) / 2.0, (south + north) / 2.0),
            radius: None,
        }
    }

    /// The circle round `center`, `radius` meters across the ground to its edge.
    pub fn circle(center: LonLat, radius: f64) -> DrawnArea {
        let positions: Vec<LonLat> = (0..=CIRCLE_STEPS)
            .map(|k| map::destination(center, 360.0 * k as f64 / CIRCLE_STEPS as f64, radius))
            .collect();
        DrawnArea {
            shape: AreaShape::Circle,
            bounds: Bounds::of(&positions),
            positions,
            center,
            radius: Some(radius),
        }
    }

    /// An area of `shape` from where a drag started to where it is.
    pub fn drawn(shape: AreaShape, from: LonLat, to: LonLat) -> DrawnArea {
        match shape {
            AreaShape::Box => DrawnArea::boxed(from, to),
            AreaShape::Circle => DrawnArea::circle(from, map::distance(from, to)),
        }
    }

    /// The handles it is adjusted by, and where each stands.
    pub fn handles(&self) -> Vec<(AreaHandle, LonLat)> {
        match self.shape {
            AreaShape::Circle => vec![
                (AreaHandle::Move, self.center),
                (
                    AreaHandle::Radius,
                    map::destination(self.center, 90.0, self.radius.unwrap_or(0.0)),
                ),
            ],
            AreaShape::Box => {
                let b = self.bounds;
                vec![
                    (AreaHandle::Northwest, LonLat::new(b.west, b.north)),
                    (AreaHandle::Northeast, LonLat::new(b.east, b.north)),
                    (AreaHandle::Southeast, LonLat::new(b.east, b.south)),
                    (AreaHandle::Southwest, LonLat::new(b.west, b.south)),
                    (AreaHandle::Move, self.center),
                ]
            }
        }
    }

    /// The area with a handle taken to `to`: a corner moves its two edges (past the opposite
    /// corner the box turns over), the middle moves it whole, a circle's edge sets its radius.
    pub fn moved(&self, handle: AreaHandle, to: LonLat) -> DrawnArea {
        let b = self.bounds;
        match (handle, self.shape) {
            (AreaHandle::Move, AreaShape::Circle) => DrawnArea::circle(to, self.radius.unwrap_or(0.0)),
            (AreaHandle::Move, AreaShape::Box) => {
                let (dx, dy) = (to.lon - self.center.lon, to.lat - self.center.lat);
                DrawnArea::boxed(
                    LonLat::new(b.west + dx, b.south + dy),
                    LonLat::new(b.east + dx, b.north + dy),
                )
            }
            (_, AreaShape::Circle) => DrawnArea::circle(self.center, map::distance(self.center, to)),
            (h, AreaShape::Box) => {
                let opposite = match h {
                    AreaHandle::Northwest => LonLat::new(b.east, b.south),
                    AreaHandle::Northeast => LonLat::new(b.west, b.south),
                    AreaHandle::Southeast => LonLat::new(b.west, b.north),
                    _ => LonLat::new(b.east, b.north),
                };
                DrawnArea::boxed(opposite, to)
            }
        }
    }
}

/// A handle on a drawn area: a box's corners and middle, a circle's middle and edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaHandle {
    Northwest,
    Northeast,
    Southeast,
    Southwest,
    Move,
    Radius,
}

/// The area tool's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapAreaWords {
    pub draw: String,
    pub northwest: String,
    pub northeast: String,
    pub southeast: String,
    pub southwest: String,
    pub r#move: String,
    pub radius: String,
}

impl Default for MapAreaWords {
    fn default() -> MapAreaWords {
        MapAreaWords {
            draw: "Draw an area".into(),
            northwest: "Northwest corner".into(),
            northeast: "Northeast corner".into(),
            southeast: "Southeast corner".into(),
            southwest: "Southwest corner".into(),
            r#move: "Move the area".into(),
            radius: "Radius".into(),
        }
    }
}

impl MapAreaWords {
    /// A word by its message id's key (`mapArea.draw` is `draw`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("mapArea.").unwrap_or(id) {
            "draw" => &self.draw,
            "northwest" => &self.northwest,
            "northeast" => &self.northeast,
            "southeast" => &self.southeast,
            "southwest" => &self.southwest,
            "move" => &self.r#move,
            "radius" => &self.radius,
            _ => return None,
        })
    }

    /// A handle's name.
    pub fn handle(&self, h: AreaHandle) -> &str {
        match h {
            AreaHandle::Northwest => &self.northwest,
            AreaHandle::Northeast => &self.northeast,
            AreaHandle::Southeast => &self.southeast,
            AreaHandle::Southwest => &self.southwest,
            AreaHandle::Move => &self.r#move,
            AreaHandle::Radius => &self.radius,
        }
    }
}

/// Where the area tool has keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AreaFocus {
    #[default]
    None,
    /// Its button.
    Button,
    /// The app's map, which takes Enter while drawing.
    Map,
    Handle(AreaHandle),
}

#[derive(Debug, Clone, PartialEq)]
enum Drag {
    /// Drawing from a cell.
    Draw { from: LonLat, cell: Position },
    /// A handle held, with the area as it was taken and where it was taken.
    Handle {
        handle: AreaHandle,
        area: DrawnArea,
        from: LonLat,
    },
}

/// What the area tool holds between frames: the area, whether it is drawing, focus and a drag.
#[derive(Debug, Clone, Default)]
pub struct MapAreaState {
    /// The area drawn, or none.
    pub area: Option<DrawnArea>,
    /// Presses on the map draw a new area rather than select.
    pub drawing: bool,
    pub focus: AreaFocus,
    pub hover_button: bool,
    drag: Option<Drag>,
    /// The area as a drag shows it before it is let go of.
    draft: Option<DrawnArea>,
}

impl MapAreaState {
    pub fn new() -> MapAreaState {
        MapAreaState::default()
    }

    /// Opening on an area (`defaultArea`).
    pub fn with_area(mut self, area: DrawnArea) -> MapAreaState {
        self.area = Some(area);
        self
    }

    pub fn focused(mut self, focus: AreaFocus) -> MapAreaState {
        self.focus = focus;
        self
    }

    /// The area shown: a drag's, else the one drawn.
    pub fn shown(&self) -> Option<&DrawnArea> {
        self.draft.as_ref().or(self.area.as_ref())
    }
}

/// What a key or a press did to the area tool.
#[derive(Debug, Clone, PartialEq)]
pub enum MapAreaEvent {
    Ignored,
    Moved,
    Hovered,
    /// Drawing turned on or off (`onActiveChange`).
    ActiveChange(bool),
    /// The area drawn or adjusted, or none when it is cleared (`onAreaChange`).
    AreaChange(Option<DrawnArea>),
    /// A drag moved the area it shows, not yet handed out.
    Drafted,
}

/// A tool to draw an area on a map and adjust it by hand.
#[derive(Debug, Clone)]
pub struct MapArea<'a> {
    look: &'a Look,
    view: MapView,
    shape: AreaShape,
    corner: Corner,
    stack: u16,
    button: bool,
    words: MapAreaWords,
}

impl<'a> MapArea<'a> {
    pub fn new(look: &'a Look, view: MapView) -> MapArea<'a> {
        MapArea {
            look,
            view,
            shape: AreaShape::Box,
            corner: Corner::TopRight,
            stack: 0,
            button: true,
            words: MapAreaWords::default(),
        }
    }

    /// What a new area is drawn as.
    pub fn shape(mut self, shape: AreaShape) -> Self {
        self.shape = shape;
        self
    }

    /// Where its button stands, `stack` rows in (under the map's own buttons).
    pub fn corner(mut self, corner: Corner, stack: u16) -> Self {
        self.corner = corner;
        self.stack = stack;
        self
    }

    /// Draws its button; off for an app that starts drawing from its own toolbar.
    pub fn button(mut self, on: bool) -> Self {
        self.button = on;
        self
    }

    pub fn words(mut self, words: MapAreaWords) -> Self {
        self.words = words;
        self
    }

    pub fn button_area(&self) -> Rect {
        self.corner.place(self.view.area(), BUTTON_W, 1, self.stack)
    }

    /// The handles over the map and their cells, while an area is drawn and it is not drawing.
    pub fn handle_cells(&self, state: &MapAreaState) -> Vec<(AreaHandle, Position)> {
        if state.drawing {
            return Vec::new();
        }
        let Some(area) = state.shown() else {
            return Vec::new();
        };
        area.handles()
            .into_iter()
            .filter_map(|(h, at)| self.view.cell(at).map(|c| (h, c)))
            .collect()
    }

    /// The stops Tab makes: the button, then each handle on the map.
    pub fn stops(&self, state: &MapAreaState) -> Vec<AreaFocus> {
        let mut out = Vec::new();
        if self.button {
            out.push(AreaFocus::Button);
        }
        out.extend(self.handle_cells(state).into_iter().map(|(h, _)| AreaFocus::Handle(h)));
        out
    }

    /// What the status line says: the button's tooltip under focus or the pointer, or the
    /// focused handle's name.
    pub fn tip(&self, state: &MapAreaState) -> Option<String> {
        match state.focus {
            AreaFocus::Handle(h) => Some(self.words.handle(h).to_string()),
            AreaFocus::Button => Some(self.words.draw.clone()),
            _ if state.hover_button => Some(self.words.draw.clone()),
            _ => None,
        }
    }

    fn turn(&self, state: &mut MapAreaState, on: bool) -> MapAreaEvent {
        state.drawing = on;
        state.drag = None;
        state.draft = None;
        MapAreaEvent::ActiveChange(on)
    }

    /// An area drawn in the middle of the view: a box half the view's shorter side across, or a
    /// circle reaching a quarter of it.
    pub fn middle(&self) -> DrawnArea {
        let a = self.view.area();
        let (cx, cy) = (a.x as f64 + a.width as f64 / 2.0, a.y as f64 + a.height as f64 / 2.0);
        let center = self.view.position_at(cx, cy);
        // The shorter side in px, a quarter of it out from the middle.
        let reach = (a.width as f64 * crate::cells::PX_PER_COL).min(a.height as f64 * map::PX_PER_ROW) / 4.0;
        let corner = self
            .view
            .position_at(cx + reach / crate::cells::PX_PER_COL, cy + reach / map::PX_PER_ROW);
        match self.shape {
            AreaShape::Box => DrawnArea::boxed(center, corner),
            AreaShape::Circle => DrawnArea::circle(center, map::distance(center, LonLat::new(corner.lon, center.lat))),
        }
    }

    fn commit(&self, state: &mut MapAreaState, area: Option<DrawnArea>) -> MapAreaEvent {
        state.area = area.clone();
        MapAreaEvent::AreaChange(area)
    }

    /// A key: Tab and Shift+Tab through its stops; Enter or Space on the button turns drawing on
    /// or off; Enter while drawing and the map has focus draws an area in the middle; Escape stops
    /// drawing; on a handle the arrows move it a cell (Shift, PageUp, PageDown, Home and End
    /// further) and Delete or Backspace clears the area.
    pub fn handle(&self, state: &mut MapAreaState, key: KeyPress) -> MapAreaEvent {
        if key.alt || key.ctrl {
            return MapAreaEvent::Ignored;
        }
        if state.drawing && key.is(Key::Escape) {
            return self.turn(state, false);
        }
        if matches!(key.key, Key::Tab | Key::BackTab) {
            let stops = self.stops(state);
            let at = stops.iter().position(|&s| s == state.focus);
            let next = match (key.key, at) {
                (Key::Tab, Some(k)) if k + 1 < stops.len() => Some(stops[k + 1]),
                (Key::BackTab, Some(k)) if k > 0 => Some(stops[k - 1]),
                _ => None,
            };
            return match next {
                Some(f) => {
                    state.focus = f;
                    MapAreaEvent::Moved
                }
                None => MapAreaEvent::Ignored,
            };
        }
        match state.focus {
            AreaFocus::Button if key.is_press() => self.turn(state, !state.drawing),
            AreaFocus::Map if state.drawing && key.is(Key::Enter) => {
                let area = self.middle();
                self.turn(state, false);
                self.commit(state, Some(area))
            }
            AreaFocus::Handle(h) => {
                let Some(area) = state.area.clone() else {
                    return MapAreaEvent::Ignored;
                };
                if matches!(key.key, Key::Delete | Key::Backspace) {
                    state.focus = if self.button {
                        AreaFocus::Button
                    } else {
                        AreaFocus::None
                    };
                    return self.commit(state, None);
                }
                let (far_x, far_y) = (3.0, 2.0);
                let way = match key.key {
                    Key::Left => Some((-1.0, 0.0)),
                    Key::Right => Some((1.0, 0.0)),
                    Key::Up => Some((0.0, -1.0)),
                    Key::Down => Some((0.0, 1.0)),
                    Key::PageUp => Some((0.0, -far_y)),
                    Key::PageDown => Some((0.0, far_y)),
                    Key::Home => Some((-far_x, 0.0)),
                    Key::End => Some((far_x, 0.0)),
                    _ => None,
                };
                let Some((mut dx, mut dy)) = way else {
                    return MapAreaEvent::Ignored;
                };
                if key.shift && matches!(key.key, Key::Left | Key::Right | Key::Up | Key::Down) {
                    dx *= far_x;
                    dy *= far_y;
                }
                let Some(at) = area.handles().into_iter().find(|(k, _)| *k == h).map(|(_, p)| p) else {
                    return MapAreaEvent::Ignored;
                };
                // To the middle of the cell that many cells on, so a step is a whole cell.
                let (x, y) = self.view.point(at);
                let to = self.view.position_at(x.floor() + dx + 0.5, y.floor() + dy + 0.5);
                let target = if h == AreaHandle::Move {
                    LonLat::new(area.center.lon + to.lon - at.lon, area.center.lat + to.lat - at.lat)
                } else {
                    to
                };
                let next = area.moved(h, target);
                // A corner past its opposite turns the box over: focus keeps to the corner that
                // now stands where the moved one went.
                if area.shape == AreaShape::Box && h != AreaHandle::Move {
                    let near = next
                        .handles()
                        .into_iter()
                        .filter(|(k, _)| *k != AreaHandle::Move)
                        .min_by(|a, b| {
                            let d = |p: LonLat| (p.lon - to.lon).powi(2) + (p.lat - to.lat).powi(2);
                            d(a.1).total_cmp(&d(b.1))
                        });
                    if let Some((k, _)) = near {
                        state.focus = AreaFocus::Handle(k);
                    }
                }
                self.commit(state, Some(next))
            }
            _ => MapAreaEvent::Ignored,
        }
    }

    /// The pointer: a press on the button turns drawing on or off; while drawing a drag on the map
    /// draws an area once it leaves the cell it pressed; a drag on a handle adjusts the area,
    /// handed out when it is let go of.
    pub fn pointer(&self, state: &mut MapAreaState, p: Pointer) -> MapAreaEvent {
        let on_button = self.button && self.button_area().contains(p.at);
        match p.kind {
            PointerKind::Move => {
                if on_button != state.hover_button {
                    state.hover_button = on_button;
                    return MapAreaEvent::Hovered;
                }
                MapAreaEvent::Ignored
            }
            PointerKind::Press if on_button => {
                state.focus = AreaFocus::Button;
                self.turn(state, !state.drawing)
            }
            PointerKind::Press => {
                let Some(at) = self.view.position(p.at) else {
                    return MapAreaEvent::Ignored;
                };
                if state.drawing {
                    state.drag = Some(Drag::Draw { from: at, cell: p.at });
                    state.focus = AreaFocus::Map;
                    return MapAreaEvent::Moved;
                }
                let hit = self.handle_cells(state).into_iter().find(|(_, c)| *c == p.at);
                match (hit, state.area.clone()) {
                    (Some((h, _)), Some(area)) => {
                        state.focus = AreaFocus::Handle(h);
                        state.drag = Some(Drag::Handle {
                            handle: h,
                            area,
                            from: at,
                        });
                        MapAreaEvent::Moved
                    }
                    _ => MapAreaEvent::Ignored,
                }
            }
            PointerKind::Drag => {
                let Some(to) = self.view.position(p.at) else {
                    return MapAreaEvent::Ignored;
                };
                match state.drag.clone() {
                    Some(Drag::Draw { from, cell }) => {
                        if state.draft.is_none() && p.at == cell {
                            return MapAreaEvent::Ignored;
                        }
                        state.draft = Some(DrawnArea::drawn(self.shape, from, to));
                        MapAreaEvent::Drafted
                    }
                    Some(Drag::Handle { handle, area, from }) => {
                        state.draft = Some(adjusted(&area, handle, from, to));
                        MapAreaEvent::Drafted
                    }
                    None => MapAreaEvent::Ignored,
                }
            }
            PointerKind::Release => {
                let drag = state.drag.take();
                let draft = state.draft.take();
                match (drag, draft) {
                    (Some(Drag::Draw { .. }), Some(area)) => {
                        state.drawing = false;
                        self.commit(state, Some(area))
                    }
                    (Some(Drag::Handle { area, .. }), Some(next)) if next != area => self.commit(state, Some(next)),
                    _ => MapAreaEvent::Ignored,
                }
            }
            _ => MapAreaEvent::Ignored,
        }
    }
}

/// The area with a held handle where the pointer is: the middle moves it by how far the pointer
/// went, wherever on the handle it was taken.
fn adjusted(area: &DrawnArea, handle: AreaHandle, from: LonLat, to: LonLat) -> DrawnArea {
    let target = if handle == AreaHandle::Move {
        LonLat::new(area.center.lon + to.lon - from.lon, area.center.lat + to.lat - from.lat)
    } else {
        to
    };
    area.moved(handle, target)
}

impl StatefulWidget for &MapArea<'_> {
    type State = MapAreaState;

    /// The area and its handles over the map, then the button; `area` clips them.
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut MapAreaState) {
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let clip = area.intersection(self.view.area()).intersection(buf.area);
        let key = "map-area.base.rest.area";
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("map-selection"));
        if let Some(shown) = state.shown().cloned() {
            let ring: Vec<(f64, f64)> = shown.positions.iter().map(|p| self.view.point(*p)).collect();
            if map::grounds(look)
                && let Some(gr) = look.paint(key, "ground")
            {
                let inside: Vec<Position> = match shown.shape {
                    AreaShape::Circle => map::cells_inside(std::slice::from_ref(&ring), clip),
                    // A box's inside is the cells between its drawn edges.
                    AreaShape::Box => {
                        let (x0, y0, x1, y1) = box_cells(&self.view, &shown.bounds);
                        ((y0 + 1)..y1)
                            .flat_map(|y| ((x0 + 1)..x1).map(move |x| (x, y)))
                            .filter(|&(x, y)| {
                                x >= clip.x as i64
                                    && y >= clip.y as i64
                                    && x < clip.right() as i64
                                    && y < clip.bottom() as i64
                            })
                            .map(|(x, y)| Position::new(x as u16, y as u16))
                            .collect()
                    }
                };
                for c in inside {
                    buf[(c.x, c.y)].set_bg(t(gr));
                }
            }
            match shown.shape {
                AreaShape::Circle => {
                    map::stroke(look, buf, clip, &ring, Pen::Heavy, edge, false);
                }
                AreaShape::Box => draw_box(look, buf, clip, &self.view, &shown.bounds, edge),
            }
            // The handles, over the area.
            let hk = "map-area.base.rest.handle";
            let hg = look.paint(hk, "ground").unwrap_or_else(|| look.color("card"));
            let hi = look.paint(hk, "edge").unwrap_or(edge);
            let bare = look.depth() == Depth::None;
            for (h, c) in self.handle_cells(state) {
                if !clip.contains(c) {
                    continue;
                }
                let glyph = match h {
                    AreaHandle::Move | AreaHandle::Radius => g.status_dot,
                    _ => g.swatch,
                };
                let focused = state.focus == AreaFocus::Handle(h);
                let mut st = Style::new().bg(t(hg)).fg(t(hi));
                if focused && bare {
                    st = st.add_modifier(Modifier::REVERSED);
                }
                buf[(c.x, c.y)].set_symbol(glyph).set_style(st);
                if focused && !bare {
                    let ring = t(look.color("ring"));
                    if c.x > clip.x {
                        buf[(c.x - 1, c.y)].set_symbol(g.ring_start).set_fg(ring);
                    }
                    if c.x + 1 < clip.right() {
                        buf[(c.x + 1, c.y)].set_symbol(g.ring_end).set_fg(ring);
                    }
                }
            }
        }
        if self.button {
            let st = if state.drawing {
                "drawing"
            } else if state.hover_button {
                "hover"
            } else {
                "rest"
            };
            let key = format!("map-area.base.{st}.button");
            let ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground"));
            let glyph = match self.shape {
                AreaShape::Box => g.square_dashed,
                AreaShape::Circle => g.circle_dashed,
            };
            pressed_button(
                look,
                buf,
                self.button_area(),
                &key,
                glyph,
                ink,
                state.focus == AreaFocus::Button,
                state.drawing,
            );
        }
    }
}

/// The columns and rows of a box's north west and south east corners.
fn box_cells(view: &MapView, b: &Bounds) -> (i64, i64, i64, i64) {
    let (x0, y0) = view.point(LonLat::new(b.west, b.north));
    let (x1, y1) = view.point(LonLat::new(b.east, b.south));
    (
        x0.floor() as i64,
        y0.floor() as i64,
        x1.floor() as i64,
        y1.floor() as i64,
    )
}

/// A box's edge in the heavy box's glyphs, its corners and sides, in `ink`, keeping the cells'
/// grounds and the cells that hold words.
fn draw_box(look: &Look, buf: &mut Buffer, clip: Rect, view: &MapView, b: &Bounds, ink: Rgba) {
    let g = look.glyphs();
    let bx = &g.box_heavy;
    let (x0, y0, x1, y1) = box_cells(view, b);
    let fg = look.terminal(ink);
    let mut put = |x: i64, y: i64, s: &str| {
        if x < clip.x as i64 || y < clip.y as i64 || x >= clip.right() as i64 || y >= clip.bottom() as i64 {
            return;
        }
        let at = Position::new(x as u16, y as u16);
        if map::holds_words(buf, at) {
            return;
        }
        buf[(at.x, at.y)].set_symbol(s).set_fg(fg);
    };
    if x1 <= x0 || y1 <= y0 {
        // Under a cell either way: a line, or a dot.
        if x1 > x0 {
            for x in x0..=x1 {
                put(x, y0, bx.across);
            }
        } else if y1 > y0 {
            for y in y0..=y1 {
                put(x0, y, bx.down);
            }
        } else {
            put(x0, y0, g.status_dot);
        }
        return;
    }
    for x in x0 + 1..x1 {
        put(x, y0, bx.across);
        put(x, y1, bx.across);
    }
    for y in y0 + 1..y1 {
        put(x0, y, bx.down);
        put(x1, y, bx.down);
    }
    put(x0, y0, bx.top_start);
    put(x1, y0, bx.top_end);
    put(x0, y1, bx.bottom_start);
    put(x1, y1, bx.bottom_end);
}
