//! Slide, from sokkel-design `parts/slide` (preview), and what every slide layout shares: the
//! canvas in cells, the step a slide stands at, the header, the large type and the stage's ground.
//!
//! A slide is laid out on the deck's stage, a canvas of 1024 by 576 px (64 by 36 rem) scaled to
//! the room it has. In cells (proposal c109):
//! - The stage is a picture of a fixed shape, 16:9: `w` columns wide it is `round(w * 9 / 32)`
//!   rows (`cells.rules`), the largest that fits its room, centered ([`stage_rect`]).
//! - A slide's lengths are shares of the canvas, so they keep their share of the stage at any size
//!   ([`Canvas`]): across, `round(px * columns / 1024)` columns, at least one where the length is
//!   not 0; down, `round(px * rows / 576)` rows, at least one from 12 px (the cells rule's blank
//!   row) and none under it. The slide's 48 px padding is four columns and two rows on an 80-column
//!   stage.
//! - Text is one size. A headline (`text.display` at 700) is a bold line, wrapped over as many
//!   rows as it needs and balanced as `text-balance` is: each row as long as the fewest rows allow.
//!   A muted line (`text.page`) is plain. A figure standing alone ([`crate::StatementSlide`]'s
//!   number) is drawn three rows tall in block figures where every character has one
//!   ([`figure`]), else as a bold line.
//! - The stage wears the dark scheme in either scheme (`scheme dark`, as the call stage does):
//!   every layout draws in [`crate::CallStage::dark`] of the look it is given, on the stage's
//!   ground (`deck.base.rest.stage`).
//!
//! [`Slide`] is the free slide: a kicker and a headline at its top and the rest the app's
//! ([`Slide::body`]), for a chart or a table drawn in the stage's look ([`Slide::look`]).

use crate::call_stage::CallStage;
use crate::glyphs::Charset;
use crate::kicker::Kicker;
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The canvas a slide is laid out on, in px: 64 by 36 rem.
pub const CANVAS: (f64, f64) = (1024.0, 576.0);

/// A slide's padding on every side, in px of the canvas.
pub const SLIDE_PADDING: f64 = 48.0;

/// Where a slide stands: the step showing, counted from 0, of how many it has, and the rows the
/// stage holds at its foot (the progress line, and captions while they are on) that an overlay
/// keeps above. Outside a deck `step` is `None` and every step shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlideStep {
    pub step: Option<usize>,
    pub steps: usize,
    pub held: u16,
}

impl SlideStep {
    /// A slide outside a deck: every step shown, nothing held.
    pub const OUTSIDE: SlideStep = SlideStep {
        step: None,
        steps: 1,
        held: 0,
    };

    /// Step `step` (from 0) of a deck slide with `steps`.
    pub fn at(step: usize, steps: usize) -> SlideStep {
        SlideStep {
            step: Some(step),
            steps: steps.max(1),
            held: 0,
        }
    }

    /// The rows the stage holds at its foot.
    pub fn held(mut self, rows: u16) -> SlideStep {
        self.held = rows;
        self
    }

    /// Whether a piece that comes in at a deck slide's second step shows: from the second step of a
    /// slide of two or more, at once in a slide of one and outside a deck.
    pub fn second(self) -> bool {
        match self.step {
            Some(s) => self.steps < 2 || s >= 1,
            None => true,
        }
    }
}

impl Default for SlideStep {
    fn default() -> SlideStep {
        SlideStep::OUTSIDE
    }
}

/// What a deck draws on its stage: a slide layout, or the app's own drawing.
pub trait SlideContent {
    /// Draws the slide over `area`, the stage's canvas in cells, at `step`.
    fn draw(&self, area: Rect, buf: &mut Buffer, step: SlideStep);
}

