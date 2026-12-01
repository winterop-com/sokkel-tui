//! CallStage, from sokkel-design `parts/call-stage` (preview).
//!
//! A call's picture: the call tiles ([`CallTile`]) in two columns for up to four people, three for
//! up to nine and four past that, fewer as the room narrows, on the call's dark ground, with the
//! call bar ([`CallBar`]) floating over its foot and room kept under the last row so the bar never
//! covers a name. What the app draws over the tiles and under the bar (captions, a reaction just
//! given) is its overlay. With [`CallStage::fill`] the stage fills its room and the tiles scroll
//! under the bar. The stage takes no focus and says no words; its tiles and bar keep their own.
//!
//! In cells (the spec has no `cells` note; sokkel-tui's reading, proposal c20):
//! - The stage is the container's ground (`terminal`) and ink (`terminal-foreground`) across its
//!   area, its content clipped to it. Its 12 px pad is a column across and a blank row down at
//!   regular, none at compact; its tiles are a column apart (8 px) and no row (8 px), as the camera
//!   wall's (c10, 6). A tile is [`CallTile::height`] rows for its width.
//! - The columns: two for up to four people, three for up to nine, four past that, and one fewer
//!   while a column would be narrower than the small column (`Columns` `min="sm"`, 10rem, 160 px:
//!   19 columns), down to one. The columns are equal; what does not divide is left at the end.
//! - With a bar, the 80 px under the last row is the bar's own rows at rest and its 12 px off the
//!   foot (a blank row at regular, none at compact), so the bar at rest never covers a name: a
//!   vertical length is never divided, and 80 px read as rows would not follow the bar's height.
//!   The bar stands a column in from the sides (12 px). Its tray, while open, rises a row over the
//!   tiles, as the web's does.
//! - Everything in the stage wears the dark scheme. The resolved paints of the stage and the tiles
//!   are already the call's dark ones in either scheme (they stand on `terminal`, dark in both), so
//!   the stage and its tiles take the page's look; the call bar's paints follow the page's scheme,
//!   so the app builds the bar with [`CallStage::dark`], the same look in the dark scheme.
//!   Unsettled (c20): the anatomy's dark scheme would make the stage's ground the dark scheme's
//!   `terminal` in a light page too, where the resolved paint is the light one's.
//! - `radius-surface` rounds the stage on the web; a ground with no edge has no corner in cells, so
//!   it is not drawn (c20). With fill it is square anyway.
//! - The pictures are the app's (c10, 0): a tile with video leaves its cells to the app, which
//!   draws its picture in [`CallStage::tile_areas`] before the stage; the stage leaves those cells
//!   as they are and draws the name chip over them. A tile scrolled partly out of sight is clipped
//!   to the stage.
//! - Drawing goes in the web's order: the stage (ground and tiles) as a [`Widget`], the app's
//!   overlay in [`CallStage::overlay_area`], then [`CallStage::render_bar`], the bar and its open
//!   menu over both.
//! - With fill the tiles scroll by [`CallStage::scroll`], the rows the app has moved them, up to
//!   [`CallStage::max_scroll`]. The stage has no keys (the spec's `keyboard` is empty), so how a
//!   keyboard reaches the scroll is the app's (c20).

use crate::call_bar::{CallBar, CallBarState};
use crate::call_tile::CallTile;
use crate::cells::{cols, gap_rows};
use crate::look::{Look, Rgba};
use crate::tokens::Scheme;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{StatefulWidget, Widget};

/// The narrowest a column may get before the stage drops one: sokkel-ui's small column, 160 px.
const SMALL_COLUMN_PX: f64 = 160.0;
/// The stage's pad, and the bar's distance from its sides and foot (`sizes.stage`, `sizes.bar`).
const PAD_PX: f64 = 12.0;
/// The room between columns and rows (`sizes.stage.gap`).
const GAP_PX: f64 = 8.0;

/// A call's picture: its tiles in columns on the call's ground, the call bar over its foot.
#[derive(Debug, Clone)]
pub struct CallStage<'a> {
    look: &'a Look,
    tiles: Vec<CallTile<'a>>,
    bar: Option<&'a CallBar<'a>>,
    fill: bool,
    scroll: u16,
}

