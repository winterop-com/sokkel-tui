//! Rail, from sokkel-design `parts/rail`.
//!
//! The app's places down the window's start: a head with the mark and the name, groups of entries,
//! and a foot cell for the account. Collapsed, it is its icons alone, each named in the status line
//! while it has focus. Below md it is a drawer over the content, drawn expanded.
//!
//! In cells (the part's `cells` note) the rail is 29 columns (24 to 43), collapsed 7; entries are
//! one row at both densities, a column of padding at each end. The active entry's bar is
//! `focus-mark` in its edge color at its first column, then the icon, a gap, the label, and a count
//! or a dot at the end. A group's title is upper case in `faint`, after a blank row at regular. The
//! rail's edge is a column of the track glyph in `sidebar-border`. Keyboard focus on an entry is
//! `focus-mark` in `ring` at its start (open-questions T4, as decided for rows).
//!
//! Groups, entries with icon, label, count, unread dot and status dot, descriptions, parents and
//! their flyouts, the active entry, collapsed, strip and drawer forms, the head, the foot cell and
//! the edge. A strip without its labels ([`Rail::labels`] false) is the collapsed rail's form at
//! the collapsed width, its tile still the link home ([`Rail::home`]); in either strip the account
//! draws its compact face (`stripAccount`): its tile alone, centered, its name in the status line
//! while it has focus, its menu opening beside the strip, level with the foot. A body ([`Rail::body`]): the app's content in the expanded rail, in place of the groups
//! under a back row (`places` behind, the default; the back row says [`RailWords::places`]), or
//! under them (`places` above); the app draws it in [`RailLayout::body`]. Collapsed or a strip, the
//! rail shows its places, the body kept as it was.
//!
//! Which parents are unfolded is the app's ([`RailEntry::parent`]); a [`RailFolds`] keeps it as
//! the spec's `expanded` says: a parent that is or holds the active entry starts unfolded, one the
//! active entry moves to or into later unfolds ([`RailFolds::follow`]), the others staying as the
//! reader left them ([`RailFolds::toggle`]); [`Rail::folds`] draws them so.
//!
//! Reordering (`onReorder`, [`RailGroup::reorder`]): in cells `,` moves the focused entry a place
//! up in its group and `.` a place down, in place of Alt with ArrowUp and ArrowDown (principle 17,
//! `index.json`'s cell rules), focus staying on it; a parent moves with its children, a child among
//! its parent's. The rail draws the order it is given: the move is a [`RailMove`] the app applies
//! to its list ([`RailMove::apply`]), and the status line says it ([`Rail::moved`], sortable-grid's
//! `moved`). The grip and a drag are not drawn: the keys reach every move.
//!
//! The foot's items besides the account ([`Rail::foot_items`], `cells.pieces.footCell`): one row
//! each, stacked up from the foot row in the order given, the account (or else the last item) on
//! the foot row, no blank row between, the foot cell's rule over the topmost at regular. Collapsed
//! and in a strip an item is its icon alone, centered, named in the status line while it has focus
//! ([`Rail::foot_tip`]), `focus-mark` in `ring` at its row's start as on an icon entry; expanded,
//! its icon and its label as an entry's.
//!
//! The app's own list (a chat or notes app's sidebar), as the cells note reads its four options:
//!
//! - A group's [`RailTitleStyle::Sentence`] title: as written, in the label role and
//!   `muted-foreground` rather than faint, from the entries' icon column (`sentenceTitle`);
//!   collapsed, the rule in its place as for a caps title.
//! - A parent's open icon ([`RailEntry::open_icon`]): drawn in its icon's column while it is
//!   unfolded, and no chevron at its end. On a parent with a page of its own
//!   ([`RailEntry::own_page`]) that column is its fold button (`foldButton`), a stop of its own after
//!   the row: Enter or Space folds it ([`crate::app::ShellApp::fold`]), `focus-mark` in `ring` at the
//!   row's first column while it has focus, and the status line says the parent's label and what
//!   Enter does to it in words, "Unfold" while it is folded and "Fold" while it is open
//!   ([`RailWords::unfold`], [`RailWords::fold`], `foldingRail.unfold` and `foldingRail.fold`).
//!   Collapsed and in a strip, its icon.
//! - An entry's menu ([`RailEntry::actions`], the spec's `actions`): the more button, `ellipsis`
//!   with a column either side over the row's last three columns (three before a chevron), shown
//!   while the row has hover, keyboard focus or its menu open, the label cut a column before it and
//!   the count or dot hidden under it. It is always a stop after the entry (and its fold button),
//!   named "Actions for {item}" ([`RailWords::actions`]) in the status line; Enter, Space or Down
//!   opens the items under the row ([`Rail::entry_menu`], parts/dropdown-menu's cells, its end at
//!   the row's end, 192 px), focus on the first; Escape closes it, focus back on the button. A
//!   terminal's right button is its own: the button is the menu's only way. Expanded rows and
//!   children only.
//! - [`RailActiveStyle::Wash`] (`activeStyle` wash): the place shown on its wash alone
//!   (`washEntry`), no bar glyph, the first column blank but for keyboard focus's `focus-mark`.
//!
//! A row under the pointer ([`Rail::hover`]) takes the hover ground, and a parent unfolded over the
//! place shown is holding: its label in `foreground` at 450, for either style.

use crate::cells::{by_density, cols};
use crate::look::{Depth, Look, Rgba};
use crate::menu::DropdownMenu;
use crate::popup::{MenuAlign, PopupRow};
use crate::sortable_grid::SortableWords;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Clear, Widget};

/// Which parents of a rail are unfolded, by label (`expanded`), kept by the app between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RailFolds {
    open: std::collections::HashSet<String>,
    /// The active entry last followed, by its group and label.
    active: Option<(usize, String)>,
}

impl RailFolds {
    pub fn new() -> RailFolds {
        RailFolds::default()
    }

    /// The parents unfolded at the start besides the active one's (`defaultExpanded`).
    pub fn unfolded<S: Into<String>>(mut self, labels: impl IntoIterator<Item = S>) -> Self {
        self.open.extend(labels.into_iter().map(Into::into));
        self
    }

    pub fn is_open(&self, label: &str) -> bool {
        self.open.contains(label)
    }

    /// Fold or unfold a parent, as the reader asked: whether it is open now.
    pub fn toggle(&mut self, label: &str) -> bool {
        if !self.open.remove(label) {
            self.open.insert(label.to_string());
        }
        self.is_open(label)
    }

    pub fn set(&mut self, label: &str, open: bool) {
        if open {
            self.open.insert(label.to_string());
        } else {
            self.open.remove(label);
        }
    }

