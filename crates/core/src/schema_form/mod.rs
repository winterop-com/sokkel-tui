//! SchemaForm, from sokkel-design `parts/schema-form`.
//!
//! A form drawn from a JSON Schema: a field for each property in the schema's order, labeled by its
//! title (or its key, a key's face being the terminal's one face), its description as help,
//! checked against the schema as it is filled in, each issue said by the control's edge and a mark
//! at its end. Strings, numbers, choices, switches, nested objects, lists, records, sets of
//! choices, maps of scalars and choices of scalar types each get a control; the built-in widgets (a
//! vector, a color, a slider, a reference) take the fields their schema picks, and the app's own
//! control ([`SchemaForm::field`]) any field it asks for; anything else is edited as JSON. It lays its fields out as a form's grid, or as an inspector's
//! compact rows ([`SchemaFormLayout::Inline`]).
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c47):
//!
//! - **The grid.** Fields a whole blank row apart (16 px; none at compact). From 64 columns
//!   (512 px) two columns 3 apart (20 px), the short fields (numbers, choices, switches, dates,
//!   short text and the widgets) one column each, the rest across both, row by row in the schema's
//!   order. Each field is its part's frame: the label row (a star or `required`, the key beside a
//!   title that does not say it, in the hint's ink), the control, the description as help under
//!   it, and with `fallbacks` `Default is {value}` under that. A boolean is a switch field, one
//!   row: its description is said in the status line.
//! - **A nested object, in the grid.** A box in the section's `border` edge with the surface's
//!   corners, its title as the legend in its top edge a column in, its description under the edge,
//!   its fields inside two columns in (12 px) with a blank row at the top and bottom at regular.
//! - **Inline.** The fields as property rows (parts/property-row), one row each, no row between
//!   (8 px), each control at `sm` drawn bare: a text field's control, a number field scrubbed by
//!   its row's label, a select's trigger, a bare switch (`md`), the widgets. A nested object is a
//!   component section (parts/component-section), open at the start, its fields as rows inside it.
//!   Fields edited as JSON keep their block (the label row and a text area) across the row.
//! - **Issues.** Said once the field has been left with a value, or the form submitted
//!   ([`SchemaFormState::submit`]): the control's edge in the issue's tone and the mark at its end,
//!   as each part draws it. A control with no mark of its own (a select, a bare number, a switch,
//!   the vector, slider and reference widgets) keeps two columns at its end for the form's, a stop
//!   of its own after the control, as sokkel-ui's mark is a button (proposal c92): its ring beside
//!   it, its words in the status line, Enter or Space (or a press) opening its popover, which
//!   Escape closes and Enter on puts in the fix it offers. The issue's words are said in the
//!   status line while the field has focus; a bound passed carries `Use {fix}` as its action.
//! - **Marks.** With `marks`, the last column of the form is the strip, a column before it kept
//!   clear: each issue shown is its tone's mark at the row of the strip that stands for its
//!   field's place in the whole form, as a scroller's marks do. A press on one goes to its field.
//! - **Fold.** With `fold`, the fields neither required nor set at the start are behind one ghost
//!   button (`{count} more fields`, then `Fewer fields`), after the fields shown; it opens by itself
//!   while one of them has an issue to show.
//! - **Scrolling.** Taller than its room, the form scrolls by the wheel and keeps the focused field
//!   in view; a field the top edge cuts is left out until it is scrolled in.
//! - **Blocks** (proposal c81). Across both columns, under parts/repeated-group's head (the label,
//!   the description, Add at its end). A list of scalars a row an item, its control bare, then up,
//!   down and remove as three-column icon buttons; a list of objects a repeated group, a box an
//!   item (`Item {n}`, up, down, Remove) with its fields inside; a set of choices one stop of
//!   checkboxes that wraps, Tab walking them, Enter or Space turning one; a map a captions row and
//!   a row a key (the key two fifths, the value, remove), rows held between frames so a row with no
//!   key stays drawn out of the value and a key given twice is said; a choice of scalar types one
//!   text field writing the narrowest type it reads as.
//! - **Pattern and the banner** (proposal c82). `pattern` is checked by the `regex` crate; a
//!   pattern it cannot read makes the value uncheckable, said at once by the banner over the
//!   fields (parts/banner), and the form is not sent.
//! - **The app's own control** (proposal c83). [`SchemaForm::field`] asks per field; the form
//!   draws the frame and leaves the rows the app asked for, at [`SchemaFormState::own_area`],
//!   handing it keys, presses and pastes ([`SchemaFormEvent::Own`]) until Tab leaves; the app
//!   writes back with [`SchemaForm::set_field`]. [`SchemaForm::load_references`] is a reference
//!   widget's `loadOptions` ([`SchemaFormEvent::LoadReferences`]).

mod blocks;
pub(crate) mod check;
pub(crate) mod read;

pub use blocks::{OwnField, SchemaField};
pub use check::{SchemaIssue, SchemaIssueWords, color_alpha, schema_issues};
pub use read::{
    Kind, SchemaPath, SchemaWidget, accept_of, blank_item, field_schema, given, initial_value, kind_of, label_of,
    pointer, read_scalar, scalar_union, set_at, short, types, unset_choice, value_at, vector_length, widget_of,
};

use blocks::{MapRows, Sink, Tool};

use crate::button::{Button, ButtonSize, ButtonVariant, IconPlace, Tip};
use crate::cells;
use crate::color_field::{ColorEvent, ColorField, ColorFocus, ColorState};
use crate::component_section::{ComponentSection, SectionEvent, SectionFocus, SectionState};
use crate::field_frame::Frame;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::number_field::{FieldSize, NumberEvent, NumberField, NumberFocus, NumberState};
use crate::property_row::PropertyGroup;
use crate::reference_field::{
    Reference, ReferenceAnswer, ReferenceEvent, ReferenceField, ReferenceFocus, ReferenceState,
};
use crate::repeated_group::RepeatedState;
use crate::select::{Select, SelectEvent, SelectOption, SelectState};
use crate::slider_field::{SliderEvent, SliderField, SliderFocus, SliderState};
use crate::switch::{Switch, SwitchField};
use crate::text::{self, Plural, TextRole};
use crate::text_field::{FieldEvent, FieldFocus, FieldState, FieldWords, Issue, RequiredMark, TextField, Tone};
use crate::vector_field::{VectorEvent, VectorField, VectorState};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// How the form lays out its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SchemaFormLayout {
    /// A form's rows, short fields two to a row once it is wide enough.
    #[default]
    Grid,
    /// An inspector's compact rows, each nested object a component section.
    Inline,
}

/// The words a schema form says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaFormWords {
    /// `Use {fix}`: an issue's action that puts its fix in.
    pub r#use: String,
    pub choose: String,
    pub none: String,
    pub not_json: String,
    pub required: String,
    /// `Default is {value}`.
    pub fallback: String,
    pub default: String,
    /// `Default ({value})`: the choice that leaves a field at its default.
    pub use_default: String,
    pub more: Plural,
    pub fewer: String,
    pub marks: String,
    pub add: String,
    pub remove: String,
    /// `Item {place}`: a list's item or a record, counted from 1.
    pub item: String,
    /// `{action}: {item}`: an item's button's name.
    pub item_action: String,
    pub move_up: String,
    pub move_down: String,
    pub first: String,
    pub last: String,
    pub key: String,
    pub value: String,
    /// `{field} key {row}`: a map row's key box.
    pub map_key: String,
    /// `{field} value {row}`: a map row's value control.
    pub map_value: String,
    /// `Remove {field} {key}`: a map row's Remove once its key is set.
    pub remove_entry: String,
    /// `Remove {field} row {row}`: a map row's Remove before its key is set.
    pub remove_row: String,
    /// How each issue the schema finds is said.
    pub issues: SchemaIssueWords,
    /// The fields' own words (`Error: `, `Warning: `).
    pub field: FieldWords,
}

impl Default for SchemaFormWords {
    fn default() -> SchemaFormWords {
        SchemaFormWords {
            r#use: "Use {fix}".into(),
            choose: "Choose".into(),
            none: "None".into(),
            not_json: "Not valid JSON".into(),
            required: "required".into(),
            fallback: "Default is {value}".into(),
            default: "default".into(),
            use_default: "Default ({value})".into(),
            more: Plural::new("{count} more field", "{count} more fields"),
            fewer: "Fewer fields".into(),
            marks: "Issues in this form".into(),
            add: "Add".into(),
            remove: "Remove".into(),
            item: "Item {place}".into(),
            item_action: "{action}: {item}".into(),
            move_up: "Move up".into(),
            move_down: "Move down".into(),
            first: "Already first".into(),
            last: "Already last".into(),
            key: "Key".into(),
            value: "Value".into(),
            map_key: "{field} key {row}".into(),
            map_value: "{field} value {row}".into(),
            remove_entry: "Remove {field} {key}".into(),
            remove_row: "Remove {field} row {row}".into(),
            issues: SchemaIssueWords::default(),
            field: FieldWords::default(),
        }
    }
}

/// What a key or a press did to the form.
#[derive(Debug, Clone, PartialEq)]
pub enum SchemaFormEvent {
    /// Not the form's: Tab past its last stop, or a key no field answers.
    Ignored,
    /// Focus or the scroll moved, a list opened or closed, something typed that is no value yet.
    Moved,
    /// The value changed (`onChange`): [`SchemaFormState::value`] holds it.
    Changed,
    /// The key or the press is for the app's own control at this pointer ([`SchemaForm::field`]):
    /// the form did nothing with it.
    Own(String),
    /// With [`SchemaForm::load_references`]: the reference widget at `at` searches for `query`
    /// (`loadReferences`), the first page or with `more` the next; the app answers in the next
    /// frame's [`SchemaForm::load_references`].
    LoadReferences { at: String, query: String, more: bool },
}

/// A control's state between frames.
#[derive(Debug, Clone)]
enum Ctl {
    Text(FieldState),
    Number(NumberState),
    Select(SelectState),
    Vector(Box<VectorState>),
    Slider(SliderState),
    Color(ColorState),
    Reference(ReferenceState),
    /// What is typed, and whether it reads as JSON.
    Json(FieldState),
    /// A set of choices: the checkbox with focus, by its place.
    Choices(usize),
    None,
}

/// What a stop is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum StopKey {
    Field(String),
    Section(String),
    /// A list's, a record group's or a map's Add, or an item's Move up, Move down or Remove.
    Tool(String, Tool),
    More,
    /// The form's issue mark at the end of a field's control that has none of its own.
    Mark(String),
}

/// The value, what has been left and submitted, focus and the controls' states: what lives
/// between frames.
#[derive(Debug, Clone)]
pub struct SchemaFormState {
    value: Value,
    left: HashSet<String>,
    submitted: bool,
    set_at_start: Option<HashSet<String>>,
    focus: Option<StopKey>,
    ctl: HashMap<String, Ctl>,
    sections: HashMap<String, SectionState>,
    /// Each block's head and record group, by its pointer.
    groups: HashMap<String, RepeatedState>,
    /// Each map's rows as typed, by its pointer.
    maps: HashMap<String, MapRows>,
    /// The app's own controls as drawn last frame: the control's area, and the rows under it.
    own_at: Vec<(String, Rect, Option<Rect>)>,
    open: HashMap<String, bool>,
    more_open: bool,
    scroll: u16,
    /// Last frame's stops, their areas on screen (none for one scrolled out), and the marks.
    drawn: Vec<(StopKey, Option<Rect>)>,
    anchors: HashMap<String, Rect>,
    marks_at: Vec<(String, Rect)>,
    /// The form's issue marks drawn at the ends of controls with none of their own, by field, and
    /// whether the focused one's popover is open.
    mark_at: HashMap<String, Rect>,
    mark_open: bool,
    area: Rect,
    cursor_at: Option<Position>,
}

