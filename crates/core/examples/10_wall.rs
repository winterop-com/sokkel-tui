//! 10: a wall in sokkel's frame, full screen from the start (`ShellApp::kiosk`): Tidevann's
//! operations in the kiosk frame (patterns/kiosk). The head holds the mark, the title, two quiet
//! actions and the clock; the counters stand under it; the stage holds the run timeline, the
//! aside the sources as a status wall, and the alert ticker steps along the bottom on the app's
//! clock. Narrow the terminal below 90 columns to see it stack and scroll down.
//!
//! Usage: cargo run --example 10_wall [-- light] [-- --frame <cols> <rows> <out> [keys...]]
//! Keys: Tab moves through the actions (Full screen leaves full screen and comes back to it, Quit
//! the wall quits), then the sources in the aside; PageUp, PageDown, Home and End scroll the aside
//! while a source has focus beside the stage, otherwise a frame taller than the window, and the
//! aside while the frame fits; the wheel scrolls what is under it. Escape leaves full screen, the
//! palette's Full screen goes back; Ctrl+Q quits.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::StatefulWidget;
use sokkel_tui::app::{self, Chrome, Cx, Flow, Ran, ShellApp};
use sokkel_tui::{
    Alert, AlertTicker, AsideWidth, Button, Fact, FocusId, InputKind, KeyPress, Kiosk, KioskEvent, KioskPiece,
    KioskState, Look, NoteTone, Pointer, Rail, RailEntry, RailGroup, RunTimeline, Stat, StatVariant, StatusLine,
    StatusTile, StatusTone, StatusWall, TextRole, TickerState, TileSize, TimelineLane, TimelineRun, TimelineState, Tip,
    TopBar, WallState, WallStatus, snapshot,
};

/// The app's own command that quits, asked for by a press on Quit the wall.
const QUIT: &str = "wall.quit";

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;

/// Nov 17, 14:00 UTC: the wall's day starts here and moves with the runtime's clock.
const START: u64 = 1_794_924_000_000;

struct Wall {
    now: u64,
    kiosk: KioskState,
    sources: WallState,
    timeline: TimelineState,
    ticker: TickerState,
    /// Whether the frame is full screen, as the page last saw it (the page has the whole width).
    full: bool,
    /// The focused action's or source's words, for the status line.
    tip: Option<String>,
    /// The source that had focus last frame, to bring one newly focused into view.
    seen: Option<usize>,
    /// A runtime command asked for (leaving full screen).
    asked: Option<String>,
    quit: bool,
}

fn action(k: usize) -> FocusId {
    FocusId::new("wall.action").child(k as u64)
}

fn source(k: usize) -> FocusId {
    FocusId::new("wall.source").child(k as u64)
}

/// The source with focus, by its place.
fn focused_source(cx: &Cx, n: usize) -> Option<usize> {
    (0..n).find(|k| cx.focus.is(source(*k)))
}

impl Wall {
    fn at(&self) -> u64 {
        START + self.now
    }

    /// The clock as the app writes it: hours, minutes and seconds in UTC.
    fn clock(&self) -> String {
        let s = self.at() / 1000 % 86_400;
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }

