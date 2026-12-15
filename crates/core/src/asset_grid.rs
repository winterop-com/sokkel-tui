//! AssetGrid and AssetTile, from sokkel-design `parts/asset-grid`.
//!
//! A project's assets (a scene's materials, clips, scripts and prefabs) as tiles as many to a row
//! as the room holds, or as a list. A tile is its picture, or its kind's icon where it has none,
//! over its name. The app holds the ids chosen and hears them change ([`AssetEvent::Select`]), and
//! hears an asset opened ([`AssetEvent::Open`]) and the view switched ([`AssetEvent::View`]).
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c52):
//!
//! - **The bar.** One row over the assets while it has something: the app's toolbar at its start
//!   ([`AssetGridLayout::toolbar`], columns the app draws in), the view switch at its end (a
//!   [`Segmented`] of two icons alone, `layout-grid` and `list`), a column apart. 6 px over the
//!   assets is no row.
//! - **The grid.** A column in from each side (it holds the focus ring of the tiles at the ends).
//!   As many tiles to a row as fit at `tileSize` (88 px: 10 columns), a column apart (6 px), the
//!   row's rest shared evenly, the first tiles a column wider where it does not divide. Rows of
//!   tiles with no blank row between them (6 px). Taller than its room it scrolls, the scroller in
//!   its last column; never sideways.
//! - **A tile.** A column of padding at each side and no padding row (4 px); the thumb, then the
//!   name on the next row (4 px is no row), cut with the ellipsis, in the help role. Its paint's
//!   flat ground: none at rest, hover, the selected wash; the ink `foreground`, selected
//!   `primary-ink`. The edge that shows only while chosen is `edge-start` and `edge-end` in the
//!   selected edge's flat color in the padding columns, on every row, so it reads without color.
//! - **The thumb.** Square by the cell's shape (`round(w / 2)` rows for `w` columns), on `muted`;
//!   the 1 px `border` edge has no cell of its own. A picture has no cell form: the grid hands its
//!   cells to the app ([`AssetGrid::pictures`]) for an asset with one, else the kind's icon stands
//!   in the middle in its kind's ink. glyphs.json has none of the kinds' icons: sokkel-tui's own,
//!   each one column with an ASCII form ([`AssetKind::icon`]).
//! - **Focus.** `focus-ring-start` and `focus-ring-end` in `ring` in the column beside each side
//!   of the current tile, on each of its rows; without color its name in reverse video.
//! - **The list.** parts/table's list variant: a head row (Name, Kind) in the column head role,
//!   then a row an asset: its box (`checkbox-on`, `checkbox-off`), the kind's icon, the name, and
//!   the kind's word in `muted-foreground` in a column as wide as the widest. A chosen row on the
//!   selected wash, its name in `primary-ink`; the current row's ring beside its ends.
//! - **The keys.** As the spec's list, Mod as Ctrl: Enter opens, Space adds or takes away, Shift
//!   with an arrow chooses a run.
//! - **The pointer** (proposal c84). A press chooses a tile alone and a double click opens it (in
//!   the list a press on a row opens it and a press on its box adds or takes it away); Ctrl with a
//!   press adds or takes one away and Shift chooses the run, where the terminal reports them.
//!   With [`AssetGrid::draggable`] a press dragged off its cell carries the asset: the tile faint
//!   in its place, the status line its name, the drag handed out ([`AssetEvent::Carry`],
//!   [`AssetEvent::Drop`]) with what it carries ([`AssetGrid::drag_data`], kind `asset`) for the
//!   app to give the part under the pointer, as the web's drag area does.
//! - **The grip** (proposal c94). With `draggable`, the current tile (and the one under the
//!   pointer) shows its grip, `grip-vertical` in `muted-foreground` on the `card` ground in its
//!   top right corner, a column in ([`AssetGrid::grip_area`]); Tab from the tile reaches it, its
//!   ring beside it and `Drag {name}` in the status line. Space or Enter on it picks the asset up
//!   from the keyboard ([`AssetEvent::Lift`]): the tile faint in its place, the status line its
//!   name, and the app hands the keys to [`AssetGrid::carry`] with the places that take it
//!   ([`crate::Tree::carry_targets`]): the arrows carry it from one to the next
//!   ([`crate::carried_to`]), Space or Enter lets it go, Escape puts it back.

use crate::cells::{self, picture_rows};
use crate::glyphs::Charset;
use crate::keys::{CarryEvent, DragData, Held, Key, KeyCarry, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::scroll::Scroll;
use crate::segmented::{Segment, Segmented, SegmentedEvent, SegmentedSize, SegmentedState};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// What an asset is: its icon and its kind's word. The documents' kinds and the scene's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AssetKind {
    Folder,
    Image,
    Table,
    Json,
    Text,
    Code,
    Pdf,
    Archive,
    Material,
    Audio,
    Script,
    Scene,
    Prefab,
    Sky,
    #[default]
    Other,
}

impl AssetKind {
    /// Every kind, in the spec's order.
    pub const ALL: [AssetKind; 15] = [
        AssetKind::Folder,
        AssetKind::Image,
        AssetKind::Table,
        AssetKind::Json,
        AssetKind::Text,
        AssetKind::Code,
        AssetKind::Pdf,
        AssetKind::Archive,
        AssetKind::Material,
        AssetKind::Audio,
        AssetKind::Script,
        AssetKind::Scene,
        AssetKind::Prefab,
        AssetKind::Sky,
        AssetKind::Other,
    ];

