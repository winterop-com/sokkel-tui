//! The dashboard: the grid's spans, thresholds, values, the sparkline, the stat tile, the panel.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use sokkel_tui::dashboard::{format_value, grid, sparkline, threshold_color};
use sokkel_tui::{
    Arranged, ColorMode, DashboardPanel, Direction, Look, PanelFigure, PanelRead, Scheme, Span, StatPanel, Threshold,
    snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(w: u16, h: u16, widget: impl Widget) -> String {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    widget.render(buf.area, &mut buf);
    snapshot::text(&buf)
}

#[test]
fn spans_read_the_grids_own_width() {
    assert_eq!(Span::Sixth.columns(130), 2, "wide: as named");
    assert_eq!(Span::Sixth.columns(90), 4, "tablet-wide: a sixth takes a third");
    assert_eq!(Span::Half.columns(90), 12, "tablet-wide: the rest the row");
    assert_eq!(Span::Quarter.columns(60), 6, "phone-wide: a quarter half");
    let look = look();
    let rects = grid(
        &look,
        Rect::new(0, 0, 130, 40),
        &[(Span::Half, 5), (Span::Half, 7), (Span::Full, 3)],
    );
    // 130 columns less the column between: 64 and 65, the twelfths sharing the odd one.
    assert_eq!(rects[0], Rect::new(0, 0, 64, 5));
    assert_eq!((rects[1].x, rects[1].width), (65, 65), "a column apart");
    assert_eq!(rects[2].y, 8, "the next row under the tallest, a row apart");
}

#[test]
fn a_threshold_scale_colors_a_reading_and_values_read_as_en_us() {
    let scale = [
        Threshold::new(None, "critical"),
        Threshold::new(Some(95.0), "warning"),
        Threshold::new(Some(99.0), "good"),
    ];
    assert_eq!(threshold_color(&scale, 80.0), Some("critical"));
    assert_eq!(threshold_color(&scale, 97.0), Some("warning"));
    assert_eq!(threshold_color(&scale, 99.0), Some("good"));
    assert_eq!(format_value(3526.0, 0), "3,526");
    assert_eq!(format_value(99.34, 1), "99.3");
    assert_eq!(format_value(-1234567.5, 1), "-1,234,567.5");
    let look = look();
    assert_eq!(
        sparkline(&look, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0], 8),
        "▁▂▃▄▅▆▇█"
    );
}

#[test]
fn a_stat_tile_says_its_value_unit_change_meter_and_no_data() {
    let look = look();
    let tile = StatPanel::new(&look, "Success rate", Some(98.7))
        .unit("%")
        .decimals(1)
        .delta(0.4, "vs yesterday", true)
        .target(99.5, Some((90.0, 100.0)));
    let text = draw(40, tile.height(), &tile);
    assert!(
        text.contains("Success rate") && text.contains("↑ 0.4 vs yesterday"),
        "{text}"
    );
    assert!(text.contains("98.7 %"));
    assert!(text.contains("Target 99.5") && text.contains('━'));
    let none = StatPanel::new(&look, "Disk on harbor", None).stale("since 11:58");
    let text = draw(30, none.height(), &none);
    assert!(text.contains("No data") && text.contains("◷ since 11:58"));
    let filled = StatPanel::new(&look, "Failed", Some(3.0))
        .color("critical")
        .color_mode(ColorMode::Background);
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 5));
    (&filled).render(buf.area, &mut buf);
    assert_eq!(
        buf[(2, 1)].bg,
        look.token("critical"),
        "the tile in the reading's color"
    );
}

#[test]
fn a_panel_keeps_its_states_apart() {
    let look = look();
    let text = |read: PanelRead| {
        draw(
            50,
            9,
            &DashboardPanel::new(&look, "Runs by project")
                .subtitle("today")
                .read(read),
        )
    };
    assert!(text(PanelRead::Empty).contains("No data for this range."));
    // What failed is the error's own words, else the panel's (dashboard-panel's failure).
    let failed = text(PanelRead::Failed(Some("harbor.example.org answered 502".into())));
    assert!(failed.contains("harbor.example.org answered 502") && failed.contains("Retry"));
    assert!(text(PanelRead::Failed(None)).contains("This panel could not load."));
    assert!(text(PanelRead::Loading(400)).contains("Loading"));
    assert!(!text(PanelRead::Loading(100)).contains("Loading"), "not before 300 ms");
    let stale = draw(50, 9, &DashboardPanel::new(&look, "Schedules").stale("since 11:58"));
    assert!(stale.contains("◷ since 11:58"));
}

