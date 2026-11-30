//! JSON tree, from sokkel-design `parts/json-tree`.
//!
//! A JSON value as a tree that folds: each list or object a line with a disclosure, its key and its
//! opening bracket, open to a depth and folded below it, a folded one saying how many entries it
//! holds; its entries one under the other behind a guide; strings, numbers, booleans and null inked
//! by type. An open list or object draws its first entries up to a limit, and a step under them
//! draws as many more.
//!
//! In cells (its spec's `cells` note): a node or a leaf is one row at both densities, with no blank
//! rows. The tree keeps one column at its start for a top node's focus ring. A node is the
//! disclosure (`chevron-right` folded, `chevron-down` open, in `muted-foreground`) and a blank
//! column, the key and `: ` in `foreground`, the opening bracket in `muted-foreground`; folded, the
//! count in `faint` a column in from each bracket, then the closing bracket. An open node's entries
//! stand two columns in: the guide (the box glyphs' down, in `border`) under the disclosure, a blank
//! column, then each entry. A leaf, the closing bracket and the step stand two columns in from
//! their node's start, where a node's key starts. A string longer than the room wraps at any
//! character onto rows under it, at its start's column. Hover puts a node's cells on `hover`;
//! keyboard focus is `focus-ring-start` and `focus-ring-end` in `ring` in the cell beside each end.
//!
//! The tree draws only the rows in its room, from [`JsonTreeState::top`], and keeps the focused
//! stop in view; [`JsonTree::height`] measures it for a [`crate::Scroll`] instead.

use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::table::count;
use crate::text::{self, Plural, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;
use serde_json::Value;
use std::collections::HashMap;

/// The words a JSON tree says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonTreeWords {
    /// A folded object's count.
    pub keys: Plural,
    /// A folded list's count.
    pub items: Plural,
    /// The step that draws more: `{count}` written in.
    pub more: String,
}

impl Default for JsonTreeWords {
    fn default() -> JsonTreeWords {
        JsonTreeWords {
            keys: Plural::new("{count} key", "{count} keys"),
            items: Plural::new("{count} item", "{count} items"),
            more: "Show {count} more".into(),
        }
    }
}

impl JsonTreeWords {
    /// A plural's words with the count grouped as en-US writes it (`1,200 keys`).
    fn say(p: &Plural, n: usize) -> String {
        let form = if n == 1 { &p.one } else { &p.other };
        form.replace("{count}", &count(n))
    }

    /// An object's count: `3 keys`.
    pub fn keys(&self, n: usize) -> String {
        JsonTreeWords::say(&self.keys, n)
    }

    /// A list's count: `3 items`.
    pub fn items(&self, n: usize) -> String {
        JsonTreeWords::say(&self.items, n)
    }

    /// The step's words: `Show 100 more`.
    pub fn more(&self, n: usize) -> String {
        self.more.replace("{count}", &count(n))
    }
}

/// Where a node or a step stands in the value: the keys and indices from the top, joined by `/`
/// (`/jobs/0/owner`; the top is the empty path).
pub type JsonPath = String;

/// A tree's state, kept by the app between frames: which nodes the reader folded or opened, how
/// many entries each shows, the stop with focus, the pointer's row and the first row in view.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JsonTreeState {
    /// Nodes the reader turned from how they started, by path: true open, false folded.
    pub opened: HashMap<JsonPath, bool>,
    /// How many entries an open node shows, by path, where a step drew more than the limit.
    pub shown: HashMap<JsonPath, usize>,
    /// The stop with keyboard focus, by its place among the stops drawn.
    pub focus: Option<usize>,
    /// Focus was reached by the keyboard: the ring shows.
    pub keyboard: bool,
    /// The row under the pointer.
    pub hover: Option<u16>,
    /// The first row in view.
    pub top: u16,
    /// Where it was last drawn.
    pub area: Rect,
}

impl JsonTreeState {
    pub fn new() -> JsonTreeState {
        JsonTreeState::default()
    }

