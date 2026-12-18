//! The plots sheet: the chart's kinds of the later round as chart's cells would read them:
//! a scatter with named axes and a hidden group, histograms of one and of two
//! groups, box plots up and along, bullets along and up (proposals c98, c99); a range, a fan with
//! its truth and a mark, a stream, a two-axis chart, linked panels with one hanging, a candlestick
//! with its volume and an average, zoomed to its last ten days, the zoom's slider under it with
//! the window's first end focused (proposals c100, c101); a calendar of one month and of three;
//! then what the status line says for each, and the window.

use ratatui::{Frame, layout::Rect, widgets::Widget};
use sokkel_tui::{
    Bins, Candle, ChartBand, ChartKind, ChartLine, ChartMark, ChartPanel, ChartZoom, DashboardPanel, LinkedPanel, Look,
    Points, Series, TextRole, Threshold, ZoomEnd, text,
};

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        let room = f.area().right().saturating_sub(x) as usize;
        f.buffer_mut()
            .set_string(x, y, text::truncate(words, room, look.glyphs().ellipsis), style);
    }
}

const JOBS: [&str; 5] = [
    "nightly-export",
    "sync-inventory",
    "rebuild-index",
    "send-digest",
    "import-orders",
];
const PROJECTS: [&str; 3] = ["harbor", "juniper", "larkspur"];

/// A steady spread of figures: `n` of them around `middle`, `width` across, the same every run.
fn figures(seed: u64, n: usize, middle: f64, width: f64) -> Vec<f64> {
    let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let a = ((s >> 33) % 1000) as f64 / 1000.0;
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let b = ((s >> 33) % 1000) as f64 / 1000.0;
            // Two draws averaged lean to the middle, as durations do.
            (middle + (a + b - 1.0) * width).max(0.0)
        })
        .collect()
}

fn panel<'a>(look: &'a Look, title: &str, subtitle: &str) -> DashboardPanel<'a> {
    DashboardPanel::new(look, title).subtitle(subtitle.to_string())
}

