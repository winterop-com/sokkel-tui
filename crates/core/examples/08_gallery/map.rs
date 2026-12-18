//! The map sheet: the layers over a plain stand-in for the app's map (sokkel-tui draws no map),
//! motion between reports, the map's controls in their corners and alone, the note, the layer toggles, the place search
//! and the area tool, the track glyph, the track card and the roster, and the playback timeline.

use ratatui::{Frame, layout::Rect, style::Style, widgets::Clear};
use sokkel_tui::{
    Affiliation, Cone, Corner, CoverageLayer, Dash, Filter, FilterStop, Flow, GoToFocus, GoToState, Key, KeyPress,
    Link, LinkLayer, LonLat, Look, MapCompass, MapCoordinates, MapFollow, MapGoTo, MapRuler, MapTone, MapView,
    PlaybackFocus, PlaybackState, PlaybackTimeline, RangeRings, RosterFocus, RosterState, RulerState, StatusTone,
    Sweep, TextRole, Track, TrackCard, TrackCardFocus, TrackEntry, TrackFlag, TrackGlyph, TrackKind, TrackLayer,
    TrackMotion, TrackRoster, Zone, ZoneFill, ZoneLayer,
};
use sokkel_tui::{
    AreaFocus, AreaHandle, AreaShape, Bounds, DrawnArea, MapArea, MapAreaState, MapLayerToggle, MapNote, MapPlace,
    MapSearch, MapSearchState,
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

/// Tidevann's fictional waters: harbor in the middle, juniper to the north east, larkspur to the
/// south west.
const HARBOR: LonLat = LonLat { lon: 10.40, lat: 59.90 };
const JUNIPER: LonLat = LonLat { lon: 10.95, lat: 60.12 };
const LARKSPUR: LonLat = LonLat { lon: 9.85, lat: 59.70 };

fn at(dlon: f64, dlat: f64) -> LonLat {
    LonLat::new(HARBOR.lon + dlon, HARBOR.lat + dlat)
}

/// The app's map, as a plain stand-in: the sea on `card`, the land on `muted` west of a wavy
/// shore, and a faint dot every few cells.
fn stand_in(f: &mut Frame, look: &Look, r: Rect) {
    let buf = f.buffer_mut();
    let sea = Style::new().bg(look.token("card"));
    let land = Style::new().bg(look.token("muted"));
    let dot = look.glyphs().dot;
    for y in r.y..r.bottom() {
        let k = (y - r.y) as f64;
        let shore = r.x as f64 + r.width as f64 * (0.22 + 0.06 * (k / 2.3).sin() + 0.02 * (k / 0.9).cos());
        for x in r.x..r.right() {
            let cell = &mut buf[(x, y)];
            cell.set_symbol(" ");
            cell.set_style(if (x as f64) < shore { land } else { sea });
            if (x - r.x) % 6 == 3 && (y - r.y) % 3 == 1 {
                cell.set_symbol(dot).set_fg(look.token("border"));
            }
        }
    }
}

fn tracks() -> Vec<Track> {
    vec![
        Track::new("tv-101", at(0.18, 0.06), Affiliation::Friend, TrackKind::Vessel)
            .heading(40.0)
            .speed(6.0)
            .label("Grace")
            .trail([at(0.32, -0.03), at(0.27, 0.0), at(0.22, 0.03)]),
        Track::new("tv-102", at(0.55, 0.14), Affiliation::Hostile, TrackKind::Aircraft)
            .heading(250.0)
            .speed(120.0)
            .label("Unknown jet")
            .trail([at(0.85, 0.2), at(0.7, 0.17)]),
        Track::new("tv-103", at(-0.25, -0.12), Affiliation::Neutral, TrackKind::Vehicle)
            .heading(90.0)
            .speed(12.0)
            .label("Linus"),
        Track::new("tv-104", at(0.3, -0.1), Affiliation::Unknown, TrackKind::Other)
            .heading(180.0)
            .label("Contact 4"),
        Track::new("tv-105", at(0.72, -0.02), Affiliation::Pending, TrackKind::Satellite).label("Margaret"),
        Track::new("tv-106", at(-0.05, 0.1), Affiliation::Friend, TrackKind::Sensor).label("Ada"),
    ]
}

fn zones() -> Vec<Zone> {
    vec![
        Zone::new(
            "harbor",
            [at(-0.12, -0.05), at(0.1, -0.06), at(0.12, 0.04), at(-0.1, 0.05)],
        )
        .label("harbor"),
        Zone::new(
            "juniper",
            [
                LonLat::new(JUNIPER.lon - 0.15, JUNIPER.lat - 0.06),
                LonLat::new(JUNIPER.lon + 0.2, JUNIPER.lat - 0.04),
                LonLat::new(JUNIPER.lon + 0.15, JUNIPER.lat + 0.07),
                LonLat::new(JUNIPER.lon - 0.12, JUNIPER.lat + 0.06),
            ],
        )
        .tone(Affiliation::Hostile)
        .fill(ZoneFill::Hatched)
        .edge(Dash::Dashed)
        .label("juniper"),
        Zone::new(
            "larkspur",
            [
                LonLat::new(LARKSPUR.lon - 0.12, LARKSPUR.lat - 0.05),
                LonLat::new(LARKSPUR.lon + 0.14, LARKSPUR.lat - 0.04),
                LonLat::new(LARKSPUR.lon + 0.1, LARKSPUR.lat + 0.06),
                LonLat::new(LARKSPUR.lon - 0.1, LARKSPUR.lat + 0.05),
            ],
        )
        .tone(Affiliation::Friend)
        .label("larkspur"),
    ]
}

fn links() -> Vec<Link> {
    vec![
        Link::new("harbor-juniper", at(0.12, 0.02), JUNIPER)
            .tone(Affiliation::Friend)
            .measure(true),
        Link::new("larkspur-harbor", LARKSPUR, at(-0.12, -0.04)).dashed(true),
    ]
}

/// The map with every layer and its controls in their corners. The rows it took.
fn map(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Map layers and controls");
    y += 1;
    note(
        f,
        look,
        x,
        y,
        "over a stand-in for the app's map: zones, coverage, links, tracks, a ruler",
    );
    y += 2;
    let h = 22u16;
    let r = Rect::new(x, y, w, h).intersection(f.area());
    stand_in(f, look, r);
    let view = MapView::fit(r, LonLat::new(9.6, 59.6), LonLat::new(11.25, 60.22));
    let zones = zones();
    let zone_layer = ZoneLayer::new(look, view, &zones).selected(Some("harbor"));
    f.render_widget(&zone_layer, r);
    let cones = [
        Cone::new("radar-harbor", at(-0.05, 0.1), 10_000.0),
        Cone::new("radar-juniper", JUNIPER, 22_000.0)
            .sector(220.0, 80.0)
            .tone(Affiliation::Friend),
    ];
    let rings = [RangeRings::new("larkspur-rings", LARKSPUR, [8_000.0, 16_000.0]).label_bearing(200.0)];
    let coverage = CoverageLayer::new(look, view, &cones, &rings).sweep(Sweep::Still);
    f.render_widget(&coverage, r);
    let links = links();
    let link_layer = LinkLayer::new(look, view, &links).hovered(Some("larkspur-harbor"));
    f.render_widget(&link_layer, r);
    let tracks = tracks();
    let track_layer = TrackLayer::new(look, view, &tracks)
        .selected(Some("tv-102"))
        .hovered(Some("tv-103"));
    f.render_widget(&track_layer, r);
    let mut ruler = RulerState::measuring(at(0.3, -0.1), LARKSPUR);
    let ruler_part = MapRuler::new(look, view).corner(Corner::TopRight, 1);
    f.render_stateful_widget(&ruler_part, r, &mut ruler);
    let compass = MapCompass::new(look, 47.0);
    let ca = compass.area(r, 0);
    f.render_widget(&compass, ca);
    let follow = MapFollow::new(look, "Grace", at(0.18, 0.06));
    let fa = follow.area(r);
    f.render_widget(&follow, fa);
    let coords = MapCoordinates::new(
        look,
        view,
        view.position(ratatui::layout::Position::new(x + w / 2, y + 5)),
    );
    let co = coords.area(r);
    f.render_widget(&coords, co);
    y += h + 1;
    if let Some(m) = ruler_part.measure(&ruler) {
        note(f, look, x, y, &format!("the ruler: {}", ruler_part.measured(&m)));
    }
    y += 2;
    y - y0
}

/// The layers' tones and the links' flow (proposal c115): each tone's wash in its flat form, the
/// primary tone, a tone in a color the app gives, a group selected as one, and comets along the
/// links at a moment of the app's clock. The rows it took.
fn washes(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Tones, groups and flow");
    y += 1;
    note(
        f,
        look,
        x,
        y,
        "harbor (primary) and its link one group, selected; juniper in the app's color",
    );
    y += 2;
    let h = 14u16;
    let r = Rect::new(x, y, w, h).intersection(f.area());
    stand_in(f, look, r);
    let view = MapView::fit(r, LonLat::new(9.6, 59.6), LonLat::new(11.25, 60.22));
    // Places by the share of the map's width and its rows, so the sheet reads at any width.
    let p = |sx: f64, row: u16| {
        let at = ratatui::layout::Position::new(r.x + (r.width as f64 * sx) as u16, r.y + row);
        view.position(at).unwrap_or(HARBOR)
    };
    let quad = |x0: f64, x1: f64, y0: u16, y1: u16| [p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)];
    let zones = [
        Zone::new("harbor-area", quad(0.42, 0.6, 5, 9))
            .tone(MapTone::Primary)
            .group("harbor")
            .label("harbor"),
        Zone::new("larkspur", quad(0.08, 0.26, 8, 12))
            .tone(Affiliation::Friend)
            .label("larkspur"),
        Zone::new("juniper", quad(0.76, 0.94, 1, 5))
            .tone(Affiliation::Neutral)
            .label("juniper"),
    ];
    // The app's own color for neutral: a token it reads, standing in for a color of its own.
    let own = [(MapTone::Neutral, look.color("chart-4"))];
    let selected = Some("harbor");
    f.render_widget(&ZoneLayer::new(look, view, &zones).colors(own).selected(selected), r);
    let range = crate_distance(p(0.12, 3), p(0.3, 3));
    let cones = [Cone::new("radar-west", p(0.12, 3), range)
        .sector(90.0, 70.0)
        .tone(Affiliation::Hostile)];
    f.render_widget(&CoverageLayer::new(look, view, &cones, &[]), r);
    let links = [
        Link::new("harbor-juniper", p(0.6, 6), p(0.76, 4))
            .tone(MapTone::Primary)
            .group("harbor")
            .rate(0.2),
        Link::new("larkspur-harbor", p(0.26, 10), p(0.42, 8))
            .tone(Affiliation::Friend)
            .rate(0.9),
    ];
    f.render_widget(
        &LinkLayer::new(look, view, &links)
            .flow(Flow::At(2_600))
            .selected(selected),
        r,
    );
    y += h + 1;
    note(
        f,
        look,
        x,
        y,
        "the flow 2.6 s in: one comet on a quiet link, three on a busy one",
    );
    y += 2;
    y - y0
}

