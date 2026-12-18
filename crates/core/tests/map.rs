use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;
use sokkel_tui::map::{bearing_words, distance, distance_words, round_distance_words};
use sokkel_tui::{
    Affiliation, CompassEvent, Cone, Corner, CoverageLayer, Depth, Filter, FilterMenu, FilterStop, GoToEvent,
    GoToFocus, GoToState, Key, KeyPress, Link, LinkLayer, LonLat, Look, MapCompass, MapCoordinates, MapFollow, MapGoTo,
    MapPick, MapRuler, MapView, PlaybackEvent, PlaybackFocus, PlaybackState, PlaybackTimeline, Pointer, PointerKind,
    RosterEvent, RosterFocus, RosterLine, RosterState, RulerEvent, RulerState, Scheme, Sweep, Track, TrackCard,
    TrackCardEvent, TrackCardFocus, TrackEntry, TrackGlyph, TrackKind, TrackLayer, TrackRoster, Unit, Zone, ZoneFill,
    ZoneLayer, parse_position, snapshot,
};
use sokkel_tui::{Flow, MapTone, Rgba};

fn look() -> Look {
    Look::new("tidevann", Scheme::Light).unwrap()
}

fn draw(w: u16, h: u16, f: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(f).unwrap();
    term.backend().buffer().clone()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn press(x: u16, y: u16) -> Pointer {
    Pointer::new(PointerKind::Press, Position::new(x, y))
}

const HARBOR: LonLat = LonLat { lon: 10.4, lat: 59.9 };

fn view() -> MapView {
    MapView::new(Rect::new(0, 0, 40, 20), HARBOR, 9.0)
}

#[test]
fn a_view_turns_positions_into_cells_and_back() {
    let v = view();
    assert_eq!(
        v.cell(HARBOR),
        Some(Position::new(20, 10)),
        "the center is the middle cell"
    );
    let back = v.position(Position::new(20, 10)).unwrap();
    assert!((back.lon - HARBOR.lon).abs() < 0.03 && (back.lat - HARBOR.lat).abs() < 0.03);
    // East is to the right, north is up.
    let east = v.cell(LonLat::new(10.5, 59.9)).unwrap();
    let north = v.cell(LonLat::new(10.4, 59.95)).unwrap();
    assert!(east.x > 20 && east.y == 10);
    assert!(north.y < 10);
    assert_eq!(v.cell(LonLat::new(30.0, 59.9)), None, "off the map");
    // A row stands for twice a column's px.
    let p = v.meters_per_px();
    assert!((v.meters_per_column() - p * 8.4).abs() < 1e-6);
}

#[test]
fn fit_holds_the_box() {
    let area = Rect::new(0, 0, 60, 20);
    let (sw, ne) = (LonLat::new(9.6, 59.6), LonLat::new(11.2, 60.2));
    let v = MapView::fit(area, sw, ne);
    for p in [sw, ne] {
        let (x, y) = v.point(p);
        assert!(
            (-0.01..=60.01).contains(&x) && (-0.01..=20.01).contains(&y),
            "{p:?} at {x},{y}"
        );
    }
}

#[test]
fn a_corner_places_a_control_a_column_in() {
    let map = Rect::new(0, 0, 40, 20);
    assert_eq!(Corner::TopLeft.place(map, 5, 1, 0), Rect::new(1, 0, 5, 1));
    assert_eq!(Corner::TopRight.place(map, 3, 1, 1), Rect::new(36, 1, 3, 1));
    assert_eq!(Corner::BottomLeft.place(map, 5, 1, 0), Rect::new(1, 19, 5, 1));
}

#[test]
fn positions_are_read_as_latitude_longitude() {
    let p = parse_position("60.39, 5.32").unwrap();
    assert_eq!((p.lat, p.lon), (60.39, 5.32));
    let p = parse_position("-33.9 18.4").unwrap();
    assert_eq!((p.lat, p.lon), (-33.9, 18.4));
    let p = parse_position("60.39 S, 5.32 W").unwrap();
    assert_eq!((p.lat, p.lon), (-60.39, -5.32));
    let p = parse_position("60.39° N; 5.32° E").unwrap();
    assert_eq!((p.lat, p.lon), (60.39, 5.32));
    assert!(parse_position("91, 5").is_none());
    assert!(parse_position("harbor").is_none());
}

#[test]
fn measures_are_written_as_the_spec_samples() {
    assert_eq!(distance_words(57_700.0, Unit::Km), "57.7 km");
    assert_eq!(distance_words(420.4, Unit::Km), "420 m");
    assert_eq!(round_distance_words(20_000.0, Unit::Km), "20 km");
    assert_eq!(round_distance_words(2.5 * 1852.0, Unit::Nmi), "2.5 NM");
    assert_eq!(bearing_words(47.2), "047°");
    let d = distance(LonLat::new(0.0, 0.0), LonLat::new(1.0, 0.0));
    assert!((d - 111_195.0).abs() < 50.0);
}

#[test]
fn the_compass_points_north_and_resets() {
    let look = look();
    let c = MapCompass::new(&look, 90.0).focused(true);
    assert_eq!(c.needle(), "←", "a map turned east has north to the left");
    assert_eq!(c.label(), "Reset to north (bearing 090°)");
    assert_eq!(c.tip().as_deref(), Some("Reset to north (bearing 090°)"));
    assert_eq!(c.handle(KeyPress::new(Key::Enter)), Some(CompassEvent::ResetNorth));
    let buf = draw(5, 1, |f| f.render_widget(&c, Rect::new(1, 0, 3, 1)));
    assert_eq!(row(&buf, 0), "┃▏←▕┃");
    assert_eq!(buf[(2, 0)].fg, look.fill("map-compass.base.rest.needle", "ink"));
}

#[test]
fn the_coordinates_say_the_position_or_offscreen() {
    let look = look();
    let c = MapCoordinates::new(&look, view(), Some(LonLat::new(5.3221, 60.3913)));
    assert_eq!(c.position_words(), "60.3913° N, 5.3221° E");
    let off = MapCoordinates::new(&look, view(), None);
    assert_eq!(off.position_words(), "Offscreen");
    let (len, cols) = c.scale_bar();
    assert!((2..=11).contains(&cols));
    let first = len.to_string().chars().next().unwrap();
    assert!(matches!(first, '1' | '2' | '5'), "a round length: {len}");
    let w = c.width();
    let buf = draw(w, 1, |f| f.render_widget(&c, f.area()));
    assert!(row(&buf, 0).contains("60.3913° N"));
    assert!(row(&buf, 0).starts_with("▏└"));
}

#[test]
fn the_follow_banner_names_what_it_follows_and_lets_go() {
    let look = look();
    let f = MapFollow::new(&look, "Grace", HARBOR).zoom(12.0).focused(true);
    assert_eq!(f.following(), "Following Grace");
    let v = f.follow(view());
    assert_eq!(v.zoom(), 12.0);
    assert_eq!(f.tip().as_deref(), Some("Stop following"));
    assert!(f.handle(KeyPress::new(Key::Char(' '))).is_some());
    let area = Rect::new(0, 0, f.width(), 1);
    let r = f.release_area(area);
    assert!(f.pointer(area, press(r.x, r.y)).is_some());
}

#[test]
fn go_to_flies_or_marks_what_is_no_position() {
    let look = look();
    let g = MapGoTo::new(&look);
    let mut st = GoToState::new("harbor").focused(GoToFocus::Field);
    assert_eq!(g.handle(&mut st, KeyPress::new(Key::Enter)), GoToEvent::Invalid);
    assert!(st.invalid);
    assert_eq!(g.height(&st), 2);
    assert_eq!(g.tip(&st).as_deref(), Some("Write a position as latitude, longitude."));
    let buf = draw(27, 2, |f| f.render_stateful_widget(&g, f.area(), &mut st));
    assert!(row(&buf, 1).contains("Write a position"));
    assert_eq!(
        buf[(1, 0)].fg,
        look.fill("text-field.base.invalid+focus.control", "edge")
    );
    let mut st = GoToState::default().focused(GoToFocus::Field);
    for c in "60.39, 5.32".chars() {
        g.handle(&mut st, KeyPress::new(Key::Char(c)));
    }
    assert!(matches!(g.handle(&mut st, KeyPress::new(Key::Enter)), GoToEvent::Go(p) if p.lat == 60.39));
    assert_eq!(g.handle(&mut st, KeyPress::new(Key::Tab)), GoToEvent::Moved);
    assert_eq!(st.focus, GoToFocus::Go);
}

#[test]
fn the_ruler_measures_between_two_presses() {
    let look = look();
    let v = view();
    let ruler = MapRuler::new(&look, v);
    let mut st = RulerState::default();
    let b = ruler.button_area();
    assert_eq!(ruler.pointer(&mut st, press(b.x, b.y)), RulerEvent::On);
    assert_eq!(ruler.pointer(&mut st, press(5, 10)), RulerEvent::Started);
    let RulerEvent::Measured(m) = ruler.pointer(&mut st, press(30, 10)) else {
        panic!("a second press measures");
    };
    assert!((m.bearing - 90.0).abs() < 2.0, "due east: {}", m.bearing);
    assert!(ruler.measured(&m).contains(" km · 09"));
    let buf = draw(40, 20, |f| f.render_stateful_widget(&ruler, f.area(), &mut st));
    assert!(row(&buf, 9).contains(" km · "), "the chip on the row above the middle");
    assert_eq!(buf[(5, 10)].symbol(), "●");
    assert_eq!(ruler.handle(&mut st, KeyPress::new(Key::Escape)), RulerEvent::Cleared);
    assert_eq!(ruler.handle(&mut st, KeyPress::new(Key::Escape)), RulerEvent::Off);
}

/// A stand-in map: every cell on one ground.
fn ground(buf: &mut Buffer, c: Color) {
    let a = buf.area;
    buf.set_style(a, ratatui::style::Style::new().bg(c));
}

#[test]
fn a_track_is_its_glyph_in_its_color_keeping_the_ground() {
    let look = look();
    let v = view();
    let tracks = [Track::new("tv-1", HARBOR, Affiliation::Hostile, TrackKind::Vessel).label("Grace")];
    let layer = TrackLayer::new(&look, v, &tracks);
    let sea = Color::Rgb(1, 2, 3);
    let buf = draw(40, 20, |f| {
        ground(f.buffer_mut(), sea);
        f.render_widget(&layer, f.area());
    });
    let c = &buf[(20, 10)];
    assert_eq!(c.symbol(), "◆");
    assert_eq!(c.fg, look.token("track-hostile"));
    assert_eq!(c.bg, sea, "the app's ground stays");
    assert!(row(&buf, 10).contains("◆  Grace "), "the label two columns on, padded");
    assert_eq!(layer.hit(Position::new(20, 10)).as_deref(), Some("tv-1"));
    assert_eq!(layer.pointer(press(20, 10)), Some(MapPick::Selected("tv-1".into())));
}

#[test]
fn a_crowded_label_is_left_out_but_the_selected_never() {
    let look = look();
    let v = view();
    let east = v.position(Position::new(22, 10)).unwrap();
    let tracks = [
        Track::new("a", HARBOR, Affiliation::Friend, TrackKind::Vessel).label("Ada"),
        Track::new("b", east, Affiliation::Friend, TrackKind::Vessel).label("Linus"),
    ];
    let buf = draw(40, 20, |f| {
        f.render_widget(&TrackLayer::new(&look, v, &tracks), f.area())
    });
    assert!(
        row(&buf, 10).contains("Ada  ◆ ◆"),
        "Ada's label would cover Linus: it goes before"
    );
    // With a track on each side, it is left out.
    let west = v.position(Position::new(18, 10)).unwrap();
    let mut tracks = tracks.to_vec();
    tracks.push(Track::new("c", west, Affiliation::Friend, TrackKind::Vessel));
    let buf = draw(40, 20, |f| {
        f.render_widget(&TrackLayer::new(&look, v, &tracks), f.area())
    });
    assert!(!row(&buf, 10).contains("Ada"), "crowded on both sides");
    let buf = draw(40, 20, |f| {
        f.render_widget(&TrackLayer::new(&look, v, &tracks).selected(Some("a")), f.area())
    });
    assert!(row(&buf, 10).contains("Ada"));
}

#[test]
fn clusters_gather_near_tracks_into_their_count() {
    let look = look();
    let v = view();
    let near = v.position(Position::new(21, 10)).unwrap();
    let tracks = [
        Track::new("a", HARBOR, Affiliation::Friend, TrackKind::Vessel),
        Track::new("b", near, Affiliation::Hostile, TrackKind::Aircraft),
    ];
    let layer = TrackLayer::new(&look, v, &tracks).cluster(true);
    let cl = layer.clusters();
    assert_eq!(cl.len(), 1);
    assert!(cl[0].hostile);
    let buf = draw(40, 20, |f| f.render_widget(&layer, f.area()));
    assert!(row(&buf, 10).contains("▏2▕"));
}

fn square(c: LonLat, d: f64) -> Vec<LonLat> {
    vec![
        LonLat::new(c.lon - d, c.lat - d / 2.0),
        LonLat::new(c.lon + d, c.lat - d / 2.0),
        LonLat::new(c.lon + d, c.lat + d / 2.0),
        LonLat::new(c.lon - d, c.lat + d / 2.0),
    ]
}

#[test]
fn a_zone_lays_its_wash_in_its_flat_form_plain_or_toned() {
    let look = look();
    let v = view();
    let zones = [Zone::new("harbor", square(HARBOR, 0.15))];
    let buf = draw(40, 20, |f| f.render_widget(&ZoneLayer::new(&look, v, &zones), f.area()));
    assert_eq!(buf[(20, 9)].bg, look.fill("zone-layer.base.rest.fill", "ground"));
    let toned = [Zone::new("juniper", square(HARBOR, 0.15)).tone(Affiliation::Hostile)];
    let sea = Color::Rgb(1, 2, 3);
    let layer = ZoneLayer::new(&look, v, &toned);
    let buf = draw(40, 20, |f| {
        ground(f.buffer_mut(), sea);
        f.render_widget(&layer, f.area());
    });
    assert_eq!(
        buf[(20, 9)].bg,
        look.fill("zone-layer.hostile.rest.container", "ground"),
        "a toned zone's wash is its tone's variant"
    );
    for (st, layer) in [
        ("hover", layer.clone().hovered(Some("juniper"))),
        ("selected", layer.clone().selected(Some("juniper"))),
    ] {
        let buf = draw(40, 20, |f| f.render_widget(&layer, f.area()));
        assert_eq!(
            buf[(20, 9)].bg,
            look.fill(&format!("zone-layer.hostile.{st}.container"), "ground"),
            "{st}"
        );
    }
    // In sixteen colors no wash: the edge carries it.
    let sixteen = look.clone().with_depth(Depth::Ansi16);
    let buf = draw(40, 20, |f| {
        ground(f.buffer_mut(), sea);
        f.render_widget(&ZoneLayer::new(&sixteen, v, &toned), f.area());
    });
    assert_eq!(buf[(20, 9)].bg, sea);
    let buf = draw(40, 20, |f| {
        ground(f.buffer_mut(), sea);
        f.render_widget(&layer, f.area());
    });
    let edge = (0..40)
        .find(|&x| buf[(x, 10)].symbol() == "│")
        .expect("an edge down the side");
    assert_eq!(buf[(edge, 10)].fg, look.token("track-hostile"));
    // Hatched in any tone.
    let hatched = [Zone::new("j", square(HARBOR, 0.15))
        .tone(Affiliation::Hostile)
        .fill(ZoneFill::Hatched)];
    let buf = draw(40, 20, |f| {
        f.render_widget(&ZoneLayer::new(&look, v, &hatched), f.area())
    });
    assert!((15..25).any(|x| buf[(x, 9)].symbol() == "╱"));
    assert_eq!(
        ZoneLayer::new(&look, v, &zones).hit(Position::new(20, 10)).as_deref(),
        Some("harbor")
    );
}

#[test]
fn a_link_is_stepped_through_cells_with_its_measure() {
    let look = look();
    let v = view();
    let to = v.position(Position::new(34, 10)).unwrap();
    let from = v.position(Position::new(6, 10)).unwrap();
    let links = [Link::new("l", from, to).measure(true)];
    let layer = LinkLayer::new(&look, v, &links);
    let buf = draw(40, 20, |f| f.render_widget(&layer, f.area()));
    assert_eq!(buf[(10, 10)].symbol(), "─");
    assert_eq!(buf[(10, 10)].fg, look.fill("link-layer.base.rest.line", "ink"));
    assert!(row(&buf, 9).contains(" km · 09"));
    assert_eq!(layer.hit(Position::new(12, 10)).as_deref(), Some("l"));
    let buf = draw(40, 20, |f| f.render_widget(&layer.selected(Some("l")), f.area()));
    assert_eq!(buf[(10, 10)].symbol(), "━", "selected is heavier");
}

#[test]
fn coverage_draws_its_rings_and_a_still_beam() {
    let look = look();
    let v = view();
    let cones = [Cone::new("radar", HARBOR, 5_000.0)];
    let layer = CoverageLayer::new(&look, v, &cones, &[]).sweep(Sweep::Still);
    assert_eq!(layer.beam(&cones[0]), Some(108.0), "three tenths of the way round");
    let buf = draw(40, 20, |f| f.render_widget(&layer, f.area()));
    assert_eq!(buf[(20, 10)].bg, look.fill("coverage-layer.base.rest.cone", "ground"));
}

#[test]
fn a_toned_cone_is_one_wash_of_its_tones_variant_inside_its_edge() {
    let look = look();
    let v = view();
    for tone in [MapTone::Friend, MapTone::Primary] {
        let cones = [Cone::new("radar", HARBOR, 8_000.0).tone(tone)];
        let buf = draw(40, 20, |f| {
            f.render_widget(&CoverageLayer::new(&look, v, &cones, &[]), f.area())
        });
        let key = format!("coverage-layer.{}.rest.container", tone.key());
        assert_eq!(buf[(20, 10)].bg, look.fill(&key, "ground"), "{tone:?}");
        let edge = (0..20)
            .find(|&x| buf[(x, 10)].symbol() != " ")
            .expect("an edge on the west");
        assert_eq!(buf[(edge, 10)].fg, look.fill(&key, "edge"), "{tone:?}");
    }
}

#[test]
fn a_tone_in_a_color_the_app_gives_lays_no_wash() {
    let look = look();
    let v = view();
    let own = Rgba(0x12, 0x80, 0x40, 0xff);
    let sea = Color::Rgb(1, 2, 3);
    let zones = [Zone::new("harbor", square(HARBOR, 0.15)).tone(MapTone::Primary)];
    let layer = ZoneLayer::new(&look, v, &zones).colors([(MapTone::Primary, own)]);
    let buf = draw(40, 20, |f| {
        ground(f.buffer_mut(), sea);
        f.render_widget(&layer, f.area());
    });
    assert_eq!(buf[(20, 9)].bg, sea, "no resolved flat form, so no wash");
    let edge = (0..40).find(|&x| buf[(x, 10)].symbol() == "│").unwrap();
    assert_eq!(buf[(edge, 10)].fg, Color::Rgb(0x12, 0x80, 0x40));
    // In sixteen colors an app's color is the terminal's default.
    let sixteen = look.clone().with_depth(Depth::Ansi16);
    let buf = draw(40, 20, |f| {
        let l = ZoneLayer::new(&sixteen, v, &zones).colors([(MapTone::Primary, own)]);
        f.render_widget(&l, f.area());
    });
    assert_eq!(buf[(edge, 10)].fg, Color::Reset);
    // The primary tone without colors: the primary token and its variant's wash.
    let buf = draw(40, 20, |f| f.render_widget(&ZoneLayer::new(&look, v, &zones), f.area()));
    assert_eq!(buf[(edge, 10)].fg, look.token("primary"));
    assert_eq!(
        buf[(20, 9)].bg,
        look.fill("zone-layer.primary.rest.container", "ground")
    );
}

#[test]
fn a_group_is_selected_as_one_and_a_press_selects_it() {
    let look = look();
    let v = view();
    let to = v.position(Position::new(34, 3)).unwrap();
    let from = v.position(Position::new(26, 3)).unwrap();
    let zones = [Zone::new("harbor-yard", square(HARBOR, 0.1)).group("harbor")];
    let links = [Link::new("harbor-link", from, to).group("harbor")];
    let zl = ZoneLayer::new(&look, v, &zones);
    let ll = LinkLayer::new(&look, v, &links);
    assert_eq!(zl.pointer(press(20, 10)), Some(MapPick::Selected("harbor".into())));
    assert_eq!(ll.pointer(press(30, 3)), Some(MapPick::Selected("harbor".into())));
    let hover = Pointer::new(PointerKind::Move, Position::new(30, 3));
    assert_eq!(ll.pointer(hover), Some(MapPick::Hovered(Some("harbor-link".into()))));
    // The selection naming the thing draws both selected.
    let buf = draw(40, 20, |f| {
        f.render_widget(&zl.clone().selected(Some("harbor")), f.area());
        f.render_widget(&ll.clone().selected(Some("harbor")), f.area());
    });
    assert_eq!(buf[(30, 3)].symbol(), "━");
    assert_eq!(buf[(30, 3)].fg, look.fill("link-layer.base.selected.line", "ink"));
    let edge = (0..40).find(|&x| buf[(x, 10)].symbol() == "┃").expect("a heavy edge");
    assert_eq!(buf[(edge, 10)].fg, look.fill("zone-layer.base.selected.edge", "edge"));
}

#[test]
fn a_layer_is_drawn_whole_above_no_opacity_and_not_at_all_at_none() {
    let look = look();
    let v = view();
    let zones = [Zone::new("harbor", square(HARBOR, 0.15))];
    let half = draw(40, 20, |f| {
        f.render_widget(&ZoneLayer::new(&look, v, &zones).opacity(0.3), f.area())
    });
    let whole = draw(40, 20, |f| f.render_widget(&ZoneLayer::new(&look, v, &zones), f.area()));
    assert_eq!(half, whole);
    let none = draw(40, 20, |f| {
        f.render_widget(&ZoneLayer::new(&look, v, &zones).opacity(0.0), f.area())
    });
    assert_eq!(none, draw(40, 20, |_| {}));
    let to = v.position(Position::new(34, 10)).unwrap();
    let from = v.position(Position::new(6, 10)).unwrap();
    let links = [Link::new("l", from, to)];
    let cones = [Cone::new("radar", HARBOR, 5_000.0)];
    let none = draw(40, 20, |f| {
        f.render_widget(&LinkLayer::new(&look, v, &links).opacity(0.0), f.area());
        f.render_widget(&CoverageLayer::new(&look, v, &cones, &[]).opacity(0.0), f.area());
    });
    assert_eq!(none, draw(40, 20, |_| {}));
}

#[test]
fn a_links_flow_is_comets_of_two_heavy_cells_by_its_rate() {
    let look = look();
    let v = view();
    let to = v.position(Position::new(36, 10)).unwrap();
    let from = v.position(Position::new(4, 10)).unwrap();
    let quiet = Link::new("quiet", from, to).rate(0.0).tone(Affiliation::Friend);
    let busy = Link::new("busy", from, to).rate(1.0);
    let layer = |l: &[Link], flow: Flow| {
        let l = l.to_vec();
        let look = Look::new("tidevann", Scheme::Light).unwrap();
        draw(40, 20, move |f| {
            f.render_widget(&LinkLayer::new(&look, v, &l).flow(flow), f.area())
        })
    };
    let at = LinkLayer::new(&look, v, &[]).flow(Flow::At(0));
    assert_eq!(at.comets(&quiet).len(), 1);
    assert_eq!(at.comets(&busy).len(), 3);
    assert_eq!(at.comets(&Link::new("half", from, to)).len(), 2, "half unless given");
    // Off: the line alone. Running: runs of two heavy cells over it, in the link's tone.
    let off = layer(std::slice::from_ref(&quiet), Flow::Off);
    assert!(!row(&off, 10).contains('━'));
    let on = layer(std::slice::from_ref(&quiet), Flow::At(0));
    assert!(row(&on, 10).contains("━━"), "{}", row(&on, 10));
    let x = (0..40).find(|&x| on[(x, 10)].symbol() == "━").unwrap();
    assert_eq!(on[(x, 10)].fg, look.token("track-friend"));
    assert_eq!(row(&on, 10).matches('━').count(), 2);
    let busy_on = layer(std::slice::from_ref(&busy), Flow::At(0));
    assert_eq!(row(&busy_on, 10).matches('━').count(), 6);
    // It moves on the app's clock, from the start toward the end, and holds while still.
    let later = layer(std::slice::from_ref(&quiet), Flow::At(2000));
    let x2 = (0..40).find(|&x| later[(x, 10)].symbol() == "━").unwrap();
    assert_ne!(x, x2);
    assert_eq!(
        layer(std::slice::from_ref(&quiet), Flow::Still),
        layer(std::slice::from_ref(&quiet), Flow::At(1200))
    );
}

#[test]
fn the_glyph_and_the_card_name_a_track() {
    let look = look();
    let g = TrackGlyph::new(&look, TrackKind::Vessel)
        .affiliation(Affiliation::Hostile)
        .named();
    assert_eq!(g.name(), Some("Hostile vessel"));
    let turned = TrackGlyph::new(&look, TrackKind::Aircraft).heading(90.0);
    assert_eq!(turned.glyph(), "►");
    let e = TrackEntry::new("tv-1", "Grace", TrackKind::Vessel, Affiliation::Hostile)
        .code("TV-1")
        .updated("8 s ago", 0);
    let c = TrackCard::new(&look, &e)
        .selectable(true)
        .affiliation_menu_on(true)
        .focus(TrackCardFocus::Affiliation);
    assert_eq!(c.tip().as_deref(), Some("Affiliation: Hostile. Change"));
    let mut focus = TrackCardFocus::Card;
    assert_eq!(c.handle(&mut focus, KeyPress::new(Key::Enter)), TrackCardEvent::Select);
    assert_eq!(c.handle(&mut focus, KeyPress::new(Key::Tab)), TrackCardEvent::Moved);
    assert_eq!(
        c.handle(&mut focus, KeyPress::new(Key::Enter)),
        TrackCardEvent::OpenAffiliations
    );
    let buf = draw(40, 4, |f| f.render_widget(&c, f.area()));
    assert!(row(&buf, 1).contains("◆ Grace TV-1"));
    assert!(row(&buf, 1).trim_end().ends_with("8 s ago │"));
    assert!(row(&buf, 2).contains("● Hostile ▾"));
    assert_eq!(buf[(0, 1)].fg, look.fill("track-card.base.rest.container", "edge"));
}

#[test]
fn a_chip_keeps_its_word_in_sixteen_colors() {
    let look = look().with_depth(Depth::Ansi16);
    let e = TrackEntry::new("tv-1", "Linus", TrackKind::Vehicle, Affiliation::Neutral);
    let c = TrackCard::new(&look, &e).framed(false);
    let mut buf = draw(30, 2, |f| f.render_widget(&c, f.area()));
    look.finish(&mut buf);
    let word = &buf[(3, 1)];
    assert_eq!(word.symbol(), "N");
    assert!(
        word.modifier.contains(ratatui::style::Modifier::REVERSED)
            || word.bg != word.fg
            || word.bg == ratatui::style::Color::Reset,
        "the word never stands in its own ground's color (the plain ground is the terminal's own)"
    );
}

fn roster_entries() -> Vec<TrackEntry> {
    vec![
        TrackEntry::new("b", "Grace", TrackKind::Vessel, Affiliation::Friend).updated("1 s ago", 10),
        TrackEntry::new("a", "Ada", TrackKind::Sensor, Affiliation::Friend).updated("9 s ago", 2),
        TrackEntry::new("c", "Contact", TrackKind::Other, Affiliation::Hostile),
    ]
}

#[test]
fn the_roster_groups_sorts_folds_and_picks() {
    let look = look();
    let es = roster_entries();
    let r = TrackRoster::new(&look, &es);
    let mut st = RosterState::default();
    assert_eq!(
        r.lines(&st),
        vec![
            RosterLine::Head(Affiliation::Friend, 2),
            RosterLine::Track(1),
            RosterLine::Track(0),
            RosterLine::Head(Affiliation::Hostile, 1),
            RosterLine::Track(2),
        ]
    );
    st.sort = sokkel_tui::RosterSort::Freshest;
    assert_eq!(r.order(&st), vec![0, 1, 2], "the freshest first");
    st.focus = RosterFocus::List;
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Down)), RosterEvent::Moved);
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Down)), RosterEvent::Moved);
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Down)), RosterEvent::Moved);
    assert_eq!(
        r.handle(&mut st, KeyPress::new(Key::Enter)),
        RosterEvent::Select("c".into())
    );
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Char('/'))), RosterEvent::Moved);
    assert_eq!(st.focus, RosterFocus::Search);
    r.handle(&mut st, KeyPress::new(Key::Char('g')));
    assert_eq!(r.order(&st), vec![0]);
    let mut st = RosterState::default();
    st.folded.insert(Affiliation::Friend);
    r.reveal(&mut st, "a");
    assert!(
        !st.folded.contains(&Affiliation::Friend),
        "a pick from outside unfolds its group"
    );
    // A press on a head folds it.
    let buf = draw(50, 14, |f| f.render_stateful_widget(&r, f.area(), &mut st));
    assert!(row(&buf, 2).contains("Filter"), "the filter bar under the search");
    assert!(row(&buf, 4).contains("▾ ● Friend 2"));
    assert_eq!(
        r.pointer(&mut st, press(5, 4)),
        RosterEvent::Folded(Affiliation::Friend)
    );
    assert!(st.folded.contains(&Affiliation::Friend));
    let empty: Vec<TrackEntry> = Vec::new();
    let buf = draw(50, 8, |f| {
        f.render_stateful_widget(&TrackRoster::new(&look, &empty), f.area(), &mut RosterState::default())
    });
    assert!(snapshot::text(&buf).contains("No tracks."));
}

