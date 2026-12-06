//! The table sheet: the one table selecting, sorting by keys, reordering its rows, its columns
//! menu, loading, empty, failed, and stacked as cards below its stack width.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Align, Cell, Column, ColumnWidth, Look, Outcome, PageState, Row, RowTone, SortDir, Table, TableState, TextRole,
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

/// What the table says after a row moved, as its `,` or `.` would leave it.
fn table_words_moved(row: &Row) -> String {
    sokkel_tui::TableWords::default().moved(row.cells[0].words(), 2, 6)
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("Job").width(ColumnWidth::Fill(1)).sortable(),
        Column::new("State").sortable(),
        Column::new("Started by").sortable(),
        Column::new("Took").align(Align::End).sortable(),
    ]
}

fn rows() -> Vec<Row> {
    let run = |job: &str, state: &str, by: Option<&str>, took: Option<(&str, f64)>| {
        Row::new([
            Cell::text(job),
            Cell::status(state),
            Cell::maybe(by),
            took.map_or_else(Cell::missing, |(s, v)| Cell::text(s).sort_by(v)),
        ])
    };
    vec![
        run("nightly-export", "running", Some("ada"), None),
        run("sync-inventory", "failed", Some("grace"), Some(("2m 41s", 161.0))).tone(RowTone::Critical),
        run("rebuild-index", "succeeded", Some("linus"), Some(("14m 02s", 842.0))),
        run("send-digest", "queued", None, None),
        run("import-orders", "succeeded", Some("margaret"), Some(("48s", 48.0))),
        run(
            "nightly-export",
            "completed-with-errors",
            Some("ada"),
            Some(("6m 19s", 379.0)),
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
    let w = area.width - 4;
    let mut y = area.y + 1;
    heading(f, look, x0, y, "Table");
    y += 2;
    let columns = columns();
    let rows = rows();

    let place = |f: &mut Frame, name: &str, h: u16, table: &Table, state: &mut TableState, y: &mut u16| {
        note(f, look, x0, *y, name);
        let r = Rect::new(x0, *y + 1, w, h).intersection(area);
        f.render_stateful_widget(table, r, state);
        *y += h + 2;
    };

    // Selecting, the active row marked, sorted by how long the runs took.
    let table = Table::new(look, &columns, &rows).selectable(true).focused(true);
    let mut state = TableState::default().sorted_by(3, SortDir::Descending);
    state.selected.extend([2, 4]);
    state.active = 1;
    place(
        f,
        "selectable, sorted by Took, two selected, the active row marked",
        10,
        &table,
        &mut state,
        &mut y,
    );

    // The head row chosen by keys: Up from the first row.
    let table = Table::new(look, &columns, &rows).focused(true).hovered(Some(4));
    let mut state = TableState::default();
    state.head = Some(2);
    place(
        f,
        "the head row by keys (Started by chosen), a row hovered",
        10,
        &table,
        &mut state,
        &mut y,
    );

    // Grouped by State: each group under a head naming it with its count, sorted within.
    let table = Table::new(look, &columns, &rows).focused(true);
    let mut state = TableState::default().grouped_by(1).sorted_by(3, SortDir::Descending);
    place(
        f,
        "grouped by State, sorted by Took within",
        13,
        &table,
        &mut state,
        &mut y,
    );

    // A row's detail, open under it.
    let detailed: Vec<Row> = self::rows()
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            if i == 1 {
                r.detail([
                    ("Host", "juniper.example.org"),
                    ("Failed at", "fetching the inventory: api.example.org refused the token"),
                ])
            } else if i == 3 {
                r.detail([("Host", "harbor.example.org")])
            } else {
                r
            }
        })
        .collect();
    let table = Table::new(look, &columns, &detailed).focused(true);
    let mut state = TableState::default();
    state.active = 1;
    state.expanded.insert(1);
    place(f, "a row's detail, open under it", 12, &table, &mut state, &mut y);

    // A tree: each job's runs under it, nightly-export open.
    let run = |job: &str, state: &str, by: &str, took: &str| {
        Row::new([Cell::text(job), Cell::status(state), Cell::text(by), Cell::text(took)])
    };
    let tree = vec![
        run("nightly-export", "running", "ada", "—"),
        run("run 412", "running", "ada", "—").child(),
        run("run 411", "succeeded", "ada", "6m 19s").child(),
        run("sync-inventory", "failed", "grace", "2m 41s"),
        run("run 98", "failed", "grace", "2m 41s").child(),
        run("rebuild-index", "succeeded", "linus", "14m 02s"),
    ];
    let table = Table::new(look, &columns, &tree).focused(true);
    let mut state = TableState::default();
    state.expanded.insert(0);
    state.active = 1;
    place(
        f,
        "a tree: each job's runs under it, nightly-export open",
        11,
        &table,
        &mut state,
        &mut y,
    );

    // A table that edits: the active cell in the ring's edges, one open as a field.
    let editable = [
        Column::new("Job").width(ColumnWidth::Fill(1)),
        Column::new("State"),
        Column::new("Started by").editable(),
        Column::new("Took").align(Align::End),
    ];
    let table = Table::new(look, &editable, &rows[..3]).editing(true).focused(true);
    let mut state = TableState::default();
    state.active = 1;
    state.cell = 2;
    state.edit = Some(sokkel_tui::FieldState::new("grace and linus"));
    place(
        f,
        "a cell being edited (Enter saves, Tab moves on, Escape drops it)",
        7,
        &table,
        &mut state,
        &mut y,
    );

    // Rows the reader puts in order: a grip leading each first cell (before a detail's chevron),
    // `,` and `.` moving the active row; the pointer on send-digest's grip.
    let mut moved = rows.clone();
    sokkel_tui::move_item(&mut moved, 0, 1);
    moved[2] = moved[2].clone().detail([("Host", "build-3.example.org")]);
    let table = Table::new(look, &columns, &moved)
        .selectable(true)
        .reorder(true)
        .focused(true)
        .grip_hovered(Some(3));
    let mut state = TableState::default();
    state.active = 1;
    state.said = Some(table_words_moved(&moved[1]));
    let said = table.tip(&state).unwrap_or_default();
    place(
        f,
        &format!("rows that reorder, a grip under the pointer (the status line: {said})"),
        10,
        &table,
        &mut state,
        &mut y,
    );

    // The Columns button with keyboard focus: a Tab stop of its own, its name in the status line.
    let table = Table::new(look, &columns, &rows[..2])
        .bar("", "Search runs", false)
        .focused(true);
    let mut state = TableState::default();
    table.enter(&mut state, true);
    let tip = table.tip(&state).unwrap_or_default();
    place(
        f,
        &format!("the Columns button, Tab's stop before the table's (the status line: {tip})"),
        7,
        &table,
        &mut state,
        &mut y,
    );

    // The columns menu open from the bar: Took moved up, Started by hidden, State not hiding.
    let mut fixed = columns.clone();
    fixed[1] = fixed[1].clone().hideable(false);
    let table = Table::new(look, &fixed, &rows)
        .bar("", "Search runs", false)
        .focused(true);
    let mut state = TableState::default();
    state.columns = vec![0, 1, 3, 2];
    state.hidden.insert(2);
    state.menu = Some(2);
    let tip = table.tip(&state).unwrap_or_default();
    place(
        f,
        &format!("columns menu: Took moved up, Started by hidden, State kept (status line: {tip})"),
        11,
        &table,
        &mut state,
        &mut y,
    );

    // A pager at the foot: the second page of three, the range counted from it.
    let table = Table::new(look, &columns, &rows)
        .paging(2, 3)
        .starting_at(rows.len())
        .total(3 * rows.len());
    place(
        f,
        "paged: the second page of three",
        10,
        &table,
        &mut TableState::default(),
        &mut y,
    );

    let empty: Vec<Row> = Vec::new();
    let table = Table::new(look, &columns, &empty).loading(true);
    place(f, "loading", 6, &table, &mut TableState::default(), &mut y);
    let table = Table::new(look, &columns, &empty);
    place(f, "empty", 5, &table, &mut TableState::default(), &mut y);
    let failed = PageState::failed(look, Some(Outcome::Unreachable))
        .diagnostic("api.example.org did not answer in 30 seconds.")
        .retry(false);
    let table = Table::new(look, &columns, &empty).failed(failed);
    place(f, "failed", 10, &table, &mut TableState::default(), &mut y);

    // Below its stack width (69 columns of its own box): cards.
    let narrow = 48.min(w);
    note(f, look, x0, y, "stacked: its own box 48 columns wide");
    let table = Table::new(look, &columns, &rows).selectable(true).focused(true);
    let mut state = TableState::default();
    state.selected.insert(1);
    let h = area.bottom().saturating_sub(y + 1);
    f.render_stateful_widget(&table, Rect::new(x0, y + 1, narrow, h).intersection(area), &mut state);
}
