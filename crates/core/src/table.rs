//! Table, from sokkel-design `parts/table`: the one table (principle 14).
//!
//! Every listing is this table: a frame, a head row that sorts by keys, rows drawn only while in
//! view, selection, tones, the quiet dash for a missing value (principle 10), and the range in its
//! foot. Its rows stack as cards below `stackBelow` of its own box (576 px, 69 columns) once the box
//! is narrower than its columns' least width too, as sokkel-ui's `stacksAt` decides; a table sets
//! its own `stackBelow` and `minWidth`.
//!
//! In cells (the part's `cells` note) every row, the head and the foot are one row at both
//! densities; cells are two columns apart with a column of padding at each end; the rule under the
//! head is a row of tees in `table-head-line`. The select column is four columns. The active row is
//! marked by `focus-mark` in `ring` in its start column (open-questions T4, recommendation a). The
//! foot's range sits in the frame's bottom line, at its end.
//!
//! Reordering rows (`onReorder`, [`Table::reorder`]): while the rows are drawn as given (not
//! sorted, grouped or a tree), `,` moves the active row a place up and `.` a place down, in place
//! of Alt with ArrowUp and ArrowDown (principle 17, `index.json`'s cell rules), and a row's grip
//! (`grip-vertical`, two columns leading its first cell, before a detail's chevron; in a card
//! before its box) takes a press and a drag. It is no stop: `muted-foreground` at rest,
//! `foreground` on the hover ground while the pointer is on it or a press holds it
//! ([`Table::grip_hovered`], open questions C30). In a table that
//! edits, `,` and `.` stay the move's keys and any other character, Enter or F2 opens the cell. The
//! table draws the rows it is given: each move is a [`TableEvent::Reordered`] the app applies to
//! its rows ([`crate::move_item`]), and the status line says it ([`Table::tip`], `rowMoved`).
//!
//! The columns menu (`reorderable`, a column's `hideable`): the bar's Columns button at its end
//! (`columns-3` alone, a ghost icon button three columns wide, its name in the status line while
//! it has focus) is a Tab stop of its own before the table's one stop ([`Table::enter`]: Tab from
//! the button goes to the table, Shift+Tab from the table back to it). Enter, Space or a press
//! opens a menu of every column but the first: Space or Enter shows or hides a hideable one (a
//! column that does not hide keeps its tick in `muted-foreground` and stays shown), `,` and `.`
//! move the highlighted one a place up and down (its `moveUp` and `moveDown` buttons, the up and
//! down chevrons at its row's end, take a press), Escape closes it onto the button. The order and
//! the hidden columns are the table's state ([`TableState::columns`], [`TableState::hidden`]); the
//! first column stays first and shown. Cards have no columns menu.
//!
//! The grid view ([`Table::grid`], `card`): the bar's view switch, the `table` and `layout-grid`
//! icons alone with their names in the status line, the view shown on `secondary` and the other in
//! `muted-foreground`, switches the view ([`TableState::view`]); in the grid each row is a card as
//! a stacked row is drawn, as many a line as are [`Table::card_width`] wide, Up and Down moving a
//! line of them and Left and Right a card, the active one marked with `focus-mark` at its title
//! line's start. Grouped, a group's head is a row across the grid before its cards; loading,
//! placeholder cards fill the view. Cards, stacked or in the grid, and rows drawn without their
//! heads ([`Table::column_heads`]) stand under the bar, which holds the sort menu's button (the
//! order's arrow and the sorted column's name, else Sort) and its menu: As given and the columns
//! that sort, then the two orders. The bar's controls are Tab stops of their own before the
//! table's ([`TableState::bar_stop`]), in their order along it (open questions, C32).
//!
//! Row actions (`rowActions`, [`Row::actions`]): the end column holds a row's inline actions
//! (extra-small ghost buttons: an icon alone, three columns, or the label beside its icon) and then
//! its menu button (`ellipsis`, three columns), as wide as the widest row's, a column after the
//! last cell. `inlineActions` hover draws them on the row under the pointer and on the active row
//! while the table has focus, their columns kept on every row; always draws them on every row and
//! on a card's title line before its menu button. `actionButton` hover or none does the same for
//! the menu button. A shut action (a `reason`) is drawn faded and is not taken: a press on it says
//! its reason in the status line, as the pointer on it does (the web's tooltip), and its menu row
//! is disabled with the reason under its label in the help role ([`Table::actions_menu`]).
//! Shift+F10 opens the active row's menu, the web's right click. A destructive one is in the
//! critical ink.
//!
//! The date editor ([`Column::date`]): the date field's input in the cell and its pick at the end;
//! Down opens its calendar as the date field's popup, under the cell lined up with its start, past
//! the table's frame where it must and above the cell where the window has no room below (C32).

use crate::button::{Button, ButtonVariant};
use crate::cells::{PX_PER_COL, by_density, cols};
use crate::keys::{Key, KeyPress};
use crate::look::{Look, Rgba};
use crate::page_state::PageState;
use crate::text::{self, Plural, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Widget};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// How a column takes its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColumnWidth {
    /// A width in px, as the web gives a grid track: round(px / 8.4) columns.
    Px(f64),
    /// As wide as its widest drawn cell, at most `maxWidth` (320 px, 38 columns).
    Content,
    /// A share of the room left, by weight.
    Fill(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    End,
}

/// Where a column stands once the rows are drawn as cards (`stack`), stacked or in the grid.
///
/// The title is the first column shown that is neither [`StackPlace::Lead`] nor
/// [`StackPlace::End`], so a row's name belongs in it, never in a lead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StackPlace {
    /// A line of its own, its name in the column of names and its value after it (`line`).
    #[default]
    Line,
    /// On the title's line before the title, as wide as it is: a mark of its kind or a box
    /// (`lead`).
    Lead,
    /// At the end of the title's line, before the card's actions and its menu, as wide as it is up
    /// to half the line, the title giving way: a state or an amount (`end`).
    End,
    /// Not drawn on a card (`none`).
    None,
}

/// One column: its header, width, alignment and whether it sorts.
#[derive(Debug, Clone)]
pub struct Column {
    pub header: String,
    pub width: ColumnWidth,
    pub align: Align,
    pub sortable: bool,
    /// Its cells edit as text in a table with [`Table::editing`] (`edit`).
    pub editable: bool,
    /// Its head's end edge resizes it (`resizable`).
    pub resizable: bool,
    /// Where its cells' words are cut when too long: at the end, or in the middle.
    pub cut: crate::text::Cut,
    /// Its cells edit as one of these (a select editor): Up and Down, or a typed letter, step
    /// through them in place.
    pub choices: Vec<String>,
    /// The columns menu hides and shows it (`hideable`, true by default). The first column never
    /// hides.
    pub hideable: bool,
    /// Its cells edit as a date (`edit` with the `date` editor): `YYYY-MM-DD`, typed or picked
    /// from the date field's calendar.
    pub date: bool,
    /// Where it stands on a card (`stack`): a line of its own by default.
    pub stack: StackPlace,
}

impl Column {
    pub fn new(header: impl Into<String>) -> Column {
        Column {
            header: header.into(),
            width: ColumnWidth::Content,
            align: Align::Start,
            sortable: false,
            editable: false,
            resizable: false,
            cut: crate::text::Cut::End,
            choices: Vec::new(),
            hideable: true,
            date: false,
            stack: StackPlace::Line,
        }
    }

    /// Where it stands once the rows are drawn as cards (`stack`): a line of its own
    /// ([`StackPlace::Line`], the default), before the title ([`StackPlace::Lead`]), at the end of
    /// the title's line ([`StackPlace::End`]), or not at all ([`StackPlace::None`]).
    pub fn stack(mut self, place: StackPlace) -> Self {
        self.stack = place;
        self
    }

    /// Its cells edit as a date (a date editor), in a table with [`Table::editing`]: its cells'
    /// words are `YYYY-MM-DD`. Enter, F2 or a press on the active cell opens it as the date field
    /// draws its input, Backspace or Delete opens it empty (a typed character does not, as on the
    /// web); Down opens the calendar under the cell, where the arrows move the day and Enter picks
    /// it. Enter saves what is typed and moves down, Tab saves and moves on, Escape drops it; a
    /// date that does not read keeps the editor open, its issue in the status line.
    pub fn date(mut self) -> Self {
        self.date = true;
        self.editable = true;
        self
    }

    /// Whether the columns menu hides and shows it (`hideable`, true by default).
    pub fn hideable(mut self, on: bool) -> Self {
        self.hideable = on;
        self
    }

    /// Its cells edit as one of `choices` (a select editor), in a table with [`Table::editing`]:
    /// open, the cell holds the choice with a chevron at its end; Up and Down step through them, a
    /// typed letter goes to the next that starts with it, Enter saves, Escape drops it.
    pub fn choices(mut self, choices: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.choices = choices.into_iter().map(Into::into).collect();
        self.editable = true;
        self
    }

    pub fn width(mut self, width: ColumnWidth) -> Self {
        self.width = width;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    /// Its head's end edge resizes it: dragged, or with `<` and `>` while its head is chosen in
    /// the head row (`=` puts its width back).
    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }

    /// Its cells' words cut in the middle when too long, keeping start and end (identifiers that
    /// differ at their ends: instance names, hosts, URLs); at the end by default.
    pub fn cut(mut self, cut: crate::text::Cut) -> Self {
        self.cut = cut;
        self
    }

    /// Its cells edit as text, in a table with [`Table::editing`].
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }
}

/// What a cell shows.
#[derive(Debug, Clone, PartialEq)]
pub enum CellValue {
    Text(String),
    /// A state in words the app chooses (a check's ok, warn, fail), its dot and word in a tone's
    /// colors: for states the contract's run vocabulary does not hold.
    Toned(String, StatusTone),
    /// A run state: its dot in `status-<state>` and its word in `status-<state>-ink`, so the state
    /// is said by its word, not its color alone (principle 22).
    Status(String),
    /// Not there: the quiet dash, never a blank.
    Missing,
}

/// The tone of a state the app names itself: its dot in the tone's color token and its word in
/// the tone's ink (`good` and `good-ink`, `warning`, `critical`, `info`; quiet in
/// `muted-foreground`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusTone {
    Good,
    Warning,
    Critical,
    Info,
    Quiet,
}

impl StatusTone {
    /// The dot's color and the word's ink, as tokens.
    pub fn tokens(self) -> (&'static str, &'static str) {
        match self {
            StatusTone::Good => ("good", "good-ink"),
            StatusTone::Warning => ("warning", "warning-ink"),
            StatusTone::Critical => ("critical", "critical-ink"),
            StatusTone::Info => ("info", "info-ink"),
            StatusTone::Quiet => ("muted-foreground", "muted-foreground"),
        }
    }

    /// How bad it is, for the worst of several: critical over warning over info over good.
    pub fn rank(self) -> u8 {
        match self {
            StatusTone::Critical => 4,
            StatusTone::Warning => 3,
            StatusTone::Info => 2,
            StatusTone::Good => 1,
            StatusTone::Quiet => 0,
        }
    }
}

/// A cell: what it shows, and what it sorts by when that is not its words.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub value: CellValue,
    pub sort: Option<f64>,
}

impl Cell {
    pub fn text(s: impl Into<String>) -> Cell {
        Cell {
            value: CellValue::Text(s.into()),
            sort: None,
        }
    }

    pub fn status(state: impl Into<String>) -> Cell {
        Cell {
            value: CellValue::Status(state.into()),
            sort: None,
        }
    }

    /// A state the app names (ok, warn, fail), its dot and word in `tone`'s colors.
    /// A status, as the header's lead and a pane's fact say it too: by the contract's maps, or
    /// in the app's own tone.
    pub fn state(status: crate::status::Status) -> Cell {
        match status.tone() {
            Some(tone) => Cell::toned(status.words().to_string(), tone),
            None => Cell::status(status.words().to_string()),
        }
    }

    pub fn toned(state: impl Into<String>, tone: StatusTone) -> Cell {
        Cell {
            value: CellValue::Toned(state.into(), tone),
            sort: None,
        }
    }

    pub fn missing() -> Cell {
        Cell {
            value: CellValue::Missing,
            sort: None,
        }
    }

    /// `Some` text, else the dash.
    pub fn maybe(s: Option<impl Into<String>>) -> Cell {
        s.map_or_else(Cell::missing, Cell::text)
    }

    /// Sort by a number rather than the words (`sortValue`).
    pub fn sort_by(mut self, value: f64) -> Cell {
        self.sort = Some(value);
        self
    }

    /// The words the cell shows (a missing value's are empty).
    pub fn words(&self) -> &str {
        match &self.value {
            CellValue::Text(s) | CellValue::Status(s) | CellValue::Toned(s, _) => s,
            CellValue::Missing => "",
        }
    }

    fn width(&self, look: &Look) -> usize {
        match &self.value {
            CellValue::Text(s) => text::width(s),
            CellValue::Status(s) | CellValue::Toned(s, _) => 2 + text::width(s),
            CellValue::Missing => text::width(look.glyphs().missing),
        }
    }
}

/// A row's tone (`rowTone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowTone {
    #[default]
    Plain,
    Critical,
    Warning,
    /// The cells' content quiet.
    Muted,
}

/// How a row action is drawn on its row besides its menu (`inline`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InlineAction {
    /// In the row's menu only.
    #[default]
    Menu,
    /// Also an icon button on the row (`inline: true`): its icon alone, three columns, its label
    /// its name. An action without an icon is not drawn so.
    Icon,
    /// Also its label beside its icon on the row (`inline: label`): an extra-small ghost button.
    Label,
}

/// One thing a row's menu offers (`rowActions`, a `DataAction`), or a rule between groups of them
/// ([`RowAction::separator`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RowAction {
    pub label: String,
    /// A glyph before the label, in the look's character set; an icon button needs one.
    pub icon: Option<String>,
    /// Drawn in the critical ink, on the row and in the menu.
    pub destructive: bool,
    pub disabled: bool,
    /// Why it cannot be taken now: given, it is shut and says why, under its label in the menu
    /// and in the status line for its button on the row (the web's tooltip).
    pub reason: Option<String>,
    pub inline: InlineAction,
    /// A rule between groups of actions in the menu; nothing else of it is read.
    pub separator: bool,
}

impl RowAction {
    pub fn new(label: impl Into<String>) -> RowAction {
        RowAction {
            label: label.into(),
            ..RowAction::default()
        }
    }

    /// A rule between groups of actions in the row's menu.
    pub fn separator() -> RowAction {
        RowAction {
            separator: true,
            ..RowAction::default()
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shut, saying why (`reason`); `None` leaves it open.
    pub fn reason(mut self, reason: Option<impl Into<String>>) -> Self {
        self.reason = reason.map(Into::into);
        self
    }

    /// Also drawn on the row (`inline`): an icon button, or its label beside its icon.
    pub fn inline(mut self, inline: InlineAction) -> Self {
        self.inline = inline;
        self
    }

    /// It cannot be taken: disabled, or shut with a reason.
    pub fn is_shut(&self) -> bool {
        self.disabled || self.reason.is_some()
    }

    /// Drawn as a button on its row: inline, and an icon button only with its icon.
    fn on_row(&self) -> bool {
        !self.separator
            && match self.inline {
                InlineAction::Menu => false,
                InlineAction::Icon => self.icon.is_some(),
                InlineAction::Label => true,
            }
    }
}

/// When a row's menu button is drawn (`actionButton`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActionButton {
    /// On every row with actions.
    #[default]
    Always,
    /// On the row under the pointer, and on the active row while the table has keyboard focus.
    Hover,
    /// Never: the row's menu opens by Shift+F10 alone (the web's right click).
    None,
}

/// When a row's inline actions are drawn (`inlineActions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InlineActions {
    /// On the row under the pointer, and on the active row while the table has keyboard focus;
    /// their columns kept on every row.
    #[default]
    Hover,
    /// On every row, and on a card's title line before its menu button.
    Always,
}

/// A piece at a row's end: an inline action by its index among the row's actions, or the menu
/// button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EndPiece {
    Inline(usize),
    Menu,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub cells: Vec<Cell>,
    pub tone: RowTone,
    /// The row's detail (`detail`): labeled lines it opens under itself.
    pub detail: Vec<(String, String)>,
    /// Its depth in a tree (`childRows`): a row deeper than the one before it is that row's child.
    pub depth: u8,
    /// What its menu offers (`rowActions`), some also drawn on the row ([`RowAction::inline`]).
    pub actions: Vec<RowAction>,
}

impl Row {
    pub fn new(cells: impl IntoIterator<Item = Cell>) -> Row {
        Row {
            cells: cells.into_iter().collect(),
            tone: RowTone::Plain,
            detail: Vec::new(),
            depth: 0,
            actions: Vec::new(),
        }
    }

    /// What the row's menu offers (`rowActions`): its menu button at the row's end, and the
    /// actions drawn inline before it.
    pub fn actions(mut self, actions: impl IntoIterator<Item = RowAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// A child of the row before it at a lesser depth (`childRows`): shown while that row is open,
    /// its first cell set in under its parent's.
    pub fn child(self) -> Self {
        self.depth(1)
    }

    /// Its depth in the tree: 0 a root, 1 a child, 2 a grandchild.
    pub fn depth(mut self, depth: u8) -> Self {
        self.depth = depth;
        self
    }

    /// A detail the row opens under itself: Enter, Right or a press opens it, Left closes it.
    pub fn detail(mut self, lines: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        self.detail = lines.into_iter().map(|(l, v)| (l.into(), v.into())).collect();
        self
    }

    pub fn tone(mut self, tone: RowTone) -> Self {
        self.tone = tone;
        self
    }
}

/// A column's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Ascending,
    Descending,
}

/// The words a table says, with the spec's English defaults (`WORDS` in sokkel-ui).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableWords {
    pub rows: Plural,
    pub range: String,
    pub selected: String,
    pub empty: String,
    pub ascending: String,
    pub descending: String,
    pub unsorted: String,
    pub select_row: String,
    pub select_all: String,
    pub clear: String,
    pub loaded: String,
    pub page: String,
    pub load_more: String,
    /// The columns menu's button and its title.
    pub columns: String,
    /// A column's move buttons in the columns menu: `{column}` written in.
    pub move_up: String,
    pub move_down: String,
    /// A row's grip, while the rows reorder: `{row}` written in.
    pub move_row: String,
    /// After a row moved: `{row}`, `{place}` and `{count}` written in.
    pub row_moved: String,
    /// The sort menu's button while nothing sorts, and its title.
    pub sort: String,
    /// The view switch's two buttons.
    pub table_view: String,
    pub grid_view: String,
    /// A row's menu button.
    pub actions: String,
}

impl Default for TableWords {
    fn default() -> Self {
        TableWords {
            rows: Plural::new("{count} row", "{count} rows"),
            range: "{from}–{to} of {total}".into(),
            selected: "{count} selected".into(),
            empty: "Nothing here.".into(),
            ascending: "Ascending".into(),
            descending: "Descending".into(),
            unsorted: "As given".into(),
            select_row: "Select row".into(),
            select_all: "Select all rows".into(),
            clear: "Clear".into(),
            loaded: "{count} loaded".into(),
            page: "Page {page} of {pages}".into(),
            load_more: "Load more".into(),
            columns: "Columns".into(),
            move_up: "Move {column} up".into(),
            move_down: "Move {column} down".into(),
            move_row: "Move {row}".into(),
            row_moved: "{row} moved to {place} of {count}".into(),
            sort: "Sort".into(),
            table_view: "Table".into(),
            grid_view: "Grid".into(),
            actions: "Actions".into(),
        }
    }
}

impl TableWords {
    /// A word by its message id (`dataTable.range`, `dataTable.empty`); a counted word
    /// (`dataTable.rows`) by its `other` form.
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "dataTable.rows" => &self.rows.other,
            "dataTable.range" => &self.range,
            "dataTable.selected" => &self.selected,
            "dataTable.empty" => &self.empty,
            "dataTable.ascending" => &self.ascending,
            "dataTable.descending" => &self.descending,
            "dataTable.unsorted" => &self.unsorted,
            "dataTable.selectRow" => &self.select_row,
            "dataTable.selectAll" => &self.select_all,
            "dataTable.clear" => &self.clear,
            "dataTable.loaded" => &self.loaded,
            "dataTable.page" => &self.page,
            "dataTable.loadMore" => &self.load_more,
            "dataTable.columns" => &self.columns,
            "dataTable.moveUp" => &self.move_up,
            "dataTable.moveDown" => &self.move_down,
            "dataTable.moveRow" => &self.move_row,
            "dataTable.rowMoved" => &self.row_moved,
            "dataTable.sort" => &self.sort,
            "dataTable.tableView" => &self.table_view,
            "dataTable.gridView" => &self.grid_view,
            "dataTable.actions" => &self.actions,
            _ => return None,
        })
    }

    /// What the status line says after a row moved: `nightly-export moved to 2 of 5`.
    pub fn moved(&self, row: &str, place: usize, of: usize) -> String {
        self.row_moved
            .replace("{row}", row)
            .replace("{place}", &count(place))
            .replace("{count}", &count(of))
    }
}