    /// Follow the active entry of `groups`: the first time, and whenever it has moved since, the
    /// parent that is it or holds it unfolds; the others stay as they are. Whether one unfolded.
    pub fn follow(&mut self, groups: &[RailGroup]) -> bool {
        let mut found = None;
        for (g, group) in groups.iter().enumerate() {
            let mut parent: Option<&str> = None;
            for e in &group.entries {
                if e.depth == 0 {
                    parent = e.parent.is_some().then_some(e.label.as_str());
                }
                // A pressed entry is not a place: the place shown alone is followed.
                if e.is_place_shown() {
                    let holder = if e.parent.is_some() {
                        Some(e.label.as_str())
                    } else if e.depth > 0 {
                        parent
                    } else {
                        None
                    };
                    found = Some(((g, e.label.clone()), holder.map(String::from)));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let Some((active, holder)) = found else {
            return false;
        };
        if self.active.as_ref() == Some(&active) {
            return false;
        }
        self.active = Some(active);
        match holder {
            Some(h) => self.open.insert(h),
            None => false,
        }
    }
}

/// One place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailEntry {
    pub label: String,
    /// The glyph the app draws for it, in the look's character set.
    pub icon: Option<String>,
    pub count: Option<String>,
    pub unread: bool,
    /// The place shown, or for a press entry what it chose shown beside it (pressed).
    pub active: bool,
    /// A press (`onSelect` in place of `href`): it acts, changing no place, and while active it
    /// is pressed, marked more quietly than the place shown.
    pub press: bool,
    /// A line under the label, while the rail is expanded.
    pub description: Option<String>,
    /// 0 for a place of its own; 1 for an entry under the parent before it.
    pub depth: u8,
    /// A parent: `Some(open)`, its children shown under it while open.
    pub parent: Option<bool>,
    /// A status dot in a tone at its end (an instance that is down), its word for the status line.
    pub status: Option<(crate::table::StatusTone, String)>,
    /// A parent's icon while it is unfolded (`openIcon`), in place of its chevron.
    pub open_icon: Option<String>,
    /// A parent with a page of its own (`href`): a press on its row goes there, and with an open
    /// icon its icon column is the button that folds it.
    pub own_page: bool,
    /// Its menu's items (`actions`), from its more button; none, or only separators, for no menu.
    pub actions: Vec<PopupRow>,
}

impl RailEntry {
    pub fn new(label: impl Into<String>) -> RailEntry {
        RailEntry {
            label: label.into(),
            icon: None,
            count: None,
            unread: false,
            active: false,
            press: false,
            description: None,
            depth: 0,
            parent: None,
            status: None,
            open_icon: None,
            own_page: false,
            actions: Vec::new(),
        }
    }

    /// A parent's icon while it is unfolded (`openIcon`, a folder that opens): drawn in its icon's
    /// column, and no chevron at its end.
    pub fn open_icon(mut self, glyph: impl Into<String>) -> Self {
        self.open_icon = Some(glyph.into());
        self
    }

    /// A parent with a page of its own (`href`): its row goes there as any place's does
    /// ([`crate::app::ShellApp::entry`]); with an [`RailEntry::open_icon`] its icon column is the
    /// fold button, a stop of its own after the row ([`crate::app::ShellApp::fold`]).
    pub fn own_page(mut self) -> Self {
        self.own_page = true;
        self
    }

    /// Its menu's items (`actions`, the app's `DataAction`s as parts/tree's row actions take them):
    /// the more button at the row's end opens them. None, or only separators, draws no menu.
    pub fn actions(mut self, rows: impl IntoIterator<Item = PopupRow>) -> Self {
        self.actions = rows.into_iter().collect();
        self
    }

    /// Whether it has a menu: an item that is not a separator.
    pub fn has_menu(&self) -> bool {
        self.actions.iter().any(|r| !matches!(r, PopupRow::Separator))
    }

    /// The glyph in its icon's column: the open icon while it is an unfolded parent.
    fn mark(&self) -> Option<&str> {
        match (&self.open_icon, self.parent) {
            (Some(open), Some(true)) => Some(open),
            _ => self.icon.as_deref().or(self.open_icon.as_deref()),
        }
    }

    /// The chevron at its end: a parent without an open icon.
    fn chevron(&self) -> bool {
        self.parent.is_some() && self.open_icon.is_none()
    }

    /// A line under the label, shown while the rail is expanded.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// A parent of the entries after it that are [`RailEntry::child`]: its chevron folds them,
    /// `open` showing them. A press on it comes to the app as its entry; the app folds it.
    pub fn parent(mut self, open: bool) -> Self {
        self.parent = Some(open);
        self
    }

    /// A status dot at its end in `tone`'s color, `word` saying it (fail, warn) where the dot
    /// cannot: a collapsed entry's tip, a reader without color.
    pub fn status(mut self, tone: crate::table::StatusTone, word: impl Into<String>) -> Self {
        self.status = Some((tone, word.into()));
        self
    }

    /// An entry under the parent before it, lined up under the parent's label.
    pub fn child(mut self) -> Self {
        self.depth = 1;
        self
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    pub fn count(mut self, count: impl Into<String>) -> Self {
        self.count = Some(count.into());
        self
    }

    pub fn unread(mut self) -> Self {
        self.unread = true;
        self
    }

    pub fn active(mut self) -> Self {
        self.active = true;
        self
    }

    /// A press entry (`onSelect`, no `href`): what it chooses (a panel, a column beside the
    /// strip) is shown beside the place, which it never changes. While [`RailEntry::active`] it
    /// is pressed: the accent on its icon alone, no wash and no bar.
    pub fn press(mut self) -> Self {
        self.press = true;
        self
    }

    /// The place shown: active and no press.
    pub fn is_place_shown(&self) -> bool {
        self.active && !self.press
    }

    /// A press entry while active (the spec's `pressed`).
    pub fn is_pressed(&self) -> bool {
        self.active && self.press
    }
}

/// A group of places, titled or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailGroup {
    pub title: Option<String>,
    pub entries: Vec<RailEntry>,
    /// Its entries move a place from the keyboard (`onReorder`): `,` and `.` in cells.
    pub reorder: bool,
    /// How its title is written (`titleStyle`).
    pub title_style: RailTitleStyle,
}

/// How a group's title is written (`titleStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RailTitleStyle {
    /// Upper case in faint, small and tracked: the app's sections.
    #[default]
    Caps,
    /// As written, in the label role and `muted-foreground`, from the entries' icon column: pinned
    /// items or projects rather than the app's sections.
    Sentence,
}

/// How the place shown is marked (`activeStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RailActiveStyle {
    /// The bar (`focus-mark` in the accent at the row's first column) over the wash.
    #[default]
    Bar,
    /// The wash alone (`washEntry`): the first column blank.
    Wash,
}

impl RailGroup {
    pub fn new(title: Option<&str>, entries: impl IntoIterator<Item = RailEntry>) -> RailGroup {
        RailGroup {
            title: title.map(String::from),
            entries: entries.into_iter().collect(),
            reorder: false,
            title_style: RailTitleStyle::Caps,
        }
    }

    /// Its title written as given (`titleStyle`), or upper case (the default).
    pub fn title_style(mut self, style: RailTitleStyle) -> Self {
        self.title_style = style;
        self
    }

    /// The reader puts its entries in order (`onReorder`): `,` moves the focused entry a place up,
    /// `.` a place down. The app hears each move ([`RailMove`]) and applies it to its list.
    pub fn reorder(mut self) -> Self {
        self.reorder = true;
        self
    }

    /// Apply a move the rail asked for to these entries.
    pub fn apply(&mut self, m: &RailMove) {
        m.apply(&mut self.entries);
    }
}

/// An entry moved a place in its group (`onReorder`): from where to where in the group's entries,
/// with the rows that go with it (a parent's children).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailMove {
    pub group: usize,
    /// The entry's place in its group's entries before the move, and after it.
    pub from: usize,
    pub to: usize,
    /// The rows that move: the entry, and a parent's children under it.
    pub len: usize,
    /// The entry's label, for what the move says.
    pub label: String,
    /// Its place among its siblings after the move, from 1, and how many they are.
    pub place: usize,
    pub count: usize,
}

impl RailMove {
    /// Apply it to a list in the group's order (the app's own, or [`RailGroup::entries`]).
    pub fn apply<T>(&self, items: &mut [T]) {
        crate::sortable_grid::move_span(items, self.from, self.to, self.len);
    }
}

