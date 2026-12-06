//! ClipTimeline, from sokkel-design `parts/clip-timeline`.
//!
//! The multi-track timeline of a video editor, in a box on the card: a row per track, its header
//! at the start (its kind's icon, its name and, with track toggles, Mute or Hide and Lock) and its
//! lane after it, under a ruler of timecode that fits the zoom. Clips are blocks in their color
//! with their label, an audio clip drawing its waveform and a title dashed; the chosen ones are
//! outlined. A press or a drag on the ruler, or a key, moves the playhead. With clip changes a
//! clip drags along its track or onto another of its kind and either end trims it, snapped, a card
//! at the pointer saying its new start or length, never landing on another clip. With drops a
//! thing the app carries from another part lands on a track that takes it.
//!
//! As the spec's `cells` note says (proposal c27, answered in sokkel-design 68629be):
//! - The box is the box glyphs in `border` on `card`, corners by `radius-surface`. Inside it the
//!   headers' column (176 px, 21 columns; 112 px, 13 columns, while the timeline's own width is
//!   under 640 px), ruled at its end with the box's down glyph, teed into the box's top and foot
//!   (`teeTop`, `teeBottom`), then the lanes.
//! - The ruler and the corner are one row (a bar is one row), ruled under by a row of the box's
//!   across glyph. The corner is the playhead's timecode a column in, in `foreground`. A labeled
//!   tick is the down glyph in `border-strong` on the ruler's row and its timecode in
//!   `muted-foreground` from the next column; its foot and each minor tick (a fifth of a step,
//!   while that is at least a column) are the box's `teeBottom` on the rule row, in
//!   `border-strong` and `border`. A step is the first that leaves a labeled tick its timecode and
//!   two columns, and at least 10 (`tickRoom`).
//! - A track is two rows (its header's name line and toggles' row; 56 px is no third), each track
//!   but the last ruled under by a rule row, teed into the box and crossed (`cross`) at the
//!   headers' rule. The header: the kind's icon (`film`, `audio-lines`, `type`) in
//!   `muted-foreground` a column in, the name a column after in the badge role, cut with an
//!   ellipsis; under them the toggles, parts/button's ghost icon buttons a column apart, pressed
//!   while on. A locked track's lane is on the lane's locked flat ground.
//! - A clip is the columns from its start to its end at the zoom (rounded, at least one), both
//!   rows, on its color's flat wash, `edge-start` and `edge-end` in its flat edge at its ends (a
//!   title's `dashed-down`), its label a column in on the first row in its ink and the badge role,
//!   a title's with `type` before it; an audio clip's waveform is the second row in
//!   `spark-levels`, the loudest of its columns' samples in eighths rounded up, a silent column
//!   blank, in its color's waveform ink (`clip-timeline.<color>.rest.waveform`, `solid`). The
//!   4 px inset is no cell. Faded (a carried clip, or on a muted or hidden track) its ground, edge
//!   and ink are its color's `faded.faded` forms, the waveform in the faded edge. Chosen, it is
//!   boxed in the heavy box glyphs in `primary` over the rule rows above and below it, over its
//!   neighbors. Keyboard focus is `focus-ring-start` and `focus-ring-end` in `ring` in the columns
//!   beside it on both rows, else, at the lanes' start, its label row in reverse video, and
//!   reverse video without color.
//! - The playhead is its column in `primary`: the down glyph on the ruler's row and over every
//!   lane, the box's `cross` on the rule rows, `playhead-knob` on the ruler's rule row. Over a
//!   clip's label letter or a waveform level the cell keeps its glyph, in `primary` on the clip's
//!   ground. Keyboard focus on the knob is the ring's two glyphs beside it.
//! - A grip is a clip's end column (gripWidth 8 px) while the clip is three columns or more; under
//!   the pointer it is on the clip's flat edge (the ink at 25 percent has no opaque form). A drag
//!   draws the landing, a dashed box (`dashed-across`, `dashed-down`, corners by
//!   `radius-control`) over the target lane's two rows in `primary` (washed in the arriving flat
//!   ground for a thing from outside), in `destructive` when blocked; the snap line, the down
//!   glyph in `ring` down every lane; and the card, a box at the pointer a column right of and a
//!   row below it (cardOffset), saying the start or the length.
//! - The keys are the spec's but Alt+Left and Alt+Right (no part answers an Alt chord): `,` and
//!   `.` move the chosen clips a frame. PageDown and PageUp move the playhead a second, and so
//!   does Shift with an arrow where the terminal reports it ([`KeyPress::shift`]); Shift with
//!   Delete or Backspace ripples there ([`ClipTimelineEvent::Delete`]'s `true`), and no typed key
//!   stands for it, so where Shift does not arrive the ripple is the app's to offer. Ctrl or Shift
//!   with Enter, Ctrl with Space, adds a clip or takes it away. The zoom is the app's (`zoom`, its
//!   buttons [`zoom_step`] and the fit): a terminal reports no Ctrl with the wheel; the wheel
//!   scrolls the tracks. What the spec says to a screen reader is said in the status line
//!   (`ClipTimelineState::said`, [`ClipTimeline::tip`]).

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::cells::{self, PX_PER_COL};
use crate::issue_count::grouped;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// The headers' column from 640 px (`layout.headerWidth`), and below it (`headerWidthNarrow`).
const HEADER_PX: f64 = 176.0;
const HEADER_NARROW_PX: f64 = 112.0;
/// The width under which the headers narrow (640 px).
const NARROW_PX: f64 = 640.0;
/// The least room a labeled tick takes (`layout.tickRoom`).
const TICK_ROOM_PX: f64 = 88.0;
/// Minor ticks are drawn while a fifth of a step is at least this wide (`layout.minorTickMin`).
const MINOR_TICK_PX: f64 = 8.0;
/// How near an edge comes before it snaps (`layout.snapReach`).
const SNAP_REACH_PX: f64 = 8.0;
/// The grip at each end of a clip (`layout.gripWidth`).
const GRIP_PX: f64 = 8.0;
/// The fit's floor and its room (`layout.fitPixelsPerSecond`, `layout.fitRoom`).
const FIT_PPS: f64 = 16.0;
const FIT_ROOM: f64 = 960.0;
/// The lanes' width taken until the timeline is drawn (`layout.defaultRoom`).
const DEFAULT_ROOM: f64 = 640.0;
/// The narrowest and widest zoom asked for (`layout.zoomMin`, `layout.zoomMax`).
pub const ZOOM_MIN: f64 = 0.05;
pub const ZOOM_MAX: f64 = 600.0;
/// The tick steps past the frame steps, in seconds.
const SECOND_STEPS: [f64; 13] = [
    1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0,
];
const NEAR: f64 = 1e-6;

/// What a track holds: its icon, its clips' color by default and which clips may move onto it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipTrackKind {
    Video,
    Audio,
    Title,
}

impl ClipTrackKind {
    fn color(self) -> ClipColor {
        match self {
            ClipTrackKind::Video => ClipColor::Blue,
            ClipTrackKind::Audio => ClipColor::Green,
            ClipTrackKind::Title => ClipColor::Violet,
        }
    }
}

/// A clip's color, one of the kind colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipColor {
    Blue,
    Green,
    Jade,
    Pink,
    Teal,
    Violet,
}

impl ClipColor {
    /// The variant's name in the paints (`clip-timeline.<color>.rest.container`).
    pub fn key(self) -> &'static str {
        match self {
            ClipColor::Blue => "blue",
            ClipColor::Green => "green",
            ClipColor::Jade => "jade",
            ClipColor::Pink => "pink",
            ClipColor::Teal => "teal",
            ClipColor::Violet => "violet",
        }
    }
}

/// A track: `{ id, name, kind, muted?, locked?, hidden? }`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipTrack {
    pub id: String,
    pub name: String,
    pub kind: ClipTrackKind,
    pub muted: bool,
    pub locked: bool,
    pub hidden: bool,
}

impl ClipTrack {
    pub fn new(id: impl Into<String>, name: impl Into<String>, kind: ClipTrackKind) -> ClipTrack {
        ClipTrack {
            id: id.into(),
            name: name.into(),
            kind,
            muted: false,
            locked: false,
            hidden: false,
        }
    }

    pub fn muted(mut self, on: bool) -> Self {
        self.muted = on;
        self
    }

    pub fn locked(mut self, on: bool) -> Self {
        self.locked = on;
        self
    }

    pub fn hidden(mut self, on: bool) -> Self {
        self.hidden = on;
        self
    }
}

/// A clip: `{ id, track, start, duration, inPoint?, sourceDuration?, label, color?, waveform? }`,
/// times in seconds; the waveform is the loudness of the clip's whole source from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub id: String,
    pub track: String,
    pub start: f64,
    pub duration: f64,
    pub in_point: Option<f64>,
    pub source_duration: Option<f64>,
    pub label: String,
    pub color: Option<ClipColor>,
    pub waveform: Vec<f64>,
}

impl Clip {
    pub fn new(
        id: impl Into<String>,
        track: impl Into<String>,
        start: f64,
        duration: f64,
        label: impl Into<String>,
    ) -> Clip {
        Clip {
            id: id.into(),
            track: track.into(),
            start,
            duration,
            in_point: None,
            source_duration: None,
            label: label.into(),
            color: None,
            waveform: Vec::new(),
        }
    }

    pub fn in_point(mut self, at: f64) -> Self {
        self.in_point = Some(at);
        self
    }

    pub fn source_duration(mut self, seconds: f64) -> Self {
        self.source_duration = Some(seconds);
        self
    }

