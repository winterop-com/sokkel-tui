//! The map's controls, from sokkel-design `parts/map-compass`, `parts/map-coordinates`,
//! `parts/map-follow`, `parts/map-go-to` and `parts/map-ruler`.
//!
//! They are ordinary parts standing in a corner of the app's map ([`Corner::place`]), drawn whole
//! on their own grounds. None of these specs has a `cells` note yet; this is sokkel-tui's reading
//! (proposal c17):
//!
//! - A map button (the compass, the ruler's button) is a one-row control three columns wide, its
//!   glyph between the edge's two glyphs (`▏↑▕`), on its paint's ground; keyboard focus the ring
//!   in the cell beside each end, as a button's. The compass's needle is one of eight arrows in
//!   `critical`, turned against the bearing; the ruler's glyph its ruler.
//! - A chip on the map (the coordinates, the follow banner, the ruler's measure) is one row on its
//!   container's flat ground, padded a column each side (8 px and 6 px round to one); its 1 px ring
//!   is the edge of a one-row control in those pad cells, in the ring's flat color.
//! - The scale bar is `└──┘` in the scale's rule, as many columns as its round length takes, at
//!   most 96 px (11 columns), its words after it; the position at least 176 px (21 columns) wide.
//! - The go-to card is one row: a column of padding, the field's control with its edge, a column,
//!   the Go icon button, a column of padding; while what it holds is no position, a second row
//!   says so in `critical-ink`. The card's 1 px ring is left out beside the field's own edge.
//! - The ruler's line is the great circle stepped through cells in light box lines, dashed (two
//!   cells of three), in the line's ink, each end a `status-dot`; its chip on the row above the
//!   line's middle (8 px lifts it a row).

use crate::button::{Button, ButtonVariant};
use crate::cells::cols;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::map::{
    self, ChipPaint, Corner, LonLat, MapView, Pen, Unit, bearing_words, distance_words, round_distance_words,
};
use crate::text::{self, TextRole};
use crate::text_field::{FieldEvent, FieldFocus, FieldState, TextField};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// A map button: three columns, the glyph between its edge, on its ground; focus the ring beside
/// each end.
pub(crate) fn map_button(look: &Look, buf: &mut Buffer, r: Rect, key: &str, glyph: &str, ink: Rgba, focused: bool) {
    let r = r.intersection(buf.area);
    if r.width < 3 || r.height == 0 {
        return;
    }
    let g = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let bare = look.depth() == Depth::None;
    let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("card"));
    let edge = look.paint(key, "edge").unwrap_or(ground);
    let st = Style::new().bg(t(ground));
    let (a, b) = if bare {
        (g.bare_start, g.bare_end)
    } else {
        (g.edge_start, g.edge_end)
    };
    buf[(r.x, r.y)].set_symbol(a).set_style(st.fg(t(edge)));
    let mut face = st.fg(t(ink));
    if bare && focused {
        face = face.add_modifier(Modifier::REVERSED);
    }
    buf[(r.x + 1, r.y)].set_symbol(glyph).set_style(face);
    buf[(r.x + 2, r.y)].set_symbol(b).set_style(st.fg(t(edge)));
    if focused && !bare {
        let ring = look.color("ring");
        let whole = buf.area;
        if r.x > whole.x {
            buf[(r.x - 1, r.y)].set_symbol(g.ring_start).set_fg(t(ring));
        }
        if r.x + 3 < whole.right() {
            buf[(r.x + 3, r.y)].set_symbol(g.ring_end).set_fg(t(ring));
        }
    }
}

/// A map button that stays pressed (a layer's toggle, the area tool's button), drawn in `key`'s
/// paint for its state. Without color, pressed is its face in reverse video, as a segmented's
/// chosen option is, and keyboard focus the ring's typed glyphs beside it, so the two stay apart.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pressed_button(
    look: &Look,
    buf: &mut Buffer,
    r: Rect,
    key: &str,
    glyph: &str,
    ink: Rgba,
    focused: bool,
    pressed: bool,
) {
    let bare = look.depth() == Depth::None;
    map_button(look, buf, r, key, glyph, ink, focused && !bare);
    let r = r.intersection(buf.area);
    if !bare || r.width < 3 || r.height == 0 {
        return;
    }
    if pressed {
        buf[(r.x + 1, r.y)].modifier.insert(Modifier::REVERSED);
    }
    if focused {
        let g = look.glyphs();
        if r.x > buf.area.x {
            buf[(r.x - 1, r.y)].set_symbol(g.ring_start);
        }
        if r.x + 3 < buf.area.right() {
            buf[(r.x + 3, r.y)].set_symbol(g.ring_end);
        }
    }
}

/// A map button's width: its glyph and its edge.
pub(crate) const BUTTON_W: u16 = 3;

/// The compass's words, with the spec's English default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompassWords {
    /// `{bearing}` written in (`047°`).
    pub reset_north: String,
}

impl Default for CompassWords {
    fn default() -> CompassWords {
        CompassWords {
            reset_north: "Reset to north (bearing {bearing})".into(),
        }
    }
}