/// One of the foot's items besides the account (an add button, say): its icon and the label it
/// is named by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailFootItem {
    pub icon: String,
    pub label: String,
}

impl RailFootItem {
    pub fn new(icon: impl Into<String>, label: impl Into<String>) -> RailFootItem {
        RailFootItem {
            icon: icon.into(),
            label: label.into(),
        }
    }
}

/// The account in the foot cell: its tile's letter, its tile's color token, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailFoot {
    pub letter: String,
    pub color: String,
    pub name: String,
}

/// The words a rail says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailWords {
    pub collapse: String,
    pub expand: String,
    pub resize: String,
    pub unread: String,
    pub places: String,
    /// An entry's more button: "Actions for {item}" (`rail.actions`).
    pub actions: String,
    /// What Enter does on an open parent's fold button: "Fold" (`foldingRail.fold`).
    pub fold: String,
    /// What Enter does on a folded parent's fold button: "Unfold" (`foldingRail.unfold`).
    pub unfold: String,
}

impl Default for RailWords {
    fn default() -> Self {
        RailWords {
            collapse: "Collapse the navigation".into(),
            expand: "Expand the navigation".into(),
            resize: "Resize the navigation".into(),
            unread: "Unread".into(),
            places: "All places".into(),
            actions: "Actions for {item}".into(),
            fold: "Fold".into(),
            unfold: "Unfold".into(),
        }
    }
}

impl RailWords {
    /// A word by its message id (`rail.collapse`, `rail.places`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "rail.collapse" => &self.collapse,
            "rail.expand" => &self.expand,
            "rail.resize" => &self.resize,
            "rail.unread" => &self.unread,
            "rail.places" => &self.places,
            "rail.actions" => &self.actions,
            "foldingRail.fold" => &self.fold,
            "foldingRail.unfold" => &self.unfold,
            _ => return None,
        })
    }

    /// The more button's name for the entry labeled `item`.
    pub fn actions_for(&self, item: &str) -> String {
        self.actions.replace("{item}", item)
    }
}

/// Where the rail put its entries, by group and place, for focus stops and presses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RailLayout {
    pub entries: Vec<((usize, usize), Rect)>,
    /// The fold buttons (a parent's icon column, with an open icon and a page of its own), by
    /// group and place: each a stop after its entry.
    pub folds: Vec<((usize, usize), Rect)>,
    /// The more buttons of the entries with a menu, by group and place: each a stop after its
    /// entry and its fold button, drawn while its row has hover or focus or its menu is open.
    pub more: Vec<((usize, usize), Rect)>,
    /// The control that collapses the rail, or, collapsed, the head that expands it.
    pub collapse: Option<Rect>,
    /// The account control in the foot cell: a press opens the account menu.
    pub account: Option<Rect>,
    /// The foot's other items, by their place, stacked up from the foot row.
    pub foot_items: Vec<(usize, Rect)>,
    /// The link home (`markHref`): the expanded head's mark and name, or a strip's tile.
    pub home: Option<Rect>,
    /// The row that shows the places again, over a body with its places behind it.
    pub back: Option<Rect>,
    /// The body's title row, where it has one.
    pub body_title: Option<Rect>,
    /// The body's room, for the app to draw in.
    pub body: Option<Rect>,
}

/// Where a rail's body keeps its places (`body.places`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BodyPlaces {
    /// Behind a back row at the top: the body or the places, one at a time.
    #[default]
    Behind,
    /// Over the body: both at once, no back row.
    Above,
}

/// What an expanded rail with a body shows (`view`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RailView {
    Places,
    #[default]
    Body,
}

/// App content the expanded rail holds (`body`): a tree with its search, say.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RailBody {
    pub title: Option<String>,
    pub places: BodyPlaces,
}

impl RailBody {
    pub fn new() -> RailBody {
        RailBody::default()
    }

    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = Some(words.into());
        self
    }

    pub fn places(mut self, places: BodyPlaces) -> Self {
        self.places = places;
        self
    }
}

/// The app's places.
#[derive(Debug, Clone)]
pub struct Rail<'a> {
    look: &'a Look,
    mark: String,
    name: String,
    groups: Vec<RailGroup>,
    collapsed: bool,
    collapsible: bool,
    foot: Option<RailFoot>,
    foot_items: Vec<RailFootItem>,
    foot_focused: Option<usize>,
    focused: Option<(usize, usize)>,
    words: RailWords,
    move_words: SortableWords,
    pub(crate) size: Option<u16>,
    edge_shown: bool,
    strip: bool,
    labels: bool,
    home: Option<String>,
    fit: bool,
    cut: crate::text::Cut,
    body: Option<RailBody>,
    view: RailView,
    back_focused: bool,
    active_style: RailActiveStyle,
    ribbon: bool,
    hover: Option<Position>,
    fold_focused: Option<(usize, usize)>,
    more_focused: Option<(usize, usize)>,
    menu_open: Option<(usize, usize)>,
}

impl<'a> Rail<'a> {
    pub fn new(look: &'a Look, mark: impl Into<String>, name: impl Into<String>) -> Rail<'a> {
        Rail {
            look,
            mark: mark.into(),
            name: name.into(),
            groups: Vec::new(),
            collapsed: false,
            collapsible: false,
            foot: None,
            foot_items: Vec::new(),
            foot_focused: None,
            focused: None,
            words: RailWords::default(),
            move_words: SortableWords::default(),
            size: None,
            edge_shown: false,
            strip: false,
            labels: true,
            home: None,
            fit: false,
            cut: crate::text::Cut::End,
            body: None,
            view: RailView::Body,
            back_focused: false,
            active_style: RailActiveStyle::Bar,
            ribbon: false,
            hover: None,
            fold_focused: None,
            more_focused: None,
            menu_open: None,
        }
    }

    /// How the place shown is marked (`activeStyle`): the bar over the wash (the default), or the
    /// wash alone.
    pub fn active_style(mut self, style: RailActiveStyle) -> Self {
        self.active_style = style;
        self
    }

    /// An editor's ribbon (`ribbon`): its presses switch a column beside it (a [`crate::SubNav`])
    /// and carry the selection. A press while active wears the active paints of its form (the
    /// icon entry's or strip tile's wash, an expanded row's wash and bar) in place of the pressed
    /// ones, and no place, nor a parent holding it, is marked as shown, whatever its `active`
    /// says: with the column folded nothing is marked.
    pub fn ribbon(mut self, on: bool) -> Self {
        self.ribbon = on;
        self
    }

    /// Where the pointer is, in a terminal that reports its motion: the row under it takes the
    /// hover ground and shows its more button.
    pub fn hover(mut self, at: Option<Position>) -> Self {
        self.hover = at;
        self
    }

    /// The fold button with keyboard focus, by its parent's group and place.
    pub fn fold_focused(mut self, entry: Option<(usize, usize)>) -> Self {
        self.fold_focused = entry;
        self
    }

    /// The more button with keyboard focus, by its entry's group and place.
    pub fn more_focused(mut self, entry: Option<(usize, usize)>) -> Self {
        self.more_focused = entry;
        self
    }

    /// The entry whose menu is open: its more button shows, on the open ground.
    pub fn menu_open(mut self, entry: Option<(usize, usize)>) -> Self {
        self.menu_open = entry;
        self
    }

    /// An entry by its group and place.
    pub fn entry(&self, group: usize, entry: usize) -> Option<&RailEntry> {
        self.groups.get(group)?.entries.get(entry)
    }

    /// An entry's menu (`actions`), where it has one: parts/dropdown-menu, 192 wide, its end at
    /// the more button's end. Open it under the more button ([`RailLayout::more`]).
    pub fn entry_menu(&self, group: usize, entry: usize) -> Option<DropdownMenu<'a>> {
        let e = self.entry(group, entry).filter(|e| e.has_menu())?;
        Some(
            DropdownMenu::new(self.look, e.actions.clone())
                .align(MenuAlign::End)
                .min_width(cols(192.0)),
        )
    }

