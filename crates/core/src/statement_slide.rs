//! StatementSlide, from sokkel-design `parts/statement-slide` (preview).
//!
//! One thing said large, centered on the stage: a statement at the display size, or a big number
//! in the accent with the statement under it, and a muted detail line. In cells (proposal c109):
//! - The figure (2.5 × `text.display`) is drawn three rows tall in block figures
//!   ([`crate::slide::figure`]) in `statement-slide.base.rest.figure`, where every character has
//!   one and it fits the frame; otherwise, and in ASCII, it is a bold line in the same ink.
//! - The statement is a bold line alone (700) and under a figure (600; both bold in a cell),
//!   balanced over at most four fifths of the frame, centered; the detail plain in
//!   `statement-slide.base.rest.detail`, at most three quarters of it. The lines are 16 px apart (a
//!   row) and the whole centered both ways.

use crate::kicker::Kicker;
use crate::look::Look;
use crate::slide::{self, Align, Canvas, SlideContent, SlideStep, figure};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// One statement, or a number and what it counts, alone on the stage.
#[derive(Debug, Clone)]
pub struct StatementSlide {
    look: Look,
    statement: String,
    figure: Option<String>,
    kicker: Option<String>,
    detail: Option<String>,
}

impl StatementSlide {
    /// What the slide says (`statement`), drawn in `look` in the dark scheme.
    pub fn new(look: &Look, statement: impl Into<String>) -> StatementSlide {
        StatementSlide {
            look: slide::stage_look(look),
            statement: statement.into(),
            figure: None,
            kicker: None,
            detail: None,
        }
    }

    /// A big number over it, such as `99.8%`.
    pub fn figure(mut self, words: impl Into<String>) -> Self {
        self.figure = Some(words.into());
        self
    }

    pub fn kicker(mut self, words: impl Into<String>) -> Self {
        self.kicker = Some(words.into());
        self
    }

    /// The muted line under it.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// The figure's rows as drawn in a frame `width` wide: block figures where they can be, else
    /// the words on one row.
    pub fn figure_rows(&self, width: u16) -> Option<Vec<String>> {
        let f = self.figure.as_ref()?;
        match figure::rows(f, self.look.charset()) {
            Some(rows) if figure::width(f) <= width => Some(rows.to_vec()),
            _ => Some(vec![f.clone()]),
        }
    }
}

impl SlideContent for StatementSlide {
    fn draw(&self, area: Rect, buf: &mut Buffer, _step: SlideStep) {
        let area = area.intersection(buf.area);
        let look = &self.look;
        slide::lay_ground(look, area, buf);
        let canvas = Canvas::new(area);
        let frame = canvas.frame();
        let gap = canvas.down(16.0);
        let figure = self.figure_rows(frame.width);
        let statement = slide::balanced(&self.statement, canvas.share(frame.width, 0.8));
        let detail = self
            .detail
            .as_ref()
            .map(|d| text::wrap(d, canvas.share(frame.width, 0.75) as usize))
            .unwrap_or_default();
        let pieces = [
            self.kicker.as_ref().map(|_| 1),
            figure.as_ref().map(|f| f.len() as u16),
            Some(statement.len() as u16),
            (!detail.is_empty()).then_some(detail.len() as u16),
        ];
        let shown: Vec<u16> = pieces.into_iter().flatten().collect();
        let rows = shown.iter().sum::<u16>() + gap * shown.len().saturating_sub(1) as u16;
        let mut y = frame.y + frame.height.saturating_sub(rows) / 2;
        let bottom = frame.bottom();
        if let Some(k) = &self.kicker {
            let kicker = Kicker::new(look, k);
            let w = kicker.width().min(frame.width);
            kicker.render(Rect::new(frame.x + (frame.width - w) / 2, y, w, 1), buf);
            y += 1 + gap;
        }
        if let Some(rows) = &figure {
            let style =
                TextRole::Statistic
                    .style(look)
                    .fg(slide::paint(look, "statement-slide.base.rest.figure", "ink"));
            y += slide::put_lines(buf, frame, y, rows, style, Align::Center, bottom) + gap;
        }
        let key = "statement-slide.base.rest.statement";
        let style = if figure.is_some() {
            TextRole::Label.style(look).fg(slide::paint(look, key, "ink"))
        } else {
            slide::headline_style(look, key)
        };
        y += slide::put_lines(buf, frame, y, &statement, style, Align::Center, bottom);
        if !detail.is_empty() {
            let style = slide::muted_style(look, "statement-slide.base.rest.detail");
            slide::put_lines(buf, frame, y + gap, &detail, style, Align::Center, bottom);
        }
    }
}

impl Widget for &StatementSlide {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf, SlideStep::OUTSIDE);
    }
}
