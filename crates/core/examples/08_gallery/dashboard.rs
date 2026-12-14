//! The dashboard sheet: stat tiles with their change (up, a locale's minus sign, flat, a change
//! that drops under a narrow title), then panels with a headline figure in the head beside the
//! title, on one row and dropped under the title where the two do not fit, with a stale mark and
//! with an arranged grid's tools.

use ratatui::{Frame, layout::Rect, style::Style};
use sokkel_tui::{Arranged, DashboardPanel, Direction, Look, PanelFigure, Span, StatPanel, TextRole, Threshold, text};

fn heading(f: &mut Frame, look: &Look, x: u16, y: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::SectionTitle.style(look).fg(look.token("foreground"));
        f.buffer_mut().set_string(x, y, words, style);
    }
}

fn note(f: &mut Frame, look: &Look, x: u16, y: u16, w: u16, words: &str) {
    if y < f.area().bottom() {
        let style = TextRole::Help.style(look).fg(look.token("muted-foreground"));
        f.buffer_mut()
            .set_string(x, y, text::truncate(words, w as usize, look.glyphs().ellipsis), style);
    }
}

/// The stat tiles, as many to a row as fit at 36 columns. The rows they took.
fn tiles(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Stat panel");
    y += 2;
    let scale = [
        Threshold::new(None, "critical"),
        Threshold::new(Some(20.0), "warning"),
        Threshold::new(Some(40.0), "good"),
    ];
    let tiles: Vec<(&str, StatPanel)> = vec![
        (
            "up, good",
            StatPanel::new(look, "Runs today", Some(1284.0)).change("+12%", "vs yesterday", Some(true)),
        ),
        (
            "flat: the arrow across",
            StatPanel::new(look, "Retries", Some(4.0))
                .change("0", "vs yesterday", None)
                .direction(Direction::Flat),
        ),
        (
            "a locale's minus sign: down",
            StatPanel::new(look, "Disk free", Some(61.0))
                .unit("%")
                .thresholds(scale)
                .change("\u{2212}4 %", "vs last week", Some(false)),
        ),
        (
            "narrow: the change under the title",
            StatPanel::new(look, "Median duration of nightly-export", Some(41.0))
                .unit("s")
                .change("-3s", "vs last week", Some(true))
                .sparkline([44.0, 47.0, 43.0, 41.0, 45.0, 40.0, 38.0, 41.0]),
        ),
    ];
    let tw = 36u16;
    let per = ((w + 2) / (tw + 2)).max(1);
    let mut row_h = 0;
    for (k, (what, tile)) in tiles.iter().enumerate() {
        let k = k as u16;
        if k > 0 && k.is_multiple_of(per) {
            y += row_h + 2;
            row_h = 0;
        }
        let tx = x + (k % per) * (tw + 2);
        note(f, look, tx, y, tw, what);
        let h = tile.height_at(tw);
        if y + 1 + h <= f.area().bottom() {
            f.render_widget(tile, Rect::new(tx, y + 1, tw, h));
        }
        row_h = row_h.max(h);
    }
    y + 1 + row_h - y0
}

fn runs<'a>(look: &'a Look) -> DashboardPanel<'a> {
    DashboardPanel::new(look, "Runs per hour")
        .subtitle("today")
        .figure(
            PanelFigure::new("81")
                .unit("runs")
                .change("+40%")
                .good(true)
                .compared("vs. yesterday at this time"),
        )
        .expandable(true)
        .menu(true)
}

/// The panels: a figure beside the title, dropped under it, flat and stale, with an arranged
/// grid's tools. The rows they took.
fn panels(f: &mut Frame, look: &Look, x: u16, y0: u16, w: u16) -> u16 {
    let mut y = y0;
    heading(f, look, x, y, "Dashboard panel with a figure");
    y += 2;
    let latency = DashboardPanel::new(look, "p95 latency")
        .subtitle("last hour")
        .figure(
            PanelFigure::new("412")
                .unit("ms")
                .change("0 ms")
                .direction(Direction::Flat)
                .compared("vs. the hour before"),
        )
        .stale("since 11:58")
        .menu(true);
    let failures = DashboardPanel::new(look, "Failed runs")
        .figure(PanelFigure::new("7").change("+3").good(false).compared("vs. yesterday"))
        .arranged(Arranged::new(Span::Third).label("Failed runs"));
    // Each row: its panels side by side where they fit, else one under the other.
    let narrow = w.min(44);
    let rows: Vec<Vec<(String, DashboardPanel, u16)>> = vec![
        vec![("beside the title".into(), runs(look), w)],
        vec![
            (format!("{narrow} columns: under the title"), runs(look), narrow),
            ("30 columns, arranged, wrapped".into(), failures, w.min(30)),
        ],
        vec![("flat, no good or bad, stale".into(), latency, w)],
    ];
    let h = 6u16;
    for row in rows {
        let side = row.iter().map(|(_, _, pw)| pw + 2).sum::<u16>() <= w + 2;
        let mut px = x;
        let mut used = 0;
        for (what, p, pw) in &row {
            let ph = h + p.head_rows(Rect::new(0, 0, *pw, h)) - 1;
            note(f, look, px, y, *pw, what);
            if y + 1 + ph <= f.area().bottom() {
                f.render_widget(p, Rect::new(px, y + 1, *pw, ph));
            }
            if side {
                used = used.max(1 + ph);
                px += pw + 2;
            } else {
                y += 1 + ph + 1;
            }
        }
        y += used + u16::from(side);
    }
    y - 1 - y0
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
    y += tiles(f, look, x0, y, w) + 1;
    panels(f, look, x0, y, w);
}
