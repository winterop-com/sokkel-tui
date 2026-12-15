//! LineItems, from sokkel-design `parts/line-items` (preview).
//!
//! Lines of money with their total, as a bill or a receipt lists them: each line's label and its sum
//! at the end, a negative sum (a credit, a discount) in `good-ink` with the minus sign, a rule before
//! the total in the strong weight, and a note under it such as the tax the total includes.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c67):
//!
//! - **Two columns.** The sums' column is as wide as the widest sum written (the total's too), at
//!   the list's end, each sum against its end so they line up at their last digit; the labels take
//!   the rest, 2 columns before the sums (16 px). A label wraps in its column; a line's detail goes
//!   under it, wrapping too, in the help role and `muted-foreground`. A sum is never wrapped: where
//!   the sums' column would leave the labels under a third of the width, the column is cut to the
//!   widest that leaves them a third, and a longer sum is cut at its end.
//! - **Rows.** Each line starts a row; the 6 px between lines is no blank row.
//! - **The total.** A rule row across the whole width in the total's `rule` paint (`border`), then
//!   `words.total` (or the app's `totalLabel`) and the total, both in the head role (bold, as 600
//!   draws); the 4 px more above the rule and the 10 px under it are no rows. With `total` none no
//!   rule and no total; left out, the lines' sum.
//! - **The note.** Under the total, wrapping across the whole width, in the help role and
//!   `muted-foreground`; the 6 px above it is no row.
//! - Sums are written as money writes them (proposal c64), in the same locale and display.

use crate::glyphs::Charset;
use crate::look::{Look, Rgba};
use crate::money::{MoneyDisplay, MoneyLocale, MoneyStyle};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The words line items say, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineItemsWords {
    /// The total's name (`lineItems.total`).
    pub total: String,
}

impl Default for LineItemsWords {
    fn default() -> LineItemsWords {
        LineItemsWords { total: "Total".into() }
    }
}

impl LineItemsWords {
    /// A word by its message id's key (`lineItems.total` is `total`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        match id.strip_prefix("lineItems.").unwrap_or(id) {
            "total" => Some(&self.total),
            _ => None,
        }
    }
}

/// One line: its label, a detail under it, and its sum in whole minor units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineItem {
    pub label: String,
    pub detail: Option<String>,
    pub amount: i64,
}

impl LineItem {
    pub fn new(label: impl Into<String>, amount: i64) -> LineItem {
        LineItem {
            label: label.into(),
            detail: None,
            amount,
        }
    }

    /// A line under the label, such as how the sum was made.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }
}

/// The columns between the labels and the sums (16 px).
const GAP: u16 = 2;

/// Lines of money and their total. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct LineItems<'a> {
    look: &'a Look,
    items: Vec<LineItem>,
    style: MoneyStyle,
    /// None: the lines' sum; Some(None): no total.
    total: Option<Option<i64>>,
    total_label: Option<String>,
    note: Option<String>,
    label: Option<String>,
    words: LineItemsWords,
}

impl<'a> LineItems<'a> {
    pub fn new(look: &'a Look, items: impl IntoIterator<Item = LineItem>, currency: &str) -> LineItems<'a> {
        let mut style = MoneyStyle::new(currency);
        style.ascii = look.charset() == Charset::Ascii;
        LineItems {
            look,
            items: items.into_iter().collect(),
            style,
            total: None,
            total_label: None,
            note: None,
            label: None,
            words: LineItemsWords::default(),
        }
    }

    /// The total in minor units, in place of the lines' sum; none draws no total.
    pub fn total(mut self, total: Option<i64>) -> Self {
        self.total = Some(total);
        self
    }

    /// What the total is called, in `words.total`'s place (Due).
    pub fn total_label(mut self, words: impl Into<String>) -> Self {
        self.total_label = Some(words.into());
        self
    }

    /// A line under the total, such as the tax it includes.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = Some(words.into());
        self
    }

