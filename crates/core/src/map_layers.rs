//! The map's layers, from sokkel-design `parts/track-layer`, `parts/coverage-layer`,
//! `parts/link-layer` and `parts/zone-layer`.
//!
//! The map is the app's (proposal c10, 0): a layer draws over the cells the app drew into its
//! [`MapView`], glyphs and box lines in its paints, keeping the cells' grounds. As the specs'
//! `cells` notes read proposals c17 and c115:
//!
//! - **Lines** (links, rings, edges, the ruler) are stepped through cells: the cells a straight
//!   segment passes, each a light box line by the way the segment runs on screen (`─` `│` `╱` `╲`,
//!   a row counted twice as tall as a column), in the line's ink over the cell's ground. A line
//!   under the pointer, or a selected zone's edge, takes the heavier `━` and `┃`. Dashed draws two
//!   cells of three. Braille dots were tried and left: they draw unevenly from font to font and
//!   fight the app's own map glyphs. A line's width is below a cell: light at rest and heavy under
//!   the pointer and selected, whatever it is. Casings, glows, halos and blurs are blends and are
//!   not drawn, and a layer drawn without them is built (principle 21).
//! - **Areas** (zones, cones): the outline stepped as a line in the edge's color. A solid fill is
//!   the area's wash in its flat form over `card`, in 24-bit and 256 colors: a plain zone's
//!   `zone-layer.base.<state>.fill` and a toned one's `zone-layer.<tone>.<state>.container`, at
//!   rest, under the pointer and selected; a plain cone's `coverage-layer.base.rest.cone` and a
//!   toned one's `coverage-layer.<tone>.rest.container` (proposal c115). A cone is one wash
//!   whatever its bands, its nearest band's, since a cell cannot fade. An area in a color the app
//!   gives ([`ZoneLayer::colors`]) has no resolved flat form and lays no wash, its edge and
//!   hatching carrying it. A hatched fill is drawn in any tone, `╱` in the tone's ink in every
//!   third diagonal of the inside's blank cells.
//! - **Tones** ([`MapTone`]): a track affiliation's token, `primary` for what belongs to the app
//!   itself, or plain (`muted-foreground`, the layer's own paints); a color the app gives for a
//!   tone in `colors` as given, and in sixteen colors the terminal's default
//!   (`colorDepth.ansi16.appColor`).
//! - **The flow** of links ([`LinkLayer::flow`]): one to three comets a link by its rate, each two
//!   cells of the heavy box in the link's tone, moving a cell at a time from its start to its end
//!   on the app's clock, faster the busier, each link from its own point; held 1.2 seconds in while
//!   motion is reduced. The lines are drawn as they are (stepping them back is a blend).
//! - **Opacity** is a blend: a layer is drawn whole at any opacity above 0 and not at all at 0.
//! - **Groups**: a zone or a link naming a `group` is drawn selected when the map's selection is
//!   its group, and a press on it selects the group, as the web's features of one thing.
//! - **Tracks** are one cell each: the kind's glyph in `track-<affiliation>` over the cell's ground
//!   ([`TrackKind::glyph`]: an aircraft's triangle turned to its heading in eight ways; in sixteen
//!   colors the affiliation's role color, [`Affiliation::color`]). Any other moving track (not a
//!   sensor) has a leader, one line glyph in the cell its heading points to. The trail is a
//!   `grid-dot` a cell along its past positions, in the track's color (its fade is a blend). Under
//!   the pointer the cells beside it take the edge glyphs (`▏◆▕`) in the hover ring's color;
//!   selected, in `map-selection`, the symbol on the selected ring's flat ground. The label is a
//!   chip two columns after the symbol, or before it where that crowds, on the label's flat ground;
//!   one that would crowd another label, a symbol or words already drawn is left out, the selected
//!   placed first. Clustered tracks are a chip of their count. Glow, halo, ripple and pulse are not
//!   drawn.
//! - **Labels and measures** are one-row chips: a column of padding each side, the ring of a
//!   selected label in those cells as a one-row control's edge. A measure stands on the row above
//!   its line's middle, or below it where words are already drawn there.
//! - **Words over lines.** The layers are drawn one after another (zones, coverage, links, tracks,
//!   then the controls), and a later layer's lines, trails and edges keep off the cells that hold
//!   words already drawn ([`crate::map`]'s rule: letters, digits, the cells beside them and the
//!   gaps between them), so a zone's name stays whole under a link, as the web map draws its
//!   labels over its lines. A track's symbol stands where its position is, on words or not.

use crate::keys::{Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::map::{
    self, Affiliation, ChipPaint, LonLat, MapView, Pen, TrackKind, Unit, distance_words, round_distance_words,
};
use crate::text::TextRole;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;

/// What the pointer did to a layer: the thing it is over, or the one it pressed (the map's
/// selection).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapPick {
    Hovered(Option<String>),
    Selected(String),
}

/// Hovered names the feature under the pointer; a press selects the thing it is a part of (its
/// group), else the feature.
fn pick(p: Pointer, hit: Option<(String, Option<String>)>) -> Option<MapPick> {
    match p.kind {
        PointerKind::Move => Some(MapPick::Hovered(hit.map(|(id, _)| id))),
        PointerKind::Press => hit.map(|(id, group)| MapPick::Selected(group.unwrap_or(id))),
        _ => None,
    }
}

/// Whether a feature is drawn selected: the selection names it, or the thing it is a part of.
fn chosen(selected: Option<&str>, id: &str, group: Option<&str>) -> bool {
    selected.is_some_and(|s| s == id || group == Some(s))
}

/// The color an overlay on the map is drawn in (`tone`): a track affiliation's, so a zone, a
/// sensor's cover or a link reads as the side it belongs to; primary for what belongs to the app
/// itself, such as the area it serves; or plain for what belongs to no side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum MapTone {
    #[default]
    Plain,
    Friend,
    Hostile,
    Neutral,
    Unknown,
    Pending,
    Primary,
}

impl From<Affiliation> for MapTone {
    fn from(a: Affiliation) -> MapTone {
        match a {
            Affiliation::Friend => MapTone::Friend,
            Affiliation::Hostile => MapTone::Hostile,
            Affiliation::Neutral => MapTone::Neutral,
            Affiliation::Unknown => MapTone::Unknown,
            Affiliation::Pending => MapTone::Pending,
        }
    }
}

impl MapTone {
    /// Every tone, in the order a legend lists them.
    pub const ALL: [MapTone; 7] = [
        MapTone::Friend,
        MapTone::Hostile,
        MapTone::Neutral,
        MapTone::Unknown,
        MapTone::Pending,
        MapTone::Primary,
        MapTone::Plain,
    ];

    /// Its name in the spec, and its variant's in the paints (`zone-layer.friend.rest.container`).
    pub fn key(self) -> &'static str {
        match self {
            MapTone::Plain => "plain",
            MapTone::Friend => "friend",
            MapTone::Hostile => "hostile",
            MapTone::Neutral => "neutral",
            MapTone::Unknown => "unknown",
            MapTone::Pending => "pending",
            MapTone::Primary => "primary",
        }
    }

    /// The affiliation it is drawn as, if any.
    pub fn affiliation(self) -> Option<Affiliation> {
        Some(match self {
            MapTone::Friend => Affiliation::Friend,
            MapTone::Hostile => Affiliation::Hostile,
            MapTone::Neutral => Affiliation::Neutral,
            MapTone::Unknown => Affiliation::Unknown,
            MapTone::Pending => Affiliation::Pending,
            MapTone::Plain | MapTone::Primary => return None,
        })
    }

    /// Its color: the affiliation's ([`Affiliation::color`], a role color in sixteen colors),
    /// `primary`, or for plain the layer's own paint `plain`.
    pub fn color(self, look: &Look, plain: Rgba) -> Rgba {
        match self {
            MapTone::Plain => plain,
            MapTone::Primary => look.color("primary"),
            t => t.affiliation().map_or(plain, |a| a.color(look)),
        }
    }
}

