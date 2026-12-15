//! The schema form's blocks (proposal c81): lists of scalars, record groups, sets of choices and
//! maps, each with a head of its own; the banner over the fields for what is wrong with the value
//! as a whole; and the app's own control for a field ([`SchemaForm::field`]).

use super::read::{self, Kind, SchemaPath, blank_item, field_schema, set_at, types, value_at};
use super::{Ctl, Node, Place, PlaceKind, SchemaForm, SchemaFormEvent, SchemaFormState, StopKey};
use crate::banner::{Banner, BannerTone};
use crate::button::{Button, ButtonSize, ButtonVariant, Tip};
use crate::cells;
use crate::field_frame::Frame;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Rgba};
use crate::repeated_group::{RepeatedFocus, RepeatedGroup, RepeatedState, RepeatedWords};
use crate::text::{self, TextRole};
use crate::text_field::{Issue, RequiredMark, Tone};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};
use serde_json::{Map, Value};
use std::fmt;
use std::rc::Rc;

/// A block's button: Add in its head, or an item's Move up, Move down and Remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Tool {
    Add,
    Up(usize),
    Down(usize),
    Remove(usize),
}

/// Where a field's value is kept: at its path, or in a map's row while the row is typed.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Sink {
    Path,
    /// A map row's key box.
    MapKey(MapAt),
    /// A map row's value.
    MapValue(MapAt),
}

/// A map row: the map's pointer and path, what a row without a value holds, and the row's id.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MapAt {
    pub(super) map: String,
    path: SchemaPath,
    blank: Option<Value>,
    id: u64,
}

/// One row of a map: its key as typed and its value.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MapRow {
    id: u64,
    key: String,
    value: Option<Value>,
}

/// A map's rows as typed, and the value they last wrote.
#[derive(Debug, Clone)]
pub(super) struct MapRows {
    pub(super) rows: Vec<MapRow>,
    seen: Value,
    next: u64,
}

/// The rows of a map's value, one a key, ids from 0.
fn rows_of(value: Option<&Value>) -> Vec<MapRow> {
    value
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .enumerate()
                .map(|(i, (k, v))| MapRow {
                    id: i as u64,
                    key: k.clone(),
                    value: Some(v.clone()),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The places of the rows whose key an earlier row already has.
pub(super) fn repeated_keys(rows: &[MapRow]) -> Vec<usize> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        if r.key.is_empty() {
            continue;
        }
        if seen.contains(&r.key.as_str()) {
            out.push(i);
        }
        seen.push(&r.key);
    }
    out
}

/// The map's value from its rows: a row without a key, or with one an earlier row has, is left
/// out; a row without a value takes `blank`, else is left out.
fn object_of(rows: &[MapRow], blank: Option<&Value>) -> Value {
    let mut m = Map::new();
    for r in rows {
        let Some(v) = r.value.clone().or_else(|| blank.cloned()) else {
            continue;
        };
        if r.key.is_empty() || m.contains_key(&r.key) {
            continue;
        }
        m.insert(r.key.clone(), v);
    }
    Value::Object(m)
}

/// What a map row holds before it is given a value: '' for text, its default or false for a
/// switch, else nothing.
fn blank_of(item: &Value) -> Option<Value> {
    if item.get("anyOf").is_some() || item.get("oneOf").is_some() {
        return None;
    }
    match types(item).0.first().map(String::as_str) {
        Some("string") if item.get("enum").is_none() => Some(Value::String(String::new())),
        Some("boolean") if item.get("enum").is_none() => {
            Some(Value::Bool(item.get("default") == Some(&Value::Bool(true))))
        }
        _ => None,
    }
}

/// A map's rows now: those typed, while they still write the value; else the value's own.
fn rows_now(state: &SchemaFormState, map: &str, path: &[String]) -> (Vec<MapRow>, u64) {
    let current = value_at(&state.value, path);
    match state.maps.get(map) {
        Some(m) if Some(&m.seen) == current || (current.is_none() && m.seen == Value::Object(Map::new())) => {
            (m.rows.clone(), m.next)
        }
        _ => {
            let rows = rows_of(current);
            let next = rows.len() as u64;
            (rows, next)
        }
    }
}

/// The map's rows changed: written to the value and kept as typed.
fn write_rows(
    state: &mut SchemaFormState,
    map: &str,
    path: &[String],
    rows: Vec<MapRow>,
    next: u64,
    blank: Option<&Value>,
) {
    let obj = object_of(&rows, blank);
    set_at(&mut state.value, path, Some(obj.clone()));
    state.maps.insert(map.to_string(), MapRows { rows, seen: obj, next });
}

/// What the app is told of a field when it is asked for its own control ([`SchemaForm::field`]).
#[derive(Debug, Clone, Copy)]
pub struct SchemaField<'v> {
    /// The field's pointer (`/retry/attempts`).
    pub at: &'v str,
    pub path: &'v [String],
    /// The field's schema, its references followed.
    pub schema: &'v Value,
    pub value: Option<&'v Value>,
    /// The field's name: its title, else its key.
    pub label: &'v str,
    pub read_only: bool,
}

/// The app's own control for a field: the rows it takes, the rows under it (a preview the app
/// draws) and a note beside the label. The form keeps the label, the help and the issue mark
/// around it, and hands back where to draw ([`SchemaFormState::own_area`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnField {
    pub rows: u16,
    pub below: u16,
    pub note: Option<String>,
}

impl Default for OwnField {
    fn default() -> OwnField {
        OwnField {
            rows: 1,
            below: 0,
            note: None,
        }
    }
}

