//! The code editor's selection, bracket matching, clipboard and find bar.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    CodeEditor, Completion, Depth, EditorEvent, EditorState, EditorVariant, FindFocus, JSON_SCHEMA_2020_12_ID, Key,
    KeyPress, Language, Look, Pointer, PointerKind, Reveal, Scheme, json_schema_2020_12, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn shift(k: Key) -> KeyPress {
    KeyPress::shift(k)
}

fn ctrl(c: char) -> KeyPress {
    KeyPress::ctrl(Key::Char(c))
}

fn draw(e: &CodeEditor, st: &mut EditorState, w: u16, h: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| f.render_stateful_widget(e, Rect::new(0, 0, w, h), st))
        .unwrap();
    term.backend().buffer().clone()
}

/// The column a piece of text starts at on a row, in cells.
fn at(buf: &Buffer, y: u16, pat: &str) -> u16 {
    let r = row(buf, y);
    r[..r.find(pat).unwrap_or_else(|| panic!("{pat} in {r}"))]
        .chars()
        .count() as u16
}

fn at_last(buf: &Buffer, y: u16, pat: &str) -> u16 {
    let r = row(buf, y);
    r[..r.rfind(pat).unwrap()].chars().count() as u16
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

#[test]
fn shift_with_the_arrows_selects_and_typing_replaces_it() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new("nightly-export\nsync-inventory").focused(true);
    for _ in 0..7 {
        assert_eq!(e.handle(&mut st, shift(Key::Right)), EditorEvent::Moved);
    }
    assert_eq!(st.selected().as_deref(), Some("nightly"));
    assert_eq!(st.selection(), Some(((1, 1), (1, 8))));
    assert_eq!(e.handle(&mut st, key(Key::Char('w'))), EditorEvent::ValueChange);
    assert_eq!(st.text(), "w-export\nsync-inventory");
    assert_eq!(st.selection(), None);
    // Across a line, Shift+End and Shift+Down; Backspace takes it.
    st.set_caret(1, 3);
    e.handle(&mut st, shift(Key::Down));
    e.handle(&mut st, shift(Key::End));
    assert_eq!(st.selected().as_deref(), Some("export\nsync-inventory"));
    e.handle(&mut st, key(Key::Backspace));
    assert_eq!(st.text(), "w-");
    // Undo brings it back.
    e.handle(&mut st, ctrl('z'));
    assert_eq!(st.text(), "w-export\nsync-inventory");
}

#[test]
fn an_arrow_without_shift_ends_the_selection_at_its_side() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new("abcdef");
    st.select((1, 2), (1, 5));
    e.handle(&mut st, key(Key::Left));
    assert_eq!((st.selection(), st.caret()), (None, (1, 2)));
    st.select((1, 2), (1, 5));
    e.handle(&mut st, key(Key::Right));
    assert_eq!(st.caret(), (1, 5));
}

#[test]
fn ctrl_a_and_ctrl_l_select_without_shift() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new("one\ntwo\nthree");
    e.handle(&mut st, ctrl('a'));
    assert_eq!(st.selected().as_deref(), Some("one\ntwo\nthree"));
    st.set_caret(1, 2);
    e.handle(&mut st, ctrl('l'));
    assert_eq!(st.selected().as_deref(), Some("one\n"));
    e.handle(&mut st, ctrl('l'));
    assert_eq!(st.selected().as_deref(), Some("one\ntwo\n"));
    e.handle(&mut st, ctrl('l'));
    assert_eq!(st.selected().as_deref(), Some("one\ntwo\nthree"));
}

#[test]
fn copy_cut_and_paste_work_within_the_editor() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new("ada grace");
    assert_eq!(e.handle(&mut st, ctrl('c')), EditorEvent::Ignored, "nothing selected");
    st.select((1, 1), (1, 4));
    assert_eq!(e.handle(&mut st, ctrl('c')), EditorEvent::Copied);
    assert_eq!(st.clipboard(), "ada");
    st.select((1, 5), (1, 10));
    assert_eq!(e.handle(&mut st, ctrl('x')), EditorEvent::ValueChange);
    assert_eq!((st.text().as_str(), st.clipboard()), ("ada ", "grace"));
    st.select((1, 1), (1, 4));
    assert_eq!(e.handle(&mut st, ctrl('v')), EditorEvent::ValueChange);
    assert_eq!(st.text(), "grace ");
    // Read only: copy, but no cut or paste.
    let ro = CodeEditor::new(&look).read_only(true);
    st.select((1, 1), (1, 6));
    assert_eq!(ro.handle(&mut st, ctrl('c')), EditorEvent::Copied);
    assert_eq!(ro.handle(&mut st, ctrl('x')), EditorEvent::Ignored);
    assert_eq!(ro.handle(&mut st, ctrl('v')), EditorEvent::Ignored);
}

#[test]
fn tab_indents_every_selected_line() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new("a\nb\nc");
    st.select((1, 1), (3, 1));
    e.handle(&mut st, key(Key::Tab));
    assert_eq!(
        st.text(),
        "  a\n  b\nc",
        "a selection ending at a line's start leaves it"
    );
    e.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.text(), "a\nb\nc");
}

#[test]
fn the_selection_is_drawn_on_its_ground_and_its_line_break() {
    let look = look();
    let e = CodeEditor::new(&look).line_numbers(false);
    let mut st = EditorState::new("abc\ndef").focused(true);
    st.select((1, 2), (2, 2));
    let buf = draw(&e, &mut st, 20, 2);
    let sel = look.terminal(look.paint("code-editor.base.rest.selection", "ground").unwrap());
    let x = at(&buf, 0, "b");
    assert_eq!(buf[(x, 0)].bg, sel);
    assert_eq!(buf[(x + 2, 0)].bg, sel, "the line break, after c");
    assert_ne!(buf[(x - 1, 0)].bg, sel);
    let d = at(&buf, 1, "d");
    assert_eq!(buf[(d, 1)].bg, sel);
    assert_ne!(buf[(d + 1, 1)].bg, sel);
    // Without color, reverse video.
    let bare = look.clone().with_depth(Depth::None);
    let e = CodeEditor::new(&bare).line_numbers(false);
    let buf = draw(&e, &mut st, 20, 2);
    assert!(buf[(x, 0)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn the_bracket_at_the_caret_and_its_partner_are_marked_while_focused() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Json).line_numbers(false);
    let mut st = EditorState::new("{\n  \"a\": [1, \"]\"]\n}").focused(true);
    st.set_caret(2, 8); // just after the [
    let buf = draw(&e, &mut st, 30, 3);
    let r = row(&buf, 1);
    let open = at(&buf, 1, "[");
    let close = at_last(&buf, 1, "]");
    assert!(buf[(open, 1)].modifier.contains(Modifier::UNDERLINED));
    assert!(buf[(close, 1)].modifier.contains(Modifier::UNDERLINED), "{r}");
    let quoted = at(&buf, 1, "\"]") + 1;
    assert!(
        !buf[(quoted, 1)].modifier.contains(Modifier::UNDERLINED),
        "a bracket in a string is no bracket"
    );
    // On matchingBracket's ground, underlined in its ring's flat color.
    let ground = look.terminal(look.paint("code-editor.base.focus.matchingBracket", "ground").unwrap());
    let ring = look.terminal(look.ring("code-editor.base.focus.matchingBracket", "ring").unwrap());
    assert_eq!(buf[(open, 1)].bg, ground);
    assert_eq!(buf[(open, 1)].underline_color, ring);
    // Sixteen colors: reverse video and underlined.
    let sixteen = look.clone().with_depth(Depth::Ansi16);
    let e16 = CodeEditor::new(&sixteen)
        .language(Language::Json)
        .line_numbers(false)
        .active_line(sokkel_tui::ActiveLine::Off);
    let mut term = Terminal::new(TestBackend::new(30, 3)).unwrap();
    term.draw(|f| {
        f.render_stateful_widget(&e16, Rect::new(0, 0, 30, 3), &mut st);
        sixteen.finish(f.buffer_mut());
    })
    .unwrap();
    let b16 = term.backend().buffer().clone();
    assert!(
        b16[(open, 1)]
            .modifier
            .contains(Modifier::REVERSED | Modifier::UNDERLINED)
    );
    // Not without focus.
    st.focused = false;
    let buf = draw(&e, &mut st, 30, 3);
    assert!(!buf[(open, 1)].modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn find_selects_the_next_match_round_the_end() {
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let mut st = EditorState::new("ada grace\nAda linus").focused(true);
    st.set_caret(1, 2);
    assert_eq!(e.handle(&mut st, ctrl('f')), EditorEvent::Moved);
    assert_eq!(st.find_focus(), Some(FindFocus::Query));
    for c in "ada".chars() {
        e.handle(&mut st, key(Key::Char(c)));
    }
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.selection(), Some(((2, 1), (2, 4))), "either case, after the caret");
    e.handle(&mut st, key(Key::F(3)));
    assert_eq!(st.selection(), Some(((1, 1), (1, 4))), "round the end");
    e.handle(&mut st, shift(Key::F(3)));
    assert_eq!(st.selection(), Some(((2, 1), (2, 4))));
    // Match case leaves Ada out.
    e.handle(&mut st, key(Key::Tab));
    e.handle(&mut st, key(Key::Tab));
    e.handle(&mut st, key(Key::Tab));
    assert_eq!(st.find_focus(), Some(FindFocus::MatchCase));
    e.handle(&mut st, key(Key::Char(' ')));
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selection(), Some(((1, 1), (1, 4))));
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selection(), Some(((1, 1), (1, 4))), "the one match");
    // Escape closes it, focus back in the text.
    e.handle(&mut st, key(Key::Escape));
    assert!(!st.find_open());
}

#[test]
fn replace_and_replace_all() {
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let mut st = EditorState::new("harbor harbors\nharbor").focused(true);
    st.open_find("harbor");
    e.handle(&mut st, ctrl('f'));
    // By word, after match case and regexp.
    for _ in 0..5 {
        e.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::ByWord));
    e.handle(&mut st, key(Key::Enter));
    e.handle(&mut st, key(Key::Tab));
    assert_eq!(st.find_focus(), Some(FindFocus::Replace));
    for c in "juniper".chars() {
        e.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(
        e.handle(&mut st, key(Key::Enter)),
        EditorEvent::Moved,
        "the first is found"
    );
    assert_eq!(e.handle(&mut st, key(Key::Enter)), EditorEvent::ValueChange);
    assert_eq!(st.text(), "juniper harbors\nharbor");
    assert_eq!(st.selection(), Some(((2, 1), (2, 7))), "on to the next");
    // Ctrl+Z is the text's: back in it, undo, then replace all from the bar.
    e.handle(&mut st, key(Key::Escape));
    e.handle(&mut st, ctrl('z'));
    assert_eq!(st.text(), "harbor harbors\nharbor");
    e.handle(&mut st, ctrl('f'));
    assert_eq!(st.find_focus(), Some(FindFocus::Query), "the bar again, its words kept");
    for _ in 0..8 {
        e.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::ReplaceAll));
    assert_eq!(e.handle(&mut st, key(Key::Enter)), EditorEvent::ValueChange);
    assert_eq!(st.text(), "juniper harbors\njuniper");
    assert_eq!(e.tip(&st).as_deref(), Some("replaced 2 matches"));
    // Read only: no replace stops.
    let ro = CodeEditor::new(&look).search(true).read_only(true);
    let mut st = EditorState::new("x").focused(true);
    ro.handle(&mut st, ctrl('f'));
    for _ in 0..6 {
        ro.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::Close));
}

