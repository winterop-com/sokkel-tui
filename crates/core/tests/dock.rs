//! The dock layout by the pointer: a tab dragged between panes, double clicks, and the layout kept
//! under its id. The pointer's clock and drag threshold are read here too.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::StatefulWidget;
use sokkel_tui::{
    DockAction, DockEvent, DockLayout, DockPane, DockPanel, DockSide, DockState, DockTarget, DockValue, Held, Look,
    PaneHit, Pointer, PointerKind, PointerReader, Scheme,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn panels() -> Vec<DockPanel> {
    vec![
        DockPanel::new("runs", "Runs"),
        DockPanel::new("jobs", "Jobs"),
        DockPanel::new("console", "Console"),
        DockPanel::new("hosts", "Hosts"),
    ]
}

fn value() -> DockValue {
    DockValue {
        left: DockPane::new(["runs", "jobs"]),
        right: DockPane::new(["hosts"]),
        bottom: DockPane::new(["console"]),
        ..DockValue::default()
    }
}

fn draw(dock: &DockLayout, st: &mut DockState) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, 160, 40));
    dock.render(buf.area, &mut buf, st);
    dock.render_over(buf.area, &mut buf, st);
    buf
}

fn at(kind: PointerKind, p: Position) -> Pointer {
    Pointer::new(kind, p)
}

/// A cell on the tab at `k` of the pane at `side`, as last drawn.
fn tab(st: &DockState, side: DockSide, k: usize) -> Position {
    let i = DockSide::ALL.iter().position(|s| *s == side).unwrap();
    let r = st.tabs[i]
        .areas()
        .iter()
        .find(|(h, _)| *h == PaneHit::Tab(k))
        .unwrap()
        .1;
    Position::new(r.x + 1, r.y)
}

#[test]
fn the_reader_counts_a_double_click_on_one_cell_in_time() {
    let mut r = PointerReader::new();
    let here = Position::new(4, 2);
    let press = at(PointerKind::Press, here);
    let release = at(PointerKind::Release, here);
    assert_eq!(r.read(press, 1000).clicks, 1);
    assert_eq!(r.read(release, 1080).clicks, 1);
    assert!(r.read(press, 1300).is_double());
    assert_eq!(r.read(press, 1500).clicks, 3);
    // Too late, on another cell, or after a drag: one again.
    assert_eq!(r.read(press, 2100).clicks, 1);
    assert_eq!(r.read(at(PointerKind::Press, Position::new(5, 2)), 2200).clicks, 1);
    r.read(at(PointerKind::Drag, Position::new(6, 2)), 2250);
    assert_eq!(r.read(at(PointerKind::Press, Position::new(6, 2)), 2300).clicks, 1);
    // Held: a drag once the pointer leaves the pressed cell.
    let mut held = Held::new(7, &press);
    assert!(!held.drag(&at(PointerKind::Drag, here)));
    assert!(held.drag(&at(PointerKind::Drag, Position::new(5, 2))));
    assert!(held.drag(&at(PointerKind::Drag, here)), "a drag stays one");
}

#[test]
fn a_tab_dragged_to_another_panes_tab_lands_before_it() {
    let look = look();
    let dock = DockLayout::new(&look, panels(), &value());
    let window = Rect::new(0, 0, 160, 40);
    let mut st = DockState::new();
    draw(&dock, &mut st);
    let jobs = tab(&st, DockSide::Left, 1);
    let console = tab(&st, DockSide::Bottom, 0);
    let ev = dock.pointer(&mut st, window, at(PointerKind::Press, jobs));
    assert!(matches!(ev, DockEvent::Change(_)), "a press shows the tab: {ev:?}");
    // Not a drag on its own cell.
    assert_eq!(
        dock.pointer(&mut st, window, at(PointerKind::Drag, jobs)),
        DockEvent::Ignored
    );
    assert_eq!(st.carry, None);
    assert_eq!(
        dock.pointer(&mut st, window, at(PointerKind::Drag, console)),
        DockEvent::Carried
    );
    assert!(st.dragging_tab());
    assert_eq!(st.carry.as_ref().unwrap().target, DockTarget::Tab(DockSide::Bottom, 0));
    assert_eq!(dock.tip(&st).unwrap().words, "Move Jobs to the bottom");
    draw(&dock, &mut st);
    let DockEvent::Change(next) = dock.pointer(&mut st, window, at(PointerKind::Release, console)) else {
        panic!("it lands")
    };
    assert_eq!(next.bottom.panels, ["jobs", "console"]);
    assert_eq!(next.bottom.active.as_deref(), Some("jobs"));
    assert_eq!(next.left.panels, ["runs"]);
    assert_eq!(st.carry, None);
    assert!(!st.dragging_tab());
}

