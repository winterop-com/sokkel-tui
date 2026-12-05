//! DetectionOverlay, from sokkel-design `parts/detection-overlay`.
//!
//! What a finder sees in a video, drawn over the picture: each detection's box at the moment shown,
//! with a tag saying what it is and how sure the finder was, in its affiliation's track color.
//!
//! In cells, as the spec's `cells` note says (proposal c10, decided):
//! - The picture is the app's (principle 21): the overlay draws over the picture's cells and keeps
//!   their grounds. Without a picture ([`DetectionOverlay::picture`] off) the area is `terminal`'s
//!   ground, laid by the overlay.
//! - A mark's box is in shares of the picture's cells, snapped outward to whole cells; a box
//!   narrower than 2 columns or shorter than 2 rows is drawn as the marker. `box` is the rounded
//!   box glyphs' outline (`radius-mini`) in the detection's color; `brackets` only the four corner
//!   glyphs and one cell of each arm; `marker` `status-dot` at the box's center.
//! - The tag is one row above the box (inside its top row when the box touches the picture's top;
//!   under the dot for a marker): `status-dot` in its color, its label, its id with `ids`, and its
//!   confidence, a column apart, in `terminal-foreground` on the tag's flat ground, padded a column,
//!   cut with an ellipsis where the room ends. Tags that would overlap keep the one drawn last: the
//!   selected, then the later in `detections`.
//! - The trail is left out: a 2 px line through centers has no cell form (the note allows it).
//! - Selected: its outline in `box.heavy`, its inner cells on the selected mark's flat ground where
//!   no picture is drawn; the rest step back to the mark's `faded.steppedBack` form. In cells a
//!   track color's stepped-back form and selected wash are `primary`'s, as the owner decided (open
//!   questions, C10): a mark of any affiliation steps back to `primary`'s form and a selected one is
//!   washed in `primary`'s; its outline and a mark at rest keep its track color.
//! - Keyboard focus on a mark is its tag in reverse video. The status line says its name.

use crate::detections::{self, Detection, GAP, HOLD, Share};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// The overlay's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionOverlayWords {
    pub detections: String,
    pub detection: String,
}

impl Default for DetectionOverlayWords {
    fn default() -> DetectionOverlayWords {
        DetectionOverlayWords {
            detections: "Detections".into(),
            detection: "Detection".into(),
        }
    }
}

impl DetectionOverlayWords {
    /// A word by its message id (`detectionOverlay.detections`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "detectionOverlay.detections" => &self.detections,
            "detectionOverlay.detection" => &self.detection,
            _ => return None,
        })
    }
}

/// How a mark is drawn (`look`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarkLook {
    /// The whole outline.
    #[default]
    Box,
    /// Only its corners, which hide less of what is inside.
    Brackets,
    /// A dot at its center, for a crowd.
    Marker,
}

/// The focused mark and where the last frame drew the marks.
#[derive(Debug, Clone, Default)]
pub struct OverlayState {
    /// The focused mark, by its place among the detections shown.
    pub focus: Option<usize>,
    marks: Vec<(Rect, usize)>,
}

impl OverlayState {
    pub fn focused(mut self, focus: usize) -> Self {
        self.focus = Some(focus);
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayEvent {
    Ignored,
    Moved,
    /// Select this detection, or let the selected one go (`onSelect` with nothing).
    Select(Option<String>),
}

/// The detections over a picture. Build it each frame and draw it over the picture's cells.
#[derive(Debug, Clone)]
pub struct DetectionOverlay<'a> {
    look: &'a Look,
    detections: &'a [Detection],
    time: f64,
    offset: f64,
    hold: f64,
    gap: f64,
    mark: MarkLook,
    ids: bool,
    selected: Option<String>,
    selects: bool,
    picture: bool,
    view: Share,
    format: Option<fn(f64) -> String>,
    words: DetectionOverlayWords,
}

/// A mark as drawn: the detection, its cells, its confidence.
struct Shown {
    k: usize,
    cells: Rect,
    marker: bool,
    confidence: Option<f64>,
}

impl<'a> DetectionOverlay<'a> {
    /// The detections at `time`, in seconds of the video.
    pub fn new(look: &'a Look, detections: &'a [Detection], time: f64) -> DetectionOverlay<'a> {
        DetectionOverlay {
            look,
            detections,
            time,
            offset: 0.0,
            hold: HOLD,
            gap: GAP,
            mark: MarkLook::Box,
            ids: false,
            selected: None,
            selects: false,
            picture: true,
            view: Share::WHOLE,
            format: None,
            words: DetectionOverlayWords::default(),
        }
    }

