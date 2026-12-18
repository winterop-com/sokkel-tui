use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::StatefulWidget;
use sokkel_tui::table::count;
use sokkel_tui::{
    Align, BarStop, Cell, Column, ColumnWidth, Key, Look, Outcome, PageState, Row, RowTone, Scheme, SortDir, Table,
    TableEvent, TableState, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("Job").width(ColumnWidth::Fill(1)).sortable(),
        Column::new("By").sortable(),
        Column::new("Took").align(Align::End).sortable(),
    ]
}

fn rows() -> Vec<Row> {
    vec![
        Row::new([Cell::text("nightly-export"), Cell::text("ada"), Cell::missing()]),
        Row::new([
            Cell::text("sync-inventory"),
            Cell::text("grace"),
            Cell::text("2m 41s").sort_by(161.0),
        ])
        .tone(RowTone::Critical),
        Row::new([
            Cell::text("rebuild-index"),
            Cell::maybe(None::<&str>),
            Cell::text("48s").sort_by(48.0),
        ]),
    ]
}

fn draw(table: &Table, w: u16, h: u16, state: &mut TableState) -> (Buffer, Vec<String>) {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    table.render(buf.area, &mut buf, state);
    let lines = snapshot::text(&buf).lines().map(str::to_string).collect();
    (buf, lines)
}

#[test]
fn a_table_is_its_frame_head_rule_rows_and_range() {
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r);
    let (buf, lines) = draw(&table, 80, 7, &mut TableState::default());
    assert!(lines[0].starts_with('╭'));
    assert!(lines[1].starts_with("│ Job"), "{lines:?}");
    assert!(lines[2].starts_with('├') && lines[2].ends_with('┤'));
    assert!(lines[3].contains("nightly-export"));
    assert!(
        lines[3].trim_end().ends_with("— │"),
        "a missing value is the quiet dash"
    );
    assert!(lines[6].contains("1–3 of 3"));
    // The critical row wears its tone.
    assert_eq!(buf[(5, 4)].bg, look.fill("table.base.toneCritical.row", "ground"));
}

#[test]
fn sorting_keeps_a_missing_value_last_both_ways() {
    let r = rows();
    let up = TableState::default().sorted_by(2, SortDir::Ascending).order(&r);
    let down = TableState::default().sorted_by(2, SortDir::Descending).order(&r);
    assert_eq!(up, vec![2, 1, 0]);
    assert_eq!(down, vec![1, 2, 0]);
    let by_name = TableState::default().sorted_by(0, SortDir::Ascending).order(&r);
    assert_eq!(by_name, vec![0, 2, 1]);
}

#[test]
fn keys_move_the_active_row_and_sort_from_the_head_row() {
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).focused(true);
    let mut s = TableState::default();
    draw(&table, 80, 8, &mut s);
    assert_eq!(s.handle(&table, Key::Down.into()), TableEvent::Moved);
    assert_eq!(s.active, 1);
    s.handle(&table, Key::End.into());
    assert_eq!(s.active, 2);
    s.handle(&table, Key::Down.into());
    assert_eq!(s.active, 2, "stops at the last");
    s.handle(&table, Key::Home.into());
    // Up from the first row enters the head row on the first sortable head.
    s.handle(&table, Key::Up.into());
    assert_eq!(s.head, Some(0));
    s.handle(&table, Key::Right.into());
    s.handle(&table, Key::Right.into());
    s.handle(&table, Key::Right.into());
    assert_eq!(s.head, Some(2), "stops at the last head");
    assert_eq!(s.handle(&table, Key::Enter.into()), TableEvent::Sorted);
    assert_eq!(s.sort, Some((2, SortDir::Ascending)));
    s.handle(&table, Key::Char(' ').into());
    assert_eq!(s.sort, Some((2, SortDir::Descending)));
    s.handle(&table, Key::Enter.into());
    assert_eq!(s.sort, None, "then as given");
    s.handle(&table, Key::Down.into());
    assert_eq!((s.head, s.active), (None, 0));
    // Enter picks the active row.
    assert_eq!(s.handle(&table, Key::Enter.into()), TableEvent::Opened(0));
}

#[test]
fn space_selects_where_the_table_selects() {
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).selectable(true);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 80, 8, &mut s);
    assert!(lines[1].starts_with("│ ▢   Job"), "{lines:?}");
    assert_eq!(s.handle(&table, Key::Char(' ').into()), TableEvent::Selected);
    assert!(s.selected.contains(&0));
    let (_, lines) = draw(&table, 80, 8, &mut s);
    assert!(lines[1].starts_with("│ ⊟"), "some rows selected");
    assert!(lines[3].starts_with("│ ▣"));
}

#[test]
fn only_the_rows_in_view_are_drawn_and_the_active_one_stays_in_it() {
    let look = look();
    let c = columns();
    let r: Vec<Row> = (0..500)
        .map(|i| Row::new([Cell::text(format!("run {i}")), Cell::text("ada"), Cell::missing()]))
        .collect();
    let table = Table::new(&look, &c, &r).total(1200);
    let mut s = TableState::default();
    s.active = 300;
    let (_, lines) = draw(&table, 80, 8, &mut s);
    assert!(lines[6].contains("run 300"), "{lines:?}");
    assert!(lines[7].contains("1–500 of 1,200"));
    assert_eq!(s.offset, 297, "four rows in view, the active one the last");
    s.handle(&table, Key::PageUp.into());
    assert_eq!(s.active, 296, "a view's worth");
}

#[test]
fn its_states_stand_under_the_heads() {
    let look = look();
    let c = columns();
    let none: Vec<Row> = Vec::new();
    let (_, lines) = draw(&Table::new(&look, &c, &none), 60, 6, &mut TableState::default());
    assert!(lines[3].contains("Nothing here."));
    let failed = PageState::failed(&look, Some(Outcome::Status(404)));
    let (_, lines) = draw(
        &Table::new(&look, &c, &none).failed(failed),
        80,
        8,
        &mut TableState::default(),
    );
    assert!(lines[1].contains("Job"));
    assert!(lines.iter().any(|l| l.contains("! Nothing is there")), "{lines:?}");
}

#[test]
fn below_its_stack_width_rows_are_cards() {
    let look = look();
    let (c, r) = (columns(), rows());
    assert!(Table::stacks(68));
    assert!(!Table::stacks(69));
    let table = Table::new(&look, &c, &r);
    let (_, lines) = draw(&table, 40, 14, &mut TableState::default());
    // In the frame, a blank row over the first card, a column in; the range in the foot.
    assert!(lines[0].starts_with('╭') && lines[1].trim_matches(['│', ' ']).is_empty());
    assert!(lines[2].starts_with("│ ╭"), "{lines:?}");
    assert!(lines[4].contains("nightly-export"), "{lines:?}");
    assert!(lines[5].contains("By") && lines[5].contains("ada"));
    assert!(lines[6].contains("Took") && lines[6].contains('—'));
    assert!(lines[13].contains("1–3 of 3"));
}

#[test]
fn counts_are_written_as_sokkel_ui_writes_them() {
    assert_eq!(count(0), "0");
    assert_eq!(count(999), "999");
    assert_eq!(count(1200), "1,200");
    assert_eq!(count(50000), "50,000");
    assert_eq!(count(1234567), "1,234,567");
}

#[test]
fn the_terminal_theme_sets_its_heads_upper_case() {
    let look = Look::new("terminal", Scheme::Dark).unwrap();
    let (c, r) = (columns(), rows());
    let (_, lines) = draw(&Table::new(&look, &c, &r), 80, 7, &mut TableState::default());
    assert!(lines[1].starts_with("│ JOB"), "{lines:?}");
    assert!(lines[0].starts_with('┌'), "square corners: its surface radius is 0");
}

#[test]
fn a_pointer_hits_rows_boxes_and_heads() {
    use ratatui::layout::Position;
    use sokkel_tui::TableHit;
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).selectable(true);
    let area = Rect::new(0, 0, 80, 8);
    let mut s = TableState::default();
    draw(&table, 80, 8, &mut s);
    // The frame's border, the head at row 1, the rule at 2, rows from 3.
    assert_eq!(table.hit(area, Position::new(20, 3), &s), Some(TableHit::Row(0)));
    assert_eq!(table.hit(area, Position::new(2, 4), &s), Some(TableHit::SelectBox(1)));
    assert_eq!(table.hit(area, Position::new(2, 1), &s), Some(TableHit::HeadBox));
    assert_eq!(table.hit(area, Position::new(6, 1), &s), Some(TableHit::Head(0)));
    assert_eq!(table.hit(area, Position::new(20, 2), &s), None, "the rule");
    assert_eq!(table.hit(area, Position::new(20, 6), &s), None, "past the last row");

    assert_eq!(table.press(&mut s, TableHit::Row(2)), TableEvent::Moved);
    assert_eq!(s.active, 2);
    table.press(&mut s, TableHit::SelectBox(1));
    assert!(s.selected.contains(&1));
    table.press(&mut s, TableHit::HeadBox);
    assert_eq!(s.selected.len(), 3, "every row");
    table.press(&mut s, TableHit::HeadBox);
    assert!(s.selected.is_empty(), "then none");
    table.press(&mut s, TableHit::Head(0));
    assert_eq!(s.sort, Some((0, SortDir::Ascending)));
    table.scroll(&mut s, 5);
    assert_eq!(s.active, 2, "the wheel stops at the last row");

    // A table that does not select picks the row pressed.
    let plain = Table::new(&look, &c, &r);
    let mut s = TableState::default();
    assert_eq!(plain.press(&mut s, TableHit::Row(1)), TableEvent::Opened(1));
}

