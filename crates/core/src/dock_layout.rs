//! DockLayout, from sokkel-design `parts/dock-layout`.
//!
//! An editor's workspace: panes on the left, the right and the bottom around the documents, each a
//! [`PaneTabs`] strip over its shown panel. A pane folds to a strip of its panels' icons, a tab is
//! carried to another pane, a pane takes the whole workspace until Escape, a pane's edge resizes
//! it, and a panel closes and comes back through the add menu; the pane menu does every move. The
//! layout is plain data ([`DockValue`]) the app holds: every change comes back whole
//! ([`DockEvent::Change`]), made by [`DockValue::reduce`], which an app may call itself.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c53):
//!
//! - **The panes.** A side pane is its size in columns (280 and 300 px: 33 and 36), the bottom
//!   pane its size in rows (200 px: 12), on `sidebar`, its last column (or the bottom's first row)
//!   the rule toward the documents in the pane's `rule`, which is also its resize edge. Inside, a
//!   [`PaneTabs`] strip at `sm` (two rows), its end three columns for the fold button, then the
//!   shown panel's rows, the app's. A side pane is held to half the workspace less 10 columns
//!   (80 px), the bottom pane to its height less 10 rows (160 px).
//! - **The edge.** Focused or hovered, `scroll-thumb` in `primary` down (or across) the rule, as the
//!   rail's edge; without color the focus ring's glyph. The arrows step 16 px (2 columns, a row at
//!   the bottom), Home and End to the least and the most, Enter back to the side's default.
//! - **A folded pane.** A strip at its edge on `sidebar` with the pane's rule: a side strip three
//!   columns and its rule (4 px of inset is no cell), the open button at its top, then a button a
//!   row for each panel (2 px apart is no row), the panel's icon, or its title in upper case down
//!   the column where it has none; the bottom strip a row under its rule, the buttons across a
//!   column apart, a title in upper case across. A side strip's open button is the other way's
//!   `panel-left-*` glyph, the bottom's `chevron-up`; a pane's fold button `panel-left-close`, its
//!   mirror, or `chevron-down`; restore `minimize-2`, pressed.
//! - **Carrying a tab.** Space or Enter on the shown tab picks it up; the arrows go to the nearest
//!   tab, pane, strip or drop edge that way, Space or Enter lets it go, Escape puts it back. The
//!   tab is drawn in `faint` (no half opacity in a cell); before a tab it would land in front of,
//!   `focus-mark` in the insert's `primary` in the cell before the tab; over a pane, a strip or a
//!   drop edge, the place's hover ground with the ring's glyphs in its first and last columns. An
//!   empty pane shows its drop edge while a tab is carried: 4 columns at a side (32 px), 2 rows at
//!   the bottom, the drop word on it in upper case, down a side's column.
//! - **The phone.** Below 90 columns (breakpoint-md) the side panes stand as their strips whatever
//!   the layout says; a strip's button opens its pane over the documents from its edge, at its
//!   size, at most the workspace less 6 columns (48 px); Escape, its fold button or a press beside
//!   it folds it again. No edge is drawn.
//! - **Tooltips.** A strip button's title, the fold, restore and open buttons' words and a carried
//!   tab's place are said in the status line (principle 23).
//! - **The pointer** (proposal c84). A tab pressed and dragged off its cell is carried, as from
//!   the keyboard, to the place under the pointer (a tab, an open pane, a strip, a drop edge);
//!   over none it would go back, and the status line says its title alone, the web's drag copy.
//!   Let go, it lands; Escape puts it back. A double click on a tab maximizes its pane or gives it
//!   back; on an edge it gives the pane its side's default size.
//! - **Kept under an id.** A terminal has no browser storage: [`crate::app::read_dock_layout`]
//!   and [`crate::app::write_dock_layout`] keep the layout (in the web's shape,
//!   [`DockValue::to_json`]) under `dock-layout.<id>` beside the app's kept look.

use crate::button::{Button, ButtonSize, ButtonVariant, Tip};
use crate::cells::{self, MD_COLS};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::pane_tabs::{PaneAction, PaneEvent, PaneFocus, PaneSide, PaneSize, PaneTab, PaneTabs, PaneTabsState};
use crate::popup::{Item, PopupRow};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{StatefulWidget, Widget};

/// A side of the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockSide {
    Left,
    Right,
    Bottom,
}

impl DockSide {
    /// The sides in the order the pane menu offers them.
    pub const ALL: [DockSide; 3] = [DockSide::Left, DockSide::Right, DockSide::Bottom];

    pub fn key(self) -> &'static str {
        match self {
            DockSide::Left => "left",
            DockSide::Right => "right",
            DockSide::Bottom => "bottom",
        }
    }

    fn at(self) -> usize {
        match self {
            DockSide::Left => 0,
            DockSide::Right => 1,
            DockSide::Bottom => 2,
        }
    }

    /// Its size in px when the layout gives none.
    pub fn default_px(self) -> u32 {
        match self {
            DockSide::Left => 280,
            DockSide::Right => 300,
            DockSide::Bottom => 200,
        }
    }

    /// The least it drags to, in px.
    pub fn min_px(self) -> u32 {
        match self {
            DockSide::Bottom => 80,
            _ => 160,
        }
    }

    fn pane_side(self) -> PaneSide {
        match self {
            DockSide::Left => PaneSide::Left,
            DockSide::Right => PaneSide::Right,
            DockSide::Bottom => PaneSide::Bottom,
        }
    }
}

/// A px length across in columns, down in rows.
fn cells_of(side: DockSide, px: u32) -> u16 {
    match side {
        DockSide::Bottom => ((px as f64 / cells::PX_PER_ROW).round() as u16).max(1),
        _ => cells::cols(px as f64),
    }
}

/// One pane in the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockPane {
    /// Its panels by id, in order.
    pub panels: Vec<String>,
    /// The panel shown.
    pub active: Option<String>,
    /// Its width (a side) or height (the bottom), in px; 0 takes the side's default.
    pub size: u32,
    pub folded: bool,
}

impl DockPane {
    pub fn new<S: AsRef<str>>(panels: impl IntoIterator<Item = S>) -> DockPane {
        DockPane {
            panels: panels.into_iter().map(|s| s.as_ref().to_string()).collect(),
            active: None,
            size: 0,
            folded: false,
        }
    }

    pub fn active(mut self, id: &str) -> Self {
        self.active = Some(id.to_string());
        self
    }

    pub fn size(mut self, px: u32) -> Self {
        self.size = px;
        self
    }

    pub fn folded(mut self, on: bool) -> Self {
        self.folded = on;
        self
    }

    fn without(&self, panel: &str) -> DockPane {
        let Some(at) = self.panels.iter().position(|p| p == panel) else {
            return self.clone();
        };
        let mut next = self.clone();
        next.panels.remove(at);
        if self.active.as_deref() == Some(panel) {
            next.active = next.panels.get(at.saturating_sub(1)).cloned();
        }
        next
    }
}

/// The layout: the three panes, the maximized one, the closed panels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockValue {
    pub left: DockPane,
    pub right: DockPane,
    pub bottom: DockPane,
    pub maximized: Option<DockSide>,
    pub closed: Vec<String>,
}

impl Default for DockValue {
    fn default() -> DockValue {
        DockValue {
            left: DockPane::new(Vec::<String>::new()),
            right: DockPane::new(Vec::<String>::new()),
            bottom: DockPane::new(Vec::<String>::new()),
            maximized: None,
            closed: Vec::new(),
        }
    }
}

/// One change a person makes to the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DockAction {
    /// Shows a panel in its pane, opening the pane if it is folded.
    Show(String),
    /// Puts a panel, from a pane or from the closed ones, into a pane at a place (`None` the end),
    /// shows it there and opens that pane; out of a maximized pane, it restores it.
    Move {
        panel: String,
        to: DockSide,
        at: Option<usize>,
    },
    /// Folds a pane to its strip, or opens it (`false`).
    Fold(DockSide, bool),
    /// Opens a folded pane, at a panel when one is given.
    Open(DockSide, Option<String>),
    /// Gives a pane the whole workspace, or restores with `None`.
    Maximize(Option<DockSide>),
    /// Closes a panel, kept among the closed ones.
    Close(String),
    /// Sets a pane's size in px, no less than its least.
    Resize(DockSide, u32),
}

impl DockValue {
    /// The layout as the web keeps it (sokkel-ui's `DockLayoutValue`): each side's panels, shown
    /// panel, size and folded state, the maximized side and the closed panels.
    pub fn to_json(&self) -> serde_json::Value {
        let pane = |p: &DockPane| {
            serde_json::json!({
                "panels": p.panels,
                "active": p.active,
                "size": p.size,
                "folded": p.folded,
            })
        };
        serde_json::json!({
            "left": pane(&self.left),
            "right": pane(&self.right),
            "bottom": pane(&self.bottom),
            "maximized": self.maximized.map(DockSide::key),
            "closed": self.closed,
        })
    }

