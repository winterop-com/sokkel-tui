//! RunTimeline, from sokkel-design `parts/run-timeline`.
//!
//! Jobs and their runs along one time axis, in a box: a legend of the states the runs show, a
//! ruler of ticks that fit the width, and a lane per job, its name and detail at the start and its
//! runs where they fell, each in its state's color, runs still to come hollow, a line at the current
//! time down every lane. A lane is chosen by a press on its name or its track; the chosen lane's
//! upcoming runs shift sideways as one, by the pointer or the arrow keys, and stay where they are
//! until the app moves them. A total lane closes the list.
//!
//! In cells (sokkel-tui's reading, proposal c15, and the spec's `cells` note):
//! - The box is drawn in `border` by `radius-surface` on `card`. Inside it, the legend (a row in
//!   the help role, entries two columns apart for 16 px, the dot a column from its words for 6 px)
//!   and the ruler (one row for its 32 px) are each ruled under by a rule row teed into the box.
//!   The entries wrap onto further rows as they would in a browser (`sizes.legend`: 4 px between
//!   lines, which is no row; [`crate::cells::flow`]); an entry wider than the row is cut short. The
//!   hint stands at the end of the entries' last row where it fits there, else at the end of a row
//!   of its own, its words wrapped when it is wider than the row. The ruler and the lanes stand
//!   under however many rows the legend takes ([`RunTimeline::height`] at the width).
//! - The names' column is 192 px (23 columns) from 640 px (76 columns) of box, 112 px (13 columns)
//!   below, on the ruler's row too. A name is padded a column (12 px); its 8 px down is no row. A
//!   lane is its name's row and, with a detail, the detail's row (help, `muted-foreground`): its
//!   48 px track is those rows. Lanes are ruled apart by rule rows in `border`, a total lane's in
//!   `border-strong`. The name is in the body role (450 is not bold in a cell), a total lane's in
//!   the label role (500).
//! - Time runs along the track's columns: a run at the column its start falls in. A run without an
//!   end is a mark, `status-dot` in its state's color (index.json `statuses`); one with an end a
//!   bar of `rule-heavy` over the columns it covers, at least one. An upcoming run is hollow, in
//!   `muted-foreground`: its mark `dot_hollow`, its bar the light `rule`. Runs stand on the name's
//!   row, the middle of a track two rows tall having no row of its own.
//! - Ticks: the finest of the spec's steps that puts no more than the track's px / 64 on the axis,
//!   labeled on the ruler in the help role centered on their column (`Nov 17` at the zone's
//!   midnight or for a step of a day or more, else `14:00`), none within 2 percent of either end or
//!   40 px (5 columns) of now. Each tick's line is the box's `down` glyph in the grid line's ground
//!   down every lane's rows; the now line the same in `primary` over them, and Now on the ruler in
//!   capitals on `primary` in `primary-foreground`, a column of padding each side (4 px).
//! - The time zone is the system's own by default, or one named ([`RunTimeline::time_zone`],
//!   `Europe/Oslo`) read from the IANA database through [`crate::TimeZone`], or a fixed offset
//!   ([`RunTimeline::utc_offset`]). As sokkel-ui places them, the ticks step from the zone's clock
//!   at the axis's start, a step of a day or more landing on the zone's midnight across a change of
//!   its clock; each label is written on the zone's clock at its own time.
//! - The chosen lane is washed `accent` across, its name's 2 px start edge `focus-mark` in `primary`
//!   at the name's first column. Hover is the name on `muted`, the track on the track hover's flat
//!   ground. Keyboard focus on a name is `focus-mark` in `ring` there (a list row's focus). In
//!   sixteen colors the wash is left out: the accent is reverse video there, which would take the
//!   runs' colors with it. The handle keeps its ground, `primary`'s index, the frame's legibility
//!   pass reading the upcoming runs on it.
//! - The handle (with [`RunTimeline::shiftable`]) is the handle paint's flat ground on the chosen
//!   lane's run row, from two columns after now (or the first upcoming run) to a column past the last
//!   upcoming run (8 px), the grip (`grip-vertical`) in `primary` at its start; a cell has no dashed
//!   side and no 4 px inset. Keyboard focus on it is the ring beside its ends (T4).
//! - A drag carries the upcoming runs by whole columns, snapped; each one's place before the drag is
//!   `grid-dot` in the ghost's edge; the card (Shift and how far) is one row on the card paint's
//!   ground a column right of and a row under the pointer (12 px).
//! - Keys (the spec's `keyboard`): Tab and Shift+Tab reach each lane's name, then the chosen lane's
//!   handle after its name, handing focus on past either end; Enter or Space chooses the lane; Left
//!   and Right shift the runs a snap; Shift with them a tick's step where the terminal reports it
//!   ([`KeyPress::shift`]), and PageDown and PageUp a tick's step earlier and later in any terminal
//!   (index.json's cell rules); Escape puts a drag back.

use crate::cells::{PX_PER_COL, cols};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::status::Status;
use crate::text::{self, TextRole};
use crate::time_zone::TimeZone;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;
/// The tick steps, finest first (`layout.tickRoom`).
const STEPS: [i64; 12] = [
    15 * MIN,
    30 * MIN,
    HOUR,
    2 * HOUR,
    3 * HOUR,
    6 * HOUR,
    12 * HOUR,
    DAY,
    2 * DAY,
    3 * DAY,
    7 * DAY,
    14 * DAY,
];

