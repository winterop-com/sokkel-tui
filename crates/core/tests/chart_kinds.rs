//! The chart's kinds beyond the time series, as chart's cells read them (C36).

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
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

fn buffer(w: u16, h: u16, widget: impl Widget) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    widget.render(buf.area, &mut buf);
    buf
}

#[test]
fn a_hidden_legend_entry_is_hollow_and_struck_in_its_faded_ink() {
    let look = look();
    let p = bars(&look).hidden(["failed"]);
    let buf = buffer(40, 18, &p);
    let faded = look.terminal(
        look.faded_as("chart.base.hidden.legendItem", "ink", "hidden")
            .expect("the hidden entry's faded form"),
    );
    let swatch = buf
        .content()
        .iter()
        .find(|c| c.symbol() == look.glyphs().swatch_hollow)
        .expect("the hollow swatch");
    assert_eq!(swatch.fg, faded);
    let struck = buf
        .content()
        .iter()
        .any(|c| c.symbol() == "f" && c.fg == faded && c.modifier.contains(Modifier::CROSSED_OUT));
    assert!(struck, "the name struck in the faded ink");
    // In ASCII without color the hollow swatch still carries the state.
    let plain = look.clone().with_depth(Depth::None).with_charset(Charset::Ascii);
    let text = draw(40, 18, &bars(&plain).hidden(["failed"]));
    assert!(text.contains("o failed"), "{text}");
}

#[test]
fn ascii_bars_are_whole_cells_of_hash_rounded_at_their_ends() {
    let ascii = look().with_charset(Charset::Ascii);
    for p in [bars(&ascii), bars(&ascii).horizontal(true), bars(&ascii).stacked(true)] {
        let text = draw(40, 18, &p);
        assert!(text.contains('#'), "{text}");
        assert!(!text.contains('@'), "no @ in a bar:\n{text}");
    }
}

#[test]
fn in_sixteen_colors_a_bar_starting_inside_a_cell_is_reverse_video_in_its_index() {
    let look = look().with_depth(Depth::Ansi16);
    let p = ChartPanel::new(
        DashboardPanel::new(&look, "Queue"),
        ChartKind::Waterfall,
        ["08", "09", "10"],
    )
    .series([Series::new("queue", [10.0, 3.0, -5.0])]);
    let buf = buffer(40, 18, &p);
    let rise = look.terminal(look.color("good"));
    let reversed = buf
        .content()
        .iter()
        .any(|c| c.fg == rise && c.modifier.contains(Modifier::REVERSED) && c.symbol() != "█");
    assert!(
        reversed,
        "the step's first cell in reverse video:\n{}",
        snapshot::text(&buf)
    );
}

#[test]
fn without_color_the_first_series_keeps_its_eighths_at_a_free_end() {
    let none = look().with_depth(Depth::None);
    let p = ChartPanel::new(DashboardPanel::new(&none, "Duration"), ChartKind::Bar, ["a"])
        .series([Series::new("today", [10.3]), Series::new("yesterday", [7.3])])
        .range(Some(0.0), Some(12.0))
        .horizontal(true);
    let text = draw(40, p.height(40), &p);
    let rows: Vec<&str> = text.lines().filter(|l| l.contains('█') || l.contains('▓')).collect();
    let first = rows
        .iter()
        .find(|l| l.contains('█') && !l.contains("today"))
        .expect("the first bar");
    assert!(
        ["▏", "▎", "▍", "▌", "▋", "▊", "▉"].iter().any(|g| first.contains(g)),
        "the first series ends in an eighth:\n{text}"
    );
    let second = rows
        .iter()
        .find(|l| l.contains('▓') && !l.contains("yesterday"))
        .expect("the second bar");
    assert!(
        !["▏", "▎", "▍", "▌", "▋", "▊", "▉"].iter().any(|g| second.contains(g)),
        "the second series on whole cells:\n{text}"
    );
}

#[test]
fn a_waterfall_bar_is_at_most_five_columns_and_its_total_in_chart_2() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Queue"), ChartKind::Waterfall, ["08"])
        .series([Series::new("queue", [10.0])]);
    let buf = buffer(80, 18, &p);
    let total = look.terminal(look.color("chart-2"));
    let widest = (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .filter(|&x| buf[(x, y)].fg == total && buf[(x, y)].symbol() == "█")
                .count()
        })
        .max()
        .unwrap_or(0);
    assert!(
        (1..=5).contains(&widest),
        "the total in chart-2, at most 5 columns: {widest}"
    );
}