#[test]
fn the_roster_filters_on_affiliation_kind_and_state() {
    let look = look();
    let mut es = roster_entries();
    es[2] = es[2].clone().flag(sokkel_tui::TrackFlag::new("Closing"));
    let r = TrackRoster::new(&look, &es);
    let fields = r.filter_fields();
    let ids: Vec<&str> = fields.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(
        ids,
        ["affiliation", "kind", "state"],
        "the states only when a track has one"
    );
    let kinds: Vec<&str> = fields[1].options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        kinds,
        ["Vessel", "Sensor", "Other"],
        "only the kinds there are, in their order"
    );

    // Tab from the sort reaches the filter bar's add button, then the list.
    let mut st = RosterState::default();
    st.focus = RosterFocus::Sort;
    r.handle(&mut st, KeyPress::new(Key::Tab));
    assert_eq!(st.focus, RosterFocus::Filters);
    assert_eq!(st.filter.focus, Some(FilterStop::Add));
    assert_eq!(r.tip(&st).as_deref(), Some("Filter"));

    // Add, Kind, then Sensor ticked: only Ada is kept, the menu staying open.
    let buf = draw(60, 16, |f| f.render_stateful_widget(&r, f.area(), &mut st));
    assert!(row(&buf, 2).contains("Filter"));
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Enter)), RosterEvent::FilterMenu);
    assert_eq!(st.filter.open, Some(FilterMenu::Fields));
    r.handle(&mut st, KeyPress::new(Key::Down));
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Enter)), RosterEvent::Filtered);
    assert_eq!(st.filter.open, Some(FilterMenu::Editor(0)));
    let buf = draw(60, 16, |f| f.render_stateful_widget(&r, f.area(), &mut st));
    assert!(
        row(&buf, 2).contains("Kind ▾"),
        "a filter with nothing ticked is the field's control"
    );
    assert!(snapshot::text(&buf).contains("is none of"), "its editor open under it");
    r.handle(&mut st, KeyPress::new(Key::Down));
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Char(' '))), RosterEvent::Filtered);
    assert_eq!(r.order(&st), vec![1]);
    assert_eq!(
        st.filter.open,
        Some(FilterMenu::Editor(0)),
        "a check row keeps the menu open"
    );
    // The operator turned: every track but Ada.
    r.handle(&mut st, KeyPress::new(Key::Home));
    r.handle(&mut st, KeyPress::new(Key::Down));
    r.handle(&mut st, KeyPress::new(Key::Enter));
    assert_eq!(st.filter.filters[0], Filter::none_of("kind", ["sensor"]));
    assert_eq!(r.order(&st), vec![0, 2]);
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Escape)), RosterEvent::FilterMenu);
    assert_eq!(st.filter.focus, Some(FilterStop::Chip(0)));
    let buf = draw(60, 16, |f| f.render_stateful_widget(&r, f.area(), &mut st));
    assert!(row(&buf, 2).contains("Kind is not Sensor ×"), "{}", row(&buf, 2));
    assert_eq!(r.tip(&st).as_deref(), Some("Kind is not Sensor"));

    // An editor closed with nothing ticked takes its filter away.
    st.filter.focus = Some(FilterStop::Add);
    r.handle(&mut st, KeyPress::new(Key::Enter));
    r.handle(&mut st, KeyPress::new(Key::Enter));
    assert_eq!(st.filter.filters.len(), 2);
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Escape)), RosterEvent::Filtered);
    assert_eq!(st.filter.filters.len(), 1);

    // The state filter keeps the tracks in that state; more than two values are counted.
    st.filter.filters = vec![Filter::one_of("state", ["Closing"])];
    assert_eq!(r.order(&st), vec![2]);
    let bar = r.filter_bar();
    let three = Filter::one_of("affiliation", ["friend", "hostile", "pending"]);
    assert_eq!(
        bar.said(&three),
        Some(("is any of".to_string(), "Friend +2".to_string()))
    );

    // A press on the remove button takes the filter away; Clear all takes every one.
    let buf = draw(60, 16, |f| f.render_stateful_widget(&r, f.area(), &mut st));
    let x = row(&buf, 2).chars().position(|c| c == '×').unwrap() as u16;
    assert_eq!(r.pointer(&mut st, press(x, 2)), RosterEvent::Filtered);
    assert!(st.filter.filters.is_empty());
    assert_eq!(r.order(&st).len(), 3);
    st.filter.filters = vec![Filter::one_of("kind", ["vessel"]), Filter::one_of("state", ["Closing"])];
    st.focus = RosterFocus::Filters;
    st.filter.focus = Some(FilterStop::Clear);
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Enter)), RosterEvent::Filtered);
    assert!(st.filter.filters.is_empty());
    assert_eq!(st.filter.focus, Some(FilterStop::Add));
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::Tab)), RosterEvent::Moved);
    assert_eq!(st.focus, RosterFocus::List);
    assert_eq!(r.handle(&mut st, KeyPress::new(Key::BackTab)), RosterEvent::Moved);
    assert_eq!(
        st.filter.focus,
        Some(FilterStop::Add),
        "back from the list to the bar's last stop"
    );
}

