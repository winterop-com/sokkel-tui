//! Tree, from sokkel-design `parts/tree`.
//!
//! A hierarchy a reader opens a level at a time: one row a visible node, indented by its level,
//! with a toggle on each branch, the node's icon, its label and a short fact at its end. It chooses
//! one row, several (with checkboxes, or replacing as an editor's hierarchy does), or none. A query
//! keeps the matches under their ancestors, marked; a level marked as having children loads when it
//! is first opened ([`TreeViewEvent::Load`]), and the app's search answers a query over the whole
//! hierarchy ([`TreeSearch`]). As a file tree a row carries a menu, toggles such as show and lock,
//! renames in place and moves from the keyboard. The tree select draws its popup's rows the same
//! way.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c48), the tree
//! select's rows (its `cells` note) as a part of their own:
//!
//! - **The row.** One row whatever its 32 px. The first column holds `focus-mark` in `ring` on the
//!   row with keyboard focus (indentStart's 4 px), a column at the end (8 px). Two columns of
//!   indent a level (16 px); the toggle two columns (`chevron-right` closed, `chevron-down` open,
//!   blank on a leaf); the icon and a column; the checkbox and a column in multiple choice with
//!   toggle; the label, the reason (at most half the room left) and the meta at the end, a column
//!   apart; then the row toggles and the actions button. Hover and the chosen wash ground the whole
//!   row; chosen is in reverse video without color (450 is not bold in a cell).
//! - **The label's cut.** At its end with the ellipsis, or with `cut` middle before its tail (its
//!   last separator, else its last words), keeping at least four characters of the head; the whole
//!   label is the status line's while the row has focus ([`Tree::tip`]), the tooltip having no
//!   floating box.
//! - **Row toggles and actions.** Each an xs ghost square button (three columns) at the row's end,
//!   a set toggle always shown and an unset one while the row has hover or focus; the actions
//!   button (`ellipsis`) last, while the row has hover, focus or its menu open, drawn over the
//!   row's words as the web fades them. Tab from the focused row reaches the toggles, then the
//!   actions button: a terminal has no context-menu key; the right button opens the menu where
//!   the mouse is captured.
//! - **Rename.** F2 or [`Tree::start_rename`] (a menu's Rename): the label's room becomes the text
//!   field's one-row control, its edge in `primary` (`critical` once refused); the refusal a box
//!   under the row, over the rows below, in the refusal's paints. A double click opens it too,
//!   counted by the reader's clock (c84).
//! - **Moves.** `,` and `.` move the row a place in its level (the cell rule for Alt with an
//!   arrow); `>` moves it into the branch above it and `<` out beside its parent, Alt with Right
//!   and Left having no cell form yet. [`TreeViewEvent::Move`] reports it and the status line says
//!   `moved` once.
//! - **The pointer** (proposals c84, c85). A row dragged off its cell (with [`Tree::movable`])
//!   is carried: over a branch's row it goes inside, over a leaf's after it, over a row's indent
//!   and toggle before it, below the rows to the top level's end ([`TreeViewState::drop_at`]); the
//!   row faint, the drop line the row's underline in the drop line's color (the row above's for a
//!   place before a row: no overline in a cell), a box in ring round a branch's row, the ring's
//!   glyphs down the tree's sides for the top level; a closed branch held opens after
//!   [`TREE_OPEN_AFTER_MS`] by [`Tree::tick`]. [`TreeOrder`] counts drags and keys among a band.
//!   Things from another part come through the app ([`Tree::drag_over`], [`Tree::drop_on`]). A
//!   double click renames; the right button opens the row menu; Ctrl and Shift with a press add
//!   one or a run, where the terminal reports them.
//! - **Status rows and the note.** The loading row (the spinner in the toggle's place and the
//!   word), the failed row (the word in the failed ink, `rotate-cw` and Try again at the end, a row
//!   the arrows reach and Enter retries), the empty row at the first child's label; the note in
//!   place of the rows: Searching with the spinner, the failed search with Try again, or Nothing
//!   matches centered with a blank row above at regular.

use crate::button::Tip;
use crate::field_frame::{self, LineEdit, LineInput};
use crate::keys::{DragData, Held, Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{MenuAlign, PopupRow};
use crate::text::{self, TextRole};
use crate::tree_select::{LevelLoad, TreeNode};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;
use std::collections::{HashMap, HashSet};

/// The words a tree says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeViewWords {
    pub actions: String,
    pub loading: String,
    pub failed: String,
    pub retry: String,
    pub searching: String,
    pub search_failed: String,
    pub empty: String,
    pub empty_branch: String,
    /// `{item} moved to {place} of {count} in {into}`.
    pub moved: String,
    pub top_level: String,
    /// `Rename {item}`.
    pub rename: String,
}

impl Default for TreeViewWords {
    fn default() -> TreeViewWords {
        TreeViewWords {
            actions: "Actions".into(),
            loading: "Loading".into(),
            failed: "This level did not load.".into(),
            retry: "Try again".into(),
            searching: "Searching".into(),
            search_failed: "The search did not answer.".into(),
            empty: "Nothing matches.".into(),
            empty_branch: "Empty".into(),
            moved: "{item} moved to {place} of {count} in {into}".into(),
            top_level: "the top level".into(),
            rename: "Rename {item}".into(),
        }
    }
}

impl TreeViewWords {
    /// A word by its id in the spec's `words` (a catalog's `tree.<id>`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "actions" => &self.actions,
            "loading" => &self.loading,
            "failed" => &self.failed,
            "retry" => &self.retry,
            "searching" => &self.searching,
            "searchFailed" => &self.search_failed,
            "empty" => &self.empty,
            "emptyBranch" => &self.empty_branch,
            "moved" => &self.moved,
            "topLevel" => &self.top_level,
            "rename" => &self.rename,
            _ => return None,
        })
    }

    /// `moved` with its values written in, the place and the count with their thousands apart.
    pub fn say_moved(&self, item: &str, place: usize, count: usize, into: &str) -> String {
        self.moved
            .replace("{item}", item)
            .replace("{place}", &crate::chat::thousands(place as u64))
            .replace("{count}", &crate::chat::thousands(count as u64))
            .replace("{into}", into)
    }
}

/// How many rows the tree chooses (`selectionMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TreeSelection {
    #[default]
    Single,
    Multiple,
    None,
}

/// How a plain press chooses in multiple choice (`selectionBehavior`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TreeChoosing {
    /// A checkbox on each row; a press adds or takes away its row.
    #[default]
    Toggle,
    /// No boxes; a press or Enter chooses its row alone, Space adds or takes it away.
    Replace,
}

/// The app's search over the whole hierarchy, for the query given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeSearch {
    Searching,
    Failed,
    /// Each match with its ancestors' labels, outermost first.
    Found(Vec<(TreeNode, Vec<String>)>),
}

/// The order an app keeps a tree's levels in, beyond the order the reader gives them (`order`).
/// `band` names the run of rows a node keeps to in its level, such as folders before notes: a
/// node is put only among the rows of its own band, and every place is counted among its band
/// alone. `sorted` says the app sorts each band itself: a node then goes only into a branch or to
/// the top level, never beside a row, and never back into the level it is in.
#[derive(Debug, Clone, Copy, Default)]
pub struct TreeOrder {
    pub band: Option<fn(&TreeNode) -> String>,
    pub sorted: bool,
}

/// Where a row is held over another: before it, after it, or inside it (a branch only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeDropPart {
    Before,
    After,
    Inside,
}

/// Where a drag would land, as drawn: a row and its part, or the top level's end (`id` none), and
/// the place it makes, the branch (`None` the top level) and the index among its children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeDropAt {
    pub id: Option<String>,
    pub part: TreeDropPart,
    pub into: Option<String>,
    pub index: usize,
}

/// What a drag over the tree carries: a row of its own, or a thing from another part.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Carried {
    Row(String),
    Thing(DragData),
}

/// A closed branch a row is held inside opens after this many ms, so a row goes deep in one drag.
pub const TREE_OPEN_AFTER_MS: u64 = 600;

/// The places a node can go, as sokkel-ui's `Tree.shared` counts them.
mod places {
    use super::{TreeNode, TreeOrder, find_in};

    /// The children of a branch, or the top level for `None`, as far as they are known; `None`
    /// for a level not loaded.
    pub fn level<'n>(nodes: &'n [TreeNode], into: Option<&str>) -> Option<&'n [TreeNode]> {
        match into {
            None => Some(nodes),
            Some(id) => {
                let (n, _) = find_in(nodes, id)?;
                match &n.children {
                    Some(c) => Some(c),
                    None if n.has_children => None,
                    None => Some(&[]),
                }
            }
        }
    }

    /// A node's parent (`None` the top level) and its place among its parent's children.
    pub fn place(nodes: &[TreeNode], id: &str) -> Option<(Option<String>, usize)> {
        let (_, path) = find_in(nodes, id)?;
        let parent = path.last().map(|p| p.id.clone());
        let at = level(nodes, parent.as_deref())?.iter().position(|n| n.id == id)?;
        Some((parent, at))
    }

    pub fn band_of(nodes: &[TreeNode], id: Option<&str>, order: &TreeOrder) -> Option<String> {
        let band = order.band?;
        Some(band(find_in(nodes, id?)?.0))
    }

    /// The rows of a level a node is counted among: the others of its band, or every other.
    pub fn peers<'n>(
        level: &'n [TreeNode],
        id: Option<&str>,
        band: Option<&str>,
        order: &TreeOrder,
    ) -> Vec<&'n TreeNode> {
        level
            .iter()
            .filter(|n| Some(n.id.as_str()) != id && band.is_none_or(|b| order.band.is_some_and(|f| f(n) == b)))
            .collect()
    }

    /// A node's parent and its place counted among its band.
    pub fn place_in(nodes: &[TreeNode], id: &str, order: &TreeOrder) -> Option<(Option<String>, usize)> {
        let (parent, at) = place(nodes, id)?;
        let Some(band) = band_of(nodes, Some(id), order) else {
            return Some((parent, at));
        };
        let lvl = level(nodes, parent.as_deref()).unwrap_or(&[]);
        let k = peers(lvl, None, Some(&band), order).iter().position(|n| n.id == id)?;
        Some((parent, k))
    }

    /// Where a node (`id`, or `None` for a thing from outside) dropped on a part of a row lands.
    pub fn target(
        nodes: &[TreeNode],
        id: Option<&str>,
        row: &str,
        parent: Option<&str>,
        part: super::TreeDropPart,
        order: &TreeOrder,
    ) -> Option<(Option<String>, usize)> {
        use super::TreeDropPart::*;
        let into = if part == Inside { Some(row) } else { parent };
        let Some(lvl) = level(nodes, into) else {
            return (part == Inside).then(|| (into.map(String::from), 0));
        };
        let band = band_of(nodes, id, order);
        let others = peers(lvl, id, band.as_deref(), order);
        if part == Inside {
            return Some((into.map(String::from), others.len()));
        }
        if order.sorted {
            return None;
        }
        let at = others.iter().position(|n| n.id == row)?;
        Some((into.map(String::from), if part == Before { at } else { at + 1 }))
    }

    /// Where a node dropped on the tree's own ground lands: the top level's end.
    pub fn top(nodes: &[TreeNode], id: Option<&str>, order: &TreeOrder) -> (Option<String>, usize) {
        let band = band_of(nodes, id, order);
        (None, peers(nodes, id, band.as_deref(), order).len())
    }

    /// Whether a node may go to a place: never into or below itself, never where it is.
    pub fn can_move_to(nodes: &[TreeNode], id: &str, into: Option<&str>, index: usize, order: &TreeOrder) -> bool {
        if into == Some(id) {
            return false;
        }
        let Some((parent, at)) = place_in(nodes, id, order) else {
            return false;
        };
        if let Some(into) = into
            && find_in(nodes, into).is_some_and(|(_, path)| path.iter().any(|p| p.id == id))
        {
            return false;
        }
        if order.sorted && parent.as_deref() == into {
            return false;
        }
        !(parent.as_deref() == into && at == index)
    }

    /// The way a key moves a node.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum By {
        Up,
        Down,
        In,
        Out,
    }

    /// Where a node goes on a key, or `None` when it cannot go that way.
    pub fn key_target(nodes: &[TreeNode], id: &str, by: By, order: &TreeOrder) -> Option<(Option<String>, usize)> {
        let (_, whole) = place(nodes, id)?;
        let (parent, at) = place_in(nodes, id, order)?;
        let sorted = order.sorted;
        let band = band_of(nodes, Some(id), order);
        let lvl = level(nodes, parent.as_deref()).unwrap_or(&[]);
        let count = peers(lvl, None, band.as_deref(), order).len();
        match by {
            By::Up => (!sorted && at > 0).then(|| (parent, at - 1)),
            By::Down => (!sorted && at + 1 < count).then(|| (parent, at + 1)),
            By::In => {
                let above = lvl.get(whole.checked_sub(1)?)?;
                let inside = above.children.as_deref()?;
                Some((
                    Some(above.id.clone()),
                    peers(inside, Some(id), band.as_deref(), order).len(),
                ))
            }
            By::Out => {
                let p = parent?;
                let (grand, p_at) = place_in(nodes, &p, order)?;
                if sorted {
                    let gl = level(nodes, grand.as_deref()).unwrap_or(&[]);
                    return Some((grand, peers(gl, Some(id), band.as_deref(), order).len()));
                }
                let together = band.is_none()
                    || find_in(nodes, &p).is_some_and(|(n, _)| order.band.is_some_and(|f| Some(f(n)) == band));
                Some((grand, if together { p_at + 1 } else { 0 }))
            }
        }
    }

    /// The count `moved` says: the level's rows of the node's band, it among them.
    pub fn count(nodes: &[TreeNode], id: &str, into: Option<&str>, order: &TreeOrder) -> usize {
        let band = band_of(nodes, Some(id), order);
        let lvl = level(nodes, into).unwrap_or(&[]);
        let n = peers(lvl, None, band.as_deref(), order);
        if n.iter().any(|x| x.id == id) {
            n.len()
        } else {
            n.len() + 1
        }
    }
}

