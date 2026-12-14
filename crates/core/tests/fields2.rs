//! The second batch of fields: yes-no, time, date, computed, secret and color fields, the
//! repeated group, the period picker, the tree select and the code editor.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    ActiveLine, Charset, Clock, CodeEditor, CodeEditorWords, ColorEvent, ColorField, ColorFocus, ColorState,
    ComputedField, DateEvent, DateField, DateFocus, DateState, Day, EditorEvent, EditorState, EditorVariant, Key,
    KeyPress, Language, Look, Mark, MarkTone, PeriodEvent, PeriodFocus, PeriodPicker, PeriodState, PeriodType,
    PeriodWords, Pointer, PointerKind, RepeatedEvent, RepeatedFocus, RepeatedGroup, RepeatedState, RequiredMark,
    Scheme, SecretEvent, SecretField, SecretFocus, SecretState, TimeEvent, TimeField, TimeFocus, TimeState, TreeEvent,
    TreeFocus, TreeNode, TreeSelect, TreeState, YesNoEvent, YesNoField, YesNoFocus, YesNoState, snapshot,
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

fn typed<E>(mut handle: impl FnMut(KeyPress) -> E, s: &str) {
    for c in s.chars() {
        handle(key(Key::Char(c)));
    }
}

// Yes-no field.

#[test]
fn yes_no_draws_the_choice_and_says_unanswered() {
    let look = look();
    let f = YesNoField::new(&look, "Retry failed runs", None);
    let mut st = YesNoState::new();
    let buf = buffer(40, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 38, 2), &mut st)
    });
    let g = look.glyphs();
    assert_eq!(row(&buf, 0).trim(), "Retry failed runs");
    assert_eq!(
        row(&buf, 1).trim_end(),
        format!(" {}  Yes   No  {} Not answered", g.edge_start, g.edge_end)
    );
    assert_eq!(f.height(38), 2, "the label and the choice, one row each");
    assert_eq!(
        buf[(1, 1)].fg,
        look.terminal(look.paint("yes-no-field.base.rest.choice", "edge").unwrap())
    );
    assert_eq!(
        buf[(25, 1)].fg,
        look.terminal(look.paint("yes-no-field.base.rest.unanswered", "ink").unwrap()),
        "the unanswered words in their paint"
    );
}

#[test]
fn yes_no_answers_and_clears_from_the_keys() {
    let look = look();
    let f = YesNoField::new(&look, "Notify grace", Some(true));
    let mut st = YesNoState::new().focused(YesNoFocus::Yes);
    assert_eq!(f.stops(), vec![YesNoFocus::Yes, YesNoFocus::No, YesNoFocus::Clear]);
    assert_eq!(f.handle(&mut st, key(Key::Tab)), YesNoEvent::Moved);
    assert_eq!(
        f.handle(&mut st, key(Key::Char(' '))),
        YesNoEvent::ValueChange(Some(false))
    );
    f.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, YesNoFocus::Clear);
    assert_eq!(f.handle(&mut st, key(Key::Enter)), YesNoEvent::ValueChange(None));
    assert_eq!(
        st.focus,
        YesNoFocus::Yes,
        "focus back on the first option once Clear goes"
    );
    // Past the last stop Tab is the app's.
    let f = YesNoField::new(&look, "Notify grace", None);
    let mut st = YesNoState::new().focused(YesNoFocus::No);
    assert_eq!(f.handle(&mut st, key(Key::Tab)), YesNoEvent::Ignored);
}

#[test]
fn yes_no_chosen_is_bold_on_its_ground_and_required_has_no_clear() {
    let look = look();
    let f = YesNoField::new(&look, "Keep the export", Some(true)).required(RequiredMark::Star);
    assert!(!f.stops().contains(&YesNoFocus::Clear));
    let mut st = YesNoState::new();
    let buf = buffer(40, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 40, 2), &mut st)
    });
    let yes = buf[(3, 1)].clone();
    assert_eq!(yes.symbol(), "Y");
    assert!(yes.modifier.contains(Modifier::BOLD));
    assert_eq!(
        yes.bg,
        look.terminal(look.paint("yes-no-field.base.chosen.option", "ground").unwrap())
    );
    assert!(!row(&buf, 1).contains("Clear"));
    // Yes only.
    let f = YesNoField::new(&look, "Archive harbor", None).yes_only(true);
    assert_eq!(f.stops(), vec![YesNoFocus::Yes]);
}

#[test]
fn yes_no_a_press_answers() {
    let look = look();
    let f = YesNoField::new(&look, "Notify grace", None);
    let mut st = YesNoState::new();
    buffer(40, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 40, 2), &mut st)
    });
    let (_, no) = st.areas().iter().find(|(s, _)| *s == YesNoFocus::No).copied().unwrap();
    let ev = f.pointer(
        &mut st,
        Pointer {
            at: Position::new(no.x + 1, no.y),
            kind: PointerKind::Press,
        },
    );
    assert_eq!(ev, YesNoEvent::ValueChange(Some(false)));
}

// Computed field.

#[test]
fn computed_draws_the_value_the_hint_and_the_why() {
    let look = look();
    let f = ComputedField::new(&look, "Rows per run", Some("1,240"), "The rows imported by the runs.")
        .unit("rows")
        .formula("imported / finished");
    assert_eq!(f.stops(), 0, "never a stop");
    assert_eq!(f.height(40), 4);
    let buf = buffer(40, 4, |fr| fr.render_widget(&f, Rect::new(0, 0, 40, 4)));
    assert!(row(&buf, 0).starts_with("Rows per run worked out"));
    assert!(row(&buf, 1).contains("1,240 rows"));
    assert!(row(&buf, 2).starts_with("= The rows imported"));
    assert!(row(&buf, 3).starts_with("  imported / finished"));
    assert_eq!(
        buf[(13, 0)].fg,
        look.terminal(look.paint("computed-field.base.rest.hint", "ink").unwrap())
    );
    assert_eq!(
        buf[(5, 1)].bg,
        look.terminal(look.paint("computed-field.base.rest.control", "ground").unwrap())
    );
    let pending = ComputedField::new(&look, "Disk left", None::<String>, "Why.");
    let buf = buffer(60, 3, |fr| fr.render_widget(&pending, Rect::new(0, 0, 60, 3)));
    assert!(row(&buf, 1).contains("Worked out once the answers it reads are given"));
}