#[test]
fn the_playhead_steps_returns_to_live_and_plays() {
    let look = look();
    let from = 0i64;
    let to = 6 * 3_600_000;
    let tl = PlaybackTimeline::new(&look, from, to);
    let mut st = PlaybackState::default().focused(PlaybackFocus::Playhead);
    assert!(st.is_live());
    assert_eq!(
        tl.handle(&mut st, KeyPress::new(Key::Left)),
        PlaybackEvent::ValueChange(Some(to - 60_000))
    );
    assert_eq!(tl.readout(&st), "Jan 1, 05:59:00");
    assert_eq!(
        tl.handle(&mut st, KeyPress::new(Key::Right)),
        PlaybackEvent::ValueChange(None),
        "at the live edge, live"
    );
    assert_eq!(
        tl.handle(&mut st, KeyPress::new(Key::Home)),
        PlaybackEvent::ValueChange(Some(0))
    );
    // Shift with an arrow is a tick's step; PageUp is ten steps, the spec's own, so the tick is
    // Shift with the arrow alone. Undrawn, the strip is taken as 100 columns: a tick is 30 minutes.
    assert_eq!(
        tl.handle(&mut st, KeyPress::shift(Key::Right)),
        PlaybackEvent::ValueChange(Some(1_800_000))
    );
    assert_eq!(
        tl.handle(&mut st, KeyPress::shift(Key::Down)),
        PlaybackEvent::ValueChange(Some(0))
    );
    assert_eq!(
        tl.handle(&mut st, KeyPress::new(Key::PageUp)),
        PlaybackEvent::ValueChange(Some(600_000))
    );
    tl.handle(&mut st, KeyPress::new(Key::Home));
    st.focus = PlaybackFocus::Play;
    assert_eq!(tl.handle(&mut st, KeyPress::new(Key::Enter)), PlaybackEvent::Play);
    // An hour of play at 60 times real time is a minute.
    assert_eq!(tl.advance(&mut st, 60_000), PlaybackEvent::ValueChange(Some(3_600_000)));
    st.value = Some(to - 1000);
    assert_eq!(tl.advance(&mut st, 1000), PlaybackEvent::ValueChange(None));
    assert!(!st.playing, "it stops at the live edge");
    st.focus = PlaybackFocus::Playhead;
    assert_eq!(tl.tip(&st).as_deref(), Some("Time shown: Live"));
    let buf = draw(60, 7, |f| f.render_stateful_widget(&tl, f.area(), &mut st));
    assert!(row(&buf, 1).contains("Live"));
    assert!(row(&buf, 5).contains("LIVE"));
    assert_eq!(buf.area.height, tl.height());
}