/// A tone's ink: the color the app gives it in `colors` (read as an app color), else its own.
fn tone_ink(look: &Look, colors: &[(MapTone, Rgba)], tone: MapTone, plain: Rgba) -> Color {
    match colors.iter().find(|(t, _)| *t == tone) {
        Some((_, c)) => look.app_ink(*c),
        None => look.terminal(tone.color(look, plain)),
    }
}

/// Whether the app gives the tone a color of its own: such an area lays no wash.
fn app_colored(colors: &[(MapTone, Rgba)], tone: MapTone) -> bool {
    colors.iter().any(|(t, _)| *t == tone)
}

fn label_paint(look: &Look, part: &str, selected: bool) -> ChipPaint {
    let st = if selected { "selected" } else { "rest" };
    let key = format!("{part}.base.{st}.label");
    ChipPaint {
        ground: look.paint(&key, "ground").unwrap_or_else(|| look.color("card")),
        ink: look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground")),
        ring: if selected { look.ring(&key, "ring") } else { None },
        role: TextRole::Body,
    }
}

/// One tracked thing on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: String,
    pub position: LonLat,
    /// Degrees clockwise from north.
    pub heading: Option<f64>,
    /// Meters a second.
    pub speed: Option<f64>,
    pub affiliation: Affiliation,
    pub kind: TrackKind,
    pub label: Option<String>,
    /// Its past positions, oldest first.
    pub trail: Vec<LonLat>,
}

impl Track {
    pub fn new(id: impl Into<String>, position: LonLat, affiliation: Affiliation, kind: TrackKind) -> Track {
        Track {
            id: id.into(),
            position,
            heading: None,
            speed: None,
            affiliation,
            kind,
            label: None,
            trail: Vec::new(),
        }
    }

    pub fn heading(mut self, heading: f64) -> Self {
        self.heading = Some(heading);
        self
    }

    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = Some(speed);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn trail(mut self, trail: impl IntoIterator<Item = LonLat>) -> Self {
        self.trail = trail.into_iter().collect();
        self
    }
}

/// How long a track keeps going on its last report, in ms (the web's `COAST`, a minute).
pub const COAST_MS: u64 = 60_000;
/// How long a moving track takes to settle onto a new report, in ms (the web's `BLEND`).
pub const BLEND_MS: u64 = 1_000;
/// How long a track that is not moved on glides to a new report, in ms (the web's `transition`).
pub const GLIDE_MS: u64 = 600;

/// A track's course from one report, as sokkel-ui's `plotCourse` sets it: where the report put it,
/// how it goes on from there, and how far from that course it was drawn when the report came,
/// which it sheds as it settles.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Course {
    /// Where the report put it, its longitude the copy beside where it was drawn.
    from: LonLat,
    bearing: f64,
    /// Meters a millisecond along its heading; 0 for a track not moved on.
    pace: f64,
    /// The direction `ahead` is measured along: its heading when moved on, north otherwise.
    along: f64,
    ahead: f64,
    aside: f64,
    turned: f64,
    /// Whether it waits where it was drawn until its course reaches it, rather than move back.
    hold: bool,
    /// How long it takes to settle, in ms.
    settle: f64,
}

/// Where a course has brought its track at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drawn {
    at: LonLat,
    heading: f64,
    /// Gone past where its report put it, on along its heading.
    past: bool,
    /// Settled on its course and gone on for as long as it may.
    resting: bool,
}

