//! CallStage, from sokkel-design `parts/call-stage` (preview).
//!
//! A call's picture: the call tiles ([`CallTile`]) in two columns for up to four people, three for
//! up to nine and four past that, fewer as the room narrows, on the call's dark ground, with the
//! call bar ([`CallBar`]) floating over its foot and the bar's height kept under the last row so the
//! bar never covers a name. What the app draws over the tiles and under the bar (captions, a
//! reaction just given) is its overlay. With [`CallStage::fill`] the stage fills its room, the
//! tiles scroll under the bar, and the stage takes focus to scroll them.
//!
//! In cells (the spec's `cells` note, and sokkel-tui's reading where it says nothing, proposals
//! c20 and c21):
//! - The stage wears the dark scheme in either scheme (`scheme dark`): its paints, its tiles' and
//!   its bar's are the dark scheme's under both. The stage keeps the page's look in the dark scheme
//!   ([`CallStage::dark`], [`CallStage::look`]) and draws its ground, its tiles and its bar in it,
//!   whatever look the app built them with; the app draws its overlay and its videos in
//!   [`CallStage::look`] too. In sixteen colors `terminal` is ansi-black and `terminal-foreground`
//!   ansi-white (`colorDepth.ansi16`), taken by name, so the stage stays dark in a light terminal;
//!   and every paint inside it that the map leaves to the terminal's `default` (the bar's
//!   `popover`, its buttons' inks) takes ansi-black for a ground and ansi-white for an ink, so the
//!   bar stays dark too (`colorDepth.ansi16.darkScheme`, 0.38.4; [`Look::wearing_dark`]).
//! - The stage is the container's ground (`terminal`) and ink (`terminal-foreground`) across its
//!   area, its content clipped to it. Its side padding is a column (`cells.padX`), the tiles a
//!   column apart (`cells.gap`); down, its 12 px pad is a blank row at regular and none at compact,
//!   and the tiles' 8 px no row. A tile is [`CallTile::height`] rows for its width.
//! - The columns: two for up to four people, three for up to nine, four past that, and one fewer
//!   while a column would be narrower than the column's least width (`sizes.column.width`, 160 px:
//!   19 columns), down to one. The columns are equal; what does not divide is left at the end.
//! - With a bar it stands on the stage's last row, a column in from the sides, and the tiles keep
//!   one blank row and the bar's own rows at rest under their last row (`cells` note), so the bar
//!   at rest never covers a name; while a filled stage scrolls the bar stays on its last row. Its
//!   tray, while open, rises a row over the tiles, as the web's does.
//! - Its corners are square: a cell grid rounds only an edge, and the stage draws none.
//! - Keyboard focus on a filled stage ([`CallStage::focused`]) is its inset ring: a box in the
//!   focus ring's color (`call-stage.base.focus.container`) round the stage's outermost cells, over
//!   the pad, the bar drawn over its last row, its tiles scrolling inside the box (the cells rule
//!   for an inset ring). Its name ([`CallStageWords::label`]) is the status
//!   line's tip ([`CallStage::tip`]).
//! - The pictures are the app's (c10, 0): a tile with video leaves its cells to the app, which
//!   draws its picture in [`CallStage::tile_areas`] before the stage; the stage leaves those cells
//!   as they are and draws the name chip over them. A tile scrolled partly out of sight is clipped
//!   to the stage.
//! - Drawing goes in the web's order: the stage (ground and tiles) as a [`Widget`], the app's
//!   overlay in [`CallStage::overlay_area`], then [`CallStage::render_bar`], the bar and its open
//!   menu over both.
//!
//! Keys (the spec's `keyboard`, a filled stage with focus; [`CallStage::handle`]): Up and Down
//! scroll a row (a line), Page Up, Page Down and Space a view's worth, Home and End to the first or
//! the last row. Tab reaches the stage before its tiles' and the bar's controls; the order of stops
//! is the app's, and [`CallStage::focusable`] says whether the stage is one.

use crate::call_bar::{CallBar, CallBarState};
use crate::call_tile::CallTile;
use crate::cells::{cols, gap_rows};
use crate::keys::{Key, KeyPress};
use crate::look::{Depth, Look, Rgba};
use crate::tokens::Scheme;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, StatefulWidget, Widget};