    pub fn color(mut self, color: ClipColor) -> Self {
        self.color = Some(color);
        self
    }

    pub fn waveform(mut self, levels: impl IntoIterator<Item = f64>) -> Self {
        self.waveform = levels.into_iter().collect();
        self
    }

    pub fn end(&self) -> f64 {
        self.start + self.duration
    }
}

/// What a move or a trim changed of a clip (`onClipsChange`): only what changed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClipChange {
    pub id: String,
    pub start: Option<f64>,
    pub duration: Option<f64>,
    pub in_point: Option<f64>,
    pub track: Option<String>,
}

/// A header's toggle as heard (`onTrackChange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackToggle {
    Muted(bool),
    Hidden(bool),
    Locked(bool),
}

/// Where a thing carried from another part is: over the timeline at a cell (a pointer), or on a
/// track at the playhead (the keyboard).
#[derive(Debug, Clone, PartialEq)]
pub enum ArrivalPlace {
    At(Position),
    Track(String),
}

/// A thing the app carries from another part of the same drag area, while it is over the
/// timeline: its label (said in `dropped` and `blocked`) and how long it lasts once dropped, when
/// known (`dropDuration`).
#[derive(Debug, Clone, PartialEq)]
pub struct Arrival {
    pub label: String,
    pub duration: Option<f64>,
    pub place: ArrivalPlace,
}

impl Arrival {
    pub fn new(label: impl Into<String>, duration: Option<f64>, place: ArrivalPlace) -> Arrival {
        Arrival {
            label: label.into(),
            duration,
            place,
        }
    }
}

/// A thing from outside let go on a track (`onDrop`): `at` in seconds, snapped.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipDrop {
    pub label: String,
    pub track: String,
    pub at: f64,
}

/// The timeline's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipTimelineWords {
    pub label: String,
    pub playhead: String,
    pub kind_video: String,
    pub kind_audio: String,
    pub kind_title: String,
    pub mute: String,
    pub lock: String,
    pub hide: String,
    /// `{label}`, `{start}` and `{end}` written in.
    pub clip: String,
    pub start: String,
    pub length: String,
    pub moved: String,
    pub moved_to: String,
    pub trimmed: String,
    pub split: String,
    pub deleted_one: String,
    pub deleted_other: String,
    pub deleted_ripple_one: String,
    pub deleted_ripple_other: String,
    pub blocked: String,
    pub dropped: String,
    pub at: String,
    pub zoom_in: String,
    pub zoom_out: String,
    pub zoom_fit: String,
}

impl Default for ClipTimelineWords {
    fn default() -> ClipTimelineWords {
        ClipTimelineWords {
            label: "Timeline".into(),
            playhead: "Playhead".into(),
            kind_video: "Video".into(),
            kind_audio: "Audio".into(),
            kind_title: "Title".into(),
            mute: "Mute".into(),
            lock: "Lock".into(),
            hide: "Hide".into(),
            clip: "{label}, {start} to {end}".into(),
            start: "Start {at}".into(),
            length: "Length {length}".into(),
            moved: "{clip} moved to {at}".into(),
            moved_to: "{clip} moved to {track} at {at}".into(),
            trimmed: "{clip} trimmed to {length}".into(),
            split: "{clip} split at {at}".into(),
            deleted_one: "Clip deleted".into(),
            deleted_other: "{count} clips deleted".into(),
            deleted_ripple_one: "Clip deleted, the gap closed".into(),
            deleted_ripple_other: "{count} clips deleted, the gap closed".into(),
            blocked: "{clip} cannot go there".into(),
            dropped: "{item} added to {track} at {at}".into(),
            at: "Playhead at {at}".into(),
            zoom_in: "Zoom in".into(),
            zoom_out: "Zoom out".into(),
            zoom_fit: "Fit".into(),
        }
    }
}

impl ClipTimelineWords {
    /// A word by its message id (`clipTimeline.mute`). `clipTimeline.moved` is the move along the
    /// track and `clipTimeline.deleted` the plain delete's `other` form, as one id says both.
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "clipTimeline.label" => &self.label,
            "clipTimeline.playhead" => &self.playhead,
            "clipTimeline.kinds.video" => &self.kind_video,
            "clipTimeline.kinds.audio" => &self.kind_audio,
            "clipTimeline.kinds.title" => &self.kind_title,
            "clipTimeline.mute" => &self.mute,
            "clipTimeline.lock" => &self.lock,
            "clipTimeline.hide" => &self.hide,
            "clipTimeline.clip" => &self.clip,
            "clipTimeline.start" => &self.start,
            "clipTimeline.length" => &self.length,
            "clipTimeline.moved" => &self.moved,
            "clipTimeline.trimmed" => &self.trimmed,
            "clipTimeline.split" => &self.split,
            "clipTimeline.deleted" => &self.deleted_other,
            "clipTimeline.blocked" => &self.blocked,
            "clipTimeline.dropped" => &self.dropped,
            "clipTimeline.at" => &self.at,
            "clipTimeline.zoomIn" => &self.zoom_in,
            "clipTimeline.zoomOut" => &self.zoom_out,
            "clipTimeline.zoomFit" => &self.zoom_fit,
            _ => return None,
        })
    }

    pub fn kind(&self, kind: ClipTrackKind) -> &str {
        match kind {
            ClipTrackKind::Video => &self.kind_video,
            ClipTrackKind::Audio => &self.kind_audio,
            ClipTrackKind::Title => &self.kind_title,
        }
    }

    pub fn clip(&self, label: &str, start: &str, end: &str) -> String {
        self.clip
            .replace("{label}", label)
            .replace("{start}", start)
            .replace("{end}", end)
    }

    pub fn start(&self, at: &str) -> String {
        self.start.replace("{at}", at)
    }

    pub fn length(&self, length: &str) -> String {
        self.length.replace("{length}", length)
    }

    /// `moved`, or `movedTo` when the clip went onto another track.
    pub fn moved(&self, clip: &str, at: &str, track: Option<&str>) -> String {
        match track {
            Some(track) => self
                .moved_to
                .replace("{clip}", clip)
                .replace("{track}", track)
                .replace("{at}", at),
            None => self.moved.replace("{clip}", clip).replace("{at}", at),
        }
    }

    pub fn trimmed(&self, clip: &str, length: &str) -> String {
        self.trimmed.replace("{clip}", clip).replace("{length}", length)
    }

    pub fn split(&self, clip: &str, at: &str) -> String {
        self.split.replace("{clip}", clip).replace("{at}", at)
    }

    /// `deleted`, or `deletedRipple` with the gap closed; the count grouped (`1,200`).
    pub fn deleted(&self, count: usize, ripple: bool) -> String {
        let form = match (ripple, count == 1) {
            (false, true) => &self.deleted_one,
            (false, false) => &self.deleted_other,
            (true, true) => &self.deleted_ripple_one,
            (true, false) => &self.deleted_ripple_other,
        };
        form.replace("{count}", &grouped(count))
    }

    pub fn blocked(&self, clip: &str) -> String {
        self.blocked.replace("{clip}", clip)
    }

    pub fn dropped(&self, item: &str, track: &str, at: &str) -> String {
        self.dropped
            .replace("{item}", item)
            .replace("{track}", track)
            .replace("{at}", at)
    }

    pub fn at(&self, at: &str) -> String {
        self.at.replace("{at}", at)
    }
}

/// A time as timecode, `HH:MM:SS:FF`, at `fps` frames a second.
pub fn timecode(seconds: f64, fps: f64) -> String {
    let rate = fps.round().max(1.0) as u64;
    let frames = (seconds.max(0.0) * rate as f64).round() as u64;
    let whole = frames / rate;
    let digits = (rate - 1).to_string().len().max(2);
    format!(
        "{:02}:{:02}:{:02}:{:0digits$}",
        whole / 3600,
        whole % 3600 / 60,
        whole % 60,
        frames % rate,
    )
}

/// The zoom at which a timeline `length` seconds long fits lanes `room` px wide, never tighter
/// than 16 px a second, or than `length` fitted to 960 px when that is tighter still.
pub fn fit_zoom(room: f64, length: f64) -> f64 {
    let span = length.max(1.0);
    (room / span).max(FIT_PPS.min(FIT_ROOM / span))
}

/// The next zoom an app's button asks for (`zoomIn`, `zoomOut`): `steps` steps of a quarter in,
/// or out below zero, held between [`ZOOM_MIN`] and [`ZOOM_MAX`].
pub fn zoom_step(pps: f64, steps: i32) -> f64 {
    (pps * 1.25f64.powi(steps)).clamp(ZOOM_MIN, ZOOM_MAX)
}

/// Where a clip of `duration` asked to start at `start` lands among the clips of its track, never
/// on one: where asked when free, else the nearest free place beside a clip in the way within the
/// clip's own length, else `None`.
pub fn place_clip(start: f64, duration: f64, others: &[(f64, f64)]) -> Option<f64> {
    let asked = start.max(0.0);
    let free = |at: f64| {
        at >= -NEAR
            && others
                .iter()
                .all(|&(s, d)| at + duration <= s + NEAR || at >= s + d - NEAR)
    };
    if free(asked) {
        return Some(asked);
    }
    let mut best: Option<f64> = None;
    for &(s, d) in others {
        for at in [s + d, s - duration] {
            if free(at) && best.is_none_or(|b| (at - asked).abs() < (b - asked).abs()) {
                best = Some(at);
            }
        }
    }
    best.filter(|b| (b - asked).abs() <= duration)
}