/// The shortest turn from one heading to another, -180 to 180 degrees.
fn turn(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// A longitude as the copy of it nearest another, which may lie past 180.
fn near_longitude(lon: f64, to: f64) -> f64 {
    let apart = lon - to;
    if (-180.0..=180.0).contains(&apart) {
        lon
    } else {
        to + (apart + 180.0).rem_euclid(360.0) - 180.0
    }
}

#[derive(Debug, Clone, Copy)]
struct Pace {
    moving: bool,
    coast: f64,
    blend: f64,
    glide: f64,
}

fn plot_course(track: &Track, was: Option<(LonLat, Option<f64>, f64)>, pace: Pace) -> Course {
    let lat = track.position.lat;
    let mut lon = was.map_or(track.position.lon, |(w, _, _)| {
        near_longitude(track.position.lon, w.lon)
    });
    if lon.abs() > 270.0 {
        lon -= lon.signum() * 360.0;
    }
    let from = LonLat::new(lon, lat);
    let speed = track.speed.filter(|s| s.is_finite()).unwrap_or(f64::NAN);
    let headed = track.heading.is_some_and(f64::is_finite);
    let reckoned = pace.moving && headed && speed.is_finite() && speed > 0.0;
    let bearing = if headed { track.heading.unwrap_or(0.0) } else { 0.0 };
    let along = if reckoned { bearing } else { 0.0 };
    let run = if reckoned { speed / 1000.0 } else { 0.0 };
    let settle = if reckoned { pace.blend } else { pace.glide };
    let (mut ahead, mut aside, mut turned) = (0.0, 0.0, 0.0);
    if let Some((w, heading, _)) = was
        && settle > 0.0
    {
        let away = map::distance(from, w);
        let toward = if away == 0.0 {
            0.0
        } else {
            (map::bearing(from, w) - along).to_radians()
        };
        ahead = away * toward.cos();
        aside = away * toward.sin();
        turned = match heading {
            Some(h) if headed => turn(bearing, h),
            _ => 0.0,
        };
    }
    let was_pace = was.map_or(0.0, |(_, _, p)| p);
    let hold = reckoned && ahead > 0.0 && ahead <= run.max(was_pace) * pace.coast;
    let off = ahead != 0.0 || aside != 0.0 || turned != 0.0;
    Course {
        from,
        bearing,
        pace: run,
        along,
        ahead,
        aside,
        turned,
        hold,
        settle: if off { settle } else { 0.0 },
    }
}

/// sokkel-ui's `follow`: on along its heading for at most `coast`, and as much nearer its course as
/// it has settled, easing out.
fn follow(c: &Course, elapsed: f64, coast: f64) -> Drawn {
    let since = elapsed.max(0.0);
    let run = c.pace * since.min(coast);
    let left = if since < c.settle {
        (1.0 - since / c.settle).powi(2)
    } else {
        0.0
    };
    let mut ahead = run + c.ahead * left;
    if c.hold && ahead < c.ahead {
        ahead = c.ahead;
    }
    let aside = c.aside * left;
    let far = ahead.hypot(aside);
    let at = if far == 0.0 {
        c.from
    } else {
        // That far along the great circle, toward where the two offsets point together.
        let toward = c.along.to_radians() + aside.atan2(ahead);
        let start = c.from.lat.to_radians();
        let angle = far / map::EARTH_RADIUS;
        let sine = (start.sin() * angle.cos() + start.cos() * angle.sin() * toward.cos()).clamp(-1.0, 1.0);
        let turned = (toward.sin() * angle.sin() * start.cos()).atan2(angle.cos() - start.sin() * sine);
        LonLat::new(c.from.lon + turned.to_degrees(), sine.asin().to_degrees())
    };
    Drawn {
        at,
        heading: if left == 0.0 {
            c.bearing
        } else {
            (c.bearing + c.turned * left).rem_euclid(360.0)
        },
        past: c.pace > 0.0 && ahead > 0.0,
        resting: left == 0.0 && (c.pace == 0.0 || since >= coast),
    }
}

#[derive(Debug, Clone)]
struct Mover {
    track: Track,
    course: Course,
    /// When its report came, on the app's clock.
    at: u64,
}

/// Motion between reports, as sokkel-ui's track layer moves its tracks (proposal c104): a track
/// with a speed and a heading goes on along its heading for at most [`COAST_MS`] (coasting) and
/// settles onto each new report over [`BLEND_MS`] without ever going back; any other glides from
/// where it was drawn to its new report over [`GLIDE_MS`], easing out. Reckoned on the sphere, so
/// it holds by the poles and across the antimeridian.
///
/// A terminal has no frame clock of its own: the app hands each report with [`TrackMotion::report`]
/// and asks where the tracks are drawn at its clock's now with [`TrackMotion::tracks`], drawing
/// what that gives with a [`TrackLayer`]. A symbol moves when the cell its drawn position falls in
/// changes, a cell a step; [`TrackMotion::resting`] tells the app when nothing moves any more, so
/// it can stop asking for frames. With motion reduced every track stands where it was reported.
#[derive(Debug, Clone)]
pub struct TrackMotion {
    moving: bool,
    reduced_motion: bool,
    coast: u64,
    blend: u64,
    glide: u64,
    movers: Vec<Mover>,
}

impl Default for TrackMotion {
    fn default() -> Self {
        TrackMotion::new()
    }
}

impl TrackMotion {
    pub fn new() -> TrackMotion {
        TrackMotion {
            moving: true,
            reduced_motion: false,
            coast: COAST_MS,
            blend: BLEND_MS,
            glide: GLIDE_MS,
            movers: Vec::new(),
        }
    }

    /// Whether a track with a speed and a heading is moved on between reports (the web's
    /// `motion`); off, every track glides to its report and stands there.
    pub fn moving(mut self, on: bool) -> Self {
        self.moving = on;
        self
    }

    /// Motion reduced: nothing moves but to where it was reported, at once.
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced_motion = on;
        self
    }

    /// How long a track keeps going on its last report, in ms.
    pub fn coast(mut self, ms: u64) -> Self {
        self.coast = ms;
        self
    }

    /// How long a moving track takes to settle onto a new report, in ms.
    pub fn blend(mut self, ms: u64) -> Self {
        self.blend = ms;
        self
    }

    /// How long a track not moved on glides to a new report, in ms; 0 moves it at once (the web's
    /// `transition`).
    pub fn glide(mut self, ms: u64) -> Self {
        self.glide = ms;
        self
    }

    fn pace(&self) -> Pace {
        Pace {
            moving: self.moving && !self.reduced_motion,
            coast: self.coast as f64,
            blend: if self.reduced_motion { 0.0 } else { self.blend as f64 },
            glide: if self.reduced_motion { 0.0 } else { self.glide as f64 },
        }
    }

    /// Takes the tracks as the app now has them, at its clock's `now_ms`: a new one appears where
    /// it was reported, a gone one leaves, and each moved one (its position, heading or speed) is
    /// set on a new course from where it is drawn now.
    pub fn report(&mut self, tracks: &[Track], now_ms: u64) {
        let pace = self.pace();
        let coast = pace.coast;
        let mut next = Vec::with_capacity(tracks.len());
        for track in tracks {
            if next.iter().any(|m: &Mover| m.track.id == track.id) {
                continue;
            }
            let known = self.movers.iter().find(|m| m.track.id == track.id);
            let mover = match known {
                None => Mover {
                    track: track.clone(),
                    course: plot_course(track, None, pace),
                    at: now_ms,
                },
                Some(m) => {
                    let was = &m.track;
                    let moved = was.position != track.position
                        || !same(was.heading, track.heading)
                        || !same(was.speed, track.speed);
                    if moved {
                        let d = follow(&m.course, now_ms.saturating_sub(m.at) as f64, coast);
                        let headed = was.heading.is_some_and(f64::is_finite);
                        Mover {
                            track: track.clone(),
                            course: plot_course(track, Some((d.at, headed.then_some(d.heading), m.course.pace)), pace),
                            at: now_ms,
                        }
                    } else {
                        // What is not the motion (a label, the trail) is taken as it is.
                        Mover {
                            track: track.clone(),
                            ..m.clone()
                        }
                    }
                }
            };
            next.push(mover);
        }
        self.movers = next;
    }

    /// The tracks where they are drawn at `now_ms`: each at its drawn position and heading, its
    /// trail running on through where its report put it once it has gone past it, as the web's
    /// head does.
    pub fn tracks(&self, now_ms: u64) -> Vec<Track> {
        let coast = self.pace().coast;
        self.movers
            .iter()
            .map(|m| {
                let d = follow(&m.course, now_ms.saturating_sub(m.at) as f64, coast);
                let mut t = m.track.clone();
                t.position = LonLat::new((d.at.lon + 540.0).rem_euclid(360.0) - 180.0, d.at.lat);
                if t.heading.is_some_and(f64::is_finite) {
                    t.heading = Some(d.heading);
                }
                if d.past {
                    t.trail.push(m.track.position);
                }
                t
            })
            .collect()
    }

    /// Whether every track has come to rest at `now_ms`: settled on its course, and gone on for as
    /// long as it may. While one has not, the app draws a frame each `motion-fast`.
    pub fn resting(&self, now_ms: u64) -> bool {
        let coast = self.pace().coast;
        self.movers
            .iter()
            .all(|m| follow(&m.course, now_ms.saturating_sub(m.at) as f64, coast).resting)
    }
}

fn same(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
        (None, None) => true,
        _ => false,
    }
}

/// Moving things on a map, each a glyph for its kind in its affiliation's color, its label beside
/// it and its trail behind it. Motion between reports is [`TrackMotion`]'s, the app handing the
/// layer each track where it is drawn now.
#[derive(Debug, Clone)]
pub struct TrackLayer<'a> {
    look: &'a Look,
    view: MapView,
    tracks: &'a [Track],
    trails: bool,
    labels: bool,
    cluster: bool,
    visible: bool,
    interactive: bool,
    selected: Option<String>,
    hovered: Option<String>,
}

/// A gathering of tracks drawn as their count.
#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    /// Where the count stands, in columns and rows.
    pub at: (f64, f64),
    /// The tracks it holds, by their index.
    pub tracks: Vec<usize>,
    pub hostile: bool,
}

impl<'a> TrackLayer<'a> {
    pub fn new(look: &'a Look, view: MapView, tracks: &'a [Track]) -> TrackLayer<'a> {
        TrackLayer {
            look,
            view,
            tracks,
            trails: true,
            labels: true,
            cluster: false,
            visible: true,
            interactive: true,
            selected: None,
            hovered: None,
        }
    }

    pub fn trails(mut self, on: bool) -> Self {
        self.trails = on;
        self
    }

    pub fn labels(mut self, on: bool) -> Self {
        self.labels = on;
        self
    }

    /// Gathers tracks nearer than 40 px into counted clusters.
    pub fn cluster(mut self, on: bool) -> Self {
        self.cluster = on;
        self
    }

    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }

    pub fn interactive(mut self, on: bool) -> Self {
        self.interactive = on;
        self
    }

    /// The map's selected track.
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(str::to_string);
        self
    }

    pub fn hovered(mut self, id: Option<&str>) -> Self {
        self.hovered = id.map(str::to_string);
        self
    }

    /// The clusters the tracks gather into: each track joins the first cluster whose first
    /// track is within 40 px (5 columns across, 2 rows down), the selected never.
    pub fn clusters(&self) -> Vec<Cluster> {
        if !self.cluster {
            return Vec::new();
        }
        let mut out: Vec<Cluster> = Vec::new();
        for (i, t) in self.tracks.iter().enumerate() {
            if self.selected.as_deref() == Some(t.id.as_str()) {
                continue;
            }
            let p = self.view.point(t.position);
            let near = out.iter_mut().find(|c| {
                let (dx, dy) = (
                    (p.0 - c.at.0) * crate::cells::PX_PER_COL,
                    (p.1 - c.at.1) * map::PX_PER_ROW,
                );
                (dx * dx + dy * dy).sqrt() <= 40.0
            });
            match near {
                Some(c) => {
                    c.tracks.push(i);
                    c.hostile |= t.affiliation == Affiliation::Hostile;
                }
                None => out.push(Cluster {
                    at: p,
                    tracks: vec![i],
                    hostile: t.affiliation == Affiliation::Hostile,
                }),
            }
        }
        out.retain(|c| c.tracks.len() > 1);
        out
    }

    /// The track drawn at `at`, the one drawn last when several share a cell.
    pub fn hit(&self, at: Position) -> Option<String> {
        if !self.visible {
            return None;
        }
        let gathered: Vec<usize> = self.clusters().into_iter().flat_map(|c| c.tracks).collect();
        self.tracks
            .iter()
            .enumerate()
            .rev()
            .filter(|(i, _)| !gathered.contains(i))
            .find(|(_, t)| self.view.cell(t.position) == Some(at))
            .map(|(_, t)| t.id.clone())
    }

    /// The pointer over the map: the track under it, or the one pressed.
    pub fn pointer(&self, p: Pointer) -> Option<MapPick> {
        if !self.interactive {
            return None;
        }
        pick(p, self.hit(p.at).map(|id| (id, None)))
    }
}