    /// The kind's name in the contract (`material`, `other`).
    pub fn key(self) -> &'static str {
        match self {
            AssetKind::Folder => "folder",
            AssetKind::Image => "image",
            AssetKind::Table => "table",
            AssetKind::Json => "json",
            AssetKind::Text => "text",
            AssetKind::Code => "code",
            AssetKind::Pdf => "pdf",
            AssetKind::Archive => "archive",
            AssetKind::Material => "material",
            AssetKind::Audio => "audio",
            AssetKind::Script => "script",
            AssetKind::Scene => "scene",
            AssetKind::Prefab => "prefab",
            AssetKind::Sky => "sky",
            AssetKind::Other => "other",
        }
    }

    /// Its icon, one column. glyphs.json holds none of sokkel-ui's file icons (`folder`,
    /// `file-image`, `file-spreadsheet`, `file-braces`, `file-text`, `file-code`, `file-archive`,
    /// `blend`, `file-music`, `file-terminal`, `boxes`, `package`, `cloud-sun`, `file`): these are
    /// sokkel-tui's own until it does (proposal c52).
    pub fn icon(self, look: &Look) -> &'static str {
        let (u, a) = match self {
            AssetKind::Folder => ("▭", "D"),
            AssetKind::Image => ("◩", "I"),
            AssetKind::Table => ("▦", "T"),
            AssetKind::Json => ("{", "{"),
            AssetKind::Text => ("≣", "="),
            AssetKind::Code => ("‹", "<"),
            AssetKind::Pdf => ("¶", "P"),
            AssetKind::Archive => ("▥", "Z"),
            AssetKind::Material => ("◐", "M"),
            AssetKind::Audio => ("♪", "~"),
            AssetKind::Script => ("›", ">"),
            AssetKind::Scene => ("◈", "S"),
            AssetKind::Prefab => ("◇", "#"),
            AssetKind::Sky => ("☼", "*"),
            AssetKind::Other => ("▯", "-"),
        };
        match look.charset() {
            Charset::Unicode => u,
            Charset::Ascii => a,
        }
    }

    /// The color token its icon is drawn in (sokkel-ui's FileTypeIcon's tone).
    pub fn ink(self) -> &'static str {
        match self {
            AssetKind::Folder => "kind-blue-ink",
            AssetKind::Image => "kind-pink-ink",
            AssetKind::Table => "kind-green-ink",
            AssetKind::Json | AssetKind::Material => "kind-violet-ink",
            AssetKind::Code | AssetKind::Script => "kind-teal-ink",
            AssetKind::Pdf => "critical-ink",
            AssetKind::Archive | AssetKind::Prefab => "warning-ink",
            AssetKind::Audio => "kind-jade-ink",
            AssetKind::Scene => "primary-ink",
            AssetKind::Sky => "info-ink",
            AssetKind::Text | AssetKind::Other => "muted-foreground",
        }
    }
}

/// One asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub kind: AssetKind,
    /// It has a picture (a thumbnail), which the app draws in the cells
    /// [`AssetGrid::pictures`] hands it; else its kind's icon stands in the thumb.
    pub picture: bool,
}

impl Asset {
    pub fn new(id: impl Into<String>, name: impl Into<String>, kind: AssetKind) -> Asset {
        Asset {
            id: id.into(),
            name: name.into(),
            kind,
            picture: false,
        }
    }

    pub fn picture(mut self, on: bool) -> Self {
        self.picture = on;
        self
    }
}

/// The words the grid says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetWords {
    pub view: String,
    pub grid: String,
    pub list: String,
    pub name: String,
    pub kind: String,
    pub empty: String,
    /// `Drag {name}`.
    pub drag: String,
    /// Each kind's word, in [`AssetKind::ALL`]'s order.
    pub kinds: [String; 15],
}

impl Default for AssetWords {
    fn default() -> AssetWords {
        AssetWords {
            view: "View".into(),
            grid: "Grid".into(),
            list: "List".into(),
            name: "Name".into(),
            kind: "Kind".into(),
            empty: "Nothing here.".into(),
            drag: "Drag {name}".into(),
            kinds: [
                "Folder", "Image", "Table", "JSON", "Text", "Code", "PDF", "Archive", "Material", "Audio", "Script",
                "Scene", "Prefab", "Sky", "File",
            ]
            .map(String::from),
        }
    }
}

impl AssetWords {
    /// A word by its message id's key (`assetGrid.kinds.sky` is `kinds.sky`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        let key = id.strip_prefix("assetGrid.").unwrap_or(id);
        if let Some(kind) = key.strip_prefix("kinds.") {
            let k = AssetKind::ALL.iter().position(|c| c.key() == kind)?;
            return Some(&self.kinds[k]);
        }
        Some(match key {
            "view" => &self.view,
            "grid" => &self.grid,
            "list" => &self.list,
            "name" => &self.name,
            "kind" => &self.kind,
            "empty" => &self.empty,
            "drag" => &self.drag,
            _ => return None,
        })
    }

    /// A kind's word.
    pub fn of(&self, kind: AssetKind) -> &str {
        let k = AssetKind::ALL.iter().position(|&c| c == kind).unwrap_or(14);
        &self.kinds[k]
    }

    /// `Drag {name}`, said.
    pub fn drag(&self, name: &str) -> String {
        self.drag.replace("{name}", name)
    }
}

/// Tiles or a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetView {
    #[default]
    Grid,
    List,
}

impl AssetView {
    pub fn key(self) -> &'static str {
        match self {
            AssetView::Grid => "grid",
            AssetView::List => "list",
        }
    }
}

/// Where keyboard focus is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetFocus {
    #[default]
    None,
    /// The view switch, on its option at this place.
    Switch(usize),
    /// The assets, on the current one.
    Assets,
    /// The current tile's grip (`draggable`, the grid view): what the keyboard picks the asset up by.
    Grip,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetEvent {
    /// Not the grid's: Tab past its last stop, Shift+Tab before its first.
    Ignored,
    Moved,
    Hovered,
    Scrolled,
    /// The ids chosen now, in the order shown (`onSelectedChange`).
    Select(Vec<String>),
    /// Open the asset with this id (`onOpen`).
    Open(String),
    /// The view switched (`onViewChange`).
    View(AssetView),
    /// The asset with this id is carried by the pointer (`draggable`), where the pointer is now:
    /// the app hands [`AssetGrid::drag_data`] to the part under it ([`crate::Tree::drag_over`]).
    Carry(String, Position),
    /// The carried asset let go of, where the pointer is: the app's drop
    /// ([`crate::Tree::drop_on`]).
    Drop(String, Position),
    /// The asset with this id picked up from the keyboard by its grip: the app hands the keys to
    /// [`AssetGrid::carry`] until it is let go or put back.
    Lift(String),
}

/// The current asset, the anchor of a run, the pointer and the scroll: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct AssetGridState {
    pub focus: AssetFocus,
    /// The current asset, by its place: where the arrows move from.
    pub current: usize,
    /// Where a run chosen with Shift starts: the last asset pressed or added.
    pub anchor: Option<usize>,
    pub hover: Option<usize>,
    pub scroll: Scroll,
    pub switch: SegmentedState,
    /// Each asset's box on screen last frame (in the list, its box's cell too).
    areas: Vec<(usize, Rect, Option<Position>)>,
    columns: u16,
    reveal: bool,
    /// The asset the main button went down on, while it is down.
    held: Option<Held<usize>>,
    /// The asset carried by the keyboard, by its place, and the carry.
    pub carry: Option<(usize, KeyCarry)>,
}

