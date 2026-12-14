//! TreeSelect, from sokkel-design `parts/tree-select`.
//!
//! A field that picks from a hierarchy: a trigger that reads like a select and names the choice
//! with its path, and a popup under it with a search over a tree. A single choice closes the popup
//! and empties the search; multiple choice ticks checkboxes and keeps it open, the trigger listing
//! the choices with their count at its end. The tree opens on the branches that lead to a choice,
//! and in multiple choice a branch holding some choices but not chosen itself shows a dash. A
//! level marked as having children loads when it is first opened ([`TreeEvent::Load`]); the app
//! says it is loading or failed. `unavailable` shuts a row with its reason; `optional` starts the
//! list with a Clear row, otherwise a Clear button in the search bar empties the choice.
//!
//! In cells (the spec's `cells` note) the trigger, the search bar and every row are one row. The
//! trigger has its edge in its pad cells (the critical edge when invalid), the count a column
//! before the chevrons, keyboard focus as the ring beside it. The popup is a box in its edge,
//! corners by `radius-surface`, under the trigger, as wide as it and at least 34 columns: the
//! search bar (the search icon, the query, Clear at the end), a rule row, then the rows, at most
//! the window less four rows, then they scroll. A row is two columns of indent a level, the toggle
//! (two columns: `chevron-right` closed, `chevron-down` open, blank for a leaf), the checkbox and a
//! column in multiple choice, the label, the reason and the meta at the end; keyboard focus is the
//! focus mark in ring at its start, the chosen row in single choice on its wash. A search lists
//! each match with its path after it (sokkel-tui's reading for a search over the loaded nodes,
//! proposal c12), the matched letters on the match's wash. A shut row's reason is said in the
//! status line while it has focus ([`TreeSelect::tip`]). Down in the search moves to the tree.

use crate::field_frame::{self, Frame, LineEdit, LineInput};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use crate::text_field::{Issue, RequiredMark};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};
use std::collections::{HashMap, HashSet};

/// One node of a hierarchy: a tree select's and a [`crate::Tree`]'s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    pub id: String,
    pub label: String,
    /// A short fact at the row's end: a count, a code.
    pub meta: Option<String>,
    /// A branch's children, even none; `None` for a leaf (unless `has_children`).
    pub children: Option<Vec<TreeNode>>,
    /// Children to load when it is first opened.
    pub has_children: bool,
    /// A glyph before the label (a tree's rows).
    pub icon: Option<String>,
    /// The glyph an open branch shows in place of `icon`.
    pub open_icon: Option<String>,
    /// Whether a tree may rename it in place; `renamable: false` keeps it from it.
    pub renamable: bool,
}

impl Default for TreeNode {
    fn default() -> TreeNode {
        TreeNode {
            id: String::new(),
            label: String::new(),
            meta: None,
            children: None,
            has_children: false,
            icon: None,
            open_icon: None,
            renamable: true,
        }
    }
}

impl TreeNode {
    pub fn leaf(id: impl Into<String>, label: impl Into<String>) -> TreeNode {
        TreeNode {
            id: id.into(),
            label: label.into(),
            ..TreeNode::default()
        }
    }

    pub fn branch(
        id: impl Into<String>,
        label: impl Into<String>,
        children: impl IntoIterator<Item = TreeNode>,
    ) -> TreeNode {
        TreeNode {
            children: Some(children.into_iter().collect()),
            ..TreeNode::leaf(id, label)
        }
    }

    /// A branch whose children load when it is first opened.
    pub fn lazy(id: impl Into<String>, label: impl Into<String>) -> TreeNode {
        TreeNode {
            has_children: true,
            ..TreeNode::leaf(id, label)
        }
    }

    pub fn meta(mut self, meta: impl Into<String>) -> TreeNode {
        self.meta = Some(meta.into());
        self
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> TreeNode {
        self.icon = Some(glyph.into());
        self
    }

    /// The glyph while the branch is open.
    pub fn open_icon(mut self, glyph: impl Into<String>) -> TreeNode {
        self.open_icon = Some(glyph.into());
        self
    }

    pub fn renamable(mut self, on: bool) -> TreeNode {
        self.renamable = on;
        self
    }

    pub fn is_branch(&self) -> bool {
        self.children.is_some() || self.has_children
    }
}

/// The words a tree select says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeWords {
    pub placeholder: String,
    pub search: String,
    pub clear: String,
    pub empty: String,
    pub empty_branch: String,
    /// `{count}` written in.
    pub selected: String,
    pub loading: String,
    pub failed: String,
    pub retry: String,
    pub searching: String,
    pub search_failed: String,
}