/// The content column of a time at a zoom.
fn col_of(t: f64, pps: f64) -> i32 {
    (t * pps / PX_PER_COL).round() as i32
}

/// The time at a content column.
fn time_of(col: f64, pps: f64) -> f64 {
    col * PX_PER_COL / pps
}

/// The target nearest `time` within `reach`.
fn nearest(time: f64, targets: &[f64], reach: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for &t in targets {
        let d = (t - time).abs();
        if d <= reach && best.is_none_or(|b| d < (b - time).abs()) {
            best = Some(t);
        }
    }
    best
}

/// A stop Tab reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipFocus {
    /// A header's toggle: the track, and Lock (`true`) or Mute or Hide (`false`).
    Toggle(usize, bool),
    /// The playhead's knob.
    Playhead,
    /// A clip, by its id.
    Clip(String),
}

/// Which part of a clip a pointer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Move,
    Start,
    End,
}

/// A pointer carrying a clip or one of its ends.
#[derive(Debug, Clone, PartialEq)]
struct Carry {
    id: String,
    grip: Grip,
    from: Position,
    point: Position,
    carrying: bool,
}

/// Where a drag would put its clip.
#[derive(Debug, Clone, PartialEq)]
struct Proposal {
    id: String,
    grip: Grip,
    start: f64,
    duration: f64,
    in_point: f64,
    track: String,
    fits: bool,
    snapped: Option<f64>,
}

/// Where a thing from outside would land.
#[derive(Debug, Clone, PartialEq)]
struct Landing {
    track: String,
    start: f64,
    duration: Option<f64>,
    fits: bool,
    snapped: Option<f64>,
}

/// Where the last frame drew things, for the pointer and the keys between frames.
#[derive(Debug, Clone, Default)]
struct Drawn {
    /// The lanes in sight: their columns, and the rows from the ruler down to the last lane.
    lanes: Rect,
    ruler_y: u16,
    /// Each track in sight: its index and its first row.
    tracks: Vec<(usize, u16)>,
    toggles: Vec<(ClipFocus, Rect)>,
    pps: f64,
    area: Rect,
}

/// The focus, the scroll, the pointer's carry and what the timeline said, kept by the app.
#[derive(Debug, Clone, Default)]
pub struct ClipTimelineState {
    pub focus: Option<ClipFocus>,
    /// The lanes scrolled sideways, in columns, and down, in tracks.
    pub scroll_x: u16,
    pub scroll_y: u16,
    /// What the last change said (`moved`, `blocked`, `at`, ...), for the status line, until the
    /// next.
    pub said: Option<String>,
    /// A thing the app carries from another part, while it is over the timeline.
    pub arrival: Option<Arrival>,
    hovered: Option<(String, Grip)>,
    carry: Option<Carry>,
    scrubbing: bool,
    drawn: Drawn,
}

impl ClipTimelineState {
    pub fn focused(mut self, focus: ClipFocus) -> Self {
        self.focus = Some(focus);
        self
    }

    /// The lanes scrolled sideways by `x` columns (held to their end) and down by `y` tracks.
    pub fn scrolled(mut self, x: u16, y: u16) -> Self {
        self.scroll_x = x;
        self.scroll_y = y;
        self
    }

    /// The pointer over a clip's grip.
    pub fn hovering(mut self, clip: impl Into<String>, grip: Grip) -> Self {
        self.hovered = Some((clip.into(), grip));
        self
    }

    /// Whether a pointer carries a clip or one of its ends.
    pub fn dragging(&self) -> bool {
        self.carry.as_ref().is_some_and(|c| c.carrying)
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq)]
pub enum ClipTimelineEvent {
    Ignored,
    /// Focus, the hover, the scroll or a carry moved; draw again.
    Moved,
    /// Where the playhead goes, on a frame (`onPlayheadChange`).
    Playhead(f64),
    /// The clips chosen (`onSelectedChange`).
    Selected(Vec<String>),
    /// A move or a trim (`onClipsChange`).
    Clips(Vec<ClipChange>),
    /// The chosen clips the playhead stands inside, split at that time (`onSplit`).
    Split(Vec<String>, f64),
    /// The chosen clips not on a locked track (`onDelete`), and whether Shift asks to close the
    /// gap they leave (ripple).
    Delete(Vec<String>, bool),
    /// A header's toggle (`onTrackChange`): the track's id and what it asks.
    Track(String, TrackToggle),
    /// A thing from outside let go on a track (`onDrop`).
    Dropped(ClipDrop),
}

/// Which things from outside a track takes (`accepts`).
pub type ClipAccepts = dyn Fn(&Arrival, &ClipTrack) -> bool;

/// The multi-track timeline. Build it each frame and draw it with its state.
pub struct ClipTimeline<'a> {
    look: &'a Look,
    tracks: &'a [ClipTrack],
    clips: &'a [Clip],
    duration: f64,
    playhead: f64,
    selected: Vec<String>,
    selects: bool,
    changes: bool,
    splits: bool,
    deletes: bool,
    drops: bool,
    toggles: bool,
    accepts: Option<&'a ClipAccepts>,
    zoom: Option<f64>,
    fps: f64,
    snap: bool,
    words: ClipTimelineWords,
}

impl<'a> ClipTimeline<'a> {
    pub fn new(look: &'a Look, tracks: &'a [ClipTrack], clips: &'a [Clip], duration: f64) -> ClipTimeline<'a> {
        ClipTimeline {
            look,
            tracks,
            clips,
            duration,
            playhead: 0.0,
            selected: Vec::new(),
            selects: false,
            changes: false,
            splits: false,
            deletes: false,
            drops: false,
            toggles: false,
            accepts: None,
            zoom: None,
            fps: 30.0,
            snap: true,
            words: ClipTimelineWords::default(),
        }
    }

    /// Where the playhead stands, in seconds.
    pub fn playhead(mut self, at: f64) -> Self {
        self.playhead = at;
        self
    }

    /// The ids of the clips chosen.
    pub fn selected(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.selected = ids.into_iter().map(Into::into).collect();
        self
    }

    /// A press or Enter chooses (`onSelectedChange`).
    pub fn selects(mut self, on: bool) -> Self {
        self.selects = on;
        self
    }

    /// Clips move and trim (`onClipsChange`); without it they are read-only.
    pub fn changes(mut self, on: bool) -> Self {
        self.changes = on;
        self
    }

    /// S splits (`onSplit`).
    pub fn splits(mut self, on: bool) -> Self {
        self.splits = on;
        self
    }

    /// Delete and Backspace delete (`onDelete`).
    pub fn deletes(mut self, on: bool) -> Self {
        self.deletes = on;
        self
    }

    /// Things from other parts land (`onDrop`).
    pub fn drops(mut self, on: bool) -> Self {
        self.drops = on;
        self
    }

    /// Which things from outside a track takes; every one without it. A locked track takes none.
    pub fn accepts(mut self, accepts: &'a ClipAccepts) -> Self {
        self.accepts = Some(accepts);
        self
    }

    /// The headers draw their toggles (`onTrackChange`).
    pub fn track_toggles(mut self, on: bool) -> Self {
        self.toggles = on;
        self
    }

    /// How wide a second is drawn, in px; left out, the fit.
    pub fn zoom(mut self, pps: f64) -> Self {
        self.zoom = Some(pps.clamp(ZOOM_MIN, ZOOM_MAX));
        self
    }

    pub fn fps(mut self, fps: f64) -> Self {
        self.fps = fps;
        self
    }

    pub fn snap(mut self, on: bool) -> Self {
        self.snap = on;
        self
    }

    pub fn words(mut self, words: ClipTimelineWords) -> Self {
        self.words = words;
        self
    }

    fn frame(&self) -> f64 {
        1.0 / self.fps.round().max(1.0)
    }

    fn to_frame(&self, t: f64) -> f64 {
        (t / self.frame()).round() * self.frame()
    }

    fn tc(&self, t: f64) -> String {
        timecode(t, self.fps)
    }

    /// The timeline's length: its duration, or further when a clip reaches further.
    pub fn length(&self) -> f64 {
        self.clips.iter().map(Clip::end).fold(self.duration.max(0.0), f64::max)
    }

    fn track(&self, id: &str) -> Option<&ClipTrack> {
        self.tracks.iter().find(|t| t.id == id)
    }

    fn clip(&self, id: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    fn locked(&self, clip: &Clip) -> bool {
        self.track(&clip.track).is_some_and(|t| t.locked)
    }

    fn color(&self, clip: &Clip) -> ClipColor {
        clip.color
            .or_else(|| self.track(&clip.track).map(|t| t.kind.color()))
            .unwrap_or(ClipColor::Blue)
    }

    fn chosen(&self) -> Vec<&Clip> {
        self.clips.iter().filter(|c| self.selected.contains(&c.id)).collect()
    }

    /// The headers' column in columns, by the timeline's own width.
    pub fn header_width(&self, width: u16) -> u16 {
        if width as f64 * PX_PER_COL < NARROW_PX {
            cells::cols(HEADER_NARROW_PX)
        } else {
            cells::cols(HEADER_PX)
        }
    }

    /// Its rows: the box's two, the ruler and its rule, two a track and a rule between tracks.
    pub fn height(&self) -> u16 {
        let n = self.tracks.len() as u16;
        4 + (n * 3).saturating_sub(1)
    }

    /// The lanes' width in columns for an area, and the zoom it draws at: the one given, or the
    /// fit (`onFitChange` hears [`ClipTimeline::fit`]).
    pub fn fit(&self, area: Rect) -> f64 {
        let room = self.lanes_width(area) as f64 * PX_PER_COL;
        fit_zoom(if room > 0.0 { room } else { DEFAULT_ROOM }, self.length())
    }

    fn lanes_width(&self, area: Rect) -> u16 {
        area.width.saturating_sub(3 + self.header_width(area.width))
    }

    fn pps(&self, area: Rect) -> f64 {
        self.zoom.unwrap_or_else(|| self.fit(area))
    }

    /// The step between labeled ticks: the first that leaves a tick its timecode and two columns,
    /// and at least tickRoom.
    pub fn tick_step(&self, pps: f64) -> f64 {
        let room = (cells::cols(TICK_ROOM_PX) as f64).max(text::width(&self.tc(0.0)) as f64 + 2.0) * PX_PER_COL;
        let f = self.frame();
        [f, 2.0 * f, 5.0 * f, 10.0 * f]
            .into_iter()
            .chain(SECOND_STEPS)
            .find(|s| s * pps >= room - NEAR)
            .unwrap_or(3600.0)
    }

    /// The stops Tab reaches, in order: the toggles, the knob, each clip by track and start.
    fn stops(&self) -> Vec<ClipFocus> {
        let mut stops = Vec::new();
        if self.toggles {
            for k in 0..self.tracks.len() {
                stops.push(ClipFocus::Toggle(k, false));
                stops.push(ClipFocus::Toggle(k, true));
            }
        }
        stops.push(ClipFocus::Playhead);
        for t in self.tracks {
            let mut on: Vec<&Clip> = self.clips.iter().filter(|c| c.track == t.id).collect();
            on.sort_by(|a, b| a.start.total_cmp(&b.start));
            stops.extend(on.into_iter().map(|c| ClipFocus::Clip(c.id.clone())));
        }
        stops
    }

    fn toggle_button(&self, k: usize, lock: bool) -> Button<'a> {
        let g = self.look.glyphs();
        let t = &self.tracks[k];
        let (glyph, label, on) = match (lock, t.kind) {
            (true, _) => (
                if t.locked { g.lock } else { g.lock_open },
                self.words.lock.clone(),
                t.locked,
            ),
            (false, ClipTrackKind::Audio) => (
                if t.muted { g.volume_off } else { g.volume },
                self.words.mute.clone(),
                t.muted,
            ),
            (false, _) => (
                if t.hidden { g.eye_off } else { g.eye },
                self.words.hide.clone(),
                t.hidden,
            ),
        };
        Button::icon(self.look, glyph, label)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Xs)
            .pressed(on)
    }

