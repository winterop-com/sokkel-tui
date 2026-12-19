use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::{StatefulWidget, Widget};
use sokkel_tui::{
    Alert, AlertTicker, Depth, Freshness, FreshnessState, Item, Key, KeyPress, Look, OwnState, Pointer, PointerKind,
    RunTimeline, Scheme, ServerCheck, ServerEvent, ServerMenu, ServerMenuState, ServerState, Status, StatusTile,
    StatusTone, StatusWall, TickerEvent, TickerState, TileSize, TimelineEvent, TimelineFocus, TimelineLane,
    TimelineRun, TimelineState, TimelineWords, Tour, TourEvent, TourFocus, TourState, TourStep, WallEvent, WallState,
    WallStatus, format_shift, snapshot,
};

const NOW: u64 = 1_794_924_000_000;
const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn row(buf: &Buffer, y: u16) -> String {
    snapshot::text(buf).lines().nth(y as usize).unwrap_or("").to_string()
}

fn key(k: Key) -> KeyPress {
    KeyPress::new(k)
}

fn press(x: u16, y: u16) -> Pointer {
    Pointer::new(PointerKind::Press, Position::new(x, y))
}

// Freshness.

#[test]
fn freshness_says_its_age_in_the_largest_whole_unit() {
    let look = look();
    let f = |age: Option<u64>| Freshness::new(&look, age.map(|a| NOW - a), NOW);
    assert_eq!(f(Some(2_000)).text(), "Live");
    assert_eq!(f(Some(2_000)).state(), FreshnessState::Live);
    assert_eq!(f(Some(12_000)).text(), "12 s ago");
    assert_eq!(f(Some(12_000)).state(), FreshnessState::Recent);
    assert_eq!(f(Some(2 * 60_000)).text(), "2 min ago");
    assert_eq!(f(Some(2 * 60_000)).state(), FreshnessState::Stale);
    assert_eq!(f(Some(3 * 3_600_000)).text(), "3 h ago");
    assert_eq!(f(Some(3 * 3_600_000)).state(), FreshnessState::Lost);
    assert_eq!(f(Some(1200 * 3_600_000)).text(), "50 d ago");
    assert_eq!(f(None).text(), "No data");
    assert_eq!(f(None).state(), FreshnessState::Lost);
    assert_eq!(f(Some(30_000)).period(), 1_000);
    assert_eq!(f(Some(10 * 60_000)).period(), 5_000);
    assert_eq!(f(Some(2 * 3_600_000)).period(), 60_000);
    assert_eq!(
        f(Some(1200 * 3_600_000)).thresholds(5_000, 60_000, u64::MAX).text(),
        "50 d ago"
    );
    let h = Freshness::new(&look, Some(NOW - 1_200 * 3_600_000 + 1), NOW)
        .words(sokkel_tui::FreshnessWords {
            days: "{count} d".into(),
            hours: "{count} h ago".into(),
            ..Default::default()
        })
        .thresholds(5_000, 60_000, 300_000);
    assert_eq!(h.text(), "49 d");
}

#[test]
fn freshness_draws_its_dot_by_state_and_none_while_recent() {
    let look = look();
    let g = look.glyphs();
    let mut buf = Buffer::empty(Rect::new(0, 0, 14, 4));
    let live = Freshness::new(&look, Some(NOW - 1_000), NOW);
    let recent = Freshness::new(&look, Some(NOW - 12_000), NOW);
    let stale = Freshness::new(&look, Some(NOW - 120_000), NOW);
    let lost = Freshness::new(&look, Some(NOW - 600_000), NOW);
    (&live).render(Rect::new(0, 0, 14, 1), &mut buf);
    (&recent).render(Rect::new(0, 1, 14, 1), &mut buf);
    (&stale).render(Rect::new(0, 2, 14, 1), &mut buf);
    (&lost).render(Rect::new(0, 3, 14, 1), &mut buf);
    assert_eq!(row(&buf, 0).trim_end(), format!("{} Live", g.status_dot));
    assert_eq!(row(&buf, 1).trim_end(), "12 s ago");
    assert_eq!(row(&buf, 2).trim_end(), format!("{} 2 min ago", g.dot_hollow));
    assert_eq!(buf[(0, 0)].fg, look.terminal(look.color("good")));
    assert_eq!(buf[(0, 2)].fg, look.terminal(look.color("faint")));
    assert_eq!(buf[(0, 3)].fg, look.terminal(look.color("warning")));
    assert_eq!(buf[(2, 0)].fg, look.terminal(look.color("good-ink")));
    assert_eq!(buf[(2, 3)].fg, look.terminal(look.color("warning-ink")));
    assert_eq!(live.width(), 6);
    assert_eq!(recent.width(), 8);
    assert_eq!(live.tip(), None);
    assert_eq!(live.time("12:44:11").tip().as_deref(), Some("Updated 12:44:11"));
}

// Alert ticker.

fn alerts() -> Vec<Alert> {
    vec![
        Alert::new("a1", "nightly-export failed")
            .tone(StatusTone::Critical)
            .when("2 min ago"),
        Alert::new("a2", "sync-inventory is slow").tone(StatusTone::Warning),
        Alert::new("a3", "import-orders paused").tone(StatusTone::Quiet),
    ]
}

