//! PictureZones, from sokkel-design `parts/picture-zones`.
//!
//! The parts of a picture a finder watches, drawn over it: regions as tinted shapes and tripwires
//! as lines, each in its tone and named; a viewer picks one, reshapes it by its corners, or draws a
//! new one point by point.
//!
//! As its `cells` note says (proposal c28, answered in sokkel-design a13fe9c), after the detection
//! overlay's (c10) and the map layers' (c17):
//! - The picture is the app's (principle 21): the zones draw over the picture's cells and keep
//!   their grounds. Without a picture ([`PictureZones::picture`] off) the area is `terminal`'s
//!   ground, laid by the part.
//! - A point is in shares of the picture, placed in the picture's cells as columns and rows (a
//!   followed view's [`Share`] moves them with it); a corner stands in the cell it falls in.
//! - A region's outline is stepped through cells as the map's lines are: the box's across and
//!   down and glyphs.json's `line-rising` and `line-falling`, in its tone's edge
//!   (`picture-zones.<tone>.rest.container`); picked, the heavy box's across and down, the
//!   diagonals as at rest. Its fill is the tone's flat ground, `picture-zones.<tone>.rest.container`
//!   at rest and `.selected.container` picked, laid only where no picture is drawn (over the
//!   picture it would be a blend) and not in sixteen colors, as a map layer lays none. A line is
//!   dashed two cells of three; picked, solid and heavier.
//! - The name is a chip on the row above its first point (under it at the picture's top), from its
//!   column, a column of padding each side, on `name`'s flat ground in its ink and the help role.
//!   Names keep off the handles, the drawn points and each other (the picked one placed first);
//!   one with no room on either side of its point is left out. Every line, the drawing path and the
//!   focus ring keep off the cells that hold words ([`crate::map`]'s rule), so no line crosses a
//!   name's letters.
//! - A handle is one cell: `status-dot` in `handle.ground` on `handle.edge` as the cell's ground
//!   (its 2 px ring). Keyboard focus is `focus-ring-start` and `focus-ring-end` beside it in the
//!   focus ring's flat color.
//! - Drawing: each point added is `status-dot` in `primary`, the path so far dashed in `primary`,
//!   the hint a chip on the row above the picture's foot, a column in. Keyboard focus on the layer
//!   is a square box in the ring's color round the picture's outer cells. A press on the last
//!   point's cell finishes, as the web's double press does. The cursor is a cell in reverse video,
//!   in the middle cell at the start (and again whenever `draw` changes, the points drawn so far
//!   set aside, as sokkel-ui starts a new drawing afresh), moved a cell by an arrow (five with Shift, or PageUp,
//!   PageDown, Home and End) and standing on each point a press adds; Enter places a point at its
//!   cell, and on the last point's cell finishes. The status line says where it stands
//!   (`cursor`) and each point Enter places (`placed`), as the web's live region does.
//! - With `selects` the zones' names are a list of one tab stop, on the zone the arrows last
//!   reached, else the picked one, else the first: the arrows move to the next name (Down, Right)
//!   or the one before (Up, Left) in the order the zones are given, stopping at the ends, Home and
//!   End to the first and the last, and Enter or Space picks the zone or lets the picked one go.
//!   Keyboard focus on a name is `focus-ring-start` and `focus-ring-end` in the focus ring's flat
//!   color in the columns beside its chip, the chip in reverse video without color; the status
//!   line says the list's name and the zone's.
//! - An arrow moves a corner to the next cell's middle, or a hundredth of the picture where that is
//!   farther. The larger step, five hundredths or the fifth cell's middle where that is farther, is
//!   Shift with an arrow where the terminal reports it ([`KeyPress::shift`]), and PageUp, PageDown,
//!   Home and End up, down, left and right, which reach every terminal (index.json's cell rules).
//!   The status line says a focused handle's `point` words and the drawing layer's `drawing` words.

use crate::detections::Share;
use crate::glyphs::Charset;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::map::{self, ChipPaint, Pen};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// A point of a picture, in shares of its width and height from its top left corner.
pub type PicturePoint = (f64, f64);

/// What a zone is: a closed shape, or a tripwire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZoneKind {
    /// A closed shape through three points or more.
    #[default]
    Region,
    /// A line through two points or more.
    Line,
}

impl ZoneKind {
    /// How many points a drawn zone of this kind needs.
    pub fn least_points(self) -> usize {
        match self {
            ZoneKind::Region => 3,
            ZoneKind::Line => 2,
        }
    }
}

/// How a zone stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZoneTone {
    #[default]
    Primary,
    Warning,
    Critical,
}

