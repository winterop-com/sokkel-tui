//! DescriptionList, from sokkel-design `parts/description-list`.
//!
//! Facts about one thing as terms and values. A value that is missing is a quiet dash, never a
//! blank. The pairs stand side by side, stacked, or in a row that wraps.
//!
//! In cells (sokkel-tui's reading, proposal c11) every line is one row and the 8 px (sm 4 px)
//! between rows of pairs is no blank row. Side by side the term column is `termWidth` in columns
//! (96 px is 11; `auto` the longest term, at most 40 percent of the list), a column before the
//! values (12 px, sm 8 px, round to one); a term longer than its column wraps in it, a value wraps
//! in the rest, and a wide fact's value goes under its term across the whole width. Stacked, each
//! term over its value (2 px is no row). In a row, the pairs one after another, a column between a
//! term and its value (6 px) and two between pairs (20 px, sm 16 px), a pair that does not fit
//! starting the next row. With `columns` 2, from md (90 columns of the list's own width) the side
//! and stacked pairs stand two to a row, 3 columns apart (24 px; sm 16 px is 2). Terms are
//! `muted-foreground`, values the ink of what they stand on, a missing value `missing` in `faint`.
//! The code face and tabular figures change nothing in a cell.

use crate::cells;
use crate::look::Look;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// One fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptionItem {
    pub term: String,
    /// `None` (or empty) is drawn as the quiet dash.
    pub value: Option<String>,
    pub code: bool,
    pub numeric: bool,
    pub wide: bool,
}

impl DescriptionItem {
    pub fn new(term: impl Into<String>, value: impl Into<String>) -> DescriptionItem {
        DescriptionItem {
            term: term.into(),
            value: Some(value.into()),
            code: false,
            numeric: false,
            wide: false,
        }
    }

    /// A fact with no value.
    pub fn missing(term: impl Into<String>) -> DescriptionItem {
        DescriptionItem {
            term: term.into(),
            value: None,
            code: false,
            numeric: false,
            wide: false,
        }
    }

    pub fn code(mut self) -> Self {
        self.code = true;
        self
    }

    pub fn numeric(mut self) -> Self {
        self.numeric = true;
        self
    }

    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    fn shown(&self) -> Option<&str> {
        self.value.as_deref().filter(|v| !v.trim().is_empty())
    }
}

/// How the pairs stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListLayout {
    #[default]
    Side,
    Stacked,
    Row,
}

/// How wide the term column is, side by side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TermWidth {
    Px(f64),
    /// As wide as the longest term, at most 40 percent of the list.
    Auto,
}

/// The sizes, on the one size scale: `md` (the default), or `sm` for a narrow inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListSize {
    #[default]
    Md,
    Sm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Piece {
    Term,
    Value,
    Missing,
}

/// A description list. Build it and draw it; ask its height at a width first.
#[derive(Debug, Clone)]
pub struct DescriptionList<'a> {
    look: &'a Look,
    items: Vec<DescriptionItem>,
    layout: ListLayout,
    columns: u8,
    term_width: TermWidth,
    size: ListSize,
}

type Placed = (u16, u16, String, Piece);

