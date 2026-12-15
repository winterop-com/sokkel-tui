//! Board: work items as cards in columns, moved from column to column, from sokkel-design
//! `parts/board`.
//!
//! In cells (sokkel-tui's reading, proposal c40): the columns stand side by side, `columnWidth`
//! (288 px, 34 columns) wide and a column apart (`columnGap`, 12 px), each on its paint's flat
//! ground (`muted/50`), as tall as the board. A column's head is one row: its icon and a column,
//! the title in the body role (450 is not bold in a cell) cut with the ellipsis, the count a column
//! after it as a chip on its paint's ground (`count`, or `count/limit` with a limit; past the limit
//! on the warning wash in `warning-ink`), and with column moves the grip at the row's end. The
//! heads stay where they are; the cards under them scroll as one with the focus kept in view. The
//! cards stand a column in from the column's sides (8 px), with no row between (8 px). A card is
//! a box in its paint's edge (`border-strong`), rounded by `radius-surface`, on `card`, padded a
//! column inside the edge and a blank row above and below at regular (12 px), none at compact. Its
//! rows: the code in `muted-foreground` with the menu's `ellipsis` at the row's end; the title in
//! the section-title role (bold) on up to `titleLines` (3) rows, cut with the ellipsis; the labels
//! as chips a column apart on one row (those that do not fit are left out, all said in the status
//! line); the foot in `muted-foreground`: the due date after `clock` (`critical-ink` once passed,
//! `warning-ink` on the day), the comments' count after sokkel-tui's `comment` glyph, the checklist
//! after `check` (`good-ink` once all done), two columns apart, and the assignee's name at the
//! row's end. Selected draws the edge in `primary`; keyboard focus draws it in the focus outline's
//! color. An empty zone's words stand in a dashed box (`dashed-across`, `dashed-down`) in its
//! paint's edge and ink, a blank row above and below them at regular (24 px). A column's foot
//! ([`BoardColumn::foot`], the web's `foot`, such as Add item) is a ghost button at the column's
//! last row, `plus` and its words, under the zone that scrolls; Tab reaches it after the column's
//! cards, and its press or Enter is [`BoardEvent::Foot`] (proposal c87).
//!
//! Moving by the keyboard: Space on a card
//! picks it up (its grip and its control are one stop in a cell); the arrows carry it, Up and Down
//! within the zone, Left and Right to the next column that takes it (a locked one, or one
//! `can_drop` refuses, is passed over); a row of `rule-heavy` in the drop line's paint shows where
//! it would land, the card drawn faded where it was (`dragFade`); Space or Enter lets it go
//! ([`BoardEvent::Move`]), Escape puts it back. With column moves a column's grip is a stop: Space
//! picks the column up, Left and Right carry it past the next unlocked column, Space or Enter lets
//! it go ([`BoardEvent::ColumnMove`]). Not picked up, the arrows move focus between the cards
//! (sokkel-tui's own: one stop per card is many Tab presses on a board).
//!
//! Moving by the pointer (proposal c87): a card pressed and let go on it opens its item; dragged
//! off its cell it is picked up, and the drop line follows the pointer: the column under it (one
//! that does not take the card keeps the line where it was), the lane under it, and the place by
//! the cards' middle rows. At the board's start or end column the target steps to the column out
//! of view, so the board scrolls to it. Let go, it moves ([`BoardEvent::Move`]) or, where it
//! started, is put back; Escape puts it back while it is held. A column's grip dragged carries the
//! column the same way. The right button on a card with a menu opens it.
//!
//! With lanes ([`Board::lanes`]): the heads in a row over the lanes with a rule under it, staying
//! in view; each lane a head row (its fold button, `chevron-down` open and `chevron-right` folded,
//! a column, its title bold, its count in `muted-foreground`), then while open its cells under the
//! columns' heads, each on the column's ground. A card's lane is its [`BoardItem::lane`]. A card
//! is carried into another lane: by the keyboard Up past the zone's first place or Down past its
//! last goes to the same column in the open lane above or below (at its end, or its start); by the
//! pointer, to the lane under it. Lanes have no foot, as the web's have none.

use crate::button::{Button, ButtonSize, ButtonVariant, IconPlace};
use crate::cells::{cols, gap_rows};
use crate::chip::{Chip, ChipHue, ChipTone};
use crate::item_card::frame;
use crate::keys::{Held, Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, Plural, TextRole};
use jiff::civil::Date;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The words a board says, with the spec's English defaults, each under its message id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardWords {
    /// `boardCard.move`: a card's grip, `{card}` its code or title.
    pub move_card: String,
    /// `boardColumn.move`: a column's grip, `{column}` its title.
    pub column_move: String,
    /// `boardColumn.limit`: the count's tip under its limit.
    pub limit: String,
    /// `boardColumn.over`: the count's tip past its limit.
    pub over: String,
    /// `boardCard.menu`: the card's menu button.
    pub menu: String,
    /// `boardCard.dueTitle`: the due date said in full, before it passes.
    pub due_title: String,
    /// `boardCard.dueTitle`: the due date said in full, once it has passed.
    pub overdue_title: String,
    /// `boardCard.comments`, one and other.
    pub comments: Plural,
    /// `boardCard.checklist`.
    pub checklist: String,
    /// `boardCard.assignee`.
    pub assignee: String,
    /// `boardLane.collapse`: the fold button of an open lane.
    pub collapse: String,
    /// `boardLane.expand`: the fold button of a folded lane.
    pub expand: String,
}

impl Default for BoardWords {
    fn default() -> Self {
        BoardWords {
            move_card: "Move {card}".into(),
            column_move: "Move {column}".into(),
            limit: "{count} of a limit of {limit}".into(),
            over: "{past} over the limit of {limit}".into(),
            menu: "More actions".into(),
            due_title: "Due {date}".into(),
            overdue_title: "Overdue, was due {date}".into(),
            comments: Plural::new("{count} comment", "{count} comments"),
            checklist: "{done} of {total} checklist items done".into(),
            assignee: "Assigned to {name}".into(),
            collapse: "Fold the lane".into(),
            expand: "Unfold the lane".into(),
        }
    }
}

impl BoardWords {
    /// A word by its message id (`boardColumn.limit`); a plural or a select by its English other.
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "boardCard.move" | "boardGrip.move" => &self.move_card,
            "boardColumn.move" => &self.column_move,
            "boardColumn.limit" => &self.limit,
            "boardColumn.over" => &self.over,
            "boardCard.menu" => &self.menu,
            "boardCard.dueTitle" => &self.due_title,
            "boardCard.checklist" => &self.checklist,
            "boardCard.assignee" => &self.assignee,
            "boardLane.collapse" => &self.collapse,
            "boardLane.expand" => &self.expand,
            _ => return None,
        })
    }

    /// `boardCard.due`: the date short, as `Dec 3`.
    pub fn due(date: Date) -> String {
        date.strftime("%b %-d").to_string()
    }

    /// `boardCard.dueTitle`: the date in full, as `Due Thursday, December 3`.
    pub fn due_title(&self, date: Date, overdue: bool) -> String {
        let full = date.strftime("%A, %B %-d").to_string();
        if overdue { &self.overdue_title } else { &self.due_title }.replace("{date}", &full)
    }

    pub fn limit(&self, count: usize, limit: usize) -> String {
        self.limit
            .replace("{count}", &count.to_string())
            .replace("{limit}", &limit.to_string())
    }

    pub fn over(&self, past: usize, limit: usize) -> String {
        self.over
            .replace("{past}", &past.to_string())
            .replace("{limit}", &limit.to_string())
    }

    pub fn checklist(&self, done: usize, total: usize) -> String {
        self.checklist
            .replace("{done}", &done.to_string())
            .replace("{total}", &total.to_string())
    }

    pub fn assignee(&self, name: &str) -> String {
        self.assignee.replace("{name}", name)
    }

    pub fn move_card(&self, card: &str) -> String {
        self.move_card.replace("{card}", card)
    }

    pub fn column_move(&self, column: &str) -> String {
        self.column_move.replace("{column}", column)
    }
}

/// A card's label: its name, in its kind's wash and ink (neutral without one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardLabel {
    pub name: String,
    pub hue: Option<ChipHue>,
}

impl BoardLabel {
    pub fn new(name: impl Into<String>) -> BoardLabel {
        BoardLabel {
            name: name.into(),
            hue: None,
        }
    }

    pub fn hue(mut self, hue: ChipHue) -> Self {
        self.hue = Some(hue);
        self
    }
}