/// A toggle at each row's end, such as show and lock (`rowToggles`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowToggle {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub icon_off: Option<String>,
    /// The nodes it is set on.
    pub on: HashSet<String>,
}

impl RowToggle {
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: impl Into<String>) -> RowToggle {
        RowToggle {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            icon_off: None,
            on: HashSet::new(),
        }
    }

    /// The glyph while it is not set.
    pub fn icon_off(mut self, glyph: impl Into<String>) -> Self {
        self.icon_off = Some(glyph.into());
        self
    }

    /// The nodes it is set on.
    pub fn set_on(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.on = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn is_on(&self, id: &str) -> bool {
        self.on.contains(id)
    }
}

/// Which of the focused row's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TreeViewFocus {
    #[default]
    None,
    /// The tree's one stop: its focused row.
    Row,
    /// A row toggle of the focused row, by its place.
    Toggle(usize),
    /// The focused row's actions button.
    Actions,
    /// The rename field.
    Rename,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeViewEvent {
    /// Not the tree's; Tab past its last stop is one.
    Ignored,
    Moved,
    Hovered,
    /// A branch opened or closed.
    Toggled,
    /// The choice to keep (`onSelectedChange`): the chosen nodes' ids.
    SelectedChange(Vec<String>),
    /// A branch marked as having children was opened first: load its level (`loadChildren`).
    Load(String),
    /// Try again on a level that did not load.
    Retry(String),
    /// Try again on the app's search.
    SearchRetry,
    /// A row toggle flipped (`onValueChange`): the toggle's id, the node's, and the new value.
    RowToggle {
        toggle: String,
        id: String,
        on: bool,
    },
    MenuOpened,
    MenuClosed,
    /// A row menu's row chosen: the node and the row's place among the menu's rows.
    MenuAction {
        id: String,
        index: usize,
    },
    RenameOpened,
    /// The rename field's text changed.
    Edited,
    /// The rename dropped (Escape, or the name empty or unchanged).
    RenameClosed,
    /// A name to keep (`onRename`): the field closes; [`TreeViewState::refuse`] opens it again
    /// with the reason.
    Rename {
        id: String,
        name: String,
    },
    /// A row moved from the keyboard or by a drag (`onMove`), or the node a thing from another
    /// part stands for (`nodeOf`): into the branch (`None` for the top level), at its place among
    /// the children it joins, counted without it.
    Move {
        id: String,
        into: Option<String>,
        index: usize,
    },
    /// A drag over the tree went on: where it would land changed ([`TreeViewState::drop_at`]).
    Carried,
    /// A thing from another part let go on the tree (`onDrop`): its data, the branch (`None` for
    /// the top level) and its place among the children.
    Drop {
        drag: DragData,
        into: Option<String>,
        index: usize,
    },
}

/// One visible row.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    Node {
        id: String,
        depth: u16,
        /// A search result's ancestors' labels.
        trail: Option<Vec<String>>,
    },
    Loading {
        depth: u16,
    },
    Failed {
        id: String,
        depth: u16,
    },
    Empty {
        depth: u16,
    },
}

impl Line {
    /// Where focus may stand: a node's row, or a failed level's retry.
    fn spot(&self) -> Option<Spot> {
        match self {
            Line::Node { id, .. } => Some(Spot::Node(id.clone())),
            Line::Failed { id, .. } => Some(Spot::Retry(id.clone())),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Spot {
    Node(String),
    Retry(String),
}

/// A piece under the pointer, by the visible row it stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Row(usize),
    Chevron(usize),
    Check(usize),
    Toggle(usize, usize),
    Actions(usize),
    Retry(usize),
    SearchRetry,
}

/// The open branches, the focus, the rename field and the menu: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct TreeViewState {
    pub focus: TreeViewFocus,
    expanded: HashSet<String>,
    at: Option<Spot>,
    /// The last row pressed: where a run starts.
    anchor: Option<String>,
    top: usize,
    hover: Option<Hit>,
    pub menu: MenuState,
    menu_row: Option<String>,
    renaming: Option<(String, LineInput)>,
    refusal: Option<String>,
    /// The single choice last seen, to open the tree down to a new one made outside.
    seen: Option<String>,
    /// Words to say once in the status line (`moved`).
    said: Option<String>,
    hits: Vec<(Hit, Rect)>,
    menu_at: Option<Rect>,
    cursor_at: Option<Position>,
    view: usize,
    area: Rect,
    /// The row the main button went down on, while it is down.
    held: Option<Held<String>>,
    /// What a drag over the tree carries, and where it would land.
    carried: Option<Carried>,
    drop: Option<TreeDropAt>,
    /// The closed branch a drag is held inside, and when the hold was first seen (`tick`).
    opening: Option<(String, Option<u64>)>,
}

impl TreeViewState {
    pub fn new() -> TreeViewState {
        TreeViewState::default()
    }

    pub fn focused(mut self, focus: TreeViewFocus) -> TreeViewState {
        self.focus = focus;
        self
    }

    /// The row with focus, by its node's id.
    pub fn focus_on(mut self, id: impl Into<String>) -> TreeViewState {
        self.at = Some(Spot::Node(id.into()));
        self
    }

    /// The node whose row has focus.
    pub fn focused_id(&self) -> Option<&str> {
        match &self.at {
            Some(Spot::Node(id)) => Some(id),
            _ => None,
        }
    }

    pub fn is_expanded(&self, id: &str) -> bool {
        self.expanded.contains(id)
    }

    /// Open a branch (`defaultExpanded`).
    pub fn expand(&mut self, id: impl Into<String>) {
        self.expanded.insert(id.into());
    }

    pub fn collapse(&mut self, id: &str) {
        self.expanded.remove(id);
    }

    /// The pointer is on a row, by its place among the visible rows.
    pub fn hover_row(mut self, k: usize) -> TreeViewState {
        self.hover = Some(Hit::Row(k));
        self
    }

    /// The node being renamed, and the name in its field.
    pub fn renaming(&self) -> Option<(&str, &str)> {
        self.renaming.as_ref().map(|(id, f)| (id.as_str(), f.value()))
    }

    /// The app refused a name ([`TreeViewEvent::Rename`]): the field opens again on `id` with
    /// `name`, in the critical edge, the reason under it until the name is changed or dropped.
    pub fn refuse(&mut self, id: impl Into<String>, name: impl Into<String>, reason: impl Into<String>) {
        let id = id.into();
        self.at = Some(Spot::Node(id.clone()));
        self.renaming = Some((id, LineInput::new(name)));
        self.refusal = Some(reason.into());
        self.focus = TreeViewFocus::Rename;
    }

    /// The refusal shown under the rename field.
    pub fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    /// Where the terminal's cursor goes while the rename field has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// The first visible row drawn.
    pub fn top(&self) -> usize {
        self.top
    }

    /// Where the focused row's actions button was drawn: its menu's anchor.
    pub fn menu_anchor(&self) -> Option<Rect> {
        self.menu_at.filter(|_| self.menu.open)
    }

    /// Where a drag over the tree would land, while one goes on.
    pub fn drop_at(&self) -> Option<&TreeDropAt> {
        self.drop.as_ref()
    }

    /// The row a drag carries, by its node's id, while it is dragged.
    pub fn dragging(&self) -> Option<&str> {
        match &self.carried {
            Some(Carried::Row(id)) => Some(id),
            _ => None,
        }
    }

    /// A drag from another part left the tree, or was put back: no place is drawn.
    pub fn drag_leave(&mut self) {
        if matches!(self.carried, Some(Carried::Thing(_))) {
            self.carried = None;
        }
        self.drop = None;
        self.opening = None;
    }
}

/// A node as its row draws it: the node and whether it is a search result.
struct Found<'n> {
    node: &'n TreeNode,
    parents: Vec<&'n TreeNode>,
}

/// A tree. Build it each frame from the app's nodes, choice, levels and toggles; draw it with its
/// [`TreeViewState`], and the row menu last ([`Tree::render_menu`]).
#[derive(Debug, Clone)]
pub struct Tree<'a> {
    look: &'a Look,
    label: String,
    nodes: Vec<TreeNode>,
    selection: TreeSelection,
    choosing: TreeChoosing,
    selected: Vec<String>,
    query: String,
    search: Option<TreeSearch>,
    holding: HashSet<String>,
    unavailable: HashMap<String, String>,
    loads: HashMap<String, LevelLoad>,
    open_on_choose: bool,
    cut: text::Cut,
    actions: Vec<PopupRow>,
    actions_for: HashMap<String, Vec<PopupRow>>,
    renames: bool,
    toggles: Vec<RowToggle>,
    movable: bool,
    can_move: Option<fn(&TreeNode, Option<&TreeNode>) -> bool>,
    order: TreeOrder,
    drops: bool,
    accepts: Option<fn(&DragData) -> bool>,
    node_of: Option<fn(&DragData) -> Option<String>>,
    surface: Option<&'static str>,
    words: TreeViewWords,
}

