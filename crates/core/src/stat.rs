//! Stat, from sokkel-design `parts/stat`.
//!
//! One number with what it counts, a change against an earlier period beside it inked by whether
//! the change is good, a state's dot before the label; plain, or a tile on a card of its own that
//! may be one control.
//!
//! In cells (sokkel-tui's reading, proposal c11) a plain stat is a column of rows with no blank row
//! between them (4 px): the label (the dot and a column before it), the value row (the number, then
//! the unit and the change a column apart, 8 px rounding to one; the change's arrow a column before
//! its words), the note, then the trend as a sparkline across the column (8 px above it is no row).
//! The plain number is `text.page` at 500, not bold in a cell; a tile's number and `lg` are the
//! statistic role, bold (a cell has one size, so `lg` is the tile's number). A tile is a box in the
//! surface's corners (`radius-surface`), its edge `border-strong` on `card`, padded 2 columns
//! across (16 px) and a blank row down at regular, none at compact; its label in the label role.
//! Emphasis edges the tile in the dot's own color, opaque: 55 percent is a blend no cell draws. The
//! change's arrows are `arrow-up` and `arrow-down`, since glyphs.json has no arrow up and right, and
//! `arrow-right` for a flat change ([`Direction`]); without a direction the arrow is down for a
//! change written with a leading `-` or the minus sign U+2212, else up. A
//! tile that is a control washes under the pointer (`stat.tile.hover.container`), and keyboard
//! focus draws its edge in `ring` (reverse video on the label without color). A number is never
//! cut.

use crate::cells;
use crate::dashboard::sparkline;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// plain sits in whatever holds it; tile is a card of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatVariant {
    #[default]
    Plain,
    Tile,
}

/// Which way a change goes, for its arrow (`direction`): up, down, or flat (an arrow across).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Flat,
}

impl Direction {
    /// The way a written change goes when the app gives none: down when it starts with a minus,
    /// `-` or the minus sign U+2212 a locale writes, else up.
    pub fn of(change: &str) -> Direction {
        if change.starts_with('-') || change.starts_with('\u{2212}') {
            Direction::Down
        } else {
            Direction::Up
        }
    }

    /// Its arrow: `arrow-up`, `arrow-down`, `arrow-right` when flat (the cells notes').
    pub fn arrow(self, glyphs: &crate::glyphs::Glyphs) -> &'static str {
        match self {
            Direction::Up => glyphs.arrow_up,
            Direction::Down => glyphs.arrow_down,
            Direction::Flat => glyphs.arrow_right,
        }
    }
}

/// md, or lg for the one hero figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatSize {
    #[default]
    Md,
    Lg,
}

/// A stat. Build it each frame and draw it; a tile that is a control takes Enter and a press.
#[derive(Debug, Clone)]
pub struct Stat<'a> {
    look: &'a Look,
    label: String,
    value: String,
    unit: Option<String>,
    change: Option<String>,
    direction: Option<Direction>,
    good: Option<bool>,
    note: Option<String>,
    trend: Vec<f64>,
    dot: Option<&'a str>,
    variant: StatVariant,
    size: StatSize,
    pressable: bool,
    emphasis: bool,
    focused: bool,
    hovered: bool,
    rows: u16,
}

