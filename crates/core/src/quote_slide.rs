//! QuoteSlide, from sokkel-design `parts/quote-slide` (preview).
//!
//! A quotation on its own slide: a large opening mark in the accent, the words as large as a
//! headline over most of the stage's width, and who said it under them. In cells (proposal c109):
//! - The mark (2.5 × `text.display`) is two rows of half blocks drawn as an opening quotation mark
//!   (`▄▀ ▄▀` over `██ ██`) in `quote-slide.base.rest.mark`, the words straight under it as the
//!   web's mark box sits them close; in ASCII it is `"` on one row. sokkel-tui's own until
//!   glyphs.json holds it.
//! - The words are a bold line (600) in `quote-slide.base.rest.quote`, balanced over at most five
//!   sixths of the frame; the name bold in `terminal-foreground` and the role plain in
//!   `quote-slide.base.rest.credit` a column after it (12 px), the role on the next row where the
//!   two do not fit one. Pieces are 20 px apart (a row), the whole centered from top to bottom.

use crate::kicker::Kicker;
use crate::look::Look;
use crate::slide::{self, Align, Canvas, SlideContent, SlideStep};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// The opening mark in half blocks, and in ASCII.
const MARK: [&str; 2] = ["\u{2584}\u{2580} \u{2584}\u{2580}", "\u{2588}\u{2588} \u{2588}\u{2588}"];
const MARK_ASCII: [&str; 1] = ["\""];

/// A quotation on its own slide.
#[derive(Debug, Clone)]
pub struct QuoteSlide {
    look: Look,
    quote: String,
    name: Option<String>,
    role: Option<String>,
    kicker: Option<String>,
}

impl QuoteSlide {
    /// The words quoted (`quote`), without quotation marks, drawn in `look` in the dark scheme.
    pub fn new(look: &Look, quote: impl Into<String>) -> QuoteSlide {
        QuoteSlide {
            look: slide::stage_look(look),
            quote: quote.into(),
            name: None,
            role: None,
            kicker: None,
        }
    }

    /// Who said them.
    pub fn name(mut self, words: impl Into<String>) -> Self {
        self.name = Some(words.into());
        self
    }

    /// What they are, muted after the name.
    pub fn role(mut self, words: impl Into<String>) -> Self {
        self.role = Some(words.into());
        self
    }

    pub fn kicker(mut self, words: impl Into<String>) -> Self {
        self.kicker = Some(words.into());
        self
    }

    fn mark(&self) -> &'static [&'static str] {
        if slide::unicode(&self.look) { &MARK } else { &MARK_ASCII }
    }
}

impl SlideContent for QuoteSlide {
    fn draw(&self, area: Rect, buf: &mut Buffer, _step: SlideStep) {
        let area = area.intersection(buf.area);
        let look = &self.look;
        slide::lay_ground(look, area, buf);
        let canvas = Canvas::new(area);
        let frame = canvas.frame();
        let gap = canvas.down(20.0);
        let mark = self.mark();
        let words = slide::balanced(&self.quote, canvas.share(frame.width, 5.0 / 6.0));
        let (name, role) = (self.name.as_deref(), self.role.as_deref());
        let apart = canvas.across(12.0);
        let one_row =
            text::width(name.unwrap_or("")) + text::width(role.unwrap_or("")) + apart as usize <= frame.width as usize;
        let credit_rows = match (name, role) {
            (None, None) => 0,
            (Some(_), Some(_)) if !one_row => 2,
            _ => 1,
        };
        let mut rows = mark.len() as u16 + words.len() as u16;
        if self.kicker.is_some() {
            rows += 1 + gap;
        }
        if credit_rows > 0 {
            rows += gap + credit_rows;
        }
        let mut y = frame.y + frame.height.saturating_sub(rows) / 2;
        let bottom = frame.bottom();
        if let Some(k) = &self.kicker {
            Kicker::new(look, k).render(Rect::new(frame.x, y, frame.width, 1), buf);
            y += 1 + gap;
        }
        let lines: Vec<String> = mark.iter().map(|s| s.to_string()).collect();
        let style = TextRole::Statistic
            .style(look)
            .fg(slide::paint(look, "quote-slide.base.rest.mark", "ink"));
        y += slide::put_lines(buf, frame, y, &lines, style, Align::Start, bottom);
        let style = TextRole::Label
            .style(look)
            .fg(slide::paint(look, "quote-slide.base.rest.quote", "ink"));
        y += slide::put_lines(buf, frame, y, &words, style, Align::Start, bottom);
        if credit_rows == 0 {
            return;
        }
        y += gap;
        if y >= bottom {
            return;
        }
        let strong = TextRole::Label.style(look).fg(look.token("terminal-foreground"));
        let quiet = TextRole::Body
            .style(look)
            .fg(slide::paint(look, "quote-slide.base.rest.credit", "ink"));
        let room = frame.width as usize;
        let mut x = frame.x;
        if let Some(n) = name {
            (x, _) = buf.set_stringn(x, y, n, room, strong);
        }
        if let Some(r) = role {
            let (rx, ry) = match name {
                Some(_) if one_row => (x + apart, y),
                Some(_) => (frame.x, y + 1),
                None => (frame.x, y),
            };
            if ry < bottom {
                buf.set_stringn(rx, ry, r, frame.right().saturating_sub(rx) as usize, quiet);
            }
        }
    }
}

impl Widget for &QuoteSlide {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf, SlideStep::OUTSIDE);
    }
}