#[test]
fn the_ticker_is_one_row_with_its_place_at_the_end() {
    let look = look();
    let g = look.glyphs();
    let t = AlertTicker::new(&look, alerts());
    let mut st = TickerState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 50, 1));
    (&t).render(Rect::new(0, 0, 50, 1), &mut buf, &mut st);
    let r = row(&buf, 0);
    assert!(
        r.starts_with(&format!("{}  {} nightly-export failed", g.edge_start, g.status_dot))
            || r.starts_with(&format!("{} {} nightly-export failed", g.edge_start, g.status_dot)),
        "{r}"
    );
    assert!(r.ends_with(&format!("2 min ago 1 of 3 {}", g.edge_end)), "{r}");
    assert_eq!(
        buf[(2, 0)].fg,
        look.terminal(look.paint("alert-ticker.base.critical.dot", "mark").unwrap())
    );
    assert_eq!(buf[(5, 0)].bg, look.terminal(look.color("card")));
    assert_eq!(t.position(&st).as_deref(), Some("1 of 3"));
}

#[test]
fn the_ticker_moves_on_each_interval_and_holds_when_told() {
    let look = look();
    let t = AlertTicker::new(&look, alerts()).interval(5000);
    let mut st = TickerState::default();
    assert_eq!(
        t.tick(&mut st, 0),
        TickerEvent::Ignored,
        "the first frame starts the count"
    );
    assert_eq!(t.tick(&mut st, 4999), TickerEvent::Ignored);
    assert_eq!(t.tick(&mut st, 5000), TickerEvent::Moved(1));
    assert_eq!(st.since, Some(5000));
    assert_eq!(t.tick(&mut st, 10_000), TickerEvent::Moved(2));
    assert_eq!(
        t.tick(&mut st, 15_000),
        TickerEvent::Moved(0),
        "starts over after the last"
    );
    st.hovered = true;
    assert_eq!(t.tick(&mut st, 99_000), TickerEvent::Ignored, "held under the pointer");
    st.hovered = false;
    let paused = t.clone().paused(true);
    assert_eq!(paused.tick(&mut st, 200_000), TickerEvent::Ignored);
    let one = AlertTicker::new(&look, alerts().into_iter().take(1));
    let mut st1 = TickerState::default();
    one.tick(&mut st1, 0);
    assert_eq!(one.tick(&mut st1, 60_000), TickerEvent::Ignored);
    assert_eq!(one.position(&st1), None, "no place with one alert");
}

#[test]
fn the_slide_steps_the_words_in_by_columns() {
    let look = look();
    let slide = look.duration_ms("motion-base");
    let t = AlertTicker::new(&look, alerts()).now(1000 + slide / 2);
    let mut st = TickerState::default();
    st.index = 1;
    st.since = Some(1000);
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 1));
    (&t).render(Rect::new(0, 0, 60, 1), &mut buf, &mut st);
    let words = "sync-inventory is slow";
    let r = row(&buf, 0);
    assert!(r.contains(&words[..words.len() / 2]), "{r}");
    assert!(!r.contains(words), "{r}");
    let done = t.clone().now(1000 + slide);
    (&done).render(Rect::new(0, 0, 60, 1), &mut buf, &mut st);
    assert!(row(&buf, 0).contains(words));
}

#[test]
fn where_motion_is_reduced_it_moves_on_and_swaps_in_place() {
    let look = look();
    let t = AlertTicker::new(&look, alerts()).interval(5000).reduced_motion(true);
    let mut st = TickerState::default();
    assert_eq!(t.tick(&mut st, 1000), TickerEvent::Ignored);
    assert_eq!(t.tick(&mut st, 6000), TickerEvent::Moved(1), "it still moves on");
    let slide = look.duration_ms("motion-base");
    let drawn = t.clone().now(6000 + slide / 2);
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 1));
    (&drawn).render(Rect::new(0, 0, 60, 1), &mut buf, &mut st);
    assert!(row(&buf, 0).contains("sync-inventory is slow"), "whole, with no step");
    // It holds only as it always does: here, under the pointer.
    st.hovered = true;
    assert_eq!(t.tick(&mut st, 20_000), TickerEvent::Ignored);
}

#[test]
fn a_selectable_alert_takes_enter_and_says_itself() {
    let look = look();
    let g = look.glyphs();
    let t = AlertTicker::new(&look, alerts()).selectable(true).label("Alerts");
    let mut st = TickerState::default();
    assert_eq!(t.handle(&st, key(Key::Enter)), TickerEvent::Ignored);
    st.focused = true;
    assert_eq!(t.handle(&st, key(Key::Enter)), TickerEvent::Select("a1".into()));
    assert_eq!(t.handle(&st, key(Key::Char(' '))), TickerEvent::Select("a1".into()));
    assert_eq!(t.tip(&st).as_deref(), Some("Alerts: nightly-export failed, 2 min ago"));
    let mut buf = Buffer::empty(Rect::new(0, 0, 50, 1));
    (&t).render(Rect::new(0, 0, 50, 1), &mut buf, &mut st);
    assert_eq!(buf[(1, 0)].symbol(), g.ring_start);
    assert_eq!(buf[(1, 0)].fg, look.terminal(look.color("ring")));
    // The pointer over the strip holds it; a press selects.
    let mut st = TickerState::default();
    (&t).render(Rect::new(0, 0, 50, 1), &mut buf, &mut st);
    let mv = Pointer::new(PointerKind::Move, Position::new(10, 0));
    assert_eq!(t.pointer(&mut st, mv), TickerEvent::Hover);
    assert!(t.held(&st));
    assert_eq!(t.pointer(&mut st, press(10, 0)), TickerEvent::Select("a1".into()));
}