// Secret field.

#[test]
fn secret_masks_what_is_typed_and_reveals_it() {
    let look = look();
    let f = SecretField::new(&look, "Token");
    let mut st = SecretState::new().focused(SecretFocus::Input);
    typed(|k| f.handle(&mut st, k), "hunter2");
    assert_eq!(f.value(&st), Some("hunter2"));
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    let mask = look.glyphs().mask;
    assert!(row(&buf, 1).contains(&mask.repeat(7)));
    assert!(!row(&buf, 1).contains("hunter2"), "never on screen while hidden");
    assert_eq!(f.handle(&mut st, key(Key::Tab)), SecretEvent::Moved);
    assert_eq!(st.focus, SecretFocus::Reveal);
    assert_eq!(f.tip(&st).unwrap().words, "Show");
    assert_eq!(f.handle(&mut st, key(Key::Enter)), SecretEvent::Shown(true));
    assert_eq!(f.tip(&st).unwrap().words, "Hide");
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    assert!(row(&buf, 1).contains("hunter2"));
}

#[test]
fn secret_sealed_says_when_and_replace_opens_it() {
    let look = look();
    let f = SecretField::new(&look, "Token").sealed(true).set_when("3 days ago");
    let mut st = SecretState::new().focused(SecretFocus::Replace);
    assert_eq!(f.value(&st), None, "the set secret is never read back");
    assert_eq!(f.stops(&st), vec![SecretFocus::Replace]);
    let buf = buffer(40, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 38, 2), &mut st)
    });
    let r = row(&buf, 1);
    assert!(r.contains(&look.glyphs().mask.repeat(8)), "{r}");
    assert!(r.contains("Set 3 days ago") && r.contains("Replace"), "{r}");
    assert_eq!(f.tip(&st).unwrap().words, "Replace Token, Set 3 days ago");
    assert_eq!(f.handle(&mut st, key(Key::Enter)), SecretEvent::Replacing);
    assert_eq!(st.focus, SecretFocus::Input);
    typed(|k| f.handle(&mut st, k), "new");
    assert_eq!(f.value(&st), Some("new"));
    assert_eq!(f.handle(&mut st, key(Key::Escape)), SecretEvent::Sealed);
    assert_eq!(f.value(&st), None, "what was typed is dropped");
    assert_eq!(st.focus, SecretFocus::Replace);
    // Read only: no Replace, no stop.
    let ro = SecretField::new(&look, "Token").sealed(true).read_only(true);
    assert!(ro.stops(&SecretState::new()).is_empty());
}

#[test]
fn secret_paste_leaves_out_newlines() {
    let look = look();
    let f = SecretField::new(&look, "Token");
    let mut st = SecretState::new().focused(SecretFocus::Input);
    assert_eq!(f.paste(&mut st, "ab\ncd"), SecretEvent::ValueChange);
    assert_eq!(st.typed(), "abcd");
}

// Time field.

#[test]
fn time_reads_what_is_typed_on_either_clock() {
    let look = look();
    let f = TimeField::new(&look, "Starts at", None);
    for (typed, read) in [
        ("930", Some(9 * 3600 + 30 * 60)),
        ("9.30", Some(9 * 3600 + 30 * 60)),
        ("9:30 pm", Some(21 * 3600 + 30 * 60)),
        ("12 am", Some(0)),
        ("14:30", Some(14 * 3600 + 30 * 60)),
        ("25:00", None),
        ("9:7", None),
        ("harbor", None),
    ] {
        assert_eq!(f.read(typed), read, "{typed}");
    }
    let h12 = TimeField::new(&look, "Starts at", None).clock(Clock::H12);
    assert_eq!(h12.write(14 * 3600 + 30 * 60, false), "2:30 PM");
    assert_eq!(f.write(14 * 3600 + 30 * 60, false), "14:30");
}

#[test]
fn time_is_written_again_once_left_and_unreadable_is_said() {
    let look = look();
    let f = TimeField::new(&look, "Starts at", None);
    let mut st = TimeState::new().focused(TimeFocus::Input);
    typed(|k| f.handle(&mut st, k), "930");
    assert_eq!(f.leave(&mut st), TimeEvent::ValueChange(Some("09:30".into())));
    let mut st = TimeState::new().focused(TimeFocus::Input);
    typed(|k| f.handle(&mut st, k), "harbor");
    assert_eq!(f.handle(&mut st, key(Key::Enter)), TimeEvent::Unreadable);
    assert_eq!(f.tip(&st).as_deref(), Some("Error: Enter a time"));
    assert!(f.stops(&st).contains(&TimeFocus::Mark));
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(0, 0, 30, 2), &mut st)
    });
    assert!(row(&buf, 1).contains(look.glyphs().issue_critical));
}

#[test]
fn time_out_of_bounds_is_said_at_once_and_the_list_offers_the_bounds() {
    let look = look();
    let f = TimeField::new(&look, "Ends at", Some("05:00"))
        .min("06:00")
        .max("08:00")
        .step(60);
    let st = TimeState::new();
    let issues = f.all_issues(&st);
    assert_eq!(issues[0].text, "Enter 06:00 or later");
    assert_eq!(issues[0].actions, vec!["Use 06:00".to_string()]);
    assert_eq!(f.times(), vec![6 * 3600, 7 * 3600, 8 * 3600]);
}

#[test]
fn time_list_opens_moves_and_picks() {
    let look = look();
    let f = TimeField::new(&look, "Starts at", Some("09:00")).step(30);
    let mut st = TimeState::new().focused(TimeFocus::Input);
    assert_eq!(
        f.handle(&mut st, key(Key::Down)),
        TimeEvent::Opened,
        "Down opens it: no Alt chord"
    );
    assert_eq!(f.times()[st.highlight()], 9 * 3600, "on the chosen time");
    assert_eq!(f.handle(&mut st, key(Key::Down)), TimeEvent::Marked);
    let buf = buffer(40, 14, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 38, 2), &mut st);
        if let Some(l) = f.list(&st) {
            fr.render_widget(l, fr.area());
        }
    });
    let text = snapshot::text(&buf);
    assert!(text.contains("09:30"), "{text}");
    assert!(
        text.contains(look.glyphs().focus_mark),
        "the focused time takes the focus mark"
    );
    assert_eq!(f.tip(&st).as_deref(), Some("Choose a time, 09:30"));
    assert_eq!(
        f.handle(&mut st, key(Key::Enter)),
        TimeEvent::ValueChange(Some("09:30".into()))
    );
    assert!(!st.open);
    assert_eq!(st.focus, TimeFocus::Pick);
    // With seconds a picked time takes :00.
    let s = TimeField::new(&look, "Starts at", None).seconds(true);
    let mut st = TimeState::new().focused(TimeFocus::Pick);
    s.handle(&mut st, key(Key::Enter));
    assert_eq!(
        s.handle(&mut st, key(Key::Enter)),
        TimeEvent::ValueChange(Some("00:00:00".into()))
    );
}

