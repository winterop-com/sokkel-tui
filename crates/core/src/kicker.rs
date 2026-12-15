//! Kicker, from sokkel-design `parts/kicker` (preview).
//!
//! The small line over a slide's headline, as a broadcast title has one: in capitals, in the
//! tone's ink (`kicker.<tone>.rest.container`), on the stage's ground. Every slide layout draws its
//! kicker with it; a lower third's kicker reads the same. In cells (proposal c109) it is one row at
//! the eyebrow role (bold: 600 is bold in a cell; the 0.18em letter spacing is not drawn), cut with
//! an ellipsis where it is wider than its room.

use crate::look::Look;
use crate::lower_third::OverlayTone;
use crate::slide::paint;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// The small line over a headline. Build it and draw it in the look of what it stands on.
#[derive(Debug, Clone)]
pub struct Kicker<'a> {
    look: &'a Look,
    words: String,
    tone: OverlayTone,
}

impl<'a> Kicker<'a> {
    /// The words (`children`), drawn in capitals.
    pub fn new(look: &'a Look, words: impl Into<String>) -> Kicker<'a> {
        Kicker {
            look,
            words: words.into(),
            tone: OverlayTone::Primary,
        }
    }

    /// The ink: the accent by default, or plain, worrying or bad news (`tone`).
    pub fn tone(mut self, tone: OverlayTone) -> Self {
        self.tone = tone;
        self
    }

    /// The words as drawn: in capitals.
    pub fn words(&self) -> String {
        self.words.to_uppercase()
    }

    /// The columns it takes.
    pub fn width(&self) -> u16 {
        text::width(&self.words()) as u16
    }
}

impl Widget for &Kicker<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let key = format!("kicker.{}.rest.container", self.tone.key());
        let style = TextRole::Eyebrow.style(self.look).fg(paint(self.look, &key, "ink"));
        let words = text::truncate(&self.words(), area.width as usize, self.look.glyphs().ellipsis);
        buf.set_stringn(area.x, area.y, words, area.width as usize, style);
    }
}

impl Widget for Kicker<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}
