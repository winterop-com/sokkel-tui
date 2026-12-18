//! The map the layers and the map's controls share: a projection from positions to cells, the
//! corners controls stand in, the track affiliations and kinds, and the measures (distance,
//! bearing) the ruler, the links and the rings write.
//!
//! The map itself is the app's, as a picture is (proposal c10, 0): sokkel-tui draws no map. The app
//! draws its map into an area of cells and gives [`MapView`] that area with its bounds (a box of
//! longitudes and latitudes, or a center and a zoom); the layers ([`crate::map_layers`]) then draw
//! over the cells the app drew, glyphs and box lines in their paints, keeping the cells' grounds.
//!
//! A cell is about 1 wide to 2 tall (8.4 by 16.8 px at a 14 px glyph, `cells.pxPerColumn` and
//! proposal c10, 1), so a column stands for 8.4 px of the web map at its zoom and a row for 16.8.
//! The projection is web Mercator, north up: a map the app turns is the app's to draw, and the
//! compass only shows the bearing it is given.

use crate::cells::PX_PER_COL;
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;

/// The px a row stands for: a cell is about twice as tall as it is wide (proposal c10, 1).
pub const PX_PER_ROW: f64 = 2.0 * PX_PER_COL;

/// The web map's tile, in px: the world is this wide at zoom 0.
const TILE: f64 = 256.0;

/// The earth's mean radius in meters, as sokkel-ui's geodesy measures on.
pub const EARTH_RADIUS: f64 = 6_371_008.8;

/// A position: longitude and latitude in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LonLat {
    pub lon: f64,
    pub lat: f64,
}

impl LonLat {
    pub fn new(lon: f64, lat: f64) -> LonLat {
        LonLat { lon, lat }
    }
}

fn merc_x(lon: f64) -> f64 {
    (lon + 180.0) / 360.0
}

fn merc_y(lat: f64) -> f64 {
    let lat = lat.clamp(-85.051_128, 85.051_128).to_radians();
    (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0
}

fn merc_lat(y: f64) -> f64 {
    let n = std::f64::consts::PI * (1.0 - 2.0 * y);
    n.sinh().atan().to_degrees()
}

/// The map's cells and what they show: the area the app drew its map into, and the part of the
/// world in it. Positions turn into cells and cells back into positions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapView {
    area: Rect,
    center: LonLat,
    zoom: f64,
}

impl MapView {
    /// The map at `zoom` (the web map's zoom levels) centered on `center`, in `area`.
    pub fn new(area: Rect, center: LonLat, zoom: f64) -> MapView {
        MapView { area, center, zoom }
    }

    /// The map that fits the box from `south_west` to `north_east` in `area`, centered on it.
    pub fn fit(area: Rect, south_west: LonLat, north_east: LonLat) -> MapView {
        let (x0, x1) = (merc_x(south_west.lon), merc_x(north_east.lon));
        let (y0, y1) = (merc_y(north_east.lat), merc_y(south_west.lat));
        let wide = ((x1 - x0).abs() * TILE).max(1e-9);
        let tall = ((y1 - y0).abs() * TILE).max(1e-9);
        let zx = (area.width.max(1) as f64 * PX_PER_COL / wide).log2();
        let zy = (area.height.max(1) as f64 * PX_PER_ROW / tall).log2();
        let center = LonLat::new((south_west.lon + north_east.lon) / 2.0, merc_lat((y0 + y1) / 2.0));
        MapView {
            area,
            center,
            zoom: zx.min(zy),
        }
    }

    pub fn area(&self) -> Rect {
        self.area
    }