#[test]
fn time_clear_empties_and_required_has_none() {
    let look = look();
    let f = TimeField::new(&look, "Starts at", Some("21:30")).zone("UTC");
    let mut st = TimeState::new().focused(TimeFocus::Clear);
    assert_eq!(f.stops(&st), vec![TimeFocus::Input, TimeFocus::Clear, TimeFocus::Pick]);
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 28, 2), &mut st)
    });
    assert!(row(&buf, 1).contains("UTC"));
    assert_eq!(f.tip(&st).as_deref(), Some("Clear"));
    assert_eq!(f.handle(&mut st, key(Key::Enter)), TimeEvent::ValueChange(None));
    let req = TimeField::new(&look, "Starts at", Some("21:30")).required(RequiredMark::Star);
    assert!(!req.stops(&TimeState::new()).contains(&TimeFocus::Clear));
}

// Date field.

#[test]
fn day_arithmetic_holds() {
    let d = Day::parse("2026-11-30").unwrap();
    assert_eq!(d.weekday(), 0, "a Monday");
    assert_eq!(d.plus(1).iso(), "2026-12-01");
    assert_eq!(Day::from_number(d.number()), d);
    assert_eq!(Day::parse("2026-01-31").unwrap().plus_months(1).iso(), "2026-02-28");
    assert_eq!(Day::parse("2026-02-30"), None);
}

#[test]
fn date_reads_its_format_and_iso() {
    let look = look();
    let f = DateField::new(&look, "Report day", None).format("DD.MM.YYYY");
    assert_eq!(f.read("30.11.2026").map(Day::iso).as_deref(), Some("2026-11-30"));
    assert_eq!(
        f.read("2026-11-30").map(Day::iso).as_deref(),
        Some("2026-11-30"),
        "a pasted ISO date reads"
    );
    assert_eq!(f.read("11/30/2026"), None);
    assert_eq!(f.write(Day::parse("2026-11-30").unwrap()), "30.11.2026");
    let mut st = DateState::new().focused(DateFocus::Input);
    typed(|k| f.handle(&mut st, k), "1.12.2026");
    assert_eq!(f.leave(&mut st), DateEvent::ValueChange(Some("2026-12-01".into())));
}

#[test]
fn date_calendar_moves_by_day_week_and_month_and_stops_at_a_bound() {
    let look = look();
    let f = DateField::new(&look, "Report day", Some("2026-11-24"))
        .today("2026-11-30")
        .max("2026-12-04");
    let mut st = DateState::new().focused(DateFocus::Pick);
    assert_eq!(f.handle(&mut st, key(Key::Enter)), DateEvent::Opened);
    assert_eq!(st.focused_day().unwrap().iso(), "2026-11-24");
    f.handle(&mut st, key(Key::Right));
    f.handle(&mut st, key(Key::Down));
    assert_eq!(st.focused_day().unwrap().iso(), "2026-12-02");
    f.handle(&mut st, key(Key::Down));
    assert_eq!(
        st.focused_day().unwrap().iso(),
        "2026-12-04",
        "past the shut days the focus stops"
    );
    f.handle(&mut st, key(Key::PageUp));
    assert_eq!(st.focused_day().unwrap().iso(), "2026-11-04");
    f.handle(&mut st, key(Key::Home));
    assert_eq!(st.focused_day().unwrap().iso(), "2026-11-02", "the week's Monday");
    let buf = buffer(40, 14, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 38, 2), &mut st);
        if let Some(c) = f.calendar(&st) {
            fr.render_widget(c, fr.area());
        }
    });
    let text = snapshot::text(&buf);
    assert!(text.contains("November 2026"), "{text}");
    assert!(text.contains("Mo Tu We Th Fr Sa Su"), "{text}");
    assert_eq!(
        f.handle(&mut st, key(Key::Enter)),
        DateEvent::ValueChange(Some("2026-11-02".into()))
    );
    assert_eq!(st.focus, DateFocus::Pick);
}

#[test]
fn date_out_of_bounds_and_chosen_day_paint() {
    let look = look();
    let f = DateField::new(&look, "Report day", Some("2026-12-24")).max("2026-12-01");
    assert_eq!(f.all_issues(&DateState::new())[0].text, "Enter 2026-12-01 or earlier");
    assert!(f.is_shut(Day::parse("2026-12-02").unwrap()));
    let f = DateField::new(&look, "Report day", Some("2026-11-10")).today("2026-11-30");
    let mut st = DateState::new().focused(DateFocus::Pick);
    f.handle(&mut st, key(Key::Enter));
    let buf = buffer(40, 14, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 38, 2), &mut st);
        if let Some(c) = f.calendar(&st) {
            fr.render_widget(c, fr.area());
        }
    });
    let chosen = look.terminal(look.paint("date-field.base.chosen.day", "ground").unwrap());
    let found = (0..40)
        .flat_map(|x| (0..14).map(move |y| (x, y)))
        .any(|(x, y)| buf[(x, y)].symbol() == "1" && buf[(x + 1, y)].symbol() == "0" && buf[(x, y)].bg == chosen);
    assert!(found, "the chosen day on its fill");
}

// Color field.

