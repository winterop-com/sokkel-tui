//! GroupLabel, from sokkel-design `parts/group-label`.
//!
//! The small heading over a group of entries: one look for all of them, in capitals, in the faint
//! ink.
//!
//! In cells (sokkel-tui's reading, proposal c11) it is one row: the words in capitals in
//! `group-label.base.rest.label`'s ink, cut with an ellipsis. `text.xs` at 450 is not bold in a
//! cell, and the wide tracking is not drawn: a cell has one spacing. The rail draws its group
//! titles itself, from its own paint, and is not changed here.

use crate::look::Look;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// A group's heading. Build it and draw it.
#[derive(Debug, Clone)]
pub struct GroupLabel<'a> {
    look: &'a Look,
    words: String,
}

impl<'a> GroupLabel<'a> {
    /// `words` as written: the part sets them in capitals.
    pub fn new(look: &'a Look, words: impl Into<String>) -> GroupLabel<'a> {
        GroupLabel {
            look,
            words: words.into(),
        }
    }

    /// The words as drawn.
    pub fn text(&self) -> String {
        self.words.to_uppercase()
    }

    pub fn width(&self) -> u16 {
        text::width(&self.text()) as u16
    }
}

impl Widget for GroupLabel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &GroupLabel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let ink = look
            .paint("group-label.base.rest.label", "ink")
            .unwrap_or_else(|| look.color("faint"));
        let words = text::truncate(&self.text(), area.width as usize, look.glyphs().ellipsis);
        let style = TextRole::Body.style(look).fg(look.terminal(ink));
        buf.set_stringn(area.x, area.y, words, area.width as usize, style);
    }
}
