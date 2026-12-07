//! The chart's kinds beyond the time series, as proposal c36 reads them in cells.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::widgets::Widget;
use sokkel_tui::{
    BarGauge, Charset, ChartKind, ChartPanel, ChartWords, DashboardPanel, Depth, GaugeBar, Look, Scheme, Series,
    Threshold, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(w: u16, h: u16, widget: impl Widget) -> String {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    widget.render(buf.area, &mut buf);
    snapshot::text(&buf)
}

fn bars(look: &Look) -> ChartPanel<'_> {
    ChartPanel::new(DashboardPanel::new(look, "Runs by job"), ChartKind::Bar, ["a", "b"]).series([
        Series::new("succeeded", [8.0, 4.0]).color("status-succeeded"),
        Series::new("failed", [2.0, 1.0]).color("status-failed"),
    ])
}

#[test]
fn bars_stand_in_eighths_side_by_side_and_say_their_figures() {
    let look = look();
    let p = bars(&look);
    let text = draw(40, 18, &p);
    assert!(text.contains('█'), "whole cells of the tallest bar:\n{text}");
    assert!(text.contains("■ succeeded  ■ failed"), "the legend:\n{text}");
    assert_eq!(p.say(0).as_deref(), Some("a  succeeded 8, failed 2"));
    // A hidden series is left out of the bars and of what is said.
    let hidden = bars(&look).hidden(["failed"]);
    assert_eq!(hidden.say(1).as_deref(), Some("b  succeeded 4"));
    let area = Rect::new(0, 0, 40, 18);
    let entries = p.legend_areas(area);
    assert_eq!(entries.len(), 2);
    // The pointer over the second band says the second category.
    let at = p.height(40);
    assert!(at >= 14, "a plot of eight rows and its frame: {at}");
    let g = p.frame().layout(area).body;
    assert_eq!(p.category_at(area, Position::new(g.right() - 3, g.y + 2)), Some(1));
}

#[test]
fn stacked_bars_share_a_column_and_a_boundary_cell_holds_both_colors() {
    let look = look();
    let p = bars(&look).stacked(true);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 18));
    (&p).render(buf.area, &mut buf);
    let green = look.terminal(look.color("status-succeeded"));
    let red = look.terminal(look.color("status-failed"));
    let split = buf
        .content()
        .iter()
        .any(|c| c.fg == green && c.bg == red && c.symbol() != "█");
    let whole = buf.content().iter().any(|c| c.fg == red && c.symbol() == "█");
    assert!(split || whole, "the failed band over the succeeded one");
}

#[test]
fn bars_along_take_left_eighths_and_without_color_each_series_its_shade() {
    let look = look();
    let p = bars(&look).horizontal(true);
    let text = draw(40, 14, &p);
    assert!(text.contains("a │"), "the category before the axis line:\n{text}");
    let plain = Look::new("tidevann", Scheme::Dark)
        .unwrap()
        .with_depth(Depth::None)
        .with_charset(Charset::Ascii);
    let text = draw(40, 14, &bars(&plain).horizontal(true));
    assert!(
        text.contains("# succeeded  + failed"),
        "the shades as swatches:\n{text}"
    );
    assert!(text.contains("+"), "the second series in its shade:\n{text}");
}

#[test]
fn a_waterfall_rises_falls_and_totals_with_its_words() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Queue"), ChartKind::Waterfall, ["08", "09"])
        .series([Series::new("queue", [10.0, -4.0])]);
    assert_eq!(p.say(1).as_deref(), Some("09  Change -4, Total 6"));
    assert_eq!(p.say(2).as_deref(), Some("Total  6"));
    let text = draw(40, 18, &p);
    assert!(text.contains("■ Rise  ■ Fall  ■ Total"), "{text}");
    assert!(text.contains("Total"), "the total's category:\n{text}");
    assert_eq!(ChartWords::default().by_id("chart.ofFirst"), Some("of first"));
}

#[test]
fn a_gauge_writes_its_figure_over_its_track_and_a_missing_one_as_the_dash() {
    let look = look();
    let steps = [Threshold::new(None, "good"), Threshold::new(Some(70.0), "warning")];
    let p = ChartPanel::new(DashboardPanel::new(&look, "Disk"), ChartKind::Gauge, ["now"])
        .series([Series::new("harbor.example.org", [72.0])])
        .thresholds(steps)
        .unit("%");
    let text = draw(40, p.height(40), &p);
    assert!(text.contains("72 %"), "{text}");
    assert!(text.contains('━'), "the track:\n{text}");
    assert!(text.contains("100"), "the scale's end:\n{text}");
    let none = ChartPanel::new(DashboardPanel::new(&look, "Queue"), ChartKind::Gauge, ["now"]).series([Series {
        name: "q".into(),
        values: vec![None],
        color: None,
        dashed: false,
    }]);
    assert!(draw(40, 12, &none).contains('—'));
}

#[test]
fn a_bar_gauge_is_a_row_a_reading() {
    let look = look();
    let g = BarGauge::new(
        DashboardPanel::new(&look, "Load"),
        [GaugeBar::new("ada", Some(50.0)), GaugeBar::new("grace", None)],
    )
    .unit("%");
    let text = draw(40, g.height(40), &g);
    assert!(text.contains("ada"), "{text}");
    assert!(text.contains("50%"), "{text}");
    assert!(text.contains('—'), "a missing reading:\n{text}");
    assert_eq!(g.say(0).as_deref(), Some("ada  50%"));
}

#[test]
fn a_heatmap_shades_one_color_and_steps_through_several() {
    let look = look();
    let p = ChartPanel::new(
        DashboardPanel::new(&look, "Runs"),
        ChartKind::Heatmap,
        ["a", "b", "c", "d"],
    )
    .series([Series::new("Mon", [0.0, 1.0, 2.0, 3.0])])
    .show_scale(true);
    let text = draw(40, p.height(40), &p);
    for shade in ['░', '▒', '▓', '█'] {
        assert!(text.contains(shade), "{shade}:\n{text}");
    }
    let stepped = p.clone().scale(["good", "warning", "critical"]);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, stepped.height(40)));
    (&stepped).render(buf.area, &mut buf);
    let critical = look.terminal(look.color("critical"));
    assert!(buf.content().iter().any(|c| c.fg == critical && c.symbol() == "█"));
    assert_eq!(p.say_cell(3, 0).as_deref(), Some("d, Mon  3"));
}

#[test]
fn a_donut_is_a_bar_of_its_slices_and_a_funnel_a_row_a_stage() {
    let look = look();
    let d = ChartPanel::new(DashboardPanel::new(&look, "State"), ChartKind::Donut, ["ok", "failed"])
        .series([Series::new("runs", [3.0, 1.0])])
        .total("runs");
    let text = draw(40, d.height(40), &d);
    assert!(text.contains("4 runs"), "{text}");
    assert!(text.contains("■ ok 3  ■ failed 1"), "{text}");
    assert_eq!(d.say(1).as_deref(), Some("failed  1 (25.0%)"));
    let f = ChartPanel::new(DashboardPanel::new(&look, "Stages"), ChartKind::Funnel, ["in", "out"])
        .series([Series::new("orders", [200.0, 50.0])]);
    let text = draw(40, f.height(40), &f);
    assert!(text.contains("200 · 100%"), "{text}");
    assert!(text.contains("50 · 25%"), "{text}");
    assert_eq!(f.say(1).as_deref(), Some("out  50, 25% of first"));
}