    pub fn center(&self) -> LonLat {
        self.center
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// The same map centered on `center`: following a moving thing.
    pub fn centered_on(mut self, center: LonLat) -> MapView {
        self.center = center;
        self
    }

    /// The same map at `zoom`.
    pub fn at_zoom(mut self, zoom: f64) -> MapView {
        self.zoom = zoom;
        self
    }

    fn world(&self) -> f64 {
        TILE * 2f64.powf(self.zoom)
    }

    /// Where `p` falls, in columns and rows of the buffer (fractions kept; the cell is the floor).
    /// A position off the map gives a place outside the area.
    pub fn point(&self, p: LonLat) -> (f64, f64) {
        let w = self.world();
        let mut dx = merc_x(p.lon) - merc_x(self.center.lon);
        // The short way round, so a map across the antimeridian keeps its places.
        if dx > 0.5 {
            dx -= 1.0;
        } else if dx < -0.5 {
            dx += 1.0;
        }
        let dy = merc_y(p.lat) - merc_y(self.center.lat);
        let x = self.area.x as f64 + self.area.width as f64 / 2.0 + dx * w / PX_PER_COL;
        let y = self.area.y as f64 + self.area.height as f64 / 2.0 + dy * w / PX_PER_ROW;
        (x, y)
    }

    /// The cell `p` falls in, while it is on the map.
    pub fn cell(&self, p: LonLat) -> Option<Position> {
        let (x, y) = self.point(p);
        let (x, y) = (x.floor(), y.floor());
        let a = self.area;
        (x >= a.x as f64 && y >= a.y as f64 && x < a.right() as f64 && y < a.bottom() as f64)
            .then(|| Position::new(x as u16, y as u16))
    }

    /// The position at the middle of the cell `at`, while it is on the map.
    pub fn position(&self, at: Position) -> Option<LonLat> {
        self.area
            .contains(at)
            .then(|| self.position_at(at.x as f64 + 0.5, at.y as f64 + 0.5))
    }

    /// The position at a place in columns and rows.
    pub fn position_at(&self, x: f64, y: f64) -> LonLat {
        let w = self.world();
        let mx = merc_x(self.center.lon) + (x - self.area.x as f64 - self.area.width as f64 / 2.0) * PX_PER_COL / w;
        let my = merc_y(self.center.lat) + (y - self.area.y as f64 - self.area.height as f64 / 2.0) * PX_PER_ROW / w;
        let mut lon = mx * 360.0 - 180.0;
        if lon > 180.0 {
            lon -= 360.0;
        } else if lon < -180.0 {
            lon += 360.0;
        }
        LonLat::new(lon, merc_lat(my))
    }

    /// Meters a px stands for at the map's middle, along the parallel.
    pub fn meters_per_px(&self) -> f64 {
        2.0 * std::f64::consts::PI * EARTH_RADIUS * self.center.lat.to_radians().cos() / self.world()
    }

    /// Meters a column stands for at the map's middle.
    pub fn meters_per_column(&self) -> f64 {
        self.meters_per_px() * PX_PER_COL
    }
}

/// Where a control stands on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    /// The cells a control `width` by `height` takes in this corner of `map`, a column in from the
    /// side (10 px) and no row from the top or bottom (10 px is less than a row); `stack` rows
    /// further in, for a control under the map's own.
    pub fn place(self, map: Rect, width: u16, height: u16, stack: u16) -> Rect {
        let w = width.min(map.width.saturating_sub(2));
        let h = height.min(map.height);
        let x = match self {
            Corner::TopLeft | Corner::BottomLeft => map.x + 1,
            Corner::TopRight | Corner::BottomRight => map.right().saturating_sub(w + 1),
        };
        let y = match self {
            Corner::TopLeft | Corner::TopRight => (map.y + stack).min(map.bottom().saturating_sub(h)),
            Corner::BottomLeft | Corner::BottomRight => map.bottom().saturating_sub(h + stack).max(map.y),
        };
        Rect::new(x, y, w, h)
    }
}

/// A track's affiliation: its color (`track-<affiliation>`) and its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Affiliation {
    Friend,
    Hostile,
    Neutral,
    Unknown,
    Pending,
}

impl Affiliation {
    /// Every affiliation, in the order a roster groups them: friend first.
    pub const ALL: [Affiliation; 5] = [
        Affiliation::Friend,
        Affiliation::Hostile,
        Affiliation::Neutral,
        Affiliation::Unknown,
        Affiliation::Pending,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Affiliation::Friend => "friend",
            Affiliation::Hostile => "hostile",
            Affiliation::Neutral => "neutral",
            Affiliation::Unknown => "unknown",
            Affiliation::Pending => "pending",
        }
    }

    /// Its color token, opaque: `track-friend` and the rest.
    ///
    /// In sixteen colors the track tokens take the terminal's default (`colorDepth.ansi16.paints`
    /// leaves them out), so all five would draw alike and the affiliation would be lost. Until the
    /// contract maps them (proposal c17, 3), each takes the role token whose index reads as it:
    /// friend `info` (`ansi-blue`), hostile `critical` (`ansi-red`), neutral `good`
    /// (`ansi-green`), unknown `warning` (`ansi-yellow`), pending `muted-foreground`
    /// (`ansi-bright-black`).
    pub fn color(self, look: &Look) -> Rgba {
        look.color(self.token(look))
    }

    /// The color token [`Affiliation::color`] reads, by name: for a menu row's icon.
    pub fn token(self, look: &Look) -> &'static str {
        if look.depth() == Depth::Ansi16 {
            return self.sixteen();
        }
        match self {
            Affiliation::Friend => "track-friend",
            Affiliation::Hostile => "track-hostile",
            Affiliation::Neutral => "track-neutral",
            Affiliation::Unknown => "track-unknown",
            Affiliation::Pending => "track-pending",
        }
    }

    /// The role token it takes in sixteen colors (sokkel-tui's own, proposal c17, 3).
    fn sixteen(self) -> &'static str {
        match self {
            Affiliation::Friend => "info",
            Affiliation::Hostile => "critical",
            Affiliation::Neutral => "good",
            Affiliation::Unknown => "warning",
            Affiliation::Pending => "muted-foreground",
        }
    }
}