impl OwnField {
    /// A control of `rows` rows.
    pub fn rows(rows: u16) -> OwnField {
        OwnField {
            rows: rows.max(1),
            ..OwnField::default()
        }
    }

    pub fn below(mut self, rows: u16) -> Self {
        self.below = rows;
        self
    }

    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = Some(words.into());
        self
    }
}

type OwnFn<'a> = dyn Fn(&SchemaField) -> Option<OwnField> + 'a;

/// The app's answer to which fields it draws itself.
#[derive(Clone)]
pub(super) struct OwnRenderer<'a>(Rc<OwnFn<'a>>);

impl fmt::Debug for OwnRenderer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OwnRenderer")
    }
}

/// A block's button's columns: three, a glyph with a column each side.
const TOOL: u16 = 3;

impl<'a> SchemaForm<'a> {
    /// The app's own control for any field (`field`), asked for each field before the form's
    /// own control or widget: `None` keeps the form's. The form keeps the label, the help and the
    /// issue mark around it, draws nothing in its place, and hands it the field's keys
    /// ([`SchemaFormEvent::Own`]); the app draws it in [`SchemaFormState::own_area`] and sets the
    /// value with [`SchemaForm::set_field`].
    pub fn field(mut self, own: impl Fn(&SchemaField) -> Option<OwnField> + 'a) -> Self {
        self.own = Some(OwnRenderer(Rc::new(own)));
        self
    }

    /// The value at the field `at` set from the app's own control (none takes it out), the field
    /// left so its issues show.
    pub fn set_field(&self, state: &mut SchemaFormState, at: &str, value: Option<Value>) -> SchemaFormEvent {
        let Some(node) = self.find(state, at) else {
            return SchemaFormEvent::Ignored;
        };
        state.left.insert(at.to_string());
        Self::set(state, &node, value)
    }

    pub(super) fn own_of(&self, state: &SchemaFormState, node: &Node) -> Option<OwnField> {
        let own = self.own.as_ref()?;
        let value = Self::held(state, node);
        (own.0)(&SchemaField {
            at: &node.key,
            path: &node.path,
            schema: &node.at,
            value: value.as_ref(),
            label: &node.label,
            read_only: node.locked,
        })
    }

    // Reading.