    fn toggle_event(&self, k: usize, lock: bool) -> ClipTimelineEvent {
        let t = &self.tracks[k];
        let ask = match (lock, t.kind) {
            (true, _) => TrackToggle::Locked(!t.locked),
            (false, ClipTrackKind::Audio) => TrackToggle::Muted(!t.muted),
            (false, _) => TrackToggle::Hidden(!t.hidden),
        };
        ClipTimelineEvent::Track(t.id.clone(), ask)
    }

    /// What the status line says while a stop has focus: a clip's name and times, the playhead's
    /// time, a toggle's name.
    pub fn tip(&self, state: &ClipTimelineState) -> Option<String> {
        match state.focus.as_ref()? {
            ClipFocus::Clip(id) => {
                let c = self.clip(id)?;
                Some(self.words.clip(&c.label, &self.tc(c.start), &self.tc(c.end())))
            }
            ClipFocus::Playhead => Some(self.words.at(&self.tc(self.playhead))),
            ClipFocus::Toggle(k, lock) => self
                .tracks
                .get(*k)
                .map(|_| self.toggle_button(*k, *lock))
                .and_then(|b| b.tip())
                .map(|t| t.words),
        }
    }

    fn seek(&self, state: &mut ClipTimelineState, t: f64, by_key: bool) -> ClipTimelineEvent {
        let reach = if state.drawn.pps > 0.0 {
            let cols = (col_of(self.length(), state.drawn.pps)).max(state.drawn.lanes.width as i32);
            time_of(cols as f64, state.drawn.pps)
        } else {
            self.length()
        };
        let at = self.to_frame(t).clamp(0.0, self.to_frame(reach));
        if by_key {
            state.said = Some(self.words.at(&self.tc(at)));
            self.reveal_time(state, at);
        }
        ClipTimelineEvent::Playhead(at)
    }

    /// Scrolls the lanes so a time is in sight, a quarter in from the side it was off.
    fn reveal_time(&self, state: &mut ClipTimelineState, t: f64) {
        let d = &state.drawn;
        if d.pps <= 0.0 || d.lanes.width == 0 {
            return;
        }
        let c = col_of(t, d.pps);
        let (left, w) = (state.scroll_x as i32, d.lanes.width as i32);
        if c < left {
            state.scroll_x = (c - w / 4).max(0) as u16;
        } else if c >= left + w {
            state.scroll_x = (c - w * 3 / 4).max(0) as u16;
        }
    }

    fn reveal_clip(&self, state: &mut ClipTimelineState, id: &str) {
        let Some(c) = self.clip(id) else { return };
        if let Some(k) = self.tracks.iter().position(|t| t.id == c.track) {
            let shown = state.drawn.tracks.len().max(1) as u16;
            let k = k as u16;
            if k < state.scroll_y {
                state.scroll_y = k;
            } else if k >= state.scroll_y + shown && !state.drawn.tracks.is_empty() {
                state.scroll_y = k + 1 - shown;
            }
        }
        let d = &state.drawn;
        if d.pps > 0.0 && d.lanes.width > 0 {
            let (a, b) = (col_of(c.start, d.pps), col_of(c.end(), d.pps));
            let (left, w) = (state.scroll_x as i32, d.lanes.width as i32);
            if a < left + 1 {
                state.scroll_x = (a - 1).max(0) as u16;
            } else if b > left + w - 1 {
                state.scroll_x = (b - w + 1).min(a - 1).max(0) as u16;
            }
        }
    }

    fn choose(&self, id: &str, adding: bool) -> ClipTimelineEvent {
        if !self.selects {
            return ClipTimelineEvent::Ignored;
        }
        if !adding {
            return ClipTimelineEvent::Selected(vec![id.to_string()]);
        }
        let mut next = self.selected.clone();
        match next.iter().position(|s| s == id) {
            Some(k) => {
                next.remove(k);
            }
            None => next.push(id.to_string()),
        }
        ClipTimelineEvent::Selected(next)
    }

    /// Moves the chosen clips a frame along their tracks, all or none.
    fn nudge(&self, state: &mut ClipTimelineState, by: f64) -> ClipTimelineEvent {
        let chosen = self.chosen();
        if !self.changes || chosen.is_empty() {
            return ClipTimelineEvent::Ignored;
        }
        let mut changes = Vec::new();
        for c in &chosen {
            let start = self.to_frame(c.start + by);
            let others: Vec<(f64, f64)> = self
                .clips
                .iter()
                .filter(|o| o.track == c.track && o.id != c.id)
                .map(|o| (o.start, o.duration))
                .collect();
            let placed = place_clip(start, c.duration, &others);
            if self.locked(c) || start < -NEAR || placed.is_none_or(|p| (p - start).abs() > NEAR) {
                state.said = Some(self.words.blocked(&c.label));
                return ClipTimelineEvent::Moved;
            }
            changes.push(ClipChange {
                id: c.id.clone(),
                start: Some(start.max(0.0)),
                ..ClipChange::default()
            });
        }
        if chosen.len() == 1 {
            state.said = Some(
                self.words
                    .moved(&chosen[0].label, &self.tc(changes[0].start.unwrap_or(0.0)), None),
            );
        }
        ClipTimelineEvent::Clips(changes)
    }

    fn split(&self, state: &mut ClipTimelineState) -> ClipTimelineEvent {
        if !self.splits {
            return ClipTimelineEvent::Ignored;
        }
        let at = self.to_frame(self.playhead);
        let ids: Vec<&Clip> = self
            .chosen()
            .into_iter()
            .filter(|c| !self.locked(c) && at > c.start + NEAR && at < c.end() - NEAR)
            .collect();
        if ids.is_empty() {
            return ClipTimelineEvent::Ignored;
        }
        state.said = Some(
            ids.iter()
                .map(|c| self.words.split(&c.label, &self.tc(at)))
                .collect::<Vec<_>>()
                .join(". "),
        );
        ClipTimelineEvent::Split(ids.into_iter().map(|c| c.id.clone()).collect(), at)
    }

    /// A frame, or with Shift a second: what an arrow moves the playhead.
    fn step(&self, shift: bool) -> f64 {
        if shift { 1.0 } else { self.frame() }
    }

    fn delete(&self, state: &mut ClipTimelineState, ripple: bool) -> ClipTimelineEvent {
        if !self.deletes {
            return ClipTimelineEvent::Ignored;
        }
        let ids: Vec<String> = self
            .chosen()
            .into_iter()
            .filter(|c| !self.locked(c))
            .map(|c| c.id.clone())
            .collect();
        if ids.is_empty() {
            return ClipTimelineEvent::Ignored;
        }
        state.said = Some(self.words.deleted(ids.len(), ripple));
        if matches!(&state.focus, Some(ClipFocus::Clip(id)) if ids.contains(id)) {
            state.focus = Some(ClipFocus::Playhead);
        }
        ClipTimelineEvent::Delete(ids, ripple)
    }