/// The separators a middle cut keeps the label's end from, the last one found.
const TAIL_SEPARATORS: [&str; 7] = [": ", " - ", " \u{2013} ", " \u{2014} ", " / ", ", ", " | "];
const TAIL_MAX: usize = 24;
const TAIL_CHARS: usize = 12;
const HEAD_MIN_CHARS: usize = 4;

/// Where a middle cut splits a label, a byte offset: from its last separator when that leaves a
/// short tail, else its last words; 0 keeps it whole (`labelTail`).
pub fn label_tail(label: &str) -> usize {
    let chars: Vec<(usize, char)> = label.char_indices().collect();
    let n = chars.len();
    let at = TAIL_SEPARATORS.iter().filter_map(|s| label.rfind(s)).max();
    if let Some(at) = at
        && at > 0
        && label[at..].chars().count() <= TAIL_MAX
    {
        return at;
    }
    // The space before the word the last TAIL_CHARS characters begin in.
    let byte_at = |k: usize| chars.get(k).map_or(label.len(), |c| c.0);
    let limit = n.saturating_sub(TAIL_CHARS);
    let word = label[..byte_at(limit + 1).min(label.len())].rfind(' ');
    match word {
        Some(w) if w > 0 => {
            if label[w..].chars().count() <= TAIL_MAX {
                w
            } else {
                byte_at(limit)
            }
        }
        _ => label.rfind(' ').unwrap_or(0),
    }
}

/// A label cut to `room` cells: at its end, or with `Cut::Middle` before its tail, a row too
/// narrow to keep the tail beside four characters of the head cutting at its end.
pub fn cut_label(label: &str, room: usize, cut: text::Cut, ellipsis: &str) -> String {
    if text::width(label) <= room {
        return label.to_string();
    }
    if cut == text::Cut::Middle {
        let split = label_tail(label);
        if split > 0 {
            let tail = &label[split..];
            let head_room = room.saturating_sub(text::width(tail) + text::width(ellipsis));
            let head = label[..split].trim_end();
            if head_room >= HEAD_MIN_CHARS.min(head.chars().count()) && head_room > 0 {
                let mut out = String::new();
                let mut used = 0;
                for c in head.chars() {
                    let w = text::char_width(c);
                    if used + w > head_room {
                        break;
                    }
                    out.push(c);
                    used += w;
                }
                if out.chars().count() >= HEAD_MIN_CHARS.min(head.chars().count()) {
                    return format!("{}{ellipsis}{tail}", out.trim_end());
                }
            }
        }
    }
    text::truncate(label, room, ellipsis)
}

/// Move `id` into the branch `into` (`None` for the top level) at `index` among the children it
/// joins, counted without it (`moveTreeNode`): what an app holding the tree whole does with
/// [`TreeViewEvent::Move`]. Nothing moves into itself or below itself.
pub fn move_tree_node(nodes: &mut Vec<TreeNode>, id: &str, into: Option<&str>, index: usize) -> bool {
    fn holds(n: &TreeNode, id: &str) -> bool {
        n.children
            .as_ref()
            .is_some_and(|c| c.iter().any(|k| k.id == id || holds(k, id)))
    }
    fn take(nodes: &mut Vec<TreeNode>, id: &str) -> Option<TreeNode> {
        if let Some(k) = nodes.iter().position(|n| n.id == id) {
            return Some(nodes.remove(k));
        }
        nodes
            .iter_mut()
            .find_map(|n| n.children.as_mut().and_then(|c| take(c, id)))
    }
    fn level<'n>(nodes: &'n mut [TreeNode], into: &str) -> Option<&'n mut Vec<TreeNode>> {
        for n in nodes.iter_mut() {
            if n.id == into {
                return n.children.as_mut();
            }
            if let Some(found) = n.children.as_mut().and_then(|c| level(c, into)) {
                return Some(found);
            }
        }
        None
    }
    if let Some(into) = into {
        if into == id {
            return false;
        }
        let below = find_in(nodes, id).is_some_and(|(n, _)| n.id == into || holds(n, into));
        if below {
            return false;
        }
    }
    let Some(node) = take(nodes, id) else {
        return false;
    };
    let target = match into {
        None => Some(nodes),
        Some(into) => level(nodes, into),
    };
    match target {
        Some(t) => {
            let at = index.min(t.len());
            t.insert(at, node);
            true
        }
        None => false,
    }
}

/// A node by its id, and its ancestors, outermost first.
fn find_in<'n>(nodes: &'n [TreeNode], id: &str) -> Option<(&'n TreeNode, Vec<&'n TreeNode>)> {
    fn walk<'n>(nodes: &'n [TreeNode], id: &str, path: &mut Vec<&'n TreeNode>) -> Option<&'n TreeNode> {
        for n in nodes {
            if n.id == id {
                return Some(n);
            }
            if let Some(c) = &n.children {
                path.push(n);
                if let Some(found) = walk(c, id, path) {
                    return Some(found);
                }
                path.pop();
            }
        }
        None
    }
    let mut path = Vec::new();
    walk(nodes, id, &mut path).map(|n| (n, path))
}