    /// A block's items: a list's controls, a record group's records, a map's keys and values.
    pub(super) fn items(&self, state: &SchemaFormState, node: &Node) -> Vec<Node> {
        let root = self.schema;
        match node.kind {
            Kind::Map => {
                let item = node
                    .at
                    .get("additionalProperties")
                    .map(|a| field_schema(a, root))
                    .unwrap_or(Value::Null);
                let blank = blank_of(&item);
                let (rows, _) = rows_now(state, &node.key, &node.path);
                let repeated = repeated_keys(&rows);
                let mut out = Vec::new();
                for (k, row) in rows.iter().enumerate() {
                    let at = MapAt {
                        map: node.key.clone(),
                        path: node.path.clone(),
                        blank: blank.clone(),
                        id: row.id,
                    };
                    let place = (k + 1).to_string();
                    let key = Node {
                        path: node.path.clone(),
                        key: format!("{}#{}k", node.key, row.id),
                        at: serde_json::json!({"type": "string"}),
                        kind: Kind::Text,
                        widget: None,
                        label: self
                            .words
                            .map_key
                            .replace("{field}", &node.label)
                            .replace("{row}", &place),
                        mono: true,
                        hint: None,
                        required: false,
                        locked: node.locked,
                        children: Vec::new(),
                        parent: Some(node.key.clone()),
                        item: Some(k),
                        bare: true,
                        sink: Sink::MapKey(at.clone()),
                        own: None,
                    };
                    // A row whose key is not settled holds its value apart, where no issue reaches.
                    let settled = !row.key.is_empty() && !repeated.contains(&k);
                    let mut path = node.path.clone();
                    path.push(if settled {
                        row.key.clone()
                    } else {
                        format!("#{}", row.id)
                    });
                    let mut value = self.read(state, &item, path, "", false, node.locked);
                    value.label = self
                        .words
                        .map_value
                        .replace("{field}", &node.label)
                        .replace("{row}", &place);
                    value.hint = None;
                    value.mono = false;
                    value.parent = Some(node.key.clone());
                    value.item = Some(k);
                    value.bare = true;
                    value.sink = Sink::MapValue(at);
                    if value.kind == Kind::LongText {
                        value.kind = Kind::Text;
                    }
                    out.push(key);
                    out.push(value);
                }
                out
            }
            Kind::List | Kind::Records => {
                let items = node.at.get("items").cloned().unwrap_or(Value::Null);
                let n = value_at(&state.value, &node.path)
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                (0..n)
                    .map(|i| {
                        let mut path = node.path.clone();
                        path.push(i.to_string());
                        let mut item = self.read(state, &items, path, "", false, node.locked);
                        item.parent = Some(node.key.clone());
                        item.item = Some(i);
                        item.hint = None;
                        item.mono = false;
                        if node.kind == Kind::List {
                            item.label = format!("{} {}", node.label, i + 1);
                            item.bare = true;
                            if item.kind == Kind::LongText {
                                item.kind = Kind::Text;
                            }
                        } else {
                            item.label = self.item_name(i);
                        }
                        item
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// `Item 2`.
    fn item_name(&self, k: usize) -> String {
        self.words.item.replace("{place}", &(k + 1).to_string())
    }

    /// What a field holds: at its path, or in its map row.
    pub(super) fn held(state: &SchemaFormState, node: &Node) -> Option<Value> {
        match &node.sink {
            Sink::Path => value_at(&state.value, &node.path).filter(|v| !v.is_null()).cloned(),
            Sink::MapKey(at) | Sink::MapValue(at) => {
                let (rows, _) = rows_now(state, &at.map, &at.path);
                let row = rows.into_iter().find(|r| r.id == at.id)?;
                match &node.sink {
                    Sink::MapKey(_) => Some(Value::String(row.key)),
                    _ => row.value,
                }
            }
        }
    }

    /// A field's value set where its sink keeps it.
    pub(super) fn set_held(state: &mut SchemaFormState, node: &Node, next: Option<Value>) -> bool {
        match &node.sink {
            Sink::Path => {
                // A list's item emptied stays an item: an empty string for text, else unset.
                let next = match (next, node.item, node.bare) {
                    (None, Some(_), true) => Some(Value::Null),
                    (n, _, _) => n,
                };
                let before = value_at(&state.value, &node.path).cloned();
                if before == next {
                    return false;
                }
                set_at(&mut state.value, &node.path, next);
                true
            }
            Sink::MapKey(at) | Sink::MapValue(at) => {
                let (mut rows, next_id) = rows_now(state, &at.map, &at.path);
                let Some(row) = rows.iter_mut().find(|r| r.id == at.id) else {
                    return false;
                };
                match &node.sink {
                    Sink::MapKey(_) => {
                        let k = next.as_ref().and_then(Value::as_str).unwrap_or("").to_string();
                        if row.key == k {
                            return false;
                        }
                        row.key = k;
                    }
                    _ => {
                        if row.value == next {
                            return false;
                        }
                        row.value = next;
                    }
                }
                write_rows(state, &at.map, &at.path, rows, next_id, at.blank.as_ref());
                true
            }
        }
    }

    // Layout.

    /// Whether a block's items move: not locked, and more than one.
    fn moves(node: &Node) -> bool {
        let n = Self::count(node);
        !node.locked && n > 1 && node.kind != Kind::Map
    }

    /// A block's items: a map's rows, a list's or a record group's items.
    fn count(node: &Node) -> usize {
        if node.kind == Kind::Map {
            node.children.len() / 2
        } else {
            node.children.len()
        }
    }

    /// The buttons after an item's control.
    fn tools(node: &Node) -> Vec<fn(usize) -> Tool> {
        let mut out: Vec<fn(usize) -> Tool> = Vec::new();
        if Self::moves(node) {
            out.push(Tool::Up);
            out.push(Tool::Down);
        }
        if !node.locked {
            out.push(Tool::Remove);
        }
        out
    }

    fn tools_width(node: &Node) -> u16 {
        let n = Self::tools(node).len() as u16;
        if n == 0 { 0 } else { n * TOOL + n }
    }

    /// The words a block's head and record group say.
    fn repeated_words(&self) -> RepeatedWords {
        let w = &self.words;
        RepeatedWords {
            add: w.add.clone(),
            remove: w.remove.clone(),
            move_up: w.move_up.clone(),
            move_down: w.move_down.clone(),
            item: w.item.clone(),
            item_action: w.item_action.clone(),
            first: w.first.clone(),
            last: w.last.clone(),
            required: w.required.clone(),
            issue_critical: w.field.issue_critical.clone(),
            issue_warning: w.field.issue_warning.clone(),
        }
    }

    /// A block's head, or a record group whole: the label, its mark and Add.
    fn group(&self, node: &Node, rows: Vec<u16>, issues: Vec<Issue>) -> RepeatedGroup<'a> {
        let mut g = RepeatedGroup::new(self.look, node.label.clone(), rows)
            .issues(issues)
            .adds(!node.locked)
            .removes(true)
            .moves(true)
            .read_only(node.locked)
            .words(self.repeated_words());
        if let Some(d) = node.description() {
            g = g.description(d);
        }
        if node.required {
            g = g.required(self.required_mark);
        }
        g
    }

    /// The rows a block's head takes at `w`: its row and the description's.
    fn head_rows(&self, node: &Node, w: u16) -> u16 {
        self.group(node, Vec::new(), Vec::new()).height(w)
    }

    /// Lay out a list, a map or a record group from row `y`; the row it ends at.
    pub(super) fn lay_block(
        &self,
        state: &SchemaFormState,
        node: &Node,
        x: u16,
        w: u16,
        y: u16,
        out: &mut Vec<Place>,
    ) -> u16 {
        let place = |kind: PlaceKind, n: &Node, x: u16, y: u16, w: u16, h: u16| Place {
            kind,
            node: Some(n.clone()),
            x,
            y,
            w,
            h,
        };
        match node.kind {
            Kind::Records => {
                let k0 = out.len();
                out.push(place(PlaceKind::Records, node, x, y, w, 0));
                let py = cells::by_density(self.look, 1, 0);
                let mut by = y + self.head_rows(node, w);
                for (k, rec) in node.children.iter().enumerate() {
                    let fy = by + 1 + py + 1 + py;
                    out.push(place(PlaceKind::Record(k, Self::moves(node)), rec, x, by, w, 1));
                    let bottom = self.lay(state, &rec.children, x + 2, w.saturating_sub(4), fy, out);
                    let h = bottom.saturating_sub(fy);
                    by += 2 + 1 + 3 * py + h;
                }
                out[k0].h = by - y;
                by
            }
            Kind::List | Kind::Map => {
                let hh = self.head_rows(node, w);
                out.push(place(PlaceKind::Head, node, x, y, w, hh));
                let mut ry = y + hh;
                let tw = Self::tools_width(node);
                let room = w.saturating_sub(tw);
                if node.kind == Kind::List {
                    for (k, item) in node.children.iter().enumerate() {
                        out.push(place(PlaceKind::Field, item, x, ry, room, 1));
                        out.push(place(PlaceKind::Tools(k), node, x + room, ry, tw, 1));
                        ry += 1;
                    }
                    return ry;
                }
                if node.children.is_empty() {
                    return ry;
                }
                // Key and value in two shares to three, a column apart.
                let kw = room.saturating_sub(1) * 2 / 5;
                let vw = room.saturating_sub(1 + kw);
                out.push(place(PlaceKind::Captions, node, x, ry, room, 1));
                ry += 1;
                for (k, pair) in node.children.chunks(2).enumerate() {
                    out.push(place(PlaceKind::Field, &pair[0], x, ry, kw, 1));
                    out.push(place(PlaceKind::Field, &pair[1], x + kw + 1, ry, vw, 1));
                    out.push(place(PlaceKind::Tools(k), node, x + room, ry, tw, 1));
                    ry += 1;
                }
                ry
            }
            _ => y,
        }
    }

    /// The stops a block's place makes.
    pub(super) fn block_stops(p: &Place) -> Vec<StopKey> {
        let Some(node) = &p.node else { return Vec::new() };
        match p.kind {
            PlaceKind::Head | PlaceKind::Records if !node.locked => vec![StopKey::Tool(node.key.clone(), Tool::Add)],
            PlaceKind::Tools(k) => Self::tools(node)
                .into_iter()
                .map(|t| StopKey::Tool(node.key.clone(), t(k)))
                .collect(),
            PlaceKind::Record(k, moves) => {
                let Some(parent) = &node.parent else { return Vec::new() };
                if node.locked {
                    return Vec::new();
                }
                let mut out = Vec::new();
                if moves {
                    out.push(StopKey::Tool(parent.clone(), Tool::Up(k)));
                    out.push(StopKey::Tool(parent.clone(), Tool::Down(k)));
                }
                out.push(StopKey::Tool(parent.clone(), Tool::Remove(k)));
                out
            }
            _ => Vec::new(),
        }
    }

    /// The rows the banner takes: each whole-form issue a row, its detail wrapped under it.
    pub(super) fn banner_rows(&self, issues: &[Issue], w: u16) -> u16 {
        issues
            .iter()
            .map(|i| {
                1 + i
                    .detail
                    .as_ref()
                    .map_or(0, |d| text::wrap(d, w.saturating_sub(2) as usize).len() as u16)
            })
            .sum()
    }

    // Keys.

    /// A block's button pressed: Add, a move (focus following the item), Remove.
    pub(super) fn tool(&self, state: &mut SchemaFormState, block: &str, tool: Tool) -> SchemaFormEvent {
        let Some(node) = self.find(state, block) else {
            return SchemaFormEvent::Ignored;
        };
        if node.locked {
            return SchemaFormEvent::Moved;
        }
        let n = Self::count(&node);
        state.left.insert(node.key.clone());
        if node.kind == Kind::Map {
            let item = node
                .at
                .get("additionalProperties")
                .map(|a| field_schema(a, self.schema))
                .unwrap_or(Value::Null);
            let blank = blank_of(&item);
            let (mut rows, mut next) = rows_now(state, &node.key, &node.path);
            match tool {
                Tool::Add => {
                    rows.push(MapRow {
                        id: next,
                        key: String::new(),
                        value: None,
                    });
                    next += 1;
                }
                Tool::Remove(k) if k < rows.len() => {
                    rows.remove(k);
                    state.focus = Some(if rows.is_empty() {
                        StopKey::Tool(node.key.clone(), Tool::Add)
                    } else {
                        StopKey::Tool(node.key.clone(), Tool::Remove(k.min(rows.len() - 1)))
                    });
                }
                _ => return SchemaFormEvent::Moved,
            }
            let before = state.value.clone();
            write_rows(state, &node.key, &node.path, rows, next, blank.as_ref());
            return if before == state.value {
                SchemaFormEvent::Moved
            } else {
                SchemaFormEvent::Changed
            };
        }
        let items = node.at.get("items").cloned().unwrap_or(Value::Null);
        let mut list: Vec<Value> = value_at(&state.value, &node.path)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let key = node.key.clone();
        match tool {
            Tool::Add => list.push(blank_item(&items, self.schema)),
            Tool::Up(k) | Tool::Down(k) => {
                let to = match tool {
                    Tool::Up(_) if k > 0 => k - 1,
                    Tool::Down(_) if k + 1 < n => k + 1,
                    // A shut move: its tip says why.
                    _ => return SchemaFormEvent::Moved,
                };
                list.swap(k, to);
                shift(state, &key, |i| {
                    Some(if i == k {
                        to
                    } else if i == to {
                        k
                    } else {
                        i
                    })
                });
                state.focus = Some(StopKey::Tool(
                    key.clone(),
                    if matches!(tool, Tool::Up(_)) {
                        Tool::Up(to)
                    } else {
                        Tool::Down(to)
                    },
                ));
            }
            Tool::Remove(k) if k < list.len() => {
                list.remove(k);
                shift(state, &key, |i| match i.cmp(&k) {
                    std::cmp::Ordering::Less => Some(i),
                    std::cmp::Ordering::Equal => None,
                    std::cmp::Ordering::Greater => Some(i - 1),
                });
                state.focus = Some(if list.is_empty() {
                    StopKey::Tool(key.clone(), Tool::Add)
                } else {
                    StopKey::Tool(key.clone(), Tool::Remove(k.min(list.len() - 1)))
                });
            }
            Tool::Remove(_) => return SchemaFormEvent::Moved,
        }
        set_at(&mut state.value, &node.path, Some(Value::Array(list)));
        SchemaFormEvent::Changed
    }

    /// What the status line says on a block's button.
    pub(super) fn tool_tip(&self, state: &SchemaFormState, block: &str, tool: Tool) -> Option<Tip> {
        let node = self.find(state, block)?;
        let n = Self::count(&node);
        let all = self.issues(state);
        let said = |words: String| Tip {
            words,
            shortcut: Some("Enter Space".into()),
        };
        let action = |what: &str, k: usize| {
            self.words
                .item_action
                .replace("{action}", what)
                .replace("{item}", &self.item_name(k))
        };
        match tool {
            Tool::Add => {
                let issues = self.shown(state, &all, &node.key);
                let frame = self.frame(&node);
                let mut words = format!("{} {}", self.words.add, node.label);
                if let Some(s) = frame.said(&issues) {
                    words = format!("{words}. {s}");
                }
                Some(said(words))
            }
            Tool::Up(0) => Some(said(self.words.first.clone())),
            Tool::Down(k) if k + 1 >= n => Some(said(self.words.last.clone())),
            Tool::Up(k) => Some(said(action(&self.words.move_up, k))),
            Tool::Down(k) => Some(said(action(&self.words.move_down, k))),
            Tool::Remove(k) if node.kind == Kind::Map => {
                let key = node
                    .children
                    .get(2 * k)
                    .and_then(|kn| Self::held(state, kn))
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default();
                let words = if key.is_empty() {
                    self.words
                        .remove_row
                        .replace("{field}", &node.label)
                        .replace("{row}", &(k + 1).to_string())
                } else {
                    self.words
                        .remove_entry
                        .replace("{field}", &node.label)
                        .replace("{key}", &key)
                };
                Some(said(words))
            }
            Tool::Remove(k) => Some(said(action(&self.words.remove, k))),
        }
    }

    // A set of choices.

    fn choice_values(node: &Node, root: &Value) -> Vec<Value> {
        node.at
            .get("items")
            .map(|i| field_schema(i, root))
            .and_then(|i| i.get("enum").and_then(Value::as_array).cloned())
            .unwrap_or_default()
    }

    pub(super) fn choice_count(node: &Node, root: &Value) -> usize {
        if node.kind == Kind::Choices {
            Self::choice_values(node, root).len()
        } else {
            0
        }
    }

    fn choice_label(v: &Value) -> String {
        v.as_str().map_or_else(|| read::literal(v), String::from)
    }

    /// Where each checkbox and its label stand in a choices field at `r`: from its second row,
    /// two columns apart, wrapping.
    fn choice_spots(&self, node: &Node, r: Rect) -> Vec<Rect> {
        let gap = cells::cols(16.0);
        let bw = text::width(self.look.glyphs().checkbox_off) as u16;
        let (mut x, mut y) = (r.x, r.y + 1);
        let mut out = Vec::new();
        for v in Self::choice_values(node, self.schema) {
            let w = bw + 1 + text::width(&Self::choice_label(&v)) as u16;
            if x > r.x && x + w > r.right() {
                x = r.x;
                y += 1;
            }
            out.push(Rect::new(x, y, w.min(r.width), 1));
            x += w + gap;
        }
        out
    }

    /// The rows a choices field takes at `w`: its head, the checkboxes' rows, the description.
    pub(super) fn choices_height(&self, node: &Node, w: u16) -> u16 {
        let spots = self.choice_spots(node, Rect::new(0, 0, w.max(1), u16::MAX / 2));
        let rows = spots.last().map_or(0, |s| s.y);
        let desc = node
            .description()
            .map_or(0, |d| text::wrap(&d, w as usize).len() as u16);
        1 + rows + desc
    }

    fn toggle(&self, state: &mut SchemaFormState, node: &Node, k: usize) -> SchemaFormEvent {
        if node.locked {
            return SchemaFormEvent::Moved;
        }
        let values = Self::choice_values(node, self.schema);
        let Some(one) = values.get(k) else {
            return SchemaFormEvent::Ignored;
        };
        let mut list: Vec<Value> = Self::held(state, node)
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if list.contains(one) {
            list.retain(|v| v != one);
        } else {
            list.push(one.clone());
        }
        state.left.insert(node.key.clone());
        Self::set(state, node, Some(Value::Array(list)))
    }

    pub(super) fn choices_key(&self, state: &mut SchemaFormState, node: &Node, key: KeyPress) -> SchemaFormEvent {
        let n = Self::choice_values(node, self.schema).len();
        let Some(Ctl::Choices(at)) = state.ctl.get(&node.key).cloned() else {
            return SchemaFormEvent::Ignored;
        };
        match key.key {
            Key::Tab if !key.ctrl && at + 1 < n => {
                state.ctl.insert(node.key.clone(), Ctl::Choices(at + 1));
                SchemaFormEvent::Moved
            }
            Key::BackTab if at > 0 => {
                state.ctl.insert(node.key.clone(), Ctl::Choices(at - 1));
                SchemaFormEvent::Moved
            }
            _ if key.is_press() => self.toggle(state, node, at),
            _ => SchemaFormEvent::Ignored,
        }
    }

    pub(super) fn choices_pointer(
        &self,
        state: &mut SchemaFormState,
        node: &Node,
        r: Rect,
        p: Pointer,
    ) -> SchemaFormEvent {
        if p.kind != PointerKind::Press {
            return SchemaFormEvent::Ignored;
        }
        match self.choice_spots(node, r).iter().position(|s| s.contains(p.at)) {
            Some(k) => {
                state.ctl.insert(node.key.clone(), Ctl::Choices(k));
                self.toggle(state, node, k)
            }
            None => SchemaFormEvent::Moved,
        }
    }

    pub(super) fn choices_tip(&self, state: &SchemaFormState, node: &Node) -> Option<Tip> {
        let Some(Ctl::Choices(at)) = state.ctl.get(&node.key) else {
            return None;
        };
        let v = Self::choice_values(node, self.schema).get(*at)?.clone();
        Some(Tip {
            words: format!("{}: {}", node.label, Self::choice_label(&v)),
            shortcut: Some("Space".into()),
        })
    }

    // Drawing.

    /// The label row of a block with no frame of its own (a set of choices): its title, the
    /// required mark, the key, then the issue mark a column after.
    fn title_row(&self, buf: &mut Buffer, node: &Node, r: Rect, worst: Option<Tone>) {
        let look = self.look;
        let mut frame = Frame::new(look, node.label.clone());
        frame.hint = node.hint.clone();
        frame.words = self.words.field.clone();
        if node.required {
            frame.required = Some(self.required_mark);
        }
        frame.draw_head(buf, Rect { height: 1, ..r });
        if let Some(w) = worst {
            let mut x = r.x + text::width(&node.label) as u16;
            x += match frame.required {
                Some(RequiredMark::Star) => 1,
                Some(RequiredMark::Word) => 1 + text::width(&self.words.required) as u16,
                None => 0,
            };
            if let Some(h) = &node.hint {
                x += 1 + text::width(h) as u16;
            }
            mark(look, buf, (x + 1).min(r.right().saturating_sub(1)), r.y, w);
        }
    }

    pub(super) fn draw_choices(
        &self,
        buf: &mut Buffer,
        node: &Node,
        r: Rect,
        state: &SchemaFormState,
        issues: &[Issue],
    ) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        self.title_row(buf, node, r, Frame::worst_of(issues));
        let held: Vec<Value> = Self::held(state, node)
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let focus = match (state.focus.as_ref(), state.ctl.get(&node.key)) {
            (Some(StopKey::Field(k)), Some(Ctl::Choices(at))) if *k == node.key => Some(*at),
            _ => None,
        };
        let ink = if node.locked {
            look.faded("text-field.base.disabled.control", "ink")
                .unwrap_or_else(|| look.color("faint"))
        } else {
            look.color("foreground")
        };
        let values = Self::choice_values(node, self.schema);
        let spots = self.choice_spots(node, r);
        let mut bottom = r.y + 1;
        for (k, (v, s)) in values.iter().zip(&spots).enumerate() {
            if s.y >= r.bottom() {
                break;
            }
            let on = held.contains(v);
            let (g, box_ink) = match (on, node.locked) {
                (true, false) => (glyphs.checkbox_on, look.color("primary")),
                (false, false) => (glyphs.checkbox_off, look.color("muted-foreground")),
                (true, true) => (glyphs.checkbox_on, look.color("faint")),
                (false, true) => (glyphs.checkbox_off, look.color("faint")),
            };
            buf.set_string(s.x, s.y, g, Style::new().fg(t(box_ink)));
            let bw = text::width(g) as u16;
            let room = s.width.saturating_sub(bw + 1) as usize;
            buf.set_stringn(
                s.x + bw + 1,
                s.y,
                text::truncate(&Self::choice_label(v), room, glyphs.ellipsis),
                room,
                TextRole::Body.style(look).fg(t(ink)),
            );
            if focus == Some(k) {
                if look.depth() == Depth::None {
                    for cx in s.x..s.x + bw {
                        buf[(cx, s.y)].modifier.insert(Modifier::REVERSED);
                    }
                } else {
                    let ring = t(look.color("ring"));
                    if s.x > buf.area.x {
                        buf[(s.x - 1, s.y)].set_symbol(glyphs.ring_start).set_fg(ring);
                    }
                    buf[(s.x + bw, s.y)].set_symbol(glyphs.ring_end).set_fg(ring);
                }
            }
            bottom = s.y + 1;
        }
        if let Some(d) = node.description() {
            let help = look
                .paint("schema-form.base.rest.help", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            for (i, line) in text::wrap(&d, r.width as usize).into_iter().enumerate() {
                let y = bottom + i as u16;
                if y < r.bottom() {
                    buf.set_stringn(r.x, y, line, r.width as usize, TextRole::Help.style(look).fg(t(help)));
                }
            }
        }
    }

    /// The group's state with the form's focus on its buttons.
    fn group_state<'s>(state: &'s mut SchemaFormState, key: &str) -> &'s mut RepeatedState {
        let focus = match &state.focus {
            Some(StopKey::Tool(k, t)) if k == key => match *t {
                Tool::Add => RepeatedFocus::Add,
                Tool::Up(i) => RepeatedFocus::MoveUp(i),
                Tool::Down(i) => RepeatedFocus::MoveDown(i),
                Tool::Remove(i) => RepeatedFocus::Remove(i),
            },
            _ => RepeatedFocus::None,
        };
        let g = state.groups.entry(key.to_string()).or_default();
        g.focus = focus;
        g
    }

    /// A list's or a map's head: its label, required mark, issue mark, Add, and description.
    pub(super) fn draw_head(
        &self,
        buf: &mut Buffer,
        node: &Node,
        r: Rect,
        state: &mut SchemaFormState,
        issues: Vec<Issue>,
    ) -> Option<Rect> {
        let g = self.group(node, Vec::new(), issues);
        let gs = Self::group_state(state, &node.key);
        g.render(r, buf, gs);
        gs.areas()
            .iter()
            .find(|(f, _)| *f == RepeatedFocus::Add)
            .map(|&(_, a)| a)
    }

    /// A record group, drawn whole off screen and copied in by its rows in view (`dy` the
    /// screen's row for its first row), its buttons' areas on screen by their stops.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_records(
        &self,
        buf: &mut Buffer,
        node: &Node,
        heights: Vec<u16>,
        full: Rect,
        dy: i32,
        view: Rect,
        state: &mut SchemaFormState,
        issues: Vec<Issue>,
    ) -> Vec<(StopKey, Rect)> {
        let g = self.group(node, heights, issues);
        let mut tmp = Buffer::empty(full);
        let visible = |ty: u16| {
            let sy = ty as i32 + dy;
            (sy >= view.y as i32 && sy < view.bottom() as i32).then_some(sy as u16)
        };
        for ty in full.top()..full.bottom() {
            if let Some(sy) = visible(ty) {
                for x in full.left()..full.right().min(buf.area.right()) {
                    tmp[(x, ty)] = buf[(x, sy)].clone();
                }
            }
        }
        let gs = Self::group_state(state, &node.key);
        g.render(full, &mut tmp, gs);
        for ty in full.top()..full.bottom() {
            if let Some(sy) = visible(ty) {
                for x in full.left()..full.right().min(buf.area.right()) {
                    buf[(x, sy)] = tmp[(x, ty)].clone();
                }
            }
        }
        gs.areas()
            .iter()
            .filter_map(|&(f, a)| {
                let t = match f {
                    RepeatedFocus::Add => Tool::Add,
                    RepeatedFocus::MoveUp(i) => Tool::Up(i),
                    RepeatedFocus::MoveDown(i) => Tool::Down(i),
                    RepeatedFocus::Remove(i) => Tool::Remove(i),
                    _ => return None,
                };
                let sy = visible(a.y)?;
                Some((StopKey::Tool(node.key.clone(), t), Rect { y: sy, ..a }))
            })
            .collect()
    }

    /// The heights of a record group's records, from the places laid out for it.
    pub(super) fn record_heights(&self, places: &[Place], node: &Node) -> Vec<u16> {
        let py = cells::by_density(self.look, 1, 0);
        let boxes: Vec<u16> = places
            .iter()
            .filter(|p| {
                matches!(p.kind, PlaceKind::Record(..))
                    && p.node.as_ref().and_then(|n| n.parent.as_ref()) == Some(&node.key)
            })
            .map(|p| p.y)
            .collect();
        let end = places
            .iter()
            .find(|p| matches!(p.kind, PlaceKind::Records) && p.node.as_ref().is_some_and(|n| n.key == node.key))
            .map_or(0, |p| p.y + p.h);
        (0..boxes.len())
            .map(|k| {
                let next = boxes.get(k + 1).copied().unwrap_or(end);
                (next - boxes[k]).saturating_sub(2 + 1 + 3 * py)
            })
            .collect()
    }

    /// An item's buttons: Move up and Move down (shut at the ends), Remove.
    pub(super) fn draw_tools(
        &self,
        buf: &mut Buffer,
        node: &Node,
        k: usize,
        r: Rect,
        state: &SchemaFormState,
    ) -> Vec<(StopKey, Rect)> {
        let look = self.look;
        let glyphs = look.glyphs();
        let n = Self::count(node);
        let mut out = Vec::new();
        let mut x = r.x + 1;
        for t in Self::tools(node) {
            let tool = t(k);
            let (g, shut) = match tool {
                Tool::Up(_) => (glyphs.arrow_up, k == 0),
                Tool::Down(_) => (glyphs.arrow_down, k + 1 >= n),
                _ => (glyphs.close, false),
            };
            let stop = StopKey::Tool(node.key.clone(), tool);
            let mut b = Button::icon(look, g, String::new())
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Sm)
                .focused(state.focus.as_ref() == Some(&stop));
            if shut {
                b = b.reason(Some(""));
            }
            let br = Rect::new(x, r.y, TOOL, 1).intersection(r);
            if br.width == TOOL {
                b.render(br, buf);
                out.push((stop, br));
            }
            x += TOOL + 1;
        }
        out
    }