/// What a track is: the shape it is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum TrackKind {
    Vessel,
    Aircraft,
    Vehicle,
    Sensor,
    Satellite,
    #[default]
    Other,
}

impl TrackKind {
    pub const ALL: [TrackKind; 6] = [
        TrackKind::Vessel,
        TrackKind::Aircraft,
        TrackKind::Vehicle,
        TrackKind::Sensor,
        TrackKind::Satellite,
        TrackKind::Other,
    ];

    pub fn key(self) -> &'static str {
        match self {
            TrackKind::Vessel => "vessel",
            TrackKind::Aircraft => "aircraft",
            TrackKind::Vehicle => "vehicle",
            TrackKind::Sensor => "sensor",
            TrackKind::Satellite => "satellite",
            TrackKind::Other => "other",
        }
    }

    /// Its shape in one cell, turned to `heading` where the shape turns. An aircraft is a triangle
    /// pointing one of eight ways; a vessel, a vehicle, a satellite and any other track keep their
    /// shape (a cell cannot turn a glyph; the triangle is the aircraft's, so any other track is a
    /// ring), and a sensor never turns.
    pub fn glyph(self, look: &Look, heading: Option<f64>) -> &'static str {
        let g = look.glyphs();
        match self {
            TrackKind::Vessel => g.vessel,
            TrackKind::Vehicle => g.vehicle,
            TrackKind::Sensor => g.sensor,
            TrackKind::Satellite => g.satellite,
            TrackKind::Other => g.other,
            TrackKind::Aircraft => g.headings[octant(heading.unwrap_or(0.0))],
        }
    }

    /// Whether its shape turns with its heading in a cell.
    pub fn turns(self) -> bool {
        self == TrackKind::Aircraft
    }
}

/// The words for the affiliations and the kinds (`track.*`), with English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackWords {
    pub friend: String,
    pub hostile: String,
    pub neutral: String,
    pub unknown: String,
    pub pending: String,
    pub vessel: String,
    pub aircraft: String,
    pub vehicle: String,
    pub sensor: String,
    pub satellite: String,
    pub other: String,
}

impl Default for TrackWords {
    fn default() -> TrackWords {
        TrackWords {
            friend: "Friend".into(),
            hostile: "Hostile".into(),
            neutral: "Neutral".into(),
            unknown: "Unknown".into(),
            pending: "Pending".into(),
            vessel: "Vessel".into(),
            aircraft: "Aircraft".into(),
            vehicle: "Vehicle".into(),
            sensor: "Sensor".into(),
            satellite: "Satellite".into(),
            other: "Other".into(),
        }
    }
}

impl TrackWords {
    pub fn affiliation(&self, a: Affiliation) -> &str {
        match a {
            Affiliation::Friend => &self.friend,
            Affiliation::Hostile => &self.hostile,
            Affiliation::Neutral => &self.neutral,
            Affiliation::Unknown => &self.unknown,
            Affiliation::Pending => &self.pending,
        }
    }

    pub fn kind(&self, k: TrackKind) -> &str {
        match k {
            TrackKind::Vessel => &self.vessel,
            TrackKind::Aircraft => &self.aircraft,
            TrackKind::Vehicle => &self.vehicle,
            TrackKind::Sensor => &self.sensor,
            TrackKind::Satellite => &self.satellite,
            TrackKind::Other => &self.other,
        }
    }