/// Where a heading's leader goes: the next cell along it.
fn lead(heading: f64) -> (i64, i64, f64, f64) {
    const STEPS: [(i64, i64); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];
    let (dx, dy) = STEPS[map::octant(heading)];
    (dx, dy, dx as f64, dy as f64 / 2.0)
}

impl Widget for &TrackLayer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.visible {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let clip = area.intersection(self.view.area()).intersection(buf.area);
        let clusters = self.clusters();
        let gathered: Vec<usize> = clusters.iter().flat_map(|c| c.tracks.clone()).collect();
        let shown: Vec<(usize, &Track)> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(i, _)| !gathered.contains(i))
            .collect();

        // The trails, under everything: a dot a cell along the past positions.
        if self.trails {
            for (_, tr) in &shown {
                if tr.trail.is_empty() {
                    continue;
                }
                let mut pts: Vec<(f64, f64)> = tr.trail.iter().map(|p| self.view.point(*p)).collect();
                pts.push(self.view.point(tr.position));
                let own = self.view.cell(tr.position);
                let ink = tr.affiliation.color(look);
                let cells = map::trace(&pts);
                for (cx, cy, _, _) in cells {
                    let at = (cx, cy);
                    if own.is_some_and(|o| (o.x as i64, o.y as i64) == at) {
                        continue;
                    }
                    if cx >= clip.x as i64
                        && cy >= clip.y as i64
                        && cx < clip.right() as i64
                        && cy < clip.bottom() as i64
                        && !map::holds_words(buf, Position::new(cx as u16, cy as u16))
                    {
                        buf[(cx as u16, cy as u16)].set_symbol(g.dot).set_fg(t(ink));
                    }
                }
            }
        }

        // Leaders: a moving track whose glyph does not turn points its heading with a line glyph.
        for (_, tr) in &shown {
            let (Some(h), Some(s)) = (tr.heading, tr.speed) else {
                continue;
            };
            if s <= 0.0 || tr.kind.turns() || tr.kind == TrackKind::Sensor {
                continue;
            }
            let Some(c) = self.view.cell(tr.position) else { continue };
            let (dx, dy, fx, fy) = lead(h);
            let (x, y) = (c.x as i64 + dx, c.y as i64 + dy);
            if x >= clip.x as i64 && y >= clip.y as i64 && x < clip.right() as i64 && y < clip.bottom() as i64 {
                let pts = [
                    (x as f64 + 0.5, y as f64 + 0.5),
                    (x as f64 + 0.5 + fx * 0.1, y as f64 + 0.5 + fy * 0.1),
                ];
                map::stroke(look, buf, clip, &pts, Pen::Light, tr.affiliation.color(look), false);
            }
        }

        // The symbols, the selected last so it stays on top.
        let mut order: Vec<&(usize, &Track)> = shown.iter().collect();
        order.sort_by_key(|(_, tr)| self.selected.as_deref() == Some(tr.id.as_str()));
        let bare = look.depth() == Depth::None;
        let mut symbols: Vec<Rect> = Vec::new();
        for (_, tr) in &order {
            let Some(c) = self.view.cell(tr.position) else { continue };
            if !clip.contains(c) {
                continue;
            }
            let selected = self.selected.as_deref() == Some(tr.id.as_str());
            let hovered = self.hovered.as_deref() == Some(tr.id.as_str());
            // The edges keep off words an earlier layer drew (a link's measure), read before the
            // symbol takes its cell.
            let start_free = c.x > clip.x && !map::holds_words(buf, Position::new(c.x - 1, c.y));
            let end_free = c.x + 1 < clip.right() && !map::holds_words(buf, Position::new(c.x + 1, c.y));
            let cell = &mut buf[(c.x, c.y)];
            cell.set_symbol(tr.kind.glyph(look, tr.heading))
                .set_fg(t(tr.affiliation.color(look)));
            if selected
                && map::grounds(look)
                && let Some(gr) = look.paint("track-layer.base.selected.ring", "ground")
            {
                cell.set_bg(t(gr));
            }
            if selected && bare {
                cell.modifier.insert(Modifier::REVERSED);
            }
            symbols.push(Rect::new(c.x, c.y, 1, 1));
            if (selected || hovered) && !bare {
                let st = if selected { "selected" } else { "hover" };
                let ring = look
                    .paint(&format!("track-layer.base.{st}.ring"), "edge")
                    .unwrap_or_else(|| look.color("map-selection"));
                if start_free {
                    buf[(c.x - 1, c.y)].set_symbol(g.edge_start).set_fg(t(ring));
                }
                if end_free {
                    buf[(c.x + 1, c.y)].set_symbol(g.edge_end).set_fg(t(ring));
                }
            }
        }

        // The clusters: their count on the cluster's ground, its ring in card or track-hostile.
        for c in &clusters {
            let (cx, cy) = (c.at.0.floor() as i64, c.at.1.floor());
            if cy < clip.y as f64 || cy >= clip.bottom() as f64 {
                continue;
            }
            let words = c.tracks.len().to_string();
            let key = "track-layer.base.rest.cluster";
            let edge = if c.hostile {
                Affiliation::Hostile.color(look)
            } else {
                look.paint(key, "edge").unwrap_or_else(|| look.color("card"))
            };
            let r = map::chip_rect(clip, cx, cy as u16, &words);
            map::chip(
                look,
                buf,
                r,
                &words,
                &ChipPaint {
                    ground: look.paint(key, "ground").unwrap_or_else(|| look.color("foreground")),
                    ink: look.paint(key, "ink").unwrap_or_else(|| look.color("card")),
                    ring: Some(edge),
                    role: TextRole::Body,
                },
            );
            symbols.push(r);
        }

        // The labels: the selected's first, then in the order given, each two columns after its
        // symbol, or before it where that crowds a label, a symbol or words an earlier layer drew;
        // left out where both do (the selected's is drawn after its symbol all the same).
        if !self.labels {
            return;
        }
        let mut placed: Vec<Rect> = Vec::new();
        let mut by_label: Vec<&(usize, &Track)> = shown.iter().collect();
        by_label.sort_by_key(|(_, tr)| self.selected.as_deref() != Some(tr.id.as_str()));
        for (_, tr) in by_label {
            let Some(label) = &tr.label else { continue };
            let Some(c) = self.view.cell(tr.position) else { continue };
            if !clip.contains(c) {
                continue;
            }
            let selected = self.selected.as_deref() == Some(tr.id.as_str());
            let own = Rect::new(c.x, c.y, 1, 1);
            let lw = crate::text::width(label) as u16 + 2;
            let after = (c.x + 4 < clip.right()).then(|| Rect::new(c.x + 2, c.y, lw.min(clip.right() - c.x - 2), 1));
            let before = (c.x > clip.x + lw).then(|| Rect::new(c.x - 1 - lw, c.y, lw, 1));
            let crowded = |r: &Rect| {
                placed.iter().any(|p| map::crowds(*p, *r))
                    || symbols.iter().any(|s| *s != own && s.intersects(*r))
                    || map::covers_words(buf, *r)
            };
            let r = match [after, before].into_iter().flatten().find(|r| !crowded(r)) {
                Some(r) => r,
                None if selected => match after.or(before) {
                    Some(r) => r,
                    None => continue,
                },
                None => continue,
            };
            map::chip(look, buf, r, label, &label_paint(look, "track-layer", selected));
            placed.push(r);
        }
    }
}