/// The panels, each with the category or point its status line is said for.
fn plots(look: &Look) -> Vec<(ChartPanel<'_>, usize)> {
    let mut out = Vec::new();
    let groups = PROJECTS.iter().enumerate().map(|(k, p)| {
        let rows = figures(k as u64 + 1, 14, 40.0 + 20.0 * k as f64, 36.0);
        let at: Vec<(f64, f64)> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| (*r, r * (0.2 + 0.05 * k as f64) + (i % 4) as f64))
            .collect();
        Points::new(*p, at)
    });
    out.push((
        ChartPanel::new(
            panel(look, "Duration against rows", "import-orders"),
            ChartKind::Scatter,
            [""; 0],
        )
        .points(groups)
        .axis_names(Some("rows (thousands)"), Some("minutes"))
        .hidden(["larkspur"]),
        3,
    ));
    out.push((
        ChartPanel::new(panel(look, "Run durations", "this week"), ChartKind::Histogram, [""; 0])
            .series([Series::new("runs", figures(7, 160, 30.0, 26.0))])
            .bins(Bins::Width(5.0)),
        4,
    ));
    out.push((
        ChartPanel::new(
            panel(look, "Durations by day", "two groups"),
            ChartKind::Histogram,
            [""; 0],
        )
        .series([
            Series::new("today", figures(8, 60, 24.0, 18.0)),
            Series::new("yesterday", figures(9, 60, 32.0, 18.0)),
        ])
        .bins(Bins::Count(6)),
        2,
    ));
    let mut spread: Vec<Vec<f64>> = (0..5)
        .map(|j| figures(20 + j as u64, 30, 12.0 + 6.0 * j as f64, 10.0 + 2.0 * j as f64))
        .collect();
    spread[2].extend([72.0, 4.0]);
    out.push((
        ChartPanel::new(panel(look, "Duration by job", "minutes"), ChartKind::Boxplot, JOBS)
            .samples(spread)
            .unit("min"),
        2,
    ));
    let mut along: Vec<Vec<f64>> = (0..3)
        .map(|j| figures(30 + j as u64, 40, 200.0 + 60.0 * j as f64, 120.0))
        .collect();
    along[0].push(520.0);
    out.push((
        ChartPanel::new(panel(look, "Queue wait", "seconds"), ChartKind::Boxplot, PROJECTS)
            .samples(along)
            .series([Series::new("wait", []).color("chart-4")])
            .horizontal(true),
        0,
    ));
    let bands = || {
        [
            Threshold::new(None, "muted-foreground").label("poor"),
            Threshold::new(Some(60.0), "muted-foreground").label("fair"),
            Threshold::new(Some(85.0), "muted-foreground").label("good"),
        ]
    };
    out.push((
        ChartPanel::new(
            panel(look, "Orders imported", "per minute"),
            ChartKind::Bullet,
            PROJECTS,
        )
        .series([
            Series::new("imported", [72.0, 91.5, 48.0]),
            Series::new("target", [80.0, 90.0, 70.0]),
        ])
        .thresholds(bands())
        .decimals(1)
        .hidden(["fair"]),
        1,
    ));
    out.push((
        ChartPanel::new(panel(look, "Orders imported", "standing"), ChartKind::Bullet, PROJECTS)
            .series([
                Series::new("imported", [72.0, 91.5, 48.0]).color("chart-3"),
                Series::new("target", [80.0, 90.0, 70.0]),
            ])
            .thresholds(bands())
            .horizontal(false)
            .legend_focus(Some(1)),
        2,
    ));
    let hours: Vec<String> = (0..12).map(|h| format!("{:02}", h * 2)).collect();
    let middle: Vec<f64> = (0..12)
        .map(|h| 18.0 + 10.0 * ((h as f64) / 2.0).sin() + h as f64)
        .collect();
    out.push((
        ChartPanel::new(panel(look, "Duration by hour", "10th to 90th"), ChartKind::Range, hours)
            .series([Series::new("harbor", middle.clone())])
            .bands([ChartBand::new(
                "harbor",
                "10-90",
                middle.iter().map(|m| Some(m - 6.0 - (m / 8.0))),
                middle.iter().map(|m| Some(m + 8.0 + (m / 6.0))),
            )])
            .unit("min"),
        5,
    ));
    let days: Vec<String> = (1..=14).map(|d| format!("{d}")).collect();
    let truth: Vec<f64> = (0..14)
        .map(|d| 40.0 + 6.0 * ((d as f64) * 0.9).sin() + d as f64)
        .collect();
    let forecast = |d: usize, k: f64| (d >= 7).then_some(47.0 + (d as f64 - 7.0) * 1.5 + k * (d as f64 - 6.0) * 1.6);
    out.push((
        ChartPanel::new(
            panel(look, "Queue forecast", "sync-inventory"),
            ChartKind::Fan,
            days.clone(),
        )
        .series([Series {
            name: "queue".into(),
            values: (0..14).map(|d| forecast(d, 0.0)).collect(),
            color: Some("chart-3".into()),
            dashed: false,
        }])
        .bands([
            ChartBand::new(
                "queue",
                "5-95",
                (0..14).map(|d| forecast(d, -2.0)),
                (0..14).map(|d| forecast(d, 2.0)),
            ),
            ChartBand::new(
                "queue",
                "25-75",
                (0..14).map(|d| forecast(d, -0.8)),
                (0..14).map(|d| forecast(d, 0.8)),
            ),
        ])
        .history([Series {
            name: "queue".into(),
            values: (0..14).map(|d| (d < 7).then_some(truth[d])).collect(),
            color: None,
            dashed: false,
        }])
        .observed([Series {
            name: "queue".into(),
            values: (0..14).map(|d| (7..11).contains(&d).then_some(truth[d])).collect(),
            color: None,
            dashed: false,
        }])
        .marks([ChartLine::new(6.0).label("forecast")]),
        9,
    ));
    let states = [
        ("succeeded", "status-succeeded", 60.0),
        ("failed", "status-failed", 9.0),
        ("cancelled", "status-cancelled", 5.0),
        ("running", "status-running", 14.0),
    ];
    out.push((
        ChartPanel::new(
            panel(look, "Runs by state", "two weeks"),
            ChartKind::Stream,
            days.clone(),
        )
        .series(states.iter().enumerate().map(|(k, (name, token, base))| {
            Series::new(
                *name,
                (0..14).map(move |d| base * (1.0 + 0.5 * ((d as f64 * 0.7 + k as f64).sin()))),
            )
            .color(*token)
        })),
        4,
    ));
    out.push((
        ChartPanel::new(
            panel(look, "Runs and failure rate", "this week"),
            ChartKind::Dual,
            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        )
        .series([
            Series::new("runs", [132.0, 146.0, 130.0, 150.0, 141.0, 63.0, 49.0]),
            Series::new("failure rate", [6.1, 9.6, 16.9, 4.0, 6.4, 3.2, 2.0]).color("status-failed"),
        ])
        .right_unit("%"),
        2,
    ));
    out.push((
        ChartPanel::new(panel(look, "Harbor's queue", "linked"), ChartKind::Linked, days.clone())
            .series([
                Series::new("queued", truth.clone()).color("chart-2"),
                Series::new("workers", (0..14).map(|d| 8.0 + ((d * 5) % 7) as f64)).color("chart-4"),
                Series::new("failed", (0..14).map(|d| ((d * 3) % 5) as f64)).color("status-failed"),
            ])
            .panels([
                (
                    "queued",
                    LinkedPanel {
                        mark: ChartMark::Area,
                        hang: false,
                        weight: 2.0,
                    },
                ),
                (
                    "failed",
                    LinkedPanel {
                        mark: ChartMark::Bar,
                        hang: true,
                        weight: 1.0,
                    },
                ),
            ]),
        3,
    ));
    let candles = (0..14).map(|d| {
        let open = truth[d];
        let close = truth[(d + 1) % 14];
        Some(
            Candle::new(
                open,
                open.max(close) + 3.0 + (d % 3) as f64,
                open.min(close) - 2.0 - (d % 2) as f64,
                close,
            )
            .volume(80.0 + ((d * 37) % 60) as f64),
        )
    });
    out.push((
        ChartPanel::new(
            panel(look, "Queue depth by day", "open, high, low, close"),
            ChartKind::Candlestick,
            days,
        )
        .candles(candles)
        .averages([3])
        .volume("runs")
        .zoom(ChartZoom::Percent(30.0, 100.0))
        .zoom_focus(Some(ZoomEnd::Start)),
        3,
    ));
    // The calendar: runs a day, one month as a wall calendar and a quarter running its weeks
    // across, a quiet day missing in each.
    let runs = |d: i64| 4.0 + ((d * 7) % 11) as f64 + if d % 7 >= 5 { -3.0 } else { 0.0 };
    let series = |days: &[(String, Option<f64>)]| {
        let mut s = Series::new("runs", []);
        s.values = days.iter().map(|(_, v)| *v).collect();
        s
    };
    let month: Vec<(String, Option<f64>)> = (1..=31)
        .map(|d| (format!("2026-03-{d:02}"), (d != 17).then(|| runs(d))))
        .collect();
    out.push((
        ChartPanel::new(
            panel(look, "Runs a day", "March, as a wall calendar"),
            ChartKind::Calendar,
            month.iter().map(|(d, _)| d.clone()),
        )
        .series([series(&month)]),
        3,
    ));
    let start = sokkel_tui::Day::new(2026, 1, 1).unwrap();
    let quarter: Vec<(String, Option<f64>)> = (0..90)
        .map(|k| (start.plus(k).iso(), (k != 40).then(|| runs(k + 3))))
        .collect();
    out.push((
        ChartPanel::new(
            panel(look, "Runs a day", "a quarter, its weeks across"),
            ChartKind::Calendar,
            quarter.iter().map(|(d, _)| d.clone()),
        )
        .series([series(&quarter)])
        .colors([("value", "chart-3")]),
        12,
    ));
    out
}