    /// A track named by its affiliation and kind: `Hostile vessel`.
    pub fn name(&self, a: Affiliation, k: TrackKind) -> String {
        format!("{} {}", self.affiliation(a), self.kind(k).to_lowercase())
    }
}

/// Which of eight ways a bearing points, north first, clockwise.
pub fn octant(bearing: f64) -> usize {
    (((bearing.rem_euclid(360.0) + 22.5) / 45.0).floor() as usize) % 8
}

/// The unit a distance is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unit {
    #[default]
    Km,
    Mi,
    Nmi,
}

impl Unit {
    fn meters(self) -> f64 {
        match self {
            Unit::Km => 1000.0,
            Unit::Mi => 1609.344,
            Unit::Nmi => 1852.0,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Unit::Km => "km",
            Unit::Mi => "mi",
            Unit::Nmi => "NM",
        }
    }
}

/// A measured distance as the ruler writes it: whole meters under a kilometer, else three
/// significant figures below 100 and whole above (`57.7 km`, `420 m`).
pub fn distance_words(meters: f64, unit: Unit) -> String {
    if meters < 1000.0 {
        return format!("{} m", meters.round() as i64);
    }
    let v = meters / unit.meters();
    let n = if v < 10.0 {
        format!("{v:.2}")
    } else if v < 100.0 {
        format!("{v:.1}")
    } else {
        format!("{}", v.round() as i64)
    };
    format!("{n} {}", unit.name())
}

/// A round distance with no more figures than it has (`20 km`, `2.5 NM`): a ring's, a scale's.
pub fn round_distance_words(meters: f64, unit: Unit) -> String {
    if meters < 1000.0 {
        return format!("{} m", meters.round() as i64);
    }
    let v = meters / unit.meters();
    let mut n = format!("{v:.2}");
    while n.ends_with('0') {
        n.pop();
    }
    if n.ends_with('.') {
        n.pop();
    }
    format!("{n} {}", unit.name())
}

/// A bearing in three whole digits and a degree sign (`047°`).
pub fn bearing_words(bearing: f64) -> String {
    format!("{:03}°", (bearing.rem_euclid(360.0).round() as i64) % 360)
}

/// Words the map writes, in the look's glyphs: with ASCII glyphs the marks a measure and a position
/// are written with have typed forms. The middle dot `·` is glyphs.json's `middle-dot`, its ASCII
/// form. glyphs.json holds no degree sign or primes yet (proposal c17, 10), so these are
/// sokkel-tui's own: the degree sign is left out (`60.39 N`, a bearing's three digits `047`, as a
/// chart writes them), before minutes (`60°23′`) a space; the prime and double prime are `'` and
/// `"`. The words keep their width or lose a column, so a chip placed for them still fits.
pub fn map_words(look: &Look, words: &str) -> String {
    if look.charset() != crate::glyphs::Charset::Ascii {
        return words.to_string();
    }
    let chars: Vec<char> = words.chars().collect();
    let mut out = String::with_capacity(words.len());
    for (k, &c) in chars.iter().enumerate() {
        match c {
            '\u{b7}' => out.push_str(look.glyphs().separator),
            '\u{2032}' => out.push('\''),
            '\u{2033}' => out.push('"'),
            '\u{b0}' if chars.get(k + 1).is_some_and(|n| n.is_ascii_digit()) => out.push(' '),
            '\u{b0}' => {}
            c => out.push(c),
        }
    }
    out
}

/// The distance along the great circle, in meters.
pub fn distance(a: LonLat, b: LonLat) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dp = p2 - p1;
    let dl = (b.lon - a.lon).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS * h.sqrt().min(1.0).asin()
}

/// The bearing from `a` to `b` where the great circle leaves `a`, in degrees from north.
pub fn bearing(a: LonLat, b: LonLat) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dl = (b.lon - a.lon).to_radians();
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}

/// Where a great circle from `p` along `bearing` reaches after `meters`.
pub fn destination(p: LonLat, bearing: f64, meters: f64) -> LonLat {
    let d = meters / EARTH_RADIUS;
    let t = bearing.to_radians();
    let p1 = p.lat.to_radians();
    let l1 = p.lon.to_radians();
    let p2 = (p1.sin() * d.cos() + p1.cos() * d.sin() * t.cos()).asin();
    let l2 = l1 + (t.sin() * d.sin() * p1.cos()).atan2(d.cos() - p1.sin() * p2.sin());
    LonLat::new((l2.to_degrees() + 540.0).rem_euclid(360.0) - 180.0, p2.to_degrees())
}

