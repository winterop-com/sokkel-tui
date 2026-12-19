//! StatusWall, from sokkel-design `parts/status-wall`.
//!
//! A wall of data sources for a screen across a room: each tile one source, its name under a quiet
//! caption, its status as a word with a dot, one figure with its unit, a line of detail, its
//! freshness, and its readings faint along the foot. The status colors the tile's edge and its top.
//! The wall fills each row with as many tiles as fit and wraps, never scrolling sideways.
//!
//! In cells (the spec has no `cells` note; sokkel-tui's reading, proposal c15):
//! - The wall: as many equal columns as fit with no tile narrower than its size (160, 224 or
//!   288 px: 19, 27 or 34 columns), one where the room is narrower; a column between tiles (12 px)
//!   and a blank row between rows of tiles at regular, none at compact. The tiles of a row are as
//!   tall as the tallest. A row keeps its empty places at its end where there are fewer tiles than
//!   fit; with `fill` the tiles given share the row instead. `columns` caps a row at that many
//!   (each then at least its share of the row less the gaps), fewer where the room is narrow
//!   (contract 0.41.5).
//! - A tile is a box by `radius-surface` in its status's edge (the paint's own opaque mix), padded a
//!   column across (12 px); its 12 px down is the box's own rows, and the 8 px between pieces no
//!   row. Its top side is the status rule (2 px): `rule-heavy` in the rule's color between the
//!   corners. Unknown is a plain box in `border-strong` (a cell has no dashed side) with no rule.
//! - Rows inside: the caption (xs, `muted-foreground`) with the flag at its end, where there is a
//!   caption or a flag; the name in the label role, after its icon; the status, its dot (10 px, one
//!   column), a column (6 px) and its word in the label role in the status ink, unknown's dot
//!   hollow in `faint`; the figure, the value in the statistic role and the unit after a column in
//!   `muted-foreground`; the detail in the help role, on up to `detail_lines` rows (one by
//!   default), the last cut with the ellipsis; then, pushed to the foot, the freshness at
//!   the line's end ([`crate::Freshness`]) and the series.
//! - The glow (64 px, fading) is the glow paint's flat ground under the head's rows (the caption
//!   and the name): a cell cannot fade, and the head is what 64 px covers. None while unknown. In
//!   sixteen colors it takes its status's index, the frame's legibility pass reading the caption
//!   and the name on it (`colorDepth.ansi16.legibility`). The down pulse is not drawn.
//! - The series (32 px, flush with the foot and the sides) is one row of `spark-levels` across the
//!   tile's inside, padding and all, in the series mark: the values resampled to the columns, the
//!   lowest the first level and the highest the last; equal values, or one, the middle level. Its
//!   70 percent line and 12 percent area are one opaque mark here.
//! - Hover is the hover paint's ground over the tile's inside; selected is the box in `primary`;
//!   keyboard focus is the box in `ring` (the outline offset 2 px outside has no cell). Without
//!   color the selected and focused tiles draw their name reversed, so the state still reads.
//! - The flag is drawn as an outline chip (`chip.outline`): its word between `edge-start` and
//!   `edge-end` in the chip's edge. sokkel-tui has no public chip yet; this is the least of one.

use crate::cells::{cols, gap_rows};
use crate::freshness::{Freshness, FreshnessWords};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// How a source is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WallStatus {
    Up,
    Degraded,
    Down,
    #[default]
    Unknown,
}

impl WallStatus {
    pub fn key(self) -> &'static str {
        match self {
            WallStatus::Up => "up",
            WallStatus::Degraded => "degraded",
            WallStatus::Down => "down",
            WallStatus::Unknown => "unknown",
        }
    }
}

/// The narrowest a tile gets (`tile`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TileSize {
    /// 160 px.
    Sm,
    /// 224 px, the default.
    #[default]
    Md,
    /// 288 px.
    Lg,
}

impl TileSize {
    /// Its columns.
    pub fn cols(self) -> u16 {
        cols(match self {
            TileSize::Sm => 160.0,
            TileSize::Md => 224.0,
            TileSize::Lg => 288.0,
        })
    }
}