    /// Keyboard focus on the first stop.
    pub fn focused(mut self, on: bool) -> Self {
        self.focus = on.then_some(0);
        self.keyboard = on;
        self
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonTreeEvent {
    Ignored,
    /// Focus moved to another stop, or the view scrolled.
    Moved,
    /// A node was folded (false) or opened (true).
    Toggled(JsonPath, bool),
    /// A step drew more of a node's entries: how many it shows now.
    More(JsonPath, usize),
}

/// One row of the tree as drawn.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    /// A list or object: its path, key, whether it is a list, whether open, how many entries.
    Node {
        path: JsonPath,
        key: Option<String>,
        list: bool,
        open: bool,
        len: usize,
    },
    /// A scalar: its key, its words and its kind (a string's rows after its first have no key).
    Leaf {
        key: Option<String>,
        words: String,
        kind: Kind,
    },
    /// An open node's closing bracket.
    Close { list: bool },
    /// The step under an open node's shown entries: its path, how many a press adds, and how
    /// many the node shows now.
    Step { path: JsonPath, adds: usize, shown: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    String,
    Number,
    Boolean,
    Null,
}

/// A row: its depth (how many open nodes it stands in) and what it holds.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    depth: u16,
    line: Line,
}

/// A JSON tree. Build it each frame over the value and draw it with its state.
#[derive(Debug, Clone)]
pub struct JsonTree<'a> {
    look: &'a Look,
    value: &'a Value,
    open: usize,
    limit: usize,
    surface: &'static str,
    words: JsonTreeWords,
}