    /// Seconds added to the time before the samples are read.
    pub fn offset(mut self, offset: f64) -> Self {
        self.offset = offset;
        self
    }

    pub fn hold(mut self, hold: f64) -> Self {
        self.hold = hold;
        self
    }

    pub fn gap(mut self, gap: f64) -> Self {
        self.gap = gap;
        self
    }

    pub fn mark_look(mut self, mark: MarkLook) -> Self {
        self.mark = mark;
        self
    }

    /// Each tag also says the detection's id after its label.
    pub fn ids(mut self, ids: bool) -> Self {
        self.ids = ids;
        self
    }

    /// The detection drawn as selected; the rest step back.
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Each mark is a button (`onSelect`).
    pub fn selects(mut self, on: bool) -> Self {
        self.selects = on;
        self
    }

    /// Whether the app draws a picture under the overlay (on by default). Off, the area is
    /// `terminal`'s ground, and a selected box takes its wash.
    pub fn picture(mut self, on: bool) -> Self {
        self.picture = on;
        self
    }

    /// The part of the picture its cells show (a followed view): the marks scaled to it.
    pub fn view(mut self, view: Share) -> Self {
        self.view = view;
        self
    }

    /// Writes a confidence; a whole percent by default.
    pub fn format(mut self, format: fn(f64) -> String) -> Self {
        self.format = Some(format);
        self
    }

    pub fn words(mut self, words: DetectionOverlayWords) -> Self {
        self.words = words;
        self
    }

    /// The detections shown at the moment, by index, the selected last.
    fn order(&self) -> Vec<usize> {
        let t = self.time + self.offset;
        let mut out: Vec<usize> = (0..self.detections.len())
            .filter(|&k| self.detections[k].at(t, self.hold, self.gap).is_some())
            .collect();
        if let Some(sel) = &self.selected
            && let Some(p) = out.iter().position(|&k| &self.detections[k].id == sel)
        {
            let k = out.remove(p);
            out.push(k);
        }
        out
    }

    /// The tag's words: its label (or id), its id with `ids`, and its confidence.
    fn tag_words(&self, d: &Detection, confidence: Option<f64>) -> String {
        let mut parts: Vec<String> = Vec::new();
        match &d.label {
            Some(l) => {
                parts.push(l.clone());
                if self.ids {
                    parts.push(d.id.clone());
                }
            }
            None => parts.push(d.id.clone()),
        }
        if let Some(c) = confidence {
            parts.push(self.format.map_or_else(|| detections::percent(c), |f| f(c)));
        }
        parts.join(" ")
    }

    /// What the status line says while a mark has focus: its name, or `Detection` without one.
    pub fn tip(&self, state: &OverlayState) -> Option<String> {
        let k = *self.order().get(state.focus?)?;
        let d = &self.detections[k];
        Some(if d.label.is_some() {
            d.name()
        } else {
            format!("{} {}", self.words.detection, d.id)
        })
    }

    fn toggle(&self, k: usize) -> OverlayEvent {
        let id = &self.detections[k].id;
        if self.selected.as_ref() == Some(id) {
            OverlayEvent::Select(None)
        } else {
            OverlayEvent::Select(Some(id.clone()))
        }
    }