#[test]
fn the_live_dot_shows_on_an_outline_button_in_sixteen_colors() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = Look::new("tidevann", scheme).unwrap().with_depth(Depth::Ansi16);
        let to = 6 * 3_600_000;
        let tl = PlaybackTimeline::new(&look, 0, to);
        let mut st = PlaybackState::at(Some(to - 3_600_000));
        let mut buf = draw(60, 7, |f| f.render_stateful_widget(&tl, f.area(), &mut st));
        // The frame's legibility pass reads the dot on the button's ground.
        look.finish(&mut buf);
        let dot = (0..60)
            .map(|x| &buf[(x, 1)])
            .find(|c| c.symbol() == "●")
            .expect("the Live button's dot");
        assert_ne!(
            dot.fg, dot.bg,
            "{scheme:?}: the dot is not drawn in its own ground's color"
        );
    }
}

#[test]
fn affiliations_keep_their_colors_apart_in_sixteen_colors() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = Look::new("tidevann", scheme).unwrap().with_depth(Depth::Ansi16);
        let inks: Vec<Color> = Affiliation::ALL.iter().map(|a| look.terminal(a.color(&look))).collect();
        for (i, a) in inks.iter().enumerate() {
            assert!(matches!(a, Color::Indexed(_)), "{scheme:?}: an index, not the default");
            assert!(
                !inks[i + 1..].contains(a),
                "{scheme:?}: {:?} is its own color",
                Affiliation::ALL[i]
            );
        }
        // Friend, hostile, neutral, unknown, pending: blue, red, green, yellow, bright black.
        assert_eq!(
            inks,
            [4, 1, 2, 3, 8].map(Color::Indexed).to_vec(),
            "{scheme:?}: the role colors"
        );
        // Away from sixteen colors the track tokens stand.
        let full = Look::new("tidevann", scheme).unwrap();
        assert_eq!(Affiliation::Hostile.color(&full), full.color("track-hostile"));
    }
}

