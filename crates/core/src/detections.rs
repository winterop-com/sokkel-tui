//! What the video parts share, from sokkel-ui's `lib/detections.ts`: detections and their samples,
//! where a detection is at a moment, the spans it was seen in, the square cropped around it and the
//! view followed on it, and its colors as the overlay paints them.
//!
//! A picture is the app's (principle 21, `cells.rules`, proposal c10 as the owner decided it): a
//! cell holds no picture, so a video part leaves the picture's cells to the app and hands it back
//! where they are ([`Picture`]): the area in cells and the part of the picture shown there, in the
//! picture's shares. A picture of a fixed shape takes its rows from its columns by the cell's shape
//! ([`crate::cells::picture_rows`]).

use crate::look::{Look, Rgba};
use crate::map::Affiliation;
use ratatui::layout::Rect;

/// How long a box stays after its last sample, in seconds (`hold`).
pub const HOLD: f64 = 0.5;
/// The longest gap between two samples a box glides across, in seconds (`gap`).
pub const GAP: f64 = 1.0;

/// A part of a picture in shares of its size from its top left corner: `x` and `w` of its width,
/// `y` and `h` of its height, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Share {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Share {
    /// The whole picture.
    pub const WHOLE: Share = Share {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    };

    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Share {
        Share { x, y, w, h }
    }

    /// The cells this part covers in a picture drawn at `area`, snapped outward to whole cells and
    /// kept inside it.
    pub fn cells(&self, area: Rect) -> Rect {
        let (w, h) = (area.width as f64, area.height as f64);
        let left = (self.x * w).floor().clamp(0.0, w) as u16;
        let top = (self.y * h).floor().clamp(0.0, h) as u16;
        let right = ((self.x + self.w) * w).ceil().clamp(0.0, w) as u16;
        let bottom = ((self.y + self.h) * h).ceil().clamp(0.0, h) as u16;
        Rect::new(
            area.x + left,
            area.y + top,
            right.saturating_sub(left).max(1).min(area.width.saturating_sub(left)),
            bottom.saturating_sub(top).max(1).min(area.height.saturating_sub(top)),
        )
    }

    /// This part as seen through `view` (another part of the same picture, shown whole): its
    /// shares of the view.
    pub fn within(&self, view: Share) -> Share {
        Share {
            x: (self.x - view.x) / view.w.max(f64::EPSILON),
            y: (self.y - view.y) / view.h.max(f64::EPSILON),
            w: self.w / view.w.max(f64::EPSILON),
            h: self.h / view.h.max(f64::EPSILON),
        }
    }

    fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// Where the app draws a picture: the area in cells, and the part of the picture shown in it, in
/// the picture's shares (the whole picture, a crop, or a followed view).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    pub cells: Rect,
    pub view: Share,
}

/// Where a detection was at one moment of a video: `time` in seconds of the video, its box in the
/// picture's shares, and how sure the finder was (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub time: f64,
    pub bbox: Share,
    pub confidence: Option<f64>,
}

impl Sample {
    pub fn new(time: f64, x: f64, y: f64, w: f64, h: f64) -> Sample {
        Sample {
            time,
            bbox: Share::new(x, y, w, h),
            confidence: None,
        }
    }

    pub fn confidence(mut self, confidence: f64) -> Self {
        self.confidence = Some(confidence);
        self
    }
}

/// One thing a finder follows through a video, such as a person or a vehicle: its track's id, what
/// it is, its affiliation (its color, as a map colors its track) and its samples in time order.
#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    pub id: String,
    pub label: Option<String>,
    pub affiliation: Option<Affiliation>,
    pub samples: Vec<Sample>,
}