impl<'a> Tree<'a> {
    pub fn new(look: &'a Look, label: impl Into<String>, nodes: impl IntoIterator<Item = TreeNode>) -> Tree<'a> {
        Tree {
            look,
            label: label.into(),
            nodes: nodes.into_iter().collect(),
            selection: TreeSelection::Single,
            choosing: TreeChoosing::Toggle,
            selected: Vec::new(),
            query: String::new(),
            search: None,
            holding: HashSet::new(),
            unavailable: HashMap::new(),
            loads: HashMap::new(),
            open_on_choose: false,
            cut: text::Cut::End,
            actions: Vec::new(),
            actions_for: HashMap::new(),
            renames: false,
            toggles: Vec::new(),
            movable: false,
            can_move: None,
            order: TreeOrder::default(),
            drops: false,
            accepts: None,
            node_of: None,
            surface: None,
            words: TreeViewWords::default(),
        }
    }

    /// One row, several, or none (`selectionMode`).
    pub fn selection(mut self, mode: TreeSelection) -> Self {
        self.selection = mode;
        self
    }

    /// How a plain press chooses in multiple choice (`selectionBehavior`).
    pub fn choosing(mut self, how: TreeChoosing) -> Self {
        self.choosing = how;
        self
    }

    /// The chosen nodes' ids (`selected`).
    pub fn selected(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.selected = ids.into_iter().map(Into::into).collect();
        self
    }

    /// The query: the matches under their ancestors, marked.
    pub fn query(mut self, q: impl Into<String>) -> Self {
        self.query = q.into();
        self
    }

    /// The app's search answering the query over the whole hierarchy (`search`).
    pub fn search(mut self, answer: TreeSearch) -> Self {
        self.search = Some(answer);
        self
    }

    /// Where a chosen node not loaded yet sits (`trails`): its ancestors' ids, so their rows show
    /// that they hold a choice.
    pub fn trail(mut self, ancestors: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.holding.extend(ancestors.into_iter().map(Into::into));
        self
    }

    /// A node that may not be chosen, and why: its row is shut, its branch still opens.
    pub fn unavailable(mut self, id: impl Into<String>, reason: impl Into<String>) -> Self {
        self.unavailable.insert(id.into(), reason.into());
        self
    }

    /// A level the app is loading, or that did not load.
    pub fn load(mut self, id: impl Into<String>, load: LevelLoad) -> Self {
        self.loads.insert(id.into(), load);
        self
    }

    /// Choosing a closed branch opens it (`openOnChoose`).
    pub fn open_on_choose(mut self, on: bool) -> Self {
        self.open_on_choose = on;
        self
    }

    /// Where a label too long for its row is cut (`cut`).
    pub fn cut(mut self, cut: text::Cut) -> Self {
        self.cut = cut;
        self
    }

    /// Every row's menu (`actions`): an actions button at its end.
    pub fn actions(mut self, rows: impl IntoIterator<Item = PopupRow>) -> Self {
        self.actions = rows.into_iter().collect();
        self
    }

    /// One row's menu in place of [`Tree::actions`]; empty for none.
    pub fn actions_for(mut self, id: impl Into<String>, rows: impl IntoIterator<Item = PopupRow>) -> Self {
        self.actions_for.insert(id.into(), rows.into_iter().collect());
        self
    }

    /// Rows rename in place (`onRename`): F2, or [`Tree::start_rename`].
    pub fn renames(mut self, on: bool) -> Self {
        self.renames = on;
        self
    }

    /// A toggle at each row's end (`rowToggles`).
    pub fn row_toggle(mut self, toggle: RowToggle) -> Self {
        self.toggles.push(toggle);
        self
    }

    /// Rows move from the keyboard (`onMove`).
    pub fn movable(mut self, on: bool) -> Self {
        self.movable = on;
        self
    }

    /// Whether a node may go into a branch (`None`: the top level), beyond the tree's own rule.
    pub fn can_move(mut self, rule: fn(&TreeNode, Option<&TreeNode>) -> bool) -> Self {
        self.can_move = Some(rule);
        self
    }

    /// Drawn on another surface than the page (`popover`, `sidebar`): the rows' grounds on it.
    /// The order the app keeps each level in (`order`): a move counts its place among the node's
    /// band, and a place the order would not keep is never offered.
    pub fn order(mut self, order: TreeOrder) -> Self {
        self.order = order;
        self
    }

    /// Takes things dragged from another part (`onDrop`), handed over by the app through
    /// [`Tree::drag_over`] and [`Tree::drop_on`].
    pub fn drops(mut self, on: bool) -> Self {
        self.drops = on;
        self
    }

    /// Which things from another part the tree takes (`accepts`); every one without it.
    pub fn accepts(mut self, rule: fn(&DragData) -> bool) -> Self {
        self.accepts = Some(rule);
        self
    }

    /// Which of the tree's own nodes a thing from another part is (`nodeOf`): let go on the tree,
    /// it moves that node ([`TreeViewEvent::Move`]) in place of a drop.
    pub fn node_of(mut self, rule: fn(&DragData) -> Option<String>) -> Self {
        self.node_of = Some(rule);
        self
    }

    pub fn on_surface(mut self, surface: &'static str) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn words(mut self, words: TreeViewWords) -> Self {
        self.words = words;
        self
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// A node by its id, loaded or a search result, and its ancestors.
    fn find(&self, id: &str) -> Option<Found<'_>> {
        if let Some((node, parents)) = find_in(&self.nodes, id) {
            return Some(Found { node, parents });
        }
        if let Some(TreeSearch::Found(found)) = &self.search {
            return found.iter().find(|(n, _)| n.id == id).map(|(n, _)| Found {
                node: n,
                parents: Vec::new(),
            });
        }
        None
    }

    fn menu_rows(&self, id: &str) -> &[PopupRow] {
        self.actions_for.get(id).map_or(&self.actions[..], |r| &r[..])
    }

    fn holds_choice(&self, node: &TreeNode) -> bool {
        fn any(nodes: &[TreeNode], value: &[String]) -> bool {
            nodes
                .iter()
                .any(|n| value.contains(&n.id) || n.children.as_ref().is_some_and(|c| any(c, value)))
        }
        !self.selected.contains(&node.id)
            && (self.holding.contains(&node.id) || node.children.as_ref().is_some_and(|c| any(c, &self.selected)))
    }

    fn matches(&self, label: &str) -> bool {
        label.to_lowercase().contains(&self.query.trim().to_lowercase())
    }

    fn lines(&self, state: &TreeViewState) -> Vec<Line> {
        let mut out = Vec::new();
        if self.searching() {
            match &self.search {
                Some(TreeSearch::Found(found)) => {
                    for (n, trail) in found {
                        out.push(Line::Node {
                            id: n.id.clone(),
                            depth: 0,
                            trail: Some(trail.clone()),
                        });
                    }
                }
                Some(_) => {}
                None => {
                    // The loaded nodes: each match under its ancestors, open.
                    fn walk(t: &Tree, nodes: &[TreeNode], depth: u16, out: &mut Vec<Line>) -> bool {
                        let mut any = false;
                        for n in nodes {
                            let mut below = Vec::new();
                            let inner = n.children.as_ref().is_some_and(|c| walk(t, c, depth + 1, &mut below));
                            if inner || t.matches(&n.label) {
                                out.push(Line::Node {
                                    id: n.id.clone(),
                                    depth,
                                    trail: None,
                                });
                                out.extend(below);
                                any = true;
                            }
                        }
                        any
                    }
                    walk(self, &self.nodes, 0, &mut out);
                }
            }
            return out;
        }
        fn walk(t: &Tree, state: &TreeViewState, nodes: &[TreeNode], depth: u16, out: &mut Vec<Line>) {
            for n in nodes {
                out.push(Line::Node {
                    id: n.id.clone(),
                    depth,
                    trail: None,
                });
                if !n.is_branch() || !state.expanded.contains(&n.id) {
                    continue;
                }
                match (t.loads.get(&n.id), &n.children) {
                    (Some(LevelLoad::Loading), _) | (None, None) => out.push(Line::Loading { depth: depth + 1 }),
                    (Some(LevelLoad::Failed), _) => out.push(Line::Failed {
                        id: n.id.clone(),
                        depth: depth + 1,
                    }),
                    (None, Some(c)) if c.is_empty() => out.push(Line::Empty { depth: depth + 1 }),
                    (None, Some(c)) => walk(t, state, c, depth + 1, out),
                }
            }
        }
        walk(self, state, &self.nodes, 0, &mut out);
        out
    }

    /// The visible row with focus: the focused spot while it is drawn, else the first that takes
    /// focus.
    fn focus_line(&self, lines: &[Line], state: &TreeViewState) -> Option<usize> {
        state
            .at
            .as_ref()
            .and_then(|s| lines.iter().position(|l| l.spot().as_ref() == Some(s)))
            .or_else(|| lines.iter().position(|l| l.spot().is_some()))
    }

    fn line_id(lines: &[Line], k: usize) -> Option<&str> {
        match lines.get(k) {
            Some(Line::Node { id, .. }) => Some(id),
            _ => None,
        }
    }

    /// The focused row's toggles and actions: the stops Tab makes after it.
    fn row_stops(&self, id: Option<&str>) -> Vec<TreeViewFocus> {
        let mut out = vec![TreeViewFocus::Row];
        let Some(id) = id else { return out };
        if self.search_row(id) {
            return out;
        }
        out.extend((0..self.toggles.len()).map(TreeViewFocus::Toggle));
        if !self.menu_rows(id).is_empty() {
            out.push(TreeViewFocus::Actions);
        }
        out
    }

    /// A search result from the app's search: no toggles, no menu, no rename.
    fn search_row(&self, id: &str) -> bool {
        self.searching() && matches!(&self.search, Some(TreeSearch::Found(_))) && find_in(&self.nodes, id).is_none()
    }

    /// What the status line says: the words a move left once, else the focused row's whole label
    /// with its trail, its reason when shut, its meta; a toggle's label and state; the actions'
    /// word; the rename field's name.
    pub fn tip(&self, state: &TreeViewState) -> Option<Tip> {
        // While a drag goes on, the copy that follows the pointer: what it carries.
        match &state.carried {
            Some(Carried::Row(id)) => {
                let label = self.find(id)?.node.label.clone();
                return Some(Tip {
                    words: label,
                    shortcut: None,
                });
            }
            Some(Carried::Thing(d)) => {
                return Some(Tip {
                    words: d.label.clone(),
                    shortcut: None,
                });
            }
            None => {}
        }
        if let Some(said) = &state.said {
            return Some(Tip {
                words: said.clone(),
                shortcut: None,
            });
        }
        let lines = self.lines(state);
        let k = self.focus_line(&lines, state)?;
        let id = match &lines[k] {
            Line::Node { id, .. } => id.clone(),
            Line::Failed { .. } => {
                return Some(Tip {
                    words: format!("{} {}", self.words.failed, self.words.retry),
                    shortcut: Some("Enter".into()),
                });
            }
            _ => return None,
        };
        let found = self.find(&id)?;
        match state.focus {
            TreeViewFocus::Toggle(t) => {
                let toggle = self.toggles.get(t)?;
                return Some(Tip {
                    words: format!("{}: {}", toggle.label, found.node.label),
                    shortcut: Some("Space".into()),
                });
            }
            TreeViewFocus::Actions => {
                return Some(Tip {
                    words: format!("{}: {}", self.words.actions, found.node.label),
                    shortcut: Some("Enter".into()),
                });
            }
            TreeViewFocus::Rename => {
                return Some(Tip {
                    words: self.words.rename.replace("{item}", &found.node.label),
                    shortcut: Some("Enter Esc".into()),
                });
            }
            _ => {}
        }
        let mut words = found.node.label.clone();
        if let Line::Node { trail: Some(trail), .. } = &lines[k]
            && !trail.is_empty()
        {
            words = format!("{words}, {}", trail.join(" / "));
        }
        if let Some(r) = self.unavailable.get(&id) {
            words = format!("{words}: {r}");
        }
        if let Some(m) = &found.node.meta {
            words = format!("{words} ({m})");
        }
        Some(Tip { words, shortcut: None })
    }

    fn toggle_branch(&self, state: &mut TreeViewState, id: &str, open: bool) -> TreeViewEvent {
        let Some(found) = self.find(id) else {
            return TreeViewEvent::Ignored;
        };
        if open {
            state.expanded.insert(id.to_string());
            if found.node.has_children && found.node.children.is_none() && !self.loads.contains_key(id) {
                return TreeViewEvent::Load(id.to_string());
            }
        } else {
            state.expanded.remove(id);
        }
        TreeViewEvent::Toggled
    }

    /// How a choice is made: a plain press, adding or taking away one row, or a run.
    fn choose(&self, state: &mut TreeViewState, lines: &[Line], k: usize, how: Choose) -> TreeViewEvent {
        let id = match lines.get(k) {
            Some(Line::Node { id, .. }) => id.clone(),
            Some(Line::Failed { id, .. }) => return TreeViewEvent::Retry(id.clone()),
            _ => return TreeViewEvent::Ignored,
        };
        let shut = self.unavailable.contains_key(&id);
        let chosen = self.selected.contains(&id);
        let opens = self.open_on_choose
            && !self.searching()
            && self.find(&id).is_some_and(|f| f.node.is_branch())
            && !state.expanded.contains(&id);
        let event = match (self.selection, how) {
            (TreeSelection::None, _) => TreeViewEvent::Ignored,
            (_, _) if shut && !chosen => TreeViewEvent::Ignored,
            (TreeSelection::Single, _) => TreeViewEvent::SelectedChange(vec![id.clone()]),
            (TreeSelection::Multiple, Choose::Run) => {
                let from = state
                    .anchor
                    .as_ref()
                    .and_then(|a| lines.iter().position(|l| matches!(l, Line::Node { id, .. } if id == a)))
                    .unwrap_or(k);
                let (a, b) = (from.min(k), from.max(k));
                let run: Vec<String> = (a..=b)
                    .filter_map(|i| Self::line_id(lines, i))
                    .filter(|i| !self.unavailable.contains_key(*i))
                    .map(String::from)
                    .collect();
                return TreeViewEvent::SelectedChange(run);
            }
            (TreeSelection::Multiple, Choose::Plain) if self.choosing == TreeChoosing::Replace => {
                TreeViewEvent::SelectedChange(vec![id.clone()])
            }
            (TreeSelection::Multiple, _) => {
                let mut v = self.selected.clone();
                if let Some(at) = v.iter().position(|x| *x == id) {
                    v.remove(at);
                } else {
                    v.push(id.clone());
                }
                TreeViewEvent::SelectedChange(v)
            }
        };
        state.anchor = Some(id.clone());
        if opens {
            let load = self.toggle_branch(state, &id, true);
            if matches!(event, TreeViewEvent::Ignored) {
                return load;
            }
        }
        event
    }

    /// Open the rename field on `id` (a menu's Rename, `row.rename()`), its name chosen.
    pub fn start_rename(&self, state: &mut TreeViewState, id: &str) -> TreeViewEvent {
        let Some(found) = self.find(id) else {
            return TreeViewEvent::Ignored;
        };
        if !self.renames || !found.node.renamable || self.search_row(id) {
            return TreeViewEvent::Ignored;
        }
        state.at = Some(Spot::Node(id.to_string()));
        state.renaming = Some((id.to_string(), LineInput::new(found.node.label.clone())));
        state.refusal = None;
        state.focus = TreeViewFocus::Rename;
        TreeViewEvent::RenameOpened
    }

    fn rename_key(&self, state: &mut TreeViewState, key: KeyPress) -> TreeViewEvent {
        let Some((id, field)) = state.renaming.as_mut() else {
            return TreeViewEvent::Ignored;
        };
        match key.key {
            Key::Escape => {
                state.renaming = None;
                state.refusal = None;
                state.focus = TreeViewFocus::Row;
                TreeViewEvent::RenameClosed
            }
            Key::Enter => {
                let name = field.value().trim().to_string();
                let id = id.clone();
                let was = self.find(&id).map(|f| f.node.label.clone()).unwrap_or_default();
                state.renaming = None;
                state.refusal = None;
                state.focus = TreeViewFocus::Row;
                if name.is_empty() || name == was {
                    TreeViewEvent::RenameClosed
                } else {
                    TreeViewEvent::Rename { id, name }
                }
            }
            Key::Tab | Key::BackTab => TreeViewEvent::Ignored,
            _ => match field.key(key, true) {
                LineEdit::Edited => {
                    state.refusal = None;
                    TreeViewEvent::Edited
                }
                LineEdit::Moved => TreeViewEvent::Moved,
                LineEdit::Ignored => TreeViewEvent::Ignored,
            },
        }
    }

    /// A move from the keyboard: `,` up a place, `.` down, `>` into the branch above, `<` out
    /// beside its parent.
    fn move_key(&self, state: &mut TreeViewState, id: &str, key: KeyPress) -> TreeViewEvent {
        use places::By;
        let by = match (key.place_move(), key.key) {
            (Some(false), _) => By::Up,
            (Some(true), _) => By::Down,
            (None, Key::Char('>')) => By::In,
            (None, Key::Char('<')) => By::Out,
            _ => return TreeViewEvent::Ignored,
        };
        let Some((into, index)) = places::key_target(&self.nodes, id, by, &self.order) else {
            return TreeViewEvent::Ignored;
        };
        if !places::can_move_to(&self.nodes, id, into.as_deref(), index, &self.order) {
            return TreeViewEvent::Ignored;
        }
        self.moved(state, id, into, index)
    }

    /// A move the tree's own rule lets through ([`Tree::can_move`]), said once in the status line;
    /// the branch it goes into opens.
    fn moved(&self, state: &mut TreeViewState, id: &str, into: Option<String>, index: usize) -> TreeViewEvent {
        let Some(found) = self.find(id) else {
            return TreeViewEvent::Ignored;
        };
        let into_node = into.as_deref().and_then(|i| self.find(i)).map(|f| f.node);
        if self.can_move.is_some_and(|rule| !rule(found.node, into_node)) {
            return TreeViewEvent::Ignored;
        }
        if let Some(i) = &into {
            state.expanded.insert(i.clone());
        }
        let count = places::count(&self.nodes, id, into.as_deref(), &self.order);
        let into_words = into_node.map_or_else(|| self.words.top_level.clone(), |n| n.label.clone());
        state.said = Some(self.words.say_moved(&found.node.label, index + 1, count, &into_words));
        TreeViewEvent::Move {
            id: id.to_string(),
            into,
            index,
        }
    }

    /// The visible row under the pointer, by its place.
    fn row_at(state: &TreeViewState, at: Position) -> Option<usize> {
        state
            .hits
            .iter()
            .find(|(_, r)| r.contains(at))
            .and_then(|&(h, _)| match h {
                Hit::Row(k) | Hit::Chevron(k) | Hit::Check(k) | Hit::Toggle(k, _) | Hit::Actions(k) => Some(k),
                _ => None,
            })
    }

    /// Where a drag carrying `moving` (a node of the tree's, or none for a thing from outside)
    /// would land with the pointer at `at`. A row is one cell high, so the pointer is always at its
    /// middle: a branch takes it inside, a leaf after it; over the row's indent and toggle (left of
    /// its icon) it goes before the row. Below the rows, the top level's end.
    fn aim(&self, state: &TreeViewState, moving: Option<&str>, at: Position) -> Option<TreeDropAt> {
        if !state.area.contains(at) {
            return None;
        }
        let lines = self.lines(state);
        let (id, part, target) = match Self::row_at(state, at) {
            Some(k) => {
                let Some(Line::Node { id, depth, trail: None }) = lines.get(k) else {
                    return None;
                };
                let found = self.find(id)?;
                let branch = found.node.is_branch() && !self.searching();
                let zone = state.area.x + 1 + depth * 2 + 2;
                let part = if at.x < zone {
                    TreeDropPart::Before
                } else if branch {
                    TreeDropPart::Inside
                } else {
                    TreeDropPart::After
                };
                let parent = found.parents.last().map(|p| p.id.as_str());
                let target = places::target(&self.nodes, moving, id, parent, part, &self.order)?;
                (Some(id.clone()), part, target)
            }
            None if at.y >= state.area.y + lines.len().saturating_sub(state.top) as u16 => (
                None,
                TreeDropPart::Inside,
                places::top(&self.nodes, moving, &self.order),
            ),
            None => return None,
        };
        if let Some(m) = moving {
            if !places::can_move_to(&self.nodes, m, target.0.as_deref(), target.1, &self.order) {
                return None;
            }
            let node = self.find(m)?.node;
            let into = target.0.as_deref().and_then(|i| self.find(i)).map(|f| f.node);
            if self.can_move.is_some_and(|rule| !rule(node, into)) {
                return None;
            }
        }
        Some(TreeDropAt {
            id,
            part,
            into: target.0,
            index: target.1,
        })
    }

    /// Follow a drag to `at`: where it would land, and the closed branch it is held inside.
    fn follow(&self, state: &mut TreeViewState, moving: Option<&str>, at: Position) -> TreeViewEvent {
        let next = self.aim(state, moving, at);
        let hold = next
            .as_ref()
            .filter(|d| d.part == TreeDropPart::Inside)
            .and_then(|d| d.id.clone())
            .filter(|id| !state.expanded.contains(id));
        if state.opening.as_ref().map(|(id, _)| id) != hold.as_ref() {
            state.opening = hold.map(|id| (id, None));
        }
        if next == state.drop {
            return TreeViewEvent::Ignored;
        }
        state.drop = next;
        TreeViewEvent::Carried
    }

    /// Whether the tree takes a thing from another part.
    fn takes(&self, drag: &DragData) -> bool {
        (self.drops || self.node_of.is_some()) && self.accepts.is_none_or(|rule| rule(drag))
    }

    /// The tree's node a thing from another part stands for (`nodeOf`), when the tree holds it.
    fn node_for(&self, drag: &DragData) -> Option<String> {
        self.node_of
            .and_then(|rule| rule(drag))
            .filter(|id| self.find(id).is_some())
    }

    /// The places a thing from another part may be carried to by the keyboard
    /// ([`crate::KeyCarry`]): every visible row, where the tree takes it. Its middle handed to
    /// [`Tree::drag_over`] lands inside a branch or after a leaf.
    pub fn carry_targets(&self, state: &TreeViewState, drag: &DragData) -> Vec<Rect> {
        if !self.takes(drag) || (self.node_for(drag).is_none() && !self.drops) {
            return Vec::new();
        }
        state
            .hits
            .iter()
            .filter_map(|&(h, r)| match h {
                Hit::Row(_) => Some(r),
                _ => None,
            })
            .collect()
    }

    /// A thing from another part dragged over the tree at `at` (the app hands its drag over):
    /// where it would land is drawn, a closed branch held inside opens after
    /// [`TREE_OPEN_AFTER_MS`] ([`Tree::tick`]). A thing the tree does not take is not drawn.
    pub fn drag_over(&self, state: &mut TreeViewState, drag: &DragData, at: Position) -> TreeViewEvent {
        let moving = self.node_for(drag);
        if !self.takes(drag) || (moving.is_none() && !self.drops) {
            state.drag_leave();
            return TreeViewEvent::Ignored;
        }
        state.carried = Some(Carried::Thing(drag.clone()));
        self.follow(state, moving.as_deref(), at)
    }

    /// A thing from another part let go on the tree at `at`: the node it stands for moves
    /// ([`TreeViewEvent::Move`], `nodeOf`), or it drops ([`TreeViewEvent::Drop`], `onDrop`).
    pub fn drop_on(&self, state: &mut TreeViewState, drag: &DragData, at: Position) -> TreeViewEvent {
        self.drag_over(state, drag, at);
        let landed = state.drop.take();
        state.drag_leave();
        let Some(d) = landed else {
            return TreeViewEvent::Ignored;
        };
        match self.node_for(drag) {
            Some(id) => self.moved(state, &id, d.into, d.index),
            None => TreeViewEvent::Drop {
                drag: drag.clone(),
                into: d.into,
                index: d.index,
            },
        }
    }

    /// The clock, in ms: a closed branch a drag is held inside opens once it has been held
    /// [`TREE_OPEN_AFTER_MS`] (a pointer event carries no time).
    pub fn tick(&self, state: &mut TreeViewState, now_ms: u64) -> TreeViewEvent {
        let Some((id, since)) = state.opening.clone() else {
            return TreeViewEvent::Ignored;
        };
        match since {
            None => {
                state.opening = Some((id, Some(now_ms)));
                TreeViewEvent::Ignored
            }
            Some(t) if now_ms.saturating_sub(t) >= TREE_OPEN_AFTER_MS => {
                state.opening = None;
                self.toggle_branch(state, &id, true)
            }
            _ => TreeViewEvent::Ignored,
        }
    }

    fn said_by_menu(&self, state: &mut TreeViewState, ev: MenuEvent) -> TreeViewEvent {
        match ev {
            MenuEvent::Opened => TreeViewEvent::MenuOpened,
            MenuEvent::Closed => {
                state.menu_row = None;
                TreeViewEvent::MenuClosed
            }
            MenuEvent::Action(k, _) => {
                let id = state.menu_row.take().unwrap_or_default();
                TreeViewEvent::MenuAction { id, index: k }
            }
            MenuEvent::Moved => TreeViewEvent::Moved,
            MenuEvent::Ignored => TreeViewEvent::Ignored,
        }
    }

    /// The row menu of `id`.
    pub fn dropdown(&self, id: &str) -> DropdownMenu<'a> {
        DropdownMenu::new(self.look, self.menu_rows(id).to_vec())
            .align(MenuAlign::End)
            .min_width(crate::cells::cols(192.0))
    }