#[test]
fn a_heatmap_of_several_tokens_starts_with_the_first_tokens_two_shades() {
    let look = look();
    let p = ChartPanel::new(
        DashboardPanel::new(&look, "Rate"),
        ChartKind::Heatmap,
        ["a", "b", "c", "d", "e"],
    )
    .series([Series::new("harbor", [0.0, 1.0, 2.0, 3.0, 4.0])])
    .scale(["good", "warning", "critical"]);
    let buf = buffer(50, p.height(50), &p);
    let good = look.terminal(look.color("good"));
    for shade in ["░", "▒", "█"] {
        assert!(
            buf.content().iter().any(|c| c.fg == good && c.symbol() == shade),
            "good's {shade}:\n{}",
            snapshot::text(&buf)
        );
    }
}

#[test]
fn a_pie_is_the_donuts_bar_without_the_total() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "State"), ChartKind::Pie, ["ok", "failed"])
        .series([Series::new("runs", [3.0, 1.0])])
        .total("runs");
    let text = draw(40, p.height(40), &p);
    assert!(!text.contains("4 runs"), "no total:\n{text}");
    assert!(text.contains('█'), "the bar of slices:\n{text}");
    assert!(text.contains("■ ok 3  ■ failed 1"), "{text}");
    assert_eq!(p.say(1).as_deref(), Some("failed  1 (25.0%)"));
}

// The later round (proposal c98): a scatter, a histogram, a box plot and a bullet.

use sokkel_tui::{Bins, Points};

#[test]
fn a_scatters_points_are_braille_squares_and_say_their_axes() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Rows"), ChartKind::Scatter, [""; 0])
        .points([
            Points::new("harbor", [(10.0, 2.0), (40.0, 9.0)]),
            Points::new("juniper", [(20.0, 5.0)]),
        ])
        .axis_names(Some("rows"), Some("minutes"));
    let text = draw(40, 18, &p);
    assert!(
        text.contains('⣀') || text.contains('⠛') || text.contains('⠶') || text.contains('⣤'),
        "{text}"
    );
    assert!(
        text.contains("minutes") && text.contains("rows"),
        "the axes' names:\n{text}"
    );
    assert_eq!(p.say(2).as_deref(), Some("juniper  rows 20, minutes 5"));
    // The point under the pointer, and a hidden group leaves the plot.
    let area = Rect::new(0, 0, 40, 18);
    let mut buf = Buffer::empty(area);
    (&p).render(area, &mut buf);
    let at = buf
        .content()
        .iter()
        .position(|c| {
            c.symbol()
                .starts_with(|ch: char| ('\u{2801}'..='\u{28ff}').contains(&ch))
        })
        .map(|k| Position::new(k as u16 % 40, k as u16 / 40))
        .unwrap();
    assert!(p.category_at(area, at).is_some());
    let ascii = Look::new("tidevann", Scheme::Dark)
        .unwrap()
        .with_charset(Charset::Ascii);
    let hidden = ChartPanel::new(DashboardPanel::new(&ascii, "Rows"), ChartKind::Scatter, [""; 0])
        .points([Points::new("harbor", [(10.0, 2.0)])])
        .hidden(["harbor"]);
    assert!(!draw(40, 18, &hidden).lines().any(|l| l.contains(" * ")));
}

#[test]
fn a_histogram_counts_into_round_bins_drawn_as_whole_bands() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Durations"), ChartKind::Histogram, [""; 0])
        .series([Series::new("runs", [1.0, 2.0, 7.0, 8.0, 9.0, 12.0])])
        .bins(Bins::Width(5.0));
    let text = draw(40, 18, &p);
    assert!(
        text.contains("0–5") && text.contains("10–15"),
        "the bins' edges:\n{text}"
    );
    assert_eq!(p.say(1).as_deref(), Some("5–10  runs 3"));
    assert_eq!(p.say(2).as_deref(), Some("10–15  runs 1"));
}

#[test]
fn a_box_plot_has_its_quartiles_median_whiskers_and_outliers() {
    let look = look();
    let mut figures: Vec<f64> = (1..=20).map(f64::from).collect();
    figures.push(60.0);
    let samples = vec![figures];
    let p = ChartPanel::new(DashboardPanel::new(&look, "Duration"), ChartKind::Boxplot, ["harbor"])
        .samples(samples.clone());
    let text = draw(40, 18, &p);
    for g in ["┬", "┴", "━", "░", "○"] {
        assert!(text.contains(g), "{g} in:\n{text}");
    }
    assert_eq!(
        p.say(0).as_deref(),
        Some("harbor  High 20, Upper quartile 16, Median 11, Lower quartile 6, Low 1, Count 21")
    );
    let along = ChartPanel::new(DashboardPanel::new(&look, "Duration"), ChartKind::Boxplot, ["harbor"])
        .samples(samples)
        .horizontal(true);
    let text = draw(40, 10, &along);
    for g in ["├", "┤", "┃", "○", "harbor │"] {
        assert!(text.contains(g), "{g} in:\n{text}");
    }
}