/// How an area's inside is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZoneFill {
    #[default]
    Solid,
    Hatched,
    None,
}

/// A line solid or dashed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
}

/// An area on the map: one or more outlines of positions, each with its holes.
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    pub id: String,
    /// Each part: its outline first, then its holes.
    pub parts: Vec<Vec<Vec<LonLat>>>,
    pub tone: MapTone,
    pub fill: Option<ZoneFill>,
    pub edge: Option<Dash>,
    pub label: Option<String>,
    /// The thing it is a part of: selected with it, and selected by a press on it.
    pub group: Option<String>,
}

impl Zone {
    pub fn new(id: impl Into<String>, outline: impl IntoIterator<Item = LonLat>) -> Zone {
        Zone {
            id: id.into(),
            parts: vec![vec![outline.into_iter().collect()]],
            tone: MapTone::Plain,
            fill: None,
            edge: None,
            label: None,
            group: None,
        }
    }

    /// A hole in the last part.
    pub fn hole(mut self, ring: impl IntoIterator<Item = LonLat>) -> Self {
        if let Some(p) = self.parts.last_mut() {
            p.push(ring.into_iter().collect());
        }
        self
    }

    /// Another part (a multipolygon).
    pub fn part(mut self, outline: impl IntoIterator<Item = LonLat>) -> Self {
        self.parts.push(vec![outline.into_iter().collect()]);
        self
    }

    /// Its tone: an affiliation's, [`MapTone::Primary`], or plain.
    pub fn tone(mut self, tone: impl Into<MapTone>) -> Self {
        self.tone = tone.into();
        self
    }

    /// The thing it is a part of (`group`).
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn fill(mut self, fill: ZoneFill) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn edge(mut self, edge: Dash) -> Self {
        self.edge = Some(edge);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// Projected rings, closed.
fn rings_of(view: &MapView, part: &[Vec<LonLat>]) -> Vec<Vec<(f64, f64)>> {
    part.iter()
        .map(|ring| {
            let mut pts: Vec<(f64, f64)> = ring.iter().map(|p| view.point(*p)).collect();
            if let Some(&first) = pts.first() {
                pts.push(first);
            }
            pts
        })
        .collect()
}

/// The middle of an outline's area (its centroid), in columns and rows.
fn centroid(ring: &[(f64, f64)]) -> ((f64, f64), f64) {
    let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for w in ring.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        let f = x0 * y1 - x1 * y0;
        a += f;
        cx += (x0 + x1) * f;
        cy += (y0 + y1) * f;
    }
    if a.abs() < 1e-9 {
        let n = ring.len().max(1) as f64;
        let (sx, sy) = ring.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
        return ((sx / n, sy / n), 0.0);
    }
    ((cx / (3.0 * a), cy / (3.0 * a)), (a / 2.0).abs())
}

/// Hatching: every third diagonal of the inside, rising to the right.
fn hatches(at: Position) -> bool {
    (at.x as u32 + at.y as u32).is_multiple_of(3)
}

/// Areas on a map, each in its tone: its inside, its edge and its label at its middle.
#[derive(Debug, Clone)]
pub struct ZoneLayer<'a> {
    look: &'a Look,
    view: MapView,
    zones: &'a [Zone],
    fill: ZoneFill,
    edge: Dash,
    labels: bool,
    visible: bool,
    interactive: bool,
    selected: Option<String>,
    hovered: Option<String>,
    colors: Vec<(MapTone, Rgba)>,
    opacity: f64,
}

impl<'a> ZoneLayer<'a> {
    pub fn new(look: &'a Look, view: MapView, zones: &'a [Zone]) -> ZoneLayer<'a> {
        ZoneLayer {
            look,
            view,
            zones,
            fill: ZoneFill::Solid,
            edge: Dash::Solid,
            labels: true,
            visible: true,
            interactive: true,
            selected: None,
            hovered: None,
            colors: Vec::new(),
            opacity: 1.0,
        }
    }

    /// Colors for the tones in place of their tokens (`colors`). A zone in one lays no wash, its
    /// edge and hatching in the color carrying it; in sixteen colors they take the terminal's
    /// default.
    pub fn colors(mut self, colors: impl IntoIterator<Item = (MapTone, Rgba)>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// How opaque the layer is (`opacity`): drawn whole above 0, and not at all at 0.
    pub fn opacity(mut self, opacity: f64) -> Self {
        self.opacity = opacity;
        self
    }

    /// How each zone's inside is drawn unless the zone says.
    pub fn fill(mut self, fill: ZoneFill) -> Self {
        self.fill = fill;
        self
    }

    pub fn edge(mut self, edge: Dash) -> Self {
        self.edge = edge;
        self
    }

    pub fn labels(mut self, on: bool) -> Self {
        self.labels = on;
        self
    }

    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }

    pub fn interactive(mut self, on: bool) -> Self {
        self.interactive = on;
        self
    }

    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(str::to_string);
        self
    }

    pub fn hovered(mut self, id: Option<&str>) -> Self {
        self.hovered = id.map(str::to_string);
        self
    }

    /// The zone at `at`: the last given whose inside holds the cell's middle.
    pub fn hit(&self, at: Position) -> Option<String> {
        self.hit_zone(at).map(|z| z.id.clone())
    }

    fn hit_zone(&self, at: Position) -> Option<&Zone> {
        if !self.visible || !self.view.area().contains(at) {
            return None;
        }
        let p = (at.x as f64 + 0.5, at.y as f64 + 0.5);
        self.zones
            .iter()
            .rev()
            .find(|z| z.parts.iter().any(|part| map::in_part(&rings_of(&self.view, part), p)))
    }

    /// The pointer over the layer: the zone it is over, or on a press the zone's group, else the
    /// zone, as the map's selection.
    pub fn pointer(&self, p: Pointer) -> Option<MapPick> {
        if !self.interactive {
            return None;
        }
        pick(p, self.hit_zone(p.at).map(|z| (z.id.clone(), z.group.clone())))
    }

    fn chosen(&self, z: &Zone) -> bool {
        chosen(self.selected.as_deref(), &z.id, z.group.as_deref())
    }
}

