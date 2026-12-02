use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;
use sokkel_tui::{
    CallBar, CallBarState, CallStage, CallTile, Density, Depth, Key, KeyPress, Kind, Look, Scheme, snapshot,
};

const PEOPLE: [&str; 10] = [
    "ada",
    "grace",
    "linus",
    "margaret",
    "ada lovelace",
    "grace hopper",
    "linus t",
    "margaret h",
    "ada l",
    "grace h",
];

fn look(scheme: Scheme) -> Look {
    Look::new("tidevann", scheme).unwrap()
}

fn tiles(look: &Look, n: usize) -> Vec<CallTile<'_>> {
    PEOPLE.iter().take(n).map(|p| CallTile::new(look, *p)).collect()
}

fn rgb(look: &Look, key: &str, field: &str) -> Color {
    look.terminal(look.paint(key, field).unwrap())
}

#[test]
fn two_columns_for_four_three_for_nine_four_past_that() {
    let look = look(Scheme::Dark);
    for (n, want) in [(1, 2), (4, 2), (5, 3), (9, 3), (10, 4)] {
        assert_eq!(CallStage::new(&look, tiles(&look, n)).columns(120), want, "{n} people");
    }
}

#[test]
fn fewer_columns_while_one_would_be_narrower_than_the_small_column() {
    let look = look(Scheme::Dark);
    // 160 px is 19 columns; the pad a column each side and the gap a column.
    let four = CallStage::new(&look, tiles(&look, 4));
    assert_eq!(four.columns(41), 2, "39 inside: two of 19");
    assert_eq!(four.columns(40), 1, "38 inside: two of 18 are too narrow");
    let ten = CallStage::new(&look, tiles(&look, 10));
    assert_eq!(ten.columns(80), 3, "four of 18 too narrow, three of 25");
    assert_eq!(ten.columns(20), 1, "down to one");
}

#[test]
fn the_stage_is_as_tall_as_its_tiles_with_room_kept_for_the_bar() {
    let look = look(Scheme::Dark);
    let dark = CallStage::dark(&look);
    let bar = CallBar::new(&dark).microphone(false).leave(true);
    // 80 wide: 78 inside, two tiles of 38, each 11 rows.
    let bare = CallStage::new(&look, tiles(&look, 4));
    assert_eq!(bare.height(80), 1 + 2 * 11 + 1, "the pad above and below");
    let with_bar = CallStage::new(&look, tiles(&look, 4)).bar(&bar);
    assert_eq!(
        with_bar.height(80),
        1 + 2 * 11 + 1 + 3,
        "a blank row and the bar's three rows, the bar on the last row"
    );
    let compact = look.clone().with_density(Density::Compact);
    let dark = CallStage::dark(&compact);
    let bar = CallBar::new(&dark).leave(true);
    let stage = CallStage::new(&compact, tiles(&compact, 4)).bar(&bar);
    assert_eq!(
        stage.height(80),
        2 * 11 + 1 + 3,
        "no pad at compact; the bar's blank row kept"
    );
}

#[test]
fn the_bar_never_covers_a_name() {
    let look = look(Scheme::Light);
    let dark = CallStage::dark(&look);
    let bar = CallBar::new(&dark).microphone(false).leave(true);
    let stage = CallStage::new(&look, tiles(&look, 5)).bar(&bar);
    let area = Rect::new(0, 0, 120, stage.height(120));
    let state = CallBarState::default();
    let bar_area = stage.bar_area(area, &state).unwrap();
    let last = stage.tile_areas(area).iter().map(|r| r.bottom()).max().unwrap();
    assert!(
        last <= bar_area.y,
        "names end at {last}, the bar starts at {}",
        bar_area.y
    );
    assert_eq!(bar_area.x, 1, "a column in from the side");
    assert_eq!(bar_area.width, 118);
    assert_eq!(bar_area.bottom(), area.bottom(), "the bar on the stage's last row");
    assert_eq!(bar_area.y, last + 1, "one blank row under the last row of tiles");
    let mut buf = Buffer::empty(area);
    (&stage).render(area, &mut buf);
    let mut st = CallBarState::default();
    stage.render_bar(area, &mut buf, &mut st);
    let text = snapshot::text(&buf);
    for p in &PEOPLE[..5] {
        assert!(text.contains(p), "{p} is in sight: {text}");
    }
}