    /// The list's name, for an app that speaks it.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    pub fn exponent(mut self, exponent: u32) -> Self {
        self.style.exponent = Some(exponent);
        self
    }

    pub fn display(mut self, display: MoneyDisplay) -> Self {
        self.style.display = display;
        self
    }

    pub fn locale(mut self, tag: &str) -> Self {
        self.style.locale = MoneyLocale::of(tag);
        self
    }

    pub fn money_locale(mut self, locale: MoneyLocale) -> Self {
        self.style.locale = locale;
        self
    }

    pub fn words(mut self, words: LineItemsWords) -> Self {
        self.words = words;
        self
    }

    pub fn list_label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// The total drawn: the given one, else the lines' sum; none for no total.
    pub fn total_sum(&self) -> Option<i64> {
        match self.total {
            Some(t) => t,
            None => Some(self.items.iter().map(|i| i.amount).sum()),
        }
    }

    fn sums_width(&self, width: u16) -> u16 {
        let widest = self
            .items
            .iter()
            .map(|i| self.style.write(i.amount))
            .chain(self.total_sum().map(|t| self.style.write(t)))
            .map(|s| text::width(&s) as u16)
            .max()
            .unwrap_or(0);
        let most = width.saturating_sub(GAP).saturating_sub(width / 3);
        widest.min(most)
    }

    fn label_width(&self, width: u16) -> u16 {
        width.saturating_sub(self.sums_width(width) + GAP).max(1)
    }

    fn lines_of(&self, item: &LineItem, width: u16) -> (Vec<String>, Vec<String>) {
        let w = self.label_width(width) as usize;
        let label = text::wrap(&item.label, w);
        let detail = item.detail.as_ref().map_or_else(Vec::new, |d| text::wrap(d, w));
        (label, detail)
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        let mut h: u16 = self
            .items
            .iter()
            .map(|i| {
                let (l, d) = self.lines_of(i, width);
                (l.len() + d.len()).max(1) as u16
            })
            .sum();
        if self.total_sum().is_some() {
            let name = self.total_label.as_deref().unwrap_or(&self.words.total);
            h += 1 + text::wrap(name, self.label_width(width) as usize).len().max(1) as u16;
        }
        if let Some(n) = &self.note {
            h += text::wrap(n, width as usize).len() as u16;
        }
        h
    }

    fn ink(&self, key: &str, field: &str, fallback: &str) -> Rgba {
        self.look
            .paint(&format!("line-items.base.{key}"), field)
            .unwrap_or_else(|| self.look.color(fallback))
    }
}

impl Widget for &LineItems<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 3 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let ellipsis = look.glyphs().ellipsis;
        let sums_w = self.sums_width(area.width);
        let label_w = self.label_width(area.width);
        let body = TextRole::Body.style(look);
        let help = TextRole::Help.style(look);
        let mut y = area.y;
        let put_sum = |buf: &mut Buffer, y: u16, sum: &str, style: Style| {
            let shown = if text::width(sum) as u16 > sums_w {
                text::truncate(sum, sums_w as usize, ellipsis)
            } else {
                sum.to_string()
            };
            let w = text::width(&shown) as u16;
            buf.set_string(area.right() - w, y, shown, style);
        };
        for item in &self.items {
            if y >= area.bottom() {
                return;
            }
            let (label, detail) = self.lines_of(item, area.width);
            let state = if item.amount < 0 { "credit" } else { "rest" };
            let amount_ink = look
                .paint(&format!("line-items.base.{state}.amount"), "ink")
                .unwrap_or_else(|| self.ink("rest.amount", "ink", "foreground"));
            put_sum(buf, y, &self.style.write(item.amount), body.fg(t(amount_ink)));
            let label_style = body.fg(t(self.ink("rest.label", "ink", "foreground")));
            let detail_style = help.fg(t(self.ink("rest.detail", "ink", "muted-foreground")));
            let rows = label
                .iter()
                .map(|l| (l, label_style))
                .chain(detail.iter().map(|d| (d, detail_style)));
            let mut any = false;
            for (line, style) in rows {
                if y >= area.bottom() {
                    return;
                }
                buf.set_stringn(area.x, y, line, label_w as usize, style);
                y += 1;
                any = true;
            }
            if !any {
                y += 1;
            }
        }
        if let Some(total) = self.total_sum() {
            if y >= area.bottom() {
                return;
            }
            let rule = self.ink("rest.total", "rule", "border");
            let glyph = look.glyphs().rule;
            for x in area.x..area.right() {
                buf[(x, y)].set_symbol(glyph).set_style(Style::new().fg(t(rule)));
            }
            y += 1;
            if y >= area.bottom() {
                return;
            }
            let style = TextRole::Head
                .style(look)
                .fg(t(self.ink("rest.total", "ink", "foreground")));
            put_sum(buf, y, &self.style.write(total), style);
            let name = self.total_label.as_deref().unwrap_or(&self.words.total);
            for line in text::wrap(name, label_w as usize) {
                if y >= area.bottom() {
                    return;
                }
                buf.set_stringn(area.x, y, line, label_w as usize, style);
                y += 1;
            }
        }
        if let Some(note) = &self.note {
            let style = help.fg(t(self.ink("rest.note", "ink", "muted-foreground")));
            for line in text::wrap(note, area.width as usize) {
                if y >= area.bottom() {
                    return;
                }
                buf.set_stringn(area.x, y, line, area.width as usize, style);
                y += 1;
            }
        }
    }
}