pub fn draw(f: &mut Frame, look: &Look) {
    let area = f.area();
    f.buffer_mut().set_style(
        area,
        ratatui::style::Style::new()
            .bg(look.token("background"))
            .fg(look.token("foreground")),
    );
    let x0 = area.x + 2;
    let w = area.width.saturating_sub(4);
    heading(f, look, x0, area.y + 1, "Chart kinds, the later round");
    let mut y = area.y + 3;
    let two = w >= 100;
    let col_w = if two { (w - 1) / 2 } else { w };
    let mut said: Vec<String> = Vec::new();
    let panels = plots(look);
    let mut k = 0;
    while k < panels.len() {
        let row: Vec<usize> = if two && k + 1 < panels.len() {
            vec![k, k + 1]
        } else {
            vec![k]
        };
        let h = row.iter().map(|&i| panels[i].0.height(col_w)).max().unwrap_or(0);
        for (j, &i) in row.iter().enumerate() {
            let r = Rect::new(x0 + j as u16 * (col_w + 1), y, col_w, h);
            let (chart, at) = &panels[i];
            if r.bottom() <= area.bottom() {
                chart.render(r, f.buffer_mut());
            }
            said.extend(chart.say(*at));
            // A thumb of the zoom's slider with focus: the window said.
            said.extend(chart.say_window());
        }
        y += h + 1;
        k += row.len();
    }
    heading(f, look, x0, y, "Said in the status line");
    y += 2;
    for s in said {
        note(f, look, x0, y, &s);
        y += 1;
    }
}