#[test]
fn color_reads_hex_and_rgb() {
    assert_eq!(
        sokkel_tui::color_field::read_color("#1F6f8b")
            .map(sokkel_tui::color_field::hex_of)
            .as_deref(),
        Some("#1f6f8b")
    );
    assert_eq!(
        sokkel_tui::color_field::read_color("#abc")
            .map(sokkel_tui::color_field::hex_of)
            .as_deref(),
        Some("#aabbcc")
    );
    assert_eq!(
        sokkel_tui::color_field::read_color("rgb(31, 111, 139)")
            .map(sokkel_tui::color_field::hex_of)
            .as_deref(),
        Some("#1f6f8b")
    );
    assert_eq!(sokkel_tui::color_field::read_color("harbor"), None);
}

#[test]
fn color_swatch_shows_the_value_and_the_picker_changes_it() {
    let look = look();
    let f = ColorField::new(&look, "Accent", Some("#1f6f8b")).swatches([("Harbor", "#1f6f8b"), ("Ember", "#d9534f")]);
    let mut st = ColorState::new().focused(ColorFocus::Swatch);
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 28, 2), &mut st)
    });
    let sx = 1 + 28 - 2;
    assert_eq!(buf[(sx, 1)].symbol(), look.glyphs().swatch);
    assert_eq!(buf[(sx, 1)].fg, look.terminal(sokkel_tui::Rgba(0x1f, 0x6f, 0x8b, 255)));
    assert_eq!(f.handle(&mut st, key(Key::Enter)), ColorEvent::Opened);
    assert_eq!(st.focus, ColorFocus::Area);
    let ev = f.handle(&mut st, key(Key::Up));
    assert!(
        matches!(ev, ColorEvent::ValueChange(Some(_))),
        "brightness a hundredth up"
    );
    assert!(f.tip(&st).unwrap().starts_with("Saturation and brightness, Saturation"));
    f.handle(&mut st, key(Key::Tab));
    f.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, ColorFocus::Swatches(0));
    f.handle(&mut st, key(Key::Right));
    assert_eq!(f.tip(&st).as_deref(), Some("Swatches, Ember #d9534f"));
    assert_eq!(
        f.handle(&mut st, key(Key::Enter)),
        ColorEvent::ValueChange(Some("#d9534f".into()))
    );
    assert!(!st.open);
}

#[test]
fn color_unreadable_is_said_once_left() {
    let look = look();
    let f = ColorField::new(&look, "Accent", None);
    let mut st = ColorState::new().focused(ColorFocus::Input);
    typed(|k| f.handle(&mut st, k), "#12");
    assert_eq!(f.leave(&mut st), ColorEvent::Unreadable);
    assert_eq!(f.tip(&st).as_deref(), Some("Error: Enter a color"));
}

// Repeated group.

#[test]
fn repeated_draws_its_rows_and_gives_their_fields_room() {
    let look = look();
    let g = RepeatedGroup::new(&look, "Steps", [1, 2])
        .adds(true)
        .removes(true)
        .moves(true);
    let mut st = RepeatedState::new();
    let h = g.height(40);
    assert_eq!(
        h,
        1 + (1 + 6) + (2 + 6),
        "regular: a blank row inside each box's edges and under its head"
    );
    let buf = buffer(40, h, |fr| {
        fr.render_stateful_widget(&g, Rect::new(0, 0, 40, h), &mut st)
    });
    assert!(
        row(&buf, 0).starts_with("Steps") && row(&buf, 0).contains("Add"),
        "{}",
        row(&buf, 0)
    );
    assert!(row(&buf, 3).contains("Item 1") && row(&buf, 3).contains("Remove"));
    assert!(row(&buf, 3).contains(look.glyphs().arrow_up));
    assert_eq!(st.field_areas().len(), 2);
    assert_eq!(st.field_areas()[0], Rect::new(2, 5, 36, 1));
    let compact = look.clone().with_density(sokkel_tui::Density::Compact);
    let g = RepeatedGroup::new(&compact, "Steps", [1, 2]);
    assert_eq!(g.height(40), 1 + 4 + 5, "compact drops the blank rows");
}

#[test]
fn repeated_moves_removes_and_says_a_shut_move() {
    let look = look();
    let g = RepeatedGroup::new(&look, "Steps", [1, 1, 1])
        .adds(true)
        .removes(true)
        .moves(true)
        .min(1)
        .max(3);
    let stops = g.stops();
    assert!(!stops.contains(&RepeatedFocus::Add), "Add goes at max");
    assert_eq!(stops[0], RepeatedFocus::MoveUp(0));
    let mut st = RepeatedState::new().focused(RepeatedFocus::MoveUp(0));
    assert_eq!(g.tip(&st).as_deref(), Some("Already first"));
    assert_eq!(g.handle(&mut st, key(Key::Enter)), RepeatedEvent::Shut);
    st.focus = RepeatedFocus::MoveDown(0);
    assert_eq!(g.tip(&st).as_deref(), Some("Move down: Item 1"));
    assert_eq!(
        g.handle(&mut st, key(Key::Enter)),
        RepeatedEvent::Move { from: 0, to: 1 }
    );
    assert_eq!(st.focus, RepeatedFocus::MoveDown(1), "focus follows the row");
    st.focus = RepeatedFocus::Remove(2);
    assert_eq!(g.handle(&mut st, key(Key::Char(' '))), RepeatedEvent::Remove(2));
    let ro = RepeatedGroup::new(&look, "Steps", [1, 1])
        .adds(true)
        .removes(true)
        .moves(true)
        .read_only(true);
    assert_eq!(ro.stops(), vec![RepeatedFocus::Fields(0), RepeatedFocus::Fields(1)]);
}