    /// A layout read back from [`DockValue::to_json`]'s form, any field left out; `None` where it
    /// is not one (a side whose panels are not a list of ids), as the web's `parseDockLayout`.
    /// Make it whole ([`DockValue::whole`], which [`DockLayout::new`] does) before use.
    pub fn from_json(v: &serde_json::Value) -> Option<DockValue> {
        let v = v.as_object()?;
        let ids = |x: Option<&serde_json::Value>| -> Option<Vec<String>> {
            match x {
                None | Some(serde_json::Value::Null) => Some(Vec::new()),
                Some(serde_json::Value::Array(a)) => a.iter().map(|i| i.as_str().map(str::to_string)).collect(),
                _ => None,
            }
        };
        let pane = |key: &str| -> Option<DockPane> {
            let Some(p) = v.get(key) else {
                return Some(DockPane::new(Vec::<String>::new()));
            };
            let p = p.as_object()?;
            Some(DockPane {
                panels: ids(p.get("panels"))?,
                active: p.get("active").and_then(|a| a.as_str()).map(str::to_string),
                size: p
                    .get("size")
                    .and_then(|n| n.as_f64())
                    .map_or(0, |n| n.max(0.0).round() as u32),
                folded: p.get("folded").and_then(|f| f.as_bool()).unwrap_or(false),
            })
        };
        Some(DockValue {
            left: pane("left")?,
            right: pane("right")?,
            bottom: pane("bottom")?,
            maximized: v
                .get("maximized")
                .and_then(|m| m.as_str())
                .and_then(|m| DockSide::ALL.into_iter().find(|s| s.key() == m)),
            closed: ids(v.get("closed")).unwrap_or_default(),
        })
    }

    /// Every panel in the left pane.
    pub fn new<S: AsRef<str>>(ids: impl IntoIterator<Item = S>) -> DockValue {
        DockValue::default().whole(ids)
    }

    pub fn pane(&self, side: DockSide) -> &DockPane {
        match side {
            DockSide::Left => &self.left,
            DockSide::Right => &self.right,
            DockSide::Bottom => &self.bottom,
        }
    }

    fn pane_mut(&mut self, side: DockSide) -> &mut DockPane {
        match side {
            DockSide::Left => &mut self.left,
            DockSide::Right => &mut self.right,
            DockSide::Bottom => &mut self.bottom,
        }
    }

    /// The layout made whole for the panels the app has: panels it does not know dropped, each
    /// placed once, one it places nowhere added at the left pane's end, every pane with a shown
    /// panel and a size.
    pub fn whole<S: AsRef<str>>(&self, ids: impl IntoIterator<Item = S>) -> DockValue {
        let ids: Vec<String> = ids.into_iter().map(|s| s.as_ref().to_string()).collect();
        let mut placed: Vec<String> = Vec::new();
        let mut keep = |list: &[String]| -> Vec<String> {
            list.iter()
                .filter(|id| {
                    let ok = ids.contains(id) && !placed.contains(id);
                    if ok {
                        placed.push((*id).clone());
                    }
                    ok
                })
                .cloned()
                .collect()
        };
        let mut next = self.clone();
        for side in DockSide::ALL {
            let panels = keep(&self.pane(side).panels);
            next.pane_mut(side).panels = panels;
        }
        next.closed = keep(&self.closed);
        let rest: Vec<String> = ids.iter().filter(|id| !placed.contains(id)).cloned().collect();
        next.left.panels.extend(rest);
        for side in DockSide::ALL {
            let p = next.pane_mut(side);
            if !p.active.as_ref().is_some_and(|a| p.panels.contains(a)) {
                p.active = p.panels.first().cloned();
            }
            p.size = if p.size == 0 {
                side.default_px()
            } else {
                p.size.max(side.min_px())
            };
        }
        if next.maximized.is_some_and(|s| next.pane(s).panels.is_empty()) {
            next.maximized = None;
        }
        next
    }

    /// Where a panel is: its pane's side and its place there.
    pub fn place(&self, panel: &str) -> Option<(DockSide, usize)> {
        DockSide::ALL
            .into_iter()
            .find_map(|s| self.pane(s).panels.iter().position(|p| p == panel).map(|k| (s, k)))
    }

    fn take(&self, panel: &str) -> DockValue {
        let mut next = self.clone();
        next.closed.retain(|p| p != panel);
        for side in DockSide::ALL {
            *next.pane_mut(side) = self.pane(side).without(panel);
        }
        if next.maximized.is_some_and(|s| next.pane(s).panels.is_empty()) {
            next.maximized = None;
        }
        next
    }

    /// The layout after one change, a pure step; a change that changes nothing gives it back.
    pub fn reduce(&self, action: &DockAction) -> DockValue {
        match action {
            DockAction::Show(panel) => {
                let Some((side, _)) = self.place(panel) else {
                    return self.clone();
                };
                let mut next = self.clone();
                let p = next.pane_mut(side);
                p.active = Some(panel.clone());
                p.folded = false;
                next
            }
            DockAction::Move { panel, to, at } => {
                let from = self.place(panel);
                if from.is_none() && !self.closed.contains(panel) {
                    return self.clone();
                }
                let mut at = at.unwrap_or(self.pane(*to).panels.len());
                if let Some((side, k)) = from
                    && side == *to
                {
                    if at == k || at == k + 1 {
                        return self.reduce(&DockAction::Show(panel.clone()));
                    }
                    if k < at {
                        at -= 1;
                    }
                }
                let mut next = self.take(panel);
                let p = next.pane_mut(*to);
                let at = at.min(p.panels.len());
                p.panels.insert(at, panel.clone());
                p.active = Some(panel.clone());
                p.folded = false;
                if next.maximized.is_some_and(|m| m != *to) {
                    next.maximized = None;
                }
                next
            }
            DockAction::Fold(side, folded) => {
                let mut next = self.clone();
                next.pane_mut(*side).folded = *folded;
                if *folded && self.maximized == Some(*side) {
                    next.maximized = None;
                }
                next
            }
            DockAction::Open(side, panel) => {
                let mut next = self.clone();
                let p = next.pane_mut(*side);
                if let Some(panel) = panel
                    && p.panels.contains(panel)
                {
                    p.active = Some(panel.clone());
                }
                p.folded = false;
                next
            }
            DockAction::Maximize(side) => {
                if side.is_some_and(|s| self.pane(s).panels.is_empty()) {
                    return self.clone();
                }
                let mut next = self.clone();
                next.maximized = *side;
                next
            }
            DockAction::Close(panel) => {
                if self.place(panel).is_none() {
                    return self.clone();
                }
                let mut next = self.take(panel);
                next.closed.push(panel.clone());
                next
            }
            DockAction::Resize(side, px) => {
                let mut next = self.clone();
                next.pane_mut(*side).size = (*px).max(side.min_px());
                next
            }
        }
    }
}

/// One panel the layout can hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockPanel {
    pub id: String,
    pub title: String,
    pub icon: Option<String>,
    /// Buttons that act on the panel, in its pane's strip while it is shown.
    pub actions: Vec<PaneAction>,
}

impl DockPanel {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> DockPanel {
        DockPanel {
            id: id.into(),
            title: title.into(),
            icon: None,
            actions: Vec::new(),
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    pub fn action(mut self, action: PaneAction) -> Self {
        self.actions.push(action);
        self
    }
}

/// How wide the bottom pane is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BottomSpan {
    /// Under the documents, between the side panes.
    #[default]
    Documents,
    /// Across the whole workspace, under the side panes too.
    Full,
}

/// The words the layout says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockWords {
    pub left: String,
    pub right: String,
    pub bottom: String,
    pub open_left: String,
    pub open_right: String,
    pub open_bottom: String,
    pub fold: String,
    pub maximize: String,
    pub restore: String,
    /// `Move {panel} to the left`.
    pub move_left: String,
    pub move_right: String,
    pub move_bottom: String,
    /// `Close {panel}`.
    pub close: String,
    pub reopen: String,
    pub none_closed: String,
    pub drop: String,
    pub resize: String,
}

impl Default for DockWords {
    fn default() -> DockWords {
        DockWords {
            left: "Left pane".into(),
            right: "Right pane".into(),
            bottom: "Bottom pane".into(),
            open_left: "Open the left pane".into(),
            open_right: "Open the right pane".into(),
            open_bottom: "Open the bottom pane".into(),
            fold: "Fold".into(),
            maximize: "Maximize".into(),
            restore: "Restore".into(),
            move_left: "Move {panel} to the left".into(),
            move_right: "Move {panel} to the right".into(),
            move_bottom: "Move {panel} to the bottom".into(),
            close: "Close {panel}".into(),
            reopen: "Reopen a panel".into(),
            none_closed: "No closed panels".into(),
            drop: "Drop here".into(),
            resize: "Resize the pane".into(),
        }
    }
}

impl DockWords {
    /// A word by its message id's key (`dockLayout.moveLeft` is `moveLeft`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("dockLayout.").unwrap_or(id) {
            "left" => &self.left,
            "right" => &self.right,
            "bottom" => &self.bottom,
            "openLeft" => &self.open_left,
            "openRight" => &self.open_right,
            "openBottom" => &self.open_bottom,
            "fold" => &self.fold,
            "maximize" => &self.maximize,
            "restore" => &self.restore,
            "moveLeft" => &self.move_left,
            "moveRight" => &self.move_right,
            "moveBottom" => &self.move_bottom,
            "close" => &self.close,
            "reopen" => &self.reopen,
            "noneClosed" => &self.none_closed,
            "drop" => &self.drop,
            "resize" => &self.resize,
            _ => return None,
        })
    }

    /// `Move {panel} to the ...`, said for a side.
    pub fn move_to(&self, side: DockSide, panel: &str) -> String {
        match side {
            DockSide::Left => &self.move_left,
            DockSide::Right => &self.move_right,
            DockSide::Bottom => &self.move_bottom,
        }
        .replace("{panel}", panel)
    }

    /// `Close {panel}`, said.
    pub fn close(&self, panel: &str) -> String {
        self.close.replace("{panel}", panel)
    }

    fn pane(&self, side: DockSide) -> &str {
        match side {
            DockSide::Left => &self.left,
            DockSide::Right => &self.right,
            DockSide::Bottom => &self.bottom,
        }
    }

    fn open(&self, side: DockSide) -> &str {
        match side {
            DockSide::Left => &self.open_left,
            DockSide::Right => &self.open_right,
            DockSide::Bottom => &self.open_bottom,
        }
    }
}

