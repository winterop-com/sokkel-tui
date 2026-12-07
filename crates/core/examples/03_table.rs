//! 03: the one table. Forty runs: sorting by the heads, selecting, tones, the quiet dash for what
//! is not there, only the rows in view drawn, and cards below 69 columns of its own box (narrow the
//! terminal to see them).
//!
//! Usage: cargo run --example 03_table [-- light]
//! Keys: Up, Down, PgUp, PgDn, Home, End move; Space selects; Up from the first row enters the
//! head row, where Left and Right choose a head and Enter turns its order; Enter on a row picks it.
//! `,` and `.` move the active row a place up and down while the rows are drawn as given (no sort,
//! no search). Tab goes round the stops: the search, the bar's view switch (Table, Grid), its
//! Columns button in the table or its sort menu over cards, the table (Shift+Tab back). On the
//! Columns button Enter opens its menu, where Space shows or hides a column, `,` and `.` move it
//! and Escape goes back to the button; on Sort, Enter opens the sort menu (a column, then the
//! order, Space choosing with the menu open). In the grid Up and Down move a line of cards, Left
//! and Right a card. `e` turns editing on: Left and Right choose a cell, and Enter on a Ran on cell
//! opens its date editor (type a date, or Down for the calendar; Enter saves, Escape drops). `/`
//! also searches the jobs in the bar (Enter or Escape leaves the search); `l` switches between the
//! table and the list variant. The mouse: a press on a row, a card, a box, a head, the search,
//! Clear, Columns, Sort, Table or Grid; a row's grip dragged; the wheel; the pager's arrows at the
//! foot. Ctrl+Q quits.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use sokkel_tui::app;
use sokkel_tui::{
    Align, Cell, CellValue, Column, ColumnWidth, Fact, Key, KeyPress, Look, NoteTone, Pointer, PointerKind, Row,
    RowTone, SortDir, StatusLine, Table, TableEvent, TableHit, TableState, TableVariant,
};

const JOBS: [&str; 5] = [
    "nightly-export",
    "sync-inventory",
    "rebuild-index",
    "send-digest",
    "import-orders",
];
const STATES: [&str; 6] = ["succeeded", "succeeded", "running", "failed", "queued", "cancelled"];
const PEOPLE: [Option<&str>; 5] = [Some("ada"), Some("grace"), Some("linus"), None, Some("margaret")];
const PROJECTS: [&str; 3] = ["harbor", "juniper", "larkspur"];

fn columns() -> Vec<Column> {
    vec![
        Column::new("Job").width(ColumnWidth::Fill(3)).sortable().resizable(),
        Column::new("State").sortable().resizable(),
        Column::new("Started by").sortable().resizable(),
        Column::new("Project").sortable().resizable(),
        Column::new("Started").sortable(),
        Column::new("Ran on").date().sortable(),
        Column::new("Took").align(Align::End).sortable(),
    ]
}

/// A page of forty runs, counted from 1: each page the runs before the last.
fn rows(page: usize) -> Vec<Row> {
    let base = (page - 1) * 40;
    (base..base + 40)
        .map(|i| {
            let state = STATES[(i * 7) % STATES.len()];
            let mins = (i * 13 + 5) % 60;
            let took = (state == "succeeded" || state == "failed").then(|| {
                let secs = 30 + i * 37 % 900;
                Cell::text(format!("{}m {:02}s", secs / 60, secs % 60)).sort_by(secs as f64)
            });
            let tone = if state == "failed" {
                RowTone::Critical
            } else {
                RowTone::Plain
            };
            Row::new([
                Cell::text(JOBS[i % 5]),
                Cell::status(state),
                Cell::maybe(PEOPLE[(i * 3) % 5]),
                Cell::text(PROJECTS[i % 3]),
                Cell::text(format!("{:02}:{:02}", (23 - (i / 4) % 24), mins)),
                Cell::text(format!("2026-11-{:02}", 30 - (i / 6) % 30)),
                took.unwrap_or_else(Cell::missing),
            ])
            .tone(tone)
        })
        .collect()
}