impl ZoneTone {
    /// The tone's name: its variant in the part's paints and its color token.
    pub fn name(self) -> &'static str {
        match self {
            ZoneTone::Primary => "primary",
            ZoneTone::Warning => "warning",
            ZoneTone::Critical => "critical",
        }
    }
}

/// One part of a picture a finder watches.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureZone {
    pub id: String,
    pub name: String,
    pub kind: ZoneKind,
    pub points: Vec<PicturePoint>,
    pub tone: ZoneTone,
}

impl PictureZone {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: ZoneKind,
        points: impl IntoIterator<Item = PicturePoint>,
    ) -> PictureZone {
        PictureZone {
            id: id.into(),
            name: name.into(),
            kind,
            points: points.into_iter().collect(),
            tone: ZoneTone::Primary,
        }
    }

    pub fn tone(mut self, tone: ZoneTone) -> Self {
        self.tone = tone;
        self
    }
}

/// The part's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureZonesWords {
    pub zones: String,
    /// A corner's handle: `{place}` and `{zone}` are put in.
    pub point: String,
    pub drawing: String,
    /// Where the drawing cursor stands, in whole percent: `{across}` and `{down}` are put in.
    pub cursor: String,
    /// Said once Enter places a point at the cursor: `{place}` is put in.
    pub placed: String,
}

impl Default for PictureZonesWords {
    fn default() -> PictureZonesWords {
        PictureZonesWords {
            zones: "Zones".into(),
            point: "Point {place} of {zone}".into(),
            drawing: "Click or press Enter to add points; Enter on the last point finishes".into(),
            cursor: "Cursor at {across}% across, {down}% down".into(),
            placed: "Point {place} placed".into(),
        }
    }
}

impl PictureZonesWords {
    /// A word by its message id (`pictureZones.zones`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "pictureZones.zones" => &self.zones,
            "pictureZones.point" => &self.point,
            "pictureZones.drawing" => &self.drawing,
            "pictureZones.cursor" => &self.cursor,
            "pictureZones.placed" => &self.placed,
            _ => return None,
        })
    }

    /// A corner's name: `Point 2 of Quay`.
    pub fn point(&self, zone: &str, place: usize) -> String {
        self.point
            .replace("{place}", &place.to_string())
            .replace("{zone}", zone)
    }

    /// The cursor's place, in whole percent: `Cursor at 50% across, 50% down`.
    pub fn cursor(&self, across: i64, down: i64) -> String {
        self.cursor
            .replace("{across}", &across.to_string())
            .replace("{down}", &down.to_string())
    }

    /// A point placed: `Point 2 placed`.
    pub fn placed(&self, place: usize) -> String {
        self.placed.replace("{place}", &place.to_string())
    }
}

/// Where keyboard focus is in the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZonesFocus {
    /// The zones' names, a list of one tab stop (with `selects`).
    List,
    /// A corner of the picked zone, by its place in its points.
    Handle(usize),
    /// The drawing layer.
    Draw,
}

/// Where the drawing cursor starts: the middle of the picture.
const MIDDLE: PicturePoint = (0.5, 0.5);

/// The focus, the points drawn so far, the drawing cursor, a handle held by the pointer, and where
/// the last frame drew the picture.
#[derive(Debug, Clone, Default)]
pub struct PictureZonesState {
    pub focus: Option<ZonesFocus>,
    /// Focus came from the keyboard: the ring shows.
    pub keyboard: bool,
    /// The points of the zone being drawn.
    pub drawn: Vec<PicturePoint>,
    /// The zone the list's arrows last reached, by id.
    current: Option<String>,
    cursor: Option<PicturePoint>,
    /// The `draw` the part last met, once it has met one: a new one starts the drawing afresh.
    seen: Option<Option<ZoneKind>>,
    said: Option<String>,
    dragging: Option<usize>,
    area: Rect,
}

impl PictureZonesState {
    /// Focus on a stop from the keyboard.
    pub fn focused(mut self, focus: ZonesFocus) -> Self {
        self.focus = Some(focus);
        self.keyboard = true;
        self
    }

    /// Points already drawn.
    pub fn drawing(mut self, points: impl IntoIterator<Item = PicturePoint>) -> Self {
        self.drawn = points.into_iter().collect();
        self
    }

    /// The handle held by the pointer, if one is.
    pub fn dragging(&self) -> Option<usize> {
        self.dragging
    }

    /// Where the drawing cursor stands, in shares of the picture: the middle at the start.
    pub fn cursor(&self) -> PicturePoint {
        self.cursor.unwrap_or(MIDDLE)
    }

    /// The drawing cursor at `at`.
    pub fn cursor_at(mut self, at: PicturePoint) -> Self {
        self.cursor = Some((at.0.clamp(0.0, 1.0), at.1.clamp(0.0, 1.0)));
        self
    }

