//! DetectionTimeline, from sokkel-design `parts/detection-timeline`.
//!
//! Where things were seen over a video, as a playback bar marked with them: the alerts on a lane of
//! their own, a lane per kind of thing, a playhead at the moment shown and the time along the
//! foot; with seeking, a span or a press on a lane seeks the player.
//!
//! In cells, as the spec's `cells` note says (proposal c10, decided):
//! - The lanes' names as wide as the widest, at most 16 columns, then a column (12 px), then the
//!   tracks across the rest. The lanes stand row on row (4 px between is no blank row) and the axis
//!   is the row under the last; density changes nothing.
//! - A lane is one row: its name in `muted-foreground` cut with an ellipsis (`Alerts` in
//!   `critical-ink`, its 450 the body weight), then the lane's flat ground across the track.
//! - A span is the columns from its start to its end, rounded outward so it never vanishes (at
//!   least a column), filling its row: `critical` on the alerts lane, else `track-<affiliation>`,
//!   or `primary`, at full strength, the span's ground, at rest and under the pointer alike: the
//!   85 percent over the lane is not drawn in cells, since the lane under it is translucent and
//!   cannot be resolved (open questions, C10, decided in sokkel-design e5af65b). Without color a
//!   span is the `swatch` glyph across its columns.
//! - The playhead is the column at the moment, `scroll-track` in `foreground` over the lane's and
//!   the span's ground in each lane's row.
//! - The axis is one row: each tick's time in `muted-foreground` at its column, on a step a reader
//!   counts in (about six), the last held inside the end, fewer where the times would touch.
//! - Tab reaches each span and Enter seeks to its start; a press on a lane seeks to that column's
//!   moment. Keyboard focus on a span is `focus-ring-start` and `focus-ring-end` in `ring` in the
//!   columns beside it where the lane has them, else the span in reverse video, and reverse video
//!   without color. The status line says the focused span's seek (`Go to person p-23 at 0:04`).

use crate::detections::{self, DetectionSpan};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// The steps a reader counts in, in seconds.
const STEPS: [f64; 13] = [
    1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0,
];

/// The timeline's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionTimelineWords {
    pub timeline: String,
    pub alerts: String,
    /// `{name}` and `{time}` written in.
    pub seek: String,
}

impl Default for DetectionTimelineWords {
    fn default() -> DetectionTimelineWords {
        DetectionTimelineWords {
            timeline: "Detections over time".into(),
            alerts: "Alerts".into(),
            seek: "Go to {name} at {time}".into(),
        }
    }
}

impl DetectionTimelineWords {
    /// A word by its message id (`detectionTimeline.alerts`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "detectionTimeline.timeline" => &self.timeline,
            "detectionTimeline.alerts" => &self.alerts,
            "detectionTimeline.seek" => &self.seek,
            _ => return None,
        })
    }

    pub fn seek(&self, name: &str, time: &str) -> String {
        self.seek.replace("{name}", name).replace("{time}", time)
    }
}

/// The span with keyboard focus, the one under the pointer, and where the last frame drew them.
#[derive(Debug, Clone, Default)]
pub struct DetectionTimelineState {
    /// The focused span, by its place among the stops (lane by lane, then by start).
    pub focus: Option<usize>,
    pub hovered: Option<usize>,
    spans: Vec<Rect>,
    tracks: Vec<Rect>,
}

impl DetectionTimelineState {
    pub fn focused(mut self, focus: usize) -> Self {
        self.focus = Some(focus);
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DetectionTimelineEvent {
    Ignored,
    Moved,
    /// Seek the player to this moment, in seconds (`onSeek`).
    Seek(f64),
}

/// One lane: its name, whether it is the alerts lane, and its spans by index.
struct Lane {
    name: String,
    alert: bool,
    spans: Vec<usize>,
}

/// Where things were seen over a video. Build it each frame and draw it with its state.
#[derive(Debug, Clone)]
pub struct DetectionTimeline<'a> {
    look: &'a Look,
    spans: &'a [DetectionSpan],
    duration: f64,
    time: Option<f64>,
    seeks: bool,
    labels: Option<Vec<String>>,
    words: DetectionTimelineWords,
}

impl<'a> DetectionTimeline<'a> {
    /// The spans over a video `duration` seconds long.
    pub fn new(look: &'a Look, spans: &'a [DetectionSpan], duration: f64) -> DetectionTimeline<'a> {
        DetectionTimeline {
            look,
            spans,
            duration,
            time: None,
            seeks: false,
            labels: None,
            words: DetectionTimelineWords::default(),
        }
    }

    /// The playhead, in seconds.
    pub fn time(mut self, time: f64) -> Self {
        self.time = Some(time);
        self
    }

    /// The spans are buttons and a press on a lane seeks (`onSeek`).
    pub fn seeks(mut self, on: bool) -> Self {
        self.seeks = on;
        self
    }