impl Default for TreeWords {
    fn default() -> TreeWords {
        TreeWords {
            placeholder: "Choose".into(),
            search: "Search".into(),
            clear: "Clear".into(),
            empty: "Nothing matches.".into(),
            empty_branch: "Empty".into(),
            selected: "{count} chosen".into(),
            loading: "Loading".into(),
            failed: "This level did not load.".into(),
            retry: "Try again".into(),
            searching: "Searching".into(),
            search_failed: "The search did not answer.".into(),
        }
    }
}

/// A level's load, as the app reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelLoad {
    Loading,
    Failed,
}

/// Which stop has focus: the trigger, or one in the open popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TreeFocus {
    #[default]
    None,
    Trigger,
    Search,
    /// The search bar's Clear.
    Clear,
    /// The list's Clear row (optional).
    ClearRow,
    /// The tree's one stop: its focused row.
    Tree,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeEvent {
    Ignored,
    Moved,
    Hovered,
    Opened,
    Closed,
    /// The search changed.
    Edited,
    /// A branch opened or closed.
    Toggled,
    /// The choice to keep (`onValueChange`): the chosen nodes' ids.
    ValueChange(Vec<String>),
    /// A branch marked as having children was opened first: load its level (`loadChildren`).
    Load(String),
    /// Try again on a level that did not load.
    Retry(String),
}

/// One visible row of the open list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    ClearRow,
    Node { id: String, depth: u16, trail: Vec<String> },
    Loading { depth: u16 },
    Failed { id: String, depth: u16 },
    Empty { depth: u16 },
}

/// The popup, the search, the open branches: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct TreeState {
    pub open: bool,
    pub focus: TreeFocus,
    query: LineInput,
    expanded: HashSet<String>,
    /// The tree's focused row, by its place among the visible rows.
    row: usize,
    top: usize,
    hover_row: Option<usize>,
    trigger_at: Option<Rect>,
    cursor_at: Option<Position>,
}

impl TreeState {
    pub fn new() -> TreeState {
        TreeState::default()
    }

    pub fn focused(mut self, focus: TreeFocus) -> TreeState {
        self.focus = focus;
        self
    }

    pub fn query(&self) -> &str {
        self.query.value()
    }

    pub fn set_query(&mut self, q: impl Into<String>) {
        self.query.set(q);
        self.row = 0;
        self.top = 0;
    }

    /// Whether the branch `id` is open.
    pub fn is_expanded(&self, id: &str) -> bool {
        self.expanded.contains(id)
    }

    pub fn expand(&mut self, id: impl Into<String>) {
        self.expanded.insert(id.into());
    }

    pub fn trigger_area(&self) -> Option<Rect> {
        self.trigger_at
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }
}

/// A tree select. Build it each frame from the app's nodes and choice; draw its trigger with its
/// [`TreeState`], and its popup last ([`TreeSelect::popup`]).
#[derive(Debug, Clone)]
pub struct TreeSelect<'a> {
    frame: Frame<'a>,
    nodes: Vec<TreeNode>,
    value: Vec<String>,
    multiple: bool,
    optional: bool,
    invalid: bool,
    unavailable: HashMap<String, String>,
    loads: HashMap<String, LevelLoad>,
    words: TreeWords,
}