#[test]
fn a_tab_dropped_on_no_place_goes_back_and_an_empty_pane_takes_one() {
    let look = look();
    let window = Rect::new(0, 0, 160, 40);
    let dock = DockLayout::new(&look, panels(), &value());
    let mut st = DockState::new();
    draw(&dock, &mut st);
    let runs = tab(&st, DockSide::Left, 0);
    dock.pointer(&mut st, window, at(PointerKind::Press, runs));
    // Over the documents: no place, the copy says the title alone and no mark is drawn.
    let documents = Position::new(80, 5);
    assert_eq!(
        dock.pointer(&mut st, window, at(PointerKind::Drag, documents)),
        DockEvent::Carried
    );
    assert_eq!(dock.tip(&st).unwrap().words, "Runs");
    assert_eq!(
        dock.pointer(&mut st, window, at(PointerKind::Release, documents)),
        DockEvent::Moved
    );
    assert_eq!(st.carry, None);

    // The right pane empty: its drop edge shows while a tab is carried, and takes it.
    let empty = value().reduce(&DockAction::Close("hosts".into()));
    let dock = DockLayout::new(&look, panels(), &empty);
    let mut st = DockState::new();
    draw(&dock, &mut st);
    let runs = tab(&st, DockSide::Left, 0);
    dock.pointer(&mut st, window, at(PointerKind::Press, runs));
    dock.pointer(&mut st, window, at(PointerKind::Drag, Position::new(80, 5)));
    draw(&dock, &mut st);
    let edge = Position::new(158, 5);
    dock.pointer(&mut st, window, at(PointerKind::Drag, edge));
    assert_eq!(st.carry.as_ref().unwrap().target, DockTarget::Edge(DockSide::Right));
    assert_eq!(dock.tip(&st).unwrap().words, "Runs: Drop here");
    let DockEvent::Change(next) = dock.pointer(&mut st, window, at(PointerKind::Release, edge)) else {
        panic!("the drop edge takes it")
    };
    assert_eq!(next.right.panels, ["runs"]);
}

#[test]
fn escape_puts_a_dragged_tab_back() {
    let look = look();
    let window = Rect::new(0, 0, 160, 40);
    let dock = DockLayout::new(&look, panels(), &value());
    let mut st = DockState::new();
    draw(&dock, &mut st);
    let runs = tab(&st, DockSide::Left, 0);
    let console = tab(&st, DockSide::Bottom, 0);
    dock.pointer(&mut st, window, at(PointerKind::Press, runs));
    dock.pointer(&mut st, window, at(PointerKind::Drag, console));
    assert_eq!(
        dock.handle(&mut st, sokkel_tui::KeyPress::new(sokkel_tui::Key::Escape)),
        DockEvent::Moved
    );
    assert_eq!(st.carry, None);
    // The release after it is no drop.
    assert_eq!(
        dock.pointer(&mut st, window, at(PointerKind::Release, console)),
        DockEvent::Ignored
    );
}