    /// A map's captions over its rows: Key, then Value over the values' column.
    pub(super) fn draw_captions(&self, buf: &mut Buffer, r: Rect) {
        let look = self.look;
        let st = TextRole::Help
            .style(look)
            .fg(look.terminal(look.color("muted-foreground")));
        let kw = r.width.saturating_sub(1) * 2 / 5;
        buf.set_stringn(r.x, r.y, &self.words.key, kw as usize, st);
        let vx = r.x + kw + 1;
        buf.set_stringn(vx, r.y, &self.words.value, r.right().saturating_sub(vx) as usize, st);
    }

    /// The banner: each whole-form issue on the critical banner's row, its detail under it.
    pub(super) fn draw_banner(&self, buf: &mut Buffer, r: Rect, issues: &[Issue]) {
        let look = self.look;
        let mut y = r.y;
        let help = look.terminal(look.color("muted-foreground"));
        for i in issues {
            if y >= r.bottom() {
                return;
            }
            let tone = match i.tone {
                Tone::Critical => BannerTone::Critical,
                Tone::Warning => BannerTone::Warning,
            };
            Banner::new(look, tone, i.text.clone()).render(Rect::new(r.x, y, r.width, 1), buf);
            y += 1;
            if let Some(d) = &i.detail {
                for line in text::wrap(d, r.width.saturating_sub(2) as usize) {
                    if y >= r.bottom() {
                        return;
                    }
                    buf.set_stringn(
                        r.x + 2,
                        y,
                        line,
                        r.width.saturating_sub(2) as usize,
                        TextRole::Help.style(look).fg(help),
                    );
                    y += 1;
                }
            }
        }
    }

