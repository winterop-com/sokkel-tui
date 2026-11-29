use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};
use sokkel_tui::{
    Charset, Depth, Key, KeyPress, Look, Pointer, PointerKind, Refusal, Scheme, TagsEvent, TagsField, TagsState,
    snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

const SUGGESTED: [&str; 8] = [
    "harbor",
    "juniper",
    "larkspur",
    "nightly-export",
    "sync-inventory",
    "rebuild-index",
    "send-digest",
    "import-orders",
];

fn field<'a>(look: &'a Look, tags: &[String]) -> TagsField<'a> {
    TagsField::new(look, "Projects", tags.iter().cloned())
        .suggestions(SUGGESTED)
        .placeholder("Add a project")
}

fn draw(w: u16, h: u16, f: &TagsField, state: &mut TagsState) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|fr| {
        let area = Rect::new(1, 0, w - 2, h);
        fr.render_stateful_widget(f, area, state);
        if let Some(list) = f.list(state) {
            fr.render_widget(list, fr.area());
        }
    })
    .unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap().to_string()
}

fn typed(f: &TagsField, state: &mut TagsState, s: &str) {
    for c in s.chars() {
        f.handle(state, Key::Char(c).into());
    }
}

/// Keys handed to a field built from `tags` each time, each event applied: as an app runs it.
fn run(look: &Look, tags: &mut Vec<String>, state: &mut TagsState, keys: &[KeyPress]) -> Vec<TagsEvent> {
    keys.iter()
        .map(|&k| {
            let ev = field(look, tags).handle(state, k);
            ev.apply(tags);
            ev
        })
        .collect()
}

fn chars(s: &str) -> Vec<KeyPress> {
    s.chars().map(|c| Key::Char(c).into()).collect()
}

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn enter_adds_what_is_typed_trimmed() {
    let look = look();
    let mut t = Vec::new();
    let mut state = TagsState::new().focused(true);
    let mut keys = chars("  harbor ");
    keys.push(Key::Enter.into());
    let evs = run(&look, &mut t, &mut state, &keys);
    assert_eq!(evs.last(), Some(&TagsEvent::Added("harbor".into())));
    assert_eq!(t, tags(&["harbor"]));
    assert_eq!(state.input(), "", "the input is cleared");
}

#[test]
fn a_comma_adds_and_is_never_typed() {
    let look = look();
    let mut t = tags(&["harbor"]);
    let mut state = TagsState::new().focused(true);
    let evs = run(&look, &mut t, &mut state, &chars("juniper,"));
    assert_eq!(evs.last(), Some(&TagsEvent::Added("juniper".into())));
    assert_eq!(t, tags(&["harbor", "juniper"]));
    assert_eq!(state.input(), "");
    // An empty input adds nothing.
    assert_eq!(run(&look, &mut t, &mut state, &chars(",")), vec![TagsEvent::Ignored]);
}

#[test]
fn a_duplicate_is_refused_and_said_by_the_mark() {
    let look = look();
    let mut t = tags(&["harbor"]);
    let mut state = TagsState::new().focused(true);
    let mut keys = chars("harbor");
    keys.push(Key::Enter.into());
    let evs = run(&look, &mut t, &mut state, &keys);
    assert_eq!(
        evs.last(),
        Some(&TagsEvent::Refused(Refusal::Duplicate("harbor".into())))
    );
    assert_eq!(t, tags(&["harbor"]), "not added");
    assert_eq!(state.input(), "harbor", "what is typed stays");
    let f = field(&look, &t);
    assert_eq!(f.tip(&state).as_deref(), Some("Error: harbor is in already"));
    let h = f.height(40);
    let buf = draw(42, h, &f, &mut state);
    assert_eq!(f.height(40), h, "an issue never changes the rows");
    let mark = look.glyphs().issue_critical;
    assert!(
        row(&buf, 1).contains(mark),
        "the mark at the control's end: {}",
        row(&buf, 1)
    );
    assert_eq!(
        buf[(1, 1)].fg,
        look.fill("tags-field.base.refused.frame", "edge"),
        "edged in the frame's refused paint"
    );
    // The next edit takes the refusal back.
    f.handle(&mut state, Key::Backspace.into());
    assert_eq!(state.refusal(), None);
}