impl SchemaFormState {
    /// A form holding `value`.
    pub fn new(value: Value) -> SchemaFormState {
        SchemaFormState {
            value,
            left: HashSet::new(),
            submitted: false,
            set_at_start: None,
            focus: None,
            ctl: HashMap::new(),
            sections: HashMap::new(),
            groups: HashMap::new(),
            maps: HashMap::new(),
            own_at: Vec::new(),
            open: HashMap::new(),
            more_open: false,
            scroll: 0,
            drawn: Vec::new(),
            anchors: HashMap::new(),
            marks_at: Vec::new(),
            mark_at: HashMap::new(),
            mark_open: false,
            area: Rect::default(),
            cursor_at: None,
        }
    }

    pub fn value(&self) -> &Value {
        &self.value
    }

    /// The value set from outside; what is typed and not yet read is dropped.
    pub fn set_value(&mut self, value: Value) {
        self.value = value;
        self.ctl.clear();
        self.maps.clear();
    }

    /// Where the app draws its own control for the field at `at` ([`SchemaForm::field`]), and the
    /// rows it asked for under it, as drawn last frame; none while it is scrolled out.
    pub fn own_area(&self, at: &str) -> Option<(Rect, Option<Rect>)> {
        self.own_at.iter().find(|(k, _, _)| k == at).map(|&(_, c, b)| (c, b))
    }

    /// A field left: its issues are said from now on.
    pub fn touch(&mut self, at: &str) {
        self.left.insert(at.to_string());
    }

    /// The form submitted: every issue is said, a missing required field's too. True when nothing
    /// critical stands in the way.
    pub fn submit(&mut self, form: &SchemaForm) -> bool {
        self.submitted = true;
        !form.issues(self).iter().any(|i| i.tone == Tone::Critical)
    }

    pub fn is_submitted(&self) -> bool {
        self.submitted
    }

    /// The field with focus, by its pointer.
    pub fn focused_field(&self) -> Option<&str> {
        match &self.focus {
            Some(StopKey::Field(k)) => Some(k),
            _ => None,
        }
    }

    pub fn scroll(&self) -> u16 {
        self.scroll
    }

    /// Where the terminal's cursor goes after the form is drawn.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// The strip's marks as drawn, each with its field's pointer.
    pub fn marks(&self) -> &[(String, Rect)] {
        &self.marks_at
    }

    /// The form's issue mark at the end of the field `at`'s control, as drawn last frame: on a
    /// control with no mark of its own, while an issue shows.
    pub fn mark_area(&self, at: &str) -> Option<Rect> {
        self.mark_at.get(at).copied()
    }

    /// The field whose issue mark has focus, by its pointer, and whether its popover is open.
    pub fn focused_mark(&self) -> Option<(&str, bool)> {
        match &self.focus {
            Some(StopKey::Mark(k)) => Some((k, self.mark_open)),
            _ => None,
        }
    }
}

/// One field of the schema, read for the form.
#[derive(Debug, Clone)]
struct Node {
    path: SchemaPath,
    key: String,
    at: Value,
    kind: Kind,
    widget: Option<SchemaWidget>,
    label: String,
    mono: bool,
    hint: Option<String>,
    required: bool,
    locked: bool,
    children: Vec<Node>,
    /// The block an item belongs to (a list, a record group, a map), by its pointer.
    parent: Option<String>,
    /// An item's place in its list.
    item: Option<usize>,
    /// Drawn as its control alone: a list's item, a map's key and value.
    bare: bool,
    /// Where its value is kept.
    sink: Sink,
    /// The app's own control, where [`SchemaForm::field`] gives one.
    own: Option<OwnField>,
}

impl Node {
    fn description(&self) -> Option<String> {
        self.at.get("description").and_then(Value::as_str).map(String::from)
    }

    fn short(&self) -> bool {
        self.widget.is_some() || short(&self.at, self.kind)
    }

    fn integer(&self) -> bool {
        types(&self.at).0.first().is_some_and(|t| t == "integer")
    }

    fn num(&self, k: &str) -> Option<f64> {
        self.at.get(k).and_then(Value::as_f64)
    }
}

/// A place in the form's layout, its rows from the form's top.
#[derive(Debug, Clone)]
enum PlaceKind {
    Field,
    /// A nested object's box (grid) or component section (inline).
    Object,
    /// What is wrong with the value as a whole: the banner over the fields.
    Banner,
    /// A list's or a map's head (its label, mark and Add) and description.
    Head,
    /// A record group: its head, and a box per record with the record's fields inside.
    Records,
    /// A record's Move up, Move down (where its group's records move) and Remove, drawn by its
    /// group: the record's place.
    Record(usize, bool),
    /// A list item's or a map row's buttons, after its control.
    Tools(usize),
    /// A map's Key and Value captions over its rows.
    Captions,
    More,
}

#[derive(Debug, Clone)]
struct Place {
    kind: PlaceKind,
    node: Option<Node>,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
}

/// A schema form. Build it each frame; draw it with its [`SchemaFormState`], then its overlays
/// last ([`SchemaForm::render_overlays`]).
#[derive(Debug, Clone)]
pub struct SchemaForm<'a> {
    look: &'a Look,
    schema: &'a Value,
    layout: SchemaFormLayout,
    marks: bool,
    required_mark: RequiredMark,
    fallbacks: bool,
    fold: bool,
    references: Vec<Reference>,
    load: Option<ReferenceAnswer>,
    own: Option<blocks::OwnRenderer<'a>>,
    words: SchemaFormWords,
}