#[test]
fn the_find_bar_stands_over_the_text_with_a_rule_under_it() {
    for (w, rows) in [(130u16, 1u16), (60, 3), (40, 4)] {
        let look = look();
        let e = CodeEditor::new(&look).search(true);
        let mut st = EditorState::new("ada\ngrace\nada").focused(true);
        st.open_find("ada");
        let buf = draw(&e, &mut st, w, rows + 4);
        let first = row(&buf, 0);
        assert!(first.contains("next") && first.contains("previous"), "{first}");
        assert!(first.contains("ada"), "the query: {first}");
        assert!(first.contains(look.glyphs().close), "{first}");
        let all: String = (0..rows).map(|y| row(&buf, y)).collect();
        assert!(all.contains("replace all") && all.contains("by word"), "{w}: {all}");
        assert!(
            row(&buf, rows).contains(look.glyphs().rule),
            "the rule: {}",
            row(&buf, rows)
        );
        assert!(row(&buf, rows + 1).contains("1  ada") || row(&buf, rows + 1).contains("ada"));
        // The caret in the query field.
        let c = st.cursor_position().unwrap();
        assert_eq!(c.y, 0);
        // A match on searchMatch's ground, not underlined where a ground shows.
        let y = rows + 1;
        let x = at(&buf, y, "ada");
        let ground = look.terminal(look.paint("code-editor.base.rest.searchMatch", "ground").unwrap());
        assert_eq!(buf[(x, y)].bg, ground);
        assert!(!buf[(x, y)].modifier.contains(Modifier::UNDERLINED));
    }
}

#[test]
fn the_current_match_takes_its_selected_ground_and_sixteen_colors_underline() {
    let look = look();
    let e = CodeEditor::new(&look).search(true).line_numbers(false);
    let mut st = EditorState::new("ada grace ada").focused(true);
    st.open_find("ada");
    e.handle(&mut st, key(Key::Enter));
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.selection(), Some(((1, 11), (1, 14))));
    let buf = draw(&e, &mut st, 130, 6);
    let y = 2;
    let first = at(&buf, y, "ada");
    let second = at_last(&buf, y, "ada");
    let rest = look.terminal(look.paint("code-editor.base.rest.searchMatch", "ground").unwrap());
    let current = look.terminal(look.paint("code-editor.base.selected.searchMatch", "ground").unwrap());
    assert_eq!(buf[(first, y)].bg, rest);
    assert_eq!(
        buf[(second, y)].bg,
        current,
        "the current one, not the selection's ground"
    );
    // Sixteen colors: a match plain and underlined in warning's index; the current one reversed
    // and underlined.
    let sixteen = look.clone().with_depth(Depth::Ansi16);
    let e = CodeEditor::new(&sixteen)
        .search(true)
        .line_numbers(false)
        .active_line(sokkel_tui::ActiveLine::Off);
    let mut term = Terminal::new(TestBackend::new(130, 6)).unwrap();
    term.draw(|f| {
        f.render_stateful_widget(&e, Rect::new(0, 0, 130, 6), &mut st);
        sixteen.finish(f.buffer_mut());
    })
    .unwrap();
    let buf = term.backend().buffer().clone();
    let a = &buf[(first, y)];
    assert!(a.modifier.contains(Modifier::UNDERLINED) && !a.modifier.contains(Modifier::REVERSED));
    assert_eq!(a.underline_color, sixteen.token("warning"));
    let b = &buf[(second, y)];
    assert!(b.modifier.contains(Modifier::UNDERLINED) && b.modifier.contains(Modifier::REVERSED));
}

#[test]
fn tab_leaves_the_bar_for_the_text_and_shift_tab_leaves_the_editor() {
    let look = look();
    let e = CodeEditor::new(&look).search(true).read_only(true);
    let mut st = EditorState::new("ada ada").focused(true);
    st.open_find("ada");
    e.handle(&mut st, key(Key::Enter));
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.selection(), Some(((1, 5), (1, 8))));
    e.handle(&mut st, shift(Key::Enter));
    assert_eq!(st.selection(), Some(((1, 1), (1, 4))), "Shift+Enter, the previous");
    for _ in 0..6 {
        e.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::Close));
    assert_eq!(e.tip(&st).as_deref(), Some("close"));
    assert_eq!(e.handle(&mut st, key(Key::Tab)), EditorEvent::Moved);
    assert_eq!(st.find_focus(), None, "into the text");
    assert!(st.find_open(), "the bar stays");
    // Shift+Tab from the query field leaves the editor backward.
    e.handle(&mut st, ctrl('f'));
    assert_eq!(st.find_focus(), Some(FindFocus::Query));
    assert_eq!(e.handle(&mut st, shift(Key::BackTab)), EditorEvent::Ignored);
    assert_eq!(st.find_focus(), None);
}

#[test]
fn the_bar_draws_its_fields_and_buttons_in_their_own_paints() {
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let mut st = EditorState::new("ada").focused(true);
    st.open_find("");
    let buf = draw(&e, &mut st, 130, 5);
    let field = look.terminal(look.paint("code-editor.base.focus.searchField", "ground").unwrap());
    let edge = look.terminal(look.paint("code-editor.base.focus.searchField", "edge").unwrap());
    let find = at(&buf, 0, "Find");
    assert_eq!(buf[(find, 0)].bg, field);
    assert_eq!(buf[(find - 2, 0)].fg, edge, "the focused field's edge");
    let button = look.terminal(look.paint("code-editor.base.rest.searchButton", "ground").unwrap());
    let next = at(&buf, 0, "next");
    assert_eq!(buf[(next, 0)].bg, button);
    // The close, x, at the first row's end in muted-foreground.
    let close = at_last(&buf, 0, look.glyphs().close);
    assert_eq!(buf[(close, 0)].fg, look.token("muted-foreground"));
}

#[test]
fn the_line_variant_has_no_find_bar() {
    let look = look();
    let e = CodeEditor::new(&look).search(true).variant(EditorVariant::Line);
    let mut st = EditorState::new("select 1").focused(true);
    assert_eq!(e.handle(&mut st, ctrl('f')), EditorEvent::Ignored);
    assert!(!st.find_open());
}

#[test]
fn in_sixteen_colors_a_selection_on_a_reversed_line_is_drawn_plain() {
    let look = look().with_depth(Depth::Ansi16);
    let e = CodeEditor::new(&look).line_numbers(false);
    let mut st = EditorState::new("abc\ndef").focused(true);
    st.select((1, 1), (1, 3));
    let mut term = Terminal::new(TestBackend::new(20, 2)).unwrap();
    term.draw(|f| {
        f.render_stateful_widget(&e, Rect::new(0, 0, 20, 2), &mut st);
        look.finish(f.buffer_mut());
    })
    .unwrap();
    let buf = term.backend().buffer().clone();
    let a = at(&buf, 0, "a");
    assert!(buf[(a + 2, 0)].modifier.contains(Modifier::REVERSED), "the active line");
    assert!(
        !buf[(a, 0)].modifier.contains(Modifier::REVERSED),
        "the selection on it"
    );
    // On a line at rest, reverse video.
    st.select((2, 1), (2, 3));
    st.select((2, 1), (2, 3));
    let e = CodeEditor::new(&look)
        .line_numbers(false)
        .active_line(sokkel_tui::ActiveLine::Off);
    term.draw(|f| {
        f.render_stateful_widget(&e, Rect::new(0, 0, 20, 2), &mut st);
        look.finish(f.buffer_mut());
    })
    .unwrap();
    let buf = term.backend().buffer().clone();
    let d = at(&buf, 1, "d");
    assert!(buf[(d, 1)].modifier.contains(Modifier::REVERSED));
}

fn press(x: u16, y: u16) -> Pointer {
    Pointer::new(PointerKind::Press, Position::new(x, y))
}

#[test]
fn the_regexp_switch_reads_the_query_as_a_pattern() {
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let mut st = EditorState::new("run-12 run-7\nrun-x").focused(true);
    st.open_find(r"run-(\d+)");
    // As plain text nothing matches.
    assert_eq!(e.handle(&mut st, key(Key::Enter)), EditorEvent::Ignored);
    for _ in 0..4 {
        e.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::Regexp));
    e.handle(&mut st, key(Key::Char(' ')));
    let buf = draw(&e, &mut st, 130, 6);
    assert!(
        row(&buf, 0).contains(&format!("{} regexp", look.glyphs().checkbox_on)),
        "{}",
        row(&buf, 0)
    );
    // Enter in the replace field: $1 is the group.
    for _ in 0..2 {
        e.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::Replace));
    for c in "job-$1".chars() {
        e.handle(&mut st, key(Key::Char(c)));
    }
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.selection(), Some(((1, 1), (1, 7))));
    assert_eq!(e.handle(&mut st, key(Key::Enter)), EditorEvent::ValueChange);
    assert_eq!(st.text(), "job-12 run-7\nrun-x");
    // Replace all fills each match's own group; run-x is no match.
    e.handle(&mut st, key(Key::Tab));
    e.handle(&mut st, key(Key::Tab));
    assert_eq!(st.find_focus(), Some(FindFocus::ReplaceAll));
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.text(), "job-12 job-7\nrun-x");
    assert_eq!(e.tip(&st).as_deref(), Some("replaced 1 matches"));
    // A pattern that does not read finds nothing.
    let mut st = EditorState::new("ada (").focused(true);
    st.open_find("(");
    for _ in 0..4 {
        e.handle(&mut st, key(Key::Tab));
    }
    e.handle(&mut st, key(Key::Char(' ')));
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selection(), None);
}

