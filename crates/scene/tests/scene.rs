//! The scene add-on's bars: the transform tools and the transform space.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use ratatui::widgets::Widget;
use sokkel_tui::{Charset, Depth, Key, KeyPress, Look, Pointer, PointerKind, Scheme, snapshot};
use sokkel_tui_scene::{
    Orientation, SceneTool, Space, SpaceEvent, SpaceWords, ToolsEvent, ToolsState, ToolsWords, TransformSpace,
    TransformTools,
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

fn at(kind: PointerKind, x: u16, y: u16) -> Pointer {
    Pointer {
        kind,
        at: Position::new(x, y),
    }
}

#[test]
fn tools_draw_down_by_default_and_across_a_column_apart() {
    let look = look();
    let down = TransformTools::new(&look);
    assert_eq!(down.size_cells(), (3, 5));
    let buf = buffer(10, 6, |f| {
        f.render_stateful_widget(&down, Rect::new(1, 0, 3, 5), &mut ToolsState::new())
    });
    let icons: Vec<String> = (0..5).map(|y| row(&buf, y).trim().to_string()).collect();
    assert_eq!(icons, ["↖", "✥", "⟳", "⤡", "⬚"]);
    let across = TransformTools::new(&look).orientation(Orientation::Horizontal);
    assert_eq!(across.size_cells(), (19, 1));
    let buf = buffer(24, 1, |f| {
        f.render_stateful_widget(&across, Rect::new(1, 0, 19, 1), &mut ToolsState::new())
    });
    assert_eq!(row(&buf, 0), "  ↖   ✥   ⟳   ⤡   ⬚     ");
    // The pressed tool (move, the default) on its pressed paint, the rest with no ground of its own.
    let pressed = look.paint("transform-tools.base.pressed.tool", "ink").unwrap();
    assert_eq!(buf[(6, 0)].fg, look.terminal(pressed));
    let ground = look.paint("transform-tools.base.pressed.tool", "ground").unwrap();
    assert_eq!(buf[(6, 0)].bg, look.terminal(ground));
    assert_eq!(buf[(2, 0)].bg, ratatui::style::Color::Reset);
    // In ASCII each has its own form.
    let ascii = look.clone().with_charset(Charset::Ascii);
    let tools = TransformTools::new(&ascii).orientation(Orientation::Horizontal);
    let buf = buffer(19, 1, |f| {
        f.render_stateful_widget(&tools, Rect::new(0, 0, 19, 1), &mut ToolsState::new())
    });
    assert_eq!(row(&buf, 0), " ^   +   @   /   # ");
}

#[test]
fn tools_keys_move_focus_wrapping_and_pick() {
    let look = look();
    let tools = TransformTools::new(&look).value(SceneTool::Scale);
    assert_eq!(tools.entry(), 3);
    let mut st = ToolsState::new();
    assert_eq!(tools.handle(&mut st, key(Key::Down)), ToolsEvent::Ignored);
    st.focus = Some(tools.entry());
    assert_eq!(tools.handle(&mut st, key(Key::Down)), ToolsEvent::Moved);
    assert_eq!(tools.handle(&mut st, key(Key::Right)), ToolsEvent::Moved);
    assert_eq!(st.focus, Some(0));
    assert_eq!(tools.handle(&mut st, key(Key::Up)), ToolsEvent::Moved);
    assert_eq!(st.focus, Some(4));
    assert_eq!(
        tools.handle(&mut st, key(Key::Enter)),
        ToolsEvent::Pick(SceneTool::Rect)
    );
    assert_eq!(tools.handle(&mut st, key(Key::Left)), ToolsEvent::Moved);
    assert_eq!(
        tools.handle(&mut st, key(Key::Char(' '))),
        ToolsEvent::Pick(SceneTool::Scale)
    );
    // The tip says the word and its key; rect has none.
    assert_eq!(tools.tip(&st).unwrap().words, "Scale");
    assert_eq!(tools.tip(&st).unwrap().shortcut.as_deref(), Some("R"));
    st.focus = Some(4);
    assert_eq!(tools.tip(&st).unwrap().shortcut, None);
    // The viewport's keys, by the character typed.
    assert_eq!(SceneTool::of_key('w'), Some(SceneTool::Move));
    assert_eq!(SceneTool::of_key('Q'), Some(SceneTool::Select));
    assert_eq!(SceneTool::of_key('t'), None);
}

#[test]
fn tools_press_picks_and_fewer_tools_are_offered() {
    let look = look();
    let tools = TransformTools::new(&look)
        .tools([SceneTool::Select, SceneTool::Move, SceneTool::Rect])
        .orientation(Orientation::Horizontal)
        .value(SceneTool::Rect);
    assert_eq!(tools.entry(), 2);
    let mut st = ToolsState::new();
    buffer(12, 1, |f| {
        f.render_stateful_widget(&tools, Rect::new(0, 0, 11, 1), &mut st)
    });
    assert_eq!(tools.pointer(&mut st, at(PointerKind::Move, 5, 0)), ToolsEvent::Hovered);
    assert_eq!(tools.tip(&st).unwrap().words, "Move");
    assert_eq!(
        tools.pointer(&mut st, at(PointerKind::Press, 3, 0)),
        ToolsEvent::Ignored
    );
    assert_eq!(
        tools.pointer(&mut st, at(PointerKind::Press, 9, 0)),
        ToolsEvent::Pick(SceneTool::Rect)
    );
    assert_eq!(st.focus, Some(2));
    assert_eq!(ToolsWords::default().by_id("transformTools.label"), Some("Tools"));
}

#[test]
fn tools_focus_ring_beside_or_reverse_without_color() {
    let look = look();
    let tools = TransformTools::new(&look).orientation(Orientation::Horizontal);
    let mut st = ToolsState::new().focused(Some(2));
    let buf = buffer(21, 1, |f| {
        f.render_stateful_widget(&tools, Rect::new(1, 0, 19, 1), &mut st)
    });
    let g = look.glyphs();
    assert_eq!(buf[(8, 0)].symbol(), g.ring_start);
    assert_eq!(buf[(12, 0)].symbol(), g.ring_end);
    let bare = look.clone().with_depth(Depth::None);
    let tools = TransformTools::new(&bare).orientation(Orientation::Horizontal);
    let buf = buffer(21, 1, |f| {
        f.render_stateful_widget(&tools, Rect::new(1, 0, 19, 1), &mut st)
    });
    assert!(buf[(10, 0)].modifier.contains(Modifier::REVERSED));
    // The pressed tool, move, is bold without color.
    assert!(buf[(6, 0)].modifier.contains(Modifier::BOLD));
}

#[test]
fn space_says_its_space_and_switches() {
    let look = look();
    let world = TransformSpace::new(&look);
    assert_eq!(world.width(), 9);
    let buf = buffer(12, 1, |f| world.render(Rect::new(0, 0, 12, 1), f.buffer_mut()));
    assert_eq!(row(&buf, 0), " ⊕ World    ");
    let local = TransformSpace::new(&look).value(Space::Local).focused(true);
    let buf = buffer(12, 1, |f| local.render(Rect::new(1, 0, 10, 1), f.buffer_mut()));
    assert_eq!(row(&buf, 0).chars().nth(2), Some('⬡'));
    let g = look.glyphs();
    assert_eq!(buf[(0, 0)].symbol(), g.ring_start);
    assert_eq!(buf[(10, 0)].symbol(), g.ring_end);
    // Local is pressed: the muted ground.
    let ground = look.paint("transform-space.base.pressed.button", "ground").unwrap();
    assert_eq!(buf[(3, 0)].bg, look.terminal(ground));
    assert_eq!(local.handle(key(Key::Enter)), SpaceEvent::Switch(Space::World));
    assert_eq!(world.handle(key(Key::Enter)), SpaceEvent::Ignored);
    assert_eq!(local.tip().words, "Space: Local");
    let area = Rect::new(0, 0, 9, 1);
    assert_eq!(
        world.pointer(area, at(PointerKind::Press, 3, 0)),
        SpaceEvent::Switch(Space::Local)
    );
    assert_eq!(world.pointer(area, at(PointerKind::Move, 3, 0)), SpaceEvent::Hovered);
    assert_eq!(world.pointer(area, at(PointerKind::Press, 11, 0)), SpaceEvent::Ignored);
    assert_eq!(SpaceWords::default().by_id("transformSpace.local"), Some("Local"));
}