    /// The expanded rail's rows, where fold buttons and menus are drawn: not collapsed, no strip.
    fn rows_expanded(&self) -> bool {
        !self.collapsed && !self.strip
    }

    /// Whether a parent's icon column is its fold button: an open icon and a page of its own, in
    /// the expanded rail.
    fn folds_by_icon(&self, entry: &RailEntry) -> bool {
        self.rows_expanded() && entry.parent.is_some() && entry.open_icon.is_some() && entry.own_page
    }

    /// Whether the place shown is among a parent's children: the parent is holding it.
    fn holds_active(group: &RailGroup, parent: usize) -> bool {
        group
            .entries
            .iter()
            .skip(parent + 1)
            .take_while(|e| e.depth > 0)
            .any(RailEntry::is_place_shown)
    }

    /// The more button over an expanded row: its last three columns, three before a chevron.
    fn more_rect(entry: &RailEntry, row: Rect) -> Rect {
        let end = row.right().saturating_sub(if entry.chevron() { 2 } else { 0 });
        Rect::new(end.saturating_sub(3), row.y, 3, 1)
    }

    /// Whether an entry's more button shows: its row has hover or keyboard focus (its own, its
    /// fold button's or the button's), or its menu is open.
    fn more_shows(&self, at: (usize, usize), row: Rect) -> bool {
        self.focused == Some(at)
            || self.fold_focused == Some(at)
            || self.more_focused == Some(at)
            || self.menu_open == Some(at)
            || self.hover.is_some_and(|p| row.contains(p))
    }

    pub fn groups(mut self, groups: impl IntoIterator<Item = RailGroup>) -> Self {
        self.groups = groups.into_iter().collect();
        self
    }

    /// Each parent folded or unfolded as `folds` keeps it, in place of what its entry said. Call
    /// [`RailFolds::follow`] with the groups first, so a parent the active entry moved into opens.
    pub fn folds(mut self, folds: &RailFolds) -> Self {
        for e in self.groups.iter_mut().flat_map(|g| g.entries.iter_mut()) {
            if e.parent.is_some() {
                e.parent = Some(folds.is_open(&e.label));
            }
        }
        self
    }

    /// The groups as given: for [`RailFolds::follow`].
    pub fn group_list(&self) -> &[RailGroup] {
        &self.groups
    }

    /// Collapsed to its icons; `collapsible` draws the head's control.
    pub fn collapsed(mut self, collapsed: bool, collapsible: bool) -> Self {
        // A strip neither collapses nor expands.
        if self.strip {
            return self;
        }
        self.collapsed = collapsed;
        self.collapsible = collapsible;
        self
    }

    pub fn foot(mut self, foot: RailFoot) -> Self {
        self.foot = Some(foot);
        self
    }

    /// The foot's items besides the account, stacked up from the foot row in this order, the
    /// account under the last of them on the foot row (without an account, the last item is).
    pub fn foot_items(mut self, items: impl IntoIterator<Item = RailFootItem>) -> Self {
        self.foot_items = items.into_iter().collect();
        self
    }

    /// The foot item with keyboard focus, by its place.
    pub fn foot_focused(mut self, item: Option<usize>) -> Self {
        self.foot_focused = item;
        self
    }

    /// The foot's items as given.
    pub fn foot_item_list(&self) -> &[RailFootItem] {
        &self.foot_items
    }

    /// What the status line says while a foot item has focus: its label where it is not written
    /// (collapsed, a strip), or where it is cut short.
    pub fn foot_tip(&self, item: usize) -> Option<String> {
        let it = self.foot_items.get(item)?;
        let room = self.width().saturating_sub(1).saturating_sub(4);
        (self.collapsed || text::width(&it.label) as u16 > room).then(|| it.label.clone())
    }

    /// What a move says (sortable-grid's `move` and `moved`, `{item} moved to {place} of {count}`).
    pub fn move_words(mut self, words: SortableWords) -> Self {
        self.move_words = words;
        self
    }

    /// Entry `entry` of group `group` moved a place up (`later` false, `,`) or down (`.`) among its
    /// siblings: a parent with its children, a child among its parent's. `None` where the group
    /// takes no reordering or the entry is already at that end.
    pub fn reorder(&self, group: usize, entry: usize, later: bool) -> Option<RailMove> {
        let entries = &self.groups.get(group).filter(|g| g.reorder)?.entries;
        let depth = entries.get(entry)?.depth;
        // Its siblings: the top-level entries, or the children of its parent.
        let (lo, hi) = if depth == 0 {
            (0, entries.len())
        } else {
            let lo = (0..entry)
                .rev()
                .find(|&k| entries[k].depth < depth)
                .map_or(0, |k| k + 1);
            let hi = (entry..entries.len())
                .find(|&k| entries[k].depth < depth)
                .unwrap_or(entries.len());
            (lo, hi)
        };
        let starts: Vec<usize> = (lo..hi).filter(|&k| entries[k].depth == depth).collect();
        let end_of = |i: usize| starts.get(i + 1).copied().unwrap_or(hi);
        let at = starts.iter().position(|&k| k == entry)?;
        let len = end_of(at) - entry;
        let (to, place) = if later {
            let next = *starts.get(at + 1)?;
            (entry + (end_of(at + 1) - next), at + 2)
        } else {
            (*starts.get(at.checked_sub(1)?)?, at)
        };
        Some(RailMove {
            group,
            from: entry,
            to,
            len,
            label: entries[entry].label.clone(),
            place,
            count: starts.len(),
        })
    }

    /// What the status line says after a move: `Runs moved to 2 of 3`.
    pub fn moved(&self, m: &RailMove) -> String {
        self.move_words.moved(&m.label, m.place, m.count)
    }

    /// The foot's rows stacked from the foot row up: its items and the account.
    fn foot_stack(&self) -> u16 {
        self.foot_items.len() as u16 + u16::from(self.foot.is_some())
    }

    /// The rows the foot takes: its stack and, at regular, the rule over it.
    fn foot_rows(&self) -> u16 {
        match self.foot_stack() {
            0 => 0,
            n => n + by_density(self.look, 1, 0),
        }
    }

    /// The entry with keyboard focus, by group and place.
    pub fn focused(mut self, entry: Option<(usize, usize)>) -> Self {
        self.focused = entry;
        self
    }

    pub fn words(mut self, words: RailWords) -> Self {
        self.words = words;
        self
    }

    /// A parent's children, by their place in its group, with their labels: what its flyout lists
    /// while the rail is collapsed. Empty for an entry that is no parent.
    pub fn children(&self, group: usize, entry: usize) -> Vec<(usize, String)> {
        let Some(g) = self.groups.get(group) else {
            return Vec::new();
        };
        if g.entries.get(entry).is_none_or(|e| e.parent.is_none()) {
            return Vec::new();
        }
        g.entries
            .iter()
            .enumerate()
            .skip(entry + 1)
            .take_while(|(_, e)| e.depth > 0)
            .map(|(k, e)| (k, e.label.clone()))
            .collect()
    }

