//! The scene sheet: the scene add-on's parts, in preview. The scene canvas's frame, focused, with
//! the app's stand-in scene in it and the bars over it in viewport overlays (the transform tools
//! down the top-left corner in a bar, the transform space across the top in a bar, the axis gizmo
//! bare in the top-right corner); the canvas loading, unavailable and failed with Try again; the
//! axis gizmo in several views and turns, focused, hovered, turned by a drag and small; the transform tools across,
//! fewer and at md, and the transform space's states; the status line's words for each.
//!
//! `cargo run -p sokkel-tui-scene --example 01_sheet` prints the rows the sheet takes at 120 and
//! 80 columns; with arguments it writes the sheet out as SVG and text, cell for cell, for
//! `make specimens`:
//! cargo run -p sokkel-tui-scene --example 01_sheet -- <theme> <light|dark> <cols> <rows> <out-without-extension> [ascii] [nocolor] [ansi16]

use ratatui::{Frame, Terminal, backend::TestBackend, buffer::Buffer, layout::Rect, style::Style};
use sokkel_tui::{Charset, Depth, Key, KeyPress, Look, Scheme, TextRole, Tip, snapshot};
use sokkel_tui_scene::{
    Axis, AxisGizmo, CanvasState, CanvasStatus, GizmoSize, GizmoState, Orientation, Placement, SceneCanvas,
    SceneObject, SceneTool, SceneView, Space, ToolSize, ToolsState, TransformSpace, TransformTools, ViewportOverlay,
    look_orientation, orbit,
};

/// The rows the sheet takes at 120 and at 80 columns.
const ROWS: (u16, u16) = (ROWS_WIDE, ROWS_NARROW);
const ROWS_WIDE: u16 = 50;
const ROWS_NARROW: u16 = 95;

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn said(tip: Option<Tip>) -> String {
    match tip {
        Some(Tip {
            words,
            shortcut: Some(k),
        }) => format!("says: {words} ({k})"),
        Some(Tip { words, .. }) => format!("says: {words}"),
        None => String::new(),
    }
}

/// The app's scene, as a plain stand-in: a floor of faint dots under a horizon, and two shapes.
fn scene(f: &mut Frame, look: &Look, r: Rect) {
    let buf = f.buffer_mut();
    let dot = look.glyphs().dot;
    let floor = r.y + r.height / 2;
    for y in floor..r.bottom() {
        for x in r.x..r.right() {
            if (x - r.x) % 4 == (y - floor) % 4 {
                buf[(x, y)].set_symbol(dot).set_fg(look.token("terminal-faint"));
            }
        }
    }
    let block = look.glyphs().swatch;
    let mid = r.x + r.width / 2;
    for (dx, dy, w, h, token) in [(-6i32, 1u16, 4u16, 2u16, "muted-foreground"), (3, 0, 6, 3, "primary")] {
        for y in floor.saturating_sub(dy + h)..floor.saturating_sub(dy) {
            for x in 0..w {
                let x = (mid as i32 + dx) as u16 + x;
                if r.contains(ratatui::layout::Position::new(x, y)) {
                    buf[(x, y)].set_symbol(block).set_fg(look.token(token));
                }
            }
        }
    }
}

/// A bit of a viewport for a part to stand over: the canvas's ground.
fn ground(f: &mut Frame, look: &Look, r: Rect) {
    f.buffer_mut().set_style(r, Style::new().bg(look.token("canvas")));
}

/// Pieces in an overlay in `area`: placed, the bar drawn, each piece drawn by `piece`.
fn overlaid(
    f: &mut Frame,
    o: &ViewportOverlay,
    area: Rect,
    sizes: &[(u16, u16)],
    mut piece: impl FnMut(&mut Frame, usize, Rect),
) -> Rect {
    let l = o.layout(area, sizes);
    o.render(&l, f.buffer_mut());
    for (k, r) in l.pieces.iter().enumerate() {
        piece(f, k, *r);
    }
    l.frame
}

fn objects() -> Vec<SceneObject> {
    vec![
        SceneObject::new("pier", "Pier"),
        SceneObject::new("skiff", "Skiff"),
        SceneObject::new("buoy", "Buoy"),
    ]
}

