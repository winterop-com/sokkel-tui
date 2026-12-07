//! Filter bar and filter chip, from sokkel-design `parts/filter-bar` and `parts/filter-chip`.
//!
//! Filters on a listing, each a chip that says what it keeps: the field, how it compares and the
//! value. Fields are text, sets, numbers or dates; the track roster (`parts/track-roster`) holds
//! one in its bar on its set fields.
//!
//! In cells (the parts' `cells` notes, from proposal c31) the bar is one row of pieces a column
//! apart, wrapping as the web's does ([`crate::cells::flow`]): each filter's chip, then Add and
//! Clear all as one piece, so Clear all never starts a row alone. A chip is one row, a pad column
//! at each end with its edge in them, in `filter-chip.<unset|set>.rest.container`'s flat paint:
//! unset (its editor just opened, nothing said yet) the field's ground and edge, the facet in its
//! ink and `chevron-down` a column after it; set, the accent's wash edged in primary at 40 percent
//! laid flat, the facet and the operator in `muted-foreground`, the value in `foreground` cut at
//! 192 px, then the remove `x` a column after it. Its face (the chip but its remove) is washed in
//! `filter-chip.<v>.<hover|open>.face` under the pointer and while its editor is open. Add and
//! Clear all are ghost buttons in `filter-bar.base.<state>.add` and `.clear` (`muted-foreground`
//! at rest): Add is `list-filter`, a column and `Filter` with no filter (the icon left out in
//! ASCII), `plus` alone once there are (its name, Add filter, said in the status line). Focus is
//! the ring beside a chip's or a button's ends, and on a remove the ring beside the `x`.
//!
//! The menus are [`DropdownMenu`]'s, drawn by [`FilterBar::render_menu`] over what the bar stands
//! in. Add opens the fields (30 columns); choosing one adds its filter and opens its editor (38
//! columns) under its chip, or opens the chip already there. An editor is one menu: the field's
//! operators as radio rows where it offers more than one, a separator, then a set's values as check
//! rows with their icons, or a text, number or date field's value as one row of a text field's
//! control (between: From and To with an en dash between; a number's unit after it). A list of
//! more than eight rows (the fields, a set's values) leads with a search row: what is typed narrows
//! it, Space types and Enter picks or ticks; with eight or fewer, Up, Down and a typed letter reach
//! a row. Space or Enter ticks a value or picks an operator with the menu staying open; Enter in a
//! value's field, Escape or Tab closes it, and a filter closed with nothing said goes away.

use crate::cells::{cols, flow};
use crate::chip::{ends, put, ring};
use crate::date_field::Day;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::map_controls::field_control;
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{Item, Popup, PopupKind, PopupRow};
use crate::text::{self, TextRole};
use crate::text_field::{FieldEvent, FieldFocus, FieldState, TextField};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// More rows than this in a list (the fields, a set's values) lead it with a search row
/// (`filter-chip`'s `searchPast`).
pub const SEARCH_PAST: usize = 8;

/// One value a set's filter can take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterOption {
    pub value: String,
    /// Said in the menu and on the chip.
    pub label: String,
    /// A glyph before the label in the menu (a status dot, a track's shape).
    pub icon: Option<String>,
    /// The icon's color, a color token (an affiliation's).
    pub icon_color: Option<String>,
}

impl FilterOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> FilterOption {
        FilterOption {
            value: value.into(),
            label: label.into(),
            icon: None,
            icon_color: None,
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    pub fn icon_color(mut self, token: impl Into<String>) -> Self {
        self.icon_color = Some(token.into());
        self
    }
}

/// What a field holds, which decides the operators it offers and the editor it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterKind {
    Text,
    /// Values ticked from a list.
    #[default]
    Set,
    Number,
    /// A day, kept as `YYYY-MM-DD`.
    Date,
}

impl FilterKind {
    /// The operators it offers, the first the one a new filter starts with.
    pub fn operators(self) -> &'static [FilterOperator] {
        use FilterOperator::*;
        match self {
            FilterKind::Text => &[Contains, Is, IsNot],
            FilterKind::Set => &[OneOf, NoneOf],
            FilterKind::Number => &[Between, AtLeast, AtMost],
            FilterKind::Date => &[Between, After, Before],
        }
    }
}

/// One field a listing filters on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterField {
    pub id: String,
    pub label: String,
    pub kind: FilterKind,
    /// A set's values.
    pub options: Vec<FilterOption>,
    /// The operators offered; empty, the kind's own.
    pub operators: Vec<FilterOperator>,
    /// A number's unit, said after its field and its value.
    pub unit: Option<String>,
    /// A glyph before its label in the fields menu.
    pub icon: Option<String>,
}

impl FilterField {
    /// A set: its values ticked from a list.
    pub fn new(id: impl Into<String>, label: impl Into<String>, options: Vec<FilterOption>) -> FilterField {
        FilterField {
            id: id.into(),
            label: label.into(),
            kind: FilterKind::Set,
            options,
            operators: Vec::new(),
            unit: None,
            icon: None,
        }
    }

    pub fn text(id: impl Into<String>, label: impl Into<String>) -> FilterField {
        FilterField {
            kind: FilterKind::Text,
            ..FilterField::new(id, label, Vec::new())
        }
    }

    pub fn number(id: impl Into<String>, label: impl Into<String>) -> FilterField {
        FilterField {
            kind: FilterKind::Number,
            ..FilterField::new(id, label, Vec::new())
        }
    }

    pub fn date(id: impl Into<String>, label: impl Into<String>) -> FilterField {
        FilterField {
            kind: FilterKind::Date,
            ..FilterField::new(id, label, Vec::new())
        }
    }

    /// A number's unit (`s`).
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The operators it offers, in place of its kind's.
    pub fn operators(mut self, operators: impl IntoIterator<Item = FilterOperator>) -> Self {
        self.operators = operators.into_iter().collect();
        self
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    /// The operators it offers: its own, else its kind's.
    pub fn offered(&self) -> &[FilterOperator] {
        if self.operators.is_empty() {
            self.kind.operators()
        } else {
            &self.operators
        }
    }
}

/// How a filter compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterOperator {
    /// Text: the value is the text (no case).
    Is,
    IsNot,
    /// Text: the value holds the text.
    Contains,
    /// A set: keeps a row holding any of the values.
    #[default]
    OneOf,
    /// A set: keeps a row holding none of them.
    NoneOf,
    /// A number or a date between two ends, either one open, the ends kept.
    Between,
    AtLeast,
    AtMost,
    /// A date after the day, the day left out.
    After,
    Before,
}

/// One filter, on one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub field: String,
    pub operator: FilterOperator,
    /// A set's values chosen; text's one value; a number's or a date's one value, or `between`'s
    /// two ends (either empty for an open end). A number in plain decimals, a date `YYYY-MM-DD`.
    pub values: Vec<String>,
}

fn fold(s: &str) -> String {
    s.trim().to_lowercase()
}

impl Filter {
    /// A filter still without a value, as Add makes it on a set.
    pub fn new(field: impl Into<String>) -> Filter {
        Filter {
            field: field.into(),
            operator: FilterOperator::OneOf,
            values: Vec::new(),
        }
    }

    /// A filter still without a value on `field`, its first operator.
    pub fn on(field: &FilterField) -> Filter {
        Filter {
            field: field.id.clone(),
            operator: field.offered().first().copied().unwrap_or_default(),
            values: Vec::new(),
        }
    }