#[test]
fn an_empty_ticker_says_so_and_a_quiet_dot_is_hollow() {
    let look = look();
    let g = look.glyphs();
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 1));
    let empty = AlertTicker::new(&look, Vec::new());
    (&empty).render(Rect::new(0, 0, 40, 1), &mut buf, &mut TickerState::default());
    assert!(row(&buf, 0).contains("No alerts"));
    let t = AlertTicker::new(&look, alerts());
    let mut st = TickerState::default();
    st.index = 2;
    (&t).render(Rect::new(0, 0, 40, 1), &mut buf, &mut st);
    assert_eq!(buf[(2, 0)].symbol(), g.dot_hollow);
    assert_eq!(buf[(2, 0)].fg, look.terminal(look.color("faint")));
}

// Server menu.

fn server(look: &Look, state: ServerState) -> ServerMenu<'_> {
    ServerMenu::new(look, "harbor", state)
        .version("4.2.1")
        .environment("production")
        .states([OwnState::new("degraded", "Degraded", StatusTone::Warning)])
}

#[test]
fn the_face_is_the_dot_the_name_the_version_and_the_chevron() {
    let look = look();
    let g = look.glyphs();
    let m = server(&look, ServerState::Up);
    let w = m.face_width();
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 1));
    let mut st = ServerMenuState::default();
    (&m).render(Rect::new(0, 0, 30, 1), &mut buf, &mut st);
    assert_eq!(
        row(&buf, 0)[..].trim_end(),
        format!(" {} harbor  4.2.1  {}", g.status_dot, g.chevron_down)
    );
    assert_eq!(
        w as usize,
        text_width(&format!(" {} harbor  4.2.1  {} ", g.status_dot, g.chevron_down))
    );
    assert_eq!(buf[(1, 0)].fg, look.terminal(look.color("status-succeeded")));
    assert_eq!(
        buf[(10, 0)].bg,
        look.terminal(look.paint("server-menu.base.rest.version", "ground").unwrap())
    );
    assert_eq!(m.face_words(), "Server, harbor, 4.2.1, Connected");
    // Narrow, the name gives way.
    let n = server(&look, ServerState::Down).narrow(true);
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 1));
    (&n).render(Rect::new(0, 0, 30, 1), &mut buf, &mut st);
    assert!(!row(&buf, 0).contains("harbor"));
    assert_eq!(buf[(1, 0)].fg, look.terminal(look.color("status-failed")));
}

fn text_width(s: &str) -> usize {
    sokkel_tui::text::width(s)
}

#[test]
fn quiet_is_a_dot_alone_until_something_is_wrong() {
    let look = look();
    assert_eq!(server(&look, ServerState::Up).quiet(true).face_width(), 3);
    assert_eq!(server(&look, ServerState::Checking).quiet(true).face_width(), 3);
    let down = server(&look, ServerState::Down).quiet(true);
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 1));
    (&down).render(Rect::new(0, 0, 30, 1), &mut buf, &mut ServerMenuState::default());
    assert!(row(&buf, 0).contains("Not answering"));
    let degraded = server(&look, ServerState::Own("degraded".into())).quiet(true);
    assert!(!degraded.well());
    assert_eq!(degraded.state_words(&ServerState::Own("degraded".into())), "Degraded");
    assert_eq!(
        degraded.state_colors(&ServerState::Own("degraded".into())).0,
        look.color("warning")
    );
}

#[test]
fn the_menu_opens_says_the_state_and_acts() {
    let look = look();
    let m = server(&look, ServerState::Up)
        .facts(["harbor.example.org"])
        .checks([ServerCheck::new("api", ServerState::Up).detail("12 ms")])
        .on_check(true)
        .items([Item::new("Open the server's page")]);
    let mut st = ServerMenuState::default();
    assert_eq!(m.handle(&mut st, key(Key::Down)), ServerEvent::Opened);
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 16));
    let anchor = Rect::new(40, 0, m.face_width(), 1);
    (&m).render(anchor, &mut buf, &mut st);
    m.render_menu(buf.area, anchor, &mut buf, &mut st);
    let menu = st.menu();
    assert_eq!(menu.width, 34, "288 px");
    assert_eq!(menu.right(), anchor.right(), "its end level with the face's");
    assert_eq!(menu.y, 1);
    let text = snapshot::text(&buf);
    for words in [
        "Connected",
        "harbor production",
        "harbor.example.org",
        "api Connected, 12 ms",
        "Check again",
        "Open the server's page",
    ] {
        assert!(text.contains(words), "{words}\n{text}");
    }
    // The highlight starts on Check again; Enter asks again, the menu stays open.
    assert_eq!(m.handle(&mut st, key(Key::Enter)), ServerEvent::Check);
    assert!(st.open);
    assert_eq!(m.handle(&mut st, key(Key::Down)), ServerEvent::Moved);
    assert_eq!(m.handle(&mut st, key(Key::Enter)), ServerEvent::Item(0));
    assert!(!st.open);
    m.handle(&mut st, key(Key::Enter));
    assert_eq!(m.handle(&mut st, key(Key::Escape)), ServerEvent::Closed);
    // A press outside shuts it.
    m.handle(&mut st, key(Key::Enter));
    assert_eq!(m.pointer(&mut st, press(0, 15)), ServerEvent::Closed);
}