#[test]
fn the_bar_holds_the_search_and_the_count_then_the_selection() {
    use ratatui::layout::Position;
    use sokkel_tui::TableHit;
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).selectable(true).bar("", "Search runs", false);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 80, 9, &mut s);
    assert!(lines[1].contains("⌕ Search runs"), "{lines:?}");
    let columns_glyph = look.glyphs().columns;
    assert!(
        lines[1].trim_end().ends_with(&format!("3 rows  {columns_glyph}  │")),
        "the Columns button its icon alone, three columns: {lines:?}"
    );
    assert!(lines[2].contains("Job"), "the head under the bar");
    let area = Rect::new(0, 0, 80, 9);
    assert_eq!(table.hit(area, Position::new(5, 1), &s), Some(TableHit::Search));
    assert_eq!(
        table.hit(area, Position::new(20, 4), &s),
        Some(TableHit::Row(0)),
        "rows a row lower"
    );
    s.selected.insert(1);
    let (_, lines) = draw(&table, 80, 9, &mut s);
    assert!(
        lines[1].contains("1 selected") && lines[1].contains("Clear"),
        "{lines:?}"
    );
    assert_eq!(table.hit(area, Position::new(74, 1), &s), Some(TableHit::Clear));
    table.press(&mut s, TableHit::Clear);
    assert!(s.selected.is_empty());
}

#[test]
fn a_list_pads_wider_and_stacks_when_its_heads_no_longer_fit() {
    use sokkel_tui::TableVariant;
    let look = look();
    let (c, r) = (columns(), rows());
    let list = Table::new(&look, &c, &r).variant(TableVariant::List);
    let (_, lines) = draw(&list, 60, 7, &mut TableState::default());
    assert!(
        lines[1].starts_with("│  Job"),
        "two columns of padding at regular: {lines:?}"
    );
    assert!(!list.stacked(60) && list.stacked(14));
    let compact = look.clone().with_density(sokkel_tui::Density::Compact);
    let list = Table::new(&compact, &c, &r).variant(TableVariant::List);
    let (_, lines) = draw(&list, 60, 7, &mut TableState::default());
    assert!(lines[1].starts_with("│ Job"), "one at compact");
}

#[test]
fn unframed_it_draws_no_box_and_its_rule_runs_across() {
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).framed(false);
    // 80 columns: a table stacks below 69, whatever its frame.
    let (_, lines) = draw(&table, 80, 6, &mut TableState::default());
    assert!(lines[0].starts_with(" Job"), "{lines:?}");
    assert!(lines[1].starts_with('─') && lines[1].ends_with('─'));
    assert!(lines[2].contains("nightly-export"));
}

#[test]
fn a_toned_state_says_its_own_word_in_its_tones_colors() {
    use sokkel_tui::StatusTone;
    let look = look();
    let c = vec![Column::new("Host"), Column::new("State")];
    let r = vec![Row::new([
        Cell::text("juniper.example.org"),
        Cell::toned("fail", StatusTone::Critical),
    ])];
    let table = Table::new(&look, &c, &r);
    let (buf, lines) = draw(&table, 80, 6, &mut TableState::default());
    let y = lines.iter().position(|l| l.contains("fail")).unwrap() as u16;
    let line = &lines[y as usize];
    let x = line[..line.find("fail").unwrap()].chars().count() as u16;
    assert_eq!(buf[(x, y)].fg, look.token("critical-ink"));
    assert!(
        StatusTone::Critical.rank() > StatusTone::Warning.rank()
            && StatusTone::Warning.rank() > StatusTone::Good.rank()
    );
}

#[test]
fn grouped_rows_stand_under_their_groups_heads() {
    use ratatui::layout::Position;
    use sokkel_tui::TableHit;
    let look = look();
    let c = vec![Column::new("Job"), Column::new("Project")];
    let row = |job: &str, project: &str| Row::new([Cell::text(job), Cell::text(project)]);
    let r = vec![
        row("nightly-export", "harbor"),
        row("sync-inventory", "juniper"),
        row("send-digest", "harbor"),
    ];
    let table = Table::new(&look, &c, &r);
    let mut state = TableState::default().grouped_by(1);
    let (_, lines) = draw(&table, 80, 10, &mut state);
    let at = |w: &str| lines.iter().position(|l| l.contains(w)).unwrap();
    assert!(
        at("harbor 2") < at("nightly-export") && at("send-digest") < at("juniper 1"),
        "{lines:?}"
    );
    assert!(at("juniper 1") < at("sync-inventory"));
    // A press on a group's head is no row; one on a row is its place in the drawn order.
    let area = Rect::new(0, 0, 80, 10);
    assert_eq!(table.hit(area, Position::new(5, at("harbor 2") as u16), &state), None);
    assert_eq!(
        table.hit(area, Position::new(5, at("send-digest") as u16), &state),
        Some(TableHit::Row(1))
    );
    assert_eq!(state.row_at(&r, 1), Some(2), "send-digest, second in harbor");
}

#[test]
fn a_rows_menu_button_asks_for_its_actions() {
    use ratatui::layout::Position;
    use sokkel_tui::{TableEvent, TableHit};
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).row_actions(true).focused(true);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 80, 9, &mut s);
    let area = Rect::new(0, 0, 80, 9);
    let at = table.actions_area(area, &s, 1).expect("in view");
    assert!(lines[at.y as usize].contains('…'), "{lines:?}");
    let hit = table.hit(area, Position::new(at.x + 1, at.y), &s);
    assert_eq!(hit, Some(TableHit::Actions(1)));
    assert_eq!(
        table.press(&mut s, hit.unwrap()),
        TableEvent::Actions(s.row_at(&r, 1).unwrap())
    );
    assert_eq!(s.active, 1);
}

#[test]
fn the_pager_asks_for_the_pages_beside_this_one() {
    use ratatui::layout::Position;
    use sokkel_tui::{TableEvent, TableHit};
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r)
        .paging(2, 3)
        .starting_at(r.len())
        .total(3 * r.len());
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 80, 10, &mut s);
    let foot = lines.last().unwrap();
    assert!(foot.contains("Page 2 of 3"), "{foot}");
    let n = r.len();
    assert!(foot.contains(&format!("{}–{} of {}", n + 1, 2 * n, 3 * n)), "{foot}");
    let area = Rect::new(0, 0, 80, 10);
    let x = |g: char| foot.chars().position(|c| c == g).unwrap() as u16;
    let prev = table.hit(area, Position::new(x('‹'), 9), &s);
    assert_eq!(prev, Some(TableHit::PagePrev));
    assert_eq!(table.press(&mut s, prev.unwrap()), TableEvent::Page(1));
    let next = table.hit(area, Position::new(x('›'), 9), &s).unwrap();
    assert_eq!(table.press(&mut s, next), TableEvent::Page(3));
    // On the last page the next arrow asks for nothing.
    let last = Table::new(&look, &c, &r).paging(3, 3);
    assert_eq!(last.press(&mut s, TableHit::PageNext), TableEvent::Ignored);
}

#[test]
fn a_rows_detail_opens_under_it() {
    use ratatui::layout::Position;
    use sokkel_tui::{Key, KeyPress, TableEvent, TableHit};
    let look = look();
    let c = vec![Column::new("Job"), Column::new("Project")];
    let r = vec![
        Row::new([Cell::text("nightly-export"), Cell::text("harbor")]).detail([("Host", "harbor.example.org")]),
        Row::new([Cell::text("send-digest"), Cell::text("juniper")]),
    ];
    let table = Table::new(&look, &c, &r).focused(true);
    let mut s = TableState::default();
    assert_eq!(s.handle(&table, KeyPress::new(Key::Right)), TableEvent::Detail(0, true));
    let (_, lines) = draw(&table, 80, 9, &mut s);
    let at = |w: &str| lines.iter().position(|l| l.contains(w)).unwrap();
    assert_eq!(at("harbor.example.org"), at("nightly-export") + 1, "{lines:?}");
    assert_eq!(at("send-digest"), at("harbor.example.org") + 1);
    // A press on the detail is no row; Left closes it.
    let area = Rect::new(0, 0, 80, 9);
    assert_eq!(
        table.hit(area, Position::new(4, at("harbor.example.org") as u16), &s),
        None
    );
    assert_eq!(s.handle(&table, KeyPress::new(Key::Left)), TableEvent::Detail(0, false));
    // A press on the row opens it again.
    let hit = table
        .hit(area, Position::new(4, at("nightly-export") as u16), &s)
        .unwrap();
    assert_eq!(hit, TableHit::Row(0));
    assert_eq!(table.press(&mut s, hit), TableEvent::Detail(0, true));
}