impl Widget for &ZoneLayer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.visible || self.opacity <= 0.0 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let clip = area.intersection(self.view.area()).intersection(buf.area);
        let plain_edge = look
            .paint("zone-layer.base.rest.edge", "edge")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let mut middles: Vec<(&Zone, (f64, f64))> = Vec::new();
        for z in self.zones {
            let selected = self.chosen(z);
            let hovered = self.hovered.as_deref() == Some(z.id.as_str());
            let st = if selected {
                "selected"
            } else if hovered {
                "hover"
            } else {
                "rest"
            };
            let tone = tone_ink(look, &self.colors, z.tone, plain_edge);
            let fill = z.fill.unwrap_or(self.fill);
            let dashed = z.edge.unwrap_or(self.edge) == Dash::Dashed;
            // The wash in its flat form: a plain zone's fill, a toned one's variant; none in a
            // color the app gives, nor in sixteen colors (colorDepth.ansi16.mapWash).
            let wash = (fill == ZoneFill::Solid && map::grounds(look) && !app_colored(&self.colors, z.tone))
                .then(|| match z.tone {
                    MapTone::Plain => look.paint(&format!("zone-layer.base.{st}.fill"), "ground"),
                    t => look.paint(&format!("zone-layer.{}.{st}.container", t.key()), "ground"),
                })
                .flatten();
            let mut biggest: Option<((f64, f64), f64)> = None;
            for part in &z.parts {
                let rings = rings_of(&self.view, part);
                if let Some(gr) = wash {
                    for c in map::cells_inside(&rings, clip) {
                        buf[(c.x, c.y)].set_bg(t(gr));
                    }
                }
                if fill == ZoneFill::Hatched {
                    for c in map::cells_inside(&rings, clip) {
                        let cell = &mut buf[(c.x, c.y)];
                        if hatches(c) && cell.symbol() == " " {
                            cell.set_symbol(g.line_rise).set_fg(tone);
                        }
                    }
                }
                let edge = if selected {
                    t(look
                        .paint("zone-layer.base.selected.edge", "edge")
                        .unwrap_or_else(|| look.color("map-selection")))
                } else {
                    tone
                };
                let pen = if selected || hovered { Pen::Heavy } else { Pen::Light };
                for ring in &rings {
                    map::stroke_in(look, buf, clip, ring, pen, edge, dashed);
                }
                if let Some(outline) = rings.first() {
                    let (m, a) = centroid(outline);
                    if biggest.is_none_or(|b| a > b.1) {
                        biggest = Some((m, a));
                    }
                }
            }
            if let Some((m, _)) = biggest {
                middles.push((z, m));
            }
        }
        if !self.labels {
            return;
        }
        middles.sort_by_key(|(z, _)| !self.chosen(z));
        let mut placed: Vec<Rect> = Vec::new();
        for (z, m) in middles {
            let Some(label) = &z.label else { continue };
            let y = m.1.floor();
            if y < clip.y as f64 || y >= clip.bottom() as f64 {
                continue;
            }
            let selected = self.chosen(z);
            let r = map::chip_rect(clip, m.0.floor() as i64, y as u16, label);
            if placed.iter().any(|p| map::crowds(*p, r)) && !selected {
                continue;
            }
            map::chip(look, buf, r, label, &label_paint(look, "zone-layer", selected));
            placed.push(r);
        }
    }
}

/// How a link runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkPath {
    /// Straight on the map: the rhumb line.
    Straight,
    #[default]
    GreatCircle,
}

/// A line between two positions.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub id: String,
    pub from: LonLat,
    pub to: LonLat,
    pub tone: MapTone,
    pub path: Option<LinkPath>,
    pub dashed: Option<bool>,
    pub measure: Option<bool>,
    /// How busy it is, 0 to 1 (0.5 unless given): its flow's comets, one to three, and their pace.
    pub rate: Option<f64>,
    /// The thing it is a part of: selected with it, and selected by a press on it.
    pub group: Option<String>,
}

impl Link {
    pub fn new(id: impl Into<String>, from: LonLat, to: LonLat) -> Link {
        Link {
            id: id.into(),
            from,
            to,
            tone: MapTone::Plain,
            path: None,
            dashed: None,
            measure: None,
            rate: None,
            group: None,
        }
    }

    /// Its tone: an affiliation's, [`MapTone::Primary`], or plain.
    pub fn tone(mut self, tone: impl Into<MapTone>) -> Self {
        self.tone = tone.into();
        self
    }

    /// How busy it is, 0 to 1 (`rate`), which the flow reads.
    pub fn rate(mut self, rate: f64) -> Self {
        self.rate = Some(rate);
        self
    }

    /// The thing it is a part of (`group`).
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn path(mut self, path: LinkPath) -> Self {
        self.path = Some(path);
        self
    }

    pub fn dashed(mut self, on: bool) -> Self {
        self.dashed = Some(on);
        self
    }

    pub fn measure(mut self, on: bool) -> Self {
        self.measure = Some(on);
        self
    }
}

/// The words a link's measure is written in, with the spec's English default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkWords {
    /// `{distance}` and `{bearing}` written in.
    pub measured: String,
}

impl Default for LinkWords {
    fn default() -> LinkWords {
        LinkWords {
            measured: "{distance} · {bearing}".into(),
        }
    }
}

/// Light running along each link from its start to its end (`flow`), on the app's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Flow {
    #[default]
    Off,
    /// Held 1.2 seconds in: motion reduced.
    Still,
    /// Running: where the comets stand `ms` into the run.
    At(u64),
}

/// The moment the flow holds at while motion is reduced, in seconds, as the web holds it.
const FLOW_STILL: f64 = 1.2;

/// A flowing link as drawn: its course, its comets' heads and its tone's ink.
type Flowing = (Vec<(f64, f64)>, Vec<f64>, Color);

/// Lines between two positions, each in its tone, with a measure midway where asked.
#[derive(Debug, Clone)]
pub struct LinkLayer<'a> {
    look: &'a Look,
    view: MapView,
    links: &'a [Link],
    path: LinkPath,
    dashed: bool,
    measure: bool,
    unit: Unit,
    arc: f64,
    visible: bool,
    interactive: bool,
    selected: Option<String>,
    hovered: Option<String>,
    words: LinkWords,
    colors: Vec<(MapTone, Rgba)>,
    opacity: f64,
    flow: Flow,
}