/// The meters between two positions along the great circle.
fn crate_distance(a: LonLat, b: LonLat) -> f64 {
    sokkel_tui::map::distance(a, b)
}

/// Motion between reports (proposal c104): a vessel coasting on its heading after its report and
/// a sensor gliding to a new one, as the app's clock finds them. The rows it took.
fn motion(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Track motion");
    y += 1;
    note(f, look, x, y, "between reports, by the app's clock: a cell a step");
    y += 2;
    let h = 6u16;
    let r = Rect::new(x, y, w, h).intersection(f.area());
    stand_in(f, look, r);
    let view = MapView::fit(r, LonLat::new(10.1, 59.86), LonLat::new(10.7, 59.94));
    let start = LonLat::new(10.3, 59.895);
    let reported = [
        Track::new("tv-201", start, Affiliation::Friend, TrackKind::Vessel)
            .heading(80.0)
            .speed(60.0)
            .label("Grace")
            .trail([LonLat::new(10.2, 59.89), LonLat::new(10.25, 59.893)]),
        Track::new(
            "tv-202",
            LonLat::new(10.55, 59.875),
            Affiliation::Neutral,
            TrackKind::Sensor,
        )
        .label("Ada"),
    ];
    let mut motion = TrackMotion::new();
    motion.report(&reported, 0);
    // A new report for the sensor at 40 s, drawn 150 ms into its glide.
    let mut next = reported.clone();
    next[1].position = LonLat::new(10.62, 59.875);
    motion.report(&next, 40_000);
    let drawn = motion.tracks(40_150);
    f.render_widget(&TrackLayer::new(look, view, &drawn), r);
    y += h + 1;
    note(
        f,
        look,
        x,
        y,
        "Grace coasting 40 s past its report; Ada gliding to a new one",
    );
    y += 2;
    y - y0
}