/// The great circle from `a` to `b` in `steps` steps, both ends included.
pub fn great_circle(a: LonLat, b: LonLat, steps: usize) -> Vec<LonLat> {
    let d = distance(a, b) / EARTH_RADIUS;
    if d < 1e-12 {
        return vec![a, b];
    }
    let to = |p: LonLat| {
        let (f, l) = (p.lat.to_radians(), p.lon.to_radians());
        [f.cos() * l.cos(), f.cos() * l.sin(), f.sin()]
    };
    let (u, v) = (to(a), to(b));
    (0..=steps)
        .map(|k| {
            let f = k as f64 / steps as f64;
            let (s1, s2) = (((1.0 - f) * d).sin() / d.sin(), (f * d).sin() / d.sin());
            let x = s1 * u[0] + s2 * v[0];
            let y = s1 * u[1] + s2 * v[1];
            let z = s1 * u[2] + s2 * v[2];
            LonLat::new(y.atan2(x).to_degrees(), z.atan2((x * x + y * y).sqrt()).to_degrees())
        })
        .collect()
}

/// The rhumb line's distance and bearing from `a` to `b`: a straight line on the map.
pub fn rhumb(a: LonLat, b: LonLat) -> (f64, f64) {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dp = p2 - p1;
    let mut dl = (b.lon - a.lon).to_radians();
    if dl.abs() > std::f64::consts::PI {
        dl -= dl.signum() * 2.0 * std::f64::consts::PI;
    }
    let ds = ((p2 / 2.0 + std::f64::consts::FRAC_PI_4).tan() / (p1 / 2.0 + std::f64::consts::FRAC_PI_4).tan()).ln();
    let q = if ds.abs() > 1e-12 { dp / ds } else { p1.cos() };
    let d = (dp * dp + q * q * dl * dl).sqrt() * EARTH_RADIUS;
    (d, dl.atan2(ds).to_degrees().rem_euclid(360.0))
}

/// Whether `p` is inside the outline `ring` (even-odd).
pub(crate) fn inside(ring: &[(f64, f64)], p: (f64, f64)) -> bool {
    let mut on = false;
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = ring[i];
        let (xj, yj) = ring[j];
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
            on = !on;
        }
        j = i;
    }
    on
}

/// Whether `p` is inside an area of several rings (even-odd: a ring inside another is a hole).
pub(crate) fn in_part(rings: &[Vec<(f64, f64)>], p: (f64, f64)) -> bool {
    rings.iter().filter(|r| inside(r, p)).count() % 2 == 1
}

/// The cells whose middles are inside an area's rings, within `clip`: a zone's inside on a map
/// or over a picture.
pub(crate) fn cells_inside(rings: &[Vec<(f64, f64)>], clip: Rect) -> Vec<Position> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in rings.iter().flatten() {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let xa = (x0.floor() as i64).max(clip.x as i64);
    let ya = (y0.floor() as i64).max(clip.y as i64);
    let xb = (x1.ceil() as i64).min(clip.right() as i64);
    let yb = (y1.ceil() as i64).min(clip.bottom() as i64);
    let mut out = Vec::new();
    for y in ya..yb {
        for x in xa..xb {
            if in_part(rings, (x as f64 + 0.5, y as f64 + 0.5)) {
                out.push(Position::new(x as u16, y as u16));
            }
        }
    }
    out
}

/// How a line is stepped through cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pen {
    /// Light box lines: the box's across and down and the diagonals `line-rising` and
    /// `line-falling`.
    Light,
    /// The heavy box's across and down, the diagonals as light (they have no heavier form): a
    /// line under the pointer, a picked zone.
    Heavy,
    /// A dot each cell (`grid-dot`): a trail.
    Dots,
}

/// A line's glyph in a cell by the way it runs on screen, a row counted twice as tall as a column.
fn step_glyph(look: &Look, pen: Pen, dx: f64, dy: f64) -> &'static str {
    let g = look.glyphs();
    if pen == Pen::Dots {
        return g.dot;
    }
    let b = if pen == Pen::Heavy {
        &g.box_heavy
    } else if look.charset() == crate::glyphs::Charset::Unicode {
        &g.box_square
    } else {
        &g.box_ascii
    };
    let angle = (-dy * 2.0).atan2(dx).to_degrees().rem_euclid(180.0);
    if !(22.5..157.5).contains(&angle) {
        b.across
    } else if (67.5..112.5).contains(&angle) {
        b.down
    } else if angle < 90.0 {
        g.line_rise
    } else {
        g.line_fall
    }
}

