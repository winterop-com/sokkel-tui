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