    fn open_menu(&self, state: &mut TreeViewState, id: &str) -> TreeViewEvent {
        state.menu_row = Some(id.to_string());
        let ev = self.dropdown(id).handle(&mut state.menu, KeyPress::new(Key::Enter));
        self.said_by_menu(state, ev)
    }

    /// Answer a key the tree's stops received: the open menu's first, then the rename field's,
    /// then the focused row's or its toggle's.
    pub fn handle(&self, state: &mut TreeViewState, key: KeyPress) -> TreeViewEvent {
        state.said = None;
        if key.alt {
            return TreeViewEvent::Ignored;
        }
        if state.menu.open {
            let id = state.menu_row.clone().unwrap_or_default();
            let ev = self.dropdown(&id).handle(&mut state.menu, key);
            return self.said_by_menu(state, ev);
        }
        if state.focus == TreeViewFocus::Rename {
            return self.rename_key(state, key);
        }
        if key.ctrl || state.focus == TreeViewFocus::None {
            return TreeViewEvent::Ignored;
        }
        let lines = self.lines(state);
        if lines.is_empty() {
            return match (&self.search, key.is_press()) {
                (Some(TreeSearch::Failed), true) if self.searching() => TreeViewEvent::SearchRetry,
                _ => TreeViewEvent::Ignored,
            };
        }
        let Some(row) = self.focus_line(&lines, state) else {
            return TreeViewEvent::Ignored;
        };
        state.at = lines[row].spot();
        let id = Self::line_id(&lines, row).map(String::from);
        let stops = self.row_stops(id.as_deref());
        let place = stops.iter().position(|&s| s == state.focus).unwrap_or(0);
        match key.key {
            Key::Tab => {
                return match stops.get(place + 1) {
                    Some(&s) => {
                        state.focus = s;
                        TreeViewEvent::Moved
                    }
                    None => TreeViewEvent::Ignored,
                };
            }
            Key::BackTab => {
                return match place.checked_sub(1) {
                    Some(k) => {
                        state.focus = stops[k];
                        TreeViewEvent::Moved
                    }
                    None => TreeViewEvent::Ignored,
                };
            }
            _ => {}
        }
        match state.focus {
            TreeViewFocus::Toggle(t) if key.is_press() => {
                let (Some(id), Some(toggle)) = (id, self.toggles.get(t)) else {
                    return TreeViewEvent::Ignored;
                };
                let on = !toggle.is_on(&id);
                return TreeViewEvent::RowToggle {
                    toggle: toggle.id.clone(),
                    id,
                    on,
                };
            }
            TreeViewFocus::Actions if key.is_press() => {
                return id.map_or(TreeViewEvent::Ignored, |id| self.open_menu(state, &id));
            }
            TreeViewFocus::Row => {}
            _ => return TreeViewEvent::Ignored,
        }
        let focusable: Vec<usize> = (0..lines.len()).filter(|&k| lines[k].spot().is_some()).collect();
        let here = focusable.iter().position(|&k| k == row).unwrap_or(0);
        let go = |state: &mut TreeViewState, k: usize| {
            state.at = lines[k].spot();
            TreeViewEvent::Moved
        };
        let searching = self.searching();
        match key.key {
            Key::Down | Key::Up if key.shift && self.selection == TreeSelection::Multiple => {
                let to = if key.key == Key::Down {
                    focusable.get(here + 1)
                } else {
                    here.checked_sub(1).and_then(|h| focusable.get(h))
                };
                let Some(&to) = to else {
                    return TreeViewEvent::Ignored;
                };
                if state.anchor.is_none() {
                    state.anchor = Self::line_id(&lines, row).map(String::from);
                }
                state.at = lines[to].spot();
                let anchor = state.anchor.clone();
                let ev = self.choose(state, &lines, to, Choose::Run);
                state.anchor = anchor;
                ev
            }
            Key::Down => focusable
                .get(here + 1)
                .map_or(TreeViewEvent::Ignored, |&k| go(state, k)),
            Key::Up => here
                .checked_sub(1)
                .map_or(TreeViewEvent::Ignored, |h| go(state, focusable[h])),
            Key::Home => go(state, focusable[0]),
            Key::End => go(state, *focusable.last().unwrap_or(&0)),
            Key::Right => {
                let Some(id) = id else { return TreeViewEvent::Ignored };
                let branch = self.find(&id).is_some_and(|f| f.node.is_branch());
                if !branch || searching {
                    return TreeViewEvent::Ignored;
                }
                if !state.expanded.contains(&id) {
                    return self.toggle_branch(state, &id, true);
                }
                match lines.get(row + 1) {
                    Some(l) if l.spot().is_some() => go(state, row + 1),
                    _ => TreeViewEvent::Ignored,
                }
            }
            Key::Left => {
                let depth = match &lines[row] {
                    Line::Node { depth, .. } | Line::Failed { depth, .. } => *depth,
                    _ => 0,
                };
                if let Some(id) = &id
                    && state.expanded.contains(id)
                    && !searching
                {
                    return self.toggle_branch(state, id, false);
                }
                if depth == 0 {
                    return TreeViewEvent::Ignored;
                }
                // A failed row stands a level under its branch.
                let want = depth - 1;
                (0..row)
                    .rev()
                    .find(|&k| matches!(&lines[k], Line::Node { depth: d, .. } if *d == want))
                    .map_or(TreeViewEvent::Ignored, |p| go(state, p))
            }
            Key::F(2) => id.map_or(TreeViewEvent::Ignored, |id| self.start_rename(state, &id)),
            Key::Char(' ') => {
                let how = if self.selection == TreeSelection::Multiple {
                    Choose::Toggle
                } else {
                    Choose::Plain
                };
                self.choose(state, &lines, row, how)
            }
            Key::Enter => self.choose(state, &lines, row, Choose::Plain),
            Key::Char(_) if self.movable && !searching => {
                id.map_or(TreeViewEvent::Ignored, |id| self.move_key(state, &id, key))
            }
            _ => TreeViewEvent::Ignored,
        }
    }