    /// The zone the list's focus stands on, by id: for a picture of it.
    pub fn current(mut self, id: impl Into<String>) -> Self {
        self.current = Some(id.into());
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq)]
pub enum PictureZonesEvent {
    Ignored,
    /// Focus moved, or the drawing was set aside without enough points.
    Moved,
    /// Pick this zone, or let the picked one go (`onSelect` with nothing).
    Select(Option<String>),
    /// Every zone, the picked one's corner moved (`onZonesChange`).
    ZonesChange(Vec<PictureZone>),
    /// A point was added to the zone being drawn (in the state's `drawn`), by a press or by Enter
    /// at the cursor.
    Point(PicturePoint),
    /// A drawn zone's points, once it has enough (`onDrawn`).
    Drawn(Vec<PicturePoint>),
    /// Drawing was given up (`onDrawCancel`).
    DrawCancel,
}

/// The zones over a picture. Build it each frame and draw it over the picture's cells.
#[derive(Debug, Clone)]
pub struct PictureZones<'a> {
    look: &'a Look,
    zones: &'a [PictureZone],
    selected: Option<String>,
    selects: bool,
    changes: bool,
    draw: Option<ZoneKind>,
    picture: bool,
    view: Share,
    words: PictureZonesWords,
}

/// A hundredth of the picture: the least an arrow moves a corner.
const NUDGE: f64 = 0.01;
/// The larger step, in hundredths and in cells: five of either, whichever is farther.
const LARGER: f64 = 5.0;