/// The note, the layer toggles, the place search and the area tool over a map, then the toggle
/// and the area's button in their states. The rows it took.
fn tools(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Map note, layer toggle, place search and area");
    y += 1;
    note(
        f,
        look,
        x,
        y,
        "the search open on its places, two toggles, a box drawn with a handle focused",
    );
    y += 2;
    let h = 16u16;
    let r = Rect::new(x, y, w, h).intersection(f.area());
    stand_in(f, look, r);
    let view = MapView::fit(r, LonLat::new(9.9, 59.75), LonLat::new(10.9, 60.05));
    let zones = zones();
    f.render_widget(&ZoneLayer::new(look, view, &zones), r);
    // The area: a box round harbor, its south east corner focused.
    let tool = MapArea::new(look, view).corner(Corner::TopRight, 2);
    let mut area = MapAreaState::new()
        .with_area(DrawnArea::boxed(at(-0.16, -0.07), at(0.2, 0.06)))
        .focused(AreaFocus::Handle(AreaHandle::Southeast));
    f.render_stateful_widget(&tool, r, &mut area);
    // Two layer toggles under the map's own buttons: zones shown, tracks hidden.
    let zones_toggle =
        MapLayerToggle::new(look, "Zones", look.glyphs().swatch_hollow, true).corner(Corner::TopRight, 0);
    let tracks_toggle = MapLayerToggle::new(look, "Tracks", look.glyphs().vessel, false).corner(Corner::TopRight, 1);
    f.render_widget(&zones_toggle, zones_toggle.area(r));
    f.render_widget(&tracks_toggle, tracks_toggle.area(r));
    // The note at the bottom left.
    let map_note = MapNote::new(look, "Drag a handle, or press it and use the arrows")
        .icon(look.glyphs().crosshair)
        .corner(Corner::BottomLeft, 0);
    f.render_widget(&map_note, map_note.area(r));
    // The search, open on what the app found for "ha".
    let search = MapSearch::new(look);
    let mut st = MapSearchState::new().focused(true);
    for c in "ha".chars() {
        search.handle(&mut st, sokkel_tui::KeyPress::new(Key::Char(c)));
    }
    search.poll(&mut st, 0);
    search.poll(&mut st, 1_000);
    st.answer(
        "ha",
        Some(vec![
            MapPlace::new("harbor", "Harbor quay")
                .icon(look.glyphs().vessel)
                .detail("Tidevann")
                .meta("2 km")
                .position(HARBOR),
            MapPlace::new("hamna", "Hamna inlet")
                .meta("14 km")
                .bounds(Bounds::new(10.1, 59.8, 10.3, 59.9)),
        ]),
    );
    search.handle(&mut st, sokkel_tui::KeyPress::new(Key::Down));
    let sa = search.area(r, &st);
    f.render_stateful_widget(&search, sa, &mut st);
    y += h;
    if let Some(tip) = search.tip(&st) {
        note(f, look, x, y, &format!("the search says: {tip}"));
    }
    y += 2;

    // The toggle and the area's button in their states.
    let states: [(&str, MapLayerToggle); 3] = [
        (
            "hidden",
            MapLayerToggle::new(look, "Zones", look.glyphs().swatch_hollow, false),
        ),
        (
            "shown",
            MapLayerToggle::new(look, "Zones", look.glyphs().swatch_hollow, true),
        ),
        (
            "shown, focus",
            MapLayerToggle::new(look, "Zones", look.glyphs().swatch_hollow, true).focused(true),
        ),
    ];
    let mut cx = x + 1;
    for (what, t) in &states {
        f.render_widget(t, Rect::new(cx, y, 3, 1));
        note(f, look, cx + 5, y, what);
        cx += 7 + what.len() as u16;
    }
    y += 2;
    let small = MapView::new(Rect::new(x, y, 7, 1), HARBOR, 10.0);
    let circle = MapArea::new(look, small)
        .shape(AreaShape::Circle)
        .corner(Corner::TopLeft, 0);
    let mut drawing = MapAreaState::new().focused(AreaFocus::Button);
    drawing.drawing = true;
    let bx = Rect::new(x, y, 7, 1);
    f.render_stateful_widget(&circle, bx, &mut drawing);
    note(f, look, x + 7, y, "a circle's button, drawing, focus");
    y += 1;
    if let Some(tip) = circle.tip(&drawing) {
        note(f, look, x + 1, y, &format!("focus says: {tip}"));
    }
    y += 2;
    y - y0
}

