//! The code editor's selection, bracket matching, clipboard and find bar.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    CodeEditor, Depth, EditorEvent, EditorState, EditorVariant, FindFocus, Key, KeyPress, Language, Look, Pointer,
    PointerKind, Scheme, snapshot,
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
