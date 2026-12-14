use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;
use sokkel_tui::{
    BoardSize, Charset, ChipHue, Departure, DepartureBoard, DepartureStatus, DepartureTone, Depth, Key, KeyPress, Kind,
    LineBadge, LineSize, Look, NoticeEvent, NoticeKind, NoticeLink, NoticePart, Pointer, PointerKind, Rgba, Scheme,
    ServiceNotice, TransitLine, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf)
        .lines()
        .nth(y as usize)
        .unwrap_or("")
        .trim_end()
        .to_string()
}

fn draw(w: u16, h: u16, f: impl FnOnce(Rect, &mut Buffer)) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    f(area, &mut buf);
    buf
}

// Line badge.

#[test]
fn a_line_badge_is_its_code_centered_on_its_hue() {
    let look = look();
    let b = LineBadge::new(&look, "R10").hue(ChipHue::Chart(1));
    assert_eq!(b.width(), 5);
    assert_eq!(b.key(), "line-badge.hue-1.rest.container");
    let buf = draw(8, 1, |a, buf| (&b).render(a, buf));
    assert_eq!(row(&buf, 0), " R10");
    let ground = look.paint("line-badge.hue-1.rest.container", "ground").unwrap();
    let ink = look.paint("line-badge.hue-1.rest.container", "ink").unwrap();
    assert_eq!(buf[(0, 0)].bg, look.terminal(ground));
    assert_eq!(buf[(1, 0)].fg, look.terminal(ink));
    assert_eq!(ink, look.color("background"));
    assert!(buf[(1, 0)].modifier.contains(Modifier::BOLD));

    // At least its size's width, the code centered in it.
    let short = LineBadge::new(&look, "X3");
    assert_eq!(short.width(), 4);
    assert_eq!(short.key(), "line-badge.none.rest.container");
    assert_eq!(LineBadge::new(&look, "H1").size(LineSize::Lg).width(), 7);
    assert_eq!(LineBadge::new(&look, "H1").size(LineSize::Sm).width(), 4);
    let wide = LineBadge::new(&look, "X3").min_width(6);
    let buf = draw(8, 1, |a, buf| (&wide).render(a, buf));
    assert_eq!(row(&buf, 0), "  X3");
    let kind = LineBadge::new(&look, "T5").hue(ChipHue::Kind(Kind::Teal));
    assert_eq!(kind.key(), "line-badge.hue-teal.rest.container");
}

#[test]
fn a_line_badge_in_its_own_color_and_its_name_as_a_tip() {
    let look = look();
    let own = Rgba(0x8a, 0x2b, 0x5c, 255);
    let b = LineBadge::new(&look, "F4").color(own);
    assert_eq!(b.colors(), (own, look.color("on-fill")));
    let inked = LineBadge::new(&look, "F4").color(own).ink(look.color("foreground"));
    assert_eq!(inked.colors().1, look.color("foreground"));
    let named = LineBadge::new(&look, "R10").name("Harbor to Larkspur");
    assert_eq!(named.tip(), None);
    assert_eq!(named.hovered(true).tip().as_deref(), Some("R10 Harbor to Larkspur"));
}

#[test]
fn a_line_badges_own_color_has_no_index_in_sixteen_colors() {
    // `colorDepth.ansi16.appColor`: a color the app gives has no index, even one equal to a theme
    // color that has one: its ground is reverse video, an ink in it the terminal's default.
    let sixteen = look().with_depth(Depth::Ansi16);
    let primary = sixteen.color("primary");
    assert!(matches!(sixteen.terminal(primary), Color::Indexed(_)));
    let b = LineBadge::new(&sixteen, "F4")
        .color(primary)
        .ink(sixteen.color("critical"));
    let mut buf = draw(6, 1, |a, buf| (&b).render(a, buf));
    sixteen.finish(&mut buf);
    for x in 0..b.width() {
        let cell = &buf[(x, 0)];
        assert!(cell.modifier.contains(Modifier::REVERSED), "reverse video at {x}");
        assert_eq!(
            (cell.fg, cell.bg),
            (Color::Reset, Color::Reset),
            "the terminal's own at {x}"
        );
    }
    assert_eq!(sixteen.app_ink(primary), Color::Reset);
    // In truecolor the line's own color is drawn as given.
    let full = look();
    let own = Rgba(0x8a, 0x2b, 0x5c, 255);
    let b = LineBadge::new(&full, "F4").color(own);
    let buf = draw(6, 1, |a, buf| (&b).render(a, buf));
    assert_eq!(buf[(1, 0)].bg, Color::Rgb(0x8a, 0x2b, 0x5c));
    assert_eq!(full.app_ground(own), Color::Rgb(0x8a, 0x2b, 0x5c));
}