    /// The app's own field: the frame around the room it draws in, kept by the form.
    pub(super) fn draw_own(
        &self,
        buf: &mut Buffer,
        node: &Node,
        own: &OwnField,
        r: Rect,
        state: &mut SchemaFormState,
        issues: &[Issue],
    ) {
        let worst = Frame::worst_of(issues);
        let (control, below_y) = if self.inline() {
            let group = crate::property_row::PropertyGroup::new(self.look);
            let mut row = group.row(node.label.clone()).required(node.required).code(node.mono);
            if let Some(d) = node.description() {
                row = row.hint(d);
            }
            row.render(Rect { height: 1, ..r }, buf);
            let c = row.control_area(r);
            (
                Rect {
                    height: own.rows.min(r.height),
                    ..c
                },
                r.y + own.rows,
            )
        } else {
            let mut f = self.frame(node);
            if let Some(n) = &own.note {
                f.hint = Some(match &f.hint {
                    Some(h) => format!("{h} {n}"),
                    None => n.clone(),
                });
            }
            let y = f.draw_head(buf, r);
            let c = Rect::new(r.x, y, r.width, own.rows.min(r.bottom().saturating_sub(y)));
            f.draw_foot(buf, r, y + own.rows + own.below);
            (c, y + own.rows)
        };
        let mut control = control;
        if let Some(w) = worst {
            mark(self.look, buf, control.right().saturating_sub(1), control.y, w);
            control.width = control.width.saturating_sub(2);
        }
        let below = (own.below > 0)
            .then(|| Rect::new(r.x, below_y, r.width, own.below.min(r.bottom().saturating_sub(below_y))));
        state.own_at.push((node.key.clone(), control, below));
    }