/// A column's least width before the stage drops one (`sizes.column.width`).
const COLUMN_PX: f64 = 160.0;
/// The stage's side padding and its tiles' gap across, in columns (`cells.padX`, `cells.gap`).
const PAD_COLS: u16 = 1;
const GAP_COLS: u16 = 1;
/// The stage's pad down (`sizes.stage.padY`).
const PAD_PX: f64 = 12.0;
/// The room between rows of tiles (`sizes.stage.gap`).
const GAP_PX: f64 = 8.0;

/// The stage's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallStageWords {
    /// The filled stage's name, said when it takes focus to scroll its tiles (`callStage.label`).
    pub label: String,
}

impl Default for CallStageWords {
    fn default() -> CallStageWords {
        CallStageWords {
            label: "People on the call".into(),
        }
    }
}

/// A call's picture: its tiles in columns on the call's ground, the call bar over its foot.
#[derive(Debug, Clone)]
pub struct CallStage<'a> {
    /// The page's look in the dark scheme, which everything in the stage wears.
    dark: Look,
    tiles: Vec<CallTile<'a>>,
    bar: Option<&'a CallBar<'a>>,
    fill: bool,
    scroll: u16,
    focused: bool,
    words: CallStageWords,
}

impl<'a> CallStage<'a> {
    /// The stage with the people on the call (`children`), a tile each, in the order they stand.
    /// `look` is the page's; the stage wears it in the dark scheme.
    pub fn new(look: &Look, tiles: impl IntoIterator<Item = CallTile<'a>>) -> CallStage<'a> {
        CallStage {
            dark: CallStage::dark(look),
            tiles: tiles.into_iter().collect(),
            bar: None,
            fill: false,
            scroll: 0,
            focused: false,
            words: CallStageWords::default(),
        }
    }

    /// The call bar, floating over the stage's foot (`bar`). The stage draws it in the dark
    /// scheme, whatever look it was built with.
    pub fn bar(mut self, bar: &'a CallBar<'a>) -> Self {
        self.bar = Some(bar);
        self
    }

    /// Fills its room, the tiles scrolling under the bar, the stage taking focus (`fill`).
    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    /// With fill, the rows the tiles have scrolled under the bar; kept to [`CallStage::max_scroll`].
    pub fn scroll(mut self, rows: u16) -> Self {
        self.scroll = rows;
        self
    }

    /// A filled stage has keyboard focus: its inset ring shows.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn words(mut self, words: CallStageWords) -> Self {
        self.words = words;
        self
    }

    /// `look` in the dark scheme, its density, depth and characters kept, worn as a dark-scheme
    /// part's ([`Look::wearing_dark`]): what the stage wears. In sixteen colors that keeps the
    /// terminal's default off the stage under either scheme, since the app's dark scheme says
    /// nothing of the terminal's own colors.
    pub fn dark(look: &Look) -> Look {
        if look.scheme() == Scheme::Dark {
            return look.clone().wearing_dark();
        }
        let dark = Look::new(look.theme(), Scheme::Dark).unwrap_or_else(|| look.clone());
        dark.with_density(look.density())
            .with_depth(look.depth())
            .with_charset(look.charset())
            .wearing_dark()
    }

    /// The look everything in the stage is drawn in: the page's, in the dark scheme. The app's
    /// overlay and videos take it too.
    pub fn look(&self) -> &Look {
        &self.dark
    }

    pub fn tiles(&self) -> &[CallTile<'a>] {
        &self.tiles
    }

    /// Whether the stage is a stop of its own: only filled.
    pub fn focusable(&self) -> bool {
        self.fill
    }

    /// What the status line says while the filled stage has focus: its name.
    pub fn tip(&self) -> Option<String> {
        (self.fill && self.focused).then(|| self.words.label.clone())
    }

    fn pad_y(&self) -> u16 {
        gap_rows(&self.dark, PAD_PX)
    }

    fn gap_y(&self) -> u16 {
        gap_rows(&self.dark, GAP_PX)
    }

