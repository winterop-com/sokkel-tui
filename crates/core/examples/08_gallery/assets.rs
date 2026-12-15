//! The assets sheet: the asset grid, in preview. Harbor's assets as tiles with the bar (the app's
//! kind filter stand-in and the view switch), two chosen, focus on one and another under the
//! pointer, the kinds' icons and the pictures (plain stand-ins for the app's); the same as a list;
//! a narrow grid scrolled to its current tile; the empty words; one tile alone; a tile dragged out
//! by the pointer; the current tile's grip focused, and an asset picked up by it from the keyboard;
//! what the status line says.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::Style,
};
use sokkel_tui::{
    Asset, AssetFocus, AssetGrid, AssetGridState, AssetKind, AssetTile, AssetView, Key, KeyPress, Look, Pointer,
    PointerKind, TextRole, text,
};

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

/// A column of parts: a note over each, the rows taken.
struct Column {
    x: u16,
    y: u16,
    w: u16,
}

impl Column {
    fn note(&mut self, f: &mut Frame, look: &Look, words: &str) {
        for line in text::wrap(words, self.w as usize) {
            note(f, look, self.x, self.y, &line);
            self.y += 1;
        }
    }

    fn take(&mut self, f: &Frame, h: u16) -> Option<Rect> {
        let r = Rect::new(self.x, self.y, self.w, h);
        self.y += h + 1;
        (r.bottom() <= f.area().bottom()).then_some(r)
    }
}

fn harbor() -> Vec<Asset> {
    vec![
        Asset::new("pier", "Pier scene", AssetKind::Scene),
        Asset::new("planks", "Planks", AssetKind::Material),
        Asset::new("water", "Water", AssetKind::Material),
        Asset::new("foghorn", "foghorn", AssetKind::Audio),
        Asset::new("beam", "beam.lua", AssetKind::Script),
        Asset::new("buoy-bob", "buoy_bob.lua", AssetKind::Script),
        Asset::new("skiff", "Skiff", AssetKind::Prefab),
        Asset::new("dusk", "Dusk", AssetKind::Sky).picture(true),
        Asset::new("albedo", "wood_albedo", AssetKind::Image).picture(true),
        Asset::new("ripple", "ripple", AssetKind::Image),
        Asset::new("tide-table", "tide_table.csv", AssetKind::Table),
        Asset::new("notes", "notes.md", AssetKind::Text),
    ]
}

/// The app's picture, as a plain stand-in: an upper ground over a lower one.
fn picture(f: &mut Frame, look: &Look, r: Rect, upper: &str, lower: &str) {
    let r = r.intersection(f.area());
    let buf = f.buffer_mut();
    let split = r.y + r.height / 2;
    for y in r.y..r.bottom() {
        let ground = look.token(if y < split { upper } else { lower });
        for x in r.x..r.right() {
            buf[(x, y)].set_symbol(" ").set_bg(ground);
        }
    }
}

fn pictures(f: &mut Frame, look: &Look, grid: &AssetGrid, st: &AssetGridState) {
    for (k, r) in grid.pictures(st) {
        let (upper, lower) = match grid.items()[k].id.as_str() {
            "dusk" => ("primary", "terminal"),
            _ => ("warning", "terminal-bar"),
        };
        picture(f, look, r, upper, lower);
    }
}