/// One work item on the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardItem {
    pub id: String,
    pub code: Option<String>,
    pub title: String,
    pub labels: Vec<BoardLabel>,
    pub due: Option<Date>,
    pub comments: Option<usize>,
    /// Done of total.
    pub checklist: Option<(usize, usize)>,
    pub assignee: Option<String>,
    /// The lane it stands in, by id, on a board with lanes.
    pub lane: Option<String>,
    /// A locked card neither leaves nor moves.
    pub locked: bool,
    /// A menu at its head's end ([`BoardEvent::Menu`]).
    pub menu: bool,
}

impl BoardItem {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> BoardItem {
        BoardItem {
            id: id.into(),
            code: None,
            title: title.into(),
            labels: Vec::new(),
            due: None,
            comments: None,
            checklist: None,
            assignee: None,
            lane: None,
            locked: false,
            menu: false,
        }
    }

    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    pub fn labels(mut self, labels: impl IntoIterator<Item = BoardLabel>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }

    pub fn due(mut self, date: Date) -> Self {
        self.due = Some(date);
        self
    }

    pub fn comments(mut self, count: usize) -> Self {
        self.comments = Some(count);
        self
    }

    pub fn checklist(mut self, done: usize, total: usize) -> Self {
        self.checklist = Some((done, total));
        self
    }

    pub fn assignee(mut self, name: impl Into<String>) -> Self {
        self.assignee = Some(name.into());
        self
    }

    pub fn lane(mut self, lane: impl Into<String>) -> Self {
        self.lane = Some(lane.into());
        self
    }

    pub fn locked(mut self, on: bool) -> Self {
        self.locked = on;
        self
    }

    pub fn menu(mut self, on: bool) -> Self {
        self.menu = on;
        self
    }

    /// What its grip and the status line call it: its code, else its title.
    pub fn name(&self) -> &str {
        self.code.as_deref().unwrap_or(&self.title)
    }
}

/// One column: its head, its cards, its empty words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardColumn {
    pub id: String,
    pub title: String,
    pub icon: Option<String>,
    /// The count its head shows; None counts its cards.
    pub count: Option<usize>,
    pub limit: Option<usize>,
    /// A locked column neither gives nor takes a card, and no column crosses it.
    pub locked: bool,
    /// The words an empty zone says (No items); None draws the zone bare.
    pub empty: Option<String>,
    /// The foot's button under the zone (Add item): its words, or None for no foot.
    pub foot: Option<String>,
    pub cards: Vec<BoardItem>,
}

impl BoardColumn {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> BoardColumn {
        BoardColumn {
            id: id.into(),
            title: title.into(),
            icon: None,
            count: None,
            limit: None,
            locked: false,
            empty: None,
            foot: None,
            cards: Vec::new(),
        }
    }

    /// The column's foot (`foot`): a ghost button under its zone with `plus` and these words (Add
    /// item), at the column's last row. Its press, or Enter or Space on it, is
    /// [`BoardEvent::Foot`]. A board with lanes draws no foot, as the web's lanes have none.
    pub fn foot(mut self, words: impl Into<String>) -> Self {
        self.foot = Some(words.into());
        self
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn locked(mut self, on: bool) -> Self {
        self.locked = on;
        self
    }

    pub fn empty(mut self, words: impl Into<String>) -> Self {
        self.empty = Some(words.into());
        self
    }

    pub fn cards(mut self, cards: impl IntoIterator<Item = BoardItem>) -> Self {
        self.cards = cards.into_iter().collect();
        self
    }

    /// The count its head shows.
    pub fn shown_count(&self) -> usize {
        self.count.unwrap_or(self.cards.len())
    }

    /// Whether its count is past its limit.
    pub fn over(&self) -> bool {
        self.limit.is_some_and(|l| self.shown_count() > l)
    }
}

/// A lane across the board: its head, and whether it is folded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardLane {
    pub id: String,
    pub title: String,
    pub collapsed: bool,
}

impl BoardLane {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> BoardLane {
        BoardLane {
            id: id.into(),
            title: title.into(),
            collapsed: false,
        }
    }

    pub fn collapsed(mut self, on: bool) -> Self {
        self.collapsed = on;
        self
    }
}

/// Where a card lies or lands: a column, and on a board with lanes a lane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardZone {
    pub column: String,
    pub lane: Option<String>,
}

/// A card let go somewhere else (`onMove`): the app moves it, the board holds no order of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardMove {
    pub card: String,
    pub from: BoardZone,
    pub to: BoardZone,
    /// Its place among the cards of `to`, the card itself left out.
    pub index: usize,
}

/// A stop on the board, by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardFocus {
    /// A card's control, which in a cell is its grip too.
    Card(String),
    Menu(String),
    /// A column's grip, on a board with column moves.
    ColumnGrip(String),
    LaneToggle(String),
    /// A column's foot button, by the column's id.
    Foot(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Carry {
    Card {
        id: String,
        from: BoardZone,
        to: BoardZone,
        index: usize,
    },
    Column {
        id: String,
        from: usize,
        to: usize,
    },
}

/// What a key or a press did on the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardEvent {
    Ignored,
    /// Focus moved.
    Moved,
    /// A card's control: open its item (`onSelect`).
    Select(String),
    /// A card's menu.
    Menu(String),
    /// A card or a column picked up.
    PickedUp,
    /// The carried card or column moved where it would land.
    Carried,
    /// Let go somewhere else (`onMove`).
    Move(BoardMove),
    /// A column let go beside another (`onColumnMove`): from its place to its new one.
    ColumnMove {
        from: usize,
        to: usize,
    },
    /// Put back where it was (Escape, or let go where it started).
    Cancelled,
    /// A lane's fold button (`onCollapsedChange`), with the fold it asks for.
    Collapse {
        lane: String,
        collapsed: bool,
    },
    /// A column's foot button, by the column's id: the app's (Add item).
    Foot(String),
}

/// The board's keyboard focus, what it carries, and how far it is scrolled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardState {
    pub focus: Option<BoardFocus>,
    carry: Option<Carry>,
    /// The first column in view.
    pub first: usize,
    /// The body's rows scrolled away.
    pub scroll: u16,
    /// A card or a column grip the main button went down on, while it is down.
    held: Option<Held<BoardFocus>>,
}

impl BoardState {
    /// A state with keyboard focus on `stop`.
    pub fn focused(stop: BoardFocus) -> BoardState {
        BoardState {
            focus: Some(stop),
            ..BoardState::default()
        }
    }

    /// Whether a card or a column is being carried.
    pub fn carrying(&self) -> bool {
        self.carry.is_some()
    }

    /// Whether what is carried is carried by the pointer (a drag) rather than the keyboard.
    pub fn dragging(&self) -> bool {
        self.carry.is_some() && self.held.as_ref().is_some_and(|h| h.dragged)
    }
}

/// Where a board's pieces were drawn, for presses and tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardLayout {
    /// Each column's head row, by place.
    pub heads: Vec<(usize, Rect)>,
    pub cards: Vec<(String, Rect)>,
    pub menus: Vec<(String, Rect)>,
    pub grips: Vec<(String, Rect)>,
    pub toggles: Vec<(String, Rect)>,
    /// Each column's foot button, by the column's id.
    pub feet: Vec<(String, Rect)>,
    /// The drop line, while a card is carried and it is in view.
    pub drop_line: Option<Rect>,
}

/// Whether a card may land in a column, by the columns' ids: from, to.
pub type CanDrop = dyn Fn(&str, &str) -> bool;

/// A zone's cards with their row and height, the drop line's row, and the zone's height.
type ZoneRows<'a> = (Vec<(&'a BoardItem, u16, u16)>, Option<u16>, u16);

/// Work items in columns.
pub struct Board<'a> {
    look: &'a Look,
    columns: &'a [BoardColumn],
    lanes: Option<&'a [BoardLane]>,
    today: Date,
    words: BoardWords,
    column_moves: bool,
    title_lines: u16,
    selected: Option<&'a str>,
    can_drop: Option<&'a CanDrop>,
    keyboard: bool,
}

/// A card's rows inside its edge and pad, in order.
struct CardRows {
    head: bool,
    title: Vec<String>,
    labels: bool,
    foot: bool,
}