#[test]
fn a_line_badge_is_semibold_and_at_least_its_sizes_width_at_every_size() {
    let look = look();
    for (size, least) in [(LineSize::Sm, 3), (LineSize::Md, 4), (LineSize::Lg, 7)] {
        assert_eq!(size.min_width(), least);
        let b = LineBadge::new(&look, "1").size(size);
        assert_eq!(b.width(), least);
        let buf = draw(8, 1, |a, buf| (&b).render(a, buf));
        let x = row(&buf, 0).find('1').unwrap() as u16;
        assert!(buf[(x, 0)].modifier.contains(Modifier::BOLD), "{size:?} semibold");
    }
}

#[test]
fn a_line_badge_without_an_index_is_reverse_video_and_bracketed_without_color() {
    let sixteen = look().with_depth(Depth::Ansi16);
    let b = LineBadge::new(&sixteen, "F4").color(Rgba(0x8a, 0x2b, 0x5c, 255));
    let buf = draw(6, 1, |a, buf| (&b).render(a, buf));
    assert!(buf[(1, 0)].modifier.contains(Modifier::REVERSED));
    let bare = look().with_depth(Depth::None).with_charset(Charset::Ascii);
    let b = LineBadge::new(&bare, "R10").hue(ChipHue::Chart(1));
    let buf = draw(6, 1, |a, buf| (&b).render(a, buf));
    assert_eq!(row(&buf, 0), "[R10]");
}

// Departure board.

fn departures() -> Vec<Departure> {
    vec![
        Departure::new("12:05", "Larkspur")
            .line(TransitLine::new("R10").hue(ChipHue::Chart(1)))
            .via(["Harbor Quay", "Juniper"])
            .track("2"),
        Departure::new("12:09", "Juniper")
            .expected("12:16")
            .line(TransitLine::new("L2"))
            .track("4"),
        Departure::new("12:12", "Harbor Quay")
            .line(TransitLine::new("F4"))
            .status(DepartureStatus::Cancelled)
            .note("Cancelled at Juniper")
            .track("1"),
    ]
}

#[test]
fn a_board_says_its_statuses_in_the_specs_words() {
    let look = look();
    let board = DepartureBoard::new(&look, departures());
    let ds = departures();
    assert_eq!(board.status_text(&ds[0]), None);
    assert_eq!(board.status_text(&ds[1]).as_deref(), Some("New time 12:16"));
    assert_eq!(board.status_text(&ds[2]).as_deref(), Some("Cancelled"));
    assert_eq!(
        board.aside_text(&ds[0]),
        Some(("via Harbor Quay \u{b7} Juniper".to_string(), false))
    );
    assert_eq!(
        board.aside_text(&ds[2]),
        Some(("Cancelled at Juniper".to_string(), true))
    );
    assert_eq!(board.clone().show_via(false).aside_text(&ds[0]), None);
    let replaced = Departure::new("12:20", "North Pier").status(DepartureStatus::Replaced);
    assert_eq!(board.status_text(&replaced).as_deref(), Some("Replacement bus"));
    let changed = Departure::new("12:24", "Larkspur").status(DepartureStatus::Changed);
    assert_eq!(board.status_text(&changed).as_deref(), Some("New track"));
}