impl<'a> LinkLayer<'a> {
    pub fn new(look: &'a Look, view: MapView, links: &'a [Link]) -> LinkLayer<'a> {
        LinkLayer {
            look,
            view,
            links,
            path: LinkPath::GreatCircle,
            dashed: false,
            measure: false,
            unit: Unit::Km,
            arc: 0.0,
            visible: true,
            interactive: true,
            selected: None,
            hovered: None,
            words: LinkWords::default(),
            colors: Vec::new(),
            opacity: 1.0,
            flow: Flow::Off,
        }
    }

    /// Colors for the tones in place of their tokens (`colors`); in sixteen colors such a link takes
    /// the terminal's default (`colorDepth.ansi16.appColor`).
    pub fn colors(mut self, colors: impl IntoIterator<Item = (MapTone, Rgba)>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// How opaque the layer is (`opacity`): drawn whole above 0, and not at all at 0.
    pub fn opacity(mut self, opacity: f64) -> Self {
        self.opacity = opacity;
        self
    }

    /// The flow (`flow`): comets along each link by its rate, where the app's clock puts them.
    pub fn flow(mut self, flow: Flow) -> Self {
        self.flow = flow;
        self
    }

    /// Where a link's comets' heads stand, each a share of its way from its start to its end: one
    /// to three by its rate (0.5 unless given), each moving its share of the way a second, `0.06 +
    /// 0.3 × rate`, starting at its own point drawn from its id, as the web's shader runs them.
    pub fn comets(&self, link: &Link) -> Vec<f64> {
        let secs = match self.flow {
            Flow::Off => return Vec::new(),
            Flow::Still => FLOW_STILL,
            Flow::At(ms) => ms as f64 / 1000.0,
        };
        let rate = link.rate.unwrap_or(0.5).clamp(0.0, 1.0);
        let count = 1 + (rate * 2.999).floor() as usize;
        let start = (map::id_hash(&link.id) % 1000) as f64 / 1000.0;
        let head = (secs * (0.06 + 0.3 * rate) * count as f64 + start).fract();
        (0..count).map(|k| (head + k as f64) / count as f64).collect()
    }

    pub fn path(mut self, path: LinkPath) -> Self {
        self.path = path;
        self
    }

    pub fn dashed(mut self, on: bool) -> Self {
        self.dashed = on;
        self
    }

    pub fn measure(mut self, on: bool) -> Self {
        self.measure = on;
        self
    }

    pub fn unit(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }

    /// Lifts each link into an arc rising this share of its length at the middle (0.2 for true).
    pub fn arc(mut self, share: f64) -> Self {
        self.arc = share.max(0.0);
        self
    }

    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }

    pub fn interactive(mut self, on: bool) -> Self {
        self.interactive = on;
        self
    }

    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(str::to_string);
        self
    }

    pub fn hovered(mut self, id: Option<&str>) -> Self {
        self.hovered = id.map(str::to_string);
        self
    }

    pub fn words(mut self, words: LinkWords) -> Self {
        self.words = words;
        self
    }

    /// A link's points in columns and rows, and its middle.
    fn course(&self, l: &Link) -> (Vec<(f64, f64)>, (f64, f64)) {
        let path = l.path.unwrap_or(self.path);
        let mut pts: Vec<(f64, f64)> = match path {
            LinkPath::GreatCircle => map::great_circle(l.from, l.to, 48)
                .into_iter()
                .map(|p| self.view.point(p))
                .collect(),
            LinkPath::Straight => vec![self.view.point(l.from), self.view.point(l.to)],
        };
        let mid = match path {
            LinkPath::GreatCircle => self.view.point(map::great_circle(l.from, l.to, 2)[1]),
            LinkPath::Straight => {
                let (a, b) = (pts[0], pts[pts.len() - 1]);
                ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
            }
        };
        if self.arc <= 0.0 {
            return (pts, mid);
        }
        // The arc: off the line between the ends, highest at the middle, to its north side (or
        // its west where it runs due north or south), on screen where a row is two columns tall.
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let (vx, vy) = (b.0 - a.0, (b.1 - a.1) * 2.0);
        let len = (vx * vx + vy * vy).sqrt();
        if len < 1e-9 {
            return (pts, mid);
        }
        let (mut nx, mut ny) = (-vy / len, vx / len);
        if ny > 0.0 || (ny.abs() < 1e-9 && nx > 0.0) {
            nx = -nx;
            ny = -ny;
        }
        let h = self.arc * len;
        let lift = |f: f64| 4.0 * f * (1.0 - f) * h;
        let n = pts.len().max(25);
        pts = (0..n)
            .map(|k| {
                let f = k as f64 / (n - 1) as f64;
                let (x, y) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
                let l = lift(f);
                (x + nx * l, y + ny * l / 2.0)
            })
            .collect();
        let m = pts[n / 2];
        (pts, m)
    }

    /// A link's measure: `235 km · 010°`, along the great circle or the rhumb line.
    pub fn measured(&self, l: &Link) -> String {
        let (d, b) = match l.path.unwrap_or(self.path) {
            LinkPath::GreatCircle => (map::distance(l.from, l.to), map::bearing(l.from, l.to)),
            LinkPath::Straight => map::rhumb(l.from, l.to),
        };
        map::map_words(
            self.look,
            &self
                .words
                .measured
                .replace("{distance}", &distance_words(d, self.unit))
                .replace("{bearing}", &map::bearing_words(b)),
        )
    }

    /// The link whose line passes `at`, the last given first.
    pub fn hit(&self, at: Position) -> Option<String> {
        self.hit_link(at).map(|l| l.id.clone())
    }

    fn hit_link(&self, at: Position) -> Option<&Link> {
        if !self.visible || !self.view.area().contains(at) {
            return None;
        }
        self.links.iter().rev().find(|l| map::passes(&self.course(l).0, at))
    }

    /// The pointer over the layer: the link it is over, or on a press the link's group, else the
    /// link, as the map's selection.
    pub fn pointer(&self, p: Pointer) -> Option<MapPick> {
        if !self.interactive {
            return None;
        }
        pick(p, self.hit_link(p.at).map(|l| (l.id.clone(), l.group.clone())))
    }

    fn chosen(&self, l: &Link) -> bool {
        chosen(self.selected.as_deref(), &l.id, l.group.as_deref())
    }
}

impl Widget for &LinkLayer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.visible || self.opacity <= 0.0 {
            return;
        }
        let look = self.look;
        let clip = area.intersection(self.view.area()).intersection(buf.area);
        let plain = look
            .paint("link-layer.base.rest.line", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let selection = look.terminal(
            look.paint("link-layer.base.selected.line", "ink")
                .unwrap_or_else(|| look.color("map-selection")),
        );
        let mut order: Vec<&Link> = self.links.iter().collect();
        order.sort_by_key(|l| self.chosen(l));
        let mut chips: Vec<(&Link, (f64, f64))> = Vec::new();
        // Each flowing link's course, its comets' heads and its tone's ink.
        let mut flows: Vec<Flowing> = Vec::new();
        for l in order {
            let selected = self.chosen(l);
            let hovered = self.hovered.as_deref() == Some(l.id.as_str());
            let tone = tone_ink(look, &self.colors, l.tone, plain);
            let ink = if selected { selection } else { tone };
            let pen = if selected || hovered { Pen::Heavy } else { Pen::Light };
            let (pts, mid) = self.course(l);
            map::stroke_in(look, buf, clip, &pts, pen, ink, l.dashed.unwrap_or(self.dashed));
            let heads = self.comets(l);
            if !heads.is_empty() {
                flows.push((pts, heads, tone));
            }
            if l.measure.unwrap_or(self.measure) {
                chips.push((l, mid));
            }
        }
        // The flow over the lines: two cells of the heavy box a comet, in the link's tone.
        for (pts, heads, tone) in &flows {
            map::comets(look, buf, clip, pts, heads, 2, *tone);
        }
        chips.sort_by_key(|(l, _)| !self.chosen(l));
        let key = "link-layer.base.rest.chip";
        let paint = ChipPaint {
            ground: look.paint(key, "ground").unwrap_or_else(|| look.color("card")),
            ink: look.paint(key, "ink").unwrap_or_else(|| look.color("foreground")),
            ring: look.ring(key, "ring"),
            role: TextRole::Body,
        };
        let mut placed: Vec<Rect> = Vec::new();
        for (l, mid) in chips {
            // Only the chips whose middle is in view.
            let (mx, my) = (mid.0.floor(), mid.1.floor());
            if mx < clip.x as f64 || mx >= clip.right() as f64 || my < clip.y as f64 || my >= clip.bottom() as f64 {
                continue;
            }
            // On the row above the line's middle (the 8 px lift), or below it where that crowds
            // another measure or words an earlier layer drew (a zone's name, a ring's distance).
            let words = self.measured(l);
            let selected = self.chosen(l);
            let above = (my as u16).saturating_sub(1).max(clip.y);
            let below = (my as u16 + 1).min(clip.bottom() - 1);
            let rect = |y: u16| map::chip_rect(clip, mx as i64, y, &words);
            let crowded = |r: &Rect| placed.iter().any(|p| map::crowds(*p, *r)) || map::covers_words(buf, *r);
            let r = match [rect(above), rect(below)].into_iter().find(|r| !crowded(r)) {
                Some(r) => r,
                None if selected => rect(above),
                None => continue,
            };
            map::chip(look, buf, r, &words, &paint);
            placed.push(r);
        }
    }
}

/// A sensor's cone: a wedge from where it stands, turned to its bearing and opened to its width
/// (360 a whole disc).
#[derive(Debug, Clone, PartialEq)]
pub struct Cone {
    pub id: String,
    pub position: LonLat,
    /// Meters.
    pub range: f64,
    pub bearing: f64,
    pub width: f64,
    pub tone: MapTone,
}

impl Cone {
    pub fn new(id: impl Into<String>, position: LonLat, range: f64) -> Cone {
        Cone {
            id: id.into(),
            position,
            range,
            bearing: 0.0,
            width: 360.0,
            tone: MapTone::Plain,
        }
    }

    /// Turned to `bearing` and opened `width` degrees.
    pub fn sector(mut self, bearing: f64, width: f64) -> Self {
        self.bearing = bearing;
        self.width = width.clamp(0.0, 360.0);
        self
    }