#[test]
fn a_find_bar_button_is_accent_under_the_pointer_and_a_press_presses_it() {
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let mut st = EditorState::new("ada grace ada").focused(true);
    st.open_find("ada");
    let buf = draw(&e, &mut st, 130, 5);
    let x = at(&buf, 0, "next");
    let rest = buf[(x, 0)].bg;
    let accent = look.terminal(look.paint("code-editor.base.hover.searchButton", "ground").unwrap());
    assert_ne!(rest, accent);
    let over = Pointer::new(PointerKind::Move, Position::new(x, 0));
    assert_eq!(e.pointer(&mut st, over), EditorEvent::Moved);
    let buf = draw(&e, &mut st, 130, 5);
    assert_eq!(buf[(x, 0)].bg, accent, "accent under the pointer");
    assert_eq!(buf[(at(&buf, 0, "previous"), 0)].bg, rest, "the others at rest");
    // Off it, at rest again.
    let off = Pointer::new(PointerKind::Move, Position::new(x, 3));
    assert_eq!(e.pointer(&mut st, off), EditorEvent::Moved);
    let buf = draw(&e, &mut st, 130, 5);
    assert_eq!(buf[(x, 0)].bg, rest);
    // A press on next goes to the next match and focuses it.
    assert_eq!(e.pointer(&mut st, press(x, 0)), EditorEvent::Moved);
    assert_eq!(st.find_focus(), Some(FindFocus::Next));
    assert_eq!(st.selection(), Some(((1, 1), (1, 4))));
    // A press on the switch turns it; a press in the text puts the caret there.
    let buf = draw(&e, &mut st, 130, 5);
    e.pointer(&mut st, press(at(&buf, 0, "match case"), 0));
    assert_eq!(st.find_focus(), Some(FindFocus::MatchCase));
    let buf = draw(&e, &mut st, 130, 5);
    assert!(row(&buf, 0).contains(&format!("{} match case", look.glyphs().checkbox_on)));
    let gx = at(&buf, 2, "grace");
    e.pointer(&mut st, press(gx + 2, 2));
    assert_eq!(st.find_focus(), None, "focus in the text");
    assert_eq!(st.caret(), (1, 7));
}

#[test]
fn the_pointer_puts_the_caret_selects_by_a_drag_and_a_double_click_takes_a_word() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new("nightly-export\nsync-inventory").focused(true);
    let buf = draw(&e, &mut st, 40, 4);
    let x = at(&buf, 1, "sync");
    e.pointer(&mut st, press(x + 2, 1));
    assert_eq!(st.caret(), (2, 3));
    e.pointer(&mut st, Pointer::new(PointerKind::Drag, Position::new(x + 6, 1)));
    assert_eq!(st.selected().as_deref(), Some("nc-i"));
    e.pointer(&mut st, Pointer::new(PointerKind::Release, Position::new(x + 6, 1)));
    e.pointer(&mut st, press(x + 1, 0).clicks(2));
    assert_eq!(st.selected().as_deref(), Some("nightly"));
}

const JOB: &str =
    "{\n  \"job\": \"nightly-export\",\n  \"steps\": [\n    \"export\",\n    \"notify\"\n  ],\n  \"retries\": 3\n}";

#[test]
fn ctrl_dot_folds_the_block_at_the_caret_and_the_row_shows_its_placeholder() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Json).folding(true);
    let mut st = EditorState::new(JOB).focused(true);
    st.set_caret(3, 5);
    let buf = draw(&e, &mut st, 50, 8);
    let g = look.glyphs();
    assert!(
        row(&buf, 2).contains(g.chevron_down),
        "the open block's mark: {}",
        row(&buf, 2)
    );
    assert!(!row(&buf, 1).contains(g.chevron_down), "a line with no block has none");
    assert_eq!(e.handle(&mut st, ctrl('.')), EditorEvent::Moved);
    assert_eq!(st.folded(), vec![3]);
    let buf = draw(&e, &mut st, 50, 8);
    let r = row(&buf, 2);
    assert!(r.contains(&format!("\"steps\": [{}],", g.ellipsis)), "{r}");
    assert!(r.contains(g.chevron), "the folded mark: {r}");
    assert!(
        row(&buf, 3).contains("\"retries\""),
        "the hidden lines left out: {}",
        row(&buf, 3)
    );
    assert!(row(&buf, 3).contains("  7 "), "numbered as they are: {}", row(&buf, 3));
    // The placeholder on foldPlaceholder's ground.
    let px = at(&buf, 2, g.ellipsis);
    let ground = look.terminal(look.paint("code-editor.base.rest.foldPlaceholder", "ground").unwrap());
    assert_eq!(buf[(px, 2)].bg, ground);
    // Down steps over the block; Right steps over it whole.
    e.handle(&mut st, key(Key::Down));
    assert_eq!(st.caret().0, 7);
    e.handle(&mut st, key(Key::Up));
    assert_eq!(st.caret().0, 3);
    e.handle(&mut st, key(Key::End));
    e.handle(&mut st, key(Key::Left));
    e.handle(&mut st, key(Key::Left));
    assert_eq!(st.caret(), (6, 3), "before the closing bracket, on the folded row");
    e.handle(&mut st, key(Key::Left));
    assert_eq!(st.caret(), (3, 13), "over the block to where it opens");
    // Ctrl+Shift+. (Ctrl and what Shift+. types) unfolds it.
    assert_eq!(e.handle(&mut st, ctrl('>')), EditorEvent::Moved);
    assert!(st.folded().is_empty());
    // A fold the caret lands inside opens: the find bar, say.
    e.handle(&mut st, ctrl('.'));
    st.set_caret(4, 6);
    let _ = draw(&e, &mut st, 50, 8);
    assert!(st.folded().is_empty(), "opened for the caret");
}

#[test]
fn a_press_on_the_fold_mark_folds_and_edits_above_move_the_fold() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Json).folding(true);
    let mut st = EditorState::new(JOB).focused(true);
    let buf = draw(&e, &mut st, 50, 8);
    let x = at(&buf, 2, look.glyphs().chevron_down);
    let over = Pointer::new(PointerKind::Move, Position::new(x, 2));
    assert_eq!(e.pointer(&mut st, over), EditorEvent::Moved);
    let buf = draw(&e, &mut st, 50, 8);
    let lit = look.terminal(look.paint("code-editor.base.hover.foldGutter", "ink").unwrap());
    assert_eq!(buf[(x, 2)].fg, lit, "the mark in foreground under the pointer");
    assert_eq!(e.pointer(&mut st, press(x, 2)), EditorEvent::Moved);
    assert_eq!(st.folded(), vec![3]);
    // A line put in above moves it down with its block.
    st.set_caret(2, 1);
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.folded(), vec![4]);
    let buf = draw(&e, &mut st, 50, 8);
    e.pointer(&mut st, press(x, 3));
    assert!(st.folded().is_empty(), "pressed again, unfolded: {}", row(&buf, 3));
}

#[test]
fn yaml_folds_by_indent_and_markdown_by_heading() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Yaml).folding(true);
    let mut st =
        EditorState::new("job: rebuild-index\nsteps:\n  - run: export\n  - run: notify\nowner: grace").focused(true);
    st.set_caret(2, 1);
    e.handle(&mut st, ctrl('.'));
    let buf = draw(&e, &mut st, 50, 6);
    assert!(
        row(&buf, 1).contains(&format!("steps:{}", look.glyphs().ellipsis)),
        "{}",
        row(&buf, 1)
    );
    assert!(row(&buf, 2).contains("owner"));
    let e = CodeEditor::new(&look).language(Language::Markdown).folding(true);
    let mut st =
        EditorState::new("# Harbor\nThe nightly export.\n## Steps\nExport, then notify.\n# Juniper").focused(true);
    e.handle(&mut st, ctrl('.'));
    let buf = draw(&e, &mut st, 50, 6);
    assert!(
        row(&buf, 0).contains(&format!("# Harbor{}", look.glyphs().ellipsis)),
        "{}",
        row(&buf, 0)
    );
    assert!(
        row(&buf, 1).contains("# Juniper"),
        "to the next heading as high: {}",
        row(&buf, 1)
    );
    // Without folding the keys do nothing and there is no gutter.
    let plain = CodeEditor::new(&look).language(Language::Json);
    let mut st = EditorState::new(JOB).focused(true);
    st.set_caret(3, 1);
    assert_eq!(plain.handle(&mut st, ctrl('.')), EditorEvent::Ignored);
}

#[test]
fn markdown_colors_its_pieces_and_ctrl_with_a_press_follows_a_wiki_link() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Markdown).follows(true);
    let mut st = EditorState::new("# Harbor\nSee [[Nightly export#Steps|the steps]] and `code`.").focused(true);
    let buf = draw(&e, &mut st, 60, 4);
    let ink = |p: &str| look.terminal(look.paint(&format!("code-editor.base.rest.{p}"), "ink").unwrap());
    assert_eq!(buf[(at(&buf, 0, "Harbor"), 0)].fg, ink("syntax-heading"));
    let lx = at(&buf, 1, "[[");
    assert_eq!(buf[(lx, 1)].fg, ink("syntax-link"));
    assert_eq!(buf[(at(&buf, 1, "`code"), 1)].fg, ink("syntax-string"));
    assert!(!buf[(lx + 3, 1)].modifier.contains(Modifier::UNDERLINED));
    // Ctrl held over the editor: the links underlined.
    let held = Pointer::new(PointerKind::Move, Position::new(lx + 3, 1)).ctrl();
    assert_eq!(e.pointer(&mut st, held), EditorEvent::Moved);
    let buf = draw(&e, &mut st, 60, 4);
    assert!(buf[(lx + 3, 1)].modifier.contains(Modifier::UNDERLINED));
    assert!(!buf[(at(&buf, 1, "and"), 1)].modifier.contains(Modifier::UNDERLINED));
    // A press without Ctrl puts the caret; with Ctrl it follows.
    assert_eq!(e.pointer(&mut st, press(lx + 3, 1)), EditorEvent::Moved);
    assert_eq!(e.pointer(&mut st, press(lx + 3, 1).ctrl()), EditorEvent::Follow);
    let link = st.followed().unwrap();
    assert_eq!(link.target, "Nightly export");
    assert_eq!(link.heading.as_deref(), Some("Steps"));
    assert_eq!(link.label.as_deref(), Some("the steps"));
    // Without follows, Ctrl with a press is a press.
    let plain = CodeEditor::new(&look).language(Language::Markdown);
    let _ = draw(&plain, &mut st, 60, 4);
    assert_eq!(plain.pointer(&mut st, press(lx + 3, 1).ctrl()), EditorEvent::Moved);
}

fn job_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "required": ["job"],
        "additionalProperties": false,
        "properties": {
            "job": { "type": "string", "description": "The job's name." },
            "retries": { "type": "integer", "minimum": 0, "maximum": 5, "default": 3 },
            "state": { "enum": ["queued", "running", "failed"] },
            "notify": { "type": "boolean" },
            "owner": { "type": "string", "deprecated": true },
            "retry": {
                "type": "object",
                "required": ["attempts", "backoff"],
                "properties": {
                    "attempts": { "type": "integer" },
                    "backoff": { "enum": ["linear", "exponential"] }
                }
            }
        }
    })
}

/// A problem's line, its columns and its words.
type Said = (usize, Option<(usize, usize)>, String);

fn messages(e: &CodeEditor, st: &EditorState) -> Vec<Said> {
    e.problems(st)
        .into_iter()
        .map(|m| (m.line, m.range, m.message.unwrap_or_default()))
        .collect()
}