impl<'a> JsonTree<'a> {
    pub fn new(look: &'a Look, value: &'a Value) -> JsonTree<'a> {
        JsonTree {
            look,
            value,
            open: 2,
            limit: 100,
            surface: "card",
            words: JsonTreeWords::default(),
        }
    }

    /// How many levels deep lists and objects start open (2 by default).
    pub fn open(mut self, levels: usize) -> Self {
        self.open = levels;
        self
    }

    /// How many entries an open node draws before the step (100 by default, at least 1).
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(1);
        self
    }

    /// The surface it stands on: `card` (the default), `sidebar` or `background`.
    pub fn surface(mut self, surface: &'static str) -> Self {
        self.surface = surface;
        self
    }

    pub fn words(mut self, words: JsonTreeWords) -> Self {
        self.words = words;
        self
    }

    pub fn words_ref(&self) -> &JsonTreeWords {
        &self.words
    }

    fn is_open(&self, state: &JsonTreeState, path: &str, depth: usize) -> bool {
        state.opened.get(path).copied().unwrap_or(depth < self.open)
    }

    /// The rows at `width` columns, a string wrapped to its room.
    fn rows(&self, state: &JsonTreeState, width: u16) -> Vec<Row> {
        let mut out = Vec::new();
        self.walk(state, self.value, None, String::new(), 0, width, &mut out);
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        &self,
        state: &JsonTreeState,
        v: &Value,
        key: Option<String>,
        path: String,
        depth: u16,
        width: u16,
        out: &mut Vec<Row>,
    ) {
        let entries: Option<Vec<(Option<String>, &Value)>> = match v {
            Value::Object(m) => Some(m.iter().map(|(k, v)| (Some(k.clone()), v)).collect()),
            Value::Array(a) => Some(a.iter().map(|v| (None, v)).collect()),
            _ => None,
        };
        let Some(entries) = entries else {
            let (words, kind) = match v {
                Value::String(s) => (format!("\"{s}\""), Kind::String),
                Value::Number(n) => (n.to_string(), Kind::Number),
                Value::Bool(b) => (b.to_string(), Kind::Boolean),
                _ => ("null".to_string(), Kind::Null),
            };
            // A leaf stands two columns in from its node's start; the top one at the tree's start.
            let x = JsonTree::x_of(depth) + if depth > 0 { 2 } else { 0 };
            let lead = key.as_ref().map_or(0, |k| text::width(k) + 2);
            let room = (width.saturating_sub(x) as usize).saturating_sub(lead).max(1);
            let pieces = if kind == Kind::String {
                wrap_any(&words, room)
            } else {
                vec![words]
            };
            for (i, words) in pieces.into_iter().enumerate() {
                out.push(Row {
                    depth,
                    line: Line::Leaf {
                        key: if i == 0 { key.clone() } else { None },
                        words: if i == 0 {
                            words
                        } else {
                            format!("{}{words}", " ".repeat(lead))
                        },
                        kind,
                    },
                });
            }
            return;
        };
        let list = matches!(v, Value::Array(_));
        let open = self.is_open(state, &path, depth as usize);
        out.push(Row {
            depth,
            line: Line::Node {
                path: path.clone(),
                key,
                list,
                open,
                len: entries.len(),
            },
        });
        if !open {
            return;
        }
        let shown = state.shown.get(&path).copied().unwrap_or(self.limit).min(entries.len());
        for (i, (k, child)) in entries.iter().take(shown).enumerate() {
            let step = k.clone().unwrap_or_else(|| i.to_string());
            self.walk(state, child, k.clone(), format!("{path}/{step}"), depth + 1, width, out);
        }
        if shown < entries.len() {
            out.push(Row {
                depth: depth + 1,
                line: Line::Step {
                    path: path.clone(),
                    adds: self.limit.min(entries.len() - shown),
                    shown,
                },
            });
        }
        out.push(Row {
            depth,
            line: Line::Close { list },
        });
    }

    /// The column a row at `depth` starts at, from the tree's start: one kept for the focus ring,
    /// then two for each open node it stands in.
    fn x_of(depth: u16) -> u16 {
        1 + 2 * depth
    }

    /// The rows it takes at `width` columns, everything open drawn.
    pub fn height(&self, state: &JsonTreeState, width: u16) -> u16 {
        self.rows(state, width).len() as u16
    }

    /// The stops in the order drawn: each node and each step, by row.
    fn stops(rows: &[Row]) -> Vec<usize> {
        rows.iter()
            .enumerate()
            .filter(|(_, r)| matches!(r.line, Line::Node { .. } | Line::Step { .. }))
            .map(|(i, _)| i)
            .collect()
    }

    /// What the status line says while a stop has focus: a node's key and count, or the step's
    /// words.
    pub fn tip(&self, state: &JsonTreeState) -> Option<String> {
        let rows = self.rows(state, state.area.width.max(1));
        let stops = JsonTree::stops(&rows);
        let row = &rows[*stops.get(state.focus?)?];
        Some(match &row.line {
            Line::Node { key, list, len, .. } => {
                let n = if *list {
                    self.words.items(*len)
                } else {
                    self.words.keys(*len)
                };
                match key {
                    Some(k) => format!("{k}, {n}"),
                    None => n,
                }
            }
            Line::Step { adds, .. } => self.words.more(*adds),
            _ => return None,
        })
    }

    /// Act on a stop: fold or open a node, or draw a step's next entries.
    fn act(&self, state: &mut JsonTreeState, row: &Row) -> JsonTreeEvent {
        match &row.line {
            Line::Node { path, open, .. } => {
                state.opened.insert(path.clone(), !open);
                JsonTreeEvent::Toggled(path.clone(), !open)
            }
            Line::Step { path, adds, shown } => {
                let n = shown + adds;
                state.shown.insert(path.clone(), n);
                JsonTreeEvent::More(path.clone(), n)
            }
            _ => JsonTreeEvent::Ignored,
        }
    }

    /// Keep the focused stop's row in view.
    fn reveal(&self, state: &mut JsonTreeState, rows: &[Row]) {
        let stops = JsonTree::stops(rows);
        let Some(&row) = state.focus.and_then(|f| stops.get(f)) else {
            return;
        };
        let (row, h) = (row as u16, state.area.height.max(1));
        if row < state.top {
            state.top = row;
        } else if row >= state.top + h {
            state.top = row + 1 - h;
        }
    }

    /// A key while the tree has focus. Tab and Shift+Tab move through the nodes and steps in the
    /// order drawn and pass on at the ends (Ignored); Up and Down move as well and stay at the
    /// ends; Enter or Space folds or opens a node and draws a step's next entries. PageUp,
    /// PageDown, Home and End scroll the view.
    pub fn handle(&self, state: &mut JsonTreeState, key: KeyPress) -> JsonTreeEvent {
        if key.ctrl || key.alt {
            return JsonTreeEvent::Ignored;
        }
        let rows = self.rows(state, state.area.width.max(1));
        let stops = JsonTree::stops(&rows);
        if stops.is_empty() {
            return JsonTreeEvent::Ignored;
        }
        let n = stops.len();
        let at = state.focus.map(|f| f.min(n - 1));
        let go = |state: &mut JsonTreeState, to: usize| {
            state.focus = Some(to);
            state.keyboard = true;
            self.reveal(state, &rows);
            JsonTreeEvent::Moved
        };
        match key.key {
            Key::Tab => match at {
                None => go(state, 0),
                Some(a) if a + 1 < n => go(state, a + 1),
                _ => JsonTreeEvent::Ignored,
            },
            Key::BackTab => match at {
                None => go(state, n - 1),
                Some(a) if a > 0 => go(state, a - 1),
                _ => JsonTreeEvent::Ignored,
            },
            Key::Down => go(state, at.map_or(0, |a| (a + 1).min(n - 1))),
            Key::Up => go(state, at.map_or(0, |a| a.saturating_sub(1))),
            Key::Enter | Key::Char(' ') => match at {
                Some(a) => {
                    state.keyboard = true;
                    let ev = self.act(state, &rows[stops[a]]);
                    let rows = self.rows(state, state.area.width.max(1));
                    self.reveal(state, &rows);
                    ev
                }
                None => JsonTreeEvent::Ignored,
            },
            Key::PageDown | Key::PageUp | Key::Home | Key::End => {
                let h = state.area.height.max(1);
                let end = (rows.len() as u16).saturating_sub(h);
                state.top = match key.key {
                    Key::PageDown => (state.top + h.saturating_sub(1).max(1)).min(end),
                    Key::PageUp => state.top.saturating_sub(h.saturating_sub(1).max(1)),
                    Key::Home => 0,
                    _ => end,
                };
                JsonTreeEvent::Moved
            }
            _ => JsonTreeEvent::Ignored,
        }
    }

    /// The stop drawn at `at`, by its place among the stops.
    pub fn stop_at(&self, state: &JsonTreeState, at: Position) -> Option<usize> {
        if !state.area.contains(at) {
            return None;
        }
        let rows = self.rows(state, state.area.width);
        let row = (at.y - state.area.y + state.top) as usize;
        JsonTree::stops(&rows).iter().position(|&r| r == row)
    }

    /// A pointer event where it was last drawn: a press on a node folds or opens it and on a step
    /// draws more, focus going to it without the ring; the hover follows the pointer, and the
    /// wheel scrolls.
    pub fn pointer(&self, state: &mut JsonTreeState, p: Pointer) -> JsonTreeEvent {
        let inside = state.area.contains(p.at);
        match p.kind {
            PointerKind::Move => {
                let row = inside.then(|| p.at.y - state.area.y + state.top);
                if row == state.hover {
                    return JsonTreeEvent::Ignored;
                }
                state.hover = row;
                JsonTreeEvent::Moved
            }
            PointerKind::Press => {
                let Some(k) = self.stop_at(state, p.at) else {
                    return JsonTreeEvent::Ignored;
                };
                let rows = self.rows(state, state.area.width);
                let stops = JsonTree::stops(&rows);
                state.focus = Some(k);
                state.keyboard = false;
                self.act(state, &rows[stops[k]])
            }
            PointerKind::ScrollDown | PointerKind::ScrollUp if inside => {
                let rows = self.rows(state, state.area.width).len() as u16;
                let end = rows.saturating_sub(state.area.height);
                state.top = if p.kind == PointerKind::ScrollDown {
                    (state.top + 3).min(end)
                } else {
                    state.top.saturating_sub(3)
                };
                JsonTreeEvent::Moved
            }
            _ => JsonTreeEvent::Ignored,
        }
    }

    fn paint(&self, state: &str, piece: &str, field: &str, or: &str) -> Rgba {
        let key = format!("json-tree.base.{state}.{piece}");
        self.look
            .paint_on(&key, field, self.surface)
            .unwrap_or_else(|| self.look.color(or))
    }
}

