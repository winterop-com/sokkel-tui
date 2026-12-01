use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;
use sokkel_tui::{CallBar, CallBarState, CallStage, CallTile, Density, Look, Scheme, snapshot};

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
        1 + 2 * 11 + 3 + 1,
        "the bar's three rows and its inset"
    );
    let compact = look.clone().with_density(Density::Compact);
    let dark = CallStage::dark(&compact);
    let bar = CallBar::new(&dark).leave(true);
    let stage = CallStage::new(&compact, tiles(&compact, 4)).bar(&bar);
    assert_eq!(stage.height(80), 2 * 11 + 3, "no blank rows at compact");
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
    assert_eq!(bar_area.bottom(), area.bottom() - 1, "a row off the foot at regular");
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
fn the_stage_wears_the_calls_ground_and_the_bar_the_dark_scheme_in_either_scheme() {
    for scheme in [Scheme::Light, Scheme::Dark] {
        let look = look(scheme);
        let dark = CallStage::dark(&look);
        assert_eq!(dark.scheme(), Scheme::Dark);
        assert_eq!(dark.density(), look.density());
        let stage = CallStage::new(&look, tiles(&look, 1));
        let area = Rect::new(0, 0, 60, stage.height(60));
        let mut buf = Buffer::empty(area);
        (&stage).render(area, &mut buf);
        let key = "call-stage.base.rest.container";
        assert_eq!(buf[(0, 0)].bg, rgb(&look, key, "ground"));
        assert_eq!(buf[(59, 0)].fg, rgb(&look, key, "ink"));
        // One person takes the first of two columns; the second stays the stage's ground.
        assert_eq!(buf[(50, 3)].bg, rgb(&look, key, "ground"));
        assert_eq!(buf[(5, 3)].bg, rgb(&look, "call-tile.base.rest.container", "ground"));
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