/// What the compass asks of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompassEvent {
    /// Turn the map back to north.
    ResetNorth,
}

/// A compass among the map's buttons: its needle points north as the map is turned.
#[derive(Debug, Clone)]
pub struct MapCompass<'a> {
    look: &'a Look,
    bearing: f64,
    corner: Corner,
    focused: bool,
    hovered: bool,
    words: CompassWords,
}

impl<'a> MapCompass<'a> {
    /// `bearing`: how far the map is turned, in degrees clockwise from north; 0 without rotate.
    pub fn new(look: &'a Look, bearing: f64) -> MapCompass<'a> {
        MapCompass {
            look,
            bearing,
            corner: Corner::TopRight,
            focused: false,
            hovered: false,
            words: CompassWords::default(),
        }
    }

    pub fn corner(mut self, corner: Corner) -> Self {
        self.corner = corner;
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

    pub fn words(mut self, words: CompassWords) -> Self {
        self.words = words;
        self
    }

    pub fn width(&self) -> u16 {
        BUTTON_W
    }

    /// Its cells in its corner of `map`, `stack` rows in (under the map's own buttons).
    pub fn area(&self, map: Rect, stack: u16) -> Rect {
        self.corner.place(map, BUTTON_W, 1, stack)
    }

    /// Its name and tooltip: `Reset to north (bearing 047°)`.
    pub fn label(&self) -> String {
        map::map_words(
            self.look,
            &self
                .words
                .reset_north
                .replace("{bearing}", &bearing_words(self.bearing)),
        )
    }

    /// The needle: north on the screen, which is against the map's bearing.
    pub fn needle(&self) -> &'static str {
        self.look.glyphs().arrows[map::octant(-self.bearing)]
    }

    /// What the status line says under focus or the pointer: its tooltip.
    pub fn tip(&self) -> Option<String> {
        (self.focused || self.hovered).then(|| self.label())
    }

    /// Enter or Space while it has focus turns the map back to north.
    pub fn handle(&self, key: KeyPress) -> Option<CompassEvent> {
        (self.focused && key.is_press()).then_some(CompassEvent::ResetNorth)
    }

    /// A press on it, at `area`.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<CompassEvent> {
        (p.kind == PointerKind::Press && area.contains(p.at)).then_some(CompassEvent::ResetNorth)
    }
}

impl Widget for &MapCompass<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let state = if self.hovered { "hover" } else { "rest" };
        let key = format!("map-compass.base.{state}.button");
        let ink = self
            .look
            .paint("map-compass.base.rest.needle", "ink")
            .unwrap_or_else(|| self.look.color("critical"));
        map_button(self.look, buf, area, &key, self.needle(), ink, self.focused);
    }
}

/// How the coordinates write a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CoordinateFormat {
    /// `60.3913° N, 5.3221° E`.
    #[default]
    Decimal,
    /// `60°23′29″ N, 5°19′20″ E`.
    Dms,
}

/// The coordinates' words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatesWords {
    pub label: String,
    pub offscreen: String,
    pub north: String,
    pub south: String,
    pub east: String,
    pub west: String,
}

impl Default for CoordinatesWords {
    fn default() -> CoordinatesWords {
        CoordinatesWords {
            label: "Cursor position".into(),
            offscreen: "Offscreen".into(),
            north: "N".into(),
            south: "S".into(),
            east: "E".into(),
            west: "W".into(),
        }
    }
}

/// Where the pointer is on a map, after a scale bar of a round length.
#[derive(Debug, Clone)]
pub struct MapCoordinates<'a> {
    look: &'a Look,
    view: MapView,
    at: Option<LonLat>,
    corner: Corner,
    format: CoordinateFormat,
    scale: bool,
    unit: Unit,
    written: Option<String>,
    words: CoordinatesWords,
}

