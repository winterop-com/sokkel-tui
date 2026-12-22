//! The sub navigation column: its width, top row, edge, keys, drag and fold.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use sokkel_tui::{
    Density, Key, KeyPress, Look, Pointer, PointerKind, Scheme, SubNav, SubNavEvent, SubNavFrom, SubNavState,
    SubNavWords, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(w: u16, h: u16, f: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(f).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap().to_string()
}

#[test]
fn the_column_is_240_px_with_its_rule_at_the_end() {
    let look = look();
    let nav = SubNav::new(&look).title("Folders");
    assert_eq!(nav.widths(), (23, 29, 48));
    let st = SubNavState::new();
    let area = Rect::new(0, 0, 80, 10);
    let l = nav.layout(area, &st);
    assert_eq!(l.column.width, 29);
    assert_eq!(l.rest, Rect::new(29, 0, 51, 10));
    assert_eq!(l.edge, Some(Rect::new(28, 0, 1, 10)));
    // A blank row at regular, then the title two columns in, a blank row, the content.
    assert_eq!(l.title.unwrap().x, 2);
    assert_eq!(l.title.unwrap().y, 1);
    assert_eq!(l.content.y, 3);
    assert_eq!(l.content.x, 1);
    assert_eq!(l.content.width, 26);

    let mut st = st;
    let buf = draw(80, 10, |f| f.render_stateful_widget(&nav, area, &mut st));
    assert_eq!(row(&buf, 1).trim(), "FOLDERS".to_string() + &" ".repeat(19) + "│");
    let rule = look.paint("sub-nav.base.rest.column", "edge").unwrap();
    assert_eq!(buf[(28, 4)].symbol(), look.glyphs().scroll_track);
    assert_eq!(buf[(28, 4)].fg, look.terminal(rule));
    let ground = look.paint("sub-nav.base.rest.column", "ground").unwrap();
    assert_eq!(buf[(5, 5)].bg, look.terminal(ground));
}

#[test]
fn compact_drops_the_blank_rows() {
    let look = look().with_density(Density::Compact);
    let nav = SubNav::new(&look).title("Folders");
    let l = nav.layout(Rect::new(0, 0, 80, 10), &SubNavState::new());
    assert_eq!(l.title.unwrap().y, 0);
    assert_eq!(l.content.y, 1);
}

#[test]
fn a_search_shares_the_top_row_and_the_actions_take_its_end() {
    let look = look();
    let nav = SubNav::new(&look).search(true).actions(3);
    let l = nav.layout(Rect::new(0, 0, 80, 10), &SubNavState::new());
    let (s, a) = (l.search.unwrap(), l.actions.unwrap());
    assert_eq!(a.right(), 27);
    assert_eq!(a.width, 3);
    assert_eq!(s.x, 1);
    assert_eq!(s.right() + 1, a.x);
    assert!(l.title.is_none());
}

#[test]
fn the_edge_lights_up_in_primary_while_focused() {
    let look = look();
    let nav = SubNav::new(&look).edge_focused(true);
    let mut st = SubNavState::new();
    let buf = draw(40, 6, |f| f.render_stateful_widget(&nav, f.area(), &mut st));
    let line = look.paint("sub-nav.base.focus.edge", "ground").unwrap();
    assert_eq!(buf[(28, 2)].symbol(), look.glyphs().scroll_thumb);
    assert_eq!(buf[(28, 2)].fg, look.terminal(line));
    assert_eq!(nav.tip(&st), "Resize the column");
}

#[test]
fn keys_resize_two_columns_a_press_and_enter_puts_the_default_back() {
    let look = look();
    let nav = SubNav::new(&look);
    let mut st = SubNavState::new();
    assert_eq!(nav.key(&mut st, Key::Right.into(), 0), SubNavEvent::Resized(31));
    assert_eq!(st.size, Some(31));
    assert_eq!(nav.key(&mut st, Key::End.into(), 0), SubNavEvent::Resized(48));
    assert_eq!(nav.key(&mut st, Key::Right.into(), 0), SubNavEvent::Resized(48));
    assert_eq!(nav.key(&mut st, Key::Enter.into(), 0), SubNavEvent::Resized(29));
    assert_eq!(st.size, None);
    assert_eq!(nav.key(&mut st, Key::Home.into(), 0), SubNavEvent::Resized(23));
    // Without folds, Left at the narrowest stays there.
    assert_eq!(nav.key(&mut st, Key::Left.into(), 1000), SubNavEvent::Handled);
    assert!(st.open);
    assert_eq!(nav.key(&mut st, KeyPress::ctrl(Key::Left), 3000), SubNavEvent::Ignored);
}

