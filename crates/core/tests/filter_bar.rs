//! The filter bar and its chips, as sokkel-design's `parts/filter-bar` and `parts/filter-chip`
//! read them in cells (proposal c31, answered in 03578cd).

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;
use sokkel_tui::{
    Charset, Filter, FilterBar, FilterBarEvent, FilterBarState, FilterField, FilterMenu, FilterOperator, FilterOption,
    FilterStop, Key, KeyPress, Look, Pointer, PointerKind, Scheme, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Light).unwrap()
}

fn draw(w: u16, h: u16, f: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(f).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn col(buf: &Buffer, y: u16, needle: &str) -> u16 {
    let r = row(buf, y);
    let byte = r.find(needle).unwrap_or_else(|| panic!("{needle} not in {r}"));
    r[..byte].chars().count() as u16
}

fn rgb(look: &Look, key: &str, field: &str) -> Color {
    look.terminal(look.paint(key, field).unwrap())
}

fn hosts() -> Vec<FilterOption> {
    (1..=12)
        .map(|k| {
            let h = format!("node-{k:02}.example.org");
            FilterOption::new(h.clone(), h)
        })
        .collect()
}

fn fields() -> Vec<FilterField> {
    vec![
        FilterField::new(
            "job",
            "Job",
            ["nightly-export", "sync-inventory", "send-digest"]
                .iter()
                .map(|j| FilterOption::new(*j, *j))
                .collect(),
        ),
        FilterField::new("host", "Host", hosts()),
        FilterField::text("message", "Message"),
        FilterField::number("duration", "Duration").unit("s"),
        FilterField::date("started", "Started"),
    ]
}

/// Draw the bar in a `w` by `h` window from its first row, then its open menu.
fn frame(bar: &FilterBar, st: &mut FilterBarState, w: u16, h: u16) -> Buffer {
    draw(w, h, |f| {
        let area = f.area();
        f.render_stateful_widget(bar, Rect::new(0, 0, w, bar.height(st, w)), st);
        bar.render_menu(area, f.buffer_mut(), st);
    })
}

fn keys(bar: &FilterBar, st: &mut FilterBarState, ks: &[Key]) {
    for k in ks {
        bar.handle(st, KeyPress::new(*k));
    }
}

fn typed(bar: &FilterBar, st: &mut FilterBarState, s: &str) {
    for c in s.chars() {
        bar.handle(st, KeyPress::new(Key::Char(c)));
    }
}

#[test]
fn add_is_list_filter_and_its_word_then_plus_alone() {
    let look = look();
    let bar = FilterBar::new(&look, fields());
    let mut st = FilterBarState::default();
    let buf = frame(&bar, &mut st, 40, 1);
    assert_eq!(row(&buf, 0).trim_end(), " ▽ Filter");
    // In the bar's quiet ink, with no ground of its own.
    let ink = rgb(&look, "filter-bar.base.rest.add", "ink");
    assert_eq!(buf[(3, 0)].fg, ink);
    assert_eq!(ink, look.terminal(look.color("muted-foreground")));

    let ascii = look.clone().with_charset(Charset::Ascii);
    let bar = FilterBar::new(&ascii, fields());
    let buf = frame(&bar, &mut st, 40, 1);
    assert_eq!(row(&buf, 0).trim_end(), " Filter", "the icon left out in ASCII");

    let bar = FilterBar::new(&look, fields());
    let mut st = FilterBarState::new(vec![Filter::one_of("job", ["send-digest"])]);
    st.focus = Some(FilterStop::Add);
    let buf = frame(&bar, &mut st, 60, 1);
    assert!(row(&buf, 0).contains("×▕┃ + ┃ Clear all"), "{}", row(&buf, 0));
    assert_eq!(bar.tip(&st).as_deref(), Some("Add filter"));
    let x = col(&buf, 0, "Clear");
    assert_eq!(buf[(x, 0)].fg, rgb(&look, "filter-bar.base.rest.clear", "ink"));
}

#[test]
fn add_and_clear_all_wrap_together() {
    let look = look();
    let bar = FilterBar::new(&look, fields());
    let st = FilterBarState::new(vec![
        Filter::one_of("job", ["nightly-export"]),
        Filter::with("message", FilterOperator::Contains, ["timeout"]),
    ]);
    // Job is nightly-export x (25), a column, Message contains timeout x (28): 54; then Add and
    // Clear all (3, a column, 11) fit in 70.
    let mut st2 = st.clone();
    assert_eq!(bar.height(&st, 70), 1);
    // With room for Add (60 columns) but not Clear all, both go to the next row.
    let buf = frame(&bar, &mut st2, 60, 2);
    assert!(!row(&buf, 0).contains('+'), "{}", row(&buf, 0));
    assert!(row(&buf, 1).starts_with(" +   Clear all"), "{:?}", row(&buf, 1));
    assert_eq!(bar.height(&st, 60), 2);
}

#[test]
fn a_chip_reads_its_paints_and_washes_its_face() {
    let look = look();
    let bar = FilterBar::new(&look, fields());
    let mut st = FilterBarState::new(vec![Filter::one_of("job", ["send-digest"]), Filter::new("host")]);
    let buf = frame(&bar, &mut st, 60, 1);
    assert!(
        row(&buf, 0).starts_with("▏Job is send-digest ×▕ ▏Host ▾▕"),
        "{}",
        row(&buf, 0)
    );
    // The set edge is filter-chip.set.rest.container's flat edge, not primary.
    let edge = rgb(&look, "filter-chip.set.rest.container", "edge");
    assert_eq!(buf[(0, 0)].fg, edge);
    assert_ne!(edge, look.terminal(look.color("primary")));
    assert_eq!(buf[(1, 0)].bg, rgb(&look, "filter-chip.set.rest.container", "ground"));
    let host = col(&buf, 0, "Host");
    assert_eq!(
        buf[(host, 0)].bg,
        rgb(&look, "filter-chip.unset.rest.container", "ground")
    );
    assert_eq!(
        buf[(host - 1, 0)].fg,
        rgb(&look, "filter-chip.unset.rest.container", "edge")
    );

    // Its editor open, the face washed; the remove keeps the chip's ground.
    st.focus = Some(FilterStop::Chip(0));
    keys(&bar, &mut st, &[Key::Enter]);
    assert_eq!(st.open, Some(FilterMenu::Editor(0)));
    let buf = frame(&bar, &mut st, 60, 12);
    let open = rgb(&look, "filter-chip.set.open.face", "ground");
    assert_eq!(buf[(1, 0)].bg, open);
    let x = col(&buf, 0, "×");
    assert_eq!(buf[(x, 0)].bg, rgb(&look, "filter-chip.set.rest.container", "ground"));

    // The pointer over the unset chip's face, then over the set chip's remove.
    keys(&bar, &mut st, &[Key::Escape]);
    let buf = frame(&bar, &mut st, 60, 1);
    let host = col(&buf, 0, "Host");
    let moved = |x: u16| Pointer {
        kind: PointerKind::Move,
        at: Position::new(x, 0),
    };
    assert_eq!(bar.pointer(&mut st, moved(host)), FilterBarEvent::Moved);
    assert_eq!(st.hover, Some(FilterStop::Chip(1)));
    let buf = frame(&bar, &mut st, 60, 1);
    assert_eq!(buf[(host, 0)].bg, rgb(&look, "filter-chip.unset.hover.face", "ground"));
    let x = col(&buf, 0, "×");
    bar.pointer(&mut st, moved(x));
    assert_eq!(st.hover, Some(FilterStop::Remove(0)));
    let buf = frame(&bar, &mut st, 60, 1);
    assert_eq!(buf[(x, 0)].fg, rgb(&look, "filter-chip.base.hover.remove", "ink"));
    assert_eq!(buf[(x, 0)].bg, rgb(&look, "filter-chip.base.hover.remove", "ground"));
}

#[test]
fn a_long_list_leads_with_a_search() {
    let look = look();
    let mut many = fields();
    for k in 0..5 {
        many.push(FilterField::text(format!("note-{k}"), format!("Note {k}")));
    }
    let bar = FilterBar::new(&look, many);
    let mut st = FilterBarState::default();
    st.focus = Some(FilterStop::Add);
    frame(&bar, &mut st, 60, 1);
    keys(&bar, &mut st, &[Key::Enter]);
    let buf = frame(&bar, &mut st, 60, 20);
    assert!(row(&buf, 2).contains("⌕ Filter by"), "{}", row(&buf, 2));
    assert_eq!(st.cursor_position(), Some(Position::new(4, 2)));
    // Space types into it; what is typed narrows the fields.
    typed(&bar, &mut st, "sta ");
    assert_eq!(st.query(), "sta ");
    keys(&bar, &mut st, &[Key::Backspace]);
    let buf = frame(&bar, &mut st, 60, 20);
    assert!(row(&buf, 4).contains("Started"), "{}", snapshot::text(&buf));
    assert!(!snapshot::text(&buf).contains("Message"));
    // Enter picks: a date field's editor, its value's field focused.
    assert_eq!(bar.handle(&mut st, KeyPress::new(Key::Enter)), FilterBarEvent::Changed);
    assert_eq!(st.open, Some(FilterMenu::Editor(0)));
    assert_eq!(st.filters[0].operator, FilterOperator::Between);
    typed(&bar, &mut st, "zz");
    let buf = frame(&bar, &mut st, 60, 20);
    assert!(snapshot::text(&buf).contains("zz"));
    keys(&bar, &mut st, &[Key::Escape]);
    st.focus = Some(FilterStop::Add);
    keys(&bar, &mut st, &[Key::Enter]);
    typed(&bar, &mut st, "nothing");
    let buf = frame(&bar, &mut st, 60, 20);
    assert!(snapshot::text(&buf).contains("No field matches."));

    // Eight fields or fewer: no search, a typed letter reaches a field.
    let bar = FilterBar::new(&look, fields());
    let mut st = FilterBarState::default();
    st.focus = Some(FilterStop::Add);
    frame(&bar, &mut st, 60, 1);
    keys(&bar, &mut st, &[Key::Enter]);
    typed(&bar, &mut st, "m");
    assert_eq!(st.query(), "");
    keys(&bar, &mut st, &[Key::Enter]);
    assert_eq!(st.filters[0].field, "message");
}

#[test]
fn a_set_past_eight_values_searches_them() {
    let look = look();
    let bar = FilterBar::new(&look, fields());
    let mut st = FilterBarState::new(vec![Filter::new("host")]);
    st.focus = Some(FilterStop::Chip(0));
    frame(&bar, &mut st, 60, 1);
    keys(&bar, &mut st, &[Key::Enter]);
    typed(&bar, &mut st, "1");
    let buf = frame(&bar, &mut st, 60, 20);
    let text = snapshot::text(&buf);
    assert!(text.contains("⌕ 1"), "{text}");
    assert!(text.contains("node-01") && text.contains("node-12") && !text.contains("node-02"));
    // Down to node-10, Enter ticks it with the menu staying open; Space types.
    keys(&bar, &mut st, &[Key::Down, Key::Enter]);
    assert_eq!(st.filters[0].values, ["node-10.example.org"]);
    assert_eq!(st.open, Some(FilterMenu::Editor(0)));
    typed(&bar, &mut st, " ");
    assert_eq!(st.query(), "1 ");
    let buf = frame(&bar, &mut st, 60, 20);
    assert!(snapshot::text(&buf).contains("Nothing matches."));
}

#[test]
fn number_date_and_text_editors() {
    let look = look();
    let bar = FilterBar::new(&look, fields());
    let mut st = FilterBarState::new(vec![Filter::new("duration")]);
    st.filters[0].operator = FilterOperator::Between;
    st.focus = Some(FilterStop::Chip(0));
    frame(&bar, &mut st, 60, 1);
    keys(&bar, &mut st, &[Key::Enter]);
    typed(&bar, &mut st, "60");
    keys(&bar, &mut st, &[Key::Right]);
    typed(&bar, &mut st, "1200");
    assert_eq!(st.filters[0].values, ["60", "1200"]);
    let buf = frame(&bar, &mut st, 60, 10);
    assert!(row(&buf, 0).contains("Duration 60 – 1,200 s ×"), "{}", row(&buf, 0));
    assert!(snapshot::text(&buf).contains("s – "));
    // At least keeps the first end; Enter in the field closes the editor.
    keys(&bar, &mut st, &[Key::Home, Key::Down]);
    keys(&bar, &mut st, &[Key::Up, Key::Up, Key::Up, Key::Down, Key::Enter]);
    assert_eq!(st.filters[0], Filter::with("duration", FilterOperator::AtLeast, ["60"]));
    assert!(st.filters[0].keeps_number(Some(60.0)) && !st.filters[0].keeps_number(Some(59.0)));
    keys(&bar, &mut st, &[Key::Down, Key::Down, Key::Enter]);
    assert_eq!(st.open, None);
    assert_eq!(bar.tip(&st).as_deref(), Some("Duration at least 60 s"));

    // A date: after a day; read as YYYY-MM-DD, said as Nov 2.
    let date = Filter::with("started", FilterOperator::After, ["2026-11-02"]);
    assert_eq!(bar.said(&date), Some(("after".into(), "Nov 2".into())));
    assert!(date.keeps_date(Some("2026-11-03")) && !date.keeps_date(Some("2026-11-02")));
    let open = Filter::with("started", FilterOperator::Between, ["", "2026-11-08"]);
    assert_eq!(bar.said(&open), Some(("until".into(), "Nov 8".into())));

    // A text: contains first; closed with nothing typed it goes away.
    let mut st = FilterBarState::default();
    st.focus = Some(FilterStop::Add);
    frame(&bar, &mut st, 60, 1);
    keys(&bar, &mut st, &[Key::Enter]);
    typed(&bar, &mut st, "m");
    keys(&bar, &mut st, &[Key::Enter]);
    assert_eq!(st.filters[0].operator, FilterOperator::Contains);
    typed(&bar, &mut st, "Time Out");
    let f = st.filters[0].clone();
    assert!(f.keeps(["a time out here"]) && !f.keeps(["fine"]));
    keys(&bar, &mut st, &[Key::Backspace; 8]);
    assert_eq!(bar.handle(&mut st, KeyPress::new(Key::Escape)), FilterBarEvent::Changed);
    assert!(st.filters.is_empty());
    assert_eq!(st.focus, Some(FilterStop::Add));
}

#[test]
fn a_filter_chip_on_its_own_owns_its_menu() {
    use sokkel_tui::{FilterChip, FilterChipEvent, FilterChipPart, FilterChipState};
    let look = look();
    let states = ["queued", "running", "failed"].map(|s| FilterOption::new(s, s));
    let chip = FilterChip::new(&look, "State").options(states.clone()).clearable(true);
    let mut st = FilterChipState::new().focused(Some(FilterChipPart::Face));
    // Unset: the facet and the chevron.
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 8));
    chip.render(Rect::new(0, 0, 40, 1), &mut buf, &st);
    assert!(snapshot::text(&buf).lines().next().unwrap().contains("State ▾"));
    // Down opens Any, a separator and the values; Down Down Enter picks running and closes.
    assert_eq!(chip.handle(&mut st, KeyPress::new(Key::Down)), FilterChipEvent::Opened);
    chip.handle(&mut st, KeyPress::new(Key::Down));
    chip.handle(&mut st, KeyPress::new(Key::Down));
    assert_eq!(
        chip.handle(&mut st, KeyPress::new(Key::Enter)),
        FilterChipEvent::Changed
    );
    assert_eq!(st.selected, vec!["running".to_string()]);
    assert!(!st.open);
    assert_eq!(chip.said(&st).as_deref(), Some("running"));
    assert_eq!(chip.stops(&st), vec![FilterChipPart::Face, FilterChipPart::Remove]);
    // The remove clears it.
    st.focus = Some(FilterChipPart::Remove);
    assert_eq!(
        chip.handle(&mut st, KeyPress::new(Key::Enter)),
        FilterChipEvent::Cleared
    );
    assert!(st.selected.is_empty());
    // Several: ticks keep the menu open; the first and +{count} on the chip.
    let many = FilterChip::new(&look, "State").options(states).multiple(true);
    let mut st = FilterChipState::new().focused(Some(FilterChipPart::Face));
    many.handle(&mut st, KeyPress::new(Key::Enter));
    for _ in 0..3 {
        many.handle(&mut st, KeyPress::new(Key::Enter));
        many.handle(&mut st, KeyPress::new(Key::Down));
    }
    assert!(st.open);
    assert_eq!(many.said(&st).as_deref(), Some("queued +2"));
    // Past eight values a search leads the menu; typing narrows it.
    let hosts = (1..=10).map(|n| FilterOption::new(format!("node-{n}"), format!("node-{n}")));
    let host = FilterChip::new(&look, "Host").options(hosts);
    let mut st = FilterChipState::new().focused(Some(FilterChipPart::Face));
    host.handle(&mut st, KeyPress::new(Key::Enter));
    host.handle(&mut st, KeyPress::new(Key::Char('1')));
    host.handle(&mut st, KeyPress::new(Key::Char('0')));
    assert_eq!(
        host.handle(&mut st, KeyPress::new(Key::Enter)),
        FilterChipEvent::Changed
    );
    assert_eq!(st.selected, vec!["node-10".to_string()]);
    // With neither options nor an editor a press is the app's.
    let plain = FilterChip::new(&look, "Took");
    let mut st = FilterChipState::new().focused(Some(FilterChipPart::Face));
    assert_eq!(plain.handle(&mut st, KeyPress::new(Key::Enter)), FilterChipEvent::Open);
}

#[test]
fn a_chip_with_a_menu_opens_it_under_itself() {
    use sokkel_tui::{Chip, ChipPart, Item, MenuEvent, MenuState, PopupRow};
    let look = look();
    let chip = Chip::new(&look, "ada")
        .menu([
            PopupRow::Item(Item::new("Assign to grace")),
            PopupRow::Item(Item::new("Unassign")),
        ])
        .focused(Some(ChipPart::Face));
    let mut st = MenuState::default();
    assert_eq!(chip.menu_key(&mut st, KeyPress::new(Key::Down)), MenuEvent::Opened);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 8));
    let at = Rect::new(2, 0, chip.width(), 1);
    ratatui::widgets::Widget::render(&chip, at, &mut buf);
    chip.render_menu(buf.area, at, &mut buf, &st);
    let text = snapshot::text(&buf);
    assert!(text.lines().next().unwrap().contains("ada ▾"), "{text}");
    assert!(text.lines().nth(2).unwrap().contains("Assign to grace"), "{text}");
    chip.menu_key(&mut st, KeyPress::new(Key::Down));
    assert_eq!(
        chip.menu_key(&mut st, KeyPress::new(Key::Enter)),
        MenuEvent::Action(1, None)
    );
}