impl<'a> TreeSelect<'a> {
    pub fn new(look: &'a Look, label: impl Into<String>, nodes: impl IntoIterator<Item = TreeNode>) -> TreeSelect<'a> {
        TreeSelect {
            frame: Frame::new(look, label),
            nodes: nodes.into_iter().collect(),
            value: Vec::new(),
            multiple: false,
            optional: false,
            invalid: false,
            unavailable: HashMap::new(),
            loads: HashMap::new(),
            words: TreeWords::default(),
        }
    }

    /// The chosen nodes' ids.
    pub fn value(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.value = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn multiple(mut self, on: bool) -> Self {
        self.multiple = on;
        self
    }

    /// The question may be left unanswered: the list starts with a Clear row.
    pub fn optional(mut self, on: bool) -> Self {
        self.optional = on;
        self
    }

    /// The choice is refused: the trigger's critical edge.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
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

    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.frame.hint = Some(words.into());
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.frame.description = Some(words.into());
        self
    }

    pub fn help(mut self, words: impl Into<String>) -> Self {
        self.frame.help = Some(words.into());
        self
    }

    pub fn required(mut self, mark: RequiredMark) -> Self {
        self.frame.required = Some(mark);
        self
    }

    pub fn issues(mut self, issues: impl IntoIterator<Item = Issue>) -> Self {
        self.frame.issues.extend(issues);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.frame.disabled = disabled;
        self
    }

    pub fn words(mut self, words: TreeWords) -> Self {
        self.words = words;
        self
    }

    /// A node and its ancestors' labels, by its id.
    fn find(&self, id: &str) -> Option<(&TreeNode, Vec<String>)> {
        fn walk<'n>(nodes: &'n [TreeNode], id: &str, path: &mut Vec<String>) -> Option<&'n TreeNode> {
            for n in nodes {
                if n.id == id {
                    return Some(n);
                }
                if let Some(c) = &n.children {
                    path.push(n.label.clone());
                    if let Some(found) = walk(c, id, path) {
                        return Some(found);
                    }
                    path.pop();
                }
            }
            None
        }
        let mut path = Vec::new();
        walk(&self.nodes, id, &mut path).map(|n| (n, path))
    }

    /// The ids of a node's ancestors.
    fn ancestors(&self, id: &str) -> Vec<String> {
        fn walk(nodes: &[TreeNode], id: &str, path: &mut Vec<String>) -> bool {
            for n in nodes {
                if n.id == id {
                    return true;
                }
                if let Some(c) = &n.children {
                    path.push(n.id.clone());
                    if walk(c, id, path) {
                        return true;
                    }
                    path.pop();
                }
            }
            false
        }
        let mut path = Vec::new();
        walk(&self.nodes, id, &mut path);
        path
    }

    /// A branch holding some choices below it, not chosen itself: its checkbox shows the dash.
    fn mixed(&self, node: &TreeNode) -> bool {
        fn any(nodes: &[TreeNode], value: &[String]) -> bool {
            nodes
                .iter()
                .any(|n| value.contains(&n.id) || n.children.as_ref().is_some_and(|c| any(c, value)))
        }
        !self.value.contains(&node.id) && node.children.as_ref().is_some_and(|c| any(c, &self.value))
    }

    fn lines(&self, state: &TreeState) -> Vec<Line> {
        let mut out = Vec::new();
        let q = state.query.value().trim().to_lowercase();
        if self.optional && q.is_empty() {
            out.push(Line::ClearRow);
        }
        if !q.is_empty() {
            fn walk(nodes: &[TreeNode], q: &str, trail: &mut Vec<String>, out: &mut Vec<Line>) {
                for n in nodes {
                    if n.label.to_lowercase().contains(q) {
                        out.push(Line::Node {
                            id: n.id.clone(),
                            depth: 0,
                            trail: trail.clone(),
                        });
                    }
                    if let Some(c) = &n.children {
                        trail.push(n.label.clone());
                        walk(c, q, trail, out);
                        trail.pop();
                    }
                }
            }
            walk(&self.nodes, &q, &mut Vec::new(), &mut out);
            return out;
        }
        fn walk(s: &TreeSelect, state: &TreeState, nodes: &[TreeNode], depth: u16, out: &mut Vec<Line>) {
            for n in nodes {
                out.push(Line::Node {
                    id: n.id.clone(),
                    depth,
                    trail: Vec::new(),
                });
                if !n.is_branch() || !state.expanded.contains(&n.id) {
                    continue;
                }
                match (s.loads.get(&n.id), &n.children) {
                    (Some(LevelLoad::Loading), _) => out.push(Line::Loading { depth: depth + 1 }),
                    (Some(LevelLoad::Failed), _) => out.push(Line::Failed {
                        id: n.id.clone(),
                        depth: depth + 1,
                    }),
                    (None, Some(c)) if c.is_empty() => out.push(Line::Empty { depth: depth + 1 }),
                    (None, Some(c)) => walk(s, state, c, depth + 1, out),
                    (None, None) => out.push(Line::Loading { depth: depth + 1 }),
                }
            }
        }
        walk(self, state, &self.nodes, 0, &mut out);
        out
    }

    fn has_clear(&self) -> bool {
        !self.optional && !self.value.is_empty() && !self.frame.disabled
    }

    /// The popup's stops in Tab order.
    fn popup_stops(&self) -> Vec<TreeFocus> {
        let mut out = vec![TreeFocus::Search];
        if self.has_clear() {
            out.push(TreeFocus::Clear);
        }
        out.push(TreeFocus::Tree);
        out
    }

    pub fn height(&self, width: u16) -> u16 {
        self.frame.head_rows(width) + 1 + self.frame.foot_rows(width)
    }

    /// What the trigger says: the placeholder, one choice's label, or the choices' labels.
    pub fn value_words(&self) -> String {
        match self.value.len() {
            0 => self.words.placeholder.clone(),
            _ => self
                .value
                .iter()
                .map(|id| self.find(id).map_or_else(|| id.clone(), |(n, _)| n.label.clone()))
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    pub fn tip(&self, state: &TreeState) -> Option<String> {
        match state.focus {
            TreeFocus::Tree if state.open => {
                let lines = self.lines(state);
                match lines.get(state.row) {
                    Some(Line::Node { id, .. }) => {
                        let (n, path) = self.find(id)?;
                        let mut words = n.label.clone();
                        if !path.is_empty() {
                            words = format!("{words}, {}", path.join(" / "));
                        }
                        if let Some(r) = self.unavailable.get(id) {
                            words = format!("{words}: {r}");
                        }
                        Some(words)
                    }
                    Some(Line::ClearRow) => Some(self.words.clear.clone()),
                    _ => None,
                }
            }
            TreeFocus::Clear => Some(self.words.clear.clone()),
            TreeFocus::Trigger if self.value.len() > 1 => Some(self.value_words()),
            TreeFocus::Trigger => self.frame.said(&self.frame.issues),
            _ => None,
        }
    }

    fn open(&self, state: &mut TreeState) -> TreeEvent {
        state.open = true;
        state.focus = TreeFocus::Search;
        // The branches that lead to a choice open.
        for id in &self.value {
            for a in self.ancestors(id) {
                state.expanded.insert(a);
            }
        }
        let lines = self.lines(state);
        state.row = self
            .value
            .first()
            .and_then(|v| lines.iter().position(|l| matches!(l, Line::Node { id, .. } if id == v)))
            .unwrap_or(0);
        TreeEvent::Opened
    }

    fn close(&self, state: &mut TreeState) -> TreeEvent {
        state.open = false;
        state.focus = TreeFocus::Trigger;
        state.query.set("");
        TreeEvent::Closed
    }

    fn choose(&self, state: &mut TreeState, k: usize) -> TreeEvent {
        let lines = self.lines(state);
        match lines.get(k) {
            Some(Line::ClearRow) => {
                self.close(state);
                TreeEvent::ValueChange(Vec::new())
            }
            Some(Line::Node { id, .. }) if !self.unavailable.contains_key(id) => {
                if self.multiple {
                    let mut v = self.value.clone();
                    if let Some(at) = v.iter().position(|x| x == id) {
                        v.remove(at);
                    } else {
                        v.push(id.clone());
                    }
                    TreeEvent::ValueChange(v)
                } else {
                    self.close(state);
                    TreeEvent::ValueChange(vec![id.clone()])
                }
            }
            Some(Line::Failed { id, .. }) => TreeEvent::Retry(id.clone()),
            _ => TreeEvent::Ignored,
        }
    }

    fn toggle(&self, state: &mut TreeState, id: &str, open: bool) -> TreeEvent {
        let Some((node, _)) = self.find(id) else {
            return TreeEvent::Ignored;
        };
        if open {
            state.expanded.insert(id.to_string());
            if node.has_children && node.children.is_none() && !self.loads.contains_key(id) {
                return TreeEvent::Load(id.to_string());
            }
        } else {
            state.expanded.remove(id);
        }
        TreeEvent::Toggled
    }

    pub fn handle(&self, state: &mut TreeState, key: KeyPress) -> TreeEvent {
        if self.frame.disabled || key.alt || key.ctrl {
            return TreeEvent::Ignored;
        }
        if !state.open {
            return match state.focus {
                TreeFocus::Trigger | TreeFocus::None if key.is_press() || key.is(Key::Down) => self.open(state),
                _ => TreeEvent::Ignored,
            };
        }
        if key.is(Key::Escape) {
            return self.close(state);
        }
        let stops = self.popup_stops();
        let at = stops.iter().position(|&s| s == state.focus).unwrap_or(0);
        match key.key {
            Key::Tab => {
                state.focus = stops[(at + 1) % stops.len()];
                return TreeEvent::Moved;
            }
            Key::BackTab => {
                state.focus = stops[(at + stops.len() - 1) % stops.len()];
                return TreeEvent::Moved;
            }
            _ => {}
        }
        let lines = self.lines(state);
        let n = lines.len();
        match state.focus {
            TreeFocus::Search => match key.key {
                Key::Down if n > 0 => {
                    state.focus = TreeFocus::Tree;
                    TreeEvent::Moved
                }
                Key::Enter if n > 0 => self.choose(state, state.row.min(n - 1)),
                _ => match state.query.key(key, true) {
                    LineEdit::Edited => {
                        state.row = 0;
                        state.top = 0;
                        TreeEvent::Edited
                    }
                    LineEdit::Moved => TreeEvent::Moved,
                    LineEdit::Ignored => TreeEvent::Ignored,
                },
            },
            TreeFocus::Clear if key.is_press() => {
                state.focus = TreeFocus::Search;
                TreeEvent::ValueChange(Vec::new())
            }
            TreeFocus::Tree | TreeFocus::ClearRow if n > 0 => {
                let row = state.row.min(n - 1);
                let searching = !state.query.value().trim().is_empty();
                let to = match key.key {
                    Key::Down => (row + 1).min(n - 1),
                    Key::Up => row.saturating_sub(1),
                    Key::Home => 0,
                    Key::End => n - 1,
                    Key::Right => {
                        if let Line::Node { id, .. } = &lines[row] {
                            let branch = self.find(id).is_some_and(|f| f.0.is_branch());
                            if branch && !searching {
                                if !state.expanded.contains(id) {
                                    return self.toggle(state, id, true);
                                }
                                if row + 1 < n {
                                    state.row = row + 1;
                                    return TreeEvent::Moved;
                                }
                            }
                        }
                        return TreeEvent::Ignored;
                    }
                    Key::Left => {
                        if let Line::Node { id, depth, .. } = &lines[row] {
                            if state.expanded.contains(id) && !searching {
                                return self.toggle(state, id, false);
                            }
                            // To the row's parent.
                            if *depth > 0 {
                                let parent = (0..row)
                                    .rev()
                                    .find(|&k| matches!(&lines[k], Line::Node { depth: d, .. } if *d + 1 == *depth));
                                if let Some(p) = parent {
                                    state.row = p;
                                    return TreeEvent::Moved;
                                }
                            }
                        }
                        return TreeEvent::Ignored;
                    }
                    _ if key.is_press() => return self.choose(state, row),
                    _ => return TreeEvent::Ignored,
                };
                state.row = to;
                TreeEvent::Moved
            }
            _ => TreeEvent::Ignored,
        }
    }

    pub fn paste(&self, state: &mut TreeState, text: &str) -> TreeEvent {
        if !state.open || state.focus != TreeFocus::Search {
            return TreeEvent::Ignored;
        }
        if state.query.paste(text) {
            state.row = 0;
            TreeEvent::Edited
        } else {
            TreeEvent::Ignored
        }
    }

    /// A pointer event, drawn last frame in a window of `window`: a press on the trigger opens or
    /// closes the popup, on a row's toggle opens or closes its branch, on a row chooses it.
    pub fn pointer(&self, state: &mut TreeState, window: Rect, p: Pointer) -> TreeEvent {
        if self.frame.disabled {
            return TreeEvent::Ignored;
        }
        if let Some(pop) = self.popup(state) {
            let area = pop.area(window);
            let list = pop.list_area(window);
            if list.contains(p.at) {
                let k = pop.top + (p.at.y - list.y) as usize;
                return match p.kind {
                    PointerKind::Move if state.hover_row != Some(k) => {
                        state.hover_row = Some(k);
                        TreeEvent::Hovered
                    }
                    PointerKind::Press => {
                        state.row = k;
                        state.focus = TreeFocus::Tree;
                        if let Some(Line::Node { id, depth, .. }) = pop.lines.get(k) {
                            let toggle_x = list.x + 1 + depth * 2;
                            let is_branch = self.find(id).is_some_and(|f| f.0.is_branch());
                            if is_branch && (toggle_x..toggle_x + 2).contains(&p.at.x) {
                                let open = !state.expanded.contains(id);
                                return self.toggle(state, &id.clone(), open);
                            }
                        }
                        self.choose(state, k)
                    }
                    _ => TreeEvent::Ignored,
                };
            }
            if p.kind == PointerKind::Press {
                if area.contains(p.at) {
                    if p.at.y == area.y + 1 {
                        state.focus = TreeFocus::Search;
                        return TreeEvent::Moved;
                    }
                    return TreeEvent::Ignored;
                }
                return self.close(state);
            }
            return TreeEvent::Ignored;
        }
        if p.kind == PointerKind::Press && state.trigger_at.is_some_and(|r| r.contains(p.at)) {
            return self.open(state);
        }
        TreeEvent::Ignored
    }

    /// The popup, while it is open: draw it after everything else.
    pub fn popup<'f>(&'f self, state: &TreeState) -> Option<TreePopup<'f, 'a>> {
        let anchor = state.trigger_at?;
        if !state.open {
            return None;
        }
        Some(TreePopup {
            select: self,
            lines: self.lines(state),
            row: state.row,
            top: state.top,
            hover: state.hover_row,
            focus: state.focus,
            query: state.query.clone(),
            expanded: state.expanded.clone(),
            anchor,
        })
    }

    /// Keep the focused row in view after a key, for a list of `view` rows: call after drawing.
    pub fn scroll_into_view(&self, state: &mut TreeState, window: Rect) {
        if let Some(pop) = self.popup(state) {
            let view = pop.list_area(window).height as usize;
            if state.row < state.top {
                state.top = state.row;
            } else if view > 0 && state.row >= state.top + view {
                state.top = state.row + 1 - view;
            }
        }
    }
}

