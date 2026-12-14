//! SwatchPicker, from sokkel-design `parts/swatch-picker`.
//!
//! One of a few pictures to choose, such as a sky, a basemap or a backdrop: a tile each, its
//! picture over its name, as many to a row as the room holds, the chosen one ringed in primary. A
//! radio group: the arrow keys move between the tiles and choose, and Tab enters at the chosen one.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c50):
//!
//! - **The grid.** As many tiles to a row as fit at the size's least width (`sm` 64, `md` 88, `lg`
//!   128 px: 8, 10 and 15 columns), a column apart (6 px), the row's rest shared evenly, the first
//!   tiles taking a column more where it does not divide. Rows of tiles stacked with no blank row
//!   (6 px).
//! - **A tile.** A column of padding at each side (4 px), no padding row (4 px). The picture's
//!   ring is a box round it in the box glyphs (`radius-mini` is above 0: rounded corners), in the
//!   image's rest ring (`foreground/15`, its flat form); chosen, the heavy box in `primary` (its
//!   2 px). Then the name on the next row (the 4 px between them is no row), cut with the
//!   ellipsis, in `muted-foreground`, chosen in `foreground` (500 is not bold in a cell; without
//!   color the chosen name is bold, since a box's weight is all that marks it in ASCII).
//! - **The picture.** A picture has no cell form (the cells rule on pictures): the picker leaves
//!   the box's inside to the app ([`SwatchPicker::pictures`]), 4 by 3 by the cell's shape
//!   (`round(w * 3 / 8)` rows for `w` columns), `terminal`'s ground until the app draws it.
//! - **Hover.** The tile's hover paint's flat ground under its cells, the picture's aside.
//! - **Focus.** `focus-ring-start` and `focus-ring-end` in `ring` in the column beside each side
//!   of the tile, on each of its rows (the gap between tiles holds them); without color the name
//!   in reverse video.
//! - **Disabled.** A cell has no opacity: the names and the rings in `faint`, and no press.

use crate::cells::{self, picture_rows};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// One picture to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swatch {
    pub value: String,
    pub label: String,
}