#[test]
fn past_max_is_refused_with_its_words() {
    let look = look();
    let t = tags(&["harbor", "juniper"]);
    let f = field(&look, &t).max(2);
    let mut state = TagsState::new().focused(true);
    typed(&f, &mut state, "larkspur");
    assert_eq!(
        f.handle(&mut state, Key::Enter.into()),
        TagsEvent::Refused(Refusal::Full(2))
    );
    assert_eq!(state.refusal(), Some("Up to 2 tags"));
    assert_eq!(f.tip(&state).as_deref(), Some("Error: Up to 2 tags"));
}

#[test]
fn backspace_in_an_empty_input_takes_the_last_off() {
    let look = look();
    let mut t = tags(&["harbor", "juniper"]);
    let mut state = TagsState::new().focused(true);
    let mut keys = chars("x");
    keys.push(Key::Backspace.into());
    keys.push(Key::Backspace.into());
    let evs = run(&look, &mut t, &mut state, &keys);
    assert_eq!(evs[1], TagsEvent::Edited, "first the typed character");
    assert_eq!(evs[2], TagsEvent::Removed(1));
    assert_eq!(t, tags(&["harbor"]));
    run(&look, &mut t, &mut state, &[Key::Backspace.into()]);
    assert!(t.is_empty());
    assert_eq!(
        run(&look, &mut t, &mut state, &[Key::Backspace.into()]),
        vec![TagsEvent::Ignored]
    );
}

#[test]
fn suggestions_match_what_is_typed_and_leave_out_those_in() {
    let look = look();
    let t = tags(&["rebuild-index"]);
    let f = field(&look, &t);
    let mut state = TagsState::new().focused(true);
    assert!(!f.is_open(&state), "closed while nothing is typed");
    typed(&f, &mut state, "E");
    assert_eq!(
        f.matches(&state),
        vec![
            "juniper",
            "nightly-export",
            "sync-inventory",
            "send-digest",
            "import-orders"
        ],
        "case aside, rebuild-index in already"
    );
    let buf = draw(42, 12, &f, &mut state);
    // The control on row 1; the list under it, its rows inside the box.
    assert_eq!(row(&buf, 3).trim(), "│ juniper                              │");
    assert_eq!(buf[(3, 3)].bg, look.fill("tags-field.base.rest.suggestions", "ground"));
    assert_eq!(buf[(1, 2)].fg, look.fill("tags-field.base.rest.suggestions", "edge"));
    assert!(!row(&buf, 2 + 6).contains("import"), "five rows and the box");
    typed(&f, &mut state, "zzz");
    assert!(!f.is_open(&state), "nothing matches: closed");
}

#[test]
fn up_to_six_suggestions() {
    let look = look();
    let f = field(&look, &[]);
    let mut state = TagsState::new().focused(true);
    typed(&f, &mut state, "e");
    assert_eq!(f.matches(&state).len(), 6);
}

#[test]
fn down_then_enter_adds_the_marked_one() {
    let look = look();
    let mut t = Vec::new();
    let mut state = TagsState::new().focused(true);
    let mut keys = chars("ar");
    keys.extend([Key::Down, Key::Down, Key::Up, Key::Down].map(KeyPress::from));
    let evs = run(&look, &mut t, &mut state, &keys);
    assert_eq!(evs[2], TagsEvent::Marked);
    assert_eq!(state.marked(), Some(1), "harbor, larkspur: the second");
    let f = field(&look, &t);
    assert_eq!(f.tip(&state).as_deref(), Some("Suggestions, larkspur"));
    let buf = draw(42, 8, &f, &mut state);
    let marked = look.fill("tags-field.base.marked.option", "ground");
    assert_eq!(buf[(3, 4)].bg, marked, "the marked row on the option's marked ground");
    assert_ne!(buf[(3, 3)].bg, marked, "the row above not");
    let evs = run(&look, &mut t, &mut state, &[Key::Enter.into()]);
    assert_eq!(evs, vec![TagsEvent::Added("larkspur".into())]);
    assert_eq!(t, tags(&["larkspur"]));
    assert_eq!(state.marked(), None);
}

#[test]
fn escape_clears_what_is_typed_and_closes() {
    let look = look();
    let f = field(&look, &[]);
    let mut state = TagsState::new().focused(true);
    typed(&f, &mut state, "jun");
    assert!(f.is_open(&state));
    assert_eq!(f.handle(&mut state, Key::Escape.into()), TagsEvent::Cleared);
    assert_eq!(state.input(), "");
    assert!(!f.is_open(&state));
    assert_eq!(
        f.handle(&mut state, Key::Escape.into()),
        TagsEvent::Ignored,
        "closed, Escape is the app's"
    );
}