    /// Its tone: an affiliation's, [`MapTone::Primary`], or plain.
    pub fn tone(mut self, tone: impl Into<MapTone>) -> Self {
        self.tone = tone.into();
        self
    }
}

/// Range rings: circles at given distances round a position, each written with its distance.
#[derive(Debug, Clone, PartialEq)]
pub struct RangeRings {
    pub id: String,
    pub position: LonLat,
    /// Meters.
    pub distances: Vec<f64>,
    pub tone: Option<Affiliation>,
    pub label_bearing: f64,
}

impl RangeRings {
    pub fn new(id: impl Into<String>, position: LonLat, distances: impl IntoIterator<Item = f64>) -> RangeRings {
        RangeRings {
            id: id.into(),
            position,
            distances: distances.into_iter().collect(),
            tone: None,
            label_bearing: 0.0,
        }
    }

    pub fn tone(mut self, tone: Affiliation) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn label_bearing(mut self, bearing: f64) -> Self {
        self.label_bearing = bearing;
        self
    }
}

/// A radar's beam turning round each cone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sweep {
    #[default]
    Off,
    /// Held three tenths of the way round its turn: motion reduced.
    Still,
    /// Turning: where it stands `ms` into the run.
    At(u64),
}

/// What sensors cover, under the tracks: cones and range rings. It answers no pointer.
#[derive(Debug, Clone)]
pub struct CoverageLayer<'a> {
    look: &'a Look,
    view: MapView,
    cones: &'a [Cone],
    rings: &'a [RangeRings],
    unit: Unit,
    labels: bool,
    visible: bool,
    sweep: Sweep,
    period: u64,
    trail: f64,
    colors: Vec<(MapTone, Rgba)>,
    opacity: f64,
}

impl<'a> CoverageLayer<'a> {
    pub fn new(look: &'a Look, view: MapView, cones: &'a [Cone], rings: &'a [RangeRings]) -> CoverageLayer<'a> {
        CoverageLayer {
            look,
            view,
            cones,
            rings,
            unit: Unit::Km,
            labels: true,
            visible: true,
            sweep: Sweep::Off,
            period: 4000,
            trail: 90.0,
            colors: Vec::new(),
            opacity: 1.0,
        }
    }

    /// Colors for the tones in place of their tokens (`colors`). A cone in one lays no wash, its
    /// edge carrying it; in sixteen colors it takes the terminal's default.
    pub fn colors(mut self, colors: impl IntoIterator<Item = (MapTone, Rgba)>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// How opaque the layer is (`opacity`): drawn whole above 0, and not at all at 0.
    pub fn opacity(mut self, opacity: f64) -> Self {
        self.opacity = opacity;
        self
    }

    pub fn unit(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }

    pub fn labels(mut self, on: bool) -> Self {
        self.labels = on;
        self
    }

    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }

    /// The beam; its period in ms (4000) and its trail in degrees (90).
    pub fn sweep(mut self, sweep: Sweep) -> Self {
        self.sweep = sweep;
        self
    }

    pub fn sweep_period(mut self, period_ms: u64, trail: f64) -> Self {
        self.period = period_ms.max(1);
        self.trail = trail;
        self
    }

    /// Where a cone's beam stands, in degrees from north, or nothing while it is past the
    /// sector's far edge (its trail leaving).
    pub fn beam(&self, cone: &Cone) -> Option<f64> {
        let share = match self.sweep {
            Sweep::Off => return None,
            Sweep::Still => 0.3,
            Sweep::At(ms) => {
                let start = (map::id_hash(&cone.id) % 1000) as f64 / 1000.0;
                ((ms % self.period) as f64 / self.period as f64 + start).fract()
            }
        };
        if cone.width >= 360.0 {
            return Some(share * 360.0);
        }
        let turn = cone.width + self.trail;
        let at = share * turn;
        (at <= cone.width).then(|| cone.bearing - cone.width / 2.0 + at)
    }

    fn outline(&self, cone: &Cone) -> Vec<(f64, f64)> {
        let whole = cone.width >= 360.0;
        let steps = ((cone.width / 5.0).ceil() as usize).max(2);
        let from = if whole { 0.0 } else { cone.bearing - cone.width / 2.0 };
        let mut pts: Vec<(f64, f64)> = Vec::new();
        if !whole {
            pts.push(self.view.point(cone.position));
        }
        for k in 0..=steps {
            let b = from + cone.width * k as f64 / steps as f64;
            pts.push(self.view.point(map::destination(cone.position, b, cone.range)));
        }
        if !whole {
            pts.push(self.view.point(cone.position));
        }
        pts
    }
}

impl Widget for &CoverageLayer<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.visible || self.opacity <= 0.0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let clip = area.intersection(self.view.area()).intersection(buf.area);
        let plain = |piece: &str, field: &str| {
            look.paint(&format!("coverage-layer.base.rest.{piece}"), field)
                .unwrap_or_else(|| look.color("muted-foreground"))
        };
        for cone in self.cones {
            let outline = self.outline(cone);
            let own = app_colored(&self.colors, cone.tone);
            // One wash whatever the bands, the nearest band's flat form: a plain cone's piece, a
            // toned one's variant; none in a color the app gives, nor in sixteen colors.
            let variant = format!("coverage-layer.{}.rest.container", cone.tone.key());
            let wash = (map::grounds(look) && !own)
                .then(|| match cone.tone {
                    MapTone::Plain => look.paint("coverage-layer.base.rest.cone", "ground"),
                    _ => look.paint(&variant, "ground"),
                })
                .flatten();
            if let Some(gr) = wash {
                for c in map::cells_inside(std::slice::from_ref(&outline), clip) {
                    buf[(c.x, c.y)].set_bg(t(gr));
                }
            }
            // The edge: a toned cone's variant's where the look lays washes, else its tone's.
            let edge = match look.paint(&variant, "edge") {
                Some(e) if !own && cone.tone != MapTone::Plain && map::grounds(look) => t(e),
                _ => tone_ink(look, &self.colors, cone.tone, plain("edge", "edge")),
            };
            map::stroke_in(look, buf, clip, &outline, Pen::Light, edge, false);
            if let Some(b) = self.beam(cone) {
                let ink = tone_ink(look, &self.colors, cone.tone, plain("sweep", "ground"));
                let end = map::destination(cone.position, b, cone.range);
                let pts = [self.view.point(cone.position), self.view.point(end)];
                map::stroke_in(look, buf, clip, &pts, Pen::Light, ink, false);
            }
        }
        for set in self.rings {
            let tone = set.tone.map_or(MapTone::Plain, MapTone::from);
            let ink = tone_ink(look, &self.colors, tone, plain("ring", "edge"));
            for &d in &set.distances {
                let pts: Vec<(f64, f64)> = (0..=72)
                    .map(|k| self.view.point(map::destination(set.position, k as f64 * 5.0, d)))
                    .collect();
                map::stroke_in(look, buf, clip, &pts, Pen::Light, ink, true);
            }
        }
        if !self.labels {
            return;
        }
        let key = "coverage-layer.base.rest.distance";
        let paint = ChipPaint {
            ground: look.paint(key, "ground").unwrap_or_else(|| look.color("card")),
            ink: look.paint(key, "ink").unwrap_or_else(|| look.color("muted-foreground")),
            ring: None,
            role: TextRole::Body,
        };
        for set in self.rings {
            for &d in &set.distances {
                let (x, y) = self.view.point(map::destination(set.position, set.label_bearing, d));
                let (x, y) = (x.floor(), y.floor());
                if x < clip.x as f64 || x >= clip.right() as f64 || y < clip.y as f64 || y >= clip.bottom() as f64 {
                    continue;
                }
                let words = round_distance_words(d, self.unit);
                let r = map::chip_rect(clip, x as i64, y as u16, &words);
                map::chip(look, buf, r, &words, &paint);
            }
        }
    }
}