impl<'a> MapCoordinates<'a> {
    /// `at`: the pointer's position, or nothing while it is off the map.
    pub fn new(look: &'a Look, view: MapView, at: Option<LonLat>) -> MapCoordinates<'a> {
        MapCoordinates {
            look,
            view,
            at,
            corner: Corner::BottomLeft,
            format: CoordinateFormat::Decimal,
            scale: true,
            unit: Unit::Km,
            written: None,
            words: CoordinatesWords::default(),
        }
    }

    pub fn corner(mut self, corner: Corner) -> Self {
        self.corner = corner;
        self
    }

    pub fn format(mut self, format: CoordinateFormat) -> Self {
        self.format = format;
        self
    }

    pub fn scale(mut self, on: bool) -> Self {
        self.scale = on;
        self
    }

    pub fn unit(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }

    /// The position as the app writes it (`formatPosition`), in place of the format: a reference
    /// system the map does not know.
    pub fn written(mut self, words: impl Into<String>) -> Self {
        self.written = Some(words.into());
        self
    }

    pub fn words(mut self, words: CoordinatesWords) -> Self {
        self.words = words;
        self
    }

    /// The position's words, or `Offscreen`.
    pub fn position_words(&self) -> String {
        let Some(p) = self.at else {
            return self.words.offscreen.clone();
        };
        if let Some(w) = &self.written {
            return w.clone();
        }
        let ns = if p.lat < 0.0 {
            &self.words.south
        } else {
            &self.words.north
        };
        let ew = if p.lon < 0.0 {
            &self.words.west
        } else {
            &self.words.east
        };
        let one = |v: f64, h: &str| match self.format {
            CoordinateFormat::Decimal => format!("{:.4}° {h}", v.abs()),
            CoordinateFormat::Dms => {
                let total = (v.abs() * 3600.0).round() as i64;
                format!("{}°{:02}′{:02}″ {h}", total / 3600, total / 60 % 60, total % 60)
            }
        };
        map::map_words(self.look, &format!("{}, {}", one(p.lat, ns), one(p.lon, ew)))
    }

    /// The scale bar's round length (1, 2 or 5 times a power of ten) that fits in 96 px, and its
    /// columns.
    pub fn scale_bar(&self) -> (f64, u16) {
        let per_col = self.view.meters_per_column().max(1e-6);
        let room = 96.0 * self.view.meters_per_px();
        let mut best = 1.0;
        let mut p = 1.0;
        while p <= room * 10.0 {
            for m in [1.0, 2.0, 5.0] {
                if m * p <= room {
                    best = m * p;
                }
            }
            p *= 10.0;
        }
        (best, ((best / per_col).round() as u16).clamp(2, cols(96.0)))
    }

    fn scale_words(&self) -> String {
        round_distance_words(self.scale_bar().0, self.unit)
    }

    /// Its width: a column of padding each side, the scale and its words, a column, the position.
    pub fn width(&self) -> u16 {
        let pos = (text::width(&self.position_words()) as u16).max(cols(176.0));
        let scale = if self.scale {
            self.scale_bar().1 + 1 + text::width(&self.scale_words()) as u16 + 1
        } else {
            0
        };
        2 + scale + pos
    }

    /// Its cells in its corner of `map`.
    pub fn area(&self, map: Rect) -> Rect {
        self.corner.place(map, self.width(), 1, 0)
    }
}

impl Widget for &MapCoordinates<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let key = "map-coordinates.base.rest.container";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("card"));
        let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("card-foreground"));
        let r = Rect::new(area.x, area.y, area.width, 1);
        map::chip(
            look,
            buf,
            r,
            "",
            &ChipPaint {
                ground,
                ink,
                ring: look.ring(key, "ring"),
                role: TextRole::Body,
            },
        );
        let mut x = r.x + 1;
        let end = r.right() - 1;
        let st = Style::new().bg(t(ground));
        if self.scale {
            let (_, bar) = self.scale_bar();
            let rule = look
                .paint("map-coordinates.base.rest.scale", "rule")
                .unwrap_or_else(|| look.color("foreground"));
            let quiet = look
                .paint("map-coordinates.base.rest.scale", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            let square = if look.charset() == crate::Charset::Ascii {
                &look.glyphs().box_ascii
            } else {
                &look.glyphs().box_square
            };
            for k in 0..bar {
                if x + k >= end {
                    break;
                }
                let g = if k == 0 {
                    square.bottom_start
                } else if k + 1 == bar {
                    square.bottom_end
                } else {
                    square.across
                };
                buf[(x + k, r.y)].set_symbol(g).set_style(st.fg(t(rule)));
            }
            x += bar + 1;
            let words = self.scale_words();
            if x < end {
                buf.set_stringn(
                    x,
                    r.y,
                    &words,
                    (end - x) as usize,
                    TextRole::Help.style(look).bg(t(ground)).fg(t(quiet)),
                );
            }
            x += text::width(&words) as u16 + 1;
        }
        let state = if self.at.is_some() { "rest" } else { "offscreen" };
        let pink = look
            .paint(&format!("map-coordinates.base.{state}.position"), "ink")
            .unwrap_or(ink);
        if x < end {
            let words = text::truncate(&self.position_words(), (end - x) as usize, look.glyphs().ellipsis);
            buf.set_string(x, r.y, words, TextRole::Body.style(look).bg(t(ground)).fg(t(pink)));
        }
    }
}

/// The follow banner's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowWords {
    /// `{name}` written in.
    pub following: String,
    pub release: String,
}

impl Default for FollowWords {
    fn default() -> FollowWords {
        FollowWords {
            following: "Following {name}".into(),
            release: "Stop following".into(),
        }
    }
}

/// What the follow banner asks of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowEvent {
    /// Let it go (`onRelease`), by its button.
    Release,
}

/// Keeps a map centered on one moving thing, and says so in a banner with a button that lets it
/// go. The map is the app's: [`MapFollow::follow`] gives the view centered on the thing, and the
/// app draws its map there; the easing is the app's step a frame.
#[derive(Debug, Clone)]
pub struct MapFollow<'a> {
    look: &'a Look,
    name: String,
    position: LonLat,
    zoom: Option<f64>,
    corner: Corner,
    focused: bool,
    hovered: bool,
    words: FollowWords,
}

