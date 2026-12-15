//! The asset grid by the pointer (proposal c84): a double click, Ctrl and Shift with a press, and
//! an asset dragged out to a tree.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::StatefulWidget;
use sokkel_tui::{
    Asset, AssetEvent, AssetGrid, AssetGridState, AssetKind, AssetView, Look, Pointer, PointerKind, Scheme, Tree,
    TreeNode, TreeViewEvent, TreeViewState, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn assets() -> Vec<Asset> {
    vec![
        Asset::new("pier", "Pier scene", AssetKind::Scene),
        Asset::new("planks", "Planks", AssetKind::Material),
        Asset::new("foghorn", "foghorn", AssetKind::Audio),
        Asset::new("beam", "beam.lua", AssetKind::Script),
    ]
}

fn draw(grid: &AssetGrid, st: &mut AssetGridState, w: u16, h: u16) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    grid.render(buf.area, &mut buf, st);
    buf
}

/// The cell where `name` is drawn.
fn find(buf: &Buffer, name: &str) -> Position {
    for (y, line) in snapshot::text(buf).lines().enumerate() {
        if let Some(x) = line.find(name) {
            let x = line[..x].chars().count();
            return Position::new(x as u16, y as u16);
        }
    }
    panic!("{name} is not drawn")
}

fn at(kind: PointerKind, p: Position) -> Pointer {
    Pointer::new(kind, p)
}

#[test]
fn a_double_click_opens_and_modifiers_add_or_run() {
    let look = look();
    let grid = AssetGrid::new(&look, assets()).selected(["pier"]);
    let mut st = AssetGridState::new();
    let buf = draw(&grid, &mut st, 60, 12);
    let planks = find(&buf, "Planks");
    let beam = find(&buf, "beam.lua");
    assert_eq!(
        grid.pointer(&mut st, at(PointerKind::Press, planks)),
        AssetEvent::Select(vec!["planks".into()])
    );
    grid.pointer(&mut st, at(PointerKind::Release, planks));
    assert_eq!(
        grid.pointer(&mut st, at(PointerKind::Press, planks).clicks(2)),
        AssetEvent::Open("planks".into())
    );
    grid.pointer(&mut st, at(PointerKind::Release, planks));
    assert_eq!(
        grid.pointer(&mut st, at(PointerKind::Press, beam).ctrl()),
        AssetEvent::Select(vec!["pier".into(), "beam".into()])
    );
    grid.pointer(&mut st, at(PointerKind::Release, beam));
    // Shift: the run from the last pressed.
    let grid = AssetGrid::new(&look, assets()).selected(["pier", "beam"]);
    assert_eq!(
        grid.pointer(&mut st, at(PointerKind::Press, planks).shift()),
        AssetEvent::Select(vec!["planks".into(), "foghorn".into(), "beam".into()])
    );
    grid.pointer(&mut st, at(PointerKind::Release, planks));
    // In the list, Ctrl with a press on a row adds it rather than opening it.
    let list = AssetGrid::new(&look, assets()).view(AssetView::List).selected(["pier"]);
    let mut st = AssetGridState::new();
    let buf = draw(&list, &mut st, 60, 12);
    let foghorn = find(&buf, "foghorn");
    assert_eq!(
        list.pointer(&mut st, at(PointerKind::Press, foghorn).ctrl()),
        AssetEvent::Select(vec!["pier".into(), "foghorn".into()])
    );
}

#[test]
fn an_asset_dragged_out_lands_in_a_tree() {
    let look = look();
    let grid = AssetGrid::new(&look, assets()).draggable(true);
    let mut st = AssetGridState::new();
    let buf = draw(&grid, &mut st, 60, 12);
    let beam = find(&buf, "beam.lua");
    grid.pointer(&mut st, at(PointerKind::Press, beam));
    // Not a drag on its own cell; not a drag at all without draggable.
    assert_eq!(grid.pointer(&mut st, at(PointerKind::Drag, beam)), AssetEvent::Ignored);
    let away = Position::new(5, 30);
    assert_eq!(
        grid.pointer(&mut st, at(PointerKind::Drag, away)),
        AssetEvent::Carry("beam".into(), away)
    );
    assert_eq!(st.dragging(), Some(3));
    assert_eq!(grid.tip(&st).as_deref(), Some("beam.lua"));
    // The tile faint in its place.
    let buf = draw(&grid, &mut st, 60, 12);
    let name = find(&buf, "beam.lua");
    assert_eq!(buf[(name.x, name.y)].fg, look.terminal(look.color("faint")));

    // The app hands the drag to a tree under the pointer.
    fn scripts(d: &sokkel_tui::DragData) -> bool {
        d.kind == "asset"
    }
    let tree = Tree::new(
        &look,
        "Scenes",
        vec![
            TreeNode::branch("harbor", "harbor", []),
            TreeNode::leaf("pier", "Pier scene"),
        ],
    )
    .drops(true)
    .accepts(scripts);
    let mut ts = TreeViewState::new();
    let tree_area = Rect::new(0, 20, 40, 6);
    let mut tb = Buffer::empty(Rect::new(0, 0, 60, 30));
    (&tree).render(tree_area, &mut tb, &mut ts);
    let drag = grid.drag_data("beam").unwrap();
    assert_eq!(drag.kind, "asset");
    let on_harbor = Position::new(10, 20);
    assert_eq!(tree.drag_over(&mut ts, &drag, on_harbor), TreeViewEvent::Carried);
    assert_eq!(
        grid.pointer(&mut st, at(PointerKind::Release, on_harbor)),
        AssetEvent::Drop("beam".into(), on_harbor)
    );
    assert_eq!(st.dragging(), None);
    assert_eq!(
        tree.drop_on(&mut ts, &drag, on_harbor),
        TreeViewEvent::Drop {
            drag,
            into: Some("harbor".into()),
            index: 0
        }
    );
}