impl StatefulWidget for &TreeSelect<'_> {
    type State = TreeState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut TreeState) {
        let area = area.intersection(buf.area);
        state.trigger_at = None;
        if area.width < 10 || area.height == 0 {
            return;
        }
        let frame = &self.frame;
        let look = frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let y = frame.draw_head(buf, area);
        if y >= area.bottom() {
            return;
        }
        let focus = state.focus == TreeFocus::Trigger && !frame.disabled;
        let st = match (self.invalid || !frame.issues.is_empty(), focus) {
            _ if frame.disabled => "disabled",
            (true, true) => "invalid+focus",
            (true, false) => "invalid",
            (false, true) => "focus",
            (false, false) => "rest",
        };
        let c = field_frame::control_colors(look, "tree-select", "trigger", st);
        let row = Rect::new(area.x, y, area.width, 1);
        state.trigger_at = Some(row);
        let base = field_frame::draw_control(look, buf, row, c);
        let quiet = |piece: &str| {
            look.paint(&format!("tree-select.base.rest.{piece}"), "ink")
                .unwrap_or_else(|| look.color("muted-foreground"))
        };
        let chev = field_frame::icon(look, "chevrons-up-down");
        buf.set_string(row.right() - 2, y, chev, base.fg(t(quiet("chevron"))));
        let mut end = row.right() - 3;
        if self.value.len() > 1 {
            let count = self.words.selected.replace("{count}", &self.value.len().to_string());
            let cw = text::width(&count) as u16;
            if end > row.x + cw + 4 {
                buf.set_string(
                    end - cw,
                    y,
                    &count,
                    TextRole::Help.style(look).patch(base).fg(t(quiet("count"))),
                );
                end -= cw + 1;
            }
        }
        let start = row.x + 1;
        let room = end.saturating_sub(start) as usize;
        let body = TextRole::Body.style(look).patch(base);
        if self.value.is_empty() {
            let pi = look
                .paint("tree-select.base.placeholder.value", "ink")
                .unwrap_or(c.quiet);
            buf.set_stringn(
                start,
                y,
                text::truncate(&self.words.placeholder, room, glyphs.ellipsis),
                room,
                body.fg(t(pi)),
            );
        } else if self.value.len() == 1 {
            let (label, path) = self
                .find(&self.value[0])
                .map_or((self.value[0].clone(), Vec::new()), |(n, p)| (n.label.clone(), p));
            let shown = text::truncate(&label, room, glyphs.ellipsis);
            buf.set_string(start, y, &shown, body.fg(t(c.ink)));
            let used = text::width(&shown) + 1;
            if !path.is_empty() && used + 2 < room {
                let p = text::truncate(&path.join(" / "), room - used, glyphs.ellipsis);
                buf.set_string(
                    start + used as u16,
                    y,
                    p,
                    TextRole::Help.style(look).patch(base).fg(t(quiet("path"))),
                );
            }
        } else {
            let words = text::truncate(&self.value_words(), room, glyphs.ellipsis);
            buf.set_stringn(start, y, words, room, body.fg(t(c.ink)));
        }
        if focus {
            let ring = look
                .ring("tree-select.base.focus.trigger", "ring")
                .unwrap_or_else(|| look.color("ring"));
            field_frame::draw_ring(look, buf, row, ring);
        }
        frame.draw_foot(buf, area, y + 1);
    }
}

