//! FilterChip, from sokkel-design `parts/filter-chip`: one filter in a toolbar on its own, outside
//! the filter bar.
//!
//! In cells (the part's `cells` note, open questions C31) the chip is the filter bar's: one row, a
//! pad column at each end with its edge in them, in `filter-chip.<unset|set>.rest.container`'s
//! flat paint; [the icon and a column,] the facet, then set the operator and the value (cut at
//! 192 px, 23 columns) a column apart and the remove's `x` a column after them, unset
//! `chevron-down` a column after the facet. Its face is washed in `filter-chip.<v>.<hover|open>.face`
//! under the pointer and while its menu or editor is open. Focus is the ring beside the chip's
//! ends, and on the remove the ring beside the `x`.
//!
//! Given options ([`FilterChip::options`]) it owns its menu, parts/dropdown-menu's popup under the
//! chip lined up with its start, at least as wide as the chip and at most 320 px (38 columns): one
//! value to pick, Any, a separator and radio rows, a pick closing it; or with `multiple` check rows,
//! the menu staying open. Past eight values (or with `search`) a search row leads it, as the filter
//! bar's: what is typed narrows the values, Up, Down and Enter pick or tick, and words.empty stands
//! alone where nothing matches. Given an editor ([`FilterChip::editor`]) a press opens it: the app
//! draws its own editor in [`FilterChip::editor_area`] (320 px, 38 columns, under the chip). With
//! neither, a press is [`FilterChipEvent::Open`] (`onOpen`). The chosen values are the state's
//! ([`FilterChipState::selected`]) in the options' order or the order they were ticked in
//! (`order`); on the chip one or two labels, or the first and `+{count}`. The remove (`onClear`)
//! clears the choice. The value's whole is said in the status line under the pointer or on focus,
//! the remove's words.clear with the facet.

use crate::cells::cols;
use crate::chip::{ends, put, ring};
use crate::filter_bar::{FilterOption, SEARCH_PAST};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::menu::{DropdownMenu, MenuState};
use crate::popup::{Item, Popup, PopupKind, PopupRow, handle, stops};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};

/// The words a filter chip says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterChipWords {
    /// `{facet}` written in.
    pub clear: String,
    pub any: String,
    /// `{count}` written in.
    pub more: String,
    pub search: String,
    pub empty: String,
}

impl Default for FilterChipWords {
    fn default() -> Self {
        FilterChipWords {
            clear: "Clear {facet}".into(),
            any: "Any".into(),
            more: "+{count}".into(),
            search: "Search".into(),
            empty: "Nothing matches.".into(),
        }
    }
}

/// The order of the chosen values (`order`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChipOrder {
    /// The options' order.
    #[default]
    Options,
    /// The order they were ticked in.
    Picked,
}

/// A filter chip's two stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterChipPart {
    Face,
    Remove,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterChipEvent {
    Ignored,
    Moved,
    /// The menu or the editor opened.
    Opened,
    /// The menu or the editor closed: focus back on the face.
    Closed,
    /// The chosen values changed ([`FilterChipState::selected`], `onSelectedChange`).
    Changed,
    /// A press with neither options nor an editor (`onOpen`): the app opens what it likes.
    Open,
    /// The remove was pressed (`onClear`); with options the choice is cleared too.
    Cleared,
}

/// What lives between frames: the chosen values, the menu, the search, focus and the pointer.
#[derive(Debug, Clone, Default)]
pub struct FilterChipState {
    /// The chosen values, by their `value` (at most one without `multiple`).
    pub selected: Vec<String>,
    /// The menu or the editor is open.
    pub open: bool,
    pub menu: MenuState,
    /// What is typed in the search row.
    pub query: String,
    pub focus: Option<FilterChipPart>,
    pub hover: Option<FilterChipPart>,
    /// Where the search row's caret stands, while it is drawn.
    cursor_at: Option<Position>,
}