#[test]
fn ascii_writes_the_measures_and_positions_in_typed_marks() {
    let ascii = look().with_charset(sokkel_tui::Charset::Ascii);
    let links = [Link::new("l", HARBOR, LonLat::new(10.6, 60.0))];
    let measured = LinkLayer::new(&ascii, view(), &links).measured(&links[0]);
    assert!(measured.is_ascii(), "{measured}");
    assert!(measured.contains(" km - "), "{measured}");
    assert!(!measured.contains("deg"));
    let unicode = LinkLayer::new(&look(), view(), &links).measured(&links[0]);
    assert!(unicode.contains(" · ") && unicode.ends_with('°'), "{unicode}");
    assert_eq!(
        unicode.chars().count(),
        measured.chars().count() + 1,
        "a column less, never more"
    );
    let coords = MapCoordinates::new(&ascii, view(), Some(HARBOR));
    assert_eq!(coords.position_words(), "59.9000 N, 10.4000 E");
    let compass = MapCompass::new(&ascii, 47.0);
    assert!(compass.label().is_ascii(), "{}", compass.label());
    let ruler = MapRuler::new(&ascii, view());
    let mut st = RulerState::measuring(HARBOR, LonLat::new(10.6, 60.0));
    let m = ruler.measure(&st).unwrap();
    assert!(ruler.measured(&m).is_ascii());
    let buf = draw(40, 20, |f| f.render_stateful_widget(&ruler, f.area(), &mut st));
    assert!(snapshot::text(&buf).is_ascii(), "the whole ruler in ASCII");
    assert_eq!(sokkel_tui::map::map_words(&ascii, "60°23′29″ N"), "60 23'29\" N");
}

#[test]
fn a_later_layer_keeps_a_zone_name_whole() {
    let look = look();
    let v = view();
    let zones = [Zone::new(
        "harbor",
        [
            LonLat::new(10.3, 59.85),
            LonLat::new(10.5, 59.85),
            LonLat::new(10.5, 59.95),
            LonLat::new(10.3, 59.95),
        ],
    )
    .label("harbor")];
    // A link straight across the zone's middle, where its name stands.
    let links = [Link::new("across", LonLat::new(10.25, 59.9), LonLat::new(10.55, 59.9))];
    let buf = draw(40, 20, |f| {
        f.render_widget(&ZoneLayer::new(&look, v, &zones), f.area());
        f.render_widget(&LinkLayer::new(&look, v, &links), f.area());
    });
    let text = snapshot::text(&buf);
    assert!(text.contains(" harbor "), "the name and its pads stay:\n{text}");
    assert!(text.contains('─'), "the line is drawn up to it:\n{text}");
}

#[test]
fn a_track_label_moves_before_its_symbol_off_earlier_words() {
    let look = look();
    let v = view();
    let at = LonLat::new(10.4, 59.9);
    let c = v.cell(at).unwrap();
    let tracks = [Track::new("t", at, Affiliation::Friend, TrackKind::Vessel).label("Ada")];
    let buf = draw(40, 20, |f| {
        // Words an earlier layer drew just after the symbol.
        f.buffer_mut()
            .set_string(c.x + 2, c.y, "harbor", ratatui::style::Style::new());
        f.render_widget(&TrackLayer::new(&look, v, &tracks), f.area());
    });
    let line = row(&buf, c.y);
    assert!(line.contains("harbor"), "{line}");
    assert!(line.contains("Ada  ◆"), "the label stands before the symbol: {line}");
}

// The note, the layer toggle, the place search and the area tool (proposals c73 to c76).

use sokkel_tui::{
    AreaFocus, AreaHandle, AreaShape, Bounds, DrawnArea, MapArea, MapAreaEvent, MapAreaState, MapAreaWords,
    MapLayerToggle, MapNote, MapPlace, MapSearch, MapSearchAnswer, MapSearchEvent, MapSearchState, MapSearchWords,
};

fn drag(x: u16, y: u16) -> Pointer {
    Pointer::new(PointerKind::Drag, Position::new(x, y))
}

fn release(x: u16, y: u16) -> Pointer {
    Pointer::new(PointerKind::Release, Position::new(x, y))
}

#[test]
fn a_note_stands_in_its_corner_and_wraps_its_words() {
    let look = look();
    let map = Rect::new(0, 0, 40, 12);
    let note = MapNote::new(&look, "Press the map to set the start").icon("⌖");
    let a = note.area(map);
    assert_eq!((a.x, a.y), (1, 0), "the top left, a column in");
    assert_eq!(a.width, 1 + 2 + 30 + 1, "a column each side, the icon and a column");
    assert_eq!(a.height, 1);
    let buf = draw(40, 12, |f| f.render_widget(&note, a));
    assert_eq!(row(&buf, 0).trim_end(), " ▏⌖ Press the map to set the start▕");
    assert_eq!(
        buf[(1, 0)].fg,
        look.fill("map-note.base.rest.note", "ring"),
        "the ring as the edge"
    );
    assert_eq!(buf[(2, 0)].fg, look.fill("map-note.base.rest.icon", "ink"));
    assert_eq!(buf[(4, 0)].bg, look.fill("map-note.base.rest.note", "ground"));
    // Narrow, it wraps; in the bottom right it stands a column in from the side.
    let narrow = Rect::new(0, 0, 20, 12);
    let note = note.corner(Corner::BottomRight, 0);
    let a = note.area(narrow);
    assert_eq!(a.width, 18);
    assert_eq!(a.height, 3);
    assert_eq!((a.right(), a.bottom()), (19, 12));
    let buf = draw(20, 12, |f| f.render_widget(&note, a));
    assert!(row(&buf, 9).contains("Press the map"), "{}", row(&buf, 9));
    assert!(row(&buf, 11).starts_with(" ▏"), "the ring down every row");
}

