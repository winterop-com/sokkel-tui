//! Unfoldable, from sokkel-design `parts/unfoldable`.
//!
//! A heading that opens what is under it. The whole heading row is the control; a line under it can
//! say what is folded away while shut, facts can stand at its end, and a row with nothing to unfold
//! is static, lined up with the rest. Held open while forced.
//!
//! In cells (sokkel-tui's reading, proposal c11) the row is one row padded a column at each end (4
//! px rounds to one; the web's row reaches 4 px past the column, so in cells the pad columns are
//! the row's own): `chevron-right` while shut, `chevron-down` while open, in `muted-foreground`
//! (`faint` while forced; a static row keeps the column empty), a column, then the heading in the
//! body role (`text.sm` at 450 is not bold in a cell), cut with an ellipsis; the aside at the row's
//! end in `muted-foreground`, a column at least from the heading (8 px). The summary and the
//! content start at `layout.indent`, 22 px, three columns: under the heading's start. No blank row
//! between the row and what is under it (8 px, and the summary's 6 px up into it). The pointer over
//! the row washes it (`unfoldable.base.hover.row`); keyboard focus is the ring inside the row's
//! edge, `focus-ring-start` and `focus-ring-end` in its pad columns, as the web draws it inset;
//! without color, the heading in reverse video. What it holds is the app's: the part says how many
//! rows to keep ([`Unfoldable::content_rows`]) and where ([`Unfoldable::content_area`]).

use crate::chip::put;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The summary's and the content's start: `layout.indent`, 22 px.
pub const INDENT: u16 = 3;

/// An unfoldable. Build it each frame with whether it is open, draw it, and hand it keys and
/// presses: they give the open state the reader asked for.
#[derive(Debug, Clone)]
pub struct Unfoldable<'a> {
    look: &'a Look,
    heading: String,
    aside: Option<String>,
    mark: Option<(&'a str, Rgba)>,
    summary: Option<String>,
    open: bool,
    forced: bool,
    wrap_summary: bool,
    foldable: bool,
    content_rows: u16,
    focused: bool,
    hovered: bool,
    surface: Option<&'a str>,
}