impl Detection {
    pub fn new(id: impl Into<String>) -> Detection {
        Detection {
            id: id.into(),
            label: None,
            affiliation: None,
            samples: Vec::new(),
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn affiliation(mut self, affiliation: Affiliation) -> Self {
        self.affiliation = Some(affiliation);
        self
    }

    pub fn samples(mut self, samples: impl IntoIterator<Item = Sample>) -> Self {
        self.samples = samples.into_iter().collect();
        self
    }

    /// Its name as the parts say it: its label and id (`person p-23`), or its id alone.
    pub fn name(&self) -> String {
        match &self.label {
            Some(l) => format!("{l} {}", self.id),
            None => self.id.clone(),
        }
    }

    /// Where it is at `time`: between two samples no further apart than `gap` it glides from one to
    /// the next, after a sample it holds for `hold`, and before its first sample or once the hold is
    /// over it is nowhere.
    pub fn at(&self, time: f64, hold: f64, gap: f64) -> Option<Sample> {
        let next = self.samples.partition_point(|s| s.time <= time);
        let before = *self.samples.get(next.checked_sub(1)?)?;
        if let Some(after) = self.samples.get(next)
            && after.time - before.time <= gap
        {
            let share = if after.time == before.time {
                0.0
            } else {
                (time - before.time) / (after.time - before.time)
            };
            let mix = |a: f64, b: f64| a + (b - a) * share;
            return Some(Sample {
                time,
                bbox: Share::new(
                    mix(before.bbox.x, after.bbox.x),
                    mix(before.bbox.y, after.bbox.y),
                    mix(before.bbox.w, after.bbox.w),
                    mix(before.bbox.h, after.bbox.h),
                ),
                confidence: before.confidence,
            });
        }
        (time - before.time <= hold).then_some(before)
    }

    /// Where it was last seen at or before `time`, held or not: a followed view's hold while lost.
    pub fn last_seen(&self, time: f64) -> Option<Sample> {
        let next = self.samples.partition_point(|s| s.time <= time);
        self.samples.get(next.checked_sub(1)?).copied()
    }
}

/// A stretch of a video in which one detection was seen, in seconds; `alert` puts it on the
/// timeline's alerts lane.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectionSpan {
    pub id: String,
    pub label: Option<String>,
    pub affiliation: Option<Affiliation>,
    pub start: f64,
    pub end: f64,
    pub alert: bool,
}

impl DetectionSpan {
    pub fn new(id: impl Into<String>, start: f64, end: f64) -> DetectionSpan {
        DetectionSpan {
            id: id.into(),
            label: None,
            affiliation: None,
            start,
            end,
            alert: false,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn affiliation(mut self, affiliation: Affiliation) -> Self {
        self.affiliation = Some(affiliation);
        self
    }

    pub fn alert(mut self, alert: bool) -> Self {
        self.alert = alert;
        self
    }

    /// Its name as a seek says it: its label and id, or its id alone.
    pub fn name(&self) -> String {
        match &self.label {
            Some(l) => format!("{l} {}", self.id),
            None => self.id.clone(),
        }
    }
}

/// The stretches in which each detection was seen: from a sample to the last one before a gap
/// longer than `gap`, each held `hold` past its last sample, as [`Detection::at`] shows them.
/// Ordered by start.
pub fn spans(detections: &[Detection], hold: f64, gap: f64) -> Vec<DetectionSpan> {
    let mut out = Vec::new();
    for d in detections {
        let mut start: Option<f64> = None;
        let mut last = 0.0;
        let close = |out: &mut Vec<DetectionSpan>, start: f64, last: f64| {
            out.push(DetectionSpan {
                id: d.id.clone(),
                label: d.label.clone(),
                affiliation: d.affiliation,
                start,
                end: last + hold,
                alert: false,
            });
        };
        for s in &d.samples {
            match start {
                None => start = Some(s.time),
                Some(st) if s.time - last > gap => {
                    close(&mut out, st, last);
                    start = Some(s.time);
                }
                _ => {}
            }
            last = s.time;
        }
        if let Some(st) = start {
            close(&mut out, st, last);
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// The square part of a picture `aspect` wide for each unit tall that holds `bbox` with `room` of
/// it around (1.4 for a gallery's crop), in the picture's shares, centered on the box and kept
/// inside the picture.
pub fn crop_around(bbox: Share, aspect: f64, room: f64) -> Share {
    let side = (bbox.w * aspect).max(bbox.h) * room;
    let side = side.min(1.0);
    let w = (side / aspect).min(1.0);
    let h = side;
    let (cx, cy) = bbox.center();
    let inside = |middle: f64, size: f64| (middle - size / 2.0).max(0.0).min(1.0 - size);
    Share::new(inside(cx, w), inside(cy, h), w, h)
}

/// The view a followed detection holds (video-follow's): `room` times the box's larger side, never
/// less than a fifth of the picture nor more than all of it, centered on the box and kept inside.
pub fn follow_region(bbox: Share, room: f64) -> Share {
    let size = (bbox.w.max(bbox.h) * room).clamp(0.2, 1.0);
    let (cx, cy) = bbox.center();
    let inside = |middle: f64| (middle - size / 2.0).max(0.0).min(1.0 - size);
    Share::new(inside(cx), inside(cy), size, size)
}

/// A time in a video as the parts write it: `0:04`, `1:30`, `1:02:05`.
pub fn time_words(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// A confidence as a whole percent: `92%`.
pub fn percent(confidence: f64) -> String {
    format!("{}%", (confidence * 100.0).round() as i64)
}

/// A detection's color: `track-<affiliation>`, or `primary` without one (opaque tokens; in
/// sixteen colors the affiliation's index).
pub(crate) fn color(look: &Look, affiliation: Option<Affiliation>) -> Rgba {
    affiliation.map_or_else(|| look.color("primary"), |a| a.color(look))
}

/// A mark stepped back while another is selected: its color at 45 percent over `terminal`, the
/// mark's `faded.steppedBack` form. The contract resolves it for `primary` only (open questions,
/// C10): a track color has none yet, so its mark keeps its full color.
pub(crate) fn stepped_back(look: &Look, affiliation: Option<Affiliation>) -> Rgba {
    match affiliation {
        None => look
            .faded_as("detection-overlay.base.rest.mark", "edge", "steppedBack")
            .unwrap_or_else(|| look.color("primary")),
        // C10: track-<affiliation> at 45 percent over terminal is not resolved yet.
        Some(a) => a.color(look),
    }
}

/// The selected mark's wash: its color at 15 percent over `terminal` (the selected mark's flat
/// ground). Resolved for `primary` only (open questions, C10): a track color's is not drawn yet.
pub(crate) fn selected_wash(look: &Look, affiliation: Option<Affiliation>) -> Option<Rgba> {
    match affiliation {
        None => look.paint("detection-overlay.base.selected.mark", "ground"),
        // C10: track-<affiliation> at 15 percent over terminal is not resolved yet.
        Some(_) => None,
    }
}