#[test]
fn chips_and_the_input_share_a_row_and_the_frame_is_drawn() {
    let look = look();
    let t = tags(&["harbor", "juniper"]);
    let f = field(&look, &t);
    let mut state = TagsState::new();
    assert_eq!(f.height(40), 2, "the label and one control row");
    let buf = draw(42, 2, &f, &mut state);
    assert_eq!(row(&buf, 0).trim_end(), " Projects");
    assert_eq!(row(&buf, 1), " ▏ harbor ×   juniper ×                 ▕ ");
    let chip = "chip.neutral.rest.container";
    let on_field = look.paint_on(chip, "ground", "field").unwrap();
    assert_ne!(Some(on_field), look.paint(chip, "ground"));
    assert_eq!(
        buf[(2, 1)].bg,
        look.terminal(on_field),
        "the chip flattened over the field"
    );
    assert_eq!(buf[(3, 1)].fg, look.fill(chip, "ink"));
    assert_eq!(
        buf[(12, 1)].bg,
        look.fill("tags-field.base.rest.frame", "ground"),
        "the gap"
    );
    assert_eq!(buf[(1, 1)].fg, look.fill("tags-field.base.rest.frame", "edge"));
    assert_eq!(state.remove_areas().len(), 2);
}

#[test]
fn the_placeholder_shows_only_without_tags() {
    let look = look();
    let mut state = TagsState::new();
    let none = field(&look, &[]);
    let buf = draw(32, 2, &none, &mut state);
    assert!(row(&buf, 1).contains("Add a project"));
    let one = tags(&["harbor"]);
    let some = field(&look, &one);
    let buf = draw(32, 2, &some, &mut state);
    assert!(!row(&buf, 1).contains("Add a project"));
}

#[test]
fn focus_is_the_focus_edge_and_the_ring_beside_each_end() {
    let look = look();
    let f = field(&look, &[]);
    let mut state = TagsState::new().focused(true);
    let buf = draw(32, 2, &f, &mut state);
    let g = look.glyphs();
    assert_eq!(buf[(0, 1)].symbol(), g.ring_start);
    assert_eq!(buf[(31, 1)].symbol(), g.ring_end);
    assert_eq!(buf[(0, 1)].fg, look.fill("tags-field.base.focus.frame", "edge"));
    assert_eq!(buf[(1, 1)].fg, look.fill("tags-field.base.focus.frame", "edge"));
    assert_eq!(state.cursor_position(), Some(Position::new(2, 1)));
}

#[test]
fn a_narrow_field_wraps_to_a_second_row() {
    let look = look();
    let t = tags(&["harbor", "juniper", "larkspur"]);
    let f = field(&look, &t);
    assert_eq!(f.control_rows(60), 1);
    // 26 columns: harbor and juniper (10 and 11, a column apart) fill the first row's 24.
    assert_eq!(f.control_rows(26), 2, "larkspur and the input on the second");
    // The input is never narrower than 11 columns: it wraps alone when it does not fit.
    let two = field(&look, &t[..2]);
    assert_eq!(two.control_rows(36), 1, "11 columns left for the input");
    assert_eq!(two.control_rows(35), 2, "10 left: the input on a row of its own");
    let mut state = TagsState::new();
    let buf = draw(28, f.height(26), &f, &mut state);
    assert_eq!(row(&buf, 1), " ▏ harbor ×   juniper ×   ▕ ");
    assert_eq!(row(&buf, 2), " ▏ larkspur ×             ▕ ");
    assert_eq!(
        buf[(1, 2)].fg,
        look.fill("tags-field.base.rest.frame", "edge"),
        "each row edged"
    );
}

#[test]
fn disabled_draws_no_input_and_no_remove_buttons() {
    let look = look();
    let t = tags(&["harbor", "juniper"]);
    let f = field(&look, &t).disabled(true);
    assert_eq!(f.stops(), 0);
    let mut state = TagsState::new().focused(true);
    assert_eq!(f.handle(&mut state, Key::Char('a').into()), TagsEvent::Ignored);
    assert_eq!(f.handle(&mut state, Key::Backspace.into()), TagsEvent::Ignored);
    let buf = draw(32, 2, &f, &mut state);
    assert_eq!(row(&buf, 1), " ▏ harbor   juniper           ▕ ");
    assert!(!row(&buf, 1).contains(look.glyphs().close));
    assert!(state.remove_areas().is_empty());
    assert_eq!(state.cursor_position(), None);
    assert_ne!(buf[(1, 1)].fg, look.fill("tags-field.base.rest.frame", "edge"), "faded");
}