/// The largest 16:9 stage that fits `room`, centered in it: `w` columns wide and
/// `round(w * 9 / 32)` rows tall (the picture rule of `cells.rules`).
pub fn stage_rect(room: Rect) -> Rect {
    let mut w = room.width;
    while w > 0 && crate::cells::picture_rows(w, 16.0, 9.0) > room.height {
        w -= 1;
    }
    let h = crate::cells::picture_rows(w, 16.0, 9.0).min(room.height);
    Rect::new(room.x + (room.width - w) / 2, room.y + (room.height - h) / 2, w, h)
}

/// The canvas laid on a stage in cells: a length of the 1024 by 576 px canvas in the stage's
/// columns and rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Canvas {
    pub area: Rect,
}

impl Canvas {
    pub fn new(area: Rect) -> Canvas {
        Canvas { area }
    }

    /// A length across in columns: its share of the canvas's width, at least one where it is not 0.
    pub fn across(&self, px: f64) -> u16 {
        if px <= 0.0 {
            return 0;
        }
        ((px * self.area.width as f64 / CANVAS.0).round() as u16).max(1)
    }

    /// A length down in rows: its share of the canvas's height, at least one from 12 px and none
    /// under it (the cells rule for room between pieces).
    pub fn down(&self, px: f64) -> u16 {
        if px < 12.0 {
            return 0;
        }
        ((px * self.area.height as f64 / CANVAS.1).round() as u16).max(1)
    }

    /// The slide's frame: the canvas less its padding on every side.
    pub fn frame(&self) -> Rect {
        let (x, y) = (self.across(SLIDE_PADDING), self.down(SLIDE_PADDING));
        let a = self.area;
        Rect::new(
            a.x + x.min(a.width / 2),
            a.y + y.min(a.height / 2),
            a.width.saturating_sub(2 * x),
            a.height.saturating_sub(2 * y),
        )
    }

    /// A share of the width, in whole columns (`max-w-4/5`).
    pub fn share(&self, room: u16, share: f64) -> u16 {
        ((room as f64 * share).floor() as u16).max(1)
    }
}

/// The look a slide is drawn in: `look` in the dark scheme, as the stage wears it.
pub fn stage_look(look: &Look) -> Look {
    if look.is_dark_part() {
        look.clone()
    } else {
        CallStage::dark(look)
    }
}

/// An opaque paint's field, in the look's depth.
pub(crate) fn paint(look: &Look, key: &str, field: &str) -> ratatui::style::Color {
    look.terminal(look.paint(key, field).unwrap_or(Rgba(0, 0, 0, 255)))
}

/// Lays the stage's ground and ink over `area` (`deck.base.rest.stage`), clearing what was there.
pub(crate) fn lay_ground(look: &Look, area: Rect, buf: &mut Buffer) {
    let style =
        Style::new()
            .bg(paint(look, "deck.base.rest.stage", "ground"))
            .fg(paint(look, "deck.base.rest.stage", "ink"));
    let area = area.intersection(buf.area);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(c) = buf.cell_mut((x, y)) {
                c.reset();
            }
            if let Some(c) = buf.cell_mut((x, y)) {
                c.set_symbol(" ").set_style(style);
            }
        }
    }
}

/// `s` wrapped to at most `max` columns and balanced as `text-balance` balances it: as many rows
/// as `max` needs, each as short as that many rows allow.
pub fn balanced(s: &str, max: u16) -> Vec<String> {
    let max = max.max(1) as usize;
    let lines = text::wrap(s, max);
    if lines.len() < 2 {
        return lines;
    }
    let (mut lo, mut hi) = (1, max);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if text::wrap(s, mid).len() <= lines.len() {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    text::wrap(s, lo)
}

/// Where a line goes across its room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    Start,
    Center,
}

