//! The charts sheet: the chart's kinds beyond the time series as chart's cells read them (C36).
//! Bars up and along, grouped and stacked (a legend entry hidden, one with focus), a waterfall,
//! gauges (filled, empty, with no data), a bar gauge, heatmaps on one color and on several, a
//! donut as a bar of its slices, a pie (the donut's bar without the total, a slice hidden), a
//! funnel; then what the status line says for each.

use ratatui::{Frame, layout::Rect, widgets::Widget};
use sokkel_tui::{
    BarGauge, ChartKind, ChartLine, ChartPanel, DashboardPanel, FigureFormat, GaugeBar, GaugePanel, HeatmapPanel,
    Legend, Look, Series, TextRole, Threshold, text,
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
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn states() -> [(&'static str, &'static str); 4] {
    [
        ("succeeded", "status-succeeded"),
        ("failed", "status-failed"),
        ("cancelled", "status-cancelled"),
        ("running", "status-running"),
    ]
}

fn panel<'a>(look: &'a Look, title: &str, subtitle: &str) -> DashboardPanel<'a> {
    DashboardPanel::new(look, title).subtitle(subtitle.to_string())
}

/// A panel of the sheet.
enum Piece<'a> {
    Chart(Box<ChartPanel<'a>>),
    Gauge(Box<BarGauge<'a>>),
    Dial(Box<GaugePanel<'a>>),
    Heat(Box<HeatmapPanel<'a>>),
}

/// The panels, each with the rows it takes and the category its status line is said for.
fn charts(look: &Look) -> Vec<(Piece<'_>, u16, usize)> {
    let mut out = Vec::new();
    fn add<'a>(out: &mut Vec<(Piece<'a>, u16, usize)>, chart: ChartPanel<'a>, rows: u16, at: usize) {
        out.push((Piece::Chart(Box::new(chart)), rows, at));
    }
    let s = |name: &str, token: &str, v: &[f64]| Series::new(name, v.iter().copied()).color(token);

    add(
        &mut out,
        ChartPanel::new(panel(look, "Runs by job", "today"), ChartKind::Bar, JOBS)
            .series([
                s("succeeded", "status-succeeded", &[42.0, 38.0, 12.0, 24.0, 30.0]),
                s("failed", "status-failed", &[3.0, 7.0, 1.0, 0.0, 5.0]),
            ])
            .targets([ChartLine::new(40.0).label("target")]),
        0,
        1,
    );
    add(
        &mut out,
        ChartPanel::new(panel(look, "Runs per day", "stacked"), ChartKind::Bar, DAYS)
            .series([
                s(
                    "succeeded",
                    "status-succeeded",
                    &[120.0, 132.0, 101.0, 140.0, 128.0, 60.0, 48.0],
                ),
                s("failed", "status-failed", &[8.0, 14.0, 22.0, 6.0, 9.0, 2.0, 1.0]),
                s("cancelled", "status-cancelled", &[4.0, 2.0, 7.0, 3.0, 5.0, 1.0, 0.0]),
            ])
            .stacked(true)
            .hidden(["cancelled"])
            .legend_focus(Some(1)),
        0,
        2,
    );
    add(
        &mut out,
        ChartPanel::new(panel(look, "Duration by job", "minutes"), ChartKind::Bar, JOBS)
            .series([
                Series::new("today", [14.5, 6.25, 31.0, 2.0, 9.75]),
                Series::new("yesterday", [12.0, 7.5, 28.0, 2.5, 11.0]),
            ])
            .horizontal(true)
            .decimals(1)
            .unit("min"),
        0,
        2,
    );
    add(
        &mut out,
        ChartPanel::new(
            panel(look, "Runs by project", "this week"),
            ChartKind::Bar,
            ["harbor", "juniper", "larkspur"],
        )
        .series([
            s("succeeded", "status-succeeded", &[412.0, 230.0, 96.0]),
            s("failed", "status-failed", &[31.0, 12.0, 40.0]),
            s("cancelled", "status-cancelled", &[9.0, 22.0, 4.0]),
        ])
        .horizontal(true)
        .stacked(true),
        0,
        0,
    );
    add(
        &mut out,
        ChartPanel::new(
            panel(look, "Queue on harbor", "by hour"),
            ChartKind::Waterfall,
            ["08", "09", "10", "11", "12", "13"],
        )
        .series([Series::new("queue", [24.0, 12.0, -18.0, 6.0, -9.0, -4.0])]),
        0,
        2,
    );
    add(
        &mut out,
        ChartPanel::new(panel(look, "Disk on harbor", "used"), ChartKind::Gauge, ["now"])
            .series([Series::new("harbor.example.org", [72.0])])
            .thresholds([
                Threshold::new(None, "good"),
                Threshold::new(Some(70.0), "warning"),
                Threshold::new(Some(90.0), "critical"),
            ])
            .unit("%"),
        9,
        0,
    );
    add(
        &mut out,
        ChartPanel::new(panel(look, "Queue depth", "no data"), ChartKind::Gauge, ["now"])
            .series([Series {
                name: "juniper.example.org".into(),
                values: vec![None],
                color: None,
                dashed: false,
            }])
            .range(Some(0.0), Some(500.0)),
        9,
        0,
    );
    add(
        &mut out,
        ChartPanel::new(
            panel(look, "Runs by hour", "one color"),
            ChartKind::Heatmap,
            (0..24).map(|h| format!("{h:02}")),
        )
        .series(DAYS[..5].iter().enumerate().map(|(d, name)| {
            Series::new(
                *name,
                (0..24).map(move |h| {
                    let busy = if (8..18).contains(&h) { 30.0 } else { 4.0 };
                    busy + ((h * 7 + d * 13) % 11) as f64
                }),
            )
        }))
        .scale(["warning"])
        .show_scale(true),
        0,
        3,
    );
    add(
        &mut out,
        ChartPanel::new(
            panel(look, "Failure rate", "stepped"),
            ChartKind::Heatmap,
            JOBS.map(|j| &j[..4]),
        )
        .series(["harbor", "juniper", "larkspur"].iter().enumerate().map(|(p, name)| {
            let mut values: Vec<Option<f64>> = (0..5).map(|j| Some(((p * 5 + j * 3) % 9) as f64)).collect();
            if p == 1 {
                values[3] = None;
            }
            Series {
                name: (*name).into(),
                values,
                color: None,
                dashed: false,
            }
        }))
        .scale(["good", "warning", "critical"])
        .unit("%")
        .show_scale(true),
        9,
        1,
    );
    add(
        &mut out,
        ChartPanel::new(
            panel(look, "Runs by state", "today"),
            ChartKind::Donut,
            states().map(|(n, _)| n),
        )
        .series([Series::new("runs", [1204.0, 96.0, 41.0, 12.0])])
        .colors(states())
        .total("runs")
        .legend_focus(Some(0)),
        0,
        1,
    );
    add(
        &mut out,
        ChartPanel::new(
            panel(look, "Runs by state", "pie"),
            ChartKind::Pie,
            states().map(|(n, _)| n),
        )
        .series([Series::new("runs", [1204.0, 96.0, 41.0, 12.0])])
        .colors(states())
        .hidden(["cancelled"]),
        0,
        1,
    );
    add(
        &mut out,
        ChartPanel::new(
            panel(look, "Import orders", "stages"),
            ChartKind::Funnel,
            ["received", "parsed", "validated", "matched", "imported"],
        )
        .series([Series::new("orders", [4200.0, 4118.0, 3650.0, 2210.0, 2104.0])])
        .legend(Legend::None),
        9,
        3,
    );
    out
}

fn bar_gauge(look: &Look) -> BarGauge<'_> {
    BarGauge::new(
        panel(look, "Worker load", "now"),
        [
            GaugeBar::new("harbor.example.org", Some(38.0)),
            GaugeBar::new("juniper.example.org", Some(74.5)),
            GaugeBar::new("larkspur.example.org", Some(93.0)),
            GaugeBar::new("tern.example.org", None),
            GaugeBar::new("gull.example.org", Some(8.0)),
        ],
    )
    .thresholds([
        Threshold::new(None, "good"),
        Threshold::new(Some(70.0), "warning"),
        Threshold::new(Some(90.0), "critical"),
    ])
    .unit("%")
}