impl<'a> PictureZones<'a> {
    pub fn new(look: &'a Look, zones: &'a [PictureZone]) -> PictureZones<'a> {
        PictureZones {
            look,
            zones,
            selected: None,
            selects: false,
            changes: false,
            draw: None,
            picture: true,
            view: Share::WHOLE,
            words: PictureZonesWords::default(),
        }
    }

    /// The zone picked: heavier, its corners handles with [`PictureZones::changes`].
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Each zone is pressable (`onSelect`).
    pub fn selects(mut self, on: bool) -> Self {
        self.selects = on;
        self
    }

    /// The picked zone's corners are handles (`onZonesChange`).
    pub fn changes(mut self, on: bool) -> Self {
        self.changes = on;
        self
    }

    /// A new zone of this kind is drawn point by point (`draw`).
    pub fn draws(mut self, kind: Option<ZoneKind>) -> Self {
        self.draw = kind;
        self
    }

    /// Whether the app draws a picture under the zones (on by default). Off, the area is
    /// `terminal`'s ground and a region's fill is laid.
    pub fn picture(mut self, on: bool) -> Self {
        self.picture = on;
        self
    }

    /// The part of the picture its cells show (a followed view): the zones move with it.
    pub fn view(mut self, view: Share) -> Self {
        self.view = view;
        self
    }

    pub fn words(mut self, words: PictureZonesWords) -> Self {
        self.words = words;
        self
    }

    /// A `draw` other than the one the state last met starts the drawing afresh, as sokkel-ui's
    /// does: the points drawn so far go and the cursor returns to the middle. The first `draw` the
    /// state meets keeps what it was given.
    fn meet(&self, state: &mut PictureZonesState) {
        match state.seen {
            Some(seen) if seen == self.draw => {}
            Some(_) => {
                state.seen = Some(self.draw);
                state.drawn.clear();
                state.cursor = None;
            }
            None => state.seen = Some(self.draw),
        }
    }

    fn picked(&self) -> Option<(usize, &PictureZone)> {
        let id = self.selected.as_deref()?;
        self.zones.iter().enumerate().find(|(_, z)| z.id == id)
    }

    /// The picked zone's corners are handles: with `changes`, and not while drawing.
    fn handles_on(&self) -> Option<&PictureZone> {
        if !self.changes || self.draw.is_some() {
            return None;
        }
        self.picked().map(|(_, z)| z)
    }

    /// A point in columns and rows of a picture drawn at `area`; one inside the picture is kept
    /// inside its last cell.
    fn place(&self, area: Rect, p: PicturePoint) -> (f64, f64) {
        let v = self.view;
        let one = |s: f64, origin: f64, size: f64, at: u16, cells: u16| {
            let share = (s - origin) / size.max(f64::EPSILON);
            let c = at as f64 + share * cells as f64;
            if (0.0..=1.0).contains(&share) {
                c.min(at as f64 + cells as f64 - 1e-6)
            } else {
                c
            }
        };
        (
            one(p.0, v.x, v.w, area.x, area.width),
            one(p.1, v.y, v.h, area.y, area.height),
        )
    }

    fn cell(&self, area: Rect, p: PicturePoint) -> Option<Position> {
        let (x, y) = self.place(area, p);
        let inside = x >= area.x as f64 && y >= area.y as f64 && x < area.right() as f64 && y < area.bottom() as f64;
        inside.then(|| Position::new(x.floor() as u16, y.floor() as u16))
    }

    /// The share of the picture at the middle of the cell `at`.
    fn share_at(&self, area: Rect, at: Position) -> PicturePoint {
        let v = self.view;
        let x = v.x + ((at.x.saturating_sub(area.x)) as f64 + 0.5) / area.width.max(1) as f64 * v.w;
        let y = v.y + ((at.y.saturating_sub(area.y)) as f64 + 0.5) / area.height.max(1) as f64 * v.h;
        (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
    }

    /// The cells of the picked zone's handles in a picture drawn at `area`, by corner.
    pub fn handle_cells(&self, area: Rect) -> Vec<(usize, Position)> {
        let Some(z) = self.handles_on() else {
            return Vec::new();
        };
        z.points
            .iter()
            .enumerate()
            .filter_map(|(k, p)| Some((k, self.cell(area, *p)?)))
            .collect()
    }

    /// Whether the zones' names are a list of one tab stop: with `selects`, while not drawing.
    fn listed(&self) -> bool {
        self.selects && self.draw.is_none() && !self.zones.is_empty()
    }

    /// The zone the list's focus stands on: the one the arrows last reached, else the picked one,
    /// else the first.
    fn current(&self, state: &PictureZonesState) -> Option<usize> {
        let by_id = |id: Option<&str>| self.zones.iter().position(|z| Some(z.id.as_str()) == id);
        by_id(state.current.as_deref())
            .or_else(|| by_id(self.selected.as_deref()))
            .or((!self.zones.is_empty()).then_some(0))
    }

    /// What the status line says while a stop has focus: the list's name and the current zone's, a
    /// handle's `point` words, or the drawing layer's `drawing` words until the cursor moves or a
    /// point is placed, then where the cursor stands or the point placed.
    pub fn tip(&self, state: &PictureZonesState) -> Option<String> {
        match state.focus? {
            ZonesFocus::List => {
                let z = &self.zones[self.current(state).filter(|_| self.listed())?];
                Some(format!("{}: {}", self.words.zones, z.name))
            }
            ZonesFocus::Draw => self
                .draw
                .map(|_| state.said.clone().unwrap_or_else(|| self.words.drawing.clone())),
            ZonesFocus::Handle(k) => {
                let z = self.handles_on()?;
                (k < z.points.len()).then(|| self.words.point(&z.name, k + 1))
            }
        }
    }

    /// The zones' tab stops: the names' list (with `selects`) and the picked zone's handles, or
    /// the drawing layer.
    fn stops(&self) -> Vec<ZonesFocus> {
        if self.draw.is_some() {
            return vec![ZonesFocus::Draw];
        }
        let mut out = Vec::new();
        if self.listed() {
            out.push(ZonesFocus::List);
        }
        if let Some(z) = self.handles_on() {
            out.extend((0..z.points.len()).map(ZonesFocus::Handle));
        }
        out
    }

    /// The cursor moved `across` and `down` cells, kept inside the picture: the middle of the cell
    /// it lands in. Before the picture is drawn a cell is a hundredth.
    fn cursor_moved(&self, state: &PictureZonesState, across: i32, down: i32) -> PicturePoint {
        let (area, now) = (state.area, state.cursor());
        if area.is_empty() {
            let at = |s: f64, by: i32| (s + by as f64 * NUDGE).clamp(0.0, 1.0);
            return (at(now.0, across), at(now.1, down));
        }
        let here = self
            .cell(area, now)
            .unwrap_or(Position::new(area.x + area.width / 2, area.y + area.height / 2));
        let to = |c: u16, by: i32, lo: u16, hi: u16| (c as i32 + by).clamp(lo as i32, hi as i32 - 1) as u16;
        let cell = Position::new(
            to(here.x, across, area.x, area.right()),
            to(here.y, down, area.y, area.bottom()),
        );
        self.share_at(area, cell)
    }

    /// Whether two points stand in one cell of the picture drawn last (near as a double press
    /// puts two, before it is drawn).
    fn same_cell(&self, state: &PictureZonesState, a: PicturePoint, b: PicturePoint) -> bool {
        if state.area.is_empty() {
            (a.0 - b.0).hypot(a.1 - b.1) <= 0.005
        } else {
            self.cell(state.area, a) == self.cell(state.area, b)
        }
    }

    fn moved(&self, k: usize, to: PicturePoint) -> PictureZonesEvent {
        let Some((at, _)) = self.picked() else {
            return PictureZonesEvent::Ignored;
        };
        let mut zones = self.zones.to_vec();
        if let Some(p) = zones[at].points.get_mut(k) {
            *p = to;
        }
        PictureZonesEvent::ZonesChange(zones)
    }

    /// One step from `s`, `by` cells and hundredths: to the middle of the cell `by` away, or `by`
    /// hundredths where that is farther; kept inside the picture.
    fn step(s: f64, origin: f64, size: f64, cells: u16, by: f64) -> f64 {
        let cell = size / cells.max(1) as f64;
        let here = ((s - origin) / cell).floor();
        let next = origin + (here + by + 0.5) * cell;
        let nudge = s + by * NUDGE;
        let to = if by < 0.0 { next.min(nudge) } else { next.max(nudge) };
        to.clamp(0.0, 1.0)
    }

    /// Hands back the drawn points when there are enough, and clears them.
    fn finish(&self, state: &mut PictureZonesState) -> PictureZonesEvent {
        let area = state.area;
        let mut kept: Vec<PicturePoint> = Vec::new();
        for p in state.drawn.drain(..) {
            let same = kept.last().is_some_and(|l| {
                if area.is_empty() {
                    (l.0 - p.0).hypot(l.1 - p.1) <= 0.005
                } else {
                    self.cell(area, *l) == self.cell(area, p)
                }
            });
            if !same {
                kept.push(p);
            }
        }
        match self.draw {
            Some(kind) if kept.len() >= kind.least_points() => PictureZonesEvent::Drawn(kept),
            _ => PictureZonesEvent::Moved,
        }
    }

    /// A key. Tab and Shift+Tab move along the names' list, the handles or to the drawing layer
    /// (past them it is the app's). In the list the arrows move between the names, Home and End to
    /// the ends, and Enter or Space picks. An arrow moves a focused handle's corner a cell, and
    /// Shift with an arrow, PageUp, PageDown, Home and End the larger step. Drawing, the same keys
    /// move the cursor, Enter places a point at it (on the last point's cell, finishes) and Escape
    /// gives it up.
    pub fn handle(&self, state: &mut PictureZonesState, key: KeyPress) -> PictureZonesEvent {
        self.meet(state);
        if key.ctrl || key.alt {
            return PictureZonesEvent::Ignored;
        }
        let stops = self.stops();
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let now = state.focus.and_then(|f| stops.iter().position(|s| *s == f));
            let next = match (now, key.is(Key::Tab)) {
                (None, true) => Some(0),
                (None, false) => stops.len().checked_sub(1),
                (Some(k), true) => k.checked_add(1),
                (Some(k), false) => k.checked_sub(1),
            };
            return match next.and_then(|n| stops.get(n)) {
                Some(&s) => {
                    state.focus = Some(s);
                    state.keyboard = true;
                    PictureZonesEvent::Moved
                }
                None => {
                    state.focus = None;
                    PictureZonesEvent::Ignored
                }
            };
        }
        match state.focus.filter(|f| stops.contains(f)) {
            Some(ZonesFocus::List) => {
                let Some(at) = self.current(state) else {
                    return PictureZonesEvent::Ignored;
                };
                let last = self.zones.len() - 1;
                let to = match key.key {
                    Key::Down | Key::Right => (at + 1).min(last),
                    Key::Up | Key::Left => at.saturating_sub(1),
                    Key::Home => 0,
                    Key::End => last,
                    _ if key.is_press() => {
                        let z = &self.zones[at];
                        let picked = self.selected.as_deref() == Some(z.id.as_str());
                        return PictureZonesEvent::Select((!picked).then(|| z.id.clone()));
                    }
                    _ => return PictureZonesEvent::Ignored,
                };
                state.current = Some(self.zones[to].id.clone());
                state.keyboard = true;
                PictureZonesEvent::Moved
            }
            Some(ZonesFocus::Draw) if key.is(Key::Enter) => {
                let at = state.cursor();
                if state.drawn.last().is_some_and(|l| self.same_cell(state, *l, at)) {
                    state.said = None;
                    return self.finish(state);
                }
                state.drawn.push(at);
                state.said = Some(self.words.placed(state.drawn.len()));
                PictureZonesEvent::Point(at)
            }
            Some(ZonesFocus::Draw) if key.is(Key::Escape) => {
                state.drawn.clear();
                state.said = None;
                PictureZonesEvent::DrawCancel
            }
            Some(ZonesFocus::Draw) => {
                let n = if key.shift { LARGER as i32 } else { 1 };
                let five = LARGER as i32;
                let (across, down) = match key.key {
                    Key::Left => (-n, 0),
                    Key::Right => (n, 0),
                    Key::Up => (0, -n),
                    Key::Down => (0, n),
                    Key::Home => (-five, 0),
                    Key::End => (five, 0),
                    Key::PageUp => (0, -five),
                    Key::PageDown => (0, five),
                    _ => return PictureZonesEvent::Ignored,
                };
                let to = self.cursor_moved(state, across, down);
                state.cursor = Some(to);
                state.said = Some(
                    self.words
                        .cursor((to.0 * 100.0).round() as i64, (to.1 * 100.0).round() as i64),
                );
                PictureZonesEvent::Moved
            }
            Some(ZonesFocus::Handle(k)) => {
                let Some(z) = self.handles_on() else {
                    return PictureZonesEvent::Ignored;
                };
                let Some(&(x, y)) = z.points.get(k) else {
                    return PictureZonesEvent::Ignored;
                };
                let (a, v) = (state.area, self.view);
                let w = if a.width == 0 { 100 } else { a.width };
                let h = if a.height == 0 { 100 } else { a.height };
                let n = if key.shift { LARGER } else { 1.0 };
                let to = match key.key {
                    Key::Left => (Self::step(x, v.x, v.w, w, -n), y),
                    Key::Right => (Self::step(x, v.x, v.w, w, n), y),
                    Key::Up => (x, Self::step(y, v.y, v.h, h, -n)),
                    Key::Down => (x, Self::step(y, v.y, v.h, h, n)),
                    Key::Home => (Self::step(x, v.x, v.w, w, -LARGER), y),
                    Key::End => (Self::step(x, v.x, v.w, w, LARGER), y),
                    Key::PageUp => (x, Self::step(y, v.y, v.h, h, -LARGER)),
                    Key::PageDown => (x, Self::step(y, v.y, v.h, h, LARGER)),
                    _ => return PictureZonesEvent::Ignored,
                };
                self.moved(k, to)
            }
            _ => PictureZonesEvent::Ignored,
        }
    }

    /// The zone under `at`: the last given whose line passes the cell, or whose inside or edge
    /// holds it.
    pub fn hit(&self, area: Rect, at: Position) -> Option<&PictureZone> {
        if !area.contains(at) {
            return None;
        }
        let mid = (at.x as f64 + 0.5, at.y as f64 + 0.5);
        self.zones.iter().rev().find(|z| {
            let mut pts: Vec<(f64, f64)> = z.points.iter().map(|p| self.place(area, *p)).collect();
            if z.kind == ZoneKind::Region {
                if map::inside(&pts, mid) {
                    return true;
                }
                if let Some(&first) = pts.first() {
                    pts.push(first);
                }
            }
            map::passes(&pts, at)
        })
    }

    /// The pointer. Drawing, a press adds a point at its cell's middle (a press on the last
    /// point's cell finishes); a press on a handle holds it and a drag moves its corner; else a
    /// press on a zone picks it, or lets the picked one go.
    pub fn pointer(&self, state: &mut PictureZonesState, p: Pointer) -> PictureZonesEvent {
        self.meet(state);
        let area = state.area;
        match p.kind {
            PointerKind::Press if self.draw.is_some() => {
                if !area.contains(p.at) {
                    return PictureZonesEvent::Ignored;
                }
                state.focus = Some(ZonesFocus::Draw);
                state.keyboard = false;
                state.said = None;
                let at = self.share_at(area, p.at);
                state.cursor = Some(at);
                if state.drawn.last().is_some_and(|l| self.cell(area, *l) == Some(p.at)) {
                    return self.finish(state);
                }
                state.drawn.push(at);
                PictureZonesEvent::Point(at)
            }
            PointerKind::Press => {
                if let Some(&(k, _)) = self.handle_cells(area).iter().rev().find(|(_, c)| *c == p.at) {
                    state.dragging = Some(k);
                    state.focus = Some(ZonesFocus::Handle(k));
                    state.keyboard = false;
                    return PictureZonesEvent::Moved;
                }
                if !self.selects {
                    return PictureZonesEvent::Ignored;
                }
                match self.hit(area, p.at) {
                    Some(z) if self.selected.as_deref() == Some(z.id.as_str()) => PictureZonesEvent::Select(None),
                    Some(z) => PictureZonesEvent::Select(Some(z.id.clone())),
                    None => PictureZonesEvent::Ignored,
                }
            }
            PointerKind::Drag => match state.dragging {
                Some(k) if self.handles_on().is_some() => {
                    let at = Position::new(
                        p.at.x.clamp(area.x, area.right().saturating_sub(1)),
                        p.at.y.clamp(area.y, area.bottom().saturating_sub(1)),
                    );
                    self.moved(k, self.share_at(area, at))
                }
                _ => PictureZonesEvent::Ignored,
            },
            PointerKind::Release if state.dragging.is_some() => {
                state.dragging = None;
                PictureZonesEvent::Moved
            }
            _ => PictureZonesEvent::Ignored,
        }
    }

    /// A zone's tone's paint, rest or picked (`picture-zones.<tone>.<state>.container`).
    fn container(tone: ZoneTone, picked: bool) -> String {
        let state = if picked { "selected" } else { "rest" };
        format!("picture-zones.{}.{state}.container", tone.name())
    }

    /// A zone's edge: its tone's paint's edge.
    fn tone(&self, tone: ZoneTone, picked: bool) -> Rgba {
        self.look
            .paint(&Self::container(tone, picked), "edge")
            .unwrap_or_else(|| self.look.color(tone.name()))
    }

    /// The zones in drawing order: the picked one last, over the rest.
    fn order(&self) -> Vec<&PictureZone> {
        let mut out: Vec<&PictureZone> = self.zones.iter().collect();
        if let Some(p) = out.iter().position(|z| Some(z.id.as_str()) == self.selected.as_deref()) {
            let z = out.remove(p);
            out.push(z);
        }
        out
    }
}