#[test]
fn a_bullet_draws_its_bands_darkest_first_its_bar_and_its_target() {
    let look = look();
    let bullet = |look| {
        ChartPanel::new(
            DashboardPanel::new(look, "Orders"),
            ChartKind::Bullet,
            ["harbor", "juniper"],
        )
        .series([
            Series::new("imported", [72.0, 40.0]),
            Series::new("target", [80.0, 60.0]),
        ])
        .thresholds([
            Threshold::new(None, "muted-foreground").label("poor"),
            Threshold::new(Some(60.0), "muted-foreground").label("good"),
        ])
    };
    let p = bullet(&look);
    let text = draw(50, 12, &p);
    assert!(text.contains("harbor │████"), "the bar along from the axis:\n{text}");
    assert!(
        text.contains('┃') && text.contains('░'),
        "the target and the good band:\n{text}"
    );
    assert!(text.contains("■ imported  ■ Target  ▒ poor  ░ good"), "{text}");
    assert_eq!(p.say(0).as_deref(), Some("harbor  imported 72, Target 80"));
    // Its scale ends at a round figure over every figure (80 is one).
    assert!(text.contains(" 80 "), "{text}");
    // Standing, the target is a heavy rule across the strip.
    let up = bullet(&look).horizontal(false);
    let text = draw(50, 16, &up);
    assert!(text.contains("━━━"), "{text}");
    // A hidden band leaves the next one to run from the start.
    let hidden = bullet(&look).hidden(["poor"]);
    let text = draw(50, 12, &hidden);
    assert!(!text.contains('▒') || text.contains("□ poor"), "{text}");
}

// Bands and panels (proposals c100, c101).

use sokkel_tui::{Candle, ChartBand, ChartLayer, ChartMark, ChartZoom, LinkedPanel};

fn days() -> Vec<String> {
    (1..=6).map(|d| d.to_string()).collect()
}

#[test]
fn a_range_shades_its_band_and_draws_its_middle_through_it() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Duration"), ChartKind::Range, days())
        .series([Series::new("harbor", [10.0, 12.0, 15.0, 14.0, 11.0, 9.0])])
        .bands([ChartBand::new(
            "harbor",
            "10-90",
            [5.0, 6.0, 8.0, 9.0, 6.0, 4.0].map(Some),
            [15.0, 18.0, 22.0, 20.0, 16.0, 13.0].map(Some),
        )]);
    let text = draw(40, 18, &p);
    assert!(text.contains('░'), "the band:\n{text}");
    assert!(
        text.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)),
        "the line:\n{text}"
    );
    assert_eq!(p.say(2).as_deref(), Some("3  harbor 15 (8 to 22)"));
}

#[test]
fn a_fan_names_its_median_bands_and_truth_and_bridges_its_history() {
    let look = look();
    let f = |d: usize, k: f64| (d >= 3).then_some(20.0 + k);
    let p = ChartPanel::new(DashboardPanel::new(&look, "Queue"), ChartKind::Fan, days())
        .series([Series {
            name: "queue".into(),
            values: (0..6).map(|d| f(d, 0.0)).collect(),
            color: None,
            dashed: false,
        }])
        .bands([
            ChartBand::new("queue", "5-95", (0..6).map(|d| f(d, -8.0)), (0..6).map(|d| f(d, 8.0))),
            ChartBand::new("queue", "25-75", (0..6).map(|d| f(d, -3.0)), (0..6).map(|d| f(d, 3.0))),
        ])
        .history([Series {
            name: "queue".into(),
            values: (0..6).map(|d| (d < 3).then_some(18.0)).collect(),
            color: None,
            dashed: false,
        }]);
    let text = draw(50, 18, &p);
    assert!(text.contains("■ Median  ░ 5-95  ▒ 25-75  ■ Observed"), "{text}");
    assert_eq!(p.say(4).as_deref(), Some("5  Median 20, 5-95 12 to 28, 25-75 17 to 23"));
    assert_eq!(p.say(1).as_deref(), Some("2  Observed 18"));
    // A hidden band leaves the plot; its words leave the status line.
    let hidden = p.clone().hidden(["5-95"]);
    assert!(!draw(50, 18, &hidden).contains('░') || draw(50, 18, &hidden).contains("□ 5-95"));
    assert_eq!(hidden.say(4).as_deref(), Some("5  Median 20, 25-75 17 to 23"));
}

