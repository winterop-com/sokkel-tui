//! The ops sheet: the parts for watching a system (the freshness marks, the alert ticker, the
//! server menu's faces and its open menu, the server in the status line, the status wall, the run
//! timeline) and the tour over a small page.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{
    Alert, AlertTicker, Button, ButtonVariant, Fact, Freshness, Item, Key, KeyPress, Look, NoteTone, OwnState,
    RunTimeline, ServerCheck, ServerMenu, ServerMenuState, ServerState, StatusLine, StatusTile, StatusTone, StatusWall,
    TextRole, TickerState, TileSize, TimelineFocus, TimelineLane, TimelineRun, TimelineState, Tour, TourState,
    TourStep, WallState, WallStatus, text,
};

/// The sheet's clock: Nov 17, 14:00 UTC.
const NOW: u64 = 1_794_924_000_000;
const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// A note wrapped to `w` columns: the rows it took.
fn note_in(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16, words: &str) -> u16 {
    let lines = text::wrap(words, w as usize);
    for (k, line) in lines.iter().enumerate() {
        note(f, look, x, y + k as u16, line);
    }
    lines.len() as u16
}

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// The freshness marks in each state, a column wide each: the rows they took.
fn freshness(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Freshness");
    y += 2;
    let rows: Vec<(&str, Option<u64>)> = vec![
        ("live", Some(NOW - 2_000)),
        ("recent", Some(NOW - 12_000)),
        ("stale", Some(NOW - 2 * 60_000)),
        ("lost", Some(NOW - 45 * 60_000)),
        ("no reading", None),
    ];
    let per = (w / 18).clamp(1, 5);
    for (k, (what, at)) in rows.into_iter().enumerate() {
        let col = (k as u16 % per) * 18;
        let row = y + (k as u16 / per) * 2;
        let m = Freshness::new(look, at, NOW);
        if row + 1 < f.area().bottom() {
            note(f, look, x + col, row, what);
            f.render_widget(m, Rect::new(x + col, row + 1, 17, 1));
        }
    }
    y += 2 * 5u16.div_ceil(per);
    y - y0
}

fn alerts() -> Vec<Alert> {
    vec![
        Alert::new("a1", "nightly-export failed on harbor.example.org: exit code 2")
            .tone(StatusTone::Critical)
            .when("2 min ago"),
        Alert::new("a2", "sync-inventory is running slow on juniper")
            .tone(StatusTone::Warning)
            .when("9 min ago"),
        Alert::new("a3", "rebuild-index finished")
            .tone(StatusTone::Good)
            .when("14 min ago"),
        Alert::new("a4", "send-digest was rescheduled by grace").when("1 h ago"),
        Alert::new("a5", "import-orders paused for the weekend")
            .tone(StatusTone::Quiet)
            .when("Yesterday"),
    ]
}

fn ticker_state(index: usize, since: Option<u64>, focused: bool, hovered: bool) -> TickerState {
    let mut st = TickerState::default();
    st.index = index;
    st.since = since;
    st.focused = focused;
    st.hovered = hovered;
    st
}

/// The alert ticker: at rest, mid-slide, moved on where motion is reduced, with focus, quiet, and
/// empty. The rows it took.
fn ticker(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Alert ticker");
    y += 2;
    let t = AlertTicker::new(look, alerts()).label("Alerts").now(NOW);
    let slide_ms = look.duration_ms("motion-base");
    let rows: Vec<(String, AlertTicker, TickerState)> = vec![
        ("rest, the first of five".into(), t.clone(), TickerState::default()),
        (
            "moved on: the words stepping in, half way".into(),
            t.clone(),
            ticker_state(1, Some(NOW - slide_ms / 2), false, false),
        ),
        (
            "motion reduced: moved on, swapped in place whole".into(),
            t.clone().reduced_motion(true),
            ticker_state(1, Some(NOW - slide_ms / 2), false, false),
        ),
        {
            let st = ticker_state(2, None, true, false);
            let s = t.clone().selectable(true);
            (format!("focus: {}", s.tip(&st).unwrap_or_default()), s, st)
        },
        (
            "quiet, hovered".into(),
            t.clone().selectable(true),
            ticker_state(4, None, false, true),
        ),
        (
            "empty".into(),
            AlertTicker::new(look, Vec::new()),
            TickerState::default(),
        ),
    ];
    for (what, t, mut st) in rows {
        note(f, look, x, y, &what);
        y += 1;
        if y < f.area().bottom() {
            f.render_stateful_widget(&t, Rect::new(x, y, w, 1), &mut st);
        }
        y += 2;
    }
    y - y0
}