/// A count as sokkel-ui writes it today (`en-US`, until the locale lands): `1,200`.
pub fn count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// What a key did to the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableEvent {
    Ignored,
    /// The active row moved.
    Moved,
    /// The order changed.
    Sorted,
    /// The selection changed.
    Selected,
    /// A row was picked (Enter, or Space where the table does not select): its index among the rows.
    Opened(usize),
    /// A cell's edit was saved (Enter or Tab): the row's index among the rows and the column; the
    /// value typed is in [`TableState::saved`]. The app keeps it, or turns it down and says why.
    Edited {
        row: usize,
        column: usize,
    },
    /// A row's actions were asked for (its menu button pressed, or Shift+F10 on the active row):
    /// its index among the rows. The app opens its menu at [`Table::actions_area`], its rows
    /// [`Table::actions_menu`].
    Actions(usize),
    /// An action drawn on a row was pressed: the row's index among the rows, and the action's
    /// among its actions. A shut one is never taken: its press says its reason.
    Action {
        row: usize,
        action: usize,
    },
    /// A row's detail opened (true) or closed: its index among the rows.
    Detail(usize, bool),
    /// The pager asked for this page (counted from 1): the app loads it and gives its rows.
    Page(usize),
    /// Load more was pressed: the app gives the rows after these.
    LoadMore,
    /// A row moved a place (`onReorder`): from and to among the rows as given. The app applies it
    /// to its rows ([`crate::move_item`]); the table's selection, open rows and active row have
    /// followed it already.
    Reordered {
        from: usize,
        to: usize,
    },
    /// The columns menu opened or closed, showed or hid a column, or moved one
    /// ([`TableState::columns`], [`TableState::hidden`]): the app may keep them.
    Columns,
    /// The bar's view switch chose the table or the grid ([`TableState::view`]): the app may keep
    /// it.
    View,
}

/// One line of cards: a group's head across the grid (its name and count), or the cards on it by
/// their places.
#[derive(Debug, Clone, PartialEq, Eq)]
enum CardLine {
    Head(String, usize),
    Cards(Vec<usize>),
}

/// One line of the table's body: a group's head (its name and count), or a row by its place.
#[derive(Debug, Clone, PartialEq, Eq)]
enum BodyLine {
    Head(String, usize),
    Row(usize),
    /// A line of an open row's detail: the row's place and the line.
    Detail(usize, usize),
}

/// Whether a row has children: the row after it is deeper.
fn has_children(rows: &[Row], row: usize) -> bool {
    rows.get(row + 1).is_some_and(|n| n.depth > rows[row].depth)
}

/// The row's parent: the nearest row before it at a lesser depth.
fn parent_of(rows: &[Row], row: usize) -> Option<usize> {
    let d = rows.get(row)?.depth;
    (d > 0).then(|| (0..row).rev().find(|&j| rows[j].depth < d)).flatten()
}

/// Whether a row shows: each of its ancestors open.
fn shown(rows: &[Row], row: usize, expanded: &BTreeSet<usize>) -> bool {
    let mut at = row;
    while let Some(p) = parent_of(rows, at) {
        if !expanded.contains(&p) {
            return false;
        }
        at = p;
    }
    true
}

/// The words a row's cell in `column` gives its group.
fn group_key(rows: &[Row], row: usize, column: usize) -> String {
    rows[row]
        .cells
        .get(column)
        .map_or(String::new(), |c| c.words().to_string())
}

/// The table's two views (`view`): rows under heads, or cards in a grid ([`Table::grid`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableView {
    #[default]
    Table,
    Grid,
}

/// The bar's controls that are Tab stops of their own, before the table's one stop, in their
/// order along the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarStop {
    /// The sort menu's button, over cards.
    Sort,
    /// The view switch's Table button.
    TableView,
    /// The view switch's Grid button.
    GridView,
    /// The Columns button, in the table view.
    Columns,
}

/// What lives between frames: the active row, the scroll, the order, the selection.
#[derive(Debug, Clone, Default)]
pub struct TableState {
    /// The active row, as a place in the drawn order.
    pub active: usize,
    /// The first place drawn.
    pub offset: usize,
    pub sort: Option<(usize, SortDir)>,
    /// Selected rows, by their index among the rows given.
    pub selected: BTreeSet<usize>,
    /// The head the keys chose in the head row, while they are there.
    pub head: Option<usize>,
    /// The row picked for a detail beside the list.
    pub opened: Option<usize>,
    /// The rows whose detail is open, by their index among the rows.
    pub expanded: BTreeSet<usize>,
    /// The active cell's column, in a table that edits.
    pub cell: usize,
    /// The cell being edited, while it is: its text and cursor.
    pub edit: Option<crate::text_field::FieldState>,
    /// Columns a resize left at a width of their own, in columns, by the column.
    pub sizes: BTreeMap<usize, u16>,
    /// The column whose edge a press took, while it is dragged.
    pub resizing: Option<usize>,
    /// The value the last [`TableEvent::Edited`] saved.
    pub saved: Option<String>,
    /// Where the terminal's cursor goes while a cell is edited.
    edit_cursor: Option<ratatui::layout::Position>,
    /// Rows grouped by this column's value (`groupBy`), each group under its head, the groups in
    /// the order they first come, sorted within.
    pub group: Option<usize>,
    /// How many rows the last frame showed: a view's worth for PageUp and PageDown.
    in_view: usize,
    /// Whether the last frame stacked the rows as cards.
    stacked: bool,
    /// The last frame's room for the columns.
    room: u16,
    /// The head's rows in the last frame: two where a head wrapped.
    head_rows: u16,
    /// The columns in the reader's order, by their index among the columns given (the columns
    /// menu's moves); empty, or not every column once, is the order given. The first stays first.
    pub columns: Vec<usize>,
    /// Columns the columns menu hid, by their index among the columns given.
    pub hidden: BTreeSet<usize>,
    /// The columns menu, while it is open: its highlighted row.
    pub menu: Option<usize>,
    /// The bar's control with keyboard focus, a Tab stop of its own before the table's
    /// ([`Table::enter`]); none while the focus is on the table's own stop.
    pub bar_stop: Option<BarStop>,
    /// The sort menu, while it is open over cards: its highlighted row.
    pub sort_menu: Option<usize>,
    /// The view shown, where the table offers the grid ([`Table::grid`]).
    pub view: TableView,
    /// The date editor, while a date cell is open in it ([`Column::date`]).
    pub date: Option<crate::date_field::DateState>,
    /// Cards a line in the last frame: one stacked, more in the grid.
    per_line: usize,
    /// The window the last frame drew in (the buffer's area): the date editor's calendar, a
    /// popup, may stand anywhere in it, past the table's frame.
    window: Rect,
    /// The row a press on its grip took, by its place, while it is dragged.
    pub lifted: Option<usize>,
    /// What the last move said, for the status line until the next key ([`Table::tip`]).
    pub said: Option<String>,
}

impl TableState {
    pub fn sorted_by(mut self, column: usize, dir: SortDir) -> Self {
        self.sort = Some((column, dir));
        self
    }

    /// The lines of cards over the places shown, `per` a line: while grouped, a group's head
    /// before its cards, each group starting a line of its own.
    fn card_lines(&self, rows: &[Row], per: usize) -> Vec<CardLine> {
        let per = per.max(1);
        let vis = self.visible(rows);
        let Some(g) = self.group else {
            return vis.chunks(per).map(|c| CardLine::Cards(c.to_vec())).collect();
        };
        let order = self.order(rows);
        let key = |p: usize| group_key(rows, order[p], g);
        let mut out = Vec::new();
        let mut i = 0;
        while i < vis.len() {
            let k = key(vis[i]);
            let j = i + vis[i..].iter().take_while(|&&p| key(p) == k).count();
            let n = order.iter().filter(|&&r| group_key(rows, r, g) == k).count();
            out.push(CardLine::Head(k, n));
            out.extend(vis[i..j].chunks(per).map(|c| CardLine::Cards(c.to_vec())));
            i = j;
        }
        out
    }

    /// The place `by` lines of cards from the active card, in its column where that line has
    /// one (else the line's last): past the last line the last card, before the first the first.
    fn card_step(&self, rows: &[Row], by: isize) -> usize {
        let lines: Vec<Vec<usize>> = self
            .card_lines(rows, self.per_line)
            .into_iter()
            .filter_map(|l| match l {
                CardLine::Cards(c) => Some(c),
                CardLine::Head(..) => None,
            })
            .collect();
        let Some((li, col)) = lines
            .iter()
            .enumerate()
            .find_map(|(li, l)| l.iter().position(|&p| p == self.active).map(|c| (li, c)))
        else {
            return self.active;
        };
        let to = li as isize + by;
        if to < 0 {
            return lines[0][0];
        }
        match lines.get(to as usize) {
            Some(l) => l[col.min(l.len() - 1)],
            None => *lines.last().and_then(|l| l.last()).unwrap_or(&self.active),
        }
    }

    /// Where the date editor's calendar may stand: the window the last frame drew in, else the
    /// table's own box.
    fn calendar_window(&self, area: Rect) -> Rect {
        if self.window.area() > 0 { self.window } else { area }
    }

    /// Rows grouped by `column`'s value, each group under a head naming it with its count.
    pub fn grouped_by(mut self, column: usize) -> Self {
        self.group = Some(column);
        self
    }

    /// The body's lines in drawn order: a group's head before its rows while grouped, else the
    /// rows alone, each by its place.
    fn lines(&self, rows: &[Row]) -> Vec<BodyLine> {
        let order = self.order(rows);
        let detail = |place: usize| {
            let row = order[place];
            let n = if self.expanded.contains(&row) {
                rows[row].detail.len()
            } else {
                0
            };
            (0..n).map(move |i| BodyLine::Detail(place, i))
        };
        let seen = |p: &usize| shown(rows, order[*p], &self.expanded);
        let Some(g) = self.group else {
            return (0..order.len())
                .filter(seen)
                .flat_map(|p| std::iter::once(BodyLine::Row(p)).chain(detail(p)))
                .collect();
        };
        let mut out = Vec::new();
        let mut last: Option<String> = None;
        for (place, &row) in order.iter().enumerate() {
            if !seen(&place) {
                out.extend(detail(place));
                continue;
            }
            let key = group_key(rows, row, g);
            if last.as_ref() != Some(&key) {
                let n = order.iter().filter(|&&r| group_key(rows, r, g) == key).count();
                out.push(BodyLine::Head(key.clone(), n));
                last = Some(key);
            }
            out.push(BodyLine::Row(place));
            out.extend(detail(place));
        }
        out
    }