#[test]
fn checking_disables_check_again_and_on_press_skips_the_menu() {
    let look = look();
    let m = server(&look, ServerState::Checking).on_check(true);
    let mut st = ServerMenuState::default();
    m.handle(&mut st, key(Key::Enter));
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 12));
    m.render_menu(buf.area, Rect::new(20, 0, 10, 1), &mut buf, &mut st);
    assert!(snapshot::text(&buf).contains("Checking"));
    assert!(!snapshot::text(&buf).contains("Check again"));
    assert_eq!(
        m.handle(&mut st, key(Key::Enter)),
        ServerEvent::Ignored,
        "nothing to choose"
    );
    let p = server(&look, ServerState::Up).on_press(true);
    let mut st = ServerMenuState::default();
    assert_eq!(p.handle(&mut st, key(Key::Enter)), ServerEvent::Press);
    assert!(!st.open);
    assert_eq!(
        p.face_width(),
        server(&look, ServerState::Up).face_width() - 2,
        "no chevron"
    );
}

#[test]
fn the_face_says_its_tooltip_in_the_status_line() {
    let look = look();
    let m = server(&look, ServerState::Up)
        .focused(true)
        .checked_ago("2 minutes ago")
        .checks([ServerCheck::new("queue", ServerState::Own("degraded".into())).detail("412 waiting")]);
    assert_eq!(
        m.tip(&ServerMenuState::default()).as_deref(),
        Some("harbor production 4.2.1: Connected. Checked 2 minutes ago. queue: Degraded, 412 waiting")
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 1));
    (&m).render(Rect::new(1, 0, 25, 1), &mut buf, &mut ServerMenuState::default());
    assert_eq!(buf[(0, 0)].symbol(), look.glyphs().ring_start);
}

// Status wall.

fn tiles() -> Vec<StatusTile> {
    vec![
        StatusTile::new("harbor", WallStatus::Up)
            .caption("Postgres")
            .value("12", Some("ms"))
            .detail("Replication in step")
            .series([1.0, 2.0, 3.0])
            .updated_at(NOW - 1_000),
        StatusTile::new("juniper", WallStatus::Degraded).caption("Queue"),
        StatusTile::new("larkspur", WallStatus::Down).value("0", None),
        StatusTile::new("sync-inventory", WallStatus::Unknown),
    ]
}

#[test]
fn the_wall_fills_its_rows_and_wraps() {
    let look = look();
    let wall = StatusWall::new(&look, tiles()).tile_size(TileSize::Md);
    assert_eq!(TileSize::Sm.cols(), 19);
    assert_eq!(TileSize::Md.cols(), 27);
    assert_eq!(TileSize::Lg.cols(), 34);
    assert_eq!(wall.columns(120), 4);
    assert_eq!(wall.columns(80), 2);
    assert_eq!(wall.columns(20), 1);
    let rects = wall.layout(Rect::new(0, 0, 80, 100));
    assert_eq!(rects[0].width, rects[1].width);
    assert_eq!(rects[1].x, rects[0].right() + 1, "a column between tiles");
    assert_eq!(rects[0].height, rects[1].height, "a row as tall as its tallest");
    assert_eq!(rects[2].y, rects[0].bottom() + 1, "a blank row between rows at regular");
    assert_eq!(
        tiles()[0].height(),
        9,
        "the box, caption, name, status, figure, detail, freshness and series"
    );
}

#[test]
fn a_short_row_keeps_its_places_unless_fill_and_columns_caps_it() {
    let look = look();
    let two = || StatusWall::new(&look, tiles().into_iter().take(2)).tile_size(TileSize::Md);
    assert_eq!(two().columns(120), 4, "the empty places kept");
    let kept = two().layout(Rect::new(0, 0, 120, 40));
    assert_eq!(kept[0].width, 29);
    assert_eq!(two().fill(true).columns(120), 2, "the two share the row");
    let filled = two().fill(true).layout(Rect::new(0, 0, 120, 40));
    assert_eq!(filled[0].width, 59);
    assert_eq!(filled[1].right(), 119);
    let capped = StatusWall::new(&look, tiles()).tile_size(TileSize::Md).max_columns(3);
    assert_eq!(capped.columns(120), 3, "at most three");
    assert_eq!(capped.columns(80), 2, "fewer where narrow");
    let rects = capped.layout(Rect::new(0, 0, 120, 60));
    assert_eq!(rects[3].x, 0, "the fourth on the next row");
    assert_eq!(rects[0].width, 39);
}