impl AssetGridState {
    pub fn new() -> AssetGridState {
        AssetGridState::default()
    }

    pub fn focused(mut self, focus: AssetFocus) -> AssetGridState {
        self.set_focus(focus);
        self
    }

    pub fn at(mut self, current: usize) -> AssetGridState {
        self.current = current;
        self.reveal = true;
        self
    }

    pub fn hovered(mut self, k: Option<usize>) -> AssetGridState {
        self.hover = k;
        self
    }

    /// The asset a drag carries, by its place, while it is dragged.
    pub fn dragging(&self) -> Option<usize> {
        self.held.filter(|h| h.dragged).map(|h| h.on)
    }

    /// The asset the keyboard carries, by its place, while it is carried.
    pub fn carrying(&self) -> Option<usize> {
        self.carry.as_ref().map(|(k, _)| *k)
    }

    pub fn set_focus(&mut self, focus: AssetFocus) {
        self.focus = focus;
        self.switch.focus = match focus {
            AssetFocus::Switch(k) => Some(k),
            _ => None,
        };
        self.reveal = true;
    }
}

/// Where the grid's pieces land.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AssetGridLayout {
    /// The bar's row, when it shows.
    pub bar: Option<Rect>,
    /// The app's toolbar: the bar's columns before the view switch.
    pub toolbar: Rect,
    /// The view switch, when it shows.
    pub switch: Option<Rect>,
    /// The tiles' or the list's room.
    pub body: Rect,
}

/// One tile, drawn alone (`AssetTile`): the thumb over the name, in its state. Its picture's
/// cells are [`AssetTile::picture_area`].
#[derive(Debug, Clone)]
pub struct AssetTile<'a> {
    look: &'a Look,
    asset: &'a Asset,
    selected: bool,
    hovered: bool,
    focused: bool,
    dragging: bool,
}

impl<'a> AssetTile<'a> {
    pub fn new(look: &'a Look, asset: &'a Asset) -> AssetTile<'a> {
        AssetTile {
            look,
            asset,
            selected: false,
            hovered: false,
            focused: false,
            dragging: false,
        }
    }

    /// Dragged: its words and icon faint in its place (40 percent has no cell form).
    pub fn dragging(mut self, on: bool) -> Self {
        self.dragging = on;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    /// Keyboard focus: the ring in the column beside each side, outside the tile.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// The thumb's rows in a tile `width` columns wide: square by the cell's shape.
    pub fn thumb_rows(width: u16) -> u16 {
        picture_rows(width.saturating_sub(2), 1.0, 1.0).max(1)
    }

    /// The rows a tile `width` columns wide takes: the thumb and the name.
    pub fn height(width: u16) -> u16 {
        AssetTile::thumb_rows(width) + 1
    }

    /// The thumb's cells in a tile drawn at `tile`: the picture's, where the asset has one. The
    /// rows above the name's, so tiles in a row share their height.
    pub fn picture_area(tile: Rect) -> Rect {
        // Every tile in a row as tall as the widest's: the thumb takes all but the name's row.
        Rect::new(
            tile.x + 1,
            tile.y,
            tile.width.saturating_sub(2),
            tile.height.saturating_sub(1).max(1),
        )
    }

    fn paint_key(&self) -> &'static str {
        match (self.selected, self.hovered) {
            (true, true) => "asset-grid.base.selected+hover.tile",
            (true, false) => "asset-grid.base.selected.tile",
            (false, true) => "asset-grid.base.hover.tile",
            (false, false) => "asset-grid.base.rest.tile",
        }
    }
}

impl Widget for &AssetTile<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let r = area.intersection(buf.area);
        if r.width < 3 || r.height < 2 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let key = self.paint_key();
        // The tile's ground: none at rest, the cells' own.
        if (self.selected || self.hovered)
            && let Some(g) = look.paint(key, "ground")
        {
            buf.set_style(r, Style::new().bg(t(g)));
        }
        // The thumb: muted, the picture's cells or the kind's icon in its middle.
        let thumb = AssetTile::picture_area(area).intersection(r);
        let muted = look
            .paint("asset-grid.base.rest.thumb", "ground")
            .unwrap_or_else(|| look.color("muted"));
        buf.set_style(thumb, Style::new().bg(t(muted)));
        for y in thumb.top()..thumb.bottom() {
            for x in thumb.left()..thumb.right() {
                buf[(x, y)].set_symbol(" ");
            }
        }
        if !self.asset.picture && thumb.height > 0 {
            let kind = self.asset.kind;
            let (x, y) = (
                thumb.x + thumb.width.saturating_sub(1) / 2,
                thumb.y + thumb.height.saturating_sub(1) / 2,
            );
            buf[(x, y)]
                .set_symbol(kind.icon(look))
                .set_fg(t(look.color(kind.ink())));
        }
        // The name, on the row under the thumb.
        let ny = thumb.bottom();
        if ny < r.bottom() {
            let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("foreground"));
            let room = r.width.saturating_sub(2) as usize;
            let name = text::truncate(&self.asset.name, room, glyphs.ellipsis);
            let style = TextRole::Help.style(look).fg(t(ink));
            buf.set_stringn(r.x + 1, ny, &name, room, style);
            if self.focused && bare {
                for x in r.x + 1..r.right() - 1 {
                    buf[(x, ny)].modifier.insert(Modifier::REVERSED);
                }
            }
        }
        // The edge while chosen: in the padding columns, on every row.
        if self.selected {
            let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("primary"));
            let es = Style::new().fg(t(edge));
            for y in r.top()..r.bottom() {
                buf[(r.x, y)].set_symbol(glyphs.edge_start).set_style(es);
                buf[(r.right() - 1, y)].set_symbol(glyphs.edge_end).set_style(es);
            }
        }
        if self.dragging {
            let faint = t(look.color("faint"));
            for y in r.top()..r.bottom() {
                for x in r.left()..r.right() {
                    buf[(x, y)].set_fg(faint).modifier.insert(Modifier::DIM);
                }
            }
        }
        // Focus: the ring beside the tile, outside it.
        if self.focused && !bare {
            let ring = look
                .ring("asset-grid.base.focus.tile", "ring")
                .unwrap_or_else(|| look.color("ring"));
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

/// The asset grid. Build it each frame with the app's assets, the ids chosen and the view; draw it
/// with its [`AssetGridState`], the toolbar in [`AssetGridLayout::toolbar`] and the pictures in
/// [`AssetGrid::pictures`].
#[derive(Debug, Clone)]
pub struct AssetGrid<'a> {
    look: &'a Look,
    items: Vec<Asset>,
    selected: Vec<String>,
    view: AssetView,
    switch: bool,
    tile_px: f64,
    label: String,
    toolbar: u16,
    empty: Option<String>,
    draggable: bool,
    words: AssetWords,
}