    /// Which labels get lanes, in this order.
    pub fn labels(mut self, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.labels = Some(labels.into_iter().map(Into::into).collect());
        self
    }

    pub fn words(mut self, words: DetectionTimelineWords) -> Self {
        self.words = words;
        self
    }

    fn length(&self) -> f64 {
        if self.duration > 0.0 { self.duration } else { 1.0 }
    }

    fn lanes(&self) -> Vec<Lane> {
        let mut lanes = Vec::new();
        let alerts: Vec<usize> = (0..self.spans.len()).filter(|&k| self.spans[k].alert).collect();
        if !alerts.is_empty() {
            lanes.push(Lane {
                name: self.words.alerts.clone(),
                alert: true,
                spans: alerts,
            });
        }
        let kinds: Vec<String> = match &self.labels {
            Some(l) => l.clone(),
            None => {
                let mut seen: Vec<String> = Vec::new();
                for s in self.spans {
                    let k = s.label.clone().unwrap_or_default();
                    if !seen.contains(&k) {
                        seen.push(k);
                    }
                }
                seen
            }
        };
        for kind in kinds {
            let mut spans: Vec<usize> = (0..self.spans.len())
                .filter(|&k| !self.spans[k].alert && self.spans[k].label.as_deref().unwrap_or("") == kind)
                .collect();
            spans.sort_by(|a, b| self.spans[*a].start.total_cmp(&self.spans[*b].start));
            lanes.push(Lane {
                name: kind,
                alert: false,
                spans,
            });
        }
        lanes
    }

    /// The spans in the order Tab reaches them: lane by lane, each by its start.
    fn stops(&self) -> Vec<usize> {
        self.lanes().into_iter().flat_map(|l| l.spans).collect()
    }

    /// Its rows: a lane each, and the axis.
    pub fn height(&self) -> u16 {
        self.lanes().len() as u16 + 1
    }

    /// What the status line says while a span has focus: its seek.
    pub fn tip(&self, state: &DetectionTimelineState) -> Option<String> {
        let k = *self.stops().get(state.focus?)?;
        let s = &self.spans[k];
        Some(self.words.seek(&s.name(), &detections::time_words(s.start)))
    }

    /// A key. Tab and Shift+Tab move along the spans when the timeline seeks; past them it is the
    /// app's. Enter seeks to the focused span's start.
    pub fn handle(&self, state: &mut DetectionTimelineState, key: KeyPress) -> DetectionTimelineEvent {
        if !self.seeks || key.ctrl || key.alt {
            return DetectionTimelineEvent::Ignored;
        }
        let stops = self.stops();
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let next = match (state.focus, key.is(Key::Tab)) {
                (None, true) => Some(0),
                (None, false) => stops.len().checked_sub(1),
                (Some(k), true) => k.checked_add(1),
                (Some(k), false) => k.checked_sub(1),
            };
            return match next.filter(|n| *n < stops.len()) {
                Some(n) => {
                    state.focus = Some(n);
                    DetectionTimelineEvent::Moved
                }
                None => {
                    state.focus = None;
                    DetectionTimelineEvent::Ignored
                }
            };
        }
        match (state.focus.and_then(|f| stops.get(f)), key.key) {
            (Some(&k), Key::Enter) => DetectionTimelineEvent::Seek(self.spans[k].start),
            _ => DetectionTimelineEvent::Ignored,
        }
    }

    /// A press on a span seeks to its start, one elsewhere on a lane to that column's moment; the
    /// pointer over a span hovers it.
    pub fn pointer(&self, state: &mut DetectionTimelineState, p: Pointer) -> DetectionTimelineEvent {
        if !self.seeks {
            return DetectionTimelineEvent::Ignored;
        }
        let hit = state.spans.iter().position(|r| r.contains(p.at));
        match p.kind {
            PointerKind::Move => {
                let was = state.hovered;
                state.hovered = hit;
                if was == hit {
                    DetectionTimelineEvent::Ignored
                } else {
                    DetectionTimelineEvent::Moved
                }
            }
            PointerKind::Press => {
                let stops = self.stops();
                if let Some(n) = hit {
                    return DetectionTimelineEvent::Seek(self.spans[stops[n]].start);
                }
                match state.tracks.iter().find(|r| r.contains(p.at)) {
                    Some(r) => {
                        let share = (p.at.x - r.x) as f64 / r.width.max(1) as f64;
                        DetectionTimelineEvent::Seek((share * self.length()).clamp(0.0, self.length()))
                    }
                    None => DetectionTimelineEvent::Ignored,
                }
            }
            _ => DetectionTimelineEvent::Ignored,
        }
    }

    /// The tick step: the least step that gives no more than six ticks.
    pub fn tick_step(&self) -> f64 {
        let length = self.length();
        STEPS.into_iter().find(|s| length / s <= 6.0).unwrap_or(3600.0)
    }

    /// The column a moment stands at in a track.
    fn column(&self, track: Rect, t: f64) -> u16 {
        let f = (t / self.length()).clamp(0.0, 1.0);
        track.x + ((f * track.width as f64).floor() as u16).min(track.width.saturating_sub(1))
    }

    /// A span's columns in a track: from its start to its end, rounded outward, at least one.
    pub fn span_columns(&self, track: Rect, span: &DetectionSpan) -> (u16, u16) {
        let w = track.width as f64;
        let share = |t: f64| (t / self.length()).clamp(0.0, 1.0);
        let left = (share(span.start) * w).floor() as u16;
        let right = ((share(span.end) * w).ceil() as u16).min(track.width);
        let left = left.min(track.width.saturating_sub(1));
        (track.x + left, (right.saturating_sub(left)).max(1))
    }
}