/// The cells a line through the points `pts` (columns and rows) passes, in order, each with the
/// way its segment runs: a line stepped through cells.
pub(crate) fn trace(pts: &[(f64, f64)]) -> Vec<(i64, i64, f64, f64)> {
    let mut out: Vec<(i64, i64, f64, f64)> = Vec::new();
    for w in pts.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let n = ((dx.abs().max(dy.abs())) * 2.0).ceil().max(1.0) as usize;
        for s in 0..=n {
            let f = s as f64 / n as f64;
            let (cx, cy) = ((x0 + dx * f).floor() as i64, (y0 + dy * f).floor() as i64);
            if out.last().is_some_and(|l| l.0 == cx && l.1 == cy) {
                continue;
            }
            out.push((cx, cy, dx, dy));
        }
    }
    out
}

/// Whether a line through `pts` passes the cell `at`.
pub(crate) fn passes(pts: &[(f64, f64)], at: Position) -> bool {
    trace(pts)
        .iter()
        .any(|&(x, y, _, _)| x == at.x as i64 && y == at.y as i64)
}

/// Whether a cell's glyph is part of words: a letter, a digit, or a mark a measure or a position
/// is written with.
fn wordy(buf: &Buffer, x: i64, y: i64) -> bool {
    let a = buf.area;
    if x < a.x as i64 || y < a.y as i64 || x >= a.right() as i64 || y >= a.bottom() as i64 {
        return false;
    }
    buf[(x as u16, y as u16)]
        .symbol()
        .chars()
        .any(|c| c.is_alphanumeric() || matches!(c, '\u{b0}' | '\u{2032}' | '\u{2033}' | '%' | '\'' | '"'))
}

/// Whether the cell at `at` holds words already drawn, or the cells that frame them: a letter or a
/// digit, a cell beside one (a chip's pad or edge), and a gap of up to three cells between two
/// (the ` · ` of a measure). A line, a trail and a track's edges keep off these cells, so a label
/// drawn by an earlier layer (a zone's name under a link, a ring's distance) or the app's own words
/// stay whole: in a cell the words are over the lines, as the web map's labels are.
pub(crate) fn holds_words(buf: &Buffer, at: Position) -> bool {
    let (x, y) = (at.x as i64, at.y as i64);
    if wordy(buf, x, y) || wordy(buf, x - 1, y) || wordy(buf, x + 1, y) {
        return true;
    }
    (1..=2).any(|d| wordy(buf, x - d, y)) && (1..=2).any(|d| wordy(buf, x + d, y))
}

/// Whether any cell of `r` holds words already drawn ([`holds_words`]).
pub(crate) fn covers_words(buf: &Buffer, r: Rect) -> bool {
    let r = r.intersection(buf.area);
    r.positions().any(|p| holds_words(buf, p))
}

/// Step a line through the points `pts` (columns and rows) in `ink`, inside `clip`, keeping each
/// cell's ground and the cells that hold words ([`holds_words`]); dashed draws two cells of three.
/// The cells it drew, in order.
pub(crate) fn stroke(
    look: &Look,
    buf: &mut Buffer,
    clip: Rect,
    pts: &[(f64, f64)],
    pen: Pen,
    ink: Rgba,
    dashed: bool,
) -> Vec<Position> {
    stroke_in(look, buf, clip, pts, pen, look.terminal(ink), dashed)
}

/// [`stroke`] in a terminal color already read: a color the app gives (`colors`) is read by
/// [`Look::app_ink`], not as a theme color.
pub(crate) fn stroke_in(
    look: &Look,
    buf: &mut Buffer,
    clip: Rect,
    pts: &[(f64, f64)],
    pen: Pen,
    ink: ratatui::style::Color,
    dashed: bool,
) -> Vec<Position> {
    let clip = clip.intersection(buf.area);
    let mut drawn: Vec<Position> = Vec::new();
    for (k, (cx, cy, dx, dy)) in trace(pts).into_iter().enumerate() {
        if dashed && k % 3 == 2 {
            continue;
        }
        if cx < clip.x as i64 || cy < clip.y as i64 || cx >= clip.right() as i64 || cy >= clip.bottom() as i64 {
            continue;
        }
        let at = Position::new(cx as u16, cy as u16);
        if holds_words(buf, at) {
            continue;
        }
        buf[(at.x, at.y)].set_symbol(step_glyph(look, pen, dx, dy)).set_fg(ink);
        drawn.push(at);
    }
    drawn
}