    /// The strip (`variant="strip"`): 72 wide, each entry its icon over its short label, a
    /// parent's children in a flyout beside it. It neither collapses nor resizes.
    pub fn strip(mut self) -> Self {
        self.strip = true;
        self.collapsed = true;
        self.collapsible = false;
        self
    }

    pub fn is_strip(&self) -> bool {
        self.strip
    }

    /// Whether a strip draws each entry's short label under its tile (`labels`, the default).
    /// Without, the strip is the collapsed rail's form at its width (57, 7 columns): each entry
    /// its icon alone, centered, named in the status line while it has focus, a parent's children
    /// in the collapsed rail's flyout, the groups divided by the rule, its tile still the link home
    /// and its foot at its bottom. It still neither collapses nor resizes. A nav rail ignores it.
    pub fn labels(mut self, on: bool) -> Self {
        self.labels = on;
        self
    }

    /// A strip that draws its labels.
    fn labeled_strip(&self) -> bool {
        self.strip && self.labels
    }

    /// The app's home (`markHref`), as a route the app gave ([`crate::app::ShellApp::go`]): the
    /// expanded head's mark and name, and a strip's tile with or without its labels, are a link
    /// there. A collapsed rail's mark stays the control that expands it.
    pub fn home(mut self, route: impl Into<String>) -> Self {
        self.home = Some(route.into());
        self
    }

    /// The route the link home goes to, where the rail has one.
    pub fn home_route(&self) -> Option<&str> {
        self.home.as_deref()
    }

    /// What the status line says while the home link or the account has keyboard focus: in a
    /// strip, where neither the name nor the account's is written, the app's name and the
    /// account's name (their tooltips, principle 23).
    pub fn compact_tip(&self, home: bool, account: bool) -> Option<String> {
        if !self.strip {
            return None;
        }
        if home && self.home.is_some() {
            return Some(self.name.clone());
        }
        if account {
            return self.account_name();
        }
        None
    }

    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// The app's name, as its head writes it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The account's name in the foot cell, where it has one.
    pub fn account_name(&self) -> Option<String> {
        self.foot.as_ref().map(|f| f.name.clone())
    }

    /// Its width in columns: expanded its size (`defaultSize` 240 px, 29), between `minSize` 200
    /// and `maxSize` 360; 57 collapsed (7).
    pub fn width(&self) -> u16 {
        if self.labeled_strip() {
            cols(72.0)
        } else if self.collapsed {
            cols(57.0)
        } else {
            let (min, default, max) = Rail::sizes();
            let own = if self.fit { self.fitted().max(default) } else { default };
            self.size.unwrap_or(own).clamp(min, max)
        }
    }

    /// Where a label too long for the rail is cut: at its end (the default), or in its middle,
    /// keeping its start and its distinguishing end; the whole of it in the focused entry's tip.
    pub fn cut(mut self, cut: crate::text::Cut) -> Self {
        self.cut = cut;
        self
    }

    /// Opened as wide as its longest entry needs, from `defaultSize` up to `maxSize`, so labels
    /// that differ at their ends (an instance's name) are not cut short; a width the edge left
    /// wins over it.
    pub fn fit(mut self) -> Self {
        self.fit = true;
        self
    }

    /// The columns an entry's end takes: its count, else one for a dot or a chevron.
    fn end_w(entry: &RailEntry) -> u16 {
        entry.count.as_ref().map_or(
            u16::from(entry.unread || entry.chevron() || entry.status.is_some()),
            |c| text::width(c) as u16,
        )
    }

    /// Where an expanded entry's label starts, from the rail's start.
    fn label_x(entry: &RailEntry) -> u16 {
        1 + 2 * entry.depth as u16 + if entry.mark().is_some() { 2 } else { 0 }
    }

    /// The rail's width that shows every label whole: the longest one, its start and end.
    fn fitted(&self) -> u16 {
        self.groups
            .iter()
            .flat_map(|g| &g.entries)
            .map(|e| Rail::label_x(e) + text::width(&e.label) as u16 + 1 + Rail::end_w(e) + 2)
            .max()
            .unwrap_or(0)
    }

    /// The room an expanded entry's label has at the rail's width.
    fn label_room(&self, entry: &RailEntry) -> u16 {
        let inner_w = self.width().saturating_sub(1);
        inner_w.saturating_sub(1 + Rail::label_x(entry) + Rail::end_w(entry) + 1)
    }

    /// The expanded rail's narrowest, own and widest width in columns (`minSize`, `defaultSize`,
    /// `maxSize`).
    pub fn sizes() -> (u16, u16, u16) {
        (cols(200.0), cols(240.0), cols(360.0))
    }

    /// Its expanded width in columns, as the edge left it; `None` for `defaultSize`.
    pub fn size(mut self, size: Option<u16>) -> Self {
        self.size = size;
        self
    }

    /// The edge's line shows (`primary`): hovered, focused or dragged.
    pub fn edge(mut self, shown: bool) -> Self {
        self.edge_shown = shown;
        self
    }

    /// What the status line says while an entry has focus: a collapsed entry's label, its count
    /// or unread said in words (principle 23).
    pub fn tip(&self) -> Option<String> {
        // The more button says its name; the fold button its parent's label and, in words, what
        // Enter does to it, which says whether it is open (`foldButton`, proposal c116).
        if let Some(entry) = self.more_focused.and_then(|(g, e)| self.entry(g, e)) {
            return Some(self.words.actions_for(&entry.label));
        }
        if let Some(entry) = self.fold_focused.and_then(|(g, e)| self.entry(g, e)) {
            let does = if entry.parent == Some(true) {
                &self.words.fold
            } else {
                &self.words.unfold
            };
            return Some(format!("{}  {does}", entry.label));
        }
        let (g, e) = self.focused?;
        let entry = self.groups.get(g)?.entries.get(e)?;
        if !self.collapsed {
            // Expanded, the label is there, unless it is cut short: then the whole of it; a status
            // dot still says its word (principle 22).
            let cut = text::width(&entry.label) as u16 > self.label_room(entry);
            return match (&entry.status, cut) {
                (Some((_, w)), _) => Some(format!("{}  {w}", entry.label)),
                (None, true) => Some(entry.label.clone()),
                (None, false) => None,
            };
        }
        let mut words = entry.label.clone();
        if let Some((_, word)) = &entry.status {
            words += &format!("  {word}");
        } else if let Some(c) = &entry.count {
            words += &format!("  {c}");
        } else if entry.unread {
            words += &format!("  {}", self.words.unread);
        }
        Some(words)
    }

    /// A group's entries as shown: a shut parent's children left out, and every child while
    /// collapsed (its flyout is not drawn yet).
    fn shown(&self, group: &RailGroup) -> Vec<usize> {
        let mut out = Vec::new();
        let mut open = true;
        for (e, entry) in group.entries.iter().enumerate() {
            if entry.depth == 0 {
                open = entry.parent.unwrap_or(true);
                out.push(e);
            } else if open && !self.collapsed {
                out.push(e);
            }
        }
        out
    }

    /// App content in the expanded rail (`body`), shown as `view` says.
    pub fn body(mut self, body: Option<RailBody>, view: RailView) -> Self {
        self.body = body;
        self.view = view;
        self
    }

    /// Keyboard focus on the back row: its mark is drawn.
    pub fn back_focused(mut self, on: bool) -> Self {
        self.back_focused = on;
        self
    }

    /// The body shows in this form of the rail: expanded, not a strip.
    fn body_shows(&self) -> Option<&RailBody> {
        self.body.as_ref().filter(|b| {
            !self.collapsed && !self.strip && (b.places == BodyPlaces::Above || self.view == RailView::Body)
        })
    }