    /// The rows in the order drawn: as given, or by the sorted column.
    pub fn order(&self, rows: &[Row]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..rows.len()).collect();
        if let Some((c, dir)) = self.sort {
            order.sort_by(|&a, &b| {
                let (x, y) = (rows[a].cells.get(c), rows[b].cells.get(c));
                let gone = |v: Option<&Cell>| v.is_none_or(|v| v.value == CellValue::Missing);
                // A missing value sorts last, whichever way.
                match (gone(x), gone(y)) {
                    (true, false) => Ordering::Greater,
                    (false, true) => Ordering::Less,
                    _ => {
                        let o = compare(x, y);
                        if dir == SortDir::Descending { o.reverse() } else { o }
                    }
                }
            });
        }
        // Grouped: the groups in the order they first come among the rows, each sorted within.
        if let Some(g) = self.group {
            let mut firsts: Vec<String> = Vec::new();
            for r in 0..rows.len() {
                let k = group_key(rows, r, g);
                if !firsts.contains(&k) {
                    firsts.push(k);
                }
            }
            order.sort_by_key(|&r| firsts.iter().position(|k| *k == group_key(rows, r, g)).unwrap_or(0));
        }
        // A tree: the roots in that order, each followed by its descendants as given.
        if rows.iter().any(|r| r.depth > 0) {
            let mut tree = Vec::with_capacity(order.len());
            for &r in order.iter().filter(|&&r| rows[r].depth == 0) {
                tree.push(r);
                tree.extend((r + 1..rows.len()).take_while(|&j| rows[j].depth > 0));
            }
            order = tree;
        }
        order
    }

    /// A key in a table that edits: while a cell is open it goes to the cell; else Left and Right
    /// move the active cell, and Enter or a typed character opens an editable one. `None` leaves
    /// the key to the rows.
    fn edit_key(&mut self, table: &Table, key: KeyPress) -> Option<TableEvent> {
        // The active cell among the columns drawn: a hidden one gives way to the first.
        let shown = &table.shown;
        if !shown.contains(&self.cell) {
            self.cell = shown.first().copied().unwrap_or(0);
        }
        let pos = shown.iter().position(|&c| c == self.cell).unwrap_or(0);
        if let Some(ds) = self.date.take() {
            return self.date_key(table, key, ds, pos);
        }
        if let Some(mut field) = self.edit.take() {
            let row = self.active_row(table.rows)?;
            let column = self.cell;
            let value = field.value().to_string();
            let saved = TableEvent::Edited { row, column };
            return Some(match key.key {
                Key::Escape => TableEvent::Moved,
                Key::Enter => {
                    let event = saved;
                    self.saved = Some(value);
                    // Down a row, as a sheet moves.
                    let vis = self.visible(table.rows);
                    let at = vis.iter().position(|&p| p == self.active).unwrap_or(0);
                    self.active = vis.get(at + 1).copied().unwrap_or(self.active);
                    event
                }
                Key::Tab => {
                    let event = saved;
                    self.saved = Some(value);
                    // On to the next editable column drawn.
                    if let Some(&c) = shown[pos + 1..].iter().find(|&&c| table.columns[c].editable) {
                        self.cell = c;
                    }
                    event
                }
                // A select editor steps through its choices in place.
                _ if !table.columns[column].choices.is_empty() => {
                    let choices = &table.columns[column].choices;
                    let n = choices.len();
                    let at = choices.iter().position(|c| *c == value);
                    let to = match key.key {
                        Key::Down => Some(at.map_or(0, |a| (a + 1).min(n - 1))),
                        Key::Up => Some(at.map_or(0, |a| a.saturating_sub(1))),
                        Key::Home => Some(0),
                        Key::End => Some(n - 1),
                        Key::Char(ch) if !key.ctrl && !key.alt => {
                            let ch = ch.to_lowercase().next().unwrap_or(ch);
                            let from = at.map_or(0, |a| a + 1);
                            (0..n)
                                .map(|k| (from + k) % n)
                                .find(|&k| choices[k].to_lowercase().starts_with(ch))
                        }
                        _ => None,
                    };
                    let field = match to {
                        Some(k) => crate::text_field::FieldState::new(choices[k].clone()),
                        None => field,
                    };
                    self.edit = Some(field);
                    TableEvent::Moved
                }
                _ => {
                    let input = crate::text_field::TextField::new(table.look, "");
                    field.focus = crate::text_field::FieldFocus::Control;
                    field.handle(&input, key);
                    self.edit = Some(field);
                    TableEvent::Moved
                }
            });
        }
        match key.key {
            Key::Left if pos > 0 => {
                self.cell = shown[pos - 1];
                Some(TableEvent::Moved)
            }
            Key::Right if pos + 1 < shown.len() => {
                self.cell = shown[pos + 1];
                Some(TableEvent::Moved)
            }
            // At the first or the last cell the arrows stay the table's.
            Key::Left | Key::Right => Some(TableEvent::Moved),
            // A date opens as the date field's input: Enter or F2 holding its value, Backspace or
            // Delete empty; a typed character does not open it (as on the web).
            Key::Enter | Key::F(2) | Key::Backspace | Key::Delete
                if table.columns.get(self.cell).is_some_and(|c| c.date) =>
            {
                self.active_row(table.rows)?;
                let mut ds = crate::date_field::DateState::new().focused(crate::date_field::DateFocus::Input);
                if matches!(key.key, Key::Backspace | Key::Delete) {
                    ds.set_typed("");
                }
                self.date = Some(ds);
                Some(TableEvent::Moved)
            }
            // Enter, F2 or a typed character opens it (`,` and `.` are the move's while the rows
            // reorder, taken before this).
            Key::Enter | Key::F(2) | Key::Char(_)
                if table.columns.get(self.cell).is_some_and(|c| c.editable && !c.date) =>
            {
                let row = self.active_row(table.rows)?;
                let held = table.rows[row]
                    .cells
                    .get(self.cell)
                    .map_or(String::new(), |c| c.words().to_string());
                let choices = &table.columns[self.cell].choices;
                // Enter or F2 opens it holding its value; a typed character starts it afresh (a
                // select editor's at the first choice that starts with it).
                let start = match key.key {
                    Key::Char(c) if !choices.is_empty() => {
                        let c = c.to_lowercase().next().unwrap_or(c);
                        choices
                            .iter()
                            .find(|v| v.to_lowercase().starts_with(c))
                            .cloned()
                            .unwrap_or(held)
                    }
                    Key::Char(c) => c.to_string(),
                    _ => held,
                };
                let mut field = crate::text_field::FieldState::new(start);
                field.focus = crate::text_field::FieldFocus::Control;
                self.edit = Some(field);
                Some(TableEvent::Moved)
            }
            _ => None,
        }
    }

    /// A key while a date cell is open: in the calendar its keys (the arrows move the day, Enter
    /// picks it and saves, Escape back to the input); in the input Enter saves what is typed and
    /// moves down, Tab saves and moves on, Escape drops it, Down opens the calendar, the rest
    /// types. A date that does not read keeps it open.
    fn date_key(
        &mut self,
        table: &Table,
        key: KeyPress,
        mut ds: crate::date_field::DateState,
        pos: usize,
    ) -> Option<TableEvent> {
        use crate::date_field::{DateEvent, DateFocus};
        let row = self.active_row(table.rows)?;
        let column = self.cell;
        let field = table.date_editor(row, column);
        let save = |s: &mut TableState, v: Option<String>| {
            s.saved = Some(v.unwrap_or_default());
            TableEvent::Edited { row, column }
        };
        if ds.open {
            return Some(match field.handle(&mut ds, key) {
                DateEvent::ValueChange(v) => save(self, v),
                DateEvent::Closed => {
                    ds.focus = DateFocus::Input;
                    self.date = Some(ds);
                    TableEvent::Moved
                }
                _ => {
                    self.date = Some(ds);
                    TableEvent::Moved
                }
            });
        }
        Some(match key.key {
            Key::Escape => TableEvent::Moved,
            Key::Enter | Key::Tab => match field.leave(&mut ds) {
                DateEvent::Unreadable => {
                    self.date = Some(ds);
                    TableEvent::Moved
                }
                done => {
                    let event = match done {
                        DateEvent::ValueChange(v) => save(self, v),
                        _ => TableEvent::Moved,
                    };
                    if key.key == Key::Enter {
                        self.step_down(table);
                    } else {
                        self.step_on(table, pos);
                    }
                    event
                }
            },
            _ => {
                field.handle(&mut ds, key);
                self.date = Some(ds);
                TableEvent::Moved
            }
        })
    }

    /// Down a row after a save, as a sheet moves.
    fn step_down(&mut self, table: &Table) {
        let vis = self.visible(table.rows);
        let at = vis.iter().position(|&p| p == self.active).unwrap_or(0);
        self.active = vis.get(at + 1).copied().unwrap_or(self.active);
    }

    /// On to the next editable column drawn after a save, from the column at `pos` among them.
    fn step_on(&mut self, table: &Table, pos: usize) {
        if let Some(&c) = table.shown[pos + 1..].iter().find(|&&c| table.columns[c].editable) {
            self.cell = c;
        }
    }

    /// A key while the columns menu is open: Up, Down, Home and End move its highlight, Space or
    /// Enter shows or hides the highlighted column, `,` and `.` move it a place up and down,
    /// Escape closes it back onto its button, Tab closes it and passes on.
    fn menu_key(&mut self, table: &Table, key: KeyPress) -> TableEvent {
        let (rows, of) = table.menu_rows(self);
        let mut at = self.menu.unwrap_or(1);
        if let Some(later) = key.place_move() {
            if let Some(c) = of.get(at).copied().flatten() {
                table.move_column(self, c, later);
            }
            return TableEvent::Columns;
        }
        match key.key {
            Key::Escape => {
                self.menu = None;
                self.bar_stop = Some(BarStop::Columns);
                TableEvent::Columns
            }
            // Tab closes it and moves on from the button, to the table's stop; Shift+Tab closes it
            // and goes to the stop before the button, or passes on before it.
            Key::Tab => {
                self.menu = None;
                self.bar_stop = None;
                TableEvent::Columns
            }
            Key::BackTab => {
                self.menu = None;
                self.back_from(table, BarStop::Columns)
            }
            _ => match crate::popup::handle(&rows, &mut at, key, false) {
                crate::popup::PopupEvent::Chosen(k) => {
                    self.menu = Some(k);
                    // A column that does not hide stays shown: the key does nothing.
                    match of.get(k).copied().flatten() {
                        Some(c) => table.toggle_column(self, c),
                        None => TableEvent::Ignored,
                    }
                }
                _ => {
                    self.menu = Some(at);
                    TableEvent::Moved
                }
            },
        }
    }

    /// Shift+Tab from a bar stop (or its menu): the stop before it, else the focus passes on before
    /// the table, the stop kept for when it comes back.
    fn back_from(&mut self, table: &Table, stop: BarStop) -> TableEvent {
        let stops = table.bar_stops(self);
        let at = stops.iter().position(|&s| s == stop).unwrap_or(0);
        if at > 0 {
            self.bar_stop = Some(stops[at - 1]);
            TableEvent::Moved
        } else {
            self.bar_stop = Some(stop);
            TableEvent::Ignored
        }
    }

    /// A key on one of the bar's stops: Enter or Space presses it (Down too opens the sort
    /// menu), Tab and Shift+Tab move along them.
    fn bar_key(&mut self, table: &Table, stops: &[BarStop], stop: BarStop, key: KeyPress) -> TableEvent {
        let at = stops.iter().position(|&s| s == stop).unwrap_or(0);
        match key.key {
            Key::Tab => {
                self.bar_stop = stops.get(at + 1).copied();
                TableEvent::Moved
            }
            Key::BackTab => self.back_from(table, stop),
            Key::Enter | Key::Char(' ') | Key::Down if stop == BarStop::Sort => {
                let (_, of) = table.sort_rows(self);
                let on = match self.sort {
                    Some((c, _)) => SortChoice::By(c),
                    None => SortChoice::Unsorted,
                };
                self.sort_menu = Some(of.iter().position(|&x| x == Some(on)).unwrap_or(1));
                TableEvent::Moved
            }
            Key::Enter | Key::Char(' ') => match stop {
                BarStop::Columns => {
                    self.menu = Some(1);
                    TableEvent::Columns
                }
                BarStop::TableView => table.switch_view(self, TableView::Table),
                BarStop::GridView => table.switch_view(self, TableView::Grid),
                BarStop::Sort => TableEvent::Ignored,
            },
            _ => TableEvent::Ignored,
        }
    }

    /// A key while the sort menu is open: Up, Down, Home and End move its highlight, Space or
    /// Enter chooses the highlighted row (a column, As given, an order) with the menu open,
    /// Escape closes it onto its button, Tab closes it and moves on.
    fn sort_menu_key(&mut self, table: &Table, key: KeyPress) -> TableEvent {
        let (rows, of) = table.sort_rows(self);
        let mut at = self.sort_menu.unwrap_or(1);
        match key.key {
            Key::Escape => {
                self.sort_menu = None;
                self.bar_stop = Some(BarStop::Sort);
                TableEvent::Moved
            }
            Key::Tab => {
                self.sort_menu = None;
                let stops = table.bar_stops(self);
                let k = stops.iter().position(|&s| s == BarStop::Sort).unwrap_or(0);
                self.bar_stop = stops.get(k + 1).copied();
                TableEvent::Moved
            }
            Key::BackTab => {
                self.sort_menu = None;
                self.back_from(table, BarStop::Sort)
            }
            _ => match crate::popup::handle(&rows, &mut at, key, false) {
                crate::popup::PopupEvent::Chosen(k) => {
                    self.sort_menu = Some(k);
                    match of.get(k).copied().flatten() {
                        Some(choice) => table.choose_sort(self, choice),
                        None => TableEvent::Ignored,
                    }
                }
                _ => {
                    self.sort_menu = Some(at);
                    TableEvent::Moved
                }
            },
        }
    }

    /// Where the terminal's cursor goes: in the cell being edited.
    pub fn cursor_position(&self) -> Option<ratatui::layout::Position> {
        let typing = self.edit.is_some() || self.date.as_ref().is_some_and(|d| !d.open);
        self.edit_cursor.filter(|_| typing)
    }

    /// Whether a cell is open in its editor: keys typed are the editor's.
    pub fn is_editing(&self) -> bool {
        self.edit.is_some() || self.date.is_some()
    }

    /// The places drawn, in order: every row but those under a closed parent.
    fn visible(&self, rows: &[Row]) -> Vec<usize> {
        self.lines(rows)
            .into_iter()
            .filter_map(|l| if let BodyLine::Row(p) = l { Some(p) } else { None })
            .collect()
    }

    /// The row index of the active row.
    pub fn active_row(&self, rows: &[Row]) -> Option<usize> {
        self.order(rows).get(self.active).copied()
    }

    /// Answer a key while the table has focus.
    pub fn handle(&mut self, table: &Table, key: KeyPress) -> TableEvent {
        let arranged = table.arranged(self);
        let table = &arranged;
        let n = table.rows.len();
        if key.alt || key.ctrl {
            return TableEvent::Ignored;
        }
        // What the last move said stands until the next key.
        self.said = None;
        if self.menu.is_some() {
            return self.menu_key(table, key);
        }
        if self.sort_menu.is_some() {
            return self.sort_menu_key(table, key);
        }
        // Without heads there is no head row to sort from: the bar's sort menu sorts.
        let sortable: Vec<usize> = table
            .shown
            .iter()
            .copied()
            .filter(|&c| table.column_heads && table.columns[c].sortable)
            .collect();
        if self.head.is_some_and(|h| !sortable.contains(&h)) {
            self.head = sortable.first().copied();
        }
        // The bar's controls, stops of their own before the table's: Enter or Space presses one,
        // Tab goes on to the next (the last to the table's stop), Shift+Tab back.
        let stops = table.bar_stops(self);
        if let Some(stop) = self.bar_stop.filter(|s| stops.contains(s)) {
            return self.bar_key(table, &stops, stop, key);
        }
        self.bar_stop = None;
        // Shift+Tab from the table's stop goes back to the bar's last stop, where it has one.
        if key.key == Key::BackTab
            && !self.is_editing()
            && let Some(&last) = stops.last()
        {
            self.head = None;
            self.bar_stop = Some(last);
            return TableEvent::Moved;
        }
        if n == 0 && self.head.is_none() {
            return TableEvent::Ignored;
        }
        if let Some(h) = self.head {
            let at = sortable.iter().position(|&c| c == h).unwrap_or(0);
            return match key.key {
                Key::Left => {
                    self.head = Some(sortable[at.saturating_sub(1)]);
                    TableEvent::Moved
                }
                Key::Right => {
                    self.head = Some(sortable[(at + 1).min(sortable.len() - 1)]);
                    TableEvent::Moved
                }
                Key::Enter | Key::Char(' ') => {
                    self.sort = match self.sort {
                        Some((c, SortDir::Ascending)) if c == h => Some((h, SortDir::Descending)),
                        Some((c, SortDir::Descending)) if c == h => None,
                        _ => Some((h, SortDir::Ascending)),
                    };
                    TableEvent::Sorted
                }
                Key::Down => {
                    self.head = None;
                    self.active = 0;
                    TableEvent::Moved
                }
                // The chosen head's edge: < and > move it 2 columns (16 px), = puts it back.
                Key::Char(k @ ('<' | '>' | '=')) if table.columns[h].resizable => {
                    if k == '=' {
                        self.sizes.remove(&h);
                    } else {
                        let now =
                            self.sizes.get(&h).copied().unwrap_or_else(|| {
                                table.widths_sized(self.room, &self.sizes).get(h).copied().unwrap_or(8)
                            });
                        let min = (text::width(&table.columns[h].header) as u16 + 2).max(4);
                        let to = if k == '<' { now.saturating_sub(2) } else { now + 2 };
                        self.sizes.insert(h, to.clamp(min, self.room.max(min)));
                    }
                    TableEvent::Moved
                }
                _ => TableEvent::Ignored,
            };
        }
        // Shift+F10 opens the active row's menu, the web's right click (the menu key is not
        // reported).
        if key.key == Key::F(10)
            && key.shift
            && !self.is_editing()
            && table.has_actions()
            && let Some(row) = self.active_row(table.rows)
        {
            return TableEvent::Actions(row);
        }
        // `,` and `.` move the active row a place while the rows reorder (Alt with ArrowUp and
        // ArrowDown in the spec), before an editor's typed character.
        if table.gripped
            && !self.is_editing()
            && let Some(later) = key.place_move()
        {
            let from = self.active.min(n - 1);
            let to = if later { from + 1 } else { from.wrapping_sub(1) };
            // At an end the key does nothing else.
            return if to < n {
                table.move_row(self, from, to)
            } else {
                TableEvent::Moved
            };
        }
        // Cards edit nowhere: the grid's keys are the rows'.
        let carded = table.carded(self);
        if table.editing
            && !carded
            && let Some(event) = self.edit_key(table, key)
        {
            return event;
        }
        // The keys move over the rows shown: a closed parent's children are passed over.
        let vis = self.visible(table.rows);
        let last = vis.len().saturating_sub(1);
        let at = vis.iter().position(|&p| p == self.active).unwrap_or(0);
        let page = self.in_view.max(1);
        // Over cards Up and Down move a line of them, Left and Right a card.
        let moved = |s: &mut TableState, to: usize| {
            s.active = vis.get(to.min(last)).copied().unwrap_or(0);
            TableEvent::Moved
        };
        match key.key {
            Key::Down | Key::Up if carded => {
                self.active = self.card_step(table.rows, if key.key == Key::Down { 1 } else { -1 });
                TableEvent::Moved
            }
            Key::Down => moved(self, at + 1),
            Key::Right if carded => moved(self, at + 1),
            Key::Left if carded => moved(self, at.saturating_sub(1)),
            Key::Up if at == 0 && !carded && !sortable.is_empty() => {
                // Into the head row, on the sorted head, else the first sortable one.
                self.head = Some(match self.sort {
                    Some((c, _)) if sortable.contains(&c) => c,
                    _ => sortable[0],
                });
                TableEvent::Moved
            }
            Key::Up => moved(self, at.saturating_sub(1)),
            Key::PageDown => moved(self, at + page),
            Key::PageUp => moved(self, at.saturating_sub(page)),
            Key::Home => moved(self, 0),
            Key::End => moved(self, last),
            Key::Right | Key::Left | Key::Enter
                if self
                    .active_row(table.rows)
                    .is_some_and(|r| table.opens(r) || key.key == Key::Left && parent_of(table.rows, r).is_some()) =>
            {
                let r = self.active_row(table.rows).unwrap_or(0);
                let open = match key.key {
                    Key::Right => true,
                    Key::Left => false,
                    _ => !self.expanded.contains(&r),
                };
                if open == self.expanded.contains(&r) || !table.opens(r) {
                    // Left on a child with nothing open goes to its parent.
                    if key.key == Key::Left
                        && let Some(p) = parent_of(table.rows, r)
                    {
                        let order = self.order(table.rows);
                        self.active = order.iter().position(|&x| x == p).unwrap_or(self.active);
                        return TableEvent::Moved;
                    }
                    return TableEvent::Ignored;
                }
                if open {
                    self.expanded.insert(r);
                } else {
                    self.expanded.remove(&r);
                }
                TableEvent::Detail(r, open)
            }
            Key::Char(' ') if table.selectable => {
                if let Some(r) = self.active_row(table.rows)
                    && !self.selected.remove(&r)
                {
                    self.selected.insert(r);
                }
                TableEvent::Selected
            }
            Key::Char(' ') | Key::Enter => match self.active_row(table.rows) {
                Some(r) => {
                    self.opened = Some(r);
                    TableEvent::Opened(r)
                }
                None => TableEvent::Ignored,
            },
            _ => TableEvent::Ignored,
        }
    }
}

fn compare(a: Option<&Cell>, b: Option<&Cell>) -> Ordering {
    let key = |c: Option<&Cell>| c.map(|c| (c.sort, c.words().to_string()));
    match (key(a), key(b)) {
        (Some((Some(x), _)), Some((Some(y), _))) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        (Some((_, x)), Some((_, y))) => x.cmp(&y),
        _ => Ordering::Equal,
    }
}

/// The table's two variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableVariant {
    #[default]
    Table,
    /// A list: wider side padding, and cards as soon as its columns no longer fit.
    List,
}

/// The bar over the heads: a search at its start and the count at its end; while rows are
/// selected, the selection bar ("{count} selected" and Clear).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableBar {
    pub query: String,
    pub placeholder: String,
    pub focused: bool,
}

/// Where a drawn table put its rows: one reading for drawing and for hitting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Geom {
    inner: Rect,
    pad: u16,
    bar_y: Option<u16>,
    head_y: u16,
    rule_y: u16,
    /// Whether the rule under the heads (or the bar) is drawn.
    ruled: bool,
    body: Rect,
}

/// The one table. Build it each frame and draw it with its [`TableState`].
#[derive(Debug, Clone)]
pub struct Table<'a> {
    look: &'a Look,
    columns: &'a [Column],
    rows: &'a [Row],
    selectable: bool,
    focused: bool,
    hovered: Option<usize>,
    total: Option<usize>,
    loading: bool,
    failed: Option<PageState<'a>>,
    words: TableWords,
    variant: TableVariant,
    framed: bool,
    row_actions: bool,
    /// When a row's menu button is drawn (`actionButton`).
    action_button: ActionButton,
    /// When a row's inline actions are drawn (`inlineActions`).
    inline_actions: InlineActions,
    /// The row piece under the pointer: a row's place and its inline action, or its menu button
    /// (`None`).
    action_hover: Option<(usize, Option<usize>)>,
    editing: bool,
    /// The pager: this page and how many there are (counted from 1).
    paging: Option<(usize, usize)>,
    load_more: bool,
    /// How many rows come before these in the whole (a page's start), for the range.
    before: usize,
    bar: Option<TableBar>,
    /// The bar holds the search ([`Table::bar`]); a plain bar ([`Table::plain_bar`]) holds none.
    bar_search: bool,
    /// The bar stays over an empty table that would hold only the Columns button (`bar` true).
    keep_bar: bool,
    /// Below this many columns of its own box the rows stack (`stackBelow`); None never stacks.
    stack_below: Option<u16>,
    /// The narrowest its columns go (`minWidth`), in columns; never less than their least width.
    min_width: u16,
    /// The reader puts the rows in order (`onReorder`).
    reorder: bool,
    /// The columns menu moves columns (`reorderable`, true by default).
    reorderable: bool,
    /// The columns drawn, in order, by their index among the columns given: as given, or as the
    /// state arranges them ([`Table::arranged`]).
    shown: Vec<usize>,
    /// The rows reorder now: [`Table::reorder`], and drawn as given. Each row draws its grip.
    gripped: bool,
    /// The row whose grip the pointer is on, by its place.
    grip_hover: Option<usize>,
    /// The bar offers the grid view (`card`): its switch between Table and Grid.
    grid: bool,
    /// The narrowest a grid card goes, in columns (`cardWidth`, 12rem).
    card_width: u16,
    /// The day the date editor's calendar marks as today, `YYYY-MM-DD`; the clock's when none.
    today: Option<String>,
    /// The view switch's button under the pointer.
    view_hover: Option<TableView>,
    /// The rows are drawn under their column heads (`columnHeads`, true by default).
    column_heads: bool,
}

/// A grid card's least width by default (`cardWidth`, 12rem, 192 px).
const CARD_WIDTH_PX: f64 = 192.0;

/// What a row of the sort menu chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortChoice {
    Unsorted,
    By(usize),
    Dir(SortDir),
}

/// Where the bar's pieces stand in a frame.
#[derive(Debug, Clone, Copy, Default)]
struct BarLayout {
    search: Option<Rect>,
    /// The count ends a column before this.
    count_end: u16,
    sort: Option<Rect>,
    views: Option<(Rect, Rect)>,
    columns: Option<Rect>,
}

/// A card's columns by their places (`stack`), each the index of a column, in the order shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct CardParts {
    /// Before the title on its line.
    leads: Vec<usize>,
    /// The first column shown that is neither a lead nor an end value.
    title: Option<usize>,
    /// At the end of the title's line.
    ends: Vec<usize>,
    /// A line each, under the title's line.
    lines: Vec<usize>,
}

/// A stacked line's value stands this many columns after the column of names (`cardLabelGap`,
/// 12 px): the table's own gap between cells, so the names read as a column of their own.
const CARD_LABEL_GAP: u16 = 2;

/// A placeholder card's bar for its end values, at its title line's end (the web's 48 px).
const END_BAR: u16 = 6;

/// Where cards stand: the room under the bar, cards a line, their size and gaps.
#[derive(Debug, Clone, Copy)]
struct CardGeom {
    body: Rect,
    per_line: usize,
    card_h: u16,
    gap_x: u16,
    gap_y: u16,
}

impl CardGeom {
    /// The card in column `col` of a line of cards whose top is at `y`.
    fn rect(&self, y: u16, col: usize) -> Rect {
        let n = self.per_line as u16;
        let room = self.body.width.saturating_sub(self.gap_x * n.saturating_sub(1));
        let (base, more) = (room / n.max(1), room % n.max(1));
        let c = col as u16;
        let x = self.body.x + c * (base + self.gap_x) + c.min(more);
        let w = base + u16::from(c < more);
        Rect::new(x, y, w, self.card_h)
    }

    /// The lines from `offset` that fit in the view, each with its top: a head one row, a line
    /// of cards `card_h`; a gap between lines, none between a head and its cards.
    fn placed(&self, lines: &[CardLine], offset: usize) -> Vec<(usize, u16)> {
        let mut out = Vec::new();
        let mut y = self.body.y;
        for i in offset..lines.len() {
            if i > offset && !matches!(lines[i - 1], CardLine::Head(..)) {
                y += self.gap_y;
            }
            let h = match lines[i] {
                CardLine::Head(..) => 1,
                CardLine::Cards(_) => self.card_h,
            };
            if y + h > self.body.bottom() {
                break;
            }
            out.push((i, y));
            y += h;
        }
        out
    }
}

/// A table's `stackBelow` (576 px) and `minWidth` (768 px, 48rem), in columns.
const STACK_BELOW_PX: f64 = 576.0;
const MIN_WIDTH_PX: f64 = 768.0;

impl<'a> Table<'a> {
    pub fn new(look: &'a Look, columns: &'a [Column], rows: &'a [Row]) -> Table<'a> {
        Table {
            look,
            columns,
            rows,
            selectable: false,
            focused: false,
            hovered: None,
            total: None,
            loading: false,
            failed: None,
            words: TableWords::default(),
            variant: TableVariant::Table,
            framed: true,
            row_actions: false,
            action_button: ActionButton::Always,
            inline_actions: InlineActions::Hover,
            action_hover: None,
            editing: false,
            paging: None,
            load_more: false,
            before: 0,
            bar: None,
            bar_search: false,
            keep_bar: false,
            stack_below: Some(cols(STACK_BELOW_PX)),
            min_width: cols(MIN_WIDTH_PX),
            reorder: false,
            reorderable: true,
            shown: (0..columns.len()).collect(),
            gripped: false,
            grip_hover: None,
            grid: false,
            card_width: cols(CARD_WIDTH_PX),
            today: None,
            view_hover: None,
            column_heads: true,
        }
    }

    /// Offers the grid view (`card`): the bar's switch between Table and Grid
    /// ([`TableState::view`]), two extra-small buttons at its end, each a Tab stop. In the grid
    /// each row is a card as a stacked row is drawn (its title line, then a line of each column's
    /// name and value), as many a line as are at least [`Table::card_width`] wide, sharing what is
    /// left; Up and Down move a line of cards, Left and Right a card. Over cards the bar holds the
    /// sort menu in place of the heads, and no Columns button.
    pub fn grid(mut self, on: bool) -> Self {
        self.grid = on;
        self
    }

    /// The narrowest a grid card goes, in columns (`cardWidth`, 12rem: 23 columns).
    pub fn card_width(mut self, cols: u16) -> Self {
        self.card_width = cols.max(8);
        self
    }

    /// The view switch's button under the pointer: the one not shown takes the hover ground in
    /// `foreground`.
    pub fn view_hovered(mut self, view: Option<TableView>) -> Self {
        self.view_hover = view;
        self
    }

    /// Draws the rows without their column heads (`columnHeads` false). With a bar and a column
    /// that sorts, the bar holds the sort menu's button in their place, as over cards.
    pub fn column_heads(mut self, on: bool) -> Self {
        self.column_heads = on;
        self
    }

    /// The day the date editor's calendar marks as today, `YYYY-MM-DD` (the clock's by default).
    pub fn today(mut self, iso: impl Into<String>) -> Self {
        self.today = Some(iso.into());
        self
    }

    /// The date field a date cell opens in, holding the cell's value.
    fn date_editor(&self, row: usize, column: usize) -> crate::date_field::DateField<'a> {
        let value = self.rows[row]
            .cells
            .get(column)
            .map(|c| c.words().to_string())
            .filter(|v| !v.is_empty());
        let header = self.columns.get(column).map_or(String::new(), |c| c.header.clone());
        let field = crate::date_field::DateField::new(self.look, header, value.as_deref());
        match &self.today {
            Some(t) => field.today(t),
            None => field,
        }
    }

    /// The columns shown, by where each stands on a card: the leads, the title (the first that is
    /// neither a lead nor an end value), the end values and the lines, as sokkel-ui's
    /// `stackColumns` splits them.
    fn card_parts(&self) -> CardParts {
        let place = |i: usize| self.columns[i].stack;
        let mut parts = CardParts {
            title: self
                .shown
                .iter()
                .copied()
                .find(|&i| !matches!(place(i), StackPlace::Lead | StackPlace::End)),
            ..CardParts::default()
        };
        for &i in &self.shown {
            match place(i) {
                StackPlace::Lead => parts.leads.push(i),
                StackPlace::End => parts.ends.push(i),
                StackPlace::Line if Some(i) != parts.title => parts.lines.push(i),
                StackPlace::Line | StackPlace::None => {}
            }
        }
        parts
    }