#[test]
fn everything_in_the_stage_wears_the_dark_scheme_in_either_scheme() {
    let night = look(Scheme::Dark);
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = look(scheme);
        let dark = CallStage::dark(&look);
        assert_eq!(dark.scheme(), Scheme::Dark);
        assert_eq!(dark.density(), look.density());
        // The tiles and the bar built with the page's look are drawn in the dark scheme.
        let bar = CallBar::new(&look).microphone(false).leave(true);
        let stage = CallStage::new(&look, tiles(&look, 1)).bar(&bar);
        assert_eq!(stage.look().scheme(), Scheme::Dark);
        let area = Rect::new(0, 0, 60, stage.height(60));
        let mut buf = Buffer::empty(area);
        (&stage).render(area, &mut buf);
        let mut st = CallBarState::default();
        stage.render_bar(area, &mut buf, &mut st);
        let key = "call-stage.base.rest.container";
        assert_eq!(buf[(0, 0)].bg, rgb(&night, key, "ground"));
        assert_eq!(buf[(59, 0)].fg, rgb(&night, key, "ink"));
        // One person takes the first of two columns; the second stays the stage's ground.
        assert_eq!(buf[(50, 3)].bg, rgb(&night, key, "ground"));
        assert_eq!(buf[(5, 3)].bg, rgb(&night, "call-tile.plain.rest.container", "ground"));
        // The bar's own ground is the dark scheme's.
        let r = stage.bar_area(area, &st).unwrap();
        let bar_ground = rgb(&night, "call-bar.base.rest.bar", "ground");
        let row: Vec<_> = (r.x..r.right()).map(|x| buf[(x, r.y + 1)].bg).collect();
        assert!(row.contains(&bar_ground), "{scheme:?}: {row:?}");
    }
}

#[test]
fn with_fill_the_tiles_scroll_under_the_bar_clipped_to_the_stage() {
    let look = look(Scheme::Dark);
    let dark = CallStage::dark(&look);
    let bar = CallBar::new(&dark).leave(true);
    let people = vec![
        CallTile::new(&look, "ada"),
        CallTile::new(&look, "grace").video(true),
        CallTile::new(&look, "linus"),
        CallTile::new(&look, "margaret"),
    ];
    let area = Rect::new(0, 0, 80, 16);
    let stage = CallStage::new(&look, people.clone()).bar(&bar).fill(true);
    let tall = stage.height(80);
    assert_eq!(stage.max_scroll(area), tall - 16);
    let scrolled = CallStage::new(&look, people).bar(&bar).fill(true).scroll(99);
    let shown = scrolled.tile_areas(area);
    assert_eq!(shown[0].y, 0, "the first row scrolled partly out of sight");
    assert!(shown[0].height < CallTile::height(38));
    assert_eq!(shown[3].bottom(), 16 - 4, "the last row ends over the bar's room");
    let mut buf = Buffer::empty(area);
    (&scrolled).render(area, &mut buf);
    let text = snapshot::text(&buf);
    assert!(text.contains("grace") && text.contains("margaret"), "{text}");
    // Partly scrolled, the app's picture in the video tile's cells stays.
    let part = CallStage::new(&look, scrolled.tiles().to_vec())
        .bar(&bar)
        .fill(true)
        .scroll(5);
    let pic = part.tile_areas(area)[1];
    assert_eq!(pic.y, 0);
    let mut buf = Buffer::empty(area);
    buf[(pic.x + 2, pic.y)].set_symbol("v");
    (&part).render(area, &mut buf);
    assert_eq!(buf[(pic.x + 2, pic.y)].symbol(), "v");
    assert!(snapshot::text(&buf).contains("grace"));
    // Without fill no scroll is kept.
    let plain = CallStage::new(&look, tiles(&look, 4)).scroll(5);
    assert_eq!(plain.max_scroll(area), 0);
}