/// Runs of `len` cells of the heavy box along a line through `pts`, each ending at a share of its
/// way from its first cell to its last (`heads`, 0 to 1), trailing back toward its start, in `ink`
/// inside `clip` and off the cells that hold words: a link's flow (link-layer's cells note).
pub(crate) fn comets(
    look: &Look,
    buf: &mut Buffer,
    clip: Rect,
    pts: &[(f64, f64)],
    heads: &[f64],
    len: usize,
    ink: ratatui::style::Color,
) {
    let clip = clip.intersection(buf.area);
    let cells = trace(pts);
    let n = cells.len();
    if n == 0 {
        return;
    }
    for &h in heads {
        let head = ((h.clamp(0.0, 1.0) * n as f64).floor() as usize).min(n - 1);
        for &(cx, cy, dx, dy) in &cells[head + 1 - len.min(head + 1)..=head] {
            if cx < clip.x as i64 || cy < clip.y as i64 || cx >= clip.right() as i64 || cy >= clip.bottom() as i64 {
                continue;
            }
            let at = Position::new(cx as u16, cy as u16);
            if holds_words(buf, at) {
                continue;
            }
            buf[(at.x, at.y)]
                .set_symbol(step_glyph(look, Pen::Heavy, dx, dy))
                .set_fg(ink);
        }
    }
}

/// A stable number for an id: where a cone's sweep starts its turn.
pub(crate) fn id_hash(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Whether the look can lay a flat ground over the app's map. In sixteen colors a map layer lays
/// none (`colorDepth.ansi16.mapWash`, the zone, coverage and track layers' cells notes): a zone's
/// fill, a cone's and a selected track's ring wash are left out, their edges and hatching carrying
/// them. With no color there is none.
pub(crate) fn grounds(look: &Look) -> bool {
    matches!(look.depth(), Depth::TrueColor | Depth::Ansi256)
}

/// A chip of words on the map: a column of padding each side, on `ground`, the words in `ink`. A
/// ring (1 px) is drawn as the edge of a one-row control in its pad cells. Its cells, kept inside
/// `clip`, centered on column `cx`.
pub(crate) fn chip_rect(clip: Rect, cx: i64, y: u16, words: &str) -> Rect {
    let w = (text::width(words) as u16 + 2).min(clip.width);
    let x = (cx - w as i64 / 2)
        .clamp(clip.x as i64, clip.right() as i64 - w as i64)
        .max(clip.x as i64) as u16;
    Rect::new(x, y, w, 1)
}

pub(crate) struct ChipPaint {
    pub ground: Rgba,
    pub ink: Rgba,
    pub ring: Option<Rgba>,
    pub role: TextRole,
}

pub(crate) fn chip(look: &Look, buf: &mut Buffer, r: Rect, words: &str, p: &ChipPaint) {
    let r = r.intersection(buf.area);
    if r.width < 3 || r.height == 0 {
        return;
    }
    let t = |c: Rgba| look.terminal(c);
    let g = look.glyphs();
    let bare = look.depth() == Depth::None;
    let st = Style::new().bg(t(p.ground));
    buf.set_style(r, st);
    for x in r.x..r.right() {
        buf[(x, r.y)].set_symbol(" ");
    }
    if let Some(ring) = p.ring {
        let (a, b) = if bare {
            (g.bare_start, g.bare_end)
        } else {
            (g.edge_start, g.edge_end)
        };
        buf[(r.x, r.y)].set_symbol(a).set_fg(t(ring));
        buf[(r.right() - 1, r.y)].set_symbol(b).set_fg(t(ring));
    }
    let room = r.width.saturating_sub(2) as usize;
    let words = text::truncate(&map_words(look, words), room, g.ellipsis);
    buf.set_stringn(
        r.x + 1,
        r.y,
        words,
        room,
        p.role.style(look).bg(t(p.ground)).fg(t(p.ink)),
    );
}

/// Whether two cell boxes touch or overlap, a column of room kept between them.
pub(crate) fn crowds(a: Rect, b: Rect) -> bool {
    let grown = Rect::new(a.x.saturating_sub(1), a.y, a.width + 2, a.height);
    grown.intersects(b)
}