#[test]
fn repeated_grip_stands_before_each_box_and_moves_by_keys() {
    let look = look();
    let g = RepeatedGroup::new(&look, "Steps", [1, 1, 1]).moves(true).drags(true);
    assert_eq!(
        &g.stops()[..3],
        &[
            RepeatedFocus::Grip(0),
            RepeatedFocus::MoveUp(0),
            RepeatedFocus::MoveDown(0)
        ],
        "the grip comes first in a row"
    );
    let mut st = RepeatedState::new().focused(RepeatedFocus::Grip(1));
    let h = g.height(40);
    let buf = buffer(40, h, |fr| {
        fr.render_stateful_widget(&g, Rect::new(0, 0, 40, h), &mut st)
    });
    // The grip a column, then a gap (the ring's end while focused), then the box.
    let head = row(&buf, 1 + 7 + 2);
    assert!(head.starts_with(look.glyphs().grip), "{head}");
    assert!(head.contains("Item 2"), "{head}");
    assert_eq!(buf[(1, 10)].symbol(), look.glyphs().ring_end);
    assert_eq!(buf[(2, 8)].symbol(), look.border_set("radius-surface").top_left);
    assert_eq!(st.field_areas()[0].x, 4, "the fields stand two columns further in");
    assert_eq!(st.boxes().len(), 3);
    assert_eq!(g.tip(&st).as_deref(), Some("Move Item 2"));

    // Up and Down move the row a place, the focus following it, and say so.
    assert_eq!(g.handle(&mut st, key(Key::Up)), RepeatedEvent::Move { from: 1, to: 0 });
    assert_eq!(st.focus, RepeatedFocus::Grip(0));
    assert_eq!(g.tip(&st).as_deref(), Some("Item 2 moved to 1 of 3"));
    assert_eq!(g.handle(&mut st, key(Key::Up)), RepeatedEvent::Ignored, "already first");
    assert_eq!(
        g.tip(&st).as_deref(),
        Some("Move Item 1"),
        "the next key clears what a move said"
    );
    assert_eq!(
        g.handle(&mut st, key(Key::Down)),
        RepeatedEvent::Move { from: 0, to: 1 }
    );

    // Space picks it up, a move carries it, Escape puts it back where it was picked up.
    assert_eq!(g.handle(&mut st, key(Key::Char(' '))), RepeatedEvent::Picked(1));
    assert_eq!(st.lifted, Some(1));
    assert_eq!(
        g.handle(&mut st, key(Key::Down)),
        RepeatedEvent::Move { from: 1, to: 2 }
    );
    assert_eq!(
        g.handle(&mut st, key(Key::Escape)),
        RepeatedEvent::Move { from: 2, to: 1 }
    );
    assert_eq!((st.focus, st.lifted), (RepeatedFocus::Grip(1), None));
    // Enter picks it up and puts it down where it is.
    assert_eq!(g.handle(&mut st, key(Key::Enter)), RepeatedEvent::Picked(1));
    assert_eq!(g.handle(&mut st, key(Key::Up)), RepeatedEvent::Move { from: 1, to: 0 });
    assert_eq!(g.handle(&mut st, key(Key::Enter)), RepeatedEvent::Dropped(0));
    assert_eq!(st.lifted, None);

    // No grip outside a RepeatedDrag, with one row, or read only.
    assert!(
        !RepeatedGroup::new(&look, "Steps", [1, 1])
            .moves(true)
            .stops()
            .contains(&RepeatedFocus::Grip(0))
    );
    assert!(
        !RepeatedGroup::new(&look, "Steps", [1])
            .moves(true)
            .drags(true)
            .stops()
            .contains(&RepeatedFocus::Grip(0))
    );
    let ro = RepeatedGroup::new(&look, "Steps", [1, 1])
        .moves(true)
        .drags(true)
        .read_only(true);
    assert!(!ro.stops().contains(&RepeatedFocus::Grip(0)));
}

#[test]
fn repeated_grip_drags_a_row_and_draws_it_held() {
    let look = look();
    let g = RepeatedGroup::new(&look, "Steps", [1, 1, 1]).moves(true).drags(true);
    let mut st = RepeatedState::new();
    let h = g.height(40);
    let draw = |st: &mut RepeatedState| buffer(40, h, |fr| fr.render_stateful_widget(&g, Rect::new(0, 0, 40, h), st));
    draw(&mut st);
    let at = |x: u16, y: u16, kind| Pointer {
        kind,
        at: Position::new(x, y),
    };
    let grip = st.areas().iter().find(|(f, _)| *f == RepeatedFocus::Grip(0)).unwrap().1;
    assert_eq!(
        g.pointer(&mut st, at(grip.x, grip.y, PointerKind::Press)),
        RepeatedEvent::Picked(0)
    );
    assert_eq!((st.focus, st.lifted), (RepeatedFocus::Grip(0), Some(0)));
    // Held: its box's edge in the ring's color.
    let buf = draw(&mut st);
    let ring = look.terminal(look.color("ring"));
    assert_eq!(buf[(2, 1)].fg, ring);
    assert_ne!(buf[(2, 8)].fg, ring);
    // A drag over the third row's box moves it there.
    let third = st.boxes()[2];
    assert_eq!(
        g.pointer(&mut st, at(20, third.y + 2, PointerKind::Drag)),
        RepeatedEvent::Move { from: 0, to: 2 }
    );
    assert_eq!(g.tip(&st).as_deref(), Some("Item 1 moved to 3 of 3"));
    assert_eq!(
        g.pointer(&mut st, at(20, third.y + 2, PointerKind::Drag)),
        RepeatedEvent::Ignored
    );
    assert_eq!(
        g.pointer(&mut st, at(20, third.y + 2, PointerKind::Release)),
        RepeatedEvent::Dropped(2)
    );
    assert_eq!(st.lifted, None);
    // Without a grip pressed, a drag moves nothing.
    assert_eq!(g.pointer(&mut st, at(20, 2, PointerKind::Drag)), RepeatedEvent::Ignored);
}

// Period picker.

#[test]
fn periods_are_labeled_and_read_by_their_shape() {
    let w = PeriodWords::default();
    let today = Day::parse("2026-11-08").unwrap();
    assert_eq!(w.holding(PeriodType::Daily, today).label, "November 8, 2026");
    let week = w.holding(PeriodType::Weekly, today);
    assert_eq!(
        (week.id.as_str(), week.label.as_str()),
        ("2026W45", "Week 45, 2026 (from Mon, Nov 2)")
    );
    assert_eq!(w.holding(PeriodType::Bimonthly, today).id, "202611B");
    assert_eq!(
        w.holding(PeriodType::Bimonthly, today).label,
        "November to December 2026"
    );
    assert_eq!(w.holding(PeriodType::Quarterly, today).id, "2026Q4");
    assert_eq!(w.holding(PeriodType::Sixmonthly, today).id, "2026S2");
    assert_eq!(w.parse("2027W1").unwrap().label, "Week 1, 2027 (from Mon, Jan 4)");
    assert_eq!(w.parse("202612B"), None, "a two-month period starts on an odd month");
    assert_eq!(w.parse("2026W54"), None);
    let recent = w.recent(PeriodType::Monthly, today, 13);
    assert_eq!(recent.len(), 13);
    assert_eq!((recent[0].id.as_str(), recent[12].id.as_str()), ("202611", "202511"));
    assert_eq!(
        w.issue("2026W45", PeriodType::Monthly).as_deref(),
        Some("2026W45 is a weekly period; this one is monthly, such as 202611.")
    );
    assert_eq!(
        w.issue("harbor", PeriodType::Monthly).as_deref(),
        Some("harbor is not a period id. A monthly period is written like 202611.")
    );
}

