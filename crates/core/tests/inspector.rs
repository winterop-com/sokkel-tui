//! The inspector's parts, from sokkel-design's scene editor round: the segmented control, the
//! number field, the slider field, the vector field, the reference field, the property row, the
//! component section and the schema form.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use ratatui::widgets::StatefulWidget;
use sokkel_tui::{
    ComponentSection, Key, KeyPress, Look, NumberEvent, NumberField, NumberFocus, NumberFormat, NumberHit, NumberState,
    NumberWords, Pointer, PointerKind, PropertyGroup, Reference, ReferenceEvent, ReferenceField, ReferenceFocus,
    ReferenceState, RowEvent, Scheme, SectionEvent, SectionFocus, SectionState, Segment, Segmented, SegmentedEvent,
    SegmentedOptionWidth, SegmentedState, SegmentedVariant, SliderEvent, SliderField, SliderFocus, SliderState,
    VectorEvent, VectorField, VectorState,
    popup::{Item, PopupRow},
    read_number, snapshot, step_number, write_number,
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
    Pointer::new(PointerKind::Press, Position::new(x, y))
}

fn pointer(kind: PointerKind, x: u16, y: u16) -> Pointer {
    Pointer::new(kind, Position::new(x, y))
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
fn segmented_option_width_content_sizes_each_option_to_its_own_face() {
    let look = look();
    let s = runs(&look).option_width(SegmentedOptionWidth::Content);
    // "All 42" 6, "Failed 1" 8, "Queued" 6, each with a column either side.
    assert_eq!(s.width(), 8 + 10 + 8 + 2 + 2);
    let mut st = SegmentedState::new();
    buffer(40, 1, |f| f.render_stateful_widget(&s, Rect::new(0, 0, 40, 1), &mut st));
    let widths: Vec<u16> = st.areas().iter().map(|r| r.width).collect();
    assert_eq!(widths, vec![8, 10, 8]);
    // Stretched, every option grows by the same amount, so the room around each label stays equal.
    let filled = runs(&look).option_width(SegmentedOptionWidth::Content).fill(true);
    buffer(40, 1, |f| {
        f.render_stateful_widget(&filled, Rect::new(0, 0, 40, 1), &mut st)
    });
    let widths: Vec<u16> = st.areas().iter().map(|r| r.width).collect();
    // 36 columns inside the frame's four cells, 26 taken: each grows by 3, the first by the odd one.
    assert_eq!(widths, vec![12, 13, 11]);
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
fn segmented_md_in_a_narrow_window_is_a_two_wide_grid() {
    use sokkel_tui::SegmentedSize;
    use sokkel_tui::cells::Width;
    let look = look();
    let md = || {
        Segmented::new(
            &look,
            "Schedule",
            ["Hourly", "Nightly", "Weekly", "By hand", "Never"].map(|p| Segment::new(p, p)),
        )
        .size(SegmentedSize::Md)
    };
    // Wide, or sm: one row where it fits.
    assert_eq!(md().window(Width::Wide).height(70), 1);
    assert_eq!(
        md().size(sokkel_tui::SegmentedSize::Sm)
            .window(Width::Narrow)
            .height(70),
        1
    );
    // md below breakpoint-md: two a row, the odd last spanning both, even where one row fits.
    let grid = md().window(Width::Narrow);
    assert!(grid.is_grid());
    assert_eq!(grid.lines(70), vec![vec![0, 1], vec![2, 3], vec![4]]);
    let mut st = SegmentedState::new();
    buffer(40, 3, |f| {
        f.render_stateful_widget(&grid, Rect::new(0, 0, 40, 3), &mut st)
    });
    // A row's two halves share the room less the ends and the cell between.
    assert_eq!((st.areas()[0].width, st.areas()[1].width), (19, 18));
    assert_eq!(st.areas()[4].width, 38, "the odd last spans both");
    assert_eq!(st.areas()[4].y, 2);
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

// The slider field.

#[test]
fn slider_keys_step_and_clamp() {
    let look = look();
    let s = SliderField::new(&look, "Workers", 6.0).min(1.0).max(16.0);
    let mut st = SliderState::new().focused(SliderFocus::Thumb);
    assert_eq!(s.handle(&mut st, key(Key::Right)), SliderEvent::ValueChange(7.0));
    assert_eq!(s.handle(&mut st, key(Key::Down)), SliderEvent::ValueChange(5.0));
    assert_eq!(s.handle(&mut st, key(Key::PageUp)), SliderEvent::ValueChange(16.0));
    assert_eq!(s.handle(&mut st, key(Key::Home)), SliderEvent::ValueChange(1.0));
    let top = SliderField::new(&look, "Workers", 16.0).min(1.0).max(16.0);
    // At its bound the key is still the slider's: nothing changes.
    assert_eq!(top.handle(&mut st, key(Key::Right)), SliderEvent::Moved);
    // Not editable: Tab leaves the thumb.
    assert_eq!(s.handle(&mut st, key(Key::Tab)), SliderEvent::Ignored);
    let disabled = SliderField::new(&look, "Workers", 6.0).disabled(true);
    assert_eq!(disabled.handle(&mut st, key(Key::Right)), SliderEvent::Ignored);
}

#[test]
fn slider_editable_box_reads_typed_numbers() {
    let look = look();
    let s = SliderField::new(&look, "Timeout", 90.0)
        .max(600.0)
        .unit("s")
        .inline(true)
        .editable(true);
    let mut st = SliderState::new().focused(SliderFocus::Thumb);
    assert_eq!(s.handle(&mut st, key(Key::Tab)), SliderEvent::Moved);
    assert_eq!(st.focus, SliderFocus::Box);
    assert_eq!(s.handle(&mut st, key(Key::Backspace)), SliderEvent::ValueChange(9.0));
    let s = SliderField::new(&look, "Timeout", 9.0)
        .max(600.0)
        .unit("s")
        .inline(true)
        .editable(true);
    assert_eq!(s.handle(&mut st, key(Key::Char('2'))), SliderEvent::ValueChange(92.0));
    assert_eq!(s.handle(&mut st, key(Key::BackTab)), SliderEvent::Moved);
    assert_eq!(st.focus, SliderFocus::Thumb);
}

#[test]
fn slider_draws_stacked_and_inline() {
    let look = look();
    let s = SliderField::new(&look, "Workers", 6.0)
        .min(1.0)
        .max(16.0)
        .help("How many at once.");
    assert_eq!(s.height(40), 3);
    let buf = buffer(40, 3, |f| {
        f.render_stateful_widget(&s, f.area(), &mut SliderState::new())
    });
    assert!(row(&buf, 0).starts_with("Workers"));
    assert!(row(&buf, 0).trim_end().ends_with('6'));
    assert!(row(&buf, 1).contains('\u{25cf}'), "the thumb: {:?}", row(&buf, 1));
    assert_eq!(row(&buf, 2).trim_end(), "How many at once.");
    let inline = SliderField::new(&look, "Rate", 25.0).unit("%").inline(true);
    assert_eq!(inline.height(40), 1);
    let buf = buffer(40, 1, |f| {
        f.render_stateful_widget(&inline, f.area(), &mut SliderState::new())
    });
    assert!(row(&buf, 0).trim_end().ends_with("25 %"), "{:?}", row(&buf, 0));
}

#[test]
fn slider_press_on_the_track_moves_the_thumb() {
    let look = look();
    let s = SliderField::new(&look, "Rate", 0.0).inline(true);
    let mut st = SliderState::new();
    let _ = buffer(40, 1, |f| s.render(f.area(), f.buffer_mut(), &mut st));
    let track = st.track_area().expect("a track");
    match s.pointer(&mut st, press(track.right() - 1, track.y)) {
        SliderEvent::ValueChange(v) => assert_eq!(v, 100.0),
        other => panic!("{other:?}"),
    }
    assert_eq!(st.focus, SliderFocus::Thumb);
}

// The vector field.

#[test]
fn vector_axes_tab_step_and_keep_their_number() {
    let look = look();
    let v = VectorField::new(&look, "Backoff", &[5.0, 30.0, 120.0]).step(1.0);
    let mut st = VectorState::new().focused(0);
    assert_eq!(
        v.handle(&mut st, key(Key::Up)),
        VectorEvent::ValueChange(vec![6.0, 30.0, 120.0])
    );
    assert_eq!(v.handle(&mut st, key(Key::Tab)), VectorEvent::Moved);
    assert_eq!(st.focus, Some(1));
    assert_eq!(v.handle(&mut st, key(Key::Tab)), VectorEvent::Moved);
    assert_eq!(v.handle(&mut st, key(Key::Tab)), VectorEvent::Ignored);
    // Emptied, an axis keeps its number: a vector holds no none.
    let mut values = vec![5.0, 30.0, 120.0];
    let mut st = VectorState::new().focused(2);
    for _ in 0..3 {
        let v = VectorField::new(&look, "Backoff", &values);
        if let VectorEvent::ValueChange(next) = v.handle(&mut st, key(Key::Backspace)) {
            values = next;
        }
    }
    assert_eq!(st.axis(2).typed(), Some(""));
    assert_eq!(values, [5.0, 30.0, 1.0], "the emptied axis keeps its last number");
    let v = VectorField::new(&look, "Backoff", &values);
    assert_eq!(v.handle(&mut st, key(Key::BackTab)), VectorEvent::Moved);
    assert_eq!(st.axis(2).typed(), None, "left, it is written again");
}

#[test]
fn vector_wraps_by_its_axes() {
    let look = look();
    let three = VectorField::new(&look, "Backoff", &[5.0, 30.0, 120.0]);
    assert_eq!(three.height(60), 1);
    assert_eq!(three.height(20), 3);
    let four = VectorField::new(&look, "Weights", &[1.0, 0.5, 0.25, 0.0]);
    assert_eq!(four.height(30), 2);
    let buf = buffer(60, 1, |f| {
        f.render_stateful_widget(&three, f.area(), &mut VectorState::new())
    });
    let r = row(&buf, 0);
    assert!(r.starts_with(" X  5"), "{r:?}");
    assert!(r.contains(" Y  30") && r.contains(" Z  120"), "{r:?}");
}

// The reference field.

fn jobs() -> Vec<Reference> {
    vec![
        Reference::new("nightly-export", "nightly-export").kind("job"),
        Reference::new("sync-inventory", "sync-inventory").kind("job"),
        Reference::new("rebuild-index", "rebuild-index").kind("job"),
        Reference::new("db1", "db1.example.org").kind("host"),
    ]
}

#[test]
fn reference_draws_its_name_or_none() {
    let look = look();
    let set = ReferenceField::new(&look, Some(jobs()[0].clone()));
    let buf = buffer(30, 1, |f| {
        f.render_stateful_widget(&set, f.area(), &mut ReferenceState::new())
    });
    assert!(row(&buf, 0).contains("nightly-export"));
    assert_eq!(set.stops(), vec![ReferenceFocus::Clear, ReferenceFocus::Pick]);
    let none = ReferenceField::new(&look, None);
    let buf = buffer(30, 1, |f| {
        f.render_stateful_widget(&none, f.area(), &mut ReferenceState::new())
    });
    assert!(row(&buf, 0).contains("None"));
    assert_eq!(none.stops(), vec![ReferenceFocus::Pick]);
    assert!(ReferenceField::new(&look, None).disabled(true).stops().is_empty());
}

#[test]
fn reference_clear_and_pick() {
    let look = look();
    let f = ReferenceField::new(&look, Some(jobs()[0].clone()))
        .options(jobs())
        .accept(["job"]);
    let mut st = ReferenceState::new().focused(ReferenceFocus::Clear);
    assert_eq!(f.handle(&mut st, key(Key::Enter)), ReferenceEvent::ValueChange(None));
    assert_eq!(st.focus, ReferenceFocus::Pick);
    assert_eq!(f.handle(&mut st, key(Key::Enter)), ReferenceEvent::Opened);
    assert!(st.is_open());
    assert_eq!(f.matches(&st).len(), 3, "the host is not a job");
    assert_eq!(f.handle(&mut st, key(Key::Char('d'))), ReferenceEvent::Searched);
    let names: Vec<_> = f.matches(&st).iter().map(|r| r.id.clone()).collect();
    assert_eq!(names, ["rebuild-index"]);
    assert_eq!(
        f.handle(&mut st, key(Key::Enter)),
        ReferenceEvent::ValueChange(Some(jobs()[2].clone()))
    );
    assert!(!st.is_open());
    assert_eq!(st.focus, ReferenceFocus::Pick);
    f.handle(&mut st, key(Key::Enter));
    assert_eq!(f.handle(&mut st, key(Key::Escape)), ReferenceEvent::Closed);
}

#[test]
fn reference_loads_its_things_from_the_app() {
    use sokkel_tui::ReferenceAnswer;
    let look = look();
    let window = Rect::new(0, 0, 50, 20);
    let field = |answer: ReferenceAnswer| ReferenceField::new(&look, None).accept(["job"]).load(answer);
    let draw = |f: &ReferenceField, st: &mut ReferenceState| {
        buffer(50, 20, |fr| {
            fr.render_stateful_widget(f, Rect::new(0, 0, 40, 1), st);
            f.render_list(window, fr.buffer_mut(), st);
        })
    };
    // Opening asks for the first page; typing asks again with the query.
    let mut st = ReferenceState::new().focused(ReferenceFocus::Pick);
    let searching = field(ReferenceAnswer::searching());
    let ask = |query: &str, more| ReferenceEvent::Load {
        query: query.into(),
        more,
    };
    assert_eq!(searching.handle(&mut st, key(Key::Enter)), ask("", false));
    assert!(st.is_open());
    assert_eq!(searching.handle(&mut st, key(Key::Char('n'))), ask("n", false));
    assert_eq!(searching.paste(&mut st, "ight"), ask("night", false));
    let text = snapshot::text(&draw(&searching, &mut st));
    assert!(text.contains("Searching"), "{text}");
    // The answer is shown as given (the kinds it takes), not narrowed again by the words.
    let page = field(ReferenceAnswer::new(jobs()).more(true));
    assert_eq!(page.matches(&st).len(), 3, "the host is not a job");
    let text = snapshot::text(&draw(&page, &mut st));
    assert!(text.contains("sync-inventory") && !text.contains("Searching"), "{text}");
    // Down to the last thing asks for the next page, once.
    assert_eq!(page.handle(&mut st, key(Key::Down)), ReferenceEvent::Marked);
    assert_eq!(page.handle(&mut st, key(Key::Down)), ask("night", true));
    let loading = field(ReferenceAnswer::new(jobs()).more(true).loading_more(true));
    assert_eq!(loading.handle(&mut st, key(Key::Up)), ReferenceEvent::Marked);
    assert_eq!(loading.handle(&mut st, key(Key::Down)), ReferenceEvent::Marked);
    assert!(snapshot::text(&draw(&loading, &mut st)).contains("Loading more"));
    // Failed with nothing listed: said with its retry, which Enter and a press ask again.
    let failed = field(ReferenceAnswer::failed());
    let text = snapshot::text(&draw(&failed, &mut st));
    assert!(
        text.contains("The search did not answer.") && text.contains("↻ │"),
        "the retry's glyph alone where narrow: {text}"
    );
    assert_eq!(
        failed.tip(&st).map(|t| t.words),
        Some("The search did not answer. Try again".into())
    );
    assert_eq!(failed.handle(&mut st, key(Key::Enter)), ask("night", false));
    let note = (0..20u16)
        .find(|&y| row(&draw(&failed, &mut st), y).contains("did not answer"))
        .unwrap();
    assert_eq!(failed.pointer(&mut st, window, press(10, note)), ask("night", false));
    // Answered with nothing: Nothing matches.
    let none = field(ReferenceAnswer::new([]));
    assert!(snapshot::text(&draw(&none, &mut st)).contains("Nothing matches."));
    // Choosing from the answer sets the value: the highlight is where it was left.
    let page = field(ReferenceAnswer::new(jobs()));
    assert_eq!(
        page.handle(&mut st, key(Key::Enter)),
        ReferenceEvent::ValueChange(Some(jobs()[2].clone()))
    );
}

#[test]
fn reference_takes_a_drop_of_its_kinds() {
    let look = look();
    let f = ReferenceField::new(&look, None).accept(["job"]);
    assert_eq!(f.dropped(&jobs()[3]), ReferenceEvent::Ignored);
    assert_eq!(
        f.dropped(&jobs()[1]),
        ReferenceEvent::ValueChange(Some(jobs()[1].clone()))
    );
    let over = f.clone().drop_over(Some(jobs()[1].clone()));
    let buf = buffer(40, 1, |fr| {
        fr.render_stateful_widget(&over, fr.area(), &mut ReferenceState::new())
    });
    assert!(
        row(&buf, 0).contains("Drop to set sync-inventory"),
        "{:?}",
        row(&buf, 0)
    );
}

// The property row and the component section.

#[test]
fn property_rows_share_their_label_column() {
    let look = look();
    let group = PropertyGroup::new(&look);
    assert_eq!(group.label_columns(), 11);
    let r = group.row("A label longer than its column");
    let area = Rect::new(0, 0, 40, 1);
    assert_eq!(r.control_area(area), Rect::new(12, 0, 28, 1));
    let buf = buffer(40, 1, |f| f.render_widget(&r, area));
    assert_eq!(row(&buf, 0).trim_end(), "A label lo\u{2026}");
    assert_eq!(r.pointer(area, press(2, 0)), RowEvent::FocusControl);
    let scrub = group.row("Attempts").scrub(true);
    assert_eq!(scrub.pointer(area, press(2, 0)), RowEvent::Ignored);
    let buf = buffer(40, 1, |f| f.render_widget(&scrub, area));
    assert!(buf[(0, 0)].modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn component_section_folds_turns_off_and_opens_its_menu() {
    let look = look();
    let menu = [PopupRow::Item(Item::new("Reset")), PopupRow::Item(Item::new("Remove"))];
    let s = ComponentSection::new(&look, "Retry policy")
        .enabled(Some(true))
        .menu(menu);
    assert_eq!(
        s.stops(),
        vec![SectionFocus::Chevron, SectionFocus::Box, SectionFocus::Menu]
    );
    assert_eq!(s.height(3), 5);
    assert_eq!(s.clone().open(false).height(3), 2);
    let mut st = SectionState::new().focused(SectionFocus::Chevron);
    assert_eq!(s.handle(&mut st, key(Key::Enter)), SectionEvent::OpenChange(false));
    assert_eq!(s.handle(&mut st, key(Key::Tab)), SectionEvent::Moved);
    assert_eq!(
        s.handle(&mut st, key(Key::Char(' '))),
        SectionEvent::EnabledChange(false)
    );
    assert_eq!(s.handle(&mut st, key(Key::Tab)), SectionEvent::Moved);
    assert_eq!(s.handle(&mut st, key(Key::Enter)), SectionEvent::MenuOpened);
    assert_eq!(s.handle(&mut st, key(Key::Enter)), SectionEvent::MenuAction(0));

    let area = Rect::new(0, 0, 40, 5);
    let mut st = SectionState::new();
    let buf = buffer(40, 5, |f| s.render(area, f.buffer_mut(), &mut st));
    assert!(row(&buf, 0).contains("Retry policy"));
    assert_eq!(s.body_area(area), Rect::new(1, 1, 38, 3));
    // A press on the header's title folds it.
    assert_eq!(s.pointer(&mut st, area, press(12, 0)), SectionEvent::OpenChange(false));
    assert_eq!(
        s.pointer(&mut st, area, press(3, 0)),
        SectionEvent::EnabledChange(false)
    );
}