#[test]
fn a_schema_checks_json_as_it_is_typed_in_its_words() {
    let look = look();
    let schema = job_schema();
    let e = CodeEditor::new(&look).language(Language::Json).schema(&schema);
    let st = EditorState::new("{\n  \"retries\": 9,\n  \"state\": \"done\",\n  \"owner\": \"ada\",\n  \"host\": 1\n}");
    let found = messages(&e, &st);
    assert!(
        found.contains(&(1, Some((1, 2)), "Missing the property job".into())),
        "{found:?}"
    );
    assert!(
        found.contains(&(2, Some((14, 15)), "Must be at most 5".into())),
        "{found:?}"
    );
    assert!(found.contains(&(
        3,
        Some((12, 18)),
        "Expected one of \"queued\", \"running\", \"failed\"".into()
    )));
    assert!(found.contains(&(
        4,
        Some((12, 17)),
        "Deprecated: still accepted, and may be removed in a later version".into()
    )));
    assert!(
        found.contains(&(5, Some((3, 9)), "host is not a known property".into())),
        "{found:?}"
    );
    let tones: Vec<sokkel_tui::MarkTone> = e.problems(&st).iter().map(|m| m.tone).collect();
    assert!(
        tones.contains(&sokkel_tui::MarkTone::Warning),
        "the deprecated key a warning"
    );
    // Drawn as marks: the lint gutter's dot and the range underlined; the status line says them.
    let mut st = st.focused(true);
    st.set_caret(2, 3);
    let buf = draw(&e, &mut st, 50, 7);
    assert!(row(&buf, 1).contains(look.glyphs().status_dot));
    assert_eq!(e.tip(&st).as_deref(), Some("Must be at most 5"));
    // A type, and a document that is not JSON.
    let st = EditorState::new("{ \"job\": 3 }");
    assert_eq!(messages(&e, &st), vec![(1, Some((10, 11)), "Expected a string".into())]);
    let st = EditorState::new("{ \"job\": \"a\",, }");
    assert_eq!(messages(&e, &st), vec![(1, Some((14, 15)), "Not valid JSON".into())]);
    let st = EditorState::new("{ \"job\": \"a\", \"retry\": { \"attempts\": \"x\" } }");
    let found: Vec<String> = messages(&e, &st).into_iter().map(|m| m.2).collect();
    assert_eq!(found, vec!["Expected an integer", "Missing the property backoff"]);
}

#[test]
fn a_schema_checks_yaml_too() {
    let look = look();
    let schema = job_schema();
    let e = CodeEditor::new(&look).language(Language::Yaml).schema(&schema);
    let st = EditorState::new("job: rebuild-index\nretries: -1\nretry:\n  attempts: 2\nstate: queued");
    assert_eq!(
        messages(&e, &st),
        vec![
            (2, Some((10, 12)), "Must be at least 0".into()),
            (3, Some((1, 6)), "Missing the property backoff".into()),
        ]
    );
    let st = EditorState::new("job: a\n  bad: b");
    assert_eq!(messages(&e, &st)[0].2, "Not valid YAML");
    // Plain text and SQL are never checked.
    let sql = CodeEditor::new(&look).language(Language::Sql).schema(&schema);
    assert!(sql.problems(&EditorState::new("select 1")).is_empty());
}

#[test]
fn ctrl_space_offers_the_schema_s_keys_and_enter_puts_one_in() {
    let look = look();
    let schema = job_schema();
    let e = CodeEditor::new(&look).language(Language::Json).schema(&schema);
    let mut st = EditorState::new("{\n  \"job\": \"a\",\n  \n}").focused(true);
    st.set_caret(3, 3);
    assert_eq!(e.handle(&mut st, ctrl(' ')), EditorEvent::Moved);
    let (offered, chosen) = st.offered();
    assert_eq!(chosen, 0);
    assert!(
        !offered.contains(&"job".to_string()),
        "a key already written is not offered: {offered:?}"
    );
    assert_eq!(
        offered.last().map(String::as_str),
        Some("owner"),
        "the deprecated one last: {offered:?}"
    );
    // Typing narrows it, and Enter puts the key in with its default selected.
    e.handle(&mut st, key(Key::Char('"')));
    e.handle(&mut st, key(Key::Char('r')));
    e.handle(&mut st, key(Key::Char('e')));
    let (offered, _) = st.offered();
    assert_eq!(offered, vec!["retries", "retry"]);
    assert_eq!(e.tip(&st).as_deref(), Some("integer"), "the chosen one's detail");
    assert_eq!(e.handle(&mut st, key(Key::Enter)), EditorEvent::ValueChange);
    assert_eq!(st.text(), "{\n  \"job\": \"a\",\n  \"retries\": 3\n}");
    assert_eq!(st.selected().as_deref(), Some("3"));
    assert!(!st.completing());
    // A value: the enum's.
    let mut st = EditorState::new("{ \"state\":  }").focused(true);
    st.set_caret(1, 12);
    e.handle(&mut st, ctrl(' '));
    assert_eq!(st.offered().0, vec!["failed", "queued", "running"]);
    e.handle(&mut st, key(Key::Down));
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.text(), "{ \"state\": \"queued\" }");
    // Escape closes the list and keeps the text.
    let mut st = EditorState::new("{ \"state\":  }").focused(true);
    st.set_caret(1, 12);
    e.handle(&mut st, ctrl(' '));
    e.handle(&mut st, key(Key::Escape));
    assert!(!st.completing());
}

#[test]
fn a_key_whose_object_requires_keys_goes_in_whole_and_tab_goes_through_its_fields() {
    let look = look();
    let schema = job_schema();
    let e = CodeEditor::new(&look).language(Language::Json).schema(&schema);
    let mut st = EditorState::new("{\n  \"job\": \"a\",\n  \"retry\n}").focused(true);
    st.set_caret(3, 9);
    assert!(st.completing() || e.handle(&mut st, ctrl(' ')) == EditorEvent::Moved);
    assert_eq!(st.offered().0[0], "retry");
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(
        st.text(),
        "{\n  \"job\": \"a\",\n  \"retry\": {\n    \"attempts\": 0,\n    \"backoff\": \"linear\"\n  }\n}"
    );
    assert_eq!(st.selected().as_deref(), Some("0"), "the first field");
    for c in "12".chars() {
        e.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(e.handle(&mut st, key(Key::Tab)), EditorEvent::Moved);
    assert_eq!(st.selected().as_deref(), Some("\"linear\""), "the next field");
    e.handle(&mut st, key(Key::Tab));
    assert_eq!(st.selected(), None, "past the last, the snippet ends");
    assert!(st.text().contains("\"attempts\": 12,"));
    // YAML: the keys under the line's indent.
    let e = CodeEditor::new(&look).language(Language::Yaml).schema(&schema);
    let mut st = EditorState::new("job: a\nretry:\n  b").focused(true);
    st.set_caret(3, 4);
    e.handle(&mut st, ctrl(' '));
    assert_eq!(st.offered().0, vec!["backoff"]);
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.text(), "job: a\nretry:\n  backoff: ");
    e.handle(&mut st, ctrl(' '));
    assert_eq!(st.offered().0, vec!["exponential", "linear"]);
}

#[test]
fn the_app_s_words_and_link_names_are_offered_while_typing() {
    let look = look();
    let words = [
        sokkel_tui::Completion::new("select").detail("keyword"),
        sokkel_tui::Completion::new("state").docs("The run's state."),
    ];
    let e = CodeEditor::new(&look)
        .language(Language::Sql)
        .completions(words.clone());
    let mut st = EditorState::new("").focused(true);
    e.handle(&mut st, key(Key::Char('s')));
    assert_eq!(st.offered().0, vec!["select", "state"]);
    e.handle(&mut st, key(Key::Char('t')));
    assert_eq!(
        st.offered().0,
        vec!["state", "select"],
        "the one it starts first, then letters in order"
    );
    assert_eq!(
        e.tip(&st).as_deref(),
        Some("The run's state."),
        "its docs in the status line"
    );
    // The list under the word, the chosen row on completion's selected ground.
    let mut term = Terminal::new(TestBackend::new(40, 8)).unwrap();
    term.draw(|f| {
        f.render_stateful_widget(&e, Rect::new(0, 0, 40, 3), &mut st);
        e.render_popups(f.area(), f.buffer_mut(), &st);
    })
    .unwrap();
    let buf = term.backend().buffer().clone();
    let y = (0..8).find(|&y| row(&buf, y).contains("state") && y > 0).unwrap();
    let x = at(&buf, y, "state");
    let lit = look.terminal(look.paint("code-editor.base.selected.completion", "ground").unwrap());
    assert_eq!(buf[(x, y)].bg, lit);
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.text(), "state");
    // A space closes it; nothing is offered before a word starts.
    e.handle(&mut st, key(Key::Char(' ')));
    assert!(!st.completing());
    // [[ offers the links, put in with the closing brackets.
    let e = CodeEditor::new(&look).language(Language::Markdown).links([
        sokkel_tui::Completion::new("Nightly export"),
        sokkel_tui::Completion::new("Harbor"),
    ]);
    let mut st = EditorState::new("See ").focused(true);
    st.set_caret(1, 5);
    e.handle(&mut st, key(Key::Char('[')));
    e.handle(&mut st, key(Key::Char('[')));
    assert_eq!(st.offered().0, vec!["Harbor", "Nightly export"]);
    e.handle(&mut st, key(Key::Char('n')));
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.text(), "See [[Nightly export]]");
}