#[test]
fn a_filled_stage_takes_focus_and_the_keys_scroll_it() {
    let look = look(Scheme::Light);
    let bar = CallBar::new(&look).leave(true);
    let area = Rect::new(0, 0, 80, 16);
    let plain = CallStage::new(&look, tiles(&look, 4)).bar(&bar);
    assert!(!plain.focusable());
    assert_eq!(
        plain.handle(area, KeyPress::new(Key::Down)),
        None,
        "no keys without fill"
    );
    let stage = CallStage::new(&look, tiles(&look, 4)).bar(&bar).fill(true);
    assert!(stage.focusable());
    let max = stage.max_scroll(area);
    assert!(max > 0);
    assert_eq!(stage.handle(area, KeyPress::new(Key::Down)), Some(1), "a line");
    assert_eq!(stage.handle(area, KeyPress::new(Key::Up)), Some(0));
    assert_eq!(stage.handle(area, KeyPress::new(Key::End)), Some(max));
    let view = 16 - 4 - 1;
    assert_eq!(
        stage.handle(area, KeyPress::new(Key::PageDown)),
        Some(view.min(max)),
        "a view's worth"
    );
    assert_eq!(stage.handle(area, KeyPress::new(Key::Char(' '))), Some(view.min(max)));
    let end = stage.clone().scroll(max);
    assert_eq!(end.handle(area, KeyPress::new(Key::Home)), Some(0));
    assert_eq!(
        end.handle(area, KeyPress::new(Key::PageUp)),
        Some(max.saturating_sub(view))
    );
    assert_eq!(end.handle(area, KeyPress::new(Key::Char('x'))), None);
    // Focused, its name is the tip and the inset ring round its edge; the bar stays on the last row.
    let focused = end.focused(true);
    assert_eq!(focused.tip().as_deref(), Some("People on the call"));
    let mut buf = Buffer::empty(area);
    (&focused).render(area, &mut buf);
    let mut st = CallBarState::default();
    focused.render_bar(area, &mut buf, &mut st);
    let night = CallStage::dark(&look);
    let ring = night.terminal(night.ring("call-stage.base.focus.container", "ring").unwrap());
    assert_eq!(buf[(0, 0)].fg, ring);
    assert_eq!(buf[(0, 0)].symbol(), "┌", "square corners");
    assert_eq!(buf[(79, 8)].fg, ring);
    assert_eq!(focused.bar_area(area, &st).unwrap().bottom(), 16);
}

#[test]
fn a_tile_rings_while_its_person_speaks_and_wears_their_color() {
    let look = look(Scheme::Dark);
    let quiet = CallTile::new(&look, "ada lovelace");
    let speaking = CallTile::new(&look, "ada lovelace").speaking(true).color(Kind::Violet);
    assert_eq!(speaking.words_said(), "ada lovelace, Speaking");
    let area = Rect::new(0, 0, 40, CallTile::height(40));
    let mut a = Buffer::empty(area);
    (&quiet).render(area, &mut a);
    let mut b = Buffer::empty(area);
    (&speaking).render(area, &mut b);
    let good = look.terminal(look.ring("call-tile.base.speaking.speaking", "ring").unwrap());
    assert_eq!(b[(0, 0)].fg, good);
    assert_eq!(b[(0, 5)].fg, good);
    assert_eq!(b[(39, area.height - 1)].fg, good);
    assert_ne!(a[(0, 0)].fg, good);
    // The name stands inside the ring.
    let text = snapshot::text(&b);
    let foot = text.lines().nth(area.height as usize - 2).unwrap();
    assert!(foot.contains("ada lovelace"), "{text}");
    // Their color is their initials' box and ink.
    let violet = look.terminal(look.color("kind-violet"));
    assert!(
        (0..area.width).any(|x| (0..area.height).any(|y| b[(x, y)].symbol() == "A" && b[(x, y)].fg == violet)),
        "{text}"
    );
}

#[test]
fn a_tile_stands_on_its_variant_ground_plain_without_a_color() {
    let look = look(Scheme::Dark);
    let area = Rect::new(0, 0, 40, CallTile::height(40));
    let mut plain = Buffer::empty(area);
    (&CallTile::new(&look, "ada")).render(area, &mut plain);
    assert_eq!(plain[(1, 1)].bg, rgb(&look, "call-tile.plain.rest.container", "ground"));
    for kind in Kind::ALL {
        let mut buf = Buffer::empty(area);
        (&CallTile::new(&look, "ada").color(kind)).render(area, &mut buf);
        let key = format!("call-tile.{}.rest.container", kind.key());
        assert_eq!(buf[(1, 1)].bg, rgb(&look, &key, "ground"), "{key}");
    }
}