/// Where keyboard focus is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockFocus {
    #[default]
    None,
    /// A stop of a pane's tab strip.
    Pane(DockSide, PaneFocus),
    /// A pane's fold button (restore while maximized).
    Fold(DockSide),
    /// A pane's resize edge.
    Edge(DockSide),
    /// A folded pane's strip: its open button (0), then a button a panel.
    Strip(DockSide, usize),
}

/// A tab being carried from the keyboard: the panel, and the place it would land.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carry {
    pub panel: String,
    pub target: DockTarget,
}

/// A place a carried tab can land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockTarget {
    /// Before the tab at this place in an open pane.
    Tab(DockSide, usize),
    /// At the end of an open pane.
    Pane(DockSide),
    /// At the end of a folded pane, on its strip.
    Strip(DockSide),
    /// An empty pane's drop edge.
    Edge(DockSide),
}

impl DockTarget {
    fn side(self) -> DockSide {
        match self {
            DockTarget::Tab(s, _) | DockTarget::Pane(s) | DockTarget::Strip(s) | DockTarget::Edge(s) => s,
        }
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DockEvent {
    /// Not the layout's: Tab past its last stop, Shift+Tab before its first.
    Ignored,
    Moved,
    Hovered,
    /// The layout changed (`onValueChange`): the new one, whole.
    Change(DockValue),
    /// A shown panel's action: the panel's id, the action's place.
    Action(String, usize),
    /// A tab was picked up, or carried on to another place.
    Carried,
    MenuOpened,
    MenuClosed,
}

/// How a pane stands this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Open: the whole pane, its rule (the edge), its tab strip and panel.
    Open {
        pane: Rect,
        rule: Rect,
        body: Rect,
    },
    /// Folded to its strip: the strip and its rule.
    Strip {
        strip: Rect,
        rule: Rect,
    },
    /// Empty while a tab is carried.
    Drop {
        edge: Rect,
    },
    /// Over the documents on a phone, its strip beside it.
    Over {
        pane: Rect,
        rule: Rect,
        body: Rect,
        strip: Rect,
        strip_rule: Rect,
    },
    Hidden,
}

/// Where the layout's pieces land: the documents' room and each shown panel's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DockAreas {
    /// The documents' room, the app's.
    pub documents: Rect,
    /// Each shown panel's room under its strip, by its pane's side and its id.
    pub panels: Vec<(DockSide, String, Rect)>,
}

/// The focus, the panes' strips, a carried tab and the phone's open pane: what lives between
/// frames.
#[derive(Debug, Clone, Default)]
pub struct DockState {
    pub focus: DockFocus,
    pub tabs: [PaneTabsState; 3],
    pub carry: Option<Carry>,
    /// On a phone, the side pane open over the documents.
    pub over: Option<DockSide>,
    /// The pointer over an edge, a fold or a strip button.
    pub hover: Option<DockFocus>,
    forms: Vec<(DockSide, Form)>,
    strips: Vec<(DockSide, usize, Rect)>,
    folds: Vec<(DockSide, Rect)>,
    dragging: Option<DockSide>,
    /// A tab carried by the pointer is over no place: it would go back where it was.
    loose: bool,
    area: Rect,
}

impl DockState {
    pub fn new() -> DockState {
        DockState::default()
    }

    /// Whether the carried tab is carried by the pointer (a drag from its tab) rather than the
    /// keyboard.
    pub fn dragging_tab(&self) -> bool {
        self.carry.is_some()
            && DockSide::ALL
                .into_iter()
                .any(|s| self.tabs[s.at()].pressing().is_some())
    }

    pub fn focused(mut self, focus: DockFocus) -> DockState {
        self.set_focus(focus);
        self
    }

    pub fn carrying(mut self, carry: Option<Carry>) -> DockState {
        self.carry = carry;
        self
    }

    pub fn over(mut self, side: Option<DockSide>) -> DockState {
        self.over = side;
        self
    }

    pub fn hovered(mut self, at: Option<DockFocus>) -> DockState {
        self.hover = at;
        self
    }

    pub fn set_focus(&mut self, focus: DockFocus) {
        self.focus = focus;
        for side in DockSide::ALL {
            self.tabs[side.at()].focus = match focus {
                DockFocus::Pane(s, f) if s == side => f,
                _ => PaneFocus::None,
            };
        }
    }
}

/// The dock layout. Build it each frame with the app's panels and layout; draw the documents in
/// [`DockLayout::areas`]'s room, then the layout with its [`DockState`], then each panel in its
/// room, then [`DockLayout::render_over`] last.
#[derive(Debug, Clone)]
pub struct DockLayout<'a> {
    look: &'a Look,
    panels: Vec<DockPanel>,
    value: DockValue,
    span: BottomSpan,
    words: DockWords,
}

impl<'a> DockLayout<'a> {
    /// The layout is made whole for the panels given.
    pub fn new(look: &'a Look, panels: impl IntoIterator<Item = DockPanel>, value: &DockValue) -> DockLayout<'a> {
        let panels: Vec<DockPanel> = panels.into_iter().collect();
        let value = value.whole(panels.iter().map(|p| p.id.as_str()));
        DockLayout {
            look,
            panels,
            value,
            span: BottomSpan::Documents,
            words: DockWords::default(),
        }
    }

    pub fn bottom_span(mut self, span: BottomSpan) -> Self {
        self.span = span;
        self
    }

    pub fn words(mut self, words: DockWords) -> Self {
        self.words = words;
        self
    }

    /// The layout as drawn: whole.
    pub fn value(&self) -> &DockValue {
        &self.value
    }

    fn panel(&self, id: &str) -> Option<&DockPanel> {
        self.panels.iter().find(|p| p.id == id)
    }

    fn title(&self, id: &str) -> String {
        self.panel(id).map_or_else(|| id.to_string(), |p| p.title.clone())
    }

    fn phone(area: Rect) -> bool {
        area.width < MD_COLS
    }

    /// The most a pane's size may be in `area`, in cells.
    fn most(side: DockSide, area: Rect) -> u16 {
        match side {
            DockSide::Bottom => area.height.saturating_sub(cells_of(DockSide::Bottom, 160)),
            _ => (area.width / 2).saturating_sub(cells::cols(80.0)),
        }
    }

    fn least(side: DockSide) -> u16 {
        cells_of(side, side.min_px())
    }

    /// A pane's size in cells in `area`.
    fn size_in(&self, side: DockSide, area: Rect) -> u16 {
        let want = cells_of(side, self.value.pane(side).size);
        want.min(DockLayout::most(side, area))
            .max(DockLayout::least(side).min(DockLayout::most(side, area)))
    }

    /// The strip's or the drop edge's thickness at a side.
    fn thin(side: DockSide) -> u16 {
        match side {
            DockSide::Bottom => 2,
            _ => 4,
        }
    }

    /// How each pane stands, and the documents' room.
    fn forms(&self, area: Rect, state: &DockState) -> (Vec<(DockSide, Form)>, Rect) {
        let v = &self.value;
        let carrying = state.carry.is_some();
        let phone = DockLayout::phone(area);
        if let Some(m) = v.maximized {
            let forms = DockSide::ALL
                .into_iter()
                .map(|s| {
                    if s == m {
                        (
                            s,
                            Form::Open {
                                pane: area,
                                rule: Rect::default(),
                                body: area,
                            },
                        )
                    } else {
                        (s, Form::Hidden)
                    }
                })
                .collect();
            return (forms, Rect::default());
        }
        // The thickness each side takes, and how it stands.
        let stand = |side: DockSide| -> (u16, u8) {
            let p = v.pane(side);
            if p.panels.is_empty() {
                return if carrying { (DockLayout::thin(side), 2) } else { (0, 3) };
            }
            if p.folded || (phone && side != DockSide::Bottom) {
                return (DockLayout::thin(side), 1);
            }
            (self.size_in(side, area), 0)
        };
        let (lw, lk) = stand(DockSide::Left);
        let (rw, rk) = stand(DockSide::Right);
        let (bh, bk) = stand(DockSide::Bottom);
        let full = self.span == BottomSpan::Full;
        let side_h = if full {
            area.height.saturating_sub(bh)
        } else {
            area.height
        };
        let left = Rect::new(area.x, area.y, lw, side_h);
        let right = Rect::new(area.right().saturating_sub(rw), area.y, rw, side_h);
        let mid_x = area.x + lw;
        let mid_w = area.width.saturating_sub(lw + rw);
        let bottom = if full {
            Rect::new(area.x, area.bottom().saturating_sub(bh), area.width, bh)
        } else {
            Rect::new(mid_x, area.bottom().saturating_sub(bh), mid_w, bh)
        };
        let documents = Rect::new(mid_x, area.y, mid_w, side_h.min(area.height.saturating_sub(bh)));
        let form = |side: DockSide, r: Rect, kind: u8| -> Form {
            let rule = match side {
                DockSide::Left => Rect::new(r.right().saturating_sub(1), r.y, 1, r.height),
                DockSide::Right => Rect::new(r.x, r.y, 1, r.height),
                DockSide::Bottom => Rect::new(r.x, r.y, r.width, 1),
            };
            let body = match side {
                DockSide::Left => Rect::new(r.x, r.y, r.width.saturating_sub(1), r.height),
                DockSide::Right => Rect::new(r.x + 1, r.y, r.width.saturating_sub(1), r.height),
                DockSide::Bottom => Rect::new(r.x, r.y + 1, r.width, r.height.saturating_sub(1)),
            };
            match kind {
                0 => Form::Open { pane: r, rule, body },
                1 => Form::Strip { strip: r, rule },
                2 => Form::Drop { edge: r },
                _ => Form::Hidden,
            }
        };
        let mut forms = vec![
            (DockSide::Left, form(DockSide::Left, left, lk)),
            (DockSide::Right, form(DockSide::Right, right, rk)),
            (DockSide::Bottom, form(DockSide::Bottom, bottom, bk)),
        ];
        // On a phone, a side opened from its strip stands over the documents beside it.
        if phone
            && let Some(side) = state.over
            && side != DockSide::Bottom
            && let Some(k) = forms.iter().position(|(s, _)| *s == side)
            && let (_, Form::Strip { strip, rule }) = forms[k]
        {
            let most = area.width.saturating_sub(DockLayout::thin(side) + cells::cols(48.0));
            let w = cells_of(side, v.pane(side).size).min(most).max(1);
            let pane = match side {
                DockSide::Left => Rect::new(strip.right(), strip.y, w, strip.height),
                _ => Rect::new(strip.x.saturating_sub(w), strip.y, w, strip.height),
            };
            let Form::Open { rule: prule, body, .. } = form(side, pane, 0) else {
                unreachable!()
            };
            forms[k].1 = Form::Over {
                pane,
                rule: prule,
                body,
                strip,
                strip_rule: rule,
            };
        }
        (forms, documents)
    }

    /// The documents' room and each shown panel's, for a layout drawn at `area` with `state`.
    pub fn areas(&self, area: Rect, state: &DockState) -> DockAreas {
        let (forms, documents) = self.forms(area, state);
        let mut panels = Vec::new();
        for (side, f) in forms {
            let body = match f {
                Form::Open { body, .. } | Form::Over { body, .. } => body,
                _ => continue,
            };
            if let Some(active) = &self.value.pane(side).active {
                let tabs = self.tabs(side, state);
                let content = tabs.layout(body, state.tabs[side.at()].focus).content;
                panels.push((side, active.clone(), content));
            }
        }
        DockAreas { documents, panels }
    }

    /// The pane menu's rows: fold and maximize (restore), a move for each other side, close.
    fn menu_rows(&self, side: DockSide) -> Vec<PopupRow> {
        let shown = self.value.pane(side).active.clone().unwrap_or_default();
        let title = self.title(&shown);
        let max = if self.value.maximized == Some(side) {
            &self.words.restore
        } else {
            &self.words.maximize
        };
        let mut rows = vec![
            PopupRow::Item(Item::new(&self.words.fold)),
            PopupRow::Item(Item::new(max)),
            PopupRow::Separator,
        ];
        for other in DockSide::ALL.into_iter().filter(|&s| s != side) {
            rows.push(PopupRow::Item(Item::new(self.words.move_to(other, &title))));
        }
        rows.push(PopupRow::Separator);
        rows.push(PopupRow::Item(Item::new(self.words.close(&title))));
        rows
    }

    fn add_rows(&self) -> Vec<PopupRow> {
        if self.value.closed.is_empty() {
            return vec![PopupRow::Item(Item::new(&self.words.none_closed).disabled(true))];
        }
        self.value
            .closed
            .iter()
            .map(|id| {
                let mut item = Item::new(self.title(id));
                if let Some(icon) = self.panel(id).and_then(|p| p.icon.clone()) {
                    item = item.icon(icon);
                }
                PopupRow::Item(item)
            })
            .collect()
    }

    /// A pane's tab strip.
    fn tabs(&self, side: DockSide, _state: &DockState) -> PaneTabs<'a> {
        let pane = self.value.pane(side);
        let tabs: Vec<PaneTab> = pane
            .panels
            .iter()
            .map(|id| {
                let mut t = PaneTab::new(id.clone(), self.title(id));
                if let Some(p) = self.panel(id) {
                    if let Some(i) = &p.icon {
                        t = t.icon(i.clone());
                    }
                    for a in &p.actions {
                        t = t.action(a.clone());
                    }
                }
                t
            })
            .collect();
        PaneTabs::new(self.look, tabs)
            .side(side.pane_side())
            .size(PaneSize::Sm)
            .value(pane.active.as_deref())
            .add_button(true)
            .add_menu(self.add_rows())
            .menu(self.menu_rows(side))
            .end(3)
    }