    /// The columns of tiles a stage `width` wide holds: two for up to four people, three for up to
    /// nine, four past that, fewer while a column would be narrower than its least width.
    pub fn columns(&self, width: u16) -> u16 {
        let people = self.tiles.len();
        let mut n: u16 = if people <= 4 {
            2
        } else if people <= 9 {
            3
        } else {
            4
        };
        let inner = width.saturating_sub(2 * PAD_COLS);
        let min = cols(COLUMN_PX);
        while n > 1 && inner.saturating_sub(GAP_COLS * (n - 1)) / n < min {
            n -= 1;
        }
        n
    }

    /// A tile's width in a stage `width` wide.
    fn tile_width(&self, width: u16) -> u16 {
        let n = self.columns(width);
        width.saturating_sub(2 * PAD_COLS).saturating_sub(GAP_COLS * (n - 1)) / n
    }

    /// The rows kept under the last row: a blank row and the bar's at rest, or the pad.
    fn foot(&self) -> u16 {
        match self.bar {
            Some(bar) => 1 + bar.height(&CallBarState::default()),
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

    /// A key while the filled stage has focus, in a stage at `area`: the scroll it moves the tiles
    /// to, or `None` where the key is not the stage's (a stage without fill takes none).
    pub fn handle(&self, area: Rect, key: KeyPress) -> Option<u16> {
        if !self.fill || key.ctrl || key.alt {
            return None;
        }
        let max = self.max_scroll(area);
        let now = self.scroll.min(max);
        // A view's worth: the rows the tiles show above the bar's room, less a row kept in sight.
        let view = area.height.saturating_sub(self.foot()).saturating_sub(1).max(1);
        Some(match key.key {
            Key::Up => now.saturating_sub(1),
            Key::Down => (now + 1).min(max),
            Key::PageUp => now.saturating_sub(view),
            Key::PageDown | Key::Char(' ') => (now + view).min(max),
            Key::Home => 0,
            Key::End => max,
            _ => return None,
        })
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
                let x = area.x + PAD_COLS + col * (w + GAP_COLS);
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

    /// Where the bar stands in a stage at `area`: a column in from the sides, on the stage's last
    /// row, as tall as the bar is in `state`.
    pub fn bar_area(&self, area: Rect, state: &CallBarState) -> Option<Rect> {
        let bar = self.bar?;
        let h = bar.height(state);
        let bottom = area.bottom();
        let top = bottom.saturating_sub(h).max(area.y);
        let w = area.width.saturating_sub(2 * PAD_COLS);
        Some(Rect::new(area.x + PAD_COLS, top, w, bottom - top))
    }

    /// Draw the bar over the stage at `area`, in the dark scheme, and its open menu, kept inside
    /// the stage.
    pub fn render_bar(&self, area: Rect, buf: &mut Buffer, state: &mut CallBarState) {
        let area = area.intersection(buf.area);
        let (Some(bar), Some(r)) = (self.bar, self.bar_area(area, state)) else {
            return;
        };
        let bar = bar.wearing(&self.dark);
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
    /// Draw the stage's ground and its tiles in `area`, in the dark scheme; a tile with video
    /// leaves its picture's cells to the app.
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let look = &self.dark;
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
        // In sixteen colors the call's own two by name, never a page role sharing their color.
        let style = if look.depth() == Depth::Ansi16 {
            Style::new()
                .bg(look.token("terminal"))
                .fg(look.token("terminal-foreground"))
        } else {
            Style::new().bg(t(ground)).fg(t(ink))
        };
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
                tile.draw(look, Rect::new(r.x, y as u16, r.width, r.height), buf);
                continue;
            }
            // Partly in sight: drawn whole aside, then the rows in sight copied in; a cell the
            // tile leaves alone (its video's) stays the app's.
            let mut aside = Buffer::empty(Rect::new(0, 0, r.width, r.height));
            tile.draw(look, aside.area, &mut aside);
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
        // Keyboard focus on a filled stage: the inset ring round its outermost cells.
        if self.fill && self.focused && area.width >= 2 && area.height >= 2 {
            let ring = look
                .ring("call-stage.base.focus.container", "ring")
                .unwrap_or_else(|| look.color("ring"));
            Block::new()
                .borders(Borders::ALL)
                .border_set(look.square_border_set())
                .border_style(Style::new().fg(t(ring)))
                .render(area, buf);
        }
    }
}