#[test]
fn in_sixteen_colors_the_stage_stays_dark_in_a_light_terminal() {
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = look(scheme).with_depth(Depth::Ansi16);
        let stage = CallStage::new(&look, [CallTile::new(&look, "ada").color(Kind::Violet)]);
        let area = Rect::new(0, 0, 60, stage.height(60));
        let mut buf = Buffer::empty(area);
        (&stage).render(area, &mut buf);
        let initials = |buf: &Buffer| {
            let cells = (0..area.height).flat_map(|y| (0..area.width).map(move |x| (x, y)));
            cells
                .filter(|&p| buf[p].symbol() == "A")
                .map(|p| buf[p].clone())
                .next()
                .unwrap()
        };
        // The tile stands on the stage; its color is the initials' (violet is ansi-magenta).
        assert_eq!(buf[(5, 3)].bg, Color::Indexed(0), "{scheme:?}");
        assert_eq!(initials(&buf).fg, Color::Indexed(5), "{scheme:?}");
        look.finish(&mut buf);
        // terminal is ansi-black and terminal-foreground ansi-white.
        assert_eq!(buf[(0, 0)].bg, Color::Indexed(0), "{scheme:?}");
        assert_eq!(buf[(0, 0)].fg, Color::Indexed(7), "{scheme:?}");
        // An ink on ansi-black keeps its index through the legibility pass.
        let a = initials(&buf);
        assert_eq!((a.fg, a.bg), (Color::Indexed(5), Color::Indexed(0)), "{scheme:?}");
        assert!(!a.modifier.contains(Modifier::REVERSED), "{scheme:?}");
    }
}

#[test]
fn in_sixteen_colors_the_bar_stays_dark_inside_the_stage_in_a_light_terminal() {
    // colorDepth.ansi16.darkScheme: inside the stage a `default` paint takes terminal's index for
    // a ground and terminal-foreground's for an ink; `reverse` stays reverse video.
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = look(scheme).with_depth(Depth::Ansi16);
        assert!(!look.is_dark_part());
        assert!(CallStage::dark(&look).is_dark_part(), "{scheme:?}");
        let bar = CallBar::new(&look).microphone(false).leave(true);
        let stage = CallStage::new(&look, tiles(&look, 2)).bar(&bar);
        let area = Rect::new(0, 0, 80, stage.height(80));
        let mut buf = Buffer::empty(area);
        (&stage).render(area, &mut buf);
        let mut st = CallBarState::default();
        stage.render_bar(area, &mut buf, &mut st);
        look.finish(&mut buf);
        let bar_area = stage.bar_area(area, &st).unwrap();
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                let cell = &buf[(x, y)];
                let reversed = cell.modifier.contains(Modifier::REVERSED);
                // No cell is left to the terminal's own ground, which is light in a light terminal.
                assert!(
                    reversed || matches!(cell.bg, Color::Indexed(i) if i < 16),
                    "{scheme:?} ({x}, {y}) {:?} on {:?}",
                    cell.symbol(),
                    cell.bg
                );
                assert!(
                    !matches!(cell.fg, Color::Indexed(i) if i >= 16),
                    "{scheme:?} ({x}, {y}) {:?}",
                    cell.fg
                );
            }
        }
        // The bar's own ground (popover, the terminal's default outside the stage) is ansi-black.
        let mid = bar_area.y + bar_area.height / 2;
        assert_eq!(buf[(bar_area.x + 1, mid)].bg, Color::Indexed(0), "{scheme:?}");
    }
    // Outside a dark-scheme part the default stays the terminal's own.
    let page = look(Scheme::Light).with_depth(Depth::Ansi16);
    assert_eq!(page.terminal(page.color("popover")), Color::Reset);
    let dark = CallStage::dark(&page);
    let mut buf = Buffer::empty(Rect::new(0, 0, 1, 1));
    buf[(0, 0)]
        .set_bg(dark.terminal(dark.color("popover")))
        .set_fg(dark.terminal(dark.color("popover-foreground")));
    page.finish(&mut buf);
    assert_eq!((buf[(0, 0)].bg, buf[(0, 0)].fg), (Color::Indexed(0), Color::Indexed(7)));
}

#[test]
fn in_sixteen_colors_a_page_sharing_the_call_ground_keeps_the_terminal_own() {
    // Phosphor's dark page is its call ground: the page stays the terminal's own, the stage by name.
    let look = Look::new("phosphor", Scheme::Dark).unwrap().with_depth(Depth::Ansi16);
    assert_eq!(look.terminal(look.color("background")), Color::Reset);
    assert_eq!(look.token("terminal"), Color::Indexed(0));
    assert_eq!(look.token("terminal-foreground"), Color::Indexed(7));
}