#[test]
fn a_stream_stacks_its_series_about_the_middle() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Runs"), ChartKind::Stream, days()).series([
        Series::new("succeeded", [6.0, 8.0, 10.0, 8.0, 6.0, 4.0]),
        Series::new("failed", [1.0, 2.0, 1.0, 2.0, 1.0, 2.0]),
    ]);
    let text = draw(40, 18, &p);
    assert!(text.contains('█'), "{text}");
    assert_eq!(p.say(2).as_deref(), Some("3  succeeded 10, failed 1"));
}

#[test]
fn a_two_axis_chart_has_bars_on_the_start_and_a_line_on_the_end() {
    let look = look();
    let p = ChartPanel::new(
        DashboardPanel::new(&look, "Runs"),
        ChartKind::Dual,
        ["Mon", "Tue", "Wed"],
    )
    .series([
        Series::new("runs", [120.0, 140.0, 60.0]),
        Series::new("failure rate", [4.0, 9.5, 2.0]),
    ])
    .right_unit("%");
    let text = draw(40, 18, &p);
    assert!(text.contains('█'), "{text}");
    assert!(
        text.contains(" 9 ") || text.contains(" 10 ") || text.contains(" 10│"),
        "the end's figures:\n{text}"
    );
    assert_eq!(
        p.clone().decimals(1).say(1).as_deref(),
        Some("Tue  runs 140.0, failure rate 9.5 %")
    );
    // Both as bars on one axis where layers say so.
    let one = p.clone().layers([(
        "failure rate",
        ChartLayer {
            mark: ChartMark::Bar,
            right: false,
        },
    )]);
    assert!(one.say(0).unwrap().ends_with("failure rate 4"));
}

#[test]
fn linked_panels_share_their_categories_and_one_hangs() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Harbor"), ChartKind::Linked, days())
        .series([
            Series::new("queued", [4.0, 6.0, 8.0, 6.0, 5.0, 3.0]),
            Series::new("failed", [0.0, 1.0, 3.0, 0.0, 2.0, 1.0]),
        ])
        .panels([(
            "failed",
            LinkedPanel {
                mark: ChartMark::Bar,
                hang: true,
                weight: 1.0,
            },
        )]);
    let text = draw(40, 20, &p);
    assert!(
        text.contains("queued") && text.contains("failed"),
        "each panel named:\n{text}"
    );
    assert_eq!(p.say(2).as_deref(), Some("3  queued 8, failed 3"));
    // A hidden series drops its panel.
    let one = p.clone().hidden(["failed"]);
    let text = draw(40, 20, &one);
    assert_eq!(text.matches("failed").count(), 1, "only its legend entry:\n{text}");
}

#[test]
fn a_zoom_draws_and_says_the_window_of_linked_panels() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Harbor"), ChartKind::Linked, days()).series([
        Series::new("queued", [4.0, 6.0, 80.0, 6.0, 5.0, 3.0]),
        Series::new("failed", [0.0, 1.0, 3.0, 0.0, 2.0, 1.0]),
    ]);
    assert_eq!(p.window(), None, "no zoom: every category");
    let z = p.clone().zoom(ChartZoom::Categories("4".into(), "6".into()));
    assert_eq!(z.window(), Some((3, 5)));
    assert_eq!(
        z.say(0).as_deref(),
        Some("4  queued 6, failed 0"),
        "counted from the window's first"
    );
    assert_eq!(z.say(3), None);
    let text = draw(40, 20, &z);
    assert!(!text.contains("80"), "the axis fits the figures in view:\n{text}");
    assert!(text.contains('4') && text.contains('6'), "{text}");
    // By percent: the categories whose places fall inside it.
    assert_eq!(p.clone().zoom(ChartZoom::Percent(20.0, 60.0)).window(), Some((1, 3)));
    assert_eq!(p.clone().zoom(ChartZoom::Percent(0.0, 100.0)).window(), None);
    assert_eq!(p.clone().zoom(ChartZoom::Percent(50.0, 55.0)).window(), Some((3, 3)));
    // Other kinds draw every category.
    let bars = ChartPanel::new(DashboardPanel::new(&look, "Harbor"), ChartKind::Bar, days())
        .zoom(ChartZoom::Percent(0.0, 50.0));
    assert_eq!(bars.window(), None);
}

