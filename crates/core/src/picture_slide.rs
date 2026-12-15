//! PictureSlide, from sokkel-design `parts/picture-slide` (preview).
//!
//! A picture filling the slide with a lower third on it, as a documentary names the place on
//! screen; in a deck slide of two steps the lower third comes in at the second. In cells (proposal
//! c111):
//! - A picture has no cell form (`cells.rules`): the app draws its own in the slide's cells
//!   ([`PictureSlide::drawn`], principle 21), covering the slide or fitted inside it as its `fit`
//!   says, and the slide draws over it. Where the app draws none, the slide reads the picture by
//!   its alt text in a frame: a box in `terminal-faint` round the slide's frame (its corners by
//!   `radius-surface`), the alt text in `terminal-muted` wrapped to three quarters of it and
//!   centered in it. With no alt text the frame stands empty.
//! - The lower third ([`crate::LowerThird`]) is drawn over it on the canvas, kept above the rows
//!   the deck holds at the stage's foot ([`crate::slide::SlideStep::held`]).

use crate::look::Look;
use crate::lower_third::{LowerThird, OverlaySize, OverlayTone};
use crate::slide::{self, Canvas, SlideContent, SlideStep};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// How the picture fits the slide (`fit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PictureFit {
    /// Covers the slide, cut at the edges.
    #[default]
    Cover,
    /// Fits inside it, whole.
    Contain,
}

/// A picture filling the slide, with a lower third on it.
#[derive(Debug, Clone)]
pub struct PictureSlide {
    look: Look,
    alt: Option<String>,
    drawn: bool,
    fit: PictureFit,
    headline: Option<String>,
    kicker: Option<String>,
    tone: OverlayTone,
    size: OverlaySize,
    open: Option<bool>,
}

impl PictureSlide {
    /// A picture slide drawn in `look` in the dark scheme.
    pub fn new(look: &Look) -> PictureSlide {
        PictureSlide {
            look: slide::stage_look(look),
            alt: None,
            drawn: false,
            fit: PictureFit::Cover,
            headline: None,
            kicker: None,
            tone: OverlayTone::Primary,
            size: OverlaySize::Md,
            open: None,
        }
    }

    /// What the picture shows (`alt`), drawn in its frame where the app draws no picture.
    pub fn alt(mut self, words: impl Into<String>) -> Self {
        self.alt = Some(words.into());
        self
    }

    /// The app draws the picture in the slide's cells before the slide (`src` or `picture`): the
    /// slide keeps them and draws the lower third over them.
    pub fn drawn(mut self, drawn: bool) -> Self {
        self.drawn = drawn;
        self
    }

    pub fn fit(mut self, fit: PictureFit) -> Self {
        self.fit = fit;
        self
    }

    /// How the picture fits the slide, for the app drawing it.
    pub fn fitting(&self) -> PictureFit {
        self.fit
    }

    /// The lower third's large line; without it no lower third is drawn.
    pub fn headline(mut self, words: impl Into<String>) -> Self {
        self.headline = Some(words.into());
        self
    }

    /// The lower third's small line.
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

    /// Whether the lower third shows, in place of the deck slide's step (`open`).
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// The lower third as drawn at `step`.
    pub fn lower_third(&self, step: SlideStep) -> Option<LowerThird> {
        let headline = self.headline.as_ref()?;
        let mut l = LowerThird::new(&self.look, headline.clone())
            .tone(self.tone)
            .size(self.size)
            .open(self.open.unwrap_or_else(|| step.second()))
            .held(step.held)
            .on_canvas(true);
        if let Some(k) = &self.kicker {
            l = l.kicker(k.clone());
        }
        Some(l)
    }
}

impl SlideContent for PictureSlide {
    fn draw(&self, area: Rect, buf: &mut Buffer, step: SlideStep) {
        let area = area.intersection(buf.area);
        let look = &self.look;
        if !self.drawn {
            slide::lay_ground(look, area, buf);
            let frame = Canvas::new(area).frame();
            if frame.width >= 4 && frame.height >= 3 {
                let b = look.box_glyphs("radius-surface");
                let edge = Style::new().fg(look.token("terminal-faint"));
                for x in frame.left() + 1..frame.right() - 1 {
                    if let Some(c) = buf.cell_mut((x, frame.y)) {
                        c.set_symbol(b.across).set_style(edge);
                    }
                    if let Some(c) = buf.cell_mut((x, frame.bottom() - 1)) {
                        c.set_symbol(b.across).set_style(edge);
                    }
                }
                for y in frame.top() + 1..frame.bottom() - 1 {
                    if let Some(c) = buf.cell_mut((frame.x, y)) {
                        c.set_symbol(b.down).set_style(edge);
                    }
                    if let Some(c) = buf.cell_mut((frame.right() - 1, y)) {
                        c.set_symbol(b.down).set_style(edge);
                    }
                }
                if let Some(c) = buf.cell_mut((frame.x, frame.y)) {
                    c.set_symbol(b.top_start).set_style(edge);
                }
                if let Some(c) = buf.cell_mut((frame.right() - 1, frame.y)) {
                    c.set_symbol(b.top_end).set_style(edge);
                }
                if let Some(c) = buf.cell_mut((frame.x, frame.bottom() - 1)) {
                    c.set_symbol(b.bottom_start).set_style(edge);
                }
                if let Some(c) = buf.cell_mut((frame.right() - 1, frame.bottom() - 1)) {
                    c.set_symbol(b.bottom_end).set_style(edge);
                }
                if let Some(alt) = self.alt.as_ref().filter(|a| !a.is_empty()) {
                    let inside = Rect::new(frame.x + 2, frame.y + 1, frame.width - 4, frame.height - 2);
                    let lines = text::wrap(alt, ((inside.width as f64) * 0.75).floor().max(1.0) as usize);
                    let y = inside.y + inside.height.saturating_sub(lines.len() as u16) / 2;
                    let style = TextRole::Body.style(look).fg(look.token("terminal-muted"));
                    slide::put_lines(buf, inside, y, &lines, style, slide::Align::Center, inside.bottom());
                }
            }
        }
        if let Some(l) = self.lower_third(step) {
            l.render(area, buf);
        }
    }
}

impl Widget for &PictureSlide {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf, SlideStep::OUTSIDE);
    }
}