#[test]
fn a_trees_children_show_under_an_open_parent_and_keys_pass_closed_ones() {
    use sokkel_tui::{Key, KeyPress, TableEvent};
    let look = look();
    let c = vec![Column::new("Job").sortable(), Column::new("State")];
    let row = |job: &str, state: &str| Row::new([Cell::text(job), Cell::status(state)]);
    let r = vec![
        row("sync-inventory", "failed"),
        row("run 98", "failed").child(),
        row("nightly-export", "running"),
        row("run 412", "running").child(),
    ];
    let table = Table::new(&look, &c, &r).focused(true);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 80, 10, &mut s);
    assert!(
        !lines.iter().any(|l| l.contains("run 98")),
        "closed, its children hide: {lines:?}"
    );
    // Down passes the closed parent's child.
    s.handle(&table, KeyPress::new(Key::Down));
    assert_eq!(s.active_row(&r), Some(2));
    // Right opens it; Down goes into its child; Left goes back to the parent.
    assert_eq!(s.handle(&table, KeyPress::new(Key::Right)), TableEvent::Detail(2, true));
    s.handle(&table, KeyPress::new(Key::Down));
    assert_eq!(s.active_row(&r), Some(3));
    let (_, lines) = draw(&table, 80, 10, &mut s);
    let at = |w: &str| lines.iter().position(|l| l.contains(w)).unwrap();
    assert_eq!(at("run 412"), at("nightly-export") + 1);
    assert!(lines[at("run 412")].contains("    run 412"), "set in under its parent");
    assert_eq!(s.handle(&table, KeyPress::new(Key::Left)), TableEvent::Moved);
    assert_eq!(s.active_row(&r), Some(2));
    // Sorted, the children stay with their parent.
    s.sort = Some((0, sokkel_tui::SortDir::Ascending));
    assert_eq!(s.order(&r), vec![2, 3, 0, 1]);
}

#[test]
fn an_editable_cell_opens_saves_and_moves_on() {
    use sokkel_tui::{Key, KeyPress, TableEvent};
    let look = look();
    let c = vec![
        Column::new("Job"),
        Column::new("Schedule").editable(),
        Column::new("Note").editable(),
    ];
    let row = |job: &str, s: &str| Row::new([Cell::text(job), Cell::text(s), Cell::missing()]);
    let r = vec![row("sync-inventory", "every hour"), row("send-digest", "every morning")];
    let table = Table::new(&look, &c, &r).editing(true).focused(true);
    let mut s = TableState::default();
    let key = |k| KeyPress::new(k);
    // The Job column does not edit: a typed character is left to the rows.
    s.handle(&table, key(Key::Char('x')));
    assert!(s.edit.is_none());
    s.handle(&table, key(Key::Right));
    assert_eq!(s.cell, 1);
    // Enter opens it holding its value; typing goes to it; Enter saves and moves down.
    s.handle(&table, key(Key::Enter));
    assert_eq!(s.edit.as_ref().unwrap().value(), "every hour");
    s.handle(&table, key(Key::Char('!')));
    let (_, lines) = draw(&table, 80, 8, &mut s);
    assert!(lines.iter().any(|l| l.contains("every hour!")), "{lines:?}");
    assert!(s.cursor_position().is_some(), "the cursor in the cell");
    assert_eq!(
        s.handle(&table, key(Key::Enter)),
        TableEvent::Edited { row: 0, column: 1 }
    );
    assert_eq!(s.saved.as_deref(), Some("every hour!"));
    assert_eq!(s.active_row(&r), Some(1), "down a row");
    // A typed character starts afresh; Tab saves and moves on; Escape drops an edit.
    s.handle(&table, key(Key::Char('w')));
    assert_eq!(s.edit.as_ref().unwrap().value(), "w");
    assert_eq!(
        s.handle(&table, key(Key::Tab)),
        TableEvent::Edited { row: 1, column: 1 }
    );
    assert_eq!(s.cell, 2);
    s.handle(&table, key(Key::Char('z')));
    s.handle(&table, key(Key::Escape));
    assert!(s.edit.is_none());
}

#[test]
fn a_resizable_columns_edge_follows_a_drag_and_the_keys() {
    use ratatui::layout::Position;
    use sokkel_tui::{Key, KeyPress, Pointer, PointerKind, TableHit};
    let look = look();
    let c = vec![
        Column::new("Job").width(ColumnWidth::Fill(1)).resizable().sortable(),
        Column::new("State").sortable(),
    ];
    let r = vec![Row::new([Cell::text("nightly-export"), Cell::status("running")])];
    let table = Table::new(&look, &c, &r).focused(true);
    let mut s = TableState::default();
    let area = Rect::new(0, 0, 80, 6);
    let (_, lines) = draw(&table, 80, 6, &mut s);
    let head_y = lines.iter().position(|l| l.contains("Job")).unwrap() as u16;
    let state_x = lines[head_y as usize].find("State").unwrap() as u16;
    // The gap before State is Job's edge.
    let edge = (0..state_x)
        .rev()
        .find(|&x| table.hit(area, Position::new(x, head_y), &s) == Some(TableHit::Edge(0)))
        .expect("an edge before State");
    assert!(state_x - edge <= 3, "right before State");
    let hit = table.hit(area, Position::new(edge, head_y), &s);
    assert_eq!(hit, Some(TableHit::Edge(0)));
    table.press(&mut s, hit.unwrap());
    let at = |kind, x| Pointer::new(kind, Position::new(x, head_y));
    table.drag(area, &mut s, at(PointerKind::Drag, 30));
    let w = s.sizes[&0];
    let (_, lines) = draw(&table, 80, 6, &mut s);
    assert!(
        lines[head_y as usize].find("State").unwrap() < state_x as usize,
        "narrower: {lines:?}"
    );
    table.drag(area, &mut s, at(PointerKind::Release, 30));
    assert_eq!(s.resizing, None);
    // A drag after the release moves nothing.
    table.drag(area, &mut s, at(PointerKind::Drag, 60));
    assert_eq!(s.sizes[&0], w);
    // With its head chosen: > widens it 2, = puts it back.
    s.head = Some(0);
    s.handle(&table, KeyPress::new(Key::Char('>')));
    assert_eq!(s.sizes[&0], w + 2);
    s.handle(&table, KeyPress::new(Key::Char('=')));
    assert!(!s.sizes.contains_key(&0));
}

#[test]
fn a_head_wider_than_its_column_wraps_between_its_words() {
    use ratatui::layout::Position;
    use sokkel_tui::TableHit;
    let look = look();
    let c = vec![
        Column::new("Job"),
        Column::new("Times started this week"),
        Column::new("Runs failed this week"),
        Column::new("Hosts used this week"),
    ];
    let r = vec![Row::new([
        Cell::text("nightly-export"),
        Cell::text("4"),
        Cell::text("1"),
        Cell::text("2"),
    ])];
    let table = Table::new(&look, &c, &r);
    // With room, each head stands whole on one row.
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 100, 8, &mut s);
    let head = lines.iter().position(|l| l.contains("Job")).unwrap();
    assert!(lines[head].contains("Times started this week"), "{lines:?}");
    // Short of room, the long heads give way, never past their longest word, and wrap onto two
    // lines; the rows move a row lower.
    let w = table.widths(70);
    assert!(w[1] < 23 && w[1] >= "started".len() as u16, "{w:?}");
    let (_, lines) = draw(&table, 72, 8, &mut s);
    let head = lines.iter().position(|l| l.contains("Job")).unwrap();
    assert!(
        lines[head].contains("Times") && lines[head + 1].contains("this"),
        "{lines:?}"
    );
    assert!(
        lines[head + 3].contains("nightly-export"),
        "the rule under both lines, then the rows"
    );
    // A press on either line is the head's.
    let x = lines[head + 1].find("this").unwrap() as u16;
    let area = Rect::new(0, 0, 72, 8);
    assert!(matches!(
        table.hit(area, Position::new(x, head as u16 + 1), &s),
        Some(TableHit::Head(_))
    ));
}

#[test]
fn a_table_stacks_by_its_own_stack_below_and_its_columns_least_width() {
    let look = look();
    let columns = [Column::new("Job"), Column::new("State"), Column::new("Host")];
    let rows: Vec<Row> = Vec::new();
    let table = || Table::new(&look, &columns, &rows);
    // At its defaults (576 px and 48rem) it stacks below 69 columns, as sokkel-ui's does.
    assert!(table().stacked(55));
    assert!(!table().stacked(69));
    // Its columns' own width as its least: it stays a table while they fit.
    let least = table().least_width();
    assert!(least < 55, "{least}");
    assert!(!table().min_width(0).stacked(55));
    assert!(table().min_width(0).stacked(least - 1));
    // Its own stackBelow, and none at all.
    assert!(!table().stack_below(Some(48)).stacked(55));
    assert!(table().stack_below(Some(48)).stacked(47));
    assert!(!table().stack_below(None).stacked(10));
}

