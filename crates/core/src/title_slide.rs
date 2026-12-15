//! TitleSlide, from sokkel-design `parts/title-slide` (preview).
//!
//! A deck's opening slide: a kicker, a headline half again as large as the display size, and a
//! muted subtitle under it, from the slide's start edge and centered from top to bottom. In cells
//! (proposal c109): the headline is a bold line (`title-slide.base.rest.headline`), balanced over
//! the frame's width, the subtitle plain (`title-slide.base.rest.subtitle`) at most four fifths of
//! it, the lines 16 px apart ([`crate::slide::Canvas::down`]: a row).

use crate::kicker::Kicker;
use crate::look::Look;
use crate::slide::{self, Align, Canvas, SlideContent, SlideStep};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// A deck's opening slide.
#[derive(Debug, Clone)]
pub struct TitleSlide {
    look: Look,
    headline: String,
    kicker: Option<String>,
    subtitle: Option<String>,
}

impl TitleSlide {
    /// The title (`headline`), drawn in `look` in the dark scheme, as the stage wears it.
    pub fn new(look: &Look, headline: impl Into<String>) -> TitleSlide {
        TitleSlide {
            look: slide::stage_look(look),
            headline: headline.into(),
            kicker: None,
            subtitle: None,
        }
    }

    /// The small line over the headline, in capitals in the accent.
    pub fn kicker(mut self, words: impl Into<String>) -> Self {
        self.kicker = Some(words.into());
        self
    }

    /// The muted line under the title.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }
}

impl SlideContent for TitleSlide {
    fn draw(&self, area: Rect, buf: &mut Buffer, _step: SlideStep) {
        let area = area.intersection(buf.area);
        let look = &self.look;
        slide::lay_ground(look, area, buf);
        let canvas = Canvas::new(area);
        let frame = canvas.frame();
        let gap = canvas.down(16.0);
        let title = slide::balanced(&self.headline, frame.width);
        let sub = self
            .subtitle
            .as_ref()
            .map(|s| crate::text::wrap(s, canvas.share(frame.width, 0.8) as usize))
            .unwrap_or_default();
        let mut rows = title.len() as u16;
        if self.kicker.is_some() {
            rows += 1 + gap;
        }
        if !sub.is_empty() {
            rows += gap + sub.len() as u16;
        }
        let mut y = frame.y + frame.height.saturating_sub(rows) / 2;
        if let Some(k) = &self.kicker {
            Kicker::new(look, k).render(Rect::new(frame.x, y, frame.width, 1), buf);
            y += 1 + gap;
        }
        let style = slide::headline_style(look, "title-slide.base.rest.headline");
        y += slide::put_lines(buf, frame, y, &title, style, Align::Start, frame.bottom());
        if !sub.is_empty() {
            let style = slide::muted_style(look, "title-slide.base.rest.subtitle");
            slide::put_lines(buf, frame, y + gap, &sub, style, Align::Start, frame.bottom());
        }
    }
}

impl Widget for &TitleSlide {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf, SlideStep::OUTSIDE);
    }
}