impl<'a> DescriptionList<'a> {
    pub fn new(look: &'a Look, items: impl IntoIterator<Item = DescriptionItem>) -> DescriptionList<'a> {
        DescriptionList {
            look,
            items: items.into_iter().collect(),
            layout: ListLayout::Side,
            columns: 1,
            term_width: TermWidth::Px(96.0),
            size: ListSize::Md,
        }
    }

    pub fn layout(mut self, layout: ListLayout) -> Self {
        self.layout = layout;
        self
    }

    /// 2 sets the side and stacked pairs two to a row from md.
    pub fn columns(mut self, columns: u8) -> Self {
        self.columns = columns.clamp(1, 2);
        self
    }

    pub fn term_width(mut self, width: TermWidth) -> Self {
        self.term_width = width;
        self
    }

    pub fn size(mut self, size: ListSize) -> Self {
        self.size = size;
        self
    }

    /// The term column's width, side by side, in a list `width` wide.
    pub fn term_columns(&self, width: u16) -> u16 {
        match self.term_width {
            TermWidth::Px(px) => cells::cols(px),
            TermWidth::Auto => {
                let longest = self.items.iter().map(|f| text::width(&f.term)).max().unwrap_or(0) as u16;
                longest.min((width as f64 * 0.4).floor() as u16).max(1)
            }
        }
    }

    fn column_gap(&self) -> u16 {
        match self.size {
            ListSize::Md => cells::cols(24.0),
            ListSize::Sm => cells::cols(16.0),
        }
    }

    fn two_up(&self, width: u16) -> bool {
        self.columns == 2 && self.layout != ListLayout::Row && width >= 90
    }

    fn value_text(&self, f: &DescriptionItem) -> (String, Piece) {
        match f.shown() {
            Some(v) => (v.to_string(), Piece::Value),
            None => (self.look.glyphs().missing.to_string(), Piece::Missing),
        }
    }

    /// One pair in a column `w` wide at `x`, from row `y`: its pieces and its rows.
    fn pair(&self, f: &DescriptionItem, x: u16, y: u16, w: u16, tw: u16, out: &mut Vec<Placed>) -> u16 {
        let (value, piece) = self.value_text(f);
        let side = self.layout == ListLayout::Side && !f.wide && w > tw + 2;
        if side {
            let terms = text::wrap(&f.term, tw as usize);
            let vx = x + tw + 1;
            let values = text::wrap(&value, (w - tw - 1) as usize);
            for (k, l) in terms.iter().enumerate() {
                out.push((x, y + k as u16, l.clone(), Piece::Term));
            }
            for (k, l) in values.iter().enumerate() {
                out.push((vx, y + k as u16, l.clone(), piece));
            }
            terms.len().max(values.len()) as u16
        } else {
            let terms = text::wrap(&f.term, w as usize);
            for (k, l) in terms.iter().enumerate() {
                out.push((x, y + k as u16, l.clone(), Piece::Term));
            }
            let vy = y + terms.len() as u16;
            let values = text::wrap(&value, w as usize);
            for (k, l) in values.iter().enumerate() {
                out.push((x, vy + k as u16, l.clone(), piece));
            }
            (terms.len() + values.len()) as u16
        }
    }

    fn place(&self, width: u16) -> (Vec<Placed>, u16) {
        let mut out = Vec::new();
        if width == 0 {
            return (out, 0);
        }
        if self.layout == ListLayout::Row {
            let (mut x, mut y) = (0u16, 0u16);
            let gap = cells::cols(20.0);
            for f in &self.items {
                let (value, piece) = self.value_text(f);
                let tw = text::width(&f.term) as u16;
                let pw = tw + 1 + text::width(&value) as u16;
                if x > 0 && x + gap + pw > width {
                    x = 0;
                    y += 1;
                } else if x > 0 {
                    x += gap;
                }
                out.push((x, y, f.term.clone(), Piece::Term));
                out.push((x + tw + 1, y, value, piece));
                x += pw;
            }
            return (out, if self.items.is_empty() { 0 } else { y + 1 });
        }
        let two = self.two_up(width);
        let gap = self.column_gap();
        let col_w = if two { (width - gap) / 2 } else { width };
        let tw = self.term_columns(col_w);
        let mut y = 0;
        let mut k = 0;
        while k < self.items.len() {
            let f = &self.items[k];
            if two && !f.wide && k + 1 < self.items.len() && !self.items[k + 1].wide {
                let a = self.pair(f, 0, y, col_w, tw, &mut out);
                let b = self.pair(&self.items[k + 1], col_w + gap, y, col_w, tw, &mut out);
                y += a.max(b);
                k += 2;
            } else {
                y += self.pair(f, 0, y, width, tw, &mut out);
                k += 1;
            }
        }
        (out, y)
    }

    /// The rows it takes at `width`.
    pub fn height(&self, width: u16) -> u16 {
        self.place(width).1
    }
}

impl Widget for DescriptionList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &DescriptionList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let ink = |key: &str, token: &str| look.terminal(look.paint(key, "ink").unwrap_or_else(|| look.color(token)));
        let term = TextRole::Body
            .style(look)
            .fg(ink("description-list.base.rest.term", "muted-foreground"));
        let value = TextRole::Body
            .style(look)
            .fg(ink("description-list.base.rest.value", "foreground"));
        let missing = TextRole::Body
            .style(look)
            .fg(ink("description-list.base.missing.value", "faint"));
        for (x, y, s, piece) in self.place(area.width).0 {
            if y >= area.height {
                continue;
            }
            let st = match piece {
                Piece::Term => term,
                Piece::Value => value,
                Piece::Missing => missing,
            };
            let room = area.width.saturating_sub(x) as usize;
            let s = text::truncate(&s, room, look.glyphs().ellipsis);
            buf.set_stringn(area.x + x, area.y + y, s, room, st);
        }
    }
}
