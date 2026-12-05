//! DetectionGallery, from sokkel-design `parts/detection-gallery`.
//!
//! Each time something was seen, as a tile: a square crop of its frame around what was found, how
//! sure the finder was, and what it is, where and when; a press takes the player there.
//!
//! In cells, as the spec's `cells` note says (proposal c10, decided):
//! - As many tiles across as fit at `min` (xs, sm and md read as 16, 24 and 32 columns), a column
//!   apart; nothing changes with density, and the 6 px between a tile's rows is no blank row.
//! - A tile is a column: the crop, square by the cell's shape (`w` columns wide, `round(w / 2)`
//!   rows), then the name row, then the place row.
//! - The crop and its preview are the app's (principle 21): the gallery hands back the crop's cells
//!   and the square of the frame around the box, 1.4 times its larger side, in the frame's shares
//!   ([`DetectionGallery::pictures`]). With no picture the crop is `terminal`'s ground. Alert: its
//!   top and bottom rows in `critical` box rules, the picture between them.
//! - The confidence on the crop's top row, a column in from its end, on its flat ground over
//!   `terminal`, padded a column, in `terminal-foreground`.
//! - The name row: `status-dot` in its track color (`primary` without one), then the label (or the
//!   id) at the badge role, cut with an ellipsis. The place row: the place and the time apart by
//!   `middle-dot`, in `muted-foreground`, cut.
//! - Selected: the tile's rows under the crop on its selected flat ground, the name row's first
//!   column `focus-mark` in `primary` (that column is kept blank otherwise, so the rows line up).
//! - Keyboard focus is sokkel-tui's reading (the note names no form): `focus-ring-start` and
//!   `focus-ring-end` in the focus ring's color beside the name and place rows where the gap has
//!   room, the name in reverse video without color. The status line says its words (`Go to
//!   person at 14:02:04`).
//! - Hover, when the gallery picks: the pointer over a tile lays its hover paint's flat ground
//!   (`base.hover.tile`, `hover` over the page the tile stands on) under the rows beneath the crop,
//!   where selected lays its own; selected keeps its ground under the pointer. The crop and its
//!   playing preview are the app's, so the wash does not lie over them. In sixteen colors the
//!   wash differs from the tile's rest (no ground of its own) in a state a reader acts in, so it is
//!   reverse video (`colorDepth.ansi16`, `faintWash` and `reverse`, T1).

use crate::cells::picture_rows;
use crate::detections::{self, Picture, Share, crop_around};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::map::Affiliation;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// The gallery's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionGalleryWords {
    /// `{name}` and `{when}` written in.
    pub open: String,
}

impl Default for DetectionGalleryWords {
    fn default() -> DetectionGalleryWords {
        DetectionGalleryWords {
            open: "Go to {name} at {when}".into(),
        }
    }
}

impl DetectionGalleryWords {
    /// A word by its message id (`detectionGallery.open`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "detectionGallery.open" => &self.open,
            _ => return None,
        })
    }
}

/// One time something was seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Sighting {
    pub id: String,
    pub label: Option<String>,
    pub affiliation: Option<Affiliation>,
    /// Where it was seen.
    pub place: String,
    /// When, as the app writes it.
    pub when: String,
    /// The box in the frame's shares; without one the crop is the whole frame.
    pub bbox: Option<Share>,
    /// The frame's width for each unit of its height (16:9 by default).
    pub aspect: f64,
    pub confidence: Option<f64>,
    pub alert: bool,
    /// The app draws the crop.
    pub picture: bool,
}