#[test]
fn rows_reorder_on_comma_and_period_while_drawn_as_given() {
    use sokkel_tui::{KeyPress, move_item};
    let look = look();
    let c = columns();
    let mut r = rows();
    let key = |k| KeyPress::new(k);
    let mut s = TableState::default();
    s.selected.insert(0);
    // `.` moves the active row a place down: the app applies it, and the selection follows.
    let ev = s.handle(&Table::new(&look, &c, &r).reorder(true), key(Key::Char('.')));
    assert_eq!(ev, TableEvent::Reordered { from: 0, to: 1 });
    if let TableEvent::Reordered { from, to } = ev {
        move_item(&mut r, from, to);
    }
    assert_eq!(r[1].cells[0].words(), "nightly-export");
    assert_eq!(s.active, 1, "the active row goes with it");
    assert!(
        s.selected.contains(&1) && !s.selected.contains(&0),
        "the selection follows"
    );
    let table = Table::new(&look, &c, &r).reorder(true).focused(true);
    assert_eq!(table.tip(&s).as_deref(), Some("nightly-export moved to 2 of 3"));
    // Its grip before its first cell.
    let (_, lines) = draw(&table, 80, 8, &mut s);
    let grip = look.glyphs().grip;
    assert!(lines[4].contains(&format!("{grip} nightly-export")), "{lines:?}");
    // `,` moves it back up; at the top it stays, the key taken.
    assert_eq!(
        s.handle(&table, key(Key::Char(','))),
        TableEvent::Reordered { from: 1, to: 0 }
    );
    move_item(&mut r, 1, 0);
    let table = Table::new(&look, &c, &r).reorder(true);
    assert_eq!(s.handle(&table, key(Key::Char(','))), TableEvent::Moved);
    assert!(table.tip(&s).is_none(), "said until the next key");
    // Sorted, the rows are not drawn as given: no move.
    s.sort = Some((0, SortDir::Ascending));
    assert_eq!(s.handle(&table, key(Key::Char('.'))), TableEvent::Ignored);
    // Without onReorder, neither key moves.
    s.sort = None;
    assert_eq!(
        s.handle(&Table::new(&look, &c, &r), key(Key::Char('.'))),
        TableEvent::Ignored
    );
}

#[test]
fn a_rows_grip_takes_a_press_and_a_drag() {
    use ratatui::layout::Position;
    use sokkel_tui::{Pointer, PointerKind, TableHit};
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).reorder(true);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 80, 8, &mut s);
    let grip = look.glyphs().grip;
    assert!(lines[3].starts_with(&format!("│ {grip} nightly-export")), "{lines:?}");
    let area = Rect::new(0, 0, 80, 8);
    assert_eq!(table.hit(area, Position::new(2, 3), &s), Some(TableHit::Grip(0)));
    table.press(&mut s, TableHit::Grip(0));
    assert_eq!(s.lifted, Some(0));
    let ev = table.drag(area, &mut s, Pointer::new(PointerKind::Drag, Position::new(2, 5)));
    assert_eq!(ev, TableEvent::Reordered { from: 0, to: 2 });
    assert_eq!(s.lifted, Some(2));
    table.drag(area, &mut s, Pointer::new(PointerKind::Release, Position::new(2, 5)));
    assert_eq!(s.lifted, None);
}

#[test]
fn in_a_table_that_edits_comma_and_period_move_and_f2_opens() {
    use sokkel_tui::KeyPress;
    let look = look();
    let c = vec![Column::new("Job"), Column::new("Every").editable()];
    let r = vec![
        Row::new([Cell::text("nightly-export"), Cell::text("every hour")]),
        Row::new([Cell::text("send-digest"), Cell::text("daily")]),
    ];
    let key = |k| KeyPress::new(k);
    let mut s = TableState::default();
    let table = Table::new(&look, &c, &r).editing(true).reorder(true).focused(true);
    s.handle(&table, key(Key::Right));
    assert_eq!(
        s.handle(&table, key(Key::Char('.'))),
        TableEvent::Reordered { from: 0, to: 1 }
    );
    assert!(s.edit.is_none(), "the move's key opens no editor");
    s.handle(&table, key(Key::F(2)));
    assert_eq!(
        s.edit.as_ref().map(|f| f.value().to_string()).as_deref(),
        Some("daily"),
        "F2 opens it holding its value"
    );
    // Open, `,` is typed into it.
    s.handle(&table, key(Key::Char(',')));
    assert_eq!(s.edit.as_ref().unwrap().value(), "daily,");
    s.handle(&table, key(Key::Escape));
    // Any other character opens it afresh.
    s.handle(&table, key(Key::Char('w')));
    assert_eq!(s.edit.as_ref().unwrap().value(), "w");
    s.handle(&table, key(Key::Escape));
    // Without onReorder, `,` is a typed character like any other.
    let plain = Table::new(&look, &c, &r).editing(true).focused(true);
    s.handle(&plain, key(Key::Char(',')));
    assert_eq!(s.edit.as_ref().unwrap().value(), ",");
}

#[test]
fn the_columns_menu_hides_and_moves_columns() {
    use ratatui::layout::Position;
    use sokkel_tui::{KeyPress, TableHit};
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).bar("", "Search runs", false).focused(true);
    let key = |k| KeyPress::new(k);
    let mut s = TableState::default();
    draw(&table, 80, 12, &mut s);
    // Up into the head row; Up again does not reach the Columns button.
    s.handle(&table, key(Key::Up));
    assert!(s.head.is_some());
    assert_eq!(s.handle(&table, key(Key::Up)), TableEvent::Ignored);
    assert!(s.bar_stop.is_none() && s.head.is_some());
    // Shift+Tab from the table's stop goes back to the button, its own stop; Tab on to the
    // table, and Tab from the table passes on.
    assert_eq!(s.handle(&table, key(Key::BackTab)), TableEvent::Moved);
    assert!(s.bar_stop == Some(BarStop::Columns) && s.head.is_none());
    assert_eq!(table.tip(&s).as_deref(), Some("Columns"), "its name on focus");
    assert_eq!(
        s.handle(&table, key(Key::BackTab)),
        TableEvent::Ignored,
        "passes on before it"
    );
    assert_eq!(s.handle(&table, key(Key::Tab)), TableEvent::Moved);
    assert!(s.bar_stop.is_none());
    assert_eq!(s.handle(&table, key(Key::Tab)), TableEvent::Ignored);
    // Focus arriving by Tab lands on the button, by Shift+Tab on the table's stop.
    table.enter(&mut s, false);
    assert!(s.bar_stop.is_none());
    table.enter(&mut s, true);
    assert!(s.bar_stop == Some(BarStop::Columns));
    assert_eq!(
        s.handle(&table, key(Key::Down)),
        TableEvent::Ignored,
        "Down does not leave it"
    );
    assert_eq!(s.handle(&table, key(Key::Enter)), TableEvent::Columns);
    assert_eq!(s.menu, Some(1));
    let (_, lines) = draw(&table, 80, 12, &mut s);
    let text = lines.join("\n");
    assert!(
        text.contains("Columns") && text.contains("By") && text.contains("Took"),
        "{lines:?}"
    );
    assert_eq!(
        table.tip(&s).as_deref(),
        Some(&*format!("Move By up (,) {} Move By down (.)", look.glyphs().separator))
    );
    // `.` moves By after Took; the head follows.
    assert_eq!(s.handle(&table, key(Key::Char('.'))), TableEvent::Columns);
    assert_eq!(s.columns, vec![0, 2, 1]);
    assert_eq!(s.menu, Some(2), "the highlight follows it");
    // Space hides it.
    s.handle(&table, key(Key::Char(' ')));
    assert!(s.hidden.contains(&1));
    s.handle(&table, key(Key::Escape));
    assert!(
        s.menu.is_none() && s.bar_stop == Some(BarStop::Columns),
        "Escape back onto the button"
    );
    s.handle(&table, key(Key::Tab));
    let (_, lines) = draw(&table, 80, 12, &mut s);
    assert!(
        lines[2].contains("Job") && lines[2].contains("Took") && !lines[2].contains("By"),
        "{lines:?}"
    );
    // A press on the button opens it; on a row's up chevron moves that column.
    let area = Rect::new(0, 0, 80, 12);
    let b = (0..80).find(|&x| table.hit(area, Position::new(x, 1), &s) == Some(TableHit::Columns));
    assert!(b.is_some(), "the button at the bar's end");
    table.press(&mut s, TableHit::Columns);
    assert_eq!(table.press(&mut s, TableHit::ColumnUp(1)), TableEvent::Columns);
    assert_eq!(s.columns, vec![0, 1, 2]);
    table.press(&mut s, TableHit::Menu(Some(1)));
    assert!(!s.hidden.contains(&1), "a press on its row shows it again");
    // A column that does not hide stays checked.
    let fixed = vec![
        Column::new("Job"),
        Column::new("By").hideable(false),
        Column::new("Took"),
    ];
    let t2 = Table::new(&look, &fixed, &r)
        .bar("", "Search runs", false)
        .focused(true);
    table.press(&mut s, TableHit::Row(0));
    assert!(s.menu.is_none(), "a press elsewhere closes the menu");
    assert_eq!(t2.press(&mut s, TableHit::Menu(Some(1))), TableEvent::Ignored);
    // By the keys: its row is ticked, in muted-foreground, and Space or Enter leaves it shown;
    // `,` and `.` still move it.
    s.menu = Some(1);
    let (buf, lines) = draw(&t2, 80, 12, &mut s);
    let check = look.glyphs().check;
    let y = lines
        .iter()
        .position(|l| l.contains(&format!("{check} By")))
        .expect("By ticked");
    let x = lines[y].chars().position(|ch| ch.to_string() == check).unwrap() as u16;
    assert_eq!(buf[(x, y as u16)].fg, look.token("muted-foreground"), "{lines:?}");
    assert_eq!(s.handle(&t2, key(Key::Char(' '))), TableEvent::Ignored);
    assert_eq!(s.handle(&t2, key(Key::Enter)), TableEvent::Ignored);
    assert!(!s.hidden.contains(&1));
    assert_eq!(s.handle(&t2, key(Key::Char('.'))), TableEvent::Columns);
    assert_eq!(s.columns, vec![0, 2, 1]);
}