    /// Whether the rows are drawn as cards: stacked by the box's width, or the grid view chosen.
    fn carded(&self, state: &TableState) -> bool {
        state.stacked || self.grid && state.view == TableView::Grid
    }

    /// Whether the bar holds the sort menu: over cards, or rows drawn without their heads, which
    /// have no heads to sort from, with a column that sorts.
    fn has_sort_menu(&self, state: &TableState) -> bool {
        self.bar.is_some()
            && state.selected.is_empty()
            && (self.carded(state) || !self.column_heads)
            && self.columns.iter().any(|c| c.sortable)
    }

    /// Whether the bar holds the view switch: the grid offered, and the rows not stacked by width.
    fn has_view_switch(&self, state: &TableState) -> bool {
        self.grid && self.bar.is_some() && state.selected.is_empty() && !state.stacked
    }

    /// The bar's stops, in order along it.
    fn bar_stops(&self, state: &TableState) -> Vec<BarStop> {
        let mut out = Vec::new();
        if self.has_sort_menu(state) {
            out.push(BarStop::Sort);
        }
        if self.has_view_switch(state) {
            out.extend([BarStop::TableView, BarStop::GridView]);
        }
        if self.has_columns_button(state) {
            out.push(BarStop::Columns);
        }
        out
    }

    /// The sort menu's button: the order's arrow (both ways while nothing sorts) and the sorted
    /// column's name, else `Sort`; a ghost `sm` button.
    fn sort_button(&self, state: &TableState, focused: bool) -> Button<'_> {
        let glyphs = self.look.glyphs();
        let (icon, label) = match state.sort {
            Some((c, dir)) => (
                if dir == SortDir::Ascending {
                    glyphs.arrow_up
                } else {
                    glyphs.arrow_down
                },
                self.columns
                    .get(c)
                    .map_or(self.words.sort.clone(), |c| c.header.clone()),
            ),
            None => (glyphs.arrow_up_down, self.words.sort.clone()),
        };
        Button::new(self.look, label)
            .variant(ButtonVariant::Ghost)
            .size(crate::button::ButtonSize::Sm)
            .with_icon(icon, crate::button::IconPlace::Start)
            .focused(focused)
            .opens_menu(state.sort_menu.is_some())
    }

    /// One of the view switch's buttons: its icon alone (`table`, `layout-grid`), three columns,
    /// its name (`tableView`, `gridView`) in the status line on focus; the view shown on
    /// `secondary`, the other a ghost whose glyph [`draw_bar`] draws in `muted-foreground`.
    fn view_button(&self, view: TableView, state: &TableState, focused: bool) -> Button<'_> {
        let glyphs = self.look.glyphs();
        let (glyph, words) = match view {
            TableView::Table => (glyphs.table, self.words.table_view.clone()),
            TableView::Grid => (glyphs.layout_grid, self.words.grid_view.clone()),
        };
        Button::icon(self.look, glyph, words)
            .variant(if state.view == view {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Ghost
            })
            .hovered(state.view != view && self.view_hover == Some(view))
            .focused(focused)
    }

    /// Where the bar's pieces stand, from its end: the Columns button, the view switch, the sort
    /// menu's button, then the count; the search at its start. None without a bar; no controls
    /// while rows are selected (the selection bar's).
    fn bar_layout(&self, area: Rect, state: &TableState) -> Option<BarLayout> {
        self.bar.as_ref()?;
        let g = self.geom(area, 1);
        let y = g.bar_y?;
        let row = Rect::new(g.inner.x, y, g.inner.width, 1);
        let mut out = BarLayout::default();
        if !state.selected.is_empty() {
            return Some(out);
        }
        let mut end = row.right().saturating_sub(g.pad);
        let put = |w: u16, end: &mut u16| {
            let x = end.checked_sub(w).filter(|&x| x > row.x + g.pad)?;
            *end = x.saturating_sub(1);
            Some(Rect::new(x, y, w, 1))
        };
        if self.has_columns_button(state) {
            out.columns = put(self.columns_button_face(false).opens_menu(false).width(), &mut end);
        }
        if self.has_view_switch(state) {
            let tw = self.view_button(TableView::Table, state, false).width();
            let gw = self.view_button(TableView::Grid, state, false).width();
            out.views =
                put(tw + 1 + gw, &mut end).map(|r| (Rect::new(r.x, y, tw, 1), Rect::new(r.x + tw + 1, y, gw, 1)));
        }
        if self.has_sort_menu(state) {
            out.sort = put(self.sort_button(state, false).width(), &mut end);
        }
        out.count_end = end;
        let x = row.x + g.pad;
        let w = (row.width / 2).min(32).min(end.saturating_sub(x + 1));
        out.search = (self.bar_search && w > 4).then(|| Rect::new(x, y, w, 1));
        Some(out)
    }

    /// The sort menu's rows: its title, As given and each column that sorts as radio rows, then
    /// while one sorts a separator and the two orders; and what each row chooses.
    fn sort_rows(&self, state: &TableState) -> (Vec<crate::popup::PopupRow>, Vec<Option<SortChoice>>) {
        use crate::popup::{Item, PopupRow};
        let mut rows = vec![
            PopupRow::Label(self.words.sort.clone()),
            PopupRow::Item(Item::new(self.words.unsorted.clone()).radio(state.sort.is_none())),
        ];
        let mut of = vec![None, Some(SortChoice::Unsorted)];
        for (c, col) in self.columns.iter().enumerate().filter(|(_, c)| c.sortable) {
            let on = state.sort.is_some_and(|(s, _)| s == c);
            rows.push(PopupRow::Item(Item::new(col.header.clone()).radio(on)));
            of.push(Some(SortChoice::By(c)));
        }
        if let Some((_, dir)) = state.sort {
            rows.push(PopupRow::Separator);
            of.push(None);
            for (d, words) in [
                (SortDir::Ascending, &self.words.ascending),
                (SortDir::Descending, &self.words.descending),
            ] {
                rows.push(PopupRow::Item(Item::new(words.clone()).radio(dir == d)));
                of.push(Some(SortChoice::Dir(d)));
            }
        }
        (rows, of)
    }

    /// The open sort menu's box, under its button and lined up with its end (`align end`, 192 px).
    fn sort_menu_area(
        &self,
        area: Rect,
        state: &TableState,
    ) -> Option<(Rect, Vec<crate::popup::PopupRow>, Vec<Option<SortChoice>>)> {
        state.sort_menu?;
        let anchor = self.bar_layout(area, state)?.sort?;
        let (rows, of) = self.sort_rows(state);
        let popup = crate::popup::Popup::new(self.look, crate::popup::PopupKind::Menu, &rows);
        let r = popup.place_aligned(anchor, area, cols(192.0).min(area.width), crate::popup::MenuAlign::End);
        Some((r, rows, of))
    }

    /// A choice from the sort menu: as given, a column (keeping the order), or an order.
    fn choose_sort(&self, state: &mut TableState, choice: SortChoice) -> TableEvent {
        state.sort = match choice {
            SortChoice::Unsorted => None,
            SortChoice::By(c) => Some((c, state.sort.map_or(SortDir::Ascending, |(_, d)| d))),
            SortChoice::Dir(d) => state.sort.map(|(c, _)| (c, d)),
        };
        TableEvent::Sorted
    }

    /// Show the table or the grid, the focus on the button pressed.
    fn switch_view(&self, state: &mut TableState, view: TableView) -> TableEvent {
        state.view = view;
        state.offset = 0;
        state.head = None;
        state.edit = None;
        state.date = None;
        state.bar_stop = Some(match view {
            TableView::Table => BarStop::TableView,
            TableView::Grid => BarStop::GridView,
        });
        TableEvent::View
    }

    /// Where cards stand in `area`: under the bar inside the frame, a blank row before the first at
    /// regular where a frame or a bar stands over them, a column in from the frame; as many a
    /// line as are at least `card_width` wide (one stacked), 2 columns and a blank row (regular)
    /// apart.
    fn card_geom(&self, area: Rect, state: &TableState) -> CardGeom {
        let look = self.look;
        let g = self.geom(area, 1);
        let inner = g.inner;
        let top = g.head_y;
        let lead = if self.framed || self.bar.is_some() {
            by_density(look, 1, 0)
        } else {
            0
        };
        let side = if self.framed { g.pad } else { 0 };
        let y = (top + lead).min(inner.bottom());
        let body = Rect::new(
            inner.x + side,
            y,
            inner.width.saturating_sub(2 * side),
            inner.bottom().saturating_sub(y),
        );
        let pad_y = by_density(look, 1, 0);
        let gap_y = by_density(look, 1, 0);
        let gap_x = 2;
        let per_line = if state.stacked {
            1
        } else {
            ((body.width + gap_x) / (self.card_width + gap_x)).max(1) as usize
        };
        // The edge, the padding, the title's line and a line for each line column.
        let card_h = 2 + 2 * pad_y + 1 + self.card_parts().lines.len() as u16;
        CardGeom {
            body,
            per_line,
            card_h,
            gap_x,
            gap_y,
        }
    }

    /// The cards in view and where each stands: its place, and its box.
    fn cards_in_view(&self, area: Rect, state: &TableState) -> Vec<(usize, Rect)> {
        let cg = self.card_geom(area, state);
        let lines = state.card_lines(self.rows, cg.per_line);
        cg.placed(&lines, state.offset)
            .into_iter()
            .flat_map(|(i, y)| match &lines[i] {
                CardLine::Cards(c) => c.iter().enumerate().map(|(k, &p)| (p, cg.rect(y, k))).collect(),
                CardLine::Head(..) => Vec::new(),
            })
            .collect()
    }

    /// The group heads in view over cards, each with its row.
    fn card_heads_in_view(&self, area: Rect, state: &TableState) -> Vec<(String, usize, Rect)> {
        let cg = self.card_geom(area, state);
        let lines = state.card_lines(self.rows, cg.per_line);
        cg.placed(&lines, state.offset)
            .into_iter()
            .filter_map(|(i, y)| match &lines[i] {
                CardLine::Head(name, n) => Some((name.clone(), *n, Rect::new(cg.body.x, y, cg.body.width, 1))),
                CardLine::Cards(_) => None,
            })
            .collect()
    }

    /// The reader puts the rows in order (`onReorder`): while they are drawn as given (not sorted,
    /// grouped or a tree), `,` moves the active row a place up and `.` a place down, and a row's
    /// grip takes a press and a drag. Each move is a [`TableEvent::Reordered`].
    pub fn reorder(mut self, on: bool) -> Self {
        self.reorder = on;
        self
    }

    /// Whether the columns menu moves columns (`reorderable`, true by default); off, it only
    /// shows and hides them.
    pub fn reorderable(mut self, on: bool) -> Self {
        self.reorderable = on;
        self
    }

    /// The columns in the state's order, the hidden ones too: the order given where the state's is
    /// not every column once, the first column always first.
    fn order_of(&self, state: &TableState) -> Vec<usize> {
        let n = self.columns.len();
        let mut seen = vec![false; n];
        let whole = state.columns.len() == n
            && state.columns.first() == Some(&0)
            && state
                .columns
                .iter()
                .all(|&c| c < n && !std::mem::replace(&mut seen[c], true));
        if whole { state.columns.clone() } else { (0..n).collect() }
    }

    /// This table as the state arranges it: its columns in the reader's order less the hidden
    /// ones, and whether its rows reorder now.
    fn arranged(&self, state: &TableState) -> Table<'a> {
        let mut t = self.clone();
        t.shown = self
            .order_of(state)
            .into_iter()
            .filter(|&c| c == 0 || !state.hidden.contains(&c))
            .collect();
        t.gripped =
            self.reorder && state.sort.is_none() && state.group.is_none() && !self.rows.iter().any(|r| r.depth > 0);
        if self.bare_bar(state) {
            t.bar = None;
        }
        t
    }

    /// Whether the bar is left out: an empty table, its rows neither loading nor failed, nothing
    /// selected, whose bar would hold only the Columns button (no search, sort menu or view switch),
    /// unless [`Table::keep_bar`] keeps it.
    fn bare_bar(&self, state: &TableState) -> bool {
        self.bar.is_some()
            && !self.keep_bar
            && !self.bar_search
            && self.rows.is_empty()
            && !self.loading
            && self.failed.is_none()
            && state.selected.is_empty()
            && !self.has_sort_menu(state)
            && !self.has_view_switch(state)
    }

    /// The columns the menu lists, in order: every column but the first where they move, else the
    /// hideable ones.
    fn menu_columns(&self, state: &TableState) -> Vec<usize> {
        let movable: Vec<usize> = self.order_of(state).into_iter().skip(1).collect();
        if self.reorderable && movable.len() > 1 {
            movable
        } else {
            movable.into_iter().filter(|&c| self.columns[c].hideable).collect()
        }
    }

    /// Whether the bar holds the Columns button: a bar, not the selection's, and a column to move
    /// or hide.
    fn has_columns_menu(&self, state: &TableState) -> bool {
        self.bar.is_some() && state.selected.is_empty() && !self.menu_columns(state).is_empty()
    }

    /// Whether the bar draws the Columns button, a Tab stop: the columns menu, in the table view
    /// (cards, stacked or in the grid, have none).
    fn has_columns_button(&self, state: &TableState) -> bool {
        self.has_columns_menu(state) && !self.carded(state)
    }

    /// Focus comes to the table by Tab (`forward`) or Shift+Tab: forward it lands on the bar's
    /// first stop where the bar draws one (the sort menu's button over cards, the view switch,
    /// the Columns button), the stops before the table's own; backward on the table's stop (its
    /// rows, or the head row the keys left). The app calls it as its focus arrives; a Tab or
    /// Shift+Tab the table answers `Ignored` passes on from it.
    pub fn enter(&self, state: &mut TableState, forward: bool) {
        let table = self.arranged(state);
        state.menu = None;
        state.sort_menu = None;
        state.bar_stop = if forward {
            table.bar_stops(state).first().copied()
        } else {
            None
        };
        if state.bar_stop.is_some() {
            state.head = None;
        }
    }

    /// The row whose grip the pointer is on, by its place ([`TableHit::Grip`]): the grip takes
    /// `foreground` and the row the hover ground, as while a press holds it.
    pub fn grip_hovered(mut self, place: Option<usize>) -> Self {
        self.grip_hover = place;
        self
    }

    /// Whether a row's grip is lit: the pointer on it, or a press holding it.
    fn grip_lit(&self, place: usize, state: &TableState) -> bool {
        self.gripped && (state.lifted == Some(place) || self.grip_hover == Some(place))
    }

    /// The columns menu's rows: its title, then a check row a column (ticked in
    /// `muted-foreground` where the column does not hide), its move chevrons at the end; and each
    /// row's column.
    fn menu_rows(&self, state: &TableState) -> (Vec<crate::popup::PopupRow>, Vec<Option<usize>>) {
        use crate::popup::{Item, PopupRow};
        let glyphs = self.look.glyphs();
        let list = self.menu_columns(state);
        let moves = self.reorderable && list.len() > 1;
        let mut rows = vec![PopupRow::Label(self.words.columns.clone())];
        let mut of = vec![None];
        for (k, &c) in list.iter().enumerate() {
            let col = &self.columns[c];
            let mut item = Item::new(col.header.clone());
            item = if col.hideable {
                item.check(!state.hidden.contains(&c))
            } else {
                item.fixed()
            };
            if moves {
                let up = if k > 0 { glyphs.chevron_up } else { " " };
                let down = if k + 1 < list.len() { glyphs.chevron_down } else { " " };
                item = item.shortcut(format!("{up} {down}"));
            }
            rows.push(PopupRow::Item(item));
            of.push(Some(c));
        }
        (rows, of)
    }

    /// Below how many columns of its own box its rows stack as cards (`stackBelow`, 69 by
    /// default); None keeps the rows at every width. A table whose columns still fit stays a table
    /// (see [`Table::min_width`]).
    pub fn stack_below(mut self, cols: Option<u16>) -> Self {
        self.stack_below = cols;
        self
    }

    /// The narrowest its columns go, in columns (`minWidth`, 92 by default, 768 px): the rows stack
    /// below the smaller of [`Table::stack_below`] and this (never less than the columns' least
    /// width). A small one keeps a table whose columns fit a narrow box, a panel or a split, in
    /// rows; 0 is the columns' least width alone.
    pub fn min_width(mut self, cols: u16) -> Self {
        self.min_width = cols;
        self
    }

    /// The least width its rows take, frame included: each column at its head's longest word (and
    /// its sort glyph), at least four, as the columns give way; the gaps, padding, select and
    /// actions columns.
    pub fn least_width(&self) -> u16 {
        let n = self.shown.len() as u16;
        let floor: u16 = self
            .shown
            .iter()
            .map(|&i| &self.columns[i])
            .map(|c| {
                let word = c.header.split_whitespace().map(text::width).max().unwrap_or(0) as u16;
                (word + if c.sortable { 2 } else { 0 }).max(4)
            })
            .sum();
        floor
            + 2 * n.saturating_sub(1)
            + 2 * self.pad()
            + self.select_w()
            + self.actions_w()
            + if self.framed { 2 } else { 0 }
    }

    /// Rows select with a box.
    pub fn selectable(mut self, on: bool) -> Self {
        self.selectable = on;
        self
    }

    /// The table has keyboard focus: the active row is marked.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// The row under the pointer, by its index among the rows.
    pub fn hovered(mut self, row: Option<usize>) -> Self {
        self.hovered = row;
        self
    }

    /// How many rows there are in all, where the rows given are one page of them.
    pub fn total(mut self, total: usize) -> Self {
        self.total = Some(total);
        self
    }

    /// The first rows are loading: placeholder rows under the heads.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// The read failed: the state drawn unframed in place of the rows.
    pub fn failed(mut self, state: PageState<'a>) -> Self {
        self.failed = Some(state.framed(false).on("card"));
        self
    }

    pub fn words(mut self, words: TableWords) -> Self {
        self.words = words;
        self
    }

    pub fn variant(mut self, variant: TableVariant) -> Self {
        self.variant = variant;
        self
    }

    /// A menu button at each row's end (`rowActions`) though the rows carry no actions of their
    /// own ([`Row::actions`]): a press on it is [`TableEvent::Actions`], where the app opens the
    /// row's menu. Rows with actions draw it without this.
    pub fn row_actions(mut self, on: bool) -> Self {
        self.row_actions = on;
        self
    }

    /// When a row's menu button is drawn (`actionButton`): always (the default), on the row under
    /// the pointer and the active one, or never.
    pub fn action_button(mut self, when: ActionButton) -> Self {
        self.action_button = when;
        self
    }

    /// When a row's inline actions are drawn (`inlineActions`): on the row under the pointer and
    /// the active one (the default), or always, a card's too.
    pub fn inline_actions(mut self, when: InlineActions) -> Self {
        self.inline_actions = when;
        self
    }

    /// The row piece under the pointer ([`TableHit::Action`], [`TableHit::Actions`]): a row's place
    /// and its inline action, or its menu button (`None`). The status line names it, or says why a
    /// shut one is shut ([`Table::tip`]).
    pub fn action_hovered(mut self, piece: Option<(usize, Option<usize>)>) -> Self {
        self.action_hover = piece;
        self
    }

    /// Whether any row has actions, or the table draws the app's menu button.
    fn has_actions(&self) -> bool {
        self.row_actions || self.rows.iter().any(|r| !r.actions.is_empty())
    }

    /// A row's inline action as the button it is drawn as: an extra-small ghost, its icon alone
    /// or its label beside its icon, shut with its reason.
    fn action_button_of(&self, row: usize, i: usize, hovered: bool) -> Option<Button<'a>> {
        let rows: &'a [Row] = self.rows;
        let a = rows.get(row)?.actions.get(i)?;
        let b = match (a.inline, &a.icon) {
            (InlineAction::Icon, Some(g)) => {
                Button::icon(self.look, g, a.label.clone()).size(crate::button::ButtonSize::Xs)
            }
            _ => {
                let b = Button::new(self.look, a.label.clone())
                    .variant(ButtonVariant::Ghost)
                    .size(crate::button::ButtonSize::Xs);
                match &a.icon {
                    Some(g) => b.with_icon(g, crate::button::IconPlace::Start),
                    None => b,
                }
            }
        };
        Some(b.reason(a.reason.clone()).disabled(a.disabled).hovered(hovered))
    }

    /// The pieces at a row's end, from its start: the inline actions (a card's only where they
    /// show always), then the menu button; with their widths.
    fn end_pieces(&self, row: usize, carded: bool) -> Vec<(EndPiece, u16)> {
        let mut out = Vec::new();
        let Some(r) = self.rows.get(row) else {
            return out;
        };
        if !carded || self.inline_actions == InlineActions::Always {
            for (i, a) in r.actions.iter().enumerate() {
                if a.on_row()
                    && let Some(b) = self.action_button_of(row, i, false)
                {
                    out.push((EndPiece::Inline(i), b.width()));
                }
            }
        }
        if self.action_button != ActionButton::None && (self.row_actions || !r.actions.is_empty()) {
            out.push((EndPiece::Menu, 3));
        }
        out
    }

    /// Where a row's end pieces stand, ending at `right` (exclusive) on row `y`.
    fn end_rects(&self, row: usize, carded: bool, right: u16, y: u16) -> Vec<(EndPiece, Rect)> {
        let pieces = self.end_pieces(row, carded);
        let total: u16 = pieces.iter().map(|(_, w)| w).sum();
        let mut x = right.saturating_sub(total);
        pieces
            .into_iter()
            .map(|(p, w)| {
                let r = Rect::new(x, y, w, 1);
                x += w;
                (p, r)
            })
            .collect()
    }

    /// Whether a row's end piece shows now: always, or (hover) on the row under the pointer and
    /// the active one while the table has keyboard focus.
    fn end_shows(&self, piece: EndPiece, row: usize, place: usize, state: &TableState) -> bool {
        let lit = self.hovered == Some(row)
            || self.action_hover.is_some_and(|(p, _)| p == place)
            || (self.focused && state.bar_stop.is_none() && place == state.active);
        match piece {
            EndPiece::Inline(_) => self.inline_actions == InlineActions::Always || lit,
            EndPiece::Menu => self.action_button == ActionButton::Always || lit,
        }
    }

    /// A row's actions as a dropdown menu's rows, every action in order (the inline ones too): a
    /// shut one disabled with its reason under its label. [`Table::menu_action`] reads a chosen
    /// row back.
    pub fn actions_menu(&self, row: usize) -> Vec<crate::popup::PopupRow> {
        use crate::popup::{Item, PopupRow};
        let mut out = Vec::new();
        for a in self.rows.get(row).map_or(&[][..], |r| &r.actions[..]) {
            if a.separator {
                out.push(PopupRow::Separator);
                continue;
            }
            let mut item = Item::new(a.label.clone()).disabled(a.is_shut());
            if let Some(g) = &a.icon {
                item = item.icon(g.clone());
            }
            if a.destructive {
                item = item.destructive();
            }
            out.push(PopupRow::Item(item));
            if let Some(why) = &a.reason {
                out.push(PopupRow::Note(why.clone()));
            }
        }
        out
    }

    /// The action a row of [`Table::actions_menu`] stands for: its index among the row's actions.
    pub fn menu_action(&self, row: usize, menu_row: usize) -> Option<usize> {
        let r = self.rows.get(row)?;
        let mut k = 0;
        for (i, a) in r.actions.iter().enumerate() {
            if k == menu_row {
                return (!a.separator && !a.is_shut()).then_some(i);
            }
            k += 1 + usize::from(!a.separator && a.reason.is_some());
        }
        None
    }

    /// Its cells edit (`editing`): Left and Right move the active cell across the columns; Enter
    /// or a typed character opens an editable one ([`Column::editable`]) in place; Enter saves
    /// and moves down, Tab saves and moves on, Escape drops the edit ([`TableEvent::Edited`]).
    pub fn editing(mut self, on: bool) -> Self {
        self.editing = on;
        self
    }

    /// A pager at the foot (`paging`): `page` of `pages`, counted from 1, its arrows asking for the
    /// page before and after ([`TableEvent::Page`]).
    pub fn paging(mut self, page: usize, pages: usize) -> Self {
        self.paging = Some((page.max(1), pages.max(1)));
        self
    }

    /// How many rows come before these in the whole (a page's start): the range counts from it,
    /// "41–80 of 1,200" on the second page of forty.
    pub fn starting_at(mut self, before: usize) -> Self {
        self.before = before;
        self
    }

    /// A Load more button at the foot (`loadMore: button`), asking for the rows after these
    /// ([`TableEvent::LoadMore`]).
    pub fn load_more(mut self, on: bool) -> Self {
        self.load_more = on;
        self
    }

    /// The foot's controls on the frame's bottom line, at its start: the pager's arrows and its
    /// words, or Load more.
    fn foot_controls(&self, area: Rect) -> (Option<Rect>, Option<Rect>, Option<Rect>, String) {
        if !self.framed || area.height < 3 {
            return (None, None, None, String::new());
        }
        let y = area.bottom() - 1;
        let x = area.x + 2;
        if let Some((page, pages)) = self.paging {
            let words = self
                .words
                .page
                .replace("{page}", &count(page))
                .replace("{pages}", &count(pages));
            let w = text::width(&words) as u16;
            let prev = Rect::new(x, y, 3, 1);
            let next = Rect::new(x + 3 + w + 2, y, 3, 1);
            return (Some(prev), Some(next), None, words);
        }
        if self.load_more {
            let w = text::width(&self.words.load_more) as u16 + 2;
            return (None, None, Some(Rect::new(x, y, w, 1)), String::new());
        }
        (None, None, None, String::new())
    }

    /// The end column a row's actions take, and the gap before it: as wide as the widest row's
    /// inline actions and menu button.
    fn actions_w(&self) -> u16 {
        let w = (0..self.rows.len())
            .map(|r| self.end_pieces(r, false).iter().map(|(_, w)| w).sum::<u16>())
            .max()
            .unwrap_or(0);
        if w > 0 { w + 1 } else { 0 }
    }

    /// In a box of its own (default), or unframed where something else frames it.
    pub fn framed(mut self, framed: bool) -> Self {
        self.framed = framed;
        self
    }

    /// The bar over the heads, with the app's search `query` (empty: the `placeholder`).
    pub fn bar(mut self, query: impl Into<String>, placeholder: impl Into<String>, focused: bool) -> Self {
        self.bar = Some(TableBar {
            query: query.into(),
            placeholder: placeholder.into(),
            focused,
        });
        self.bar_search = true;
        self
    }

    /// The bar without a search (the web's bar on a table given no `search`): the count, and the
    /// controls the table offers (the Columns button, the view switch, the sort menu's button).
    pub fn plain_bar(mut self) -> Self {
        self.bar = Some(TableBar {
            query: String::new(),
            placeholder: String::new(),
            focused: false,
        });
        self.bar_search = false;
        self
    }

    /// Keeps the bar over an empty table (`bar` true). By default an empty table, its rows neither
    /// loading nor failed, whose bar would hold only the Columns button (no search, sort menu or
    /// view switch) draws no bar.
    pub fn keep_bar(mut self, on: bool) -> Self {
        self.keep_bar = on;
        self
    }

    /// The side padding of its rows: one column, or a list's `panel-pad` (2, 1 at compact).
    fn pad(&self) -> u16 {
        match self.variant {
            TableVariant::Table => 1,
            TableVariant::List => by_density(self.look, 2, 1),
        }
    }

    fn geom(&self, area: Rect, head_rows: u16) -> Geom {
        let inner = if self.framed {
            Rect::new(
                area.x + 1,
                area.y + 1,
                area.width.saturating_sub(2),
                area.height.saturating_sub(2),
            )
        } else {
            area
        };
        let bar_y = self.bar.as_ref().map(|_| inner.y);
        let head_y = inner.y + u16::from(bar_y.is_some());
        // Without heads no head row; the rule stays under a bar, as it parts the bar from the rows.
        let head_rows = if self.column_heads { head_rows.max(1) } else { 0 };
        let ruled = self.column_heads || bar_y.is_some();
        let body_y = head_y + head_rows + u16::from(ruled);
        Geom {
            inner,
            pad: self.pad(),
            bar_y,
            head_y,
            rule_y: head_y + head_rows,
            ruled,
            body: Rect {
                y: body_y,
                height: inner.bottom().saturating_sub(body_y),
                ..inner
            },
        }
    }

    /// A head's name as drawn in a column `w` wide: one line where it fits beside its sort
    /// glyph, else wrapped between its words onto two, the second cut with an ellipsis past that;
    /// a word wider than the column is cut too.
    fn head_lines(&self, name: &str, w: u16, sortable: bool) -> Vec<String> {
        let glyphs = self.look.glyphs();
        let room = w.saturating_sub(if sortable { 2 } else { 0 }) as usize;
        if text::width(name) <= room {
            return vec![name.to_string()];
        }
        let mut lines = text::wrap(name, room);
        if lines.len() > 2 {
            let rest = lines[1..].join(" ");
            lines.truncate(1);
            lines.push(rest);
        }
        lines
            .into_iter()
            .map(|l| text::truncate(&l, room, glyphs.ellipsis))
            .collect()
    }

    /// The head's rows at these widths: two where any head wraps, else one.
    fn head_rows(&self, widths: &[u16]) -> u16 {
        let name = |c: &Column| TextRole::ColumnHead.transform(self.look, &c.header);
        let wraps = self.shown.iter().any(|&i| {
            let c = &self.columns[i];
            self.head_lines(&name(c), widths[i], c.sortable).len() > 1
        });
        if wraps { 2 } else { 1 }
    }

    /// Whether it draws its rows as cards in a box `width` columns wide: a table below the smaller
    /// of its `stackBelow` (69 columns, 576 px) and its columns' width (its `minWidth`, never less
    /// than their least), as sokkel-ui's `stacksAt`; a list as soon as its columns' heads no longer
    /// fit. Never with no `stackBelow`.
    pub fn stacked(&self, width: u16) -> bool {
        let Some(below) = self.stack_below else {
            return false;
        };
        match self.variant {
            TableVariant::Table => width < below.min(self.min_width.max(self.least_width())),
            TableVariant::List => {
                let inner = width.saturating_sub(if self.framed { 2 } else { 0 });
                let need: u16 = self
                    .shown
                    .iter()
                    .map(|&i| &self.columns[i])
                    .map(|c| text::width(&c.header) as u16 + if c.sortable { 2 } else { 0 })
                    .sum::<u16>()
                    + 2 * self.shown.len().saturating_sub(1) as u16
                    + 2 * self.pad()
                    + self.select_w();
                need > inner
            }
        }
    }

    /// Whether a box of `width` columns stacks a table's rows at its defaults: below 576 px (69
    /// columns).
    pub fn stacks(width: u16) -> bool {
        (width as f64) * PX_PER_COL < 576.0
    }

    /// The range its foot says: `1–12 of 1,200`.
    pub fn range(&self) -> String {
        let n = self.rows.len();
        let total = self.total.unwrap_or(n);
        self.words
            .range
            .replace("{from}", &count(if n == 0 { 0 } else { self.before + 1 }))
            .replace("{to}", &count(self.before + n))
            .replace("{total}", &count(total))
    }

    /// The columns before the first cell: the select box, and the disclosure chevron while a row
    /// has a detail.
    fn select_w(&self) -> u16 {
        (if self.selectable { 4 } else { 0 }) + self.lead_w() + self.grip_w()
    }

    /// A row's grip and the gap after it, while the rows reorder: two columns before its first
    /// cell.
    fn grip_w(&self) -> u16 {
        if self.gripped { 2 } else { 0 }
    }

    /// The disclosure chevron's columns, while some row has a detail.
    fn lead_w(&self) -> u16 {
        if (0..self.rows.len()).any(|r| self.opens(r)) {
            2
        } else {
            0
        }
    }

    /// Whether a row opens: it has a detail, or children.
    fn opens(&self, row: usize) -> bool {
        !self.rows[row].detail.is_empty() || has_children(self.rows, row)
    }

    /// Each column's width in columns, across `room`.
    pub fn widths(&self, room: u16) -> Vec<u16> {
        self.widths_sized(room, &BTreeMap::new())
    }

    /// Each column's width across `room`, the columns in `sizes` at the width a resize left them.
    pub fn widths_sized(&self, room: u16, sizes: &BTreeMap<usize, u16>) -> Vec<u16> {
        let look = self.look;
        let gap = 2u16;
        let n = self.shown.len() as u16;
        let room = room.saturating_sub(2 * self.pad() + self.select_w() + self.actions_w() + gap * n.saturating_sub(1));
        let drawn = |i: usize| self.shown.contains(&i);
        let head_w = |c: &Column| text::width(&c.header) as u16 + if c.sortable { 2 } else { 0 };
        // A column is never narrower than its head's longest word (and its sort glyph): its head
        // wraps between words onto two lines before it is cut (`headLines`).
        let word_w = |c: &Column| {
            c.header.split_whitespace().map(text::width).max().unwrap_or(0) as u16 + if c.sortable { 2 } else { 0 }
        };
        let mut w: Vec<u16> = self
            .columns
            .iter()
            .enumerate()
            .map(|(i, c)| match c.width {
                ColumnWidth::Px(px) => cols(px),
                ColumnWidth::Content => {
                    let widest = self
                        .rows
                        .iter()
                        .filter_map(|r| r.cells.get(i))
                        .map(|cell| cell.width(look) as u16)
                        .max()
                        .unwrap_or(0)
                        // A date that edits keeps room for its editor's pick at the end.
                        + if self.editing && c.date { 2 } else { 0 };
                    // Its whole head where there is room; the head wraps as the table runs short.
                    widest.max(head_w(c)).min(cols(320.0)).max(word_w(c))
                }
                ColumnWidth::Fill(_) => head_w(c),
            })
            .collect();
        for (&i, &size) in sizes {
            if let Some(x) = w.get_mut(i) {
                *x = size;
            }
        }
        // A hidden column takes no room.
        for (i, x) in w.iter_mut().enumerate() {
            if !drawn(i) {
                *x = 0;
            }
        }
        let used: u16 = w.iter().sum();
        if used <= room {
            // The room left goes to the fill columns by weight, else to the last column.
            let spare = room - used;
            let weights: Vec<u16> = self
                .columns
                .iter()
                .enumerate()
                .map(|(i, c)| match c.width {
                    ColumnWidth::Fill(k) if !sizes.contains_key(&i) && drawn(i) => k,
                    _ => 0,
                })
                .collect();
            let total: u16 = weights.iter().sum();
            if total > 0 {
                let mut given = 0;
                for (i, k) in weights.iter().enumerate() {
                    let add = (spare * k).checked_div(total).unwrap_or(0);
                    w[i] += add;
                    given += add;
                }
                if let Some(i) = weights.iter().rposition(|&k| k > 0) {
                    w[i] += spare - given;
                }
            }
        } else {
            // Too narrow: the widest columns give way first, never below their head.
            let mut over = used - room;
            while over > 0 {
                let Some(i) = (0..w.len())
                    .filter(|&i| drawn(i) && !sizes.contains_key(&i) && w[i] > word_w(&self.columns[i]).max(4))
                    .max_by_key(|&i| w[i])
                else {
                    break;
                };
                w[i] -= 1;
                over -= 1;
            }
        }
        w
    }

    /// Whether the row (by its index among the rows) has its grip lit.
    fn grip_lit_row(&self, row: usize, state: &TableState) -> bool {
        [state.lifted, self.grip_hover]
            .into_iter()
            .flatten()
            .any(|p| self.grip_lit(p, state) && state.row_at(self.rows, p) == Some(row))
    }

    fn row_key(&self, row: usize, state: &TableState) -> &'static str {
        let r = &self.rows[row];
        if state.selected.contains(&row) {
            "selected"
        } else if state.opened == Some(row) {
            "opened"
        } else if self.hovered == Some(row) || self.grip_lit_row(row, state) {
            "hover"
        } else {
            match r.tone {
                RowTone::Critical => "toneCritical",
                RowTone::Warning => "toneWarning",
                RowTone::Muted => "muted",
                RowTone::Plain => "rest",
            }
        }
    }

    /// The pieces of one cell, cut to `w` columns.
    fn cell_spans(&self, cell: &Cell, w: u16, ground: Rgba, ink: Rgba, cut: crate::text::Cut) -> Vec<(String, Style)> {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        let body = TextRole::Body.style(look).bg(t(ground));
        match &cell.value {
            CellValue::Text(s) => vec![(text::cut(s, w as usize, glyphs.ellipsis, cut), body.fg(t(ink)))],
            CellValue::Missing => vec![(glyphs.missing.to_string(), body.fg(look.token("faint")))],
            CellValue::Toned(state, tone) => {
                let (dot, word) = tone.tokens();
                vec![
                    (format!("{} ", glyphs.status_dot), body.fg(t(look.color(dot)))),
                    (
                        text::truncate(state, (w as usize).saturating_sub(2), glyphs.ellipsis),
                        body.fg(t(look.color(word))),
                    ),
                ]
            }
            CellValue::Status(state) => {
                // Through the contract's statuses: a run's state, a health check's, else neutral.
                let (dot_ink, word_ink) = crate::status::Status::of(state.clone()).colors(look);
                vec![
                    (format!("{} ", glyphs.status_dot), body.fg(t(dot_ink))),
                    (
                        text::truncate(state, (w as usize).saturating_sub(2), glyphs.ellipsis),
                        body.fg(t(word_ink)),
                    ),
                ]
            }
        }
    }
}