/// Draws `lines` from row `y` in `room` (its columns), each placed by `align`, kept above
/// `bottom`: the rows drawn.
pub(crate) fn put_lines(
    buf: &mut Buffer,
    room: Rect,
    y: u16,
    lines: &[String],
    style: Style,
    align: Align,
    bottom: u16,
) -> u16 {
    let mut drawn = 0;
    for (k, line) in lines.iter().enumerate() {
        let row = y + k as u16;
        if row >= bottom || row >= buf.area.bottom() {
            break;
        }
        let w = text::width(line) as u16;
        let x = match align {
            Align::Start => room.x,
            Align::Center => room.x + room.width.saturating_sub(w) / 2,
        };
        buf.set_stringn(x, row, line, room.width as usize, style);
        drawn += 1;
    }
    drawn
}

/// A headline's style: a bold line (the cell form of `text.display` at 700) in `key`'s ink.
pub(crate) fn headline_style(look: &Look, key: &str) -> Style {
    TextRole::PageTitle.style(look).fg(paint(look, key, "ink"))
}

/// A muted line's style (`text.page`, plain) in `key`'s ink.
pub(crate) fn muted_style(look: &Look, key: &str) -> Style {
    TextRole::Page.style(look).fg(paint(look, key, "ink"))
}

/// A slide's header, as the free slide, the steps slide and the comparison slide draw it: the
/// kicker over the headline, 8 px apart (no row): the rows it takes in `frame`'s width.
pub(crate) fn header_rows(kicker: Option<&str>, headline: Option<&str>, width: u16) -> u16 {
    kicker.map_or(0, |_| 1) + headline.map_or(0, |h| balanced(h, width).len() as u16)
}

/// Draws a slide's header at the top of `frame`: the rows it took.
pub(crate) fn draw_header(
    look: &Look,
    frame: Rect,
    buf: &mut Buffer,
    kicker: Option<&str>,
    headline: Option<&str>,
) -> u16 {
    let mut y = frame.y;
    if let Some(k) = kicker {
        Kicker::new(look, k).render(Rect::new(frame.x, y, frame.width, 1), buf);
        y += 1;
    }
    if let Some(h) = headline {
        let lines = balanced(h, frame.width);
        y += put_lines(
            buf,
            frame,
            y,
            &lines,
            headline_style(look, "slide.base.rest.headline"),
            Align::Start,
            frame.bottom(),
        );
    }
    y - frame.y
}

/// The block figures a figure standing alone is drawn in: each character three rows tall and
/// three columns wide, of glyphs.json's half blocks (`▀`, `▄`, `█`), a column apart. Digits, the
/// decimal point and comma, `%`, `+`, `-`, `:`, `/` and a space have one; a figure with any other
/// character, or in ASCII, has no block form. sokkel-tui's own until glyphs.json holds it
/// (proposal c109).
pub mod figure {
    use crate::glyphs::Charset;
    use crate::text;

    /// The rows a figure in block figures takes.
    pub const ROWS: u16 = 3;

    /// A character's five rows of three dots, top first, bit 2 the leftmost.
    fn dots(c: char) -> Option<[u8; 5]> {
        Some(match c {
            '0' => [7, 5, 5, 5, 7],
            '1' => [2, 6, 2, 2, 7],
            '2' => [7, 1, 7, 4, 7],
            '3' => [7, 1, 7, 1, 7],
            '4' => [5, 5, 7, 1, 1],
            '5' => [7, 4, 7, 1, 7],
            '6' => [7, 4, 7, 5, 7],
            '7' => [7, 1, 1, 1, 1],
            '8' => [7, 5, 7, 5, 7],
            '9' => [7, 5, 7, 1, 7],
            '.' => [0, 0, 0, 0, 2],
            ',' => [0, 0, 0, 2, 4],
            '%' => [5, 1, 2, 4, 5],
            '+' => [0, 2, 7, 2, 0],
            '-' => [0, 0, 7, 0, 0],
            ':' => [0, 2, 0, 2, 0],
            '/' => [1, 1, 2, 4, 4],
            ' ' => [0, 0, 0, 0, 0],
            _ => return None,
        })
    }