/// The controls alone, in their states. The rows it took.
fn controls(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Map controls");
    y += 2;
    // The compass: north, turned, focused, under the pointer.
    let rows: [(&str, MapCompass); 4] = [
        ("north", MapCompass::new(look, 0.0)),
        ("turned 047", MapCompass::new(look, 47.0)),
        ("focus", MapCompass::new(look, 300.0).focused(true)),
        ("hover", MapCompass::new(look, 135.0).hovered(true)),
    ];
    let mut cx = x + 1;
    for (what, c) in &rows {
        f.render_widget(c, Rect::new(cx, y, 3, 1));
        note(f, look, cx + 4, y, what);
        cx += 6 + what.len() as u16;
    }
    y += 1;
    if let Some(tip) = rows[2].1.tip() {
        note(f, look, x + 1, y, &format!("focus says: {tip}"));
    }
    y += 2;

    // The go-to card: empty, written in and focused, not a position.
    let go = MapGoTo::new(look);
    let gw = go.width(w).min(w / 2);
    let mut empty = GoToState::default();
    f.render_stateful_widget(&go, Rect::new(x, y, gw, 1), &mut empty);
    note(f, look, x + gw + 2, y, "empty");
    y += 2;
    let mut typed = GoToState::new("60.39 N, 5.32 E").focused(GoToFocus::Field);
    f.render_stateful_widget(&go, Rect::new(x, y, gw, 1), &mut typed);
    if let Some(p) = typed.cursor_position() {
        f.set_cursor_position(p);
    }
    note(f, look, x + gw + 2, y, "focus, a position");
    y += 2;
    let mut wrong = GoToState::new("harbor").focused(GoToFocus::Field);
    go.handle(&mut wrong, KeyPress::new(Key::Enter));
    let gh = go.height(&wrong);
    f.render_stateful_widget(&go, Rect::new(x, y, gw, gh), &mut wrong);
    note(f, look, x + gw + 2, y, "Enter on no position");
    y += gh + 1;

    // The follow banner, its release focused.
    let follow = MapFollow::new(look, "Margaret", HARBOR).focused(true);
    let fw = follow.width();
    f.render_widget(&follow, Rect::new(x + 1, y, fw, 1));
    note(f, look, x + fw + 3, y, &follow.tip().unwrap_or_default());
    y += 2;
    y - y0
}