    fn actions<'a>(&self, look: &'a Look, cx: &Cx) -> Vec<Button<'a>> {
        let g = look.glyphs();
        let hover = |k: usize| {
            let r = self.kiosk.layout().actions.get(k).and_then(|r| self.kiosk.shown(*r));
            r.zip(cx.hover).is_some_and(|(r, p)| r.contains(p))
        };
        let (glyph, words) = if self.full {
            (g.minimize_2, "Leave full screen")
        } else {
            (g.maximize_2, "Full screen")
        };
        vec![
            Button::icon(look, glyph, words)
                .focused(cx.focus.ring(action(0)))
                .hovered(hover(0)),
            Button::icon(look, g.close, "Quit the wall")
                .focused(cx.focus.ring(action(1)))
                .hovered(hover(1)),
        ]
    }

    fn figures<'a>(&self, look: &'a Look) -> Vec<Stat<'a>> {
        let tile = |label: &str, value: String| Stat::new(look, label, value).variant(StatVariant::Tile);
        let runs = 1284 + self.now / 4000;
        vec![
            tile("Sources up", "3".into()).dot("good"),
            tile("Degraded", "1".into()).dot("warning"),
            tile("Down", "1".into()).dot("critical").emphasis(true),
            tile("Runs today", format!("{},{:03}", runs / 1000, runs % 1000)).note("since midnight"),
            tile("Running", "3".into()).note("now"),
        ]
    }

    fn sources(&self) -> Vec<StatusTile> {
        let at = self.at();
        let wave = |k: usize, base: f64| -> Vec<f64> {
            let t = (self.now / 2000) as usize;
            (0..24)
                .map(|i| base + (((i + t) * 7 + k * 3) % 11) as f64 * 3.0)
                .collect()
        };
        vec![
            StatusTile::new("harbor", WallStatus::Up)
                .caption("Postgres")
                .value("12", Some("ms"))
                .series(wave(0, 10.0))
                .updated_at(at - 2_000),
            StatusTile::new("juniper", WallStatus::Degraded)
                .caption("Queue")
                .value("412", Some("waiting"))
                .series(wave(1, 200.0))
                .updated_at(at - 20_000),
            StatusTile::new("larkspur", WallStatus::Down)
                .caption("Storage")
                .value("0", Some("req/s"))
                .series(wave(2, 0.0))
                .updated_at(START - 7 * 60_000),
            StatusTile::new("send-digest", WallStatus::Up)
                .caption("Mailer")
                .value("98.2", Some("%"))
                .updated_at(at - 3_000),
        ]
    }

    fn timeline<'a>(&self, look: &'a Look) -> RunTimeline<'a> {
        let now = self.at() as i64;
        let day = START as i64;
        let run = |id: &str, at: i64, len: Option<i64>, s: &str| {
            let r = TimelineRun::new(id, day + at).status(s);
            match len {
                Some(l) => r.end(day + at + l),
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
            TimelineLane::new("import-orders", "import-orders").runs([run(
                "i1",
                -2 * HOUR,
                Some(20 * MIN),
                "succeeded",
            )]),
        ];
        RunTimeline::new(look, lanes, day - 12 * HOUR, day + 6 * HOUR)
            .time_zone("UTC")
            .now(now)
    }

    fn ticker<'a>(&self, look: &'a Look) -> AlertTicker<'a> {
        AlertTicker::new(
            look,
            [
                Alert::new("a1", "nightly-export failed on larkspur.example.org: exit code 2")
                    .tone(StatusTone::Critical)
                    .when("2 min ago"),
                Alert::new("a2", "sync-inventory is running slow on juniper")
                    .tone(StatusTone::Warning)
                    .when("9 min ago"),
                Alert::new("a3", "rebuild-index finished on harbor")
                    .tone(StatusTone::Good)
                    .when("14 min ago"),
                Alert::new("a4", "send-digest was rescheduled by grace").when("1 h ago"),
            ],
        )
        .label("Alerts")
        .interval(5000)
        .now(self.now)
    }

    fn press(&mut self, k: usize) {
        match k {
            0 => self.asked = Some("sokkel.kiosk".into()),
            _ => self.quit = true,
        }
    }
}

impl ShellApp for Wall {
    fn kiosk(&self) -> bool {
        true
    }

    fn page_flush(&self) -> bool {
        true
    }

    fn chrome<'a>(&'a self, look: &'a Look) -> Chrome<'a> {
        Chrome {
            rail: Rail::new(look, "T", "Tidevann").groups([RailGroup::new(
                Some("Workspace"),
                [
                    RailEntry::new("Wall").icon("◫").active(),
                    RailEntry::new("Runs").icon("▶"),
                ],
            )]),
            top: TopBar::new(look).trail(["Tidevann", "Wall"]),
            foot: StatusLine::new(look)
                .note("Live", NoteTone::Live)
                .live(true)
                .tip(self.tip.clone().map(|words| Tip { words, shortcut: None }))
                .facts([Fact::labeled("host", "api.example.org").code()])
                .into(),
        }
    }