#[test]
fn the_grip_carries_an_asset_into_a_tree_by_the_keyboard() {
    use sokkel_tui::{AssetFocus, CarryEvent, Key, KeyPress};
    let look = look();
    let key = |k| KeyPress::new(k);
    let grid = AssetGrid::new(&look, assets()).draggable(true);
    let mut st = AssetGridState::new().focused(AssetFocus::Assets).at(3);
    draw(&grid, &mut st, 60, 12);
    // Tab from the tile reaches its grip: its ring beside it, its words in the status line.
    assert_eq!(grid.handle(&mut st, key(Key::Tab)), AssetEvent::Moved);
    assert_eq!(st.focus, AssetFocus::Grip);
    assert_eq!(grid.tip(&st).as_deref(), Some("Drag beam.lua"));
    let buf = draw(&grid, &mut st, 60, 12);
    let g = grid.grip_area(&st).expect("the grip");
    assert_eq!(buf[(g.x, g.y)].symbol(), look.glyphs().grip);
    assert_eq!(buf[(g.x - 1, g.y)].symbol(), look.glyphs().ring_start);
    // Tab again leaves the grid; Shift+Tab goes back to the tile.
    assert_eq!(grid.handle(&mut st, key(Key::Tab)), AssetEvent::Ignored);
    assert_eq!(grid.handle(&mut st, key(Key::BackTab)), AssetEvent::Moved);
    assert_eq!(st.focus, AssetFocus::Assets);
    grid.handle(&mut st, key(Key::Tab));

    // A tree beside the grid that takes assets.
    fn assets_only(d: &sokkel_tui::DragData) -> bool {
        d.kind == "asset"
    }
    let tree = Tree::new(
        &look,
        "Scenes",
        vec![
            TreeNode::branch("harbor", "harbor", []),
            TreeNode::branch("juniper", "juniper", []),
        ],
    )
    .drops(true)
    .accepts(assets_only);
    let mut ts = TreeViewState::new();
    let mut tb = Buffer::empty(Rect::new(0, 0, 60, 30));
    (&tree).render(Rect::new(0, 14, 60, 6), &mut tb, &mut ts);

    // Space picks it up: faint in its place, its name in the status line.
    assert_eq!(
        grid.handle(&mut st, key(Key::Char(' '))),
        AssetEvent::Lift("beam".into())
    );
    assert_eq!(st.carrying(), Some(3));
    assert_eq!(grid.tip(&st).as_deref(), Some("beam.lua"));
    let drag = grid.drag_data("beam").unwrap();
    let places = tree.carry_targets(&ts, &drag);
    assert_eq!(places.len(), 2);
    // Down to the first row below, Down again to the next; Space lets it go there.
    let CarryEvent::Over(p) = grid.carry(&mut st, key(Key::Down), &places) else {
        panic!("carried down")
    };
    assert_eq!(p.y, places[0].y);
    assert_eq!(tree.drag_over(&mut ts, &drag, p), TreeViewEvent::Carried);
    let CarryEvent::Over(p) = grid.carry(&mut st, key(Key::Down), &places) else {
        panic!("carried down again")
    };
    assert_eq!(p.y, places[1].y);
    assert_eq!(grid.carry(&mut st, key(Key::Down), &places), CarryEvent::Ignored);
    assert_eq!(
        grid.carry(&mut st, key(Key::Char(' ')), &places),
        CarryEvent::Drop(Some(p))
    );
    assert_eq!(st.carrying(), None);
    assert_eq!(
        tree.drop_on(&mut ts, &drag, p),
        TreeViewEvent::Drop {
            drag: drag.clone(),
            into: Some("juniper".into()),
            index: 0
        }
    );
    // Escape puts it back; a tree that does not take it offers no place.
    grid.handle(&mut st, key(Key::Enter));
    assert_eq!(grid.carry(&mut st, key(Key::Escape), &places), CarryEvent::Cancel);
    assert_eq!(st.carrying(), None);
    let shut = Tree::new(&look, "Scenes", vec![TreeNode::branch("harbor", "harbor", [])]);
    assert!(shut.carry_targets(&ts, &drag).is_empty());
}

#[test]
fn carried_to_goes_to_the_nearest_place_that_way() {
    use sokkel_tui::{Key, carried_to};
    let from = Rect::new(10, 2, 8, 4);
    let below = Rect::new(0, 10, 30, 1);
    let lower = Rect::new(0, 11, 30, 1);
    let beside = Rect::new(40, 3, 10, 1);
    let places = [lower, below, beside];
    assert_eq!(carried_to(Key::Down, from, &places), Some(below));
    assert_eq!(carried_to(Key::Down, below, &places), Some(lower));
    assert_eq!(carried_to(Key::Up, from, &places), None);
    assert_eq!(carried_to(Key::Right, from, &places), Some(beside));
    // Sideways, a place in line first, else the nearest anywhere that way; up and down only in
    // line.
    assert_eq!(carried_to(Key::Right, Rect::new(36, 20, 2, 1), &places), Some(beside));
    assert_eq!(carried_to(Key::Down, Rect::new(32, 0, 4, 1), &places), None);
    assert_eq!(carried_to(Key::Enter, from, &places), None);
}