impl<'a> Board<'a> {
    pub fn new(look: &'a Look, columns: &'a [BoardColumn], today: Date) -> Board<'a> {
        Board {
            look,
            columns,
            lanes: None,
            today,
            words: BoardWords::default(),
            column_moves: false,
            title_lines: 3,
            selected: None,
            can_drop: None,
            keyboard: true,
        }
    }

    /// Lays the board out in lanes: the heads row, then each lane.
    pub fn lanes(mut self, lanes: &'a [BoardLane]) -> Self {
        self.lanes = Some(lanes);
        self
    }

    pub fn words(mut self, words: BoardWords) -> Self {
        self.words = words;
        self
    }

    /// Columns move too (`onColumnMove`): each head ends in a grip.
    pub fn column_moves(mut self, on: bool) -> Self {
        self.column_moves = on;
        self
    }

    /// How many rows a card's title takes before it is cut (1 to 4, 3 by default).
    pub fn title_lines(mut self, lines: u16) -> Self {
        self.title_lines = lines.clamp(1, 4);
        self
    }

    /// The card whose item is open: its edge in `primary`.
    pub fn selected(mut self, id: Option<&'a str>) -> Self {
        self.selected = id;
        self
    }

    /// Whether a card may land in a column (`canDrop`), by the columns' ids: from, to.
    pub fn can_drop(mut self, test: &'a CanDrop) -> Self {
        self.can_drop = Some(test);
        self
    }

    /// Whether focus came by the keyboard (the focus edge and ring are drawn only then).
    pub fn keyboard(mut self, on: bool) -> Self {
        self.keyboard = on;
        self
    }

    fn width(&self) -> u16 {
        cols(288.0)
    }

    fn gap(&self) -> u16 {
        cols(12.0)
    }

    /// How many columns fit in `width`.
    pub fn fit(&self, width: u16) -> usize {
        (((width + self.gap()) / (self.width() + self.gap())) as usize).max(1)
    }

    fn lane_of<'c>(&self, card: &'c BoardItem) -> Option<&'c str> {
        self.lanes.and(card.lane.as_deref())
    }

    /// The cards of a zone, in order.
    fn zone_cards(&self, column: usize, lane: Option<&str>) -> Vec<&'a BoardItem> {
        self.columns[column]
            .cards
            .iter()
            .filter(|c| self.lanes.is_none() || c.lane.as_deref() == lane)
            .collect()
    }

    /// Where a card stands: its column's place, its lane, its place in the zone.
    fn find(&self, id: &str) -> Option<(usize, Option<&'a str>, usize)> {
        for (ci, col) in self.columns.iter().enumerate() {
            if let Some(card) = col.cards.iter().find(|c| c.id == id) {
                let lane = self.lane_of(card);
                let k = self.zone_cards(ci, lane).iter().position(|c| c.id == id)?;
                return Some((ci, lane, k));
            }
        }
        None
    }

    /// The stops in Tab order: per lane its fold button, then column by column each card and its
    /// menu; the column grips first, in the heads' row.
    pub fn stops(&self) -> Vec<BoardFocus> {
        let mut out = Vec::new();
        if self.column_moves {
            out.extend(self.columns.iter().map(|c| BoardFocus::ColumnGrip(c.id.clone())));
        }
        let lanes: Vec<(Option<&BoardLane>, bool)> = match self.lanes {
            Some(ls) => ls.iter().map(|l| (Some(l), !l.collapsed)).collect(),
            None => vec![(None, true)],
        };
        for (lane, open) in lanes {
            if let Some(l) = lane {
                out.push(BoardFocus::LaneToggle(l.id.clone()));
            }
            if !open {
                continue;
            }
            for ci in 0..self.columns.len() {
                for card in self.zone_cards(ci, lane.map(|l| l.id.as_str())) {
                    out.push(BoardFocus::Card(card.id.clone()));
                    if card.menu {
                        out.push(BoardFocus::Menu(card.id.clone()));
                    }
                }
                if lane.is_none() && self.lanes.is_none() && self.columns[ci].foot.is_some() {
                    out.push(BoardFocus::Foot(self.columns[ci].id.clone()));
                }
            }
        }
        out
    }

    /// Whether a card may land in column `to` from column `from`.
    fn takes(&self, from: usize, to: usize) -> bool {
        let col = &self.columns[to];
        !col.locked && (from == to || self.can_drop.is_none_or(|t| t(&self.columns[from].id, &col.id)))
    }

    /// A key on the board.
    pub fn handle(&self, state: &mut BoardState, key: KeyPress) -> BoardEvent {
        if key.alt {
            return BoardEvent::Ignored;
        }
        if let Some(carry) = state.carry.clone() {
            return self.carry_key(state, carry, key);
        }
        let stops = self.stops();
        let at = state.focus.clone();
        match key.key {
            Key::Tab | Key::BackTab => {
                let back = key.key == Key::BackTab || key.shift;
                let k = at.as_ref().and_then(|f| stops.iter().position(|s| s == f));
                let next = match (k, back) {
                    (None, false) => stops.first(),
                    (None, true) => stops.last(),
                    (Some(k), false) => stops.get(k + 1),
                    (Some(k), true) => k.checked_sub(1).and_then(|p| stops.get(p)),
                };
                match next {
                    Some(s) => {
                        state.focus = Some(s.clone());
                        BoardEvent::Moved
                    }
                    None => BoardEvent::Ignored,
                }
            }
            Key::Enter | Key::Char(' ') => match at {
                Some(BoardFocus::Card(id)) if key.key == Key::Enter => BoardEvent::Select(id),
                Some(BoardFocus::Card(id)) => self.pick_card(state, &id),
                Some(BoardFocus::Menu(id)) => BoardEvent::Menu(id),
                Some(BoardFocus::Foot(id)) => BoardEvent::Foot(id),
                Some(BoardFocus::LaneToggle(id)) => {
                    let collapsed = self
                        .lanes
                        .and_then(|ls| ls.iter().find(|l| l.id == id))
                        .is_some_and(|l| l.collapsed);
                    BoardEvent::Collapse {
                        lane: id,
                        collapsed: !collapsed,
                    }
                }
                Some(BoardFocus::ColumnGrip(id)) => {
                    let Some(k) = self.columns.iter().position(|c| c.id == id) else {
                        return BoardEvent::Ignored;
                    };
                    if self.columns[k].locked {
                        return BoardEvent::Ignored;
                    }
                    state.carry = Some(Carry::Column { id, from: k, to: k });
                    BoardEvent::PickedUp
                }
                None => BoardEvent::Ignored,
            },
            Key::Up | Key::Down | Key::Left | Key::Right => self.walk(state, key.key),
            _ => BoardEvent::Ignored,
        }
    }

    fn pick_card(&self, state: &mut BoardState, id: &str) -> BoardEvent {
        let Some((ci, lane, k)) = self.find(id) else {
            return BoardEvent::Ignored;
        };
        let card = self.zone_cards(ci, lane)[k];
        if card.locked || self.columns[ci].locked {
            return BoardEvent::Ignored;
        }
        let zone = BoardZone {
            column: self.columns[ci].id.clone(),
            lane: lane.map(str::to_string),
        };
        state.carry = Some(Carry::Card {
            id: id.to_string(),
            from: zone.clone(),
            to: zone,
            index: k,
        });
        BoardEvent::PickedUp
    }

    /// The arrows with nothing carried: focus to the card above or below, or beside in the next
    /// column with cards (the same place, or its last).
    fn walk(&self, state: &mut BoardState, key: Key) -> BoardEvent {
        let Some(BoardFocus::Card(id)) = state.focus.clone() else {
            return BoardEvent::Ignored;
        };
        let Some((ci, lane, k)) = self.find(&id) else {
            return BoardEvent::Ignored;
        };
        let here = self.zone_cards(ci, lane);
        let next = match key {
            Key::Up => k.checked_sub(1).map(|p| here[p]),
            Key::Down => here.get(k + 1).copied(),
            _ => {
                let mut c = ci;
                loop {
                    c = match key {
                        Key::Left => match c.checked_sub(1) {
                            Some(c) => c,
                            None => break None,
                        },
                        _ if c + 1 < self.columns.len() => c + 1,
                        _ => break None,
                    };
                    let there = self.zone_cards(c, lane);
                    if let Some(card) = there.get(k).or(there.last()) {
                        break Some(*card);
                    }
                }
            }
        };
        match next {
            Some(card) => {
                state.focus = Some(BoardFocus::Card(card.id.clone()));
                BoardEvent::Moved
            }
            None => BoardEvent::Ignored,
        }
    }

    fn carry_key(&self, state: &mut BoardState, carry: Carry, key: KeyPress) -> BoardEvent {
        match (carry, key.key) {
            (_, Key::Escape) => {
                state.carry = None;
                state.held = None;
                BoardEvent::Cancelled
            }
            (Carry::Card { id, from, to, index }, Key::Enter | Key::Char(' ')) => {
                state.carry = None;
                state.held = None;
                let start = self.find(&id).map(|(_, _, k)| k);
                if to == from && Some(index) == start {
                    BoardEvent::Cancelled
                } else {
                    BoardEvent::Move(BoardMove {
                        card: id,
                        from,
                        to,
                        index,
                    })
                }
            }
            (Carry::Column { from, to, .. }, Key::Enter | Key::Char(' ')) => {
                state.carry = None;
                state.held = None;
                if from == to {
                    BoardEvent::Cancelled
                } else {
                    BoardEvent::ColumnMove { from, to }
                }
            }
            (
                Carry::Card {
                    id,
                    from,
                    mut to,
                    mut index,
                },
                k @ (Key::Up | Key::Down | Key::Left | Key::Right),
            ) => {
                let col = |zone: &BoardZone| self.columns.iter().position(|c| c.id == zone.column).unwrap_or(0);
                let (fc, tc) = (col(&from), col(&to));
                let lane = to.lane.clone();
                // The zone's cards with the carried one left out.
                let count = |c: usize| {
                    self.zone_cards(c, lane.as_deref())
                        .iter()
                        .filter(|x| x.id != id)
                        .count()
                };
                // Past a zone's first or last place, into the same column of the next open lane.
                let lanes: Vec<&str> = self
                    .lanes
                    .map(|ls| ls.iter().filter(|l| !l.collapsed).map(|l| l.id.as_str()).collect())
                    .unwrap_or_default();
                let here = lanes.iter().position(|l| Some(*l) == lane.as_deref());
                match k {
                    Key::Up if index > 0 => index -= 1,
                    Key::Down if index < count(tc) => index += 1,
                    Key::Up | Key::Down => {
                        let next = match (k, here) {
                            (Key::Up, Some(h)) => h.checked_sub(1).and_then(|n| lanes.get(n)),
                            (Key::Down, Some(h)) => lanes.get(h + 1),
                            _ => None,
                        };
                        let Some(&n) = next else { return BoardEvent::Ignored };
                        let there = self.zone_cards(tc, Some(n)).iter().filter(|x| x.id != id).count();
                        to.lane = Some(n.to_string());
                        index = if k == Key::Up { there } else { 0 };
                    }
                    Key::Left | Key::Right => {
                        let mut c = tc;
                        let next = loop {
                            c = match k {
                                Key::Left => match c.checked_sub(1) {
                                    Some(c) => c,
                                    None => break None,
                                },
                                _ if c + 1 < self.columns.len() => c + 1,
                                _ => break None,
                            };
                            if self.takes(fc, c) {
                                break Some(c);
                            }
                        };
                        let Some(c) = next else { return BoardEvent::Ignored };
                        to.column = self.columns[c].id.clone();
                        index = index.min(count(c));
                    }
                    _ => return BoardEvent::Ignored,
                }
                state.carry = Some(Carry::Card { id, from, to, index });
                BoardEvent::Carried
            }
            (Carry::Column { id, from, mut to }, k @ (Key::Left | Key::Right)) => {
                // Past the next column; a locked one is not crossed.
                let next = match k {
                    Key::Left => to.checked_sub(1),
                    _ => (to + 1 < self.columns.len()).then_some(to + 1),
                };
                let Some(n) = next else { return BoardEvent::Ignored };
                if self.columns[n].locked {
                    return BoardEvent::Ignored;
                }
                to = n;
                state.carry = Some(Carry::Column { id, from, to });
                BoardEvent::Carried
            }
            _ => BoardEvent::Ignored,
        }
    }

    /// The pointer on the board drawn in `area`. A card pressed and let go on it opens its item
    /// (`onSelect`); pressed and dragged off its cell it is carried, its drop line following the
    /// pointer through the columns and lanes that take it, and let go it moves (`onMove`), or is
    /// put back where it started. A column's grip dragged carries the column the same way
    /// (`onColumnMove`). At the board's start or end edge the target steps to the column out of
    /// view, so the board scrolls to it. A card's menu, the right button on a card with one, a
    /// lane's fold button and a column's foot are pressed. Escape puts a dragged card back.
    pub fn pointer(&self, state: &mut BoardState, area: Rect, p: Pointer) -> BoardEvent {
        if let Some(mut held) = state.held.take() {
            match p.kind {
                PointerKind::Drag if held.dragged => {
                    state.held = Some(held);
                    return if state.carrying() && self.aim(state, area, p.at) {
                        BoardEvent::Carried
                    } else {
                        BoardEvent::Ignored
                    };
                }
                PointerKind::Drag => {
                    if !held.drag(&p) {
                        state.held = Some(held);
                        return BoardEvent::Ignored;
                    }
                    let picked = match &held.on {
                        BoardFocus::Card(id) => self.pick_card(state, id),
                        BoardFocus::ColumnGrip(id) => self.pick_column(state, id),
                        _ => BoardEvent::Ignored,
                    };
                    if picked != BoardEvent::PickedUp {
                        return BoardEvent::Ignored;
                    }
                    state.held = Some(held);
                    self.aim(state, area, p.at);
                    return BoardEvent::PickedUp;
                }
                PointerKind::Release if held.dragged => {
                    return match state.carry.clone() {
                        Some(carry) => self.carry_key(state, carry, KeyPress::new(Key::Enter)),
                        None => BoardEvent::Ignored,
                    };
                }
                PointerKind::Release => {
                    let l = self.layout(area, state);
                    return match held.on {
                        BoardFocus::Card(id) if l.cards.iter().any(|(c, r)| *c == id && r.contains(p.at)) => {
                            BoardEvent::Select(id)
                        }
                        _ => BoardEvent::Ignored,
                    };
                }
                _ => {}
            }
        }
        let press = matches!(p.kind, PointerKind::Press | PointerKind::RightPress);
        if !press || state.carrying() {
            return BoardEvent::Ignored;
        }
        let l = self.layout(area, state);
        let at = p.at;
        if p.kind == PointerKind::RightPress {
            // The right button on a card opens its menu, where it has one.
            return match l.cards.iter().find(|(_, r)| r.contains(at)) {
                Some((id, _)) if l.menus.iter().any(|(m, _)| m == id) => {
                    state.focus = Some(BoardFocus::Menu(id.clone()));
                    BoardEvent::Menu(id.clone())
                }
                _ => BoardEvent::Ignored,
            };
        }
        if let Some((id, _)) = l.menus.iter().find(|(_, r)| r.contains(at)) {
            state.focus = Some(BoardFocus::Menu(id.clone()));
            return BoardEvent::Menu(id.clone());
        }
        if let Some((id, _)) = l.toggles.iter().find(|(_, r)| r.contains(at)) {
            let collapsed = self
                .lanes
                .and_then(|ls| ls.iter().find(|l| &l.id == id))
                .is_some_and(|l| l.collapsed);
            state.focus = Some(BoardFocus::LaneToggle(id.clone()));
            return BoardEvent::Collapse {
                lane: id.clone(),
                collapsed: !collapsed,
            };
        }
        if let Some((id, _)) = l.feet.iter().find(|(_, r)| r.contains(at)) {
            state.focus = Some(BoardFocus::Foot(id.clone()));
            return BoardEvent::Foot(id.clone());
        }
        if let Some((id, _)) = l.grips.iter().find(|(_, r)| r.contains(at)) {
            let stop = BoardFocus::ColumnGrip(id.clone());
            state.focus = Some(stop.clone());
            state.held = Some(Held::new(stop, &p));
            return BoardEvent::Moved;
        }
        if let Some((id, _)) = l.cards.iter().find(|(_, r)| r.contains(at)) {
            let stop = BoardFocus::Card(id.clone());
            state.focus = Some(stop.clone());
            state.held = Some(Held::new(stop, &p));
            return BoardEvent::Moved;
        }
        BoardEvent::Ignored
    }

    fn pick_column(&self, state: &mut BoardState, id: &str) -> BoardEvent {
        let Some(k) = self.columns.iter().position(|c| c.id == id) else {
            return BoardEvent::Ignored;
        };
        if self.columns[k].locked {
            return BoardEvent::Ignored;
        }
        state.carry = Some(Carry::Column {
            id: id.to_string(),
            from: k,
            to: k,
        });
        BoardEvent::PickedUp
    }

    /// Moves what the pointer carries to where it is at `at`: whether the target changed.
    fn aim(&self, state: &mut BoardState, area: Rect, at: Position) -> bool {
        let Some(carry) = state.carry.clone() else {
            return false;
        };
        let w = self.width();
        let xs = self.column_xs(area, state);
        // The place under the pointer; at the board's edges, the one out of view beyond it.
        let mut place = xs.iter().find(|(_, x)| at.x >= *x && at.x < x + w).map(|(p, _)| *p);
        if at.x <= area.x && state.first > 0 {
            place = Some(state.first - 1);
        } else if at.x + 1 >= area.right()
            && let Some((last, _)) = xs.last()
            && last + 1 < self.columns.len()
        {
            place = Some(last + 1);
        }
        let next = match carry {
            Carry::Column { id, from, .. } => {
                let Some(n) = place else { return false };
                // No locked column is crossed or taken.
                let (lo, hi) = (from.min(n), from.max(n));
                if (lo..=hi).any(|c| c != from && self.columns[c].locked) {
                    return false;
                }
                Carry::Column { id, from, to: n }
            }
            Carry::Card { id, from, to, .. } => {
                let col = |zone: &BoardZone| self.columns.iter().position(|c| c.id == zone.column).unwrap_or(0);
                let fc = col(&from);
                let c = place.unwrap_or(col(&to));
                if !self.takes(fc, c) {
                    return false;
                }
                // Where the pieces are with nothing carried: the carried card stays where it was.
                let plain = BoardState {
                    carry: None,
                    held: None,
                    ..state.clone()
                };
                let mut lane = to.lane.clone();
                let mut tops: Vec<(String, u16)> = Vec::new();
                let mut zones: Vec<(Option<String>, Rect)> = Vec::new();
                self.walk_layout(area, &plain, &mut |piece| match piece {
                    Piece::Zone(l, r) => zones.push((l.map(str::to_string), r)),
                    Piece::Card(card, r) if card.id != id => tops.push((card.id.clone(), r.y + r.height / 2)),
                    _ => {}
                });
                if let Some((l, _)) = zones.iter().find(|(_, r)| at.y >= r.y && at.y < r.bottom()) {
                    lane = l.clone();
                }
                let cards = self.zone_cards(c, lane.as_deref());
                let index = cards
                    .iter()
                    .filter(|card| card.id != id)
                    .filter(|card| tops.iter().any(|(t, mid)| *t == card.id && at.y > *mid))
                    .count();
                Carry::Card {
                    id,
                    from,
                    to: BoardZone {
                        column: self.columns[c].id.clone(),
                        lane,
                    },
                    index,
                }
            }
        };
        let changed = state.carry.as_ref() != Some(&next);
        state.carry = Some(next);
        changed
    }

    /// What the status line says for the stop with focus, or for what is carried.
    pub fn tip(&self, state: &BoardState) -> Option<String> {
        if let Some(carry) = &state.carry {
            return Some(match carry {
                Carry::Card { id, to, .. } => {
                    let name = self
                        .find(id)
                        .map(|(c, l, k)| self.zone_cards(c, l)[k].name().to_string())?;
                    let col = self.columns.iter().find(|c| c.id == to.column)?;
                    format!("{}: {}", self.words.move_card(&name), col.title)
                }
                Carry::Column { id, to, .. } => {
                    let col = self.columns.iter().find(|c| &c.id == id)?;
                    format!("{}: {}", self.words.column_move(&col.title), to + 1)
                }
            });
        }
        match state.focus.as_ref()? {
            BoardFocus::Card(id) => {
                let (c, l, k) = self.find(id)?;
                let card = self.zone_cards(c, l)[k];
                let mut parts = vec![card.title.clone()];
                if let Some(d) = card.due {
                    parts.push(self.words.due_title(d, d < self.today));
                }
                if let Some(n) = card.comments {
                    parts.push(self.words.comments.say(n));
                }
                if let Some((done, total)) = card.checklist {
                    parts.push(self.words.checklist(done, total));
                }
                if let Some(a) = &card.assignee {
                    parts.push(self.words.assignee(a));
                }
                if !card.labels.is_empty() {
                    parts.push(
                        card.labels
                            .iter()
                            .map(|l| l.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                }
                Some(parts.join(", "))
            }
            BoardFocus::Menu(_) => Some(self.words.menu.clone()),
            BoardFocus::Foot(id) => self.columns.iter().find(|c| &c.id == id)?.foot.clone(),
            BoardFocus::ColumnGrip(id) => {
                let col = self.columns.iter().find(|c| &c.id == id)?;
                Some(self.words.column_move(&col.title))
            }
            BoardFocus::LaneToggle(id) => {
                let lane = self.lanes?.iter().find(|l| &l.id == id)?;
                Some(if lane.collapsed {
                    self.words.expand.clone()
                } else {
                    self.words.collapse.clone()
                })
            }
        }
    }

    /// The count's tip: its limit, or how far past it.
    pub fn count_tip(&self, column: &BoardColumn) -> Option<String> {
        let limit = column.limit?;
        let n = column.shown_count();
        Some(if n > limit {
            self.words.over(n - limit, limit)
        } else {
            self.words.limit(n, limit)
        })
    }

    fn rows_of(&self, card: &BoardItem, inner: u16) -> CardRows {
        let glyphs = self.look.glyphs();
        let mut title = text::wrap(&card.title, inner.max(1) as usize);
        let max = self.title_lines as usize;
        if title.len() > max {
            let rest = title[max - 1..].join(" ");
            title.truncate(max - 1);
            title.push(text::truncate(&rest, inner as usize, glyphs.ellipsis));
        }
        CardRows {
            head: card.code.is_some() || card.menu,
            title,
            labels: !card.labels.is_empty(),
            foot: card.due.is_some() || card.comments.is_some() || card.checklist.is_some() || card.assignee.is_some(),
        }
    }

    /// The rows a card takes at the card width `w`.
    pub fn card_height(&self, card: &BoardItem, w: u16) -> u16 {
        let r = self.rows_of(card, w.saturating_sub(4));
        2 + 2 * gap_rows(self.look, 12.0)
            + u16::from(r.head)
            + r.title.len() as u16
            + u16::from(r.labels)
            + u16::from(r.foot)
    }

    fn empty_height(&self) -> u16 {
        3 + 2 * gap_rows(self.look, 24.0)
    }

    /// The x of each column in view, from the first in view, in `area`.
    fn column_xs(&self, area: Rect, state: &BoardState) -> Vec<(usize, u16)> {
        let (w, g) = (self.width(), self.gap());
        let mut out = Vec::new();
        let mut x = area.x;
        for ci in state.first..self.columns.len() {
            // Only a column that fits whole is drawn; the board scrolls across to the rest. The
            // first is drawn cut where the room is narrower than a column.
            if x >= area.right() || (!out.is_empty() && x + w > area.right()) {
                break;
            }
            out.push((ci, x));
            x += w + g;
        }
        out
    }

    /// Where the column `ci` is, with a column being carried drawn at its landing place.
    fn place_of(&self, state: &BoardState, ci: usize) -> usize {
        match &state.carry {
            Some(Carry::Column { from, to, .. }) => {
                if ci == *from {
                    *to
                } else if *from < *to && ci > *from && ci <= *to {
                    ci - 1
                } else if *to < *from && ci >= *to && ci < *from {
                    ci + 1
                } else {
                    ci
                }
            }
            _ => ci,
        }
    }

    /// The zone's layout in rows from its top: each card's row and height, the drop line's row.
    fn zone_rows(&self, ci: usize, lane: Option<&str>, w: u16, state: &BoardState) -> ZoneRows<'a> {
        let cards = self.zone_cards(ci, lane);
        let target = match &state.carry {
            Some(Carry::Card { id, to, index, .. })
                if to.column == self.columns[ci].id && to.lane.as_deref() == lane =>
            {
                Some((id.clone(), *index))
            }
            _ => None,
        };
        let mut y = 0;
        let mut out = Vec::new();
        let mut line = None;
        let mut k = 0;
        for card in &cards {
            let carried = target.as_ref().is_some_and(|(id, _)| *id == card.id);
            if let Some((_, index)) = &target
                && !carried
                && k == *index
                && line.is_none()
            {
                line = Some(y);
                y += 1;
            }
            let h = self.card_height(card, w);
            out.push((*card, y, h));
            y += h;
            if !carried {
                k += 1;
            }
        }
        if let Some((_, index)) = &target
            && line.is_none()
            && k <= *index
        {
            line = Some(y);
            y += 1;
        }
        if cards.is_empty() && self.columns[ci].empty.is_some() && line.is_none() {
            y = self.empty_height();
        }
        (out, line, y.max(3))
    }

    /// Where the pieces go in `area` with the board scrolled as `state` says (and the scroll kept
    /// so the focus stays in view).
    pub fn layout(&self, area: Rect, state: &mut BoardState) -> BoardLayout {
        self.keep_in_view(area, state);
        let mut l = BoardLayout::default();
        self.walk_layout(area, state, &mut |piece| match piece {
            Piece::Head(ci, r) => l.heads.push((ci, r)),
            Piece::Card(card, r) => {
                l.cards.push((card.id.clone(), r));
                if card.menu {
                    l.menus.push((
                        card.id.clone(),
                        Rect::new(r.right().saturating_sub(5), r.y + 1 + gap_rows(self.look, 12.0), 3, 1),
                    ));
                }
            }
            Piece::Grip(ci, r) => l.grips.push((self.columns[ci].id.clone(), r)),
            Piece::Toggle(id, r) => l.toggles.push((id.to_string(), r)),
            Piece::Foot(ci, r) => l.feet.push((self.columns[ci].id.clone(), r)),
            Piece::Line(r) => l.drop_line = Some(r),
            _ => {}
        });
        l
    }

    /// Scrolls so the focused column and card are in view.
    fn keep_in_view(&self, area: Rect, state: &mut BoardState) {
        let fit = self.fit(area.width);
        let focus_col = match (&state.carry, &state.focus) {
            (Some(Carry::Card { to, .. }), _) => self.columns.iter().position(|c| c.id == to.column),
            (Some(Carry::Column { to, .. }), _) => Some(*to),
            (None, Some(BoardFocus::Card(id) | BoardFocus::Menu(id))) => self.find(id).map(|(c, _, _)| c),
            (None, Some(BoardFocus::ColumnGrip(id))) => self.columns.iter().position(|c| &c.id == id),
            _ => None,
        };
        if let Some(c) = focus_col {
            if c < state.first {
                state.first = c;
            } else if c >= state.first + fit {
                state.first = c + 1 - fit;
            }
        }
        state.first = state.first.min(self.columns.len().saturating_sub(1));
        // The focused card's rows in the body, without the scroll.
        let body = self.body_height(area);
        let mut span = None;
        let mut whole = 0;
        let unscrolled = BoardState {
            scroll: 0,
            ..state.clone()
        };
        self.walk_layout(
            Rect {
                height: u16::MAX / 2,
                ..area
            },
            &unscrolled,
            &mut |piece| {
                let (id, r) = match piece {
                    Piece::Card(card, r) => (Some(BoardFocus::Card(card.id.clone())), r),
                    Piece::Toggle(id, r) => (Some(BoardFocus::LaneToggle(id.to_string())), r),
                    Piece::Line(r) => (None, r),
                    Piece::Zone(_, r) => {
                        whole = whole.max(r.bottom());
                        return;
                    }
                    _ => return,
                };
                whole = whole.max(r.bottom());
                let carried_line = state.carrying() && id.is_none() && matches!(state.carry, Some(Carry::Card { .. }));
                let mine = match (&state.focus, &id) {
                    (Some(BoardFocus::Menu(m)), Some(BoardFocus::Card(c))) => m == c,
                    (Some(f), Some(i)) => f == i && !state.carrying(),
                    _ => false,
                };
                if mine || carried_line {
                    span = Some((r.y, r.bottom()));
                }
            },
        );
        let top = area.y + self.fixed_rows();
        if let Some((y0, y1)) = span {
            let (y0, y1) = (y0 - top, y1 - top);
            if y0 < state.scroll {
                state.scroll = y0;
            } else if y1 > state.scroll + body {
                state.scroll = y1 - body;
            }
        }
        state.scroll = state.scroll.min(whole.saturating_sub(top).saturating_sub(body));
    }

    /// The rows over the scrolled body: the heads, and with lanes the rule under them.
    fn fixed_rows(&self) -> u16 {
        if self.lanes.is_some() { 2 } else { 1 }
    }

    /// The row under the body for the columns' feet: one when a column has a foot, on a board
    /// without lanes.
    fn foot_rows(&self) -> u16 {
        u16::from(self.lanes.is_none() && self.columns.iter().any(|c| c.foot.is_some()))
    }

    fn body_height(&self, area: Rect) -> u16 {
        area.height.saturating_sub(self.fixed_rows() + self.foot_rows())
    }

    /// Each piece in order, in screen rows (the body's shifted by the scroll, maybe outside).
    fn walk_layout(&self, area: Rect, state: &BoardState, put: &mut dyn FnMut(Piece<'a, '_>)) {
        let w = self.width();
        let card_w = w.saturating_sub(2);
        let xs = self.column_xs(area, state);
        let x_of = |place: usize| -> Option<u16> {
            let k = place.checked_sub(state.first)?;
            xs.get(k).map(|(_, x)| *x)
        };
        for ci in 0..self.columns.len() {
            if let Some(x) = x_of(self.place_of(state, ci)) {
                put(Piece::Head(ci, Rect::new(x, area.y, w, 1)));
                if self.column_moves {
                    put(Piece::Grip(ci, Rect::new(x + w - 3, area.y, 3, 1)));
                }
                if self.foot_rows() > 0 && self.columns[ci].foot.is_some() && area.height > 2 {
                    put(Piece::Foot(ci, Rect::new(x + 1, area.bottom() - 1, card_w, 1)));
                }
            }
        }
        let top = area.y + self.fixed_rows();
        let mut y = top as i32 - state.scroll as i32;
        let lanes: Vec<(Option<&BoardLane>, bool)> = match self.lanes {
            Some(ls) => ls.iter().map(|l| (Some(l), !l.collapsed)).collect(),
            None => vec![(None, true)],
        };
        let lane_h = if self.lanes.is_some() { 1 } else { 0 };
        for (lane, open) in lanes {
            if let Some(l) = lane {
                if y >= 0 {
                    put(Piece::LaneHead(l, Rect::new(area.x, y as u16, area.width, 1)));
                    put(Piece::Toggle(&l.id, Rect::new(area.x, y as u16, 3, 1)));
                }
                y += lane_h;
            }
            if !open {
                continue;
            }
            let lane_id = lane.map(|l| l.id.as_str());
            let mut tallest = 0;
            for ci in 0..self.columns.len() {
                let (rows, line, h) = self.zone_rows(ci, lane_id, card_w, state);
                tallest = tallest.max(h);
                let Some(x) = x_of(self.place_of(state, ci)) else {
                    continue;
                };
                for (card, cy, ch) in rows {
                    let ry = y + cy as i32;
                    if ry >= 0 {
                        put(Piece::Card(card, Rect::new(x + 1, ry as u16, card_w, ch)));
                    }
                }
                if let Some(ly) = line {
                    let ry = y + ly as i32;
                    if ry >= 0 {
                        put(Piece::Line(Rect::new(x + 1, ry as u16, card_w, 1)));
                    }
                }
                if self.zone_cards(ci, lane_id).is_empty() && line.is_none() && y >= 0 {
                    put(Piece::Empty(
                        ci,
                        Rect::new(x + 1, y as u16, card_w, self.empty_height()),
                    ));
                }
            }
            // A lane's cells are as tall as its tallest; without lanes the zone runs to the end.
            if y >= 0 {
                put(Piece::Zone(lane_id, Rect::new(area.x, y as u16, area.width, tallest)));
            }
            y += tallest as i32;
        }
    }
}