/// What a pointer at a position hits in a drawn table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableHit {
    /// A row, by its place in the drawn order.
    Row(usize),
    /// A row's select box, by its place.
    SelectBox(usize),
    /// The head's box: select every row, or none.
    HeadBox,
    /// A column's head, by its index.
    Head(usize),
    /// A stacked card, by its place.
    Card(usize),
    /// The bar's search.
    Search,
    /// The selection bar's Clear.
    Clear,
    /// A row's menu button, by its place.
    Actions(usize),
    /// An action drawn on a row: the row's place, and the action's index among its actions.
    Action(usize, usize),
    /// A cell, by its row's place and its column, in a table with [`Table::editing`].
    Cell(usize, usize),
    /// A resizable column's edge in the head row, by the column.
    Edge(usize),
    /// The pager's previous and next arrows, and Load more, in the foot.
    PagePrev,
    PageNext,
    LoadMore,
    /// A row's grip, by its place, while the rows reorder: a press takes the row, a drag moves it.
    Grip(usize),
    /// The bar's Columns button.
    Columns,
    /// The open columns menu: a column's row, by the column, or the menu's box around its rows.
    Menu(Option<usize>),
    /// A column's move chevrons in the columns menu, by the column.
    ColumnUp(usize),
    ColumnDown(usize),
    /// The bar's sort menu button, over cards.
    Sort,
    /// The open sort menu: a row, by its index among the menu's rows, or the box around them.
    SortMenu(Option<usize>),
    /// One of the bar's view switch's buttons.
    View(TableView),
    /// The open date cell's calendar: a day, a month's chevron, or the box around them.
    Calendar(Option<crate::date_field::CalendarHit>),
}

impl TableState {
    /// The row at a place in the drawn order, by its index among the rows.
    pub fn row_at(&self, rows: &[Row], place: usize) -> Option<usize> {
        self.order(rows).get(place).copied()
    }
}