impl<'a> Stat<'a> {
    pub fn new(look: &'a Look, label: impl Into<String>, value: impl Into<String>) -> Stat<'a> {
        Stat {
            look,
            label: label.into(),
            value: value.into(),
            unit: None,
            change: None,
            direction: None,
            good: None,
            note: None,
            trend: Vec::new(),
            dot: None,
            variant: StatVariant::Plain,
            size: StatSize::Md,
            pressable: false,
            emphasis: false,
            focused: false,
            hovered: false,
            rows: 0,
        }
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The change written for a reader (`+12%`, `-0.4s`, or as a locale writes it, `−0.4`); its
    /// arrow by [`Stat::direction`], else down for a leading minus.
    pub fn change(mut self, change: impl Into<String>) -> Self {
        self.change = Some(change.into());
        self
    }

    /// Which way the change goes, for its arrow: given where the written change does not say,
    /// such as `(3)` or a sign after the figure, and for a flat one.
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Whether the change is an improvement; neutral when not given.
    pub fn good(mut self, good: bool) -> Self {
        self.good = Some(good);
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// The trend under the number, drawn as a sparkline.
    pub fn trend(mut self, values: impl IntoIterator<Item = f64>) -> Self {
        self.trend = values.into_iter().collect();
        self
    }

    /// A color token drawn as a dot before the label, such as a status's (`status-failed`).
    pub fn dot(mut self, token: &'a str) -> Self {
        self.dot = Some(token);
        self
    }

    pub fn variant(mut self, variant: StatVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: StatSize) -> Self {
        self.size = size;
        self
    }

    /// A tile that goes to what it counts (`href` or `onSelect`): a stop.
    pub fn pressable(mut self, on: bool) -> Self {
        self.pressable = on;
        self
    }

    /// Edges the tile in its dot's color: the count that asks for work.
    pub fn emphasis(mut self, on: bool) -> Self {
        self.emphasis = on;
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

    /// A tile drawn at least `rows` tall, its edge at the foot of them: the tallest of a row of
    /// tiles, so the row's tiles are as tall as each other (a kiosk's counters).
    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = rows;
        self
    }

    fn tile(&self) -> bool {
        self.variant == StatVariant::Tile
    }

    /// Whether it takes focus: a tile that is a control.
    pub fn focusable(&self) -> bool {
        self.tile() && self.pressable
    }

    fn pad_rows(&self) -> u16 {
        cells::gap_rows(self.look, 16.0)
    }

    /// The columns inside a tile's edge and padding, or the whole width plain.
    fn inner_width(&self, width: u16) -> u16 {
        if self.tile() {
            width.saturating_sub(2 + 2 * 2)
        } else {
            width
        }
    }

    fn note_lines(&self, width: u16) -> Vec<String> {
        let w = self.inner_width(width) as usize;
        match &self.note {
            None => Vec::new(),
            Some(n) if self.tile() => text::wrap(n, w),
            Some(n) => vec![text::truncate(n, w, self.look.glyphs().ellipsis)],
        }
    }

    /// The rows it takes at `width`.
    pub fn height(&self, width: u16) -> u16 {
        let body = 2 + self.note_lines(width).len() as u16 + u16::from(!self.trend.is_empty());
        if self.tile() {
            body + 2 + 2 * self.pad_rows()
        } else {
            body
        }
    }

    /// The change's paint state: good, bad or rest.
    pub fn change_state(&self) -> &'static str {
        match self.good {
            Some(true) => "good",
            Some(false) => "bad",
            None => "rest",
        }
    }

    /// What the status line says while the tile has focus: its label and value.
    pub fn tip(&self) -> Option<String> {
        (self.focused && self.focusable()).then(|| {
            let mut s = format!("{}, {}", self.label, self.value);
            if let Some(u) = &self.unit {
                s = format!("{s} {u}");
            }
            s
        })
    }

    /// Whether a key while the tile has focus follows it.
    pub fn handle(&self, key: KeyPress) -> bool {
        self.focusable() && key.is(Key::Enter)
    }

    /// Whether a pointer event in `area` presses the tile.
    pub fn pointer(&self, area: Rect, p: Pointer) -> bool {
        self.focusable() && p.kind == PointerKind::Press && area.contains(p.at)
    }
}

impl Widget for Stat<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &Stat<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 2 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let tile = self.tile();
        let bare = look.depth() == Depth::None;
        let mut base = Style::new();
        let mut ink = look.color("foreground");
        let mut inner = area;
        if tile {
            let state = if self.hovered && self.pressable {
                "hover"
            } else {
                "rest"
            };
            let key = format!("stat.tile.{state}.container");
            let ground = look.paint(&key, "ground").unwrap_or_else(|| look.color("card"));
            ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("card-foreground"));
            let mut edge = look.paint(&key, "edge").unwrap_or_else(|| look.color("border-strong"));
            if self.emphasis
                && let Some(d) = self.dot
            {
                edge = look.color(d);
            }
            if self.focused && self.pressable {
                edge = look.color("ring");
            }
            base = base.bg(t(ground));
            let h = self.height(area.width).max(self.rows).min(area.height);
            let r = Rect::new(area.x, area.y, area.width, h);
            buf.set_style(r, base);
            let b = look.box_glyphs("radius-surface");
            let es = base.fg(t(edge));
            for x in r.x..r.right() {
                buf[(x, r.y)].set_symbol(b.across).set_style(es);
                buf[(x, r.bottom() - 1)].set_symbol(b.across).set_style(es);
            }
            for y in r.y..r.bottom() {
                buf[(r.x, y)].set_symbol(b.down).set_style(es);
                buf[(r.right() - 1, y)].set_symbol(b.down).set_style(es);
            }
            buf[(r.x, r.y)].set_symbol(b.top_start);
            buf[(r.right() - 1, r.y)].set_symbol(b.top_end);
            buf[(r.x, r.bottom() - 1)].set_symbol(b.bottom_start);
            buf[(r.right() - 1, r.bottom() - 1)].set_symbol(b.bottom_end);
            let pad = self.pad_rows();
            inner = Rect::new(
                r.x + 3,
                r.y + 1 + pad,
                self.inner_width(area.width),
                r.height.saturating_sub(2 + 2 * pad),
            );
        }
        let end = inner.right();
        let mut y = inner.y;
        if y >= inner.bottom() {
            return;
        }