impl FilterChipState {
    pub fn new() -> FilterChipState {
        FilterChipState::default()
    }

    pub fn selected<S: Into<String>>(mut self, values: impl IntoIterator<Item = S>) -> Self {
        self.selected = values.into_iter().map(Into::into).collect();
        self
    }

    pub fn focused(mut self, part: Option<FilterChipPart>) -> Self {
        self.focus = part;
        self
    }

    pub fn hovered(mut self, part: Option<FilterChipPart>) -> Self {
        self.hover = part;
        self
    }

    /// Where the terminal's cursor goes: the search row's caret while the menu is open.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at.filter(|_| self.open)
    }
}

/// What a row of the menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Search,
    Any,
    Pick(usize),
    None,
}

/// One filter, on its own.
#[derive(Debug, Clone)]
pub struct FilterChip<'a> {
    look: &'a Look,
    facet: String,
    operator: Option<String>,
    value: Option<String>,
    options: Vec<FilterOption>,
    multiple: bool,
    search: Option<bool>,
    order: ChipOrder,
    editor: bool,
    clearable: bool,
    icon: Option<String>,
    surface: Option<&'a str>,
    words: FilterChipWords,
}

impl<'a> FilterChip<'a> {
    pub fn new(look: &'a Look, facet: impl Into<String>) -> FilterChip<'a> {
        FilterChip {
            look,
            facet: facet.into(),
            operator: None,
            value: None,
            options: Vec::new(),
            multiple: false,
            search: None,
            order: ChipOrder::Options,
            editor: false,
            clearable: false,
            icon: None,
            surface: None,
            words: FilterChipWords::default(),
        }
    }

    /// How it compares (`operator`), said in the quiet ink between the facet and the value.
    pub fn operator(mut self, words: impl Into<String>) -> Self {
        self.operator = Some(words.into());
        self
    }

    /// What it says it is set to (`value`), in place of the chosen labels.
    pub fn value(mut self, words: impl Into<String>) -> Self {
        self.value = Some(words.into());
        self
    }

    /// The facet's values (`options`), which give the chip its own menu.
    pub fn options(mut self, options: impl IntoIterator<Item = FilterOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// Several values at once (`multiple`): check rows, the menu staying open.
    pub fn multiple(mut self, on: bool) -> Self {
        self.multiple = on;
        self
    }

    /// A search row over the values (`search`); left out, on past eight values.
    pub fn search(mut self, on: bool) -> Self {
        self.search = Some(on);
        self
    }

    /// The order of the chosen values (`order`).
    pub fn order(mut self, order: ChipOrder) -> Self {
        self.order = order;
        self
    }

    /// A press opens the app's editor under the chip (`editor`), in place of a menu.
    pub fn editor(mut self, on: bool) -> Self {
        self.editor = on;
        self
    }

    /// A set chip ends in the remove button (`onClear`).
    pub fn clearable(mut self, on: bool) -> Self {
        self.clearable = on;
        self
    }

    /// A glyph before the facet (`icon`).
    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    /// The surface it stands on (`card`, `sidebar`, `popover`): its grounds read flatOn there.
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn words(mut self, words: FilterChipWords) -> Self {
        self.words = words;
        self
    }

    fn label_of(&self, value: &str) -> String {
        self.options
            .iter()
            .find(|o| o.value == value)
            .map_or_else(|| value.to_string(), |o| o.label.clone())
    }

    /// The chosen values in the chip's order.
    fn chosen(&self, state: &FilterChipState) -> Vec<String> {
        match self.order {
            ChipOrder::Picked => state.selected.clone(),
            ChipOrder::Options => {
                let mut v: Vec<String> = self
                    .options
                    .iter()
                    .filter(|o| state.selected.contains(&o.value))
                    .map(|o| o.value.clone())
                    .collect();
                let rest: Vec<String> = state.selected.iter().filter(|s| !v.contains(s)).cloned().collect();
                v.extend(rest);
                v
            }
        }
    }

    /// The value's whole, as the chip says it: the app's value, or the chosen labels.
    pub fn said(&self, state: &FilterChipState) -> Option<String> {
        if let Some(v) = &self.value {
            return Some(v.clone());
        }
        let labels: Vec<String> = self.chosen(state).iter().map(|v| self.label_of(v)).collect();
        match labels.len() {
            0 => None,
            1 | 2 => Some(labels.join(", ")),
            n => Some(format!(
                "{} {}",
                labels[0],
                self.words.more.replace("{count}", &(n - 1).to_string())
            )),
        }
    }

    fn is_set(&self, state: &FilterChipState) -> bool {
        self.said(state).is_some()
    }

    fn removes(&self, state: &FilterChipState) -> bool {
        self.clearable && self.is_set(state)
    }

    /// Its stops: the face, then the remove of a set chip.
    pub fn stops(&self, state: &FilterChipState) -> Vec<FilterChipPart> {
        let mut s = vec![FilterChipPart::Face];
        if self.removes(state) {
            s.push(FilterChipPart::Remove);
        }
        s
    }

    fn face_words(&self, state: &FilterChipState) -> Face {
        let said = self.said(state).map(|v| {
            (
                self.operator.clone().unwrap_or_default(),
                text::truncate(&v, cols(192.0) as usize, self.look.glyphs().ellipsis),
            )
        });
        Face {
            facet: self.facet.clone(),
            icon: self.icon.clone(),
            said,
            remove: self.removes(state),
        }
    }

    /// Its width in columns.
    pub fn width(&self, state: &FilterChipState) -> u16 {
        self.face_words(state).width(self.look)
    }

    fn searches(&self) -> bool {
        !self.options.is_empty() && self.search.unwrap_or(self.options.len() > SEARCH_PAST)
    }

    /// The menu's rows and what each does.
    fn rows(&self, state: &FilterChipState) -> (Vec<PopupRow>, Vec<Act>) {
        let mut rows = Vec::new();
        let mut acts = Vec::new();
        let mut push = |r: PopupRow, a: Act| {
            rows.push(r);
            acts.push(a);
        };
        if self.searches() {
            push(PopupRow::Label(String::new()), Act::Search);
        }
        let q = state.query.to_lowercase();
        let shown: Vec<usize> = (0..self.options.len())
            .filter(|&k| q.is_empty() || self.options[k].label.to_lowercase().contains(&q))
            .collect();
        if shown.is_empty() {
            push(PopupRow::Label(self.words.empty.clone()), Act::None);
            return (rows, acts);
        }
        if !self.multiple && q.is_empty() {
            push(
                PopupRow::Item(Item::new(self.words.any.clone()).radio(state.selected.is_empty())),
                Act::Any,
            );
            push(PopupRow::Separator, Act::None);
        }
        for k in shown {
            let o = &self.options[k];
            let on = state.selected.contains(&o.value);
            let mut item = Item::new(o.label.clone());
            item = if self.multiple { item.check(on) } else { item.radio(on) };
            if let Some(g) = &o.icon {
                item = item.icon(g.clone());
            }
            item.icon_color = o.icon_color.clone();
            push(PopupRow::Item(item), Act::Pick(k));
        }
        (rows, acts)
    }

    fn dropdown(&self, state: &FilterChipState) -> DropdownMenu<'a> {
        let (rows, _) = self.rows(state);
        let min = if self.searches() { cols(288.0) } else { 0 };
        DropdownMenu::new(self.look, rows).min_width(self.width(state).max(min).min(cols(320.0)))
    }

    /// Where the app draws its editor, for the chip drawn in `area`, in `window`: 320 px (38
    /// columns) under the chip, lined up with its start, over it where there is no room below.
    pub fn editor_area(&self, window: Rect, area: Rect, height: u16) -> Rect {
        let w = cols(320.0).min(window.width);
        let x = area.x.min(window.right().saturating_sub(w));
        let below = area.y + 1;
        let y = if below + height <= window.bottom() {
            below
        } else {
            area.y.saturating_sub(height)
        };
        Rect::new(x, y, w, height.min(window.height))
    }

    fn open(&self, state: &mut FilterChipState, last: bool) -> FilterChipEvent {
        if self.options.is_empty() && !self.editor {
            return FilterChipEvent::Open;
        }
        state.open = true;
        state.query.clear();
        if !self.editor {
            let (rows, acts) = self.rows(state);
            let s = stops(&rows);
            let first = acts
                .iter()
                .position(|a| matches!(a, Act::Pick(k) if state.selected.contains(&self.options[*k].value)))
                .filter(|p| s.contains(p));
            state.menu = MenuState {
                open: true,
                highlight: first.unwrap_or_else(|| if last { s.last() } else { s.first() }.copied().unwrap_or(0)),
                sub: None,
            };
        }
        FilterChipEvent::Opened
    }

    fn close(&self, state: &mut FilterChipState) -> FilterChipEvent {
        state.open = false;
        state.menu = MenuState::default();
        state.query.clear();
        state.focus = Some(FilterChipPart::Face);
        FilterChipEvent::Closed
    }

    fn clear(&self, state: &mut FilterChipState) -> FilterChipEvent {
        state.selected.clear();
        state.focus = Some(FilterChipPart::Face);
        FilterChipEvent::Cleared
    }

    fn act(&self, state: &mut FilterChipState, act: Act) -> FilterChipEvent {
        match act {
            Act::Any => {
                state.selected.clear();
                self.close(state);
                FilterChipEvent::Changed
            }
            Act::Pick(k) => {
                let v = self.options[k].value.clone();
                if self.multiple {
                    if let Some(at) = state.selected.iter().position(|s| *s == v) {
                        state.selected.remove(at);
                    } else {
                        state.selected.push(v);
                    }
                } else {
                    state.selected = vec![v];
                    self.close(state);
                }
                FilterChipEvent::Changed
            }
            _ => FilterChipEvent::Ignored,
        }
    }

    /// A key while a stop has focus or the menu is open.
    pub fn handle(&self, state: &mut FilterChipState, key: KeyPress) -> FilterChipEvent {
        if key.ctrl || key.alt {
            return FilterChipEvent::Ignored;
        }
        if state.open {
            if key.is(Key::Escape) || key.key == Key::Tab || key.key == Key::BackTab {
                return self.close(state);
            }
            if self.editor {
                return FilterChipEvent::Ignored;
            }
            if self.searches() {
                match key.key {
                    Key::Char(c) => {
                        state.query.push(c);
                        return self.refilter(state);
                    }
                    Key::Backspace => {
                        state.query.pop();
                        return self.refilter(state);
                    }
                    _ => {}
                }
            }
            let (rows, acts) = self.rows(state);
            // Space picks or ticks; with a search it types, so Enter alone does.
            if self.searches() && key.key == Key::Char(' ') {
                return FilterChipEvent::Ignored;
            }
            return match handle(&rows, &mut state.menu.highlight, key, false) {
                crate::popup::PopupEvent::Moved => FilterChipEvent::Moved,
                crate::popup::PopupEvent::Closed => self.close(state),
                crate::popup::PopupEvent::Chosen(k) => self.act(state, acts.get(k).copied().unwrap_or(Act::None)),
                _ => FilterChipEvent::Ignored,
            };
        }
        let press = matches!(key.key, Key::Enter | Key::Char(' '));
        match state.focus {
            Some(FilterChipPart::Remove) if press && self.removes(state) => self.clear(state),
            Some(FilterChipPart::Face) | None if press => self.open(state, false),
            Some(FilterChipPart::Face) | None
                if key.key == Key::Down && !self.options.is_empty() && !self.searches() =>
            {
                self.open(state, false)
            }
            _ => FilterChipEvent::Ignored,
        }
    }

    fn refilter(&self, state: &mut FilterChipState) -> FilterChipEvent {
        let (rows, _) = self.rows(state);
        state.menu.highlight = stops(&rows).first().copied().unwrap_or(0);
        FilterChipEvent::Moved
    }

    /// The stop at `at` on the chip drawn in `area`.
    pub fn part_at(&self, area: Rect, at: Position, state: &FilterChipState) -> Option<FilterChipPart> {
        let w = self.width(state).min(area.width);
        if at.y != area.y || at.x < area.x || at.x >= area.x + w {
            return None;
        }
        if self.removes(state) && at.x + 3 >= area.x + w {
            return Some(FilterChipPart::Remove);
        }
        Some(FilterChipPart::Face)
    }

    /// A pointer event on the chip drawn in `area` and its menu, in `window`.
    pub fn pointer(&self, state: &mut FilterChipState, window: Rect, area: Rect, p: Pointer) -> FilterChipEvent {
        let anchor = Rect::new(area.x, area.y, self.width(state).min(area.width), 1);
        if state.open && !self.editor {
            let menu = self.dropdown(state);
            let (box_, _) = menu.areas(window, anchor, &state.menu);
            if let Some((row, _)) = menu.hit(window, anchor, p.at, &state.menu) {
                if p.kind == PointerKind::Press {
                    let (_, acts) = self.rows(state);
                    state.menu.highlight = row;
                    return self.act(state, acts.get(row).copied().unwrap_or(Act::None));
                }
                state.menu.highlight = row;
                return FilterChipEvent::Moved;
            }
            if p.kind == PointerKind::Press && !box_.contains(p.at) {
                let was_face = anchor.contains(p.at);
                self.close(state);
                if !was_face {
                    state.focus = None;
                }
                return FilterChipEvent::Closed;
            }
            return FilterChipEvent::Ignored;
        }
        let part = self.part_at(area, p.at, state);
        match p.kind {
            PointerKind::Move => {
                let was = state.hover;
                state.hover = part;
                if was == part {
                    FilterChipEvent::Ignored
                } else {
                    FilterChipEvent::Moved
                }
            }
            PointerKind::Press => match part {
                Some(FilterChipPart::Remove) => self.clear(state),
                Some(FilterChipPart::Face) if state.open => self.close(state),
                Some(FilterChipPart::Face) => {
                    state.focus = Some(FilterChipPart::Face);
                    self.open(state, false)
                }
                None => FilterChipEvent::Ignored,
            },
            _ => FilterChipEvent::Ignored,
        }
    }

    /// What the status line says: the remove's words with the facet, or the value's whole.
    pub fn tip(&self, state: &FilterChipState) -> Option<String> {
        match state.hover.or(state.focus) {
            Some(FilterChipPart::Remove) => Some(self.words.clear.replace("{facet}", &self.facet)),
            Some(FilterChipPart::Face) => {
                let said = self.said(state)?;
                Some(match &self.operator {
                    Some(op) => format!("{} {op} {said}", self.facet),
                    None => format!("{}: {said}", self.facet),
                })
            }
            None => None,
        }
    }

    /// Draw the chip in `area` (its first row, its width).
    pub fn render(&self, area: Rect, buf: &mut Buffer, state: &FilterChipState) {
        let face = self.face_words(state);
        let rect = Rect::new(area.x, area.y, face.width(self.look).min(area.width), 1).intersection(buf.area);
        if rect.width < 3 {
            return;
        }
        let lit = if state.open {
            Some("open")
        } else if state.hover == Some(FilterChipPart::Face) {
            Some("hover")
        } else {
            None
        };
        draw_face(
            self.look,
            self.surface,
            buf,
            rect,
            &face,
            lit,
            state.hover == Some(FilterChipPart::Remove),
            if state.open { None } else { state.focus },
        );
    }

    /// Draw the open menu under the chip drawn in `area`, in `window`: last, over the page.
    pub fn render_menu(&self, window: Rect, area: Rect, buf: &mut Buffer, state: &mut FilterChipState) {
        state.cursor_at = None;
        if !state.open || self.editor || self.options.is_empty() {
            return;
        }
        let anchor = Rect::new(area.x, area.y, self.width(state).min(area.width), 1);
        let menu = self.dropdown(state);
        menu.render(window, anchor, buf, &state.menu);
        if !self.searches() {
            return;
        }
        let (box_, _) = menu.areas(window, anchor, &state.menu);
        let box_ = box_.intersection(buf.area);
        if box_.width < 6 || box_.height < 3 {
            return;
        }
        let (rows, _) = self.rows(state);
        let offset = Popup::new(self.look, PopupKind::Menu, &rows).offset_for(box_.height, state.menu.highlight);
        if offset > 0 {
            return;
        }
        // The search row: the magnifier, then what is typed or the placeholder, the caret after.
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let y = box_.y + 1;
        let row = Rect::new(box_.x + 1, y, box_.width - 2, 1);
        let ground = look
            .paint("dropdown-menu.base.rest.popup", "ground")
            .unwrap_or_else(|| look.color("popover"));
        let base = Style::new().bg(t(ground));
        let quiet = look.color("muted-foreground");
        buf.set_string(row.x + 1, y, g.search, base.fg(t(quiet)));
        let x = row.x + 3;
        let room = row.right().saturating_sub(x + 1) as usize;
        let body = TextRole::Body.style(look).bg(t(ground));
        if state.query.is_empty() {
            buf.set_string(
                x,
                y,
                text::truncate(&self.words.search, room, g.ellipsis),
                body.fg(t(quiet)),
            );
            state.cursor_at = Some(Position::new(x, y));
        } else {
            // The end kept in view.
            let keep = room.saturating_sub(1);
            let mut shown: String = state.query.clone();
            while text::width(&shown) > keep {
                shown.remove(0);
            }
            buf.set_string(x, y, &shown, body.fg(t(look.color("popover-foreground"))));
            state.cursor_at = Some(Position::new(x + text::width(&shown) as u16, y));
        }
    }
}

/// A filter chip's words as they are drawn: shared by the filter bar's chips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Face {
    pub facet: String,
    pub icon: Option<String>,
    /// Set: the operator (empty for none) and the value, already cut.
    pub said: Option<(String, String)>,
    /// A set chip ends in the remove's `x`.
    pub remove: bool,
}