impl StatefulWidget for &DetectionTimeline<'_> {
    type State = DetectionTimelineState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut DetectionTimelineState) {
        let area = area.intersection(buf.area);
        state.spans.clear();
        state.tracks.clear();
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let lanes = self.lanes();
        let name_w = lanes
            .iter()
            .map(|l| text::width(&l.name) as u16)
            .max()
            .unwrap_or(0)
            .min(16)
            .min(area.width / 3);
        let track_x = area.x + name_w + 1;
        let track_w = area.right().saturating_sub(track_x);
        if track_w == 0 {
            return;
        }
        let lane_ground = look
            .paint("detection-timeline.base.rest.lane", "ground")
            .unwrap_or_else(|| look.color("muted"));
        let head = look
            .paint("detection-timeline.base.rest.playhead", "ground")
            .unwrap_or_else(|| look.color("foreground"));
        let quiet = look.color("muted-foreground");
        let ring = look.color("ring");
        let stops = self.stops();
        let focused = state.focus.and_then(|f| stops.get(f).copied());
        let mut stop_rects = vec![Rect::default(); stops.len()];
        for (row, lane) in lanes.iter().enumerate() {
            let y = area.y + row as u16;
            if y >= area.bottom().saturating_sub(1) && row > 0 {
                break;
            }
            // The name.
            let (ink, role) = if lane.alert {
                (look.color("critical-ink"), TextRole::Body)
            } else {
                (quiet, TextRole::Help)
            };
            let name = text::truncate(&lane.name, name_w as usize, g.ellipsis);
            buf.set_stringn(area.x, y, name, name_w as usize, role.style(look).fg(t(ink)));
            // The track.
            let track = Rect::new(track_x, y, track_w, 1);
            state.tracks.push(track);
            buf.set_style(track, Style::new().bg(t(lane_ground)));
            for x in track.x..track.right() {
                buf[(x, y)].set_symbol(" ");
            }
            for &k in &lane.spans {
                let span = &self.spans[k];
                // C10, decided: in cells a span is drawn at its full-strength form, its hover form.
                let color = if lane.alert {
                    look.color("critical")
                } else {
                    detections::color(look, span.affiliation)
                };
                let (x, w) = self.span_columns(track, span);
                let r = Rect::new(x, y, w, 1);
                if let Some(n) = stops.iter().position(|s| *s == k) {
                    stop_rects[n] = r;
                }
                for cx in r.x..r.right() {
                    let cell = &mut buf[(cx, y)];
                    if bare {
                        cell.set_symbol(g.swatch);
                    } else {
                        cell.set_bg(t(color));
                    }
                }
                if focused == Some(k) && self.seeks {
                    let beside = r.x > track.x && r.right() < track.right();
                    if beside && !bare {
                        buf[(r.x - 1, y)].set_symbol(g.ring_start).set_fg(t(ring));
                        buf[(r.right(), y)].set_symbol(g.ring_end).set_fg(t(ring));
                    } else {
                        for cx in r.x..r.right() {
                            buf[(cx, y)].modifier.insert(Modifier::REVERSED);
                        }
                    }
                }
            }
            if let Some(time) = self.time {
                let x = self.column(track, time);
                buf[(x, y)].set_symbol(g.scroll_track).set_fg(t(head));
            }
        }
        if self.seeks {
            state.spans = stop_rects;
        }

        // The axis, the row under the last lane.
        let ay = area.y + lanes.len() as u16;
        if ay >= area.bottom() {
            return;
        }
        let track = Rect::new(track_x, ay, track_w, 1);
        let step = self.tick_step();
        let count = (self.length() / step).floor() as usize + 1;
        let mut free = track.x;
        let st = TextRole::Help.style(look).fg(t(quiet));
        for k in 0..count {
            let at = k as f64 * step;
            let words = detections::time_words(at);
            let w = text::width(&words) as u16;
            let x = self.column(track, at).min(track.right().saturating_sub(w));
            if x < free {
                continue;
            }
            buf.set_stringn(x, ay, &words, w as usize, st);
            free = x + w + 1;
        }
    }
}
