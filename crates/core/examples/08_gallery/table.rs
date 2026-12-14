//! The table sheet: the one table selecting, sorting by keys, reordering its rows, its columns
//! menu, its view switch and grid with the sort menu, the grid grouped and loading, rows without
//! heads sorted from the bar, a date cell open on its calendar, row actions with their labels shown
//! always and one shut with its reason, loading, empty, failed, and stacked as cards under its bar
//! below its stack width, a card's actions on its title line.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Align, BarStop, Cell, Column, ColumnWidth, DropdownMenu, InlineAction, InlineActions, Key, KeyPress, Look,
    MenuAlign, MenuState, Outcome, PageState, Row, RowAction, RowTone, SortDir, Table, TableState, TableView, TextRole,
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

/// A run's actions: Retry on the row with its label, shut with a reason while the run has not
/// ended; Cancel and Delete in its menu.
fn run_actions(look: &Look, state: &str) -> Vec<RowAction> {
    let g = look.glyphs();
    let ended = !matches!(state, "running" | "queued");
    vec![
        RowAction::new("Retry")
            .icon(g.retry)
            .inline(InlineAction::Label)
            .reason((!ended).then_some("Only a run that has ended can be retried.")),
        RowAction::new("Show log").icon(g.external),
        RowAction::separator(),
        RowAction::new("Delete").icon(g.close).destructive(),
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

    // The view switch in the bar, Grid chosen by the keys, before the Columns button.
    let table = Table::new(look, &columns, &rows[..2])
        .bar("", "Search runs", false)
        .grid(true)
        .focused(true);
    let mut state = TableState::default();
    state.bar_stop = Some(BarStop::GridView);
    let tip = table.tip(&state).unwrap_or_default();
    place(
        f,
        &format!("the view switch, Table shown and Grid's stop chosen (status line: {tip})"),
        7,
        &table,
        &mut state,
        &mut y,
    );

    // The grid view: cards as many a line as are 23 columns wide, the sort menu open over them.
    let table = Table::new(look, &columns, &rows)
        .bar("", "Search runs", false)
        .grid(true)
        .selectable(true)
        .focused(true);
    let mut state = TableState::default();
    state.view = TableView::Grid;
    state.sort = Some((3, SortDir::Descending));
    state.sort_menu = Some(5);
    state.active = 1;
    place(
        f,
        "the grid view, sorted by Took descending, its sort menu open",
        21,
        &table,
        &mut state,
        &mut y,
    );

    // The grid grouped by state: a head across the grid before each group's cards, the active
    // card marked at its title line's start.
    // Four runs running and two failed, so each group fills more than a card.
    let grouped: Vec<Row> = rows
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let mut r = r.clone();
            r.cells[1] = rows[usize::from(k % 3 == 1)].cells[1].clone();
            r
        })
        .collect();
    let table = Table::new(look, &columns, &grouped)
        .bar("", "Search runs", false)
        .grid(true)
        .focused(true);
    let mut state = TableState::default().grouped_by(1);
    state.view = TableView::Grid;
    state.active = 1;
    place(
        f,
        "the grid grouped by state, the second card active",
        26,
        &table,
        &mut state,
        &mut y,
    );

    // The grid while its first rows load: placeholder cards fill the view.
    let empty: Vec<Row> = Vec::new();
    let table = Table::new(look, &columns, &empty)
        .bar("", "Search runs", false)
        .grid(true)
        .loading(true);
    let mut state = TableState::default();
    state.view = TableView::Grid;
    place(f, "the grid loading", 12, &table, &mut state, &mut y);

    // Rows without their heads: the sort menu's button in the bar, chosen by the keys.
    let table = Table::new(look, &columns, &rows[..3])
        .bar("", "Search runs", false)
        .column_heads(false)
        .focused(true);
    let mut state = TableState::default().sorted_by(3, SortDir::Ascending);
    state.bar_stop = Some(BarStop::Sort);
    place(
        f,
        "rows without heads, sorted from the bar's sort button",
        7,
        &table,
        &mut state,
        &mut y,
    );

    // A date cell open in its editor, Down having opened the calendar under it: a popup that runs
    // past the table's frame.
    let dated = [
        Column::new("Job").width(ColumnWidth::Fill(1)),
        Column::new("State"),
        Column::new("Ran on").date(),
    ];
    let ran: Vec<Row> = rows[..3]
        .iter()
        .zip(["2026-11-30", "2026-11-28", "2026-11-27"])
        .map(|(r, d)| Row::new([r.cells[0].clone(), r.cells[1].clone(), Cell::text(d)]))
        .collect();
    let table = Table::new(look, &dated, &ran)
        .editing(true)
        .focused(true)
        .today("2026-12-06");
    let mut state = TableState::default();
    state.cell = 2;
    for k in [Key::Enter, Key::Down, Key::Right] {
        state.handle(&table, KeyPress::new(k));
    }
    let tip = table.tip(&state).unwrap_or_default();
    place(
        f,
        &format!("a date cell open on its calendar, past the frame (the status line: {tip})"),
        7,
        &table,
        &mut state,
        &mut y,
    );
    y += 7;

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

    // Row actions: Retry with its label on every row (inlineActions always), shut with its reason
    // while a run has not ended; the menu of the active row open, the reason under its label.
    let acted: Vec<Row> = self::rows()
        .into_iter()
        .rev()
        .map(|r| {
            let state = r.cells[1].words().to_string();
            r.actions(run_actions(look, &state))
        })
        .collect();
    let table = Table::new(look, &columns, &acted)
        .inline_actions(InlineActions::Always)
        .focused(true)
        .action_hovered(Some((2, Some(0))));
    let mut state = TableState::default();
    state.active = 5;
    let at = Rect::new(x0, y + 1, w, 10).intersection(area);
    place(
        f,
        "row actions: Retry with its label always, shut while a run has not ended; the last row's menu",
        10,
        &table,
        &mut state,
        &mut y,
    );
    if let (Some(row), Some(anchor)) = (state.active_row(&acted), table.actions_area(at, &state, 5)) {
        let menu = DropdownMenu::new(look, table.actions_menu(row)).align(MenuAlign::End);
        let open = MenuState {
            open: true,
            highlight: 2,
            sub: None,
        };
        menu.render(area, anchor, f.buffer_mut(), &open);
        y = menu.areas(area, anchor, &open).0.bottom() + 1;
    }
    if let Some(tip) = table.tip(&state) {
        note(
            f,
            look,
            x0,
            y,
            &format!("the status line, the pointer on send-digest's Retry: {tip}"),
        );
        y += 2;
    }

    let table = Table::new(look, &columns, &empty).loading(true);
    place(f, "loading", 6, &table, &mut TableState::default(), &mut y);
    let table = Table::new(look, &columns, &empty);
    place(f, "empty", 5, &table, &mut TableState::default(), &mut y);
    let failed = PageState::failed(look, Some(Outcome::Unreachable))
        .diagnostic("api.example.org did not answer in 30 seconds.")
        .retry(false);
    let table = Table::new(look, &columns, &empty).failed(failed);
    place(f, "failed", 10, &table, &mut TableState::default(), &mut y);

    // Below its stack width (69 columns of its own box): cards under the bar, its sort menu's
    // button in place of the heads.
    let narrow = 48.min(w);
    note(
        f,
        look,
        x0,
        y,
        "stacked: its own box 48 columns wide, under its bar; each card's actions on its title line",
    );
    let table = Table::new(look, &columns, &acted)
        .inline_actions(InlineActions::Always)
        .bar("", "Search runs", false)
        .grid(true)
        .selectable(true)
        .focused(true);
    let mut state = TableState::default();
    state.sort = Some((0, SortDir::Ascending));
    state.active = 1;
    // Its own rows, the six cards in the frame under the bar: framed, it would stretch to whatever
    // rows the buffer has left.
    let h = area.bottom().saturating_sub(y + 1).min(58);
    f.render_stateful_widget(&table, Rect::new(x0, y + 1, narrow, h).intersection(area), &mut state);
}