#[test]
fn period_picker_chooses_from_the_list_and_types_another() {
    let look = look();
    let p = PeriodPicker::new(&look, "Report period", PeriodType::Monthly, Some("202610")).today("2026-11-30");
    let mut st = PeriodState::new().focused(PeriodFocus::Trigger);
    let h = p.height(40, &st);
    let buf = buffer(40, h, |fr| {
        fr.render_stateful_widget(&p, Rect::new(1, 0, 38, h), &mut st)
    });
    assert!(row(&buf, 1).contains("October 2026  202610"), "{}", row(&buf, 1));
    assert_eq!(p.handle(&mut st, key(Key::Enter)), PeriodEvent::Opened);
    assert_eq!(st.highlight(), 1, "on the chosen row");
    p.handle(&mut st, key(Key::Up));
    assert_eq!(
        p.handle(&mut st, key(Key::Enter)),
        PeriodEvent::ValueChange(Some("202611".into()))
    );
    // Other period: the typed input.
    p.handle(&mut st, key(Key::Enter));
    p.handle(&mut st, key(Key::End));
    assert_eq!(p.handle(&mut st, key(Key::Enter)), PeriodEvent::ValueChange(None));
    assert!(st.is_typing());
    assert_eq!(st.focus, PeriodFocus::Typed);
    assert_eq!(p.height(40, &st), h + 1);
    typed(|k| p.handle(&mut st, k), "2026W4");
    assert!(p.tip(&st).unwrap().contains("is a weekly period"));
    for _ in 0..2 {
        p.handle(&mut st, key(Key::Backspace));
    }
    p.handle(&mut st, key(Key::Char('0')));
    let ev = p.handle(&mut st, key(Key::Char('5')));
    assert_eq!(st.typed(), "202605");
    assert_eq!(ev, PeriodEvent::ValueChange(Some("202605".into())));
    assert_eq!(p.tip(&st), None);
}

#[test]
fn period_picker_opens_on_the_typed_input_for_an_older_value() {
    let look = look();
    let p = PeriodPicker::new(&look, "Week", PeriodType::Weekly, Some("2025W12")).today("2026-11-30");
    let mut st = PeriodState::new();
    assert!(p.typing(&st));
    let h = p.height(40, &st);
    let buf = buffer(40, h, |fr| {
        fr.render_stateful_widget(&p, Rect::new(1, 0, 38, h), &mut st)
    });
    assert!(row(&buf, 1).contains("Other period"));
    assert!(row(&buf, 2).contains("2025W12"));
}

// Tree select.

fn hosts() -> Vec<TreeNode> {
    vec![
        TreeNode::branch(
            "harbor",
            "harbor",
            [
                TreeNode::leaf("harbor-db", "db.harbor.example.org").meta("3"),
                TreeNode::leaf("harbor-web", "web.harbor.example.org"),
            ],
        ),
        TreeNode::lazy("larkspur", "larkspur"),
    ]
}

#[test]
fn tree_trigger_names_the_choice_with_its_path() {
    let look = look();
    let s = TreeSelect::new(&look, "Host", hosts()).value(["harbor-web"]);
    let mut st = TreeState::new();
    let buf = buffer(50, 2, |fr| {
        fr.render_stateful_widget(&s, Rect::new(1, 0, 48, 2), &mut st)
    });
    assert!(
        row(&buf, 1).contains("web.harbor.example.org harbor"),
        "{}",
        row(&buf, 1)
    );
    let m = TreeSelect::new(&look, "Hosts", hosts())
        .multiple(true)
        .value(["harbor-db", "harbor-web"]);
    let buf = buffer(70, 2, |fr| {
        fr.render_stateful_widget(&m, Rect::new(1, 0, 68, 2), &mut st)
    });
    assert!(row(&buf, 1).contains("2 chosen"), "{}", row(&buf, 1));
}

#[test]
fn tree_keys_open_branches_load_levels_and_choose() {
    let look = look();
    let s = TreeSelect::new(&look, "Host", hosts());
    let mut st = TreeState::new().focused(TreeFocus::Trigger);
    assert_eq!(s.handle(&mut st, key(Key::Enter)), TreeEvent::Opened);
    assert_eq!(st.focus, TreeFocus::Search);
    s.handle(&mut st, key(Key::Down));
    assert_eq!(st.focus, TreeFocus::Tree);
    assert_eq!(s.handle(&mut st, key(Key::Right)), TreeEvent::Toggled);
    assert!(st.is_expanded("harbor"));
    s.handle(&mut st, key(Key::Right));
    assert_eq!(s.tip(&st).as_deref(), Some("db.harbor.example.org, harbor"));
    assert_eq!(s.handle(&mut st, key(Key::Left)), TreeEvent::Moved, "to the parent");
    s.handle(&mut st, key(Key::End));
    assert_eq!(s.handle(&mut st, key(Key::Right)), TreeEvent::Load("larkspur".into()));
    s.handle(&mut st, key(Key::Home));
    s.handle(&mut st, key(Key::Down));
    assert_eq!(
        s.handle(&mut st, key(Key::Enter)),
        TreeEvent::ValueChange(vec!["harbor-db".into()])
    );
    assert!(!st.open, "a single choice closes the popup");
}