        // The label, after the dot.
        let mut x = inner.x;
        if let Some(d) = self.dot {
            x = crate::chip::put(buf, x, y, end, glyphs.status_dot, base.fg(t(look.color(d)))) + 1;
        }
        let (role, label_ink) = if tile {
            (TextRole::Label, ink)
        } else {
            (
                TextRole::Body,
                look.paint("stat.base.rest.label", "ink")
                    .unwrap_or_else(|| look.color("muted-foreground")),
            )
        };
        let mut label_style = role.style(look).patch(base).fg(t(label_ink));
        if bare && self.focused && self.focusable() {
            label_style = label_style.add_modifier(Modifier::REVERSED);
        }
        let room = end.saturating_sub(x) as usize;
        crate::chip::put(
            buf,
            x,
            y,
            end,
            &text::truncate(&self.label, room, glyphs.ellipsis),
            label_style,
        );
        y += 1;
        if y >= inner.bottom() {
            return;
        }

        // The value, its unit and the change on one row; the number is never cut.
        let value_role = if tile || self.size == StatSize::Lg {
            TextRole::Statistic
        } else {
            TextRole::Body
        };
        let value_ink = look.paint("stat.base.rest.value", "ink").unwrap_or(ink);
        let value_style = value_role.style(look).patch(base).fg(t(value_ink));
        let mut x = crate::chip::put(buf, inner.x, y, area.right(), &self.value, value_style);
        let quiet = look
            .paint("stat.base.rest.unit", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        if let Some(u) = &self.unit
            && x + 1 + text::width(u) as u16 <= end
        {
            x = crate::chip::put(
                buf,
                x + 1,
                y,
                end,
                u,
                TextRole::Body.style(look).patch(base).fg(t(quiet)),
            );
        }
        if let Some(c) = &self.change {
            let arrow = self.direction.unwrap_or_else(|| Direction::of(c)).arrow(glyphs);
            let key = format!("stat.base.{}.change", self.change_state());
            let cink = look.paint(&key, "ink").unwrap_or(quiet);
            let st = TextRole::Body.style(look).patch(base).fg(t(cink));
            if x + 3 + text::width(c) as u16 <= end {
                x = crate::chip::put(buf, x + 1, y, end, arrow, st);
                crate::chip::put(buf, x + 1, y, end, c, st);
            }
        }
        y += 1;

        // The note: plain in faint on one line; in a tile in the quiet ink, wrapping.
        let note_ink = if tile {
            look.color("muted-foreground")
        } else {
            look.paint("stat.base.rest.note", "ink")
                .unwrap_or_else(|| look.color("faint"))
        };
        let note_role = if tile { TextRole::Help } else { TextRole::Body };
        for line in self.note_lines(area.width) {
            if y >= inner.bottom() {
                return;
            }
            crate::chip::put(
                buf,
                inner.x,
                y,
                end,
                &line,
                note_role.style(look).patch(base).fg(t(note_ink)),
            );
            y += 1;
        }
        if !self.trend.is_empty() && y < inner.bottom() {
            let line = sparkline(look, &self.trend, inner.width as usize);
            crate::chip::put(buf, inner.x, y, end, &line, base.fg(t(value_ink)));
        }
    }
}