#[test]
fn left_at_the_narrowest_folds_but_a_held_keys_repeat_does_not() {
    let look = look();
    let nav = SubNav::new(&look).folds(true);
    let mut st = SubNavState::new();
    st.size = Some(25);
    assert_eq!(nav.key(&mut st, Key::Left.into(), 0), SubNavEvent::Resized(23));
    // The repeat of a held key, 30 ms on: it stops at the narrowest.
    assert_eq!(nav.key(&mut st, Key::Left.into(), 30), SubNavEvent::Handled);
    assert_eq!(nav.key(&mut st, Key::Left.into(), 60), SubNavEvent::Handled);
    assert!(st.open);
    // A new press folds, said once.
    let ev = nav.key(&mut st, Key::Left.into(), 2000);
    assert_eq!(ev, SubNavEvent::Folded);
    assert_eq!(ev.said(&SubNavWords::default()), Some("Column hidden"));
    assert!(!st.open);
    // Folded: the closed edge alone, one column, said as Show the column.
    let l = nav.layout(Rect::new(0, 0, 80, 10), &st);
    assert_eq!(l.column.width, 1);
    assert_eq!(l.edge, Some(Rect::new(0, 0, 1, 10)));
    assert_eq!(l.rest.x, 1);
    assert_eq!(nav.tip(&st), "Show the column");
    // Right opens it at its last width.
    let ev = nav.key(&mut st, Key::Right.into(), 2100);
    assert_eq!(ev, SubNavEvent::Unfolded);
    assert_eq!(ev.said(&SubNavWords::default()), Some("Column shown"));
    assert_eq!(nav.width(&st), 23);
    // Enter and Space open it too.
    st.open = false;
    assert_eq!(nav.key(&mut st, Key::Char(' ').into(), 0), SubNavEvent::Unfolded);
}

#[test]
fn a_drag_resizes_and_past_fold_below_a_release_folds_at_the_width_before() {
    let look = look();
    let nav = SubNav::new(&look).folds(true);
    let mut st = SubNavState::new();
    let area = Rect::new(10, 0, 80, 10);
    let l = nav.layout(area, &st);
    let edge = l.edge.unwrap();
    let p = |kind, x| Pointer::new(kind, Position::new(x, 3));
    assert_eq!(
        nav.pointer(&mut st, &l, p(PointerKind::Move, edge.x)),
        SubNavEvent::Handled
    );
    assert!(st.edge_hovered);
    nav.pointer(&mut st, &l, p(PointerKind::Press, edge.x));
    assert!(st.dragging());
    assert_eq!(
        nav.pointer(&mut st, &l, p(PointerKind::Drag, 10 + 35)),
        SubNavEvent::Resized(36)
    );
    assert_eq!(
        nav.pointer(&mut st, &l, p(PointerKind::Drag, 10 + 15)),
        SubNavEvent::Resized(23)
    );
    assert!(!st.folding());
    // 11 columns is foldBelow: under it the column fades at its narrowest.
    assert_eq!(nav.fold_below(), 11);
    nav.pointer(&mut st, &l, p(PointerKind::Drag, 10 + 5));
    assert!(st.folding());
    assert_eq!(nav.width(&st), 23);
    let buf = draw(100, 10, |f| f.render_stateful_widget(&nav, area, &mut st));
    let faded = look.faded_as("sub-nav.base.rest.column", "ink", "folding").unwrap();
    assert_eq!(buf[(12, 5)].fg, look.terminal(faded));
    assert_eq!(
        nav.pointer(&mut st, &l, p(PointerKind::Release, 10 + 5)),
        SubNavEvent::Folded
    );
    assert!(!st.open);
    // It opens at the width it had before the drag.
    st.open = true;
    assert_eq!(nav.width(&st), 29);
}

#[test]
fn a_double_click_on_the_edge_puts_the_default_back() {
    let look = look();
    let nav = SubNav::new(&look);
    let mut st = SubNavState::new();
    st.size = Some(40);
    let l = nav.layout(Rect::new(0, 0, 80, 10), &st);
    let at = Position::new(l.edge.unwrap().x, 2);
    let ev = nav.pointer(&mut st, &l, Pointer::new(PointerKind::Press, at).clicks(2));
    assert_eq!(ev, SubNavEvent::Resized(29));
    assert_eq!(st.size, None);
}

#[test]
fn below_from_it_is_not_drawn() {
    let look = look();
    let st = SubNavState::new();
    let area = Rect::new(0, 0, 100, 10);
    let l = SubNav::new(&look).window(100).layout(area, &st);
    assert_eq!(l.column.width, 0);
    assert_eq!(l.rest, area);
    assert!(l.edge.is_none());
    assert!(SubNav::new(&look).from(SubNavFrom::Md).window(100).shown());
    assert!(SubNav::new(&look).from(SubNavFrom::Always).window(40).shown());
    assert!(!SubNav::new(&look).from(SubNavFrom::Xl).window(140).shown());
}

#[test]
fn not_resizable_has_no_edge_and_takes_no_keys() {
    let look = look();
    let nav = SubNav::new(&look).resizable(false);
    let mut st = SubNavState::new();
    let l = nav.layout(Rect::new(0, 0, 80, 10), &st);
    assert!(l.edge.is_none());
    assert_eq!(nav.key(&mut st, Key::Right.into(), 0), SubNavEvent::Ignored);
}