#[test]
fn a_zoomed_candlestick_reads_its_averages_from_before_the_window() {
    let look = look();
    let candles = [
        Candle::new(10.0, 14.0, 8.0, 12.0).volume(100.0),
        Candle::new(12.0, 13.0, 7.0, 9.0).volume(80.0),
        Candle::new(9.0, 15.0, 9.0, 14.0).volume(120.0),
    ];
    let p = ChartPanel::new(
        DashboardPanel::new(&look, "Depth"),
        ChartKind::Candlestick,
        ["1", "2", "3"],
    )
    .candles(candles.map(Some))
    .averages([2])
    .volume("runs")
    .zoom(ChartZoom::Categories("2".into(), "3".into()));
    assert_eq!(
        p.say(0).as_deref(),
        Some("2  Open 12, High 13, Low 7, Close 9, Average 2 10, runs 80"),
        "the average reads the close before the window: without it there would be none"
    );
    let text = draw(40, 22, &p);
    assert!(text.contains("runs"), "{text}");
}

#[test]
fn a_candlestick_has_wicks_bodies_volume_and_an_average() {
    let look = look();
    let candles = [
        Candle::new(10.0, 14.0, 8.0, 12.0).volume(100.0),
        Candle::new(12.0, 13.0, 7.0, 9.0).volume(80.0),
        Candle::new(9.0, 15.0, 9.0, 14.0).volume(120.0),
    ];
    let p = ChartPanel::new(
        DashboardPanel::new(&look, "Depth"),
        ChartKind::Candlestick,
        ["1", "2", "3"],
    )
    .candles(candles.map(Some))
    .averages([2])
    .volume("runs");
    let text = draw(40, 22, &p);
    assert!(text.contains('│') && text.contains("runs"), "{text}");
    assert!(text.contains("■ Rise  ■ Fall  ■ Average 2"), "{text}");
    assert_eq!(
        p.say(1).as_deref(),
        Some("2  Open 12, High 13, Low 7, Close 9, Average 2 10, runs 80")
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 22));
    (&p).render(buf.area, &mut buf);
    let red = look.terminal(look.color("critical"));
    assert!(
        buf.content().iter().any(|c| c.fg == red || c.bg == red),
        "a fall in critical"
    );
    // Rises hidden: only the falls stand.
    assert_eq!(p.clone().hidden(["Rise"]).say(0).as_deref(), Some("1  runs 100"));
}

// The zoom's slider (proposal c101, chart's cells note).

use sokkel_tui::{Key, KeyPress, Pointer, PointerKind, ZoomEnd, ZoomGrab};

fn twelve() -> Vec<String> {
    [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .map(String::from)
    .to_vec()
}

fn zoomed(look: &Look, from: usize, to: usize) -> ChartPanel<'_> {
    ChartPanel::new(DashboardPanel::new(look, "Harbor"), ChartKind::Linked, twelve())
        .series([
            Series::new("queued", (0..12).map(|i| i as f64)),
            Series::new("failed", (0..12).map(|i| (i % 3) as f64)),
        ])
        .zoom(ChartZoom::Window(from, to))
}

fn key(k: Key) -> KeyPress {
    KeyPress {
        key: k,
        ctrl: false,
        alt: false,
        shift: false,
    }
}

