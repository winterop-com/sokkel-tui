//! The value axis' least step: parts/chart's `minStep` (ChartPanel::min_step, right_min_step) and
//! the time series panel's `decimals`, one step of the last place written. Counts from 0 to 1 are
//! written at 0 and 1, never at a half.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use sokkel_tui::{
    ChartKind, ChartLayer, ChartMark, ChartPanel, DashboardPanel, Look, Scheme, Series, TimeSeriesPanel, snapshot,
};

fn look() -> Look {
    Look::new("tidevann", Scheme::Dark).unwrap()
}

fn draw(w: u16, h: u16, widget: impl Widget) -> String {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    widget.render(buf.area, &mut buf);
    snapshot::text(&buf)
}

/// The figures written in a drawing, top to bottom and start to end.
fn figures(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || "│·─".contains(c))
        .filter(|w| !w.is_empty() && w.parse::<f64>().is_ok())
        .map(str::to_owned)
        .collect()
}

const DAYS: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];

/// Failed runs a day: none or one, a count.
fn failed() -> Series {
    Series::new("Failed", [0.0, 1.0, 0.0, 1.0, 1.0])
}

fn bars(look: &Look) -> ChartPanel<'_> {
    ChartPanel::new(DashboardPanel::new(look, "Failed"), ChartKind::Bar, DAYS).series([failed()])
}

#[test]
fn counts_with_no_decimals_are_written_at_whole_figures_up_and_along() {
    let look = look();
    let text = draw(40, 16, &bars(&look));
    assert_eq!(figures(&text), ["1", "0"], "no half between them:\n{text}");
    let text = draw(40, 16, &bars(&look).horizontal(true));
    assert_eq!(figures(&text), ["0", "1"], "along the foot:\n{text}");
}

#[test]
fn a_least_step_holds_whatever_the_decimals() {
    let look = look();
    // Tenths are written at tenths: the half is a figure the chart can write.
    let text = draw(40, 16, &bars(&look).decimals(1));
    assert_eq!(figures(&text), ["1.0", "0.5", "0.0"], "{text}");
    // min_step 1 keeps them whole, up, along and on a scatter's value axis.
    let text = draw(40, 16, &bars(&look).decimals(1).min_step(1.0));
    assert_eq!(figures(&text), ["1.0", "0.0"], "{text}");
    let text = draw(40, 16, &bars(&look).decimals(1).min_step(1.0).horizontal(true));
    assert_eq!(figures(&text), ["0.0", "1.0"], "{text}");
    // The top is held to a whole step: figures to 0.4 reach 1.
    let low = ChartPanel::new(DashboardPanel::new(&look, "Failed"), ChartKind::Bar, DAYS)
        .series([Series::new("Failed", [0.0, 0.4, 0.2, 0.1, 0.3])])
        .decimals(1)
        .min_step(1.0);
    let text = draw(40, 16, &low);
    assert_eq!(figures(&text), ["1.0", "0.0"], "{text}");
    // A fixed end stays where max puts it.
    let text = draw(40, 16, &bars(&look).range(None, Some(3.0)));
    assert_eq!(figures(&text), ["3", "2", "0"], "{text}");
}

#[test]
fn each_axis_of_a_two_axis_chart_keeps_its_own_least_step() {
    let look = look();
    let dual = || {
        ChartPanel::new(DashboardPanel::new(&look, "Failed"), ChartKind::Dual, DAYS)
            .series([failed(), Series::new("Retried", [1.0, 0.0, 1.0, 1.0, 0.0])])
            .layers([
                (
                    "Failed",
                    ChartLayer {
                        mark: ChartMark::Bar,
                        right: false,
                    },
                ),
                (
                    "Retried",
                    ChartLayer {
                        mark: ChartMark::Line,
                        right: true,
                    },
                ),
            ])
            .decimals(1)
    };
    let text = draw(40, 16, &dual());
    assert_eq!(text.matches("0.5").count(), 2, "both axes at tenths:\n{text}");
    let text = draw(40, 16, &dual().min_step(1.0));
    assert_eq!(
        text.matches("0.5").count(),
        0,
        "both whole, the end taking the chart's:\n{text}"
    );
    let text = draw(40, 16, &dual().right_min_step(1.0));
    assert_eq!(
        text.matches("0.5").count(),
        1,
        "the start at tenths, the end whole:\n{text}"
    );
}

#[test]
fn every_linked_panel_reaches_a_whole_step() {
    let look = look();
    let p = ChartPanel::new(DashboardPanel::new(&look, "Harbor"), ChartKind::Linked, DAYS).series([
        Series::new("queued", [4.0, 6.0, 8.0, 6.0, 5.0]),
        Series::new("failed", [0.0, 0.4, 0.2, 0.0, 0.1]),
    ]);
    let text = draw(40, 20, &p);
    assert_eq!(figures(&text), ["8", "0", "1", "0"], "{text}");
}

fn panel(look: &Look, values: [f64; 5]) -> TimeSeriesPanel<'_> {
    TimeSeriesPanel::new(DashboardPanel::new(look, "Failed"), DAYS).series([Series::new("Failed", values)])
}

#[test]
fn a_time_series_panel_takes_its_least_step_from_its_decimals() {
    let look = look();
    let counts = [0.0, 1.0, 0.0, 1.0, 1.0];
    let text = draw(40, 16, &panel(&look, counts).decimals(0));
    assert_eq!(figures(&text), ["1", "0"], "decimals 0, whole figures:\n{text}");
    let text = draw(40, 16, &panel(&look, counts).decimals(1));
    assert_eq!(figures(&text), ["1.0", "0.5", "0.0"], "decimals 1, tenths:\n{text}");
    // Tenths to 0.3: the middle the tenth nearest it, never a figure between two tenths.
    let text = draw(40, 16, &panel(&look, [0.0, 0.1, 0.2, 0.1, 0.3]).decimals(1));
    assert_eq!(figures(&text), ["0.3", "0.2", "0.0"], "{text}");
    // Counts to 3: the middle a whole figure.
    let text = draw(40, 16, &panel(&look, [0.0, 3.0, 1.0, 2.0, 0.0]).decimals(0));
    assert_eq!(figures(&text), ["3", "2", "0"], "{text}");
}