/// One run in a lane; times in ms since the epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRun {
    pub id: String,
    pub at: i64,
    /// Without an end a run is a mark at its start.
    pub end: Option<i64>,
    /// A state the status map knows (`succeeded`, `failed`, ...).
    pub status: Option<String>,
}

impl TimelineRun {
    pub fn new(id: impl Into<String>, at: i64) -> TimelineRun {
        TimelineRun {
            id: id.into(),
            at,
            end: None,
            status: None,
        }
    }

    pub fn end(mut self, end: i64) -> Self {
        self.end = Some(end);
        self
    }

    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.status = Some(status.into());
        self
    }
}

/// One job's lane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineLane {
    pub id: String,
    pub name: String,
    pub detail: Option<String>,
    pub runs: Vec<TimelineRun>,
    /// A lane that adds up the others: ruled over, never a button and never chosen.
    pub total: bool,
}

impl TimelineLane {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> TimelineLane {
        TimelineLane {
            id: id.into(),
            name: name.into(),
            detail: None,
            runs: Vec::new(),
            total: false,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn runs(mut self, runs: impl IntoIterator<Item = TimelineRun>) -> Self {
        self.runs = runs.into_iter().collect();
        self
    }

    pub fn total(mut self, total: bool) -> Self {
        self.total = total;
        self
    }

    fn rows(&self) -> u16 {
        1 + u16::from(self.detail.is_some())
    }
}

/// The timeline's words, with sokkel-ui's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineWords {
    pub now: String,
    pub scheduled: String,
    pub hint: String,
    /// `{lane}` written in.
    pub upcoming: String,
    /// `{amount}` written in.
    pub by: String,
    /// `{lane}` and `{amount}` written in.
    pub shifted: String,
}

impl Default for TimelineWords {
    fn default() -> TimelineWords {
        TimelineWords {
            now: "Now".into(),
            scheduled: "Scheduled".into(),
            hint: "Drag the selected job's upcoming runs to shift them".into(),
            upcoming: "Upcoming runs of {lane}".into(),
            by: "Shift {amount}".into(),
            shifted: "Upcoming runs of {lane} shifted {amount}".into(),
        }
    }
}

/// A shift's amount as the spec writes it: signed, in days, hours and minutes, `+0m` for none.
pub fn format_shift(ms: i64) -> String {
    let sign = if ms < 0 { "-" } else { "+" };
    let m = ms.unsigned_abs() / 60_000;
    let (d, h, mm) = (m / 1440, (m % 1440) / 60, m % 60);
    let mut parts = Vec::new();
    if d > 0 {
        parts.push(format!("{d}d"));
    }
    if h > 0 {
        parts.push(format!("{h}h"));
    }
    if mm > 0 || parts.is_empty() {
        parts.push(format!("{mm}m"));
    }
    format!("{sign}{}", parts.join(" "))
}

/// Which stop has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimelineFocus {
    #[default]
    None,
    /// A lane's name, by its index.
    Lane(usize),
    /// The chosen lane's handle.
    Handle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    from: u16,
    by: i64,
    moved: bool,
    at: Position,
}

/// What lives between frames: focus, the pointer, a drag, and where the lanes were drawn.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TimelineState {
    pub focus: TimelineFocus,
    /// Focus was reached by the keyboard: its mark shows.
    pub keyboard: bool,
    /// The lane under the pointer.
    pub hover: Option<usize>,
    pub hover_handle: bool,
    drag: Option<Drag>,
    /// Each lane's name and track, where last drawn.
    lanes: Vec<(Rect, Rect)>,
    handle: Option<Rect>,
    /// The track's first column and its width.
    track: (u16, u16),
}

impl TimelineState {
    /// How far a drag carries the upcoming runs now, in ms.
    pub fn dragging(&self) -> Option<i64> {
        self.drag.filter(|d| d.moved).map(|d| d.by)
    }

    /// The track's first column and its width, where last drawn.
    pub fn track(&self) -> (u16, u16) {
        self.track
    }

    /// Where the chosen lane's handle was last drawn.
    pub fn handle(&self) -> Option<Rect> {
        self.handle
    }
}

/// What a key or the pointer did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineEvent {
    Ignored,
    /// Focus, the hover or a drag moved.
    Moved,
    /// A lane pressed, by its id (`onSelect`).
    Select(String),
    /// The chosen lane's upcoming runs shifted, `by` in ms, never 0 (`onShift`).
    Shift {
        lane: String,
        by: i64,
    },
}

/// One entry of the legend laid out: its state (none for Scheduled), its words, its place.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LegendEntry {
    state: Option<String>,
    words: String,
    x: u16,
    row: u16,
}

/// The legend laid out in a box: its entries, the hint's lines (column, row, words) and its rows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct LegendPlan {
    entries: Vec<LegendEntry>,
    hint: Vec<(u16, u16, String)>,
    rows: u16,
}

/// A run timeline. Build it each frame from the app's lanes and draw it.
#[derive(Debug, Clone)]
pub struct RunTimeline<'a> {
    look: &'a Look,
    lanes: Vec<TimelineLane>,
    from: i64,
    to: i64,
    now: Option<i64>,
    selected: Option<String>,
    selectable: bool,
    shiftable: bool,
    snap: Option<i64>,
    legend: Option<Vec<String>>,
    show_legend: bool,
    zone: TimeZone,
    words: TimelineWords,
}