impl<'a> MapFollow<'a> {
    /// `name` what is followed, `position` where it is now.
    pub fn new(look: &'a Look, name: impl Into<String>, position: LonLat) -> MapFollow<'a> {
        MapFollow {
            look,
            name: name.into(),
            position,
            zoom: None,
            corner: Corner::TopLeft,
            focused: false,
            hovered: false,
            words: FollowWords::default(),
        }
    }

    /// The zoom it goes to, unless the map is in closer already.
    pub fn zoom(mut self, zoom: f64) -> Self {
        self.zoom = Some(zoom);
        self
    }

    pub fn corner(mut self, corner: Corner) -> Self {
        self.corner = corner;
        self
    }

    /// Keyboard focus on its release button.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// The pointer over its release button.
    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn words(mut self, words: FollowWords) -> Self {
        self.words = words;
        self
    }

    /// `Following Patrol 7`.
    pub fn following(&self) -> String {
        self.words.following.replace("{name}", &self.name)
    }

    /// The map centered on the thing followed, at its zoom unless the map is in closer.
    pub fn follow(&self, view: MapView) -> MapView {
        let zoom = self.zoom.map_or(view.zoom(), |z| z.max(view.zoom()));
        view.centered_on(self.position).at_zoom(zoom)
    }

    /// Its width: the ring's cell, the crosshair, a column, the words, a column, the release
    /// button's cross, the ring's cell.
    pub fn width(&self) -> u16 {
        text::width(&self.following()) as u16 + 6
    }

    pub fn area(&self, map: Rect) -> Rect {
        self.corner.place(map, self.width(), 1, 0)
    }

    /// The release button's cell in the banner at `area`.
    pub fn release_area(&self, area: Rect) -> Rect {
        Rect::new(area.right().saturating_sub(2), area.y, 1, 1)
    }

    pub fn tip(&self) -> Option<String> {
        (self.focused || self.hovered).then(|| self.words.release.clone())
    }

    /// Enter or Space on the release button lets it go.
    pub fn handle(&self, key: KeyPress) -> Option<FollowEvent> {
        (self.focused && key.is_press()).then_some(FollowEvent::Release)
    }

    /// A press on the release button, in the banner at `area`.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<FollowEvent> {
        (p.kind == PointerKind::Press && self.release_area(area).contains(p.at)).then_some(FollowEvent::Release)
    }
}

impl Widget for &MapFollow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let key = "map-follow.base.rest.banner";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("card"));
        let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("card-foreground"));
        let mark = look.paint(key, "mark").unwrap_or_else(|| look.color("map-selection"));
        let r = Rect::new(area.x, area.y, area.width, 1);
        map::chip(
            look,
            buf,
            r,
            "",
            &ChipPaint {
                ground,
                ink,
                ring: look.ring(key, "ring").or(Some(mark)),
                role: TextRole::Body,
            },
        );
        let st = Style::new().bg(t(ground));
        buf[(r.x + 1, r.y)].set_symbol(g.crosshair).set_style(st.fg(t(mark)));
        let room = r.width.saturating_sub(6) as usize;
        let words = text::truncate(&self.following(), room, g.ellipsis);
        // text.xs at 450: not bold in a cell.
        buf.set_stringn(
            r.x + 3,
            r.y,
            words,
            room,
            TextRole::Body.style(look).bg(t(ground)).fg(t(ink)),
        );
        let bx = r.right() - 2;
        let hover = if self.hovered {
            look.paint("button.ghost.hover.container", "ground")
        } else {
            None
        };
        let mut face = Style::new().bg(t(hover.unwrap_or(ground))).fg(t(ink));
        if self.focused && look.depth() == Depth::None {
            face = face.add_modifier(Modifier::REVERSED);
        }
        buf[(bx, r.y)].set_symbol(g.close).set_style(face);
        if self.focused && look.depth() != Depth::None {
            let ring = look.color("ring");
            buf[(bx - 1, r.y)].set_symbol(g.ring_start).set_fg(t(ring));
            buf[(bx + 1, r.y)].set_symbol(g.ring_end).set_fg(t(ring));
        }
    }
}