    /// The groups show: no body, the body's places above it, or the places' view.
    fn groups_show(&self) -> bool {
        self.body_shows().is_none_or(|b| b.places == BodyPlaces::Above)
    }

    /// The back row shows: a body with its places behind it, in the body's view.
    fn back_shows(&self) -> bool {
        self.body_shows().is_some_and(|b| b.places == BodyPlaces::Behind)
    }

    /// The rows an entry takes: one, and its description's while expanded.
    fn entry_rows(&self, entry: &RailEntry) -> u16 {
        if self.labeled_strip() {
            return 2;
        }
        1 + u16::from(!self.collapsed && entry.description.is_some())
    }

    /// Whether a group opens with a row of its own: its title, or collapsed the rule in its place;
    /// a strip without labels draws the rule before every group after the first too.
    fn group_head(&self, g: usize, group: &RailGroup) -> bool {
        group.title.is_some() || (self.strip && !self.labels && g > 0)
    }

    /// Where the entries land in `area`, its foot cell `foot` rows at the bottom.
    pub fn layout(&self, area: Rect, foot: u16) -> RailLayout {
        let mut out = RailLayout::default();
        let look = self.look;
        // The foot's stack, up from the foot row: the items in order, the account last.
        let stack = self.foot_stack();
        if stack > 0 && area.height > 0 {
            let top = area.bottom().saturating_sub(stack);
            for k in 0..self.foot_items.len() {
                let y = top + k as u16;
                if y >= area.y {
                    out.foot_items
                        .push((k, Rect::new(area.x, y, area.width.saturating_sub(1), 1)));
                }
            }
            if self.foot.is_some() {
                out.account = Some(Rect::new(area.x, area.bottom() - 1, area.width.saturating_sub(1), 1));
            }
        }
        // The head, then the row level with the top bar's rule.
        let mut y = area.y + 1 + by_density(look, 1, 0);
        let bottom = area.bottom().saturating_sub(foot.max(self.foot_rows()));
        let inner_w = area.width.saturating_sub(1);
        // Collapsed, the mark alone stands in the head and expands the rail: the head is the
        // control then; expanded, the control at the head's end.
        if self.collapsible {
            out.collapse = Some(if self.collapsed {
                Rect::new(area.x, area.y, inner_w, 1)
            } else {
                Rect::new(area.x + inner_w - 2, area.y, 1, 1)
            });
        }
        // The link home: a strip's tile (the head's row), or the expanded head's mark and name.
        if self.home.is_some() && area.height > 0 {
            if self.strip {
                out.home = Some(Rect::new(area.x, area.y, inner_w, 1));
            } else if !self.collapsed {
                let room = inner_w.saturating_sub(6 + if self.collapsible { 3 } else { 0 });
                let name = (text::width(&self.name) as u16).min(room);
                out.home = Some(Rect::new(area.x, area.y, (5 + name).min(inner_w), 1));
            }
        }
        if self.back_shows() && y < bottom {
            out.back = Some(Rect::new(area.x, y, inner_w, 1));
            y += 1;
        }
        'groups: for (g, group) in self.groups.iter().enumerate() {
            if !self.groups_show() {
                break;
            }
            if self.group_head(g, group) {
                if g > 0 {
                    y += by_density(look, 1, 0);
                }
                y += 1;
            }
            for e in self.shown(group) {
                if y >= bottom {
                    break 'groups;
                }
                let entry = &group.entries[e];
                let rows = self.entry_rows(entry).min(bottom - y);
                let row = Rect::new(area.x, y, inner_w, rows);
                out.entries.push(((g, e), row));
                if self.folds_by_icon(entry) {
                    let x = area.x + 1 + 2 * entry.depth as u16;
                    out.folds.push(((g, e), Rect::new(x, y, 1, 1)));
                }
                if self.rows_expanded() && entry.has_menu() && inner_w > 8 {
                    out.more
                        .push(((g, e), Rail::more_rect(entry, Rect { height: 1, ..row })));
                }
                y += rows - 1;
                y += 1;
            }
        }
        if let Some(body) = self.body_shows() {
            // Under the groups when they show, after a blank row at regular; the foot cell's
            // rows kept.
            if self.groups_show() && !self.groups.is_empty() {
                y += by_density(look, 1, 0);
            }
            let bottom = area.bottom().saturating_sub(foot.max(self.foot_rows()));
            if body.title.is_some() && y < bottom {
                out.body_title = Some(Rect::new(area.x, y, inner_w, 1));
                y += 1;
            }
            if y < bottom {
                out.body = Some(Rect::new(area.x + 1, y, inner_w.saturating_sub(2), bottom - y));
            }
        }
        out
    }
}