#[test]
fn a_time_series_draws_its_lines_axis_labels_and_legend() {
    use sokkel_tui::{Legend, Series, TimeSeriesPanel};
    let look = look();
    let hours: Vec<String> = (0..12).map(|h| format!("{h:02}")).collect();
    let p = TimeSeriesPanel::new(DashboardPanel::new(&look, "Runs per hour"), hours)
        .series([
            Series::new("succeeded", (0..12).map(|h| 50.0 + h as f64)),
            Series::new("yesterday", (0..12).map(|h| 48.0 + h as f64)).dashed(),
        ])
        .legend(Legend::Table);
    let text = draw(70, 16, &p);
    assert!(
        text.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)),
        "lines in braille: {text}"
    );
    // The legend table's heads are the spec's words (chartLegend.*), Min to Current.
    assert!(text.contains("00") && text.contains("Min") && text.contains("Current") && text.contains("Series"));
    assert!(text.contains("succeeded") && text.contains("61"), "the current figure");
    // One series with an area: block columns.
    let area = TimeSeriesPanel::new(DashboardPanel::new(&look, "p95"), ["a", "b", "c"])
        .series([Series::new("p95", [1.0, 2.0, 3.0])])
        .legend(Legend::None);
    assert!(draw(40, 12, &area).contains('█'));
}

#[test]
fn an_expanded_panel_takes_the_window_and_clears_what_stood_there() {
    let window = Rect::new(0, 0, 120, 30);
    assert_eq!(DashboardPanel::expanded_area(window), Rect::new(2, 1, 116, 28));
    assert_eq!(
        DashboardPanel::expanded_area(Rect::new(0, 0, 60, 20)),
        Rect::new(0, 0, 60, 20),
        "a sheet below md"
    );
    let look = look();
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 6));
    buf.set_string(3, 3, "leftover", ratatui::style::Style::new());
    (&DashboardPanel::new(&look, "Runs")).render(buf.area, &mut buf);
    assert!(!snapshot::text(&buf).contains("leftover"));
}

#[test]
fn stacked_series_share_a_column_and_a_step_holds_its_value() {
    use sokkel_tui::{Series, TimeSeriesPanel};
    let look = look();
    let p = TimeSeriesPanel::new(DashboardPanel::new(&look, "Runs"), ["a", "b"])
        .series([
            Series::new("succeeded", [6.0, 6.0]).color("good"),
            Series::new("failed", [2.0, 2.0]).color("critical"),
        ])
        .stacked(true)
        .legend(sokkel_tui::Legend::None);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 14));
    (&p).render(buf.area, &mut buf);
    let (good, bad) = (look.token("good"), look.token("critical"));
    let colors: Vec<_> = (0..14)
        .flat_map(|y| (0..40).map(move |x| (x, y)))
        .map(|(x, y)| buf[(x, y)].fg)
        .collect();
    assert!(colors.contains(&good) && colors.contains(&bad), "both bands drawn");
    // Stepped: a held value draws a flat run of dots before its jump.
    let step = TimeSeriesPanel::new(DashboardPanel::new(&look, "Queue"), ["a", "b", "c"])
        .series([Series::new("queued", [1.0, 5.0, 1.0])])
        .fill(sokkel_tui::Fill::None)
        .step(true)
        .legend(sokkel_tui::Legend::None);
    let text = draw(40, 14, &step);
    assert!(text.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)));
}

#[test]
fn a_stat_tiles_change_takes_its_direction_and_a_locales_minus() {
    let look = look();
    let g = look.glyphs();
    let flat = StatPanel::new(&look, "Retries", Some(4.0))
        .change("0", "vs yesterday", None)
        .direction(Direction::Flat);
    let text = draw(40, flat.height_at(40), &flat);
    assert!(text.contains(&format!("{} 0 vs yesterday", g.arrow_right)), "{text}");
    let minus = StatPanel::new(&look, "Disk free", Some(61.0)).change("\u{2212}4 %", "", Some(false));
    let text = draw(40, minus.height_at(40), &minus);
    assert!(text.contains(&format!("{} \u{2212}4 %", g.arrow_down)), "{text}");
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, minus.height_at(40)));
    (&minus).render(buf.area, &mut buf);
    let x = snapshot::text(&buf)
        .lines()
        .nth(1)
        .unwrap()
        .chars()
        .position(|c| c == '\u{2212}')
        .unwrap();
    assert_eq!(buf[(x as u16, 1)].fg, look.fill("stat-panel.base.bad.delta", "ink"));
    // The figure form: a fall drawn down, a zero given flat.
    let fell = StatPanel::new(&look, "Queued", Some(12.0)).delta(-3.0, "vs yesterday", false);
    assert!(draw(40, 6, &fell).contains(g.arrow_down));
    let held = StatPanel::new(&look, "Queued", Some(12.0))
        .delta(0.0, "vs yesterday", false)
        .direction(Direction::Flat);
    assert!(draw(40, 6, &held).contains(g.arrow_right));
}