#[test]
fn detail_lines_lets_the_detail_wrap_before_it_is_cut() {
    let look = look();
    let g = look.glyphs();
    let detail = "Slow answers since 14:12 on the replica in the north hall";
    let one = StatusTile::new("harbor", WallStatus::Degraded).detail(detail);
    let two = one.clone().detail_lines(2);
    assert_eq!(one.height_at(24), 5, "the box, name, status and one line of detail");
    assert_eq!(two.height_at(24), 6, "a second line of detail");
    assert_eq!(two.height_at(200), 5, "one line where it fits");
    let wall = StatusWall::new(&look, [two]).tile_size(TileSize::Sm);
    let mut st = WallState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 24, 8));
    (&wall).render(Rect::new(0, 0, 24, 8), &mut buf, &mut st);
    assert_eq!(st.tiles()[0].height, 6);
    // 20 columns of room: the first line whole, the second cut with the ellipsis.
    assert_eq!(
        row(&buf, 3).trim_matches(|c| c == ' ' || c == '│'),
        "Slow answers since"
    );
    let second = row(&buf, 4);
    assert!(second.contains(g.ellipsis), "{second}");
    assert!(
        second
            .trim_matches(|c| c == ' ' || c == '│')
            .starts_with("14:12 on the")
    );
}

#[test]
fn a_tile_draws_its_status_rule_dot_word_figure_and_series() {
    let look = look();
    let g = look.glyphs();
    let wall = StatusWall::new(&look, tiles()).now(NOW);
    let mut st = WallState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 120, 12));
    (&wall).render(Rect::new(0, 0, 120, 12), &mut buf, &mut st);
    let r = st.tiles()[0];
    assert_eq!(buf[(2, 0)].symbol(), g.heavy_rule);
    assert_eq!(buf[(2, 0)].fg, look.terminal(look.color("good")));
    assert_eq!(
        buf[(0, 1)].fg,
        look.terminal(look.paint("status-wall.base.up.tile", "edge").unwrap())
    );
    assert_eq!(row(&buf, 1)[..20].trim(), "│ Postgres");
    assert_eq!(buf[(2, 3)].symbol(), g.status_dot);
    assert!(row(&buf, 3).contains("Up"));
    assert_eq!(buf[(4, 3)].fg, look.terminal(look.color("good-ink")));
    assert!(row(&buf, 4).contains("12 ms"));
    // The series on the last row inside, flush with the sides.
    let foot = r.bottom() - 2;
    assert_eq!(buf[(1, foot)].symbol(), g.spark[0]);
    assert_eq!(buf[(r.right() - 2, foot)].symbol(), g.spark[7]);
    assert!(row(&buf, foot - 1).contains("Live"));
    // The glow under the head.
    assert_eq!(
        buf[(5, 1)].bg,
        look.terminal(look.paint("status-wall.base.up.glow", "ground").unwrap())
    );
    // Unknown: no rule, a hollow dot.
    let u = st.tiles()[3];
    assert_eq!(buf[(u.x + 2, u.y)].symbol(), look.box_glyphs("radius-surface").across);
    let text = snapshot::text(&buf);
    assert!(text.contains(&format!("{} Unknown", g.dot_hollow)));
}

#[test]
fn a_wall_of_controls_tabs_through_its_tiles_and_presses_them() {
    let look = look();
    let wall = StatusWall::new(&look, tiles()).selectable(true);
    let mut st = WallState::default();
    assert_eq!(wall.handle(&mut st, key(Key::Tab)), WallEvent::Moved);
    assert_eq!(st.focus, Some(0));
    assert_eq!(wall.tip(&st).as_deref(), Some("harbor, Up, 12 ms, Replication in step"));
    assert_eq!(wall.handle(&mut st, key(Key::Enter)), WallEvent::Select(0));
    for _ in 0..3 {
        wall.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(
        wall.handle(&mut st, key(Key::Tab)),
        WallEvent::Ignored,
        "focus handed on"
    );
    assert_eq!(st.focus, None);
    wall.handle(&mut st, key(Key::BackTab));
    assert_eq!(st.focus, Some(3));
    let mut buf = Buffer::empty(Rect::new(0, 0, 120, 12));
    st.focus = Some(1);
    (&wall).render(Rect::new(0, 0, 120, 12), &mut buf, &mut st);
    let r = st.tiles()[1];
    assert_eq!(buf[(r.x, r.y + 1)].fg, look.terminal(look.color("ring")));
    assert_eq!(wall.pointer(&mut st, press(r.x + 3, r.y + 2)), WallEvent::Select(1));
}

// Run timeline.

fn lanes() -> Vec<TimelineLane> {
    let now = NOW as i64;
    vec![
        TimelineLane::new("nightly-export", "nightly-export")
            .detail("Every night")
            .runs([
                TimelineRun::new("n1", now - 4 * HOUR)
                    .end(now - 3 * HOUR)
                    .status("failed"),
                TimelineRun::new("n2", now + 2 * HOUR),
            ]),
        TimelineLane::new("sync-inventory", "sync-inventory").runs([
            TimelineRun::new("s1", now - HOUR).status("succeeded"),
            TimelineRun::new("s2", now + HOUR),
            TimelineRun::new("s3", now + 3 * HOUR),
        ]),
        TimelineLane::new("total", "Running at once").total(true),
    ]
}

fn timeline(look: &Look) -> RunTimeline<'_> {
    let now = NOW as i64;
    RunTimeline::new(look, lanes(), now - 6 * HOUR, now + 6 * HOUR)
        .time_zone("UTC")
        .now(now)
        .selectable(true)
}

#[test]
fn shift_amounts_read_as_the_spec_writes_them() {
    assert_eq!(format_shift(0), "+0m");
    assert_eq!(format_shift(2 * HOUR), "+2h");
    assert_eq!(format_shift(-(30 * HOUR)), "-1d 6h");
    assert_eq!(format_shift(45 * MIN), "+45m");
}

