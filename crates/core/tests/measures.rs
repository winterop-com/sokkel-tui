//! Meter and rating: their rows, tones, stars, keys and presses.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use sokkel_tui::{
    Charset, Depth, Key, KeyPress, Look, Meter, MeterState, Optimum, Pointer, PointerKind, Rating, Scheme, snapshot,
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
fn a_meter_is_its_label_and_value_over_a_track() {
    let look = look();
    let buf = draw(30, 2, |f| {
        f.render_widget(Meter::new(&look, "harbor disk", 42.0), f.area())
    });
    assert!(row(&buf, 0).starts_with("harbor disk"));
    assert!(row(&buf, 0).ends_with("42%"));
    // 42 percent of 30 columns is 13 in the indicator's ground, the rest in the track's.
    let ind = look.fill("meter.base.rest.indicator", "ground");
    let track = look.fill("meter.base.rest.track", "ground");
    assert_eq!(buf[(12, 1)].fg, ind);
    assert_eq!(buf[(13, 1)].fg, track);
    assert_eq!(buf[(29, 1)].fg, track);
    assert_eq!(buf[(0, 1)].symbol(), look.glyphs().heavy_rule);
}

#[test]
fn bounds_give_the_meter_its_tone() {
    let look = look();
    let m = |v: f64| Meter::new(&look, "quota", v).bounds(Some(60.0), Some(85.0));
    assert_eq!(Meter::new(&look, "quota", 90.0).state(), MeterState::Rest);
    assert_eq!(m(40.0).state(), MeterState::Good);
    assert_eq!(m(70.0).state(), MeterState::Warning);
    assert_eq!(m(90.0).state(), MeterState::Critical);
    // With the high end good, a battery: low is critical.
    let b = |v: f64| m(v).optimum(Optimum::High);
    assert_eq!(b(30.0).state(), MeterState::Critical);
    assert_eq!(b(70.0).state(), MeterState::Warning);
    assert_eq!(b(95.0).state(), MeterState::Good);

    let buf = draw(30, 2, |f| f.render_widget(m(90.0), f.area()));
    assert_eq!(buf[(0, 1)].fg, look.fill("meter.base.critical.indicator", "ground"));
    assert_eq!(buf[(29, 0)].fg, look.fill("meter.base.critical.value", "ink"));
    // Critical's value is medium (450, contract 0.37.5): not bold in a cell.
    assert!(!buf[(29, 0)].modifier.contains(Modifier::BOLD));
    let buf = draw(30, 2, |f| f.render_widget(m(70.0), f.area()));
    assert_eq!(buf[(29, 0)].fg, look.fill("meter.base.warning.value", "ink"));
}

#[test]
fn a_meter_says_the_apps_value_and_cuts_its_label_first() {
    let look = look();
    let m = Meter::new(&look, "import-orders staging space", 42.0)
        .range(0.0, 64.0)
        .value_words("42 of 64 GB");
    assert_eq!(m.value_text(), "42 of 64 GB");
    let buf = draw(24, 2, |f| f.render_widget(m, f.area()));
    let top = row(&buf, 0);
    assert!(top.ends_with("42 of 64 GB"), "{top}");
    assert!(top.contains('…'), "{top}");
}

#[test]
fn without_color_the_track_past_the_value_is_a_light_rule() {
    let look = look().with_depth(Depth::None);
    let buf = draw(20, 2, |f| f.render_widget(Meter::new(&look, "disk", 50.0), f.area()));
    assert_eq!(buf[(0, 1)].symbol(), look.glyphs().heavy_rule);
    assert_eq!(buf[(19, 1)].symbol(), look.glyphs().rule);
}

#[test]
fn a_rating_shows_its_stars_a_column_apart() {
    let look = look();
    let r = Rating::new(&look, "nightly-export", 3.0);
    assert_eq!(r.width(), 9);
    let buf = draw(9, 1, |f| f.render_widget(r, f.area()));
    assert_eq!(row(&buf, 0), "★ ★ ★ ☆ ☆");
    assert_eq!(buf[(0, 0)].fg, look.fill("rating.base.rest.star", "ink"));
    assert_eq!(buf[(8, 0)].fg, look.token("muted-foreground"));
}