    /// The fold button's glyph and words at a side; restore while maximized.
    fn fold_button(&self, side: DockSide) -> (&'static str, &str) {
        let g = self.look.glyphs();
        if self.value.maximized == Some(side) {
            return (g.minimize_2, &self.words.restore);
        }
        let glyph = match side {
            DockSide::Left => g.collapse,
            DockSide::Right => g.expand,
            DockSide::Bottom => g.chevron_down,
        };
        (glyph, &self.words.fold)
    }

    /// A strip's open button's glyph.
    fn open_glyph(&self, side: DockSide) -> &'static str {
        let g = self.look.glyphs();
        match side {
            DockSide::Left => g.expand,
            DockSide::Right => g.collapse,
            DockSide::Bottom => g.chevron_up,
        }
    }

    /// A strip's buttons: the open button, then a button a panel, each its place.
    fn strip_buttons(&self, side: DockSide, strip: Rect, rule: Rect) -> Vec<(usize, Rect)> {
        let inner = match side {
            DockSide::Left => Rect::new(strip.x, strip.y, strip.width.saturating_sub(1), strip.height),
            DockSide::Right => Rect::new(rule.right(), strip.y, strip.width.saturating_sub(1), strip.height),
            DockSide::Bottom => Rect::new(strip.x, rule.bottom(), strip.width, strip.height.saturating_sub(1)),
        };
        let pane = self.value.pane(side);
        let mut out = Vec::new();
        let mut at = 0u16;
        for k in 0..=pane.panels.len() {
            let len = if k == 0 {
                3
            } else {
                let id = &pane.panels[k - 1];
                match self.panel(id).and_then(|p| p.icon.as_ref()) {
                    Some(_) => 3,
                    None => text::width(&self.title(id)) as u16 + 2,
                }
            };
            let r = match side {
                DockSide::Bottom => Rect::new(inner.x + at, inner.y, len, 1),
                _ => Rect::new(inner.x, inner.y + at, 3, if len == 3 { 1 } else { len - 2 }),
            };
            let r = r.intersection(inner);
            if r.is_empty() {
                break;
            }
            out.push((k, r));
            at += match side {
                DockSide::Bottom => len + 1,
                _ => r.height,
            };
        }
        out
    }

    /// The stops Tab makes, in order: each pane's (its strip's stops, its fold, its edge) or each
    /// strip's buttons, left, right, bottom.
    pub fn stops(&self, area: Rect, state: &DockState) -> Vec<DockFocus> {
        let (forms, _) = self.forms(area, state);
        let mut out = Vec::new();
        let phone = DockLayout::phone(area);
        for (side, f) in forms {
            match f {
                Form::Open { .. } | Form::Over { .. } => {
                    if let Form::Over { .. } = f {
                        out.push(DockFocus::Strip(side, 0));
                    }
                    for s in self.tabs(side, state).stops() {
                        out.push(DockFocus::Pane(side, s));
                    }
                    out.push(DockFocus::Fold(side));
                    if !phone && self.value.maximized.is_none() {
                        out.push(DockFocus::Edge(side));
                    }
                }
                Form::Strip { strip, rule } => {
                    for (k, _) in self.strip_buttons(side, strip, rule) {
                        out.push(DockFocus::Strip(side, k));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The places a carried tab can land, each with its cells.
    fn targets(&self, state: &DockState) -> Vec<(DockTarget, Rect)> {
        let mut out = Vec::new();
        for &(side, f) in &state.forms {
            match f {
                Form::Open { body, .. } | Form::Over { body, .. } => {
                    let l = self.tabs(side, state).layout(body, state.tabs[side.at()].focus);
                    // The pane's end: the strip's room after its last tab, where a tab lands.
                    let end = l
                        .tabs
                        .last()
                        .map_or(body.x, |&(_, r)| r.right() + 1)
                        .min(body.right().saturating_sub(1));
                    for (k, r) in l.tabs {
                        out.push((DockTarget::Tab(side, k), r));
                    }
                    out.push((
                        DockTarget::Pane(side),
                        Rect::new(end, body.y, body.right().saturating_sub(end).max(1), 1),
                    ));
                }
                Form::Strip { strip, .. } => out.push((DockTarget::Strip(side), strip)),
                Form::Drop { edge } => out.push((DockTarget::Edge(side), edge)),
                Form::Hidden => {}
            }
        }
        out
    }

    /// The nearest target from `from` the way the arrow points.
    fn nearest(&self, state: &DockState, from: DockTarget, key: Key) -> Option<DockTarget> {
        let targets = self.targets(state);
        let center = |r: Rect| (r.x as i32 * 2 + r.width as i32, r.y as i32 * 2 + r.height as i32);
        let here = targets.iter().find(|(t, _)| *t == from).map(|&(_, r)| center(r))?;
        targets
            .iter()
            .filter(|(t, _)| *t != from)
            .filter_map(|&(t, r)| {
                let (x, y) = center(r);
                let (dx, dy) = (x - here.0, y - here.1);
                let (along, across) = match key {
                    Key::Left => (-dx, dy.abs()),
                    Key::Right => (dx, dy.abs()),
                    Key::Up => (-dy, dx.abs()),
                    Key::Down => (dy, dx.abs()),
                    _ => return None,
                };
                (along > 0).then_some((along + 2 * across, t))
            })
            .min_by_key(|(d, _)| *d)
            .map(|(_, t)| t)
    }

    /// The change a carried tab makes landing at its target.
    fn landing(&self, carry: &Carry) -> DockAction {
        let (to, at) = match carry.target {
            DockTarget::Tab(s, k) => (s, Some(k)),
            other => (other.side(), None),
        };
        DockAction::Move {
            panel: carry.panel.clone(),
            to,
            at,
        }
    }

    fn change(&self, action: DockAction) -> DockEvent {
        DockEvent::Change(self.value.reduce(&action))
    }

    /// What the status line says: a carried tab's landing, a strip button's title, a fold,
    /// restore or open button's words, the edge's, or the focused tab strip's.
    pub fn tip(&self, state: &DockState) -> Option<Tip> {
        if let Some(c) = &state.carry {
            let title = self.title(&c.panel);
            if state.loose {
                return Some(Tip {
                    words: title,
                    shortcut: None,
                });
            }
            let words = match c.target {
                DockTarget::Edge(_) => format!("{title}: {}", self.words.drop),
                t => self.words.move_to(t.side(), &title),
            };
            return Some(Tip { words, shortcut: None });
        }
        let at = match state.focus {
            DockFocus::None => state.hover?,
            f => f,
        };
        let words = match at {
            DockFocus::Fold(side) => self.fold_button(side).1.to_string(),
            DockFocus::Edge(_) if DockLayout::phone(state.area) || self.value.maximized.is_some() => return None,
            DockFocus::Edge(side) => format!("{}: {}", self.words.pane(side), self.words.resize),
            DockFocus::Strip(side, 0) => self.words.open(side).to_string(),
            DockFocus::Strip(side, k) => self.title(self.value.pane(side).panels.get(k - 1)?),
            DockFocus::Pane(side, _) => {
                let width = state.forms.iter().find_map(|&(s, f)| match f {
                    Form::Open { body, .. } | Form::Over { body, .. } if s == side => Some(body.width),
                    _ => None,
                })?;
                return self.tabs(side, state).tip(&state.tabs[side.at()], width);
            }
            DockFocus::None => return None,
        };
        Some(Tip { words, shortcut: None })
    }

    /// Answer a key: a carried tab's keys first, then Escape (restore, fold the phone's pane), Tab
    /// through the stops, and the focused stop's own.
    pub fn handle(&self, state: &mut DockState, key: KeyPress) -> DockEvent {
        if key.alt || key.ctrl {
            return DockEvent::Ignored;
        }
        let area = state.area;
        if let Some(carry) = state.carry.clone() {
            return match key.key {
                Key::Escape => {
                    state.carry = None;
                    state.loose = false;
                    for side in DockSide::ALL {
                        state.tabs[side.at()].let_go();
                    }
                    DockEvent::Moved
                }
                Key::Left | Key::Right | Key::Up | Key::Down => match self.nearest(state, carry.target, key.key) {
                    Some(t) => {
                        state.carry = Some(Carry { target: t, ..carry });
                        DockEvent::Carried
                    }
                    None => DockEvent::Ignored,
                },
                _ if key.is_press() => {
                    state.carry = None;
                    let next = self.value.reduce(&self.landing(&carry));
                    if let Some((side, _)) = next.place(&carry.panel) {
                        let k = next
                            .pane(side)
                            .panels
                            .iter()
                            .position(|p| *p == carry.panel)
                            .unwrap_or(0);
                        state.set_focus(DockFocus::Pane(side, PaneFocus::Tab(k)));
                    }
                    DockEvent::Change(next)
                }
                _ => DockEvent::Ignored,
            };
        }
        let menu_open = DockSide::ALL.into_iter().any(|s| state.tabs[s.at()].menu.open);
        if key.is(Key::Escape) && !menu_open {
            if self.value.maximized.is_some() {
                return self.change(DockAction::Maximize(None));
            }
            if state.over.take().is_some() {
                return DockEvent::Moved;
            }
        }
        if matches!(key.key, Key::Tab | Key::BackTab) && !menu_open {
            let in_tabs = matches!(state.focus, DockFocus::Pane(_, PaneFocus::Tab(_)));
            let stops = self.stops(area, state);
            let at = stops.iter().position(|&s| match (s, state.focus) {
                (DockFocus::Pane(a, PaneFocus::Tab(_)), DockFocus::Pane(b, PaneFocus::Tab(_))) => a == b && in_tabs,
                (a, b) => a == b,
            });
            let next = match (key.key, at) {
                (Key::Tab, None) => stops.first().copied(),
                (Key::Tab, Some(k)) => stops.get(k + 1).copied(),
                (_, Some(k)) if k > 0 => stops.get(k - 1).copied(),
                _ => None,
            };
            return match next {
                Some(f) => {
                    state.set_focus(f);
                    DockEvent::Moved
                }
                None => DockEvent::Ignored,
            };
        }
        match state.focus {
            DockFocus::None => DockEvent::Ignored,
            DockFocus::Pane(side, f) => {
                let pane = self.value.pane(side);
                let shown = pane
                    .active
                    .as_ref()
                    .and_then(|a| pane.panels.iter().position(|p| p == a));
                if let PaneFocus::Tab(k) = f
                    && Some(k) == shown
                    && key.is_press()
                    && !menu_open
                {
                    state.carry = Some(Carry {
                        panel: pane.panels[k].clone(),
                        target: DockTarget::Tab(side, k),
                    });
                    return DockEvent::Carried;
                }
                let tabs = self.tabs(side, state);
                let ev = tabs.handle(&mut state.tabs[side.at()], key);
                if let DockFocus::Pane(s, _) = state.focus {
                    state.focus = DockFocus::Pane(s, state.tabs[side.at()].focus);
                }
                self.said(side, ev)
            }
            DockFocus::Fold(side) if key.is_press() => self.fold(state, side),
            DockFocus::Edge(side) => self.edge_key(side, area, key),
            DockFocus::Strip(side, k) if key.is_press() => self.strip_press(state, side, k, area),
            _ => DockEvent::Ignored,
        }
    }

    fn fold(&self, state: &mut DockState, side: DockSide) -> DockEvent {
        if self.value.maximized == Some(side) {
            return self.change(DockAction::Maximize(None));
        }
        if state.over == Some(side) {
            state.over = None;
            state.set_focus(DockFocus::Strip(side, 0));
            return DockEvent::Moved;
        }
        state.set_focus(DockFocus::Strip(side, 0));
        self.change(DockAction::Fold(side, true))
    }

    fn strip_press(&self, state: &mut DockState, side: DockSide, k: usize, area: Rect) -> DockEvent {
        let panel = (k > 0)
            .then(|| self.value.pane(side).panels.get(k - 1).cloned())
            .flatten();
        if DockLayout::phone(area) && side != DockSide::Bottom {
            if state.over == Some(side) && k == 0 {
                state.over = None;
                return DockEvent::Moved;
            }
            state.over = Some(side);
            return match panel {
                Some(p) => self.change(DockAction::Show(p)),
                None => DockEvent::Moved,
            };
        }
        state.set_focus(DockFocus::Pane(side, PaneFocus::Tab(0)));
        let next = self.value.reduce(&DockAction::Open(side, panel));
        let pane = next.pane(side);
        let at = pane
            .active
            .as_ref()
            .and_then(|a| pane.panels.iter().position(|p| p == a))
            .unwrap_or(0);
        state.set_focus(DockFocus::Pane(side, PaneFocus::Tab(at)));
        DockEvent::Change(next)
    }

    fn edge_key(&self, side: DockSide, area: Rect, key: KeyPress) -> DockEvent {
        let now = self.value.pane(side).size;
        let step = match side {
            DockSide::Bottom => cells::PX_PER_ROW.round() as u32,
            _ => 16,
        };
        let most_px = match side {
            DockSide::Bottom => (DockLayout::most(side, area) as f64 * cells::PX_PER_ROW).round() as u32,
            _ => (DockLayout::most(side, area) as f64 * cells::PX_PER_COL).round() as u32,
        }
        .max(side.min_px());
        let (grow, shrink) = match side {
            DockSide::Left => (Key::Right, Key::Left),
            DockSide::Right => (Key::Left, Key::Right),
            DockSide::Bottom => (Key::Up, Key::Down),
        };
        let to = match key.key {
            k if k == grow => (now + step).min(most_px),
            k if k == shrink => now.saturating_sub(step).max(side.min_px()),
            Key::Home => side.min_px(),
            Key::End => most_px,
            Key::Enter => side.default_px(),
            _ => return DockEvent::Ignored,
        };
        if to == now {
            return DockEvent::Ignored;
        }
        self.change(DockAction::Resize(side, to))
    }

    /// A tab strip's event as the layout's.
    fn said(&self, side: DockSide, ev: PaneEvent) -> DockEvent {
        let pane = self.value.pane(side);
        match ev {
            PaneEvent::Ignored => DockEvent::Ignored,
            PaneEvent::Moved => DockEvent::Moved,
            PaneEvent::Hovered => DockEvent::Hovered,
            PaneEvent::MenuOpened => DockEvent::MenuOpened,
            PaneEvent::MenuClosed => DockEvent::MenuClosed,
            // A tab carried by the pointer: the layout reads it while the strip holds the press.
            PaneEvent::Carry(..) | PaneEvent::Drop(..) => DockEvent::Ignored,
            PaneEvent::Show(k) => match pane.panels.get(k) {
                Some(p) => self.change(DockAction::Show(p.clone())),
                None => DockEvent::Ignored,
            },
            PaneEvent::Remove(k) => match pane.panels.get(k) {
                Some(p) => self.change(DockAction::Close(p.clone())),
                None => DockEvent::Ignored,
            },
            PaneEvent::Add => DockEvent::Ignored,
            PaneEvent::Action(k, j) => match pane.panels.get(k) {
                Some(p) => DockEvent::Action(p.clone(), j),
                None => DockEvent::Ignored,
            },
            PaneEvent::AddMenu(k) => match self.value.closed.get(k) {
                Some(p) => self.change(DockAction::Move {
                    panel: p.clone(),
                    to: side,
                    at: None,
                }),
                None => DockEvent::Ignored,
            },
            PaneEvent::MenuAction(row) => {
                let shown = pane.active.clone().unwrap_or_default();
                let others: Vec<DockSide> = DockSide::ALL.into_iter().filter(|&s| s != side).collect();
                match row {
                    0 => self.change(DockAction::Fold(side, true)),
                    1 if self.value.maximized == Some(side) => self.change(DockAction::Maximize(None)),
                    1 => self.change(DockAction::Maximize(Some(side))),
                    3 | 4 => self.change(DockAction::Move {
                        panel: shown,
                        to: others[row - 3],
                        at: None,
                    }),
                    6 => self.change(DockAction::Close(shown)),
                    _ => DockEvent::Ignored,
                }
            }
        }
    }

    /// A pointer event on the layout drawn last frame: an open menu first; a pane's strip; the
    /// fold buttons; a strip's buttons; a press on an edge focuses it and a drag resizes the pane;
    /// a press beside the phone's open pane folds it.
    pub fn pointer(&self, state: &mut DockState, window: Rect, p: Pointer) -> DockEvent {
        let area = state.area;
        if let Some(side) = state.dragging {
            return match p.kind {
                PointerKind::Drag => {
                    let px = match side {
                        DockSide::Left => (p.at.x.saturating_sub(area.x) + 1) as f64 * cells::PX_PER_COL,
                        DockSide::Right => (area.right().saturating_sub(p.at.x)) as f64 * cells::PX_PER_COL,
                        DockSide::Bottom => (area.bottom().saturating_sub(p.at.y)) as f64 * cells::PX_PER_ROW,
                    };
                    let most = DockLayout::most(side, area);
                    let px = (px.round() as u32).max(side.min_px());
                    let cells = cells_of(side, px).min(most);
                    let px = match side {
                        DockSide::Bottom => (cells as f64 * cells::PX_PER_ROW).round() as u32,
                        _ => (cells as f64 * cells::PX_PER_COL).round() as u32,
                    }
                    .max(side.min_px());
                    if px == self.value.pane(side).size {
                        DockEvent::Ignored
                    } else {
                        self.change(DockAction::Resize(side, px))
                    }
                }
                PointerKind::Release => {
                    state.dragging = None;
                    DockEvent::Moved
                }
                _ => DockEvent::Ignored,
            };
        }
        // A press on a tab holds it until the release, wherever the pointer goes: its drag
        // carries the tab.
        if matches!(p.kind, PointerKind::Drag | PointerKind::Release)
            && let Some(side) = DockSide::ALL
                .into_iter()
                .find(|s| state.tabs[s.at()].pressing().is_some())
        {
            let tabs = self.tabs(side, state);
            let ev = tabs.pointer(&mut state.tabs[side.at()], window, p);
            return self.carried(state, side, ev);
        }
        for side in DockSide::ALL {
            let st = &state.tabs[side.at()];
            let over_strip = st.areas().iter().any(|(_, r)| r.contains(p.at));
            if st.menu.open || over_strip {
                let tabs = self.tabs(side, state);
                let ev = tabs.pointer(&mut state.tabs[side.at()], window, p);
                if p.kind == PointerKind::Press {
                    let f = state.tabs[side.at()].focus;
                    state.set_focus(DockFocus::Pane(side, f));
                }
                // A double click on a tab gives its pane the whole workspace, or gives it back.
                if p.is_double() && matches!(ev, PaneEvent::Show(_)) {
                    let to = if self.value.maximized == Some(side) {
                        None
                    } else {
                        Some(side)
                    };
                    return self.change(DockAction::Maximize(to));
                }
                return self.said(side, ev);
            }
        }
        let fold = state.folds.iter().find(|(_, r)| r.contains(p.at)).map(|&(s, _)| s);
        let strip = state
            .strips
            .iter()
            .find(|(_, _, r)| r.contains(p.at))
            .map(|&(s, k, _)| (s, k));
        let edge = state.forms.iter().find_map(|&(s, f)| match f {
            Form::Open { rule, .. } if rule.contains(p.at) && self.value.maximized.is_none() => Some(s),
            _ => None,
        });
        let under = fold
            .map(DockFocus::Fold)
            .or(strip.map(|(s, k)| DockFocus::Strip(s, k)))
            .or(edge.filter(|_| !DockLayout::phone(area)).map(DockFocus::Edge));
        match p.kind {
            PointerKind::Move => {
                if under != state.hover {
                    state.hover = under;
                    return DockEvent::Hovered;
                }
                DockEvent::Ignored
            }
            PointerKind::Press => match under {
                Some(DockFocus::Fold(side)) => self.fold(state, side),
                Some(DockFocus::Strip(side, k)) => self.strip_press(state, side, k, area),
                Some(DockFocus::Edge(side)) => {
                    state.set_focus(DockFocus::Edge(side));
                    state.dragging = Some(side);
                    // A double click on the edge gives the pane its side's default size.
                    if p.is_double() && self.value.pane(side).size != side.default_px() {
                        return self.change(DockAction::Resize(side, side.default_px()));
                    }
                    DockEvent::Moved
                }
                _ => {
                    // A press beside the phone's open pane folds it.
                    let inside = state.forms.iter().any(|&(_, f)| match f {
                        Form::Over { pane, .. } => pane.contains(p.at),
                        _ => false,
                    });
                    if state.over.is_some() && !inside {
                        state.over = None;
                        return DockEvent::Moved;
                    }
                    DockEvent::Ignored
                }
            },
            _ => DockEvent::Ignored,
        }
    }

    /// The place under the pointer a carried tab would land: a tab (before it), an open pane
    /// anywhere else in it (its end), a folded pane's strip, an empty pane's drop edge.
    fn target_at(&self, state: &DockState, at: ratatui::layout::Position) -> Option<DockTarget> {
        for &(side, f) in &state.forms {
            match f {
                Form::Open { pane, body, .. } | Form::Over { pane, body, .. } if pane.contains(at) => {
                    let l = self.tabs(side, state).layout(body, state.tabs[side.at()].focus);
                    let tab = l.tabs.iter().find(|(_, r)| r.contains(at)).map(|&(k, _)| k);
                    return Some(tab.map_or(DockTarget::Pane(side), |k| DockTarget::Tab(side, k)));
                }
                Form::Strip { strip, rule } if strip.contains(at) || rule.contains(at) => {
                    return Some(DockTarget::Strip(side));
                }
                Form::Drop { edge } if edge.contains(at) => return Some(DockTarget::Edge(side)),
                _ => {}
            }
        }
        None
    }

    /// A tab strip's drag as the layout's: carried, the tab goes with the pointer to the place
    /// under it (back where it was over none); let go, it lands there.
    fn carried(&self, state: &mut DockState, side: DockSide, ev: PaneEvent) -> DockEvent {
        match ev {
            PaneEvent::Carry(k, at) => {
                let Some(panel) = self.value.pane(side).panels.get(k).cloned() else {
                    return DockEvent::Ignored;
                };
                let under = self.target_at(state, at);
                state.loose = under.is_none();
                let target = under.unwrap_or(DockTarget::Tab(side, k));
                let next = Some(Carry { panel, target });
                if state.carry == next {
                    return DockEvent::Ignored;
                }
                state.carry = next;
                DockEvent::Carried
            }
            PaneEvent::Drop(_, at) => {
                let carry = state.carry.take();
                state.loose = false;
                let (Some(carry), Some(target)) = (carry, self.target_at(state, at)) else {
                    return DockEvent::Moved;
                };
                let carry = Carry { target, ..carry };
                let next = self.value.reduce(&self.landing(&carry));
                if let Some((to, k)) = next.place(&carry.panel) {
                    if DockLayout::phone(state.area) && to != DockSide::Bottom {
                        state.over = Some(to);
                    }
                    state.set_focus(DockFocus::Pane(to, PaneFocus::Tab(k)));
                }
                if next == self.value {
                    return DockEvent::Moved;
                }
                DockEvent::Change(next)
            }
            other => self.said(side, other),
        }
    }

    fn ground(&self, key: &str) -> Rgba {
        self.look
            .paint(&format!("dock-layout.base.rest.{key}"), "ground")
            .unwrap_or_else(|| self.look.color("sidebar"))
    }

    fn rule(&self, buf: &mut Buffer, side: DockSide, rule: Rect, lit: bool, focused: bool) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let color = look
            .paint("dock-layout.base.rest.pane", "rule")
            .unwrap_or_else(|| look.color("border"));
        let bare = look.depth() == Depth::None;
        let (glyph, c) = if focused && bare {
            (
                if side == DockSide::Bottom {
                    glyphs.heavy_rule
                } else {
                    glyphs.ring_start
                },
                color,
            )
        } else if lit || focused {
            let line = if side == DockSide::Bottom {
                glyphs.heavy_rule
            } else {
                glyphs.scroll_thumb
            };
            (line, look.color("primary"))
        } else if side == DockSide::Bottom {
            (glyphs.rule, color)
        } else {
            (glyphs.box_square.down, color)
        };
        let rule = rule.intersection(buf.area);
        for y in rule.top()..rule.bottom() {
            for x in rule.left()..rule.right() {
                buf[(x, y)].set_symbol(glyph).set_fg(t(c));
            }
        }
    }

    fn draw_strip(&self, buf: &mut Buffer, state: &mut DockState, side: DockSide, strip: Rect, rule: Rect) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        buf.set_style(strip, Style::new().bg(t(self.ground("strip"))));
        self.rule(buf, side, rule, false, false);
        let ink = look
            .paint("dock-layout.base.rest.stripButton", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let pane = self.value.pane(side);
        for (k, r) in self.strip_buttons(side, strip, rule) {
            state.strips.push((side, k, r));
            let focused = state.focus == DockFocus::Strip(side, k);
            let hovered = state.hover == Some(DockFocus::Strip(side, k));
            let (glyph, label): (Option<String>, String) = if k == 0 {
                (
                    Some(self.open_glyph(side).to_string()),
                    self.words.open(side).to_string(),
                )
            } else {
                let id = &pane.panels[k - 1];
                (self.panel(id).and_then(|p| p.icon.clone()), self.title(id))
            };
            match glyph {
                Some(g) => {
                    let b = Button::icon(look, &g, label)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Xs)
                        .pressed(k > 0 && state.over == Some(side) && pane.active.as_ref() == pane.panels.get(k - 1))
                        .focused(focused)
                        .hovered(hovered);
                    b.render(r, buf);
                }
                None => {
                    // A title in upper case, on its side: down a side strip's column, across the bottom.
                    let style = TextRole::Help.style(look).fg(t(ink));
                    let words = label.to_uppercase();
                    match side {
                        DockSide::Bottom => {
                            buf.set_stringn(r.x + 1, r.y, &words, r.width.saturating_sub(2) as usize, style);
                        }
                        _ => {
                            for (i, ch) in words.chars().enumerate() {
                                let y = r.y + i as u16;
                                if y >= r.bottom() {
                                    break;
                                }
                                buf[(r.x + 1, y)].set_symbol(&ch.to_string()).set_style(style);
                            }
                        }
                    }
                    if focused {
                        self.ring(buf, r);
                    }
                }
            }
        }
    }

    /// The focus ring beside a piece, outside it, or reverse video without color.
    fn ring(&self, buf: &mut Buffer, r: Rect) {
        let look = self.look;
        let glyphs = look.glyphs();
        if look.depth() == Depth::None {
            buf.set_style(r, Style::new().add_modifier(ratatui::style::Modifier::REVERSED));
            return;
        }
        let rs = Style::new().fg(look.terminal(look.color("ring")));
        for y in r.top()..r.bottom() {
            if r.x > buf.area.x {
                buf[(r.x - 1, y)].set_symbol(glyphs.ring_start).set_style(rs);
            }
            if r.right() < buf.area.right() {
                buf[(r.right(), y)].set_symbol(glyphs.ring_end).set_style(rs);
            }
        }
    }

    fn draw_pane(&self, buf: &mut Buffer, state: &mut DockState, side: DockSide, pane: Rect, rule: Rect, body: Rect) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let ground = self.ground("pane");
        for y in pane.top()..pane.bottom() {
            for x in pane.left()..pane.right() {
                buf[(x, y)].reset();
                buf[(x, y)].set_bg(t(ground));
            }
        }
        if !rule.is_empty() {
            let lit = state.hover == Some(DockFocus::Edge(side)) || state.dragging == Some(side);
            self.rule(buf, side, rule, lit, state.focus == DockFocus::Edge(side));
        }
        // Too short for its strip: its ground and its edge alone.
        if body.height < PaneTabs::height() || body.width < 8 {
            return;
        }
        let tabs = self.tabs(side, state);
        let st = &mut state.tabs[side.at()];
        tabs.render(body, buf, st);
        let l = tabs.layout(body, st.focus);
        let (glyph, label) = self.fold_button(side);
        let b = Button::icon(look, glyph, label)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Xs)
            .pressed(self.value.maximized == Some(side))
            .focused(state.focus == DockFocus::Fold(side))
            .hovered(state.hover == Some(DockFocus::Fold(side)));
        let r = Rect::new(l.end.x, l.end.y, 3, 1).intersection(buf.area);
        if !r.is_empty() {
            b.render(r, buf);
            state.folds.push((side, r));
        }
    }

    /// What lies over everything: a carried tab's marks, the open menus. Draw it last, after the
    /// documents and the panels.
    pub fn render_over(&self, window: Rect, buf: &mut Buffer, state: &DockState) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        if let Some(c) = &state.carry {
            // The carried tab, faint in its place.
            if let Some((side, k)) = self.value.place(&c.panel)
                && let Some(&(_, Form::Open { body, .. } | Form::Over { body, .. })) =
                    state.forms.iter().find(|(s, _)| *s == side)
            {
                let l = self.tabs(side, state).layout(body, state.tabs[side.at()].focus);
                if let Some(&(_, r)) = l.tabs.iter().find(|(i, _)| *i == k) {
                    let faint = t(look.color("faint"));
                    for x in r.left()..r.right() {
                        buf[(x, r.y)].set_fg(faint);
                    }
                }
            }
            let targets = self.targets(state);
            if let Some(&(target, r)) = targets.iter().find(|(tg, _)| *tg == c.target && !state.loose) {
                // A pane takes the ring round the whole of it.
                let r = match target {
                    DockTarget::Pane(side) => state
                        .forms
                        .iter()
                        .find_map(|&(s, f)| match f {
                            Form::Open { body, .. } | Form::Over { body, .. } if s == side => Some(body),
                            _ => None,
                        })
                        .unwrap_or(r),
                    _ => r,
                };
                match target {
                    DockTarget::Tab(..) => {
                        let ink = look
                            .paint("dock-layout.base.rest.insert", "ground")
                            .unwrap_or_else(|| look.color("primary"));
                        let x = r.x.saturating_sub(1).max(buf.area.x);
                        buf[(x, r.y)].set_symbol(glyphs.focus_mark).set_fg(t(ink));
                    }
                    other => {
                        let key = match other {
                            DockTarget::Strip(_) => "strip",
                            DockTarget::Edge(_) => "dropEdge",
                            _ => "pane",
                        };
                        let hover = look
                            .paint(&format!("dock-layout.base.dropOver.{key}"), "ground")
                            .unwrap_or_else(|| look.color("muted"));
                        let ring = look
                            .ring(&format!("dock-layout.base.dropOver.{key}"), "ring")
                            .unwrap_or_else(|| look.color("ring"));
                        let r = r.intersection(buf.area);
                        for y in r.top()..r.bottom() {
                            for x in r.left()..r.right() {
                                buf[(x, y)].set_bg(t(hover));
                            }
                            buf[(r.x, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                            buf[(r.right() - 1, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                        }
                    }
                }
            }
        }
        for side in DockSide::ALL {
            if state.tabs[side.at()].menu.open {
                self.tabs(side, state).render_menu(window, buf, &state.tabs[side.at()]);
            }
        }
    }
}

impl StatefulWidget for &DockLayout<'_> {
    type State = DockState;

    /// The panes, the strips and the drop edges; the documents' room is left as it is.
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut DockState) {
        let area = area.intersection(buf.area);
        state.area = area;
        state.strips.clear();
        state.folds.clear();
        let (forms, _) = self.forms(area, state);
        state.forms = forms.clone();
        if !DockLayout::phone(area) {
            state.over = None;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        for (side, f) in forms {
            match f {
                Form::Open { pane, rule, body } => self.draw_pane(buf, state, side, pane, rule, body),
                Form::Strip { strip, rule } => self.draw_strip(buf, state, side, strip, rule),
                Form::Over {
                    pane,
                    rule,
                    body,
                    strip,
                    strip_rule,
                } => {
                    self.draw_strip(buf, state, side, strip, strip_rule);
                    self.draw_pane(buf, state, side, pane, rule, body);
                }
                Form::Drop { edge } => {
                    let ground = self.ground("dropEdge");
                    buf.set_style(edge, Style::new().bg(t(ground)));
                    let rule = match side {
                        DockSide::Left => Rect::new(edge.right() - 1, edge.y, 1, edge.height),
                        DockSide::Right => Rect::new(edge.x, edge.y, 1, edge.height),
                        DockSide::Bottom => Rect::new(edge.x, edge.y, edge.width, 1),
                    };
                    self.rule(buf, side, rule, false, false);
                    let ink = look
                        .paint("dock-layout.base.rest.dropEdge", "ink")
                        .unwrap_or_else(|| look.color("muted-foreground"));
                    let style = TextRole::Help.style(look).fg(t(ink));
                    let words = self.words.drop.to_uppercase();
                    match side {
                        DockSide::Bottom => {
                            buf.set_stringn(
                                edge.x + 2,
                                edge.y + 1,
                                &words,
                                edge.width.saturating_sub(4) as usize,
                                style,
                            );
                        }
                        _ => {
                            let x = if side == DockSide::Left { edge.x + 1 } else { edge.x + 2 };
                            for (i, ch) in words.chars().enumerate() {
                                let y = edge.y + 1 + i as u16;
                                if y >= edge.bottom() {
                                    break;
                                }
                                buf[(x, y)].set_symbol(&ch.to_string()).set_style(style);
                            }
                        }
                    }
                }
                Form::Hidden => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::Scheme;

    fn look() -> Look {
        Look::new("tidevann", Scheme::Dark).unwrap()
    }

    fn panels() -> Vec<DockPanel> {
        vec![
            DockPanel::new("runs", "Runs"),
            DockPanel::new("jobs", "Jobs"),
            DockPanel::new("console", "Console"),
            DockPanel::new("hosts", "Hosts"),
        ]
    }

    fn value() -> DockValue {
        DockValue {
            left: DockPane::new(["runs", "jobs"]),
            right: DockPane::new(["hosts"]),
            bottom: DockPane::new(["console"]),
            ..DockValue::default()
        }
        .whole(["runs", "jobs", "console", "hosts"])
    }

    fn draw(dock: &DockLayout, st: &mut DockState, w: u16, h: u16) -> Buffer {
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        dock.render(buf.area, &mut buf, st);
        buf
    }

    #[test]
    fn a_layout_is_made_whole() {
        let v = DockValue::new(["a", "b"]);
        assert_eq!(v.left.panels, ["a", "b"]);
        assert_eq!(v.left.active.as_deref(), Some("a"));
        assert_eq!(v.right.size, 300);
        let given = DockValue {
            right: DockPane::new(["b", "gone", "b"]).size(10),
            ..DockValue::default()
        };
        let v = given.whole(["a", "b"]);
        assert_eq!(v.right.panels, ["b"]);
        assert_eq!(v.right.size, 160);
        assert_eq!(v.left.panels, ["a"]);
    }

    #[test]
    fn the_steps() {
        let v = value();
        let moved = v.reduce(&DockAction::Move {
            panel: "jobs".into(),
            to: DockSide::Bottom,
            at: Some(0),
        });
        assert_eq!(moved.bottom.panels, ["jobs", "console"]);
        assert_eq!(moved.bottom.active.as_deref(), Some("jobs"));
        assert_eq!(moved.left.panels, ["runs"]);
        let closed = v.reduce(&DockAction::Close("hosts".into()));
        assert!(closed.right.panels.is_empty());
        assert_eq!(closed.closed, ["hosts"]);
        let back = closed.reduce(&DockAction::Move {
            panel: "hosts".into(),
            to: DockSide::Left,
            at: None,
        });
        assert_eq!(back.left.panels, ["runs", "jobs", "hosts"]);
        assert!(back.closed.is_empty());
        let max = v.reduce(&DockAction::Maximize(Some(DockSide::Bottom)));
        assert_eq!(max.maximized, Some(DockSide::Bottom));
        assert_eq!(max.reduce(&DockAction::Fold(DockSide::Bottom, true)).maximized, None);
        // Within its own pane, before itself or the next tab, it only shows.
        let same = v.reduce(&DockAction::Move {
            panel: "jobs".into(),
            to: DockSide::Left,
            at: Some(2),
        });
        assert_eq!(same.left.panels, ["runs", "jobs"]);
        assert_eq!(same.left.active.as_deref(), Some("jobs"));
    }

    #[test]
    fn panes_stand_around_the_documents() {
        let look = look();
        let dock = DockLayout::new(&look, panels(), &value());
        let st = DockState::new();
        let a = dock.areas(Rect::new(0, 0, 160, 40), &st);
        // Left 280 px: 33 columns; right 300 px: 36; the bottom 200 px: 12 rows under the documents.
        assert_eq!(a.documents, Rect::new(33, 0, 160 - 33 - 36, 40 - 12));
        let console = a.panels.iter().find(|(s, _, _)| *s == DockSide::Bottom).unwrap();
        assert_eq!(console.2.y, 40 - 12 + 1 + 2);
        let full = DockLayout::new(&look, panels(), &value()).bottom_span(BottomSpan::Full);
        let a = full.areas(Rect::new(0, 0, 160, 40), &st);
        let console = a.panels.iter().find(|(s, _, _)| *s == DockSide::Bottom).unwrap();
        assert_eq!(console.2.x, 0);
        assert_eq!(console.2.width, 160);
    }

    #[test]
    fn a_tab_is_carried_from_the_keyboard() {
        let look = look();
        let dock = DockLayout::new(&look, panels(), &value());
        let mut st = DockState::new().focused(DockFocus::Pane(DockSide::Left, PaneFocus::Tab(0)));
        draw(&dock, &mut st, 160, 40);
        assert_eq!(dock.handle(&mut st, KeyPress::new(Key::Enter)), DockEvent::Carried);
        assert_eq!(st.carry.as_ref().unwrap().target, DockTarget::Tab(DockSide::Left, 0));
        // Down: the bottom pane's tab, nearer than its pane.
        assert_eq!(dock.handle(&mut st, KeyPress::new(Key::Down)), DockEvent::Carried);
        let target = st.carry.as_ref().unwrap().target;
        assert_eq!(target.side(), DockSide::Bottom);
        let DockEvent::Change(next) = dock.handle(&mut st, KeyPress::new(Key::Enter)) else {
            panic!("it lands")
        };
        assert!(next.bottom.panels.contains(&"runs".to_string()));
        assert!(st.carry.is_none());
        // Escape puts it back.
        let mut st = DockState::new().focused(DockFocus::Pane(DockSide::Left, PaneFocus::Tab(0)));
        draw(&dock, &mut st, 160, 40);
        dock.handle(&mut st, KeyPress::new(Key::Char(' ')));
        assert_eq!(dock.handle(&mut st, KeyPress::new(Key::Escape)), DockEvent::Moved);
        assert!(st.carry.is_none());
    }

    #[test]
    fn the_edge_resizes_and_escape_restores() {
        let look = look();
        let dock = DockLayout::new(&look, panels(), &value());
        let mut st = DockState::new().focused(DockFocus::Edge(DockSide::Left));
        draw(&dock, &mut st, 160, 40);
        let DockEvent::Change(v) = dock.handle(&mut st, KeyPress::new(Key::Right)) else {
            panic!("it grows")
        };
        assert_eq!(v.left.size, 296);
        let DockEvent::Change(v) = dock.handle(&mut st, KeyPress::new(Key::Home)) else {
            panic!("to the least")
        };
        assert_eq!(v.left.size, 160);
        let max = DockLayout::new(
            &look,
            panels(),
            &value().reduce(&DockAction::Maximize(Some(DockSide::Left))),
        );
        let mut st = DockState::new();
        draw(&max, &mut st, 160, 40);
        let DockEvent::Change(v) = max.handle(&mut st, KeyPress::new(Key::Escape)) else {
            panic!("Escape restores")
        };
        assert_eq!(v.maximized, None);
    }

    #[test]
    fn tab_runs_through_the_panes_and_their_strips() {
        let look = look();
        let v = value().reduce(&DockAction::Fold(DockSide::Right, true));
        let dock = DockLayout::new(&look, panels(), &v);
        let mut st = DockState::new();
        draw(&dock, &mut st, 160, 40);
        let stops = dock.stops(st.area, &st);
        assert_eq!(stops[0], DockFocus::Pane(DockSide::Left, PaneFocus::Tab(0)));
        assert!(stops.contains(&DockFocus::Fold(DockSide::Left)));
        assert!(stops.contains(&DockFocus::Edge(DockSide::Left)));
        assert!(stops.contains(&DockFocus::Strip(DockSide::Right, 1)));
        assert_eq!(dock.handle(&mut st, KeyPress::new(Key::Tab)), DockEvent::Moved);
        assert_eq!(st.focus, stops[0]);
        // The strip's button opens its pane at its panel.
        st.set_focus(DockFocus::Strip(DockSide::Right, 1));
        let DockEvent::Change(v) = dock.handle(&mut st, KeyPress::new(Key::Enter)) else {
            panic!("it opens")
        };
        assert!(!v.right.folded);
    }

    #[test]
    fn the_pane_menu_moves_and_closes() {
        let look = look();
        let dock = DockLayout::new(&look, panels(), &value());
        assert_eq!(
            dock.said(DockSide::Left, PaneEvent::MenuAction(4)),
            DockEvent::Change(value().reduce(&DockAction::Move {
                panel: "runs".into(),
                to: DockSide::Bottom,
                at: None
            }))
        );
        let DockEvent::Change(v) = dock.said(DockSide::Left, PaneEvent::MenuAction(6)) else {
            panic!("close")
        };
        assert_eq!(v.closed, ["runs"]);
    }

    #[test]
    fn a_phone_stands_the_sides_as_strips() {
        let look = look();
        let dock = DockLayout::new(&look, panels(), &value());
        let mut st = DockState::new();
        draw(&dock, &mut st, 80, 24);
        let a = dock.areas(Rect::new(0, 0, 80, 24), &st);
        assert_eq!(a.documents.x, 4);
        assert!(a.panels.iter().all(|(s, _, _)| *s == DockSide::Bottom));
        st.set_focus(DockFocus::Strip(DockSide::Left, 1));
        dock.handle(&mut st, KeyPress::new(Key::Enter));
        assert_eq!(st.over, Some(DockSide::Left));
        let a = dock.areas(Rect::new(0, 0, 80, 24), &st);
        assert!(a.panels.iter().any(|(s, _, _)| *s == DockSide::Left));
        assert_eq!(dock.handle(&mut st, KeyPress::new(Key::Escape)), DockEvent::Moved);
        assert_eq!(st.over, None);
    }

    #[test]
    fn words_by_id() {
        let w = DockWords::default();
        assert_eq!(w.move_to(DockSide::Left, "Console"), "Move Console to the left");
        assert_eq!(w.close("Scene"), "Close Scene");
        assert_eq!(w.by_id("dockLayout.noneClosed"), Some("No closed panels"));
    }
}