#[test]
fn the_pointer_resting_on_a_word_shows_its_tooltip_and_the_caret_says_it() {
    let look = look();
    let describe = |w: &str| (w == "nightly").then(|| "Runs at two.".to_string());
    let e = CodeEditor::new(&look).hover(&describe);
    let mut st = EditorState::new("the nightly export").focused(true);
    let _ = draw(&e, &mut st, 40, 4);
    let mut term = Terminal::new(TestBackend::new(40, 8)).unwrap();
    let area = Rect::new(0, 4, 40, 3);
    term.draw(|f| f.render_stateful_widget(&e, area, &mut st)).unwrap();
    let buf = term.backend().buffer().clone();
    let x = at(&buf, 4, "nightly");
    e.pointer(&mut st, Pointer::new(PointerKind::Move, Position::new(x + 2, 4)));
    assert_eq!(e.tick(&mut st, 1_000), EditorEvent::Ignored);
    assert_eq!(e.tick(&mut st, 1_000 + sokkel_tui::HOVER_MS), EditorEvent::Moved);
    term.draw(|f| {
        f.render_stateful_widget(&e, area, &mut st);
        e.render_popups(f.area(), f.buffer_mut(), &st);
    })
    .unwrap();
    let buf = term.backend().buffer().clone();
    let y = (0..4)
        .find(|&y| row(&buf, y).contains("Runs at two."))
        .expect("the tooltip over the word");
    let ground = look.terminal(look.paint("code-editor.base.rest.tooltip", "ground").unwrap());
    assert_eq!(buf[(at(&buf, y, "Runs"), y)].bg, ground);
    // Off the word, it goes.
    e.pointer(&mut st, Pointer::new(PointerKind::Move, Position::new(x + 12, 4)));
    let mut b2 = Buffer::empty(Rect::new(0, 0, 40, 8));
    e.render_popups(b2.area, &mut b2, &st);
    assert!(!snapshot::text(&b2).contains("Runs"));
    // The caret in the word: the status line says it.
    st.set_caret(1, 7);
    assert_eq!(e.tip(&st).as_deref(), Some("Runs at two."));
    // The schema's words on a key, and a problem's message on its range.
    let schema = job_schema();
    let e = CodeEditor::new(&look).language(Language::Json).schema(&schema);
    let mut st = EditorState::new("{ \"job\": \"a\" }");
    st.set_caret(1, 5);
    assert_eq!(e.tip(&st).as_deref(), Some("string: The job's name."));
    let mut st = EditorState::new("{ \"job\": 3 }");
    let mut term = Terminal::new(TestBackend::new(40, 8)).unwrap();
    let area = Rect::new(0, 4, 40, 3);
    term.draw(|f| f.render_stateful_widget(&e, area, &mut st)).unwrap();
    let buf = term.backend().buffer().clone();
    let x = at(&buf, 4, "3 }");
    e.pointer(&mut st, Pointer::new(PointerKind::Move, Position::new(x, 4)));
    e.tick(&mut st, 0);
    e.tick(&mut st, 500);
    let mut b2 = Buffer::empty(Rect::new(0, 0, 40, 8));
    e.render_popups(b2.area, &mut b2, &st);
    assert!(
        snapshot::text(&b2).contains("Expected a string"),
        "{}",
        snapshot::text(&b2)
    );
}

/// A cell's ink as a paint of the editor's draws it.
fn ink(look: &Look, piece: &str) -> ratatui::style::Color {
    look.terminal(look.paint(&format!("code-editor.base.rest.{piece}"), "ink").unwrap())
}

#[test]
fn jq_is_colored_as_its_stream_parser_reads_it() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Jq);
    let mut st = EditorState::new("def late: .runs[] | select(.ok) # why\n\"at \\(.at)\" | @csv");
    let buf = draw(&e, &mut st, 60, 3);
    let fg = |y: u16, pat: &str| buf[(at(&buf, y, pat), y)].fg;
    assert_eq!(fg(0, "def"), ink(&look, "syntax-keyword"));
    assert_eq!(fg(0, ".runs"), ink(&look, "syntax-property"));
    assert_eq!(fg(0, "select"), ink(&look, "syntax-function"));
    assert_eq!(fg(0, "|"), ink(&look, "syntax-operator"));
    assert_eq!(fg(0, "# why"), ink(&look, "syntax-comment"));
    // A name `def` defines keeps the text's ink, as the web gives it no color.
    assert_eq!(fg(0, "late"), ink(&look, "text"));
    // A string, its interpolation's code colored as code, and a format.
    assert_eq!(fg(1, "\"at"), ink(&look, "syntax-string"));
    assert_eq!(fg(1, ".at)"), ink(&look, "syntax-property"));
    assert_eq!(fg(1, "@csv"), ink(&look, "syntax-string"));
}

#[test]
fn jinja_colors_its_tags_comments_and_what_a_tag_holds() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Jinja);
    let mut st = EditorState::new("{# a\nnote #} {% for run in runs %}\n{{ run.job | upper }} true");
    let buf = draw(&e, &mut st, 60, 4);
    let fg = |y: u16, pat: &str| buf[(at(&buf, y, pat), y)].fg;
    // A comment kept open across lines.
    assert_eq!(fg(0, "{#"), ink(&look, "syntax-comment"));
    assert_eq!(fg(1, "note"), ink(&look, "syntax-comment"));
    assert_eq!(fg(1, "{%"), ink(&look, "syntax-tag"));
    assert_eq!(fg(1, "for"), ink(&look, "syntax-keyword"));
    assert_eq!(fg(1, "%}"), ink(&look, "syntax-tag"));
    assert_eq!(fg(2, "|"), ink(&look, "syntax-operator"));
    // Outside a tag the text keeps its ink.
    assert_eq!(fg(2, "true"), ink(&look, "text"));
}

#[test]
fn bracket_colors_go_by_depth_and_skip_strings() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Json).bracket_colors(true);
    let mut st = EditorState::new("[[{\"a\": \"b(\"}]]");
    let buf = draw(&e, &mut st, 40, 3);
    let x = at(&buf, 0, "[[");
    let depth = |n: usize| look.terminal(look.color(&format!("code-bracket-{n}")));
    assert_eq!(buf[(x, 0)].fg, depth(1));
    assert_eq!(buf[(x + 1, 0)].fg, depth(2));
    assert_eq!(buf[(x + 2, 0)].fg, depth(3));
    // The bracket in the string keeps the string's ink.
    assert_eq!(buf[(at(&buf, 0, "("), 0)].fg, ink(&look, "syntax-string"));
    let close = at(&buf, 0, "}]]");
    assert_eq!(buf[(close, 0)].fg, depth(3));
    assert_eq!(buf[(close + 1, 0)].fg, depth(2));
    assert_eq!(buf[(close + 2, 0)].fg, depth(1));
    // Without them, punctuation's ink.
    let plain = CodeEditor::new(&look).language(Language::Json);
    let buf = draw(&plain, &mut st, 40, 3);
    assert_eq!(buf[(x + 1, 0)].fg, ink(&look, "syntax-punctuation"));
}

#[test]
fn indent_guides_stand_at_each_step_of_the_leading_spaces() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Yaml).indent_guides(true);
    let mut st = EditorState::new("steps:\n    - run: export\n  \nowner: ada");
    let buf = draw(&e, &mut st, 40, 5);
    let x = at(&buf, 0, "steps");
    let down = look.box_glyphs("radius-control").down;
    let rule = look.terminal(look.paint("code-editor.base.rest.indentGuide", "rule").unwrap());
    assert_eq!(buf[(x, 1)].symbol(), down);
    assert_eq!(buf[(x, 1)].fg, rule);
    assert_eq!(buf[(x + 1, 1)].symbol(), " ");
    assert_eq!(buf[(x + 2, 1)].symbol(), down);
    // A line of spaces alone has none, nor one with less than a step.
    assert_eq!(buf[(x, 2)].symbol(), " ");
    assert_eq!(buf[(x, 0)].symbol(), "s");
}

#[test]
fn wrap_folds_a_long_line_onto_rows_and_the_arrows_go_by_them() {
    let look = look();
    let e = CodeEditor::new(&look).wrap(true);
    let mut st = EditorState::new("one two three four five six seven\nend").focused(true);
    // Edges, a gutter of five and a column each side of the text: 12 columns of text.
    let buf = draw(&e, &mut st, 20, 5);
    assert!(row(&buf, 0).contains("one two "), "{}", row(&buf, 0));
    assert!(row(&buf, 1).contains("three four"), "{}", row(&buf, 1));
    assert!(row(&buf, 2).contains("five six"), "{}", row(&buf, 2));
    assert!(row(&buf, 3).contains("seven"), "{}", row(&buf, 3));
    // The number on the line's first row only.
    assert!(row(&buf, 0).contains('1') && !row(&buf, 1).contains('1'));
    assert!(row(&buf, 4).contains("2  end"), "{}", row(&buf, 4));
    // Down goes to the next drawn row of the same line, End to its last cell.
    e.handle(&mut st, key(Key::Down));
    assert_eq!(st.caret(), (1, 9));
    // Before the space the row breaks after.
    e.handle(&mut st, key(Key::End));
    assert_eq!(st.caret(), (1, 19));
    e.handle(&mut st, key(Key::Home));
    assert_eq!(st.caret(), (1, 9));
    let buf = draw(&e, &mut st, 20, 5);
    let cursor = st.cursor_position().unwrap();
    assert_eq!(cursor.y, 1);
    assert_eq!(cursor.x, at(&buf, 1, "three"));
    // Unwrapped, the line scrolls sideways and is cut.
    let flat = CodeEditor::new(&look);
    let buf = draw(&flat, &mut st, 20, 5);
    assert!(row(&buf, 1).contains("end"), "{}", row(&buf, 1));
}

#[test]
fn ctrl_comma_folds_every_block_and_ctrl_shift_comma_unfolds_them() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Yaml).folding(true);
    let mut st = EditorState::new("job: harbor\nsteps:\n  - run: export\n    to:\n      host: a\nowner:\n  name: ada")
        .focused(true);
    assert_eq!(e.handle(&mut st, ctrl(',')), EditorEvent::Moved);
    assert_eq!(st.folded(), vec![2, 6]);
    let buf = draw(&e, &mut st, 40, 6);
    assert!(row(&buf, 1).contains("steps:"), "{}", row(&buf, 1));
    assert!(row(&buf, 2).contains("owner:"), "{}", row(&buf, 2));
    assert_eq!(e.handle(&mut st, KeyPress::ctrl(Key::Char('<'))), EditorEvent::Moved);
    assert!(st.folded().is_empty());
    assert_eq!(e.handle(&mut st, ctrl('<')), EditorEvent::Ignored);
    // The same as the app's commands, for its own keys.
    e.fold_all(&mut st);
    assert_eq!(st.folded(), vec![2, 6]);
    e.unfold_all(&mut st);
    assert!(st.folded().is_empty());
}

#[test]
fn the_apps_keys_stand_over_the_editors_own() {
    let look = look();
    let e = CodeEditor::new(&look)
        .runs(true)
        .keys(["Mod-s", "Ctrl-Shift-k", "F5", "Alt-x", "Mod-Enter", "Shift-Tab"]);
    let mut st = EditorState::new("select 1").focused(true);
    assert_eq!(e.handle(&mut st, ctrl('s')), EditorEvent::Bound(0));
    assert_eq!(e.handle(&mut st, ctrl('K')), EditorEvent::Bound(1));
    assert_eq!(e.handle(&mut st, ctrl('k')), EditorEvent::Ignored);
    assert_eq!(e.handle(&mut st, key(Key::F(5))), EditorEvent::Bound(2));
    // Mod+Enter is the app's, over onRun.
    assert_eq!(e.handle(&mut st, KeyPress::ctrl(Key::Enter)), EditorEvent::Bound(4));
    assert_eq!(e.handle(&mut st, key(Key::BackTab)), EditorEvent::Bound(5));
    // An Alt chord never reaches it.
    let mut alt = KeyPress::new(Key::Char('x'));
    alt.alt = true;
    assert_eq!(e.handle(&mut st, alt), EditorEvent::Ignored);
    // A plain s is typed.
    assert_eq!(e.handle(&mut st, key(Key::Char('s'))), EditorEvent::ValueChange);
}