impl Table<'_> {
    /// What a pointer at `at` hits in the table drawn in `area` with `state`.
    pub fn hit(&self, area: Rect, at: Position, state: &TableState) -> Option<TableHit> {
        let table = &self.arranged(state);
        // The open calendar, a popup, lies over the rest and may stand past the table's box.
        if let Some((ds, row)) = state.date.as_ref().zip(state.active_row(self.rows)) {
            let field = table.date_editor(row, state.cell);
            let window = state.calendar_window(area);
            if let Some(cal) = field.calendar(ds)
                && cal.area(window).contains(at)
            {
                return Some(TableHit::Calendar(cal.hit(window, at)));
            }
        }
        if !area.contains(at) {
            return None;
        }
        // The open menus lie over the rest.
        if let Some(hit) = table.menu_hit(area, at, state) {
            return Some(hit);
        }
        if let Some((r, rows, _)) = table.sort_menu_area(area, state)
            && r.contains(at)
        {
            let popup = crate::popup::Popup::new(self.look, crate::popup::PopupKind::Menu, &rows);
            let k = popup.offset_for(r.height, state.sort_menu.unwrap_or(0)) + at.y.saturating_sub(r.y + 1) as usize;
            let on_row =
                at.y > r.y && at.y + 1 < r.bottom() && matches!(rows.get(k), Some(crate::popup::PopupRow::Item(_)));
            return Some(TableHit::SortMenu(on_row.then_some(k)));
        }
        if let Some(bar) = table.bar_layout(area, state)
            && state.selected.is_empty()
            && table.geom(area, 1).bar_y == Some(at.y)
        {
            let on = |r: Option<Rect>| r.is_some_and(|r| r.contains(at));
            if on(bar.columns) {
                return Some(TableHit::Columns);
            }
            if on(bar.sort) {
                return Some(TableHit::Sort);
            }
            if let Some((t, g)) = bar.views {
                if t.contains(at) {
                    return Some(TableHit::View(TableView::Table));
                }
                if g.contains(at) {
                    return Some(TableHit::View(TableView::Grid));
                }
            }
            return bar.search.filter(|r| at.x < r.right()).map(|_| TableHit::Search);
        }
        if self.rows.is_empty() || self.loading || self.failed.is_some() {
            return None;
        }
        table.hit_rows(area, at, state)
    }

    fn hit_rows(&self, area: Rect, at: Position, state: &TableState) -> Option<TableHit> {
        let n = self.rows.len();
        let (prev, next, more, _) = self.foot_controls(area);
        let on = |r: Option<Rect>| r.is_some_and(|r| r.contains(at));
        if self.carded(state) {
            if on(prev) {
                return Some(TableHit::PagePrev);
            }
            if on(next) {
                return Some(TableHit::PageNext);
            }
            if on(more) {
                return Some(TableHit::LoadMore);
            }
            if let Some(clear) = self.clear_hit(area, at, state) {
                return Some(clear);
            }
            let pad_y = by_density(self.look, 1, 0);
            let (place, card) = self
                .cards_in_view(area, state)
                .into_iter()
                .find(|(_, r)| r.contains(at))?;
            if place >= n {
                return None;
            }
            let box_row = at.y == card.y + 1 + pad_y;
            let mut x = card.x + 2;
            // The title line: the grip, then the box.
            if self.gripped {
                if box_row && (x..x + 2).contains(&at.x) {
                    return Some(TableHit::Grip(place));
                }
                x += self.grip_w();
            }
            if self.selectable && box_row && (x..x + 4).contains(&at.x) {
                return Some(TableHit::SelectBox(place));
            }
            if box_row && let Some(row) = state.row_at(self.rows, place) {
                for (piece, r) in self.end_rects(row, true, card.right().saturating_sub(2), at.y) {
                    if r.contains(at) {
                        return Some(match piece {
                            EndPiece::Inline(i) => TableHit::Action(place, i),
                            EndPiece::Menu => TableHit::Actions(place),
                        });
                    }
                }
            }
            return Some(TableHit::Card(place));
        }
        if on(prev) {
            return Some(TableHit::PagePrev);
        }
        if on(next) {
            return Some(TableHit::PageNext);
        }
        if on(more) {
            return Some(TableHit::LoadMore);
        }
        let g = self.geom(area, state.head_rows);
        let inner = g.inner;
        if !inner.contains(at) {
            return None;
        }
        if g.bar_y == Some(at.y) {
            return self.clear_hit(area, at, state);
        }
        let in_box = self.selectable && (inner.x + g.pad..inner.x + g.pad + 4).contains(&at.x);
        if (g.head_y..g.rule_y).contains(&at.y) {
            if in_box {
                return Some(TableHit::HeadBox);
            }
            let widths = self.widths_sized(inner.width, &state.sizes);
            let mut x = inner.x + g.pad + self.select_w();
            for &i in &self.shown {
                let w = widths[i];
                if (x..x + w).contains(&at.x) {
                    return Some(TableHit::Head(i));
                }
                // The gap after a resizable head is its edge.
                if self.columns[i].resizable && (x + w..x + w + 2).contains(&at.x) {
                    return Some(TableHit::Edge(i));
                }
                x += w + 2;
            }
            return None;
        }
        let body_y = g.body.y;
        if at.y < body_y {
            return None;
        }
        let line = state.offset + (at.y - body_y) as usize;
        let Some(BodyLine::Row(place)) = state.lines(self.rows).get(line).cloned() else {
            return None;
        };
        if place >= n {
            return None;
        }
        // The row's end: an inline action or the menu button takes a press shown or not, as the
        // web's unseen buttons on a row the pointer has not reached still do.
        if let Some(row) = state.row_at(self.rows, place) {
            for (piece, r) in self.end_rects(row, false, inner.right().saturating_sub(g.pad), at.y) {
                if r.contains(at) {
                    return Some(match piece {
                        EndPiece::Inline(i) => TableHit::Action(place, i),
                        EndPiece::Menu => TableHit::Actions(place),
                    });
                }
            }
        }
        // The row's grip, after the select column and before a detail's chevron.
        let grip_x = inner.x + g.pad + if self.selectable { 4 } else { 0 };
        if self.gripped && (grip_x..grip_x + 2).contains(&at.x) {
            return Some(TableHit::Grip(place));
        }
        // In a table that edits, a press lands on a cell.
        if self.editing && !in_box {
            let widths = self.widths_sized(inner.width, &state.sizes);
            let mut x = inner.x + g.pad + self.select_w();
            for &c in &self.shown {
                let w = widths[c];
                if (x..x + w + 2).contains(&at.x) {
                    return Some(TableHit::Cell(place, c));
                }
                x += w + 2;
            }
        }
        Some(if in_box {
            TableHit::SelectBox(place)
        } else {
            TableHit::Row(place)
        })
    }

    /// The selection bar's Clear, at the bar's end while rows are selected.
    fn clear_hit(&self, area: Rect, at: Position, state: &TableState) -> Option<TableHit> {
        let g = self.geom(area, 1);
        if g.bar_y != Some(at.y) || state.selected.is_empty() {
            return None;
        }
        let clear = text::width(&self.words.clear) as u16 + 2;
        (at.x + clear + 1 >= g.inner.right()).then_some(TableHit::Clear)
    }

    /// The bar's Columns button, where the bar holds it: at the bar's end.
    fn columns_button(&self, area: Rect, state: &TableState) -> Option<Rect> {
        self.bar_layout(area, state)?.columns
    }

    /// The Columns button as drawn: `columns-3` alone, a ghost icon button three columns wide, its
    /// glyph a column in from each end; its name in the status line while it has focus.
    fn columns_button_face(&self, focused: bool) -> Button<'_> {
        Button::icon(self.look, self.look.glyphs().columns, self.words.columns.clone())
            .variant(ButtonVariant::Ghost)
            .focused(focused)
    }

    /// The open columns menu's box, under its button and lined up with its end, inside the table.
    fn menu_area(
        &self,
        area: Rect,
        state: &TableState,
    ) -> Option<(Rect, Vec<crate::popup::PopupRow>, Vec<Option<usize>>)> {
        state.menu?;
        let anchor = self.columns_button(area, state)?;
        let (rows, of) = self.menu_rows(state);
        let popup = crate::popup::Popup::new(self.look, crate::popup::PopupKind::Menu, &rows);
        let r = popup.place_aligned(anchor, area, cols(256.0).min(area.width), crate::popup::MenuAlign::End);
        Some((r, rows, of))
    }

    /// What a pointer hits in the open columns menu: a row's move chevrons, else the row.
    fn menu_hit(&self, area: Rect, at: Position, state: &TableState) -> Option<TableHit> {
        let (r, rows, of) = self.menu_area(area, state)?;
        if !r.contains(at) {
            return None;
        }
        let popup = crate::popup::Popup::new(self.look, crate::popup::PopupKind::Menu, &rows);
        let k = popup.offset_for(r.height, state.menu.unwrap_or(0)) + (at.y.saturating_sub(r.y + 1)) as usize;
        let Some(Some(c)) = of.get(k).copied().filter(|_| at.y > r.y && at.y + 1 < r.bottom()) else {
            return Some(TableHit::Menu(None));
        };
        // The chevrons stand at the row's end, before its padding: up, a space, down.
        let down_x = r.right().saturating_sub(3);
        if self.reorderable && of.len() > 2 {
            if at.x == down_x {
                return Some(TableHit::ColumnDown(c));
            }
            if at.x == down_x.saturating_sub(2) {
                return Some(TableHit::ColumnUp(c));
            }
        }
        Some(TableHit::Menu(Some(c)))
    }

    /// A drag or release after a press took a column's edge ([`TableHit::Edge`]): the column
    /// follows the pointer, between its head's width and the table's room, and lets go on release.
    /// After a press on a row's grip ([`TableHit::Grip`]) the row follows the pointer over the
    /// others, a [`TableEvent::Reordered`] each time it passes one, and lets go on release.
    pub fn drag(&self, area: Rect, state: &mut TableState, p: crate::keys::Pointer) -> TableEvent {
        use crate::keys::PointerKind;
        let table = &self.arranged(state);
        if let Some(from) = state.lifted {
            return match p.kind {
                PointerKind::Drag => match table.place_at(area, p.at, state) {
                    Some(to) if to != from && table.gripped => table.move_row(state, from, to),
                    _ => TableEvent::Ignored,
                },
                PointerKind::Release => {
                    state.lifted = None;
                    TableEvent::Moved
                }
                _ => TableEvent::Ignored,
            };
        }
        let Some(c) = state.resizing else {
            return TableEvent::Ignored;
        };
        match p.kind {
            PointerKind::Drag => {
                let g = table.geom(area, state.head_rows);
                let widths = table.widths_sized(g.inner.width, &state.sizes);
                let before: u16 = table
                    .shown
                    .iter()
                    .take_while(|&&i| i != c)
                    .map(|&i| widths[i] + 2)
                    .sum();
                let x0 = g.inner.x + g.pad + table.select_w() + before;
                let min = (text::width(&self.columns[c].header) as u16 + 2).max(4);
                let to = p.at.x.saturating_sub(x0).clamp(min, state.room.max(min));
                state.sizes.insert(c, to);
                TableEvent::Moved
            }
            PointerKind::Release => {
                state.resizing = None;
                TableEvent::Moved
            }
            _ => TableEvent::Ignored,
        }
    }

    /// The row drawn at `at`, by its place, held to the rows: above the first the first, below
    /// the last the last; over cards the card on that line and in that column.
    fn place_at(&self, area: Rect, at: Position, state: &TableState) -> Option<usize> {
        let n = self.rows.len();
        if n == 0 {
            return None;
        }
        let y = at.y;
        if self.carded(state) {
            let cg = self.card_geom(area, state);
            let lines = state.card_lines(self.rows, cg.per_line);
            let col = (0..cg.per_line).rev().find(|&c| at.x >= cg.rect(0, c).x).unwrap_or(0);
            // The line of cards at `y`: the last whose top is above it, else the first in view.
            let placed: Vec<&Vec<usize>> = cg
                .placed(&lines, state.offset)
                .into_iter()
                .filter(|&(_, top)| top <= y)
                .filter_map(|(i, _)| match &lines[i] {
                    CardLine::Cards(c) => Some(c),
                    CardLine::Head(..) => None,
                })
                .collect();
            let line = placed.last().copied().or_else(|| {
                lines.get(state.offset..)?.iter().find_map(|l| match l {
                    CardLine::Cards(c) => Some(c),
                    CardLine::Head(..) => None,
                })
            })?;
            return line.get(col.min(line.len().saturating_sub(1))).copied();
        }
        let g = self.geom(area, state.head_rows);
        let lines = state.lines(self.rows);
        let at = (state.offset + y.saturating_sub(g.body.y) as usize).min(lines.len().saturating_sub(1));
        // On a detail line, its row.
        lines[..=at].iter().rev().find_map(|l| match l {
            BodyLine::Row(p) => Some(*p),
            _ => None,
        })
    }

    /// Move the row at place `from` to `to` (the rows drawn as given, so a place is its index): the
    /// active row, the selection, the open rows and a taken row follow it, and the status line says
    /// where it went.
    fn move_row(&self, state: &mut TableState, from: usize, to: usize) -> TableEvent {
        use crate::sortable_grid::moved_index;
        let n = self.rows.len();
        let label = self.rows[from]
            .cells
            .first()
            .map_or(String::new(), |c| c.words().to_string());
        state.active = to;
        state.selected = state.selected.iter().map(|&r| moved_index(r, from, to)).collect();
        state.expanded = state.expanded.iter().map(|&r| moved_index(r, from, to)).collect();
        state.opened = state.opened.map(|r| moved_index(r, from, to));
        if state.lifted.is_some() {
            state.lifted = Some(to);
        }
        state.said = Some(self.words.moved(&label, to + 1, n));
        TableEvent::Reordered { from, to }
    }

    /// Move the column `c` a place earlier or later in the columns menu's order, the first staying
    /// first; the menu's highlight follows it.
    fn move_column(&self, state: &mut TableState, c: usize, later: bool) -> TableEvent {
        let list = self.menu_columns(state);
        if !self.reorderable || list.len() < 2 {
            return TableEvent::Ignored;
        }
        let Some(k) = list.iter().position(|&x| x == c) else {
            return TableEvent::Ignored;
        };
        let to = if later { k + 1 } else { k.wrapping_sub(1) };
        if to >= list.len() {
            return TableEvent::Ignored;
        }
        let mut order = self.order_of(state);
        // The menu lists every column but the first: its places are one on in the order.
        crate::sortable_grid::move_item(&mut order, k + 1, to + 1);
        state.columns = order;
        if state.menu.is_some() {
            state.menu = Some(to + 1);
        }
        TableEvent::Columns
    }

    /// Show or hide a hideable column.
    fn toggle_column(&self, state: &mut TableState, c: usize) -> TableEvent {
        if c == 0 || !self.columns.get(c).is_some_and(|col| col.hideable) {
            return TableEvent::Ignored;
        }
        if !state.hidden.remove(&c) {
            state.hidden.insert(c);
        }
        TableEvent::Columns
    }

    /// What the status line says: the last move's words; in the columns menu the highlighted
    /// column's moves and their keys.
    pub fn tip(&self, state: &TableState) -> Option<String> {
        if let Some(s) = &state.said {
            return Some(s.clone());
        }
        // A row piece under the pointer: the menu button's name, an inline action's label (an
        // icon alone), or why a shut one is shut (the web's tooltip).
        if let Some((place, piece)) = self.action_hover
            && let Some(row) = state.row_at(self.rows, place)
        {
            match piece {
                None => return Some(self.words.actions.clone()),
                Some(i) => {
                    if let Some(a) = self.rows[row].actions.get(i) {
                        return a.reason.clone().or_else(|| Some(a.label.clone()));
                    }
                }
            }
        }
        // The Columns button with focus says its name, an icon alone.
        if self.focused
            && state.bar_stop == Some(BarStop::Columns)
            && state.menu.is_none()
            && self.has_columns_button(state)
        {
            return Some(self.words.columns.clone());
        }
        // The view switch's buttons, icons alone, say their names.
        if self.focused && state.menu.is_none() && self.has_view_switch(state) {
            match state.bar_stop {
                Some(BarStop::TableView) => return Some(self.words.table_view.clone()),
                Some(BarStop::GridView) => return Some(self.words.grid_view.clone()),
                _ => {}
            }
        }
        // An open date cell: the calendar's day, or what the field finds wrong with what is typed.
        if let Some(ds) = &state.date
            && let Some(row) = state.active_row(self.rows)
        {
            return self.date_editor(row, state.cell).tip(ds);
        }
        let k = state.menu?;
        let (_, of) = self.menu_rows(state);
        let c = (*of.get(k)?)?;
        if !self.reorderable || of.len() < 3 {
            return None;
        }
        let name = &self.columns[c].header;
        let dot = self.look.glyphs().separator;
        Some(format!(
            "{} (,) {dot} {} (.)",
            self.words.move_up.replace("{column}", name),
            self.words.move_down.replace("{column}", name)
        ))
    }

    /// Where a row's menu button stands, for a row at `place` drawn in `area` (its menu opens
    /// there), while it is in view.
    pub fn actions_area(&self, area: Rect, state: &TableState, place: usize) -> Option<Rect> {
        let row = state.row_at(self.rows, place)?;
        if !self.has_actions() {
            return None;
        }
        // The menu button, or where it would stand at the row's end (`actionButton` none).
        let at = |right: u16, y: u16, carded: bool| {
            self.end_rects(row, carded, right, y)
                .into_iter()
                .find(|(p, _)| *p == EndPiece::Menu)
                .map_or(Rect::new(right.saturating_sub(3), y, 3, 1), |(_, r)| r)
        };
        if self.carded(state) {
            let pad_y = by_density(self.look, 1, 0);
            let (_, card) = self.cards_in_view(area, state).into_iter().find(|(p, _)| *p == place)?;
            return Some(at(card.right().saturating_sub(2), card.y + 1 + pad_y, true));
        }
        let g = self.geom(area, state.head_rows);
        let line = state.lines(self.rows).iter().position(|l| *l == BodyLine::Row(place))?;
        let y = g.body.y + line.checked_sub(state.offset)? as u16;
        (y < g.body.bottom()).then(|| at(g.inner.right().saturating_sub(g.pad), y, false))
    }

    /// Draw a row's inline action, the row at `place`, as its button in `r`: a destructive one in
    /// the critical ink.
    fn draw_action(&self, row: usize, place: usize, i: usize, r: Rect, buf: &mut Buffer) {
        let hovered = self.action_hover == Some((place, Some(i)));
        let Some(b) = self.action_button_of(row, i, hovered) else {
            return;
        };
        b.render(r, buf);
        let a = &self.rows[row].actions[i];
        if a.destructive && !a.is_shut() {
            let critical = self.look.token("critical-ink");
            for x in r.x..r.right().min(buf.area.right()) {
                if buf[(x, r.y)].symbol() != " " {
                    buf[(x, r.y)].set_fg(critical);
                }
            }
        }
    }

    /// A press on what [`Table::hit`] found: a row becomes active (and is picked where the table
    /// does not select), a box turns its row's selection over, the head's box selects every row or
    /// none, a sortable head turns its order.
    pub fn press(&self, state: &mut TableState, hit: TableHit) -> TableEvent {
        let table = &self.arranged(state);
        state.head = None;
        state.bar_stop = None;
        state.said = None;
        match hit {
            TableHit::Sort => {
                state.menu = None;
                state.sort_menu = match state.sort_menu {
                    Some(_) => None,
                    None => Some(1),
                };
                return TableEvent::Moved;
            }
            TableHit::SortMenu(Some(k)) => {
                state.sort_menu = Some(k);
                let (_, of) = table.sort_rows(state);
                return match of.get(k).copied().flatten() {
                    Some(choice) => table.choose_sort(state, choice),
                    None => TableEvent::Ignored,
                };
            }
            TableHit::SortMenu(None) | TableHit::Calendar(None) => return TableEvent::Ignored,
            TableHit::Calendar(Some(h)) => {
                let (Some(mut ds), Some(row)) = (state.date.take(), state.active_row(self.rows)) else {
                    return TableEvent::Ignored;
                };
                let column = state.cell;
                return match table.date_editor(row, column).press_calendar(&mut ds, h) {
                    crate::date_field::DateEvent::ValueChange(v) => {
                        state.saved = Some(v.unwrap_or_default());
                        TableEvent::Edited { row, column }
                    }
                    _ => {
                        state.date = Some(ds);
                        TableEvent::Moved
                    }
                };
            }
            TableHit::Columns => {
                state.sort_menu = None;
                state.menu = match state.menu {
                    Some(_) => None,
                    None => Some(1),
                };
                return TableEvent::Columns;
            }
            TableHit::Menu(Some(c)) => {
                let (_, of) = table.menu_rows(state);
                state.menu = of.iter().position(|&x| x == Some(c)).or(state.menu);
                return table.toggle_column(state, c);
            }
            TableHit::Menu(None) => return TableEvent::Ignored,
            TableHit::ColumnUp(c) | TableHit::ColumnDown(c) => {
                let (_, of) = table.menu_rows(state);
                state.menu = of.iter().position(|&x| x == Some(c)).or(state.menu);
                return table.move_column(state, c, matches!(hit, TableHit::ColumnDown(_)));
            }
            _ => {}
        }
        // A press anywhere else closes the menus, and drops an open date cell.
        let closed = state.menu.take().is_some() | state.sort_menu.take().is_some();
        state.date = None;
        match hit {
            TableHit::View(v) => table.switch_view(state, v),
            TableHit::Grip(p) => {
                state.active = p;
                state.lifted = table.gripped.then_some(p);
                TableEvent::Moved
            }
            TableHit::Columns
            | TableHit::Menu(_)
            | TableHit::ColumnUp(_)
            | TableHit::ColumnDown(_)
            | TableHit::Sort
            | TableHit::SortMenu(_)
            | TableHit::Calendar(_) => TableEvent::Ignored,
            TableHit::Row(p) | TableHit::Card(p) => {
                state.active = p;
                // A row with a detail opens or closes it.
                if let Some(r) = state.row_at(self.rows, p)
                    && self.opens(r)
                {
                    let open = !state.expanded.remove(&r);
                    if open {
                        state.expanded.insert(r);
                    }
                    return TableEvent::Detail(r, open);
                }
                match (self.selectable, state.row_at(self.rows, p)) {
                    (false, Some(r)) => {
                        state.opened = Some(r);
                        TableEvent::Opened(r)
                    }
                    _ => TableEvent::Moved,
                }
            }
            TableHit::SelectBox(p) => {
                state.active = p;
                if let Some(r) = state.row_at(self.rows, p)
                    && !state.selected.remove(&r)
                {
                    state.selected.insert(r);
                }
                TableEvent::Selected
            }
            TableHit::HeadBox => {
                if state.selected.len() >= self.rows.len() {
                    state.selected.clear();
                } else {
                    state.selected = (0..self.rows.len()).collect();
                }
                TableEvent::Selected
            }
            TableHit::Head(c) if self.columns.get(c).is_some_and(|c| c.sortable) => {
                state.sort = match state.sort {
                    Some((s, SortDir::Ascending)) if s == c => Some((c, SortDir::Descending)),
                    Some((s, SortDir::Descending)) if s == c => None,
                    _ => Some((c, SortDir::Ascending)),
                };
                TableEvent::Sorted
            }
            TableHit::Actions(p) => {
                state.active = p;
                match state.row_at(self.rows, p) {
                    Some(r) => TableEvent::Actions(r),
                    None => TableEvent::Ignored,
                }
            }
            // A shut action is not taken: its press says why in the status line.
            TableHit::Action(p, i) => {
                state.active = p;
                let Some(r) = state.row_at(self.rows, p) else {
                    return TableEvent::Ignored;
                };
                match self.rows[r].actions.get(i) {
                    Some(a) if a.is_shut() => {
                        state.said = a.reason.clone();
                        TableEvent::Moved
                    }
                    Some(_) => TableEvent::Action { row: r, action: i },
                    None => TableEvent::Ignored,
                }
            }
            // A press on the active cell opens it, where it edits; elsewhere it becomes active.
            TableHit::Cell(p, c) => {
                let again = state.active == p && state.cell == c && state.edit.is_none();
                state.active = p;
                state.cell = c;
                state.edit = None;
                if again && self.columns.get(c).is_some_and(|col| col.date) {
                    state.date = Some(crate::date_field::DateState::new().focused(crate::date_field::DateFocus::Input));
                } else if again
                    && self.columns.get(c).is_some_and(|col| col.editable)
                    && let Some(r) = state.row_at(self.rows, p)
                {
                    let mut field = crate::text_field::FieldState::new(
                        self.rows[r]
                            .cells
                            .get(c)
                            .map_or(String::new(), |cell| cell.words().to_string()),
                    );
                    field.focus = crate::text_field::FieldFocus::Control;
                    state.edit = Some(field);
                }
                TableEvent::Moved
            }
            TableHit::Edge(c) => {
                state.resizing = Some(c);
                TableEvent::Moved
            }
            TableHit::PagePrev => match self.paging {
                Some((page, _)) if page > 1 => TableEvent::Page(page - 1),
                _ => TableEvent::Ignored,
            },
            TableHit::PageNext => match self.paging {
                Some((page, pages)) if page < pages => TableEvent::Page(page + 1),
                _ => TableEvent::Ignored,
            },
            TableHit::LoadMore => TableEvent::LoadMore,
            TableHit::Head(_) | TableHit::Search if closed => TableEvent::Columns,
            TableHit::Head(_) | TableHit::Search => TableEvent::Ignored,
            TableHit::Clear => {
                state.selected.clear();
                TableEvent::Selected
            }
        }
    }

    /// The wheel: the active row moves `by` rows, the view with it.
    pub fn scroll(&self, state: &mut TableState, by: isize) -> TableEvent {
        if self.rows.is_empty() {
            return TableEvent::Ignored;
        }
        // Over cards a line of them at a time.
        if self.carded(state) {
            state.active = state.card_step(self.rows, by);
            return TableEvent::Moved;
        }
        let vis = state.visible(self.rows);
        let at = vis.iter().position(|&p| p == state.active).unwrap_or(0) as isize;
        let to = (at + by).clamp(0, vis.len() as isize - 1) as usize;
        state.active = vis.get(to).copied().unwrap_or(0);
        TableEvent::Moved
    }
}