#[test]
fn a_grip_leads_before_a_details_chevron_and_a_cards_box_and_lights_on_hover() {
    use sokkel_tui::TableHit;
    let look = look();
    let c = columns();
    let mut r = rows();
    r[0] = r[0].clone().detail([("Host", "build-3.example.org")]);
    let grip = look.glyphs().grip;
    let chevron = look.glyphs().chevron;
    let table = Table::new(&look, &c, &r).selectable(true).reorder(true);
    let mut s = TableState::default();
    let (buf, lines) = draw(&table, 80, 8, &mut s);
    let off = look.glyphs().checkbox_off;
    assert!(
        lines[3].starts_with(&format!("│ {off}   {grip} {chevron} nightly-export")),
        "box, grip, chevron: {lines:?}"
    );
    let gx = lines[3].chars().position(|ch| ch.to_string() == grip).unwrap() as u16;
    assert_eq!(buf[(gx, 3)].fg, look.token("muted-foreground"), "quiet at rest");
    let area = Rect::new(0, 0, 80, 8);
    assert_eq!(
        table.hit(area, ratatui::layout::Position::new(gx, 3), &s),
        Some(TableHit::Grip(0))
    );
    // Under the pointer: foreground on the hover ground; so while a press holds it.
    let lit = Table::new(&look, &c, &r)
        .selectable(true)
        .reorder(true)
        .grip_hovered(Some(0));
    let (buf, _) = draw(&lit, 80, 8, &mut s);
    assert_eq!(buf[(gx, 3)].fg, look.token("foreground"));
    let hover = look.paint("table.base.hover.row", "ground").map(|g| look.terminal(g));
    if let Some(hover) = hover {
        assert_eq!(buf[(gx, 3)].bg, hover, "the row on the hover ground");
    }
    s.lifted = Some(0);
    let (buf, _) = draw(&table, 80, 8, &mut s);
    assert_eq!(buf[(gx, 3)].fg, look.token("foreground"), "held, not ring");
    s.lifted = None;
    // A card: the grip leads its title line, before the box.
    let (_, lines) = draw(&table, 40, 12, &mut s);
    let title = lines.iter().find(|l| l.contains("nightly-export")).unwrap();
    assert!(title.contains(&format!("{grip} {off}   nightly-export")), "{lines:?}");
    assert!(
        !lines[0..2].iter().any(|l| l.contains(look.glyphs().columns)),
        "no Columns button over cards"
    );
    let card = Rect::new(0, 0, 40, 12);
    let y = lines.iter().position(|l| l.contains("nightly-export")).unwrap() as u16;
    let at = |x| table.hit(card, ratatui::layout::Position::new(x, y), &s);
    assert_eq!(at(4), Some(TableHit::Grip(0)));
    assert_eq!(at(6), Some(TableHit::SelectBox(0)));
}

fn many() -> Vec<Row> {
    let jobs = [
        "nightly-export",
        "sync-inventory",
        "rebuild-index",
        "send-digest",
        "import-orders",
    ];
    let people = ["ada", "grace", "linus", "margaret"];
    (0..8)
        .map(|i| {
            Row::new([
                Cell::text(jobs[i % 5]),
                Cell::text(people[i % 4]),
                Cell::text(format!("{i}m")).sort_by(i as f64),
            ])
        })
        .collect()
}

#[test]
fn the_grid_view_lays_cards_in_lines_under_the_bar_with_its_sort_and_switch() {
    use sokkel_tui::{KeyPress, TableView};
    let look = look();
    let (c, r) = (columns(), many());
    let table = Table::new(&look, &c, &r)
        .bar("", "Search runs", false)
        .grid(true)
        .focused(true);
    let key = |k| KeyPress::new(k);
    let mut s = TableState::default();
    // The table view: the switch's Table and Grid before the Columns button, all three stops.
    let (_, lines) = draw(&table, 120, 30, &mut s);
    let glyphs = look.glyphs();
    assert!(
        lines[1].contains(&format!(" {}   {} ", glyphs.table, glyphs.layout_grid)),
        "the two icons alone, a column apart: {lines:?}"
    );
    assert!(!lines[1].contains("Grid"), "no words on the switch");
    assert!(lines[1].contains(look.glyphs().columns));
    assert!(!lines[1].contains("Sort"));
    table.enter(&mut s, true);
    assert_eq!(s.bar_stop, Some(BarStop::TableView));
    s.handle(&table, key(Key::Tab));
    assert_eq!(s.bar_stop, Some(BarStop::GridView));
    assert_eq!(s.handle(&table, key(Key::Enter)), TableEvent::View);
    assert_eq!(s.view, TableView::Grid);
    // The grid: cards a line by their least width, the sort menu's button, no Columns button.
    let (_, lines) = draw(&table, 120, 30, &mut s);
    assert!(
        lines[1].contains("Sort") && !lines[1].contains(look.glyphs().columns),
        "{lines:?}"
    );
    let titles = lines.iter().find(|l| l.contains("nightly-export")).unwrap();
    assert!(
        titles.contains("sync-inventory") && titles.contains("rebuild-index"),
        "{lines:?}"
    );
    let per_line = (116 + 2) / (23 + 2);
    assert_eq!(per_line, 4);
    assert!(titles.contains("send-digest") && !titles.contains("import-orders"));
    // Right a card, Down a line, Left back; Up from the first line stays in the cards.
    s.bar_stop = None;
    s.active = 0;
    s.handle(&table, key(Key::Right));
    assert_eq!(s.active, 1);
    s.handle(&table, key(Key::Down));
    assert_eq!(s.active, 5);
    s.handle(&table, key(Key::Left));
    assert_eq!(s.active, 4);
    s.handle(&table, key(Key::Up));
    assert_eq!(s.active, 0);
    assert_eq!(s.handle(&table, key(Key::Up)), TableEvent::Moved);
    assert!(s.head.is_none(), "no head row over cards");
    // Shift+Tab from the cards goes to the bar's last stop: Grid.
    s.handle(&table, key(Key::BackTab));
    assert_eq!(s.bar_stop, Some(BarStop::GridView));
}

#[test]
fn the_sort_menu_sorts_cards_by_a_column_then_an_order() {
    use ratatui::layout::Position;
    use sokkel_tui::{KeyPress, TableHit, TableView};
    let look = look();
    let (c, r) = (columns(), many());
    let table = Table::new(&look, &c, &r)
        .bar("", "Search runs", false)
        .grid(true)
        .focused(true);
    let key = |k| KeyPress::new(k);
    let mut s = TableState::default();
    s.view = TableView::Grid;
    draw(&table, 120, 30, &mut s);
    table.enter(&mut s, true);
    assert_eq!(s.bar_stop, Some(BarStop::Sort), "the sort menu's button first");
    s.handle(&table, key(Key::Enter));
    assert_eq!(s.sort_menu, Some(1), "on As given");
    let (_, lines) = draw(&table, 120, 30, &mut s);
    assert!(lines.iter().any(|l| l.contains("As given")), "{lines:?}");
    assert!(
        !lines.iter().any(|l| l.contains("Descending")),
        "no order while nothing sorts"
    );
    // Down to By, Space chooses it ascending, the menu open; then the orders show.
    s.handle(&table, key(Key::Down));
    s.handle(&table, key(Key::Down));
    assert_eq!(s.handle(&table, key(Key::Char(' '))), TableEvent::Sorted);
    assert_eq!(s.sort, Some((1, SortDir::Ascending)));
    assert!(s.sort_menu.is_some());
    s.handle(&table, key(Key::End));
    s.handle(&table, key(Key::Enter));
    assert_eq!(s.sort, Some((1, SortDir::Descending)));
    let (_, lines) = draw(&table, 120, 30, &mut s);
    assert!(
        lines[1].contains(&format!("{} By", look.glyphs().arrow_down)),
        "{lines:?}"
    );
    // Escape back onto the button; a press on it opens the menu, on As given sorts no more.
    s.handle(&table, key(Key::Escape));
    assert!(s.sort_menu.is_none() && s.bar_stop == Some(BarStop::Sort));
    let area = Rect::new(0, 0, 120, 30);
    let bx = lines[1].find("By").unwrap();
    let bx = lines[1][..bx].chars().count() as u16;
    assert_eq!(table.hit(area, Position::new(bx, 1), &s), Some(TableHit::Sort));
    table.press(&mut s, TableHit::Sort);
    let (_, lines) = draw(&table, 120, 30, &mut s);
    let y = lines.iter().position(|l| l.contains("As given")).unwrap() as u16;
    let x = lines[y as usize].find("As given").unwrap();
    let x = lines[y as usize][..x].chars().count() as u16;
    let hit = table.hit(area, Position::new(x, y), &s);
    assert_eq!(hit, Some(TableHit::SortMenu(Some(1))));
    assert_eq!(table.press(&mut s, hit.unwrap()), TableEvent::Sorted);
    assert_eq!(s.sort, None);
}