#[test]
fn the_timeline_draws_its_legend_ruler_and_lanes() {
    let look = look();
    let g = look.glyphs();
    let tl = timeline(&look);
    assert_eq!(tl.height(100), 2 + 2 + 2 + 2 + 1 + 1 + 2);
    let mut st = TimelineState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 100, tl.height(100)));
    (&tl).render(buf.area, &mut buf, &mut st);
    let text = snapshot::text(&buf);
    assert!(row(&buf, 1).contains("failed"), "{text}");
    assert!(row(&buf, 1).contains("Scheduled"));
    assert!(row(&buf, 3).contains(" NOW "), "{text}");
    assert!(row(&buf, 3).contains("10:00"), "{text}");
    assert!(row(&buf, 5).contains("nightly-export"));
    // The failed run is a bar; the upcoming run a hollow mark; the now line down the lanes.
    let failed = look.color("status-failed");
    assert!((0..100).any(|x| buf[(x, 5)].symbol() == g.heavy_rule && buf[(x, 5)].fg == look.terminal(failed)));
    assert!(row(&buf, 5).contains(g.dot_hollow));
    let primary = look.terminal(look.color("primary"));
    assert!((0..100).any(|x| buf[(x, 6)].fg == primary && buf[(x, 6)].symbol() == "│"));
    // 100 columns is from 640 px: the names' column is 23 wide.
    assert_eq!(st.track().0, 1 + 23);
}

#[test]
fn ticks_fit_the_width_and_label_days_at_midnight() {
    let look = look();
    let tl = timeline(&look);
    assert_eq!(tl.step(76), 2 * HOUR);
    assert_eq!(tl.step(20), 6 * HOUR);
    let midnight = 1_794_873_600_000;
    assert_eq!(tl.tick_label(midnight, HOUR), "Nov 17");
    assert_eq!(tl.tick_label(NOW as i64, HOUR), "14:00");
    let oslo = timeline(&look).utc_offset(60);
    assert_eq!(oslo.tick_label(NOW as i64, HOUR), "15:00");
}

#[test]
fn a_named_zone_writes_the_ticks_on_its_clock() {
    let look = look();
    let oslo = timeline(&look).time_zone("Europe/Oslo");
    assert_eq!(oslo.tick_label(NOW as i64, HOUR), "15:00");
    // A name the database does not know leaves the zone as it was.
    let kept = timeline(&look).time_zone("Nowhere/Tidevann");
    assert_eq!(kept.tick_label(NOW as i64, HOUR), "14:00");
    // Summer in Oslo is two hours ahead: the zone's own clock, not a fixed offset.
    let july = 1_784_116_800_000;
    assert_eq!(oslo.tick_label(july, HOUR), "14:00");
    // The ruler's ticks stand at the zone's even hours: an hour earlier than UTC's.
    let ruler = |tl: &RunTimeline| {
        let mut buf = Buffer::empty(Rect::new(0, 0, 100, tl.height(100)));
        tl.render(buf.area, &mut buf, &mut TimelineState::default());
        row(&buf, 3)
    };
    let (utc, local) = (ruler(&timeline(&look)), ruler(&oslo));
    let at = |r: &str| r.find("10:00").expect("a 10:00 tick");
    assert!(at(&local) < at(&utc), "{utc}\n{local}");
}

#[test]
fn the_legend_wraps_and_the_lanes_stand_under_it() {
    let look = look();
    let now = NOW as i64;
    let states = [
        "succeeded",
        "failed",
        "running",
        "queued",
        "cancelled",
        "completed_with_errors",
    ];
    let lane = TimelineLane::new("sync-inventory", "sync-inventory").runs(
        states
            .iter()
            .enumerate()
            .map(|(k, s)| TimelineRun::new(format!("s{k}"), now - (k as i64 + 1) * HOUR).status(*s))
            .chain([TimelineRun::new("up", now + 2 * HOUR)]),
    );
    let tl = RunTimeline::new(&look, [lane], now - 8 * HOUR, now + 4 * HOUR)
        .time_zone("UTC")
        .now(now)
        .selected(Some("sync-inventory"))
        .shiftable(true);
    // Wide: the entries on one row, the hint on a row of its own at its end.
    let wide = tl.height(120);
    let mut buf = Buffer::empty(Rect::new(0, 0, 120, wide));
    let mut st = TimelineState::default();
    (&tl).render(buf.area, &mut buf, &mut st);
    let text = snapshot::text(&buf);
    assert!(row(&buf, 1).contains("Scheduled"), "{text}");
    assert!(row(&buf, 2).trim_end().ends_with("shift them │"), "{text}");
    assert_eq!(wide, 2 + 2 + 1 + 2 + 1);
    assert!(row(&buf, 4).contains(" NOW "), "{text}");
    assert!(row(&buf, 6).contains("sync-inventory"), "{text}");
    // Narrow: no hint below 640 px, the entries wrapping onto three rows; nothing is dropped.
    let narrow = tl.height(40);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, narrow));
    (&tl).render(buf.area, &mut buf, &mut st);
    let text = snapshot::text(&buf);
    let legend: String = (1..4).map(|y| row(&buf, y)).collect();
    for s in states {
        assert!(legend.contains(Status::of(s).words()), "{s}: {text}");
    }
    assert!(legend.contains("Scheduled"), "{text}");
    assert!(!text.contains("Drag the"), "{text}");
    assert_eq!(narrow, 2 + 3 + 1 + 2 + 1, "{text}");
    assert!(row(&buf, 4).contains('├'), "the legend's rule: {text}");
    assert!(row(&buf, 5).contains(" NOW "), "{text}");
    assert!(row(&buf, 7).contains("sync-i"), "{text}");
    // A hint wider than the row wraps between its words.
    let words = TimelineWords {
        hint: "Drag the selected job's upcoming runs sideways to shift every one of them by as much as you drag them"
            .into(),
        ..TimelineWords::default()
    };
    let long = tl.clone().words(words);
    let h = long.height(80);
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, h));
    (&long).render(buf.area, &mut buf, &mut st);
    let text = snapshot::text(&buf);
    assert!(row(&buf, 3).contains("Drag the selected"), "{text}");
    assert!(row(&buf, 4).contains("drag them"), "{text}");
    assert_eq!(h, 2 + 4 + 1 + 2 + 1, "{text}");
}