/// Every kind in every affiliation, and turned. The rows it took.
fn glyphs(f: &mut Frame, look: &Look, x: u16, y0: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Track glyph");
    y += 2;
    for a in Affiliation::ALL {
        let mut gx = x;
        for k in TrackKind::ALL {
            let g = TrackGlyph::new(look, k).affiliation(a);
            f.render_widget(&g, Rect::new(gx, y, 1, 1));
            gx += 2;
        }
        note(f, look, gx + 1, y, a.key());
        y += 1;
    }
    let mut gx = x;
    for h in [0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
        let g = TrackGlyph::new(look, TrackKind::Aircraft).heading(h);
        f.render_widget(&g, Rect::new(gx, y, 1, 1));
        gx += 2;
    }
    note(f, look, gx + 1, y, "aircraft turned, no affiliation");
    y += 2;
    y - y0
}

fn entries() -> Vec<TrackEntry> {
    vec![
        TrackEntry::new("tv-101", "Grace", TrackKind::Vessel, Affiliation::Friend)
            .code("TV-101")
            .heading(40.0)
            .flag(TrackFlag::toned("On patrol", StatusTone::Good))
            .detail("12 kn, 040°")
            .updated("8 s ago", 1_000),
        TrackEntry::new("tv-102", "Unknown jet", TrackKind::Aircraft, Affiliation::Hostile)
            .code("TV-102")
            .heading(250.0)
            .flag(TrackFlag::toned("Closing", StatusTone::Critical))
            .flag(TrackFlag::new("Low"))
            .detail("430 kn, 250°")
            .updated("2 s ago", 1_006),
        TrackEntry::new("tv-103", "Linus", TrackKind::Vehicle, Affiliation::Neutral)
            .code("TV-103")
            .detail("22 km/h, 090°")
            .updated("1 min ago", 940),
        TrackEntry::new("tv-104", "Contact 4", TrackKind::Other, Affiliation::Unknown)
            .code("TV-104")
            .flag(TrackFlag::toned("Unverified", StatusTone::Warning))
            .updated("4 min ago", 760),
        TrackEntry::new("tv-105", "Margaret", TrackKind::Satellite, Affiliation::Pending)
            .code("TV-105")
            .updated("20 s ago", 990),
        TrackEntry::new("tv-106", "Ada", TrackKind::Sensor, Affiliation::Friend)
            .code("TV-106")
            .detail("Watching harbor")
            .updated("Live", 1_010),
    ]
}