/// A piece of the board as the layout walks it.
enum Piece<'a, 'l> {
    Head(usize, Rect),
    Grip(usize, Rect),
    LaneHead(&'l BoardLane, Rect),
    Toggle(&'l str, Rect),
    Card(&'a BoardItem, Rect),
    Line(Rect),
    Empty(usize, Rect),
    /// A lane's cells (or the columns' zones), by the lane's id.
    Zone(Option<&'l str>, Rect),
    Foot(usize, Rect),
}

impl Board<'_> {
    fn paint(&self, key: &str, field: &str, or: &str) -> Rgba {
        self.look
            .paint(&format!("board.base.{key}"), field)
            .unwrap_or_else(|| self.look.color(or))
    }

    /// Draws the board, keeping the focus in view.
    pub fn render(&self, area: Rect, buf: &mut Buffer, state: &mut BoardState) {
        let area = area.intersection(buf.area);
        if area.width < 10 || area.height < 3 {
            return;
        }
        self.keep_in_view(area, state);
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let w = self.width();
        let column_ground = self.paint("rest.column", "ground", "muted");
        // The columns' grounds, the whole height.
        for (place, x) in self.column_xs(area, state) {
            let _ = place;
            let r = Rect::new(x, area.y, w.min(area.right() - x), area.height);
            buf.set_style(r, Style::new().bg(t(column_ground)));
        }
        // The body first, clipped under the fixed rows, then the heads over it.
        let top = area.y + self.fixed_rows();
        let body = Rect::new(area.x, top, area.width, self.body_height(area));
        let mut pieces: Vec<(u8, Rect, PieceRef)> = Vec::new();
        self.walk_layout(area, state, &mut |p| {
            pieces.push(match p {
                Piece::Head(ci, r) => (0, r, PieceRef::Head(ci)),
                Piece::Grip(ci, r) => (0, r, PieceRef::Grip(ci)),
                Piece::LaneHead(l, r) => (1, r, PieceRef::LaneHead(l.id.clone())),
                Piece::Toggle(_, r) => (1, r, PieceRef::None),
                Piece::Card(c, r) => (1, r, PieceRef::Card(c.id.clone())),
                Piece::Line(r) => (1, r, PieceRef::Line),
                Piece::Empty(ci, r) => (1, r, PieceRef::Empty(ci)),
                Piece::Zone(_, r) => (1, r, PieceRef::None),
                Piece::Foot(ci, r) => (0, r, PieceRef::Foot(ci)),
            })
        });
        // A card is drawn whole off screen and copied in where it shows.
        for (layer, r, piece) in &pieces {
            if *layer != 1 || r.y >= body.bottom() || r.bottom() <= body.y {
                continue;
            }
            match piece {
                PieceRef::Card(id) => {
                    let Some((c, l, k)) = self.find(id) else { continue };
                    let card = self.zone_cards(c, l)[k];
                    let full = Rect::new(r.x, 0, r.width, r.height);
                    let mut cbuf = Buffer::empty(full);
                    // The edge's cells stand on the column's ground.
                    cbuf.set_style(full, Style::new().bg(t(column_ground)));
                    self.draw_card(card, full, &mut cbuf, state);
                    for dy in 0..r.height {
                        let y = r.y + dy;
                        if y < body.y || y >= body.bottom() {
                            continue;
                        }
                        for x in r.x..r.right().min(area.right()) {
                            buf[(x, y)] = cbuf[(x, dy)].clone();
                        }
                    }
                }
                PieceRef::Line => {
                    let g = look.glyphs().heavy_rule;
                    let ink = self.paint("rest.dropLine", "ground", "primary");
                    for x in r.x..r.right().min(area.right()) {
                        buf[(x, r.y)].set_symbol(g).set_fg(t(ink)).set_bg(t(column_ground));
                    }
                }
                PieceRef::Empty(ci) => self.draw_empty(*ci, *r, buf, body),
                PieceRef::LaneHead(id) => self.draw_lane_head(id, *r, buf, state),
                _ => {}
            }
        }
        // The fixed rows: the heads on the column's ground (with lanes on the background, with a
        // rule under them).
        if self.lanes.is_some() {
            let heads = self.paint("rest.heads", "ground", "background");
            let rule = self.paint("rest.heads", "rule", "border");
            let fixed = Rect::new(area.x, area.y, area.width, 2);
            buf.set_style(fixed, Style::new().bg(t(heads)));
            for (place, x) in self.column_xs(area, state) {
                let _ = place;
                for dx in 0..w.min(area.right() - x) {
                    buf[(x + dx, area.y + 1)]
                        .set_symbol(look.glyphs().rule)
                        .set_fg(t(rule))
                        .set_bg(t(heads));
                }
            }
        }
        for (layer, r, piece) in &pieces {
            if *layer != 0 {
                continue;
            }
            match piece {
                PieceRef::Head(ci) => self.draw_head(*ci, *r, buf, state),
                PieceRef::Grip(ci) => self.draw_grip(*ci, *r, buf, state),
                PieceRef::Foot(ci) => self.draw_foot(*ci, *r, buf, state),
                _ => {}
            }
        }
    }

    fn draw_head(&self, ci: usize, r: Rect, buf: &mut Buffer, state: &BoardState) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let col = &self.columns[ci];
        let ground = if self.lanes.is_some() {
            self.paint("rest.heads", "ground", "background")
        } else {
            self.paint("rest.column", "ground", "muted")
        };
        let ink = self.paint("rest.headTitle", "ink", "foreground");
        let right = r
            .right()
            .min(buf.area.right())
            .saturating_sub(if self.column_moves { 4 } else { 1 });
        let mut x = r.x + 1;
        if let Some(icon) = &col.icon {
            buf.set_string(
                x,
                r.y,
                icon,
                Style::new().fg(t(look.color("muted-foreground"))).bg(t(ground)),
            );
            x += text::width(icon) as u16 + 1;
        }
        let count = match col.limit {
            Some(l) => format!("{}/{l}", col.shown_count()),
            None => col.shown_count().to_string(),
        };
        let count_w = text::width(&count) as u16 + 2;
        let room = right.saturating_sub(x).saturating_sub(count_w + 1);
        let title = text::truncate(&col.title, room as usize, glyphs.ellipsis);
        x = buf
            .set_stringn(
                x,
                r.y,
                &title,
                room as usize,
                TextRole::Body.style(look).fg(t(ink)).bg(t(ground)),
            )
            .0;
        let state_key = if col.over() { "over.count" } else { "rest.count" };
        let cg = self.paint(state_key, "ground", "secondary");
        let ci_ink = self.paint(state_key, "ink", "muted-foreground");
        if x + 1 + count_w <= right + 1 {
            buf.set_string(
                x + 1,
                r.y,
                format!(" {count} "),
                TextRole::Help.style(look).fg(t(ci_ink)).bg(t(cg)),
            );
        }
        let _ = state;
    }

    fn draw_grip(&self, ci: usize, r: Rect, buf: &mut Buffer, state: &BoardState) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        let ground = if self.lanes.is_some() {
            self.paint("rest.heads", "ground", "background")
        } else {
            self.paint("rest.column", "ground", "muted")
        };
        let col = &self.columns[ci];
        let carried = matches!(&state.carry, Some(Carry::Column { id, .. }) if *id == col.id);
        let ink = if carried {
            look.color("primary")
        } else {
            self.paint("rest.menu", "ink", "muted-foreground")
        };
        if r.x + 1 < buf.area.right() {
            buf.set_string(r.x + 1, r.y, glyphs.grip, Style::new().fg(t(ink)).bg(t(ground)));
        }
        if self.keyboard && state.focus == Some(BoardFocus::ColumnGrip(col.id.clone())) && r.x + 2 < buf.area.right() {
            let ring = Style::new().fg(t(look.color("ring"))).bg(t(ground));
            buf.set_string(r.x, r.y, glyphs.ring_start, ring);
            buf.set_string(r.x + 2, r.y, glyphs.ring_end, ring);
        }
    }

    /// A column's foot: a ghost button, `plus` and its words, at the column's start.
    fn draw_foot(&self, ci: usize, r: Rect, buf: &mut Buffer, state: &BoardState) {
        let col = &self.columns[ci];
        let Some(words) = &col.foot else { return };
        let focused =
            self.keyboard && !state.carrying() && state.focus.as_ref() == Some(&BoardFocus::Foot(col.id.clone()));
        let b = Button::new(self.look, words.clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Sm)
            .with_icon(self.look.glyphs().plus, IconPlace::Start)
            .focused(focused);
        let w = b.width().min(r.width);
        b.render(Rect::new(r.x, r.y, w, 1).intersection(buf.area), buf);
    }

    fn draw_lane_head(&self, id: &str, r: Rect, buf: &mut Buffer, state: &BoardState) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        let Some(lane) = self.lanes.and_then(|ls| ls.iter().find(|l| l.id == id)) else {
            return;
        };
        let ground = look.color("background");
        let r = r.intersection(buf.area);
        buf.set_style(r, Style::new().bg(t(ground)));
        let toggle = self.paint("rest.laneToggle", "ink", "muted-foreground");
        let chevron = if lane.collapsed {
            glyphs.chevron
        } else {
            glyphs.chevron_down
        };
        buf.set_string(r.x + 1, r.y, chevron, Style::new().fg(t(toggle)).bg(t(ground)));
        if self.keyboard && state.focus == Some(BoardFocus::LaneToggle(lane.id.clone())) {
            let ring = Style::new().fg(t(look.color("ring"))).bg(t(ground));
            buf.set_string(r.x, r.y, glyphs.ring_start, ring);
            buf.set_string(r.x + 2, r.y, glyphs.ring_end, ring);
        }
        let x = buf
            .set_stringn(
                r.x + 4,
                r.y,
                &lane.title,
                r.width.saturating_sub(10) as usize,
                TextRole::Head.style(look).fg(t(look.color("foreground"))).bg(t(ground)),
            )
            .0;
        let n = self
            .columns
            .iter()
            .flat_map(|c| &c.cards)
            .filter(|c| c.lane.as_deref() == Some(id))
            .count();
        buf.set_string(
            x + 1,
            r.y,
            n.to_string(),
            TextRole::Help
                .style(look)
                .fg(t(look.color("muted-foreground")))
                .bg(t(ground)),
        );
    }