/// The open popup: the search bar, a rule, the rows. Drawn last, over what lies below.
#[derive(Debug, Clone)]
pub struct TreePopup<'f, 'a> {
    select: &'f TreeSelect<'a>,
    lines: Vec<Line>,
    row: usize,
    top: usize,
    hover: Option<usize>,
    focus: TreeFocus,
    query: LineInput,
    expanded: HashSet<String>,
    anchor: Rect,
}

impl TreePopup<'_, '_> {
    /// Where it lands in a window of `window`: under the trigger, at least 34 columns wide.
    pub fn area(&self, window: Rect) -> Rect {
        let w = self.anchor.width.max(crate::cells::cols(288.0));
        // Nothing matches: one row, with a blank row above and under at regular.
        let want = if self.lines.is_empty() {
            1 + 2 * crate::cells::by_density(self.select.frame.look, 1, 0)
        } else {
            self.lines.len() as u16
        };
        let rows = want.min(window.height.saturating_sub(4 + 4).max(3));
        let h = rows + 4;
        field_frame::place_under(self.anchor, window, w, h)
    }

    fn list_area(&self, window: Rect) -> Rect {
        let a = self.area(window);
        Rect::new(a.x + 1, a.y + 3, a.width.saturating_sub(2), a.height.saturating_sub(4))
    }