    pub fn one_of<S: Into<String>>(field: impl Into<String>, values: impl IntoIterator<Item = S>) -> Filter {
        Filter {
            field: field.into(),
            operator: FilterOperator::OneOf,
            values: values.into_iter().map(Into::into).collect(),
        }
    }

    pub fn none_of<S: Into<String>>(field: impl Into<String>, values: impl IntoIterator<Item = S>) -> Filter {
        Filter {
            operator: FilterOperator::NoneOf,
            ..Filter::one_of(field, values)
        }
    }

    /// A filter of any operator on its values.
    pub fn with<S: Into<String>>(
        field: impl Into<String>,
        operator: FilterOperator,
        values: impl IntoIterator<Item = S>,
    ) -> Filter {
        Filter {
            operator,
            ..Filter::one_of(field, values)
        }
    }

    fn first(&self) -> &str {
        self.values.first().map_or("", |s| s.trim())
    }

    fn second(&self) -> &str {
        self.values.get(1).map_or("", |s| s.trim())
    }

    /// Whether it says enough to filter by: a value, one end of a range, or a chosen value.
    pub fn complete(&self) -> bool {
        match self.operator {
            FilterOperator::OneOf | FilterOperator::NoneOf => self.values.iter().any(|v| !v.is_empty()),
            FilterOperator::Between => !self.first().is_empty() || !self.second().is_empty(),
            _ => !self.first().is_empty(),
        }
    }

    /// Whether a row whose text or set field holds `held` is kept, without case. A filter not
    /// complete keeps every row.
    pub fn keeps<'s>(&self, held: impl IntoIterator<Item = &'s str>) -> bool {
        if !self.complete() {
            return true;
        }
        let held: Vec<String> = held.into_iter().map(fold).collect();
        let wanted: Vec<String> = self.values.iter().filter(|v| !v.is_empty()).map(|v| fold(v)).collect();
        let first = wanted.first().cloned().unwrap_or_default();
        match self.operator {
            FilterOperator::Is => held.contains(&first),
            FilterOperator::IsNot => !held.contains(&first),
            FilterOperator::Contains => held.iter().any(|h| h.contains(&first)),
            FilterOperator::OneOf => held.iter().any(|h| wanted.contains(h)),
            FilterOperator::NoneOf => !held.iter().any(|h| wanted.contains(h)),
            _ => true,
        }
    }

    /// Whether a row whose number field holds `value` is kept: a range with its ends included. A
    /// row without one fails a complete filter.
    pub fn keeps_number(&self, value: Option<f64>) -> bool {
        let read = |s: &str| s.parse::<f64>().ok().filter(|n| n.is_finite());
        self.keeps_ordered(value, read)
    }

    /// Whether a row whose date field holds `day` (`YYYY-MM-DD`) is kept: a range with its ends
    /// included, after and before leaving the day itself out.
    pub fn keeps_date(&self, day: Option<&str>) -> bool {
        let read = |s: &str| Day::parse(s.get(..10).unwrap_or(s)).map(|d| d.number() as f64);
        self.keeps_ordered(day.and_then(read), read)
    }

    fn keeps_ordered(&self, own: Option<f64>, read: impl Fn(&str) -> Option<f64>) -> bool {
        if !self.complete() {
            return true;
        }
        let Some(own) = own else { return false };
        let (from, to) = (read(self.first()), read(self.second()));
        match self.operator {
            FilterOperator::Between => from.is_none_or(|f| own >= f) && to.is_none_or(|t| own <= t),
            FilterOperator::AtLeast => from.is_none_or(|f| own >= f),
            FilterOperator::AtMost => from.is_none_or(|f| own <= f),
            FilterOperator::After => from.is_none_or(|f| own > f),
            FilterOperator::Before => from.is_none_or(|f| own < f),
            FilterOperator::Is => from.is_none_or(|f| own == f),
            FilterOperator::IsNot => from.is_none_or(|f| own != f),
            _ => true,
        }
    }

    /// Moved to another operator, keeping what still fits: the chosen values between a set's
    /// operators, the first end between a range and a bound, the text between text operators.
    pub fn with_operator(&self, operator: FilterOperator) -> Filter {
        let mut f = self.clone();
        let range = |o: FilterOperator| o == FilterOperator::Between;
        if range(operator) && !range(self.operator) {
            f.values = vec![self.values.first().cloned().unwrap_or_default(), String::new()];
        } else if !range(operator) && range(self.operator) {
            let kept = self.values.iter().find(|v| !v.trim().is_empty()).cloned();
            f.values = kept.into_iter().collect();
        }
        f.operator = operator;
        f
    }
}

/// The bar's words, with the spec's English defaults (`filterBar.*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterBarWords {
    /// The button that adds the first filter.
    pub add: String,
    /// The same button once filters are set, drawn as an icon.
    pub add_more: String,
    /// The fields menu's search placeholder.
    pub fields: String,
    /// Said in the fields menu when its search matches none.
    pub no_field: String,
    pub clear: String,
    /// A chip's remove button: `{field}` written in.
    pub remove: String,
    /// The bar's name.
    pub label: String,
    pub is: String,
    pub is_not: String,
    pub contains: String,
    pub one_of: String,
    pub none_of: String,
    pub between: String,
    pub at_least: String,
    pub at_most: String,
    pub after: String,
    pub before: String,
    /// The editor's operators, named.
    pub operator: String,
    /// A value's field, named.
    pub value: String,
    /// A range's two fields, their placeholders.
    pub from: String,
    pub to: String,
    /// A date range open at its end or its start, said on the chip: `from Nov 2`, `until Nov 8`.
    pub since: String,
    pub until: String,
    /// A set's values' search placeholder.
    pub search: String,
    /// Said in a set's editor when its search matches none.
    pub empty: String,
    /// Said after the first value when more than two are chosen: `{count}` written in.
    pub more: String,
    /// A range's two ends on the chip: `{from}` and `{to}` written in.
    pub range: String,
    /// The months as a date on a chip says them (`Nov 2`), January first; sokkel-tui's (the web
    /// formats in the locale, no catalog message).
    pub months: [String; 12],
}

impl Default for FilterBarWords {
    fn default() -> FilterBarWords {
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
        .map(String::from);
        FilterBarWords {
            add: "Filter".into(),
            add_more: "Add filter".into(),
            fields: "Filter by".into(),
            no_field: "No field matches.".into(),
            clear: "Clear all".into(),
            remove: "Remove {field}".into(),
            label: "Filters".into(),
            is: "is".into(),
            is_not: "is not".into(),
            contains: "contains".into(),
            one_of: "is any of".into(),
            none_of: "is none of".into(),
            between: "between".into(),
            at_least: "at least".into(),
            at_most: "at most".into(),
            after: "after".into(),
            before: "before".into(),
            operator: "Compare".into(),
            value: "Value".into(),
            from: "From".into(),
            to: "To".into(),
            since: "from".into(),
            until: "until".into(),
            search: "Search".into(),
            empty: "Nothing matches.".into(),
            more: "+{count}".into(),
            range: "{from} \u{2013} {to}".into(),
            months,
        }
    }
}

impl FilterBarWords {
    pub fn remove(&self, field: &str) -> String {
        self.remove.replace("{field}", field)
    }

    pub fn more(&self, count: usize) -> String {
        self.more.replace("{count}", &crate::chat::thousands(count as u64))
    }

    pub fn range(&self, from: &str, to: &str) -> String {
        self.range.replace("{from}", from).replace("{to}", to)
    }