    /// The app's own field's rows at `w`.
    pub(super) fn own_height(&self, node: &Node, own: &OwnField, w: u16) -> u16 {
        if self.inline() {
            return own.rows + own.below;
        }
        let f = self.frame(node);
        f.head_rows(w) + own.rows + own.below + f.foot_rows(w)
    }
}

/// A list's keyed states moved with its items: `to` gives each old place's new one, or none for
/// an item taken out. What was left keeps its place; a control's state is made afresh.
fn shift(state: &mut SchemaFormState, list: &str, to: impl Fn(usize) -> Option<usize>) {
    let prefix = format!("{list}/");
    let moved = |k: &str| -> Option<Option<String>> {
        let rest = k.strip_prefix(&prefix)?;
        let (head, tail) = rest.split_once('/').map_or((rest, ""), |(h, t)| (h, t));
        let i: usize = head.parse().ok()?;
        Some(to(i).map(|j| {
            if tail.is_empty() {
                format!("{prefix}{j}")
            } else {
                format!("{prefix}{j}/{tail}")
            }
        }))
    };
    state.left = state
        .left
        .drain()
        .filter_map(|k| match moved(&k) {
            None => Some(k),
            Some(n) => n,
        })
        .collect();
    state.ctl.retain(|k, _| !k.starts_with(&prefix));
    state.groups.retain(|k, _| !k.starts_with(&prefix));
    state.sections.retain(|k, _| !k.starts_with(&prefix));
    state.maps.retain(|k, _| !k.starts_with(&prefix));
}