impl<'a> AssetGrid<'a> {
    pub fn new(look: &'a Look, items: impl IntoIterator<Item = Asset>) -> AssetGrid<'a> {
        AssetGrid {
            look,
            items: items.into_iter().collect(),
            selected: Vec::new(),
            view: AssetView::Grid,
            switch: false,
            tile_px: 88.0,
            label: String::new(),
            toolbar: 0,
            empty: None,
            draggable: false,
            words: AssetWords::default(),
        }
    }

    /// The ids chosen.
    pub fn selected<S: AsRef<str>>(mut self, ids: impl IntoIterator<Item = S>) -> Self {
        self.selected = ids.into_iter().map(|s| s.as_ref().to_string()).collect();
        self
    }

    pub fn view(mut self, view: AssetView) -> Self {
        self.view = view;
        self
    }

    /// Shows the view switch in the bar (the app hears [`AssetEvent::View`]).
    pub fn view_switch(mut self, on: bool) -> Self {
        self.switch = on;
        self
    }

    /// The narrowest a tile gets, in px, before a row holds one fewer (88).
    pub fn tile_size(mut self, px: f64) -> Self {
        self.tile_px = px;
        self
    }

    /// What the assets are (the folder they are in), said with the current one.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = words.into();
        self
    }

    /// Columns kept at the bar's start for the app's toolbar.
    pub fn toolbar(mut self, cols: u16) -> Self {
        self.toolbar = cols;
        self
    }

    /// What shows while there are no assets, in place of the empty word.
    pub fn empty(mut self, words: impl Into<String>) -> Self {
        self.empty = Some(words.into());
        self
    }

    /// A tile, or a row of the list, drags out (`draggable`): a press dragged off its cell is
    /// handed out as [`AssetEvent::Carry`] and [`AssetEvent::Drop`], for the app to give the
    /// part under the pointer.
    pub fn draggable(mut self, on: bool) -> Self {
        self.draggable = on;
        self
    }

    /// What a dragged asset carries, as kind `asset`: its name and its id.
    pub fn drag_data(&self, id: &str) -> Option<DragData> {
        let a = self.items.iter().find(|a| a.id == id)?;
        Some(DragData::new("asset", a.name.clone(), a.id.clone()))
    }

    pub fn words(mut self, words: AssetWords) -> Self {
        self.words = words;
        self
    }

    pub fn items(&self) -> &[Asset] {
        &self.items
    }

    fn chosen(&self, k: usize) -> bool {
        self.items.get(k).is_some_and(|a| self.selected.contains(&a.id))
    }