#[test]
fn lanes_are_chosen_and_the_handle_shifts_the_upcoming_runs() {
    let look = look();
    let tl = timeline(&look);
    let mut st = TimelineState::default();
    assert_eq!(tl.handle(&mut st, key(Key::Tab)), TimelineEvent::Moved);
    assert_eq!(st.focus, TimelineFocus::Lane(0));
    tl.handle(&mut st, key(Key::Tab));
    assert_eq!(
        tl.handle(&mut st, key(Key::Enter)),
        TimelineEvent::Select("sync-inventory".into())
    );
    assert_eq!(
        tl.handle(&mut st, key(Key::Tab)),
        TimelineEvent::Ignored,
        "the total lane is no stop"
    );
    let chosen = timeline(&look)
        .selected(Some("sync-inventory"))
        .shiftable(true)
        .snap(15 * MIN);
    assert!(chosen.has_handle());
    let mut st = TimelineState::default();
    for _ in 0..3 {
        chosen.handle(&mut st, key(Key::Tab));
    }
    assert_eq!(st.focus, TimelineFocus::Handle);
    assert_eq!(chosen.tip(&st).as_deref(), Some("Upcoming runs of sync-inventory"));
    assert_eq!(
        chosen.handle(&mut st, key(Key::Right)),
        TimelineEvent::Shift {
            lane: "sync-inventory".into(),
            by: 15 * MIN
        }
    );
    assert_eq!(
        chosen.handle(&mut st, key(Key::Left)),
        TimelineEvent::Shift {
            lane: "sync-inventory".into(),
            by: -15 * MIN
        }
    );
    // Shift with an arrow, and PageDown and PageUp in any terminal, shift them a tick's step.
    let tick = chosen.step(1);
    assert_eq!(
        chosen.handle(&mut st, KeyPress::shift(Key::Right)),
        TimelineEvent::Shift {
            lane: "sync-inventory".into(),
            by: tick
        }
    );
    assert_eq!(
        chosen.handle(&mut st, key(Key::PageUp)),
        TimelineEvent::Shift {
            lane: "sync-inventory".into(),
            by: tick
        }
    );
    // The runs stay where they are: a shift that would put the first at or before now does nothing.
    let near = timeline(&look)
        .selected(Some("sync-inventory"))
        .shiftable(true)
        .snap(HOUR);
    st.focus = TimelineFocus::Handle;
    assert_eq!(near.handle(&mut st, key(Key::Left)), TimelineEvent::Ignored);
    assert_eq!(
        chosen.shifted_words("sync-inventory", 45 * MIN),
        "Upcoming runs of sync-inventory shifted +45m"
    );
}

#[test]
fn a_drag_carries_the_runs_and_its_release_shifts_them() {
    let look = look();
    let g = look.glyphs();
    let tl = timeline(&look).selected(Some("sync-inventory")).shiftable(true);
    let mut st = TimelineState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 100, tl.height(100)));
    (&tl).render(buf.area, &mut buf, &mut st);
    let h = st.handle().expect("the handle is drawn");
    assert_eq!(buf[(h.x, h.y)].symbol(), g.grip);
    assert_eq!(tl.pointer(&mut st, press(h.x, h.y)), TimelineEvent::Moved);
    let drag = Pointer::new(PointerKind::Drag, Position::new(h.x + 6, h.y));
    assert_eq!(tl.pointer(&mut st, drag), TimelineEvent::Moved);
    let by = st.dragging().expect("dragging");
    assert!(by > 0);
    assert!(tl.tip(&st).unwrap().starts_with("Shift +"));
    (&tl).render(buf.area, &mut buf, &mut st);
    assert!(snapshot::text(&buf).contains(&format!("Shift {}", format_shift(by))));
    let up = Pointer::new(PointerKind::Release, Position::new(h.x + 6, h.y));
    assert_eq!(
        tl.pointer(&mut st, up),
        TimelineEvent::Shift {
            lane: "sync-inventory".into(),
            by
        }
    );
    // Escape puts a drag back.
    tl.pointer(&mut st, press(h.x, h.y));
    tl.pointer(&mut st, drag);
    assert_eq!(tl.handle(&mut st, key(Key::Escape)), TimelineEvent::Moved);
    assert_eq!(st.dragging(), None);
}