#[test]
fn a_layer_toggle_shows_or_hides_its_layer() {
    let look = look();
    let map = Rect::new(0, 0, 40, 12);
    let shown = MapLayerToggle::new(&look, "Zones", "◇", true).corner(Corner::TopRight, 1);
    let a = shown.area(map);
    assert_eq!(a, Rect::new(36, 1, 3, 1));
    assert_eq!(shown.handle(KeyPress::new(Key::Enter)), None, "not focused");
    let focused = shown.clone().focused(true);
    assert_eq!(focused.handle(KeyPress::new(Key::Enter)), Some(false));
    assert_eq!(focused.handle(KeyPress::new(Key::Char(' '))), Some(false));
    assert_eq!(focused.tip().as_deref(), Some("Zones"));
    assert_eq!(shown.tip(), None);
    assert_eq!(shown.pointer(a, press(37, 1)), Some(false));
    let hidden = MapLayerToggle::new(&look, "Zones", "◇", false);
    assert_eq!(hidden.pointer(a, press(37, 1)), Some(true));
    // Pressed on the on paint, at rest on the rest paint.
    let buf = draw(40, 3, |f| {
        f.render_widget(&shown, Rect::new(1, 0, 3, 1));
        f.render_widget(&hidden, Rect::new(1, 2, 3, 1));
    });
    assert_eq!(row(&buf, 0).trim_end(), " ▏◇▕");
    assert_eq!(buf[(2, 0)].bg, look.fill("map-layer-toggle.base.on.button", "ground"));
    assert_eq!(buf[(2, 2)].bg, look.fill("map-layer-toggle.base.rest.button", "ground"));
    // Without color, pressed is its face in reverse video and focus the ring's typed glyphs.
    let bare = look
        .clone()
        .with_depth(Depth::None)
        .with_charset(sokkel_tui::Charset::Ascii);
    let both = MapLayerToggle::new(&bare, "Zones", "z", true).focused(true);
    let off = MapLayerToggle::new(&bare, "Zones", "z", false);
    let buf = draw(8, 2, |f| {
        f.render_widget(&both, Rect::new(1, 0, 3, 1));
        f.render_widget(&off, Rect::new(1, 1, 3, 1));
    });
    assert_eq!(row(&buf, 0).trim_end(), ">[z]<");
    assert!(buf[(2, 0)].modifier.contains(ratatui::style::Modifier::REVERSED));
    assert_eq!(row(&buf, 1).trim_end(), " [z]");
    assert!(!buf[(2, 1)].modifier.contains(ratatui::style::Modifier::REVERSED));
}

fn places() -> Vec<MapPlace> {
    vec![
        MapPlace::new("harbor", "Harbor quay")
            .detail("Tidevann")
            .meta("2 km")
            .position(HARBOR),
        MapPlace::new("juniper", "Juniper bay")
            .meta("31 km")
            .bounds(Bounds::new(10.8, 60.06, 11.1, 60.18)),
        MapPlace::new("larkspur", "Larkspur point").position(LonLat::new(9.85, 59.7)),
    ]
}

fn typed_search(s: &MapSearch, st: &mut MapSearchState, words: &str) {
    for c in words.chars() {
        s.handle(st, KeyPress::new(Key::Char(c)));
    }
}

#[test]
fn the_place_search_asks_once_typing_pauses_and_drops_an_older_answer() {
    let look = look();
    let s = MapSearch::new(&look);
    let mut st = MapSearchState::new().focused(true);
    typed_search(&s, &mut st, "h");
    assert_eq!(s.poll(&mut st, 0), None);
    assert_eq!(s.poll(&mut st, 200), None, "one character is under minQuery");
    let map = Rect::new(0, 0, 40, 12);
    assert_eq!(s.area(map, &st).height, 2, "too short says so");
    let buf = draw(40, 12, |f| f.render_stateful_widget(&s, s.area(map, &st), &mut st));
    assert!(row(&buf, 1).contains("Type 2 characters"), "{}", row(&buf, 1));
    typed_search(&s, &mut st, "ar");
    assert_eq!(s.poll(&mut st, 1_000), None, "the pause starts");
    assert_eq!(s.poll(&mut st, 1_100), None);
    assert_eq!(s.poll(&mut st, 1_150).as_deref(), Some("har"));
    assert_eq!(st.answer, MapSearchAnswer::Searching("har".into()));
    let buf = draw(40, 12, |f| f.render_stateful_widget(&s, s.area(map, &st), &mut st));
    assert!(row(&buf, 1).contains("Searching"));
    // An older query's answer is dropped.
    st.answer("ha", Some(Vec::new()));
    assert_eq!(st.answer, MapSearchAnswer::Searching("har".into()));
    st.answer("har", Some(places()));
    assert_eq!(st.places().len(), 3);
    assert!(st.open);
    assert_eq!(s.tip(&st).as_deref(), Some("Harbor quay, Tidevann"));
}

#[test]
fn the_place_search_lists_moves_chooses_and_flies() {
    let look = look();
    let s = MapSearch::new(&look);
    let mut st = MapSearchState::new().focused(true);
    typed_search(&s, &mut st, "bay");
    s.poll(&mut st, 0);
    s.poll(&mut st, 500);
    st.answer("bay", Some(places()));
    for (w, h) in [(120u16, 20u16), (80, 20)] {
        let map = Rect::new(0, 0, w, h);
        let a = s.area(map, &st);
        assert_eq!(a.width, 27, "224 px at most");
        assert_eq!(a.height, 1 + 1 + 2 + 1 + 1, "the field, the head, then the places");
        let buf = draw(w, h, |f| f.render_stateful_widget(&s, a, &mut st));
        assert!(row(&buf, 0).contains("⌕ bay"), "{}", row(&buf, 0));
        assert!(row(&buf, 0).contains('×'), "the clear once there is text");
        assert!(row(&buf, 1).contains("Places"));
        assert!(row(&buf, 2).starts_with(" ▌") && row(&buf, 2).contains("Harbor quay"));
        assert!(row(&buf, 2).contains("2 km"));
        assert!(row(&buf, 3).contains("Tidevann"), "the line under the title");
        assert_eq!(buf[(3, 2)].bg, look.token("accent"), "the highlighted place");
        assert_eq!(buf[(3, 4)].bg, look.fill("map-search.base.rest.container", "ground"));
        // The words typed are underlined in the title.
        let x = (0..w).find(|&x| buf[(x, 4)].symbol() == "b").unwrap();
        assert!(buf[(x, 4)].modifier.contains(ratatui::style::Modifier::UNDERLINED));
    }
    assert_eq!(s.handle(&mut st, KeyPress::new(Key::Down)), MapSearchEvent::Moved);
    assert_eq!(s.handle(&mut st, KeyPress::new(Key::Down)), MapSearchEvent::Moved);
    assert_eq!(s.handle(&mut st, KeyPress::new(Key::Up)), MapSearchEvent::Moved);
    assert_eq!(st.highlighted, 1);
    let MapSearchEvent::Chose(place) = s.handle(&mut st, KeyPress::new(Key::Enter)) else {
        panic!("Enter chooses the highlighted place");
    };
    assert_eq!(place.id, "juniper");
    assert_eq!(st.query(), "Juniper bay", "the field keeps the place's name");
    assert!(!st.open);
    // Bounds are framed, no deeper than the zoom; a position alone is flown to.
    let v = MapView::new(Rect::new(0, 0, 80, 24), HARBOR, 6.0);
    let framed = s.fly(v, &place).unwrap();
    assert!(framed.zoom() <= 12.0 && framed.zoom() > 6.0);
    let inside = |p: LonLat| framed.cell(p).is_some();
    assert!(inside(LonLat::new(10.8, 60.06)) && inside(LonLat::new(11.1, 60.18)));
    let flown = s.fly(v, &places()[0]).unwrap();
    assert_eq!((flown.center(), flown.zoom()), (HARBOR, 12.0));
    let close = MapView::new(Rect::new(0, 0, 80, 24), HARBOR, 14.0);
    assert_eq!(s.fly(close, &places()[0]).unwrap().zoom(), 14.0, "in closer already");
    // Escape closes, then clears, then is the app's.
    assert_eq!(s.handle(&mut st, KeyPress::new(Key::Down)), MapSearchEvent::Opened);
    assert_eq!(s.handle(&mut st, KeyPress::new(Key::Escape)), MapSearchEvent::Closed);
    assert_eq!(s.handle(&mut st, KeyPress::new(Key::Escape)), MapSearchEvent::Cleared);
    assert_eq!(st.query(), "");
    assert_eq!(s.handle(&mut st, KeyPress::new(Key::Escape)), MapSearchEvent::Escape);
}