struct App {
    look: Look,
    columns: Vec<Column>,
    rows: Vec<Row>,
    state: TableState,
    area: Rect,
    hover: Option<ratatui::layout::Position>,
    picked: Option<String>,
    query: String,
    searching: bool,
    list: bool,
    /// The cells edit (`e`): Ran on opens its date editor.
    editing: bool,
    all: Vec<Row>,
    /// The page shown, counted from 1, of the 1,200 runs forty a page.
    page: usize,
}

impl App {
    fn table(&self) -> Table<'_> {
        Table::new(&self.look, &self.columns, &self.rows)
            .selectable(true)
            .reorder(self.query.is_empty())
            .grid(true)
            .editing(self.editing)
            .focused(!self.searching)
            .bar(self.query.clone(), "Search the jobs", self.searching)
            .paging(self.page, 30)
            .starting_at(if self.query.is_empty() { (self.page - 1) * 40 } else { 0 })
            .variant(if self.list {
                TableVariant::List
            } else {
                TableVariant::Table
            })
    }

    /// The rows the search leaves; a new search starts the selection over.
    fn narrow(&mut self) {
        let q = self.query.to_lowercase();
        self.rows = self
            .all
            .iter()
            .filter(|r| match &r.cells[0].value {
                CellValue::Text(job) => job.contains(&q),
                _ => true,
            })
            .cloned()
            .collect();
        self.state.selected.clear();
        self.state.active = 0;
    }

    fn picked(&mut self, event: TableEvent) {
        match event {
            TableEvent::Opened(r) => self.picked = Some(format!("Picked run {} ({})", r + 1, JOBS[r % 5])),
            // A date saved: kept in the row, and in the page where nothing narrows it.
            TableEvent::Edited { row, column } => {
                let value = self.state.saved.clone().unwrap_or_default();
                let cell = if value.is_empty() {
                    Cell::missing()
                } else {
                    Cell::text(value.clone())
                };
                self.rows[row].cells[column] = cell.clone();
                if self.query.is_empty() {
                    self.all[row].cells[column] = cell;
                }
                self.picked = Some(format!("Saved {}", if value.is_empty() { "no date" } else { &value }));
            }
            // A row moved: the rows here, and the page they came from.
            TableEvent::Reordered { from, to } => {
                sokkel_tui::move_item(&mut self.rows, from, to);
                sokkel_tui::move_item(&mut self.all, from, to);
            }
            // The pager asks for a page: its forty runs, the search kept.
            TableEvent::Page(p) => {
                self.page = p;
                self.all = rows(p);
                self.narrow();
                self.picked = Some(format!("Page {p}"));
            }
            _ => {}
        }
    }
}

impl app::Program for App {
    fn look(&self) -> &Look {
        &self.look
    }

    fn key(&mut self, key: KeyPress) -> bool {
        if self.searching {
            match key.key {
                Key::Char(c) if !key.ctrl => {
                    self.query.push(c);
                    self.narrow();
                }
                Key::Backspace => {
                    self.query.pop();
                    self.narrow();
                }
                Key::Enter | Key::Escape => self.searching = false,
                // Tab on to the Columns button, Shift+Tab round to the table's stop.
                Key::Tab | Key::BackTab => {
                    self.searching = false;
                    let mut state = std::mem::take(&mut self.state);
                    self.table().enter(&mut state, key.key == Key::Tab);
                    self.state = state;
                }
                _ => {}
            }
            return false;
        }
        match key.key {
            // An open cell takes what is typed.
            _ if self.state.is_editing() => {}
            Key::Char('e') => {
                self.editing = !self.editing;
                return false;
            }
            Key::Char('/') => {
                self.searching = true;
                return false;
            }
            Key::Char('l') => {
                self.list = !self.list;
                return false;
            }
            _ => {}
        }
        // On the rows (not the head row, the Columns button or its menu), Escape quits and Enter
        // picks the active row, where Space selects.
        let on_rows = self.state.head.is_none()
            && self.state.bar_stop.is_none()
            && self.state.menu.is_none()
            && self.state.sort_menu.is_none()
            && !self.state.is_editing();
        if key.is(Key::Escape) && on_rows {
            return true;
        }
        if key.is(Key::Enter) && on_rows && !self.editing {
            let r = self.state.active_row(&self.rows);
            self.picked = r.map(|r| format!("Picked run {} ({})", r + 1, JOBS[r % 5]));
            return false;
        }
        let mut state = std::mem::take(&mut self.state);
        let event = state.handle(&self.table(), key);
        self.state = state;
        // Tab from the table's stop, or Shift+Tab from the Columns button, passes on: round to
        // the search.
        if event == TableEvent::Ignored && matches!(key.key, Key::Tab | Key::BackTab) {
            self.searching = true;
            return false;
        }
        self.picked(event);
        false
    }