impl<'a> SchemaForm<'a> {
    pub fn new(look: &'a Look, schema: &'a Value) -> SchemaForm<'a> {
        SchemaForm {
            look,
            schema,
            layout: SchemaFormLayout::Grid,
            marks: true,
            required_mark: RequiredMark::Star,
            fallbacks: false,
            fold: false,
            references: Vec::new(),
            load: None,
            own: None,
            words: SchemaFormWords::default(),
        }
    }

    pub fn layout(mut self, layout: SchemaFormLayout) -> Self {
        self.layout = layout;
        self
    }

    /// The strip along the form's end that marks where each issue sits (on by default).
    pub fn marks(mut self, on: bool) -> Self {
        self.marks = on;
        self
    }

    pub fn required_mark(mut self, mark: RequiredMark) -> Self {
        self.required_mark = mark;
        self
    }

    /// Says a field's schema default under it (`Default is {value}`).
    pub fn fallbacks(mut self, on: bool) -> Self {
        self.fallbacks = on;
        self
    }

    /// Puts the fields neither required nor set at the start behind one disclosure.
    pub fn fold(mut self, on: bool) -> Self {
        self.fold = on;
        self
    }

    /// The things a reference widget can point at, narrowed to its `x-accept` kinds.
    /// The app searches for a reference widget (`loadReferences`, as the reference field's
    /// `loadOptions`): its list asks with [`SchemaFormEvent::LoadReferences`] and shows `answer`,
    /// what the app last answered for it, in place of [`SchemaForm::references`]. One list is
    /// open at a time, so one answer serves the form.
    pub fn load_references(mut self, answer: ReferenceAnswer) -> Self {
        self.load = Some(answer);
        self
    }

    pub fn references(mut self, things: impl IntoIterator<Item = Reference>) -> Self {
        self.references = things.into_iter().collect();
        self
    }

    pub fn words(mut self, words: SchemaFormWords) -> Self {
        self.words = words;
        self
    }

    fn inline(&self) -> bool {
        self.layout == SchemaFormLayout::Inline
    }

    fn size(&self) -> FieldSize {
        if self.inline() { FieldSize::Sm } else { FieldSize::Md }
    }

    // Reading.

    fn read(
        &self,
        state: &SchemaFormState,
        at: &Value,
        path: SchemaPath,
        name: &str,
        required: bool,
        locked: bool,
    ) -> Node {
        let at = field_schema(at, self.schema);
        let kind = kind_of(&at, self.schema);
        let widget = widget_of(&at, self.schema);
        let (label, mono, hint) = label_of(&at, name);
        let locked = locked || at.get("readOnly").and_then(Value::as_bool) == Some(true);
        let mut node = Node {
            key: pointer(&path),
            path,
            at,
            kind,
            widget,
            label,
            mono,
            hint,
            required,
            locked,
            children: Vec::new(),
            parent: None,
            item: None,
            bare: false,
            sink: Sink::Path,
            own: None,
        };
        node.own = self.own_of(state, &node);
        if node.own.is_some() {
            return node;
        }
        node.children = match (kind, widget) {
            (Kind::Object, None) => self.children(state, &node.at, &node.path, locked),
            (Kind::List | Kind::Records | Kind::Map, None) => self.items(state, &node),
            _ => Vec::new(),
        };
        node
    }

    fn children(&self, state: &SchemaFormState, at: &Value, path: &SchemaPath, locked: bool) -> Vec<Node> {
        read::properties(at)
            .into_iter()
            .map(|(k, s, req)| {
                let mut p = path.clone();
                p.push(k.clone());
                self.read(state, &s, p, &k, req, locked)
            })
            .collect()
    }

    /// The top-level fields: those shown, and those behind the fold.
    fn fields(&self, state: &SchemaFormState) -> (Vec<Node>, Vec<Node>) {
        let root = field_schema(self.schema, self.schema);
        let all = self.children(state, &root, &Vec::new(), false);
        if !self.fold {
            return (all, Vec::new());
        }
        let set = |n: &Node| match &state.set_at_start {
            Some(start) => start.contains(&n.key),
            None => given(value_at(&state.value, &n.path)),
        };
        all.into_iter().partition(|n| n.required || set(n))
    }

    /// Everything the schema finds wrong with the form's value, each at its field.
    pub fn issues(&self, state: &SchemaFormState) -> Vec<SchemaIssue> {
        let mut all = schema_issues(self.schema, &state.value, &self.words.issues);
        // A map's key typed twice: the map's own issue, as the schema cannot see the rows.
        for (at, rows) in &state.maps {
            if blocks::repeated_keys(&rows.rows).is_empty() {
                continue;
            }
            all.push(SchemaIssue {
                at: at.clone(),
                tone: Tone::Critical,
                text: self.words.issues.repeated_key.clone(),
                detail: None,
                fix: None,
                missing: false,
            });
        }
        all
    }

    /// The issues shown for a field: once it has been left with a value, or the form submitted;
    /// what is wrong with the value as a whole (at the root) at once.
    fn shown(&self, state: &SchemaFormState, all: &[SchemaIssue], key: &str) -> Vec<Issue> {
        all.iter()
            .filter(|i| i.at == key && (key.is_empty() || state.submitted || (!i.missing && state.left.contains(key))))
            .map(|i| i.issue(&self.words.r#use))
            .collect()
    }

    fn shown_somewhere(&self, state: &SchemaFormState, all: &[SchemaIssue], node: &Node) -> bool {
        !self.shown(state, all, &node.key).is_empty()
            || node.children.iter().any(|c| self.shown_somewhere(state, all, c))
    }

    // Layout.

    fn row_gap(&self) -> u16 {
        if self.inline() {
            0
        } else {
            cells::gap_rows(self.look, 16.0)
        }
    }

    fn label_note(&self, node: &Node) -> Option<String> {
        let d = node.at.get("default").filter(|d| !d.is_null())?;
        self.fallbacks.then(|| {
            self.words
                .fallback
                .replace("{value}", &d.as_str().map_or_else(|| d.to_string(), String::from))
        })
    }

    /// A grid field's frame around a control that draws none of its own.
    fn frame(&self, node: &Node) -> Frame<'a> {
        let mut f = Frame::new(self.look, node.label.clone());
        f.hint = node.hint.clone();
        f.help = node.description();
        if node.required {
            f.required = Some(self.required_mark);
        }
        f.words = self.words.field.clone();
        f
    }

    fn field_height(&self, node: &Node, w: u16) -> u16 {
        if let Some(own) = &node.own {
            return self.own_height(node, own, w);
        }
        if node.bare {
            return 1;
        }
        if node.kind == Kind::Choices && node.widget.is_none() {
            return self.choices_height(node, w);
        }
        let fallback = self
            .label_note(node)
            .map_or(0, |t| text::wrap(&t, w as usize).len() as u16);
        let row = self.inline() && (node.widget.is_some() || !matches!(node.kind, Kind::Json | Kind::LongText));
        if row || (node.kind == Kind::Boolean && node.widget.is_none()) {
            if self.inline()
                && node.widget == Some(SchemaWidget::Vector)
                && let Some(n) = vector_length(&node.at, self.schema)
            {
                let cw = w.saturating_sub(PropertyGroup::new(self.look).label_columns() + 1);
                return VectorField::new(self.look, "", &vec![0.0; n]).height(cw).max(1);
            }
            return 1;
        }
        match (node.widget, node.kind) {
            (Some(SchemaWidget::Vector), _) => {
                let n = vector_length(&node.at, self.schema).unwrap_or(3);
                self.frame(node).head_rows(w)
                    + VectorField::new(self.look, "", &vec![0.0; n]).height(w)
                    + self.frame(node).foot_rows(w)
                    + fallback
            }
            (Some(_), _) | (None, Kind::Number) | (None, Kind::Enum) => {
                self.frame(node).head_rows(w) + 1 + self.frame(node).foot_rows(w) + fallback
            }
            (None, Kind::LongText) | (None, Kind::Json) => self.text_field(node, &[]).height(w),
            _ => self.text_field(node, &[]).height(w),
        }
    }

    /// Lay out `nodes` from row `y`, `w` columns wide from column `x`; the rows they end at.
    fn lay(&self, state: &SchemaFormState, nodes: &[Node], x: u16, w: u16, y: u16, out: &mut Vec<Place>) -> u16 {
        let gap = self.row_gap();
        let two = !self.inline() && w >= cells::cols(512.0);
        let cgap = cells::cols(20.0);
        let colw = if two { (w - cgap) / 2 } else { w };
        let mut next = y;
        let mut bottom = y;
        let mut half: Option<(u16, u16)> = None;
        for node in nodes {
            if node.own.is_none()
                && node.widget.is_none()
                && matches!(node.kind, Kind::List | Kind::Records | Kind::Map)
            {
                if let Some((ry, rh)) = half.take() {
                    next = ry + rh + gap;
                }
                bottom = self.lay_block(state, node, x, w, next, out);
                next = bottom + gap;
                continue;
            }
            if node.kind == Kind::Object && node.widget.is_none() && node.own.is_none() {
                if let Some((ry, rh)) = half.take() {
                    next = ry + rh + gap;
                }
                let h = self.object(state, node, x, w, next, out);
                bottom = next + h;
                next = bottom + gap;
                continue;
            }
            if two && node.short() {
                match half.take() {
                    None => {
                        let h = self.field_height(node, colw);
                        out.push(place(PlaceKind::Field, node, x, next, colw, h));
                        half = Some((next, h));
                        bottom = bottom.max(next + h);
                    }
                    Some((ry, rh)) => {
                        let h = self.field_height(node, colw);
                        out.push(place(PlaceKind::Field, node, x + colw + cgap, ry, colw, h));
                        bottom = bottom.max(ry + h.max(rh));
                        next = ry + h.max(rh) + gap;
                    }
                }
                continue;
            }
            if let Some((ry, rh)) = half.take() {
                next = ry + rh + gap;
            }
            let h = self.field_height(node, w);
            out.push(place(PlaceKind::Field, node, x, next, w, h));
            bottom = next + h;
            next = bottom + gap;
        }
        if let Some((ry, rh)) = half {
            bottom = bottom.max(ry + rh);
        }
        bottom
    }

    /// A nested object's place and its fields' places; its rows.
    fn object(&self, state: &SchemaFormState, node: &Node, x: u16, w: u16, y: u16, out: &mut Vec<Place>) -> u16 {
        let k = out.len();
        out.push(place(PlaceKind::Object, node, x, y, w, 0));
        let h = if self.inline() {
            let open = state.open.get(&node.key).copied().unwrap_or(true);
            let body = if open {
                let inner = self.lay(state, &node.children, x + 1, w.saturating_sub(2), y + 1, out);
                inner - (y + 1)
            } else {
                0
            };
            ComponentSection::new(self.look, "").open(open).height(body)
        } else {
            let pad = cells::gap_rows(self.look, 12.0);
            let side = cells::cols(12.0);
            let desc = node
                .description()
                .map_or(0, |d| text::wrap(&d, w.saturating_sub(2) as usize).len() as u16);
            let top = y + 1 + pad + desc;
            let inner = self.lay(
                state,
                &node.children,
                x + 1 + side,
                w.saturating_sub(2 + 2 * side),
                top,
                out,
            );
            inner + pad + 1 - y
        };
        out[k].h = h;
        h
    }

    /// The whole layout at `w` columns from row 0.
    fn places(&self, state: &SchemaFormState, w: u16) -> (Vec<Place>, u16) {
        let (shown, folded) = self.fields(state);
        let mut out = Vec::new();
        // What is wrong with the value as a whole: the banner over the fields.
        let whole = self.shown(state, &self.issues(state), "");
        let top = if whole.is_empty() {
            0
        } else {
            let bh = self.banner_rows(&whole, w);
            out.push(Place {
                kind: PlaceKind::Banner,
                node: None,
                x: 0,
                y: 0,
                w,
                h: bh,
            });
            bh + self.row_gap().max(1)
        };
        let mut h = self.lay(state, &shown, 0, w, top, &mut out);
        if shown.is_empty() {
            h = h.max(top.saturating_sub(self.row_gap().max(1)));
        }
        if !folded.is_empty() {
            let gap = self.row_gap();
            let y = if out.is_empty() { 0 } else { h + gap };
            out.push(Place {
                kind: PlaceKind::More,
                node: None,
                x: 0,
                y,
                w,
                h: 1,
            });
            h = y + 1;
            if self.more_open(state, &folded) {
                h = self.lay(state, &folded, 0, w, h + gap, &mut out);
            }
        }
        (out, h)
    }

    fn more_open(&self, state: &SchemaFormState, folded: &[Node]) -> bool {
        let all = self.issues(state);
        state.more_open || folded.iter().any(|n| self.shown_somewhere(state, &all, n))
    }

    /// The rows it takes at `width` columns, unscrolled.
    pub fn height(&self, state: &SchemaFormState, width: u16) -> u16 {
        self.places(state, self.room(width)).1
    }

    fn room(&self, width: u16) -> u16 {
        if self.marks { width.saturating_sub(2) } else { width }
    }

    /// The stops in order: fields (and the form's issue mark after a control with none of its
    /// own, while an issue shows), section headers (inline) and the fold's button.
    fn stops_of(&self, state: &SchemaFormState, places: &[Place]) -> Vec<StopKey> {
        let all = self.issues(state);
        places
            .iter()
            .flat_map(|p| match (&p.kind, &p.node) {
                (PlaceKind::More, _) => vec![StopKey::More],
                (PlaceKind::Object, Some(n)) if self.inline() => vec![StopKey::Section(n.key.clone())],
                (PlaceKind::Field, Some(n)) if self.form_marks(n) && !self.shown(state, &all, &n.key).is_empty() => {
                    vec![StopKey::Field(n.key.clone()), StopKey::Mark(n.key.clone())]
                }
                (PlaceKind::Field, Some(n)) => vec![StopKey::Field(n.key.clone())],
                _ => Self::block_stops(p),
            })
            .collect()
    }

    /// Whether the form draws the issue mark at the end of `node`'s control, which has none of its
    /// own: a select, a bare number, a switch, the vector, slider and reference widgets.
    fn form_marks(&self, node: &Node) -> bool {
        node.own.is_none()
            && matches!(
                (node.widget, node.kind),
                (Some(SchemaWidget::Vector), _)
                    | (Some(SchemaWidget::Slider), _)
                    | (Some(SchemaWidget::Reference), _)
                    | (None, Kind::Enum)
                    | (None, Kind::Number)
                    | (None, Kind::Boolean)
            )
    }

    // The controls.

    fn text_field(&self, node: &Node, issues: &[Issue]) -> TextField<'a> {
        let mut f = TextField::new(self.look, node.label.clone())
            .issues(issues.iter().cloned())
            .read_only(node.locked)
            .words(self.words.field.clone());
        if let Some(h) = &node.hint {
            f = f.key_hint(h.clone());
        }
        if node.required {
            f = f.required(self.required_mark);
        }
        if let Some(d) = node.description() {
            f = f.help(d);
        }
        if let Some(fb) = self.label_note(node) {
            f = f.fallback(fb);
        }
        if let Some(p) = node
            .at
            .get("examples")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
        {
            f = f.placeholder(p.as_str().map_or_else(|| p.to_string(), String::from));
        }
        match node.kind {
            Kind::LongText | Kind::Json => f = f.multiline(4, 4),
            _ => {}
        }
        if node.bare || (self.inline() && !matches!(node.kind, Kind::LongText | Kind::Json)) {
            f = f.bare(true);
        }
        f
    }

    fn number_field(&self, node: &Node, value: Option<&Value>, issues: &[Issue]) -> NumberField<'a> {
        let mut n = NumberField::new(self.look, node.label.clone(), value.and_then(Value::as_f64))
            .bare(true)
            .integer(node.integer())
            .size(self.size())
            .scrub(self.inline())
            .read_only(node.locked)
            .issues(issues.iter().cloned());
        if let Some(m) = node.num("minimum") {
            n = n.min(m);
        }
        if let Some(m) = node.num("maximum") {
            n = n.max(m);
        }
        if let Some(s) = node.num("multipleOf") {
            n = n.step(s);
        }
        n
    }

    fn select(&self, node: &Node, value: Option<&Value>, focused: bool, invalid: bool) -> (Select<'a>, usize) {
        let unset = unset_choice(&node.at, node.required, &self.words.none, &self.words.use_default);
        let values: Vec<Value> = node
            .at
            .get("enum")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let lead = usize::from(unset.is_some());
        let mut options: Vec<SelectOption> = unset.iter().map(SelectOption::new).collect();
        options.extend(
            values
                .iter()
                .map(|v| SelectOption::new(v.as_str().map_or_else(|| read::literal(v), String::from))),
        );
        let chosen = match value.filter(|v| given(Some(v))) {
            Some(v) => values.iter().position(|e| e == v).map(|k| k + lead),
            None if lead == 1 => Some(0),
            None => None,
        };
        let s = Select::new(self.look, options)
            .value(chosen)
            .placeholder(self.words.choose.clone())
            .focused(focused)
            .read_only(node.locked)
            .invalid(invalid);
        (s, lead)
    }

    fn slider(&self, node: &Node, value: Option<&Value>) -> SliderField<'a> {
        let (min, max) = (node.num("minimum").unwrap_or(0.0), node.num("maximum").unwrap_or(100.0));
        let step = node
            .num("multipleOf")
            .unwrap_or(if node.integer() { 1.0 } else { (max - min) / 100.0 });
        let v = value
            .and_then(Value::as_f64)
            .or_else(|| node.num("default"))
            .unwrap_or(min);
        SliderField::new(self.look, node.label.clone(), v)
            .min(min)
            .max(max)
            .step(step)
            .inline(true)
            .editable(true)
            .size(self.size())
            .disabled(node.locked)
    }

    fn vector(&self, node: &Node, value: Option<&Value>) -> VectorField<'a> {
        let n = vector_length(&node.at, self.schema).unwrap_or(3);
        let mut vals: Vec<f64> = value
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
            .unwrap_or_default();
        vals.resize(n, 0.0);
        VectorField::new(self.look, node.label.clone(), &vals)
            .size(self.size())
            .read_only(node.locked)
    }

    fn color(&self, node: &Node, value: Option<&Value>, issues: &[Issue]) -> ColorField<'a> {
        let mut c = ColorField::new(self.look, node.label.clone(), value.and_then(Value::as_str))
            .issues(issues.iter().cloned())
            .disabled(node.locked)
            .field_words(self.words.field.clone())
            .alpha(check::color_alpha(&node.at))
            .bare(self.inline() || node.bare);
        if node.required {
            c = c.required(self.required_mark);
        }
        if let Some(d) = node.description() {
            c = c.help(d);
        }
        c
    }

    fn reference(&self, node: &Node, value: Option<&Value>, invalid: bool) -> ReferenceField<'a> {
        let id = value.and_then(Value::as_str);
        let found = id.map(|id| {
            self.references
                .iter()
                .chain(self.load.iter().flat_map(|a| a.items.iter()))
                .find(|r| r.id == id)
                .cloned()
                .unwrap_or_else(|| Reference::new(id, id))
        });
        let mut r = ReferenceField::new(self.look, found)
            .options(self.references.clone())
            .label(node.label.clone())
            .size(self.size())
            .disabled(node.locked)
            .invalid(invalid);
        if let Some(kinds) = accept_of(&node.at) {
            r = r.accept(kinds);
        }
        if let Some(answer) = &self.load {
            r = r.load(answer.clone());
        }
        r
    }

    fn reference_event(state: &mut SchemaFormState, node: &Node, ev: ReferenceEvent) -> SchemaFormEvent {
        match ev {
            ReferenceEvent::Ignored => SchemaFormEvent::Ignored,
            ReferenceEvent::ValueChange(r) => Self::set(state, node, r.map(|r| Value::String(r.id))),
            ReferenceEvent::Load { query, more } => SchemaFormEvent::LoadReferences {
                at: node.key.clone(),
                query,
                more,
            },
            _ => SchemaFormEvent::Moved,
        }
    }

    fn json_text(value: Option<&Value>) -> String {
        value.map_or(String::new(), |v| serde_json::to_string(v).unwrap_or_default())
    }

    /// The control's state, made at its first use.
    fn ctl<'s>(&self, state: &'s mut SchemaFormState, node: &Node) -> &'s mut Ctl {
        let value = Self::held(state, node);
        state
            .ctl
            .entry(node.key.clone())
            .or_insert_with(|| match (node.widget, node.kind) {
                _ if node.own.is_some() => Ctl::None,
                (None, Kind::Choices) => Ctl::Choices(0),
                (None, Kind::Scalars) => Ctl::Text(FieldState::new(read::scalar_text(value.as_ref()))),
                (Some(SchemaWidget::Vector), _) => Ctl::Vector(Box::default()),
                (Some(SchemaWidget::Slider), _) => Ctl::Slider(SliderState::new()),
                (Some(SchemaWidget::Color), _) => Ctl::Color(ColorState::new()),
                (Some(SchemaWidget::Reference), _) => Ctl::Reference(ReferenceState::new()),
                (None, Kind::Number) => Ctl::Number(NumberState::new()),
                (None, Kind::Enum) => Ctl::Select(SelectState::default()),
                (None, Kind::Boolean) => Ctl::None,
                (None, Kind::Json) => Ctl::Json(FieldState::new(Self::json_text(value.as_ref()))),
                _ => Ctl::Text(FieldState::new(value.as_ref().and_then(Value::as_str).unwrap_or(""))),
            })
    }

    fn find(&self, state: &SchemaFormState, key: &str) -> Option<Node> {
        fn walk(nodes: &[Node], key: &str) -> Option<Node> {
            nodes.iter().find_map(|n| {
                if n.key == key {
                    Some(n.clone())
                } else {
                    walk(&n.children, key)
                }
            })
        }
        let (a, b) = self.fields(state);
        walk(&a, key).or_else(|| walk(&b, key))
    }

    fn set(state: &mut SchemaFormState, node: &Node, next: Option<Value>) -> SchemaFormEvent {
        if Self::set_held(state, node, next) {
            SchemaFormEvent::Changed
        } else {
            SchemaFormEvent::Moved
        }
    }

    // Focus.

    /// Puts focus on a stop, at its first inner stop, or its last with `back`.
    fn enter(&self, state: &mut SchemaFormState, stop: StopKey, back: bool) {
        state.focus = Some(stop.clone());
        state.mark_open = false;
        match stop {
            StopKey::Tool(..) | StopKey::Mark(_) => {}
            StopKey::Section(k) => {
                let s = state.sections.entry(k).or_default();
                s.focus = SectionFocus::Chevron;
            }
            StopKey::More => {}
            StopKey::Field(k) => {
                let Some(node) = self.find(state, &k) else { return };
                let all = self.issues(state);
                let issues = self.shown(state, &all, &k);
                let value = Self::held(state, &node);
                let text_mark = !issues.is_empty();
                let choices = Self::choice_count(&node, self.schema);
                match self.ctl(state, &node) {
                    Ctl::Text(f) | Ctl::Json(f) => {
                        f.focus = if back && text_mark {
                            FieldFocus::Mark
                        } else {
                            FieldFocus::Control
                        };
                    }
                    Ctl::Number(n) => n.focus = NumberFocus::Input,
                    Ctl::Choices(k) => *k = if back { choices.saturating_sub(1) } else { 0 },
                    Ctl::Select(_) | Ctl::None => {}
                    Ctl::Vector(v) => {
                        let n = vector_length(&node.at, self.schema).unwrap_or(3);
                        v.focus = Some(if back { n - 1 } else { 0 });
                        let k = v.focus.unwrap_or(0);
                        v.axis_mut(k).focus = NumberFocus::Input;
                    }
                    Ctl::Slider(s) => {
                        let stops = self.slider(&node, value.as_ref()).stops();
                        s.focus = if back {
                            stops.last().copied().unwrap_or(SliderFocus::Thumb)
                        } else {
                            stops.first().copied().unwrap_or(SliderFocus::Thumb)
                        };
                        if s.focus == SliderFocus::Box {
                            s.number.focus = NumberFocus::Input;
                        }
                    }
                    Ctl::Color(c) => {
                        let f = self.color(&node, value.as_ref(), &issues);
                        let stops = f.stops(c);
                        c.focus = if back { stops.last() } else { stops.first() }
                            .copied()
                            .unwrap_or(ColorFocus::Input);
                    }
                    Ctl::Reference(r) => {
                        let stops = self.reference(&node, value.as_ref(), false).stops();
                        r.focus = if back { stops.last() } else { stops.first() }
                            .copied()
                            .unwrap_or(ReferenceFocus::Pick);
                    }
                }
            }
        }
    }

    /// Takes focus off the focused stop: a field is left (its issues said from now on).
    fn leave(&self, state: &mut SchemaFormState) {
        let Some(stop) = state.focus.take() else { return };
        state.mark_open = false;
        match stop {
            StopKey::Tool(..) => {}
            StopKey::Mark(k) => {
                state.left.insert(k);
            }
            StopKey::Section(k) => {
                if let Some(s) = state.sections.get_mut(&k) {
                    s.focus = SectionFocus::None;
                }
            }
            StopKey::More => {}
            StopKey::Field(k) => {
                state.left.insert(k.clone());
                let Some(node) = self.find(state, &k) else { return };
                let value = Self::held(state, &node);
                match self.ctl(state, &node) {
                    Ctl::Text(f) | Ctl::Json(f) => {
                        f.focus = FieldFocus::None;
                        f.issue_open = false;
                    }
                    Ctl::Number(n) => {
                        self.number_field(&node, value.as_ref(), &[]).leave(n);
                        n.focus = NumberFocus::None;
                        n.issue_open = false;
                    }
                    Ctl::Select(s) => s.open = false,
                    Ctl::Vector(v) => v.focus = None,
                    Ctl::Slider(s) => s.focus = SliderFocus::None,
                    Ctl::Color(c) => {
                        c.focus = ColorFocus::None;
                        c.open = false;
                    }
                    Ctl::Reference(r) => r.focus = ReferenceFocus::None,
                    Ctl::Choices(_) | Ctl::None => {}
                }
            }
        }
    }

    /// Focus on the first stop (or the last with `back`), as Tab into the form does.
    pub fn focus(&self, state: &mut SchemaFormState, back: bool) {
        let (places, _) = self.places(state, self.room(state.area.width.max(80)));
        let stops = self.stops_of(state, &places);
        let stop = if back { stops.last() } else { stops.first() };
        if let Some(s) = stop.cloned() {
            self.leave(state);
            self.enter(state, s, back);
        }
    }

    /// Focus on a field by its pointer.
    pub fn focus_field(&self, state: &mut SchemaFormState, at: &str) {
        self.leave(state);
        self.enter(state, StopKey::Field(at.to_string()), false);
    }

    /// Takes focus out of the form: the focused field is left.
    pub fn blur(&self, state: &mut SchemaFormState) {
        self.leave(state);
    }

    /// Tab or Shift+Tab past the focused stop's last inner stop.
    fn step(&self, state: &mut SchemaFormState, back: bool) -> SchemaFormEvent {
        let (places, _) = self.places(state, self.room(state.area.width.max(1)));
        let stops = self.stops_of(state, &places);
        // A mark gone with its issues steps from its field.
        let at = state.focus.as_ref().and_then(|f| {
            stops.iter().position(|s| s == f).or_else(|| match f {
                StopKey::Mark(k) => stops.iter().position(|s| *s == StopKey::Field(k.clone())),
                _ => None,
            })
        });
        let next = match (at, back) {
            (Some(k), false) => stops.get(k + 1),
            (Some(k), true) if k > 0 => stops.get(k - 1),
            _ => None,
        }
        .cloned();
        self.leave(state);
        match next {
            Some(s) => {
                self.enter(state, s, back);
                SchemaFormEvent::Moved
            }
            None => SchemaFormEvent::Ignored,
        }
    }

    // Keys.

    /// Answer a key: the focused control's first, then Tab and Shift+Tab between the fields.
    pub fn handle(&self, state: &mut SchemaFormState, key: KeyPress) -> SchemaFormEvent {
        if key.alt {
            return SchemaFormEvent::Ignored;
        }
        let ev = match state.focus.clone() {
            None => SchemaFormEvent::Ignored,
            Some(StopKey::More) => {
                if key.is_press() {
                    let (_, folded) = self.fields(state);
                    state.more_open = !self.more_open(state, &folded);
                    SchemaFormEvent::Moved
                } else {
                    SchemaFormEvent::Ignored
                }
            }
            Some(StopKey::Section(k)) => self.section_key(state, &k, key),
            Some(StopKey::Tool(k, t)) if key.is_press() => self.tool(state, &k, t),
            Some(StopKey::Tool(..)) => SchemaFormEvent::Ignored,
            Some(StopKey::Mark(k)) => self.mark_key(state, &k, key),
            // The app's own control takes every key but Tab and Shift+Tab.
            Some(StopKey::Field(k)) => match self.find(state, &k) {
                Some(node) if node.own.is_some() => match key.key {
                    Key::Tab | Key::BackTab => SchemaFormEvent::Ignored,
                    _ => SchemaFormEvent::Own(k),
                },
                Some(node) if node.kind == Kind::Choices => self.choices_key(state, &node, key),
                Some(node) => self.field_key(state, &node, key),
                None => SchemaFormEvent::Ignored,
            },
        };
        if ev != SchemaFormEvent::Ignored {
            return ev;
        }
        match key.key {
            Key::Tab if !key.ctrl => self.step(state, false),
            Key::BackTab => self.step(state, true),
            _ => SchemaFormEvent::Ignored,
        }
    }

    /// A key on the form's issue mark: Enter or Space opens its popover, or closes it; Enter on
    /// the open popover puts in the fix it offers; Escape closes it.
    fn mark_key(&self, state: &mut SchemaFormState, k: &str, key: KeyPress) -> SchemaFormEvent {
        if key.ctrl {
            return SchemaFormEvent::Ignored;
        }
        match key.key {
            Key::Escape if state.mark_open => {
                state.mark_open = false;
                SchemaFormEvent::Moved
            }
            Key::Enter if state.mark_open => {
                state.mark_open = false;
                let fix = self.issues(state).into_iter().find(|i| i.at == k).and_then(|i| i.fix);
                match (fix, self.find(state, k)) {
                    // The fix put in, the mark goes: focus back on the control.
                    (Some(fix), Some(node)) => {
                        let ev = Self::set(state, &node, Some(fix));
                        self.leave(state);
                        self.enter(state, StopKey::Field(k.to_string()), false);
                        ev
                    }
                    _ => SchemaFormEvent::Moved,
                }
            }
            Key::Enter | Key::Char(' ') => {
                state.mark_open = !state.mark_open;
                SchemaFormEvent::Moved
            }
            _ => SchemaFormEvent::Ignored,
        }
    }

    fn section_key(&self, state: &mut SchemaFormState, k: &str, key: KeyPress) -> SchemaFormEvent {
        let Some(node) = self.find(state, k) else {
            return SchemaFormEvent::Ignored;
        };
        let open = state.open.get(k).copied().unwrap_or(true);
        let section = ComponentSection::new(self.look, node.label.clone()).open(open);
        let s = state.sections.entry(k.to_string()).or_default();
        match section.handle(s, key) {
            SectionEvent::Ignored => SchemaFormEvent::Ignored,
            SectionEvent::OpenChange(o) => {
                state.open.insert(k.to_string(), o);
                SchemaFormEvent::Moved
            }
            _ => SchemaFormEvent::Moved,
        }
    }

    fn field_key(&self, state: &mut SchemaFormState, node: &Node, key: KeyPress) -> SchemaFormEvent {
        let all = self.issues(state);
        let issues = self.shown(state, &all, &node.key);
        let value = Self::held(state, node);
        let v = value.as_ref();
        let integer = node.integer();
        match (node.widget, node.kind) {
            (Some(SchemaWidget::Vector), _) => {
                let f = self.vector(node, v);
                let Ctl::Vector(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match f.handle(st, key) {
                    VectorEvent::Ignored => SchemaFormEvent::Ignored,
                    VectorEvent::ValueChange(vals) => {
                        let arr = vals.into_iter().map(|n| read::number_value(n, integer)).collect();
                        Self::set(state, node, Some(Value::Array(arr)))
                    }
                    _ => SchemaFormEvent::Moved,
                }
            }
            (Some(SchemaWidget::Slider), _) => {
                let f = self.slider(node, v);
                let Ctl::Slider(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match f.handle(st, key) {
                    SliderEvent::Ignored => SchemaFormEvent::Ignored,
                    SliderEvent::ValueChange(n) => Self::set(state, node, Some(read::number_value(n, integer))),
                    _ => SchemaFormEvent::Moved,
                }
            }
            (Some(SchemaWidget::Color), _) => {
                let f = self.color(node, v, &issues);
                let Ctl::Color(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match f.handle(st, key) {
                    ColorEvent::Ignored => SchemaFormEvent::Ignored,
                    ColorEvent::ValueChange(c) => Self::set(state, node, c.map(Value::String)),
                    _ => SchemaFormEvent::Moved,
                }
            }
            (Some(SchemaWidget::Reference), _) => {
                let f = self.reference(node, v, false);
                let Ctl::Reference(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                let ev = f.handle(st, key);
                Self::reference_event(state, node, ev)
            }
            (None, Kind::Number) => {
                let f = self.number_field(node, v, &issues);
                let Ctl::Number(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                // Enter on the open mark puts in the bound the schema's issue names.
                if st.issue_open && key.is(Key::Enter) {
                    st.issue_open = false;
                    let fix = all.iter().find(|i| i.at == node.key).and_then(|i| i.fix.clone());
                    return match fix {
                        Some(fix) => Self::set(state, node, Some(fix)),
                        None => SchemaFormEvent::Moved,
                    };
                }
                match f.handle(st, key) {
                    NumberEvent::Ignored => SchemaFormEvent::Ignored,
                    NumberEvent::ValueChange(n) => Self::set(state, node, n.map(|n| read::number_value(n, integer))),
                    _ => SchemaFormEvent::Moved,
                }
            }
            (None, Kind::Enum) => {
                let (s, lead) = self.select(node, v, true, false);
                let values: Vec<Value> = node
                    .at
                    .get("enum")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let Ctl::Select(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match s.handle(st, key) {
                    SelectEvent::Ignored => SchemaFormEvent::Ignored,
                    SelectEvent::ValueChange(k) => {
                        state.left.insert(node.key.clone());
                        let next = if k < lead { None } else { values.get(k - lead).cloned() };
                        Self::set(state, node, next)
                    }
                    _ => SchemaFormEvent::Moved,
                }
            }
            (None, Kind::Boolean) => {
                let on = v
                    .and_then(Value::as_bool)
                    .unwrap_or_else(|| node.at.get("default") == Some(&Value::Bool(true)));
                let sw = Switch::new(self.look, on, node.label.clone()).disabled(node.locked);
                if sw.turns(key) {
                    state.left.insert(node.key.clone());
                    Self::set(state, node, Some(Value::Bool(!on)))
                } else {
                    SchemaFormEvent::Ignored
                }
            }
            (None, Kind::Json) => {
                let f = self.text_field(node, &issues);
                let Ctl::Json(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                let ev = Self::text_key(&f, st, key, !issues.is_empty());
                if ev != FieldEvent::Edited {
                    return Self::said(ev);
                }
                let typed = st.value().to_string();
                if typed.trim().is_empty() {
                    return Self::set(state, node, None);
                }
                match serde_json::from_str::<Value>(&typed) {
                    Ok(parsed) => Self::set(state, node, Some(parsed)),
                    Err(_) => SchemaFormEvent::Moved,
                }
            }
            _ => {
                let f = self.text_field(node, &issues);
                let Ctl::Text(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                let ev = Self::text_key(&f, st, key, !issues.is_empty());
                if ev != FieldEvent::Edited {
                    return Self::said(ev);
                }
                let typed = st.value().to_string();
                let next = match (node.kind, &node.sink) {
                    (Kind::Scalars, _) => {
                        let kinds = read::scalar_union(&node.at, self.schema).unwrap_or_default();
                        read::read_scalar(&typed, &kinds)
                    }
                    // A list's text item and a map's key keep what is typed, empty too.
                    (_, Sink::MapKey(_)) => Some(Value::String(typed)),
                    _ if node.item.is_some()
                        && node.bare
                        && node.parent.is_some()
                        && matches!(node.sink, Sink::Path) =>
                    {
                        Some(Value::String(typed))
                    }
                    _ => (!typed.is_empty()).then_some(Value::String(typed)),
                };
                Self::set(state, node, next)
            }
        }
    }

    /// A key in a text field: its control and mark as two stops.
    fn text_key(f: &TextField, st: &mut FieldState, key: KeyPress, mark: bool) -> FieldEvent {
        match key.key {
            Key::Tab if !key.ctrl && st.focus == FieldFocus::Control && mark => {
                st.focus = FieldFocus::Mark;
                FieldEvent::Moved
            }
            Key::BackTab if st.focus == FieldFocus::Mark => {
                st.focus = FieldFocus::Control;
                st.issue_open = false;
                FieldEvent::Moved
            }
            Key::Tab | Key::BackTab => FieldEvent::Ignored,
            _ => st.handle(f, key),
        }
    }

    fn said(ev: FieldEvent) -> SchemaFormEvent {
        match ev {
            FieldEvent::Ignored | FieldEvent::Enter | FieldEvent::Escape => SchemaFormEvent::Ignored,
            FieldEvent::Edited => SchemaFormEvent::Changed,
            _ => SchemaFormEvent::Moved,
        }
    }

    // The pointer.

    /// A pointer event on a form drawn at `area`, its overlays in `window`.
    pub fn pointer(&self, state: &mut SchemaFormState, window: Rect, p: Pointer) -> SchemaFormEvent {
        let area = state.area;
        match p.kind {
            PointerKind::ScrollUp | PointerKind::ScrollDown if area.contains(p.at) => {
                let (_, h) = self.places(state, self.room(area.width));
                let most = h.saturating_sub(area.height);
                let before = state.scroll;
                state.scroll = if p.kind == PointerKind::ScrollUp {
                    state.scroll.saturating_sub(3)
                } else {
                    (state.scroll + 3).min(most)
                };
                return if before == state.scroll {
                    SchemaFormEvent::Ignored
                } else {
                    SchemaFormEvent::Moved
                };
            }
            _ => {}
        }
        if p.kind == PointerKind::Press
            && let Some((k, _)) = state.marks_at.iter().find(|(_, r)| r.contains(p.at)).cloned()
        {
            self.focus_field(state, &k);
            self.reveal(state, &k);
            return SchemaFormEvent::Moved;
        }
        // A press on the form's issue mark: focus on it, its popover opened or closed; elsewhere
        // it closes an open one.
        if p.kind == PointerKind::Press {
            if let Some(k) = state
                .mark_at
                .iter()
                .find(|(_, r)| r.contains(p.at))
                .map(|(k, _)| k.clone())
            {
                let stop = StopKey::Mark(k);
                if state.focus.as_ref() == Some(&stop) {
                    state.mark_open = !state.mark_open;
                } else {
                    self.leave(state);
                    self.enter(state, stop, false);
                    state.mark_open = true;
                }
                return SchemaFormEvent::Moved;
            }
            state.mark_open = false;
        }
        // An open list or picker of the focused field takes the pointer first; else the stop under it.
        let under = state
            .drawn
            .iter()
            .find(|(_, r)| r.is_some_and(|r| r.contains(p.at)))
            .map(|(s, _)| s.clone());
        let target = match (&state.focus, &under) {
            (Some(f), _) if self.has_open_overlay(state) => Some(f.clone()),
            (_, Some(u)) => Some(u.clone()),
            _ => None,
        };
        let Some(target) = target else {
            return SchemaFormEvent::Ignored;
        };
        if p.kind == PointerKind::Press && state.focus.as_ref() != Some(&target) {
            self.leave(state);
            self.enter(state, target.clone(), false);
        }
        let rect = state
            .drawn
            .iter()
            .find(|(s, _)| *s == target)
            .and_then(|(_, r)| *r)
            .unwrap_or_default();
        match target {
            StopKey::More if p.kind == PointerKind::Press => {
                let (_, folded) = self.fields(state);
                state.more_open = !self.more_open(state, &folded);
                SchemaFormEvent::Moved
            }
            StopKey::More => SchemaFormEvent::Ignored,
            StopKey::Section(k) => {
                let Some(node) = self.find(state, &k) else {
                    return SchemaFormEvent::Ignored;
                };
                let open = state.open.get(&k).copied().unwrap_or(true);
                let section = ComponentSection::new(self.look, node.label.clone()).open(open);
                let s = state.sections.entry(k.clone()).or_default();
                match section.pointer(s, window, p) {
                    SectionEvent::OpenChange(o) => {
                        state.open.insert(k, o);
                        SchemaFormEvent::Moved
                    }
                    SectionEvent::Ignored => SchemaFormEvent::Ignored,
                    _ => SchemaFormEvent::Moved,
                }
            }
            StopKey::Tool(k, t) if p.kind == PointerKind::Press => self.tool(state, &k, t),
            StopKey::Tool(..) | StopKey::Mark(_) => SchemaFormEvent::Ignored,
            StopKey::Field(k) => match self.find(state, &k) {
                Some(node) if node.own.is_some() && p.kind == PointerKind::Press => SchemaFormEvent::Own(k),
                Some(node) if node.own.is_some() => SchemaFormEvent::Ignored,
                Some(node) if node.kind == Kind::Choices => self.choices_pointer(state, &node, rect, p),
                Some(node) => self.field_pointer(state, &node, window, rect, p),
                None => SchemaFormEvent::Ignored,
            },
        }
    }

    fn has_open_overlay(&self, state: &SchemaFormState) -> bool {
        let Some(StopKey::Field(k)) = &state.focus else {
            return false;
        };
        match state.ctl.get(k) {
            Some(Ctl::Select(s)) => s.open,
            Some(Ctl::Color(c)) => c.open,
            Some(Ctl::Reference(r)) => r.is_open(),
            _ => false,
        }
    }

    fn field_pointer(
        &self,
        state: &mut SchemaFormState,
        node: &Node,
        window: Rect,
        rect: Rect,
        p: Pointer,
    ) -> SchemaFormEvent {
        let value = Self::held(state, node);
        let v = value.as_ref();
        let integer = node.integer();
        let all = self.issues(state);
        let issues = self.shown(state, &all, &node.key);
        let anchor = state.anchors.get(&node.key).copied().unwrap_or(rect);
        match (node.widget, node.kind) {
            (Some(SchemaWidget::Vector), _) => {
                let f = self.vector(node, v);
                let Ctl::Vector(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match f.pointer(st, p) {
                    VectorEvent::ValueChange(vals) => {
                        let arr = vals.into_iter().map(|n| read::number_value(n, integer)).collect();
                        Self::set(state, node, Some(Value::Array(arr)))
                    }
                    VectorEvent::Ignored => SchemaFormEvent::Ignored,
                    _ => SchemaFormEvent::Moved,
                }
            }
            (Some(SchemaWidget::Slider), _) => {
                let f = self.slider(node, v);
                let Ctl::Slider(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match f.pointer(st, p) {
                    SliderEvent::ValueChange(n) => Self::set(state, node, Some(read::number_value(n, integer))),
                    SliderEvent::Ignored => SchemaFormEvent::Ignored,
                    _ => SchemaFormEvent::Moved,
                }
            }
            (Some(SchemaWidget::Color), _) => {
                let f = self.color(node, v, &issues);
                let Ctl::Color(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match f.pointer(st, window, p) {
                    ColorEvent::ValueChange(c) => Self::set(state, node, c.map(Value::String)),
                    ColorEvent::Ignored => SchemaFormEvent::Ignored,
                    _ => SchemaFormEvent::Moved,
                }
            }
            (Some(SchemaWidget::Reference), _) => {
                let f = self.reference(node, v, false);
                let Ctl::Reference(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                let ev = f.pointer(st, window, p);
                Self::reference_event(state, node, ev)
            }
            (None, Kind::Number) => {
                let f = self.number_field(node, v, &issues);
                let Ctl::Number(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match f.pointer(st, p) {
                    NumberEvent::ValueChange(n) => Self::set(state, node, n.map(|n| read::number_value(n, integer))),
                    NumberEvent::Ignored => SchemaFormEvent::Ignored,
                    _ => SchemaFormEvent::Moved,
                }
            }
            (None, Kind::Enum) => {
                let (s, lead) = self.select(node, v, true, false);
                let values: Vec<Value> = node
                    .at
                    .get("enum")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let Ctl::Select(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                match s.pointer(st, window, anchor, p) {
                    SelectEvent::ValueChange(k) => {
                        state.left.insert(node.key.clone());
                        let next = if k < lead { None } else { values.get(k - lead).cloned() };
                        Self::set(state, node, next)
                    }
                    SelectEvent::Ignored => SchemaFormEvent::Ignored,
                    _ => SchemaFormEvent::Moved,
                }
            }
            (None, Kind::Boolean) if p.kind == PointerKind::Press => {
                let on = v
                    .and_then(Value::as_bool)
                    .unwrap_or_else(|| node.at.get("default") == Some(&Value::Bool(true)));
                if node.locked {
                    return SchemaFormEvent::Moved;
                }
                state.left.insert(node.key.clone());
                Self::set(state, node, Some(Value::Bool(!on)))
            }
            _ if p.kind == PointerKind::Press => SchemaFormEvent::Moved,
            _ => SchemaFormEvent::Ignored,
        }
    }

    /// Text pasted into the focused field.
    pub fn paste(&self, state: &mut SchemaFormState, text: &str) -> SchemaFormEvent {
        if let Some(StopKey::Field(k)) = &state.focus
            && self.find(state, k).is_some_and(|n| n.own.is_some())
        {
            return SchemaFormEvent::Own(k.clone());
        }
        let mut ev = SchemaFormEvent::Ignored;
        for c in text.chars().filter(|c| !c.is_control()) {
            let e = self.handle(state, KeyPress::new(Key::Char(c)));
            // The last search asked for is the one the app answers.
            if e == SchemaFormEvent::Changed
                || ev == SchemaFormEvent::Ignored
                || (ev != SchemaFormEvent::Changed && matches!(e, SchemaFormEvent::LoadReferences { .. }))
            {
                ev = e;
            }
        }
        ev
    }

    /// Scrolls so the field at `at` is in view.
    fn reveal(&self, state: &mut SchemaFormState, at: &str) {
        let (places, _) = self.places(state, self.room(state.area.width));
        if let Some(p) = places.iter().find(|p| p.node.as_ref().is_some_and(|n| n.key == at)) {
            let h = state.area.height.max(1);
            if p.y < state.scroll {
                state.scroll = p.y;
            } else if p.y + p.h.min(h) > state.scroll + h {
                state.scroll = p.y + p.h.min(h) - h;
            }
        }
    }

    /// What the status line says: the focused control's words, else its field's description; with
    /// nothing focused, the banner's.
    pub fn tip(&self, state: &SchemaFormState) -> Option<Tip> {
        let plain = |words: String| Tip { words, shortcut: None };
        let Some(focus) = state.focus.as_ref() else {
            // Nothing has focus: the banner's words whole, which its row may cut.
            let whole = self.shown(state, &self.issues(state), "");
            let said: Vec<String> = whole
                .iter()
                .map(|i| match &i.detail {
                    Some(d) => format!("{}. {d}", i.text),
                    None => i.text.clone(),
                })
                .collect();
            return (!said.is_empty()).then(|| plain(said.join(" ")));
        };
        match focus {
            StopKey::More => None,
            StopKey::Tool(k, t) => self.tool_tip(state, k, *t),
            // The mark's name: every issue it marks, each after its tone's word.
            StopKey::Mark(k) => {
                let node = self.find(state, k)?;
                let issues = self.shown(state, &self.issues(state), k);
                self.frame(&node).said(&issues).map(plain)
            }
            StopKey::Section(k) => {
                let node = self.find(state, k)?;
                let section = ComponentSection::new(self.look, node.label.clone());
                section.tip(state.sections.get(k)?)
            }
            StopKey::Field(k) => {
                let node = self.find(state, k)?;
                let all = self.issues(state);
                let issues = self.shown(state, &all, k);
                let value = Self::held(state, &node);
                let value = value.as_ref();
                let frame = self.frame(&node);
                let said = frame.said(&issues);
                let own = match (state.ctl.get(k), node.widget, node.kind) {
                    (Some(Ctl::Vector(s)), Some(SchemaWidget::Vector), _) => self.vector(&node, value).tip(s),
                    (Some(Ctl::Slider(s)), Some(SchemaWidget::Slider), _) => self.slider(&node, value).tip(s),
                    (Some(Ctl::Reference(s)), Some(SchemaWidget::Reference), _) => {
                        self.reference(&node, value, false).tip(s)
                    }
                    (Some(Ctl::Color(s)), Some(SchemaWidget::Color), _) => {
                        self.color(&node, value, &issues).tip(s).map(plain)
                    }
                    (Some(Ctl::Number(s)), None, Kind::Number) => self.number_field(&node, value, &issues).tip(s),
                    (_, None, Kind::Choices) => self.choices_tip(state, &node),
                    _ => None,
                };
                own.or_else(|| said.map(plain))
                    .or_else(|| node.description().map(|d| plain(format!("{}: {d}", node.label))))
                    // A list's item and a map's boxes have no label row: their names are said.
                    .or_else(|| node.bare.then(|| plain(node.label.clone())))
            }
        }
    }

    // Drawing.

    /// The form's issue mark at `at` for the field `key`, in its worst tone, kept for the pointer
    /// and the popover: with focus, the focus ring's bars beside it (reverse video without color).
    fn draw_mark(&self, buf: &mut Buffer, state: &mut SchemaFormState, key: &str, at: Position, worst: Option<Tone>) {
        let look = self.look;
        let (g, ink) = match worst {
            Some(Tone::Warning) => (look.glyphs().issue_warning, "warning-ink"),
            _ => (look.glyphs().issue_critical, "critical-ink"),
        };
        if !buf.area.contains(at) {
            return;
        }
        let focused = state.focus.as_ref() == Some(&StopKey::Mark(key.to_string()));
        let mut style = Style::new().fg(look.token(ink)).add_modifier(Modifier::BOLD);
        if focused && look.depth() == crate::look::Depth::None {
            style = style.add_modifier(Modifier::REVERSED);
        }
        buf.set_string(at.x, at.y, g, style);
        if focused && look.depth() != crate::look::Depth::None {
            let glyphs = look.glyphs();
            let ring = Style::new().fg(look.token("ring"));
            if at.x > buf.area.x {
                buf[(at.x - 1, at.y)].set_symbol(glyphs.ring_start).set_style(ring);
            }
            if at.x + 1 < buf.area.right() {
                buf[(at.x + 1, at.y)].set_symbol(glyphs.ring_end).set_style(ring);
            }
        }
        state.mark_at.insert(key.to_string(), Rect::new(at.x, at.y, 1, 1));
    }

    fn draw_field(
        &self,
        buf: &mut Buffer,
        node: &Node,
        r: Rect,
        state: &mut SchemaFormState,
        all: &[SchemaIssue],
    ) -> Rect {
        let look = self.look;
        let mut issues = self.shown(state, all, &node.key);
        if let Some(own) = &node.own {
            self.draw_own(buf, node, own, r, state, &issues);
            return Rect { height: 1, ..r };
        }
        if node.kind == Kind::Choices && node.widget.is_none() {
            self.draw_choices(buf, node, r, state, &issues);
            return Rect { height: 1, ..r };
        }
        // A map's key given twice: its box in the critical edge while the map's issue shows.
        if let Sink::MapKey(at) = &node.sink
            && let Some(map) = state.maps.get(&at.map)
            && let Some(k) = node.item
            && blocks::repeated_keys(&map.rows).contains(&k)
            && !self.shown(state, all, &at.map).is_empty()
        {
            issues.push(Issue::critical(self.words.issues.repeated_key.clone()));
        }
        let focused = state.focus.as_ref() == Some(&StopKey::Field(node.key.clone()));
        let value = Self::held(state, node);
        let v = value.as_ref();
        let worst = Frame::worst_of(&issues);
        let invalid = worst == Some(Tone::Critical);
        // The control's row: inline, after the row's label; in the grid, under the frame's head.
        let inline_block = self.inline() && matches!(node.kind, Kind::Json | Kind::LongText) && node.widget.is_none();
        let (mut ctl_area, head) = if node.bare {
            (r, None)
        } else if self.inline() && !inline_block {
            let group = PropertyGroup::new(look);
            let mut row = group
                .row(node.label.clone())
                .required(node.required)
                .code(node.mono)
                .scrub(node.kind == Kind::Number && node.widget.is_none());
            if let Some(d) = node.description() {
                row = row.hint(d);
            }
            row.render(Rect { height: 1, ..r }, buf);
            if let Ctl::Number(n) = self.ctl(state, node) {
                n.handle(Some(row.label_area(r)));
            }
            (row.control_area(r), None)
        } else {
            (r, Some(self.frame(node)))
        };
        let own_frame = matches!(node.widget, Some(SchemaWidget::Color))
            || (node.widget.is_none()
                && matches!(
                    node.kind,
                    Kind::Text | Kind::LongText | Kind::Json | Kind::Boolean | Kind::Scalars
                ));
        if let (Some(f), false) = (&head, own_frame) {
            let y = f.draw_head(buf, r);
            ctl_area = Rect::new(r.x, y, r.width, r.bottom().saturating_sub(y));
        }
        // A control with no mark of its own keeps two columns for one.
        let marked_here = worst.is_some()
            && matches!(
                (node.widget, node.kind),
                (Some(SchemaWidget::Vector), _)
                    | (Some(SchemaWidget::Slider), _)
                    | (Some(SchemaWidget::Reference), _)
                    | (None, Kind::Enum)
                    | (None, Kind::Number)
            );
        if marked_here {
            let mx = ctl_area.right().saturating_sub(1);
            self.draw_mark(buf, state, &node.key, Position::new(mx, ctl_area.y), worst);
            ctl_area.width = ctl_area.width.saturating_sub(2);
        }
        let mut anchor = Rect { height: 1, ..ctl_area };
        let mut cursor = None;
        let control_rows: u16;
        match (node.widget, node.kind) {
            (Some(SchemaWidget::Vector), _) => {
                let f = self.vector(node, v);
                let Ctl::Vector(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                control_rows = f.height(ctl_area.width);
                f.render(ctl_area, buf, st);
            }
            (Some(SchemaWidget::Slider), _) => {
                let f = self.slider(node, v);
                let Ctl::Slider(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                control_rows = 1;
                f.render(Rect { height: 1, ..ctl_area }, buf, st);
                cursor = st.number.cursor_position();
            }
            (Some(SchemaWidget::Color), _) => {
                let f = self.color(node, v, &issues);
                let Ctl::Color(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                let h = f.height(ctl_area.width);
                f.render(
                    Rect {
                        height: h.min(ctl_area.height),
                        ..ctl_area
                    },
                    buf,
                    st,
                );
                anchor = st.control_area().unwrap_or(anchor);
                cursor = st.cursor_position();
                control_rows = 0;
            }
            (Some(SchemaWidget::Reference), _) => {
                let f = self.reference(node, v, invalid);
                let Ctl::Reference(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                control_rows = 1;
                f.render(Rect { height: 1, ..ctl_area }, buf, st);
                cursor = st.cursor_position();
            }
            (None, Kind::Number) => {
                let f = self.number_field(node, v, &issues);
                let Ctl::Number(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                // What is typed and does not read is the field's own issue, said once it is left.
                if let Some(own) = f
                    .own_issue(st)
                    .filter(|_| f.read(st.typed().unwrap_or("")).is_none() && st.typed().is_some())
                    && state.left.contains(&node.key)
                {
                    issues.push(own);
                }
                let f = self.number_field(node, v, &issues);
                let Ctl::Number(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                control_rows = 1;
                f.render(Rect { height: 1, ..ctl_area }, buf, st);
                cursor = st.cursor_position();
            }
            (None, Kind::Enum) => {
                let (s, _) = self.select(node, v, focused, invalid);
                let Ctl::Select(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                control_rows = 1;
                s.render_trigger(Rect { height: 1, ..ctl_area }, buf, st);
            }
            (None, Kind::Boolean) => {
                let on = v
                    .and_then(Value::as_bool)
                    .unwrap_or_else(|| node.at.get("default") == Some(&Value::Bool(true)));
                if self.inline() || node.bare {
                    let sw = Switch::new(look, on, node.label.clone())
                        .focused(focused)
                        .disabled(node.locked);
                    // A column in, so the ring before it has its cell.
                    let at = Rect::new(ctl_area.x + 1, ctl_area.y, sw.width(), 1);
                    sw.render(at, buf);
                    if worst.is_some() {
                        let at = Position::new(ctl_area.right().saturating_sub(1), ctl_area.y);
                        self.draw_mark(buf, state, &node.key, at, worst);
                    }
                } else {
                    let mut sf = SwitchField::new(look, on, node.label.clone())
                        .focused(focused)
                        .disabled(node.locked)
                        .issues(issues.clone());
                    if v.is_none() && node.at.get("default").is_some_and(Value::is_boolean) {
                        sf = sf.note(self.words.default.clone());
                    }
                    if let Some(d) = node.description() {
                        sf = sf.explain(d);
                    }
                    sf.render(Rect { height: 1, ..r }, buf);
                    // The switch field's mark, two columns from its end: the form's stop.
                    if worst.is_some() {
                        let at = Position::new(r.right().saturating_sub(2), r.y);
                        self.draw_mark(buf, state, &node.key, at, worst);
                    }
                }
                control_rows = 0;
            }
            (None, Kind::Json) => {
                let st_value = Self::json_text(v);
                let f = self.text_field(node, &issues);
                let Ctl::Json(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                if st.focus == FieldFocus::None && serde_json::from_str::<Value>(st.value()).ok().as_ref() != v {
                    st.set_value(st_value);
                }
                let bad = !st.value().trim().is_empty() && serde_json::from_str::<Value>(st.value()).is_err();
                let f = if bad {
                    f.issues([Issue::critical(self.words.not_json.clone())])
                } else {
                    f
                };
                f.render(r, buf, st);
                cursor = st.cursor_position();
                control_rows = 0;
            }
            _ => {
                let f = self.text_field(node, &issues);
                let Ctl::Text(st) = self.ctl(state, node) else {
                    unreachable!()
                };
                let held = read::scalar_text(v);
                if st.focus == FieldFocus::None && st.value() != held {
                    st.set_value(held);
                }
                let at = if node.bare || (self.inline() && !inline_block) {
                    Rect { height: 1, ..ctl_area }
                } else {
                    r
                };
                f.render(at, buf, st);
                cursor = st.cursor_position();
                control_rows = 0;
            }
        }
        if focused && cursor.is_some() {
            state.cursor_at = cursor;
        }
        // The frame's foot under a control it framed.
        if let (Some(f), false) = (&head, own_frame) {
            let fy = f.draw_foot(buf, r, ctl_area.y + control_rows);
            if let Some(fb) = self.label_note(node) {
                let mut g = f.clone();
                g.help = Some(fb);
                g.draw_foot(buf, r, fy);
            }
        }
        state.anchors.insert(node.key.clone(), anchor);
        anchor
    }

    fn draw_object(&self, buf: &mut Buffer, node: &Node, r: Rect, state: &mut SchemaFormState, cut: bool) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        if self.inline() {
            let open = state.open.get(&node.key).copied().unwrap_or(true);
            let section = ComponentSection::new(look, node.label.clone()).open(open);
            if !cut {
                let s = state.sections.entry(node.key.clone()).or_default();
                section.render(r, buf, s);
            }
            return;
        }
        let edge = look
            .paint("schema-form.base.rest.section", "edge")
            .unwrap_or_else(|| look.color("border"));
        let bx = look.box_glyphs("radius-surface");
        let style = Style::new().fg(t(edge));
        let (top, bottom) = (r.y, r.bottom().saturating_sub(1));
        for x in r.left()..r.right() {
            let (a, b) = if x == r.left() {
                (bx.top_start, bx.bottom_start)
            } else if x + 1 == r.right() {
                (bx.top_end, bx.bottom_end)
            } else {
                (bx.across, bx.across)
            };
            if !cut {
                buf[(x, top)].set_symbol(a).set_style(style);
            }
            buf[(x, bottom)].set_symbol(b).set_style(style);
        }
        for y in top + 1..bottom {
            buf[(r.left(), y)].set_symbol(bx.down).set_style(style);
            buf[(r.right() - 1, y)].set_symbol(bx.down).set_style(style);
        }
        if !cut {
            // The legend: its title in the top edge, a column in with a blank either side.
            let room = r.width.saturating_sub(6) as usize;
            let label_ink = look
                .paint("schema-form.base.rest.label", "ink")
                .unwrap_or_else(|| look.color("foreground"));
            let title = text::truncate(&node.label, room, look.glyphs().ellipsis);
            let mut x = r.x + 2;
            buf.set_string(x, top, " ", Style::new());
            x += 1;
            buf.set_stringn(x, top, &title, room, TextRole::Label.style(look).fg(t(label_ink)));
            x += text::width(&title) as u16;
            if node.required {
                let star = look
                    .paint("text-field.base.rest.requiredStar", "ink")
                    .unwrap_or_else(|| look.color("critical-ink"));
                buf.set_string(x, top, look.glyphs().required, Style::new().fg(t(star)));
                x += 1;
            }
            buf.set_string(x, top, " ", Style::new());
            if let Some(d) = node.description() {
                let help = look
                    .paint("schema-form.base.rest.help", "ink")
                    .unwrap_or_else(|| look.color("muted-foreground"));
                let pad = cells::gap_rows(look, 12.0);
                let w = r.width.saturating_sub(2);
                let inner = Rect::new(
                    r.x + 1 + cells::cols(12.0),
                    top + 1 + pad,
                    w.saturating_sub(2 * cells::cols(12.0)),
                    0,
                );
                for (k, line) in text::wrap(&d, (w as usize).saturating_sub(2 * cells::cols(12.0) as usize))
                    .into_iter()
                    .enumerate()
                {
                    let y = inner.y + k as u16;
                    if y < bottom {
                        buf.set_string(inner.x, y, line, TextRole::Help.style(look).fg(t(help)));
                    }
                }
            }
        }
    }

    /// The open select list, reference list, color picker or issue popover of the focused field:
    /// draw them last, over what lies below.
    pub fn render_overlays(&self, window: Rect, buf: &mut Buffer, state: &mut SchemaFormState) {
        if let Some(StopKey::Mark(k)) = state.focus.clone() {
            if state.mark_open
                && let Some(anchor) = state.mark_at.get(&k).copied()
            {
                let issues = self.shown(state, &self.issues(state), &k);
                if !issues.is_empty() {
                    crate::text_field::IssuePopover::new(self.look, issues, anchor).render(window, buf);
                }
            }
            return;
        }
        let Some(StopKey::Field(k)) = state.focus.clone() else {
            return;
        };
        let Some(node) = self.find(state, &k) else { return };
        let Some(anchor) = state.anchors.get(&k).copied() else {
            return;
        };
        let value = Self::held(state, &node);
        let v = value.as_ref();
        let all = self.issues(state);
        let issues = self.shown(state, &all, &k);
        match (node.widget, node.kind) {
            (Some(SchemaWidget::Reference), _) => {
                let f = self.reference(&node, v, false);
                if let Some(Ctl::Reference(st)) = state.ctl.get_mut(&k) {
                    f.render_list(window, buf, st);
                }
            }
            (Some(SchemaWidget::Color), _) => {
                let f = self.color(&node, v, &issues);
                if let Some(Ctl::Color(st)) = state.ctl.get_mut(&k) {
                    f.place_picker(st, window);
                    if let Some(p) = f.picker(st) {
                        p.render(window, buf);
                    }
                }
            }
            (None, Kind::Enum) => {
                let (s, _) = self.select(&node, v, true, false);
                if let Some(Ctl::Select(st)) = state.ctl.get(&k) {
                    s.render_list(window, anchor, buf, st);
                }
            }
            (None, Kind::Number) => {
                let f = self.number_field(&node, v, &issues);
                if let Some(Ctl::Number(st)) = state.ctl.get(&k)
                    && let Some(p) = f.popover(st)
                {
                    p.render(window, buf);
                }
            }
            (None, _) => {
                let f = self.text_field(&node, &issues);
                if let Some(Ctl::Text(st) | Ctl::Json(st)) = state.ctl.get(&k)
                    && let Some(p) = f.popover(st)
                {
                    p.render(window, buf);
                }
            }
            _ => {}
        }
    }
}

fn place(kind: PlaceKind, node: &Node, x: u16, y: u16, w: u16, h: u16) -> Place {
    Place {
        kind,
        node: Some(node.clone()),
        x,
        y,
        w,
        h,
    }
}

impl StatefulWidget for &SchemaForm<'_> {
    type State = SchemaFormState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut SchemaFormState) {
        let area = area.intersection(buf.area);
        state.area = area;
        state.drawn.clear();
        state.anchors.clear();
        state.marks_at.clear();
        state.mark_at.clear();
        state.own_at.clear();
        state.cursor_at = None;
        if area.width < 12 || area.height == 0 {
            return;
        }
        if state.set_at_start.is_none() {
            let mut set = HashSet::new();
            let root = field_schema(self.schema, self.schema);
            for n in self.children(state, &root, &Vec::new(), false) {
                if given(value_at(&state.value, &n.path)) {
                    set.insert(n.key.clone());
                }
            }
            state.set_at_start = Some(set);
        }
        let look = self.look;
        let room = self.room(area.width);
        let (places, content) = self.places(state, room);
        // Keep the focused stop in view.
        let most = content.saturating_sub(area.height);
        state.scroll = state.scroll.min(most);
        if let Some(f) = state.focus.clone() {
            let key = match &f {
                StopKey::Field(k) | StopKey::Section(k) | StopKey::Tool(k, _) | StopKey::Mark(k) => Some(k.clone()),
                StopKey::More => None,
            };
            let item = match &f {
                StopKey::Tool(_, Tool::Up(i) | Tool::Down(i) | Tool::Remove(i)) => Some(*i),
                _ => None,
            };
            let at = places.iter().find(|p| match (&p.kind, &p.node, item) {
                (PlaceKind::More, _, _) => key.is_none(),
                (PlaceKind::Tools(i), Some(n), Some(j)) => i == &j && Some(&n.key) == key.as_ref(),
                (PlaceKind::Record(i, _), Some(n), Some(j)) => i == &j && n.parent.as_ref() == key.as_ref(),
                (PlaceKind::Tools(_) | PlaceKind::Record(..), _, _) | (_, _, Some(_)) => false,
                (_, Some(n), None) => Some(&n.key) == key.as_ref(),
                _ => false,
            });
            if let Some(p) = at {
                let h = if matches!(p.kind, PlaceKind::Object | PlaceKind::Records | PlaceKind::Record(..)) {
                    1
                } else {
                    p.h.min(area.height)
                };
                if p.y < state.scroll {
                    state.scroll = p.y;
                } else if p.y + h > state.scroll + area.height {
                    state.scroll = p.y + h - area.height;
                }
            }
        }
        let scroll = state.scroll;
        let all = self.issues(state);
        let stops = self.stops_of(state, &places);
        let mut drawn: HashMap<StopKey, Rect> = HashMap::new();
        // Objects first, so the fields inside them draw over their insides.
        for p in places.iter().filter(|p| matches!(p.kind, PlaceKind::Object)) {
            let node = p.node.as_ref().expect("an object's node");
            let bottom = p.y + p.h;
            if bottom <= scroll || p.y >= scroll + area.height {
                continue;
            }
            let cut = p.y < scroll;
            let y = area.y + p.y.saturating_sub(scroll);
            let r =
                Rect::new(area.x + p.x, y, p.w, (bottom - p.y.max(scroll)).min(area.bottom() - y)).intersection(area);
            self.draw_object(buf, node, r, state, cut);
            if !cut && self.inline() {
                drawn.insert(StopKey::Section(node.key.clone()), Rect { height: 1, ..r });
            }
        }
        // Record groups too, drawn whole off screen and copied in by the rows in view.
        for p in places.iter().filter(|p| matches!(p.kind, PlaceKind::Records)) {
            let node = p.node.as_ref().expect("a record group's node");
            if p.y + p.h <= scroll || p.y >= scroll + area.height {
                continue;
            }
            let heights = self.record_heights(&places, node);
            let issues = self.shown(state, &all, &node.key);
            let full = Rect::new(area.x + p.x, 0, p.w, p.h);
            let dy = area.y as i32 + p.y as i32 - scroll as i32;
            for (stop, r) in self.draw_records(buf, node, heights, full, dy, area, state, issues) {
                drawn.insert(stop, r);
            }
        }
        for p in &places {
            if p.y < scroll || p.y >= scroll + area.height {
                continue;
            }
            let y = area.y + p.y - scroll;
            let r = Rect::new(area.x + p.x, y, p.w, p.h.min(area.bottom() - y));
            match p.kind {
                PlaceKind::Object | PlaceKind::Records | PlaceKind::Record(..) => {}
                PlaceKind::Banner => {
                    let whole = self.shown(state, &all, "");
                    self.draw_banner(buf, r, &whole);
                }
                PlaceKind::Head => {
                    let node = p.node.as_ref().expect("a block's node");
                    let issues = self.shown(state, &all, &node.key);
                    if let Some(add) = self.draw_head(buf, node, r, state, issues) {
                        drawn.insert(StopKey::Tool(node.key.clone(), Tool::Add), add);
                    }
                }
                PlaceKind::Tools(k) => {
                    let node = p.node.as_ref().expect("a block's node");
                    for (stop, br) in self.draw_tools(buf, node, k, r, state) {
                        drawn.insert(stop, br);
                    }
                }
                PlaceKind::Captions => self.draw_captions(buf, r),
                PlaceKind::More => {
                    let (_, folded) = self.fields(state);
                    let open = self.more_open(state, &folded);
                    let words = if open {
                        self.words.fewer.clone()
                    } else {
                        self.words.more.say(folded.len())
                    };
                    let g = look.glyphs();
                    let b = Button::new(look, words)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm)
                        .with_icon(if open { g.chevron_up } else { g.chevron_down }, IconPlace::End)
                        .focused(state.focus == Some(StopKey::More));
                    let br = Rect::new(r.x + 1, r.y, b.width().min(r.width.saturating_sub(1)), 1);
                    b.render(br, buf);
                    drawn.insert(StopKey::More, br);
                }
                PlaceKind::Field => {
                    let node = p.node.as_ref().expect("a field's node");
                    self.draw_field(buf, node, r, state, &all);
                    drawn.insert(StopKey::Field(node.key.clone()), r);
                    if let Some(m) = state.mark_at.get(&node.key) {
                        drawn.insert(StopKey::Mark(node.key.clone()), *m);
                    }
                }
            }
        }
        state.drawn = stops.into_iter().map(|s| (s.clone(), drawn.get(&s).copied())).collect();
        // The marks' strip.
        if self.marks && content > 0 {
            let x = area.right() - 1;
            for p in places
                .iter()
                .filter(|p| matches!(p.kind, PlaceKind::Field | PlaceKind::Head | PlaceKind::Records))
            {
                let node = p.node.as_ref().expect("a field's node");
                let issues = self.shown(state, &all, &node.key);
                let Some(worst) = Frame::worst_of(&issues) else {
                    continue;
                };
                let row = (p.y as u32 * area.height as u32 / content.max(area.height) as u32) as u16;
                let y = area.y + row.min(area.height - 1);
                let (g, ink) = match worst {
                    Tone::Warning => (look.glyphs().issue_warning, "warning-ink"),
                    Tone::Critical => (look.glyphs().issue_critical, "critical-ink"),
                };
                buf.set_string(x, y, g, Style::new().fg(look.token(ink)).add_modifier(Modifier::BOLD));
                state.marks_at.push((node.key.clone(), Rect::new(x, y, 1, 1)));
            }
        }
    }
}
