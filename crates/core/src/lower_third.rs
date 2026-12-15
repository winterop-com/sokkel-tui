//! LowerThird, from sokkel-design `parts/lower-third` (preview), and the tones and sizes the titles
//! over a picture share.
//!
//! A title over a picture, as a documentary names who or what is on screen: a card at the
//! picture's lower start corner, a bar in the tone's mark down its start edge, a kicker in capitals
//! in the tone's ink and a large headline under it. In cells (proposal c111):
//! - The card stands on `lower-third.<tone>.rest.container`'s flat ground (the web's `terminal/80`
//!   over the picture, flattened as every paint is), its headline in `lower-third.base.rest.headline`
//!   at the label role (600 is bold in a cell), balanced over as many rows as it needs, its kicker a
//!   row at the eyebrow role in capitals in the tone's ink.
//! - The bar is a column of glyphs.json's half block (`bar-levels`' fourth, `▌`; `#` in ASCII) in
//!   the tone's mark: 4 px is half a column, and a glyph keeps it without color.
//! - Its lengths are the player's: px in columns (`cells.rules`) over a video drawn in cells, or the
//!   canvas's share on a slide, where the canvas is 1024 px wide whatever the stage's columns
//!   ([`crate::slide::Canvas`]). The player's width picks the padding, the inset and the widest the
//!   card may be (three quarters of the player from `lg`) as the web's container queries do; the
//!   type scale's steps are one size in a cell, so `sm`, `md` and `lg` differ only in padding.
//! - It keeps above what the player holds at its foot ([`LowerThird::held`]: a deck's progress
//!   line and two caption rows while captions are on), the web's `--video-bottom-held`.
//! - Hidden, nothing is drawn; its slide in and fade are motion a cell grid does not draw.
//!
//! It takes no keys. The span (`from`, `to`) is read off the position the app gives
//! ([`LowerThird::position`]), since a terminal has no player for it to read.

use crate::cells;
use crate::look::Look;
use crate::slide::{self, Canvas, SlideContent, SlideStep, paint};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The accent a title over a picture is drawn in: the theme's own on the terminal ground, or plain,
/// worrying or bad news (lower-third's, chapter-badge's and kicker's `tone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayTone {
    #[default]
    Primary,
    Neutral,
    Warning,
    Critical,
}

impl OverlayTone {
    /// The tones in order.
    pub const ALL: [OverlayTone; 4] = [
        OverlayTone::Primary,
        OverlayTone::Neutral,
        OverlayTone::Warning,
        OverlayTone::Critical,
    ];

    /// The tone's name in a paint's key.
    pub fn key(self) -> &'static str {
        match self {
            OverlayTone::Primary => "primary",
            OverlayTone::Neutral => "neutral",
            OverlayTone::Warning => "warning",
            OverlayTone::Critical => "critical",
        }
    }
}

/// How large a title over a picture is drawn (`size`), `md` its ordinary one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlaySize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// Whether `seconds` falls in the span from `from` up to, not into, `to`; either end left out runs
/// on.
pub fn in_span(seconds: f64, from: Option<f64>, to: Option<f64>) -> bool {
    seconds >= from.unwrap_or(0.0) && to.is_none_or(|t| seconds < t)
}

/// The container widths the web's container queries step at, in px (Tailwind's `@lg`, `@3xl` and `@4xl`).
pub(crate) mod room {
    pub const LG: f64 = 512.0;
    pub const XL3: f64 = 768.0;
    pub const XL4: f64 = 896.0;
}

/// The room an overlay is laid out in: a player drawn in cells, or a slide's canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Room {
    Cells(Rect),
    Canvas(Canvas),
}

impl Room {
    pub(crate) fn of(area: Rect, canvas: bool) -> Room {
        if canvas {
            Room::Canvas(Canvas::new(area))
        } else {
            Room::Cells(area)
        }
    }

    /// The player's width in px, which the container queries read.
    pub(crate) fn px(&self) -> f64 {
        match self {
            Room::Cells(a) => a.width as f64 * cells::PX_PER_COL,
            Room::Canvas(_) => slide::CANVAS.0,
        }
    }

    pub(crate) fn across(&self, px: f64) -> u16 {
        match self {
            Room::Cells(_) => cells::cols(px),
            Room::Canvas(c) => c.across(px),
        }
    }