#[test]
fn stacked_cards_stand_under_the_bar_with_its_count_and_sort() {
    let look = look();
    let (c, r) = (columns(), rows());
    let table = Table::new(&look, &c, &r).bar("", "Search", false).grid(true);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 48, 16, &mut s);
    assert!(lines[1].contains("Search") && lines[1].contains("3 rows"), "{lines:?}");
    assert!(lines[1].contains("Sort"), "{lines:?}");
    assert!(!lines[1].contains("Grid"), "no view switch while stacked by width");
    assert!(lines[3].starts_with("│ ╭"), "{lines:?}");
}

#[test]
fn a_date_cell_opens_its_date_editor_and_calendar() {
    use ratatui::layout::Position;
    use sokkel_tui::{KeyPress, TableHit};
    let look = look();
    let c = vec![
        Column::new("Job").width(ColumnWidth::Fill(1)),
        Column::new("Ran on").date(),
    ];
    let r = vec![
        Row::new([Cell::text("nightly-export"), Cell::text("2026-11-30")]),
        Row::new([Cell::text("sync-inventory"), Cell::text("2026-11-28")]),
    ];
    let table = Table::new(&look, &c, &r)
        .editing(true)
        .focused(true)
        .today("2026-12-06");
    let key = |k| KeyPress::new(k);
    let mut s = TableState::default();
    s.cell = 1;
    // A typed character does not open a date; Enter does, the value as typed text.
    s.handle(&table, key(Key::Char('7')));
    assert!(s.date.is_none());
    s.handle(&table, key(Key::Enter));
    assert!(s.date.is_some() && s.is_editing());
    let (_, lines) = draw(&table, 80, 20, &mut s);
    assert!(
        lines[3].contains("2026-11-30") && lines[3].contains(look.glyphs().chevron_down),
        "{lines:?}"
    );
    assert!(s.cursor_position().is_some());
    // Typed over: a date that does not read stays open, its issue in the status line.
    for _ in 0..10 {
        s.handle(&table, key(Key::Backspace));
    }
    for ch in "soon".chars() {
        s.handle(&table, key(Key::Char(ch)));
    }
    assert_eq!(s.handle(&table, key(Key::Enter)), TableEvent::Moved);
    assert!(s.date.as_ref().unwrap().is_unreadable());
    assert!(
        table.tip(&s).is_some_and(|t| t.contains("Enter a date")),
        "{:?}",
        table.tip(&s)
    );
    for _ in 0..4 {
        s.handle(&table, key(Key::Backspace));
    }
    for ch in "2026-12-01".chars() {
        s.handle(&table, key(Key::Char(ch)));
    }
    assert_eq!(
        s.handle(&table, key(Key::Enter)),
        TableEvent::Edited { row: 0, column: 1 }
    );
    assert_eq!(s.saved.as_deref(), Some("2026-12-01"));
    assert!(s.date.is_none() && s.active == 1, "saved and down a row");
    // Down opens the calendar under the cell; Right a day on, Enter picks it and saves.
    s.handle(&table, key(Key::Enter));
    s.handle(&table, key(Key::Down));
    assert!(s.date.as_ref().is_some_and(|d| d.open));
    let (_, lines) = draw(&table, 80, 20, &mut s);
    assert!(lines.iter().any(|l| l.contains("November 2026")), "{lines:?}");
    assert!(table.tip(&s).is_some_and(|t| t.contains("November 28, 2026")));
    s.handle(&table, key(Key::Right));
    assert_eq!(
        s.handle(&table, key(Key::Enter)),
        TableEvent::Edited { row: 1, column: 1 }
    );
    assert_eq!(s.saved.as_deref(), Some("2026-11-29"));
    assert!(s.date.is_none());
    // A press on a day of the open calendar picks it.
    s.handle(&table, key(Key::F(2)));
    s.handle(&table, key(Key::Down));
    let (_, lines) = draw(&table, 80, 20, &mut s);
    let area = Rect::new(0, 0, 80, 20);
    let y = lines.iter().position(|l| l.contains(" 3 ")).unwrap() as u16;
    let x = lines[y as usize].find(" 3 ").unwrap();
    let x = lines[y as usize][..x].chars().count() as u16 + 1;
    let hit = table.hit(area, Position::new(x, y), &s);
    assert!(matches!(hit, Some(TableHit::Calendar(Some(_)))), "{hit:?}");
    assert_eq!(
        table.press(&mut s, hit.unwrap()),
        TableEvent::Edited { row: 1, column: 1 }
    );
    assert_eq!(s.saved.as_deref(), Some("2026-11-03"));
    // Backspace opens it empty; Escape drops it.
    s.handle(&table, key(Key::Backspace));
    let (_, lines) = draw(&table, 80, 20, &mut s);
    assert!(lines[4].contains("yyyy-mm-dd"), "{lines:?}");
    assert_eq!(s.handle(&table, key(Key::Escape)), TableEvent::Moved);
    assert!(s.date.is_none());
}

#[test]
fn the_view_switch_is_two_icons_named_in_the_status_line() {
    use sokkel_tui::{Depth, KeyPress, TableView};
    let look = look();
    let (c, r) = (columns(), many());
    let table = Table::new(&look, &c, &r)
        .bar("", "Search runs", false)
        .grid(true)
        .focused(true);
    let mut s = TableState::default();
    let (buf, lines) = draw(&table, 120, 30, &mut s);
    let glyphs = look.glyphs();
    let at = |g: &str| {
        let line = &lines[1];
        let b = line.find(g).unwrap();
        line[..b].chars().count() as u16
    };
    let (tx, gx) = (at(glyphs.table), at(glyphs.layout_grid));
    assert_eq!(gx, tx + 4, "three columns each, a column apart");
    // The view shown on secondary, the other in muted-foreground on no ground of its own.
    let secondary = look
        .paint("button.secondary.rest.container", "ground")
        .map(|g| look.terminal(g));
    assert_eq!(Some(buf[(tx, 1)].bg), secondary);
    assert_eq!(buf[(gx, 1)].fg, look.token("muted-foreground"));
    // Each says its name in the status line on focus.
    table.enter(&mut s, true);
    assert_eq!(s.bar_stop, Some(BarStop::TableView));
    assert_eq!(table.tip(&s).as_deref(), Some("Table"));
    s.handle(&table, KeyPress::new(Key::Tab));
    assert_eq!(table.tip(&s).as_deref(), Some("Grid"));
    // Under the pointer the other view's glyph takes the hover's ink.
    let hovered = Table::new(&look, &c, &r)
        .bar("", "Search runs", false)
        .grid(true)
        .view_hovered(Some(TableView::Grid));
    let (buf, _) = draw(&hovered, 120, 30, &mut TableState::default());
    assert_ne!(buf[(gx, 1)].fg, look.token("muted-foreground"));
    // In sixteen colors the view shown is reverse video, the other not.
    let look16 = Look::new("tidevann", sokkel_tui::Scheme::Dark)
        .unwrap()
        .with_depth(Depth::Ansi16);
    let table16 = Table::new(&look16, &c, &r).bar("", "Search runs", false).grid(true);
    let (buf, _) = draw(&table16, 120, 30, &mut TableState::default());
    let reversed = |x| buf[(x, 1)].modifier.contains(ratatui::style::Modifier::REVERSED);
    assert!(reversed(tx - 1) && reversed(tx) && reversed(tx + 1), "the whole button");
    assert!(!reversed(gx));
}

#[test]
fn a_table_without_heads_sorts_from_the_bar() {
    use sokkel_tui::KeyPress;
    let look = look();
    let (c, r) = (columns(), many());
    let table = Table::new(&look, &c, &r)
        .bar("", "Search runs", false)
        .column_heads(false)
        .focused(true);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 120, 14, &mut s);
    assert!(lines[1].contains("Sort"), "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("Job")), "no head row: {lines:?}");
    assert!(lines[2].starts_with('├'), "the rule under the bar: {lines:?}");
    assert!(lines[3].contains("nightly-export"), "{lines:?}");
    // The sort button is the bar's first stop; Down opens its menu.
    table.enter(&mut s, true);
    assert_eq!(s.bar_stop, Some(BarStop::Sort));
    s.handle(&table, KeyPress::new(Key::Down));
    assert!(s.sort_menu.is_some());
    // Up from the first row goes into no head row.
    let mut s = TableState::default();
    s.handle(&table, KeyPress::new(Key::Up));
    assert!(s.head.is_none());
    // Without a bar the rows start at the frame's top.
    let bare = Table::new(&look, &c, &r).column_heads(false);
    let (_, lines) = draw(&bare, 120, 10, &mut TableState::default());
    assert!(lines[1].contains("nightly-export"), "{lines:?}");
}

