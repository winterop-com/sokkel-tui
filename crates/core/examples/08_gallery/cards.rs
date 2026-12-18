//! The cards sheet: a table's rows stacked as cards by where each column stands (`stack`): the
//! title's line with its end values (a run's state and how long it took) before the menu, a lead
//! before the title, the names and values of the lines under it, a narrow card whose end values
//! take at most half the line, the grid view and the placeholder cards while loading.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Cell, Column, ColumnWidth, Look, Row, RowAction, RowTone, StackPlace, Table, TableState, TableView, TextRole,
};

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// The runs' columns: the job is the title, its state and how long it took stand at the end of
/// the title's line, and who started it and where it ran are lines of their own.
fn columns() -> Vec<Column> {
    vec![
        Column::new("Job").width(ColumnWidth::Fill(1)),
        Column::new("State").stack(StackPlace::End),
        Column::new("Started by"),
        Column::new("Host"),
        Column::new("Took").stack(StackPlace::End),
    ]
}

/// The same with the run's kind as a lead before the title.
fn led() -> Vec<Column> {
    let mut c = vec![Column::new("Kind").stack(StackPlace::Lead)];
    c.extend(columns());
    c
}

fn rows(kind: bool) -> Vec<Row> {
    let run = |k: &str, job: &str, state: &str, by: Option<&str>, host: &str, took: Option<&str>| {
        let mut cells = Vec::new();
        if kind {
            cells.push(Cell::text(k));
        }
        cells.extend([
            Cell::text(job),
            Cell::status(state),
            Cell::maybe(by),
            Cell::text(host),
            Cell::maybe(took),
        ]);
        Row::new(cells).actions(vec![RowAction::new("Retry"), RowAction::new("Show log")])
    };
    vec![
        run(
            "export",
            "nightly-export",
            "running",
            Some("ada"),
            "worker-1.example.org",
            None,
        ),
        run(
            "sync",
            "sync-inventory",
            "failed",
            Some("grace"),
            "worker-2.example.org",
            Some("2m 41s"),
        )
        .tone(RowTone::Critical),
        run(
            "index",
            "rebuild-index",
            "succeeded",
            Some("linus"),
            "worker-1.example.org",
            Some("14m 02s"),
        ),
        run(
            "export",
            "nightly-export",
            "completed-with-errors",
            Some("margaret"),
            "worker-3.example.org",
            Some("6m 19s"),
        )
        .tone(RowTone::Warning),
    ]
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let w = area.width.saturating_sub(4);
    let mut y = area.y + 1;
    heading(f, look, x0, y, "Stacked cards");
    y += 2;
    let columns = columns();
    let rows = rows(false);

    let place = |f: &mut Frame, name: &str, width: u16, h: u16, table: &Table, state: &mut TableState, y: &mut u16| {
        note(f, look, x0, *y, name);
        let r = Rect::new(x0, *y + 1, width.min(w), h).intersection(area);
        f.render_stateful_widget(table, r, state);
        *y += h + 2;
    };

    // Stacked at the sheet's width: the title, then the state and the time taken at the line's
    // end before the menu; the names a column of their own, the values two columns after it.
    let table = Table::new(look, &columns, &rows[..3])
        .stack_below(Some(w + 1))
        .min_width(w + 1)
        .row_actions(true)
        .focused(true);
    let mut state = TableState::default();
    state.active = 1;
    place(
        f,
        "stacked: the state and time taken at the title line's end, before the menu",
        w,
        27,
        &table,
        &mut state,
        &mut y,
    );

    // A narrow card: the end values take at most half the line, the title giving way.
    let table = Table::new(look, &columns, &rows[3..]).row_actions(true);
    place(
        f,
        "36 columns: the end values at most half the line, the title cut short",
        36,
        11,
        &table,
        &mut TableState::default(),
        &mut y,
    );

    // A lead before the title: the run's kind, as wide as it is.
    let led_columns = led();
    let led_rows = self::rows(true);
    let table = Table::new(look, &led_columns, &led_rows[1..3]).row_actions(true);
    place(
        f,
        "a lead before the title: the run's kind",
        60,
        19,
        &table,
        &mut TableState::default(),
        &mut y,
    );

    // The grid view: each card drawn as a stacked one, its end values on its title's line.
    let table = Table::new(look, &columns, &rows)
        .bar("", "Search runs", false)
        .grid(true)
        .stack_below(None);
    let mut state = TableState::default();
    state.view = TableView::Grid;
    place(
        f,
        "the grid view: each card's title line with its end values",
        w,
        21,
        &table,
        &mut state,
        &mut y,
    );

    // While the first rows load: placeholder cards, a short bar for the end values.
    let empty: Vec<Row> = Vec::new();
    let table = Table::new(look, &columns, &empty).loading(true);
    place(
        f,
        "loading: placeholder cards, a short bar at the title line's end",
        36,
        11,
        &table,
        &mut TableState::default(),
        &mut y,
    );
}