fn say(f: &mut Frame, look: &Look, c: &mut Column, tip: Option<String>) {
    if let Some(tip) = tip {
        c.y = c.y.saturating_sub(1);
        c.note(f, look, &format!("says: {tip}"));
        c.y += 1;
    }
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let wide = area.width >= 100;
    let col = if wide { (area.width - 6) / 2 } else { area.width - 4 };
    let mut c = Column {
        x: x0,
        y: area.y + 1,
        w: col,
    };
    heading(f, look, x0, c.y, "Asset grid");
    c.y += 2;

    c.note(
        f,
        look,
        "grid: the bar with the app's toolbar and the view switch, Planks and beam.lua chosen, focus on beam.lua, Water under the pointer",
    );
    let grid = AssetGrid::new(look, harbor())
        .label("Harbor")
        .selected(["planks", "beam"])
        .view_switch(true)
        .toolbar(20);
    let h = grid.height(c.w);
    if let Some(r) = c.take(f, h) {
        let mut st = AssetGridState::new().focused(AssetFocus::Assets).at(4).hovered(Some(2));
        f.render_stateful_widget(&grid, r, &mut st);
        pictures(f, look, &grid, &st);
        let l = grid.layout(r);
        note(f, look, l.toolbar.x, l.toolbar.y, "All  materials  audio");
        say(f, look, &mut c, grid.tip(&st));
    }

    let (mut c2, list_w) = if wide {
        (
            Column {
                x: x0 + col + 2,
                y: area.y + 3,
                w: col,
            },
            col,
        )
    } else {
        (Column { x: x0, y: c.y, w: col }, col)
    };
    c2.note(f, look, "list: the same assets, focus on the view switch's List");
    let list = AssetGrid::new(look, harbor().into_iter().take(7))
        .label("Harbor")
        .selected(["planks", "beam"])
        .view(AssetView::List)
        .view_switch(true);
    let h = list.height(list_w);
    if let Some(r) = c2.take(f, h) {
        let mut st = AssetGridState::new().focused(AssetFocus::Switch(1)).hovered(Some(3));
        f.render_stateful_widget(&list, r, &mut st);
        say(f, look, &mut c2, list.tip(&st));
    }

    c2.note(f, look, "list, focus on Skiff, three chosen");
    let chosen = AssetGrid::new(look, harbor().into_iter().take(7))
        .selected(["pier", "water", "skiff"])
        .view(AssetView::List);
    let h = chosen.height(list_w);
    if let Some(r) = c2.take(f, h) {
        let mut st = AssetGridState::new().focused(AssetFocus::Assets).at(6);
        f.render_stateful_widget(&chosen, r, &mut st);
    }

    if !wide {
        c = c2;
    } else {
        c.y = c.y.max(c2.y);
    }
    c.note(
        f,
        look,
        "narrow, 6 rows: scrolled to its current tile, the last, Shift+Home chose the run",
    );
    let narrow = AssetGrid::new(look, harbor())
        .selected(harbor().iter().map(|a| a.id.clone()).collect::<Vec<_>>())
        .label("Harbor");
    if let Some(mut r) = c.take(f, 6) {
        r.width = r.width.min(38);
        let mut st = AssetGridState::new().focused(AssetFocus::Assets).at(11);
        f.render_stateful_widget(&narrow, r, &mut st);
        pictures(f, look, &narrow, &st);
    }

    c.note(f, look, "empty, and one tile alone (AssetTile), chosen");
    let empty = AssetGrid::new(look, Vec::new()).view_switch(true);
    if let Some(mut r) = c.take(f, 7) {
        r.width = r.width.min(30);
        f.render_stateful_widget(&empty, Rect::new(r.x, r.y, r.width, 2), &mut AssetGridState::new());
        let foghorn = Asset::new("foghorn", "foghorn", AssetKind::Audio);
        let tile = AssetTile::new(look, &foghorn).selected(true);
        let w = 12;
        f.render_widget(&tile, Rect::new(r.right() + 4, r.y, w, AssetTile::height(w)));
    }

    c.note(
        f,
        look,
        "draggable: the first tile pressed and dragged out by the pointer, faint in its place",
    );
    let few = AssetGrid::new(look, harbor().into_iter().take(4)).draggable(true);
    let w = c.w.min(46);
    let h = few.height(w);
    if let Some(mut r) = c.take(f, h) {
        r.width = w;
        let mut st = AssetGridState::new();
        f.render_stateful_widget(&few, r, &mut st);
        let _ = few.pointer(
            &mut st,
            Pointer::new(PointerKind::Press, Position::new(r.x + 3, r.y + 1)),
        );
        let _ = few.pointer(
            &mut st,
            Pointer::new(PointerKind::Drag, Position::new(r.right() + 2, r.y + 1)),
        );
        f.render_stateful_widget(&few, r, &mut st);
        pictures(f, look, &few, &st);
        say(f, look, &mut c, few.tip(&st));
    }

    c.note(
        f,
        look,
        "the grip: Tab from Water reaches its grip; Space on it picks Planks up from the keyboard",
    );
    if let Some(mut r) = c.take(f, h) {
        r.width = w;
        // Tab from the tile: on its grip.
        let mut st = AssetGridState::new().focused(AssetFocus::Grip).at(2);
        f.render_stateful_widget(&few, r, &mut st);
        pictures(f, look, &few, &st);
        let tip = few.tip(&st);
        if let Some(mut r2) = c.take(f, h) {
            r2.width = w;
            // Space on the grip, laid out off the sheet first, as the last frame would have.
            let mut lifted = AssetGridState::new().focused(AssetFocus::Grip).at(1);
            let mut scratch = ratatui::buffer::Buffer::empty(r2);
            ratatui::widgets::StatefulWidget::render(&few, r2, &mut scratch, &mut lifted);
            let _ = few.handle(&mut lifted, KeyPress::new(Key::Char(' ')));
            f.render_stateful_widget(&few, r2, &mut lifted);
            pictures(f, look, &few, &lifted);
            say(f, look, &mut c, tip);
            say(f, look, &mut c, few.tip(&lifted));
        }
    }
}