#[test]
fn tree_multiple_ticks_and_shows_a_dash_and_a_shut_row() {
    let look = look();
    let s = TreeSelect::new(&look, "Hosts", hosts())
        .multiple(true)
        .value(["harbor-db"])
        .unavailable("harbor-web", "Retired");
    let mut st = TreeState::new().focused(TreeFocus::Trigger);
    s.handle(&mut st, key(Key::Enter));
    assert!(st.is_expanded("harbor"), "opens on the branches that lead to a choice");
    let buf = buffer(50, 12, |fr| {
        fr.render_stateful_widget(&s, Rect::new(1, 0, 48, 2), &mut st);
        if let Some(p) = s.popup(&st) {
            fr.render_widget(p, fr.area());
        }
    });
    let text = snapshot::text(&buf);
    let g = look.glyphs();
    assert!(text.contains(g.checkbox_mixed), "{text}");
    assert!(text.contains(g.checkbox_on), "{text}");
    assert!(text.contains("Retired"), "{text}");
    s.handle(&mut st, key(Key::Down));
    s.handle(&mut st, key(Key::Down));
    assert_eq!(s.tip(&st).as_deref(), Some("web.harbor.example.org, harbor: Retired"));
    assert_eq!(
        s.handle(&mut st, key(Key::Enter)),
        TreeEvent::Ignored,
        "a shut row is not chosen"
    );
    s.handle(&mut st, key(Key::Up));
    assert_eq!(
        s.handle(&mut st, key(Key::Enter)),
        TreeEvent::ValueChange(vec![]),
        "unticked; it stays open"
    );
    assert!(st.open);
}

#[test]
fn tree_search_lists_matches_with_their_paths() {
    let look = look();
    let s = TreeSelect::new(&look, "Host", hosts()).optional(true);
    let mut st = TreeState::new().focused(TreeFocus::Trigger);
    s.handle(&mut st, key(Key::Enter));
    typed(|k| s.handle(&mut st, k), "web");
    let buf = buffer(50, 12, |fr| {
        fr.render_stateful_widget(&s, Rect::new(1, 0, 48, 2), &mut st);
        if let Some(p) = s.popup(&st) {
            fr.render_widget(p, fr.area());
        }
    });
    let text = snapshot::text(&buf);
    assert!(text.contains("web.harbor.example.org harbor"), "{text}");
    assert!(!text.contains("db.harbor"), "{text}");
    let none = {
        let mut st = TreeState::new().focused(TreeFocus::Trigger);
        s.handle(&mut st, key(Key::Enter));
        st.set_query("juniper");
        buffer(50, 12, |fr| {
            fr.render_stateful_widget(&s, Rect::new(1, 0, 48, 2), &mut st);
            if let Some(p) = s.popup(&st) {
                fr.render_widget(p, fr.area());
            }
        })
    };
    assert!(snapshot::text(&none).contains("Nothing matches."));
}

// Code editor.

#[test]
fn editor_colors_tokens_and_numbers_lines() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Json);
    let mut st = EditorState::new("{\n  \"job\": \"nightly-export\"\n}");
    let buf = buffer(40, 3, |fr| {
        fr.render_stateful_widget(&e, Rect::new(0, 0, 40, 3), &mut st)
    });
    let r = row(&buf, 1);
    assert!(r.contains("2") && r.contains("\"job\": \"nightly-export\""), "{r}");
    let key_x = r.find('"').unwrap() as u16;
    assert_eq!(
        buf[(key_x, 1)].fg,
        look.terminal(look.paint("code-editor.base.rest.syntax-property", "ink").unwrap())
    );
    let val_x = r.rfind("\"n").unwrap() as u16;
    assert_eq!(
        buf[(val_x, 1)].fg,
        look.terminal(look.paint("code-editor.base.rest.syntax-string", "ink").unwrap())
    );
}

#[test]
fn editor_edits_indents_and_undoes() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new("  a").focused(true);
    st.set_caret(1, 4);
    assert_eq!(e.handle(&mut st, key(Key::Enter)), EditorEvent::ValueChange);
    assert_eq!(st.text(), "  a\n  ", "Enter keeps the indent");
    e.handle(&mut st, key(Key::Char('b')));
    e.handle(&mut st, key(Key::Tab));
    assert_eq!(st.text(), "  a\n    b");
    e.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.text(), "  a\n  b");
    assert_eq!(
        e.handle(&mut st, KeyPress::ctrl(Key::Char('z'))),
        EditorEvent::ValueChange
    );
    assert_eq!(st.text(), "  a\n    b");
    e.handle(&mut st, KeyPress::ctrl(Key::Char('y')));
    assert_eq!(st.text(), "  a\n  b");
    // Escape, then Tab leaves.
    assert_eq!(e.handle(&mut st, key(Key::Escape)), EditorEvent::Escaped);
    assert_eq!(e.handle(&mut st, key(Key::Tab)), EditorEvent::Ignored);
}

#[test]
fn editor_runs_and_the_line_variant_takes_one_row() {
    let look = look();
    let e = CodeEditor::new(&look).runs(true);
    let mut st = EditorState::new("select 1");
    assert_eq!(e.handle(&mut st, KeyPress::ctrl(Key::Enter)), EditorEvent::Run);
    let line = CodeEditor::new(&look).variant(EditorVariant::Line).runs(true);
    assert_eq!(line.handle(&mut st, key(Key::Enter)), EditorEvent::Run);
    assert_eq!(line.paste(&mut st, "\nfrom runs"), EditorEvent::ValueChange);
    assert!(!st.text().contains('\n'), "a pasted line break becomes a space");
    let buf = buffer(30, 3, |fr| {
        fr.render_stateful_widget(&line, Rect::new(0, 0, 30, 3), &mut st)
    });
    assert!(row(&buf, 0).contains("select"));
    assert_eq!(row(&buf, 1).trim(), "", "one row");
}

#[test]
fn a_cut_line_shows_the_ellipsis_where_it_goes_on() {
    let query = "select job, state from runs where state = 'failed'";
    for charset in [Charset::Unicode, Charset::Ascii] {
        let look = look().with_charset(charset);
        let ell = look.glyphs().ellipsis;
        let line = CodeEditor::new(&look).variant(EditorVariant::Line);
        // At rest, the caret at the start: the line runs on past its end.
        let mut st = EditorState::new(query);
        let buf = buffer(30, 1, |fr| {
            fr.render_stateful_widget(&line, Rect::new(0, 0, 30, 1), &mut st)
        });
        let r = row(&buf, 0);
        assert!(r.starts_with(&format!("{} select", look.glyphs().edge_start)), "{r}");
        assert!(
            r.ends_with(&format!("{ell}{}", look.glyphs().edge_end)),
            "{charset:?}: {r}"
        );
        // Focused at the end: it scrolls to the caret and the start is cut.
        let mut st = EditorState::new(query).focused(true);
        st.set_caret(1, query.len() + 1);
        let buf = buffer(30, 1, |fr| {
            fr.render_stateful_widget(&line, Rect::new(0, 0, 30, 1), &mut st)
        });
        let r = row(&buf, 0);
        assert!(
            r.starts_with(&format!("{}{ell}", look.glyphs().edge_start)),
            "{charset:?}: {r}"
        );
        assert!(r.contains("'failed'"), "{r}");
        let caret = st.cursor_position().expect("the caret shows");
        assert_eq!(
            buf[(caret.x - 1, 0)].symbol(),
            "'",
            "the caret just after the line's end, {charset:?}: {r}"
        );
    }
}