#[test]
fn a_wide_board_lines_its_columns_up_under_its_head() {
    let look = look();
    let board = DepartureBoard::new(&look, departures())
        .subtitle("Avganger")
        .clock("12:04");
    // Box, head, three departures (the late one two rows), two rules.
    assert_eq!(board.height(100), 2 + 1 + 4 + 2);
    let buf = draw(100, 9, |a, buf| (&board).render(a, buf));
    let head = row(&buf, 1);
    assert!(head.starts_with("\u{2502} Departures Avganger"), "{head}");
    assert!(head.contains("Track"));
    assert!(head.ends_with("12:04 \u{2502}"), "{head}");
    let first = row(&buf, 2);
    assert!(first.starts_with("\u{2502} 12:05  R10  Larkspur"), "{first}");
    assert!(first.contains("via Harbor Quay"));
    assert!(row(&buf, 3).starts_with("\u{251c}\u{2500}"));
    let late = row(&buf, 4);
    assert!(late.contains("New time 12:16"), "{late}");
    assert!(row(&buf, 5).starts_with("\u{2502} 12:16"));
    let cancelled = row(&buf, 7);
    assert!(cancelled.contains("Cancelled \u{25b2}"), "{cancelled}");
    // Each track under the head's Track.
    let track_x = head.chars().position(|c| c == 'T').unwrap();
    let under = |y: u16| row(&buf, y).chars().skip(track_x).take(5).collect::<String>();
    assert_eq!(under(2).trim(), "2");
    assert_eq!(under(4).trim(), "4");
    // The head on primary, the planned time struck through in muted, the new one in warning-ink.
    assert_eq!(buf[(3, 1)].bg, look.terminal(look.color("primary")));
    assert!(buf[(2, 4)].modifier.contains(Modifier::CROSSED_OUT));
    assert_eq!(buf[(2, 4)].fg, look.terminal(look.color("muted-foreground")));
    assert_eq!(buf[(2, 5)].fg, look.terminal(look.color("warning-ink")));
    // The cancelled destination struck through; the mark on warning-ink.
    let dx = cancelled.find("Harbor").unwrap() as u16;
    let dx = row(&buf, 7)[..dx as usize].chars().count() as u16;
    assert!(buf[(dx, 7)].modifier.contains(Modifier::CROSSED_OUT));
    let mx = row(&buf, 7).chars().position(|c| c == '\u{25b2}').unwrap() as u16;
    assert_eq!(buf[(mx, 7)].bg, look.terminal(look.color("warning-ink")));
}

#[test]
fn a_narrow_board_puts_the_stops_under_the_destination_and_leaves_the_word_out() {
    let look = look();
    let board = DepartureBoard::new(&look, departures()).clock("12:04");
    assert!(DepartureBoard::narrow(60));
    assert!(!DepartureBoard::narrow(80));
    // Every departure two rows: the stops, the late time, the note.
    assert_eq!(board.height(60), 2 + 1 + 6 + 2);
    let buf = draw(60, 11, |a, buf| (&board).render(a, buf));
    assert!(!row(&buf, 1).contains("Track"));
    assert!(row(&buf, 2).ends_with("2 \u{2502}"));
    assert!(row(&buf, 3).contains("via Harbor Quay"));
    let cancelled = row(&buf, 8);
    assert!(cancelled.ends_with("\u{25b2} 1 \u{2502}"), "{cancelled}");
    assert!(!cancelled.contains("Cancelled"));
    assert!(row(&buf, 9).contains("Cancelled at Juniper"));
}

#[test]
fn an_empty_board_says_so_and_lg_draws_its_badges_large() {
    let look = look();
    let empty = DepartureBoard::new(&look, Vec::new());
    assert_eq!(empty.height(40), 6);
    let buf = draw(40, 6, |a, buf| (&empty).render(a, buf));
    let words = row(&buf, 3);
    let at = words.chars().position(|c| c == 'N').unwrap();
    assert_eq!(at, (40 - "No departures".len()) / 2);
    let lg = DepartureBoard::new(&look, departures().into_iter().take(1)).size(BoardSize::Lg);
    let buf = draw(100, 4, |a, buf| (&lg).render(a, buf));
    assert!(row(&buf, 2).contains("  R10  "), "{}", row(&buf, 2));
    assert!(buf[(2, 2)].modifier.contains(Modifier::BOLD));
}