#[test]
fn a_press_on_another_lane_chooses_it() {
    let look = look();
    let tl = timeline(&look).selected(Some("nightly-export"));
    let mut st = TimelineState::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 100, tl.height(100)));
    (&tl).render(buf.area, &mut buf, &mut st);
    // The chosen lane's start edge in primary.
    assert_eq!(buf[(1, 5)].symbol(), look.glyphs().focus_mark);
    assert_eq!(
        tl.pointer(&mut st, press(60, 8)),
        TimelineEvent::Select("sync-inventory".into())
    );
    assert_eq!(
        tl.pointer(&mut st, press(60, 5)),
        TimelineEvent::Ignored,
        "not its own track"
    );
    assert_eq!(
        tl.pointer(&mut st, press(60, 10)),
        TimelineEvent::Ignored,
        "never the total lane"
    );
}

// Tour.

fn tour(look: &Look) -> Tour<'_> {
    Tour::new(
        look,
        [
            TourStep::new("Your runs", "Every run of every job."),
            TourStep::new("Export", "Writes the runs to a file.").target(Rect::new(30, 2, 8, 1)),
            TourStep::new("Done", "That is all."),
        ],
    )
}

#[test]
fn the_tour_steps_on_with_enter_and_ends() {
    let look = look();
    let t = tour(&look);
    let mut st = TourState::start();
    assert_eq!(st.focus, TourFocus::Next);
    assert_eq!(t.progress(&st), "1 of 3");
    assert_eq!(t.handle(&mut st, key(Key::Enter)), TourEvent::Step(1));
    assert_eq!(t.tip(&st).as_deref(), Some("Export, 2 of 3"));
    assert_eq!(t.handle(&mut st, key(Key::BackTab)), TourEvent::Moved);
    assert_eq!(st.focus, TourFocus::Back);
    assert_eq!(t.handle(&mut st, key(Key::Enter)), TourEvent::Step(0));
    t.handle(&mut st, key(Key::Enter));
    t.handle(&mut st, key(Key::Enter));
    assert_eq!(
        t.handle(&mut st, key(Key::Enter)),
        TourEvent::OpenChange(false),
        "Done on the last"
    );
    assert!(!st.open);
    let mut st = TourState::start();
    assert_eq!(t.handle(&mut st, key(Key::Escape)), TourEvent::OpenChange(false));
}

#[test]
fn the_tour_dims_all_but_its_target_and_outlines_it() {
    let look = look();
    let t = tour(&look);
    let mut st = TourState::start();
    t.handle(&mut st, key(Key::Enter));
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 24));
    let page = look.terminal(look.color("background"));
    for y in 0..24 {
        for x in 0..80 {
            buf[(x, y)].set_bg(page);
        }
    }
    t.render(buf.area, &mut buf, &mut st);
    let bx = look.box_glyphs("radius-control");
    assert_eq!(buf[(29, 1)].symbol(), bx.top_start);
    assert_eq!(buf[(38, 3)].symbol(), bx.bottom_end);
    assert_eq!(buf[(29, 1)].fg, look.terminal(look.color("primary")));
    assert_eq!(buf[(32, 2)].bg, page, "the target is cut out of the dim");
    assert_ne!(buf[(5, 20)].bg, page, "the page is dimmed");
    let card = st.card();
    assert_eq!(card.y, 5, "a row under the outline");
    assert_eq!(card.width, 38);
    let text = snapshot::text(&buf);
    assert!(text.contains("2 of 3") && text.contains("Skip tour") && text.contains("Back") && text.contains("Next"));
    // A press on Skip tour ends it; the page takes none.
    assert_eq!(t.pointer(&mut st, press(0, 0)), TourEvent::Ignored);
    let skip = (card.x..card.right())
        .find(|&x| buf[(x, card.bottom() - 2)].symbol() == "S")
        .unwrap();
    assert_eq!(
        t.pointer(&mut st, press(skip, card.bottom() - 2)),
        TourEvent::OpenChange(false)
    );
}

#[test]
fn a_step_without_a_target_centers_the_card() {
    let look = look();
    let t = tour(&look);
    let st = TourState::start();
    let c = t.card_area(Rect::new(0, 0, 80, 24), &st);
    assert_eq!(c.x, (80 - c.width) / 2);
    assert_eq!(c.y, (24 - c.height) / 2);
}

#[test]
fn sixteen_colors_keep_the_wall_and_the_timeline_readable() {
    let look = look().with_depth(Depth::Ansi16);
    let wall = StatusWall::new(&look, tiles());
    let mut buf = Buffer::empty(Rect::new(0, 0, 120, 12));
    (&wall).render(Rect::new(0, 0, 120, 12), &mut buf, &mut WallState::default());
    // The glow (`good/10`) is a faint wash in the tile's tone, at rest: the terminal's own ground
    // (`colorDepth.ansi16.faintWash`), the status carried by its edge, dot and series ...
    assert_eq!(
        buf[(5, 1)].bg,
        ratatui::style::Color::Reset,
        "no glow under the caption"
    );
    // ... and the caption reads on it.
    look.finish(&mut buf);
    let cell = &buf[(5, 1)];
    assert_eq!(cell.symbol(), "t", "in Postgres");
    assert!(
        cell.bg == ratatui::style::Color::Reset && cell.fg != cell.bg
            || cell.modifier.contains(ratatui::style::Modifier::REVERSED),
        "the caption reads on the plain ground: {cell:?}"
    );
}