    pub(crate) fn down(&self, px: f64) -> u16 {
        match self {
            Room::Cells(_) => u16::from(px >= 12.0),
            Room::Canvas(c) => c.down(px),
        }
    }

    /// The inset from the picture's edges: 8 px, 12 from `lg`, 24 from `4xl`.
    pub(crate) fn inset(&self) -> f64 {
        let w = self.px();
        if w >= room::XL4 {
            24.0
        } else if w >= room::LG {
            12.0
        } else {
            8.0
        }
    }
}

/// A title over a picture. Build it each frame and draw it over the picture's cells.
#[derive(Debug, Clone)]
pub struct LowerThird {
    look: Look,
    headline: String,
    kicker: Option<String>,
    tone: OverlayTone,
    size: OverlaySize,
    open: Option<bool>,
    from: Option<f64>,
    to: Option<f64>,
    position: Option<f64>,
    held: u16,
    canvas: bool,
}

impl LowerThird {
    /// The large line (`headline`): who or what is on screen. Drawn in `look` in the dark scheme,
    /// as everything over a picture is.
    pub fn new(look: &Look, headline: impl Into<String>) -> LowerThird {
        LowerThird {
            look: slide::stage_look(look),
            headline: headline.into(),
            kicker: None,
            tone: OverlayTone::Primary,
            size: OverlaySize::Md,
            open: None,
            from: None,
            to: None,
            position: None,
            held: 0,
            canvas: false,
        }
    }

    /// The small line over the headline, drawn in capitals.
    pub fn kicker(mut self, words: impl Into<String>) -> Self {
        self.kicker = Some(words.into());
        self
    }