#[test]
fn a_double_click_on_a_tab_maximizes_and_on_the_edge_resets_its_size() {
    let look = look();
    let window = Rect::new(0, 0, 160, 40);
    let dock = DockLayout::new(&look, panels(), &value());
    let mut st = DockState::new();
    draw(&dock, &mut st);
    let jobs = tab(&st, DockSide::Left, 1);
    let DockEvent::Change(max) = dock.pointer(&mut st, window, at(PointerKind::Press, jobs).clicks(2)) else {
        panic!("a double click maximizes")
    };
    assert_eq!(max.maximized, Some(DockSide::Left));
    dock.pointer(&mut st, window, at(PointerKind::Release, jobs));
    let dock = DockLayout::new(&look, panels(), &max);
    let mut st = DockState::new();
    draw(&dock, &mut st);
    let jobs = tab(&st, DockSide::Left, 1);
    let DockEvent::Change(back) = dock.pointer(&mut st, window, at(PointerKind::Press, jobs).clicks(2)) else {
        panic!("and gives it back")
    };
    assert_eq!(back.maximized, None);

    // The left pane at 296 px (35 columns): its edge is its last column.
    let wide = value().reduce(&DockAction::Resize(DockSide::Left, 296));
    let dock = DockLayout::new(&look, panels(), &wide);
    let mut st = DockState::new();
    draw(&dock, &mut st);
    let edge = Position::new(34, 10);
    assert_eq!(
        dock.pointer(&mut st, window, at(PointerKind::Press, edge)),
        DockEvent::Moved,
        "one press takes the edge"
    );
    dock.pointer(&mut st, window, at(PointerKind::Release, edge));
    let DockEvent::Change(v) = dock.pointer(&mut st, window, at(PointerKind::Press, edge).clicks(2)) else {
        panic!("a double click resets it")
    };
    assert_eq!(v.left.size, 280);
}

#[test]
fn the_layout_is_kept_under_its_id() {
    use sokkel_tui::app::{read_dock_layout, read_rail_size, write_dock_layout, write_rail_size};
    let v = DockValue::new(["runs", "jobs", "console", "hosts"])
        .reduce(&DockAction::Move {
            panel: "console".into(),
            to: DockSide::Bottom,
            at: None,
        })
        .reduce(&DockAction::Close("hosts".into()))
        .reduce(&DockAction::Fold(DockSide::Bottom, true))
        .reduce(&DockAction::Resize(DockSide::Left, 312));
    let json = v.to_json();
    assert_eq!(json["bottom"]["panels"][0], "console");
    assert_eq!(json["bottom"]["folded"], true);
    assert_eq!(json["closed"][0], "hosts");
    assert_eq!(json["maximized"], serde_json::Value::Null);
    assert_eq!(DockValue::from_json(&json), Some(v.clone()));
    // What is not a layout is not read; what leaves fields out is.
    assert_eq!(
        DockValue::from_json(&serde_json::json!({ "left": { "panels": [1] } })),
        None
    );
    let bare = DockValue::from_json(&serde_json::json!({ "right": { "panels": ["hosts"] } })).unwrap();
    assert_eq!(bare.whole(["runs", "hosts"]).right.panels, ["hosts"]);

    let dir = std::env::temp_dir().join(format!("sokkel-tui-dock-{}", std::process::id()));
    let look_path = dir.join("tidevann").join("appearance.json");
    assert_eq!(read_dock_layout(&look_path, "editor"), None);
    write_rail_size(&look_path, Some(36)).unwrap();
    write_dock_layout(&look_path, "editor", &v).unwrap();
    write_dock_layout(&look_path, "viewer", &DockValue::new(["runs"])).unwrap();
    assert_eq!(read_dock_layout(&look_path, "editor"), Some(v));
    assert_eq!(
        read_rail_size(&look_path),
        Some(36),
        "the rail's width is kept beside it"
    );
    write_rail_size(&look_path, Some(40)).unwrap();
    assert!(
        read_dock_layout(&look_path, "viewer").is_some(),
        "and the layouts beside the rail"
    );
    let _ = std::fs::remove_dir_all(dir);
}