#[test]
fn past_a_megabyte_the_reading_aids_and_folding_are_dropped() {
    let look = look();
    let e = CodeEditor::new(&look)
        .language(Language::Json)
        .bracket_colors(true)
        .folding(true);
    let big = format!("[{}\n1]", " ".repeat(1_000_001));
    let mut st = EditorState::new(&big).focused(true);
    let buf = draw(&e, &mut st, 30, 3);
    assert_eq!(buf[(at(&buf, 0, "["), 0)].fg, ink(&look, "syntax-punctuation"));
    assert_eq!(e.handle(&mut st, ctrl(',')), EditorEvent::Ignored);
}

#[test]
fn a_failed_choice_says_the_branch_that_fits_and_one_of_says_more_than_one() {
    let look = look();
    let schema = serde_json::json!({
        "type": "object",
        "properties": {
            "step": { "oneOf": [
                { "type": "object", "properties": { "run": { "const": "export" }, "to": { "type": "string" } }, "required": ["run", "to"] },
                { "type": "object", "properties": { "run": { "const": "notify" }, "people": { "type": "array" } }, "required": ["run", "people"] }
            ] },
            "owner": { "anyOf": [{ "type": "string", "minLength": 3 }, { "type": "null" }] },
            "retries": { "oneOf": [{ "type": "integer" }, { "minimum": 0 }] }
        }
    });
    let e = CodeEditor::new(&look).language(Language::Json).schema(&schema);
    let said = |text: &str| -> Vec<String> { messages(&e, &EditorState::new(text)).into_iter().map(|m| m.2).collect() };
    // The branch whose const matches: only its own issue.
    assert_eq!(
        said("{ \"step\": { \"run\": \"notify\" } }"),
        vec!["Missing the property people"]
    );
    // A const no branch takes: the values it takes.
    assert_eq!(
        said("{ \"step\": { \"run\": \"sync\" } }"),
        vec!["Expected one of \"export\", \"notify\""]
    );
    // A nullable field says what is wrong with the real branch, not that it is not null.
    assert_eq!(said("{ \"owner\": \"ad\" }"), vec!["Use at least 3 characters"]);
    assert_eq!(said("{ \"owner\": 4 }"), vec!["Expected a string"]);
    assert!(said("{ \"owner\": null }").is_empty());
    // Two branches pass a oneOf: that is the issue.
    assert_eq!(
        said("{ \"retries\": 3 }"),
        vec!["Must match exactly one schema in oneOf"]
    );
    assert!(said("{ \"retries\": -1 }").is_empty());
    // An `if` decides which of `then` and `else` applies.
    let schema = serde_json::json!({
        "if": { "properties": { "run": { "const": "notify" } } },
        "then": { "required": ["people"] },
        "else": { "required": ["target"] }
    });
    let e = CodeEditor::new(&look).language(Language::Json).schema(&schema);
    let said = |text: &str| -> Vec<String> { messages(&e, &EditorState::new(text)).into_iter().map(|m| m.2).collect() };
    assert_eq!(said("{ \"run\": \"notify\" }"), vec!["Missing the property people"]);
    assert_eq!(said("{ \"run\": \"export\" }"), vec!["Missing the property target"]);
}

#[test]
fn yaml_one_point_one_reads_its_own_booleans_and_numbers() {
    let look = look();
    let schema = serde_json::json!({
        "type": "object",
        "properties": { "on": { "type": "boolean" }, "mode": { "type": "integer", "maximum": 8 } }
    });
    let e = CodeEditor::new(&look).language(Language::Yaml).schema(&schema);
    let old = e.clone().yaml_version(sokkel_tui::YamlVersion::V1_1);
    let st = EditorState::new("on: yes\nmode: 010");
    // 1.2: yes is a string and 010 ten; 1.1: a boolean and eight.
    let found: Vec<String> = messages(&e, &st).into_iter().map(|m| m.2).collect();
    assert_eq!(found, vec!["Expected a boolean", "Must be at most 8"]);
    assert!(messages(&old, &st).is_empty(), "{:?}", messages(&old, &st));
    let st = EditorState::new("on: off\nmode: 1:30");
    let found: Vec<String> = messages(&old, &st).into_iter().map(|m| m.2).collect();
    assert_eq!(found, vec!["Must be at most 8"]);
}

#[test]
fn yaml_reads_tags_streams_and_explicit_keys() {
    let look = look();
    let schema = serde_json::json!({
        "type": "object",
        "required": ["job"],
        "properties": { "job": { "type": "string" }, "retries": { "type": "integer" } }
    });
    let e = CodeEditor::new(&look).language(Language::Yaml).schema(&schema);
    // A tag is read past; a tag alone on a row has its node under it.
    let st = EditorState::new("--- !job\njob: !!str nightly-export\nretries: !!int 2\nsteps: !!seq\n  - export");
    assert!(messages(&e, &st).is_empty(), "{:?}", messages(&e, &st));
    // A stream: each document checked on its own, its problem where it is written.
    let st = EditorState::new("%YAML 1.2\n---\njob: a\n---\nretries: x\n...\n");
    let found = messages(&e, &st);
    assert_eq!(
        found,
        vec![
            (5, Some((1, 11)), "Missing the property job".into()),
            (5, Some((10, 11)), "Expected an integer".into())
        ],
        "{found:?}"
    );
    // An explicit key, its value on the row under it.
    let st = EditorState::new("? job\n: harbor\n? retries\n: two");
    let found: Vec<String> = messages(&e, &st).into_iter().map(|m| m.2).collect();
    assert_eq!(found, vec!["Expected an integer"]);
}

#[test]
fn two_editors_edit_one_shared_document_each_with_its_own_caret() {
    let look = look();
    let doc = sokkel_tui::SharedDocument::new("job: sync-inventory\nretries: 2\nowner: ada");
    let e = CodeEditor::new(&look).language(Language::Yaml);
    let mut pane = EditorState::shared(&doc).focused(true);
    let mut window = EditorState::shared(&doc).focused(true);
    window.set_caret(3, 8);
    // A line put in at the top of one moves the other's caret down with its line.
    pane.set_caret(1, 1);
    assert_eq!(e.handle(&mut pane, key(Key::Enter)), EditorEvent::ValueChange);
    assert_eq!(doc.text(), "\njob: sync-inventory\nretries: 2\nowner: ada");
    let _ = draw(&e, &mut window, 40, 6);
    assert_eq!(window.text(), doc.text());
    assert_eq!(window.caret(), (4, 8));
    // One history: Ctrl+Z in the other editor undoes the first one's edit.
    assert!(doc.can_undo());
    assert_eq!(e.handle(&mut window, ctrl('z')), EditorEvent::ValueChange);
    assert_eq!(doc.text(), "job: sync-inventory\nretries: 2\nowner: ada");
    let _ = draw(&e, &mut pane, 40, 6);
    assert_eq!(pane.text(), doc.text());
    // A new editor opens where the last one left its caret.
    window.set_caret(2, 4);
    let _ = e.handle(&mut window, key(Key::Right));
    assert_eq!(EditorState::shared(&doc).caret(), (2, 5));
    // The app's own change: a step to undo, or a new text that cannot be.
    doc.replace("job: send-digest");
    let _ = draw(&e, &mut pane, 40, 6);
    assert_eq!(pane.text(), "job: send-digest");
    assert!(doc.undo());
    assert_eq!(doc.text(), "job: sync-inventory\nretries: 2\nowner: ada");
    doc.set_text("job: import-orders");
    assert!(!doc.can_undo());
}

#[test]
fn the_document_is_read_for_the_app_at_the_start_and_once_an_edit_rests() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Yaml);
    let mut st = EditorState::new("job: harbor\n---\njob: juniper").focused(true);
    assert_eq!(e.tick(&mut st, 1_000), EditorEvent::Document);
    let (value, all) = e.document(&st).unwrap();
    assert_eq!(value["job"], "harbor");
    assert_eq!(all.unwrap()[1]["job"], "juniper");
    assert_eq!(e.tick(&mut st, 1_010), EditorEvent::Ignored);
    st.set_caret(1, 12);
    let _ = e.handle(&mut st, key(Key::Char('s')));
    assert_eq!(e.tick(&mut st, 2_000), EditorEvent::Ignored);
    assert_eq!(e.tick(&mut st, 2_000 + sokkel_tui::READ_MS - 1), EditorEvent::Ignored);
    assert_eq!(e.tick(&mut st, 2_000 + sokkel_tui::READ_MS), EditorEvent::Document);
    assert_eq!(e.document(&st).unwrap().0["job"], "harbors");
    // Text that does not read is not handed on.
    let _ = e.handle(&mut st, key(Key::Char(':')));
    let _ = e.handle(&mut st, key(Key::Enter));
    let _ = e.handle(&mut st, key(Key::Char(' ')));
    let _ = e.handle(&mut st, key(Key::Char(' ')));
    let _ = e.handle(&mut st, key(Key::Char('x')));
    let _ = e.tick(&mut st, 3_000);
    assert_eq!(e.tick(&mut st, 4_000), EditorEvent::Ignored);
}

#[test]
fn a_document_names_its_schema_and_the_app_resolves_it() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Json);
    let mut st = EditorState::new("{\n  \"$schema\": \"https://example.org/job.json\",\n  \"retries\": \"x\"\n}");
    assert_eq!(e.tick(&mut st, 0), EditorEvent::Resolve);
    assert_eq!(st.schema_address(), Some("https://example.org/job.json"));
    let schema = serde_json::json!({ "properties": { "retries": { "type": "integer" } } });
    st.resolve("https://example.org/job.json", Some(schema));
    let found: Vec<String> = messages(&e, &st).into_iter().map(|m| m.2).collect();
    assert_eq!(found, vec!["Expected an integer"]);
    // A new address is asked for once typing in it has paused.
    let mut st = st.focused(true);
    st.set_caret(2, 43);
    let _ = e.handle(&mut st, key(Key::Char('5')));
    assert_eq!(e.tick(&mut st, 100), EditorEvent::Ignored);
    assert!(
        messages(&e, &st).is_empty(),
        "the old address's schema is not this one's"
    );
    assert_eq!(e.tick(&mut st, 100 + sokkel_tui::READ_MS), EditorEvent::Document);
    assert_eq!(e.tick(&mut st, 100 + sokkel_tui::RESOLVE_MS - 1), EditorEvent::Ignored);
    assert_eq!(e.tick(&mut st, 100 + sokkel_tui::RESOLVE_MS), EditorEvent::Resolve);
    assert_eq!(st.schema_address(), Some("https://example.org/job.json5"));
    // YAML names it by a comment line.
    let e = CodeEditor::new(&look).language(Language::Yaml);
    let mut st = EditorState::new("# yaml-language-server: $schema=https://example.org/digest.json\njob: send-digest");
    assert_eq!(e.tick(&mut st, 0), EditorEvent::Resolve);
    assert_eq!(st.schema_address(), Some("https://example.org/digest.json"));
}