/// One source on the wall.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatusTile {
    pub name: String,
    pub status: WallStatus,
    pub caption: Option<String>,
    pub icon: Option<String>,
    pub value: Option<String>,
    pub unit: Option<String>,
    pub detail: Option<String>,
    /// How many lines the detail may take before it is cut with the ellipsis (`detailLines`); 0
    /// reads as 1, the default.
    pub detail_lines: u16,
    /// Readings over time, oldest first.
    pub series: Vec<f64>,
    pub flag: Option<String>,
    /// When the source was last heard from, in ms since the epoch: the freshness is drawn only
    /// with it.
    pub updated_at: Option<u64>,
    pub selected: bool,
}

impl StatusTile {
    pub fn new(name: impl Into<String>, status: WallStatus) -> StatusTile {
        StatusTile {
            name: name.into(),
            status,
            ..StatusTile::default()
        }
    }

    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The tile's one figure and its unit.
    pub fn value(mut self, value: impl Into<String>, unit: Option<&str>) -> Self {
        self.value = Some(value.into());
        self.unit = unit.map(str::to_string);
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// How many lines the detail may take before it is cut with the ellipsis (`detailLines`): 2
    /// lets a long or translated detail wrap onto a second line.
    pub fn detail_lines(mut self, lines: u16) -> Self {
        self.detail_lines = lines;
        self
    }

    /// The detail's lines in `room` columns: wrapped, at most `detail_lines`, the last cut with
    /// the ellipsis where more would follow.
    fn detail_text(&self, room: usize, ellipsis: &str) -> Vec<String> {
        let Some(d) = &self.detail else {
            return Vec::new();
        };
        let most = self.detail_lines.max(1) as usize;
        let mut lines = text::wrap(d, room.max(1));
        if lines.len() > most {
            let rest = lines.split_off(most - 1).join(" ");
            lines.push(text::truncate(&rest, room, ellipsis));
        }
        lines
    }

    pub fn series(mut self, series: impl IntoIterator<Item = f64>) -> Self {
        self.series = series.into_iter().collect();
        self
    }

    pub fn flag(mut self, flag: impl Into<String>) -> Self {
        self.flag = Some(flag.into());
        self
    }

    pub fn updated_at(mut self, at: u64) -> Self {
        self.updated_at = Some(at);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn has_head_line(&self) -> bool {
        self.caption.is_some() || self.flag.is_some()
    }

    fn has_figure(&self) -> bool {
        self.value.is_some() || self.unit.is_some()
    }

    /// The rows it asks for, its box included, the detail on one line.
    pub fn height(&self) -> u16 {
        self.height_at(u16::MAX)
    }

    /// The rows it asks for in a tile `width` columns wide, its box included: the detail takes up
    /// to `detail_lines` of them where it wraps.
    pub fn height_at(&self, width: u16) -> u16 {
        let room = width.saturating_sub(4) as usize;
        let detail = if self.detail_lines.max(1) == 1 {
            u16::from(self.detail.is_some())
        } else {
            self.detail_text(room, "").len() as u16
        };
        2 + u16::from(self.has_head_line())
            + 2
            + u16::from(self.has_figure())
            + detail
            + u16::from(self.updated_at.is_some())
            + u16::from(!self.series.is_empty())
    }
}

/// The wall's words, with sokkel-ui's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallWords {
    pub up: String,
    pub degraded: String,
    pub down: String,
    pub unknown: String,
    pub freshness: FreshnessWords,
}

impl Default for WallWords {
    fn default() -> WallWords {
        WallWords {
            up: "Up".into(),
            degraded: "Degraded".into(),
            down: "Down".into(),
            unknown: "Unknown".into(),
            freshness: FreshnessWords::default(),
        }
    }
}

impl WallWords {
    pub fn status(&self, s: WallStatus) -> &str {
        match s {
            WallStatus::Up => &self.up,
            WallStatus::Degraded => &self.degraded,
            WallStatus::Down => &self.down,
            WallStatus::Unknown => &self.unknown,
        }
    }
}

/// What lives between frames: which tile has focus or the pointer, and where each was drawn.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WallState {
    pub focus: Option<usize>,
    pub hover: Option<usize>,
    /// Focus was reached by the keyboard: its box shows it.
    pub keyboard: bool,
    tiles: Vec<Rect>,
}