// Service notice.

fn notice(look: &Look) -> ServiceNotice<'_> {
    ServiceNotice::new(look, "Mill Road to Larkspur", NoticeKind::Planned)
        .from("06:00")
        .to("14:00")
        .updated("05:41")
        .body("Buses replace the trains.")
        .lines([TransitLine::new("R10")
            .hue(ChipHue::Chart(1))
            .name("Harbor to Larkspur")])
        .stations(["Mill Road", "Larkspur"])
        .links([
            NoticeLink::new("Buses", "https://example.org/buses"),
            NoticeLink::new("Plan", "https://example.org/plan"),
        ])
}

#[test]
fn a_folded_notice_is_its_mark_stretch_and_times() {
    let look = look();
    let n = notice(&look);
    assert_eq!(n.height(60), 2);
    let buf = draw(60, 2, |a, buf| (&n).render(a, buf));
    let g = look.glyphs();
    assert_eq!(
        row(&buf, 0),
        format!(" {} {} Mill Road to Larkspur", g.chevron, g.status_dot)
    );
    assert_eq!(row(&buf, 1), "   From 06:00  To 14:00  Updated 05:41");
    assert_eq!(buf[(3, 0)].fg, look.terminal(look.color("info")));
    assert_eq!(buf[(3, 1)].fg, look.terminal(look.color("muted-foreground")));
    assert_eq!(buf[(8, 1)].fg, look.terminal(look.color("foreground")));
    let incident = ServiceNotice::new(&look, "Harbor", NoticeKind::Incident);
    assert_eq!(incident.mark_color(), look.color("critical"));
    assert_eq!(
        ServiceNotice::new(&look, "Harbor", NoticeKind::Work).mark_color(),
        look.color("warning")
    );
    // The times wrap, each whole, in a narrow room.
    assert_eq!(n.height(24), 3);
}

#[test]
fn an_open_notice_lays_out_its_sections_and_links() {
    let look = look();
    let n = notice(&look).open(true);
    // Times, gap, body, gap, lines head and one line, gap, stations head and row, gap, links head
    // and row.
    assert_eq!(n.height(60), 1 + 1 + 1 + 1 + 1 + 2 + 1 + 2 + 1 + 2);
    let buf = draw(60, 14, |a, buf| (&n).render(a, buf));
    assert_eq!(row(&buf, 1), "   From 06:00  To 14:00  Updated 05:41");
    assert_eq!(row(&buf, 3), "   Buses replace the trains.");
    assert_eq!(row(&buf, 5), "   Lines that may be affected");
    assert_eq!(row(&buf, 6), "    R10  Harbor to Larkspur");
    assert_eq!(row(&buf, 9), "   Mill Road, Larkspur");
    let ext = look.glyphs().external;
    assert_eq!(row(&buf, 12), format!("   Buses {ext}  Plan {ext}"));
    let l = n.layout(Rect::new(0, 0, 60, 14));
    assert_eq!(l.links[0], Rect::new(3, 12, 7, 1));
    assert_eq!(l.links[1], Rect::new(12, 12, 6, 1));
    assert_eq!(buf[(3, 12)].fg, look.terminal(look.color("primary-ink")));
}

