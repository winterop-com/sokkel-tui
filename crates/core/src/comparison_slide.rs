//! ComparisonSlide, from sokkel-design `parts/comparison-slide` (preview).
//!
//! Before and after, side by side: two panels on a raised ground with an arrow in the accent
//! between them, the after panel marked by an accent bar down its start edge. In a deck slide of
//! two steps the before panel shows alone first. In cells (proposal c110):
//! - The panels take equal shares of the frame, 24 px from the arrow, on
//!   `comparison-slide.base.rest.panel`'s flat ground (the web's `terminal-foreground/10`), padded
//!   32 px (columns and a row), as tall as the taller one's words. Each one's label is a kicker
//!   (`Before` in `terminal-muted`, `After` in the accent), its words a bold line (600) in the
//!   panel's ink, balanced, a row (16 px) under the label.
//! - The arrow is 48 px of rule ending in glyphs.json's `arrow-right` (`──→`, `-->` in ASCII), in
//!   `comparison-slide.base.rest.arrow`, on the panels' middle row.
//! - The bar is a column of the half block (`▌`, `#` in ASCII) in `comparison-slide.base.rest.bar`
//!   at the after panel's start edge, as the lower third's is.
//! - Before it is revealed the after panel and the arrow are not drawn, their places kept.

use crate::kicker::Kicker;
use crate::look::Look;
use crate::slide::{self, Canvas, SlideContent, SlideStep};
use crate::text::TextRole;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The words a comparison slide says, each with an English default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparisonSlideWords {
    /// The label over the side before the change.
    pub before: String,
    /// The label over the side after it.
    pub after: String,
}

impl Default for ComparisonSlideWords {
    fn default() -> ComparisonSlideWords {
        ComparisonSlideWords {
            before: "Before".into(),
            after: "After".into(),
        }
    }
}

impl ComparisonSlideWords {
    /// A word by its message id (`comparisonSlide.before`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "comparisonSlide.before" => &self.before,
            "comparisonSlide.after" => &self.after,
            _ => return None,
        })
    }
}

/// A change as two sides, before and after.
#[derive(Debug, Clone)]
pub struct ComparisonSlide {
    look: Look,
    before: String,
    after: String,
    headline: Option<String>,
    kicker: Option<String>,
    revealed: Option<bool>,
    words: ComparisonSlideWords,
}

impl ComparisonSlide {
    /// How it was and how it is (`before`, `after`), drawn in `look` in the dark scheme.
    pub fn new(look: &Look, before: impl Into<String>, after: impl Into<String>) -> ComparisonSlide {
        ComparisonSlide {
            look: slide::stage_look(look),
            before: before.into(),
            after: after.into(),
            headline: None,
            kicker: None,
            revealed: None,
            words: ComparisonSlideWords::default(),
        }
    }

    pub fn headline(mut self, words: impl Into<String>) -> Self {
        self.headline = Some(words.into());
        self
    }

    pub fn kicker(mut self, words: impl Into<String>) -> Self {
        self.kicker = Some(words.into());
        self
    }

    /// Whether the after side shows, in place of the deck slide's step (`revealed`).
    pub fn revealed(mut self, revealed: bool) -> Self {
        self.revealed = Some(revealed);
        self
    }

    pub fn words(mut self, words: ComparisonSlideWords) -> Self {
        self.words = words;
        self
    }

    /// The panels and the arrow on a stage at `area`: before, the arrow, after.
    pub fn panels(&self, area: Rect) -> (Rect, Rect, Rect) {
        self.layout(area).0
    }