fn server<'a>(look: &'a Look, state: ServerState) -> ServerMenu<'a> {
    ServerMenu::new(look, "harbor", state)
        .version("4.2.1")
        .environment("production")
        .states([OwnState::new("degraded", "Degraded", StatusTone::Warning)])
}

/// The server menu's faces in each state, then the menu open. The rows it took.
fn server_menu(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Server menu");
    y += 2;
    let faces: Vec<(&str, ServerMenu)> = vec![
        ("up", server(look, ServerState::Up)),
        ("down", server(look, ServerState::Down)),
        ("checking", server(look, ServerState::Checking)),
        ("degraded", server(look, ServerState::Own("degraded".into()))),
        ("focus", server(look, ServerState::Up).focused(true)),
        ("hover", server(look, ServerState::Up).hovered(true)),
        ("narrow", server(look, ServerState::Up).narrow(true)),
        ("quiet, up", server(look, ServerState::Up).quiet(true)),
        ("quiet, down", server(look, ServerState::Down).quiet(true)),
    ];
    let mut fx = x + 1;
    for (what, m) in &faces {
        let fw = m.face_width().max(what.len() as u16) + 2;
        if fx + fw > x + w {
            fx = x + 1;
            y += 3;
        }
        note(f, look, fx, y, what);
        let mut st = ServerMenuState::default();
        if y + 1 < f.area().bottom() {
            f.render_stateful_widget(m, Rect::new(fx, y + 1, m.face_width(), 1), &mut st);
        }
        fx += fw + 1;
    }
    y += 3;
    let focused = server(look, ServerState::Up)
        .focused(true)
        .checked_ago("2 minutes ago")
        .checks([
            ServerCheck::new("api", ServerState::Up),
            ServerCheck::new("queue", ServerState::Own("degraded".into())).detail("412 waiting"),
        ]);
    y += note_in(
        f,
        look,
        x,
        y,
        w,
        &format!("tip: {}", focused.tip(&ServerMenuState::default()).unwrap_or_default()),
    ) + 1;

    // Open, with its facts, checks, Check again and an item of the app's, the highlight moved.
    note(f, look, x, y, "open, the highlight on the app's item");
    y += 1;
    let open = server(look, ServerState::Own("degraded".into()))
        .facts(["harbor.example.org", "Serves juniper and larkspur"])
        .checks([
            ServerCheck::new("api", ServerState::Up),
            ServerCheck::new("queue", ServerState::Own("degraded".into())).detail("412 waiting"),
            ServerCheck::new("storage", ServerState::Up),
        ])
        .on_check(true)
        .items([Item::new("Open the server's page")]);
    let mut st = ServerMenuState::default();
    open.handle(&mut st, KeyPress::new(Key::Enter));
    open.handle(&mut st, KeyPress::new(Key::Down));
    let fwid = open.face_width();
    let anchor = Rect::new(x + 36.min(w.saturating_sub(fwid)), y, fwid, 1);
    if y < f.area().bottom() {
        f.render_stateful_widget(&open, anchor, &mut st);
    }
    let window = Rect::new(x, f.area().y, w, f.area().height);
    let menu = open.menu_area(window, anchor);
    open.render_menu(window, anchor, f.buffer_mut(), &mut st);
    y = menu.bottom() + 1;

    // The server among the status line's facts: the dot alone while well or asked, its state's
    // words after the name while not; the last one cut short alone in a narrow strip.
    note(f, look, x, y, "status line: up, down, checking, degraded, cut short");
    y += 1;
    let degraded = || [OwnState::new("degraded", "Degraded", StatusTone::Warning)];
    for state in [
        ServerState::Up,
        ServerState::Down,
        ServerState::Checking,
        ServerState::Own("degraded".into()),
    ] {
        let foot = StatusLine::new(look).note("Live", NoteTone::Live).live(true).facts([
            Fact::server("harbor.example.org", state).code().states(degraded()),
            Fact::labeled("?", "Shortcuts"),
        ]);
        if y + 1 < f.area().bottom() {
            f.render_widget(&foot, Rect::new(x, y, w, 2));
        }
        y += 2;
    }
    let alone = StatusLine::new(look).facts([Fact::server("harbor.example.org", ServerState::Down).code()]);
    if y + 1 < f.area().bottom() {
        f.render_widget(&alone, Rect::new(x, y, 30.min(w), 2));
    }
    y + 2 - y0
}