    pub fn operator(&self, op: FilterOperator) -> &str {
        match op {
            FilterOperator::Is => &self.is,
            FilterOperator::IsNot => &self.is_not,
            FilterOperator::Contains => &self.contains,
            FilterOperator::OneOf => &self.one_of,
            FilterOperator::NoneOf => &self.none_of,
            FilterOperator::Between => &self.between,
            FilterOperator::AtLeast => &self.at_least,
            FilterOperator::AtMost => &self.at_most,
            FilterOperator::After => &self.after,
            FilterOperator::Before => &self.before,
        }
    }

    /// A number as English writes it, its thousands set apart, then its unit: `1,200 s`. One that
    /// does not read is said as typed.
    pub fn number(&self, value: &str, unit: Option<&str>) -> String {
        let v = value.trim();
        let said = match v.parse::<f64>() {
            Ok(n) if n.is_finite() => {
                let (int, frac) = v.split_once('.').unwrap_or((v, ""));
                let (sign, digits) = int.strip_prefix('-').map_or(("", int), |d| ("-", d));
                let grouped = digits
                    .parse::<u64>()
                    .map_or_else(|_| digits.to_string(), crate::chat::thousands);
                if frac.is_empty() {
                    format!("{sign}{grouped}")
                } else {
                    format!("{sign}{grouped}.{frac}")
                }
            }
            _ => v.to_string(),
        };
        match unit {
            Some(u) => format!("{said} {u}"),
            None => said,
        }
    }

    /// A day as a chip says it: `Nov 2`. One that does not read is said as typed.
    pub fn date(&self, value: &str) -> String {
        match Day::parse(value) {
            Some(d) => format!("{} {}", self.months[(d.month - 1) as usize], d.day),
            None => value.trim().to_string(),
        }
    }
}

/// One of the bar's stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterStop {
    /// A filter's chip, by its index among the filters: opens its editor.
    Chip(usize),
    /// A set chip's remove button.
    Remove(usize),
    /// Filter, or Add filter: opens the menu of fields.
    Add,
    /// Clear all.
    Clear,
}

/// Which menu is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMenu {
    /// The fields, under the add button.
    Fields,
    /// A filter's editor, under its chip, by its index among the filters.
    Editor(usize),
}

/// What the bar holds between frames: the filters, the stop with focus and the open menu.
#[derive(Debug, Clone, Default)]
pub struct FilterBarState {
    /// The filters, one to a field; one still without a value while its editor is open.
    pub filters: Vec<Filter>,
    pub focus: Option<FilterStop>,
    pub open: Option<FilterMenu>,
    pub menu: MenuState,
    /// The stop under the pointer, where the terminal reports motion.
    pub hover: Option<FilterStop>,
    /// What is typed into the open menu's search row.
    query: String,
    /// An editor's value fields (between: From and To), and which has focus.
    inputs: [FieldState; 2],
    input_at: usize,
    stops_at: Vec<(FilterStop, Rect)>,
    window: Rect,
    cursor_at: Option<Position>,
}

impl FilterBarState {
    pub fn new(filters: Vec<Filter>) -> FilterBarState {
        FilterBarState {
            filters,
            ..FilterBarState::default()
        }
    }

    /// The filters that say something.
    pub fn active(&self) -> impl Iterator<Item = &Filter> {
        self.filters.iter().filter(|f| f.complete())
    }

    /// A stop's cells, from the last frame.
    pub fn area(&self, stop: FilterStop) -> Option<Rect> {
        self.stops_at.iter().find(|(s, _)| *s == stop).map(|(_, r)| *r)
    }

    /// What is typed into the open menu's search.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Where the terminal's cursor goes after the menu is drawn: in its search, or in the value's
    /// field the editor's highlight is on.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }
}

/// What a key or a press did to the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterBarEvent {
    Ignored,
    Moved,
    /// A menu opened or closed.
    Opened,
    Closed,
    /// The filters changed: the listing filters again.
    Changed,
}

/// One piece of the bar as laid out: a chip (it covers its remove too), or Add and Clear all.
#[derive(Debug, Clone, Copy)]
enum Piece {
    Chip(usize),
    Actions,
}

/// What a row of the open menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowAct {
    None,
    /// The search row.
    Search,
    /// A field of the fields menu, by its index.
    Field(usize),
    Operator(FilterOperator),
    /// A set's value, by its index among the field's options.
    Value(usize),
    /// The value's field (or a range's two).
    Input,
}

/// The open menu's rows and what each does.
struct MenuRows {
    rows: Vec<PopupRow>,
    acts: Vec<RowAct>,
    min_width: u16,
}

impl MenuRows {
    fn row_of(&self, act: RowAct) -> Option<usize> {
        self.acts.iter().position(|a| *a == act)
    }

    /// The first row a pick lands on: a field, a value, or the value's field.
    fn first_pick(&self) -> Option<usize> {
        self.acts
            .iter()
            .position(|a| matches!(a, RowAct::Field(_) | RowAct::Value(_) | RowAct::Input))
    }

    fn searching(&self) -> bool {
        self.acts.contains(&RowAct::Search)
    }
}

/// Filters on a listing. Build it each frame from the fields; the filters are in its state.
#[derive(Debug, Clone)]
pub struct FilterBar<'a> {
    look: &'a Look,
    fields: Vec<FilterField>,
    words: FilterBarWords,
    surface: Option<&'a str>,
}

