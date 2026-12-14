//! The inspector's parts, from sokkel-design's scene editor round: the segmented control, the
//! number field, the slider field, the vector field, the reference field, the property row, the
//! component section and the schema form.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    Key, KeyPress, Look, NumberEvent, NumberField, NumberFocus, NumberFormat, NumberHit, NumberState, NumberWords,
    Pointer, PointerKind, Scheme, Segment, Segmented, SegmentedEvent, SegmentedState, SegmentedVariant, read_number,
    snapshot, step_number, write_number,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn buffer(w: u16, h: u16, draw: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(draw).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn press(x: u16, y: u16) -> Pointer {
    Pointer {
        kind: PointerKind::Press,
        at: Position::new(x, y),
    }
}

fn pointer(kind: PointerKind, x: u16, y: u16) -> Pointer {
    Pointer {
        kind,
        at: Position::new(x, y),
    }
}

// Segmented.

fn runs(look: &Look) -> Segmented<'_> {
    Segmented::new(
        look,
        "Runs",
        [
            Segment::new("all", "All").count(42),
            Segment::new("failed", "Failed").count(1),
            Segment::new("queued", "Queued")
                .disabled(true)
                .hint("Nothing is queued"),
        ],
    )
    .value(Some("all"))
}

#[test]
fn segmented_options_share_the_widest_face() {
    let look = look();
    let s = runs(&look);
    // "Failed 1" is the widest face, 8 columns, and a column each side: 10 an option, a cell at
    // each end and one between each two.
    assert_eq!(s.width(), 3 * 10 + 2 + 2);
    let mut st = SegmentedState::new();
    let buf = buffer(40, 1, |f| f.render_stateful_widget(&s, Rect::new(1, 0, 38, 1), &mut st));
    let g = look.glyphs();
    assert_eq!(
        row(&buf, 0).trim_end(),
        format!(" {}  All 42    Failed 1    Queued  {}", g.edge_start, g.edge_end)
    );
    assert_eq!(st.areas()[0], Rect::new(2, 0, 10, 1));
}

#[test]
fn segmented_tint_has_no_ends_and_outline_draws_dividers() {
    let look = look();
    let tint = runs(&look).variant(SegmentedVariant::Tint);
    assert_eq!(tint.width(), 3 * 10 + 2);
    let outline = runs(&look).variant(SegmentedVariant::Outline);
    let mut st = SegmentedState::new();
    let buf = buffer(40, 1, |f| {
        f.render_stateful_widget(&outline, Rect::new(0, 0, 40, 1), &mut st)
    });
    let down = look.box_glyphs("radius-control").down;
    assert_eq!(buf[(11, 0)].symbol(), down);
    assert_eq!(buf[(22, 0)].symbol(), down);
}

#[test]
fn segmented_focus_rings_the_option_and_tab_takes_an_off_one() {
    let look = look();
    let s = runs(&look);
    let mut st = SegmentedState::new().focused(1);
    let buf = buffer(40, 1, |f| f.render_stateful_widget(&s, Rect::new(0, 0, 40, 1), &mut st));
    let g = look.glyphs();
    let r = st.areas()[1];
    assert_eq!(buf[(r.x - 1, 0)].symbol(), g.ring_start);
    assert_eq!(buf[(r.right(), 0)].symbol(), g.ring_end);
    assert_eq!(s.handle(&mut st, key(Key::Tab)), SegmentedEvent::Moved);
    assert_eq!(st.focus, Some(2), "an off option is still a stop");
    assert_eq!(s.tip(&st).as_deref(), Some("Runs: Queued, Nothing is queued"));
    assert_eq!(
        s.handle(&mut st, key(Key::Enter)),
        SegmentedEvent::Ignored,
        "an off option is not chosen"
    );
    assert_eq!(
        s.handle(&mut st, key(Key::Tab)),
        SegmentedEvent::Ignored,
        "past the last it is the app's"
    );
    assert_eq!(s.handle(&mut st, key(Key::BackTab)), SegmentedEvent::Moved);
    assert_eq!(
        s.handle(&mut st, key(Key::Char(' '))),
        SegmentedEvent::ValueChange("failed".into())
    );
}