/// Read a position written as latitude, longitude: `60.39, 5.32`, `-33.9 18.4`, `60.39 N, 5.32 E`
/// and `60.39° N; 5.32° E`. A latitude past 90 or a longitude past 180 is no position.
pub fn parse_position(s: &str) -> Option<LonLat> {
    let cleaned: String = s
        .chars()
        .map(|c| if c == ',' || c == ';' || c == '°' { ' ' } else { c })
        .collect();
    let mut nums: Vec<f64> = Vec::new();
    let mut hemis: Vec<Option<char>> = Vec::new();
    for word in cleaned.split_whitespace() {
        let up = word.to_ascii_uppercase();
        let (num, h) = match up.chars().last() {
            Some(c @ ('N' | 'S' | 'E' | 'W')) if up.len() > 1 => (&up[..up.len() - 1], Some(c)),
            Some(c @ ('N' | 'S' | 'E' | 'W')) => {
                if let Some(last) = hemis.last_mut()
                    && last.is_none()
                {
                    *last = Some(c);
                    continue;
                }
                return None;
            }
            _ => (up.as_str(), None),
        };
        nums.push(num.parse().ok()?);
        hemis.push(h);
    }
    if nums.len() != 2 {
        return None;
    }
    let sign = |v: f64, h: Option<char>, neg: char| if h == Some(neg) { -v.abs() } else { v };
    let (mut lat, mut lon) = (nums[0], nums[1]);
    // Hemisphere letters may name the order: `5.32 E, 60.39 N`.
    if matches!(hemis[0], Some('E' | 'W')) && matches!(hemis[1], Some('N' | 'S')) {
        std::mem::swap(&mut lat, &mut lon);
        lat = sign(lat, hemis[1], 'S');
        lon = sign(lon, hemis[0], 'W');
    } else {
        if matches!(hemis[0], Some('E' | 'W')) || matches!(hemis[1], Some('N' | 'S')) {
            return None;
        }
        lat = sign(lat, hemis[0], 'S');
        lon = sign(lon, hemis[1], 'W');
    }
    (lat.abs() <= 90.0 && lon.abs() <= 180.0).then(|| LonLat::new(lon, lat))
}

/// Draw a field's one-row control (text-field's input) in `r`: its edge, the value or the
/// placeholder, the cursor kept in view. Where the terminal's cursor goes while it has focus.
pub(crate) fn field_control(
    look: &Look,
    buf: &mut Buffer,
    r: Rect,
    state: &FieldState,
    placeholder: &str,
    lead: Option<&str>,
    invalid: bool,
) -> Option<Position> {
    let r = r.intersection(buf.area);
    if r.width < 3 || r.height == 0 {
        return None;
    }
    let g = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let focus = state.focus == FieldFocus::Control;
    let st = match (invalid, focus) {
        (true, true) => "invalid+focus",
        (true, false) => "invalid",
        (false, true) => "focus",
        (false, false) => "rest",
    };
    let key = format!("text-field.base.{st}.control");
    let ground = look.paint(&key, "ground").unwrap_or_else(|| look.color("field"));
    let edge = look.paint(&key, "edge").unwrap_or(ground);
    let ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground"));
    let quiet = look
        .paint(&key, "placeholder")
        .unwrap_or_else(|| look.color("muted-foreground"));
    let row = Rect::new(r.x, r.y, r.width, 1);
    buf.set_style(row, Style::new().bg(t(ground)));
    for x in row.x..row.right() {
        buf[(x, row.y)].set_symbol(" ");
    }
    let bare = look.depth() == Depth::None;
    let (a, b) = if bare {
        (g.bare_start, g.bare_end)
    } else {
        (g.edge_start, g.edge_end)
    };
    buf[(row.x, row.y)].set_symbol(a).set_fg(t(edge));
    buf[(row.right() - 1, row.y)].set_symbol(b).set_fg(t(edge));
    let mut start = row.x + 1;
    if let Some(lead) = lead {
        buf.set_string(start, row.y, lead, Style::new().fg(t(quiet)));
        start += 2;
    }
    let room = row.right().saturating_sub(start + 1) as usize;
    let body = TextRole::Body.style(look);
    let value = state.value();
    if value.is_empty() {
        let p = text::truncate(placeholder, room, g.ellipsis);
        buf.set_stringn(start, row.y, p, room, body.fg(t(quiet)));
        return focus.then(|| Position::new(start, row.y));
    }
    let at = text::width(&value[..state.cursor()]);
    let skip = (at + 1).saturating_sub(room);
    let mut col = 0;
    let mut x = start;
    for c in value.chars() {
        let w = text::char_width(c);
        if col >= skip && col + w <= skip + room {
            let mut s = [0u8; 4];
            buf[(x, row.y)]
                .set_symbol(c.encode_utf8(&mut s))
                .set_style(body.fg(t(ink)));
            x += w as u16;
        }
        col += w;
    }
    focus.then(|| Position::new(start + (at - skip) as u16, row.y))
}

/// The go-to field's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoToWords {
    pub label: String,
    pub placeholder: String,
    pub go: String,
    pub invalid: String,
}

impl Default for GoToWords {
    fn default() -> GoToWords {
        GoToWords {
            label: "Go to coordinates".into(),
            placeholder: "Lat, lon".into(),
            go: "Go".into(),
            invalid: "Write a position as latitude, longitude.".into(),
        }
    }
}

/// Which of the go-to card's two stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GoToFocus {
    #[default]
    None,
    Field,
    Go,
}

/// What the go-to card holds between frames.
#[derive(Debug, Clone, Default)]
pub struct GoToState {
    pub field: FieldState,
    pub focus: GoToFocus,
    /// What it holds was not a position on the last Enter.
    pub invalid: bool,
    cursor_at: Option<Position>,
}