#[test]
fn the_grid_marks_the_active_card_and_heads_its_groups() {
    use sokkel_tui::{KeyPress, TableView};
    let look = look();
    let (c, r) = (columns(), many());
    let table = Table::new(&look, &c, &r)
        .bar("", "Search runs", false)
        .grid(true)
        .focused(true);
    let mut s = TableState::default().grouped_by(1);
    s.view = TableView::Grid;
    let (buf, lines) = draw(&table, 120, 40, &mut s);
    // The groups' heads across the grid, each before its cards, with their counts.
    let head = lines.iter().position(|l| l.contains("ada") && l.contains('2')).unwrap();
    assert!(lines[head + 1].contains('╭'), "the cards under the head: {lines:?}");
    assert!(lines.iter().any(|l| l.contains("grace")), "{lines:?}");
    // The active card: focus-mark in ring at its title line's start.
    let title = lines.iter().position(|l| l.contains("nightly-export")).unwrap();
    let mark = look.glyphs().focus_mark;
    let x = lines[title]
        .find(mark)
        .map(|b| lines[title][..b].chars().count() as u16);
    let x = x.unwrap_or_else(|| panic!("no focus mark: {lines:?}"));
    assert_eq!(buf[(x, title as u16)].fg, look.token("ring"));
    // Down moves to the next line of cards, which is the next group's.
    let before = s.active;
    s.handle(&table, KeyPress::new(Key::Down));
    assert_ne!(s.active, before);
    let order = s.order(&r);
    assert_ne!(r[order[s.active]].cells[1].words(), "ada");
}

#[test]
fn the_grid_draws_placeholder_cards_while_loading() {
    use sokkel_tui::TableView;
    let look = look();
    let (c, r) = (columns(), Vec::<Row>::new());
    let table = Table::new(&look, &c, &r)
        .bar("", "Search runs", false)
        .grid(true)
        .loading(true);
    let mut s = TableState::default();
    s.view = TableView::Grid;
    let (buf, lines) = draw(&table, 120, 30, &mut s);
    let tops = lines.iter().filter(|l| l.matches('╭').count() == 4).count();
    assert!(tops >= 2, "lines of placeholder cards fill the view: {lines:?}");
    let bar = look
        .paint("table.base.rest.placeholder", "ground")
        .map(|g| look.terminal(g))
        .unwrap();
    let y = lines.iter().position(|l| l.matches('╭').count() == 4).unwrap() as u16 + 2;
    assert!((0..120).any(|x| buf[(x, y)].bg == bar), "a placeholder bar a line");
}

#[test]
fn the_date_calendar_is_a_popup_that_leaves_the_frame_and_flips_above() {
    use sokkel_tui::KeyPress;
    let look = look();
    let c = vec![
        Column::new("Job").width(ColumnWidth::Fill(1)),
        Column::new("Ran on").date(),
    ];
    let r = vec![
        Row::new([Cell::text("nightly-export"), Cell::text("2026-11-30")]),
        Row::new([Cell::text("sync-inventory"), Cell::text("2026-11-28")]),
    ];
    let table = Table::new(&look, &c, &r)
        .editing(true)
        .focused(true)
        .today("2026-12-06");
    let mut s = TableState::default();
    s.cell = 1;
    s.handle(&table, KeyPress::new(Key::Enter));
    s.handle(&table, KeyPress::new(Key::Down));
    // The table six rows tall in a window of thirty: the calendar runs past its frame, under
    // the cell.
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 30));
    table.render(Rect::new(0, 0, 80, 6), &mut buf, &mut s);
    let lines: Vec<String> = snapshot::text(&buf).lines().map(str::to_string).collect();
    let month = lines.iter().position(|l| l.contains("November 2026")).unwrap();
    assert_eq!(month, 5, "under the cell: {lines:?}");
    assert!(lines[10].contains("16 17"), "past the frame's foot: {lines:?}");
    // At the window's foot it flips above the cell.
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 30));
    table.render(Rect::new(0, 22, 80, 6), &mut buf, &mut s);
    let lines: Vec<String> = snapshot::text(&buf).lines().map(str::to_string).collect();
    let month = lines.iter().position(|l| l.contains("November 2026")).unwrap();
    assert!(month < 22, "above the cell: {lines:?}");
    // A press on it is the calendar's, past the frame too.
    let y = lines.iter().position(|l| l.contains(" 3 ")).unwrap() as u16;
    let x = lines[y as usize].find(" 3 ").unwrap();
    let x = lines[y as usize][..x].chars().count() as u16 + 1;
    let hit = table.hit(Rect::new(0, 22, 80, 6), ratatui::layout::Position::new(x, y), &s);
    assert!(matches!(hit, Some(sokkel_tui::TableHit::Calendar(Some(_)))), "{hit:?}");
}

#[test]
fn row_actions_stand_at_the_row_end_shut_ones_saying_why() {
    use ratatui::layout::Position;
    use sokkel_tui::{InlineAction, InlineActions, KeyPress, PopupRow, RowAction, TableHit};
    let look = look();
    let c = columns();
    let acts = |shut: bool| {
        vec![
            RowAction::new("Retry")
                .icon("R")
                .inline(InlineAction::Label)
                .reason(shut.then_some("Only a run that has ended can be retried.")),
            RowAction::new("Show log"),
            RowAction::separator(),
            RowAction::new("Delete").destructive(),
        ]
    };
    let r: Vec<Row> = rows()
        .into_iter()
        .enumerate()
        .map(|(i, r)| r.actions(acts(i == 0)))
        .collect();
    let table = Table::new(&look, &c, &r).inline_actions(InlineActions::Always);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 80, 7, &mut s);
    // The end column: the label button, then the menu button, a column in from the frame.
    assert!(lines[3].trim_end().ends_with("R Retry  …  │"), "{lines:?}");
    assert!(lines[4].trim_end().ends_with("R Retry  …  │"), "{lines:?}");
    let area = Rect::new(0, 0, 80, 7);
    let retry_x = lines[4].find("R Retry").unwrap() as u16;
    let hit = table.hit(area, Position::new(retry_x + 2, 4), &s);
    assert_eq!(hit, Some(TableHit::Action(1, 0)));
    assert_eq!(
        table.press(&mut s, hit.unwrap()),
        TableEvent::Action { row: 1, action: 0 }
    );
    // A shut one is not taken: its press says why.
    let hit = table.hit(area, Position::new(retry_x + 2, 3), &s).unwrap();
    assert_eq!(table.press(&mut s, hit), TableEvent::Moved);
    assert_eq!(
        table.tip(&s).as_deref(),
        Some("Only a run that has ended can be retried.")
    );
    let hit = table.hit(area, Position::new(76, 3), &s);
    assert_eq!(hit, Some(TableHit::Actions(0)));
    // The menu holds every action, the reason under a shut one's label.
    let menu = table.actions_menu(0);
    assert!(matches!(&menu[0], PopupRow::Item(i) if i.disabled && i.label == "Retry"));
    assert_eq!(
        menu[1],
        PopupRow::Note("Only a run that has ended can be retried.".into())
    );
    assert_eq!(menu[3], PopupRow::Separator);
    assert_eq!(table.menu_action(0, 0), None, "shut");
    assert_eq!(table.menu_action(0, 2), Some(1));
    assert_eq!(table.menu_action(0, 4), Some(3));
    // Shift+F10 opens the active row's menu.
    let mut s = TableState::default();
    let focused = Table::new(&look, &c, &r).focused(true);
    draw(&focused, 80, 7, &mut s);
    s.handle(&focused, Key::Down.into());
    assert_eq!(s.handle(&focused, KeyPress::shift(Key::F(10))), TableEvent::Actions(1));
}

#[test]
fn inline_actions_on_hover_show_on_the_active_row_alone() {
    use sokkel_tui::{ActionButton, InlineAction, RowAction};
    let look = look();
    let c = columns();
    let r: Vec<Row> = rows()
        .into_iter()
        .map(|r| r.actions([RowAction::new("Retry").icon("R").inline(InlineAction::Icon)]))
        .collect();
    let table = Table::new(&look, &c, &r)
        .focused(true)
        .action_button(ActionButton::Hover);
    let mut s = TableState::default();
    let (_, lines) = draw(&table, 80, 7, &mut s);
    assert!(lines[3].trim_end().ends_with(" R  …  │"), "{lines:?}");
    assert!(!lines[4].contains('…'), "the menu button on hover too: {lines:?}");
    assert!(!lines[4].contains(" R "), "{lines:?}");
}