impl ratatui::widgets::StatefulWidget for &Table<'_> {
    type State = TableState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut TableState) {
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height < 3 {
            return;
        }
        let table = &self.arranged(state);
        state.window = buf.area;
        state.stacked = table.stacked(area.width);
        state.room = table.geom(area, 1).inner.width;
        // A bar stop or a menu the bar no longer draws gives its focus back to the table.
        if state.bar_stop.is_some_and(|s| !table.bar_stops(state).contains(&s)) {
            state.bar_stop = None;
        }
        if !table.has_sort_menu(state) {
            state.sort_menu = None;
        }
        if table.carded(state) {
            state.edit = None;
            state.date = None;
            draw_cards(table, area, buf, state);
        } else {
            draw_table(table, area, buf, state);
        }
        draw_menu(table, area, buf, state);
        draw_sort_menu(table, area, buf, state);
        draw_calendar(table, area, buf, state);
    }
}

fn frame(table: &Table, area: Rect, buf: &mut Buffer) -> Rect {
    let look = table.look;
    let t = |c: Rgba| look.terminal(c);
    let page = look.color("background");
    let ground = look.paint("table.base.rest.frame", "ground").unwrap_or(page);
    let edge = look.paint("table.base.rest.frame", "edge").unwrap_or(ground);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_set(look.border_set("radius-surface"))
        .border_style(Style::new().fg(t(edge)).bg(t(page)));
    let inner = block.inner(area);
    block.render(area, buf);
    buf.set_style(inner, Style::new().bg(t(ground)));
    inner
}