impl<'a> Unfoldable<'a> {
    pub fn new(look: &'a Look, heading: impl Into<String>) -> Unfoldable<'a> {
        Unfoldable {
            look,
            heading: heading.into(),
            aside: None,
            mark: None,
            summary: None,
            open: false,
            forced: false,
            wrap_summary: false,
            foldable: true,
            content_rows: 0,
            focused: false,
            hovered: false,
            surface: None,
        }
    }

    pub fn aside(mut self, aside: impl Into<String>) -> Self {
        self.aside = Some(aside.into());
        self
    }

    /// A mark before the heading, a glyph in an opaque color (a service notice's kind dot), a
    /// column from it.
    pub fn mark(mut self, glyph: &'a str, color: Rgba) -> Self {
        self.mark = Some((glyph, color));
        self
    }

    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Held open whatever the reader chose: the row static meanwhile.
    pub fn forced(mut self, forced: bool) -> Self {
        self.forced = forced;
        self
    }

    pub fn wrap_summary(mut self, on: bool) -> Self {
        self.wrap_summary = on;
        self
    }

    /// The rows what it holds takes while open. A row with nothing to unfold is [`Unfoldable::fixed`].
    pub fn content_rows(mut self, rows: u16) -> Self {
        self.content_rows = rows;
        self
    }

    /// A static row: nothing to unfold, no chevron and no stop, its heading where the others' stand.
    pub fn fixed(mut self) -> Self {
        self.foldable = false;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// The surface it stands on, other than the page (`card`, `popover`, `sidebar`).
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    /// Whether what it holds shows: open, or forced.
    pub fn is_open(&self) -> bool {
        self.foldable && (self.open || self.forced)
    }

    /// Whether the row is a stop: it unfolds and is not forced.
    pub fn focusable(&self) -> bool {
        self.foldable && !self.forced
    }

    fn summary_lines(&self, width: u16) -> Vec<String> {
        let w = width.saturating_sub(INDENT + 1) as usize;
        match &self.summary {
            Some(s) if !self.is_open() => {
                if self.wrap_summary {
                    text::wrap(s, w)
                } else {
                    vec![text::truncate(s, w, self.look.glyphs().ellipsis)]
                }
            }
            _ => Vec::new(),
        }
    }

    /// The rows it takes at `width`: the row, then the summary or what it holds.
    pub fn height(&self, width: u16) -> u16 {
        1 + if self.is_open() {
            self.content_rows
        } else {
            self.summary_lines(width).len() as u16
        }
    }

    /// Where what it holds goes while open, in its `area`.
    pub fn content_area(&self, area: Rect) -> Option<Rect> {
        (self.is_open() && self.content_rows > 0 && area.height > 1).then(|| {
            Rect::new(
                area.x + INDENT,
                area.y + 1,
                area.width.saturating_sub(INDENT),
                self.content_rows.min(area.height - 1),
            )
        })
    }

    /// The heading row in `area`.
    pub fn row_area(&self, area: Rect) -> Rect {
        Rect::new(area.x, area.y, area.width, area.height.min(1))
    }

    /// A key while the row has focus: the open state asked for.
    pub fn handle(&self, key: KeyPress) -> Option<bool> {
        let press = key.is(Key::Enter) || key.is(Key::Char(' '));
        (self.focusable() && press).then_some(!self.open)
    }

    /// A pointer event in `area`: a press on the row gives the open state asked for.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<bool> {
        (self.focusable() && p.kind == PointerKind::Press && self.row_area(area).contains(p.at)).then_some(!self.open)
    }

    /// What the status line says while the row has focus.
    pub fn tip(&self) -> Option<String> {
        (self.focused && self.focusable()).then(|| self.heading.clone())
    }
}

impl Widget for Unfoldable<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &Unfoldable<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < INDENT + 2 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let row = self.row_area(area);
        let mut base = Style::new();
        if self.hovered && self.focusable() {
            let key = "unfoldable.base.hover.row";
            let g = match self.surface {
                Some(s) => look.paint_on(key, "ground", s),
                None => look.paint(key, "ground"),
            };
            if let Some(g) = g {
                base = base.bg(t(g));
                buf.set_style(row, base);
            }
        }
        let y = row.y;
        let quiet = look
            .paint("unfoldable.base.rest.chevron", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        if self.foldable {
            let (g, ink) = if self.forced {
                (
                    glyphs.chevron_down,
                    look.paint("unfoldable.base.forced.chevron", "ink")
                        .unwrap_or_else(|| look.color("faint")),
                )
            } else if self.open {
                (glyphs.chevron_down, quiet)
            } else {
                (glyphs.chevron, quiet)
            };
            put(buf, row.x + 1, y, row.right(), g, base.fg(t(ink)));
        }
        let end = row.right() - 1;
        let aside_ink = look
            .paint("unfoldable.base.rest.aside", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let aside_w = self.aside.as_ref().map_or(0, |a| text::width(a) as u16);
        let mut heading_x = row.x + INDENT;
        if let Some((g, c)) = self.mark {
            heading_x = put(buf, heading_x, y, end, g, base.fg(t(c))) + 1;
        }
        let mut heading_end = end;
        if let Some(a) = &self.aside
            && heading_x + aside_w + 2 <= end
        {
            let ax = end - aside_w;
            put(
                buf,
                ax,
                y,
                end,
                a,
                TextRole::Body.style(look).patch(base).fg(t(aside_ink)),
            );
            heading_end = ax - 1;
        }
        let mut hs = TextRole::Body.style(look).patch(base).fg(t(look.color("foreground")));
        if bare && self.focused && self.focusable() {
            hs = hs.add_modifier(Modifier::REVERSED);
        }
        let room = heading_end.saturating_sub(heading_x) as usize;
        put(
            buf,
            heading_x,
            y,
            heading_end,
            &text::truncate(&self.heading, room, glyphs.ellipsis),
            hs,
        );
        if self.focused && self.focusable() && !bare {
            let ring = look
                .ring("unfoldable.base.focus.row", "ring")
                .unwrap_or_else(|| look.color("ring"));
            buf[(row.x, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            buf[(end, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
        }

        // The summary while shut, under the heading's start.
        let ink = look
            .paint("unfoldable.base.rest.summary", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let st = TextRole::Body.style(look).fg(t(ink));
        for (k, line) in self.summary_lines(area.width).iter().enumerate() {
            let ly = y + 1 + k as u16;
            if ly >= area.bottom() {
                break;
            }
            put(buf, row.x + INDENT, ly, area.right(), line, st);
        }
    }
}