#[test]
fn editor_marks_wash_underline_and_say_their_message() {
    let look = look();
    let e = CodeEditor::new(&look).active_line(ActiveLine::Off).marks([
        Mark::line(1, MarkTone::Warning),
        Mark::range(2, 1, 3, MarkTone::Error).message("Expected a string"),
    ]);
    let mut st = EditorState::new("abc\ndef");
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&e, Rect::new(0, 0, 30, 2), &mut st)
    });
    let r1 = row(&buf, 0);
    let ax = r1.chars().position(|c| c == 'a').unwrap() as u16;
    assert_eq!(
        buf[(ax, 0)].bg,
        look.terminal(look.paint("code-editor.base.warning.lineMark", "ground").unwrap())
    );
    let r2 = row(&buf, 1);
    let dx = r2.chars().position(|c| c == 'd').unwrap() as u16;
    assert!(buf[(dx, 1)].modifier.contains(Modifier::UNDERLINED));
    assert!(
        !buf[(dx + 2, 1)].modifier.contains(Modifier::UNDERLINED),
        "the range ends before f"
    );
    assert!(r2.contains(look.glyphs().status_dot), "the lint gutter's dot");
    st.set_caret(2, 1);
    assert_eq!(e.tip(&st).as_deref(), Some("Expected a string"));
}

#[test]
fn the_new_fields_draw_in_ascii() {
    let look = look().with_charset(Charset::Ascii);
    let f = SecretField::new(&look, "Token").sealed(true);
    let mut st = SecretState::new();
    let buf = buffer(40, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 38, 2), &mut st)
    });
    assert!(row(&buf, 1).is_ascii(), "{}", row(&buf, 1));
    let y = YesNoField::new(&look, "Notify grace", Some(true));
    let mut st = YesNoState::new();
    let buf = buffer(40, 2, |fr| {
        fr.render_stateful_widget(&y, Rect::new(1, 0, 38, 2), &mut st)
    });
    assert!(row(&buf, 1).is_ascii(), "{}", row(&buf, 1));
}

#[test]
fn an_editable_editor_says_how_to_leave_it_unless_a_mark_speaks() {
    let look = look();
    let st = EditorState::new("{}").focused(true);
    let leave = "Tab indents. Press Escape, then Tab, to move on.";
    assert_eq!(CodeEditor::new(&look).tip(&st).as_deref(), Some(leave));
    // Read only, or the line variant whose Tab leaves: nothing to say.
    assert_eq!(CodeEditor::new(&look).read_only(true).tip(&st), None);
    assert_eq!(CodeEditor::new(&look).variant(EditorVariant::Line).tip(&st), None);
    // A mark's message on the caret's line comes first.
    let marked = CodeEditor::new(&look).marks([Mark::line(1, MarkTone::Error).message("Not valid JSON")]);
    assert_eq!(marked.tip(&st).as_deref(), Some("Not valid JSON"));
    // The words are the app's.
    let w = CodeEditorWords {
        leave: "Escape, then Tab".into(),
        ..CodeEditorWords::default()
    };
    assert_eq!(
        CodeEditor::new(&look).words(w).tip(&st).as_deref(),
        Some("Escape, then Tab")
    );
}

#[test]
fn color_with_alpha_keeps_it_and_says_its_percent() {
    use sokkel_tui::color_field::read_color_alpha;
    let read = |s: &str| read_color_alpha(s).map(|(c, had)| (sokkel_tui::color_field::hex_alpha_of(c), had));
    assert_eq!(read("#1f6f8b80"), Some(("#1f6f8b80".into(), true)));
    assert_eq!(read("#abc8"), Some(("#aabbcc88".into(), true)));
    assert_eq!(read("rgba(31, 111, 139, 0.5)"), Some(("#1f6f8b80".into(), true)));
    assert_eq!(read("rgb(31 111 139 / 50%)"), Some(("#1f6f8b80".into(), true)));
    assert_eq!(read("#1f6f8b"), Some(("#1f6f8bff".into(), false)));
    // Without alpha an alpha does not read.
    assert_eq!(sokkel_tui::color_field::read_color("#1f6f8b80"), None);
    let look = look();
    let f = ColorField::new(&look, "Accent", Some("#1f6f8b80")).alpha(true);
    assert_eq!(f.value().as_deref(), Some("#1f6f8b80"));
    let mut st = ColorState::new().focused(ColorFocus::Input);
    let buf = buffer(30, 2, |fr| {
        fr.render_stateful_widget(&f, Rect::new(1, 0, 28, 2), &mut st)
    });
    let row: String = (0..30).map(|x| buf[(x, 1)].symbol().to_string()).collect();
    assert!(
        row.contains("#1f6f8b") && row.contains("50%") && !row.contains("#1f6f8b80"),
        "{row}"
    );
    // Typed without an alpha, it keeps the one it had.
    st.set_typed("#d9534f");
    assert_eq!(f.leave(&mut st), ColorEvent::ValueChange(Some("#d9534f80".into())));
    // The picker's alpha row after the hue's.
    st.focus = ColorFocus::Swatch;
    f.handle(&mut st, key(Key::Enter));
    f.handle(&mut st, key(Key::Tab));
    f.handle(&mut st, key(Key::Tab));
    assert_eq!(st.focus, ColorFocus::Alpha);
    assert_eq!(f.tip(&st).as_deref(), Some("Alpha 50%"));
    assert_eq!(
        f.handle(&mut st, key(Key::PageUp)),
        ColorEvent::ValueChange(Some("#1f6f8b99".into()))
    );
}