/// `s` in pieces of at most `max` cells, broken at any character.
fn wrap_any(s: &str, max: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut used = 0;
    for c in s.chars() {
        let w = text::char_width(c);
        if used + w > max && used > 0 {
            out.push(String::new());
            used = 0;
        }
        if let Some(last) = out.last_mut() {
            last.push(c);
        }
        used += w;
    }
    out
}

impl StatefulWidget for &JsonTree<'_> {
    type State = JsonTreeState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut JsonTreeState) {
        let area = area.intersection(buf.area);
        state.area = area;
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let rows = self.rows(state, area.width);
        let end = (rows.len() as u16).saturating_sub(area.height);
        state.top = state.top.min(end);
        let stops = JsonTree::stops(&rows);
        let focus_row = state.focus.and_then(|f| stops.get(f)).copied();
        let bare = look.depth() == Depth::None;

        let fg = |c: Rgba| Style::new().fg(t(c));
        let code = |c: Rgba| TextRole::Body.style(look).fg(t(c));
        let key_ink = self.paint("rest", "key", "ink", "foreground");
        let bracket = self.paint("rest", "bracket", "ink", "muted-foreground");
        let count_ink = self.paint("rest", "count", "ink", "faint");
        let disclosure = self.paint("rest", "disclosure", "ink", "muted-foreground");
        let guide = self.paint("rest", "guide", "rule", "border");
        let close = self.paint("rest", "close", "ink", "muted-foreground");
        let step_ink = self.paint("rest", "step", "ink", "primary-ink");
        let hover_ground = self.paint("hover", "node", "ground", "muted");
        let ring = look
            .ring("json-tree.base.focus.node", "ring")
            .unwrap_or_else(|| look.color("ring"));
        let kind_ink = |k: Kind| match k {
            Kind::String => self.paint("rest", "string", "ink", "kind-green-ink"),
            Kind::Number => self.paint("rest", "number", "ink", "kind-blue-ink"),
            Kind::Boolean => self.paint("rest", "boolean", "ink", "kind-violet-ink"),
            Kind::Null => self.paint("rest", "null", "ink", "muted-foreground"),
        };

        for (i, row) in rows.iter().enumerate().skip(state.top as usize) {
            let y = area.y + (i as u16 - state.top);
            if y >= area.bottom() {
                break;
            }
            // The guides of every open node this row stands in, under their disclosures.
            for d in 0..row.depth {
                let gx = area.x + JsonTree::x_of(d);
                if gx < area.right() {
                    buf[(gx, y)]
                        .set_symbol(look.box_glyphs("radius-sm").down)
                        .set_style(fg(guide));
                }
            }
            let x0 = area.x + JsonTree::x_of(row.depth);
            let right = area.right();
            let put = |buf: &mut Buffer, x: u16, s: &str, st: Style| -> u16 {
                if x >= right {
                    return x;
                }
                let (nx, _) = buf.set_stringn(x, y, s, (right - x) as usize, st);
                nx
            };
            let focused = focus_row == Some(i) && state.keyboard;
            let hovered = state.hover.is_some_and(|h| h as usize == i);
            match &row.line {
                Line::Node {
                    key, list, open, len, ..
                } => {
                    let mut x = put(
                        buf,
                        x0,
                        if *open { glyphs.chevron_down } else { glyphs.chevron },
                        fg(disclosure),
                    );
                    x = x.max(x0 + 2);
                    if let Some(k) = key {
                        x = put(buf, x, &format!("{k}: "), code(key_ink));
                    }
                    let (o, c) = if *list { ("[", "]") } else { ("{", "}") };
                    x = put(buf, x, o, code(bracket));
                    if !open {
                        let n = if *list { count(*len) } else { self.words.keys(*len) };
                        x = put(buf, x + 1, &n, code(count_ink));
                        x = put(buf, x + 1, c, code(bracket));
                    }
                    let span = Rect::new(x0, y, x.min(right).saturating_sub(x0), 1);
                    if hovered && !bare {
                        buf.set_style(span, Style::new().bg(t(hover_ground)));
                    }
                    self.ring(buf, area, span, focused, bare, ring);
                }
                Line::Leaf { key, words, kind } => {
                    let mut x = x0 + if row.depth > 0 { 2 } else { 0 };
                    if let Some(k) = key {
                        x = put(buf, x, &format!("{k}: "), code(key_ink));
                    }
                    put(buf, x, words, code(kind_ink(*kind)));
                }
                Line::Close { list } => {
                    // The closing bracket under its node's key, two columns in from its start.
                    let x = area.x + JsonTree::x_of(row.depth) + 2;
                    put(buf, x, if *list { "]" } else { "}" }, code(close));
                }
                Line::Step { adds, .. } => {
                    let x = x0 + 2;
                    let mut st = code(step_ink);
                    if hovered || bare {
                        st = st.add_modifier(Modifier::UNDERLINED);
                    }
                    let end = put(buf, x, &self.words.more(*adds), st);
                    let span = Rect::new(x, y, end.min(right).saturating_sub(x), 1);
                    self.ring(buf, area, span, focused, bare, ring);
                }
            }
        }
    }
}

impl JsonTree<'_> {
    /// Keyboard focus on a stop drawn at `span`: the ring in the cell beside each end, reverse
    /// video without color.
    fn ring(&self, buf: &mut Buffer, area: Rect, span: Rect, on: bool, bare: bool, ring: Rgba) {
        if !on {
            return;
        }
        if bare {
            buf.set_style(span, Style::new().add_modifier(Modifier::REVERSED));
            return;
        }
        let glyphs = self.look.glyphs();
        let st = Style::new().fg(self.look.terminal(ring));
        if span.x > area.x {
            buf[(span.x - 1, span.y)].set_symbol(glyphs.ring_start).set_style(st);
        }
        if span.right() < area.right() {
            buf[(span.right(), span.y)].set_symbol(glyphs.ring_end).set_style(st);
        }
    }
}