impl<'a> FilterBar<'a> {
    pub fn new(look: &'a Look, fields: Vec<FilterField>) -> FilterBar<'a> {
        FilterBar {
            look,
            fields,
            words: FilterBarWords::default(),
            surface: None,
        }
    }

    pub fn words(mut self, words: FilterBarWords) -> Self {
        self.words = words;
        self
    }

    /// The surface it stands on, other than the page (`card`).
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn fields(&self) -> &[FilterField] {
        &self.fields
    }

    fn field(&self, id: &str) -> Option<&FilterField> {
        self.fields.iter().find(|f| f.id == id)
    }

    /// How a filter is said on its chip, as sokkel-ui's `saidFilter`: the operator (empty for a
    /// whole range), then the value. `None` while it says nothing.
    pub fn said(&self, filter: &Filter) -> Option<(String, String)> {
        let field = self.field(&filter.field)?;
        if !filter.complete() {
            return None;
        }
        let w = &self.words;
        let one = |v: &str| match field.kind {
            FilterKind::Date => w.date(v),
            FilterKind::Number => w.number(v, field.unit.as_deref()),
            _ => v.trim().to_string(),
        };
        match filter.operator {
            FilterOperator::OneOf | FilterOperator::NoneOf => {
                let labels: Vec<&str> = if field.options.is_empty() {
                    filter
                        .values
                        .iter()
                        .map(String::as_str)
                        .filter(|v| !v.is_empty())
                        .collect()
                } else {
                    field
                        .options
                        .iter()
                        .filter(|o| filter.values.contains(&o.value))
                        .map(|o| o.label.as_str())
                        .collect()
                };
                if labels.is_empty() {
                    return None;
                }
                let single = labels.len() == 1;
                let op = match (filter.operator, single) {
                    (FilterOperator::OneOf, true) => &w.is,
                    (FilterOperator::OneOf, false) => &w.one_of,
                    (_, true) => &w.is_not,
                    (_, false) => &w.none_of,
                };
                let value = if labels.len() <= 2 {
                    labels.join(", ")
                } else {
                    format!("{} {}", labels[0], w.more(labels.len() - 1))
                };
                Some((op.clone(), value))
            }
            FilterOperator::Between => {
                let (from, to) = (filter.first(), filter.second());
                let date = field.kind == FilterKind::Date;
                if !from.is_empty() && !to.is_empty() {
                    // A number range says its unit once, at its end.
                    let start = if field.kind == FilterKind::Number {
                        w.number(from, None)
                    } else {
                        one(from)
                    };
                    Some((String::new(), w.range(&start, &one(to))))
                } else if !from.is_empty() {
                    Some((if date { w.since.clone() } else { w.at_least.clone() }, one(from)))
                } else {
                    Some((if date { w.until.clone() } else { w.at_most.clone() }, one(to)))
                }
            }
            op => Some((w.operator(op).to_string(), one(filter.first()))),
        }
    }

    /// The chips' filters: those whose field the bar has.
    fn shown(&self, state: &FilterBarState) -> Vec<usize> {
        (0..state.filters.len())
            .filter(|&i| self.field(&state.filters[i].field).is_some())
            .collect()
    }

    /// Its stops in Tab order: each chip and its remove, then the add button, then Clear all.
    pub fn stops(&self, state: &FilterBarState) -> Vec<FilterStop> {
        let mut out = Vec::new();
        for i in self.shown(state) {
            out.push(FilterStop::Chip(i));
            if self.said(&state.filters[i]).is_some() {
                out.push(FilterStop::Remove(i));
            }
        }
        out.push(FilterStop::Add);
        if !state.filters.is_empty() {
            out.push(FilterStop::Clear);
        }
        out
    }

    fn value_room(&self) -> usize {
        cols(192.0) as usize
    }

    /// A chip's words: the facet, then (set) the operator and the value cut at 192 px.
    fn chip_parts(&self, filter: &Filter) -> (String, Option<(String, String)>) {
        let facet = self.field(&filter.field).map_or_else(String::new, |f| f.label.clone());
        let said = self.said(filter).map(|(op, v)| {
            let v = text::truncate(&v, self.value_room(), self.look.glyphs().ellipsis);
            (op, v)
        });
        (facet, said)
    }

    fn chip_width(&self, filter: &Filter) -> u16 {
        let (facet, said) = self.chip_parts(filter);
        let inner = match &said {
            Some((op, v)) if op.is_empty() => text::width(&facet) + 1 + text::width(v) + 2,
            Some((op, v)) => text::width(&facet) + 1 + text::width(op) + 1 + text::width(v) + 2,
            None => text::width(&facet) + 1 + text::width(self.look.glyphs().chevron_down),
        };
        (inner + 2) as u16
    }

    /// Add's icon and words: `list-filter` and `Filter` with no filter (the icon left out in
    /// ASCII), `plus` alone with filters.
    fn add_face(&self, state: &FilterBarState) -> (Option<&'static str>, Option<&str>) {
        let g = self.look.glyphs();
        if !state.filters.is_empty() {
            (Some(g.plus), None)
        } else if self.look.charset() == crate::glyphs::Charset::Ascii {
            (None, Some(&self.words.add))
        } else {
            (Some(g.list_filter), Some(&self.words.add))
        }
    }

    fn ghost_width(icon: Option<&str>, label: Option<&str>) -> u16 {
        let inner = match (icon, label) {
            (Some(i), Some(l)) => text::width(i) + 1 + text::width(l),
            (Some(i), None) => text::width(i),
            (None, Some(l)) => text::width(l),
            (None, None) => 0,
        };
        (inner + 2) as u16
    }

    fn add_width(&self, state: &FilterBarState) -> u16 {
        let (icon, label) = self.add_face(state);
        Self::ghost_width(icon, label)
    }

    fn clear_width(&self) -> u16 {
        Self::ghost_width(None, Some(&self.words.clear))
    }

    fn pieces(&self, state: &FilterBarState) -> Vec<(Piece, u16)> {
        let mut out: Vec<(Piece, u16)> = self
            .shown(state)
            .into_iter()
            .map(|i| (Piece::Chip(i), self.chip_width(&state.filters[i])))
            .collect();
        // Add and Clear all: one piece for the flow, a column apart within it.
        let mut actions = self.add_width(state);
        if !state.filters.is_empty() {
            actions += 1 + self.clear_width();
        }
        out.push((Piece::Actions, actions));
        out
    }

    /// The rows it takes `width` columns wide: the pieces wrap onto more.
    pub fn height(&self, state: &FilterBarState, width: u16) -> u16 {
        let pieces = self.pieces(state);
        flow(pieces.iter().map(|p| p.1), width, 1)
            .last()
            .map_or(1, |(_, row)| row + 1)
    }

    /// What the status line says while a stop has focus.
    pub fn tip(&self, state: &FilterBarState) -> Option<String> {
        match state.focus? {
            FilterStop::Chip(i) => {
                let f = state.filters.get(i)?;
                let facet = self.field(&f.field)?.label.clone();
                Some(match self.said(f) {
                    Some((op, v)) if op.is_empty() => format!("{facet} {v}"),
                    Some((op, v)) => format!("{facet} {op} {v}"),
                    None => facet,
                })
            }
            FilterStop::Remove(i) => {
                let facet = self.field(&state.filters.get(i)?.field)?.label.clone();
                Some(self.words.remove(&facet))
            }
            FilterStop::Add if state.filters.is_empty() => Some(self.words.add.clone()),
            FilterStop::Add => Some(self.words.add_more.clone()),
            FilterStop::Clear => Some(self.words.clear.clone()),
        }
    }

    /// The open menu's rows, what each does, and its width.
    fn menu_rows(&self, state: &FilterBarState) -> Option<MenuRows> {
        let q = state.query.to_lowercase();
        let matches = |label: &str| q.is_empty() || label.to_lowercase().contains(&q);
        let mut rows: Vec<PopupRow> = Vec::new();
        let mut acts: Vec<RowAct> = Vec::new();
        let mut push = |row: PopupRow, act: RowAct| {
            rows.push(row);
            acts.push(act);
        };
        match state.open? {
            FilterMenu::Fields => {
                let search = self.fields.len() > SEARCH_PAST;
                if search {
                    push(PopupRow::Label(String::new()), RowAct::Search);
                    push(PopupRow::Separator, RowAct::None);
                }
                let mut any = false;
                for (k, f) in self.fields.iter().enumerate() {
                    if search && !matches(&f.label) {
                        continue;
                    }
                    any = true;
                    let mut item = Item::new(f.label.clone());
                    if let Some(g) = &f.icon {
                        item = item.icon(g.clone());
                    }
                    push(item.into(), RowAct::Field(k));
                }
                if !any {
                    push(PopupRow::Label(self.words.no_field.clone()), RowAct::None);
                }
                Some(MenuRows {
                    rows,
                    acts,
                    min_width: cols(256.0),
                })
            }
            FilterMenu::Editor(i) => {
                let f = state.filters.get(i)?;
                let field = self.field(&f.field)?;
                let offered = field.offered();
                if offered.len() > 1 {
                    for op in offered {
                        let item = Item::new(self.words.operator(*op)).radio(f.operator == *op);
                        push(item.into(), RowAct::Operator(*op));
                    }
                    push(PopupRow::Separator, RowAct::None);
                }
                if field.kind == FilterKind::Set {
                    let search = field.options.len() > SEARCH_PAST;
                    if search {
                        push(PopupRow::Label(String::new()), RowAct::Search);
                        push(PopupRow::Separator, RowAct::None);
                    }
                    let mut any = false;
                    for (k, o) in field.options.iter().enumerate() {
                        if search && !matches(&o.label) {
                            continue;
                        }
                        any = true;
                        let mut item = Item::new(o.label.clone()).check(f.values.contains(&o.value));
                        if let Some(g) = &o.icon {
                            item = item.icon(g.clone());
                        }
                        item.icon_color = o.icon_color.clone();
                        push(item.into(), RowAct::Value(k));
                    }
                    if !any {
                        push(PopupRow::Label(self.words.empty.clone()), RowAct::None);
                    }
                } else {
                    // The value's field: drawn over this row by render_menu.
                    push(Item::new("").into(), RowAct::Input);
                }
                Some(MenuRows {
                    rows,
                    acts,
                    min_width: cols(320.0),
                })
            }
        }
    }

    /// The open menu, and the cells of what opened it.
    pub fn menu(&self, state: &FilterBarState) -> Option<(DropdownMenu<'a>, Rect)> {
        let rows = self.menu_rows(state)?;
        let anchor = match state.open? {
            FilterMenu::Fields => state.area(FilterStop::Add),
            FilterMenu::Editor(i) => state.area(FilterStop::Chip(i)),
        }
        .unwrap_or_default();
        Some((
            DropdownMenu::new(self.look, rows.rows).min_width(rows.min_width),
            anchor,
        ))
    }

    /// Put focus on its first stop, or its last coming back by Shift+Tab.
    pub fn enter(&self, state: &mut FilterBarState, forward: bool) {
        let stops = self.stops(state);
        state.focus = if forward { stops.first() } else { stops.last() }.copied();
    }

    /// The editor's value fields loaded from its filter.
    fn load_inputs(&self, state: &mut FilterBarState, i: usize) {
        let values = state.filters.get(i).map(|f| f.values.clone()).unwrap_or_default();
        for (k, input) in state.inputs.iter_mut().enumerate() {
            *input = FieldState::new(values.get(k).cloned().unwrap_or_default());
        }
        state.input_at = 0;
    }

    fn open(&self, state: &mut FilterBarState, menu: FilterMenu) -> FilterBarEvent {
        state.open = Some(menu);
        state.query.clear();
        if let FilterMenu::Editor(i) = menu {
            self.load_inputs(state, i);
        }
        let rows = self.menu_rows(state);
        let highlight = rows.as_ref().map_or(0, |r| {
            let ticked = match menu {
                // On the first value ticked, else the first value or the value's field.
                FilterMenu::Editor(i) => self.field(&state.filters[i].field).and_then(|field| {
                    let k = field
                        .options
                        .iter()
                        .position(|o| state.filters[i].values.contains(&o.value))?;
                    r.row_of(RowAct::Value(k))
                }),
                FilterMenu::Fields => None,
            };
            ticked.or_else(|| r.first_pick()).unwrap_or(0)
        });
        state.menu = MenuState {
            open: true,
            highlight,
            sub: None,
        };
        FilterBarEvent::Opened
    }

    /// Close the open menu; an editor closed with nothing said takes its filter away.
    fn close(&self, state: &mut FilterBarState) -> FilterBarEvent {
        state.menu = MenuState::default();
        state.query.clear();
        match state.open.take() {
            Some(FilterMenu::Editor(i)) if state.filters.get(i).is_some_and(|f| !f.complete()) => {
                state.filters.remove(i);
                state.focus = Some(FilterStop::Add);
                FilterBarEvent::Changed
            }
            Some(FilterMenu::Editor(i)) => {
                state.focus = Some(FilterStop::Chip(i));
                FilterBarEvent::Closed
            }
            Some(FilterMenu::Fields) => {
                state.focus = Some(FilterStop::Add);
                FilterBarEvent::Closed
            }
            None => FilterBarEvent::Ignored,
        }
    }

    /// A row of the open menu chosen.
    fn act(&self, state: &mut FilterBarState, act: RowAct) -> FilterBarEvent {
        match (state.open, act) {
            (Some(FilterMenu::Fields), RowAct::Field(k)) => {
                state.open = None;
                let Some(field) = self.fields.get(k) else {
                    return FilterBarEvent::Closed;
                };
                let (i, added) = match state.filters.iter().position(|f| f.field == field.id) {
                    Some(i) => (i, false),
                    None => {
                        state.filters.push(Filter::on(field));
                        (state.filters.len() - 1, true)
                    }
                };
                state.focus = Some(FilterStop::Chip(i));
                self.open(state, FilterMenu::Editor(i));
                if added {
                    FilterBarEvent::Changed
                } else {
                    FilterBarEvent::Opened
                }
            }
            (Some(FilterMenu::Editor(i)), RowAct::Operator(op)) => {
                let Some(f) = state.filters.get_mut(i) else {
                    return FilterBarEvent::Ignored;
                };
                *f = f.with_operator(op);
                self.reopen_menu(state);
                self.load_inputs(state, i);
                FilterBarEvent::Changed
            }
            (Some(FilterMenu::Editor(i)), RowAct::Value(k)) => {
                let Some(f) = state.filters.get_mut(i) else {
                    return FilterBarEvent::Ignored;
                };
                let Some(field) = self.fields.iter().find(|x| x.id == f.field) else {
                    return FilterBarEvent::Ignored;
                };
                let Some(o) = field.options.get(k) else {
                    return FilterBarEvent::Ignored;
                };
                if let Some(at) = f.values.iter().position(|v| *v == o.value) {
                    f.values.remove(at);
                } else {
                    // Kept in the options' order.
                    f.values.push(o.value.clone());
                    let order = |v: &String| field.options.iter().position(|o| &o.value == v);
                    f.values.sort_by_key(order);
                }
                self.reopen_menu(state);
                FilterBarEvent::Changed
            }
            // Enter in the value's field closes the editor.
            (Some(FilterMenu::Editor(_)), RowAct::Input) => self.close(state),
            _ => FilterBarEvent::Ignored,
        }
    }

    /// The menu kept open after a check or radio row's action closed its state.
    fn reopen_menu(&self, state: &mut FilterBarState) {
        state.menu.open = true;
    }

    /// The highlight on the first row a pick lands on, after the search changed.
    fn refilter(&self, state: &mut FilterBarState) -> FilterBarEvent {
        if let Some(rows) = self.menu_rows(state) {
            state.menu.highlight = rows.first_pick().or_else(|| rows.row_of(RowAct::Search)).unwrap_or(0);
        }
        FilterBarEvent::Moved
    }

    /// What is typed into the value's fields written into the editor's filter.
    fn store_inputs(&self, state: &mut FilterBarState, i: usize) {
        let Some(f) = state.filters.get(i) else { return };
        let Some(field) = self.field(&f.field) else { return };
        let read = |s: &str| -> String {
            let s = s.trim();
            if field.kind == FilterKind::Date {
                let df = crate::date_field::DateField::new(self.look, "", None);
                return df.read(s).map_or_else(|| s.to_string(), Day::iso);
            }
            s.to_string()
        };
        let values: Vec<String> = if f.operator == FilterOperator::Between {
            vec![read(state.inputs[0].value()), read(state.inputs[1].value())]
        } else {
            let v = read(state.inputs[0].value());
            if v.is_empty() { Vec::new() } else { vec![v] }
        };
        state.filters[i].values = values;
    }

    fn input_field(&self) -> TextField<'a> {
        TextField::new(self.look, self.words.value.clone())
    }

