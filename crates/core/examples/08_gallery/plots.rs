//! The plots sheet: the chart's kinds of the later round as chart's cells would read them
//! (proposal c98): a scatter with named axes and a hidden group, histograms of one and of two
//! groups, box plots up and along, bullets along and up; then what the status line says for each.

use ratatui::{Frame, layout::Rect, widgets::Widget};
use sokkel_tui::{Bins, ChartKind, ChartPanel, DashboardPanel, Look, Points, Series, TextRole, Threshold, text};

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