#[test]
fn a_document_naming_the_2020_12_dialect_is_checked_against_its_meta_schema() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Json);
    let doc = |body: &str| format!("{{\n  \"$schema\": \"{JSON_SCHEMA_2020_12_ID}\",\n{body}\n}}");
    let mut st = EditorState::new(&doc("  \"type\": \"object\",\n  \"required\": [\"code\"]"));
    assert_eq!(e.tick(&mut st, 0), EditorEvent::Resolve);
    assert!(messages(&e, &st).is_empty(), "a schema that is one passes");
    let mut st = EditorState::new(&doc("  \"type\": \"object\",\n  \"required\": \"code\""));
    e.tick(&mut st, 0);
    // The app answers none: the dialect's own meta-schema checks it, as the web's checker does.
    st.resolve(JSON_SCHEMA_2020_12_ID, None);
    assert_eq!(
        messages(&e, &st),
        vec![(4, Some((15, 21)), "Expected an array".to_string())]
    );
    // The app's answer stands over it.
    st.resolve(JSON_SCHEMA_2020_12_ID, Some(serde_json::json!({})));
    assert!(messages(&e, &st).is_empty());
    // A trailing # names the same dialect, in YAML too.
    let e = CodeEditor::new(&look).language(Language::Yaml);
    let mut st = EditorState::new(&format!(
        "$schema: \"{JSON_SCHEMA_2020_12_ID}#\"\ntype: object\nproperties:\n  code:\n    type: text\n"
    ));
    e.tick(&mut st, 0);
    let found = messages(&e, &st);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 5, "on the type it is about: {found:?}");
    // Another address with no answer is not checked.
    let mut st = EditorState::new("$schema: https://example.org/job.json\ntype: 4\n");
    e.tick(&mut st, 0);
    assert!(messages(&e, &st).is_empty());
}

#[test]
fn the_meta_schema_checks_and_completes_a_schema_being_written() {
    let look = look();
    let meta = json_schema_2020_12();
    let e = CodeEditor::new(&look).language(Language::Json).schema(meta);
    let st = EditorState::new(
        "{\n  \"type\": \"object\",\n  \"required\": [\"code\"],\n  \"properties\": { \"code\": { \"type\": \"string\" } }\n}",
    );
    assert!(messages(&e, &st).is_empty());
    let st = EditorState::new(
        "{\n  \"type\": \"object\",\n  \"required\": \"code\",\n  \"properties\": {\n    \"code\": { \"type\": \"text\", \"minLength\": -1 }\n  },\n  \"items\": { \"pattern\": 4 },\n  \"$id\": \"a b\",\n  \"$anchor\": \"9x\",\n  \"patternProperties\": { \"(\": {} }\n}",
    );
    let found: Vec<(usize, String)> = messages(&e, &st).into_iter().map(|m| (m.0, m.2)).collect();
    for want in [
        (3, "Expected an array"),
        (
            5,
            "Expected one of \"array\", \"boolean\", \"integer\", \"null\", \"number\", \"object\", \"string\"",
        ),
        (5, "Must be at least 0"),
        (7, "Expected a string"),
        (8, "Expected the uri-reference format"),
        (9, "Must match ^[A-Za-z_][-A-Za-z0-9._]*$"),
        (10, "Expected the regex format"),
        (10, "Property name must be valid"),
    ] {
        assert!(found.contains(&(want.0, want.1.to_string())), "{want:?} in {found:?}");
    }
    // Its keywords are offered at the top, inside a property and inside items.
    let mut st = EditorState::new("{\n  \"\n}").focused(true);
    st.set_caret(2, 4);
    e.handle(&mut st, ctrl(' '));
    let (offered, _) = st.offered();
    for k in ["$schema", "type", "properties", "required", "items", "allOf", "title"] {
        assert!(offered.contains(&k.to_string()), "{k} in {offered:?}");
    }
    let mut st = EditorState::new("{\n  \"type\": \"object\",\n  \"properties\": {\n    \"code\": { \"\" }\n  }\n}")
        .focused(true);
    st.set_caret(4, 15);
    e.handle(&mut st, ctrl(' '));
    let (offered, _) = st.offered();
    for k in ["type", "description", "enum", "pattern", "properties"] {
        assert!(offered.contains(&k.to_string()), "{k} in {offered:?}");
    }
    let e = CodeEditor::new(&look).language(Language::Yaml).schema(meta);
    let mut st = EditorState::new("type: array\nitems:\n  ty\n").focused(true);
    st.set_caret(3, 5);
    e.handle(&mut st, ctrl(' '));
    let (offered, _) = st.offered();
    assert!(offered.contains(&"type".to_string()), "{offered:?}");
}

/// The find bar open on a query read as a pattern, its focus on the regexp switch.
fn find_pattern(e: &CodeEditor, st: &mut EditorState, query: &str) {
    st.open_find(query);
    for _ in 0..4 {
        e.handle(st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::Regexp));
    e.handle(st, key(Key::Char(' ')));
}

/// A document of `n` numbered lines, each a job's run.
fn runs(n: usize) -> String {
    (1..=n)
        .map(|i| format!("run {i} sync-inventory"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn reveal_selects_a_line_and_brings_it_to_the_middle_with_the_focus() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new(&runs(60));
    assert_eq!(e.reveal(&mut st, &Reveal::line(40)), EditorEvent::Moved);
    assert!(st.focused, "the text takes the focus");
    assert_eq!(st.selected().as_deref(), Some("run 40 sync-inventory"));
    let buf = draw(&e, &mut st, 40, 11);
    // Eleven rows, a row of edge at neither end: the line on the sixth, the middle.
    let middle = (0..11)
        .find(|&y| row(&buf, y).contains("run 40 "))
        .expect("line 40 in view");
    assert_eq!(middle, 5, "{}", snapshot::text(&buf));
    // It stays there; the next key keeps the caret in view as ever.
    let buf = draw(&e, &mut st, 40, 11);
    assert!(row(&buf, 5).contains("run 40 "));
    e.handle(&mut st, key(Key::Down));
    let buf = draw(&e, &mut st, 40, 11);
    assert!(row(&buf, 6).contains("run 41 "), "{}", snapshot::text(&buf));
    // Near the end the last line stays at the foot: no rows past the document.
    e.reveal(&mut st, &Reveal::line(59));
    let buf = draw(&e, &mut st, 40, 11);
    assert!(row(&buf, 10).contains("run 60 "), "{}", snapshot::text(&buf));
    // Again to the same place: it moves there again.
    for _ in 0..30 {
        e.handle(&mut st, key(Key::Up));
    }
    draw(&e, &mut st, 40, 11);
    e.reveal(&mut st, &Reveal::line(40));
    let buf = draw(&e, &mut st, 40, 11);
    assert!(row(&buf, 5).contains("run 40 "));
    // A line the document does not hold is not revealed.
    assert_eq!(e.reveal(&mut st, &Reveal::line(61)), EditorEvent::Ignored);
    assert_eq!(e.reveal(&mut st, &Reveal::line(0)), EditorEvent::Ignored);
}

#[test]
fn reveal_takes_columns_bytes_and_a_json_or_yaml_value_s_path() {
    let look = look();
    let e = CodeEditor::new(&look);
    let mut st = EditorState::new("nightly-export\nsync-inventory");
    // Columns from 1, the end past the last; without an end, to the line's end.
    e.reveal(&mut st, &Reveal::columns(2, 6, 10));
    assert_eq!(st.selected().as_deref(), Some("inve"));
    assert_eq!(st.caret(), (2, 10), "the caret at the range's end");
    e.reveal(
        &mut st,
        &Reveal {
            line: Some(1),
            from: Some(9),
            ..Reveal::default()
        },
    );
    assert_eq!(st.selected().as_deref(), Some("export"));
    // Bytes of the document, from 0, held inside it.
    e.reveal(&mut st, &Reveal::offsets(8, 19));
    assert_eq!(st.selected().as_deref(), Some("export\nsync"));
    e.reveal(&mut st, &Reveal::offsets(20, 400));
    assert_eq!(st.selected().as_deref(), Some("inventory"));
    // One place is the caret alone.
    e.reveal(&mut st, &Reveal::offsets(3, 3));
    assert_eq!((st.selection(), st.caret()), (None, (1, 4)));

    let json = CodeEditor::new(&look).language(Language::Json);
    let mut st = EditorState::new(
        "{\n  \"job\": \"rebuild-index\",\n  \"steps\": [\n    { \"run\": \"fetch\" },\n    { \"run\": \"index\" }\n  ]\n}",
    );
    assert_eq!(
        json.reveal(&mut st, &Reveal::path(["steps", "1", "run"])),
        EditorEvent::Moved
    );
    assert_eq!(
        st.selected().as_deref(),
        Some("\"run\": \"index\""),
        "the value with its key"
    );
    // A path the document holds no value at is not revealed; with a line, the line is.
    assert_eq!(json.reveal(&mut st, &Reveal::path(["owner"])), EditorEvent::Ignored);
    let yaml = CodeEditor::new(&look).language(Language::Yaml);
    let mut st = EditorState::new("job: send-digest\nowner:\n  name: grace\n  host: example.org");
    yaml.reveal(&mut st, &Reveal::path(["owner", "host"]));
    assert_eq!(st.selected().as_deref(), Some("host: example.org"));
    // In plain text a path reads nothing; its line is taken whole.
    let mut st = EditorState::new("ada\ngrace");
    let to = Reveal {
        line: Some(2),
        ..Reveal::path(["owner"])
    };
    assert_eq!(e.reveal(&mut st, &to), EditorEvent::Moved);
    assert_eq!(st.selected().as_deref(), Some("grace"));
}

#[test]
fn reveal_opens_a_folded_block_it_lands_in_and_leaves_the_find_bar() {
    let look = look();
    let e = CodeEditor::new(&look)
        .language(Language::Json)
        .folding(true)
        .search(true);
    let mut st = EditorState::new("{\n  \"job\": {\n    \"name\": \"harbor\"\n  }\n}").focused(true);
    st.set_caret(2, 1);
    e.handle(&mut st, ctrl('.'));
    assert_eq!(st.folded(), vec![2]);
    st.open_find("harbor");
    e.reveal(&mut st, &Reveal::path(["job", "name"]));
    assert_eq!(st.folded(), Vec::<usize>::new(), "the caret landed inside: it opens");
    assert_eq!(st.find_focus(), None, "the text has the focus");
    assert!(st.find_open(), "the bar stays open");
}

#[test]
fn jq_offers_its_built_ins_and_keywords_after_the_app_s_words() {
    let look = look();
    let e = CodeEditor::new(&look).language(Language::Jq);
    let mut st = EditorState::new("").focused(true);
    for c in ".runs[] | ma".chars() {
        e.handle(&mut st, key(Key::Char(c)));
    }
    let (offered, _) = st.offered();
    assert_eq!(offered[..4], ["map", "map_values", "match", "max"], "{offered:?}");
    assert_eq!(
        e.tip(&st).as_deref(),
        Some("Runs f on each item of an array and collects the results."),
        "what it does, in the status line"
    );
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.text(), ".runs[] | map");
    // A keyword too.
    e.handle(&mut st, key(Key::Char(' ')));
    e.handle(&mut st, key(Key::Char('e')));
    e.handle(&mut st, key(Key::Char('l')));
    assert_eq!(st.offered().0[..2], ["elif", "else"]);
    // Not after a dot, a dollar or an at sign, nor in a string or a comment.
    for text in [".ma", "$ma", "@ba", "\"ma", "# ma"] {
        let mut st = EditorState::new("").focused(true);
        for c in text.chars() {
            e.handle(&mut st, key(Key::Char(c)));
        }
        assert!(!st.completing(), "{text}: {:?}", st.offered().0);
    }
    // A string's interpolation is code again.
    let mut st = EditorState::new("").focused(true);
    for c in "\"\\(le".chars() {
        e.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(st.offered().0[0], "length");
    // Ctrl+Space offers them where no word is typed yet.
    let mut st = EditorState::new(". | ").focused(true);
    st.set_caret(1, 5);
    assert_eq!(e.handle(&mut st, ctrl(' ')), EditorEvent::Moved);
    assert!(st.offered().0.len() > 80);
    // The app's words first; a word of the same label is the app's.
    let mine = CodeEditor::new(&look)
        .language(Language::Jq)
        .completions([Completion::new("map").docs("the app's"), Completion::new("mapped")]);
    let mut st = EditorState::new("").focused(true);
    for c in "ma".chars() {
        mine.handle(&mut st, key(Key::Char(c)));
    }
    let (offered, _) = st.offered();
    assert_eq!(offered.iter().filter(|w| *w == "map").count(), 1, "{offered:?}");
    assert_eq!(mine.tip(&st).as_deref(), Some("the app's"));
    assert!(offered.contains(&"mapped".to_string()) && offered.contains(&"max".to_string()));
    // Off, only the app's.
    let off = CodeEditor::new(&look).language(Language::Jq).language_words(false);
    let mut st = EditorState::new("").focused(true);
    for c in "ma".chars() {
        off.handle(&mut st, key(Key::Char(c)));
    }
    assert!(!st.completing());
    // A query bar of one line offers them too.
    let line = CodeEditor::new(&look)
        .language(Language::Jq)
        .variant(EditorVariant::Line);
    let mut st = EditorState::new("").focused(true);
    for c in "sel".chars() {
        line.handle(&mut st, key(Key::Char(c)));
    }
    assert_eq!(st.offered().0[0], "select");
}

#[test]
fn a_pattern_that_can_match_a_line_break_is_found_across_lines() {
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let mut st = EditorState::new("nightly-export\nsync-inventory\nrebuild-index").focused(true);
    find_pattern(&e, &mut st, r"export\nsync");
    assert_eq!(e.handle(&mut st, ctrl('g')), EditorEvent::Moved);
    assert_eq!(st.selection(), Some(((1, 9), (2, 5))));
    // \s, \W, \D and [^ reach a line break; each line's part is drawn as a match.
    let mut st = EditorState::new("nightly-export\nsync-inventory\nrebuild-index").focused(true);
    find_pattern(&e, &mut st, r"inventory\s+rebuild");
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selected().as_deref(), Some("inventory\nrebuild"));
    let buf = draw(&e, &mut st, 130, 8);
    let current = look.terminal(look.paint("code-editor.base.selected.searchMatch", "ground").unwrap());
    let y1 = (0..8).find(|&y| row(&buf, y).contains("sync-inventory")).unwrap();
    assert_eq!(buf[(at(&buf, y1, "inventory"), y1)].bg, current);
    assert_eq!(buf[(at(&buf, y1 + 1, "rebuild"), y1 + 1)].bg, current);
    // Any other pattern a line at a time: ^ and $ at each line's ends.
    let mut st = EditorState::new("ada\nada grace").focused(true);
    find_pattern(&e, &mut st, "^ada$");
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selection(), Some(((1, 1), (1, 4))));
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selection(), Some(((1, 1), (1, 4))), "the one match, round again");
    // Replace all across lines, its group filled, the line break in the replacement too.
    let mut st = EditorState::new("job: harbor\nhost: example.org\njob: juniper\nhost: example.org").focused(true);
    find_pattern(&e, &mut st, r"job: (\w+)\nhost");
    for _ in 0..2 {
        e.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::Replace));
    for c in r"project: $1\n  host".chars() {
        e.handle(&mut st, key(Key::Char(c)));
    }
    e.handle(&mut st, key(Key::Tab));
    e.handle(&mut st, key(Key::Tab));
    assert_eq!(st.find_focus(), Some(FindFocus::ReplaceAll));
    assert_eq!(e.handle(&mut st, key(Key::Enter)), EditorEvent::ValueChange);
    assert_eq!(
        st.text(),
        "project: harbor\n  host: example.org\nproject: juniper\n  host: example.org"
    );
    assert_eq!(e.tip(&st).as_deref(), Some("replaced 2 matches"));
    e.handle(&mut st, ctrl('z'));
}