    fn draw_empty(&self, ci: usize, r: Rect, buf: &mut Buffer, body: Rect) {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        let Some(words) = &self.columns[ci].empty else { return };
        let edge = self.paint("rest.empty", "edge", "border");
        let ink = self.paint("rest.empty", "ink", "muted-foreground");
        let ground = self.paint("rest.column", "ground", "muted");
        let st = Style::new().fg(t(edge)).bg(t(ground));
        let right = r.right().min(buf.area.right());
        for dy in 0..r.height {
            let y = r.y + dy;
            if y < body.y || y >= body.bottom() {
                continue;
            }
            let edge_row = dy == 0 || dy + 1 == r.height;
            for x in r.x..right {
                let g = if edge_row {
                    glyphs.dashed_across
                } else if x == r.x || x + 1 == right {
                    glyphs.dashed_down
                } else {
                    continue;
                };
                buf[(x, y)].set_symbol(g).set_style(st);
            }
        }
        let y = r.y + r.height / 2;
        if y >= body.y && y < body.bottom() {
            let room = r.width.saturating_sub(4) as usize;
            let words = text::truncate(words, room, glyphs.ellipsis);
            let x = r.x + (r.width.saturating_sub(text::width(&words) as u16)) / 2;
            buf.set_string(x, y, words, TextRole::Help.style(look).fg(t(ink)).bg(t(ground)));
        }
    }