/// The track card: at rest, selected with its menu focused, with a thumbnail, unframed. The rows
/// it took.
fn cards(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Track card");
    y += 2;
    let es = entries();
    let thumb = es[3].clone().thumbnail(true);
    let rows: Vec<(&str, TrackCard)> = vec![
        ("rest", TrackCard::new(look, &es[0])),
        (
            "selected, the affiliation menu focused",
            TrackCard::new(look, &es[1])
                .selected(true)
                .selectable(true)
                .affiliation_menu_on(true)
                .focus(TrackCardFocus::Affiliation),
        ),
        ("a thumbnail, the app's picture", TrackCard::new(look, &thumb)),
        ("unframed, a list's row", TrackCard::new(look, &es[2]).framed(false)),
    ];
    for (what, c) in &rows {
        note(f, look, x, y, what);
        y += 1;
        let h = c.height();
        f.render_widget(c, Rect::new(x + 1, y, w.saturating_sub(2), h));
        y += h;
        if let Some(tip) = c.tip() {
            note(f, look, x + 1, y, &format!("focus says: {tip}"));
            y += 1;
        }
        y += 1;
    }
    y - y0
}

/// The roster, the neutral group folded, a kind filtered away, the list focused a row after the
/// picked track; then the affiliation filter's editor open. The rows it took.
fn roster(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Track roster");
    y += 2;
    let es = entries();
    let roster = TrackRoster::new(look, &es).selected(Some("tv-106"));
    let mut st = RosterState::default();
    st.folded.insert(Affiliation::Neutral);
    st.filter.filters.push(Filter::none_of("kind", ["satellite"]));
    st.focus = RosterFocus::List;
    roster.reveal(&mut st, "tv-106");
    roster.handle(&mut st, KeyPress::new(Key::Down));
    let h = 16;
    f.render_stateful_widget(&roster, Rect::new(x, y, w, h), &mut st);
    y += h;
    if let Some(tip) = roster.tip(&st) {
        note(f, look, x + 1, y, &format!("focus says: {tip}"));
    }
    y += 2;
    note(
        f,
        look,
        x,
        y,
        "two affiliations kept, State just added: its editor open",
    );
    y += 1;
    let mut st = RosterState::default();
    st.filter
        .filters
        .push(Filter::one_of("affiliation", ["friend", "hostile"]));
    st.focus = RosterFocus::Filters;
    st.filter.focus = Some(FilterStop::Add);
    let h = 14;
    let area = Rect::new(x, y, w, h);
    // Add, then State from the fields: its editor opens under its chip, drawn where the frame
    // put it.
    for k in [Key::Enter, Key::Down, Key::Down, Key::Enter, Key::Down] {
        roster.handle(&mut st, KeyPress::new(k));
    }
    f.render_stateful_widget(&roster, area, &mut st);
    f.render_widget(Clear, area);
    f.render_stateful_widget(&roster, area, &mut st);
    y += h;
    if let Some(tip) = roster.tip(&st) {
        note(f, look, x + 1, y, &format!("focus says: {tip}"));
    }
    y += 2;
    y - y0
}