#[test]
fn a_pattern_reads_lookarounds_and_backreferences_and_words_read_a_line_break() {
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let mut st = EditorState::new("nightly-export sync-inventory").focused(true);
    find_pattern(&e, &mut st, r"\w+(?=-inventory)");
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selected().as_deref(), Some("sync"));
    let mut st = EditorState::new("ada ada grace grace linus").focused(true);
    find_pattern(&e, &mut st, r"(\w+) \1");
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selected().as_deref(), Some("ada ada"));
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selected().as_deref(), Some("grace grace"));
    let mut st = EditorState::new("harbor juniper").focused(true);
    find_pattern(&e, &mut st, r"(?<!har)bor|(?<=jun)iper");
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selected().as_deref(), Some("iper"));
    // Words: \n is a line break, as CodeMirror's query reads it.
    let mut st = EditorState::new("ada\ngrace").focused(true);
    st.open_find(r"ada\ngr");
    e.handle(&mut st, key(Key::Enter));
    assert_eq!(st.selection(), Some(((1, 1), (2, 3))));
    // A whole word may start or end at a space beside a word.
    let mut st = EditorState::new("ada grace").focused(true);
    st.open_find("a g");
    for _ in 0..5 {
        e.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.find_focus(), Some(FindFocus::ByWord));
    e.handle(&mut st, key(Key::Char(' ')));
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selection(), None, "a and g are inside words");
    let mut st = EditorState::new("ada grace").focused(true);
    st.open_find(" grace");
    for _ in 0..5 {
        e.handle(&mut st, key(Key::Tab));
    }
    e.handle(&mut st, key(Key::Char(' ')));
    e.handle(&mut st, ctrl('g'));
    assert_eq!(st.selected().as_deref(), Some(" grace"));
}

#[test]
fn a_patterns_digits_words_and_boundaries_are_ascii_as_on_the_web() {
    // CodeMirror's search is a JavaScript RegExp without the u flag: \d, \w and \b know ASCII only.
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let found = |query: &str, text: &str| {
        let mut st = EditorState::new(text).focused(true);
        find_pattern(&e, &mut st, query);
        let mut out = Vec::new();
        for _ in 0..4 {
            e.handle(&mut st, ctrl('g'));
            match st.selected() {
                Some(s) if !out.contains(&s) => out.push(s),
                _ => break,
            }
        }
        out
    };
    assert_eq!(found(r"\w+", "grace\u{f8}7 linus"), ["grace", "7", "linus"]);
    assert_eq!(found(r"\d+", "run 7\u{663} 12"), ["7", "12"]);
    assert_eq!(found(r"\D7", "\u{f8}7"), ["\u{f8}7"]);
    assert_eq!(found(r"\W+", "ada\u{f8}\u{e9}grace"), ["\u{f8}\u{e9}"]);
    // No boundary between two letters the web does not count as word letters.
    assert_eq!(found(r"\b\u{e9}", "\u{e9}\u{e9} \u{e9}"), Vec::<String>::new());
    assert_eq!(found(r"\b\u{e9}", "caf\u{e9}"), ["\u{e9}"]);
    assert_eq!(found(r"\bt", "\u{e9}t\u{e9}"), ["t"]);
    assert_eq!(found(r"\Bt", "\u{e9}t\u{e9}"), Vec::<String>::new());
    // In a class: the ranges, and the opposites as a nested class.
    assert_eq!(found(r"[\w-]+", "sync-inventory\u{f8}x"), ["sync-inventory", "x"]);
    assert_eq!(found(r"[\W\d]+", "ada\u{f8}7grace"), ["\u{f8}7"]);
    // Without match case, \w still leaves out the Kelvin sign and the long s.
    assert_eq!(found(r"\w+", "a\u{212a}b\u{17f}c"), ["a", "b", "c"]);
    // An escaped backslash stays one: \\d is a backslash and a d.
    assert_eq!(found(r"\\d", r"a\d 7"), [r"\d"]);
}

#[test]
fn ctrl_d_selects_the_word_and_brings_its_next_occurrence_into_view() {
    let look = look();
    let e = CodeEditor::new(&look).search(true);
    let mut text = runs(40).replace("run 30 sync-inventory", "run 30 rebuild-index");
    text.insert_str(0, "rebuild ");
    let mut st = EditorState::new(&text).focused(true);
    st.set_caret(1, 4);
    assert_eq!(e.handle(&mut st, ctrl('d')), EditorEvent::Moved);
    assert_eq!(st.selected().as_deref(), Some("rebuild"));
    let buf = draw(&e, &mut st, 40, 10);
    assert!(row(&buf, 0).contains("rebuild run 1 "));
    // Again: the selection stays (one range), and the next occurrence comes into view.
    assert_eq!(e.handle(&mut st, ctrl('d')), EditorEvent::Moved);
    assert_eq!(st.selection(), Some(((1, 1), (1, 8))));
    let buf = draw(&e, &mut st, 40, 10);
    let text = snapshot::text(&buf);
    assert!(text.contains("run 30 rebuild-index"), "{text}");
    assert!(!text.contains("run 1 "), "{text}");
    // The next key brings the caret back.
    e.handle(&mut st, key(Key::Right));
    let buf = draw(&e, &mut st, 40, 10);
    assert!(row(&buf, 0).contains("rebuild run 1 "));
    // Nothing at the caret, and nothing more of it: nothing happens.
    let mut st = EditorState::new("ada  grace").focused(true);
    st.set_caret(1, 5);
    assert_eq!(e.handle(&mut st, ctrl('d')), EditorEvent::Ignored);
    st.set_caret(1, 2);
    e.handle(&mut st, ctrl('d'));
    assert_eq!(e.handle(&mut st, ctrl('d')), EditorEvent::Ignored);
}