impl Swatch {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Swatch {
        Swatch {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// How wide a tile is at least.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwatchSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl SwatchSize {
    /// The least width in columns: 64, 88 or 128 px.
    pub fn cols(self) -> u16 {
        cells::cols(match self {
            SwatchSize::Sm => 64.0,
            SwatchSize::Md => 88.0,
            SwatchSize::Lg => 128.0,
        })
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwatchEvent {
    Ignored,
    Hovered,
    /// Focus came to the group by a press.
    Focused,
    /// The picture at this place is chosen (`onValueChange`).
    Choose(usize),
}

/// The focus and the pointer: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct SwatchState {
    /// Keyboard focus is on the group: on the chosen tile, or the first when none is.
    pub focused: bool,
    pub hover: Option<usize>,
    tiles: Vec<Rect>,
}

impl SwatchState {
    pub fn new() -> SwatchState {
        SwatchState::default()
    }

    pub fn focused(mut self, on: bool) -> SwatchState {
        self.focused = on;
        self
    }

    pub fn hovered(mut self, k: Option<usize>) -> SwatchState {
        self.hover = k;
        self
    }
}

/// A swatch picker. Build it each frame with the chosen value; draw it with its [`SwatchState`],
/// then the pictures in [`SwatchPicker::pictures`].
#[derive(Debug, Clone)]
pub struct SwatchPicker<'a> {
    look: &'a Look,
    options: Vec<Swatch>,
    chosen: Option<usize>,
    size: SwatchSize,
    label: String,
    disabled: bool,
}

impl<'a> SwatchPicker<'a> {
    pub fn new(look: &'a Look, options: impl IntoIterator<Item = Swatch>) -> SwatchPicker<'a> {
        SwatchPicker {
            look,
            options: options.into_iter().collect(),
            chosen: None,
            size: SwatchSize::Md,
            label: String::new(),
            disabled: false,
        }
    }

    /// The chosen picture, by its value.
    pub fn value(mut self, value: Option<&str>) -> Self {
        self.chosen = value.and_then(|v| self.options.iter().position(|o| o.value == v));
        self
    }

    pub fn size(mut self, size: SwatchSize) -> Self {
        self.size = size;
        self
    }

    /// What the choice is called: the status line says it with the focused picture's name.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = words.into();
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn options(&self) -> &[Swatch] {
        &self.options
    }

    /// The chosen picture, by its place.
    pub fn chosen(&self) -> Option<usize> {
        self.chosen
    }

    /// The tile keyboard focus stands on: the chosen one, else the first.
    pub fn focus_tile(&self) -> usize {
        self.chosen.unwrap_or(0)
    }

    /// How many tiles a row holds at `width` columns: as many as fit at the least width, a row
    /// with fewer pictures keeping its empty places (CSS's `auto-fill`).
    pub fn columns(&self, width: u16) -> u16 {
        let min = self.size.cols();
        ((width + 1) / (min + 1)).max(1)
    }

    /// The rows the picture takes in a tile `w` columns wide.
    fn picture_h(w: u16) -> u16 {
        picture_rows(w.saturating_sub(4), 4.0, 3.0).max(1)
    }

    /// Each tile's place in `area`.
    pub fn layout(&self, area: Rect) -> Vec<Rect> {
        let n = self.columns(area.width);
        let room = area.width.saturating_sub(n - 1);
        let (base, extra) = (room / n, room % n);
        let widths: Vec<u16> = (0..n).map(|c| base + u16::from(c < extra)).collect();
        // Every tile in a row as tall as the widest's: the rows share one height.
        let h = Self::picture_h(widths[0]) + 3;
        (0..self.options.len())
            .map(|k| {
                let (row, col) = (k as u16 / n, k as u16 % n);
                let x = area.x + widths[..col as usize].iter().map(|w| w + 1).sum::<u16>();
                Rect::new(x, area.y + row * h, widths[col as usize], h)
            })
            .collect()
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        self.layout(Rect::new(0, 0, width, u16::MAX / 2))
            .last()
            .map_or(0, |r| r.bottom())
    }

    /// Each picture's cells in a picker drawn at `area`, by its place: the app's to draw.
    pub fn pictures(&self, area: Rect) -> Vec<(usize, Rect)> {
        self.layout(area)
            .into_iter()
            .enumerate()
            .map(|(k, r)| (k, Self::picture_of(r)))
            .collect()
    }

    fn picture_of(tile: Rect) -> Rect {
        Rect::new(
            tile.x + 2,
            tile.y + 1,
            tile.width.saturating_sub(4),
            Self::picture_h(tile.width),
        )
    }

    /// What the status line says while the group has focus: its label and the focused picture.
    pub fn tip(&self, state: &SwatchState) -> Option<String> {
        if !state.focused || self.options.is_empty() {
            return None;
        }
        let name = &self.options[self.focus_tile()].label;
        Some(if self.label.is_empty() {
            name.clone()
        } else {
            format!("{}: {name}", self.label)
        })
    }

    /// Answer a key while the group has focus: Right and Down choose the next picture, Left and Up
    /// the one before, wrapping.
    pub fn handle(&self, state: &mut SwatchState, key: KeyPress) -> SwatchEvent {
        let n = self.options.len();
        if !state.focused || self.disabled || n == 0 || key.alt || key.ctrl {
            return SwatchEvent::Ignored;
        }
        let at = self.focus_tile();
        match key.key {
            Key::Right | Key::Down => SwatchEvent::Choose((at + 1) % n),
            Key::Left | Key::Up => SwatchEvent::Choose((at + n - 1) % n),
            // Space chooses the focused tile, as a radio's does.
            Key::Char(' ') if self.chosen.is_none() => SwatchEvent::Choose(at),
            _ => SwatchEvent::Ignored,
        }
    }

    /// A pointer event on the picker drawn last frame: a press on a tile chooses it.
    pub fn pointer(&self, state: &mut SwatchState, p: Pointer) -> SwatchEvent {
        let under = state.tiles.iter().position(|r| r.contains(p.at));
        match p.kind {
            PointerKind::Move if under != state.hover && !self.disabled => {
                state.hover = under;
                SwatchEvent::Hovered
            }
            PointerKind::Press if !self.disabled => match under {
                Some(k) => {
                    state.focused = true;
                    SwatchEvent::Choose(k)
                }
                None => SwatchEvent::Ignored,
            },
            _ => SwatchEvent::Ignored,
        }
    }
}

impl StatefulWidget for &SwatchPicker<'_> {
    type State = SwatchState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut SwatchState) {
        let area = area.intersection(buf.area);
        state.tiles.clear();
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let faint = look.color("faint");
        let ring = look
            .ring("swatch-picker.base.focus.tile", "ring")
            .unwrap_or_else(|| look.color("ring"));
        let terminal = look.token("terminal");
        for (k, r) in self.layout(area).into_iter().enumerate() {
            let r = r.intersection(area);
            if r.height < 3 || r.width < 5 {
                continue;
            }
            state.tiles.push(r);
            let on = self.chosen == Some(k);
            let hovered = state.hover == Some(k) && !self.disabled;
            if hovered && let Some(g) = look.paint("swatch-picker.base.hover.tile", "ground") {
                buf.set_style(r, Style::new().bg(t(g)));
            }
            let pic = SwatchPicker::picture_of(r);
            // The picture's ring: a box round the picture, heavy and in primary once chosen.
            let (boxes, edge) = if on {
                (
                    &glyphs.box_heavy,
                    look.ring("swatch-picker.base.chosen.image", "ring")
                        .unwrap_or_else(|| look.color("primary")),
                )
            } else {
                (
                    look.box_glyphs("radius-mini"),
                    look.ring("swatch-picker.base.rest.image", "ring")
                        .unwrap_or_else(|| look.color("border")),
                )
            };
            let edge = if self.disabled { faint } else { edge };
            let es = Style::new().fg(t(edge));
            let (x0, x1) = (r.x + 1, r.right() - 2);
            let (y0, y1) = (r.y, (pic.bottom()).min(r.bottom() - 1));
            for x in x0..=x1 {
                let (top, bottom) = if x == x0 {
                    (boxes.top_start, boxes.bottom_start)
                } else if x == x1 {
                    (boxes.top_end, boxes.bottom_end)
                } else {
                    (boxes.across, boxes.across)
                };
                buf[(x, y0)].set_symbol(top).set_style(es);
                buf[(x, y1)].set_symbol(bottom).set_style(es);
            }
            for y in y0 + 1..y1 {
                buf[(x0, y)].set_symbol(boxes.down).set_style(es);
                buf[(x1, y)].set_symbol(boxes.down).set_style(es);
            }
            // The picture's cells: the app's, terminal's ground until it draws them.
            let pic = pic.intersection(area);
            for y in pic.top()..pic.bottom() {
                for x in pic.left()..pic.right() {
                    buf[(x, y)].set_symbol(" ").set_bg(terminal);
                }
            }
            // The name.
            let ny = y1 + 1;
            if ny < r.bottom() {
                let key = if on { "chosen" } else { "rest" };
                let ink = if self.disabled {
                    faint
                } else {
                    look.paint(&format!("swatch-picker.base.{key}.tile"), "ink")
                        .unwrap_or_else(|| look.color("muted-foreground"))
                };
                let mut style = TextRole::Help.style(look).fg(t(ink));
                if on && bare {
                    style = style.add_modifier(Modifier::BOLD);
                }
                let room = r.width.saturating_sub(2) as usize;
                let name = text::truncate(&self.options[k].label, room, glyphs.ellipsis);
                buf.set_stringn(r.x + 1, ny, &name, room, style);
                if state.focused && !self.disabled && k == self.focus_tile() {
                    if bare {
                        for x in r.x + 1..r.right() - 1 {
                            buf[(x, ny)].modifier.insert(Modifier::REVERSED);
                        }
                    } else {
                        let rs = Style::new().fg(t(ring));
                        for y in r.top()..r.bottom() {
                            if r.x > buf.area.x {
                                buf[(r.x - 1, y)].set_symbol(glyphs.ring_start).set_style(rs);
                            }
                            if r.right() < buf.area.right() {
                                buf[(r.right(), y)].set_symbol(glyphs.ring_end).set_style(rs);
                            }
                        }
                    }
                }
            }
        }
    }
}