    /// Text pasted into the rename field.
    pub fn paste(&self, state: &mut TreeViewState, text: &str) -> TreeViewEvent {
        if state.focus != TreeViewFocus::Rename {
            return TreeViewEvent::Ignored;
        }
        let pasted = state.renaming.as_mut().is_some_and(|(_, field)| field.paste(text));
        if pasted {
            state.refusal = None;
            return TreeViewEvent::Edited;
        }
        TreeViewEvent::Ignored
    }

    /// A pointer event, the tree drawn last frame in a window of `window`: the open menu's first;
    /// a press on a toggle opens or closes its branch, on a checkbox adds or takes its row away, on
    /// a row toggle or the actions button presses it, on a row chooses it; the wheel scrolls.
    pub fn pointer(&self, state: &mut TreeViewState, window: Rect, p: Pointer) -> TreeViewEvent {
        state.said = None;
        if state.menu.open
            && let Some(anchor) = state.menu_anchor()
        {
            let id = state.menu_row.clone().unwrap_or_default();
            let ev = self.dropdown(&id).pointer(&mut state.menu, window, anchor, p);
            return self.said_by_menu(state, ev);
        }
        // A press on a row holds it until the release: dragged off its cell, it is carried.
        if let Some(mut held) = state.held.clone() {
            match p.kind {
                PointerKind::Drag => {
                    if !held.drag(&p) {
                        return TreeViewEvent::Ignored;
                    }
                    let id = held.on.clone();
                    state.held = Some(held);
                    state.carried = Some(Carried::Row(id.clone()));
                    let ev = self.follow(state, Some(&id), p.at);
                    return if ev == TreeViewEvent::Ignored && state.drop.is_none() {
                        TreeViewEvent::Carried
                    } else {
                        ev
                    };
                }
                PointerKind::Release => {
                    state.held = None;
                    state.carried = None;
                    state.opening = None;
                    let landed = state.drop.take();
                    return match landed {
                        Some(d) if held.dragged => self.moved(state, &held.on, d.into, d.index),
                        _ if held.dragged => TreeViewEvent::Moved,
                        _ => TreeViewEvent::Ignored,
                    };
                }
                _ => {}
            }
        }
        // The most specific piece under the pointer: the row's own pieces come after it.
        let under = state.hits.iter().rev().find(|(_, r)| r.contains(p.at)).map(|&(h, _)| h);
        let lines = self.lines(state);
        match p.kind {
            // The right button opens the row's menu, as the web's right click does.
            PointerKind::RightPress => {
                let Some(k) = Self::row_at(state, p.at) else {
                    return TreeViewEvent::Ignored;
                };
                let Some(Line::Node { id, trail: None, .. }) = lines.get(k) else {
                    return TreeViewEvent::Ignored;
                };
                if self.menu_rows(id).is_empty() {
                    return TreeViewEvent::Ignored;
                }
                let id = id.clone();
                state.at = Some(Spot::Node(id.clone()));
                state.focus = TreeViewFocus::Actions;
                self.open_menu(state, &id)
            }
            PointerKind::Move => {
                let row = under.map(|h| match h {
                    Hit::Row(k) | Hit::Chevron(k) | Hit::Check(k) | Hit::Retry(k) => Hit::Row(k),
                    other => other,
                });
                if row != state.hover {
                    state.hover = row;
                    return TreeViewEvent::Hovered;
                }
                TreeViewEvent::Ignored
            }
            PointerKind::ScrollDown => {
                let most = lines.len().saturating_sub(state.view.max(1));
                if state.top < most {
                    state.top += 1;
                    return TreeViewEvent::Moved;
                }
                TreeViewEvent::Ignored
            }
            PointerKind::ScrollUp if state.top > 0 => {
                state.top -= 1;
                TreeViewEvent::Moved
            }
            PointerKind::Press => {
                let Some(hit) = under else {
                    return TreeViewEvent::Ignored;
                };
                if state.renaming.is_some() {
                    // A press elsewhere keeps the name, as leaving the field does.
                    let ev = self.rename_key(state, KeyPress::new(Key::Enter));
                    if !matches!(hit, Hit::Row(_)) {
                        return ev;
                    }
                }
                match hit {
                    Hit::SearchRetry => TreeViewEvent::SearchRetry,
                    Hit::Retry(k) => match &lines.get(k) {
                        Some(Line::Failed { id, .. }) => TreeViewEvent::Retry(id.clone()),
                        _ => TreeViewEvent::Ignored,
                    },
                    Hit::Chevron(k) => {
                        let Some(id) = Self::line_id(&lines, k).map(String::from) else {
                            return TreeViewEvent::Ignored;
                        };
                        state.at = Some(Spot::Node(id.clone()));
                        state.focus = TreeViewFocus::Row;
                        let open = !state.expanded.contains(&id);
                        self.toggle_branch(state, &id, open)
                    }
                    Hit::Check(k) => {
                        state.at = lines.get(k).and_then(Line::spot);
                        state.focus = TreeViewFocus::Row;
                        self.choose(state, &lines, k, Choose::Toggle)
                    }
                    Hit::Toggle(k, t) => {
                        state.at = lines.get(k).and_then(Line::spot);
                        state.focus = TreeViewFocus::Toggle(t);
                        let (Some(id), Some(toggle)) = (Self::line_id(&lines, k), self.toggles.get(t)) else {
                            return TreeViewEvent::Ignored;
                        };
                        TreeViewEvent::RowToggle {
                            toggle: toggle.id.clone(),
                            id: id.to_string(),
                            on: !toggle.is_on(id),
                        }
                    }
                    Hit::Actions(k) => {
                        let Some(id) = Self::line_id(&lines, k).map(String::from) else {
                            return TreeViewEvent::Ignored;
                        };
                        state.at = Some(Spot::Node(id.clone()));
                        state.focus = TreeViewFocus::Actions;
                        self.open_menu(state, &id)
                    }
                    Hit::Row(k) => {
                        state.at = lines.get(k).and_then(Line::spot);
                        state.focus = TreeViewFocus::Row;
                        let node = match lines.get(k) {
                            Some(Line::Node { id, trail: None, .. }) => Some(id.clone()),
                            _ => None,
                        };
                        // A double click renames, where the tree renames.
                        if p.is_double()
                            && let Some(id) = &node
                        {
                            let ev = self.start_rename(state, id);
                            if ev != TreeViewEvent::Ignored {
                                return ev;
                            }
                        }
                        if self.movable
                            && !self.searching()
                            && let Some(id) = node
                        {
                            state.held = Some(Held::new(id, &p));
                        }
                        // Mod (Ctrl) with a press adds or takes away, Shift the run, where the
                        // terminal reports them.
                        let how = if self.selection != TreeSelection::Multiple {
                            Choose::Plain
                        } else if p.shift {
                            Choose::Run
                        } else if p.ctrl {
                            Choose::Toggle
                        } else {
                            Choose::Plain
                        };
                        self.choose(state, &lines, k, how)
                    }
                }
            }
            _ => TreeViewEvent::Ignored,
        }
    }

    /// The row menu, while it is open: draw it after everything else.
    pub fn render_menu(&self, window: Rect, buf: &mut Buffer, state: &TreeViewState) {
        if let (true, Some(anchor), Some(id)) = (state.menu.open, state.menu_anchor(), &state.menu_row) {
            self.dropdown(id).render(window, anchor, buf, &state.menu);
        }
    }

    /// The rows it takes to show every visible row, or the note.
    pub fn height(&self, state: &TreeViewState) -> u16 {
        let n = self.lines(state).len();
        if n == 0 {
            1 + 2 * crate::cells::by_density(self.look, 1, 0)
        } else {
            n as u16
        }
    }

    fn paint(&self, key: &str, field: &str) -> Option<Rgba> {
        match self.surface {
            Some(s) => self.look.paint_on(key, field, s),
            None => self.look.paint(key, field),
        }
    }