    fn draw_card(&self, card: &BoardItem, area: Rect, buf: &mut Buffer, state: &BoardState) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let carried = matches!(&state.carry, Some(Carry::Card { id, .. }) if *id == card.id);
        let focused = self.keyboard && !state.carrying() && state.focus == Some(BoardFocus::Card(card.id.clone()));
        let selected = self.selected == Some(card.id.as_str());
        let key = if selected { "selected.card" } else { "rest.card" };
        let ground = self.paint(key, "ground", "card");
        let mut ink = self.paint(key, "ink", "card-foreground");
        let mut edge = self.paint(key, "edge", "border-strong");
        let mut quiet = self.paint("rest.cardFoot", "ink", "muted-foreground");
        if focused {
            edge = look
                .ring("board.base.focus.card", "outline")
                .unwrap_or_else(|| look.color("ring"));
        }
        if carried {
            // dragFade: the card where it was, faded.
            ink = look.faded(&format!("board.base.{key}"), "ink").unwrap_or(ink);
            edge = look.color("border");
            quiet = look.color("faint");
        }
        frame(look, buf, area, "radius-surface", edge, ground, ink);
        // With no color, focus reverses the top edge and selection marks the start edge.
        if look.depth() == crate::look::Depth::None {
            if focused {
                buf.set_style(
                    Rect::new(area.x, area.y, area.width, 1),
                    Style::new().add_modifier(ratatui::style::Modifier::REVERSED),
                );
            }
            if selected {
                for y in area.y + 1..area.bottom().saturating_sub(1) {
                    buf[(area.x, y)].set_symbol(glyphs.focus_mark);
                }
            }
        }
        let x = area.x + 2;
        let right = area.right().saturating_sub(2);
        let inner = right.saturating_sub(x);
        let rows = self.rows_of(card, inner);
        let mut y = area.y + 1 + gap_rows(look, 12.0);
        let on = Style::new().bg(t(ground));
        if rows.head {
            if let Some(code) = &card.code {
                let room = inner.saturating_sub(if card.menu { 4 } else { 0 });
                let c = text::truncate(code, room as usize, glyphs.ellipsis);
                buf.set_string(
                    x,
                    y,
                    c,
                    TextRole::Help
                        .style(look)
                        .fg(t(self.paint("rest.code", "ink", "muted-foreground")))
                        .bg(t(ground)),
                );
            }
            if card.menu {
                let m = Rect::new(right.saturating_sub(3), y, 3, 1);
                let mi = self.paint("rest.menu", "ink", "muted-foreground");
                buf.set_string(m.x + 1, y, glyphs.more, on.fg(t(mi)));
                if self.keyboard && state.focus == Some(BoardFocus::Menu(card.id.clone())) {
                    let ring = on.fg(t(look.color("ring")));
                    buf.set_string(m.x, y, glyphs.ring_start, ring);
                    buf.set_string(m.x + 2, y, glyphs.ring_end, ring);
                }
            }
            y += 1;
        }
        let title_ink = if carried {
            ink
        } else {
            self.paint("rest.cardTitle", "ink", "card-foreground")
        };
        for line in &rows.title {
            buf.set_string(
                x,
                y,
                line,
                TextRole::SectionTitle.style(look).fg(t(title_ink)).bg(t(ground)),
            );
            y += 1;
        }
        if rows.labels {
            let mut lx = x;
            for label in &card.labels {
                let mut chip = Chip::new(look, label.name.clone()).on("card");
                chip = match label.hue {
                    Some(h) => chip.hue(h),
                    None => chip.tone(ChipTone::Neutral),
                };
                let cw = chip.width();
                if lx + cw > right {
                    break;
                }
                chip.render(Rect::new(lx, y, cw, 1), buf);
                lx += cw + 1;
            }
            y += 1;
        }
        if rows.foot {
            let mut fx = x;
            let help = TextRole::Help.style(look).bg(t(ground));
            let piece = |buf: &mut Buffer, g: &str, words: String, ink: Rgba, fx: &mut u16| {
                let s = format!("{g} {words}");
                let w = text::width(&s) as u16;
                if *fx + w <= right {
                    buf.set_string(*fx, y, s, help.fg(t(ink)));
                    *fx += w + 2;
                }
            };
            if let Some(d) = card.due {
                let tone = if carried {
                    quiet
                } else if d < self.today {
                    look.color("critical-ink")
                } else if d == self.today {
                    look.color("warning-ink")
                } else {
                    quiet
                };
                piece(buf, glyphs.clock, BoardWords::due(d), tone, &mut fx);
            }
            if let Some(n) = card.comments {
                piece(buf, glyphs.comment, n.to_string(), quiet, &mut fx);
            }
            if let Some((done, total)) = card.checklist {
                let ink = if done == total && total > 0 && !carried {
                    look.color("good-ink")
                } else {
                    quiet
                };
                piece(buf, glyphs.check, format!("{done}/{total}"), ink, &mut fx);
            }
            if let Some(a) = &card.assignee {
                let w = text::width(a) as u16;
                if fx + w <= right {
                    buf.set_string(right - w, y, a, help.fg(t(quiet)));
                }
            }
        }
    }
}

enum PieceRef {
    Head(usize),
    Grip(usize),
    LaneHead(String),
    Card(String),
    Line,
    Empty(usize),
    Foot(usize),
    None,
}

/// A stateful draw, as the other parts with a state are drawn.
impl ratatui::widgets::StatefulWidget for &Board<'_> {
    type State = BoardState;
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut BoardState) {
        Board::render(self, area, buf, state);
    }
}

/// Where a press landed, for an app that asks before acting.
pub fn hit(layout: &BoardLayout, at: Position) -> Option<BoardFocus> {
    if let Some((id, _)) = layout.menus.iter().find(|(_, r)| r.contains(at)) {
        return Some(BoardFocus::Menu(id.clone()));
    }
    if let Some((id, _)) = layout.toggles.iter().find(|(_, r)| r.contains(at)) {
        return Some(BoardFocus::LaneToggle(id.clone()));
    }
    layout
        .cards
        .iter()
        .find(|(_, r)| r.contains(at))
        .map(|(id, _)| BoardFocus::Card(id.clone()))
}