impl WallState {
    /// Where each tile was last drawn.
    pub fn tiles(&self) -> &[Rect] {
        &self.tiles
    }
}

/// What a key or the pointer did to the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallEvent {
    Ignored,
    /// Focus or the hover moved.
    Moved,
    /// A tile pressed, by its index (`onSelect`).
    Select(usize),
}

/// A status wall. Build it each frame from the app's sources and draw it.
#[derive(Debug, Clone)]
pub struct StatusWall<'a> {
    look: &'a Look,
    tiles: Vec<StatusTile>,
    size: TileSize,
    now: u64,
    selectable: bool,
    fill: bool,
    max_columns: Option<usize>,
    words: WallWords,
}

impl<'a> StatusWall<'a> {
    pub fn new(look: &'a Look, tiles: impl IntoIterator<Item = StatusTile>) -> StatusWall<'a> {
        StatusWall {
            look,
            tiles: tiles.into_iter().collect(),
            size: TileSize::Md,
            now: 0,
            selectable: false,
            fill: false,
            max_columns: None,
            words: WallWords::default(),
        }
    }

    pub fn tile_size(mut self, size: TileSize) -> Self {
        self.size = size;
        self
    }

    /// The moment the freshness counts from, in ms since the epoch.
    pub fn now(mut self, now: u64) -> Self {
        self.now = now;
        self
    }

    /// Each tile is one control (`onSelect`): a stop, pressed by Enter, Space or the pointer.
    pub fn selectable(mut self, on: bool) -> Self {
        self.selectable = on;
        self
    }

    pub fn words(mut self, words: WallWords) -> Self {
        self.words = words;
        self
    }

    /// The tiles given share the row, where a few in a wide room would leave empty places at its
    /// end (`fill`).
    pub fn fill(mut self, on: bool) -> Self {
        self.fill = on;
        self
    }

    /// At most this many tiles in a row (`columns`), fewer where the room is narrow; 0 is none.
    pub fn max_columns(mut self, columns: usize) -> Self {
        self.max_columns = Some(columns).filter(|&c| c >= 1);
        self
    }

    pub fn tiles(&self) -> &[StatusTile] {
        &self.tiles
    }

    /// The places in a row of a wall `width` wide: as many as fit at the tile's size, at most
    /// `max_columns`; with `fill`, no more than there are tiles.
    pub fn places(&self, width: u16) -> usize {
        let min = self.size.cols();
        let mut n = ((width + 1) / (min + 1)).max(1) as usize;
        if let Some(c) = self.max_columns {
            n = n.min(c);
        }
        n
    }

    /// The columns of tiles a wall `width` wide draws: its places, or with `fill` no more than
    /// the tiles given.
    pub fn columns(&self, width: u16) -> usize {
        let n = self.places(width);
        if self.fill { n.min(self.tiles.len().max(1)) } else { n }
    }

    /// Where each tile stands in a wall at `area`.
    pub fn layout(&self, area: Rect) -> Vec<Rect> {
        let n = self.columns(area.width);
        let gap = 1u16;
        let w = (area.width.saturating_sub(gap * (n as u16 - 1))) / n as u16;
        let row_gap = gap_rows(self.look, 12.0);
        let mut out = Vec::new();
        let mut y = area.y;
        for row in self.tiles.chunks(n) {
            let h = row.iter().map(|t| t.height_at(w)).max().unwrap_or(0);
            for k in 0..row.len() {
                out.push(Rect::new(area.x + k as u16 * (w + gap), y, w, h));
            }
            y += h + row_gap;
        }
        out
    }

    /// The rows the wall takes at `width`.
    pub fn height(&self, width: u16) -> u16 {
        self.layout(Rect::new(0, 0, width, u16::MAX / 2))
            .iter()
            .map(|r| r.bottom())
            .max()
            .unwrap_or(0)
    }

    /// Answer a key while the wall has focus: Tab and Shift+Tab move between the tiles, in the
    /// wall's order, handing focus on past either end ([`WallEvent::Ignored`], focus gone); Enter
    /// or Space presses the tile with focus.
    pub fn handle(&self, state: &mut WallState, key: KeyPress) -> WallEvent {
        if !self.selectable || key.ctrl || key.alt || self.tiles.is_empty() {
            return WallEvent::Ignored;
        }
        let n = self.tiles.len();
        match key.key {
            Key::Tab => {
                state.keyboard = true;
                state.focus = match state.focus {
                    None => Some(0),
                    Some(k) if k + 1 < n => Some(k + 1),
                    Some(_) => None,
                };
                if state.focus.is_some() {
                    WallEvent::Moved
                } else {
                    WallEvent::Ignored
                }
            }
            Key::BackTab => {
                state.keyboard = true;
                state.focus = match state.focus {
                    None => Some(n - 1),
                    Some(0) => None,
                    Some(k) => Some(k - 1),
                };
                if state.focus.is_some() {
                    WallEvent::Moved
                } else {
                    WallEvent::Ignored
                }
            }
            Key::Enter | Key::Char(' ') => state
                .focus
                .filter(|&k| k < n)
                .map_or(WallEvent::Ignored, WallEvent::Select),
            _ => WallEvent::Ignored,
        }
    }

    /// The tile at `at`, where the tiles were last drawn.
    pub fn tile_at(&self, state: &WallState, at: Position) -> Option<usize> {
        state.tiles.iter().position(|r| r.contains(at))
    }

    /// A pointer event: the hover follows it, a press on a tile presses it.
    pub fn pointer(&self, state: &mut WallState, p: Pointer) -> WallEvent {
        if !self.selectable {
            return WallEvent::Ignored;
        }
        let hit = self.tile_at(state, p.at);
        match p.kind {
            PointerKind::Move if hit != state.hover => {
                state.hover = hit;
                WallEvent::Moved
            }
            PointerKind::Press => match hit {
                Some(k) => {
                    state.focus = Some(k);
                    state.keyboard = false;
                    WallEvent::Select(k)
                }
                None => WallEvent::Ignored,
            },
            _ => WallEvent::Ignored,
        }
    }

    /// What the status line says while a tile has focus: its name, status, figure and detail.
    pub fn tip(&self, state: &WallState) -> Option<String> {
        let t = self.tiles.get(state.focus?)?;
        let mut words = format!("{}, {}", t.name, self.words.status(t.status));
        if let Some(v) = &t.value {
            words += &format!(", {v}");
            if let Some(u) = &t.unit {
                words += &format!(" {u}");
            }
        }
        if let Some(d) = &t.detail {
            words += &format!(", {d}");
        }
        Some(words)
    }

    fn draw_tile(&self, buf: &mut Buffer, area: Rect, tile: &StatusTile, hovered: bool, focused: bool) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let s = tile.status.key();
        let key = |state: &str, piece: &str| format!("status-wall.base.{state}.{piece}");
        let card = look.color("card");
        let ground = if hovered {
            look.paint(&key("hover", "tile"), "ground").unwrap_or(card)
        } else {
            look.paint(&key("rest", "tile"), "ground").unwrap_or(card)
        };
        let ink = look
            .paint(&key("rest", "tile"), "ink")
            .unwrap_or_else(|| look.color("card-foreground"));
        let edge = if focused {
            look.ring(&key("focus", "tile"), "outline")
                .unwrap_or_else(|| look.color("ring"))
        } else if tile.selected {
            look.paint(&key("selected", "tile"), "edge")
                .unwrap_or_else(|| look.color("primary"))
        } else {
            look.paint(&key(s, "tile"), "edge")
                .unwrap_or_else(|| look.color("border-strong"))
        };
        let rule = look.paint(&key(s, "tile"), "rule");
        let page = look.color("background");

        // The box, on the page; the inside on the tile's ground.
        let bx = look.box_glyphs("radius-surface");
        let (x0, y0, x1, y1) = (area.x, area.y, area.right() - 1, area.bottom() - 1);
        let side = Style::new().fg(t(edge)).bg(t(page));
        buf[(x0, y0)].set_symbol(bx.top_start).set_style(side);
        buf[(x1, y0)].set_symbol(bx.top_end).set_style(side);
        buf[(x0, y1)].set_symbol(bx.bottom_start).set_style(side);
        buf[(x1, y1)].set_symbol(bx.bottom_end).set_style(side);
        for x in x0 + 1..x1 {
            // The status rule along the top; the focus and selected boxes keep it.
            match rule {
                Some(r) => buf[(x, y0)]
                    .set_symbol(glyphs.heavy_rule)
                    .set_style(Style::new().fg(t(r)).bg(t(page))),
                None => buf[(x, y0)].set_symbol(bx.across).set_style(side),
            };
            buf[(x, y1)].set_symbol(bx.across).set_style(side);
        }
        for y in y0 + 1..y1 {
            buf[(x0, y)].set_symbol(bx.down).set_style(side);
            buf[(x1, y)].set_symbol(bx.down).set_style(side);
        }
        let inside = Rect::new(x0 + 1, y0 + 1, area.width - 2, area.height - 2);
        buf.set_style(inside, Style::new().bg(t(ground)).fg(t(ink)));
        let inner = Rect::new(inside.x + 1, inside.y, inside.width.saturating_sub(2), inside.height);
        if inner.width == 0 {
            return;
        }
        let room = inner.width as usize;
        let quiet = |piece: &str| {
            look.paint(&key("rest", piece), "ink")
                .unwrap_or_else(|| look.color("muted-foreground"))
        };

        // The glow under the head's rows.
        let head_rows = 1 + u16::from(tile.has_head_line());
        let glow = (tile.status != WallStatus::Unknown && !hovered)
            .then(|| look.paint(&key(s, "glow"), "ground"))
            .flatten();
        let head_ground = glow.unwrap_or(ground);
        if glow.is_some() {
            let band = Rect::new(inside.x, inside.y, inside.width, head_rows.min(inside.height));
            buf.set_style(band, Style::new().bg(t(head_ground)));
        }

        let mut y = inner.y;
        if tile.has_head_line() {
            let mut end = inner.right();
            if let Some(flag) = &tile.flag {
                let ck = "chip.outline.rest.container";
                let ce = look.paint(ck, "edge").unwrap_or_else(|| look.color("border"));
                let ci = look.paint(ck, "ink").unwrap_or(ink);
                let fw = text::width(flag) as u16 + 2;
                if fw + 2 <= inner.width {
                    end -= fw;
                    let (a, b) = if bare {
                        (glyphs.bare_start, glyphs.bare_end)
                    } else {
                        (glyphs.edge_start, glyphs.edge_end)
                    };
                    buf.set_string(end, y, a, Style::new().fg(t(ce)));
                    buf.set_string(end + 1, y, flag, TextRole::Badge.style(look).fg(t(ci)));
                    buf.set_string(end + fw - 1, y, b, Style::new().fg(t(ce)));
                    end = end.saturating_sub(1);
                }
            }
            if let Some(c) = &tile.caption {
                let w = end.saturating_sub(inner.x) as usize;
                buf.set_string(
                    inner.x,
                    y,
                    text::truncate(c, w, glyphs.ellipsis),
                    TextRole::Help.style(look).fg(t(quiet("caption"))),
                );
            }
            y += 1;
        }
        if y < inner.bottom() {
            let mut x = inner.x;
            if let Some(icon) = &tile.icon {
                buf.set_string(x, y, icon, Style::new().fg(t(ink)));
                x += text::width(icon) as u16 + 1;
            }
            let mut st = TextRole::Label.style(look).fg(t(ink));
            if bare && (focused || tile.selected) {
                st = st.add_modifier(Modifier::REVERSED);
            }
            let w = inner.right().saturating_sub(x) as usize;
            buf.set_string(x, y, text::truncate(&tile.name, w, glyphs.ellipsis), st);
            y += 1;
        }
        if y < inner.bottom() {
            let sk = key(s, "status");
            let mark = look.paint(&sk, "mark").unwrap_or_else(|| look.color("faint"));
            let sink = look.paint(&sk, "ink").unwrap_or_else(|| look.color("muted-foreground"));
            let dot = if tile.status == WallStatus::Unknown {
                glyphs.dot_hollow
            } else {
                glyphs.status_dot
            };
            buf[(inner.x, y)].set_symbol(dot).set_fg(t(mark));
            buf.set_string(
                inner.x + 2,
                y,
                text::truncate(self.words.status(tile.status), room.saturating_sub(2), glyphs.ellipsis),
                TextRole::Label.style(look).fg(t(sink)),
            );
            y += 1;
        }
        if tile.has_figure() && y < inner.bottom() {
            let mut x = inner.x;
            let unit_w = tile.unit.as_ref().map_or(0, |u| text::width(u) + 1);
            if let Some(v) = &tile.value {
                let v = text::truncate(v, room.saturating_sub(unit_w).max(1), glyphs.ellipsis);
                buf.set_string(x, y, &v, TextRole::Statistic.style(look).fg(t(ink)));
                x += text::width(&v) as u16 + 1;
            }
            if let Some(u) = &tile.unit {
                let w = inner.right().saturating_sub(x) as usize;
                buf.set_string(
                    x,
                    y,
                    text::truncate(u, w, glyphs.ellipsis),
                    TextRole::Body.style(look).fg(t(quiet("unit"))),
                );
            }
            y += 1;
        }
        if tile.detail.is_some() {
            let lines = if tile.detail_lines.max(1) == 1 {
                tile.detail
                    .iter()
                    .map(|d| text::truncate(d, room, glyphs.ellipsis))
                    .collect()
            } else {
                tile.detail_text(room, glyphs.ellipsis)
            };
            for line in lines {
                if y >= inner.bottom() {
                    break;
                }
                buf.set_string(inner.x, y, line, TextRole::Help.style(look).fg(t(quiet("detail"))));
                y += 1;
            }
        }

        // The foot: the series on the last row, the freshness over it.
        let mut foot = inner.bottom();
        if !tile.series.is_empty() && foot > inner.y {
            foot -= 1;
            let mark = look
                .paint(&key(s, "series"), "mark")
                .unwrap_or_else(|| look.color("faint"));
            let levels = levels(&tile.series, inside.width as usize);
            for (k, l) in levels.into_iter().enumerate() {
                buf[(inside.x + k as u16, foot)]
                    .set_symbol(glyphs.spark[l])
                    .set_fg(t(mark));
            }
        }
        if let (Some(at), true) = (tile.updated_at, foot > inner.y) {
            foot -= 1;
            let f = Freshness::new(look, Some(at), self.now).words(self.words.freshness.clone());
            let w = f.width().min(inner.width);
            (&f).render(Rect::new(inner.right() - w, foot, w, 1), buf);
        }
    }
}