/// An issue mark in its tone's ink.
pub(super) fn mark(look: &crate::look::Look, buf: &mut Buffer, x: u16, y: u16, tone: Tone) {
    let (g, ink) = match tone {
        Tone::Warning => (look.glyphs().issue_warning, "warning-ink"),
        Tone::Critical => (look.glyphs().issue_critical, "critical-ink"),
    };
    if buf.area.contains(ratatui::layout::Position::new(x, y)) {
        buf.set_string(x, y, g, Style::new().fg(look.token(ink)).add_modifier(Modifier::BOLD));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_leaves_out_a_row_without_a_key_and_a_repeated_one() {
        let rows = vec![
            MapRow {
                id: 0,
                key: "A".into(),
                value: Some(Value::from(1)),
            },
            MapRow {
                id: 1,
                key: String::new(),
                value: Some(Value::from(2)),
            },
            MapRow {
                id: 2,
                key: "A".into(),
                value: Some(Value::from(3)),
            },
            MapRow {
                id: 3,
                key: "B".into(),
                value: None,
            },
        ];
        assert_eq!(repeated_keys(&rows), vec![2]);
        assert_eq!(object_of(&rows, None), serde_json::json!({"A": 1}));
        assert_eq!(
            object_of(&rows, Some(&Value::from(""))),
            serde_json::json!({"A": 1, "B": ""})
        );
    }
}