    pub fn tone(mut self, tone: OverlayTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn size(mut self, size: OverlaySize) -> Self {
        self.size = size;
        self
    }

    /// Whether it shows, held by the app (`open`).
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Where it shows from and hides again, in seconds of the picture (`from`, `to`).
    pub fn span(mut self, from: Option<f64>, to: Option<f64>) -> Self {
        self.from = from;
        self.to = to;
        self
    }

    /// The playhead the span is read off, from the app's player or clock.
    pub fn position(mut self, seconds: f64) -> Self {
        self.position = Some(seconds);
        self
    }

    /// The rows the player holds at its foot, which the card keeps above.
    pub fn held(mut self, rows: u16) -> Self {
        self.held = rows;
        self
    }

    /// Laid out on a slide's canvas: its lengths shares of the 1024 px canvas.
    pub fn on_canvas(mut self, on: bool) -> Self {
        self.canvas = on;
        self
    }

    /// Whether it shows: as the app holds it, else while the position is in the span, else always.
    /// A span with no position to read hides it.
    pub fn shown(&self) -> bool {
        match (self.open, self.from.is_some() || self.to.is_some()) {
            (Some(open), _) => open,
            (None, true) => self.position.is_some_and(|p| in_span(p, self.from, self.to)),
            (None, false) => true,
        }
    }

    /// `onOpenChange`: true as the position enters the span and false as it leaves it, against
    /// what was last told (`told`, kept by the app), when the app does not hold `open`.
    pub fn open_change(&self, told: &mut bool) -> Option<bool> {
        let shown = self.shown();
        if shown == *told {
            return None;
        }
        *told = shown;
        self.open.is_none().then_some(shown)
    }

    /// The padding across and down, in px, by size and the player's width.
    fn pad(&self, room: &Room) -> (f64, f64) {
        let w = room.px();
        match self.size {
            OverlaySize::Sm if w >= room::XL3 => (12.0, 8.0),
            OverlaySize::Sm if w >= room::LG => (10.0, 6.0),
            OverlaySize::Sm => (8.0, 4.0),
            OverlaySize::Md if w >= room::XL4 => (20.0, 12.0),
            OverlaySize::Md if w >= room::LG => (16.0, 8.0),
            OverlaySize::Md => (10.0, 4.0),
            OverlaySize::Lg if w >= room::XL4 => (24.0, 16.0),
            OverlaySize::Lg if w >= room::LG => (20.0, 12.0),
            OverlaySize::Lg => (12.0, 6.0),
        }
    }

    /// Where the card stands over a picture at `area`, and its headline's rows; `None` hidden or
    /// with no room.
    pub fn card(&self, area: Rect) -> Option<Rect> {
        self.layout(area).map(|(r, _)| r)
    }

    fn layout(&self, area: Rect) -> Option<(Rect, Vec<String>)> {
        if !self.shown() || area.width < 4 || area.height < 2 {
            return None;
        }
        let room = Room::of(area, self.canvas);
        let inset = room.inset();
        let (inset_x, inset_y) = (room.across(inset), room.down(inset));
        let (pad_x, pad_y) = self.pad(&room);
        let (pad_x, pad_y) = (room.across(pad_x), room.down(pad_y));
        // The widest it may be: three quarters of the player from lg, else the player less its insets.
        let most = if room.px() >= room::LG {
            (area.width as f64 * 0.75).floor() as u16
        } else {
            area.width.saturating_sub(2 * inset_x)
        };
        let inner = most.saturating_sub(1 + 2 * pad_x).max(1);
        let lines = slide::balanced(&self.headline, inner);
        let kicker = self.kicker.as_ref().map(|k| text::width(&k.to_uppercase()) as u16);
        let words = lines
            .iter()
            .map(|l| text::width(l) as u16)
            .chain(kicker)
            .max()
            .unwrap_or(0)
            .min(inner);
        let w = (1 + 2 * pad_x + words).min(area.width.saturating_sub(inset_x));
        let rows = lines.len() as u16 + u16::from(self.kicker.is_some()) + 2 * pad_y;
        let bottom = area.bottom().saturating_sub(self.held + inset_y);
        let h = rows.min(bottom.saturating_sub(area.y));
        if h == 0 {
            return None;
        }
        Some((Rect::new(area.x + inset_x, bottom - h, w, h), lines))
    }
}

impl Widget for &LowerThird {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        let Some((card, lines)) = self.layout(area) else {
            return;
        };
        let look = &self.look;
        let tone = format!("lower-third.{}.rest.container", self.tone.key());
        let ground = Style::new().bg(paint(look, &tone, "ground"));
        for y in card.top()..card.bottom() {
            for x in card.left()..card.right() {
                if let Some(c) = buf.cell_mut((x, y)) {
                    c.reset();
                }
                if let Some(c) = buf.cell_mut((x, y)) {
                    c.set_symbol(" ").set_style(ground);
                }
            }
        }
        // The bar down its start edge, its full height.
        let bar = look.glyphs().bar_levels[3];
        let mark = paint(look, &tone, "mark");
        for y in card.top()..card.bottom() {
            if let Some(c) = buf.cell_mut((card.x, y)) {
                c.set_symbol(bar).set_fg(mark);
            }
        }
        let room = Room::of(area, self.canvas);
        let (pad_x, pad_y) = self.pad(&room);
        let (pad_x, pad_y) = (room.across(pad_x), room.down(pad_y));
        let inner = Rect::new(
            card.x + 1 + pad_x,
            card.y + pad_y,
            card.width.saturating_sub(1 + 2 * pad_x),
            card.height.saturating_sub(2 * pad_y),
        );
        let mut y = inner.y;
        if let Some(k) = &self.kicker {
            let style = TextRole::Eyebrow.style(look).fg(paint(look, &tone, "ink"));
            let words = text::truncate(&k.to_uppercase(), inner.width as usize, look.glyphs().ellipsis);
            buf.set_stringn(inner.x, y, words, inner.width as usize, style);
            y += 1;
        }
        let style = TextRole::Label
            .style(look)
            .fg(paint(look, "lower-third.base.rest.headline", "ink"));
        slide::put_lines(buf, inner, y, &lines, style, slide::Align::Start, inner.bottom());
    }
}

impl Widget for LowerThird {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

/// Drawn over a deck's slides (a slide's or the deck's `overlay`): laid out on the stage's canvas,
/// kept above the rows the deck holds at its foot.
impl SlideContent for LowerThird {
    fn draw(&self, area: Rect, buf: &mut Buffer, step: SlideStep) {
        let mut on = self.clone();
        on.canvas = true;
        on.held = on.held.max(step.held);
        (&on).render(area, buf);
    }
}