impl GoToState {
    pub fn new(value: impl Into<String>) -> GoToState {
        GoToState {
            field: FieldState::new(value),
            ..GoToState::default()
        }
    }

    pub fn focused(mut self, focus: GoToFocus) -> GoToState {
        self.focus = focus;
        self
    }

    /// Where the terminal's cursor goes after it is drawn, while the field has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }
}

/// What a key or a press did to the go-to card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GoToEvent {
    Ignored,
    Moved,
    Edited,
    /// Fly there (`onGo`), and hold the camera from then on.
    Go(LonLat),
    /// What it holds is not a position: marked and said.
    Invalid,
    Escape,
}

/// A small field over a map that takes a position and flies there on Enter.
#[derive(Debug, Clone)]
pub struct MapGoTo<'a> {
    look: &'a Look,
    corner: Corner,
    zoom: f64,
    parse: fn(&str) -> Option<LonLat>,
    words: GoToWords,
}

impl<'a> MapGoTo<'a> {
    pub fn new(look: &'a Look) -> MapGoTo<'a> {
        MapGoTo {
            look,
            corner: Corner::TopLeft,
            zoom: 10.0,
            parse: parse_position,
            words: GoToWords::default(),
        }
    }

    pub fn corner(mut self, corner: Corner) -> Self {
        self.corner = corner;
        self
    }

    /// The zoom it flies to, unless the map is in closer already (10).
    pub fn zoom(mut self, zoom: f64) -> Self {
        self.zoom = zoom;
        self
    }

    /// Reads what is written into a position in place of latitude, longitude (`parse`).
    pub fn parse(mut self, parse: fn(&str) -> Option<LonLat>) -> Self {
        self.parse = parse;
        self
    }

    pub fn words(mut self, words: GoToWords) -> Self {
        self.words = words;
        self
    }

    /// The map flown to `p`, at its zoom unless the map is in closer.
    pub fn fly(&self, view: MapView, p: LonLat) -> MapView {
        view.centered_on(p).at_zoom(view.zoom().max(self.zoom))
    }

    /// Its width in a map `map_width` wide: 224 px (27 columns) at most.
    pub fn width(&self, map_width: u16) -> u16 {
        cols(224.0).min(map_width.saturating_sub(2))
    }

    /// Its rows: the field, and the issue under it while what it holds is no position.
    pub fn height(&self, state: &GoToState) -> u16 {
        1 + u16::from(state.invalid)
    }

    pub fn area(&self, map: Rect, state: &GoToState) -> Rect {
        self.corner.place(map, self.width(map.width), self.height(state), 0)
    }

    fn go_button(&self) -> Button<'a> {
        Button::icon(self.look, self.look.glyphs().go, self.words.go.clone()).variant(ButtonVariant::Ghost)
    }

    /// The Go button's cells in the card at `area`.
    pub fn go_area(&self, area: Rect) -> Rect {
        Rect::new(area.right().saturating_sub(4), area.y, 3, 1)
    }

    fn field(&self) -> TextField<'a> {
        TextField::new(self.look, self.words.label.clone()).placeholder(self.words.placeholder.clone())
    }

    fn submit(&self, state: &mut GoToState) -> GoToEvent {
        match (self.parse)(state.field.value()) {
            Some(p) => {
                state.invalid = false;
                GoToEvent::Go(p)
            }
            None => {
                state.invalid = true;
                GoToEvent::Invalid
            }
        }
    }

    /// What the status line says while it has focus: the button's name, or the field's label
    /// and, while it is marked, the issue.
    pub fn tip(&self, state: &GoToState) -> Option<String> {
        match state.focus {
            GoToFocus::None => None,
            GoToFocus::Go => Some(self.words.go.clone()),
            GoToFocus::Field if state.invalid => Some(self.words.invalid.clone()),
            GoToFocus::Field => Some(self.words.label.clone()),
        }
    }

    /// A key while it has focus. Tab moves from the field to Go, Shift+Tab back; past them it is
    /// the app's.
    pub fn handle(&self, state: &mut GoToState, key: KeyPress) -> GoToEvent {
        match state.focus {
            GoToFocus::None => GoToEvent::Ignored,
            GoToFocus::Field if key.is(Key::Tab) => {
                state.focus = GoToFocus::Go;
                state.field.focus = FieldFocus::None;
                GoToEvent::Moved
            }
            GoToFocus::Go if key.is(Key::BackTab) => {
                state.focus = GoToFocus::Field;
                state.field.focus = FieldFocus::Control;
                GoToEvent::Moved
            }
            GoToFocus::Go if key.is_press() => self.submit(state),
            GoToFocus::Go => GoToEvent::Ignored,
            GoToFocus::Field => {
                state.field.focus = FieldFocus::Control;
                match state.field.handle(&self.field(), key) {
                    FieldEvent::Enter => self.submit(state),
                    FieldEvent::Escape => GoToEvent::Escape,
                    FieldEvent::Edited => GoToEvent::Edited,
                    FieldEvent::Moved => GoToEvent::Moved,
                    _ => GoToEvent::Ignored,
                }
            }
        }
    }

    /// A press in the card at `area`: on Go it goes; on the field it takes focus.
    pub fn pointer(&self, state: &mut GoToState, area: Rect, p: Pointer) -> GoToEvent {
        if p.kind != PointerKind::Press {
            return GoToEvent::Ignored;
        }
        if self.go_area(area).contains(p.at) {
            return self.submit(state);
        }
        if area.contains(p.at) && p.at.y == area.y {
            state.focus = GoToFocus::Field;
            state.field.focus = FieldFocus::Control;
            return GoToEvent::Moved;
        }
        GoToEvent::Ignored
    }
}