#[test]
fn the_place_search_says_nothing_matches_and_retries_a_failed_search() {
    let look = look();
    let s = MapSearch::new(&look);
    let mut st = MapSearchState::new().focused(true);
    typed_search(&s, &mut st, "zz");
    s.poll(&mut st, 0);
    assert_eq!(s.poll(&mut st, 150).as_deref(), Some("zz"));
    st.answer("zz", Some(Vec::new()));
    let map = Rect::new(0, 0, 40, 10);
    let buf = draw(40, 10, |f| f.render_stateful_widget(&s, s.area(map, &st), &mut st));
    assert!(row(&buf, 1).contains("Nothing matches “zz”."), "{}", row(&buf, 1));
    st.answer = MapSearchAnswer::Searching("zz".into());
    st.answer("zz", None);
    let buf = draw(40, 10, |f| f.render_stateful_widget(&s, s.area(map, &st), &mut st));
    assert!(
        row(&buf, 1).contains("did not") && row(&buf, 1).contains("Retry"),
        "{}",
        row(&buf, 1)
    );
    assert_eq!(
        s.handle(&mut st, KeyPress::new(Key::Enter)),
        MapSearchEvent::Ask("zz".into())
    );
    let w = MapSearchWords::default();
    assert_eq!(w.by_id("mapSearch.places"), Some("Places"));
    assert_eq!(w.by_id("search.retry"), Some("Retry"));
}

fn area_view() -> MapView {
    MapView::new(Rect::new(0, 0, 60, 24), HARBOR, 10.0)
}

#[test]
fn the_area_tool_draws_in_the_middle_and_moves_its_handles() {
    let look = look();
    let tool = MapArea::new(&look, area_view());
    let mut st = MapAreaState::new().focused(AreaFocus::Button);
    assert_eq!(tool.tip(&st).as_deref(), Some("Draw an area"));
    assert_eq!(
        tool.handle(&mut st, KeyPress::new(Key::Enter)),
        MapAreaEvent::ActiveChange(true)
    );
    assert!(st.drawing);
    assert_eq!(
        tool.handle(&mut st, KeyPress::new(Key::Escape)),
        MapAreaEvent::ActiveChange(false)
    );
    tool.handle(&mut st, KeyPress::new(Key::Enter));
    st.focus = AreaFocus::Map;
    let MapAreaEvent::AreaChange(Some(area)) = tool.handle(&mut st, KeyPress::new(Key::Enter)) else {
        panic!("Enter on the map draws an area");
    };
    assert!(!st.drawing, "drawing an area ends drawing");
    assert_eq!(area.shape, AreaShape::Box);
    assert_eq!(area.positions.len(), 5);
    // Half the shorter side across: 24 rows of 16.8 px, a quarter each way from the middle.
    let v = area_view();
    let nw = v.cell(LonLat::new(area.bounds.west, area.bounds.north)).unwrap();
    let se = v.cell(LonLat::new(area.bounds.east, area.bounds.south)).unwrap();
    assert_eq!((nw.x, nw.y), (30, 12));
    assert!(se.y - nw.y == 6 || se.y - nw.y == 5, "{se:?}");
    // The stops: the button, then the corners and the middle.
    let stops = tool.stops(&st);
    assert_eq!(stops.len(), 6);
    assert_eq!(stops[1], AreaFocus::Handle(AreaHandle::Northwest));
    st.focus = AreaFocus::Button;
    tool.handle(&mut st, KeyPress::new(Key::Tab));
    tool.handle(&mut st, KeyPress::new(Key::Tab));
    assert_eq!(st.focus, AreaFocus::Handle(AreaHandle::Northeast));
    assert_eq!(tool.tip(&st).as_deref(), Some("Northeast corner"));
    // A cell an arrow; the larger step three columns, by Shift or by Home and End.
    let before = tool.handle_cells(&st);
    let ne = |cells: &[(AreaHandle, Position)]| cells.iter().find(|(h, _)| *h == AreaHandle::Northeast).unwrap().1;
    let at = ne(&before);
    assert!(matches!(
        tool.handle(&mut st, KeyPress::new(Key::Right)),
        MapAreaEvent::AreaChange(Some(_))
    ));
    assert_eq!(ne(&tool.handle_cells(&st)).x, at.x + 1);
    tool.handle(&mut st, KeyPress::shift(Key::Right));
    assert_eq!(ne(&tool.handle_cells(&st)).x, at.x + 4);
    tool.handle(&mut st, KeyPress::new(Key::End));
    assert_eq!(ne(&tool.handle_cells(&st)).x, at.x + 7);
    tool.handle(&mut st, KeyPress::new(Key::PageUp));
    assert_eq!(ne(&tool.handle_cells(&st)).y, at.y - 2);
    // The middle moves it whole.
    st.focus = AreaFocus::Handle(AreaHandle::Move);
    let w = st.area.as_ref().unwrap().bounds;
    tool.handle(&mut st, KeyPress::new(Key::Down));
    let moved = st.area.as_ref().unwrap().bounds;
    assert!(moved.north < w.north && moved.south < w.south);
    assert!(((moved.east - moved.west) - (w.east - w.west)).abs() < 1e-9);
    // Delete clears it.
    assert_eq!(
        tool.handle(&mut st, KeyPress::new(Key::Delete)),
        MapAreaEvent::AreaChange(None)
    );
    assert!(st.area.is_none());
    assert_eq!(st.focus, AreaFocus::Button);
    assert_eq!(MapAreaWords::default().by_id("mapArea.radius"), Some("Radius"));
}

#[test]
fn a_corner_dragged_past_its_opposite_turns_the_box_over() {
    let a = DrawnArea::boxed(LonLat::new(10.0, 59.0), LonLat::new(11.0, 60.0));
    let turned = a.moved(AreaHandle::Northwest, LonLat::new(11.5, 58.5));
    assert_eq!(turned.bounds, Bounds::new(11.0, 58.5, 11.5, 59.0));
    let c = DrawnArea::circle(HARBOR, 5_000.0);
    assert_eq!(c.positions.len(), 65);
    let edge = c.handles()[1].1;
    assert!((sokkel_tui::map::distance(HARBOR, edge) - 5_000.0).abs() < 1.0);
    let wider = c.moved(AreaHandle::Radius, sokkel_tui::map::destination(HARBOR, 90.0, 8_000.0));
    assert!((wider.radius.unwrap() - 8_000.0).abs() < 1.0);
}

#[test]
fn the_area_tool_draws_by_a_drag_and_adjusts_by_a_handle() {
    let look = look();
    let tool = MapArea::new(&look, area_view()).shape(AreaShape::Circle);
    let mut st = MapAreaState::new();
    let b = tool.button_area();
    assert_eq!(
        tool.pointer(&mut st, press(b.x + 1, b.y)),
        MapAreaEvent::ActiveChange(true)
    );
    assert_eq!(tool.pointer(&mut st, press(30, 12)), MapAreaEvent::Moved);
    assert_eq!(
        tool.pointer(&mut st, drag(30, 12)),
        MapAreaEvent::Ignored,
        "still in the cell pressed"
    );
    assert_eq!(tool.pointer(&mut st, drag(36, 12)), MapAreaEvent::Drafted);
    assert!(st.shown().is_some() && st.area.is_none());
    let MapAreaEvent::AreaChange(Some(circle)) = tool.pointer(&mut st, release(36, 12)) else {
        panic!("letting go draws the area");
    };
    assert_eq!(circle.shape, AreaShape::Circle);
    assert!(!st.drawing);
    // The edge's handle, due east, dragged further out.
    let cells = tool.handle_cells(&st);
    assert_eq!(cells.len(), 2);
    let (h, at) = cells[1];
    assert_eq!(h, AreaHandle::Radius);
    assert_eq!(tool.pointer(&mut st, press(at.x, at.y)), MapAreaEvent::Moved);
    assert_eq!(st.focus, AreaFocus::Handle(AreaHandle::Radius));
    tool.pointer(&mut st, drag(at.x + 4, at.y));
    let MapAreaEvent::AreaChange(Some(wider)) = tool.pointer(&mut st, release(at.x + 4, at.y)) else {
        panic!("letting go of a handle hands the area out");
    };
    assert!(wider.radius.unwrap() > circle.radius.unwrap());
}