#[test]
fn the_zoom_is_a_slider_of_two_thumbs_under_the_last_panel() {
    let look = look();
    let p = zoomed(&look, 3, 7);
    let area = Rect::new(0, 0, 60, 22);
    let (row, a, b) = p.zoom_slider(area).expect("a slider");
    assert!(a.x < b.x && row.contains(a) && row.contains(b));
    let mut buf = Buffer::empty(area);
    (&p).render(area, &mut buf);
    let g = look.glyphs();
    assert_eq!(buf[(a.x, a.y)].symbol(), g.status_dot);
    assert_eq!(buf[(b.x, b.y)].symbol(), g.status_dot);
    assert_eq!(buf[(a.x, a.y)].fg, look.token("ring"));
    assert_eq!(buf[(a.x + 1, a.y)].symbol(), g.heavy_rule, "the window in view");
    assert_eq!(buf[(a.x + 1, a.y)].fg, look.token("primary"));
    assert_eq!(buf[(row.x, row.y)].symbol(), g.rule, "the whole axis");
    // Under the categories' labels, over the legend.
    let text = snapshot::text(&buf);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[row.y as usize - 1].contains("Apr"), "{text}");
    assert!(lines[row.y as usize + 1].contains("queued"), "{text}");
    // A chart with no zoom has none, and is a row shorter.
    let whole = zoomed(&look, 0, 11);
    assert!(
        whole.zoom_slider(area).is_some(),
        "the whole axis in view still has its slider"
    );
    let none = ChartPanel::new(DashboardPanel::new(&look, "Harbor"), ChartKind::Linked, twelve()).series([
        Series::new("queued", (0..12).map(|i| i as f64)),
        Series::new("failed", (0..12).map(|i| (i % 3) as f64)),
    ]);
    assert!(none.zoom_slider(area).is_none());
    assert_eq!(p.height(60), none.height(60) + 1);
    // Focus draws the ring either side of the thumb; without color the thumb is reversed.
    let focused = p.clone().zoom_focus(Some(ZoomEnd::End));
    let mut buf = Buffer::empty(area);
    (&focused).render(area, &mut buf);
    assert_eq!(buf[(b.x - 1, b.y)].symbol(), g.ring_start);
    assert_eq!(buf[(b.x + 1, b.y)].symbol(), g.ring_end);
    let bare = look.clone().with_depth(Depth::None);
    let plain = zoomed(&bare, 3, 7).zoom_focus(Some(ZoomEnd::Start));
    let mut buf = Buffer::empty(area);
    (&plain).render(area, &mut buf);
    assert!(buf[(a.x, a.y)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn the_zoom_keys_move_an_end_or_the_window_and_the_status_line_says_it() {
    let look = look();
    let p = zoomed(&look, 3, 7);
    assert_eq!(p.say_window().as_deref(), Some("Apr to Aug"));
    let k = |end, k| p.zoom_key(end, key(k));
    assert_eq!(k(ZoomEnd::Start, Key::Left), Some(ChartZoom::Window(2, 7)));
    assert_eq!(k(ZoomEnd::Start, Key::Down), Some(ChartZoom::Window(2, 7)));
    assert_eq!(k(ZoomEnd::Start, Key::Right), Some(ChartZoom::Window(4, 7)));
    assert_eq!(k(ZoomEnd::End, Key::Up), Some(ChartZoom::Window(3, 8)));
    assert_eq!(k(ZoomEnd::End, Key::Left), Some(ChartZoom::Window(3, 6)));
    // The whole window its own width, to the axis's ends at most.
    assert_eq!(k(ZoomEnd::Start, Key::PageUp), Some(ChartZoom::Window(0, 4)));
    assert_eq!(k(ZoomEnd::End, Key::PageDown), Some(ChartZoom::Window(7, 11)));
    // Home and End take the end with focus to the axis's first or last.
    assert_eq!(k(ZoomEnd::Start, Key::Home), Some(ChartZoom::Window(0, 7)));
    assert_eq!(k(ZoomEnd::End, Key::End), Some(ChartZoom::Window(3, 11)));
    assert_eq!(
        k(ZoomEnd::Start, Key::End),
        Some(ChartZoom::Window(7, 7)),
        "never past the other end"
    );
    assert_eq!(k(ZoomEnd::Start, Key::Enter), None);
    // One category in view at least.
    let one = zoomed(&look, 5, 5);
    assert_eq!(
        one.zoom_key(ZoomEnd::Start, key(Key::Right)),
        Some(ChartZoom::Window(5, 5))
    );
    assert_eq!(
        one.zoom_key(ZoomEnd::End, key(Key::Left)),
        Some(ChartZoom::Window(5, 5))
    );
    assert_eq!(one.say_window().as_deref(), Some("Jun"));
    // The app gives the window back: the chart draws and says those categories.
    let moved = zoomed(&look, 0, 4);
    assert_eq!(moved.window(), Some((0, 4)));
    assert_eq!(moved.say_window().as_deref(), Some("Jan to May"));
    let words = ChartWords {
        to: "til".into(),
        ..ChartWords::default()
    };
    assert_eq!(
        p.clone().chart_words(words).say_window().as_deref(),
        Some("Apr til Aug")
    );
}

#[test]
fn the_pointer_drags_an_end_the_window_or_the_panels_and_the_wheel_zooms() {
    let look = look();
    let p = zoomed(&look, 3, 7);
    let area = Rect::new(0, 0, 60, 22);
    let (row, a, b) = p.zoom_slider(area).unwrap();
    let at = |kind, x: u16, y: u16| Pointer::new(kind, Position::new(x, y));
    let mut grab = None;
    // A drag on the start's thumb moves it.
    assert!(
        p.zoom_pointer(area, at(PointerKind::Press, a.x, a.y), &mut grab)
            .is_some()
    );
    assert_eq!(grab, Some(ZoomGrab::End(ZoomEnd::Start)));
    match p.zoom_pointer(area, at(PointerKind::Drag, row.x, row.y), &mut grab) {
        Some(ChartZoom::Window(0, 7)) => {}
        other => panic!("{other:?}"),
    }
    // Never past the other end.
    match p.zoom_pointer(area, at(PointerKind::Drag, row.right() - 1, row.y), &mut grab) {
        Some(ChartZoom::Window(7, 7)) => {}
        other => panic!("{other:?}"),
    }
    p.zoom_pointer(area, at(PointerKind::Release, a.x, a.y), &mut grab);
    assert_eq!(grab, None);
    // A drag on the window between the thumbs moves it whole.
    let mid = (a.x + b.x) / 2;
    p.zoom_pointer(area, at(PointerKind::Press, mid, row.y), &mut grab);
    assert!(matches!(grab, Some(ZoomGrab::Window { panel: false, .. })));
    match p.zoom_pointer(area, at(PointerKind::Drag, mid + 10, row.y), &mut grab) {
        Some(ChartZoom::Window(s, e)) => assert!(s > 3 && e - s == 4, "{s} {e}"),
        other => panic!("{other:?}"),
    }
    grab = None;
    // A drag across a panel moves the window the other way, the category taken under the pointer.
    p.zoom_pointer(area, at(PointerKind::Press, 40, 6), &mut grab);
    assert!(matches!(grab, Some(ZoomGrab::Window { panel: true, .. })));
    match p.zoom_pointer(area, at(PointerKind::Drag, 20, 6), &mut grab) {
        Some(ChartZoom::Window(s, e)) => assert!(s > 3 && e - s == 4, "{s} {e}"),
        other => panic!("{other:?}"),
    }
    // Ctrl with the wheel narrows (up) or widens (down) the window about the pointer.
    let mut wheel = at(PointerKind::ScrollUp, mid, row.y);
    assert_eq!(p.zoom_pointer(area, wheel, &mut None), None, "the wheel alone scrolls");
    wheel.ctrl = true;
    match p.zoom_pointer(area, wheel, &mut None) {
        Some(ChartZoom::Window(s, e)) => assert!(e - s < 4 && s >= 3 && e <= 7, "{s} {e}"),
        other => panic!("{other:?}"),
    }
    wheel.kind = PointerKind::ScrollDown;
    match p.zoom_pointer(area, wheel, &mut None) {
        Some(ChartZoom::Window(s, e)) => assert!(e - s > 4, "{s} {e}"),
        other => panic!("{other:?}"),
    }
}

// The calendar (chart's cells note).

fn calendar<'a>(look: &'a Look, days: &[(String, Option<f64>)]) -> ChartPanel<'a> {
    let mut s = Series::new("runs", []);
    s.values = days.iter().map(|(_, v)| *v).collect();
    ChartPanel::new(
        DashboardPanel::new(look, "Runs a day"),
        ChartKind::Calendar,
        days.iter().map(|(d, _)| d.clone()),
    )
    .series([s])
}