#[test]
fn a_server_in_the_status_line_says_its_state_only_when_wrong() {
    use ratatui::widgets::Widget;
    use sokkel_tui::{Fact, OwnState, ServerState, StatusLine, StatusTone};
    let look = look();
    let line = |state: ServerState, w: u16| {
        let foot = StatusLine::new(&look).facts([
            Fact::server("harbor.example.org", state).code().states([OwnState::new(
                "degraded",
                "Degraded",
                StatusTone::Warning,
            )]),
            Fact::labeled("?", "Shortcuts"),
        ]);
        let mut buf = Buffer::empty(Rect::new(0, 0, w, 2));
        (&foot).render(buf.area, &mut buf);
        snapshot::text(&buf).lines().nth(1).unwrap().to_string()
    };
    assert!(line(ServerState::Up, 80).ends_with("● harbor.example.org  ? Shortcuts "));
    assert!(line(ServerState::Checking, 80).ends_with("● harbor.example.org  ? Shortcuts "));
    assert!(line(ServerState::Down, 80).ends_with("● harbor.example.org Not answering  ? Shortcuts "));
    assert!(line(ServerState::Own("degraded".into()), 80).ends_with("● harbor.example.org Degraded  ? Shortcuts "));
    // Narrow, the facts drop whole from the end; alone, the name gives way and the words stay.
    assert!(line(ServerState::Down, 60).ends_with("● harbor.example.org Not answering "));
    let alone = StatusLine::new(&look).facts([Fact::server("harbor.example.org", ServerState::Down)]);
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 2));
    (&alone).render(buf.area, &mut buf);
    assert!(
        snapshot::text(&buf)
            .lines()
            .nth(1)
            .unwrap()
            .ends_with("● ha… Not answering ")
    );
}

/// Runs with their state and time taken stacked at the end of a card's title line.
fn ended() -> (Vec<Column>, Vec<Row>) {
    use sokkel_tui::{RowAction, StackPlace};
    let c = vec![
        Column::new("State").stack(StackPlace::End),
        Column::new("Job").width(ColumnWidth::Fill(1)),
        Column::new("By"),
        Column::new("Took").stack(StackPlace::End),
    ];
    let r = vec![
        Row::new([
            Cell::status("failed"),
            Cell::text("sync-inventory"),
            Cell::text("grace"),
            Cell::text("2m 41s"),
        ])
        .actions([RowAction::new("Retry")]),
    ];
    (c, r)
}

#[test]
fn a_cards_end_values_stand_at_its_title_lines_end_before_the_menu() {
    let look = look();
    let (c, r) = ended();
    let table = Table::new(&look, &c, &r).row_actions(true);
    let (_, lines) = draw(&table, 60, 11, &mut TableState::default());
    // The title is the first column that is neither a lead nor an end value: the job, not the state.
    let title = &lines[4];
    assert!(title.starts_with("│ │ sync-inventory"), "{lines:?}");
    let more = look.glyphs().more;
    let state = title.find("● failed").expect("the state on the title's line");
    let took = title.find("2m 41s").expect("the time taken on the title's line");
    let menu = title.rfind(more).expect("the menu");
    assert!(
        title.find("sync-inventory").unwrap() < state && state < took && took < menu,
        "{title}"
    );
    assert_eq!(&title[state + "● failed".len()..took], " ", "end values a column apart");
    // A line each for the rest, the end values on no line of their own: one line under the title.
    assert!(lines[5].contains("By") && lines[5].contains("grace"), "{lines:?}");
    assert!(lines[6].trim_matches(['│', ' ']).is_empty(), "{lines:?}");
    assert!(lines.iter().filter(|l| l.contains("2m 41s")).count() == 1);
    // The value two columns after the column of names.
    assert!(lines[5].starts_with("│ │ By  grace"), "{lines:?}");
}

#[test]
fn a_narrow_cards_end_values_take_at_most_half_its_line_and_the_title_gives_way() {
    let look = look();
    let (c, r) = ended();
    let table = Table::new(&look, &c, &r).row_actions(true);
    let (_, lines) = draw(&table, 30, 11, &mut TableState::default());
    let title = &lines[4];
    let ellipsis = look.glyphs().ellipsis;
    // The card's line is 22 columns: the end values together at most 11, the title cut short.
    let inner: String = title.chars().skip(4).take(22).collect();
    let cut = inner.split_whitespace().next().unwrap_or_default();
    assert!(cut.starts_with("sync") && cut.ends_with(ellipsis), "{title}");
    let state = inner.find('●').expect("the state");
    let more = inner.rfind(look.glyphs().more).expect("the menu, the last on the line");
    let ends = inner[state..more].trim_end();
    assert!(text_width(ends) <= 11, "{ends:?} in {inner:?}");
    assert!(ends.contains("2m"), "{ends:?}");
}

fn text_width(s: &str) -> usize {
    s.chars().count()
}

#[test]
fn a_lead_stands_before_the_title_and_a_column_stacked_none_is_left_out() {
    use sokkel_tui::StackPlace;
    let look = look();
    let c = vec![
        Column::new("Kind").stack(StackPlace::Lead),
        Column::new("Job").width(ColumnWidth::Fill(1)),
        Column::new("Id").stack(StackPlace::None),
        Column::new("By"),
    ];
    let r = vec![Row::new([
        Cell::text("sync"),
        Cell::text("sync-inventory"),
        Cell::text("run-412"),
        Cell::text("grace"),
    ])];
    let table = Table::new(&look, &c, &r);
    let (_, lines) = draw(&table, 50, 11, &mut TableState::default());
    assert!(lines[4].starts_with("│ │ sync sync-inventory"), "{lines:?}");
    assert!(lines[5].starts_with("│ │ By  grace"), "{lines:?}");
    assert!(
        !lines.iter().any(|l| l.contains("run-412") || l.contains("Id")),
        "{lines:?}"
    );
    assert!(
        lines[6].trim_matches(['│', ' ']).is_empty(),
        "one line under the title: {lines:?}"
    );
}

#[test]
fn placeholder_cards_keep_a_bar_for_the_end_values() {
    let look = look();
    let (c, _) = ended();
    let empty: Vec<Row> = Vec::new();
    let table = Table::new(&look, &c, &empty).loading(true);
    let (buf, _) = draw(&table, 40, 11, &mut TableState::default());
    let card = look
        .paint("table.base.rest.card", "ground")
        .unwrap_or_else(|| look.color("card"));
    let ground = look.terminal(card);
    // The title line (row 4): a bar at its start and a short bar at its end, the card's ground between.
    let bg = |x: u16| buf[(x, 4)].style().bg;
    assert_ne!(bg(4), Some(ground), "the title's bar");
    assert_ne!(bg(34), Some(ground), "the end values' bar at the line's end");
    assert_eq!(bg(27), Some(ground), "the title's bar gives way before it");
}

#[test]
fn an_empty_table_whose_bar_would_hold_only_the_columns_button_draws_no_bar() {
    let look = look();
    let c = columns();
    let none: Vec<Row> = Vec::new();
    let columns_glyph = look.glyphs().columns;

    // With rows, a plain bar holds the count and the Columns button, no search.
    let r = rows();
    let plain = Table::new(&look, &c, &r).plain_bar();
    let (_, lines) = draw(&plain, 80, 9, &mut TableState::default());
    assert!(
        lines[1].trim_end().ends_with(&format!("3 rows  {columns_glyph}  │")),
        "{lines:?}"
    );
    assert!(!lines[1].contains('⌕'), "no search: {lines:?}");

    // Empty, the bar would hold only the Columns button: none, the heads at the top.
    let empty = Table::new(&look, &c, &none).plain_bar();
    let (_, lines) = draw(&empty, 80, 9, &mut TableState::default());
    assert!(lines[1].starts_with("│ Job"), "the heads where the bar was: {lines:?}");
    assert!(!lines.iter().any(|l| l.contains(columns_glyph)), "{lines:?}");
    let mut s = TableState::default();
    empty.enter(&mut s, true);
    assert_eq!(s.bar_stop, None, "no Columns button to land on");

    // keep_bar (bar true) keeps it.
    let kept = Table::new(&look, &c, &none).plain_bar().keep_bar(true);
    let (_, lines) = draw(&kept, 80, 9, &mut TableState::default());
    assert!(lines[1].contains(columns_glyph), "{lines:?}");
    assert!(lines[2].starts_with("│ Job"), "{lines:?}");

    // A search keeps it, and so do rows on their way or failed.
    let searched = Table::new(&look, &c, &none).bar("", "Search runs", false);
    let (_, lines) = draw(&searched, 80, 9, &mut TableState::default());
    assert!(lines[1].contains("⌕ Search runs"), "{lines:?}");
    let loading = Table::new(&look, &c, &none).plain_bar().loading(true);
    let (_, lines) = draw(&loading, 80, 9, &mut TableState::default());
    assert!(lines[1].contains(columns_glyph), "{lines:?}");
    let failed = Table::new(&look, &c, &none)
        .plain_bar()
        .failed(PageState::failed(&look, Some(Outcome::Status(500))));
    let (_, lines) = draw(&failed, 80, 9, &mut TableState::default());
    assert!(lines[1].contains(columns_glyph), "{lines:?}");

    // Without heads, a column that sorts puts the sort menu in the bar: it stays.
    let sorted = Table::new(&look, &c, &none).plain_bar().column_heads(false);
    let (_, lines) = draw(&sorted, 80, 9, &mut TableState::default());
    assert!(lines[1].contains("Sort"), "{lines:?}");
}