#[test]
fn a_narrow_stat_tile_puts_the_change_under_its_title() {
    let look = look();
    let tile = StatPanel::new(&look, "Median duration of nightly-export", Some(41.0))
        .unit("s")
        .change("-3s", "vs last week", Some(true));
    assert!(!tile.head_wraps(60), "both fit whole on one row");
    assert_eq!(tile.height_at(60), tile.height());
    assert!(tile.head_wraps(36));
    assert_eq!(tile.height_at(36), tile.height() + 1, "a row more");
    let text = draw(36, tile.height_at(36), &tile);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[1].contains("Median duration of nightly-expo"), "{text}");
    assert!(!lines[1].contains("-3s"), "{text}");
    assert!(
        lines[2].contains("-3s vs last week"),
        "the change with what it is against: {text}"
    );
    assert!(lines[3].contains("41 s"), "the value under them: {text}");
    let wide = draw(60, tile.height(), &tile);
    assert!(wide.lines().nth(1).unwrap().contains("nightly-export"));
    assert!(wide.lines().nth(1).unwrap().contains("-3s vs last week"));
}

fn runs(look: &Look) -> DashboardPanel<'_> {
    DashboardPanel::new(look, "Runs per hour").subtitle("today").figure(
        PanelFigure::new("81")
            .unit("runs")
            .change("+40%")
            .good(true)
            .compared("vs. yesterday at this time"),
    )
}

#[test]
fn a_panels_figure_stands_beside_the_title_or_drops_under_it() {
    let look = look();
    let g = look.glyphs();
    let p = runs(&look).menu(true);
    let wide = Rect::new(0, 0, 90, 8);
    assert!(!p.figure_drops(wide));
    assert_eq!(p.head_rows(wide), 1);
    let text = draw(90, 8, &p);
    let head = text.lines().nth(1).unwrap();
    assert!(
        head.contains(&format!(
            "Runs per hour today 81 runs {} +40% vs. yesterday at this time",
            g.arrow_up
        )),
        "{text}"
    );
    let mut buf = Buffer::empty(wide);
    (&p).render(wide, &mut buf);
    let at = |needle: &str| head.find(needle).map(|b| head[..b].chars().count() as u16).unwrap();
    assert_eq!(
        buf[(at("+40%"), 1)].fg,
        look.fill("dashboard-panel.base.rest.figureChange", "ink")
    );
    assert_eq!(buf[(at("runs"), 1)].fg, look.token("muted-foreground"));

    let narrow = Rect::new(0, 0, 44, 8);
    assert!(p.figure_drops(narrow));
    assert_eq!(p.head_rows(narrow), 2);
    assert_eq!(
        p.layout(narrow).body.y,
        p.layout(wide).body.y + 1,
        "the body a row lower"
    );
    assert_eq!(p.layout(narrow).menu.unwrap().y, 1, "the tools stay on the title's row");
    let text = draw(44, 8, &p);
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[1].contains("Runs per hour today") && !lines[1].contains("81"),
        "{text}"
    );
    assert!(
        lines[2].contains("81 runs") && lines[2].contains(g.ellipsis),
        "cut at the end: {text}"
    );
    assert!(
        lines[3].starts_with(look.box_glyphs("radius-surface").tee_start),
        "{text}"
    );

    // Not good: critical-ink; flat by direction.
    let bad = DashboardPanel::new(&look, "Failed runs")
        .figure(PanelFigure::new("7").change("0").direction(Direction::Flat).good(false));
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 6));
    (&bad).render(buf.area, &mut buf);
    let head = snapshot::text(&buf).lines().nth(1).unwrap().to_string();
    assert!(head.contains(&format!("7 {} 0", g.arrow_right)), "{head}");
    let x = head.chars().position(|c| c.to_string() == g.arrow_right).unwrap() as u16;
    assert_eq!(buf[(x, 1)].fg, look.token("critical-ink"));
}

#[test]
fn an_arranged_narrow_head_gives_the_figure_then_the_tools_a_row() {
    let look = look();
    let p = DashboardPanel::new(&look, "Failed runs")
        .figure(PanelFigure::new("7").change("+3").good(false).compared("vs. yesterday"))
        .stale("since 11:58")
        .arranged(Arranged::new(Span::Third));
    let area = Rect::new(0, 0, 30, 10);
    assert!(p.head_wraps(area) && p.figure_drops(area));
    assert_eq!(p.head_rows(area), 3);
    assert_eq!(p.layout(area).grip.unwrap().y, 3, "the tools on the head's last row");
    let text = draw(30, 10, &p);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[1].contains("Failed runs"), "{text}");
    assert!(lines[2].contains("7 ") && lines[2].contains("+3"), "{text}");
    assert!(
        lines[3].contains(look.glyphs().stale) && lines[3].contains(look.glyphs().grip),
        "{text}"
    );
    assert!(
        lines[4].starts_with(look.box_glyphs("radius-surface").tee_start),
        "{text}"
    );
}