fn tiles() -> Vec<StatusTile> {
    let wave = |k: usize, base: f64| -> Vec<f64> {
        (0..24)
            .map(|i| base + ((i * 7 + k * 3) % 11) as f64 * 3.0 + (i as f64 / 3.0))
            .collect()
    };
    vec![
        StatusTile::new("harbor", WallStatus::Up)
            .caption("Postgres")
            .value("12", Some("ms"))
            .detail("Replication in step")
            .series(wave(0, 10.0))
            .updated_at(NOW - 2_000),
        StatusTile::new("juniper", WallStatus::Degraded)
            .caption("Queue")
            .value("412", Some("waiting"))
            .detail("Workers behind since 13:40")
            .series(wave(1, 200.0))
            .updated_at(NOW - 20_000),
        StatusTile::new("larkspur", WallStatus::Down)
            .caption("Object storage")
            .flag("Simulated")
            .value("0", Some("req/s"))
            .detail("Not answering on larkspur.example.org since the move to the north hall")
            .detail_lines(2)
            .series(wave(2, 0.0))
            .updated_at(NOW - 7 * 60_000),
        StatusTile::new("sync-inventory", WallStatus::Unknown)
            .caption("Feed")
            .detail("No reading yet"),
        StatusTile::new("send-digest", WallStatus::Up)
            .caption("Mailer")
            .value("98.2", Some("%"))
            .series([5.0, 5.0, 5.0])
            .updated_at(NOW - 3 * 60_000)
            .selected(true),
    ]
}

/// The status wall: five sources, keyboard focus on the second (a short last row keeps its empty
/// places); two sources with `fill`, sharing the row; the five at most three to a row. The rows
/// it took.
fn wall(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Status wall");
    y += 2;
    let wall = StatusWall::new(look, tiles())
        .tile_size(TileSize::Md)
        .now(NOW)
        .selectable(true);
    let mut st = WallState::default();
    wall.handle(&mut st, KeyPress::new(Key::Tab));
    wall.handle(&mut st, KeyPress::new(Key::Tab));
    y += note_in(
        f,
        look,
        x,
        y,
        w,
        &format!("focus on the second: {}", wall.tip(&st).unwrap_or_default()),
    );
    let h = wall.height(w);
    if y + h <= f.area().bottom() {
        f.render_stateful_widget(&wall, Rect::new(x, y, w, h), &mut st);
    }
    y += h + 1;
    let fill = StatusWall::new(look, tiles().into_iter().take(2))
        .tile_size(TileSize::Sm)
        .now(NOW)
        .fill(true);
    note(f, look, x, y, "fill: two small tiles share the row");
    y += 1;
    let h = fill.height(w);
    if y + h <= f.area().bottom() {
        f.render_stateful_widget(&fill, Rect::new(x, y, w, h), &mut WallState::default());
    }
    y += h + 1;
    let capped = StatusWall::new(look, tiles())
        .tile_size(TileSize::Sm)
        .now(NOW)
        .max_columns(3);
    note(
        f,
        look,
        x,
        y,
        "columns 3: at most three small tiles to a row, fewer when narrow",
    );
    y += 1;
    let h = capped.height(w);
    if y + h <= f.area().bottom() {
        f.render_stateful_widget(&capped, Rect::new(x, y, w, h), &mut WallState::default());
    }
    y + h - y0
}