#[test]
fn a_remove_button_at_rest_is_its_ink_at_70_percent_folded_over_the_chip() {
    let look = look();
    let t = tags(&["harbor"]);
    let f = field(&look, &t);
    let mut state = TagsState::new();
    let buf = draw(42, 2, &f, &mut state);
    let (_, at) = state.remove_areas()[0];
    let ink = look.solid_on("chip.neutral.rest.remove", "ink", "field").unwrap();
    assert_ne!(Some(ink), look.paint("chip.neutral.rest.container", "ink"));
    assert_eq!(buf[(at.x, at.y)].fg, look.terminal(ink));
}

#[test]
fn a_press_on_a_remove_button_takes_its_tag_off() {
    let look = look();
    let t = tags(&["harbor", "juniper"]);
    let f = field(&look, &t);
    let mut state = TagsState::new();
    draw(42, 2, &f, &mut state);
    let (k, at) = state.remove_areas()[1];
    let window = Rect::new(0, 0, 42, 10);
    let p = |kind| Pointer {
        kind,
        at: Position::new(at.x, at.y),
    };
    assert_eq!(f.pointer(&mut state, window, p(PointerKind::Move)), TagsEvent::Hovered);
    assert_eq!(f.tip(&state).as_deref(), Some("Remove juniper"));
    let buf = draw(42, 2, &f, &mut state);
    let hover = look.paint_on("chip.neutral.hover.remove", "ground", "field").unwrap();
    assert_eq!(buf[(at.x, at.y)].bg, look.terminal(hover), "over the field");
    let ink = look.solid_on("chip.neutral.hover.remove", "ink", "field").unwrap();
    assert_eq!(buf[(at.x, at.y)].fg, look.terminal(ink));
    assert_eq!(
        f.pointer(&mut state, window, p(PointerKind::Press)),
        TagsEvent::Removed(k)
    );
}

#[test]
fn a_press_on_a_suggestion_adds_it() {
    let look = look();
    let f = field(&look, &[]);
    let mut state = TagsState::new().focused(true);
    typed(&f, &mut state, "sync");
    draw(42, 8, &f, &mut state);
    let window = Rect::new(0, 0, 42, 8);
    let at = Position::new(4, 3);
    let ev = f.pointer(
        &mut state,
        window,
        Pointer {
            kind: PointerKind::Press,
            at,
        },
    );
    assert_eq!(ev, TagsEvent::Added("sync-inventory".into()));
}

#[test]
fn ascii_and_no_color_stay_readable() {
    let look = look().with_charset(Charset::Ascii).with_depth(Depth::None);
    let t = tags(&["harbor"]);
    let f = field(&look, &t);
    let mut state = TagsState::new().focused(true);
    typed(&f, &mut state, "jun");
    let buf = draw(32, 6, &f, &mut state);
    assert_eq!(row(&buf, 1), " [ harbor x  jun              ] ");
    assert!(buf[(5, 1)].modifier.contains(Modifier::REVERSED), "focus without color");
    assert_eq!(buf[(5, 1)].fg, Color::Reset);
    assert!(
        row(&buf, 2).starts_with(" +"),
        "the list's box in ASCII: {}",
        row(&buf, 2)
    );
    assert!(row(&buf, 3).contains("juniper"));
    f.handle(&mut state, Key::Down.into());
    let buf = draw(32, 6, &f, &mut state);
    assert!(
        buf[(4, 3)].modifier.contains(Modifier::REVERSED),
        "the marked row without color"
    );
}

#[test]
fn full_is_said_as_a_plural() {
    let words = sokkel_tui::TagsWords::default();
    assert_eq!(words.full.say(1), "Up to 1 tag");
    assert_eq!(words.full.say(3), "Up to 3 tags");
}

#[test]
fn a_warning_paints_nothing_on_the_frame() {
    let look = Look::new("tidevann", Scheme::Dark).unwrap();
    let f = TagsField::new(&look, "Projects", ["harbor"]).issues([sokkel_tui::Issue::warning("harbor is archived")]);
    let mut state = TagsState::new();
    let buf = draw(42, 2, &f, &mut state);
    assert_eq!(buf[(1, 1)].fg, look.fill("tags-field.base.rest.frame", "edge"));
}