impl Sighting {
    pub fn new(id: impl Into<String>, place: impl Into<String>, when: impl Into<String>) -> Sighting {
        Sighting {
            id: id.into(),
            label: None,
            affiliation: None,
            place: place.into(),
            when: when.into(),
            bbox: None,
            aspect: 16.0 / 9.0,
            confidence: None,
            alert: false,
            picture: true,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn affiliation(mut self, a: Affiliation) -> Self {
        self.affiliation = Some(a);
        self
    }

    pub fn bbox(mut self, bbox: Share) -> Self {
        self.bbox = Some(bbox);
        self
    }

    pub fn aspect(mut self, aspect: f64) -> Self {
        self.aspect = aspect;
        self
    }

    pub fn confidence(mut self, c: f64) -> Self {
        self.confidence = Some(c);
        self
    }

    pub fn alert(mut self, alert: bool) -> Self {
        self.alert = alert;
        self
    }

    pub fn picture(mut self, on: bool) -> Self {
        self.picture = on;
        self
    }

    /// What it is: its label, or its id.
    pub fn name(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.id)
    }

    /// The part of its frame the crop shows.
    pub fn crop(&self) -> Share {
        self.bbox.map_or(Share::WHOLE, |b| crop_around(b, self.aspect, 1.4))
    }
}

/// The narrowest a tile gets (`min`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GalleryMin {
    #[default]
    Xs,
    Sm,
    Md,
}

impl GalleryMin {
    /// In columns: 7.5, 10 and 14 rem read as 16, 24 and 32.
    pub fn cols(self) -> u16 {
        match self {
            GalleryMin::Xs => 16,
            GalleryMin::Sm => 24,
            GalleryMin::Md => 32,
        }
    }
}

/// The focused tile and where the last frame drew the tiles.
#[derive(Debug, Clone, Default)]
pub struct GalleryState {
    /// The tile with keyboard focus, by its place in `sightings`.
    pub focus: Option<usize>,
    /// The tile under the pointer, by its place in `sightings`.
    pub hovered: Option<usize>,
    tiles: Vec<Rect>,
}

impl GalleryState {
    pub fn focused(mut self, focus: usize) -> Self {
        self.focus = Some(focus);
        self
    }

    /// The pointer over this tile, by its place in `sightings`.
    pub fn hovered(mut self, k: usize) -> Self {
        self.hovered = Some(k);
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GalleryEvent {
    Ignored,
    Moved,
    /// Pick this sighting, by id (`onSelect`).
    Select(String),
}

/// Each time something was seen, as a tile. Build it each frame and draw it with its state.
#[derive(Debug, Clone)]
pub struct DetectionGallery<'a> {
    look: &'a Look,
    sightings: &'a [Sighting],
    selected: Option<String>,
    selects: bool,
    min: GalleryMin,
    format: Option<fn(f64) -> String>,
    words: DetectionGalleryWords,
}

impl<'a> DetectionGallery<'a> {
    pub fn new(look: &'a Look, sightings: &'a [Sighting]) -> DetectionGallery<'a> {
        DetectionGallery {
            look,
            sightings,
            selected: None,
            selects: false,
            min: GalleryMin::Xs,
            format: None,
            words: DetectionGalleryWords::default(),
        }
    }

    /// The sighting drawn as chosen, by id.
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Each tile is a button that picks its sighting (`onSelect`).
    pub fn selects(mut self, on: bool) -> Self {
        self.selects = on;
        self
    }

    pub fn min(mut self, min: GalleryMin) -> Self {
        self.min = min;
        self
    }

    /// Writes a confidence; a whole percent by default.
    pub fn format(mut self, format: fn(f64) -> String) -> Self {
        self.format = Some(format);
        self
    }

    pub fn words(mut self, words: DetectionGalleryWords) -> Self {
        self.words = words;
        self
    }

    /// The columns across at `width`.
    pub fn columns(&self, width: u16) -> u16 {
        ((width + 1) / (self.min.cols() + 1)).max(1)
    }

    /// Each tile's cells at `area`, in the sightings' order.
    pub fn layout(&self, area: Rect) -> Vec<Rect> {
        let cols = self.columns(area.width);
        let tw = (area.width + 1) / cols - 1;
        let th = picture_rows(tw, 1.0, 1.0) + 2;
        (0..self.sightings.len())
            .map(|k| {
                let (r, c) = (k as u16 / cols, k as u16 % cols);
                Rect::new(area.x + c * (tw + 1), area.y + r * th, tw, th)
            })
            .collect()
    }