#[test]
fn a_shown_fraction_rounds_to_a_whole_star_and_keeps_its_figure_in_words() {
    let look = look();
    let r = Rating::new(&look, "sync-inventory", 3.6);
    assert_eq!(r.given(), 4);
    assert_eq!(r.rated(), "Rated 3.6 of 5");
    assert_eq!(Rating::new(&look, "x", 3.0).rated(), "Rated 3 of 5");
    assert_eq!(r.star_words(1), "1 of 5 stars", "the plural on the total");
    assert_eq!(r.star_words(3), "3 of 5 stars");
    assert_eq!(Rating::new(&look, "x", 1.0).max(1).star_words(1), "1 of 1 star");
}

#[test]
fn a_choice_moves_with_the_arrows_and_a_press_picks_or_clears() {
    let look = look();
    let key = |k| KeyPress::new(k);
    let r = Rating::new(&look, "rebuild-index", 2.0).choice(true).focused(true);
    assert_eq!(r.handle(key(Key::Right)), Some(3));
    assert_eq!(r.handle(key(Key::Left)), Some(1));
    assert_eq!(Rating::new(&look, "x", 5.0).choice(true).handle(key(Key::Right)), None);
    assert_eq!(Rating::new(&look, "x", 0.0).choice(true).handle(key(Key::Left)), None);
    // Shown, or turned off, it takes no keys.
    assert_eq!(Rating::new(&look, "x", 2.0).handle(key(Key::Right)), None);
    assert_eq!(
        Rating::new(&look, "x", 2.0)
            .choice(true)
            .disabled(true)
            .handle(key(Key::Right)),
        None
    );

    let area = Rect::new(4, 2, 9, 1);
    let press = |x| Pointer {
        kind: PointerKind::Press,
        at: Position::new(x, 2),
    };
    assert_eq!(r.pointer(area, press(8)), Some(3));
    // A gap goes with the star before it; the count given pressed again clears it.
    assert_eq!(r.pointer(area, press(7)), Some(0));
    assert_eq!(r.pointer(area, press(6)), Some(0));
    assert_eq!(r.pointer(area, press(3)), None);
}

#[test]
fn focus_rings_the_star_given_and_the_status_line_names_it() {
    let look = look();
    let r = Rating::new(&look, "send-digest", 2.0).choice(true).focused(true);
    assert_eq!(r.tip().as_deref(), Some("send-digest, 2 of 5 stars"));
    let buf = draw(11, 1, |f| f.render_widget(r, Rect::new(1, 0, 9, 1)));
    let g = look.glyphs();
    // Star 2 stands at column 3; the ring is in the gaps either side.
    assert_eq!(buf[(3, 0)].symbol(), g.star);
    assert_eq!(buf[(2, 0)].symbol(), g.ring_start);
    assert_eq!(buf[(4, 0)].symbol(), g.ring_end);
    // The focus outline every control draws, in ring (the contract's review dropped ring/50).
    let ring = look.ring("rating.base.focus.star", "outline").unwrap();
    assert_eq!(ring, look.color("ring"));
    assert_eq!(buf[(2, 0)].fg, look.terminal(ring));
    // With nothing given, focus stands on the first star.
    let none = Rating::new(&look, "x", 0.0).choice(true).focused(true);
    assert_eq!(none.tip().as_deref(), Some("x, 1 of 5 stars"));
}

#[test]
fn the_pointer_previews_the_stars_it_would_give() {
    let look = look();
    let r = Rating::new(&look, "x", 1.0).choice(true).hovered(Some(3));
    let buf = draw(9, 1, |f| f.render_widget(r, f.area()));
    assert_eq!(row(&buf, 0), "★ ★ ★ ☆ ☆");
    assert_eq!(buf[(0, 0)].fg, look.fill("rating.base.rest.star", "ink"));
    assert_eq!(buf[(2, 0)].fg, look.token("muted-foreground"));
}

#[test]
fn in_ascii_and_without_color_the_stars_still_read() {
    let look = look().with_charset(Charset::Ascii).with_depth(Depth::None);
    let r = Rating::new(&look, "x", 2.0).choice(true).focused(true);
    let buf = draw(9, 1, |f| f.render_widget(r, f.area()));
    assert_eq!(row(&buf, 0), "* * . . .");
    assert!(buf[(2, 0)].modifier.contains(Modifier::REVERSED));
}