impl Rail<'_> {
    /// An entry's more button at `r`: parts/button's ghost xs square, the ellipsis between two
    /// blank columns, over the row's ground `row`; on the hover ground under the pointer and the
    /// open ground while its menu is open; the ring's glyphs either side while it has focus.
    fn draw_more(&self, buf: &mut Buffer, r: Rect, at: (usize, usize), row: Rgba) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let pointed = self.hover.is_some_and(|p| r.contains(p));
        let open = self.menu_open == Some(at);
        let state = if pointed { "hover" } else { "rest" };
        let ink = look
            .paint(&format!("rail.base.{state}.actions"), "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let ground = if open {
            look.paint("button.ghost.open.container", "ground").unwrap_or(row)
        } else if pointed {
            look.paint("rail.base.hover.actions", "ground").unwrap_or(row)
        } else {
            row
        };
        let style = Style::new().bg(t(ground)).fg(t(ink));
        buf.set_style(r, style);
        for c in r.x..r.right() {
            buf[(c, r.y)].set_symbol(" ");
        }
        // Centered in the button's three columns; an ASCII ellipsis fills them.
        let w = (text::width(glyphs.more) as u16).min(r.width);
        let gx = r.x + (r.width - w) / 2;
        buf.set_stringn(gx, r.y, glyphs.more, r.width as usize, style);
        if self.more_focused == Some(at) {
            if look.depth() == Depth::None {
                buf[(gx, r.y)].modifier.insert(ratatui::style::Modifier::REVERSED);
            } else {
                let ring = look.color("ring");
                buf[(r.x, r.y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                buf[(r.right() - 1, r.y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
    }
}

impl Widget for Rail<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &Rail<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height < 2 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let paint = |key: &str, field: &str| look.paint(&format!("rail.base.{key}"), field);
        let ground = paint("rest.frame", "ground").unwrap_or_else(|| look.color("sidebar"));
        // The rail owns its cells: a drawer over the content covers what is under it.
        Clear.render(area, buf);
        buf.set_style(area, Style::new().bg(t(ground)));
        // The edge: a column of the track glyph in sidebar-border at the rail's end.
        let edge = look.color("sidebar-border");
        let ex = area.right() - 1;
        for y in area.y..area.bottom() {
            buf[(ex, y)].set_symbol(glyphs.scroll_track).set_fg(t(edge));
        }
        // While the edge is hovered or dragged its line shows, in primary, the full height.
        if self.edge_shown && !self.collapsed {
            let line = look.color("primary");
            for y in area.y..area.bottom() {
                buf[(ex, y)].set_symbol(glyphs.scroll_thumb).set_fg(t(line));
            }
        }
        let inner_w = area.width - 1;

        // The head: the mark's tile and the name; the collapse control at its end.
        let mark_style = Style::new()
            .bg(t(paint("rest.mark", "ground").unwrap_or(ground)))
            .fg(t(paint("rest.mark", "ink").unwrap_or(ground)))
            .add_modifier(ratatui::style::Modifier::BOLD);
        let mark = format!(" {} ", self.mark);
        let mx = if self.collapsed {
            area.x + inner_w.saturating_sub(3) / 2
        } else {
            area.x + 1
        };
        buf.set_string(mx, area.y, &mark, mark_style);
        if !self.collapsed {
            let name_ink = paint("rest.name", "ink").unwrap_or(ground);
            let room = inner_w.saturating_sub(6 + if self.collapsible { 3 } else { 0 });
            buf.set_string(
                area.x + 5,
                area.y,
                text::truncate(&self.name, room as usize, glyphs.ellipsis),
                TextRole::Label.style(look).fg(t(name_ink)),
            );
        }
        let layout = self.layout(area, 0);
        if let Some(r) = layout.collapse.filter(|_| !self.collapsed) {
            let g = glyphs.collapse;
            let ink = paint("rest.collapse", "ink").unwrap_or(ground);
            buf.set_string(r.x, r.y, g, Style::new().fg(t(ink)));
        }

        // The groups: a title after a blank row at regular, then the entries.
        let mut y = area.y + 1 + by_density(look, 1, 0);
        let foot_rows = self.foot_rows();
        let bottom = area.bottom().saturating_sub(foot_rows);
        // The back row over a body with its places behind it.
        if let Some(r) = layout.back {
            let ink = paint("rest.entry", "ink").unwrap_or_else(|| look.color("sidebar-foreground"));
            let words = format!("{} {}", glyphs.back, self.words.places);
            buf.set_string(
                r.x + 1,
                r.y,
                text::truncate(&words, r.width.saturating_sub(2) as usize, glyphs.ellipsis),
                TextRole::Body.style(look).fg(t(ink)),
            );
            if self.back_focused {
                buf[(r.x, r.y)].set_symbol(glyphs.focus_mark).set_fg(look.token("ring"));
            }
            y += 1;
        }
        // The body's title, in a group title's look.
        if let (Some(r), Some(title)) = (layout.body_title, self.body.as_ref().and_then(|b| b.title.as_ref())) {
            let ink = paint("rest.groupTitle", "ink").unwrap_or_else(|| look.color("faint"));
            buf.set_string(
                r.x + 1,
                r.y,
                text::truncate(
                    &title.to_uppercase(),
                    r.width.saturating_sub(2) as usize,
                    glyphs.ellipsis,
                ),
                TextRole::Badge.style(look).fg(t(ink)),
            );
        }
        for (g, group) in self.groups.iter().enumerate() {
            if !self.groups_show() {
                break;
            }
            if self.group_head(g, group) {
                if g > 0 {
                    y += by_density(look, 1, 0);
                }
                if y >= bottom {
                    break;
                }
                if let (false, Some(title), RailTitleStyle::Caps) = (self.collapsed, &group.title, group.title_style) {
                    let ink = paint("rest.groupTitle", "ink").unwrap_or_else(|| look.color("faint"));
                    buf.set_string(
                        area.x + 1,
                        y,
                        text::truncate(&title.to_uppercase(), (inner_w - 2) as usize, glyphs.ellipsis),
                        TextRole::Badge.style(look).fg(t(ink)),
                    );
                } else if let (false, Some(title)) = (self.collapsed, &group.title) {
                    // A sentence title: as written, the label role in muted ink, from the entries'
                    // icon column.
                    let ink = paint("rest.sentenceTitle", "ink").unwrap_or_else(|| look.color("muted-foreground"));
                    buf.set_string(
                        area.x + 1,
                        y,
                        text::truncate(title, (inner_w - 2) as usize, glyphs.ellipsis),
                        TextRole::Label.style(look).fg(t(ink)),
                    );
                } else {
                    // A rule takes the title's place.
                    let rule = paint("rest.groupRule", "ground").unwrap_or(edge);
                    for x in area.x + 2..area.x + inner_w - 1 {
                        buf[(x, y)].set_symbol(glyphs.rule).set_fg(t(rule));
                    }
                }
                y += 1;
            }
            for e in self.shown(group) {
                let entry = &group.entries[e];
                if y >= bottom {
                    break;
                }
                // The place shown wears the wash and the bar (the wash alone with activeStyle
                // wash); a pressed entry neither, its icon alone in the accent (sidebar-primary) and
                // its label foreground at 450; a parent unfolded over the place shown is holding.
                // In a ribbon a press while active wears the place's paints, and no place, nor a
                // parent holding it, is marked.
                let (place, pressed) = if self.ribbon {
                    (entry.is_pressed(), false)
                } else {
                    (entry.is_place_shown(), entry.is_pressed())
                };
                let expanded = self.rows_expanded();
                let holding = !self.ribbon && expanded && entry.parent == Some(true) && Rail::holds_active(group, e);
                let row_at = layout.entries.iter().find(|(k, _)| *k == (g, e)).map(|(_, r)| *r);
                let hovered = expanded && self.hover.is_some_and(|p| row_at.is_some_and(|r| r.contains(p)));
                let state = match (place, pressed, holding, hovered) {
                    (true, _, _, true) => "active+hover",
                    (true, _, _, false) => "active",
                    (_, true, _, _) => "pressed",
                    (_, _, true, true) => "holding+hover",
                    (_, _, true, false) => "holding",
                    (_, _, _, true) => "hover",
                    _ => "rest",
                };
                let wash = self.active_style == RailActiveStyle::Wash && !self.collapsed;
                let key = format!("{state}.{}", if wash { "washEntry" } else { "entry" });
                let eg = paint(&key, "ground").unwrap_or(ground);
                let ei = paint(&key, "ink").unwrap_or(ground);
                let row = Rect::new(area.x, y, inner_w, 1);
                buf.set_style(row, Style::new().bg(t(eg)));
                if place && !wash {
                    let bar = paint("active.entry", "edge").unwrap_or_else(|| look.color("primary"));
                    buf[(area.x, y)].set_symbol(glyphs.focus_mark).set_fg(t(bar));
                }
                // Keyboard focus on the row, or on its fold button: focus-mark at its start.
                if self.focused == Some((g, e)) || self.fold_focused == Some((g, e)) {
                    buf[(area.x, y)]
                        .set_symbol(glyphs.focus_mark)
                        .set_fg(look.token("ring"));
                }
                let st = TextRole::Body.style(look).fg(t(ei));
                let st = if place || pressed || holding {
                    st.patch(TextRole::Label.style(look))
                } else {
                    st
                };
                // A pressed entry's icon: the strip tile's, the collapsed rail's icon entry's (a
                // strip without labels' too), or the expanded entry's own mark (`entryIcon`,
                // contract 0.38.7) ink.
                let icon_st = if pressed {
                    let part = if self.labeled_strip() {
                        "pressed.stripTile"
                    } else if self.collapsed {
                        "pressed.iconEntry"
                    } else {
                        "pressed.entryIcon"
                    };
                    let ink = paint(part, "ink").unwrap_or_else(|| look.color("sidebar-primary"));
                    st.fg(t(ink))
                } else {
                    st
                };
                if self.collapsed {
                    // Collapsed and in a strip, a parent with an open icon shows its own icon.
                    let icon = entry
                        .icon
                        .clone()
                        .or_else(|| entry.open_icon.clone())
                        .unwrap_or_else(|| entry.label.chars().take(1).collect());
                    buf.set_string(area.x + inner_w.saturating_sub(1) / 2, y, icon, icon_st);
                    if let Some((tone, _)) = &entry.status {
                        let dot = look.color(tone.tokens().0);
                        buf.set_string(area.x + inner_w - 2, y, glyphs.status_dot, Style::new().fg(t(dot)));
                    } else if entry.unread || entry.count.is_some() {
                        let dot = paint("rest.unreadDot", "ground").unwrap_or(ei);
                        buf.set_string(area.x + inner_w - 2, y, glyphs.status_dot, Style::new().fg(t(dot)));
                    }
                    // In a strip, the label under its icon, short and centered.
                    if self.labeled_strip() && y + 1 < bottom {
                        y += 1;
                        buf.set_style(Rect::new(area.x, y, inner_w, 1), Style::new().bg(t(eg)));
                        let room = inner_w.saturating_sub(2) as usize;
                        let label = text::cut(&entry.label, room, glyphs.ellipsis, self.cut);
                        let lx = area.x + 1 + (room as u16).saturating_sub(text::width(&label) as u16) / 2;
                        let quiet = if place {
                            ei
                        } else if pressed {
                            paint("pressed.stripEntry", "ink").unwrap_or(ei)
                        } else {
                            look.color("muted-foreground")
                        };
                        let label_st = TextRole::Help.style(look).fg(t(quiet)).bg(t(eg));
                        // The strip entry's label at 450, active or pressed.
                        let label_st = if place || pressed {
                            label_st.patch(TextRole::Label.style(look)).fg(t(quiet))
                        } else {
                            label_st
                        };
                        buf.set_string(lx, y, label, label_st);
                        if place {
                            let bar = paint("active.entry", "edge").unwrap_or_else(|| look.color("primary"));
                            buf[(area.x, y)].set_symbol(glyphs.focus_mark).set_fg(t(bar));
                        }
                        if self.focused == Some((g, e)) {
                            buf[(area.x, y)]
                                .set_symbol(glyphs.focus_mark)
                                .set_fg(look.token("ring"));
                        }
                    }
                } else {
                    // A child lines up under its parent's label; a parent's chevron at the end.
                    let mut x = area.x + 1 + 2 * entry.depth as u16;
                    if let Some(icon) = entry.mark() {
                        // A fold button under the pointer takes its hover ground and ink.
                        let fold_hover = self.folds_by_icon(entry) && self.hover.is_some_and(|p| p.x == x && p.y == y);
                        let icon_st = if fold_hover {
                            let fg = paint("hover.foldButton", "ground").unwrap_or(eg);
                            let fi = paint("hover.foldButton", "ink").unwrap_or(ei);
                            icon_st.bg(t(fg)).fg(t(fi))
                        } else {
                            icon_st
                        };
                        buf.set_string(x, y, icon, icon_st);
                        x += 2;
                    }
                    let end_w = Rail::end_w(entry);
                    // The more button over the row's end, while it shows: the label cut a column
                    // before it, the count or dot hidden under it.
                    let more = layout
                        .more
                        .iter()
                        .find(|(k, _)| *k == (g, e))
                        .map(|(_, r)| *r)
                        .filter(|r| row_at.is_some_and(|row| self.more_shows((g, e), row)) && r.x > x + 1);
                    let room = match more {
                        Some(r) => r.x.saturating_sub(x + 1),
                        None => (area.x + inner_w - 1).saturating_sub(x + end_w + 1),
                    };
                    buf.set_string(
                        x,
                        y,
                        text::cut(&entry.label, room as usize, glyphs.ellipsis, self.cut),
                        st,
                    );
                    let ex = area.x + inner_w - 1 - end_w;
                    if let Some((tone, _)) = entry.status.as_ref().filter(|_| entry.count.is_none()) {
                        let dot = look.color(tone.tokens().0);
                        buf.set_string(ex, y, glyphs.status_dot, Style::new().fg(t(dot)));
                    } else if let Some(c) = &entry.count {
                        let ink = paint("rest.count", "ink").unwrap_or(ei);
                        buf.set_string(ex, y, c, TextRole::Help.style(look).fg(t(ink)));
                    } else if entry.unread {
                        let dot = paint("rest.unreadDot", "ground").unwrap_or(ei);
                        buf.set_string(ex, y, glyphs.status_dot, Style::new().fg(t(dot)));
                    } else if let Some(open) = entry.parent.filter(|_| entry.chevron()) {
                        let g = if open { glyphs.chevron_down } else { glyphs.chevron };
                        let ink = look.color("muted-foreground");
                        buf.set_string(ex, y, g, Style::new().fg(t(ink)));
                    }
                    if let Some(r) = more {
                        self.draw_more(buf, r, (g, e), eg);
                    }
                    if let Some(d) = entry.description.as_ref().filter(|_| y + 1 < bottom) {
                        y += 1;
                        let dx = x;
                        let ink = look.color("muted-foreground");
                        let room = (area.x + inner_w - 1).saturating_sub(dx) as usize;
                        buf.set_style(Rect::new(area.x, y, inner_w, 1), Style::new().bg(t(eg)));
                        buf.set_string(
                            dx,
                            y,
                            text::truncate(d, room, glyphs.ellipsis),
                            TextRole::Help.style(look).fg(t(ink)),
                        );
                    }
                }
                y += 1;
            }
        }

        // The foot cell, level with the status line: its rule over the topmost of its stack at
        // regular, then its items one row each, then the account on the foot row.
        let stack = self.foot_stack();
        if stack > 0 && foot_rows <= area.height {
            let mut fy = area.bottom() - foot_rows;
            if foot_rows > stack {
                let rule = paint("rest.footCell", "rule").unwrap_or(edge);
                for x in area.x..area.right() - 1 {
                    buf[(x, fy)].set_symbol(glyphs.rule).set_fg(t(rule));
                }
                fy += 1;
            }
            let ink = paint("rest.entry", "ink").unwrap_or_else(|| look.color("sidebar-foreground"));
            for (k, item) in self.foot_items.iter().enumerate() {
                let st = TextRole::Body.style(look).fg(t(ink));
                if self.collapsed {
                    // An icon alone, centered as an icon entry's.
                    buf.set_string(area.x + inner_w.saturating_sub(1) / 2, fy, &item.icon, st);
                } else {
                    buf.set_string(area.x + 1, fy, &item.icon, st);
                    let room = inner_w.saturating_sub(4) as usize;
                    buf.set_string(
                        area.x + 3,
                        fy,
                        text::cut(&item.label, room, glyphs.ellipsis, self.cut),
                        st,
                    );
                }
                if self.foot_focused == Some(k) {
                    buf[(area.x, fy)]
                        .set_symbol(glyphs.focus_mark)
                        .set_fg(look.token("ring"));
                }
                fy += 1;
            }
        }
        if let Some(foot) = self.foot.as_ref().filter(|_| foot_rows <= area.height) {
            let fy = area.bottom() - 1;
            let tile = Style::new().bg(look.token(&foot.color)).fg(look.token("on-fill"));
            let tx = if self.collapsed {
                area.x + inner_w.saturating_sub(3) / 2
            } else {
                area.x + 1
            };
            buf.set_string(tx, fy, format!(" {} ", foot.letter), tile);
            if !self.collapsed {
                let ink = paint("docked.footCell", "ink").unwrap_or(ground);
                buf.set_string(
                    area.x + 5,
                    fy,
                    text::truncate(&foot.name, (inner_w - 6) as usize, glyphs.ellipsis),
                    TextRole::Body.style(look).fg(t(ink)),
                );
            }
        }
    }
}