#[test]
fn a_notice_unfolds_by_keys_and_presses_and_follows_its_links() {
    let look = look();
    let shut = notice(&look);
    assert_eq!(shut.stops(), vec![NoticePart::Row]);
    assert_eq!(
        shut.handle(NoticePart::Row, KeyPress::new(Key::Enter)),
        Some(NoticeEvent::Open(true))
    );
    assert_eq!(
        shut.handle(NoticePart::Row, KeyPress::new(Key::Char(' '))),
        Some(NoticeEvent::Open(true))
    );
    let open = notice(&look).open(true);
    assert_eq!(
        open.stops(),
        vec![NoticePart::Row, NoticePart::Link(0), NoticePart::Link(1)]
    );
    assert_eq!(
        open.handle(NoticePart::Link(1), KeyPress::new(Key::Enter)),
        Some(NoticeEvent::Follow(1))
    );
    let area = Rect::new(0, 0, 60, 14);
    let press = |x, y| Pointer {
        kind: PointerKind::Press,
        at: Position::new(x, y),
    };
    assert_eq!(open.pointer(area, press(5, 0)), Some(NoticeEvent::Open(false)));
    assert_eq!(open.pointer(area, press(13, 12)), Some(NoticeEvent::Follow(1)));
    assert_eq!(open.pointer(area, press(40, 12)), None);
    let focused = notice(&look).open(true).focused(Some(NoticePart::Link(0)));
    assert_eq!(
        focused.tip().as_deref(),
        Some("Buses, https://example.org/buses (Opens another site)")
    );
    let row_focus = notice(&look).focused(Some(NoticePart::Row));
    assert_eq!(row_focus.tip().as_deref(), Some("Planned work: Mill Road to Larkspur"));
    let buf = draw(60, 14, |a, buf| (&focused).render(a, buf));
    let g = look.glyphs();
    assert_eq!(buf[(2, 12)].symbol(), g.ring_start);
    assert_eq!(buf[(10, 12)].symbol(), g.ring_end);
}

#[test]
fn the_transit_glyphs_are_the_contracts() {
    // glyphs.json 0.38.5: replacement-bus, middle-dot and arrow-up-right.
    let look = look();
    let g = look.glyphs();
    assert_eq!((g.bus, g.separator, g.external), ("B", "\u{b7}", "\u{2197}"));
    let ascii = look.clone().with_charset(Charset::Ascii);
    let a = ascii.glyphs();
    assert_eq!((a.bus, a.separator, a.external), ("B", "-", "^"));
    let board = DepartureBoard::new(
        &look,
        [Departure::new("12:20", "North Pier")
            .status(DepartureStatus::Replaced)
            .track("3")],
    );
    let buf = draw(100, 4, |a, buf| (&board).render(a, buf));
    let r = row(&buf, 2);
    assert!(r.contains("Replacement bus B"), "{r}");
    let mx = r.chars().position(|c| c == 'B').unwrap() as u16;
    assert_eq!(buf[(mx, 2)].bg, look.terminal(look.color("warning-ink")));
}

#[test]
fn a_short_board_keeps_its_rules_between_departures() {
    let look = look();
    let board = DepartureBoard::new(&look, departures());
    // Too short for the whole board: the rule under the first departure still stands.
    let buf = draw(100, 5, |a, buf| (&board).render(a, buf));
    assert!(row(&buf, 3).starts_with("\u{251c}\u{2500}"), "{}", row(&buf, 3));
}

#[test]
fn a_focused_link_takes_the_ring_glyphs_in_ring() {
    let look = look();
    let n = notice(&look).open(true).focused(Some(NoticePart::Link(1)));
    let buf = draw(60, 14, |a, buf| (&n).render(a, buf));
    let g = look.glyphs();
    let l = n.layout(Rect::new(0, 0, 60, 14)).links[1];
    let (start, end) = (&buf[(l.x - 1, l.y)], &buf[(l.right(), l.y)]);
    assert_eq!((start.symbol(), end.symbol()), (g.ring_start, g.ring_end));
    assert_eq!(start.fg, look.terminal(look.color("ring")));
    assert_eq!(end.fg, look.terminal(look.color("ring")));
}