/// The playback timeline, live and played back with focus on the playhead. The rows it took.
fn timelines(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Playback timeline");
    y += 2;
    // Nov 20, 2026 from 09:00 to 15:00 UTC; the live edge at 14:30.
    let from = 1_795_165_200_000i64;
    let to = from + 6 * 3_600_000;
    let live = from + 5 * 3_600_000 + 1_800_000;
    let bins: Vec<u32> = (0..72)
        .map(|k| {
            let k = k as f64;
            if k > 66.0 {
                0
            } else {
                (3.0 + 5.0 * (k / 6.0).sin().abs() + (k / 2.5).cos() * 2.0).max(0.0) as u32
            }
        })
        .collect();
    let tl = PlaybackTimeline::new(look, from, to)
        .live(live)
        .activity(&bins)
        .label("Tracks");
    note(f, look, x, y, "live");
    y += 1;
    let mut st = PlaybackState::default();
    f.render_stateful_widget(&tl, Rect::new(x, y, w, tl.height()), &mut st);
    y += tl.height() + 1;
    note(f, look, x, y, "played back an hour, focus on the playhead");
    y += 1;
    let mut back = PlaybackState::at(Some(live - 3_600_000)).focused(PlaybackFocus::Playhead);
    f.render_stateful_widget(&tl, Rect::new(x, y, w, tl.height()), &mut back);
    y += tl.height();
    if let Some(tip) = tl.tip(&back) {
        note(f, look, x + 1, y, &format!("focus says: {tip}"));
    }
    y += 2;
    y - y0
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let y0 = area.y + 1;
    let full = area.width.saturating_sub(4);
    let wide = area.width >= 100;
    let mut y = y0 + map(f, look, x0, y0, full);
    y += washes(f, look, x0, y, full);
    y += motion(f, look, x0, y, full);
    y += tools(f, look, x0, y, full);
    if wide {
        let col = (full - 4) / 2;
        let left = controls(f, look, x0, y, col);
        let g = glyphs(f, look, x0, y + left);
        let right = cards(f, look, x0 + col + 4, y, col);
        y += (left + g).max(right);
        let r = roster(f, look, x0, y, col);
        let t = timelines(f, look, x0 + col + 4, y, col);
        let _ = y + r.max(t);
    } else {
        y += controls(f, look, x0, y, full);
        y += glyphs(f, look, x0, y);
        y += cards(f, look, x0, y, full);
        y += roster(f, look, x0, y, full);
        timelines(f, look, x0, y, full);
    }
}