impl StatefulWidget for &MapGoTo<'_> {
    type State = GoToState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut GoToState) {
        state.cursor_at = None;
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let ground = look
            .paint("map-go-to.base.rest.container", "ground")
            .unwrap_or_else(|| look.color("card"));
        let card = Rect::new(area.x, area.y, area.width, self.height(state).min(area.height));
        buf.set_style(card, Style::new().bg(t(ground)));
        for y in card.y..card.bottom() {
            for x in card.x..card.right() {
                buf[(x, y)].set_symbol(" ");
            }
        }
        state.field.focus = if state.focus == GoToFocus::Field {
            FieldFocus::Control
        } else {
            FieldFocus::None
        };
        let field = Rect::new(card.x + 1, card.y, card.width.saturating_sub(6), 1);
        state.cursor_at = field_control(
            look,
            buf,
            field,
            &state.field,
            &self.words.placeholder,
            None,
            state.invalid,
        );
        self.go_button()
            .focused(state.focus == GoToFocus::Go)
            .render(self.go_area(card), buf);
        if state.invalid && card.height > 1 {
            let ink = look
                .paint("map-go-to.base.rest.issue", "ink")
                .unwrap_or_else(|| look.color("critical-ink"));
            let room = card.width.saturating_sub(2) as usize;
            let words = text::truncate(&self.words.invalid, room, look.glyphs().ellipsis);
            buf.set_stringn(
                card.x + 1,
                card.y + 1,
                words,
                room,
                TextRole::Help.style(look).bg(t(ground)).fg(t(ink)),
            );
        }
    }
}

/// The ruler's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulerWords {
    pub measure: String,
    /// `{distance}` and `{bearing}` written in.
    pub measured: String,
}

impl Default for RulerWords {
    fn default() -> RulerWords {
        RulerWords {
            measure: "Measure a distance".into(),
            measured: "{distance} · {bearing}".into(),
        }
    }
}

/// What the ruler holds between frames: on or off, the points set, and where the pointer is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RulerState {
    pub on: bool,
    /// The first point, and the other once it is set.
    pub points: Vec<LonLat>,
    /// Where the pointer is while it follows from the first point.
    pub pointer: Option<LonLat>,
}

impl RulerState {
    /// On, measuring between two points (`defaultPoints`).
    pub fn measuring(a: LonLat, b: LonLat) -> RulerState {
        RulerState {
            on: true,
            points: vec![a, b],
            pointer: None,
        }
    }
}

/// A finished measurement: the great circle's distance in meters and the bearing from the first
/// point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    pub from: LonLat,
    pub to: LonLat,
    pub meters: f64,
    pub bearing: f64,
}

/// What a key or a press did to the ruler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RulerEvent {
    Ignored,
    On,
    Off,
    /// The first point set: the line follows the pointer.
    Started,
    /// The pointer moved while the line follows it.
    Moved,
    /// The other point set (`onMeasure`).
    Measured(Measure),
    /// The measurement cleared (`onMeasure` with nothing).
    Cleared,
}

/// A ruler over a map: its button among the map's, and while it is on, the line between two
/// points and a chip of the distance and the bearing.
#[derive(Debug, Clone)]
pub struct MapRuler<'a> {
    look: &'a Look,
    view: MapView,
    unit: Unit,
    corner: Corner,
    stack: u16,
    button: bool,
    focused: bool,
    hovered: bool,
    words: RulerWords,
}

impl<'a> MapRuler<'a> {
    pub fn new(look: &'a Look, view: MapView) -> MapRuler<'a> {
        MapRuler {
            look,
            view,
            unit: Unit::Km,
            corner: Corner::TopRight,
            stack: 0,
            button: true,
            focused: false,
            hovered: false,
            words: RulerWords::default(),
        }
    }

    pub fn unit(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }

    /// Where its button stands, `stack` rows in (under the map's own buttons).
    pub fn corner(mut self, corner: Corner, stack: u16) -> Self {
        self.corner = corner;
        self.stack = stack;
        self
    }

    /// Draws its button; off for an app that turns it on from its own toolbar.
    pub fn button(mut self, on: bool) -> Self {
        self.button = on;
        self
    }

    /// Keyboard focus on its button.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn words(mut self, words: RulerWords) -> Self {
        self.words = words;
        self
    }

    /// Its button's cells on the map.
    pub fn button_area(&self) -> Rect {
        self.corner.place(self.view.area(), BUTTON_W, 1, self.stack)
    }

