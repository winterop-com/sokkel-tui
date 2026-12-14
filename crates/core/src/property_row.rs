//! PropertyGroup and PropertyRow, from sokkel-design `parts/property-row`.
//!
//! A compact row of an inspector: a property's name in a label column whose width the rows'
//! group sets, so every control starts at the same column, and its control filling the rest. The
//! row draws the label; the app draws its control in [`PropertyRow::control_area`].
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c45):
//!
//! - **The group.** Rows stacked with no row between them (4 px). The label column is
//!   `labelWidth` steps of 4 px in columns (24 is 96 px, 11 columns), then a column (8 px) before
//!   the control.
//! - **The row.** One row at `xs` and `sm`, or as tall as its control. The label on its first row
//!   in the help role and `muted-foreground`, cut with the ellipsis; with `required` a star in the
//!   text field's star ink after it, and a key with no title in the code face (one face in a cell).
//!   The phone's finger-tall row is not drawn: finger sizes do not apply.
//! - **Scrub.** With a scrubbing number field drawn bare in the row, the label is its handle
//!   ([`PropertyRow::label_area`], given to [`crate::NumberState::handle`]): underlined, and in
//!   `foreground` under the pointer (`scrub+hover`). The underline is the cell's: a dotted
//!   underline in `faint` at 60 percent has no cell form.
//! - **The label's hint.** Its description, said in the status line while the pointer is on it or
//!   its control has focus ([`PropertyRow::tip`]).

use crate::cells;
use crate::keys::{Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::number_field::FieldSize;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The label column's width by default, in steps of the spacing scale (24 is 96 px).
pub const LABEL_WIDTH: u16 = 24;

/// A group of property rows: the label column every row in it shares.
#[derive(Debug, Clone, Copy)]
pub struct PropertyGroup<'a> {
    look: &'a Look,
    label_width: u16,
}

impl<'a> PropertyGroup<'a> {
    pub fn new(look: &'a Look) -> PropertyGroup<'a> {
        PropertyGroup {
            look,
            label_width: LABEL_WIDTH,
        }
    }

    /// The label column's width, in steps of 4 px.
    pub fn label_width(mut self, steps: u16) -> Self {
        self.label_width = steps;
        self
    }

    /// The label column in columns.
    pub fn label_columns(&self) -> u16 {
        cells::cols(self.label_width as f64 * 4.0)
    }

    /// A row in this group.
    pub fn row(&self, label: impl Into<String>) -> PropertyRow<'a> {
        PropertyRow::new(self.look, label).label_columns(self.label_columns())
    }

    /// The rows' areas stacked from `area`'s top, each as tall as given.
    pub fn stack(&self, area: Rect, heights: &[u16]) -> Vec<Rect> {
        let mut y = area.y;
        heights
            .iter()
            .map(|&h| {
                let r = Rect::new(area.x, y, area.width, h).intersection(area);
                y += h;
                r
            })
            .collect()
    }
}

/// What a press on the row did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowEvent {
    Ignored,
    /// The pointer came onto or left the label.
    Hovered(bool),
    /// A press on the label: focus its control (the web's label `htmlFor`).
    FocusControl,
}

/// A property row: its label beside the app's control.
#[derive(Debug, Clone)]
pub struct PropertyRow<'a> {
    look: &'a Look,
    label: String,
    label_columns: u16,
    size: FieldSize,
    scrub: bool,
    hovered: bool,
    required: bool,
    code: bool,
    hint: Option<String>,
}

impl<'a> PropertyRow<'a> {
    /// A row alone, its label column the default 96 px.
    pub fn new(look: &'a Look, label: impl Into<String>) -> PropertyRow<'a> {
        PropertyRow {
            look,
            label: label.into(),
            label_columns: cells::cols(LABEL_WIDTH as f64 * 4.0),
            size: FieldSize::Sm,
            scrub: false,
            hovered: false,
            required: false,
            code: false,
            hint: None,
        }
    }

    pub fn label_columns(mut self, cols: u16) -> Self {
        self.label_columns = cols;
        self
    }

    /// `xs` or `sm` (the default): one row either way in cells.
    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    /// The label is a scrubbing number field's handle.
    pub fn scrub(mut self, on: bool) -> Self {
        self.scrub = on;
        self
    }

    /// The pointer is on the label.
    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    /// A star after the label (a schema form's required field).
    pub fn required(mut self, on: bool) -> Self {
        self.required = on;
        self
    }

    /// The label is a key with no title (the code face on the web).
    pub fn code(mut self, on: bool) -> Self {
        self.code = on;
        self
    }

    /// The label's description, said on hover.
    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.hint = Some(words.into());
        self
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// Whether the label is a key with no title.
    pub fn is_code(&self) -> bool {
        self.code
    }

    /// The label's cells in a row drawn at `area`: the scrub handle.
    pub fn label_area(&self, area: Rect) -> Rect {
        Rect::new(area.x, area.y, self.label_columns.min(area.width), 1)
    }

    /// Where the app draws the control: after the label column and a column.
    pub fn control_area(&self, area: Rect) -> Rect {
        let x = area.x + (self.label_columns + 1).min(area.width);
        Rect::new(x, area.y, area.right().saturating_sub(x), area.height)
    }

    /// What the status line says while the pointer is on the label or its control has focus: the
    /// label and its description.
    pub fn tip(&self) -> Option<String> {
        self.hint.as_ref().map(|h| format!("{}: {h}", self.label))
    }

    /// A pointer event on a row drawn at `area`: a move onto the label marks it, a press on it
    /// focuses the control. A scrubbing row's presses are the number field's.
    pub fn pointer(&self, area: Rect, p: Pointer) -> RowEvent {
        let on = self.label_area(area).contains(p.at);
        match p.kind {
            PointerKind::Move if on != self.hovered => RowEvent::Hovered(on),
            PointerKind::Press if on && !self.scrub => RowEvent::FocusControl,
            _ => RowEvent::Ignored,
        }
    }
}

impl Widget for &PropertyRow<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let state = if self.scrub && self.hovered {
            "scrub+hover"
        } else {
            "rest"
        };
        let ink = look
            .paint(&format!("property-row.base.{state}.label"), "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let room = self.label_columns.min(area.width) as usize;
        let star = if self.required { text::width(glyphs.required) } else { 0 };
        let words = text::truncate(&self.label, room.saturating_sub(star), glyphs.ellipsis);
        let mut style = TextRole::Help.style(look).fg(t(ink));
        if self.scrub {
            style = style.add_modifier(Modifier::UNDERLINED);
        }
        buf.set_stringn(area.x, area.y, &words, room, style);
        if self.required {
            let x = area.x + text::width(&words) as u16;
            if (x as usize) < area.x as usize + room {
                let star_ink = look
                    .paint("text-field.base.rest.requiredStar", "ink")
                    .unwrap_or_else(|| look.color("critical-ink"));
                buf.set_string(x, area.y, glyphs.required, Style::new().fg(t(star_ink)));
            }
        }
    }
}