    /// Its rows at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        self.layout(Rect::new(0, 0, width, 0)).last().map_or(0, |r| r.bottom())
    }

    fn crop_cells(&self, k: usize, tile: Rect) -> Rect {
        let rows = tile.height.saturating_sub(2);
        let r = Rect::new(tile.x, tile.y, tile.width, rows);
        if self.sightings[k].alert && rows > 2 {
            Rect::new(r.x, r.y + 1, r.width, r.height - 2)
        } else {
            r
        }
    }

    /// The crops the app draws, by sighting id: the crop's cells (between its alert rules) and the
    /// square of the frame it shows. A sighting without a picture is left out.
    pub fn pictures(&self, area: Rect) -> Vec<(String, Picture)> {
        self.layout(area)
            .into_iter()
            .enumerate()
            .filter(|(k, _)| self.sightings[*k].picture)
            .map(|(k, tile)| {
                let s = &self.sightings[k];
                (
                    s.id.clone(),
                    Picture {
                        cells: self.crop_cells(k, tile),
                        view: s.crop(),
                    },
                )
            })
            .collect()
    }

    /// The words a tile's button says: `Go to person at 14:02:04`.
    pub fn open_words(&self, k: usize) -> String {
        let s = &self.sightings[k];
        self.words.open.replace("{name}", s.name()).replace("{when}", &s.when)
    }

    /// What the status line says while a tile has focus.
    pub fn tip(&self, state: &GalleryState) -> Option<String> {
        let k = state.focus.filter(|_| self.selects)?;
        (k < self.sightings.len()).then(|| self.open_words(k))
    }

    /// Tab and Shift+Tab move along the tiles (past them it is the app's); Enter picks the
    /// focused tile's sighting.
    pub fn handle(&self, state: &mut GalleryState, key: KeyPress) -> GalleryEvent {
        if !self.selects || key.ctrl || key.alt {
            return GalleryEvent::Ignored;
        }
        let n = self.sightings.len();
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let next = match (state.focus, key.is(Key::Tab)) {
                (None, true) => Some(0),
                (None, false) => n.checked_sub(1),
                (Some(k), true) => k.checked_add(1),
                (Some(k), false) => k.checked_sub(1),
            };
            return match next.filter(|k| *k < n) {
                Some(k) => {
                    state.focus = Some(k);
                    GalleryEvent::Moved
                }
                None => {
                    state.focus = None;
                    GalleryEvent::Ignored
                }
            };
        }
        match state.focus {
            Some(k) if key.is(Key::Enter) && k < n => GalleryEvent::Select(self.sightings[k].id.clone()),
            _ => GalleryEvent::Ignored,
        }
    }

    /// A press on a tile picks its sighting; the pointer over a tile hovers it (`Moved` when that
    /// changes).
    pub fn pointer(&self, state: &mut GalleryState, p: Pointer) -> GalleryEvent {
        if !self.selects {
            return GalleryEvent::Ignored;
        }
        let hit = state.tiles.iter().position(|r| r.contains(p.at));
        match p.kind {
            PointerKind::Move => {
                let was = std::mem::replace(&mut state.hovered, hit);
                if was == hit {
                    GalleryEvent::Ignored
                } else {
                    GalleryEvent::Moved
                }
            }
            PointerKind::Press => match hit {
                Some(k) => {
                    state.focus = Some(k);
                    GalleryEvent::Select(self.sightings[k].id.clone())
                }
                None => GalleryEvent::Ignored,
            },
            _ => GalleryEvent::Ignored,
        }
    }

    fn draw_tile(&self, k: usize, tile: Rect, buf: &mut Buffer, state: &GalleryState) {
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let s = &self.sightings[k];
        let crop_rows = tile.height.saturating_sub(2);
        let crop = Rect::new(tile.x, tile.y, tile.width, crop_rows);
        let crop_ground = look
            .paint("detection-gallery.base.rest.crop", "ground")
            .unwrap_or_else(|| look.color("terminal"));
        if !s.picture {
            buf.set_style(crop, Style::new().bg(t(crop_ground)));
            for y in crop.top()..crop.bottom() {
                for x in crop.left()..crop.right() {
                    buf[(x, y)].set_symbol(" ");
                }
            }
        }
        if s.alert && crop_rows > 2 {
            let ring = look
                .ring("detection-gallery.base.alert.crop", "ring")
                .unwrap_or_else(|| look.color("critical"));
            let b = look.box_glyphs("radius-control");
            for y in [crop.y, crop.bottom() - 1] {
                for x in crop.left()..crop.right() {
                    buf[(x, y)].set_symbol(b.across).set_fg(t(ring)).set_bg(t(crop_ground));
                }
            }
        }
        // The confidence, a column in from the crop's top end.
        if let Some(c) = s.confidence {
            let words = self.format.map_or_else(|| detections::percent(c), |f| f(c));
            let w = text::width(&words) as u16 + 2;
            if w + 2 <= crop.width && crop_rows > 0 {
                let x = crop.right() - 1 - w;
                let ground = look
                    .paint("detection-gallery.base.rest.confidence", "ground")
                    .unwrap_or_else(|| look.color("terminal"));
                let ink = look
                    .paint("detection-gallery.base.rest.confidence", "ink")
                    .unwrap_or_else(|| look.color("terminal-foreground"));
                let st = TextRole::Help.style(look).bg(t(ground)).fg(t(ink));
                buf.set_stringn(x, crop.y, format!(" {words} "), w as usize, st);
            }
        }
        // The rows under the crop, on the selected ground when chosen, else on the hover ground
        // under the pointer.
        let selected = self.selected.as_deref() == Some(s.id.as_str());
        let hovered = self.selects && state.hovered == Some(k);
        let rows = Rect::new(tile.x, crop.bottom(), tile.width, 2).intersection(buf.area);
        if selected {
            let ground = look
                .paint("detection-gallery.base.selected.tile", "ground")
                .unwrap_or_else(|| look.color("muted"));
            buf.set_style(rows, Style::new().bg(t(ground)));
        } else if hovered && let Some(ground) = look.paint("detection-gallery.base.hover.tile", "ground") {
            buf.set_style(rows, Style::new().bg(t(ground)));
        }
        let ny = crop.bottom();
        if ny >= buf.area.bottom() {
            return;
        }
        if selected {
            buf[(tile.x, ny)].set_symbol(g.focus_mark).set_fg(look.token("primary"));
        }
        buf[(tile.x + 1, ny)]
            .set_symbol(g.status_dot)
            .set_fg(t(detections::color(look, s.affiliation)));
        let room = tile.width.saturating_sub(3) as usize;
        let name = text::truncate(s.name(), room, g.ellipsis);
        let name_st = TextRole::Badge.style(look).fg(look.token("foreground"));
        buf.set_stringn(tile.x + 3, ny, name, room, name_st);
        let focused = self.selects && state.focus == Some(k);
        if focused && look.depth() == Depth::None {
            for x in tile.x + 3..(tile.x + 3 + room as u16).min(tile.right()) {
                buf[(x, ny)].modifier.insert(Modifier::REVERSED);
            }
        }
        let py = ny + 1;
        if py < buf.area.bottom() {
            let ink = look
                .paint("detection-gallery.base.rest.place", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            let words = format!("{} {} {}", s.place, g.separator, s.when);
            let room = tile.width.saturating_sub(1) as usize;
            let words = text::truncate(&words, room, g.ellipsis);
            buf.set_stringn(tile.x + 1, py, words, room, TextRole::Help.style(look).fg(t(ink)));
        }
        if focused && look.depth() != Depth::None {
            let ring = look
                .ring("detection-gallery.base.focus.tile", "ring")
                .unwrap_or_else(|| look.color("ring"));
            for y in [ny, py] {
                if y >= buf.area.bottom() {
                    continue;
                }
                if tile.x > buf.area.x {
                    buf[(tile.x - 1, y)].set_symbol(g.ring_start).set_fg(t(ring));
                }
                if tile.right() < buf.area.right() {
                    buf[(tile.right(), y)].set_symbol(g.ring_end).set_fg(t(ring));
                }
            }
        }
    }
}

impl StatefulWidget for &DetectionGallery<'_> {
    type State = GalleryState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut GalleryState) {
        let area = area.intersection(buf.area);
        state.tiles.clear();
        if area.width < 8 || area.height < 3 {
            return;
        }
        for (k, tile) in self.layout(area).into_iter().enumerate() {
            let tile = tile.intersection(area);
            if tile.height < 3 {
                state.tiles.push(Rect::default());
                continue;
            }
            self.draw_tile(k, tile, buf, state);
            state.tiles.push(tile);
        }
    }
}