fn march() -> Vec<(String, Option<f64>)> {
    (1..=31)
        .map(|d| (format!("2026-03-{d:02}"), (d != 17).then_some(d as f64)))
        .collect()
}

#[test]
fn one_month_is_a_wall_calendar_of_its_dates_and_shades() {
    let look = look();
    let p = calendar(&look, &march());
    let area = Rect::new(0, 0, 50, p.height(50));
    let mut buf = Buffer::empty(area);
    (&p).render(area, &mut buf);
    let text = snapshot::text(&buf);
    let lines: Vec<&str> = text.lines().collect();
    let head = lines
        .iter()
        .position(|l| l.contains("M    T    W    T    F    S    S"))
        .expect(&text);
    // March 2026 starts on a Sunday: its 1 in the last column, then a row a week.
    let first = lines[head + 1];
    let sunday = first.find(" 1").expect(&text);
    let monday = lines[head + 2].find(" 2").unwrap();
    assert_eq!(sunday - monday, 30, "seven days of five columns:\n{text}");
    assert!(
        lines[head + 6].contains("30") && lines[head + 6].contains("31"),
        "{text}"
    );
    // Each day its two columns of shade, lightest lowest, in chart-2; the 17th missing.
    let shades = look.glyphs().shades;
    let row2 = head as u16 + 2;
    let x2 = (0..50).find(|&x| buf[(x, row2)].symbol() == "2").unwrap();
    assert_eq!(buf[(x2 + 1, row2)].symbol(), shades[0], "the 2nd, low");
    assert_eq!(buf[(x2 + 1, row2)].fg, look.token("chart-2"));
    assert_eq!(buf[(x2 + 2, row2)].symbol(), shades[0]);
    assert!(text.contains(&format!("17{}", look.glyphs().missing)), "{text}");
    assert!(text.contains(&format!("31{}", shades[3])), "the highest:\n{text}");
    let frame = DashboardPanel::new(&look, "Runs a day");
    let framed = 50 - frame.layout(Rect::new(0, 0, 50, 50)).body.height;
    assert_eq!(
        p.height(50),
        framed + 1 + 6,
        "the frame's rows, the weekdays' row and six weeks"
    );
    // The day under the pointer is said.
    let at = Position::new(x2 + 1, row2);
    let i = p.category_at(area, at).expect("the 2nd");
    assert_eq!(p.say(i).as_deref(), Some("2026-03-02  runs 2"));
    let line = text.lines().nth(head + 4).unwrap();
    let missing = line[..line.find("17").unwrap()].chars().count() as u16;
    assert_eq!(p.category_at(area, Position::new(missing + 2, head as u16 + 4)), None);
    // colors.value names another token.
    let other = p.clone().colors([("value", "chart-4")]);
    let mut buf = Buffer::empty(area);
    (&other).render(area, &mut buf);
    assert_eq!(buf[(x2 + 1, row2)].fg, look.token("chart-4"));
}