#[test]
fn a_departures_tone_inks_its_time_mark_word_and_note() {
    let look = look();
    let g = look.glyphs();
    let ds = vec![
        Departure::new("12:05", "Larkspur")
            .track("2")
            .tone(DepartureTone::Warning)
            .status_word("Boarding")
            .note("Board at the front"),
        Departure::new("12:07", "Juniper")
            .track("4")
            .tone(DepartureTone::Critical)
            .status_word("Last call")
            .note("Doors close in one minute"),
    ];
    let board = DepartureBoard::new(&look, ds.clone());
    assert_eq!(board.status_text(&ds[0]).as_deref(), Some("Boarding"), "its own word");
    assert_eq!(
        board.aside_text(&ds[0]),
        Some(("Board at the front".to_string(), true)),
        "an on-time departure with a tone says its note"
    );
    let buf = draw(100, board.height(100), |a, buf| (&board).render(a, buf));
    let warning = row(&buf, 2);
    assert!(warning.contains(&format!("Boarding {}", g.info)), "{warning}");
    let critical = row(&buf, 4);
    assert!(
        critical.contains(&format!("Last call {}", g.issue_warning)),
        "{critical}"
    );
    let x_of = |line: &str, needle: &str| line[..line.find(needle).unwrap()].chars().count() as u16;
    let warn = look.fill("departure-board.base.rest.status", "ink");
    let crit = look.fill("departure-board.base.critical.status", "ink");
    assert_eq!(buf[(2, 2)].fg, warn, "the time in the tone's ink");
    assert_eq!(buf[(2, 4)].fg, crit);
    assert_eq!(buf[(x_of(&warning, "Boarding"), 2)].fg, warn);
    assert_eq!(buf[(x_of(&critical, "Last call"), 4)].fg, crit);
    assert_eq!(buf[(x_of(&critical, "Doors"), 4)].fg, crit, "the note");
    let mark = x_of(&critical, g.issue_warning);
    assert_eq!(
        buf[(mark, 4)].bg,
        look.fill("departure-board.base.critical.mark", "ground")
    );
    assert_eq!(
        buf[(x_of(&warning, "Boarding") + 9, 2)].bg,
        look.fill("departure-board.base.rest.mark", "ground")
    );
    // Without a tone an on-time departure has no mark and no note.
    let plain = Departure::new("12:05", "Larkspur").note("Board at the front");
    assert_eq!(board.aside_text(&plain), None);
}

#[test]
fn a_fitted_board_draws_the_rows_that_fit_then_says_how_many_more() {
    let look = look();
    let board = DepartureBoard::new(&look, departures()).fit(true);
    // Box and head 3, then 1, rule and 2, rule and 1: all fit in 9.
    assert_eq!(board.shown(100, 9), 3);
    assert_eq!(board.hidden(100, 9), 0);
    // In 8 the last does not, and the rule and the more row take two.
    assert_eq!(board.shown(100, 8), 1);
    assert_eq!(board.hidden(100, 8), 2);
    let buf = draw(100, 8, |a, buf| (&board).render(a, buf));
    assert!(row(&buf, 2).contains("12:05"));
    assert!(row(&buf, 3).starts_with("\u{251c}"), "a rule over the more row");
    let more = row(&buf, 4);
    assert!(more.starts_with("\u{2502} and 2 more"), "{more}");
    assert_eq!(buf[(2, 4)].fg, look.fill("departure-board.base.rest.more", "ink"));
    assert!(row(&buf, 7).starts_with("\u{2570}"), "the box fills the height given");
    // The app's own more counts, and says the row without fit too.
    let with_more = DepartureBoard::new(&look, departures()).fit(true).more(4);
    assert_eq!(with_more.shown(100, 12), 3);
    assert_eq!(with_more.hidden(100, 12), 4);
    let unfitted = DepartureBoard::new(&look, departures()).more(4);
    assert_eq!(unfitted.height(100), 2 + 1 + 4 + 2 + 2);
    let buf = draw(100, unfitted.height(100), |a, buf| (&unfitted).render(a, buf));
    assert!(row(&buf, 9).contains("and 4 more"), "{}", snapshot::text(&buf));
}