    /// A key. Tab and Shift+Tab walk the stops; past them it is the app's.
    pub fn handle(&self, state: &mut ClipTimelineState, key: KeyPress) -> ClipTimelineEvent {
        if key.alt {
            return ClipTimelineEvent::Ignored;
        }
        if key.is(Key::Escape) && state.carry.is_some() {
            state.carry = None;
            return ClipTimelineEvent::Moved;
        }
        let stops = self.stops();
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let at = state.focus.as_ref().and_then(|f| stops.iter().position(|s| s == f));
            let next = match (at, key.is(Key::Tab)) {
                (None, true) => Some(0),
                (None, false) => stops.len().checked_sub(1),
                (Some(k), true) => Some(k + 1),
                (Some(k), false) => k.checked_sub(1),
            };
            return match next.and_then(|n| stops.get(n)) {
                Some(f) => {
                    state.focus = Some(f.clone());
                    if let ClipFocus::Clip(id) = f {
                        self.reveal_clip(state, id);
                    }
                    if let ClipFocus::Toggle(k, _) = f {
                        self.reveal_track(state, *k);
                    }
                    if *f == ClipFocus::Playhead {
                        self.reveal_time(state, self.playhead);
                    }
                    ClipTimelineEvent::Moved
                }
                None => {
                    state.focus = None;
                    ClipTimelineEvent::Ignored
                }
            };
        }
        let Some(focus) = state.focus.clone() else {
            return ClipTimelineEvent::Ignored;
        };
        match (key.key, key.ctrl) {
            (Key::Enter | Key::Char(' '), ctrl) => match focus {
                ClipFocus::Clip(id) => self.choose(&id, ctrl || key.shift),
                ClipFocus::Toggle(k, lock) if !ctrl && k < self.tracks.len() => self.toggle_event(k, lock),
                _ => ClipTimelineEvent::Ignored,
            },
            (Key::Left, false) => self.seek(state, self.playhead - self.step(key.shift), true),
            (Key::Right, false) => self.seek(state, self.playhead + self.step(key.shift), true),
            (Key::PageUp, false) => self.seek(state, self.playhead - 1.0, true),
            (Key::PageDown, false) => self.seek(state, self.playhead + 1.0, true),
            (Key::Home, false) => self.seek(state, 0.0, true),
            (Key::End, false) => self.seek(state, self.length(), true),
            (Key::Char(','), false) => self.nudge(state, -self.frame()),
            (Key::Char('.'), false) => self.nudge(state, self.frame()),
            (Key::Char('s' | 'S'), false) => self.split(state),
            (Key::Delete | Key::Backspace, false) => self.delete(state, key.shift),
            _ => ClipTimelineEvent::Ignored,
        }
    }

    fn reveal_track(&self, state: &mut ClipTimelineState, k: usize) {
        let shown = state.drawn.tracks.len() as u16;
        let k = k as u16;
        if k < state.scroll_y {
            state.scroll_y = k;
        } else if shown > 0 && k >= state.scroll_y + shown {
            state.scroll_y = k + 1 - shown;
        }
    }

    /// The track whose lane holds a cell, in the lanes in sight.
    fn track_at(&self, state: &ClipTimelineState, at: Position) -> Option<usize> {
        let l = state.drawn.lanes;
        if at.x < l.x || at.x >= l.right() {
            return None;
        }
        state
            .drawn
            .tracks
            .iter()
            .find(|(_, y)| at.y == *y || at.y == y + 1)
            .map(|(k, _)| *k)
    }

    /// The time at a column of the lanes.
    fn time_at(&self, state: &ClipTimelineState, x: u16) -> f64 {
        let col = x as f64 - state.drawn.lanes.x as f64 + state.scroll_x as f64;
        time_of(col, state.drawn.pps.max(NEAR))
    }

    /// The clip under a cell, and which part of it.
    fn clip_at(&self, state: &ClipTimelineState, at: Position) -> Option<(&Clip, Grip)> {
        let k = self.track_at(state, at)?;
        let t = &self.tracks[k];
        let pps = state.drawn.pps;
        let col = at.x as i32 - state.drawn.lanes.x as i32 + state.scroll_x as i32;
        let c = self.clips.iter().rev().find(|c| {
            let (a, b) = self.columns(c, pps);
            c.track == t.id && col >= a && col < b
        })?;
        let (a, b) = self.columns(c, pps);
        let grip = cells::cols(GRIP_PX) as i32;
        let gripped = self.changes && !t.locked && b - a > 2 * grip;
        let g = if gripped && col < a + grip {
            Grip::Start
        } else if gripped && col >= b - grip {
            Grip::End
        } else {
            Grip::Move
        };
        Some((c, g))
    }

    /// A clip's content columns, from its start to its end, at least one.
    fn columns(&self, c: &Clip, pps: f64) -> (i32, i32) {
        let a = col_of(c.start, pps);
        (a, col_of(c.end(), pps).max(a + 1))
    }

    fn targets(&self, id: &str) -> Vec<f64> {
        if !self.snap {
            return Vec::new();
        }
        let mut t = vec![0.0, self.playhead];
        for c in self.clips.iter().filter(|c| c.id != id) {
            t.push(c.start);
            t.push(c.end());
        }
        t
    }

    /// A span asked to start at `asked`, snapped by whichever end comes nearer a target.
    fn snap_span(&self, asked: f64, length: f64, targets: &[f64], pps: f64) -> (f64, Option<f64>) {
        let near = cells::cols(SNAP_REACH_PX) as f64 * PX_PER_COL / pps;
        let by_start = nearest(asked, targets, near);
        let by_end = if length > 0.0 {
            nearest(asked + length, targets, near)
        } else {
            None
        };
        match (by_start, by_end) {
            (Some(s), e) if e.is_none_or(|e| (s - asked).abs() <= (e - asked - length).abs()) => (s, Some(s)),
            (_, Some(e)) => (e - length, Some(e)),
            _ => (self.to_frame(asked), None),
        }
    }

    /// Where the carry would put its clip.
    fn propose(&self, state: &ClipTimelineState) -> Option<Proposal> {
        let carry = state.carry.as_ref().filter(|c| c.carrying)?;
        let clip = self.clip(&carry.id)?;
        let home = self.track(&clip.track)?;
        let pps = state.drawn.pps.max(NEAR);
        let in_point = clip.in_point.unwrap_or(0.0);
        let edge = if carry.grip == Grip::End {
            clip.end()
        } else {
            clip.start
        };
        let grab = self.time_at(state, carry.from.x) - edge;
        let asked = self.time_at(state, carry.point.x) - grab;
        let targets = self.targets(&clip.id);
        let near = cells::cols(SNAP_REACH_PX) as f64 * PX_PER_COL / pps;
        let neighbors = |track: &str| -> Vec<(f64, f64)> {
            self.clips
                .iter()
                .filter(|o| o.track == track && o.id != clip.id)
                .map(|o| (o.start, o.duration))
                .collect()
        };
        let frame = self.frame();
        match carry.grip {
            Grip::Move => {
                let track = self
                    .track_at(state, carry.point)
                    .map(|k| &self.tracks[k])
                    .filter(|t| t.kind == home.kind && !t.locked)
                    .unwrap_or(home);
                let (start, snapped) = self.snap_span(asked, clip.duration, &targets, pps);
                let placed = place_clip(start.max(0.0), clip.duration, &neighbors(&track.id));
                Some(Proposal {
                    id: clip.id.clone(),
                    grip: Grip::Move,
                    start: placed.unwrap_or(start.max(0.0)),
                    duration: clip.duration,
                    in_point,
                    track: track.id.clone(),
                    fits: placed.is_some(),
                    snapped: snapped.filter(|_| placed.is_some_and(|p| (p - start).abs() < NEAR)),
                })
            }
            Grip::Start => {
                let snapped = nearest(asked, &targets, near);
                let at = snapped.unwrap_or_else(|| self.to_frame(asked));
                let before = neighbors(&clip.track)
                    .into_iter()
                    .map(|(s, d)| s + d)
                    .filter(|e| *e <= clip.start + NEAR)
                    .fold((clip.start - in_point).max(0.0), f64::max);
                let start = at.max(before).min(clip.end() - frame);
                Some(Proposal {
                    id: clip.id.clone(),
                    grip: Grip::Start,
                    start,
                    duration: clip.end() - start,
                    in_point: in_point + start - clip.start,
                    track: clip.track.clone(),
                    fits: true,
                    snapped: snapped.filter(|s| (start - s).abs() < NEAR),
                })
            }
            Grip::End => {
                let snapped = nearest(asked, &targets, near);
                let at = snapped.unwrap_or_else(|| self.to_frame(asked));
                let mut after = neighbors(&clip.track)
                    .into_iter()
                    .map(|(s, _)| s)
                    .filter(|s| *s >= clip.end() - NEAR)
                    .fold(f64::INFINITY, f64::min);
                if let Some(src) = clip.source_duration {
                    after = after.min(clip.start + src - in_point);
                }
                let finish = at.min(after).max(clip.start + frame);
                Some(Proposal {
                    id: clip.id.clone(),
                    grip: Grip::End,
                    start: clip.start,
                    duration: finish - clip.start,
                    in_point,
                    track: clip.track.clone(),
                    fits: true,
                    snapped: snapped.filter(|s| (finish - s).abs() < NEAR),
                })
            }
        }
    }

    /// Where the thing the app carries would land.
    fn landing(&self, state: &ClipTimelineState) -> Option<Landing> {
        let from = state.arrival.as_ref().filter(|_| self.drops)?;
        let pps = state.drawn.pps.max(NEAR);
        let (track, asked) = match &from.place {
            ArrivalPlace::At(p) => (&self.tracks[self.track_at(state, *p)?], self.time_at(state, p.x)),
            ArrivalPlace::Track(id) => (self.track(id)?, self.playhead),
        };
        if track.locked || self.accepts.is_some_and(|a| !a(from, track)) {
            return None;
        }
        let length = from.duration;
        let (start, snapped) = self.snap_span(asked, length.unwrap_or(0.0), &self.targets(""), pps);
        let at = start.max(0.0);
        let Some(length) = length else {
            return Some(Landing {
                track: track.id.clone(),
                start: at,
                duration: None,
                fits: true,
                snapped,
            });
        };
        let others: Vec<(f64, f64)> = self
            .clips
            .iter()
            .filter(|c| c.track == track.id)
            .map(|c| (c.start, c.duration))
            .collect();
        let placed = place_clip(at, length, &others);
        Some(Landing {
            track: track.id.clone(),
            start: placed.unwrap_or(at),
            duration: Some(length),
            fits: placed.is_some(),
            snapped: snapped.filter(|_| placed.is_some_and(|p| (p - start).abs() < NEAR)),
        })
    }

    /// The thing the app carries is let go: where it lands (`onDrop`), or `blocked` said.
    pub fn let_go(&self, state: &mut ClipTimelineState) -> ClipTimelineEvent {
        let landing = self.landing(state);
        let Some(from) = state.arrival.take() else {
            return ClipTimelineEvent::Ignored;
        };
        match landing {
            Some(l) if l.fits => {
                let name = self.track(&l.track).map(|t| t.name.clone()).unwrap_or_default();
                state.said = Some(self.words.dropped(&from.label, &name, &self.tc(l.start)));
                ClipTimelineEvent::Dropped(ClipDrop {
                    label: from.label,
                    track: l.track,
                    at: l.start,
                })
            }
            Some(_) => {
                state.said = Some(self.words.blocked(&from.label));
                ClipTimelineEvent::Moved
            }
            None => ClipTimelineEvent::Moved,
        }
    }

    /// The change a proposal makes, if any.
    fn change_of(&self, p: &Proposal) -> Option<ClipChange> {
        let c = self.clip(&p.id)?;
        if !p.fits {
            return None;
        }
        let differs = |a: f64, b: f64| (a - b).abs() > NEAR;
        let change = ClipChange {
            id: c.id.clone(),
            start: differs(p.start, c.start).then_some(p.start),
            duration: differs(p.duration, c.duration).then_some(p.duration),
            in_point: differs(p.in_point, c.in_point.unwrap_or(0.0)).then_some(p.in_point),
            track: (p.track != c.track).then(|| p.track.clone()),
        };
        (change.start.is_some() || change.duration.is_some() || change.in_point.is_some() || change.track.is_some())
            .then_some(change)
    }

    /// A press on the ruler moves the playhead and a drag scrubs; a press on a clip chooses it
    /// and, past a column, carries it or its end; on an empty part of a lane it chooses none; on
    /// a toggle it asks for it. The wheel scrolls the tracks.
    pub fn pointer(&self, state: &mut ClipTimelineState, p: Pointer) -> ClipTimelineEvent {
        let d = state.drawn.clone();
        let inside = d.area.contains(p.at);
        match p.kind {
            PointerKind::Press => {
                if !inside {
                    return ClipTimelineEvent::Ignored;
                }
                if let Some((ClipFocus::Toggle(k, lock), _)) = d.toggles.iter().find(|(_, r)| r.contains(p.at)) {
                    return self.toggle_event(*k, *lock);
                }
                let in_lanes = p.at.x >= d.lanes.x && p.at.x < d.lanes.right();
                if in_lanes && (p.at.y == d.ruler_y || p.at.y == d.ruler_y + 1) {
                    state.scrubbing = true;
                    let t = self.time_at(state, p.at.x);
                    return self.seek(state, t, false);
                }
                if let Some((c, grip)) = self.clip_at(state, p.at) {
                    let id = c.id.clone();
                    state.carry = Some(Carry {
                        id: id.clone(),
                        grip,
                        from: p.at,
                        point: p.at,
                        carrying: false,
                    });
                    return match self.choose(&id, false) {
                        ClipTimelineEvent::Ignored => ClipTimelineEvent::Moved,
                        e => e,
                    };
                }
                if self.track_at(state, p.at).is_some() && self.selects {
                    return ClipTimelineEvent::Selected(Vec::new());
                }
                ClipTimelineEvent::Ignored
            }
            PointerKind::Drag => {
                if state.scrubbing {
                    let t = self.time_at(state, p.at.x.clamp(d.lanes.x, d.lanes.right().saturating_sub(1)));
                    return self.seek(state, t, false);
                }
                let movable = |c: &Carry| self.changes && self.clip(&c.id).is_some_and(|clip| !self.locked(clip));
                match state.carry.as_mut() {
                    Some(c) if movable(c) => {
                        c.point = p.at;
                        if p.at != c.from {
                            c.carrying = true;
                        }
                        ClipTimelineEvent::Moved
                    }
                    _ => ClipTimelineEvent::Ignored,
                }
            }
            PointerKind::Release => {
                state.scrubbing = false;
                let proposal = self.propose(state);
                state.carry = None;
                let Some(prop) = proposal else {
                    return ClipTimelineEvent::Ignored;
                };
                let clip = self.clip(&prop.id).map(|c| c.label.clone()).unwrap_or_default();
                if !prop.fits {
                    state.said = Some(self.words.blocked(&clip));
                    return ClipTimelineEvent::Moved;
                }
                match self.change_of(&prop) {
                    Some(change) => {
                        state.said = Some(match (change.duration, &change.track) {
                            (Some(len), _) => self.words.trimmed(&clip, &self.tc(len)),
                            (None, track) => self.words.moved(
                                &clip,
                                &self.tc(prop.start),
                                track.as_ref().and_then(|t| self.track(t)).map(|t| t.name.as_str()),
                            ),
                        });
                        ClipTimelineEvent::Clips(vec![change])
                    }
                    None => ClipTimelineEvent::Moved,
                }
            }
            PointerKind::Move => {
                let hit = self
                    .clip_at(state, p.at)
                    .filter(|(_, g)| *g != Grip::Move)
                    .map(|(c, g)| (c.id.clone(), g));
                if hit == state.hovered {
                    return ClipTimelineEvent::Ignored;
                }
                state.hovered = hit;
                ClipTimelineEvent::Moved
            }
            PointerKind::ScrollUp | PointerKind::ScrollDown if inside => {
                let max = (self.tracks.len() as u16).saturating_sub(d.tracks.len() as u16);
                let was = state.scroll_y;
                state.scroll_y = if p.kind == PointerKind::ScrollUp {
                    was.saturating_sub(1)
                } else {
                    (was + 1).min(max)
                };
                if was == state.scroll_y {
                    ClipTimelineEvent::Ignored
                } else {
                    ClipTimelineEvent::Moved
                }
            }
            _ => ClipTimelineEvent::Ignored,
        }
    }
}