#[test]
fn the_area_is_a_heavy_edge_with_its_handles_and_no_wash_in_sixteen_colors() {
    for depth in [Depth::TrueColor, Depth::Ansi16] {
        let look = look().with_depth(depth);
        let tool = MapArea::new(&look, area_view());
        let mut st = MapAreaState::new().with_area(DrawnArea::boxed(
            area_view().position(Position::new(10, 5)).unwrap(),
            area_view().position(Position::new(30, 15)).unwrap(),
        ));
        st.focus = AreaFocus::Handle(AreaHandle::Southeast);
        let mut buf = draw(60, 24, |f| f.render_stateful_widget(&tool, f.area(), &mut st));
        look.finish(&mut buf);
        assert_eq!(buf[(10, 5)].symbol(), "■", "a corner's handle");
        assert_eq!(buf[(20, 5)].symbol(), "━");
        assert_eq!(buf[(10, 10)].symbol(), "┃");
        assert_eq!(buf[(20, 10)].symbol(), "●", "the middle's handle");
        assert_eq!(buf[(31, 15)].symbol(), "┃", "focus the ring beside the handle");
        assert!(row(&buf, 0).trim_end().ends_with("▏⬚▕"), "the button in the corner");
        let inside = buf[(15, 8)].bg;
        if depth == Depth::Ansi16 {
            assert_eq!(inside, Color::Reset, "no wash over the map in sixteen colors");
        } else {
            assert_eq!(inside, look.fill("map-area.base.rest.area", "ground"));
        }
    }
    let ascii = look().with_charset(sokkel_tui::Charset::Ascii).with_depth(Depth::None);
    let tool = MapArea::new(&ascii, area_view()).shape(AreaShape::Circle);
    let mut st = MapAreaState::new()
        .with_area(DrawnArea::circle(HARBOR, 4_000.0))
        .focused(AreaFocus::Handle(AreaHandle::Move));
    st.drawing = false;
    let buf = draw(60, 24, |f| f.render_stateful_widget(&tool, f.area(), &mut st));
    let text = snapshot::text(&buf);
    assert!(text.is_ascii(), "{text}");
    let c = area_view().cell(HARBOR).unwrap();
    assert_eq!(buf[(c.x, c.y)].symbol(), "*");
    assert!(buf[(c.x, c.y)].modifier.contains(ratatui::style::Modifier::REVERSED));
    assert!(row(&buf, 0).trim_end().ends_with("[o]"));
}

// Motion between reports (proposal c104), as sokkel-ui's track layer moves its tracks.

use sokkel_tui::TrackMotion;
use sokkel_tui::map_layers::{COAST_MS, GLIDE_MS};

fn near(a: LonLat, b: LonLat) -> bool {
    distance(a, b) < 0.5
}

#[test]
fn a_moving_track_coasts_on_its_heading_for_a_minute_then_stops() {
    let at = LonLat::new(10.4, 59.9);
    // Due east at 10 m/s.
    let tracks = [Track::new("v", at, Affiliation::Friend, TrackKind::Vessel)
        .heading(90.0)
        .speed(10.0)];
    let mut motion = TrackMotion::new();
    motion.report(&tracks, 1_000);
    assert!(near(motion.tracks(1_000)[0].position, at), "where it was reported");
    let later = motion.tracks(11_000)[0].position;
    assert!((distance(at, later) - 100.0).abs() < 0.5, "100 m in ten seconds");
    assert!(later.lon > at.lon && (later.lat - at.lat).abs() < 1e-4, "eastward");
    assert!(!motion.resting(11_000));
    let end = motion.tracks(1_000 + COAST_MS)[0].position;
    assert!(
        near(motion.tracks(1_000 + COAST_MS * 2)[0].position, end),
        "it stops after the coast"
    );
    assert!(motion.resting(1_000 + COAST_MS));
    // Once it has gone past its report, the trail runs on through where the report put it.
    let drawn = &motion.tracks(11_000)[0];
    assert_eq!(drawn.trail.last(), Some(&at));
    // Reduced, it stands where it was reported.
    let mut still = TrackMotion::new().reduced_motion(true);
    still.report(&tracks, 0);
    assert!(near(still.tracks(30_000)[0].position, at));
    assert!(still.resting(0));
}

#[test]
fn a_new_report_is_settled_onto_without_going_back() {
    let at = LonLat::new(10.4, 59.9);
    let first = [Track::new("v", at, Affiliation::Friend, TrackKind::Vessel)
        .heading(0.0)
        .speed(10.0)];
    let mut motion = TrackMotion::new();
    motion.report(&first, 0);
    // Ten seconds on it is drawn 100 m north; a report puts it 50 m north: it is drawn ahead, and
    // waits there for its course to reach it rather than move back.
    let drawn = motion.tracks(10_000)[0].position;
    let behind = map_dest(at, 0.0, 50.0);
    let second = [Track::new("v", behind, Affiliation::Friend, TrackKind::Vessel)
        .heading(0.0)
        .speed(10.0)];
    motion.report(&second, 10_000);
    assert!(near(motion.tracks(10_000)[0].position, drawn), "no jump at the report");
    let a = motion.tracks(10_300)[0].position;
    assert!(a.lat >= drawn.lat - 1e-9, "never back");
    // Settled, it is on the new course: 50 m on from its report after five seconds.
    let settled = motion.tracks(10_000 + 5_000)[0].position;
    assert!((distance(behind, settled) - 50.0).abs() < 0.5);
}

#[test]
fn a_track_without_speed_glides_to_its_new_report() {
    let a = LonLat::new(10.4, 59.9);
    let b = LonLat::new(10.41, 59.9);
    let mut motion = TrackMotion::new();
    motion.report(&[Track::new("s", a, Affiliation::Neutral, TrackKind::Sensor)], 0);
    motion.report(&[Track::new("s", b, Affiliation::Neutral, TrackKind::Sensor)], 1_000);
    assert!(near(motion.tracks(1_000)[0].position, a), "from where it was drawn");
    let mid = motion.tracks(1_000 + GLIDE_MS / 2)[0].position;
    let gone = distance(a, mid) / distance(a, b);
    assert!(
        (gone - 0.75).abs() < 0.01,
        "easing out: three quarters at half the glide, {gone}"
    );
    assert!(near(motion.tracks(1_000 + GLIDE_MS)[0].position, b));
    assert!(motion.resting(1_000 + GLIDE_MS));
    assert!(!motion.resting(1_000 + GLIDE_MS / 2));
    // A glide of 0 moves it at once; a gone track leaves.
    let mut at_once = TrackMotion::new().glide(0);
    at_once.report(&[Track::new("s", a, Affiliation::Neutral, TrackKind::Sensor)], 0);
    at_once.report(&[Track::new("s", b, Affiliation::Neutral, TrackKind::Sensor)], 1_000);
    assert!(near(at_once.tracks(1_000)[0].position, b));
    at_once.report(&[], 2_000);
    assert!(at_once.tracks(2_000).is_empty());
}

#[test]
fn a_coasting_track_steps_a_cell_at_a_time_on_the_layer() {
    let look = look();
    let v = view();
    let at = LonLat::new(10.4, 59.9);
    let c = v.cell(at).unwrap();
    // Fast enough to cross cells in seconds at this view.
    let tracks = [Track::new("a", at, Affiliation::Hostile, TrackKind::Aircraft)
        .heading(90.0)
        .speed(400.0)];
    let mut motion = TrackMotion::new();
    motion.report(&tracks, 0);
    let mut seen = Vec::new();
    for t in (0..=20_000).step_by(2_000) {
        let drawn = motion.tracks(t);
        let buf = draw(40, 20, |f| {
            f.render_widget(&TrackLayer::new(&look, v, &drawn), f.area())
        });
        let x = (0..40).find(|&x| buf[(x, c.y)].symbol() == "►");
        seen.push(x);
    }
    assert_eq!(seen[0], Some(c.x));
    let xs: Vec<u16> = seen.iter().flatten().copied().collect();
    assert!(xs.windows(2).all(|w| w[1] >= w[0]), "it only goes on: {xs:?}");
    assert!(xs.last() > xs.first(), "it moved: {xs:?}");
}

fn map_dest(p: LonLat, bearing: f64, meters: f64) -> LonLat {
    sokkel_tui::map::destination(p, bearing, meters)
}

#[test]
fn the_drawing_button_is_reverse_video_in_sixteen_colors() {
    // `drawing` is among the states colorDepth.ansi16.reverse lists, as the ruler's `on` is.
    for scheme in [Scheme::Dark, Scheme::Light] {
        let look = Look::new("tidevann", scheme).unwrap().with_depth(Depth::Ansi16);
        let tool = MapArea::new(&look, area_view());
        let mut st = MapAreaState::new();
        st.drawing = true;
        let mut buf = draw(60, 24, |f| f.render_stateful_widget(&tool, f.area(), &mut st));
        look.finish(&mut buf);
        let face = (0..60)
            .find(|&x| buf[(x, 0)].symbol() == "⬚")
            .expect("the button's face");
        assert!(
            buf[(face, 0)].modifier.contains(ratatui::style::Modifier::REVERSED),
            "drawing is reverse video"
        );
        st.drawing = false;
        let mut buf = draw(60, 24, |f| f.render_stateful_widget(&tool, f.area(), &mut st));
        look.finish(&mut buf);
        assert!(
            !buf[(face, 0)].modifier.contains(ratatui::style::Modifier::REVERSED),
            "at rest"
        );
    }
}