    /// A key while the highlight is on the value's field: it types there; Left and Right at a
    /// range's field's end cross to the other; Enter closes the editor.
    fn handle_input(&self, state: &mut FilterBarState, i: usize, key: KeyPress) -> Option<FilterBarEvent> {
        if key.ctrl || key.alt {
            return None;
        }
        let between = state.filters.get(i)?.operator == FilterOperator::Between;
        let at = state.input_at.min(1);
        let input = &state.inputs[at];
        match key.key {
            Key::Right if between && at == 0 && input.cursor() == input.value().len() => {
                state.input_at = 1;
                state.inputs[1] = FieldState::new(state.inputs[1].value().to_string());
                return Some(FilterBarEvent::Moved);
            }
            Key::Left if between && at == 1 && input.cursor() == 0 => {
                state.input_at = 0;
                return Some(FilterBarEvent::Moved);
            }
            Key::Char(_) | Key::Backspace | Key::Delete | Key::Left | Key::Right | Key::Home | Key::End => {}
            _ => return None,
        }
        let mut input = state.inputs[at].clone();
        input.focus = FieldFocus::Control;
        let ev = input.handle(&self.input_field(), key);
        state.inputs[at] = input;
        match ev {
            FieldEvent::Edited => {
                self.store_inputs(state, i);
                Some(FilterBarEvent::Changed)
            }
            FieldEvent::Moved => Some(FilterBarEvent::Moved),
            _ => Some(FilterBarEvent::Ignored),
        }
    }