    /// The view switch, as drawn in the bar.
    pub fn switch(&self) -> Segmented<'a> {
        let g = self.look.glyphs();
        let list = match self.look.charset() {
            Charset::Unicode => "☰",
            Charset::Ascii => "=",
        };
        Segmented::new(
            self.look,
            self.words.view.clone(),
            [
                Segment::new("grid", self.words.grid.clone()).icon_only(g.layout_grid),
                Segment::new("list", self.words.list.clone()).icon_only(list),
            ],
        )
        .size(SegmentedSize::Sm)
        .value(Some(self.view.key()))
    }

    /// The bar, the switch and the body in `area`.
    pub fn layout(&self, area: Rect) -> AssetGridLayout {
        let mut l = AssetGridLayout {
            body: area,
            ..AssetGridLayout::default()
        };
        if !(self.switch || self.toolbar > 0) || area.height < 2 {
            return l;
        }
        let bar = Rect::new(area.x, area.y, area.width, 1);
        l.bar = Some(bar);
        l.body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
        let sw = if self.switch { self.switch().width() } else { 0 };
        if self.switch && sw + 2 <= area.width {
            // A column in from the end, which holds the ring of its last option.
            let s = Rect::new(area.right() - sw - 1, area.y, sw, 1);
            l.switch = Some(s);
            l.toolbar = Rect::new(area.x + 1, area.y, s.x.saturating_sub(area.x + 2), 1);
        } else {
            l.toolbar = Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1);
        }
        l.toolbar.width = l.toolbar.width.min(self.toolbar);
        l
    }

    /// How many tiles a row holds in a body `width` columns wide.
    pub fn columns(&self, width: u16) -> u16 {
        let room = width.saturating_sub(2);
        let min = cells::cols(self.tile_px).min(room.max(1));
        ((room + 1) / (min + 1)).max(1)
    }

    /// Each tile's place in a grid `room` (a column in from each side already), its top at
    /// `room.y`, as tall as the tiles need.
    fn tiles_in(&self, room: Rect) -> Vec<Rect> {
        let n = ((room.width + 1) / (cells::cols(self.tile_px).min(room.width.max(1)) + 1)).max(1);
        let gaps = n - 1;
        let shared = room.width.saturating_sub(gaps);
        let (base, extra) = (shared / n, shared % n);
        let widths: Vec<u16> = (0..n).map(|c| base + u16::from(c < extra)).collect();
        let h = AssetTile::height(widths[0]);
        (0..self.items.len())
            .map(|k| {
                let (row, col) = (k as u16 / n, k as u16 % n);
                let x = room.x + widths[..col as usize].iter().map(|w| w + 1).sum::<u16>();
                Rect::new(x, room.y + row * h, widths[col as usize], h)
            })
            .collect()
    }

    /// The rows the body takes, all of it, at `width` columns.
    pub fn body_rows(&self, width: u16) -> u16 {
        match self.view {
            _ if self.items.is_empty() => 1,
            AssetView::Grid => self
                .tiles_in(Rect::new(1, 0, width.saturating_sub(2), 0))
                .last()
                .map_or(0, |r| r.bottom()),
            AssetView::List => self.items.len() as u16 + 1,
        }
    }

    /// The rows it takes at `width` columns with nothing cut.
    pub fn height(&self, width: u16) -> u16 {
        u16::from(self.switch || self.toolbar > 0) + self.body_rows(width)
    }

    /// The thumb cells of each asset with a picture, in a grid drawn last frame with this state:
    /// the app's to draw, after the grid. Only the tiles in view, cut to it.
    pub fn pictures(&self, state: &AssetGridState) -> Vec<(usize, Rect)> {
        if self.view != AssetView::Grid {
            return Vec::new();
        }
        let view = state.scroll.view();
        state
            .areas
            .iter()
            .filter(|(k, _, _)| self.items.get(*k).is_some_and(|a| a.picture))
            .map(|&(k, r, _)| (k, AssetTile::picture_area(r).intersection(view)))
            .filter(|(_, r)| !r.is_empty())
            .collect()
    }

    /// What the status line says on focus: the view switch's tip, or the current asset's name and
    /// kind after the label.
    pub fn tip(&self, state: &AssetGridState) -> Option<String> {
        // The copy that follows the pointer: the asset's name.
        if let Some(k) = state.dragging().or(state.carrying()) {
            return self.items.get(k).map(|a| a.name.clone());
        }
        match state.focus {
            AssetFocus::Grip => self.items.get(state.current).map(|a| self.words.drag(&a.name)),
            AssetFocus::Switch(_) if self.switch => self.switch().tip(&state.switch),
            AssetFocus::Assets => {
                let a = self.items.get(state.current)?;
                let what = format!("{}, {}", a.name, self.words.of(a.kind));
                Some(if self.label.is_empty() {
                    what
                } else {
                    format!("{}: {what}", self.label)
                })
            }
            _ => None,
        }
    }

    /// The ids at these places, in the order shown.
    fn ids(&self, mut places: Vec<usize>) -> Vec<String> {
        places.sort_unstable();
        places.dedup();
        places
            .into_iter()
            .filter_map(|k| self.items.get(k).map(|a| a.id.clone()))
            .collect()
    }

    fn chosen_places(&self) -> Vec<usize> {
        (0..self.items.len()).filter(|&k| self.chosen(k)).collect()
    }

    /// Adds the asset at `k` to the choice or takes it away (Space, Mod with a press).
    fn toggle(&self, state: &mut AssetGridState, k: usize) -> AssetEvent {
        let mut places = self.chosen_places();
        match places.iter().position(|&p| p == k) {
            Some(i) => {
                places.remove(i);
            }
            None => places.push(k),
        }
        state.anchor = Some(k);
        AssetEvent::Select(self.ids(places))
    }

    /// Chooses the run from the anchor to `k` (Shift).
    fn run(&self, state: &mut AssetGridState, k: usize) -> AssetEvent {
        let from = state
            .anchor
            .or_else(|| self.chosen_places().last().copied())
            .unwrap_or(state.current);
        state.anchor = Some(from);
        let (a, b) = (from.min(k), from.max(k));
        AssetEvent::Select(self.ids((a..=b).collect()))
    }

    /// The place an arrow key reaches from `at` (the spec's grid step): Left and Right a tile, Up
    /// and Down a row (staying put at the first or last), Home and End the ends.
    fn step(&self, key: Key, at: usize, columns: usize) -> Option<usize> {
        let n = self.items.len();
        if n == 0 {
            return None;
        }
        let across = columns.max(1);
        Some(match key {
            Key::Left => at.saturating_sub(1),
            Key::Right => (at + 1).min(n - 1),
            Key::Up => at.checked_sub(across).unwrap_or(at),
            Key::Down if at + across < n => at + across,
            Key::Down => at,
            Key::Home => 0,
            Key::End => n - 1,
            _ => return None,
        })
    }

    /// Answer a key. On the switch, its own keys, Tab on to the assets. On the assets, the spec's
    /// keys; Tab leaves (the grid is one stop), Shift+Tab back to the switch.
    pub fn handle(&self, state: &mut AssetGridState, key: KeyPress) -> AssetEvent {
        if key.alt {
            return AssetEvent::Ignored;
        }
        match state.focus {
            AssetFocus::None => AssetEvent::Ignored,
            AssetFocus::Switch(_) => {
                let ev = self.switch().handle(&mut state.switch, key);
                match ev {
                    SegmentedEvent::Ignored if key.is(Key::Tab) => {
                        state.set_focus(AssetFocus::Assets);
                        AssetEvent::Moved
                    }
                    SegmentedEvent::Ignored => AssetEvent::Ignored,
                    SegmentedEvent::ValueChange(v) => {
                        state.focus = AssetFocus::Switch(state.switch.focus.unwrap_or(0));
                        AssetEvent::View(if v == "list" { AssetView::List } else { AssetView::Grid })
                    }
                    _ => {
                        state.focus = AssetFocus::Switch(state.switch.focus.unwrap_or(0));
                        AssetEvent::Moved
                    }
                }
            }
            AssetFocus::Assets => self.key_on_assets(state, key),
            AssetFocus::Grip => self.key_on_grip(state, key),
        }
    }

    /// Whether the tiles have grips: `draggable`, in the grid view.
    fn has_grips(&self) -> bool {
        self.draggable && self.view == AssetView::Grid && !self.items.is_empty()
    }

    /// A key on the current tile's grip: Space or Enter picks the asset up, Shift+Tab goes back to
    /// the tile, Tab leaves.
    fn key_on_grip(&self, state: &mut AssetGridState, key: KeyPress) -> AssetEvent {
        if !self.has_grips() {
            state.set_focus(AssetFocus::Assets);
            return AssetEvent::Ignored;
        }
        state.current = state.current.min(self.items.len() - 1);
        match key.key {
            Key::BackTab => {
                state.set_focus(AssetFocus::Assets);
                AssetEvent::Moved
            }
            Key::Enter | Key::Char(' ') if !key.ctrl => {
                let k = state.current;
                let (Some(drag), Some(from)) = (self.drag_data(&self.items[k].id), self.grip_area(state)) else {
                    return AssetEvent::Ignored;
                };
                state.carry = Some((k, KeyCarry::new(drag, from)));
                AssetEvent::Lift(self.items[k].id.clone())
            }
            _ => AssetEvent::Ignored,
        }
    }

    /// The current tile's grip as drawn last frame, while the tiles have grips.
    pub fn grip_area(&self, state: &AssetGridState) -> Option<Rect> {
        if !self.has_grips() {
            return None;
        }
        let (_, r, _) = state.areas.iter().find(|(k, _, _)| *k == state.current)?;
        (r.width >= 4).then(|| Rect::new(r.right() - 2, r.y, 1, 1))
    }

    /// A key while the keyboard carries an asset ([`AssetEvent::Lift`]), `places` the cells that
    /// take it now ([`crate::Tree::carry_targets`]): the arrows carry it, Space or Enter lets it
    /// go, Escape puts it back; the carry ends with either, focus back on the grip.
    pub fn carry(&self, state: &mut AssetGridState, key: KeyPress, places: &[Rect]) -> CarryEvent {
        let Some((_, carry)) = state.carry.as_mut() else {
            return CarryEvent::Ignored;
        };
        let ev = carry.key(key, places);
        if matches!(ev, CarryEvent::Drop(_) | CarryEvent::Cancel) {
            state.carry = None;
        }
        ev
    }

    fn key_on_assets(&self, state: &mut AssetGridState, key: KeyPress) -> AssetEvent {
        let n = self.items.len();
        if key.is(Key::BackTab) && self.switch {
            state.set_focus(AssetFocus::Switch(1));
            return AssetEvent::Moved;
        }
        if key.is(Key::Tab) && self.has_grips() {
            state.set_focus(AssetFocus::Grip);
            return AssetEvent::Moved;
        }
        if n == 0 {
            return AssetEvent::Ignored;
        }
        state.current = state.current.min(n - 1);
        let at = state.current;
        if key.ctrl {
            return match key.key {
                Key::Char('a' | 'A') => AssetEvent::Select(self.ids((0..n).collect())),
                _ => AssetEvent::Ignored,
            };
        }
        let columns = match self.view {
            AssetView::Grid => state.columns.max(1) as usize,
            AssetView::List => 1,
        };
        if let Some(to) = self.step(key.key, at, columns) {
            state.current = to;
            state.reveal = true;
            if key.shift {
                return self.run(state, to);
            }
            return AssetEvent::Moved;
        }
        match key.key {
            Key::Char(' ') => self.toggle(state, at),
            Key::Enter => AssetEvent::Open(self.items[at].id.clone()),
            Key::PageUp | Key::PageDown if state.scroll.key(key) => AssetEvent::Scrolled,
            _ => AssetEvent::Ignored,
        }
    }

    /// A pointer event on the grid drawn last frame: the switch's first; the wheel scrolls; a
    /// press on a tile chooses it alone, in the list a press on a row opens it and on its box adds
    /// it or takes it away.
    pub fn pointer(&self, state: &mut AssetGridState, p: Pointer) -> AssetEvent {
        if self.switch && state.switch.option_at(p.at).is_some() {
            let ev = self.switch().pointer(&mut state.switch, p);
            if let SegmentedEvent::ValueChange(v) = ev {
                state.focus = AssetFocus::Switch(state.switch.focus.unwrap_or(0));
                return AssetEvent::View(if v == "list" { AssetView::List } else { AssetView::Grid });
            }
            return AssetEvent::Hovered;
        }
        // A press held on an asset: dragged off its cell, it is carried until the release.
        if let Some(mut held) = state.held {
            match p.kind {
                PointerKind::Drag => {
                    if !self.draggable || !held.drag(&p) {
                        return AssetEvent::Ignored;
                    }
                    state.held = Some(held);
                    return match self.items.get(held.on) {
                        Some(a) => AssetEvent::Carry(a.id.clone(), p.at),
                        None => AssetEvent::Ignored,
                    };
                }
                PointerKind::Release => {
                    state.held = None;
                    return match self.items.get(held.on) {
                        Some(a) if held.dragged => AssetEvent::Drop(a.id.clone(), p.at),
                        _ => AssetEvent::Ignored,
                    };
                }
                _ => {}
            }
        }
        if state.scroll.pointer(p) {
            return AssetEvent::Scrolled;
        }
        let under = state.areas.iter().find(|(_, r, _)| r.contains(p.at)).copied();
        match p.kind {
            PointerKind::Move => {
                let k = under.map(|(k, _, _)| k);
                if k != state.hover {
                    state.hover = k;
                    return AssetEvent::Hovered;
                }
                AssetEvent::Ignored
            }
            PointerKind::Press => match under {
                Some((k, _, boxed)) => {
                    state.focus = AssetFocus::Assets;
                    state.switch.focus = None;
                    state.current = k;
                    state.held = Some(Held::new(k, &p));
                    // Mod (Ctrl) adds or takes away, Shift chooses the run, where the terminal
                    // reports them; a double click opens.
                    if p.shift {
                        return self.run(state, k);
                    }
                    if p.ctrl || (self.view == AssetView::List && boxed == Some(p.at)) {
                        return self.toggle(state, k);
                    }
                    state.anchor = Some(k);
                    if self.view == AssetView::List || p.is_double() {
                        return AssetEvent::Open(self.items[k].id.clone());
                    }
                    AssetEvent::Select(self.ids(vec![k]))
                }
                None => AssetEvent::Ignored,
            },
            _ => AssetEvent::Ignored,
        }
    }

    fn draw_grid(&self, buf: &mut Buffer, room: Rect, state: &AssetGridState) {
        let focused = state.focus == AssetFocus::Assets;
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        for (k, r) in self.tiles_in(room).into_iter().enumerate() {
            let carried = state.dragging() == Some(k) || state.carrying() == Some(k);
            let tile = AssetTile::new(self.look, &self.items[k])
                .selected(self.chosen(k))
                .hovered(state.hover == Some(k))
                .focused(focused && state.current == k)
                .dragging(carried);
            tile.render(r, buf);
            // The grip in its top right corner, a column in, on a card wash: on the current tile
            // while the grid has focus, and under the pointer.
            let on_grip = state.focus == AssetFocus::Grip && state.current == k;
            let shown = (focused || on_grip) && state.current == k || state.hover == Some(k);
            if self.has_grips() && shown && !carried && r.width >= 4 && buf.area.contains(Position::new(r.x, r.y)) {
                let x = r.right() - 2;
                let ground = t(look.color("card"));
                let ink = t(look.color(if on_grip { "foreground" } else { "muted-foreground" }));
                let mut st = Style::new().fg(ink).bg(ground);
                if on_grip && look.depth() == Depth::None {
                    st = st.add_modifier(Modifier::REVERSED);
                }
                buf[(x, r.y)].set_symbol(look.glyphs().grip).set_style(st);
                if on_grip && look.depth() != Depth::None {
                    let ring = Style::new().fg(t(look.color("ring")));
                    buf[(x - 1, r.y)].set_symbol(look.glyphs().ring_start).set_style(ring);
                    buf[(x + 1, r.y)].set_symbol(look.glyphs().ring_end).set_style(ring);
                }
            }
        }
    }

    fn kind_width(&self) -> u16 {
        self.items
            .iter()
            .map(|a| text::width(self.words.of(a.kind)) as u16)
            .chain([text::width(&self.words.kind) as u16])
            .max()
            .unwrap_or(0)
    }

    /// The list's columns in `room`: the box's, the icon's, the name's start and width, the kind's.
    fn list_columns(&self, room: Rect) -> (u16, u16, u16, u16, u16) {
        let pad = cells::by_density(self.look, 2, 1);
        let kw = self.kind_width();
        let bx = room.x + pad;
        let icon = bx + 2;
        let name = icon + 2;
        let kind = room.right().saturating_sub(pad + kw).max(name + 1);
        (bx, icon, name, kind.saturating_sub(name + 2).max(1), kind)
    }

    fn draw_list(&self, buf: &mut Buffer, room: Rect, state: &AssetGridState) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let (bx, icon, name, name_w, kind) = self.list_columns(room);
        let head = TextRole::ColumnHead.style(look).fg(look.token("muted-foreground"));
        buf.set_string(name, room.y, &self.words.name, head);
        if kind < room.right() {
            buf.set_stringn(kind, room.y, &self.words.kind, (room.right() - kind) as usize, head);
        }
        let focused = state.focus == AssetFocus::Assets;
        for (k, a) in self.items.iter().enumerate() {
            let y = room.y + 1 + k as u16;
            if y >= room.bottom() {
                break;
            }
            let row = Rect::new(room.x, y, room.width, 1);
            let on = self.chosen(k);
            let hovered = state.hover == Some(k);
            let tile = AssetTile::new(look, a).selected(on).hovered(hovered);
            let key = tile.paint_key();
            if (on || hovered)
                && let Some(g) = look.paint(key, "ground")
            {
                buf.set_style(row, Style::new().bg(t(g)));
            }
            let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("foreground"));
            let checkbox = if on { glyphs.checkbox_on } else { glyphs.checkbox_off };
            let box_ink = if on {
                look.color("primary")
            } else {
                look.color("muted-foreground")
            };
            buf[(bx, y)].set_symbol(checkbox).set_fg(t(box_ink));
            buf[(icon, y)]
                .set_symbol(a.kind.icon(look))
                .set_fg(t(look.color(a.kind.ink())));
            let words = text::truncate(&a.name, name_w as usize, glyphs.ellipsis);
            let mut style = TextRole::Body.style(look).fg(t(ink));
            if bare && on {
                style = style.add_modifier(Modifier::BOLD);
            }
            buf.set_stringn(name, y, &words, name_w as usize, style);
            if kind < room.right() {
                let kw = TextRole::Body.style(look).fg(look.token("muted-foreground"));
                buf.set_stringn(kind, y, self.words.of(a.kind), (room.right() - kind) as usize, kw);
            }
            if state.dragging() == Some(k) {
                let faint = t(look.color("faint"));
                for x in row.left()..row.right() {
                    buf[(x, y)].set_fg(faint).modifier.insert(Modifier::DIM);
                }
            }
            if focused && state.current == k {
                if bare {
                    for x in name..name + text::width(&words) as u16 {
                        buf[(x, y)].modifier.insert(Modifier::REVERSED);
                    }
                } else {
                    let ring = look
                        .ring("asset-grid.base.focus.tile", "ring")
                        .unwrap_or_else(|| look.color("ring"));
                    let rs = Style::new().fg(t(ring));
                    buf[(room.x, y)].set_symbol(glyphs.ring_start).set_style(rs);
                    buf[(room.right() - 1, y)].set_symbol(glyphs.ring_end).set_style(rs);
                }
            }
        }
    }
}