#[test]
fn segmented_chosen_paints_and_reverse_without_color() {
    let look = look();
    let s = runs(&look).variant(SegmentedVariant::Solid);
    let mut st = SegmentedState::new();
    let buf = buffer(40, 1, |f| f.render_stateful_widget(&s, Rect::new(0, 0, 40, 1), &mut st));
    let r = st.areas()[0];
    let ground = look.paint("segmented.solid.chosen.container", "ground").unwrap();
    assert_eq!(buf[(r.x + 1, 0)].bg, look.terminal(ground));
    let bare = look.clone().with_depth(sokkel_tui::Depth::None);
    let s = runs(&bare);
    let buf = buffer(40, 1, |f| f.render_stateful_widget(&s, Rect::new(0, 0, 40, 1), &mut st));
    assert!(buf[(r.x + 1, 0)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn segmented_wraps_into_even_rows_and_fill_stretches() {
    let look = look();
    let s = Segmented::new(
        &look,
        "Project",
        ["harbor", "juniper", "larkspur", "tidevann", "archive"].map(|p| Segment::new(p, p)),
    );
    assert_eq!(s.height(60), 1);
    let lines = s.lines(30);
    assert_eq!(lines, vec![vec![0, 1], vec![2, 3], vec![4]]);
    let mut st = SegmentedState::new();
    buffer(30, 3, |f| f.render_stateful_widget(&s, Rect::new(0, 0, 30, 3), &mut st));
    assert_eq!(st.areas()[4].width, 28, "a row alone shares the room");
    let filled = runs(&look).fill(true);
    buffer(50, 1, |f| {
        f.render_stateful_widget(&filled, Rect::new(0, 0, 50, 1), &mut st)
    });
    let total: u16 = st.areas().iter().map(|r| r.width).sum();
    assert_eq!(total + 4, 50);
}

#[test]
fn segmented_disabled_takes_no_stop_and_an_icon_alone_keeps_its_width() {
    let look = look();
    let s = runs(&look).disabled(true);
    assert!(s.stops().is_empty());
    let mut st = SegmentedState::new().focused(0);
    assert_eq!(s.handle(&mut st, key(Key::Enter)), SegmentedEvent::Ignored);
    let s = Segmented::new(
        &look,
        "View",
        [
            Segment::new("table", "Table").icon("T"),
            Segment::new("grid", "Grid").icon_only("G").hint("Grid"),
        ],
    );
    assert_eq!(
        s.width(),
        9 + 3 + 3,
        "Table's face and pads, the icon alone and its pads, the cells"
    );
    let mut st = SegmentedState::new();
    buffer(30, 1, |f| f.render_stateful_widget(&s, Rect::new(0, 0, 30, 1), &mut st));
    let x = st.areas()[1].x;
    assert_eq!(
        s.pointer(&mut st, press(x, 0)),
        SegmentedEvent::ValueChange("grid".into())
    );
}

// The number field.

#[test]
fn numbers_read_write_and_step_as_the_web_does() {
    assert_eq!(read_number("1 250.5"), Some(1250.5));
    assert_eq!(read_number("\u{2212}3"), Some(-3.0));
    assert_eq!(read_number("1e-7"), Some(1e-7));
    assert_eq!(read_number(".5"), Some(0.5));
    assert_eq!(read_number("1,5"), None);
    assert_eq!(read_number("abc"), None);
    assert_eq!(write_number(30.0), "30");
    assert_eq!(write_number(0.25), "0.25");
    assert_eq!(step_number(Some(7.0), 1, 5.0, None, None), 10.0);
    assert_eq!(step_number(Some(7.0), -1, 5.0, None, None), 5.0);
    assert_eq!(step_number(Some(0.1), 1, 0.1, None, None), 0.2);
    assert_eq!(
        step_number(None, 1, 1.0, Some(3.0), None),
        3.0,
        "no number starts from 0, in bounds"
    );
    assert_eq!(step_number(Some(9.0), 10, 1.0, None, Some(12.0)), 12.0);
}

#[test]
fn number_words_are_the_specs() {
    let w = NumberWords::default();
    assert_eq!(w.by_id("numberField.unreadable"), Some("Enter a number"));
    assert_eq!(w.by_id("numberField.use"), Some("Use {bound}"));
    assert_eq!(w.by_id("increase"), Some("Increase"));
}

#[test]
fn number_field_draws_prefix_number_suffix_and_stepper() {
    let look = look();
    let f = NumberField::new(&look, "Budget", Some(500.0))
        .prefix("$")
        .suffix("kr")
        .stepper(true);
    let mut st = NumberState::new();
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    let g = look.glyphs();
    assert_eq!(row(&buf, 0).trim_end(), "Budget");
    assert_eq!(
        row(&buf, 1),
        format!(
            "{}$ 500{}kr {} {}{}",
            g.edge_start,
            " ".repeat(17),
            g.minus,
            g.plus,
            g.edge_end
        )
    );
    assert_eq!(f.height(30), 2);
}

#[test]
fn number_field_steps_by_the_keys_within_bounds() {
    let look = look();
    let f = NumberField::new(&look, "Timeout", Some(30.0)).min(1.0).max(40.0);
    let mut st = NumberState::new().focused(NumberFocus::Input);
    assert_eq!(f.handle(&mut st, key(Key::Up)), NumberEvent::ValueChange(Some(31.0)));
    assert_eq!(
        f.handle(&mut st, key(Key::PageUp)),
        NumberEvent::ValueChange(Some(40.0))
    );
    assert_eq!(
        f.handle(&mut st, KeyPress::shift(Key::Down)),
        NumberEvent::ValueChange(Some(20.0)),
        "ten steps with Shift"
    );
}

#[test]
fn number_field_reads_what_is_typed_at_once_and_says_the_rest_when_left() {
    let look = look();
    let f = NumberField::new(&look, "Workers", Some(4.0)).integer(true);
    let mut st = NumberState::new().focused(NumberFocus::Input);
    assert_eq!(f.handle(&mut st, key(Key::Backspace)), NumberEvent::ValueChange(None));
    let f = NumberField::new(&look, "Workers", None).integer(true);
    assert_eq!(
        f.handle(&mut st, key(Key::Char('8'))),
        NumberEvent::ValueChange(Some(8.0))
    );
    let f = NumberField::new(&look, "Workers", Some(8.0)).integer(true);
    assert_eq!(f.handle(&mut st, key(Key::Char('.'))), NumberEvent::Edited);
    assert_eq!(
        f.handle(&mut st, key(Key::Char('5'))),
        NumberEvent::Edited,
        "a fraction is not taken"
    );
    assert!(f.all_issues(&st).is_empty(), "not said while typing");
    assert_eq!(f.handle(&mut st, key(Key::Tab)), NumberEvent::Unreadable);
    let issues = f.all_issues(&st);
    assert_eq!(issues[0].text, "Enter a whole number");
    assert_eq!(issues[0].detail.as_deref(), Some("As in 1250."));
    assert_eq!(st.focus, NumberFocus::Mark, "the mark is the next stop");
}

#[test]
fn number_field_out_of_bounds_is_said_with_its_action() {
    let look = look();
    let f = NumberField::new(&look, "Retry after", Some(4000.0)).max(3600.0);
    let mut st = NumberState::new();
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    assert!(row(&buf, 1).contains(look.glyphs().issue_critical));
    let issues = f.all_issues(&st);
    assert_eq!(issues[0].text, "Enter 3600 or less");
    assert_eq!(issues[0].actions, vec!["Use 3600".to_string()]);
    st.focus = NumberFocus::Mark;
    assert_eq!(f.handle(&mut st, key(Key::Enter)), NumberEvent::IssuesOpened);
    assert!(f.popover(&st).is_some());
    assert_eq!(
        f.handle(&mut st, key(Key::Enter)),
        NumberEvent::ValueChange(Some(3600.0)),
        "Enter on the open mark takes its action"
    );
    // Bare, the field's own issue goes to the app alone.
    let bare = NumberField::new(&look, "Retry after", Some(4000.0))
        .max(3600.0)
        .bare(true);
    let mut st = NumberState::new();
    buffer(30, 1, |fr| {
        fr.render_stateful_widget(&bare, Rect::new(0, 0, 30, 1), &mut st)
    });
    assert!(bare.all_issues(&st).is_empty());
    assert!(bare.own_issue(&st).is_some());
}

#[test]
fn number_field_stepper_is_shut_at_its_bound_and_never_a_stop() {
    let look = look();
    let f = NumberField::new(&look, "Budget", Some(500.0)).max(500.0).stepper(true);
    let mut st = NumberState::new();
    buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    assert!(
        !st.areas().iter().any(|(h, _)| *h == NumberHit::Increase),
        "shut at max"
    );
    let minus = st.areas().iter().find(|(h, _)| *h == NumberHit::Decrease).unwrap().1;
    assert_eq!(
        f.pointer(&mut st, press(minus.x, minus.y)),
        NumberEvent::ValueChange(Some(499.0))
    );
    assert_eq!(f.stops(&st), vec![NumberFocus::Input]);
}

#[test]
fn number_field_scrubs_by_its_label_a_step_a_column() {
    let look = look();
    let f = NumberField::new(&look, "Opacity", Some(0.5))
        .step(0.1)
        .min(0.0)
        .max(1.0)
        .scrub(true);
    let mut st = NumberState::new();
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    assert!(
        buf[(0, 0)].modifier.contains(Modifier::UNDERLINED),
        "the handle is underlined"
    );
    assert_eq!(f.pointer(&mut st, press(2, 0)), NumberEvent::ScrubStarted);
    assert_eq!(
        f.pointer(&mut st, pointer(PointerKind::Drag, 5, 0)),
        NumberEvent::ValueChange(Some(0.8))
    );
    assert!(st.is_scrubbing());
    assert_eq!(
        f.pointer(&mut st, pointer(PointerKind::Drag, 40, 0)),
        NumberEvent::ValueChange(Some(1.0)),
        "a drag to the end reaches the bound"
    );
    assert_eq!(
        f.pointer(&mut st, pointer(PointerKind::Release, 40, 0)),
        NumberEvent::Ignored
    );
    // A press and a release in place focuses the input.
    assert_eq!(f.pointer(&mut st, press(2, 0)), NumberEvent::ScrubStarted);
    assert_eq!(
        f.pointer(&mut st, pointer(PointerKind::Release, 2, 0)),
        NumberEvent::Moved
    );
    assert_eq!(st.focus, NumberFocus::Input);
    // Read only, the label does not scrub.
    let ro = NumberField::new(&look, "Opacity", Some(0.5))
        .scrub(true)
        .read_only(true);
    assert!(!ro.scrubs());
}

#[test]
fn number_field_writes_in_its_format_once_left() {
    let look = look();
    let comma = NumberFormat::new(
        |v| format!("{v}").replace('.', ","),
        |t| read_number(&t.replace(',', ".")),
    );
    let f = NumberField::new(&look, "Ratio", Some(1.5)).format(comma.clone());
    let st = NumberState::new();
    assert_eq!(f.shown(&st), "1,5");
    let mut st = st.focused(NumberFocus::Input);
    st.set_typed("2,25");
    assert_eq!(f.handle(&mut st, key(Key::Enter)), NumberEvent::Ignored);
    let f = NumberField::new(&look, "Ratio", Some(2.25)).format(comma);
    assert_eq!(f.shown(&st), "2,25");
}
