//! The kiosk sheet: the wall's frame (patterns/kiosk) with everything in it (the mark, the title,
//! quiet actions and the clock, the counters, a run timeline on the stage, a status wall in the
//! aside and the alert ticker along the bottom), the frame alone, and a narrow frame stacked, at
//! its top with the ticker held at the foot and scrolled to its end. Each frame is edged here so
//! the sheet shows where it ends; on a wall it fills the window.

use ratatui::{Frame, layout::Rect, style::Style, widgets::StatefulWidget};
use sokkel_tui::{
    Alert, AlertTicker, AsideWidth, Button, Key, KeyPress, Kiosk, KioskPiece, KioskState, Look, RunTimeline, Stat,
    StatVariant, StatusTile, StatusTone, StatusWall, TextRole, TickerState, TileSize, TimelineLane, TimelineRun,
    TimelineState, WallState, WallStatus,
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

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

/// The sheet's edge round a frame `r`, a cell outside it: where a window's edge would be.
fn edge(f: &mut Frame, look: &Look, r: Rect) {
    let o = Rect::new(r.x - 1, r.y - 1, r.width + 2, r.height + 2).intersection(f.area());
    let b = look.box_glyphs("radius-surface");
    let st = Style::new().fg(look.token("border"));
    let buf = f.buffer_mut();
    for x in o.x..o.right() {
        buf[(x, o.y)].set_symbol(b.across).set_style(st);
        buf[(x, o.bottom() - 1)].set_symbol(b.across).set_style(st);
    }
    for y in o.y..o.bottom() {
        buf[(o.x, y)].set_symbol(b.down).set_style(st);
        buf[(o.right() - 1, y)].set_symbol(b.down).set_style(st);
    }
    buf[(o.x, o.y)].set_symbol(b.top_start);
    buf[(o.right() - 1, o.y)].set_symbol(b.top_end);
    buf[(o.x, o.bottom() - 1)].set_symbol(b.bottom_start);
    buf[(o.right() - 1, o.bottom() - 1)].set_symbol(b.bottom_end);
}

/// Tidevann's mark, three columns: its letter on `primary`.
fn mark(look: &Look, r: Rect, buf: &mut ratatui::buffer::Buffer) {
    let st = TextRole::Label
        .style(look)
        .bg(look.token("primary"))
        .fg(look.token("primary-foreground"));
    buf.set_stringn(r.x, r.y, " T ", r.width as usize, st);
}

/// What stands on the stage where an app puts its map: `card`, its words in the middle.
fn stand_in(look: &Look, r: Rect, buf: &mut ratatui::buffer::Buffer) {
    buf.set_style(r, Style::new().bg(look.token("card")));
    let words = "The stage: a map fills it";
    let w = words.len() as u16;
    if r.width >= w && r.height > 0 {
        buf.set_string(
            r.x + (r.width - w) / 2,
            r.y + r.height / 2,
            words,
            TextRole::Help
                .style(look)
                .bg(look.token("card"))
                .fg(look.token("muted-foreground")),
        );
    }
}

fn figures(look: &Look) -> Vec<Stat<'_>> {
    let tile = |label: &str, value: &str| Stat::new(look, label, value).variant(StatVariant::Tile);
    vec![
        tile("Sources up", "3").dot("good"),
        tile("Degraded", "1").dot("warning"),
        tile("Down", "1").dot("critical").emphasis(true),
        tile("Runs today", "1,284").note("since midnight"),
        tile("Running", "3").note("now"),
        tile("Alerts", "5").note("last hour"),
    ]
}

fn sources() -> Vec<StatusTile> {
    let wave = |k: usize, base: f64| -> Vec<f64> {
        (0..24)
            .map(|i| base + ((i * 7 + k * 3) % 11) as f64 * 3.0 + (i as f64 / 3.0))
            .collect()
    };
    vec![
        StatusTile::new("harbor", WallStatus::Up)
            .caption("Postgres")
            .value("12", Some("ms"))
            .series(wave(0, 10.0))
            .updated_at(NOW - 2_000),
        StatusTile::new("juniper", WallStatus::Degraded)
            .caption("Queue")
            .value("412", Some("waiting"))
            .series(wave(1, 200.0))
            .updated_at(NOW - 20_000),
        StatusTile::new("larkspur", WallStatus::Down)
            .caption("Storage")
            .value("0", Some("req/s"))
            .series(wave(2, 0.0))
            .updated_at(NOW - 7 * 60_000),
        StatusTile::new("send-digest", WallStatus::Up)
            .caption("Mailer")
            .value("98.2", Some("%"))
            .updated_at(NOW - 3 * 60_000),
    ]
}

fn alerts() -> Vec<Alert> {
    vec![
        Alert::new("a1", "nightly-export failed on larkspur.example.org: exit code 2")
            .tone(StatusTone::Critical)
            .when("2 min ago"),
        Alert::new("a2", "sync-inventory is running slow on juniper")
            .tone(StatusTone::Warning)
            .when("9 min ago"),
        Alert::new("a3", "rebuild-index finished")
            .tone(StatusTone::Good)
            .when("14 min ago"),
    ]
}

