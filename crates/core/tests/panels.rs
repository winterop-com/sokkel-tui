//! The gauge panel, the heatmap panel and the bar gauge as their parts say them, and the grid's
//! span widths.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use sokkel_tui::{
    BarGauge, DashboardPanel, FigureFormat, FirstRow, GaugeBar, GaugePanel, HeatmapPanel, Look, Scheme, Span,
    Threshold, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(w: u16, h: u16, f: impl FnOnce(Rect, &mut Buffer)) -> (Buffer, String) {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|fr| {
        let a = fr.area();
        f(a, fr.buffer_mut())
    })
    .unwrap();
    let buf = term.backend().buffer().clone();
    let text = snapshot::text(&buf);
    (buf, text)
}

fn scale() -> [Threshold; 3] {
    [
        Threshold::new(None, "good"),
        Threshold::new(Some(70.0), "warning"),
        Threshold::new(Some(90.0), "critical"),
    ]
}

#[test]
fn the_spans_read_the_grids_width_as_dashboard_grid_says() {
    assert_eq!(Span::Sixth.columns(107), 2, "wide from 107 columns (896 px)");
    assert_eq!(Span::Sixth.columns(106), 4, "tablet-wide below it");
    assert_eq!(Span::Quarter.columns(80), 6, "tablet-wide from 80 (672 px)");
    assert_eq!(Span::Quarter.columns(79), 6, "phone-wide below: a quarter half");
    assert_eq!(Span::Third.columns(79), 12, "phone-wide: a third the row");
    assert_eq!(Span::Third.columns(80), 12, "tablet-wide: a third the row");
}

#[test]
fn a_bar_gauges_figures_take_formatvalues_places_and_five_columns_at_least() {
    let look = look();
    let g = BarGauge::new(
        DashboardPanel::new(&look, "Load"),
        [
            GaugeBar::new("ada", Some(7.0)),
            GaugeBar::new("grace", Some(74.26)),
            GaugeBar::new("linus", Some(120.4)),
            GaugeBar::new("margaret", None),
        ],
    )
    .thresholds(scale());
    assert_eq!(g.say(0).as_deref(), Some("ada  7"));
    assert_eq!(g.say(1).as_deref(), Some("grace  74.3"));
    assert_eq!(g.say(2).as_deref(), Some("linus  120"));
    let h = g.height(40);
    let (buf, text) = draw(40, h, |a, b| ratatui::widgets::Widget::render(&g, a, b));
    // The figure column is five wide: the track ends six columns before the body's end.
    let row = text.lines().find(|l| l.contains("ada")).unwrap();
    assert!(row.trim_end_matches(['│', ' ']).ends_with('7'), "{row}");
    // A missing reading's dash in the first step's color.
    let y = text.lines().position(|l| l.contains("margaret")).unwrap() as u16;
    let x = (0..40).rev().find(|x| buf[(*x, y)].symbol() == "—").unwrap();
    assert_eq!(buf[(x, y)].fg, look.token("good"));
    // format writes each figure, unit and all.
    let f = g.clone().unit("%").format(FigureFormat::new(|v| format!("{v:.0} pct")));
    assert_eq!(f.say(1).as_deref(), Some("grace  74 pct"));
}

#[test]
fn a_gauge_panel_is_its_figure_label_meter_band_and_ends() {
    let look = look();
    let g = GaugePanel::new(DashboardPanel::new(&look, "Disk on harbor"), Some(72.4))
        .thresholds(scale())
        .unit("%")
        .label("harbor.example.org");
    let h = g.height(40);
    let (buf, text) = draw(40, h, |a, b| ratatui::widgets::Widget::render(&g, a, b));
    assert!(text.contains("72.4 %"), "{text}");
    assert!(text.contains("harbor.example.org"), "{text}");
    assert!(text.contains('0') && text.contains("100"), "{text}");
    assert_eq!(g.say(), "harbor.example.org  72.4 %");
    let y = text.lines().position(|l| l.contains("72.4")).unwrap() as u16;
    let x = text
        .lines()
        .nth(y as usize)
        .unwrap()
        .chars()
        .position(|c| c == '7')
        .unwrap() as u16;
    assert_eq!(buf[(x, y)].fg, look.token("warning"));
}