    /// Where the search's cursor stands, while it has focus.
    pub fn cursor(&self, window: Rect) -> Option<Position> {
        (self.focus == TreeFocus::Search).then(|| {
            let a = self.area(window);
            Position::new(
                a.x + 4 + text::width(&self.query.value()[..self.query.cursor()]) as u16,
                a.y + 1,
            )
        })
    }
}

impl Widget for TreePopup<'_, '_> {
    fn render(self, window: Rect, buf: &mut Buffer) {
        let window = window.intersection(buf.area);
        let area = self.area(window).intersection(window);
        if area.width < 12 || area.height < 5 {
            return;
        }
        let s = self.select;
        let look = s.frame.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let key = "tree-select.base.rest.popup";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("popover"));
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border-strong"));
        let ink = look
            .paint(key, "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        let inner = field_frame::draw_box(look, buf, area, ground, edge, "radius-surface");
        let base = Style::new().bg(t(ground));
        let quiet = |piece: &str| {
            look.paint(&format!("tree-select.base.rest.{piece}"), "ink")
                .unwrap_or_else(|| look.color("muted-foreground"))
        };
        let ring = look.color("ring");

        // The search bar: the icon, the query, Clear at the end; a rule under it.
        let y = inner.y;
        buf.set_string(inner.x + 1, y, glyphs.search, base.fg(t(quiet("searchIcon"))));
        let mut end = inner.right() - 1;
        if s.has_clear() {
            let words = format!("{} {}", glyphs.close, s.words.clear);
            let w = text::width(&words) as u16;
            let x = end - w;
            let focused = self.focus == TreeFocus::Clear;
            let mut st = TextRole::Help.style(look).patch(base).fg(t(quiet("clear")));
            if focused && bare {
                st = st.add_modifier(Modifier::REVERSED);
            }
            buf.set_string(x, y, &words, st);
            if focused && !bare {
                buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                buf[(x + w, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
            end = x - 2;
        }
        let qx = inner.x + 3;
        let room = end.saturating_sub(qx) as usize;
        let search_ink = look.paint("tree-select.base.rest.search", "ink").unwrap_or(ink);
        let mut q = self.query.clone();
        if q.value().is_empty() {
            let ph = look
                .paint("tree-select.base.rest.search", "placeholder")
                .unwrap_or_else(|| quiet("searchIcon"));
            buf.set_stringn(
                qx,
                y,
                &s.words.search,
                room,
                TextRole::Body.style(look).patch(base).fg(t(ph)),
            );
        }
        q.draw(
            buf,
            qx,
            y,
            room,
            TextRole::Body.style(look).patch(base).fg(t(search_ink)),
            None,
        );
        let rule = look.paint("tree-select.base.rest.searchBar", "rule").unwrap_or(edge);
        for x in inner.x..inner.right() {
            buf[(x, y + 1)].set_symbol(glyphs.rule).set_style(base.fg(t(rule)));
        }

        // The rows.
        let list = self.list_area(window).intersection(inner);
        if self.lines.is_empty() {
            let note = &s.words.empty;
            let nw = text::width(note) as u16;
            let ny = list.y + crate::cells::by_density(look, 1, 0);
            if ny < list.bottom() {
                buf.set_string(
                    list.x + list.width.saturating_sub(nw) / 2,
                    ny,
                    note,
                    TextRole::Help.style(look).patch(base).fg(t(quiet("note"))),
                );
            }
            return;
        }
        let view = list.height as usize;
        let mut top = self.top;
        if self.row < top {
            top = self.row;
        } else if view > 0 && self.row >= top + view {
            top = self.row + 1 - view;
        }
        let q = self.query.value().trim().to_lowercase();
        for (k, line) in self.lines.iter().enumerate().skip(top).take(view) {
            let y = list.y + (k - top) as u16;
            let focused = self.focus == TreeFocus::Tree && k == self.row;
            let hovered = self.hover == Some(k);
            let mut x = list.x + 1;
            let right = list.right() - 1;
            match line {
                Line::ClearRow => {
                    let chosen = s.value.is_empty();
                    let st = match (chosen, hovered) {
                        (true, true) => "chosen+hover",
                        (true, false) => "chosen",
                        (false, true) => "hover",
                        _ => "rest",
                    };
                    let pk = format!("tree-select.base.{st}.clearRow");
                    let g = look.paint(&pk, "ground").unwrap_or(ground);
                    let i = look.paint(&pk, "ink").unwrap_or_else(|| quiet("clearRow"));
                    let style = TextRole::Body.style(look).bg(t(g)).fg(t(i));
                    buf.set_style(Rect::new(list.x, y, list.width, 1), style);
                    buf.set_string(x, y, glyphs.close, style);
                    buf.set_string(x + 2, y, &s.words.clear, style);
                }
                Line::Node { id, depth, trail } => {
                    let Some((node, _)) = s.find(id) else { continue };
                    let shut = s.unavailable.get(id);
                    let chosen = s.value.contains(id);
                    let wash = chosen && !s.multiple;
                    let st = match (shut.is_some(), wash, hovered) {
                        (true, _, _) => "shut",
                        (_, true, true) => "chosen+hover",
                        (_, true, false) => "chosen",
                        (_, false, true) => "hover",
                        _ => "rest",
                    };
                    let pk = format!("tree-select.base.{st}.row");
                    let g = if matches!(st, "rest" | "shut") {
                        ground
                    } else {
                        look.paint(&pk, "ground").unwrap_or(ground)
                    };
                    let ri = look.paint(&pk, "ink").unwrap_or(ink);
                    let mut style = TextRole::Body.style(look).bg(t(g)).fg(t(ri));
                    if wash && bare {
                        style = style.add_modifier(Modifier::REVERSED);
                    }
                    buf.set_style(Rect::new(list.x, y, list.width, 1), style);
                    x += depth * 2;
                    if node.is_branch() && q.is_empty() {
                        let open = self.expanded.contains(id);
                        let g = if open { glyphs.chevron_down } else { glyphs.chevron };
                        buf.set_string(x, y, g, style.fg(t(quiet("toggle"))));
                    }
                    x += 2;
                    if s.multiple {
                        let (glyph, ck) = if chosen {
                            (glyphs.checkbox_on, "checked")
                        } else if s.mixed(node) {
                            (glyphs.checkbox_mixed, "mixed")
                        } else {
                            (glyphs.checkbox_off, "rest")
                        };
                        let cb = format!("tree-select.base.{ck}.checkbox");
                        let ci = if ck == "rest" {
                            look.paint(&cb, "edge")
                        } else {
                            look.paint(&cb, "ground")
                        }
                        .unwrap_or(ri);
                        buf.set_string(x, y, glyph, style.fg(t(ci)));
                        x += text::width(glyph) as u16 + 1;
                    }
                    // The end: the meta, then the reason before it.
                    let mut end = right;
                    if let Some(m) = &node.meta {
                        let mw = text::width(m) as u16;
                        if end > x + mw + 4 {
                            buf.set_string(end - mw, y, m, TextRole::Help.style(look).bg(t(g)).fg(t(quiet("meta"))));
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
                            TextRole::Help.style(look).bg(t(g)).fg(t(quiet("reason"))),
                        );
                        end -= rw + 1;
                    }
                    let room = end.saturating_sub(x) as usize;
                    let label = text::truncate(&node.label, room, glyphs.ellipsis);
                    buf.set_string(x, y, &label, style);
                    // The matched letters on the match's wash.
                    if !q.is_empty()
                        && let Some(at) = label.to_lowercase().find(&q)
                        && label.is_char_boundary(at)
                        && label.is_char_boundary(at + q.len())
                    {
                        let mg = look.paint("tree-select.base.rest.match", "ground").unwrap_or(g);
                        let mi = look.paint("tree-select.base.rest.match", "ink").unwrap_or(ri);
                        let mx = x + text::width(&label[..at]) as u16;
                        let mut ms = style.bg(t(mg)).fg(t(mi));
                        if bare {
                            ms = ms.add_modifier(Modifier::UNDERLINED);
                        }
                        buf.set_string(mx, y, &label[at..at + q.len()], ms);
                    }
                    let lw = text::width(&label) as u16;
                    if !trail.is_empty() && x + lw + 3 < end {
                        let tr = text::truncate(&trail.join(" / "), (end - x - lw - 1) as usize, glyphs.ellipsis);
                        buf.set_string(
                            x + lw + 1,
                            y,
                            tr,
                            TextRole::Help.style(look).bg(t(g)).fg(t(quiet("trailPath"))),
                        );
                    }
                }
                Line::Loading { depth } => {
                    x += depth * 2;
                    let st = TextRole::Help.style(look).patch(base).fg(t(quiet("loadingRow")));
                    buf.set_string(x, y, look.spinner_frame(0), st);
                    buf.set_string(x + 2, y, &s.words.loading, st);
                }
                Line::Failed { depth, .. } => {
                    x += depth * 2;
                    let st = TextRole::Help.style(look).patch(base).fg(t(quiet("failedRow")));
                    buf.set_string(x, y, &s.words.failed, st);
                    let retry = format!("{} {}", glyphs.retry, s.words.retry);
                    let rw = text::width(&retry) as u16;
                    let ri = look.paint("tree-select.base.rest.retry", "ink").unwrap_or(ink);
                    buf.set_string(right - rw, y, &retry, TextRole::Help.style(look).patch(base).fg(t(ri)));
                }
                Line::Empty { depth } => {
                    x += depth * 2 + 2;
                    buf.set_string(
                        x,
                        y,
                        &s.words.empty_branch,
                        TextRole::Help.style(look).patch(base).fg(t(quiet("note"))),
                    );
                }
            }
            if focused {
                let mut fs = Style::new().fg(t(ring));
                if bare {
                    fs = Style::new();
                }
                buf[(list.x, y)].set_symbol(glyphs.focus_mark).set_style(fs);
            }
        }
    }
}