impl<'a> CallStage<'a> {
    /// The stage with the people on the call (`children`), a tile each, in the order they stand.
    pub fn new(look: &'a Look, tiles: impl IntoIterator<Item = CallTile<'a>>) -> CallStage<'a> {
        CallStage {
            look,
            tiles: tiles.into_iter().collect(),
            bar: None,
            fill: false,
            scroll: 0,
        }
    }

    /// The call bar, floating over the stage's foot (`bar`). Build it with [`CallStage::dark`].
    pub fn bar(mut self, bar: &'a CallBar<'a>) -> Self {
        self.bar = Some(bar);
        self
    }

    /// Fills its room, the tiles scrolling under the bar (`fill`).
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    /// With fill, the rows the tiles have scrolled under the bar; kept to [`CallStage::max_scroll`].
    pub fn scroll(mut self, rows: u16) -> Self {
        self.scroll = rows;
        self
    }

    /// The look everything in the stage wears: `look` in the dark scheme, its density, depth and
    /// characters kept. The call bar is built with it.
    pub fn dark(look: &Look) -> Look {
        let dark = Look::new(look.theme(), Scheme::Dark).unwrap_or_else(|| look.clone());
        dark.with_density(look.density())
            .with_depth(look.depth())
            .with_charset(look.charset())
    }

    pub fn tiles(&self) -> &[CallTile<'a>] {
        &self.tiles
    }

    fn pad_x(&self) -> u16 {
        cols(PAD_PX)
    }

    fn pad_y(&self) -> u16 {
        gap_rows(self.look, PAD_PX)
    }

    fn gap_x(&self) -> u16 {
        cols(GAP_PX)
    }

    fn gap_y(&self) -> u16 {
        gap_rows(self.look, GAP_PX)
    }

    /// The columns of tiles a stage `width` wide holds: two for up to four people, three for up to
    /// nine, four past that, fewer while a column would be narrower than the small column.
    pub fn columns(&self, width: u16) -> u16 {
        let people = self.tiles.len();
        let mut n: u16 = if people <= 4 {
            2
        } else if people <= 9 {
            3
        } else {
            4
        };
        let inner = width.saturating_sub(2 * self.pad_x());
        let min = cols(SMALL_COLUMN_PX);
        while n > 1 && inner.saturating_sub(self.gap_x() * (n - 1)) / n < min {
            n -= 1;
        }
        n
    }

    /// A tile's width in a stage `width` wide.
    fn tile_width(&self, width: u16) -> u16 {
        let n = self.columns(width);
        width
            .saturating_sub(2 * self.pad_x())
            .saturating_sub(self.gap_x() * (n - 1))
            / n
    }

    /// The rows kept under the last row: the bar's at rest and its foot inset, or the pad.
    fn foot(&self) -> u16 {
        match self.bar {
            Some(bar) => bar.height(&CallBarState::default()) + self.pad_y(),
            None => self.pad_y(),
        }
    }

    /// The rows the tiles take, the pad above them and the room kept under them: the stage's
    /// height without fill, and what scrolls with it.
    pub fn height(&self, width: u16) -> u16 {
        let n = self.columns(width) as usize;
        let rows = self.tiles.len().div_ceil(n) as u16;
        let h = CallTile::height(self.tile_width(width));
        self.pad_y() + rows * h + rows.saturating_sub(1) * self.gap_y() + self.foot()
    }

    /// With fill, the most the tiles scroll in a stage at `area`.
    pub fn max_scroll(&self, area: Rect) -> u16 {
        if self.fill {
            self.height(area.width).saturating_sub(area.height)
        } else {
            0
        }
    }

    /// Each tile where it stands in a stage at `area`, before clipping: its top row (above the
    /// stage while scrolled) and its columns and rows.
    fn places(&self, area: Rect) -> Vec<(i32, Rect)> {
        let n = self.columns(area.width) as usize;
        let w = self.tile_width(area.width);
        let h = CallTile::height(w);
        let scroll = self.scroll.min(self.max_scroll(area)) as i32;
        (0..self.tiles.len())
            .map(|i| {
                let (row, col) = ((i / n) as u16, (i % n) as u16);
                let x = area.x + self.pad_x() + col * (w + self.gap_x());
                let y = area.y as i32 + (self.pad_y() + row * (h + self.gap_y())) as i32 - scroll;
                (y, Rect::new(x, 0, w, h))
            })
            .collect()
    }

    /// The part of each tile in sight in a stage at `area`, in the tiles' order: where the app
    /// draws a tile's video before the stage is drawn. Empty for a tile out of sight.
    pub fn tile_areas(&self, area: Rect) -> Vec<Rect> {
        self.places(area)
            .into_iter()
            .map(|(y, r)| visible(area, y, r))
            .collect()
    }

    /// Where the app draws its overlay, over the tiles and under the bar: the whole stage. It
    /// takes no presses.
    pub fn overlay_area(&self, area: Rect) -> Rect {
        area
    }

    /// Where the bar stands in a stage at `area`: a column in from the sides, its foot inset off
    /// the stage's foot, as tall as the bar is in `state`.
    pub fn bar_area(&self, area: Rect, state: &CallBarState) -> Option<Rect> {
        let bar = self.bar?;
        let h = bar.height(state);
        let inset = self.pad_x();
        let bottom = area.bottom().saturating_sub(self.pad_y()).max(area.y);
        let top = bottom.saturating_sub(h).max(area.y);
        let w = area.width.saturating_sub(2 * inset);
        Some(Rect::new(area.x + inset, top, w, bottom - top))
    }

    /// Draw the bar over the stage at `area`, and its open menu, kept inside the stage.
    pub fn render_bar(&self, area: Rect, buf: &mut Buffer, state: &mut CallBarState) {
        let area = area.intersection(buf.area);
        let (Some(bar), Some(r)) = (self.bar, self.bar_area(area, state)) else {
            return;
        };
        bar.render(r, buf, state);
        bar.render_menu(area, buf, state);
    }
}

