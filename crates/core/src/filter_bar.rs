//! Filter bar, from sokkel-ui's `FilterBar` and `FilterChip`.
//!
//! sokkel-design has no part for it yet: its words are the catalog's `filterBar.*` and
//! `filterChip.*`, and the track roster (`parts/track-roster`) holds one in its bar. Filters on a
//! listing's set fields (an affiliation, a kind, a state), each a chip that says what it keeps: the
//! field, how it compares and the values.
//!
//! In cells (sokkel-tui's reading, proposal c31) the bar is one row of pieces a column apart,
//! wrapping as the web's does ([`crate::cells::flow`]): each filter's chip, then the add button and
//! Clear all. A chip is one row as [`crate::Chip`] lays it out (a pad column at each end, its edge
//! in them). Unset (its editor just opened, nothing ticked) it is the field's control: the text
//! field's `rest` control paint, the facet in its ink and `chevron-down` a column after it. Set, it
//! stands on `accent` with `primary` in its end cells (the web's 40 percent of primary cannot be
//! mixed here), the facet and the operator in `muted-foreground`, the value in `foreground`, cut
//! at 192 px, then the remove `x` a column after it, as a chip's. The add button is a ghost `sm`
//! button: `Filter` with no filters (the web's `list-filter` icon beside its own word is left out,
//! glyphs.json having none), `plus` alone once there are (its name, Add filter, said in the status
//! line). Clear all is a ghost `sm` button. Focus is the ring beside a chip's or a button's ends,
//! and on a remove the ring beside the `x`.
//!
//! The menus are [`DropdownMenu`]'s, drawn by [`FilterBar::render_menu`] over what the bar stands
//! in. Add opens the fields (the web's search over them left out: Up, Down and a typed letter
//! reach one); choosing one adds its filter and opens its editor under its chip, or opens the
//! chip already there. The editor is one menu: the operators as two radio rows (`is any of`, `is
//! none of`, the web's segmented Compare), a separator, then the values as check rows, each with
//! its icon. Space or Enter ticks a value or picks an operator with the menu staying open;
//! Escape or Tab closes it, and a filter closed with nothing ticked goes away.

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::cells::{cols, flow};
use crate::chip::{ends, put, ring};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{Item, PopupRow};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// One value a filter can take.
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

/// One field a listing filters on: a set, its values ticked from a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterField {
    pub id: String,
    pub label: String,
    pub options: Vec<FilterOption>,
}

impl FilterField {
    pub fn new(id: impl Into<String>, label: impl Into<String>, options: Vec<FilterOption>) -> FilterField {
        FilterField {
            id: id.into(),
            label: label.into(),
            options,
        }
    }
}

/// How a set's filter compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterOperator {
    /// Keeps a row holding any of the values.
    #[default]
    OneOf,
    /// Keeps a row holding none of them.
    NoneOf,
}

/// One filter, on one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub field: String,
    pub operator: FilterOperator,
    pub values: Vec<String>,
}

impl Filter {
    /// A filter still without a value, as Add makes it.
    pub fn new(field: impl Into<String>) -> Filter {
        Filter {
            field: field.into(),
            operator: FilterOperator::OneOf,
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

    /// Whether it says anything yet: a value ticked.
    pub fn complete(&self) -> bool {
        !self.values.is_empty()
    }

    /// Whether a row whose field holds `held` is kept. A filter not complete keeps every row.
    pub fn keeps<'s>(&self, held: impl IntoIterator<Item = &'s str>) -> bool {
        if !self.complete() {
            return true;
        }
        let any = held.into_iter().any(|h| self.values.iter().any(|v| v == h));
        match self.operator {
            FilterOperator::OneOf => any,
            FilterOperator::NoneOf => !any,
        }
    }
}

/// The bar's words, with sokkel-ui's English defaults (`filterBar.*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterBarWords {
    /// The button that adds the first filter.
    pub add: String,
    /// The same button once filters are set, drawn as an icon.
    pub add_more: String,
    /// The menu of fields' name.
    pub fields: String,
    pub clear: String,
    /// A chip's remove button: `{field}` written in.
    pub remove: String,
    /// The bar's name.
    pub label: String,
    pub is: String,
    pub is_not: String,
    pub one_of: String,
    pub none_of: String,
    /// Said after the first value when more than two are chosen: `{count}` written in.
    pub more: String,
}