    #[allow(clippy::type_complexity)]
    fn layout(&self, area: Rect) -> ((Rect, Rect, Rect), (u16, u16), [Vec<String>; 2]) {
        let canvas = Canvas::new(area);
        let frame = canvas.frame();
        let head = slide::header_rows(self.kicker.as_deref(), self.headline.as_deref(), frame.width);
        let top = if head > 0 { head + canvas.down(32.0) } else { 0 };
        let room = Rect::new(
            frame.x,
            frame.y + top.min(frame.height),
            frame.width,
            frame.height.saturating_sub(top),
        );
        let gap = canvas.across(24.0);
        let arrow = canvas.across(48.0).max(2);
        let side = room.width.saturating_sub(arrow + 2 * gap) / 2;
        let (pad_x, pad_y) = (canvas.across(32.0), canvas.down(32.0));
        let label_gap = canvas.down(16.0);
        // The after panel's words start after its bar.
        let words_w = side.saturating_sub(2 * pad_x + 1).max(1);
        let before = slide::balanced(&self.before, words_w);
        let after = slide::balanced(&self.after, words_w);
        let inner = 1 + label_gap + before.len().max(after.len()) as u16;
        let h = (inner + 2 * pad_y).min(room.height);
        let y = room.y + room.height.saturating_sub(h) / 2;
        let left = Rect::new(room.x, y, side, h);
        let mid = Rect::new(room.x + side + gap, y, arrow, h);
        let right = Rect::new(room.x + side + 2 * gap + arrow, y, side, h);
        ((left, mid, right), (pad_x, pad_y), [before, after])
    }
}

impl SlideContent for ComparisonSlide {
    fn draw(&self, area: Rect, buf: &mut Buffer, at: SlideStep) {
        let area = area.intersection(buf.area);
        let look = &self.look;
        slide::lay_ground(look, area, buf);
        let canvas = Canvas::new(area);
        let frame = canvas.frame();
        slide::draw_header(look, frame, buf, self.kicker.as_deref(), self.headline.as_deref());
        let ((left, mid, right), (pad_x, pad_y), [before, after]) = self.layout(area);
        let label_gap = canvas.down(16.0);
        let shown = self.revealed.unwrap_or_else(|| at.second());
        let panel = |buf: &mut Buffer, r: Rect, label: &str, accent: bool, lines: &[String]| {
            let ground = Style::new()
                .bg(slide::paint(look, "comparison-slide.base.rest.panel", "ground"))
                .fg(slide::paint(look, "comparison-slide.base.rest.panel", "ink"));
            buf.set_style(r, ground);
            let bar = u16::from(accent);
            if accent {
                let mark = slide::paint(look, "comparison-slide.base.rest.bar", "mark");
                for y in r.top()..r.bottom() {
                    if let Some(c) = buf.cell_mut((r.x, y)) {
                        c.set_symbol(look.glyphs().bar_levels[3]).set_fg(mark);
                    }
                }
            }
            let inner = Rect::new(
                r.x + bar + pad_x,
                r.y + pad_y,
                r.width.saturating_sub(bar + 2 * pad_x),
                r.height.saturating_sub(2 * pad_y),
            );
            if inner.is_empty() {
                return;
            }
            let kicker = Kicker::new(look, label);
            if accent {
                kicker.render(Rect::new(inner.x, inner.y, inner.width, 1), buf);
            } else {
                let style = TextRole::Eyebrow.style(look).fg(look.token("terminal-muted"));
                buf.set_stringn(inner.x, inner.y, kicker.words(), inner.width as usize, style);
            }
            let style = TextRole::Label
                .style(look)
                .fg(slide::paint(look, "comparison-slide.base.rest.panel", "ink"));
            let y = inner.y + 1 + label_gap;
            slide::put_lines(buf, inner, y, lines, style, slide::Align::Start, inner.bottom());
        };
        panel(buf, left, &self.words.before, false, &before);
        if !shown {
            return;
        }
        panel(buf, right, &self.words.after, true, &after);
        // The arrow on the panels' middle row.
        let g = look.glyphs();
        let y = mid.y + mid.height.saturating_sub(1) / 2;
        let ink = slide::paint(look, "comparison-slide.base.rest.arrow", "ink");
        for x in mid.left()..mid.right().saturating_sub(1) {
            if let Some(c) = buf.cell_mut((x, y)) {
                c.set_symbol(g.rule).set_fg(ink);
            }
        }
        if mid.width > 0
            && let Some(c) = buf.cell_mut((mid.right() - 1, y))
        {
            c.set_symbol(g.arrow_right).set_fg(ink);
        }
    }
}

impl Widget for &ComparisonSlide {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf, SlideStep::OUTSIDE);
    }
}