    fn pointer(&mut self, p: Pointer) {
        let mut state = std::mem::take(&mut self.state);
        let table = self.table();
        match p.kind {
            PointerKind::Press => {
                let hit = table.hit(self.area, p.at, &state);
                let event = hit.map(|h| table.press(&mut state, h));
                self.searching = hit == Some(TableHit::Search);
                if let Some(event) = event {
                    self.picked(event);
                }
            }
            PointerKind::ScrollUp => {
                table.scroll(&mut state, -3);
            }
            PointerKind::ScrollDown => {
                table.scroll(&mut state, 3);
            }
            PointerKind::Move => self.hover = Some(p.at),
            // A head's edge taken by a press follows a drag and lets go on release.
            // A row's grip taken by a press moves the row as it is dragged.
            PointerKind::Drag | PointerKind::Release => {
                let event = table.drag(self.area, &mut state, p);
                self.picked(event);
            }
            _ => {}
        }
        self.state = state;
    }

    fn draw(&mut self, f: &mut Frame) {
        let look = &self.look;
        let area = f.area();
        f.buffer_mut().set_style(
            area,
            Style::new().bg(look.token("background")).fg(look.token("foreground")),
        );
        let foot_h = StatusLine::height(look);
        self.area = Rect::new(
            area.x + 1,
            area.y,
            area.width.saturating_sub(2),
            area.height.saturating_sub(foot_h),
        );
        let hit = self.hover.and_then(|at| self.table().hit(self.area, at, &self.state));
        let hovered = hit.and_then(|h| match h {
            TableHit::Row(p) | TableHit::Card(p) | TableHit::SelectBox(p) => self.state.row_at(&self.rows, p),
            _ => None,
        });
        // The pointer on a row's grip lights it.
        let grip = hit.and_then(|h| match h {
            TableHit::Grip(p) => Some(p),
            _ => None,
        });
        let mut state = std::mem::take(&mut self.state);
        // The whole set is 1,200 runs, forty of them here; a search counts what it found.
        let total = if self.query.is_empty() { 1200 } else { self.rows.len() };
        let table = self.table().hovered(hovered).grip_hovered(grip).total(total);
        f.render_stateful_widget(&table, self.area, &mut state);
        self.state = state;
        // The cursor in an open cell, where the date is typed.
        if let Some(at) = self.state.cursor_position() {
            f.set_cursor_position(at);
        }

        let sort = match self.state.sort {
            Some((c, d)) => format!(
                "{} {}",
                self.columns[c].header,
                if d == SortDir::Ascending {
                    "ascending"
                } else {
                    "descending"
                }
            ),
            None => "as given".into(),
        };
        // The table's own words first: a row's move, the columns menu's keys.
        let note = self
            .table()
            .tip(&self.state)
            .or_else(|| self.picked.clone())
            .unwrap_or_else(|| "Space selects, Enter picks".into());
        let foot = StatusLine::new(look).note(note, NoteTone::Plain).facts([
            Fact::labeled("sort", sort),
            Fact::labeled("selected", self.state.selected.len().to_string()),
            Fact::labeled("row", (self.state.active + 1).to_string()),
            Fact::labeled("l", if self.list { "list" } else { "table" }),
            Fact::labeled("e", if self.editing { "editing" } else { "off" }),
        ]);
        f.render_widget(
            &foot,
            Rect::new(area.x, area.bottom().saturating_sub(foot_h), area.width, foot_h),
        );
    }
}

fn main() -> std::io::Result<()> {
    let mut app = App {
        look: app::look_from_args("tidevann"),
        columns: columns(),
        rows: rows(1),
        all: rows(1),
        page: 1,
        query: String::new(),
        searching: false,
        list: false,
        editing: false,
        state: TableState::default(),
        area: Rect::default(),
        hover: None,
        picked: None,
    };
    app::run(&mut app)
}