impl<'a> RunTimeline<'a> {
    /// The lanes in order, along an axis from `from` to `to` (ms since the epoch).
    pub fn new(look: &'a Look, lanes: impl IntoIterator<Item = TimelineLane>, from: i64, to: i64) -> RunTimeline<'a> {
        RunTimeline {
            look,
            lanes: lanes.into_iter().collect(),
            from,
            to: to.max(from + 1),
            now: None,
            selected: None,
            selectable: false,
            shiftable: false,
            snap: None,
            legend: None,
            show_legend: true,
            zone: TimeZone::system(),
            words: TimelineWords::default(),
        }
    }

    /// The current time: a line, runs after it upcoming. Without it nothing is upcoming.
    pub fn now(mut self, now: i64) -> Self {
        self.now = Some(now);
        self
    }

    /// The lane chosen, by its id.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// A press on a lane chooses it (`onSelect`): names are stops, tracks take presses.
    pub fn selectable(mut self, on: bool) -> Self {
        self.selectable = on;
        self
    }

    /// The chosen lane's upcoming runs shift (`onShift`): the handle shows.
    pub fn shiftable(mut self, on: bool) -> Self {
        self.shiftable = on;
        self
    }

    /// The step a shift snaps to, in ms; a quarter of the ticks' step by default.
    pub fn snap(mut self, ms: i64) -> Self {
        self.snap = Some(ms.max(1));
        self
    }

    /// The states the legend names, in order; by default the ones the runs up to now show.
    pub fn legend(mut self, states: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.legend = Some(states.into_iter().map(Into::into).collect());
        self
    }

    /// Leave the legend out (`legend false`).
    pub fn no_legend(mut self) -> Self {
        self.show_legend = false;
        self
    }

    /// The IANA time zone the ticks and times are written in, and whose midnights a step of a day
    /// lands on (`timeZone`, `Europe/Oslo`); the system's own when left out. A name the zone
    /// database does not know leaves the zone as it was.
    pub fn time_zone(mut self, name: &str) -> Self {
        if let Some(z) = TimeZone::named(name) {
            self.zone = z;
        }
        self
    }

    /// The time zone itself: named, the system's own or a fixed offset.
    pub fn zone(mut self, zone: TimeZone) -> Self {
        self.zone = zone;
        self
    }

    /// A clock `minutes` east of UTC that never changes, for the ticks and their midnights.
    pub fn utc_offset(mut self, minutes: i32) -> Self {
        self.zone = TimeZone::fixed(minutes);
        self
    }

    pub fn words(mut self, words: TimelineWords) -> Self {
        self.words = words;
        self
    }

    pub fn lanes(&self) -> &[TimelineLane] {
        &self.lanes
    }

    fn chosen(&self) -> Option<usize> {
        let id = self.selected.as_ref()?;
        self.lanes.iter().position(|l| &l.id == id && !l.total)
    }

    fn upcoming(&self, run: &TimelineRun) -> bool {
        self.now.is_some_and(|n| run.at > n)
    }

    /// The chosen lane's upcoming runs.
    fn pending(&self) -> Vec<&TimelineRun> {
        self.chosen()
            .map(|k| self.lanes[k].runs.iter().filter(|r| self.upcoming(r)).collect())
            .unwrap_or_default()
    }

    /// Whether the handle shows: shiftable, a lane chosen with upcoming runs.
    pub fn has_handle(&self) -> bool {
        self.shiftable && self.now.is_some() && !self.pending().is_empty()
    }

    /// The names' column at a box `width` wide.
    fn name_width(width: u16) -> u16 {
        if width as f64 * PX_PER_COL >= 640.0 {
            cols(192.0)
        } else {
            cols(112.0)
        }
    }

    /// The tick step for a track `tw` columns wide.
    pub fn step(&self, tw: u16) -> i64 {
        let most = ((tw as f64 * PX_PER_COL / 64.0).floor() as i64).max(2);
        let span = self.to - self.from;
        STEPS
            .iter()
            .copied()
            .find(|s| span / s <= most)
            .unwrap_or(STEPS[STEPS.len() - 1])
    }

    fn snap_ms(&self, tw: u16) -> i64 {
        self.snap.unwrap_or_else(|| (self.step(tw) / 4).max(1))
    }

    /// The legend's states: the app's, else the ones runs up to now show, in the order they
    /// first appear.
    fn legend_states(&self) -> Vec<String> {
        if let Some(l) = &self.legend {
            return l.clone();
        }
        let mut out: Vec<String> = Vec::new();
        for lane in &self.lanes {
            for r in &lane.runs {
                if self.upcoming(r) {
                    continue;
                }
                if let Some(s) = &r.status
                    && !out.contains(s)
                {
                    out.push(s.clone());
                }
            }
        }
        out
    }

    fn any_upcoming(&self) -> bool {
        self.lanes.iter().flat_map(|l| &l.runs).any(|r| self.upcoming(r))
    }

    fn shows_legend(&self) -> bool {
        self.show_legend && (!self.legend_states().is_empty() || self.any_upcoming() || self.has_handle())
    }

    /// The legend laid out in a box `width` wide: the entries in rows a column in from the box's
    /// sides (12 px), two columns apart (16 px), wrapping; the hint (from 640 px, while the chosen
    /// lane can be shifted) at the end of the last row where it fits after the entries, else at the
    /// end of a row of its own, wrapped between words when it is wider than the row.
    fn legend_plan(&self, width: u16) -> LegendPlan {
        if !self.shows_legend() {
            return LegendPlan::default();
        }
        let room = width.saturating_sub(4).max(1);
        let gap = cols(16.0);
        let mut items: Vec<(Option<String>, String)> = self
            .legend_states()
            .into_iter()
            .map(|s| {
                let words = Status::of(s.clone()).words().to_string();
                (Some(s), words)
            })
            .collect();
        if self.any_upcoming() {
            items.push((None, self.words.scheduled.clone()));
        }
        let ellipsis = self.look.glyphs().ellipsis;
        let items: Vec<(Option<String>, String)> = items
            .into_iter()
            .map(|(s, w)| (s, text::truncate(&w, room.saturating_sub(2) as usize, ellipsis)))
            .collect();
        let widths: Vec<u16> = items.iter().map(|(_, w)| 2 + text::width(w) as u16).collect();
        let places = crate::cells::flow(widths.iter().copied(), room, gap);
        let mut plan = LegendPlan {
            rows: places.last().map_or(0, |p| p.1 + 1),
            ..LegendPlan::default()
        };
        // Where the last row's entries end, for the hint after them.
        let end = places.last().zip(widths.last()).map(|(p, w)| p.0 + w);
        for ((state, words), (x, row)) in items.into_iter().zip(places) {
            plan.entries.push(LegendEntry { state, words, x, row });
        }
        if self.has_handle() && width as f64 * PX_PER_COL >= 640.0 {
            let hint = &self.words.hint;
            let hw = text::width(hint) as u16;
            match end {
                Some(e) if e + gap + hw <= room => plan.hint.push((room - hw, plan.rows - 1, hint.clone())),
                _ if hw <= room => {
                    plan.hint.push((room - hw, plan.rows, hint.clone()));
                    plan.rows += 1;
                }
                _ => {
                    for line in text::wrap(hint, room as usize) {
                        plan.hint.push((0, plan.rows, line));
                        plan.rows += 1;
                    }
                }
            }
        }
        plan.rows = plan.rows.max(1);
        plan
    }

    /// The rows it takes in a box `width` wide: the box, the legend's rows and its rule, the ruler
    /// and its rule, the lanes and the rules between them.
    pub fn height(&self, width: u16) -> u16 {
        let lanes: u16 = self.lanes.iter().map(TimelineLane::rows).sum();
        let legend = if self.shows_legend() {
            self.legend_plan(width).rows + 1
        } else {
            0
        };
        2 + legend + 2 + lanes + self.lanes.len().saturating_sub(1) as u16
    }

    /// The stops in Tab's order: each lane's name, the handle after the chosen lane's.
    fn stops(&self) -> Vec<TimelineFocus> {
        let mut s = Vec::new();
        if !self.selectable && !self.has_handle() {
            return s;
        }
        let chosen = self.chosen();
        for (k, l) in self.lanes.iter().enumerate() {
            if l.total {
                continue;
            }
            if self.selectable {
                s.push(TimelineFocus::Lane(k));
            }
            if Some(k) == chosen && self.has_handle() {
                s.push(TimelineFocus::Handle);
            }
        }
        s
    }

    /// Whether a shift by `by` keeps the first upcoming run after now.
    fn may_shift(&self, by: i64) -> bool {
        let (Some(now), Some(first)) = (self.now, self.pending().iter().map(|r| r.at).min()) else {
            return false;
        };
        first + by > now
    }

    fn shift(&self, by: i64) -> TimelineEvent {
        match self.chosen() {
            Some(k) if by != 0 && self.may_shift(by) => TimelineEvent::Shift {
                lane: self.lanes[k].id.clone(),
                by,
            },
            _ => TimelineEvent::Ignored,
        }
    }

    /// What the app says once the runs are shifted (a screen reader's `shifted`, the status line's).
    pub fn shifted_words(&self, lane: &str, by: i64) -> String {
        let name = self.lanes.iter().find(|l| l.id == lane).map_or(lane, |l| &l.name);
        self.words
            .shifted
            .replace("{lane}", name)
            .replace("{amount}", &format_shift(by))
    }

    /// Answer a key while the timeline has focus.
    pub fn handle(&self, state: &mut TimelineState, key: KeyPress) -> TimelineEvent {
        if key.ctrl || key.alt {
            return TimelineEvent::Ignored;
        }
        if key.key == Key::Escape && state.drag.is_some() {
            state.drag = None;
            return TimelineEvent::Moved;
        }
        let stops = self.stops();
        let at = stops.iter().position(|&f| f == state.focus);
        match key.key {
            Key::Tab | Key::BackTab if !stops.is_empty() => {
                let n = stops.len();
                let to = match (at, key.key) {
                    (None, Key::Tab) => Some(0),
                    (None, _) => Some(n - 1),
                    (Some(a), Key::Tab) => (a + 1 < n).then_some(a + 1),
                    (Some(a), _) => a.checked_sub(1),
                };
                state.keyboard = true;
                match to {
                    Some(k) => {
                        state.focus = stops[k];
                        TimelineEvent::Moved
                    }
                    None => {
                        state.focus = TimelineFocus::None;
                        TimelineEvent::Ignored
                    }
                }
            }
            Key::Enter | Key::Char(' ') => match state.focus {
                TimelineFocus::Lane(k) if self.selectable => self
                    .lanes
                    .get(k)
                    .filter(|l| !l.total)
                    .map_or(TimelineEvent::Ignored, |l| TimelineEvent::Select(l.id.clone())),
                _ => TimelineEvent::Ignored,
            },
            Key::Left | Key::Right | Key::PageDown | Key::PageUp
                if state.focus == TimelineFocus::Handle && self.has_handle() =>
            {
                let tw = state.track.1.max(1);
                let by = match key.key {
                    Key::PageDown | Key::PageUp => self.step(tw),
                    _ if key.shift => self.step(tw),
                    _ => self.snap_ms(tw),
                };
                self.shift(if matches!(key.key, Key::Left | Key::PageDown) {
                    -by
                } else {
                    by
                })
            }
            _ => TimelineEvent::Ignored,
        }
    }

    fn lane_at(&self, state: &TimelineState, at: Position) -> Option<(usize, bool)> {
        state.lanes.iter().enumerate().find_map(|(k, (name, track))| {
            if name.contains(at) {
                Some((k, true))
            } else if track.contains(at) {
                Some((k, false))
            } else {
                None
            }
        })
    }

    /// A pointer event, where the lanes were last drawn: a press on another lane's name or track
    /// chooses it; a press on the handle and a drag carry the upcoming runs, the release shifts
    /// them; the hover follows the pointer.
    pub fn pointer(&self, state: &mut TimelineState, p: Pointer) -> TimelineEvent {
        let on_handle = state.handle.is_some_and(|h| h.contains(p.at));
        let lane = self.lane_at(state, p.at).filter(|(k, _)| !self.lanes[*k].total);
        match p.kind {
            PointerKind::Press if on_handle && self.has_handle() => {
                state.drag = Some(Drag {
                    from: p.at.x,
                    by: 0,
                    moved: false,
                    at: p.at,
                });
                state.focus = TimelineFocus::Handle;
                state.keyboard = false;
                TimelineEvent::Moved
            }
            PointerKind::Press if self.selectable => match lane {
                Some((k, on_name)) if on_name || Some(k) != self.chosen() => {
                    state.focus = TimelineFocus::Lane(k);
                    state.keyboard = false;
                    TimelineEvent::Select(self.lanes[k].id.clone())
                }
                _ => TimelineEvent::Ignored,
            },
            PointerKind::Drag => {
                let Some(mut d) = state.drag else {
                    return TimelineEvent::Ignored;
                };
                let dx = p.at.x as i64 - d.from as i64;
                if dx != 0 {
                    d.moved = true;
                }
                let tw = state.track.1.max(1) as i64;
                let snap = self.snap_ms(tw as u16);
                let raw = dx * (self.to - self.from) / tw;
                let mut by = (raw as f64 / snap as f64).round() as i64 * snap;
                // Never before now: the first upcoming run stays after it.
                while by < 0 && !self.may_shift(by) {
                    by += snap;
                }
                d.by = by;
                d.at = p.at;
                state.drag = Some(d);
                TimelineEvent::Moved
            }
            PointerKind::Release => match state.drag.take() {
                Some(d) if d.moved => self.shift(d.by),
                Some(_) => TimelineEvent::Moved,
                None => TimelineEvent::Ignored,
            },
            PointerKind::Move => {
                let hover = lane.map(|(k, _)| k).filter(|_| self.selectable);
                if hover != state.hover || on_handle != state.hover_handle {
                    state.hover = hover;
                    state.hover_handle = on_handle;
                    TimelineEvent::Moved
                } else {
                    TimelineEvent::Ignored
                }
            }
            _ => TimelineEvent::Ignored,
        }
    }

    /// What the status line says: a lane's name and detail while its name has focus; the handle's
    /// name (`Upcoming runs of sync-inventory`) while it has focus; Shift and how far while a drag
    /// carries the runs.
    pub fn tip(&self, state: &TimelineState) -> Option<String> {
        if let Some(by) = state.dragging() {
            return Some(self.words.by.replace("{amount}", &format_shift(by)));
        }
        match state.focus {
            TimelineFocus::Lane(k) => {
                let l = self.lanes.get(k)?;
                Some(match &l.detail {
                    Some(d) => format!("{}, {d}", l.name),
                    None => l.name.clone(),
                })
            }
            TimelineFocus::Handle => {
                let l = self.lanes.get(self.chosen()?)?;
                Some(self.words.upcoming.replace("{lane}", &l.name))
            }
            TimelineFocus::None => None,
        }
    }

    /// A tick's label: the day at the zone's midnight or for a step of a day or more, else the
    /// time on a 24-hour clock.
    pub fn tick_label(&self, t: i64, step: i64) -> String {
        let local = self.zone.local_ms(t);
        let day = local.div_euclid(DAY);
        let in_day = local.rem_euclid(DAY);
        if in_day == 0 || step >= DAY {
            let (_, m, d) = civil(day);
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            format!("{} {d}", MONTHS[(m - 1) as usize])
        } else {
            format!("{:02}:{:02}", in_day / HOUR, (in_day % HOUR) / MIN)
        }
    }

    /// The ticks on the axis for a track `tw` wide: each one's time. They step from the zone's
    /// clock at the axis's start; a step of a day or more lands on the zone's midnight even across
    /// a change of its clock (as sokkel-ui's `timelineTicks`).
    fn ticks(&self, tw: u16) -> (i64, Vec<i64>) {
        let step = self.step(tw);
        let off = self.zone.offset_ms(self.from);
        let local = self.from + off;
        let mut at = local.div_euclid(step) * step;
        if at < local {
            at += step;
        }
        at -= off;
        let mut out = Vec::new();
        while at <= self.to {
            out.push(if step >= DAY {
                at + off - self.zone.offset_ms(at)
            } else {
                at
            });
            at += step;
        }
        (step, out)
    }

    /// The column a time falls in, on a track `tw` wide; none off the axis.
    fn col(&self, t: i64, tw: u16) -> Option<u16> {
        if t < self.from || t > self.to {
            return None;
        }
        let c = ((t - self.from) as i128 * tw as i128 / (self.to - self.from) as i128) as u16;
        Some(c.min(tw.saturating_sub(1)))
    }

    fn run_color(&self, run: &TimelineRun) -> Rgba {
        run.status.as_ref().map_or_else(
            || self.look.color("faint"),
            |s| Status::of(s.clone()).colors(self.look).0,
        )
    }
}

/// The civil date of a day since the epoch: year, month (1 to 12), day.
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl StatefulWidget for &RunTimeline<'_> {
    type State = TimelineState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut TimelineState) {
        let area = area.intersection(buf.area);
        state.lanes.clear();
        state.handle = None;
        if area.width < 20 || area.height < 5 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let key = |state: &str, piece: &str| format!("run-timeline.base.{state}.{piece}");
        let ground = look
            .paint(&key("rest", "box"), "ground")
            .unwrap_or_else(|| look.color("card"));
        let edge = look
            .paint(&key("rest", "box"), "edge")
            .unwrap_or_else(|| look.color("border"));
        let ink = look.color("card-foreground");
        let quiet = look.color("muted-foreground");
        let page = look.color("background");
        let bx = look.box_glyphs("radius-surface");

        // The box.
        let (x0, y0, x1, y1) = (area.x, area.y, area.right() - 1, area.bottom() - 1);
        let side = Style::new().fg(t(edge)).bg(t(page));
        buf[(x0, y0)].set_symbol(bx.top_start).set_style(side);
        buf[(x1, y0)].set_symbol(bx.top_end).set_style(side);
        buf[(x0, y1)].set_symbol(bx.bottom_start).set_style(side);
        buf[(x1, y1)].set_symbol(bx.bottom_end).set_style(side);
        for x in x0 + 1..x1 {
            buf[(x, y0)].set_symbol(bx.across).set_style(side);
            buf[(x, y1)].set_symbol(bx.across).set_style(side);
        }
        for y in y0 + 1..y1 {
            buf[(x0, y)].set_symbol(bx.down).set_style(side);
            buf[(x1, y)].set_symbol(bx.down).set_style(side);
        }
        let inner = Rect::new(x0 + 1, y0 + 1, area.width - 2, area.height - 2);
        buf.set_style(inner, Style::new().bg(t(ground)).fg(t(ink)));
        let rule_row = |buf: &mut Buffer, y: u16, color: Rgba| {
            if y >= inner.bottom() {
                return;
            }
            buf[(x0, y)].set_symbol(bx.tee_start).set_fg(t(color));
            for x in inner.x..inner.right() {
                buf[(x, y)].set_symbol(bx.across).set_fg(t(color));
            }
            buf[(x1, y)].set_symbol(bx.tee_end).set_fg(t(color));
        };

        let nw = RunTimeline::name_width(area.width).min(inner.width / 2);
        let tx = inner.x + nw;
        let tw = inner.right().saturating_sub(tx);
        state.track = (tx, tw);
        let help = TextRole::Help.style(look);
        let mut y = inner.y;

        // The legend.
        if self.shows_legend() {
            let li = look.paint(&key("rest", "legend"), "ink").unwrap_or(quiet);
            let lr = look.paint(&key("rest", "legend"), "rule").unwrap_or(edge);
            let plan = self.legend_plan(area.width);
            let lx = inner.x + 1;
            for e in &plan.entries {
                let ey = y + e.row;
                if ey >= inner.bottom() {
                    break;
                }
                let (g, c) = match &e.state {
                    Some(s) => (glyphs.status_dot, Status::of(s.clone()).colors(look).0),
                    None => (glyphs.dot_hollow, quiet),
                };
                buf[(lx + e.x, ey)].set_symbol(g).set_fg(t(c));
                buf.set_string(lx + e.x + 2, ey, &e.words, help.fg(t(li)));
            }
            for (x, row, words) in &plan.hint {
                if y + row < inner.bottom() {
                    buf.set_string(lx + x, y + row, words, help.fg(t(li)));
                }
            }
            rule_row(buf, y + plan.rows, lr);
            y += plan.rows + 1;
        }

        // The ruler.
        let (step, ticks) = self.ticks(tw);
        let tick_ink = look.paint(&key("rest", "tick"), "ink").unwrap_or(quiet);
        let now_col = self.now.and_then(|n| self.col(n, tw));
        let near_end = (tw as f64 * 0.02).ceil() as u16;
        let now_room = cols(40.0);
        let mut tick_cols = Vec::new();
        if y < inner.bottom() {
            for &tk in &ticks {
                let Some(c) = self.col(tk, tw) else { continue };
                tick_cols.push(c);
                if c < near_end || c + near_end >= tw {
                    continue;
                }
                if now_col.is_some_and(|n| n.abs_diff(c) < now_room) {
                    continue;
                }
                let label = self.tick_label(tk, step);
                let lw = text::width(&label) as u16;
                let lx = (tx + c).saturating_sub(lw / 2);
                if lx >= tx && lx + lw <= inner.right() {
                    buf.set_string(lx, y, &label, help.fg(t(tick_ink)));
                }
            }
            if let Some(n) = now_col {
                let nk = key("rest", "nowLabel");
                let ng = look.paint(&nk, "ground").unwrap_or_else(|| look.color("primary"));
                let ni = look
                    .paint(&nk, "ink")
                    .unwrap_or_else(|| look.color("primary-foreground"));
                let label = format!(" {} ", self.words.now.to_uppercase());
                let lw = text::width(&label) as u16;
                let lx = (tx + n)
                    .saturating_sub(lw / 2)
                    .max(tx)
                    .min(inner.right().saturating_sub(lw));
                buf.set_string(lx, y, &label, TextRole::Badge.style(look).fg(t(ni)).bg(t(ng)));
            }
            let ar = look.paint(&key("rest", "axis"), "rule").unwrap_or(edge);
            rule_row(buf, y + 1, ar);
            y += 2;
        }

        // The lanes.
        let chosen = self.chosen();
        let grid = look.paint(&key("rest", "gridLine"), "ground").unwrap_or(edge);
        let now_ink = look
            .paint(&key("rest", "nowLine"), "ground")
            .unwrap_or_else(|| look.color("primary"));
        // In sixteen colors the chosen lane draws no wash, its start edge carrying the choice, so
        // its runs keep their states' colors (`colorDepth.ansi16.stateWash`, the cells note).
        let accent = look
            .paint(&key("selected", "lane"), "ground")
            .filter(|_| look.depth() != Depth::Ansi16);
        let dragging = state.dragging();
        let ring = look
            .ring(&key("focus", "name"), "outline")
            .unwrap_or_else(|| look.color("ring"));
        for (k, lane) in self.lanes.iter().enumerate() {
            if y >= inner.bottom() {
                break;
            }
            if k > 0 {
                let rk = if lane.total {
                    key("total", "lane")
                } else {
                    key("rest", "lane")
                };
                rule_row(buf, y, look.paint(&rk, "rule").unwrap_or(edge));
                y += 1;
            }
            let rows = lane.rows().min(inner.bottom().saturating_sub(y));
            if rows == 0 {
                break;
            }
            let name_r = Rect::new(inner.x, y, nw, rows);
            let track_r = Rect::new(tx, y, tw, rows);
            state.lanes.push((name_r, track_r));
            let selected = chosen == Some(k);
            let hovered = self.selectable && !lane.total && state.hover == Some(k);
            if let (true, Some(a)) = (selected, accent) {
                buf.set_style(Rect::new(inner.x, y, inner.width, rows), Style::new().bg(t(a)));
            }
            if hovered && !selected {
                if let Some(g) = look.paint(&key("hover", "name"), "ground") {
                    buf.set_style(name_r, Style::new().bg(t(g)));
                }
                if let Some(g) = look.paint(&key("hover", "track"), "ground") {
                    buf.set_style(track_r, Style::new().bg(t(g)));
                }
            }
            // The name and its detail.
            let focused = state.keyboard && state.focus == TimelineFocus::Lane(k);
            if focused && !bare {
                for r in 0..rows {
                    buf[(inner.x, y + r)].set_symbol(glyphs.focus_mark).set_fg(t(ring));
                }
            } else if selected {
                let p = look
                    .paint(&key("selected", "name"), "edge")
                    .unwrap_or_else(|| look.color("primary"));
                for r in 0..rows {
                    buf[(inner.x, y + r)].set_symbol(glyphs.focus_mark).set_fg(t(p));
                }
            }
            let role = if lane.total { TextRole::Label } else { TextRole::Body };
            let mut st = role.style(look).fg(t(ink));
            if bare && (focused || selected) {
                st = st.add_modifier(Modifier::REVERSED);
            }
            let room = nw.saturating_sub(2) as usize;
            buf.set_string(inner.x + 1, y, text::truncate(&lane.name, room, glyphs.ellipsis), st);
            if let (Some(d), true) = (&lane.detail, rows > 1) {
                let di = look.paint(&key("rest", "laneDetail"), "ink").unwrap_or(quiet);
                buf.set_string(
                    inner.x + 1,
                    y + 1,
                    text::truncate(d, room, glyphs.ellipsis),
                    help.fg(t(di)),
                );
            }
            // The grid lines and the now line down the track.
            for r in 0..rows {
                for &c in tick_cols.iter().filter(|&&c| c > 0 && c + 1 < tw) {
                    buf[(tx + c, y + r)].set_symbol(bx.down).set_fg(t(grid));
                }
                if let Some(n) = now_col {
                    buf[(tx + n, y + r)].set_symbol(bx.down).set_fg(t(now_ink));
                }
            }
            // The handle, under the chosen lane's upcoming runs.
            let pending = selected && self.has_handle();
            let shift = if pending { dragging.unwrap_or(0) } else { 0 };
            if pending {
                let ups: Vec<i64> = lane.runs.iter().filter(|r| self.upcoming(r)).map(|r| r.at).collect();
                let last = ups.iter().copied().max().unwrap_or(0) + shift;
                let first = ups.iter().copied().min().unwrap_or(0) + shift;
                // A column clear of the now line, so the ring before it never hides the line.
                let start = now_col
                    .map(|n| n + 2)
                    .or_else(|| self.col(first, tw))
                    .unwrap_or(0)
                    .min(self.col(first, tw).unwrap_or(0));
                let stop = (self.col(last.min(self.to), tw).unwrap_or(tw.saturating_sub(1)) + 1 + cols(8.0)).min(tw);
                if stop > start {
                    let hs = if state.hover_handle { "hover" } else { "rest" };
                    let hg = look.paint(&key(hs, "handle"), "ground").unwrap_or(ground);
                    let hr = Rect::new(tx + start, y, stop - start, 1);
                    buf.set_style(hr, Style::new().bg(t(hg)));
                    let gi = look
                        .paint(&key("rest", "grip"), "ink")
                        .unwrap_or_else(|| look.color("primary"));
                    buf[(hr.x, y)].set_symbol(glyphs.grip).set_fg(t(gi));
                    state.handle = Some(hr);
                    if state.keyboard && state.focus == TimelineFocus::Handle && !bare {
                        if hr.x > inner.x {
                            buf[(hr.x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                        }
                        if hr.right() < inner.right() {
                            buf[(hr.right(), y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                        }
                    }
                }
            }
            // The runs.
            let ghost = look
                .paint(&key("rest", "ghost"), "edge")
                .unwrap_or_else(|| look.color("border-strong"));
            let up_ink = look.paint(&key("upcoming", "run"), "edge").unwrap_or(quiet);
            for run in &lane.runs {
                let up = self.upcoming(run);
                let by = if up { shift } else { 0 };
                if by != 0
                    && let Some(c) = self.col(run.at, tw)
                {
                    buf[(tx + c, y)].set_symbol(glyphs.dot).set_fg(t(ghost));
                }
                let (at, end) = (run.at + by, run.end.map(|e| e + by));
                if at > self.to || end.unwrap_or(at) < self.from {
                    continue;
                }
                let c0 = self.col(at.max(self.from), tw).unwrap_or(0);
                let color = if up { up_ink } else { self.run_color(run) };
                match end {
                    None => {
                        let g = if up { glyphs.dot_hollow } else { glyphs.status_dot };
                        buf[(tx + c0, y)].set_symbol(g).set_fg(t(color));
                    }
                    Some(e) => {
                        let c1 = self.col(e.min(self.to), tw).unwrap_or(c0).max(c0);
                        let g = if up { glyphs.rule } else { glyphs.heavy_rule };
                        for c in c0..=c1 {
                            buf[(tx + c, y)].set_symbol(g).set_fg(t(color));
                        }
                    }
                }
            }
            y += rows;
        }

        // The card at the pointer while a drag carries the runs.
        if let (Some(by), Some(d)) = (dragging, state.drag) {
            let ck = key("rest", "card");
            let cg = look.paint(&ck, "ground").unwrap_or(ground);
            let words = format!(" {} ", self.words.by.replace("{amount}", &format_shift(by)));
            let w = text::width(&words) as u16;
            let cx = (d.at.x + cols(12.0)).min(buf.area.right().saturating_sub(w));
            let cy = (d.at.y + 1).min(buf.area.bottom().saturating_sub(1));
            // The card stands on the box's own ground: its edge at its ends sets it apart (T3).
            let ce = look.color("border-strong");
            let (a, b) = if bare {
                (glyphs.bare_start, glyphs.bare_end)
            } else {
                (glyphs.edge_start, glyphs.edge_end)
            };
            buf.set_string(cx, cy, &words, help.fg(t(ink)).bg(t(cg)));
            buf.set_string(cx, cy, a, Style::new().fg(t(ce)).bg(t(cg)));
            buf.set_string(cx + w - 1, cy, b, Style::new().fg(t(ce)).bg(t(cg)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::Scheme;

    #[test]
    fn a_step_of_a_day_lands_on_the_zones_midnight_across_its_clock_change() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        // 2026-03-26 to 2026-04-03 UTC; Oslo moves its clock an hour ahead on 2026-03-29.
        let tl = RunTimeline::new(&look, [], 1_774_483_200_000, 1_775_174_400_000).time_zone("Europe/Oslo");
        let (step, ticks) = tl.ticks(100);
        assert_eq!(step, DAY);
        // Midnight on the 29th is 23:00 UTC the day before; on the 30th, 22:00 UTC.
        assert!(ticks.contains(&1_774_738_800_000), "{ticks:?}");
        assert!(ticks.contains(&1_774_821_600_000), "{ticks:?}");
        assert_eq!(tl.tick_label(1_774_821_600_000, step), "Mar 30");
        // An hour's step reads the clock at each tick: noon UTC on the 29th is 14:00 there.
        assert_eq!(tl.tick_label(1_774_785_600_000, HOUR), "14:00");
    }
}