/// The canvas with its bars: the app's scene, then the overlays, then the focus ring.
fn canvas(f: &mut Frame, look: &Look, x: u16, y: &mut u16, w: u16) {
    note(f, look, x, *y, "focused, the bars over the app's scene");
    let area = Rect::new(x, *y + 1, w, 13);
    *y = area.bottom() + 2;
    let c = SceneCanvas::new(look).objects(objects());
    let mut st = CanvasState::new().focused(true);
    f.render_stateful_widget(&c, area, &mut st);
    let picked = c.handle(&mut st, KeyPress::new(Key::Right));
    let c = c.selected(match &picked {
        sokkel_tui_scene::CanvasEvent::Select(id) => id.as_deref(),
        _ => None,
    });
    if let Some(r) = c.scene_area(area) {
        scene(f, look, r);
    }
    let tools = TransformTools::new(look).value(SceneTool::Rotate);
    let mut ts = ToolsState::new();
    let left = ViewportOverlay::new(look).bar(true).label("Tools");
    overlaid(f, &left, area, &[tools.size_cells()], |f, _, r| {
        f.render_stateful_widget(&tools, r, &mut ts);
    });
    let space = TransformSpace::new(look).value(Space::Local);
    let top = ViewportOverlay::new(look).placement(Placement::Top).bar(true);
    overlaid(f, &top, area, &[(space.width(), 1)], |f, _, r| {
        f.render_widget(&space, r)
    });
    let gizmo = AxisGizmo::new(look).view(SceneView::Persp);
    let corner = ViewportOverlay::new(look).placement(Placement::TopRight);
    let mut gs = GizmoState::new();
    overlaid(f, &corner, area, &[gizmo.size_cells()], |f, _, r| {
        f.render_stateful_widget(&gizmo, r, &mut gs);
    });
    c.render_focus(f.buffer_mut(), &st);
    note(f, look, x, area.bottom(), &said(c.tip(&st)));
}

fn states(f: &mut Frame, look: &Look, x: u16, y: &mut u16, w: u16) {
    let rows: Vec<(&str, CanvasStatus, bool)> = vec![
        ("loading", CanvasStatus::Loading(240), false),
        ("unavailable: the spec's words", CanvasStatus::Unavailable, false),
        ("failed, Try again focused", CanvasStatus::Failed, true),
    ];
    for (what, status, focused) in rows {
        note(f, look, x, *y, what);
        let area = Rect::new(x, *y + 1, w, 6);
        *y = area.bottom() + 2;
        let c = SceneCanvas::new(look).status(status);
        let mut st = CanvasState::new().focused(focused);
        f.render_stateful_widget(&c, area, &mut st);
        c.render_focus(f.buffer_mut(), &st);
        if focused {
            note(f, look, x, area.bottom(), &said(c.tip(&st)));
        }
    }
}

fn gizmos(f: &mut Frame, look: &Look, x0: u16, y: &mut u16, w: u16) {
    let turned = look_orientation([-0.5, 0.7, -0.4]);
    let rows: Vec<(&str, AxisGizmo, GizmoState)> = vec![
        ("persp", AxisGizmo::new(look), GizmoState::new()),
        (
            "top, Z focused",
            AxisGizmo::new(look).view(SceneView::Top),
            GizmoState::new().focused(Some((Axis::Z, true))),
        ),
        ("front", AxisGizmo::new(look).view(SceneView::Front), GizmoState::new()),
        (
            "turned, -X hover",
            AxisGizmo::new(look).orientation(turned),
            GizmoState::new().hovered(Some((Axis::X, false))),
        ),
        (
            "front dragged",
            AxisGizmo::new(look).orientation(orbit(look_orientation(SceneView::Front.direction()), -2, 1)),
            GizmoState::new(),
        ),
        (
            "sm, no label",
            AxisGizmo::new(look)
                .view(SceneView::Right)
                .size(GizmoSize::Sm)
                .hide_label(true),
            GizmoState::new(),
        ),
    ];
    let mut x = x0;
    let cell = 18;
    for (what, g, mut st) in rows {
        if x + cell > x0 + w {
            x = x0;
            *y += 11;
        }
        note(f, look, x, *y, what);
        let patch = Rect::new(x, *y + 1, 16, 8);
        ground(f, look, patch);
        let o = ViewportOverlay::new(look).placement(Placement::TopRight);
        overlaid(f, &o, patch, &[g.size_cells()], |f, _, r| {
            f.render_stateful_widget(&g, r, &mut st);
        });
        let tip = said(g.tip(&st));
        note(f, look, x, patch.bottom(), &tip);
        x += cell;
    }
    *y += 11;
}