#[test]
fn without_thresholds_one_band_in_the_dials_color() {
    let look = look();
    let g = GaugePanel::new(DashboardPanel::new(&look, "Queue"), Some(140.0)).range(0.0, 500.0);
    let h = g.height(40);
    let (buf, text) = draw(40, h, |a, b| ratatui::widgets::Widget::render(&g, a, b));
    let rule = look.glyphs().rule;
    let chart2 = look.token("chart-2");
    let band = (0..h).any(|y| (3..37).all(|x| buf[(x, y)].symbol() == rule && buf[(x, y)].fg == chart2));
    assert!(band, "one band in chart-2:\n{text}");
    assert!(text.contains("140"), "{text}");
}

#[test]
fn a_missing_figure_is_the_dash_in_the_first_steps_color() {
    let look = look();
    let g = GaugePanel::new(DashboardPanel::new(&look, "Queue"), None).thresholds(scale());
    let h = g.height(40);
    let (buf, text) = draw(40, h, |a, b| ratatui::widgets::Widget::render(&g, a, b));
    let y = text.lines().position(|l| l.contains('—')).unwrap() as u16;
    let x = (0..40).find(|x| buf[(*x, y)].symbol() == "—").unwrap();
    assert_eq!(buf[(x, y)].fg, look.token("good"));
}

#[test]
fn a_heatmap_panel_draws_its_first_row_at_the_bottom_with_its_scale_from_zero() {
    let look = look();
    let cells = [(0, 0, 4.0), (1, 0, 2.0), (0, 1, 1.5), (1, 1, 8.0), (1, 1, 1.0)];
    let p = HeatmapPanel::new(
        DashboardPanel::new(&look, "Durations"),
        ["08", "09"],
        ["fast", "slow"],
        cells,
    );
    let h = p.height(40);
    let (_, text) = draw(40, h, |a, b| ratatui::widgets::Widget::render(&p, a, b));
    let fast = text.lines().position(|l| l.contains("fast")).unwrap();
    let slow = text.lines().position(|l| l.contains("slow")).unwrap();
    assert!(slow < fast, "the first of y at the bottom:\n{text}");
    // The scale is shown by default, from 0 to the largest figure (two summed: 9).
    let inner = |l: &str| l.trim_matches(['│', ' ']).to_string();
    let scale = text.lines().map(inner).find(|l| l.starts_with('0')).expect(&text);
    assert!(scale.ends_with('9'), "{scale}");
    // formatValue's places: 1.5 keeps one.
    assert_eq!(p.say_cell(0, 1).as_deref(), Some("08, slow  1.5"));
    assert_eq!(p.say_cell(1, 1).as_deref(), Some("09, slow  9"));
    let top = p.clone().first_row(FirstRow::Top);
    let (_, text) = draw(40, h, |a, b| ratatui::widgets::Widget::render(&top, a, b));
    let fast = text.lines().position(|l| l.contains("fast")).unwrap();
    let slow = text.lines().position(|l| l.contains("slow")).unwrap();
    assert!(fast < slow, "the first of y at the top:\n{text}");
    assert_eq!(top.say_cell(0, 0).as_deref(), Some("08, fast  4"));
}

#[test]
fn a_heatmap_panels_cell_under_the_pointer_is_its_x_and_y() {
    let look = look();
    let p = HeatmapPanel::new(
        DashboardPanel::new(&look, "Durations"),
        ["08", "09"],
        ["fast", "slow"],
        [(0, 0, 4.0), (1, 1, 2.0)],
    );
    let area = Rect::new(0, 0, 40, p.height(40));
    let (_, text) = draw(40, area.height, |a, b| ratatui::widgets::Widget::render(&p, a, b));
    let y = text.lines().position(|l| l.contains("fast")).unwrap() as u16;
    let x = text.lines().nth(y as usize).unwrap().find("fast").unwrap() as u16 + 6;
    let hit = p.cell_at(area, ratatui::layout::Position::new(x, y));
    assert_eq!(hit.map(|(_, j)| j), Some(0), "{text}");
}