impl Face {
    pub(crate) fn width(&self, look: &Look) -> u16 {
        let icon = self.icon.as_ref().map_or(0, |g| text::width(g) + 1);
        let inner = match &self.said {
            Some((op, v)) => {
                let op = if op.is_empty() { 0 } else { text::width(op) + 1 };
                text::width(&self.facet) + 1 + op + text::width(v) + if self.remove { 2 } else { 0 }
            }
            None => text::width(&self.facet) + 1 + text::width(look.glyphs().chevron_down),
        };
        (icon + inner + 2) as u16
    }
}

/// Draw a filter chip into `rect` (one row, its width): its face washed in `lit` (hover or open),
/// its remove under the pointer or not, the focus on a stop. Its remove's cell when it has one.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_face(
    look: &Look,
    surface: Option<&str>,
    buf: &mut Buffer,
    rect: Rect,
    face: &Face,
    lit: Option<&str>,
    remove_hover: bool,
    focus: Option<FilterChipPart>,
) -> Option<Rect> {
    let g = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let on = |key: &str, field: &str| match surface {
        Some(s) => look.paint_on(key, field, s),
        None => look.paint(key, field),
    };
    let set = face.said.is_some();
    let fg = look.color("foreground");
    let quiet = look.color("muted-foreground");
    let variant = if set { "set" } else { "unset" };
    let container = format!("filter-chip.{variant}.rest.container");
    let ground = on(&container, "ground").unwrap_or_else(|| look.color(if set { "accent" } else { "field" }));
    let edge = on(&container, "edge").unwrap_or_else(|| look.color("input"));
    let ink = look.paint(&container, "ink").unwrap_or(fg);
    let piece = |name: &str, state: &str, field: &str, or: Rgba| {
        look.paint(&format!("filter-chip.base.{state}.{name}"), field)
            .unwrap_or(or)
    };
    ends(look, buf, rect, Some(ground), Some(edge));
    let y = rect.y;
    let end = rect.right().saturating_sub(1);
    // The face runs to the column before the remove's (shared by both) when it has one.
    let face_end = if set && face.remove {
        end.saturating_sub(2)
    } else {
        rect.right()
    };
    let face_ground = lit
        .and_then(|s| on(&format!("filter-chip.{variant}.{s}.face"), "ground"))
        .unwrap_or(ground);
    for x in rect.x..face_end.min(rect.right()) {
        buf[(x, y)].set_bg(t(face_ground));
    }
    let base = Style::new().bg(t(face_ground));
    let body = TextRole::Body.style(look).patch(base);
    let mut x = rect.x + 1;
    let facet_ink = if set { piece("facet", "rest", "ink", quiet) } else { ink };
    if let Some(icon) = &face.icon {
        x = put(buf, x, y, end, icon, base.fg(t(facet_ink)));
        x += 1;
    }
    x = put(buf, x, y, end, &face.facet, body.fg(t(facet_ink)));
    let mut remove = None;
    match &face.said {
        Some((op, v)) => {
            if !op.is_empty() {
                let op_ink = piece("operator", "rest", "ink", quiet);
                x = put(buf, x + 1, y, end, op, body.fg(t(op_ink)));
            }
            let value_end = if face.remove { end.saturating_sub(2) } else { end };
            put(
                buf,
                x + 1,
                y,
                value_end,
                v,
                TextRole::Label
                    .style(look)
                    .patch(base)
                    .fg(t(piece("value", "rest", "ink", fg))),
            );
            if face.remove {
                let r = Rect::new(end.saturating_sub(1), y, 1, 1);
                let (rs, ri) = if remove_hover { ("hover", fg) } else { ("rest", quiet) };
                let remove_ink = piece("remove", rs, "ink", ri);
                let remove_ground = if remove_hover {
                    on("filter-chip.base.hover.remove", "ground").unwrap_or(ground)
                } else {
                    ground
                };
                buf[(r.x - 1, y)].set_bg(t(remove_ground));
                buf[(r.x, y)]
                    .set_symbol(g.close)
                    .set_style(Style::new().bg(t(remove_ground)).fg(t(remove_ink)));
                remove = Some(r);
            }
        }
        None => {
            let chevron = piece("chevron", "rest", "ink", quiet);
            put(buf, x + 1, y, end, g.chevron_down, base.fg(t(chevron)));
        }
    }
    let ring_c = look.color("ring");
    let bare = look.depth() == Depth::None;
    match focus {
        Some(FilterChipPart::Face) => {
            if bare {
                // Without color, the face in reverse video.
                for x in rect.x..face_end.min(rect.right()) {
                    buf[(x, y)].modifier.insert(Modifier::REVERSED);
                }
            } else {
                ring(look, buf, rect, ring_c);
            }
        }
        Some(FilterChipPart::Remove) => {
            if let Some(r) = remove {
                if bare {
                    buf[(r.x, y)].modifier.insert(Modifier::REVERSED);
                } else {
                    buf[(r.x - 1, y)].set_symbol(g.ring_start).set_fg(t(ring_c));
                    buf[(r.x + 1, y)].set_symbol(g.ring_end).set_fg(t(ring_c));
                }
            }
        }
        None => {}
    }
    remove
}