fn tools(f: &mut Frame, look: &Look, x: u16, y: &mut u16) {
    let rows: Vec<(&str, TransformTools, ToolsState)> = vec![
        (
            "across, move pressed, focus on scale",
            TransformTools::new(look).orientation(Orientation::Horizontal),
            ToolsState::new().focused(Some(3)),
        ),
        (
            "across, select pressed, rect under the pointer",
            TransformTools::new(look)
                .orientation(Orientation::Horizontal)
                .value(SceneTool::Select),
            ToolsState::new().hovered(Some(4)),
        ),
        (
            "fewer tools at md: select, move, rect",
            TransformTools::new(look)
                .orientation(Orientation::Horizontal)
                .size(ToolSize::Md)
                .tools([SceneTool::Select, SceneTool::Move, SceneTool::Rect])
                .value(SceneTool::Rect),
            ToolsState::new().focused(Some(2)),
        ),
    ];
    for (what, bar, mut st) in rows {
        note(f, look, x, *y, what);
        let o = ViewportOverlay::new(look).bar(true);
        let room = Rect::new(x, *y + 1, 40, 3);
        let frame = overlaid(f, &o, room, &[bar.size_cells()], |f, _, r| {
            f.render_stateful_widget(&bar, r, &mut st);
        });
        note(f, look, frame.right() + 2, frame.y + 1, &said(bar.tip(&st)));
        *y += 5;
    }
    note(f, look, x, *y, "space: world, local (pressed), focused, hovered, md");
    let buttons = [
        TransformSpace::new(look),
        TransformSpace::new(look).value(Space::Local),
        TransformSpace::new(look).value(Space::Local).focused(true),
        TransformSpace::new(look).hovered(true),
        TransformSpace::new(look).size(ToolSize::Md),
    ];
    let o = ViewportOverlay::new(look).placement(Placement::TopLeft).bar(true);
    let mut bx = x;
    for b in &buttons {
        let w = b.width() + 6;
        if bx + w > f.area().right() {
            bx = x;
            *y += 3;
        }
        overlaid(f, &o, Rect::new(bx, *y + 1, w, 3), &[(b.width(), 1)], |f, _, r| {
            f.render_widget(b, r)
        });
        bx += w + 1;
    }
    note(f, look, x, *y + 4, &said(Some(buttons[2].tip())));
    *y += 6;
}

fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let wide = area.width >= 100;
    let col = if wide { (area.width - 6) / 2 } else { area.width - 4 };
    let mut y = area.y + 1;
    heading(f, look, x0, y, "Scene canvas and the bars over it");
    y += 2;
    canvas(f, look, x0, &mut y, col);
    states(f, look, x0, &mut y, col);
    let (x1, mut y1) = if wide { (x0 + col + 2, area.y + 1) } else { (x0, y) };
    heading(f, look, x1, y1, "Axis gizmo");
    y1 += 2;
    gizmos(f, look, x1, &mut y1, col);
    heading(f, look, x1, y1, "Transform tools and space");
    y1 += 2;
    tools(f, look, x1, &mut y1);
}

fn render(look: &Look, cols: u16, rows: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(cols, rows)).expect("a buffer");
    term.draw(|f| {
        draw(f, look);
        look.finish(f.buffer_mut());
    })
    .expect("a sheet");
    term.backend().buffer().clone()
}

/// The rows the sheet draws on at `cols` columns, measured in a buffer with room to spare.
#[cfg(test)]
fn measure(look: &Look, cols: u16, room: u16) -> u16 {
    let buf = render(look, cols, room);
    let mut ground = ratatui::buffer::Cell::default();
    ground.set_style(Style::new().bg(look.token("background")).fg(look.token("foreground")));
    let blank = |y: u16| (0..cols).all(|x| buf[(x, y)] == ground);
    (0..room).rev().find(|&y| !blank(y)).map_or(0, |y| y + 1)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        println!("scene {} {}", ROWS.0, ROWS.1);
        return;
    }
    let scheme = if args[2] == "light" {
        Scheme::Light
    } else {
        Scheme::Dark
    };
    let mut look = Look::new(&args[1], scheme).unwrap_or_else(|| panic!("the contract has no theme {}", args[1]));
    let flags = &args[6..];
    if flags.iter().any(|a| a == "ascii") {
        look = look.with_charset(Charset::Ascii);
    }
    if flags.iter().any(|a| a == "nocolor") {
        look = look.with_depth(Depth::None);
    }
    if flags.iter().any(|a| a == "ansi16") {
        look = look.with_depth(Depth::Ansi16);
    }
    let (cols, rows): (u16, u16) = (args[3].parse().unwrap(), args[4].parse().unwrap());
    let buffer = render(&look, cols, rows);
    let plain = Look::new(&args[1], scheme).unwrap();
    std::fs::write(format!("{}.svg", args[5]), snapshot::svg_in(&buffer, &plain)).unwrap();
    std::fs::write(format!("{}.txt", args[5]), snapshot::text(&buffer)).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sheet, in every theme, scheme and charset, draws nothing past the rows it says it takes.
    #[test]
    fn the_sheet_fits_its_rows() {
        for (cols, rows) in [(120, ROWS.0), (80, ROWS.1)] {
            for theme in sokkel_tui::tokens::themes() {
                for scheme in [Scheme::Dark, Scheme::Light] {
                    for charset in [Charset::Unicode, Charset::Ascii] {
                        let look = Look::new(theme, scheme).unwrap().with_charset(charset);
                        let most = measure(&look, cols, 2 * rows);
                        assert!(most <= rows, "{theme} at {cols} columns draws {most} rows of {rows}");
                    }
                }
            }
        }
    }
}