impl StatefulWidget for &AssetGrid<'_> {
    type State = AssetGridState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut AssetGridState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let l = self.layout(area);
        if let Some(s) = l.switch {
            let seg = self.switch();
            StatefulWidget::render(&seg, s, buf, &mut state.switch);
        }
        let body = l.body;
        if body.height == 0 {
            return;
        }
        if self.items.is_empty() {
            let words = self.empty.as_deref().unwrap_or(&self.words.empty);
            let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
            buf.set_stringn(body.x + 1, body.y, words, body.width.saturating_sub(2) as usize, style);
            return;
        }
        let rows = self.body_rows(body.width);
        let room = Scroll::content_area(body, rows);
        state.columns = self.columns(room.width);
        // Keep the current asset in view once it moved.
        let current = state.current.min(self.items.len() - 1);
        let places: Vec<Rect> = match self.view {
            AssetView::Grid => self.tiles_in(Rect::new(room.x + 1, room.y, room.width.saturating_sub(2), 0)),
            AssetView::List => (0..self.items.len() as u16)
                .map(|k| Rect::new(room.x, room.y + 1 + k, room.width, 1))
                .collect(),
        };
        let mut scroll = state.scroll;
        if std::mem::take(&mut state.reveal) && rows > body.height {
            let p = places[current];
            let y = p.y - room.y;
            if y < scroll.top {
                scroll.top = y;
            } else if y + p.height > scroll.top + body.height {
                scroll.top = y + p.height - body.height;
            }
        }
        let st = &*state;
        scroll.render(look, buf, body, rows, |b, r| match self.view {
            AssetView::Grid => self.draw_grid(b, Rect::new(r.x + 1, r.y, r.width.saturating_sub(2), r.height), st),
            AssetView::List => self.draw_list(b, r, st),
        });
        state.scroll = scroll;
        let top = scroll.top;
        let view = scroll.view();
        let (bx, ..) = self.list_columns(room);
        for (k, p) in places.into_iter().enumerate() {
            if p.bottom() <= room.y + top || p.y >= room.y + top + view.height {
                continue;
            }
            let shown = Rect::new(p.x, p.y.saturating_sub(top), p.width, p.height);
            let cut = shown.intersection(view);
            let boxed = (self.view == AssetView::List).then(|| Position::new(bx, cut.y));
            state.areas.push((k, cut, boxed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::Scheme;
    use ratatui::layout::Position;

    fn look() -> Look {
        Look::new("tidevann", Scheme::Dark).unwrap()
    }

    fn assets() -> Vec<Asset> {
        vec![
            Asset::new("pier", "Pier scene", AssetKind::Scene),
            Asset::new("planks", "Planks", AssetKind::Material),
            Asset::new("foghorn", "foghorn", AssetKind::Audio),
            Asset::new("beam", "beam.lua", AssetKind::Script),
            Asset::new("skiff", "Skiff", AssetKind::Prefab),
            Asset::new("dusk", "Dusk", AssetKind::Sky).picture(true),
        ]
    }

    fn draw(grid: &AssetGrid, st: &mut AssetGridState, w: u16, h: u16) -> Buffer {
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        grid.render(buf.area, &mut buf, st);
        buf
    }

    #[test]
    fn tiles_share_the_row_at_the_least_width() {
        let look = look();
        let grid = AssetGrid::new(&look, assets());
        // 60 columns less the ring columns: 58, ten columns a tile and one between: five a row.
        assert_eq!(grid.columns(60), 5);
        let tiles = grid.tiles_in(Rect::new(1, 0, 58, 0));
        assert_eq!(
            tiles[0].width + tiles[1].width + tiles[4].width + 4 + tiles[2].width + tiles[3].width,
            58
        );
        // A tile of 11 columns: a 9-column thumb is 5 rows, and the name.
        assert_eq!(tiles[0].height, AssetTile::thumb_rows(tiles[0].width) + 1);
        assert_eq!(tiles[5].y, tiles[0].height);
    }

    #[test]
    fn arrows_move_and_shift_chooses_a_run() {
        let look = look();
        let grid = AssetGrid::new(&look, assets()).selected(["planks"]);
        let mut st = AssetGridState::new().focused(AssetFocus::Assets).at(1);
        draw(&grid, &mut st, 60, 20);
        assert_eq!(grid.handle(&mut st, KeyPress::new(Key::Right)), AssetEvent::Moved);
        assert_eq!(st.current, 2);
        // Down a row from the third of five: past the last, it stays put.
        assert_eq!(grid.handle(&mut st, KeyPress::new(Key::Down)), AssetEvent::Moved);
        assert_eq!(st.current, 2);
        let mut shift = KeyPress::new(Key::Right);
        shift.shift = true;
        assert_eq!(
            grid.handle(&mut st, shift),
            AssetEvent::Select(vec!["planks".into(), "foghorn".into(), "beam".into()])
        );
        let mut all = KeyPress::new(Key::Char('a'));
        all.ctrl = true;
        let AssetEvent::Select(ids) = grid.handle(&mut st, all) else {
            panic!("Ctrl+A chooses")
        };
        assert_eq!(ids.len(), 6);
    }

    #[test]
    fn space_toggles_and_enter_opens() {
        let look = look();
        let grid = AssetGrid::new(&look, assets()).selected(["planks"]);
        let mut st = AssetGridState::new().focused(AssetFocus::Assets).at(3);
        assert_eq!(
            grid.handle(&mut st, KeyPress::new(Key::Char(' '))),
            AssetEvent::Select(vec!["planks".into(), "beam".into()])
        );
        assert_eq!(st.anchor, Some(3));
        assert_eq!(
            grid.handle(&mut st, KeyPress::new(Key::Enter)),
            AssetEvent::Open("beam".into())
        );
    }

    #[test]
    fn a_press_chooses_alone_and_the_switch_switches() {
        let look = look();
        let grid = AssetGrid::new(&look, assets())
            .selected(["planks", "pier"])
            .view_switch(true);
        let mut st = AssetGridState::new();
        draw(&grid, &mut st, 60, 20);
        let at = st.areas[4].1;
        let press = Pointer::new(PointerKind::Press, Position::new(at.x + 2, at.y + 1));
        assert_eq!(grid.pointer(&mut st, press), AssetEvent::Select(vec!["skiff".into()]));
        assert_eq!(st.focus, AssetFocus::Assets);
        let s = st.switch.areas()[1];
        let press = Pointer::new(PointerKind::Press, Position::new(s.x, s.y));
        assert_eq!(grid.pointer(&mut st, press), AssetEvent::View(AssetView::List));
    }

    #[test]
    fn tab_runs_from_the_switch_to_the_assets_and_out() {
        let look = look();
        let grid = AssetGrid::new(&look, assets()).view_switch(true);
        let mut st = AssetGridState::new().focused(AssetFocus::Switch(0));
        assert_eq!(grid.handle(&mut st, KeyPress::new(Key::Tab)), AssetEvent::Moved);
        assert_eq!(st.focus, AssetFocus::Switch(1));
        assert_eq!(grid.handle(&mut st, KeyPress::new(Key::Tab)), AssetEvent::Moved);
        assert_eq!(st.focus, AssetFocus::Assets);
        assert_eq!(grid.handle(&mut st, KeyPress::new(Key::Tab)), AssetEvent::Ignored);
        assert_eq!(grid.handle(&mut st, KeyPress::new(Key::BackTab)), AssetEvent::Moved);
        assert_eq!(st.focus, AssetFocus::Switch(1));
    }

    #[test]
    fn the_list_opens_on_a_press_and_its_box_toggles() {
        let look = look();
        let grid = AssetGrid::new(&look, assets()).view(AssetView::List);
        let mut st = AssetGridState::new();
        draw(&grid, &mut st, 60, 20);
        let (_, r, boxed) = st.areas[3];
        let press = |at: Position| Pointer::new(PointerKind::Press, at);
        assert_eq!(
            grid.pointer(&mut st, press(Position::new(r.x + 10, r.y))),
            AssetEvent::Open("beam".into())
        );
        assert_eq!(
            grid.pointer(&mut st, press(boxed.unwrap())),
            AssetEvent::Select(vec!["beam".into()])
        );
    }

    #[test]
    fn a_tall_grid_scrolls_to_the_current_tile() {
        let look = look();
        let many: Vec<Asset> = (0..30)
            .map(|k| Asset::new(format!("a{k}"), format!("asset {k}"), AssetKind::Material))
            .collect();
        let grid = AssetGrid::new(&look, many);
        let mut st = AssetGridState::new().focused(AssetFocus::Assets).at(29);
        draw(&grid, &mut st, 60, 12);
        assert!(st.scroll.top > 0);
        assert!(st.areas.iter().any(|(k, _, _)| *k == 29));
        // The picture's cells are only handed over for an asset that has one.
        assert!(grid.pictures(&st).is_empty());
    }

    #[test]
    fn words_by_id() {
        let w = AssetWords::default();
        assert_eq!(w.by_id("assetGrid.kinds.sky"), Some("Sky"));
        assert_eq!(w.by_id("assetGrid.kinds.other"), Some("File"));
        assert_eq!(w.by_id("assetGrid.empty"), Some("Nothing here."));
        assert_eq!(w.drag("beam.lua"), "Drag beam.lua");
    }
}