/// The part of a tile whose top stands at `y` (maybe above the stage) inside `area`.
fn visible(area: Rect, y: i32, r: Rect) -> Rect {
    let top = y.max(area.y as i32);
    let bottom = (y + r.height as i32).min(area.bottom() as i32);
    if bottom <= top {
        return Rect::new(r.x, area.y, 0, 0);
    }
    Rect::new(r.x, top as u16, r.width, (bottom - top) as u16).intersection(area)
}

impl Widget for &CallStage<'_> {
    /// Draw the stage's ground and its tiles in `area`; a tile with video leaves its picture's
    /// cells to the app.
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let key = "call-stage.base.rest.container";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("terminal"));
        let ink = look
            .paint(key, "ink")
            .unwrap_or_else(|| look.color("terminal-foreground"));
        let places = self.places(area);
        let video: Vec<Rect> = places
            .iter()
            .zip(&self.tiles)
            .filter(|(_, tile)| tile.has_video())
            .map(|(&(y, r), _)| visible(area, y, r))
            .collect();
        let style = Style::new().bg(t(ground)).fg(t(ink));
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if video.iter().any(|v| v.contains((x, y).into())) {
                    continue;
                }
                buf[(x, y)].reset();
                buf[(x, y)].set_style(style);
            }
        }
        for ((y, r), tile) in places.into_iter().zip(&self.tiles) {
            let shown = visible(area, y, r);
            if shown.is_empty() {
                continue;
            }
            if shown.height == r.height && y >= 0 {
                tile.render(Rect::new(r.x, y as u16, r.width, r.height), buf);
                continue;
            }
            // Partly in sight: drawn whole aside, then the rows in sight copied in; a cell the
            // tile leaves alone (its video's) stays the app's.
            let mut aside = Buffer::empty(Rect::new(0, 0, r.width, r.height));
            tile.render(aside.area, &mut aside);
            let skip = (shown.y as i32 - y) as u16;
            for dy in 0..shown.height {
                for dx in 0..shown.width {
                    let c = &aside[(dx, skip + dy)];
                    if *c != Cell::EMPTY {
                        buf[(shown.x + dx, shown.y + dy)] = c.clone();
                    }
                }
            }
        }
    }
}