/// The series in `n` columns, each a level of eight: the lowest the first, the highest the last,
/// equal values the middle.
fn levels(values: &[f64], n: usize) -> Vec<usize> {
    if n == 0 || values.is_empty() {
        return Vec::new();
    }
    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (0..n)
        .map(|c| {
            let k = if n == 1 || values.len() == 1 {
                0
            } else {
                ((c as f64 * (values.len() - 1) as f64) / (n - 1) as f64).round() as usize
            };
            let v = values[k.min(values.len() - 1)];
            if hi - lo <= f64::EPSILON || !v.is_finite() {
                3
            } else {
                (((v - lo) / (hi - lo)) * 7.0).round() as usize
            }
        })
        .collect()
}

impl StatefulWidget for &StatusWall<'_> {
    type State = WallState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut WallState) {
        let area = area.intersection(buf.area);
        state.tiles.clear();
        if area.width < 6 || area.height < 4 {
            return;
        }
        for (k, (r, tile)) in self.layout(area).into_iter().zip(&self.tiles).enumerate() {
            let r = r.intersection(area);
            if r.height < 4 || r.width < 6 {
                state.tiles.push(Rect::default());
                continue;
            }
            state.tiles.push(r);
            let hovered = self.selectable && state.hover == Some(k);
            let focused = self.selectable && state.keyboard && state.focus == Some(k);
            self.draw_tile(buf, r, tile, hovered, focused);
        }
    }
}