    fn page(&mut self, f: &mut Frame, page: Rect, cx: &mut Cx) {
        let look = cx.look;
        self.ticker(look).tick(&mut self.ticker, cx.now);
        self.full = page.x == cx.window.x && page.width == cx.window.width;
        let wall = StatusWall::new(look, self.sources())
            .tile_size(TileSize::Sm)
            .selectable(true)
            .now(self.at());
        // A source newly focused (by Tab) comes into view in the aside and the frame.
        let n = wall.tiles().len();
        let focused = focused_source(cx, n);
        self.sources.focus = focused;
        self.sources.keyboard = cx.focus.input_kind() == InputKind::Keyboard;
        if focused != self.seen
            && let Some(r) = focused.and_then(|k| self.sources.tiles().get(k).copied())
        {
            self.kiosk.reveal_in_aside(r);
        }
        self.seen = focused;
        let timeline = self.timeline(look);
        let ticker = self.ticker(look);
        let kiosk = Kiosk::new(look, "Tidevann operations")
            .label("Operations wall")
            .mark(3)
            .actions(self.actions(look, cx))
            .clock(self.clock())
            .figures(self.figures(look))
            .aside(|w| wall.height(w))
            .aside_width(AsideWidth::Lg)
            .foot(1);
        let (sources, lanes, alerts) = (&mut self.sources, &mut self.timeline, &mut self.ticker);
        kiosk.render(page, f.buffer_mut(), &mut self.kiosk, |piece, r, buf| match piece {
            KioskPiece::Mark => {
                let st = TextRole::Label
                    .style(look)
                    .bg(look.token("primary"))
                    .fg(look.token("primary-foreground"));
                buf.set_stringn(r.x, r.y, " T ", r.width as usize, st);
            }
            KioskPiece::Stage => {
                buf.set_style(r, Style::new().bg(look.token("card")));
                let h = timeline.height(r.width).min(r.height);
                StatefulWidget::render(&timeline, Rect { height: h, ..r }, buf, lanes);
            }
            KioskPiece::Aside => StatefulWidget::render(&wall, r, buf, sources),
            KioskPiece::Foot => StatefulWidget::render(&ticker, r, buf, alerts),
        });
        // The actions are the page's stops, in the head's order.
        let shown: Vec<Rect> = self
            .kiosk
            .layout()
            .actions
            .iter()
            .map(|r| self.kiosk.shown(*r).unwrap_or_default())
            .collect();
        for (k, r) in shown.into_iter().enumerate() {
            cx.focus.stop(action(k), r);
        }
        // Then the sources in the aside, where its scroll and the frame's show them.
        let tiles: Vec<Rect> = self.sources.tiles().to_vec();
        for (k, r) in tiles.into_iter().enumerate() {
            cx.focus
                .stop(source(k), self.kiosk.shown_in_aside(r).unwrap_or_default());
        }
        self.tip = (0..2)
            .find(|k| cx.focus.ring(action(*k)))
            .and_then(|k| kiosk.tip(k))
            .or_else(|| focused.and_then(|_| wall.tip(&self.sources)));
    }

    fn key(&mut self, key: KeyPress, cx: &mut Cx) -> Flow {
        if let Some(k) = (0..2).find(|k| cx.focus.is(action(*k)))
            && key.is_press()
        {
            self.press(k);
            if self.quit {
                self.quit = false;
                return Flow::Quit;
            }
            return Flow::Handled;
        }
        // A source takes none of the scrolling keys: they go to the frame, which scrolls the aside
        // while the focus is in it.
        let n = self.sources().len();
        let focus = focused_source(cx, n).map(|_| KioskPiece::Aside);
        let kiosk = Kiosk::new(cx.look, "");
        if kiosk.handle(&mut self.kiosk, key, focus) {
            return Flow::Handled;
        }
        Flow::Ignored
    }

    fn pointer(&mut self, p: Pointer, cx: &mut Cx) {
        let look = cx.look;
        let actions = self.actions(look, cx);
        let kiosk = Kiosk::new(look, "").actions(actions);
        if let KioskEvent::Action(k) = kiosk.pointer(&mut self.kiosk, p) {
            self.press(k);
        }
    }

    fn command(&mut self, id: &str) -> Ran {
        if id == QUIT { Ran::Quit } else { Ran::Done }
    }

    fn take_command(&mut self) -> Option<String> {
        if self.quit {
            self.quit = false;
            return Some(QUIT.into());
        }
        self.asked.take()
    }

    fn tick(&mut self, now: u64) {
        self.now = now;
    }
}

fn wall() -> Wall {
    Wall {
        now: 0,
        kiosk: KioskState::default(),
        sources: WallState::default(),
        timeline: TimelineState::default(),
        ticker: TickerState::default(),
        full: true,
        tip: None,
        seen: None,
        asked: None,
        quit: false,
    }
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(at) = args.iter().position(|a| a == "--frame") {
        let scheme = if args.iter().any(|a| a == "light") {
            sokkel_tui::Scheme::Light
        } else {
            sokkel_tui::Scheme::Dark
        };
        let look = Look::new("tidevann", scheme).expect("tidevann");
        let size = (
            args[at + 1].parse().expect("columns"),
            args[at + 2].parse().expect("rows"),
        );
        let keys: Vec<KeyPress> = args[at + 4..].iter().filter_map(|k| KeyPress::named(k)).collect();
        let buf = app::shot(wall(), look.clone(), size, |_| {}, &keys);
        let out = &args[at + 3];
        std::fs::write(format!("{out}.svg"), snapshot::svg_in(&buf, &look))?;
        std::fs::write(format!("{out}.txt"), snapshot::text(&buf))?;
        return Ok(());
    }
    app::run_shell(wall(), app::look_from_args("tidevann"))
}