fn timeline(look: &Look) -> RunTimeline<'_> {
    let now = NOW as i64;
    let run = |id: &str, at: i64, len: Option<i64>, s: &str| {
        let r = TimelineRun::new(id, now + at).status(s);
        match len {
            Some(l) => r.end(now + at + l),
            None => r,
        }
    };
    let lanes = vec![
        TimelineLane::new("nightly-export", "nightly-export").runs([
            run("n1", -11 * HOUR, Some(50 * MIN), "succeeded"),
            run("n2", -4 * HOUR, Some(90 * MIN), "failed"),
            run("n3", 3 * HOUR, None, "queued"),
        ]),
        TimelineLane::new("sync-inventory", "sync-inventory").runs(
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
        ]),
    ];
    RunTimeline::new(look, lanes, now - 12 * HOUR, now + 6 * HOUR)
        .time_zone("Europe/Oslo")
        .now(now)
}

fn actions(look: &Look, focus: Option<usize>) -> Vec<Button<'_>> {
    let g = look.glyphs();
    vec![
        Button::icon(look, g.maximize, "Full screen").focused(focus == Some(0)),
        Button::icon(look, g.close, "Leave the wall").focused(focus == Some(1)),
    ]
}

/// The whole wall in `r`: the frame with every piece, the app drawing its own.
fn wall(f: &mut Frame, look: &Look, r: Rect, keys: &[Key], focus: Option<usize>) -> Option<String> {
    let wall = StatusWall::new(look, sources()).tile_size(TileSize::Sm).now(NOW);
    let tl = timeline(look);
    let ticker = AlertTicker::new(look, alerts()).label("Alerts").paused(true).now(NOW);
    let kiosk = Kiosk::new(look, "Tidevann operations")
        .label("Operations wall")
        .mark(3)
        .actions(actions(look, focus))
        .clock("14:00:00")
        .figures(figures(look))
        .aside(|w| wall.height(w))
        .aside_width(AsideWidth::Lg)
        .foot(1);
    let mut state = KioskState::default();
    // Drawn once to know its size, then the keys, then again.
    let (mut ws, mut ts, mut tks) = (WallState::default(), TimelineState::default(), TickerState::default());
    let mut pieces = |piece: KioskPiece, a: Rect, buf: &mut ratatui::buffer::Buffer| match piece {
        KioskPiece::Mark => mark(look, a, buf),
        KioskPiece::Stage => {
            buf.set_style(a, Style::new().bg(look.token("card")));
            let h = tl.height(a.width).min(a.height);
            StatefulWidget::render(&tl, Rect { height: h, ..a }, buf, &mut ts);
        }
        KioskPiece::Aside => StatefulWidget::render(&wall, a, buf, &mut ws),
        KioskPiece::Foot => StatefulWidget::render(&ticker, a, buf, &mut tks),
    };
    kiosk.render(r, f.buffer_mut(), &mut state, &mut pieces);
    if !keys.is_empty() {
        for k in keys {
            kiosk.handle(&mut state, KeyPress::new(*k), None);
        }
        kiosk.render(r, f.buffer_mut(), &mut state, &mut pieces);
    }
    edge(f, look, r);
    focus.and_then(|k| kiosk.tip(k))
}

/// The frame alone: the mark, the title and the clock over a stage that takes the room left.
fn alone(f: &mut Frame, look: &Look, r: Rect) {
    let kiosk = Kiosk::new(look, "Tidevann").mark(3).clock("14:00");
    let mut state = KioskState::default();
    kiosk.render(r, f.buffer_mut(), &mut state, |piece, a, buf| match piece {
        KioskPiece::Mark => mark(look, a, buf),
        KioskPiece::Stage => stand_in(look, a, buf),
        _ => {}
    });
    edge(f, look, r);
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        Style::new().bg(look.token("background")).fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let w = area.width.saturating_sub(4);
    let mut y = area.y + 1;
    heading(f, look, x0, y, "Kiosk");
    y += 2;
    let stacked = Kiosk::stacks(w);
    let r = Rect::new(x0, y + 2, w, 32);
    let tip = wall(f, look, r, &[], Some(1)).unwrap_or_default();
    note(
        f,
        look,
        x0,
        y,
        &if stacked {
            format!("Below md: stacked, the aside under the stage. Focus: {tip}")
        } else {
            format!("From md: the status wall beside the stage, the ticker along the foot. Focus: {tip}")
        },
    );
    y = r.bottom() + 2;

    note(f, look, x0, y, "The frame alone: the stage takes the room left");
    let r = Rect::new(x0, y + 2, w, 13);
    alone(f, look, r);
    y = r.bottom() + 2;

    note(
        f,
        look,
        x0,
        y,
        "60 columns, stacked, at its top: the ticker held at the foot",
    );
    let r = Rect::new(x0, y + 2, 60.min(w), 20);
    wall(f, look, r, &[], None);
    y = r.bottom() + 2;

    note(f, look, x0, y, "60 columns, stacked and scrolled to its end (End)");
    wall(f, look, Rect::new(x0, y + 2, 60.min(w), 20), &[Key::End], None);
}