fn draw_table(table: &Table, area: Rect, buf: &mut Buffer, state: &mut TableState) {
    let look = table.look;
    let glyphs = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    // The head's rows: two where a head wraps between its words (`headLines`), else one.
    let inner = table.geom(area, 1).inner;
    let widths = table.widths_sized(inner.width, &state.sizes);
    state.head_rows = if table.column_heads {
        table.head_rows(&widths)
    } else {
        0
    };
    let geo = table.geom(area, state.head_rows);
    if table.framed {
        frame(table, area, buf);
    } else {
        let ground = look
            .paint("table.base.rest.frame", "ground")
            .unwrap_or_else(|| look.color("card"));
        buf.set_style(area, Style::new().bg(t(ground)));
    }
    let widths = table.widths_sized(inner.width, &state.sizes);
    let card = look
        .paint("table.base.rest.frame", "ground")
        .unwrap_or_else(|| look.color("card"));

    // The bar, the head row (unless the rows go without heads), and the rule under them as a row
    // of tees.
    if let Some(y) = geo.bar_y {
        draw_bar(table, area, Rect::new(inner.x, y, inner.width, 1), buf, state);
    }
    if table.column_heads {
        draw_heads(table, &geo, &widths, buf, state);
    }
    let rule_y = geo.rule_y;
    if geo.ruled && rule_y < inner.bottom() {
        let bx = look.box_glyphs("radius-surface");
        let line = look.paint("table.base.rest.head", "rule").unwrap_or(card);
        let page = look.color("background");
        let st = Style::new().fg(t(line)).bg(t(card));
        if table.framed {
            buf[(area.x, rule_y)].set_symbol(bx.tee_start).set_style(st.bg(t(page)));
            buf[(area.right() - 1, rule_y)]
                .set_symbol(bx.tee_end)
                .set_style(st.bg(t(page)));
        }
        for x in inner.x..inner.right() {
            buf[(x, rule_y)].set_symbol(bx.across).set_style(st);
        }
    }
    let body = geo.body;
    state.in_view = body.height as usize;
    if body.height == 0 {
        return;
    }

    if let Some(failed) = &table.failed {
        // Padded `density.panel-pad` across and 12 down: one blank row at regular.
        let pad_y = by_density(look, 1, 0);
        let r = Rect {
            y: body.y + pad_y,
            height: body.height.saturating_sub(pad_y),
            ..body
        };
        failed.render(r, buf);
        return;
    }
    if table.loading {
        // A placeholder bar per cell at row height, filling the view.
        let bar = look.paint("table.base.rest.placeholder", "ground").unwrap_or(card);
        for y in body.y..body.bottom() {
            let mut x = body.x + geo.pad + table.select_w();
            for w in table.shown.iter().map(|&i| widths[i]) {
                let len = (w * 6 / 10).max(1);
                buf.set_style(Rect::new(x, y, len, 1), Style::new().bg(t(bar)));
                x += w + 2;
            }
        }
        return;
    }
    if table.rows.is_empty() {
        let ink = look
            .paint("table.base.rest.empty", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        buf.set_stringn(
            body.x + geo.pad,
            body.y,
            &table.words.empty,
            body.width.saturating_sub(2) as usize,
            TextRole::Body.style(look).fg(t(ink)),
        );
        return;
    }

    // The rows in view: the active one kept in it.
    let order = state.order(table.rows);
    state.active = state.active.min(order.len() - 1);
    let lines = state.lines(table.rows);
    let view = body.height as usize;
    // The active row's line kept in view, and the head over the first group in view with it.
    let active_line = lines
        .iter()
        .position(|l| *l == BodyLine::Row(state.active))
        .unwrap_or(0);
    let lead = usize::from(active_line > 0 && matches!(lines.get(active_line - 1), Some(BodyLine::Head(..))));
    if active_line.saturating_sub(lead) < state.offset {
        state.offset = active_line.saturating_sub(lead);
    } else {
        // The active row and its open detail in view, the row first where both do not fit.
        let shown = lines[active_line + 1..]
            .iter()
            .take_while(|l| matches!(l, BodyLine::Detail(p, _) if *p == state.active))
            .count();
        let end = active_line + shown;
        if end >= state.offset + view {
            state.offset = (end + 1 - view).min(active_line);
        }
    }
    state.offset = state.offset.min(lines.len().saturating_sub(view));
    let mut edit_cursor = None;
    let menu_open = state.menu.is_some() || state.sort_menu.is_some();
    for (li, line) in lines.iter().enumerate().skip(state.offset).take(view) {
        let y = body.y + (li - state.offset) as u16;
        let k = match line {
            BodyLine::Head(name, n) => {
                // A group's head, set as the column heads are, in the group's own case, a step
                // above its rows; its count quiet after it.
                let hg = look.paint("table.base.rest.head", "ground").unwrap_or(card);
                let hi = look
                    .paint("table.base.rest.head", "ink")
                    .unwrap_or_else(|| look.color("foreground"));
                buf.set_style(Rect::new(body.x, y, body.width, 1), Style::new().bg(t(hg)));
                let room = body.width.saturating_sub(2 * geo.pad) as usize;
                let name = text::truncate(name, room.saturating_sub(6), glyphs.ellipsis);
                let style = TextRole::ColumnHead.style(look).fg(t(hi)).bg(t(hg));
                buf.set_string(body.x + geo.pad, y, &name, style);
                let quiet = TextRole::Help.style(look).fg(look.token("muted-foreground")).bg(t(hg));
                buf.set_string(body.x + geo.pad + text::width(&name) as u16 + 1, y, count(*n), quiet);
                continue;
            }
            BodyLine::Detail(p, i) => {
                // An open row's detail: labeled lines on the panel's ground, from the first cell.
                let (label, value) = &table.rows[order[*p]].detail[*i];
                let dg = look.color("panel-ground");
                buf.set_style(Rect::new(body.x, y, body.width, 1), Style::new().bg(t(dg)));
                let x = body.x + geo.pad + table.select_w();
                let lw = table.rows[order[*p]]
                    .detail
                    .iter()
                    .map(|(l, _)| text::width(l))
                    .max()
                    .unwrap_or(0) as u16;
                let quiet = TextRole::Help.style(look).fg(look.token("muted-foreground")).bg(t(dg));
                buf.set_stringn(x, y, label, body.right().saturating_sub(x) as usize, quiet);
                let vx = x + lw + 2;
                if vx < body.right() {
                    let ink = TextRole::Body.style(look).fg(look.token("foreground")).bg(t(dg));
                    let room = body.right().saturating_sub(vx + geo.pad) as usize;
                    buf.set_string(vx, y, text::truncate(value, room, glyphs.ellipsis), ink);
                }
                continue;
            }
            BodyLine::Row(p) => *p,
        };
        let row = order[k];
        let key = format!("table.base.{}.row", table.row_key(row, state));
        let mut ground = look.paint(&key, "ground").unwrap_or(card);
        if key == "table.base.rest.row" && k % 2 == 1 {
            ground = look.color("table-zebra");
        }
        let mut ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground"));
        if table.rows[row].tone == RowTone::Muted && key == "table.base.muted.row" {
            ink = look.color("muted-foreground");
        }
        buf.set_style(Rect::new(body.x, y, body.width, 1), Style::new().bg(t(ground)));
        if table.focused && state.head.is_none() && state.bar_stop.is_none() && !menu_open && k == state.active {
            buf[(body.x, y)]
                .set_symbol(glyphs.focus_mark)
                .set_style(Style::new().fg(look.token("ring")).bg(t(ground)));
        }
        let mut x = body.x + geo.pad;
        if table.selectable {
            let g = if state.selected.contains(&row) {
                glyphs.checkbox_on
            } else {
                glyphs.checkbox_off
            };
            buf.set_string(x, y, g, Style::new().fg(t(ink)).bg(t(ground)));
            x += 4;
        }
        // The row's grip while the rows reorder, before a detail's chevron: quiet, `foreground`
        // while the pointer is on it or a press holds it (its row on the hover ground).
        if table.gripped {
            let g = if table.grip_lit(k, state) {
                look.color("foreground")
            } else {
                look.color("muted-foreground")
            };
            buf.set_string(x, y, glyphs.grip, Style::new().fg(t(g)).bg(t(ground)));
            x += table.grip_w();
        }
        // A row with a detail leads with its chevron: closed, or open while it shows.
        let indent = 2 * table.rows[row].depth as u16;
        if table.lead_w() > 0 {
            if table.opens(row) {
                let g = if state.expanded.contains(&row) {
                    glyphs.chevron_down
                } else {
                    glyphs.chevron
                };
                let quiet = look.color("muted-foreground");
                buf.set_string(x + indent, y, g, Style::new().fg(t(quiet)).bg(t(ground)));
            }
            x += table.lead_w();
        }
        for &i in &table.shown {
            let c = &table.columns[i];
            // A child's first cell is set in under its parent's.
            let inset = if i == 0 { indent.min(widths[i]) } else { 0 };
            let (sx, sw) = (x + inset, widths[i] - inset);
            let cell = table.rows[row].cells.get(i).cloned().unwrap_or_else(Cell::missing);
            // In a table that edits, the active cell wears the focus ring's edges in the gaps
            // beside it; open, it is a field: its ground, the text typed, the cursor.
            let here =
                table.editing && table.focused && state.bar_stop.is_none() && k == state.active && i == state.cell;
            if here {
                // A date that does not read marks its cell's edges in `critical` while it is open.
                let refused = state.date.as_ref().is_some_and(|d| d.is_unreadable());
                let ring = Style::new()
                    .fg(look.token(if refused { "critical" } else { "ring" }))
                    .bg(t(ground));
                if sx > 0 {
                    buf.set_string(sx - 1, y, glyphs.edge_start, ring);
                }
                buf.set_string(sx + sw, y, glyphs.edge_end, ring);
            }
            if let Some(ds) = state.date.as_mut().filter(|_| here && c.date) {
                // A date editor: the date field's input in the cell, its pick at the end; the
                // calendar opens under the cell.
                let field = table.date_editor(row, i);
                let fg = look.color("field");
                buf.set_style(Rect::new(sx, y, sw, 1), Style::new().bg(t(fg)));
                let shown = field.shown(ds);
                let room = sw.saturating_sub(2);
                if shown.is_empty() {
                    let quiet = TextRole::Body.style(look).fg(look.token("muted-foreground")).bg(t(fg));
                    buf.set_stringn(sx, y, field.placeholder_words(), room as usize, quiet);
                }
                let style = TextRole::Body.style(look).fg(look.token("foreground")).bg(t(fg));
                // The input up to the pick, the cursor's cell at its end before it.
                let at = ds.draw_input(buf, (sx, y), sw.saturating_sub(1) as usize, style, shown);
                if sw > 2 {
                    let quiet = look.color("muted-foreground");
                    buf.set_string(sx + sw - 1, y, glyphs.chevron_down, Style::new().fg(t(quiet)).bg(t(fg)));
                }
                ds.set_anchor(Rect::new(sx, y, sw, 1));
                if !ds.open {
                    edit_cursor = Some(at);
                }
                x += widths[i] + 2;
                continue;
            }
            if let Some(field) = state.edit.as_ref().filter(|_| here && !c.choices.is_empty()) {
                // A select editor: the choice, and the chevron at the cell's end.
                let fg = look.color("field");
                buf.set_style(Rect::new(sx, y, sw, 1), Style::new().bg(t(fg)));
                let room = sw.saturating_sub(2) as usize;
                buf.set_string(
                    sx,
                    y,
                    text::truncate(field.value(), room, glyphs.ellipsis),
                    TextRole::Body.style(look).fg(look.token("foreground")).bg(t(fg)),
                );
                if sw > 2 {
                    let quiet = look.color("muted-foreground");
                    buf.set_string(sx + sw - 1, y, glyphs.chevron_down, Style::new().fg(t(quiet)).bg(t(fg)));
                }
                x += widths[i] + 2;
                continue;
            }
            if let Some(field) = state.edit.as_ref().filter(|_| here) {
                let fg = look.color("field");
                buf.set_style(Rect::new(sx, y, sw, 1), Style::new().bg(t(fg)));
                let value = field.value();
                let at = text::width(&value[..field.cursor()]) as u16;
                // The window follows the cursor.
                let skip = (at + 1).saturating_sub(sw) as usize;
                let shown: String = value.chars().skip(skip).collect();
                buf.set_stringn(
                    sx,
                    y,
                    &shown,
                    sw as usize,
                    TextRole::Body.style(look).fg(look.token("foreground")).bg(t(fg)),
                );
                edit_cursor = Some(ratatui::layout::Position::new(sx + at - skip as u16, y));
                x += widths[i] + 2;
                continue;
            }
            let spans = table.cell_spans(&cell, sw, ground, ink, c.cut);
            let cw: u16 = spans.iter().map(|(s, _)| text::width(s) as u16).sum();
            let mut cx = if c.align == Align::End {
                sx + sw.saturating_sub(cw)
            } else {
                sx
            };
            for (s, st) in spans {
                buf.set_stringn(cx, y, &s, (sx + sw).saturating_sub(cx) as usize, st);
                cx += text::width(&s) as u16;
            }
            x += widths[i] + 2;
        }
        // The row's end: its inline actions, then its menu button, quiet, in the row's ink while
        // the row is active or the pointer is on it.
        for (piece, r) in table.end_rects(row, false, body.right().saturating_sub(geo.pad), y) {
            if !table.end_shows(piece, row, k, state) {
                continue;
            }
            match piece {
                EndPiece::Menu => {
                    let quiet = look.color("muted-foreground");
                    let lit = (k == state.active && table.focused) || table.action_hover == Some((k, None));
                    let ink = if lit { ink } else { quiet };
                    buf.set_string(
                        r.x + 3u16.saturating_sub(text::width(glyphs.more) as u16) / 2,
                        y,
                        glyphs.more,
                        Style::new().fg(t(ink)).bg(t(ground)),
                    );
                }
                EndPiece::Inline(i) => table.draw_action(row, k, i, r, buf),
            }
        }
    }

    state.edit_cursor = edit_cursor;
    draw_foot(table, area, buf);
}

/// The foot on the frame's bottom line: the range at its end, the pager or Load more at its start.
fn draw_foot(table: &Table, area: Rect, buf: &mut Buffer) {
    let look = table.look;
    let glyphs = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    // The foot: the range at the end of the frame's bottom line.
    let range = format!(" {} ", table.range());
    let rw = text::width(&range) as u16;
    if table.framed && rw + 4 < area.width {
        let ink = look
            .paint("table.base.rest.empty", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let page = look.color("background");
        buf.set_string(
            area.right() - 2 - rw,
            area.bottom() - 1,
            &range,
            TextRole::Help.style(look).fg(t(ink)).bg(t(page)),
        );
    }
    // The pager or Load more, at the foot's start.
    let (prev, next, more, words) = table.foot_controls(area);
    let quiet = look.color("muted-foreground");
    let page = look.color("background");
    if let (Some(p), Some(n), Some((at, pages))) = (prev, next, table.paging) {
        let ink = |on: bool| {
            if on {
                look.color("foreground")
            } else {
                look.color("faint")
            }
        };
        buf.set_string(
            p.x,
            p.y,
            format!(" {} ", glyphs.back),
            Style::new().fg(t(ink(at > 1))).bg(t(page)),
        );
        buf.set_string(
            p.right(),
            p.y,
            format!(" {words} "),
            TextRole::Help.style(look).fg(t(quiet)).bg(t(page)),
        );
        buf.set_string(
            n.x,
            n.y,
            format!(" {} ", glyphs.chevron),
            Style::new().fg(t(ink(at < pages))).bg(t(page)),
        );
    }
    if let Some(m) = more {
        Button::new(look, table.words.load_more.clone())
            .variant(ButtonVariant::Ghost)
            .size(crate::button::ButtonSize::Sm)
            .render(m, buf);
    }
}

/// The column heads' row (or two where a head wraps): the select box's state, each head's name
/// with its sort glyph, the ring on the head the keys chose, a resized column's edge.
fn draw_heads(table: &Table, geo: &Geom, widths: &[u16], buf: &mut Buffer, state: &TableState) {
    let look = table.look;
    let glyphs = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let inner = geo.inner;
    let card = look
        .paint("table.base.rest.frame", "ground")
        .unwrap_or_else(|| look.color("card"));
    let head_ground = look.paint("table.base.rest.head", "ground").unwrap_or(card);
    let head_row = Rect::new(inner.x, geo.head_y, inner.width, state.head_rows.max(1));
    buf.set_style(head_row, Style::new().bg(t(head_ground)));
    if table.selectable {
        // The head's box: none, some or every row selected.
        let n = state.selected.len();
        let g = if n == 0 {
            glyphs.checkbox_off
        } else if n >= table.rows.len() {
            glyphs.checkbox_on
        } else {
            glyphs.checkbox_mixed
        };
        let ink = look
            .paint("table.base.rest.head", "ink")
            .unwrap_or_else(|| look.color("table-head-ink"));
        buf.set_string(
            inner.x + geo.pad,
            geo.head_y,
            g,
            Style::new().fg(t(ink)).bg(t(head_ground)),
        );
    }
    let mut x = inner.x + geo.pad + table.select_w();
    for &i in &table.shown {
        let c = &table.columns[i];
        let w = widths[i];
        let sorted = state.sort.filter(|(s, _)| *s == i).map(|(_, d)| d);
        let key = if sorted.is_some() { "sorted" } else { "rest" };
        let ink = look
            .paint(&format!("table.base.{key}.head"), "ink")
            .unwrap_or_else(|| look.color("table-head-ink"));
        let style = TextRole::ColumnHead.style(look).fg(t(ink)).bg(t(head_ground));
        let name = TextRole::ColumnHead.transform(look, &c.header);
        let glyph = match sorted {
            Some(SortDir::Ascending) => Some(glyphs.sort_ascending),
            Some(SortDir::Descending) => Some(glyphs.sort_descending),
            None if state.head == Some(i) => Some(glyphs.sortable),
            None => None,
        };
        // Wrapped between its words onto at most two lines; the glyph after the last.
        let lines = table.head_lines(&name, w, c.sortable);
        let last = lines.len().saturating_sub(1);
        let mut name_w = 0;
        let mut nx = x;
        for (k, line) in lines.iter().enumerate() {
            let lw = text::width(line) as u16;
            let lx = if c.align == Align::End {
                x + w.saturating_sub(lw + if glyph.is_some() && k == last { 2 } else { 0 })
            } else {
                x
            };
            buf.set_stringn(lx, geo.head_y + k as u16, line, w as usize, style);
            if k == 0 {
                (nx, name_w) = (lx, lw);
            }
            if k == last
                && let Some(g) = glyph
            {
                buf.set_string(lx + lw + 1, geo.head_y + k as u16, g, style);
            }
        }
        let glyph = glyph.filter(|_| last == 0);
        // The head the keys chose: a ring beside its name, as a focused button.
        if table.focused && state.head == Some(i) {
            let ring = look.color("ring");
            let end = nx + name_w + if glyph.is_some() { 2 } else { 0 };
            if nx > inner.x {
                buf[(nx - 1, geo.head_y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            }
            if end < inner.right() {
                buf[(end, geo.head_y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
        // A resizable head's edge shows its line while it is dragged or its head chosen by keys.
        let chosen = table.focused && state.head == Some(i);
        if c.resizable && (state.resizing == Some(i) || chosen) && x + w + 1 < inner.right() {
            let line = look.color("primary");
            buf[(x + w + 1, geo.head_y)]
                .set_symbol(glyphs.scroll_thumb)
                .set_fg(t(line))
                .set_bg(t(head_ground));
        }
        x += w + 2;
    }
}

/// The widths of a card's end values: each as wide as it is, together with a column between each
/// at most `room`; past it the widest gives way a column at a time, as a flex row's items shrink.
fn end_widths(natural: &[u16], room: u16) -> Vec<u16> {
    let mut widths = natural.to_vec();
    let between = natural.len().saturating_sub(1) as u16;
    let room = room.saturating_sub(between);
    while widths.iter().sum::<u16>() > room {
        let Some(widest) = widths.iter_mut().max_by_key(|w| **w) else {
            break;
        };
        if *widest == 0 {
            break;
        }
        *widest -= 1;
    }
    widths
}

/// Placeholder cards while the first rows load, as the web's grid draws them: a card's box with
/// a placeholder bar a line, filling the view; the bar over them as the table's.
fn draw_card_placeholders(table: &Table, area: Rect, buf: &mut Buffer, state: &mut TableState) {
    let look = table.look;
    let t = |c: Rgba| look.terminal(c);
    let page = look.color("background");
    let g = table.geom(area, 1);
    if table.framed {
        frame(table, area, buf);
    }
    if let Some(y) = g.bar_y {
        draw_bar(table, area, Rect::new(g.inner.x, y, g.inner.width, 1), buf, state);
    }
    let cg = table.card_geom(area, state);
    state.per_line = cg.per_line;
    let ground = look
        .paint("table.base.rest.card", "ground")
        .unwrap_or_else(|| look.color("card"));
    let edge = look.paint("table.base.rest.card", "edge").unwrap_or(ground);
    let under = if table.framed {
        look.paint("table.base.rest.frame", "ground").unwrap_or(page)
    } else {
        page
    };
    let bar = look.paint("table.base.rest.placeholder", "ground").unwrap_or(edge);
    let pad_y = by_density(look, 1, 0);
    let ended = !table.card_parts().ends.is_empty();
    let mut y = cg.body.y;
    while y + cg.card_h <= cg.body.bottom() {
        for col in 0..cg.per_line {
            let rect = cg.rect(y, col);
            let block = Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-surface"))
                .border_style(Style::new().fg(t(edge)).bg(t(under)));
            let inner = block.inner(rect);
            block.render(rect, buf);
            buf.set_style(inner, Style::new().bg(t(ground)));
            let w = inner.width.saturating_sub(2);
            for (k, ly) in (inner.y + pad_y..inner.bottom().saturating_sub(pad_y)).enumerate() {
                // The title's bar the widest, each field's a little shorter; with end values a
                // short bar at the title line's end (the web's 48 px), the title's giving way.
                let mut len = if k == 0 { w * 6 / 10 } else { w * 4 / 10 }.max(1);
                if k == 0 && ended && w > END_BAR + 2 {
                    len = len.min(w - END_BAR - 1);
                    buf.set_style(
                        Rect::new(inner.x + 1 + w - END_BAR, ly, END_BAR, 1),
                        Style::new().bg(t(bar)),
                    );
                }
                buf.set_style(Rect::new(inner.x + 1, ly, len, 1), Style::new().bg(t(bar)));
            }
        }
        y += cg.card_h + cg.gap_y;
    }
    state.in_view = cg.per_line;
}

/// The bar over the heads: the search at its start and the count at its end; while rows are
/// selected, "{count} selected" and Clear.
fn draw_bar(table: &Table, area: Rect, row: Rect, buf: &mut Buffer, state: &TableState) {
    let Some(bar) = &table.bar else { return };
    let look = table.look;
    let glyphs = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let quiet = look.color("muted-foreground");
    let help = TextRole::Help.style(look);
    if !state.selected.is_empty() {
        let words = table.words.selected.replace("{count}", &count(state.selected.len()));
        buf.set_string(
            row.x + table.pad(),
            row.y,
            words,
            TextRole::Label.style(look).fg(look.token("foreground")),
        );
        let clear = Button::new(look, table.words.clear.clone()).variant(ButtonVariant::Ghost);
        let w = clear.width();
        clear.render(Rect::new(row.right().saturating_sub(w + 1), row.y, w, 1), buf);
        return;
    }
    let Some(layout) = table.bar_layout(area, state) else {
        return;
    };
    // From the end: the Columns button, the view switch, the sort menu's button, each with its
    // ring beside it while the keys chose it; the count before them: how many rows there are.
    let chosen = |stop: BarStop| table.focused && state.bar_stop == Some(stop);
    if let Some(b) = layout.columns {
        table
            .columns_button_face(chosen(BarStop::Columns) && state.menu.is_none())
            .opens_menu(state.menu.is_some())
            .render(b, buf);
    }
    if let Some((tr, gr)) = layout.views {
        for (view, r, stop) in [
            (TableView::Table, tr, BarStop::TableView),
            (TableView::Grid, gr, BarStop::GridView),
        ] {
            table.view_button(view, state, chosen(stop)).render(r, buf);
            // The view not shown: its glyph in the web's quiet ink, `foreground` on the hover
            // ground under the pointer.
            if state.view != view && table.view_hover != Some(view) && r.width >= 3 {
                buf[(r.x + 1, r.y)].set_fg(look.token("muted-foreground"));
            }
        }
        // In sixteen colors and without color `secondary` is no ground of its own: the view
        // shown is reverse video, as colorDepth's reverse rule gives a pressed ground.
        if matches!(look.depth(), crate::look::Depth::Ansi16 | crate::look::Depth::None) {
            let on = if state.view == TableView::Table { tr } else { gr };
            for x in on.x..on.right() {
                buf[(x, on.y)].modifier.insert(ratatui::style::Modifier::REVERSED);
            }
        }
    }
    if let Some(b) = layout.sort {
        table
            .sort_button(state, chosen(BarStop::Sort) && state.sort_menu.is_none())
            .render(b, buf);
    }
    // The search, on the field's ground with its edge, focused or not.
    let search_end = match layout.search {
        Some(r) => {
            let w = r.width;
            let key = if bar.focused {
                "text-field.base.focus.control"
            } else {
                "text-field.base.rest.control"
            };
            let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("field"));
            let edge = look.paint(key, "edge").unwrap_or(ground);
            buf.set_style(r, Style::new().bg(t(ground)));
            buf[(r.x, r.y)].set_symbol(glyphs.edge_start).set_fg(t(edge));
            buf[(r.right() - 1, r.y)].set_symbol(glyphs.edge_end).set_fg(t(edge));
            buf.set_string(r.x + 1, r.y, glyphs.search, Style::new().fg(t(quiet)));
            let (words, ink) = if bar.query.is_empty() {
                (bar.placeholder.as_str(), quiet)
            } else {
                (bar.query.as_str(), look.color("foreground"))
            };
            let shown = text::truncate(words, w.saturating_sub(4) as usize, glyphs.ellipsis);
            buf.set_string(r.x + 3, r.y, &shown, TextRole::Body.style(look).fg(t(ink)));
            r.right()
        }
        None => row.x,
    };
    let end = layout.count_end;
    let n = table.total.unwrap_or(table.rows.len());
    let said = table.words.rows.say(n).replace(&n.to_string(), &count(n));
    let sw = text::width(&said) as u16;
    if end > sw + search_end {
        buf.set_string(end - sw, row.y, said, help.fg(t(quiet)));
    }
}

/// The open columns menu, over the rows under its button.
fn draw_menu(table: &Table, area: Rect, buf: &mut Buffer, state: &TableState) {
    let Some((r, rows, _)) = table.menu_area(area, state) else {
        return;
    };
    let at = state.menu.unwrap_or(1);
    let popup = crate::popup::Popup::new(table.look, crate::popup::PopupKind::Menu, &rows).highlight(Some(at));
    let offset = popup.offset_for(r.height, at);
    (&popup.offset(offset)).render(r, buf);
}

/// The open sort menu, over the cards under its button.
fn draw_sort_menu(table: &Table, area: Rect, buf: &mut Buffer, state: &TableState) {
    let Some((r, rows, _)) = table.sort_menu_area(area, state) else {
        return;
    };
    let at = state.sort_menu.unwrap_or(1);
    let popup = crate::popup::Popup::new(table.look, crate::popup::PopupKind::Menu, &rows).highlight(Some(at));
    let offset = popup.offset_for(r.height, at);
    (&popup.offset(offset)).render(r, buf);
}

/// An open date cell's calendar: the date field's popup, under the cell lined up with its start,
/// over the rows and past the frame where it must, above the cell where the window has no room
/// below.
fn draw_calendar(table: &Table, area: Rect, buf: &mut Buffer, state: &TableState) {
    let (Some(ds), Some(row)) = (&state.date, state.active_row(table.rows)) else {
        return;
    };
    let field = table.date_editor(row, state.cell);
    if let Some(cal) = field.calendar(ds) {
        cal.render(state.calendar_window(area), buf);
    }
}

/// Cards: below its stack width one a line, in the grid view as many a line as are at least
/// `card_width` wide; each row's first column its title and every other a line of its name and
/// value. In the frame, under the bar, the foot on the frame's bottom line as the table's.
fn draw_cards(table: &Table, area: Rect, buf: &mut Buffer, state: &mut TableState) {
    let look = table.look;
    let glyphs = look.glyphs();
    let t = |c: Rgba| look.terminal(c);
    let page = look.color("background");
    let pad_y = by_density(look, 1, 0);
    if table.loading && table.failed.is_none() {
        draw_card_placeholders(table, area, buf, state);
        return;
    }
    if table.rows.is_empty() || table.failed.is_some() {
        // The states draw as the table draws them, in a frame.
        draw_table(table, area, buf, state);
        return;
    }
    let g = table.geom(area, 1);
    if table.framed {
        frame(table, area, buf);
    }
    if let Some(y) = g.bar_y {
        draw_bar(table, area, Rect::new(g.inner.x, y, g.inner.width, 1), buf, state);
    }
    let cg = table.card_geom(area, state);
    state.per_line = cg.per_line;
    let vis = state.visible(table.rows);
    let order = state.order(table.rows);
    if !vis.contains(&state.active) {
        state.active = vis.first().copied().unwrap_or(0);
    }
    // The active card's line kept in view, with its group's head where it leads the group; the
    // view filled to the last line.
    let lines = state.card_lines(table.rows, cg.per_line);
    let line = lines
        .iter()
        .position(|l| matches!(l, CardLine::Cards(c) if c.contains(&state.active)))
        .unwrap_or(0);
    let lead = usize::from(line > 0 && matches!(lines[line - 1], CardLine::Head(..)));
    if line.saturating_sub(lead) < state.offset {
        state.offset = line.saturating_sub(lead);
    }
    while state.offset < line && !cg.placed(&lines, state.offset).iter().any(|&(i, _)| i == line) {
        state.offset += 1;
    }
    while state.offset > 0 && cg.placed(&lines, state.offset - 1).len() == lines.len() - (state.offset - 1) {
        state.offset -= 1;
    }
    state.in_view = cg
        .placed(&lines, state.offset)
        .iter()
        .map(|&(i, _)| match &lines[i] {
            CardLine::Cards(c) => c.len(),
            CardLine::Head(..) => 0,
        })
        .sum::<usize>()
        .max(1);
    // A group's head: a row across the grid before its cards, set as the table's group head.
    let card = look
        .paint("table.base.rest.frame", "ground")
        .unwrap_or_else(|| look.color("card"));
    for (name, n, r) in table.card_heads_in_view(area, state) {
        let hg = look.paint("table.base.rest.head", "ground").unwrap_or(card);
        let hi = look
            .paint("table.base.rest.head", "ink")
            .unwrap_or_else(|| look.color("foreground"));
        buf.set_style(r, Style::new().bg(t(hg)));
        let room = r.width.saturating_sub(2) as usize;
        let name = text::truncate(&name, room.saturating_sub(6), glyphs.ellipsis);
        buf.set_string(
            r.x + 1,
            r.y,
            &name,
            TextRole::ColumnHead.style(look).fg(t(hi)).bg(t(hg)),
        );
        let quiet = TextRole::Help.style(look).fg(look.token("muted-foreground")).bg(t(hg));
        buf.set_string(r.x + 1 + text::width(&name) as u16 + 1, r.y, count(n), quiet);
    }
    let parts = table.card_parts();
    // The column of names: as wide as the widest line's name, at most 12rem (`stackLabelMax`).
    let name_w = parts
        .lines
        .iter()
        .map(|&i| text::width(&table.columns[i].header))
        .max()
        .unwrap_or(0)
        .min(cols(192.0) as usize) as u16;
    let marked = table.focused && state.bar_stop.is_none() && state.menu.is_none() && state.sort_menu.is_none();
    for (k, rect) in table.cards_in_view(area, state) {
        let row = order[k];
        let r = &table.rows[row];
        let st = if state.selected.contains(&row) {
            "selected"
        } else if state.opened == Some(row) {
            "opened"
        } else if table.hovered == Some(row) || table.grip_lit(k, state) {
            "hover"
        } else {
            match r.tone {
                RowTone::Critical => "toneCritical",
                RowTone::Warning => "toneWarning",
                _ => "rest",
            }
        };
        let key = format!("table.base.{st}.card");
        let ground = look.paint(&key, "ground").unwrap_or_else(|| look.color("card"));
        let mut edge = look.paint(&key, "edge").unwrap_or(ground);
        // A ring is the card's edge in cells: the active card's in `ring`, a selected one's in its paint.
        if let Some(ring) = look.ring(&key, "ring") {
            edge = ring;
        }
        if marked && k == state.active {
            edge = look.color("ring");
        }
        // Inside a frame the cards stand on the table's ground, else on the page's.
        let under = if table.framed {
            look.paint("table.base.rest.frame", "ground").unwrap_or(page)
        } else {
            page
        };
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(under)));
        let inner = block.inner(rect);
        block.render(rect, buf);
        buf.set_style(inner, Style::new().bg(t(ground)));
        let ink = look.color("foreground");
        let quiet = look.color("muted-foreground");
        let x = inner.x + 1;
        let w = inner.width.saturating_sub(2);
        let mut ly = inner.y + pad_y;
        let mut tx = x;
        // The active card: focus-mark in `ring` at its title line's start, as a row's (T4).
        if marked && k == state.active && inner.width > 0 {
            buf[(inner.x, ly)]
                .set_symbol(glyphs.focus_mark)
                .set_style(Style::new().fg(look.token("ring")).bg(t(ground)));
        }
        // The title line leads with the grip, then the box.
        if table.gripped {
            let g = if table.grip_lit(k, state) { ink } else { quiet };
            buf.set_string(tx, ly, glyphs.grip, Style::new().fg(t(g)).bg(t(ground)));
            tx += table.grip_w();
        }
        if table.selectable {
            let g = if state.selected.contains(&row) {
                glyphs.checkbox_on
            } else {
                glyphs.checkbox_off
            };
            buf.set_string(tx, ly, g, Style::new().fg(t(ink)).bg(t(ground)));
            tx += 4;
        }
        // The leads, each as wide as it is and a column after it, before the title.
        for &i in &parts.leads {
            let room = (x + w).saturating_sub(tx);
            if room == 0 {
                break;
            }
            let cell = r.cells.get(i).cloned().unwrap_or_else(Cell::missing);
            let lead_w = (cell.width(look) as u16).min(room);
            let mut lx = tx;
            for (s, style) in table.cell_spans(&cell, lead_w, ground, ink, table.columns[i].cut) {
                buf.set_stringn(lx, ly, &s, (tx + lead_w).saturating_sub(lx) as usize, style);
                lx += text::width(&s) as u16;
            }
            tx = (tx + lead_w + 1).min(x + w);
        }
        // The title line's end: the inline actions where they show always, then the menu button.
        let actions = table.end_rects(row, true, x + w, ly);
        let actions_w: u16 = actions.iter().map(|(_, r)| r.width).sum();
        // The end values before them, a column apart and a column before the actions, each as
        // wide as it is up to half the line together; the title gives way.
        let end_right = (x + w).saturating_sub(if actions_w > 0 { actions_w + 1 } else { 0 });
        let cells_at: Vec<(usize, Cell)> = parts
            .ends
            .iter()
            .map(|&i| (i, r.cells.get(i).cloned().unwrap_or_else(Cell::missing)))
            .collect();
        let end_widths = end_widths(
            &cells_at.iter().map(|(_, c)| c.width(look) as u16).collect::<Vec<_>>(),
            (w / 2).min(end_right.saturating_sub(tx)),
        );
        let ends_w = end_widths.iter().sum::<u16>() + end_widths.len().saturating_sub(1) as u16;
        let mut ex = end_right.saturating_sub(ends_w);
        for ((i, cell), &ew) in cells_at.iter().zip(&end_widths) {
            let mut vx = ex;
            for (s, style) in table.cell_spans(cell, ew, ground, ink, table.columns[*i].cut) {
                buf.set_stringn(vx, ly, &s, (ex + ew).saturating_sub(vx) as usize, style);
                vx += text::width(&s) as u16;
            }
            ex += ew + 1;
        }
        let title_end = if ends_w > 0 {
            end_right.saturating_sub(ends_w + 1)
        } else {
            end_right
        };
        for (piece, er) in actions {
            match piece {
                EndPiece::Menu => {
                    let lit = (marked && k == state.active) || table.action_hover == Some((k, None));
                    let g = if lit { ink } else { quiet };
                    buf.set_string(
                        er.x + 3u16.saturating_sub(text::width(glyphs.more) as u16) / 2,
                        ly,
                        glyphs.more,
                        Style::new().fg(t(g)).bg(t(ground)),
                    );
                }
                EndPiece::Inline(i) => table.draw_action(row, k, i, er, buf),
            }
        }
        // The title: the first column that is neither a lead nor an end value, cut to the room
        // the leads and the end values leave it.
        if let Some(ti) = parts.title {
            let title = r.cells.get(ti).cloned().unwrap_or_else(Cell::missing);
            let title_w = title_end.saturating_sub(tx);
            if title_w > 0 {
                for (s, style) in table.cell_spans(&title, title_w, ground, ink, table.columns[ti].cut) {
                    buf.set_stringn(
                        tx,
                        ly,
                        &s,
                        title_end.saturating_sub(tx) as usize,
                        style.patch(TextRole::Label.style(look)),
                    );
                    tx += text::width(&s) as u16;
                }
            }
        }
        ly += 1;
        // A narrow card gives its names no more than half its width.
        let name_w = name_w.min(w / 2);
        let gap = CARD_LABEL_GAP;
        for &i in &parts.lines {
            let c = &table.columns[i];
            let name = text::truncate(&c.header, name_w as usize, glyphs.ellipsis);
            buf.set_string(x, ly, &name, TextRole::Help.style(look).fg(t(quiet)).bg(t(ground)));
            let cell = r.cells.get(i).cloned().unwrap_or_else(Cell::missing);
            let mut vx = x + name_w + gap;
            for (s, style) in table.cell_spans(&cell, w.saturating_sub(name_w + gap), ground, ink, c.cut) {
                buf.set_stringn(vx, ly, &s, (x + w).saturating_sub(vx) as usize, style);
                vx += text::width(&s) as u16;
            }
            ly += 1;
        }
    }
    if table.framed {
        draw_foot(table, area, buf);
    }
}