    /// A key while a stop has focus or a menu is open. Tab and Shift+Tab move among the stops and,
    /// past either end, are the container's (`Ignored`); with a menu open they close it first.
    pub fn handle(&self, state: &mut FilterBarState, key: KeyPress) -> FilterBarEvent {
        if state.open.is_some() {
            if key.is(Key::Tab) || key.is(Key::BackTab) {
                return self.close(state);
            }
            let Some(rows) = self.menu_rows(state) else {
                state.open = None;
                return FilterBarEvent::Closed;
            };
            let on = rows.acts.get(state.menu.highlight).copied().unwrap_or(RowAct::None);
            if let (RowAct::Input, Some(FilterMenu::Editor(i))) = (on, state.open)
                && let Some(ev) = self.handle_input(state, i, key)
            {
                return ev;
            }
            // With a search, what is typed goes into it, Space too; Enter picks.
            if rows.searching() && !key.ctrl && !key.alt {
                match key.key {
                    Key::Char(c) => {
                        state.query.push(c);
                        return self.refilter(state);
                    }
                    Key::Backspace => {
                        if state.query.pop().is_none() {
                            return FilterBarEvent::Ignored;
                        }
                        return self.refilter(state);
                    }
                    _ => {}
                }
            }
            let menu = DropdownMenu::new(self.look, rows.rows.clone());
            return match menu.handle(&mut state.menu, key) {
                MenuEvent::Moved => FilterBarEvent::Moved,
                // Escape: closed as the bar's, an empty filter going away.
                MenuEvent::Closed => self.close(state),
                MenuEvent::Action(row, _) => {
                    let act = rows.acts.get(row).copied().unwrap_or(RowAct::None);
                    self.act(state, act)
                }
                _ => FilterBarEvent::Ignored,
            };
        }
        let stops = self.stops(state);
        let Some(at) = state.focus.and_then(|f| stops.iter().position(|s| *s == f)) else {
            return FilterBarEvent::Ignored;
        };
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let next = if key.is(Key::Tab) {
                at.checked_add(1)
            } else {
                at.checked_sub(1)
            };
            return match next.and_then(|n| stops.get(n)) {
                Some(s) => {
                    state.focus = Some(*s);
                    FilterBarEvent::Moved
                }
                None => FilterBarEvent::Ignored,
            };
        }
        if key.ctrl || key.alt {
            return FilterBarEvent::Ignored;
        }
        let press = matches!(key.key, Key::Enter | Key::Char(' '));
        match stops[at] {
            FilterStop::Chip(i) if press || key.is(Key::Down) => self.open(state, FilterMenu::Editor(i)),
            FilterStop::Add if press || key.is(Key::Down) => self.open(state, FilterMenu::Fields),
            FilterStop::Remove(i) if press => self.remove(state, i),
            FilterStop::Clear if press => {
                state.filters.clear();
                state.focus = Some(FilterStop::Add);
                FilterBarEvent::Changed
            }
            _ => FilterBarEvent::Ignored,
        }
    }

    fn remove(&self, state: &mut FilterBarState, i: usize) -> FilterBarEvent {
        if i >= state.filters.len() {
            return FilterBarEvent::Ignored;
        }
        state.filters.remove(i);
        state.hover = None;
        // Focus on what now stands where the chip stood: the next chip, else the add button.
        state.focus = Some(if i < state.filters.len() {
            FilterStop::Chip(i)
        } else {
            FilterStop::Add
        });
        FilterBarEvent::Changed
    }

    /// A pointer event, read from where the last frame drew the bar and its menu. With a menu
    /// open, a press on a row acts and a press elsewhere closes it (`Closed`, or `Changed` where
    /// a filter with nothing said went away); closed, motion over a stop washes it (`Moved` when
    /// that changed). `Ignored` means the event is the container's.
    pub fn pointer(&self, state: &mut FilterBarState, p: Pointer) -> FilterBarEvent {
        if state.open.is_some() {
            let Some(rows) = self.menu_rows(state) else {
                state.open = None;
                return FilterBarEvent::Closed;
            };
            let (menu, anchor) = self
                .menu(state)
                .unwrap_or_else(|| (DropdownMenu::new(self.look, rows.rows.clone()), Rect::default()));
            if p.kind == PointerKind::Press && anchor.contains(p.at) {
                return self.close(state);
            }
            // A press on the value's field puts the caret there, in the one pressed.
            if let Some((row, None)) = menu.hit(state.window, anchor, p.at, &state.menu)
                && rows.acts.get(row) == Some(&RowAct::Input)
            {
                if p.kind == PointerKind::Press {
                    state.menu.highlight = row;
                    let (area, _) = menu.areas(state.window, anchor, &state.menu);
                    state.input_at = usize::from(p.at.x >= area.x + area.width / 2);
                }
                return FilterBarEvent::Moved;
            }
            return match menu.pointer(&mut state.menu, state.window, anchor, p) {
                MenuEvent::Moved => FilterBarEvent::Moved,
                MenuEvent::Closed => self.close(state),
                MenuEvent::Action(row, _) => {
                    let act = rows.acts.get(row).copied().unwrap_or(RowAct::None);
                    self.act(state, act)
                }
                _ => FilterBarEvent::Ignored,
            };
        }
        let under = state.stops_at.iter().find(|(_, r)| r.contains(p.at)).map(|(s, _)| *s);
        if p.kind == PointerKind::Move {
            if under == state.hover {
                return FilterBarEvent::Ignored;
            }
            state.hover = under;
            return FilterBarEvent::Moved;
        }
        if p.kind != PointerKind::Press {
            return FilterBarEvent::Ignored;
        }
        let Some(stop) = under else {
            return FilterBarEvent::Ignored;
        };
        state.focus = Some(stop);
        match stop {
            FilterStop::Chip(i) => self.open(state, FilterMenu::Editor(i)),
            FilterStop::Add => self.open(state, FilterMenu::Fields),
            FilterStop::Remove(i) => self.remove(state, i),
            FilterStop::Clear => {
                state.filters.clear();
                state.focus = Some(FilterStop::Add);
                FilterBarEvent::Changed
            }
        }
    }

    /// Draw the open menu over `window`, what the bar stands in: its rows, and over them the
    /// search row and the value's field.
    pub fn render_menu(&self, window: Rect, buf: &mut Buffer, state: &mut FilterBarState) {
        state.window = window;
        state.cursor_at = None;
        let Some(rows) = self.menu_rows(state) else { return };
        let Some((menu, anchor)) = self.menu(state) else { return };
        menu.render(window, anchor, buf, &state.menu);
        if !state.menu.open {
            return;
        }
        let (area, _) = menu.areas(window, anchor, &state.menu);
        let area = area.intersection(buf.area);
        if area.width < 6 || area.height < 3 {
            return;
        }
        let inner = Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2);
        let offset = Popup::new(self.look, PopupKind::Menu, &rows.rows).offset_for(area.height, state.menu.highlight);
        let y_of = |row: usize| -> Option<u16> {
            let y = inner.y + row.checked_sub(offset)? as u16;
            (y < inner.bottom()).then_some(y)
        };
        let lit = rows.acts.get(state.menu.highlight).copied();
        if let Some(y) = rows.row_of(RowAct::Search).and_then(y_of) {
            self.draw_search(buf, Rect::new(inner.x, y, inner.width, 1), state);
        }
        if let (Some(y), Some(FilterMenu::Editor(i))) = (rows.row_of(RowAct::Input).and_then(y_of), state.open) {
            let focused = lit == Some(RowAct::Input);
            self.draw_inputs(buf, Rect::new(inner.x, y, inner.width, 1), state, i, focused);
        }
    }

    /// The popup's ground and ink, opaque.
    fn popup_colors(&self) -> (Rgba, Rgba) {
        let look = self.look;
        let ground = look
            .paint("dropdown-menu.base.rest.popup", "ground")
            .unwrap_or_else(|| look.color("popover"));
        let ink = look
            .paint("dropdown-menu.base.rest.popup", "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        (ground, ink)
    }

    /// The search row: `search` in faint, a column, then what is typed or the placeholder in
    /// muted-foreground; the caret after it.
    fn draw_search(&self, buf: &mut Buffer, row: Rect, state: &mut FilterBarState) {
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let (ground, ink) = self.popup_colors();
        let base = Style::new().bg(t(ground));
        buf.set_style(row, base);
        for x in row.x..row.right() {
            buf[(x, row.y)].set_symbol(" ");
        }
        let faint = if look.has_color("faint") {
            look.color("faint")
        } else {
            look.color("muted-foreground")
        };
        buf.set_string(row.x + 1, row.y, g.search, base.fg(t(faint)));
        let x = row.x + 3;
        let room = row.right().saturating_sub(x + 1) as usize;
        let body = TextRole::Body.style(look).bg(t(ground));
        let placeholder = match state.open {
            Some(FilterMenu::Fields) => &self.words.fields,
            _ => &self.words.search,
        };
        if state.query.is_empty() {
            let p = text::truncate(placeholder, room, g.ellipsis);
            buf.set_string(x, row.y, p, body.fg(t(look.color("muted-foreground"))));
            state.cursor_at = Some(Position::new(x, row.y));
        } else {
            // The end kept in view.
            let w = text::width(&state.query);
            let shown: String = if w > room.saturating_sub(1) {
                let mut s: Vec<char> = Vec::new();
                let mut used = 0;
                for c in state.query.chars().rev() {
                    let cw = text::char_width(c);
                    if used + cw > room.saturating_sub(1) {
                        break;
                    }
                    used += cw;
                    s.push(c);
                }
                s.into_iter().rev().collect()
            } else {
                state.query.clone()
            };
            buf.set_string(x, row.y, &shown, body.fg(t(ink)));
            state.cursor_at = Some(Position::new(x + text::width(&shown) as u16, row.y));
        }
    }

    /// The value's field (between: From, an en dash and To), a number's unit after each.
    fn draw_inputs(&self, buf: &mut Buffer, row: Rect, state: &mut FilterBarState, i: usize, focused: bool) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let (ground, _) = self.popup_colors();
        let base = Style::new().bg(t(ground));
        buf.set_style(row, base);
        for x in row.x..row.right() {
            buf[(x, row.y)].set_symbol(" ");
        }
        let Some(f) = state.filters.get(i) else { return };
        let Some(field) = self.field(&f.field) else { return };
        let between = f.operator == FilterOperator::Between;
        let quiet = look.color("muted-foreground");
        let unit = field.unit.as_deref().filter(|_| field.kind == FilterKind::Number);
        let unit_w = unit.map_or(0, |u| text::width(u) as u16 + 1);
        let x0 = row.x + 1;
        let room = row.width.saturating_sub(2);
        let dash = if look.charset() == crate::glyphs::Charset::Ascii {
            "-"
        } else {
            "\u{2013}"
        };
        let parts: Vec<(Rect, usize, &str)> = if between {
            let each = room.saturating_sub(3) / 2;
            let a = Rect::new(x0, row.y, each, 1);
            let b = Rect::new(x0 + each + 3, row.y, each, 1);
            buf.set_string(a.right() + 1, row.y, dash, base.fg(t(quiet)));
            vec![(a, 0, &self.words.from), (b, 1, &self.words.to)]
        } else {
            vec![(Rect::new(x0, row.y, room, 1), 0, "")]
        };
        for (r, k, placeholder) in parts {
            let control = Rect::new(r.x, r.y, r.width.saturating_sub(unit_w), 1);
            let mut input = state.inputs[k].clone();
            input.focus = if focused && state.input_at == k {
                FieldFocus::Control
            } else {
                FieldFocus::None
            };
            let v = input.value().trim();
            let invalid = field.kind == FilterKind::Number && !v.is_empty() && v.parse::<f64>().is_err();
            if let Some(at) = field_control(look, buf, control, &input, placeholder, None, invalid) {
                state.cursor_at = Some(at);
            }
            if let Some(u) = unit {
                buf.set_string(control.right() + 1, row.y, u, base.fg(t(quiet)));
            }
        }
    }

    fn surface_paint(&self, key: &str, field: &str) -> Option<Rgba> {
        match self.surface {
            Some(s) => self.look.paint_on(key, field, s),
            None => self.look.paint(key, field),
        }
    }

    /// Draw a filter's chip into `rect` (one row, its width); its remove button's cell when set.
    fn draw_chip(&self, buf: &mut Buffer, rect: Rect, state: &FilterBarState, i: usize) -> Option<Rect> {
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let filter = &state.filters[i];
        let (facet, said) = self.chip_parts(filter);
        let fg = look.color("foreground");
        let quiet = look.color("muted-foreground");
        let variant = if said.is_some() { "set" } else { "unset" };
        let container = format!("filter-chip.{variant}.rest.container");
        let ground = self
            .surface_paint(&container, "ground")
            .unwrap_or_else(|| look.color(if said.is_some() { "accent" } else { "field" }));
        let edge = self
            .surface_paint(&container, "edge")
            .unwrap_or_else(|| look.color("input"));
        let ink = look.paint(&container, "ink").unwrap_or(fg);
        let piece = |name: &str, state: &str, field: &str, or: Rgba| {
            look.paint(&format!("filter-chip.base.{state}.{name}"), field)
                .unwrap_or(or)
        };
        ends(look, buf, rect, Some(ground), Some(edge));

        // The face: washed while its editor is open, and under the pointer.
        let face_state = if state.open == Some(FilterMenu::Editor(i)) {
            Some("open")
        } else if state.hover == Some(FilterStop::Chip(i)) {
            Some("hover")
        } else {
            None
        };
        let y = rect.y;
        let end = rect.right().saturating_sub(1);
        // The face runs to the column before the remove's (shared by both) when set.
        let face_end = if said.is_some() {
            end.saturating_sub(2)
        } else {
            rect.right()
        };
        let face_ground = face_state
            .and_then(|s| self.surface_paint(&format!("filter-chip.{variant}.{s}.face"), "ground"))
            .unwrap_or(ground);
        for x in rect.x..face_end.min(rect.right()) {
            buf[(x, y)].set_bg(t(face_ground));
        }
        let base = Style::new().bg(t(face_ground));
        let body = TextRole::Body.style(look).patch(base);
        let mut x = rect.x + 1;
        let facet_ink = if said.is_some() {
            piece("facet", "rest", "ink", quiet)
        } else {
            ink
        };
        x = put(buf, x, y, end, &facet, body.fg(t(facet_ink)));
        let mut remove = None;
        match said {
            Some((op, v)) => {
                if !op.is_empty() {
                    let op_ink = piece("operator", "rest", "ink", quiet);
                    x = put(buf, x + 1, y, end, &op, body.fg(t(op_ink)));
                }
                let value_end = end.saturating_sub(2);
                put(
                    buf,
                    x + 1,
                    y,
                    value_end,
                    &v,
                    TextRole::Label
                        .style(look)
                        .patch(base)
                        .fg(t(piece("value", "rest", "ink", fg))),
                );
                let r = Rect::new(end.saturating_sub(1), y, 1, 1);
                let hovered = state.hover == Some(FilterStop::Remove(i));
                let (rs, ri) = if hovered { ("hover", fg) } else { ("rest", quiet) };
                let remove_ink = piece("remove", rs, "ink", ri);
                let remove_ground = if hovered {
                    self.surface_paint("filter-chip.base.hover.remove", "ground")
                        .unwrap_or(ground)
                } else {
                    ground
                };
                buf[(r.x - 1, y)].set_bg(t(remove_ground));
                buf[(r.x, y)]
                    .set_symbol(g.close)
                    .set_style(Style::new().bg(t(remove_ground)).fg(t(remove_ink)));
                remove = Some(r);
            }
            None => {
                let chevron = piece("chevron", "rest", "ink", quiet);
                put(buf, x + 1, y, end, g.chevron_down, base.fg(t(chevron)));
            }
        }
        let ring_c = look.color("ring");
        let bare = look.depth() == Depth::None;
        match state.focus {
            Some(FilterStop::Chip(k)) if k == i => {
                if bare {
                    // Without color, the face in reverse video.
                    for x in rect.x..face_end.min(rect.right()) {
                        buf[(x, y)].modifier.insert(Modifier::REVERSED);
                    }
                } else {
                    ring(look, buf, rect, ring_c);
                }
            }
            Some(FilterStop::Remove(k)) if k == i => {
                if let Some(r) = remove {
                    if bare {
                        buf[(r.x, y)].modifier.insert(Modifier::REVERSED);
                    } else {
                        buf[(r.x - 1, y)].set_symbol(g.ring_start).set_fg(t(ring_c));
                        buf[(r.x + 1, y)].set_symbol(g.ring_end).set_fg(t(ring_c));
                    }
                }
            }
            _ => {}
        }
        remove
    }

    /// Draw Add or Clear all, a ghost button in `filter-bar.base.<state>.<piece>`: no ground at
    /// rest, the quiet ink; the hover ground and foreground under the pointer and, for Add, while
    /// its menu is open.
    #[allow(clippy::too_many_arguments)]
    fn draw_ghost(
        &self,
        buf: &mut Buffer,
        rect: Rect,
        piece: &str,
        icon: Option<&str>,
        label: Option<&str>,
        lit: Option<&str>,
        focused: bool,
    ) {
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let rect = rect.intersection(buf.area);
        if rect.width < 2 || rect.height == 0 {
            return;
        }
        let key = format!("filter-bar.base.{}.{piece}", lit.unwrap_or("rest"));
        let quiet = look.color("muted-foreground");
        let ink = look.paint(&key, "ink").unwrap_or(quiet);
        let mut base = Style::new();
        if look.shows(&key, "ground")
            && let Some(ground) = self.surface_paint(&key, "ground")
        {
            base = base.bg(t(ground));
        }
        let bare = look.depth() == Depth::None;
        let y = rect.y;
        for x in rect.x..rect.right() {
            buf[(x, y)].set_symbol(" ").set_style(base);
        }
        if bare {
            buf[(rect.x, y)].set_symbol(g.bare_start);
            buf[(rect.right() - 1, y)].set_symbol(g.bare_end);
        }
        let end = rect.right().saturating_sub(1);
        let mut style = base.fg(t(ink));
        if bare && focused {
            style = style.add_modifier(Modifier::REVERSED);
        }
        let mut x = rect.x + 1;
        if let Some(i) = icon {
            x = put(buf, x, y, end, i, style);
            if label.is_some() {
                x = put(buf, x, y, end, " ", style);
            }
        }
        if let Some(l) = label {
            let room = end.saturating_sub(x) as usize;
            put(
                buf,
                x,
                y,
                end,
                &text::truncate(l, room, g.ellipsis),
                TextRole::Action.style(look).patch(style),
            );
        }
        if focused && !bare {
            let ring_c = look
                .ring(&format!("filter-bar.base.focus.{piece}"), "outline")
                .unwrap_or_else(|| look.color("ring"));
            ring(look, buf, rect, ring_c);
        }
    }
}