    /// The measurement shown: between the two points, or from the first to the pointer.
    pub fn measure(&self, state: &RulerState) -> Option<Measure> {
        let from = *state.points.first()?;
        let to = state.points.get(1).copied().or(state.pointer)?;
        Some(Measure {
            from,
            to,
            meters: map::distance(from, to),
            bearing: map::bearing(from, to),
        })
    }

    /// `57.7 km · 308°`.
    pub fn measured(&self, m: &Measure) -> String {
        map::map_words(
            self.look,
            &self
                .words
                .measured
                .replace("{distance}", &distance_words(m.meters, self.unit))
                .replace("{bearing}", &bearing_words(m.bearing)),
        )
    }

    pub fn tip(&self) -> Option<String> {
        (self.focused || self.hovered).then(|| self.words.measure.clone())
    }

    fn toggle(&self, state: &mut RulerState) -> RulerEvent {
        state.on = !state.on;
        if state.on {
            RulerEvent::On
        } else {
            let had = !state.points.is_empty();
            state.points.clear();
            state.pointer = None;
            if had { RulerEvent::Cleared } else { RulerEvent::Off }
        }
    }

    /// A key: Enter or Space on its button turns it on or off; Escape while it is on (the map
    /// having focus) clears the measurement, or with nothing measured turns it off.
    pub fn handle(&self, state: &mut RulerState, key: KeyPress) -> RulerEvent {
        if self.focused && key.is_press() {
            return self.toggle(state);
        }
        if state.on && key.is(Key::Escape) {
            if state.points.is_empty() {
                state.on = false;
                return RulerEvent::Off;
            }
            state.points.clear();
            state.pointer = None;
            return RulerEvent::Cleared;
        }
        RulerEvent::Ignored
    }

    /// The pointer: a press on its button turns it on or off; while it is on, a press on the map
    /// sets the first point, then the other, and the line follows the pointer between.
    pub fn pointer(&self, state: &mut RulerState, p: Pointer) -> RulerEvent {
        if self.button && p.kind == PointerKind::Press && self.button_area().contains(p.at) {
            return self.toggle(state);
        }
        if !state.on {
            return RulerEvent::Ignored;
        }
        let Some(at) = self.view.position(p.at) else {
            return RulerEvent::Ignored;
        };
        match p.kind {
            PointerKind::Press => {
                if state.points.len() == 1 {
                    state.points.push(at);
                    state.pointer = None;
                    self.measure(state).map_or(RulerEvent::Ignored, RulerEvent::Measured)
                } else {
                    state.points = vec![at];
                    state.pointer = Some(at);
                    RulerEvent::Started
                }
            }
            PointerKind::Move if state.points.len() == 1 => {
                state.pointer = Some(at);
                RulerEvent::Moved
            }
            _ => RulerEvent::Ignored,
        }
    }
}

impl StatefulWidget for &MapRuler<'_> {
    type State = RulerState;

    /// The line and its chip over the map, then the button; `area` clips them.
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut RulerState) {
        let look = self.look;
        let clip = area.intersection(self.view.area()).intersection(buf.area);
        let t = |c: Rgba| look.terminal(c);
        if state.on
            && let Some(m) = self.measure(state)
        {
            let ink = look
                .paint("map-ruler.base.rest.line", "ink")
                .unwrap_or_else(|| look.color("foreground"));
            let pts: Vec<(f64, f64)> = map::great_circle(m.from, m.to, 48)
                .into_iter()
                .map(|p| self.view.point(p))
                .collect();
            map::stroke(look, buf, clip, &pts, Pen::Light, ink, true);
            for end in [m.from, m.to] {
                if let Some(c) = self.view.cell(end)
                    && clip.contains(c)
                {
                    buf[(c.x, c.y)].set_symbol(look.glyphs().status_dot).set_fg(t(ink));
                }
            }
            let mid = self.view.point(map::great_circle(m.from, m.to, 2)[1]);
            let y = (mid.1.floor() as i64 - 1).max(clip.y as i64) as u16;
            if y < clip.bottom() {
                let words = self.measured(&m);
                let key = "map-ruler.base.rest.chip";
                let r = map::chip_rect(clip, mid.0.floor() as i64, y, &words);
                map::chip(
                    look,
                    buf,
                    r,
                    &words,
                    &ChipPaint {
                        ground: look.paint(key, "ground").unwrap_or_else(|| look.color("card")),
                        ink: look.paint(key, "ink").unwrap_or_else(|| look.color("foreground")),
                        ring: look.ring(key, "ring"),
                        role: TextRole::Body,
                    },
                );
            }
        }
        if self.button {
            let st = if state.on {
                "on"
            } else if self.hovered {
                "hover"
            } else {
                "rest"
            };
            let key = format!("map-ruler.base.{st}.button");
            let ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground"));
            map_button(
                look,
                buf,
                self.button_area(),
                &key,
                look.glyphs().ruler,
                ink,
                self.focused,
            );
        }
    }
}