    /// `words` in block figures, three rows, or `None` where a character has none or the
    /// character set is ASCII.
    pub fn rows(words: &str, charset: Charset) -> Option<[String; 3]> {
        if charset == Charset::Ascii || words.is_empty() {
            return None;
        }
        let glyphs: Vec<[u8; 5]> = words.chars().map(dots).collect::<Option<_>>()?;
        let mut out: [String; 3] = Default::default();
        for (k, g) in glyphs.iter().enumerate() {
            for (r, row) in out.iter_mut().enumerate() {
                if k > 0 {
                    row.push(' ');
                }
                let top = g[2 * r];
                let bottom = if 2 * r + 1 < 5 { g[2 * r + 1] } else { 0 };
                for bit in [4u8, 2, 1] {
                    row.push(match (top & bit != 0, bottom & bit != 0) {
                        (true, true) => '█',
                        (true, false) => '▀',
                        (false, true) => '▄',
                        (false, false) => ' ',
                    });
                }
            }
        }
        Some(out)
    }

    /// The columns `words` takes in block figures.
    pub fn width(words: &str) -> u16 {
        let n = text::width(words) as u16;
        if n == 0 { 0 } else { n * 4 - 1 }
    }
}

/// What the app draws in a free slide's body: its cells and the deck's step.
pub type SlideBody = dyn Fn(Rect, &mut Buffer, SlideStep);

/// A free slide: an optional kicker and headline at its top, and the rest of the stage the app's,
/// for a chart, a table or a drawing of its own ([`Slide::body`]).
pub struct Slide<'a> {
    look: Look,
    kicker: Option<String>,
    headline: Option<String>,
    body: Option<&'a SlideBody>,
}

impl<'a> Slide<'a> {
    /// A slide drawn in `look` in the dark scheme, as the stage wears it.
    pub fn new(look: &Look) -> Slide<'a> {
        Slide {
            look: stage_look(look),
            kicker: None,
            headline: None,
            body: None,
        }
    }

    /// The small line over the headline, in capitals in the accent.
    pub fn kicker(mut self, words: impl Into<String>) -> Self {
        self.kicker = Some(words.into());
        self
    }

    /// The slide's large line.
    pub fn headline(mut self, words: impl Into<String>) -> Self {
        self.headline = Some(words.into());
        self
    }

    /// What fills the slide under its header (`children`): drawn into [`Slide::body`] at each
    /// frame, in [`Slide::look`].
    pub fn content(mut self, draw: &'a SlideBody) -> Self {
        self.body = Some(draw);
        self
    }

    /// The look the stage wears, for what the app draws in the body.
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// The cells under the header the app's content fills, on a stage at `area`: the frame less
    /// the header and 32 px under it.
    pub fn body(&self, area: Rect) -> Rect {
        let canvas = Canvas::new(area);
        let frame = canvas.frame();
        let head = header_rows(self.kicker.as_deref(), self.headline.as_deref(), frame.width);
        let gap = if head > 0 { canvas.down(32.0) } else { 0 };
        let top = (head + gap).min(frame.height);
        Rect::new(frame.x, frame.y + top, frame.width, frame.height - top)
    }
}

impl SlideContent for Slide<'_> {
    fn draw(&self, area: Rect, buf: &mut Buffer, step: SlideStep) {
        let area = area.intersection(buf.area);
        lay_ground(&self.look, area, buf);
        let frame = Canvas::new(area).frame();
        draw_header(&self.look, frame, buf, self.kicker.as_deref(), self.headline.as_deref());
        if let Some(body) = self.body {
            body(self.body(area), buf, step);
        }
    }
}

impl Widget for &Slide<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf, SlideStep::OUTSIDE);
    }
}

/// Whether a look draws in Unicode, for a block glyph.
pub(crate) fn unicode(look: &Look) -> bool {
    look.charset() == Charset::Unicode
}