impl StatefulWidget for &FilterBar<'_> {
    type State = FilterBarState;

    /// The chips and buttons, from `area`'s first row, wrapping onto the rows it has.
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut FilterBarState) {
        state.stops_at.clear();
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height == 0 {
            return;
        }
        let pieces = self.pieces(state);
        let at = flow(pieces.iter().map(|p| p.1), area.width, 1);
        for ((piece, w), (dx, row)) in pieces.into_iter().zip(at) {
            if row >= area.height {
                break;
            }
            let rect = Rect::new(area.x + dx, area.y + row, w.min(area.width.saturating_sub(dx)), 1);
            match piece {
                Piece::Chip(i) => {
                    let remove = self.draw_chip(buf, rect, state, i);
                    match remove {
                        Some(r) => {
                            // The face is the chip before its remove; the remove the `x` and the
                            // column before it.
                            let face = Rect::new(rect.x, rect.y, r.x.saturating_sub(rect.x + 1), 1);
                            state.stops_at.push((FilterStop::Chip(i), face));
                            state
                                .stops_at
                                .push((FilterStop::Remove(i), Rect::new(r.x - 1, r.y, 3, 1)));
                        }
                        None => state.stops_at.push((FilterStop::Chip(i), rect)),
                    }
                }
                Piece::Actions => {
                    let (icon, label) = self.add_face(state);
                    let aw = self.add_width(state).min(rect.width);
                    let add = Rect::new(rect.x, rect.y, aw, 1);
                    let add_lit = if state.open == Some(FilterMenu::Fields) {
                        Some("open")
                    } else if state.hover == Some(FilterStop::Add) {
                        Some("hover")
                    } else {
                        None
                    };
                    let focused = state.focus == Some(FilterStop::Add);
                    self.draw_ghost(buf, add, "add", icon, label, add_lit, focused);
                    state.stops_at.push((FilterStop::Add, add));
                    if !state.filters.is_empty() {
                        let cx = add.right() + 1;
                        let cw = self.clear_width().min(rect.right().saturating_sub(cx));
                        if cw >= 2 {
                            let clear = Rect::new(cx, rect.y, cw, 1);
                            let lit = (state.hover == Some(FilterStop::Clear)).then_some("hover");
                            let focused = state.focus == Some(FilterStop::Clear);
                            self.draw_ghost(buf, clear, "clear", None, Some(&self.words.clear), lit, focused);
                            state.stops_at.push((FilterStop::Clear, clear));
                        }
                    }
                }
            }
        }
    }
}