fn lanes() -> Vec<TimelineLane> {
    let now = NOW as i64;
    let run = |id: &str, at: i64, len: Option<i64>, s: &str| {
        let r = TimelineRun::new(id, now + at).status(s);
        match len {
            Some(l) => r.end(now + at + l),
            None => r,
        }
    };
    vec![
        TimelineLane::new("nightly-export", "nightly-export")
            .detail("Every night at 02:00")
            .runs([
                run("n1", -11 * HOUR, Some(50 * MIN), "succeeded"),
                run("n2", -4 * HOUR, Some(90 * MIN), "failed"),
                run("n3", 3 * HOUR, None, "queued"),
            ]),
        TimelineLane::new("sync-inventory", "sync-inventory")
            .detail("Hourly")
            .runs(
                (-11..6)
                    .map(|h| {
                        let s = if h == -3 { "completed_with_errors" } else { "succeeded" };
                        run(&format!("s{h}"), h * HOUR + 40 * MIN, None, s)
                    })
                    .collect::<Vec<_>>(),
            ),
        TimelineLane::new("rebuild-index", "rebuild-index").runs([
            run("r1", -8 * HOUR, Some(3 * HOUR), "succeeded"),
            run("r2", -30 * MIN, Some(60 * MIN), "running"),
            run("r0", -11 * HOUR + 30 * MIN, None, "cancelled"),
        ]),
        TimelineLane::new("total", "Running at once")
            .total(true)
            .detail("Most: 3"),
    ]
}

/// The run timeline: the hourly lane chosen, keyboard focus on its handle. The rows it took.
fn timeline(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Run timeline");
    y += 2;
    let now = NOW as i64;
    let tl = RunTimeline::new(look, lanes(), now - 12 * HOUR, now + 6 * HOUR)
        .time_zone("Europe/Oslo")
        .now(now)
        .selected(Some("sync-inventory"))
        .selectable(true)
        .shiftable(true);
    // Tab to the handle: the first lane's name, the chosen lane's, then its handle.
    let mut st = TimelineState::default();
    for _ in 0..3 {
        tl.handle(&mut st, KeyPress::new(Key::Tab));
    }
    debug_assert_eq!(st.focus, TimelineFocus::Handle);
    note(
        f,
        look,
        x,
        y,
        &format!("focus on the handle: {}", tl.tip(&st).unwrap_or_default()),
    );
    y += 1;
    let h = tl.height(w);
    if y + h <= f.area().bottom() {
        f.render_stateful_widget(&tl, Rect::new(x, y, w, h), &mut st);
    }
    y + h - y0
}

/// The tour over a small page: its second step, its target the page's Export button.
fn tour(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Tour");
    y += 2;
    let page = Rect::new(x, y, w.min(60), 16);
    if page.bottom() > f.area().bottom() {
        return page.bottom() - y0;
    }
    let buf = f.buffer_mut();
    let edge = look.token("border");
    for k in 0..page.width {
        buf[(page.x + k, page.y)].set_symbol(look.glyphs().rule).set_fg(edge);
    }
    buf.set_string(
        page.x + 1,
        page.y + 1,
        "Runs",
        TextRole::PageTitle.style(look).fg(look.token("foreground")),
    );
    buf.set_string(
        page.x + 1,
        page.y + 2,
        "nightly-export, sync-inventory and rebuild-index today",
        TextRole::Help.style(look).fg(look.token("muted-foreground")),
    );
    let export = Button::new(look, "Export").variant(ButtonVariant::Outline);
    let target = Rect::new(page.right() - export.width() - 2, page.y + 1, export.width(), 1);
    f.render_widget(&export, target);
    let tour = Tour::new(
        look,
        [
            TourStep::new("Your runs", "Every run of every job, the latest first."),
            TourStep::new(
                "Export",
                "Writes the runs you see to a file: the filter and the order as they stand.",
            )
            .target(target),
            TourStep::new("Done", "That is all there is to it."),
        ],
    );
    let mut st = TourState::start();
    tour.handle(&mut st, KeyPress::new(Key::Enter));
    tour.render(page, f.buffer_mut(), &mut st);
    page.bottom() - y0
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let mut y = area.y + 1;
    let w = area.width.saturating_sub(4);
    let wide = area.width >= 100;
    if wide {
        let col = (w - 2) / 2;
        let a = freshness(f, look, x0, y, col);
        let b = ticker(f, look, x0, y + a + 1, col);
        let c = server_menu(f, look, x0 + col + 2, y, col);
        y += (a + 1 + b).max(c) + 1;
    } else {
        y += freshness(f, look, x0, y, w) + 1;
        y += ticker(f, look, x0, y, w) + 1;
        y += server_menu(f, look, x0, y, w) + 1;
    }
    y += wall(f, look, x0, y, w) + 1;
    y += timeline(f, look, x0, y, w) + 1;
    tour(f, look, x0, y, w);
}