#[test]
fn more_months_run_their_weeks_across_with_the_months_named() {
    let look = look();
    let start = sokkel_tui::Day::new(2026, 1, 1).unwrap();
    let quarter: Vec<(String, Option<f64>)> = (0..90).map(|k| (start.plus(k).iso(), Some(k as f64))).collect();
    let p = calendar(&look, &quarter);
    let w = 50;
    let area = Rect::new(0, 0, w, p.height(w));
    let frame = DashboardPanel::new(&look, "Runs a day");
    let framed = w - frame.layout(Rect::new(0, 0, w, w)).body.height;
    assert_eq!(p.height(w), framed + 8, "the months' row and seven days");
    let mut buf = Buffer::empty(area);
    (&p).render(area, &mut buf);
    let text = snapshot::text(&buf);
    let lines: Vec<&str> = text.lines().collect();
    let months = lines
        .iter()
        .position(|l| l.contains("Jan") && l.contains("Feb"))
        .expect(&text);
    assert!(lines[months].contains("Mar"));
    for (k, l) in "MTWTFSS".chars().enumerate() {
        assert!(
            lines[months + 1 + k].trim_start_matches(['│', ' ']).starts_with(l),
            "{text}"
        );
    }
    // 14 weeks at two columns each fit 50; Jan 1 2026 is a Thursday, in the first week's column.
    let jan = lines[months][..lines[months].find("Jan").unwrap()].chars().count();
    let thursday = lines[months + 4];
    let shade = look.glyphs().shades[0];
    assert_eq!(
        thursday.chars().nth(jan).map(String::from).as_deref(),
        Some(shade),
        "{text}"
    );
    // Where every week does not fit at two, a day is one column.
    let year: Vec<(String, Option<f64>)> = (0..365).map(|k| (start.plus(k).iso(), Some(1.0))).collect();
    let y = calendar(&look, &year);
    let area = Rect::new(0, 0, 80, y.height(80));
    let mut buf = Buffer::empty(area);
    (&y).render(area, &mut buf);
    let text = snapshot::text(&buf);
    let monday = text
        .lines()
        .find(|l| l.contains("M ") && l.contains(shade.repeat(4).as_str()));
    assert!(monday.is_some_and(|l| l.matches(shade).count() >= 52), "{text}");
    // horizontal(false) draws a single month as a wall calendar still, and true runs it across.
    let across = calendar(&look, &march()).horizontal(true);
    assert_eq!(across.height(50), framed + 8);
    // The day under the pointer, across.
    let p2 = calendar(&look, &quarter);
    let area = Rect::new(0, 0, w, p2.height(w));
    let i = p2
        .category_at(area, Position::new(jan as u16, months as u16 + 4))
        .expect("Jan 1");
    assert_eq!(p2.say(i).as_deref(), Some("2026-01-01  runs 0"));
}