impl StatefulWidget for &PictureZones<'_> {
    type State = PictureZonesState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut PictureZonesState) {
        let area = area.intersection(buf.area);
        state.area = area;
        self.meet(state);
        if area.width < 2 || area.height < 2 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        if !self.picture {
            buf.set_style(area, Style::new().bg(look.token("terminal")));
            for p in area.positions() {
                buf[(p.x, p.y)].set_symbol(" ");
            }
        }
        let order = self.order();
        let picked = |z: &PictureZone| self.selected.as_deref() == Some(z.id.as_str());
        let outline = |z: &PictureZone| -> Vec<(f64, f64)> {
            let mut pts: Vec<(f64, f64)> = z.points.iter().map(|p| self.place(area, *p)).collect();
            if z.kind == ZoneKind::Region
                && let Some(&first) = pts.first()
            {
                pts.push(first);
            }
            pts
        };

        // A region's fill: its tone's flat ground, rest or picked, where no picture is drawn.
        if !self.picture && map::grounds(look) {
            for z in &order {
                if z.kind != ZoneKind::Region {
                    continue;
                }
                if let Some(fill) = look.paint(&PictureZones::container(z.tone, picked(z)), "ground") {
                    for c in map::cells_inside(&[outline(z)], area) {
                        buf[(c.x, c.y)].set_bg(t(fill));
                    }
                }
            }
        }

        // The markers drawn last, and the cells words keep off: a handle with its ring's columns.
        let handles = self.handle_cells(area);
        let drawing = self.draw.is_some();
        let points: Vec<Position> = if drawing {
            state.drawn.iter().filter_map(|p| self.cell(area, *p)).collect()
        } else {
            Vec::new()
        };
        let mut keep_off: Vec<Rect> = handles
            .iter()
            .map(|(_, c)| Rect::new(c.x.saturating_sub(1), c.y, 3, 1))
            .chain(points.iter().map(|c| Rect::new(c.x, c.y, 1, 1)))
            .collect();
        let hits = |r: Rect, keep: &[Rect]| keep.iter().any(|k| k.intersects(r));

        let name_key = "picture-zones.base.rest.name";
        let chip_paint = ChipPaint {
            ground: look.paint(name_key, "ground").unwrap_or_else(|| look.color("terminal")),
            ink: look
                .paint(name_key, "ink")
                .unwrap_or_else(|| look.color("terminal-foreground")),
            ring: None,
            role: TextRole::Help,
        };
        let chip_at = |x: u16, y: u16, words: &str| -> Rect {
            let w = (text::width(words) as u16 + 2).min(area.width);
            let x = x.min(area.right() - w);
            Rect::new(x, y, w, 1)
        };

        // The drawing hint: on the row above the foot, a column in (the focus ring takes the outer
        // cells); on the row under the top where points stand on it.
        if drawing && area.height >= 4 && area.width >= 5 {
            let words = &self.words.drawing;
            let w = (text::width(words) as u16 + 2).min(area.width - 2);
            let low = Rect::new(area.x + 1, area.bottom() - 2, w, 1);
            let high = Rect::new(area.x + 1, area.y + 1, w, 1);
            let r = if hits(low, &keep_off) && !hits(high, &keep_off) {
                high
            } else {
                low
            };
            map::chip(look, buf, r, words, &chip_paint);
            keep_off.push(r);
        }

        // Names: the picked first, then the later given; each on the row above its first point or
        // under it, or left out.
        let mut placed: Vec<Rect> = Vec::new();
        let list_focus = state.keyboard && state.focus == Some(ZonesFocus::List) && self.listed();
        let current = self.current(state).map(|k| self.zones[k].id.as_str());
        let mut focused_name: Option<Rect> = None;
        for z in order.iter().rev() {
            let Some(first) = z.points.first().and_then(|p| self.cell(area, *p)) else {
                continue;
            };
            let mut rows = Vec::new();
            if first.y > area.y {
                rows.push(first.y - 1);
            }
            if first.y + 1 < area.bottom() {
                rows.push(first.y + 1);
            }
            let spot = rows
                .into_iter()
                .map(|y| chip_at(first.x, y, &z.name))
                .find(|r| r.width >= 3 && !hits(*r, &keep_off) && !placed.iter().any(|p| map::crowds(*p, *r)));
            if let Some(r) = spot {
                map::chip(look, buf, r, &z.name, &chip_paint);
                placed.push(r);
                if list_focus && current == Some(z.id.as_str()) {
                    focused_name = Some(r);
                }
            }
        }

        let ring = look
            .ring("picture-zones.base.focus.handle", "ring")
            .unwrap_or_else(|| look.color("ring"));

        // The drawing layer's focus: a square box round the picture's outer cells, off the words.
        if drawing && state.keyboard && state.focus == Some(ZonesFocus::Draw) {
            let b = if look.charset() == Charset::Ascii {
                &g.box_ascii
            } else {
                &g.box_square
            };
            let (x0, y0, x1, y1) = (area.x, area.y, area.right() - 1, area.bottom() - 1);
            let mut put = |x: u16, y: u16, s: &str| {
                if !map::holds_words(buf, Position::new(x, y)) {
                    buf[(x, y)].set_symbol(s).set_fg(t(ring));
                }
            };
            for x in x0 + 1..x1 {
                put(x, y0, b.across);
                put(x, y1, b.across);
            }
            for y in y0 + 1..y1 {
                put(x0, y, b.down);
                put(x1, y, b.down);
            }
            put(x0, y0, b.top_start);
            put(x1, y0, b.top_end);
            put(x0, y1, b.bottom_start);
            put(x1, y1, b.bottom_end);
        }

        // The outlines and lines, the picked one last and heavier; a line dashed at rest.
        for z in &order {
            let on = picked(z);
            let pen = if on { Pen::Heavy } else { Pen::Light };
            let dashed = z.kind == ZoneKind::Line && !on;
            map::stroke(look, buf, area, &outline(z), pen, self.tone(z.tone, on), dashed);
        }

        // The path drawn so far, its points, and the handles.
        let primary = look.color("primary");
        if drawing {
            let pts: Vec<(f64, f64)> = state.drawn.iter().map(|p| self.place(area, *p)).collect();
            map::stroke(look, buf, area, &pts, Pen::Light, primary, true);
            for c in &points {
                buf[(c.x, c.y)].set_symbol(g.status_dot).set_fg(t(primary));
            }
        }
        // The drawing cursor: a cell in reverse video.
        if drawing && let Some(c) = self.cell(area, state.cursor()) {
            buf[(c.x, c.y)].modifier.insert(Modifier::REVERSED);
        }
        // Keyboard focus on a name: the ring's glyphs beside its chip, the chip reversed without
        // color.
        if let Some(r) = focused_name {
            if look.depth() == Depth::None {
                for x in r.x..r.right() {
                    buf[(x, r.y)].modifier.insert(Modifier::REVERSED);
                }
            } else {
                if r.x > area.x {
                    buf[(r.x - 1, r.y)].set_symbol(g.ring_start).set_fg(t(ring));
                }
                if r.right() < area.right() {
                    buf[(r.right(), r.y)].set_symbol(g.ring_end).set_fg(t(ring));
                }
            }
        }
        let handle_key = "picture-zones.base.rest.handle";
        let dot = look
            .paint(handle_key, "ground")
            .unwrap_or_else(|| look.color("terminal-foreground"));
        let rim = look.paint(handle_key, "edge").unwrap_or_else(|| look.color("terminal"));
        for (k, c) in &handles {
            buf[(c.x, c.y)].set_symbol(g.status_dot).set_fg(t(dot)).set_bg(t(rim));
            if state.keyboard && state.focus == Some(ZonesFocus::Handle(*k)) {
                if c.x > area.x {
                    buf[(c.x - 1, c.y)].set_symbol(g.ring_start).set_fg(t(ring));
                }
                if c.x + 1 < area.right() {
                    buf[(c.x + 1, c.y)].set_symbol(g.ring_end).set_fg(t(ring));
                }
            }
        }
    }
}
