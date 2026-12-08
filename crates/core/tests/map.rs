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
    Pointer {
        kind: PointerKind::Press,
        at: Position::new(x, y),
    }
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
fn a_plain_zone_fills_its_flat_ground_and_a_toned_one_only_its_edge() {
    let look = look();
    let v = view();
    let zones = [Zone::new("harbor", square(HARBOR, 0.15))];
    let buf = draw(40, 20, |f| f.render_widget(&ZoneLayer::new(&look, v, &zones), f.area()));
    assert_eq!(buf[(20, 9)].bg, look.fill("zone-layer.base.rest.fill", "ground"));
    let toned = [Zone::new("juniper", square(HARBOR, 0.15)).tone(Affiliation::Hostile)];
    let sea = Color::Rgb(1, 2, 3);
    let buf = draw(40, 20, |f| {
        ground(f.buffer_mut(), sea);
        f.render_widget(&ZoneLayer::new(&look, v, &toned), f.area());
    });
    assert_eq!(buf[(20, 9)].bg, sea, "a toned fill has no flat color");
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