impl Default for FilterBarWords {
    fn default() -> FilterBarWords {
        FilterBarWords {
            add: "Filter".into(),
            add_more: "Add filter".into(),
            fields: "Filter by".into(),
            clear: "Clear all".into(),
            remove: "Remove {field}".into(),
            label: "Filters".into(),
            is: "is".into(),
            is_not: "is not".into(),
            one_of: "is any of".into(),
            none_of: "is none of".into(),
            more: "+{count}".into(),
        }
    }
}

impl FilterBarWords {
    pub fn remove(&self, field: &str) -> String {
        self.remove.replace("{field}", field)
    }

    pub fn more(&self, count: usize) -> String {
        self.more.replace("{count}", &count.to_string())
    }

    pub fn operator(&self, op: FilterOperator) -> &str {
        match op {
            FilterOperator::OneOf => &self.one_of,
            FilterOperator::NoneOf => &self.none_of,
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
    stops_at: Vec<(FilterStop, Rect)>,
    window: Rect,
}

impl FilterBarState {
    pub fn new(filters: Vec<Filter>) -> FilterBarState {
        FilterBarState {
            filters,
            ..FilterBarState::default()
        }
    }

    /// The filters that say something: those with a value.
    pub fn active(&self) -> impl Iterator<Item = &Filter> {
        self.filters.iter().filter(|f| f.complete())
    }

    /// A stop's cells, from the last frame.
    pub fn area(&self, stop: FilterStop) -> Option<Rect> {
        self.stops_at.iter().find(|(s, _)| *s == stop).map(|(_, r)| *r)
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

/// One piece of the bar as laid out: a stop (a chip covers its remove too) and its width.
#[derive(Debug, Clone, Copy)]
enum Piece {
    Chip(usize),
    Add,
    Clear,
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

    /// How a filter is said on its chip: the operator, then the values (one or two labels, or the
    /// first and how many more). `None` while it has no value.
    pub fn said(&self, filter: &Filter) -> Option<(String, String)> {
        let field = self.field(&filter.field)?;
        let labels: Vec<&str> = field
            .options
            .iter()
            .filter(|o| filter.values.contains(&o.value))
            .map(|o| o.label.as_str())
            .collect();
        if labels.is_empty() {
            return None;
        }
        let w = &self.words;
        let single = labels.len() == 1;
        let op = match (filter.operator, single) {
            (FilterOperator::OneOf, true) => &w.is,
            (FilterOperator::OneOf, false) => &w.one_of,
            (FilterOperator::NoneOf, true) => &w.is_not,
            (FilterOperator::NoneOf, false) => &w.none_of,
        };
        let value = if labels.len() <= 2 {
            labels.join(", ")
        } else {
            format!("{} {}", labels[0], w.more(labels.len() - 1))
        };
        Some((op.clone(), value))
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
            if state.filters[i].complete() {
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
            Some((op, v)) => text::width(&facet) + 1 + text::width(op) + 1 + text::width(v) + 2,
            None => text::width(&facet) + 1 + text::width(self.look.glyphs().chevron_down),
        };
        (inner + 2) as u16
    }

    fn add_button(&self, state: &FilterBarState) -> Button<'a> {
        let b = if state.filters.is_empty() {
            Button::new(self.look, self.words.add.clone())
        } else {
            Button::icon(self.look, self.look.glyphs().plus, self.words.add_more.clone())
        };
        b.variant(ButtonVariant::Ghost)
            .size(ButtonSize::Sm)
            .opens_menu(state.open == Some(FilterMenu::Fields))
            .focused(state.focus == Some(FilterStop::Add))
    }

    fn clear_button(&self, state: &FilterBarState) -> Button<'a> {
        Button::new(self.look, self.words.clear.clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Sm)
            .focused(state.focus == Some(FilterStop::Clear))
    }

    fn pieces(&self, state: &FilterBarState) -> Vec<(Piece, u16)> {
        let mut out: Vec<(Piece, u16)> = self
            .shown(state)
            .into_iter()
            .map(|i| (Piece::Chip(i), self.chip_width(&state.filters[i])))
            .collect();
        out.push((Piece::Add, self.add_button(state).width()));
        if !state.filters.is_empty() {
            out.push((Piece::Clear, self.clear_button(state).width()));
        }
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
                let (facet, said) = self.chip_parts(f);
                Some(match self.said(f) {
                    Some((op, v)) if said.is_some() => format!("{facet} {op} {v}"),
                    _ => facet,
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

    /// The open menu, and the cells of what opened it.
    pub fn menu(&self, state: &FilterBarState) -> Option<(DropdownMenu<'a>, Rect)> {
        match state.open? {
            FilterMenu::Fields => {
                let rows = self.fields.iter().map(|f| Item::new(f.label.clone()).into());
                Some((
                    DropdownMenu::new(self.look, rows),
                    state.area(FilterStop::Add).unwrap_or_default(),
                ))
            }
            FilterMenu::Editor(i) => {
                let f = state.filters.get(i)?;
                let field = self.field(&f.field)?;
                let mut rows: Vec<PopupRow> = vec![
                    Item::new(self.words.one_of.clone())
                        .radio(f.operator == FilterOperator::OneOf)
                        .into(),
                    Item::new(self.words.none_of.clone())
                        .radio(f.operator == FilterOperator::NoneOf)
                        .into(),
                    PopupRow::Separator,
                ];
                for o in &field.options {
                    let mut item = Item::new(o.label.clone()).check(f.values.contains(&o.value));
                    if let Some(g) = &o.icon {
                        item = item.icon(g.clone());
                    }
                    item.icon_color = o.icon_color.clone();
                    rows.push(item.into());
                }
                Some((
                    DropdownMenu::new(self.look, rows),
                    state.area(FilterStop::Chip(i)).unwrap_or_default(),
                ))
            }
        }
    }

    /// The editor's first value row.
    const FIRST_VALUE: usize = 3;

    /// Put focus on its first stop, or its last coming back by Shift+Tab.
    pub fn enter(&self, state: &mut FilterBarState, forward: bool) {
        let stops = self.stops(state);
        state.focus = if forward { stops.first() } else { stops.last() }.copied();
    }

    fn open(&self, state: &mut FilterBarState, menu: FilterMenu) -> FilterBarEvent {
        state.open = Some(menu);
        let highlight = match menu {
            FilterMenu::Fields => 0,
            FilterMenu::Editor(i) => {
                // On the first value ticked, else the first value.
                let f = &state.filters[i];
                let first = self
                    .field(&f.field)
                    .and_then(|field| field.options.iter().position(|o| f.values.contains(&o.value)))
                    .unwrap_or(0);
                Self::FIRST_VALUE + first
            }
        };
        state.menu = MenuState {
            open: true,
            highlight,
            sub: None,
        };
        FilterBarEvent::Opened
    }

    /// Close the open menu; an editor closed with nothing ticked takes its filter away.
    fn close(&self, state: &mut FilterBarState) -> FilterBarEvent {
        state.menu = MenuState::default();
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
    fn act(&self, state: &mut FilterBarState, row: usize) -> FilterBarEvent {
        match state.open {
            Some(FilterMenu::Fields) => {
                state.open = None;
                let Some(field) = self.fields.get(row) else {
                    return FilterBarEvent::Closed;
                };
                let (i, added) = match state.filters.iter().position(|f| f.field == field.id) {
                    Some(i) => (i, false),
                    None => {
                        state.filters.push(Filter::new(field.id.clone()));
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
            Some(FilterMenu::Editor(i)) => {
                let Some(f) = state.filters.get_mut(i) else {
                    return FilterBarEvent::Ignored;
                };
                match row {
                    0 => f.operator = FilterOperator::OneOf,
                    1 => f.operator = FilterOperator::NoneOf,
                    k if k >= Self::FIRST_VALUE => {
                        let Some(field) = self.fields.iter().find(|x| x.id == f.field) else {
                            return FilterBarEvent::Ignored;
                        };
                        let Some(o) = field.options.get(k - Self::FIRST_VALUE) else {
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
                    }
                    _ => return FilterBarEvent::Ignored,
                }
                FilterBarEvent::Changed
            }
            None => FilterBarEvent::Ignored,
        }
    }

    /// A key while a stop has focus or a menu is open. Tab and Shift+Tab move among the stops and,
    /// past either end, are the container's (`Ignored`); with a menu open they close it first.
    pub fn handle(&self, state: &mut FilterBarState, key: KeyPress) -> FilterBarEvent {
        if state.open.is_some() {
            if key.is(Key::Tab) || key.is(Key::BackTab) {
                return self.close(state);
            }
            let Some((menu, _)) = self.menu(state) else {
                state.open = None;
                return FilterBarEvent::Closed;
            };
            return match menu.handle(&mut state.menu, key) {
                MenuEvent::Moved => FilterBarEvent::Moved,
                // Escape: closed as the bar's, an empty filter going away.
                MenuEvent::Closed => self.close(state),
                MenuEvent::Action(row, _) => self.act(state, row),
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
    /// a filter with nothing ticked went away); `Ignored` means the press is the container's.
    pub fn pointer(&self, state: &mut FilterBarState, p: Pointer) -> FilterBarEvent {
        if state.open.is_some() {
            let Some((menu, anchor)) = self.menu(state) else {
                state.open = None;
                return FilterBarEvent::Closed;
            };
            if p.kind == PointerKind::Press && anchor.contains(p.at) {
                return self.close(state);
            }
            return match menu.pointer(&mut state.menu, state.window, anchor, p) {
                MenuEvent::Moved => FilterBarEvent::Moved,
                MenuEvent::Closed => self.close(state),
                MenuEvent::Action(row, _) => self.act(state, row),
                _ => FilterBarEvent::Ignored,
            };
        }
        if p.kind != PointerKind::Press {
            return FilterBarEvent::Ignored;
        }
        let Some((stop, _)) = state.stops_at.iter().find(|(_, r)| r.contains(p.at)).copied() else {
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

    /// Draw the open menu over `window`, what the bar stands in.
    pub fn render_menu(&self, window: Rect, buf: &mut Buffer, state: &mut FilterBarState) {
        state.window = window;
        if let Some((menu, anchor)) = self.menu(state) {
            menu.render(window, anchor, buf, &state.menu);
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
        let (ground, edge, ink) = if said.is_some() {
            (look.color("accent"), look.color("primary"), quiet)
        } else {
            let key = "text-field.base.rest.control";
            let ground = self.surface_paint(key, "ground").unwrap_or_else(|| look.color("field"));
            let edge = self.surface_paint(key, "edge").unwrap_or_else(|| look.color("input"));
            (ground, edge, look.paint(key, "ink").unwrap_or(fg))
        };
        ends(look, buf, rect, Some(ground), Some(edge));
        let base = Style::new().bg(t(ground));
        let body = TextRole::Body.style(look).patch(base);
        let y = rect.y;
        let end = rect.right().saturating_sub(1);
        let mut x = rect.x + 1;
        x = put(buf, x, y, end, &facet, body.fg(t(ink)));
        let mut remove = None;
        match said {
            Some((op, v)) => {
                x = put(buf, x + 1, y, end, &op, body.fg(t(quiet)));
                let value_end = end.saturating_sub(2);
                put(
                    buf,
                    x + 1,
                    y,
                    value_end,
                    &v,
                    TextRole::Label.style(look).patch(base).fg(t(fg)),
                );
                let r = Rect::new(end.saturating_sub(1), y, 1, 1);
                buf[(r.x, y)].set_symbol(g.close).set_style(base.fg(t(quiet)));
                remove = Some(r);
            }
            None => {
                put(buf, x + 1, y, end, g.chevron_down, base.fg(t(quiet)));
            }
        }
        let ring_c = look
            .ring("chip.base.focus.face", "ring")
            .unwrap_or_else(|| look.color("ring"));
        match state.focus {
            Some(FilterStop::Chip(k)) if k == i => ring(look, buf, rect, ring_c),
            Some(FilterStop::Remove(k)) if k == i => {
                if let Some(r) = remove {
                    if look.depth() == Depth::None {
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
                Piece::Add => {
                    self.add_button(state).render(rect, buf);
                    state.stops_at.push((FilterStop::Add, rect));
                }
                Piece::Clear => {
                    self.clear_button(state).render(rect, buf);
                    state.stops_at.push((FilterStop::Clear, rect));
                }
            }
        }
    }
}