    fn page(&self) -> Rgba {
        let look = self.look;
        match self.surface {
            Some("popover") => look.color("popover"),
            Some("sidebar") => look.color("sidebar"),
            _ => look.color("background"),
        }
    }

    fn quiet(&self, piece: &str) -> Rgba {
        self.paint(&format!("tree.base.rest.{piece}"), "ink")
            .unwrap_or_else(|| self.look.color("muted-foreground"))
    }

    /// The note in place of the rows: searching, the failed search, or nothing matches.
    fn draw_note(&self, area: Rect, buf: &mut Buffer, state: &mut TreeViewState) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let base = Style::new().bg(t(self.page()));
        let ink = self.quiet("note");
        let style = TextRole::Body.style(look).patch(base).fg(t(ink));
        let x = area.x + 1;
        match &self.search {
            Some(TreeSearch::Searching) => {
                buf.set_string(x, area.y, look.spinner_frame(0), style);
                buf.set_stringn(x + 2, area.y, &self.words.searching, area.width as usize - 3, style);
            }
            Some(TreeSearch::Failed) => {
                let failed = self
                    .paint("tree.base.rest.failedRow", "ink")
                    .unwrap_or_else(|| look.color("critical"));
                buf.set_stringn(
                    x,
                    area.y,
                    &self.words.search_failed,
                    area.width as usize - 1,
                    style.fg(t(failed)),
                );
                let used = text::width(&self.words.search_failed) as u16 + 2;
                let r = self.draw_retry(
                    buf,
                    Rect::new(x + used, area.y, area.width.saturating_sub(used + 1), 1),
                    false,
                );
                if let Some(r) = r {
                    state.hits.push((Hit::SearchRetry, r));
                }
            }
            _ => {
                let note = &self.words.empty;
                let nw = text::width(note) as u16;
                let ny = area.y + crate::cells::by_density(look, 1, 0);
                if ny < area.bottom() {
                    buf.set_string(area.x + area.width.saturating_sub(nw) / 2, ny, note, style);
                }
            }
        }
    }

    /// A quiet square button, three columns: the glyph between two, the focus ring in them.
    /// A drag's marks: the dragged row faint (40 percent has no cell form), and where it would
    /// land: the row's underline in the drop line's color from its indent (before a row, the row
    /// above's, as a cell has no overline), a box in ring round a branch's row over the rows
    /// above and under it, or the ring's glyphs down the tree's sides for the top level.
    fn draw_drag(&self, area: Rect, buf: &mut Buffer, state: &TreeViewState, lines: &[Line]) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let top = state.top;
        let row_y = |k: usize| -> Option<u16> {
            (k >= top && k < top + area.height as usize).then(|| area.y + (k - top) as u16)
        };
        let place = |id: &str| {
            lines
                .iter()
                .position(|l| matches!(l, Line::Node { id: i, trail: None, .. } if i == id))
        };
        if let Some(id) = state.dragging()
            && let Some(y) = place(id).and_then(row_y)
        {
            let faint = t(look.color("faint"));
            for x in area.left()..area.right() {
                buf[(x, y)].set_fg(faint).modifier.insert(Modifier::DIM);
            }
        }
        let Some(d) = &state.drop else { return };
        let ring = look
            .ring("tree.base.dropInside.row", "ring")
            .unwrap_or_else(|| look.color("ring"));
        let rs = Style::new().fg(t(ring));
        let Some(k) = d.id.as_deref().and_then(place) else {
            // The top level: round the whole tree.
            for y in area.top()..area.bottom() {
                buf[(area.x, y)].set_symbol(glyphs.ring_start).set_style(rs);
                buf[(area.right() - 1, y)].set_symbol(glyphs.ring_end).set_style(rs);
            }
            return;
        };
        let depth = match &lines[k] {
            Line::Node { depth, .. } => *depth,
            _ => 0,
        };
        let indent = area.x + 1 + depth * 2;
        match d.part {
            TreeDropPart::Inside => {
                let Some(y) = row_y(k) else { return };
                let b = look.box_glyphs("radius-md");
                let (l, r) = (area.x, area.right() - 1);
                if y > area.y {
                    for x in l..=r {
                        buf[(x, y - 1)].set_symbol(b.across).set_style(rs);
                    }
                    buf[(l, y - 1)].set_symbol(b.top_start);
                    buf[(r, y - 1)].set_symbol(b.top_end);
                }
                buf[(l, y)].set_symbol(b.down).set_style(rs);
                buf[(r, y)].set_symbol(b.down).set_style(rs);
                if y + 1 < area.bottom() {
                    for x in l..=r {
                        buf[(x, y + 1)].set_symbol(b.across).set_style(rs);
                    }
                    buf[(l, y + 1)].set_symbol(b.bottom_start);
                    buf[(r, y + 1)].set_symbol(b.bottom_end);
                }
            }
            part => {
                let at = if part == TreeDropPart::Before {
                    k.checked_sub(1)
                } else {
                    Some(k)
                };
                let Some(y) = at.and_then(row_y) else { return };
                let line = self
                    .paint("tree.base.rest.dropLine", "ground")
                    .unwrap_or_else(|| look.color("primary"));
                for x in indent..area.right().saturating_sub(1) {
                    let c = &mut buf[(x, y)];
                    c.modifier.insert(Modifier::UNDERLINED);
                    c.underline_color = t(line);
                }
            }
        }
    }

    fn icon_button(&self, buf: &mut Buffer, r: Rect, glyph: &str, ink: Rgba, ground: Rgba, focused: bool) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let style = Style::new().bg(t(ground)).fg(t(ink));
        buf.set_style(r, style);
        for c in r.x..r.right() {
            buf[(c, r.y)].set_symbol(" ");
        }
        buf.set_string(r.x + 1, r.y, glyph, style);
        if focused {
            if look.depth() == Depth::None {
                buf[(r.x + 1, r.y)].modifier.insert(Modifier::REVERSED);
            } else {
                let ring = look.color("ring");
                buf[(r.x, r.y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                buf[(r.right() - 1, r.y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
    }

    /// The retry: `rotate-cw` and its word, at the start of `room`. Where it was drawn.
    fn draw_retry(&self, buf: &mut Buffer, room: Rect, hovered: bool) -> Option<Rect> {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let words = format!("{} {}", look.glyphs().retry, self.words.retry);
        let w = text::width(&words) as u16;
        if room.width < w {
            return None;
        }
        let st = if hovered { "hover" } else { "rest" };
        let ink = self
            .paint(&format!("tree.base.{st}.retry"), "ink")
            .unwrap_or_else(|| look.color("foreground"));
        let mut style = TextRole::Help.style(look).fg(t(ink));
        if hovered {
            style = style.add_modifier(Modifier::UNDERLINED);
        }
        buf.set_string(room.x, room.y, &words, style);
        Some(Rect::new(room.x, room.y, w, 1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choose {
    Plain,
    Toggle,
    Run,
}

impl StatefulWidget for &Tree<'_> {
    type State = TreeViewState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut TreeViewState) {
        let area = area.intersection(buf.area);
        state.hits.clear();
        state.menu_at = None;
        state.cursor_at = None;
        state.area = area;
        if area.width < 12 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let page = self.page();
        let base = Style::new().bg(t(page));

        // A single choice made outside opens the tree down to it and scrolls to it.
        let mut jumped = false;
        if self.selection == TreeSelection::Single {
            let now = self.selected.first().cloned();
            if now != state.seen {
                if let Some(id) = &now
                    && let Some(found) = self.find(id)
                {
                    for p in found.parents {
                        state.expanded.insert(p.id.clone());
                    }
                    // Scrolled to; the focus moves to it unless the tree holds it.
                    if state.focus == TreeViewFocus::None || state.at.is_none() {
                        state.at = Some(Spot::Node(id.clone()));
                        jumped = true;
                    }
                }
                state.seen = now;
            }
        }

        let lines = self.lines(state);
        state.view = area.height as usize;
        if lines.is_empty() {
            if self.searching() || self.search.is_some() {
                self.draw_note(area, buf, state);
            }
            return;
        }
        let focus_k = self.focus_line(&lines, state);
        let view = area.height as usize;
        if let Some(k) = focus_k
            && (state.focus != TreeViewFocus::None || jumped)
        {
            if k < state.top {
                state.top = k;
            } else if k >= state.top + view {
                state.top = k + 1 - view;
            }
        }
        state.top = state.top.min(lines.len().saturating_sub(view));
        let top = state.top;
        let ink_rest = self
            .paint("tree.base.rest.row", "ink")
            .unwrap_or_else(|| look.color("foreground"));
        let ring = look
            .ring("tree.base.rowFocus.row", "ring")
            .unwrap_or_else(|| look.color("ring"));
        let mut refusal_at: Option<(Rect, String)> = None;

        for (k, line) in lines.iter().enumerate().skip(top).take(view) {
            let y = area.y + (k - top) as u16;
            let row = Rect::new(area.x, y, area.width, 1);
            let focused = focus_k == Some(k) && state.focus != TreeViewFocus::None;
            let hovered = state.hover == Some(Hit::Row(k));
            let mut x = area.x + 1;
            let right = area.right() - 1;
            match line {
                Line::Node { id, depth, trail } => {
                    let Some(found) = self.find(id) else { continue };
                    let node = found.node;
                    let shut = self.unavailable.get(id);
                    let chosen = self.selected.contains(id);
                    let boxed = self.selection == TreeSelection::Multiple && self.choosing == TreeChoosing::Toggle;
                    let wash = chosen && self.selection != TreeSelection::None && !boxed;
                    let st = match (wash, hovered) {
                        (true, true) => "chosen+hover",
                        (true, false) => "chosen",
                        (false, true) => "hover",
                        _ => "rest",
                    };
                    let key = format!("tree.base.{st}.row");
                    let g = if st == "rest" {
                        page
                    } else {
                        self.paint(&key, "ground").unwrap_or(page)
                    };
                    let ri = if shut.is_some() && !chosen {
                        self.paint("tree.base.shut.row", "ink").unwrap_or(ink_rest)
                    } else {
                        self.paint(&key, "ink").unwrap_or(ink_rest)
                    };
                    let mut style = TextRole::Body.style(look).bg(t(g)).fg(t(ri));
                    if wash && bare {
                        style = style.add_modifier(Modifier::REVERSED);
                    }
                    let quiet = Style::new().bg(t(g));
                    buf.set_style(row, style);
                    state.hits.push((Hit::Row(k), row));
                    x += depth * 2;
                    let is_branch = node.is_branch();
                    let open = state.expanded.contains(id);
                    if is_branch && trail.is_none() && !self.searching() {
                        let g = if open { glyphs.chevron_down } else { glyphs.chevron };
                        let tk = if hovered { "hover" } else { "rest" };
                        let ti = self
                            .paint(&format!("tree.base.{tk}.toggle"), "ink")
                            .unwrap_or_else(|| self.quiet("toggle"));
                        buf.set_string(x, y, g, quiet.fg(t(ti)));
                        state.hits.push((Hit::Chevron(k), Rect::new(x, y, 2, 1)));
                    } else if is_branch && self.searching() && trail.is_none() {
                        // Open by the query: the chevron down, no press.
                        buf.set_string(x, y, glyphs.chevron_down, quiet.fg(t(self.quiet("toggle"))));
                    }
                    x += 2;
                    let icon = if open && is_branch {
                        node.open_icon.as_ref().or(node.icon.as_ref())
                    } else {
                        node.icon.as_ref()
                    };
                    if let Some(icon) = icon
                        && x + 4 < right
                    {
                        buf.set_string(x, y, icon, quiet.fg(t(self.quiet("icon"))));
                        x += text::width(icon) as u16 + 1;
                    }
                    if boxed {
                        let (glyph, ck) = if chosen {
                            (glyphs.checkbox_on, "checked")
                        } else if self.holds_choice(node) {
                            (glyphs.checkbox_mixed, "mixed")
                        } else {
                            (glyphs.checkbox_off, "rest")
                        };
                        let cb = format!("tree.base.{ck}.checkbox");
                        let ci = if shut.is_some() && !chosen {
                            look.faded("tree.base.rest.checkbox", "edge")
                                .or_else(|| look.paint("tree.base.shut.checkbox", "edge"))
                                .unwrap_or_else(|| look.color("faint"))
                        } else if ck == "rest" {
                            self.paint(&cb, "edge").unwrap_or(ri)
                        } else {
                            self.paint(&cb, "ground").unwrap_or(ri)
                        };
                        buf.set_string(x, y, glyph, quiet.fg(t(ci)));
                        let gw = text::width(glyph) as u16;
                        state.hits.push((Hit::Check(k), Rect::new(x, y, gw, 1)));
                        x += gw + 1;
                    }

                    // The end: the actions button's room, the row toggles, the meta, the reason.
                    let rows_menu = !self.menu_rows(id).is_empty() && trail.is_none();
                    let menu_open = state.menu.open && state.menu_row.as_deref() == Some(id);
                    let shows_menu = rows_menu && (hovered || focused || menu_open);
                    let mut end = right;
                    let toggles = !self.toggles.is_empty() && trail.is_none();
                    if toggles {
                        // Every toggle keeps its room; an unset one shows on hover or focus.
                        let step = if shows_menu { 4 } else { 0 };
                        let n = self.toggles.len() as u16;
                        let first = end.saturating_sub(3 * n + step);
                        if first > x + 6 {
                            for (ti, toggle) in self.toggles.iter().enumerate() {
                                let on = toggle.is_on(id);
                                let glyph = if on {
                                    toggle.icon.as_str()
                                } else {
                                    toggle.icon_off.as_deref().unwrap_or(&toggle.icon)
                                };
                                let r = Rect::new(first + 3 * ti as u16, y, 3, 1);
                                let has_focus = focused && state.focus == TreeViewFocus::Toggle(ti);
                                let pointed = state.hover == Some(Hit::Toggle(k, ti));
                                if on || hovered || focused || pointed {
                                    let tk = if pointed { "hover" } else { "rest" };
                                    let ink = self
                                        .paint(&format!("tree.base.{tk}.rowToggles"), "ink")
                                        .unwrap_or_else(|| self.quiet("rowToggles"));
                                    self.icon_button(buf, r, glyph, ink, g, has_focus);
                                }
                                state.hits.push((Hit::Toggle(k, ti), r));
                            }
                            end = first.saturating_sub(1);
                        }
                    }
                    if let Some(m) = &node.meta {
                        let mw = text::width(m) as u16;
                        if end > x + mw + 4 {
                            buf.set_string(
                                end - mw,
                                y,
                                m,
                                TextRole::Help.style(look).bg(t(g)).fg(t(self.quiet("meta"))),
                            );
                            end -= mw + 1;
                        }
                    }
                    if let Some(r) = shut {
                        let half = (end.saturating_sub(x) / 2) as usize;
                        let r = text::truncate(r, half, glyphs.ellipsis);
                        let rw = text::width(&r) as u16;
                        buf.set_string(
                            end - rw,
                            y,
                            &r,
                            TextRole::Help.style(look).bg(t(g)).fg(t(self.quiet("reason"))),
                        );
                        end -= rw + 1;
                    }
                    let room = end.saturating_sub(x) as usize;
                    let renaming = state.renaming.as_mut().filter(|(r, _)| r == id);
                    if let Some((_, field)) = renaming {
                        // The rename field in the label's room: the text field's one-row control.
                        let refused = state.refusal.is_some();
                        let fk = if refused { "refused" } else { "rest" };
                        let fg = self
                            .paint(&format!("tree.base.{fk}.renameField"), "ground")
                            .unwrap_or_else(|| look.color("field"));
                        let fe = self
                            .paint(&format!("tree.base.{fk}.renameField"), "edge")
                            .unwrap_or_else(|| look.color("primary"));
                        let fi = self.paint("tree.base.rest.renameField", "ink").unwrap_or(ri);
                        let w = (end.saturating_sub(x)).max(6);
                        let fr = Rect::new(x, y, w.min(right - x), 1);
                        let fs = Style::new().bg(t(fg));
                        buf.set_style(fr, fs);
                        let es = fs.fg(t(fe));
                        buf[(fr.x, y)].set_symbol(glyphs.edge_start).set_style(es);
                        buf[(fr.right() - 1, y)].set_symbol(glyphs.edge_end).set_style(es);
                        let pos = field.draw(
                            buf,
                            fr.x + 1,
                            y,
                            fr.width.saturating_sub(2) as usize,
                            TextRole::Body.style(look).bg(t(fg)).fg(t(fi)),
                            None,
                        );
                        if state.focus == TreeViewFocus::Rename {
                            state.cursor_at = Some(pos);
                        }
                        if let Some(reason) = &state.refusal {
                            refusal_at = Some((Rect::new(area.x + 1 + depth * 2, y + 1, 0, 0), reason.clone()));
                        }
                    } else {
                        let label = cut_label(&node.label, room, self.cut, glyphs.ellipsis);
                        buf.set_stringn(x, y, &label, room, style);
                        // The query's match on the match's wash.
                        let q = self.query.trim().to_lowercase();
                        if !q.is_empty()
                            && let Some(at) = label.to_lowercase().find(&q)
                            && label.is_char_boundary(at)
                            && label.is_char_boundary(at + q.len())
                        {
                            let mg = self.paint("tree.base.rest.match", "ground").unwrap_or(g);
                            let mi = self.paint("tree.base.rest.match", "ink").unwrap_or(ri);
                            let mx = x + text::width(&label[..at]) as u16;
                            let mut ms = style.bg(t(mg)).fg(t(mi));
                            // In sixteen colors the wash may fall to the row's own ground.
                            if bare || look.depth() == Depth::Ansi16 {
                                ms = ms.add_modifier(Modifier::UNDERLINED);
                            }
                            buf.set_string(mx, y, &label[at..at + q.len()], ms);
                        }
                        let lw = text::width(&label) as u16;
                        if let Some(trail) = trail
                            && !trail.is_empty()
                            && x + lw + 3 < end
                        {
                            let tr = text::truncate(&trail.join(" / "), (end - x - lw - 1) as usize, glyphs.ellipsis);
                            buf.set_string(
                                x + lw + 1,
                                y,
                                tr,
                                TextRole::Help.style(look).bg(t(g)).fg(t(self.quiet("trailPath"))),
                            );
                        }
                    }
                    if shows_menu && right > x + 5 {
                        let r = Rect::new(right - 3, y, 3, 1);
                        // Over the row's words, as the web fades them under it.
                        let pointed = state.hover == Some(Hit::Actions(k));
                        let mg = if menu_open {
                            look.paint("button.ghost.open.container", "ground").unwrap_or(g)
                        } else if pointed {
                            look.paint("button.ghost.hover.container", "ground").unwrap_or(g)
                        } else {
                            g
                        };
                        let ink = self.paint("tree.base.rest.actions", "ink").unwrap_or(ri);
                        self.icon_button(
                            buf,
                            r,
                            glyphs.more,
                            ink,
                            mg,
                            focused && state.focus == TreeViewFocus::Actions,
                        );
                        state.hits.push((Hit::Actions(k), r));
                        if menu_open {
                            state.menu_at = Some(r);
                        }
                    }
                }
                Line::Loading { depth } => {
                    x += depth * 2;
                    let st = TextRole::Help.style(look).patch(base).fg(t(self.quiet("loadingRow")));
                    buf.set_style(row, base);
                    buf.set_string(x, y, look.spinner_frame(0), st);
                    buf.set_string(x + 2, y, &self.words.loading, st);
                }
                Line::Failed { depth, .. } => {
                    x += depth * 2 + 2;
                    buf.set_style(row, base);
                    let fi = self
                        .paint("tree.base.rest.failedRow", "ink")
                        .unwrap_or_else(|| look.color("critical"));
                    let retry_w = text::width(&self.words.retry) as u16 + 2;
                    let room = right.saturating_sub(x + retry_w + 1) as usize;
                    let words = text::truncate(&self.words.failed, room, glyphs.ellipsis);
                    buf.set_string(x, y, &words, TextRole::Help.style(look).patch(base).fg(t(fi)));
                    state.hits.push((Hit::Row(k), row));
                    let rx = right.saturating_sub(retry_w);
                    if let Some(r) = self.draw_retry(buf, Rect::new(rx, y, retry_w, 1), hovered) {
                        state.hits.push((Hit::Retry(k), r));
                    }
                }
                Line::Empty { depth } => {
                    x += depth * 2 + 2;
                    buf.set_style(row, base);
                    buf.set_string(
                        x,
                        y,
                        &self.words.empty_branch,
                        TextRole::Help.style(look).patch(base).fg(t(self.quiet("emptyRow"))),
                    );
                }
            }
            if focused && state.focus == TreeViewFocus::Row {
                let fs = if bare { Style::new() } else { Style::new().fg(t(ring)) };
                buf[(area.x, y)].set_symbol(glyphs.focus_mark).set_style(fs);
            }
        }

        self.draw_drag(area, buf, state, &lines);

        // A refused name: the reason in a box under the row, over the rows below.
        if let Some((at, reason)) = refusal_at {
            let w = area.right().saturating_sub(at.x + 1);
            let lines = text::wrap(&reason, w.saturating_sub(4) as usize);
            let h = lines.len() as u16 + 2;
            let mut y = at.y;
            if y + h > area.bottom() {
                // No room under: over the row instead.
                y = at.y.saturating_sub(1 + h).max(area.y);
            }
            let r = Rect::new(at.x, y, w, h).intersection(area);
            if r.height >= 3 && r.width >= 6 {
                let ground = self
                    .paint("tree.base.rest.refusal", "ground")
                    .unwrap_or_else(|| look.color("popover"));
                let edge = self
                    .paint("tree.base.rest.refusal", "edge")
                    .unwrap_or_else(|| look.color("critical"));
                let ink = self
                    .paint("tree.base.rest.refusal", "ink")
                    .unwrap_or_else(|| look.color("critical-ink"));
                let inner = field_frame::draw_box(look, buf, r, ground, edge, "radius-sm");
                for (i, line) in lines.iter().enumerate() {
                    let ly = inner.y + i as u16;
                    if ly >= inner.bottom() {
                        break;
                    }
                    buf.set_stringn(
                        inner.x + 1,
                        ly,
                        line,
                        inner.width.saturating_sub(2) as usize,
                        TextRole::Help.style(look).bg(t(ground)).fg(t(ink)),
                    );
                }
            }
        }
    }
}
