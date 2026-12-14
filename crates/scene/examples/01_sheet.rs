//! The scene sheet: the bars over a 3D viewport, in preview. The transform tools down the side of
//! a stand-in viewport and across it, each tool's state (pressed, focus, hover), fewer tools, the
//! md size; the transform space world and local, focused and hovered; the status line's words for
//! each.
//!
//! `cargo run -p sokkel-tui-scene --example 01_sheet` prints the rows the sheet takes at 120 and
//! 80 columns; with arguments it writes the sheet out as SVG and text, cell for cell, for
//! `make specimens`:
//! cargo run -p sokkel-tui-scene --example 01_sheet -- <theme> <light|dark> <cols> <rows> <out-without-extension> [ascii] [nocolor] [ansi16]

use ratatui::{
    Frame, Terminal,
    backend::TestBackend,
    buffer::Buffer,
    layout::Rect,
    style::Style,
    widgets::{Block, Borders, Widget},
};
use sokkel_tui::{Charset, Depth, Look, Scheme, TextRole, Tip, snapshot};
use sokkel_tui_scene::{Orientation, SceneTool, Space, ToolSize, ToolsState, TransformSpace, TransformTools};

/// The rows the sheet takes at 120 and at 80 columns.
const ROWS: (u16, u16) = (27, 37);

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

/// The app's viewport, as a plain stand-in: `terminal`'s ground with a floor of faint dots.
fn viewport(f: &mut Frame, look: &Look, r: Rect) {
    let buf = f.buffer_mut();
    let ground = Style::new().bg(look.token("terminal"));
    let dot = look.glyphs().dot;
    let floor = r.y + r.height / 2;
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let cell = &mut buf[(x, y)];
            cell.set_symbol(" ").set_style(ground);
            if y >= floor && (x - r.x) % 4 == (y - floor) % 4 {
                cell.set_symbol(dot).set_fg(look.token("terminal-faint"));
            }
        }
    }
}

/// A viewport overlay's box: the popover's ground inside its edge, the bar a column in.
fn overlay(f: &mut Frame, look: &Look, inner: Rect) -> Rect {
    let outer = Rect::new(inner.x - 2, inner.y - 1, inner.width + 4, inner.height + 2);
    let buf = f.buffer_mut();
    let ground = look.token("popover");
    for y in outer.y + 1..outer.bottom() - 1 {
        for x in outer.x + 1..outer.right() - 1 {
            buf[(x, y)].set_symbol(" ").set_bg(ground);
        }
    }
    // The edge on whatever the overlay stands over.
    Block::new()
        .borders(Borders::ALL)
        .border_set(look.border_set("radius-surface"))
        .border_style(Style::new().fg(look.token("border")))
        .render(outer, buf);
    inner
}

fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let wide = area.width >= 100;
    heading(f, look, x0, area.y + 1, "Transform tools and space over a viewport");

    // The viewport with the tools down its start and the space at its top end.
    let vw = if wide { 54 } else { area.width - 4 };
    let view = Rect::new(x0, area.y + 3, vw, 9);
    viewport(f, look, view);
    let tools = TransformTools::new(look).value(SceneTool::Rotate);
    let (tw, th) = tools.size_cells();
    let bar = overlay(f, look, Rect::new(view.x + 3, view.y + 2, tw, th));
    let mut st = ToolsState::new().focused(Some(2));
    f.render_stateful_widget(&tools, bar, &mut st);
    let space = TransformSpace::new(look);
    let sw = space.width();
    let at = overlay(f, look, Rect::new(view.right() - sw - 3, view.y + 2, sw, 1));
    f.render_widget(&space, at);
    note(f, look, x0, view.bottom() + 1, &said(tools.tip(&st)));

    // The states, beside the viewport or under it.
    let (mut x, mut y) = if wide {
        (view.right() + 4, area.y + 3)
    } else {
        (x0, view.bottom() + 3)
    };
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
        note(f, look, x, y, what);
        let (w, h) = bar.size_cells();
        let r = overlay(f, look, Rect::new(x + 2, y + 2, w, h));
        f.render_stateful_widget(&bar, r, &mut st);
        note(f, look, r.right() + 4, r.y, &said(bar.tip(&st)));
        y += 5;
    }
    if !wide {
        y += 1;
    } else {
        x = view.right() + 4;
    }
    note(f, look, x, y, "space: world, local (pressed), focused, hovered, md");
    let buttons = [
        TransformSpace::new(look),
        TransformSpace::new(look).value(Space::Local),
        TransformSpace::new(look).value(Space::Local).focused(true),
        TransformSpace::new(look).hovered(true),
        TransformSpace::new(look).size(ToolSize::Md),
    ];
    let mut bx = x + 2;
    for b in &buttons {
        let w = b.width();
        if bx + w + 2 > area.right() {
            bx = x + 2;
            y += 3;
        }
        let r = overlay(f, look, Rect::new(bx, y + 2, w, 1));
        f.render_widget(b, r);
        bx += w + 5;
    }
    note(f, look, x, y + 4, &said(Some(buttons[2].tip())));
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