    /// A key. Tab and Shift+Tab move along the marks when they are buttons (past them it is the
    /// app's); Enter selects the focused mark, or lets it go when it is the selected one.
    pub fn handle(&self, state: &mut OverlayState, key: KeyPress) -> OverlayEvent {
        if !self.selects || key.ctrl || key.alt {
            return OverlayEvent::Ignored;
        }
        let order = self.order();
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let next = match (state.focus, key.is(Key::Tab)) {
                (None, true) => Some(0),
                (None, false) => order.len().checked_sub(1),
                (Some(k), true) => k.checked_add(1),
                (Some(k), false) => k.checked_sub(1),
            };
            return match next.filter(|n| *n < order.len()) {
                Some(n) => {
                    state.focus = Some(n);
                    OverlayEvent::Moved
                }
                None => {
                    state.focus = None;
                    OverlayEvent::Ignored
                }
            };
        }
        match state.focus.and_then(|f| order.get(f)) {
            Some(&k) if key.is(Key::Enter) => self.toggle(k),
            _ => OverlayEvent::Ignored,
        }
    }

    /// A press on a mark selects it, or lets the selected one go.
    pub fn pointer(&self, state: &mut OverlayState, p: Pointer) -> OverlayEvent {
        if !self.selects || p.kind != PointerKind::Press {
            return OverlayEvent::Ignored;
        }
        // The last drawn is on top.
        match state.marks.iter().rev().find(|(r, _)| r.contains(p.at)) {
            Some(&(_, k)) => self.toggle(k),
            None => OverlayEvent::Ignored,
        }
    }

    /// The cells of each mark shown at the moment in a picture drawn at `area`, by detection id.
    pub fn mark_cells(&self, area: Rect) -> Vec<(String, Rect)> {
        self.shown(area)
            .into_iter()
            .map(|s| (self.detections[s.k].id.clone(), s.cells))
            .collect()
    }

    fn shown(&self, area: Rect) -> Vec<Shown> {
        let t = self.time + self.offset;
        self.order()
            .into_iter()
            .filter_map(|k| {
                let s = self.detections[k].at(t, self.hold, self.gap)?;
                let b = s.bbox.within(self.view);
                if b.x >= 1.0 || b.y >= 1.0 || b.x + b.w <= 0.0 || b.y + b.h <= 0.0 {
                    return None;
                }
                let cells = b.cells(area);
                // Narrower than 2 columns or shorter than 2 rows before it is snapped: a marker.
                let (cols, rows) = (b.w * area.width as f64, b.h * area.height as f64);
                let marker = self.mark == MarkLook::Marker || cols < 2.0 || rows < 2.0;
                Some(Shown {
                    k,
                    cells,
                    marker,
                    confidence: s.confidence,
                })
            })
            .collect()
    }
}