/// Writes a string from a column, clipped to `[left, right)`.
fn put(buf: &mut Buffer, x: i32, y: u16, s: &str, style: Style, left: u16, right: u16) {
    let mut cx = x;
    for ch in s.chars() {
        let w = text::char_width(ch) as i32;
        if cx >= left as i32 && cx + w <= right as i32 {
            let mut tmp = [0u8; 4];
            buf[(cx as u16, y)]
                .set_symbol(ch.encode_utf8(&mut tmp))
                .set_style(style);
        }
        cx += w.max(1);
    }
}

impl StatefulWidget for &ClipTimeline<'_> {
    type State = ClipTimelineState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ClipTimelineState) {
        let area = area.intersection(buf.area);
        state.drawn = Drawn::default();
        let hw = self.header_width(area.width);
        if area.width < hw + 6 || area.height < 4 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let paint = |piece: &str, field: &str, or: &str| {
            look.paint(&format!("clip-timeline.base.rest.{piece}"), field)
                .unwrap_or_else(|| look.color(or))
        };
        let ground = paint("box", "ground", "card");
        let edge = paint("box", "edge", "border");
        let rule = paint("lane", "rule", "border");
        let on = Style::new().bg(t(ground));
        let bx = look.box_glyphs("radius-surface");

        // The box.
        buf.set_style(area, on.fg(t(look.color("foreground"))));
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                buf[(x, y)].set_symbol(" ");
            }
        }
        let es = on.fg(t(edge));
        let (top, bottom) = (area.y, area.bottom() - 1);
        let (left, right) = (area.x, area.right() - 1);
        for x in left + 1..right {
            buf[(x, top)].set_symbol(bx.across).set_style(es);
            buf[(x, bottom)].set_symbol(bx.across).set_style(es);
        }
        for y in top + 1..bottom {
            buf[(left, y)].set_symbol(bx.down).set_style(es);
            buf[(right, y)].set_symbol(bx.down).set_style(es);
        }
        buf[(left, top)].set_symbol(bx.top_start).set_style(es);
        buf[(right, top)].set_symbol(bx.top_end).set_style(es);
        buf[(left, bottom)].set_symbol(bx.bottom_start).set_style(es);
        buf[(right, bottom)].set_symbol(bx.bottom_end).set_style(es);

        let hx = left + 1;
        let col_rule = hx + hw;
        let lanes_x = col_rule + 1;
        let lanes_w = right.saturating_sub(lanes_x);
        let ruler_y = top + 1;
        let rule_y = top + 2;
        let pps = self.pps(area);
        let length = self.length();
        let content = col_of(length, pps).max(lanes_w as i32);
        state.scroll_x = state.scroll_x.min((content - lanes_w as i32).max(0) as u16);
        let sx = state.scroll_x as i32;
        // A content column on screen, when in sight.
        let screen = |c: i32| -> Option<u16> {
            let x = c - sx;
            (x >= 0 && x < lanes_w as i32).then(|| lanes_x + x as u16)
        };

        // The tracks in sight: each two rows and a rule row, the last one's rule the box's foot.
        let room = bottom.saturating_sub(rule_y + 1);
        let fits = ((room + 1) / 3) as usize;
        let max_scroll = self.tracks.len().saturating_sub(fits) as u16;
        state.scroll_y = state.scroll_y.min(max_scroll);
        let first = state.scroll_y as usize;
        let shown: Vec<(usize, u16)> = (first..self.tracks.len())
            .take(fits)
            .enumerate()
            .map(|(n, k)| (k, rule_y + 1 + n as u16 * 3))
            .collect();
        let lanes = Rect::new(lanes_x, ruler_y, lanes_w, bottom - ruler_y);
        state.drawn = Drawn {
            lanes,
            ruler_y,
            tracks: shown.clone(),
            toggles: Vec::new(),
            pps,
            area,
        };

        // The rules: the headers' column rule, the ruler's, and one under each track but the last.
        let rs = on.fg(t(rule));
        for y in top + 1..bottom {
            buf[(col_rule, y)].set_symbol(bx.down).set_style(rs);
        }
        buf[(col_rule, top)].set_symbol(bx.tee_top).set_style(es);
        buf[(col_rule, bottom)].set_symbol(bx.tee_bottom).set_style(es);
        let mut rule_rows = vec![rule_y];
        for (n, (k, y)) in shown.iter().enumerate() {
            if *k + 1 < self.tracks.len() && (n + 1 < shown.len() || y + 2 < bottom) {
                rule_rows.push(y + 2);
            }
        }
        for &y in &rule_rows {
            if y >= bottom {
                continue;
            }
            for x in hx..right {
                buf[(x, y)].set_symbol(bx.across).set_style(rs);
            }
            buf[(left, y)].set_symbol(bx.tee_start).set_style(es);
            buf[(right, y)].set_symbol(bx.tee_end).set_style(es);
            buf[(col_rule, y)].set_symbol(bx.cross).set_style(rs);
        }

        // The headers and the lanes.
        let fg = look.color("foreground");
        let locked_ground = look.paint("clip-timeline.base.locked.lane", "ground");
        for &(k, y) in &shown {
            let tr = &self.tracks[k];
            let icon = match tr.kind {
                ClipTrackKind::Video => g.film,
                ClipTrackKind::Audio => g.audio_lines,
                ClipTrackKind::Title => g.title,
            };
            let icon_ink = paint("kindIcon", "ink", "muted-foreground");
            buf.set_string(hx + 1, y, icon, on.fg(t(icon_ink)));
            let room = hw.saturating_sub(4) as usize;
            let name = text::truncate(&tr.name, room, g.ellipsis);
            buf.set_stringn(
                hx + 3,
                y,
                &name,
                room,
                TextRole::Badge.style(look).bg(t(ground)).fg(t(fg)),
            );
            if self.toggles {
                let mut x = hx + 1;
                for lock in [false, true] {
                    let focused = state.focus == Some(ClipFocus::Toggle(k, lock));
                    let b = self.toggle_button(k, lock).focused(focused);
                    let w = b.width();
                    if x + w > col_rule {
                        break;
                    }
                    let r = Rect::new(x, y + 1, w, 1);
                    b.render(r, buf);
                    state.drawn.toggles.push((ClipFocus::Toggle(k, lock), r));
                    x += w + 1;
                }
            }
            if tr.locked
                && let Some(lg) = locked_ground
            {
                buf.set_style(Rect::new(lanes_x, y, lanes_w, 2), Style::new().bg(t(lg)));
            }
        }

        // The carry's proposal and the arrival's landing, for the faded clip and the marks.
        let proposal = self.propose(state);
        let landing = self.landing(state);
        let carried = proposal.as_ref().map(|p| p.id.clone());

        // The clips.
        let row_of = |track: &str| -> Option<u16> {
            let k = self.tracks.iter().position(|t| t.id == track)?;
            shown.iter().find(|(s, _)| *s == k).map(|(_, y)| *y)
        };
        let mut boxes: Vec<(i32, i32, u16)> = Vec::new();
        let mut focus_at: Option<(i32, i32, u16)> = None;
        // The cells holding a label's letter or a waveform's level, which the playhead keeps.
        let mut kept: Vec<(u16, u16, String)> = Vec::new();
        for c in self.clips {
            let Some(y) = row_of(&c.track) else { continue };
            let tr = self.track(&c.track).expect("a shown track");
            let key = format!("clip-timeline.{}.rest.container", self.color(c).key());
            let wash = look.paint(&key, "ground").unwrap_or(ground);
            let cedge = look.paint(&key, "edge").unwrap_or(edge);
            let ink = look.paint(&key, "ink").unwrap_or(fg);
            let faded = tr.muted || tr.hidden || carried.as_deref() == Some(c.id.as_str());
            // Faded, the color's own faded forms: its wash, edge and ink at half strength over card.
            let (cg, cedge, ci) = if faded {
                (
                    look.faded_as(&key, "ground", "faded").unwrap_or(wash),
                    look.faded_as(&key, "edge", "faded").unwrap_or(cedge),
                    look.faded_as(&key, "ink", "faded").unwrap_or(ink),
                )
            } else {
                (wash, cedge, ink)
            };
            // The waveform in its color's solid ink; faded, in the faded edge.
            let wave = if faded {
                cedge
            } else {
                look.solid_on(
                    &format!("clip-timeline.{}.rest.waveform", self.color(c).key()),
                    "ink",
                    "card",
                )
                .unwrap_or(cedge)
            };
            let (a, b) = self.columns(c, pps);
            for col in a..b {
                if let Some(x) = screen(col) {
                    for dy in 0..2 {
                        buf[(x, y + dy)]
                            .set_symbol(" ")
                            .set_style(Style::new().bg(t(cg)).fg(t(ci)));
                    }
                }
            }
            let es = Style::new().bg(t(cg)).fg(t(cedge));
            let title = tr.kind == ClipTrackKind::Title;
            if b - a >= 2 {
                for dy in 0..2 {
                    if let Some(x) = screen(a) {
                        buf[(x, y + dy)]
                            .set_symbol(if title { g.dashed_down } else { g.edge_start })
                            .set_style(es);
                    }
                    if let Some(x) = screen(b - 1) {
                        buf[(x, y + dy)]
                            .set_symbol(if title { g.dashed_down } else { g.edge_end })
                            .set_style(es);
                    }
                }
            }
            // The grip under the pointer, on the clip's flat edge.
            if let Some((id, grip)) = &state.hovered
                && *id == c.id
                && !faded
            {
                let col = if *grip == Grip::Start { a } else { b - 1 };
                if let Some(x) = screen(col) {
                    for dy in 0..2 {
                        buf[(x, y + dy)].set_bg(t(cedge));
                    }
                }
            }
            // The label, a column in; a title's with T before it.
            let inner = (b - a - 2).max(0) as usize;
            if inner > 0 {
                let words = if title {
                    format!("{} {}", g.title, c.label)
                } else {
                    c.label.clone()
                };
                let words = text::truncate(&words, inner, g.ellipsis);
                let st = TextRole::Badge.style(look).bg(t(cg)).fg(t(ci));
                put(
                    buf,
                    lanes_x as i32 + a + 1 - sx,
                    y,
                    &words,
                    st,
                    lanes_x,
                    lanes_x + lanes_w,
                );
                for col in a + 1..b - 1 {
                    if let Some(x) = screen(col) {
                        let s = buf[(x, y)].symbol();
                        if !s.trim().is_empty() {
                            kept.push((x, y, s.to_string()));
                        }
                    }
                }
            }
            // The waveform, on the second row.
            if tr.kind == ClipTrackKind::Audio && !c.waveform.is_empty() && inner > 0 {
                let n = c.waveform.len();
                let source = c.source_duration.unwrap_or(c.duration).max(NEAR);
                let inp = c.in_point.unwrap_or(0.0);
                for col in a + 1..b - 1 {
                    let Some(x) = screen(col) else { continue };
                    let t0 = inp + time_of(col as f64, pps) - c.start;
                    let t1 = inp + time_of(col as f64 + 1.0, pps) - c.start;
                    let i0 = ((t0 / source) * n as f64).floor().clamp(0.0, n as f64 - 1.0) as usize;
                    let i1 = ((t1 / source) * n as f64).ceil().clamp(i0 as f64 + 1.0, n as f64) as usize;
                    let level = c.waveform[i0..i1].iter().copied().fold(0.0, f64::max).clamp(0.0, 1.0);
                    // A silent column is blank.
                    let eighths = (level * 8.0).ceil() as usize;
                    if eighths == 0 {
                        continue;
                    }
                    let s = g.spark[eighths.min(8) - 1];
                    buf[(x, y + 1)]
                        .set_symbol(s)
                        .set_style(Style::new().bg(t(cg)).fg(t(wave)));
                    kept.push((x, y + 1, s.to_string()));
                }
            }
            if self.selected.contains(&c.id) {
                boxes.push((a, b, y));
            }
            if state.focus == Some(ClipFocus::Clip(c.id.clone())) {
                focus_at = Some((a, b, y));
            }
        }

        // The ruler: the corner's timecode, the labeled ticks with their timecode, their feet and
        // the minor ticks on the rule row.
        let corner = TextRole::Help
            .style(look)
            .bg(t(ground))
            .fg(t(paint("corner", "ink", "foreground")));
        let tcw = hw.saturating_sub(2) as usize;
        buf.set_stringn(hx + 1, ruler_y, self.tc(self.playhead), tcw, corner);
        let step = self.tick_step(pps);
        let tick_rule = paint("tick", "rule", "border-strong");
        let tick_ink = paint("tick", "ink", "muted-foreground");
        let minor = paint("minorTick", "ground", "border");
        let reach = time_of((sx + lanes_w as i32) as f64, pps);
        let fifth = step / 5.0;
        if fifth * pps >= cells::cols(MINOR_TICK_PX) as f64 * PX_PER_COL - NEAR {
            let mut n = 0;
            while n as f64 * fifth <= reach + NEAR {
                if let Some(x) = screen(col_of(n as f64 * fifth, pps)) {
                    buf[(x, rule_y)].set_symbol(bx.tee_bottom).set_style(on.fg(t(minor)));
                }
                n += 1;
            }
        }
        let label = TextRole::Help.style(look).bg(t(ground)).fg(t(tick_ink));
        let mut n = 0;
        while n as f64 * step <= reach + NEAR {
            let at = n as f64 * step;
            let c = col_of(at, pps);
            // At the lanes' first column the headers' rule stands for the tick.
            if let Some(x) = screen(c).filter(|x| *x > lanes_x) {
                buf[(x, ruler_y)].set_symbol(bx.down).set_style(on.fg(t(tick_rule)));
                buf[(x, rule_y)]
                    .set_symbol(bx.tee_bottom)
                    .set_style(on.fg(t(tick_rule)));
            }
            // A label whose tick is out of sight, or that does not fit whole, is left out.
            let words = self.tc(at);
            let x0 = lanes_x as i32 + c + 1 - sx;
            if c >= sx && x0 + text::width(&words) as i32 <= (lanes_x + lanes_w) as i32 {
                put(buf, x0, ruler_y, &words, label, lanes_x, lanes_x + lanes_w);
            }
            n += 1;
        }

        // The chosen clips' rings, over their neighbors.
        let primary = look.color("primary");
        let heavy = &g.box_heavy;
        for &(a, b, y) in &boxes {
            let ring = look.ring("clip-timeline.base.chosen.clip", "ring").unwrap_or(primary);
            let set = |buf: &mut Buffer, col: i32, row: u16, s: &str| {
                if let Some(x) = screen(col) {
                    buf[(x, row)].set_symbol(s).set_fg(t(ring));
                }
            };
            for col in a..b {
                set(buf, col, y - 1, heavy.across);
                if y + 2 <= bottom {
                    set(buf, col, y + 2, heavy.across);
                }
            }
            for dy in 0..2 {
                set(buf, a, y + dy, heavy.down);
                if b - a >= 2 {
                    set(buf, b - 1, y + dy, heavy.down);
                }
            }
            if b - a >= 2 {
                set(buf, a, y - 1, heavy.top_start);
                set(buf, b - 1, y - 1, heavy.top_end);
                set(buf, a, y + 2, heavy.bottom_start);
                set(buf, b - 1, y + 2, heavy.bottom_end);
            }
        }

        // The landing: a dashed rounded box over the lane's two rows.
        let corners = look.box_glyphs("radius-control");
        let mark = |buf: &mut Buffer, track: &str, start: f64, duration: Option<f64>, fits: bool, arriving: bool| {
            let Some(y) = row_of(track) else { return };
            let state_key = if !fits {
                "blocked"
            } else if arriving {
                "arriving"
            } else {
                "rest"
            };
            let color = look
                .paint(&format!("clip-timeline.base.{state_key}.landing"), "edge")
                .unwrap_or(primary);
            let wash = arriving
                .then(|| look.paint("clip-timeline.base.arriving.landing", "ground"))
                .flatten();
            let a = col_of(start, pps);
            let Some(d) = duration else {
                if let Some(x) = screen(a) {
                    for dy in 0..2 {
                        buf[(x, y + dy)].set_symbol(g.dashed_down).set_fg(t(color));
                    }
                }
                return;
            };
            let b = col_of(start + d, pps).max(a + 2);
            for col in a..b {
                let Some(x) = screen(col) else { continue };
                let (s0, s1) = if col == a {
                    (corners.top_start, corners.bottom_start)
                } else if col == b - 1 {
                    (corners.top_end, corners.bottom_end)
                } else {
                    (g.dashed_across, g.dashed_across)
                };
                for (dy, s) in [(0, s0), (1, s1)] {
                    let cell = &mut buf[(x, y + dy)];
                    cell.set_symbol(s).set_fg(t(color));
                    if let Some(w) = wash {
                        cell.set_bg(t(w));
                    }
                }
            }
        };
        let snapped = proposal
            .as_ref()
            .and_then(|p| p.snapped)
            .or_else(|| landing.as_ref().and_then(|l| l.snapped));
        // The snap line, down every lane, under the landing.
        if let Some(at) = snapped
            && let Some(x) = screen(col_of(at, pps))
        {
            let ring = paint("snapLine", "ground", "ring");
            for y in rule_y + 1..bottom {
                let s = if rule_rows.contains(&y) { bx.cross } else { bx.down };
                buf[(x, y)].set_symbol(s).set_fg(t(ring));
            }
        }
        if let Some(p) = &proposal {
            mark(buf, &p.track, p.start, Some(p.duration), p.fits, false);
        }
        if let Some(l) = &landing {
            mark(buf, &l.track, l.start, l.duration, l.fits, true);
        }

        // The playhead: its column down the ruler and every lane, the knob on the ruler's rule.
        let head = paint("playhead", "ground", "primary");
        let knob_x = screen(col_of(self.playhead, pps));
        if let Some(x) = knob_x {
            for y in ruler_y..bottom {
                // Over a label's letter or a waveform's level the cell keeps its glyph, in primary
                // on the clip's ground; a mark drawn over it since (a landing) is not kept.
                let keeps = kept
                    .iter()
                    .any(|(kx, ky, s)| *kx == x && *ky == y && buf[(x, y)].symbol() == s);
                if keeps {
                    buf[(x, y)].set_fg(t(head));
                    continue;
                }
                let s = if y == rule_y {
                    g.knob
                } else if rule_rows.contains(&y) {
                    bx.cross
                } else {
                    bx.down
                };
                buf[(x, y)].set_symbol(s).set_fg(t(head));
            }
        }

        // Keyboard focus.
        let ring = look.color("ring");
        if state.focus == Some(ClipFocus::Playhead)
            && let Some(x) = knob_x
        {
            if bare || x == lanes_x || x + 1 >= lanes_x + lanes_w {
                buf[(x, rule_y)].modifier.insert(Modifier::REVERSED);
            } else {
                buf[(x - 1, rule_y)].set_symbol(g.ring_start).set_fg(t(ring));
                buf[(x + 1, rule_y)].set_symbol(g.ring_end).set_fg(t(ring));
            }
        }
        if let Some((a, b, y)) = focus_at {
            match (screen(a - 1), screen(b)) {
                (Some(x0), Some(x1)) if !bare => {
                    for dy in 0..2 {
                        buf[(x0, y + dy)].set_symbol(g.ring_start).set_fg(t(ring));
                        buf[(x1, y + dy)].set_symbol(g.ring_end).set_fg(t(ring));
                    }
                }
                _ => {
                    for col in a..b {
                        if let Some(x) = screen(col) {
                            buf[(x, y)].modifier.insert(Modifier::REVERSED);
                        }
                    }
                }
            }
        }

        // The card at the pointer: the new start, or the new length.
        if let (Some(p), Some(carry)) = (&proposal, &state.carry) {
            let words = match p.grip {
                Grip::Move => self.words.start(&self.tc(p.start)),
                _ => self.words.length(&self.tc(p.duration)),
            };
            let w = text::width(&words) as u16 + 4;
            let off = cells::cols(12.0);
            let x = (carry.point.x + off).min(area.right().saturating_sub(w)).max(area.x);
            let y = (carry.point.y + 1).min(area.bottom().saturating_sub(3)).max(area.y);
            let card = Rect::new(x, y, w.min(area.width), 3);
            let cg = paint("card", "ground", "card");
            let cs = Style::new().bg(t(cg)).fg(t(edge));
            let cb = look.box_glyphs("radius-surface");
            for yy in card.y..card.bottom() {
                for xx in card.x..card.right() {
                    buf[(xx, yy)].set_symbol(" ").set_style(cs);
                }
            }
            for xx in card.x + 1..card.right() - 1 {
                buf[(xx, card.y)].set_symbol(cb.across);
                buf[(xx, card.y + 2)].set_symbol(cb.across);
            }
            buf[(card.x, card.y + 1)].set_symbol(cb.down);
            buf[(card.right() - 1, card.y + 1)].set_symbol(cb.down);
            buf[(card.x, card.y)].set_symbol(cb.top_start);
            buf[(card.right() - 1, card.y)].set_symbol(cb.top_end);
            buf[(card.x, card.y + 2)].set_symbol(cb.bottom_start);
            buf[(card.right() - 1, card.y + 2)].set_symbol(cb.bottom_end);
            buf.set_stringn(
                card.x + 2,
                card.y + 1,
                &words,
                card.width.saturating_sub(4) as usize,
                TextRole::Help.style(look).bg(t(cg)).fg(t(fg)),
            );
        }
    }
}