/// Gauge panels: thresholds with a label, one band without thresholds, the app's format, and no
/// figure; each with whether its words are said.
fn gauge_panels(look: &Look) -> Vec<(GaugePanel<'_>, usize)> {
    let scale = || {
        [
            Threshold::new(None, "good"),
            Threshold::new(Some(70.0), "warning"),
            Threshold::new(Some(90.0), "critical"),
        ]
    };
    vec![
        (
            GaugePanel::new(DashboardPanel::new(look, "Disk on harbor"), Some(72.4))
                .thresholds(scale())
                .unit("%")
                .label("harbor.example.org"),
            1,
        ),
        (
            GaugePanel::new(DashboardPanel::new(look, "Queue on juniper"), Some(140.0))
                .range(0.0, 500.0)
                .label("waiting runs"),
            0,
        ),
        (
            GaugePanel::new(DashboardPanel::new(look, "Uptime of larkspur"), Some(0.9987))
                .range(0.0, 1.0)
                .format(FigureFormat::new(|v| format!("{:.2} %", v * 100.0))),
            1,
        ),
        (
            GaugePanel::new(DashboardPanel::new(look, "Queue depth"), None)
                .thresholds(scale())
                .label("no data"),
            0,
        ),
    ]
}

/// A heatmap panel: run durations by hour, the first bucket at the bottom, its scale from 0.
fn heatmap_panel(look: &Look) -> HeatmapPanel<'_> {
    let buckets = ["<10s", "10-30s", "30-60s", ">60s"];
    let cells = (0..12).flat_map(|h| {
        (0..4).map(move |b| {
            let busy = if (3..9).contains(&h) { 6.0 } else { 1.0 };
            (h, b, busy * (4 - b) as f64 + ((h * 5 + b * 3) % 4) as f64)
        })
    });
    HeatmapPanel::new(
        DashboardPanel::new(look, "Run durations").subtitle("by hour".to_string()),
        (6..18).map(|h| format!("{h:02}")),
        buckets,
        cells,
    )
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
    heading(f, look, x0, area.y + 1, "Chart kinds");
    let mut y = area.y + 3;
    let two = w >= 100;
    let col_w = if two { (w - 1) / 2 } else { w };
    let mut said: Vec<String> = Vec::new();
    let mut panels = charts(look);
    // The bar gauge after the gauges.
    panels.insert(7, (Piece::Gauge(Box::new(bar_gauge(look))), 9, 1));
    // The panels of their own: gauge panels and a heatmap panel.
    for (dial, at) in gauge_panels(look) {
        panels.push((Piece::Dial(Box::new(dial)), 0, at));
    }
    panels.push((Piece::Heat(Box::new(heatmap_panel(look))), 0, 2));
    let mut k = 0;
    while k < panels.len() {
        let row: Vec<usize> = if two && k + 1 < panels.len() {
            vec![k, k + 1]
        } else {
            vec![k]
        };
        let tall = |i: usize| match &panels[i].0 {
            Piece::Chart(c) => c.height(col_w).max(panels[i].1),
            Piece::Gauge(g) => g.height(col_w),
            Piece::Dial(g) => g.height(col_w),
            Piece::Heat(g) => g.height(col_w),
        };
        let h = row.iter().map(|&i| tall(i)).max().unwrap_or(0);
        for (j, &i) in row.iter().enumerate() {
            let r = Rect::new(x0 + j as u16 * (col_w + 1), y, col_w, h);
            let (piece, _, at) = &panels[i];
            let words = match piece {
                Piece::Chart(c) => {
                    if r.bottom() <= area.bottom() {
                        c.render(r, f.buffer_mut());
                    }
                    c.say(*at)
                }
                Piece::Gauge(g) => {
                    if r.bottom() <= area.bottom() {
                        g.render(r, f.buffer_mut());
                    }
                    g.say(*at)
                }
                Piece::Dial(g) => {
                    if r.bottom() <= area.bottom() {
                        g.render(r, f.buffer_mut());
                    }
                    (*at == 1).then(|| g.say())
                }
                Piece::Heat(g) => {
                    if r.bottom() <= area.bottom() {
                        g.render(r, f.buffer_mut());
                    }
                    g.say_cell(*at, 0)
                }
            };
            said.extend(words);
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