impl StatefulWidget for &DetectionOverlay<'_> {
    type State = OverlayState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut OverlayState) {
        let area = area.intersection(buf.area);
        state.marks.clear();
        if area.width < 2 || area.height < 2 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        if !self.picture {
            buf.set_style(area, Style::new().bg(look.token("terminal")));
            for y in area.top()..area.bottom() {
                for x in area.left()..area.right() {
                    buf[(x, y)].set_symbol(" ");
                }
            }
        }
        let shown = self.shown(area);
        let any_selected = self
            .selected
            .as_ref()
            .is_some_and(|s| shown.iter().any(|m| &self.detections[m.k].id == s));
        let tag_ground = look
            .paint("detection-overlay.base.rest.tag", "ground")
            .unwrap_or_else(|| look.color("terminal"));
        let tag_ink = look
            .paint("detection-overlay.base.rest.tag", "ink")
            .unwrap_or_else(|| look.color("terminal-foreground"));
        let mut tags: Vec<(Rect, String, Rgba, usize, bool)> = Vec::new();
        for (n, m) in shown.iter().enumerate() {
            let d = &self.detections[m.k];
            let selected = self.selected.as_ref() == Some(&d.id);
            let color = if any_selected && !selected {
                detections::stepped_back(look)
            } else {
                detections::color(look, d.affiliation)
            };
            let fg = t(color);
            let r = m.cells;
            if m.marker {
                let cx = r.x + r.width / 2;
                let cy = r.y + r.height / 2;
                buf[(cx, cy)].set_symbol(g.status_dot).set_fg(fg);
                state.marks.push((Rect::new(cx, cy, 1, 1), m.k));
            } else {
                let b = if selected {
                    &g.box_heavy
                } else {
                    look.box_glyphs("radius-mini")
                };
                if selected
                    && !self.picture
                    && let Some(wash) = detections::selected_wash(look)
                {
                    let inner = Rect::new(r.x + 1, r.y + 1, r.width - 2, r.height - 2);
                    buf.set_style(inner, Style::new().bg(t(wash)));
                }
                let (x0, y0, x1, y1) = (r.x, r.y, r.right() - 1, r.bottom() - 1);
                let mut put = |x: u16, y: u16, s: &str| {
                    buf[(x, y)].set_symbol(s).set_fg(fg);
                };
                put(x0, y0, b.top_start);
                put(x1, y0, b.top_end);
                put(x0, y1, b.bottom_start);
                put(x1, y1, b.bottom_end);
                if self.mark == MarkLook::Brackets {
                    for (x, y) in [(x0 + 1, y0), (x0 + 1, y1)] {
                        if x < x1 {
                            put(x, y, b.across);
                        }
                    }
                    for (x, y) in [(x1 - 1, y0), (x1 - 1, y1)] {
                        if x > x0 {
                            put(x, y, b.across);
                        }
                    }
                    for (x, y) in [(x0, y0 + 1), (x1, y0 + 1)] {
                        if y < y1 {
                            put(x, y, b.down);
                        }
                    }
                    for (x, y) in [(x0, y1 - 1), (x1, y1 - 1)] {
                        if y > y0 {
                            put(x, y, b.down);
                        }
                    }
                } else {
                    for x in x0 + 1..x1 {
                        put(x, y0, b.across);
                        put(x, y1, b.across);
                    }
                    for y in y0 + 1..y1 {
                        put(x0, y, b.down);
                        put(x1, y, b.down);
                    }
                }
                state.marks.push((r, m.k));
            }
            // The tag: above the box, inside its top row at the picture's top, under a marker.
            let words = self.tag_words(d, m.confidence);
            let want = text::width(&words) as u16 + 4;
            let (tx, ty) = if m.marker {
                let cx = r.x + r.width / 2;
                let cy = r.y + r.height / 2;
                let x = cx.saturating_sub(want / 2).max(area.x);
                (
                    x,
                    if cy + 1 < area.bottom() {
                        cy + 1
                    } else {
                        cy.saturating_sub(1)
                    },
                )
            } else if r.y > area.y {
                (r.x, r.y - 1)
            } else {
                (r.x + 1, r.y)
            };
            let room = area.right().saturating_sub(tx);
            if room < 4 {
                continue;
            }
            let w = want.min(room);
            let focused = state.focus == Some(n);
            tags.push((Rect::new(tx, ty, w, 1), words, color, n, focused));
        }
        // Tags that would overlap keep the one drawn last.
        let mut kept: Vec<usize> = Vec::new();
        for i in (0..tags.len()).rev() {
            if kept.iter().all(|&j| !tags[j].0.intersects(tags[i].0)) {
                kept.push(i);
            }
        }
        kept.reverse();
        let st = TextRole::Help.style(look).bg(t(tag_ground)).fg(t(tag_ink));
        for i in kept {
            let (r, words, color, _, focused) = &tags[i];
            buf.set_style(*r, st);
            for x in r.x..r.right() {
                buf[(x, r.y)].set_symbol(" ");
            }
            buf[(r.x + 1, r.y)].set_symbol(g.status_dot).set_fg(t(*color));
            let room = r.width.saturating_sub(4) as usize;
            let words = text::truncate(words, room, g.ellipsis);
            buf.set_stringn(r.x + 3, r.y, words, room, st);
            if *focused {
                for x in r.x..r.right() {
                    buf[(x, r.y)].modifier.insert(Modifier::REVERSED);
                }
            }
        }
    }
}
