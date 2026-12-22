//! The chart's kinds beyond the time series, from sokkel-design `parts/chart`, in the dashboard
//! panel's frame, and the pieces every chart in cells shares (the time series' too): the value
//! and category axes, the grid, steps and targets across, the legend, the series' colors.
//!
//! The kinds as chart's `cells` read them (open questions, C36, sokkel-tui's proposal c36):
//! - Bars stand in eighth blocks: a vertical bar in `spark-levels` up from the zero line, a
//!   horizontal one in `bar-levels`' left blocks along it. Grouped series stand side by side in
//!   their category's band, a column apart where it has the room; stacked ones share a bar, a
//!   boundary inside a cell drawn by the lower (or earlier) series' block over the next one's
//!   ground, as stacked time series do. A bar that starts inside a cell (below zero, a waterfall's
//!   step) draws the cell's empty part in the panel's ground over the bar's color; in sixteen
//!   colors, whose panel ground is the terminal's own, that cell is reverse video with the bar's
//!   index as its ink. In ASCII a bar's ends round to whole cells (`#` from half). Without color
//!   each series takes a shade by its order from the darkest (`shades`), ending on whole cells,
//!   the first (`█`) keeping its eighths at a free end.
//! - A gauge is its figure in the statistic role in its step's color, the series' name under it,
//!   then the stat tile's meter: a track of `rule-heavy` filled to the figure, the steps' colors as
//!   a band of rules under it, the scale's ends under that. A dial in braille would not read: its
//!   arc is a few dots wide at a panel's size, and no figure fits inside it.
//! - A bar gauge is a row a reading: its name, a track of blocks in the meter's track paint
//!   (`muted`; its rule in sixteen colors, without color or in ASCII, as the meter's) filled in
//!   left eighths in the reading's step color, its figure at the end in that color.
//! - A heatmap is a row a series and a band of columns a category, a column apart where there is
//!   room (the web's card edge); each cell a block in the scale's flat colors: one token gives
//!   `shades`' four glyphs in it (a cell cannot mix it into the card), several give the first
//!   token's two light shades and then each token a whole block, as the web's scale steps.
//!   Without color the levels are the shades.
//! - A donut is a bar of its slices (two rows where the body has the room), each its share of
//!   the width in left eighths, with its total over it and its legend under it. A ring in braille
//!   holds one color a cell, so its slices blur where they meet, and its hole cannot hold the
//!   total at a panel's size: the bar reads the shares at a glance and in ASCII too. A pie is the
//!   same bar without the total.
//! - A funnel is a row a stage, a centered bar as wide as its share of the widest (at least 8
//!   percent), its name before it and its figure and share of the first after it. The web fades
//!   each stage into the card; a cell does not mix, so every stage takes the series' color.
//! - A waterfall is a vertical bar a category, from where the last one ended to its running
//!   total, 62 percent of its band and at most 5 columns, rises in `good`, falls in `critical`,
//!   the total in `chart-2`, joined by a dashed rule at each step's end.
//! - A scatter is its points in braille, each a square of two by two dots (about the web's 7 px
//!   point in a cell of two by four), on two value axes; a histogram is bars up a band a bin, the
//!   bins' bands whole; a box plot is a box of the lightest shade from the lower to the upper
//!   quartile with the median a heavy rule across it, whiskers out to their caps and outliers
//!   hollow dots (proposal c98); a bullet is a row a category of its bands in shades, darkest
//!   first, the figure a bar of left eighths over them and the target a heavy tick (proposal c99).
//! - A range is its band in the lightest shade with its middle a braille line through it; a fan
//!   its bands in shades deepening inward, the median a line, the truth in `foreground`; a stream
//!   each series a band of eighths stacked about the plot's middle (proposal c100).
//! - A two-axis chart is its bars on the start's axis and its lines on the end's; linked panels
//!   stack on one category axis, each with its own value axis; a candlestick is a column a
//!   category, its wick the box's down and its body eighths, its volume a panel of bars under it
//!   and its averages braille lines (proposal c101). Their zoom is a slider of two thumbs under
//!   the last panel, its keys and the pointer answering with a new window (`zoom`'s module).
//! - A calendar is a heatmap of days: one month a wall calendar, more their weeks across
//!   (`calendar`'s module).
//! - The tooltip is said in the status line ([`ChartPanel::say`]); the legend is a row of entries
//!   that hide their series (or slices, or stages), as the time series' does: a hidden one's
//!   swatch `swatch-hollow` and its name struck, both in `chart.base.hidden.legendItem`'s faded
//!   ink.

use super::{
    Candle, ChartBand, ChartLayer, ChartLine, ChartWords, DashboardPanel, FigureFormat, Legend, LinkedPanel, PanelRead,
    Points, SERIES_ORDER, Series, Threshold, format_figure, format_value, threshold_color,
};

mod bands;
mod calendar;
mod panels;
mod spread;
mod zoom;
use crate::cells::cols;
use crate::glyphs::Charset;
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;
pub use zoom::{ZoomEnd, ZoomGrab};

// The pieces every chart shares.

/// The chart's paints in a panel: the axis labels, the axis line, the grid and the panel's ground.
#[derive(Debug, Clone, Copy)]
pub(super) struct Inks {
    pub quiet: Rgba,
    pub border: Rgba,
    pub grid: Rgba,
    pub ground: Rgba,
}

impl Inks {
    pub(super) fn of(frame: &DashboardPanel) -> Inks {
        let look = frame.look;
        let quiet = chart_paint(look, "axisLabel", "ink").unwrap_or_else(|| look.color("muted-foreground"));
        let border = chart_paint(look, "axisLine", "rule").unwrap_or_else(|| look.color("border"));
        let grid = chart_paint(look, "gridLine", "rule").unwrap_or(border);
        let ground = frame
            .paint("rest.panel", "ground")
            .unwrap_or_else(|| look.color("card"));
        Inks {
            quiet,
            border,
            grid,
            ground,
        }
    }

    /// The help role on the panel's ground: axis labels, figures, a legend's names.
    pub(super) fn help(&self, look: &Look) -> Style {
        TextRole::Help.style(look).bg(look.terminal(self.ground))
    }
}

/// A piece of the chart's paint (`chart.base.rest.<piece>`).
pub(super) fn chart_paint(look: &Look, piece: &str, field: &str) -> Option<Rgba> {
    look.paint(&format!("chart.base.rest.{piece}"), field)
}

/// A color token, else `fallback` where the theme has no such token.
pub(super) fn token_or(look: &Look, token: &str, fallback: Rgba) -> Rgba {
    if look.has_color(token) {
        look.color(token)
    } else {
        fallback
    }
}

/// A series' color: its own token, else the theme's order at its place; `foreground` where the
/// theme lacks the token.
pub(super) fn series_color(look: &Look, token: Option<&str>, k: usize) -> Rgba {
    let token = token.unwrap_or(SERIES_ORDER[k % SERIES_ORDER.len()]);
    token_or(look, token, look.color("foreground"))
}

/// The row of `v` on a value axis from `lo` at the plot's foot to `hi` at its top.
pub(super) fn row_of(plot: Rect, lo: f64, hi: f64, v: f64) -> u16 {
    let f = ((hi - v) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0);
    plot.y + (f * (plot.height.saturating_sub(1)) as f64).round() as u16
}

/// The value axis down the plot's start: the top, middle and foot figures right-aligned in
/// `label_w` columns from `x` (the middle only with a row of its own between the ends, and never
/// closer to them than `least`, the least step: see [`middle`]), and the grid's dots across at the
/// top and the middle.
#[allow(clippy::too_many_arguments)]
pub(super) fn value_axis(
    buf: &mut Buffer,
    look: &Look,
    inks: &Inks,
    x: u16,
    label_w: u16,
    plot: Rect,
    (lo, hi): (f64, f64),
    least: f64,
    figure: &dyn Fn(f64) -> String,
) {
    let t = |c: Rgba| look.terminal(c);
    let help = inks.help(look);
    let at = [Some(hi), middle((lo, hi), least), Some(lo)];
    for (k, v) in at.iter().enumerate() {
        let Some(v) = v else { continue };
        let y = row_of(plot, lo, hi, *v);
        if k == 1 && (y <= row_of(plot, lo, hi, hi) + 1 || y + 1 >= row_of(plot, lo, hi, lo)) {
            continue;
        }
        let l = figure(*v);
        let lw = text::width(&l) as u16;
        buf.set_string(x + label_w.saturating_sub(lw), y, l, help.fg(t(inks.quiet)));
        if k < 2 {
            for gx in plot.x..plot.right() {
                buf[(gx, y)].set_symbol(look.glyphs().dot).set_fg(t(inks.grid));
            }
        }
    }
}

/// The category axis: a rule under the plot, and the categories' labels under it, each centered
/// on its place (`center`), as many as fit without touching, every so many.
pub(super) fn category_axis(
    buf: &mut Buffer,
    look: &Look,
    inks: &Inks,
    plot: Rect,
    labels: &[String],
    center: &dyn Fn(usize) -> u16,
) {
    let t = |c: Rgba| look.terminal(c);
    let axis_y = plot.bottom();
    for x in plot.x..plot.right() {
        buf[(x, axis_y)].set_symbol(look.glyphs().rule).set_fg(t(inks.border));
    }
    let n = labels.len().max(1);
    let widest = labels.iter().map(|l| text::width(l)).max().unwrap_or(1) as u16 + 2;
    let fit = (plot.width / widest).max(1) as usize;
    let every = n.div_ceil(fit).max(1);
    let help = inks.help(look);
    for (i, l) in labels.iter().enumerate().step_by(every) {
        let lw = text::width(l) as u16;
        let x = center(i)
            .saturating_sub(lw / 2)
            .max(plot.x)
            .min(plot.right().saturating_sub(lw));
        buf.set_string(x, axis_y + 1, l, help.fg(t(inks.quiet)));
    }
}

/// A scale's steps after the first, dashed across the plot in their colors, the figure at the end.
pub(super) fn steps_across(
    buf: &mut Buffer,
    look: &Look,
    inks: &Inks,
    plot: Rect,
    (lo, hi): (f64, f64),
    steps: &[Threshold],
    figure: &dyn Fn(f64) -> String,
) {
    let t = |c: Rgba| look.terminal(c);
    for step in steps.iter().skip(1) {
        let Some(v) = step.value else { continue };
        let y = row_of(plot, lo, hi, v);
        let c = token_or(look, &step.color, inks.quiet);
        for x in (plot.x..plot.right()).step_by(2) {
            buf[(x, y)].set_symbol(look.glyphs().rule).set_fg(t(c));
        }
        let f = figure(v);
        let fw = text::width(&f) as u16;
        buf.set_string(plot.right().saturating_sub(fw), y, f, inks.help(look).fg(t(c)));
    }
}

/// The color of a mark or a target: its token, else the piece's own rule.
fn line_color(look: &Look, inks: &Inks, token: &Option<String>, piece: &str) -> Rgba {
    match token {
        Some(c) if look.has_color(c) => look.color(c),
        _ => chart_paint(look, piece, "rule").unwrap_or(inks.quiet),
    }
}

/// The targets, dashed across the plot in their colors, the label and the value at the end.
pub(super) fn targets_across(
    buf: &mut Buffer,
    look: &Look,
    inks: &Inks,
    plot: Rect,
    (lo, hi): (f64, f64),
    targets: &[ChartLine],
    figure: &dyn Fn(f64) -> String,
) {
    let t = |c: Rgba| look.terminal(c);
    for target in targets {
        let y = row_of(plot, lo, hi, target.at);
        let c = line_color(look, inks, &target.color, "stepLine");
        for x in (plot.x..plot.right()).step_by(2) {
            buf[(x, y)].set_symbol(look.glyphs().rule).set_fg(t(c));
        }
        let words = match &target.label {
            Some(l) => format!("{l} {}", figure(target.at)),
            None => figure(target.at),
        };
        let w = text::width(&words) as u16;
        buf.set_string(plot.right().saturating_sub(w), y, words, inks.help(look).fg(t(c)));
    }
}

/// The marks, dashed down the plot at their columns (`x_of` the category's place), the label at
/// the top beside the line.
pub(super) fn marks_down(
    buf: &mut Buffer,
    look: &Look,
    inks: &Inks,
    plot: Rect,
    marks: &[ChartLine],
    x_of: &dyn Fn(f64) -> u16,
) {
    let t = |c: Rgba| look.terminal(c);
    let down = look.box_glyphs("radius-surface").down;
    for mark in marks {
        let x = x_of(mark.at).min(plot.right().saturating_sub(1));
        let c = line_color(look, inks, &mark.color, "markLine");
        for y in (plot.y..plot.bottom()).step_by(2) {
            buf[(x, y)].set_symbol(down).set_fg(t(c));
        }
        if let Some(l) = &mark.label {
            let room = plot.right().saturating_sub(x + 2) as usize;
            if room > 2 {
                let l = text::truncate(l, room, look.glyphs().ellipsis);
                buf.set_string(x + 2, plot.y, l, inks.help(look).fg(t(c)));
            }
        }
    }
}

/// A legend's entry: a series (or a slice, a stage), its color, whether it is shown, and its
/// figure where the legend writes one.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub name: String,
    pub color: Rgba,
    pub shown: bool,
    pub figure: Option<String>,
    /// Its series' place where its fill is a shade without color (bars, slices).
    pub shade: Option<usize>,
    /// The glyph its swatch is drawn as where it is not the swatch (a bullet band's shade).
    pub glyph: Option<&'static str>,
}

impl Entry {
    fn width(&self) -> u16 {
        let figure = self.figure.as_ref().map_or(0, |f| text::width(f) + 1);
        (text::width(&self.name) + 2 + figure) as u16
    }
}

/// The entries' places in rows from (`x`, `y`) up to `right`, two columns apart, wrapping onto at
/// most `rows` rows; those that do not fit are left out.
pub(super) fn legend_places(entries: &[Entry], x: u16, y: u16, right: u16, rows: u16) -> Vec<(usize, Rect)> {
    let room = right.saturating_sub(x);
    let widths: Vec<u16> = entries.iter().map(Entry::width).collect();
    crate::cells::flow(widths.iter().copied(), room, 2)
        .into_iter()
        .enumerate()
        .filter(|(k, (cx, row))| *row < rows && cx + widths[*k] <= room)
        .map(|(k, (cx, row))| (k, Rect::new(x + cx, y + row, widths[k], 1)))
        .collect()
}

/// The rows a legend of `entries` takes in `room` columns, wrapping.
pub(super) fn legend_rows_in(entries: &[Entry], room: u16) -> u16 {
    crate::cells::flow(entries.iter().map(Entry::width), room, 2)
        .last()
        .map_or(0, |(_, row)| row + 1)
}

/// The legend's entries at their places: each its swatch and name (and figure); a hidden one in
/// its faded paint, the one with keyboard focus between the ring's bars (not before `start`).
pub(super) fn draw_legend(
    buf: &mut Buffer,
    look: &Look,
    inks: &Inks,
    entries: &[Entry],
    places: &[(usize, Rect)],
    focus: Option<usize>,
    start: u16,
) {
    let t = |c: Rgba| look.terminal(c);
    let glyphs = look.glyphs();
    let help = inks.help(look);
    let item = chart_paint(look, "legendItem", "ink").unwrap_or(inks.quiet);
    // A hidden entry: its swatch hollow and its name struck, both in the entry's faded form.
    let faded = look
        .faded_as("chart.base.hidden.legendItem", "ink", "hidden")
        .unwrap_or(inks.quiet);
    let ring = Style::new().fg(t(look.color("ring"))).bg(t(inks.ground));
    for &(k, r) in places {
        let e = &entries[k];
        let (sw, ink, fig) = if e.shown {
            (e.color, item, look.color("foreground"))
        } else {
            (faded, faded, faded)
        };
        let swatch = match e.shade {
            _ if !e.shown => glyphs.swatch_hollow,
            _ if e.glyph.is_some() => e.glyph.unwrap_or(glyphs.swatch),
            Some(k) if look.depth() == Depth::None => shade_of(look, k),
            _ => glyphs.swatch,
        };
        buf.set_string(r.x, r.y, swatch, Style::new().fg(t(sw)).bg(t(inks.ground)));
        let name = if e.shown {
            help.fg(t(ink))
        } else {
            help.fg(t(ink)).add_modifier(Modifier::CROSSED_OUT)
        };
        buf.set_string(r.x + 2, r.y, &e.name, name);
        if let Some(f) = &e.figure {
            let fx = r.x + 3 + text::width(&e.name) as u16;
            buf.set_string(fx, r.y, f, help.fg(t(fig)));
        }
        if focus == Some(k) {
            if r.x > start {
                buf.set_string(r.x - 1, r.y, glyphs.ring_start, ring);
            }
            buf.set_string(r.right(), r.y, glyphs.ring_end, ring);
        }
    }
}

/// Whether a cell can show two colors at once (a block's ink over another ground): not without
/// color, and not in ASCII, whose levels are no part of a cell.
fn splits(look: &Look) -> bool {
    look.depth() != Depth::None && look.charset() == Charset::Unicode
}

/// A piece of a bar: from and to in eighths of a cell from the run's start, its color, and its
/// series' place (its shade without color).
pub(super) type Seg = (i32, i32, Rgba, usize);

/// The fill of a series without color: a shade by its place, darkest first, so stacked series
/// and slices stay apart and a legend's swatch says which is which.
pub(super) fn shade_of(look: &Look, k: usize) -> &'static str {
    look.glyphs().shades[3 - k % 4]
}

/// How a bar's cell is drawn: the cell's place in its run, its glyph, ink and ground, and whether
/// it is drawn in reverse video.
pub(super) type Put<'p> = dyn FnMut(u16, &str, Rgba, Rgba, bool) + 'p;

/// Draws one cell of a bar: its glyph, ink and ground, reversed or not.
pub(super) fn put_cell(
    cell: &mut ratatui::buffer::Cell,
    glyph: &str,
    fg: ratatui::style::Color,
    bg: ratatui::style::Color,
    reversed: bool,
) {
    cell.set_symbol(glyph).set_fg(fg).set_bg(bg);
    if reversed {
        cell.modifier.insert(Modifier::REVERSED);
    } else {
        cell.modifier.remove(Modifier::REVERSED);
    }
}

/// One run of cells of a bar chart, up a column or along a row: `segments` in order.
/// `put(cell, glyph, ink, ground, reversed)` draws a cell. A cell where one segment ends and the
/// next starts takes the first's block over the next's ground; a cell a segment starts inside
/// takes the ground's block over its color, and in sixteen colors, where the panel's ground is the
/// terminal's own and no ink, that cell in reverse video with the bar's color as its ink, so the
/// eighths stay (parts/chart's cells, `series`). In ASCII a bar's ends round to whole cells (`#`
/// from half). Without color each segment is whole cells in its series' shade, the first series
/// (`█`) keeping its eighths at a free end.
pub(super) fn bar_run(
    look: &Look,
    levels: &[&'static str; 8],
    cells: u16,
    segments: &[Seg],
    ground: Rgba,
    put: &mut Put,
) {
    let unicode = look.charset() == Charset::Unicode;
    // ASCII has no part of a cell: a bar's levels are whole cells, rounded.
    let levels = if unicode { levels } else { &look.glyphs().bar_levels };
    if look.depth() == Depth::None {
        shaded_run(look, levels, cells, segments, ground, put);
        return;
    }
    let split = splits(look);
    // The ground as an ink needs a color of its own: in sixteen colors the terminal's default
    // ground is not one (it would draw in the default ink).
    let ground_ink = split
        && match look.terminal(ground) {
            ratatui::style::Color::Indexed(i) if look.depth() == Depth::Ansi16 => i < 16,
            ratatui::style::Color::Reset => false,
            _ => true,
        };
    let mut put = |c: u16, glyph: &str, fg: Rgba, bg: Rgba, reversed: bool| {
        // A blank (ASCII's level under half) leaves the cell as it was.
        if !glyph.trim().is_empty() {
            put(c, glyph, fg, bg, reversed);
        }
    };
    for c in 0..cells {
        let base = c as i32 * 8;
        let at = |e: i32| {
            segments
                .iter()
                .find(|(from, to, _, _)| *from <= base + e && base + e < *to)
                .map(|s| s.2)
        };
        let eighths: Vec<Option<Rgba>> = (0..8).map(at).collect();
        let Some(first) = eighths.iter().position(Option::is_some) else {
            continue;
        };
        let last = eighths.iter().rposition(Option::is_some).unwrap_or(first);
        let full = levels[7];
        if first == 0 {
            let c1 = eighths[0].unwrap_or(ground);
            let k = eighths.iter().position(|e| *e != eighths[0]).unwrap_or(8);
            if k == 8 {
                put(c, full, c1, ground, false);
                continue;
            }
            match eighths[7] {
                Some(c2) if split => put(c, levels[k - 1], c1, c2, false),
                Some(c2) => put(c, full, if k >= 4 { c1 } else { c2 }, ground, false),
                // The bar's end inside the cell: its level (in ASCII a whole cell from half).
                None => put(c, levels[last], c1, ground, false),
            }
        } else {
            // The run starts inside the cell: the ground's block below (or before) it.
            let c2 = eighths[first].unwrap_or(ground);
            if eighths[7].is_none() && first <= 7 - last {
                // A short run in the cell's middle: drawn from the cell's start.
                if split || last >= 3 {
                    put(c, if split { levels[last] } else { full }, c2, ground, false);
                }
            } else if ground_ink {
                put(c, levels[first - 1], ground, c2, false);
            } else if split {
                // Sixteen colors: the ground's block in the terminal's own ground, by reverse video.
                put(c, levels[first - 1], c2, ground, true);
            } else if first <= 4 {
                put(c, full, c2, ground, false);
            }
        }
    }
}

/// A run without color: each segment whole cells in its series' shade, its ends rounded (a half
/// and more taking the cell), the first series' (`█`, every fourth after it too) keeping its
/// eighths at an end no other segment shares, by reverse video where the bar starts inside the
/// cell.
fn shaded_run(look: &Look, levels: &[&'static str; 8], cells: u16, segments: &[Seg], ground: Rgba, put: &mut Put) {
    let unicode = look.charset() == Charset::Unicode;
    let cells = cells as i32;
    for (n, &(from, to, color, k)) in segments.iter().enumerate() {
        let a = (from as f64 / 8.0).round() as i32;
        let b = ((to as f64 / 8.0).round() as i32).max(if to > from { a + 1 } else { a });
        let shade = shade_of(look, k);
        for c in a.max(0)..b.min(cells) {
            put(c as u16, shade, color, ground, false);
        }
        if !(unicode && k % 4 == 0 && to > from) {
            continue;
        }
        let alone = |c: i32| {
            !segments
                .iter()
                .enumerate()
                .any(|(m, s)| m != n && s.0 < (c + 1) * 8 && s.1 > c * 8)
        };
        let (start, end) = (from.div_euclid(8), to.div_euclid(8));
        if to % 8 != 0 && end > start && end < cells && alone(end) {
            put(end as u16, levels[(to % 8 - 1) as usize], color, ground, false);
        }
        if from % 8 != 0 && end > start && start >= 0 && start < cells && alone(start) {
            put(start as u16, levels[(from % 8 - 1) as usize], color, ground, true);
        }
    }
}

/// A plot's dots: braille, two by four a cell (parts/time-series-panel's cells, c4), or a cell a
/// dot in ASCII (`status-dot`'s `*`). Each cell keeps the color of the last dot put in it.
pub(super) struct Dots {
    unicode: bool,
    plot: Rect,
    cells: Vec<(u8, Option<Rgba>)>,
}

impl Dots {
    pub(super) fn new(look: &Look, plot: Rect) -> Dots {
        Dots {
            unicode: look.charset() == Charset::Unicode,
            plot,
            cells: vec![(0, None); plot.width as usize * plot.height as usize],
        }
    }

    /// The dots across and down.
    pub(super) fn size(&self) -> (usize, usize) {
        let (w, h) = (self.plot.width as usize, self.plot.height as usize);
        if self.unicode { (2 * w, 4 * h) } else { (w, h) }
    }

    /// The dot across at `f` of the way from the plot's start to its end.
    pub(super) fn x_at(&self, f: f64) -> usize {
        (f.clamp(0.0, 1.0) * (self.size().0.saturating_sub(1)) as f64).round() as usize
    }

    /// The dot down for `v` on a value axis from `lo` at the foot to `hi` at the top.
    pub(super) fn y_of(&self, lo: f64, hi: f64, v: f64) -> usize {
        let f = ((hi - v) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0);
        (f * (self.size().1.saturating_sub(1)) as f64).round() as usize
    }

    pub(super) fn dot(&mut self, x: usize, y: usize, color: Rgba) {
        let (cx, cy) = if self.unicode { (x / 2, y / 4) } else { (x, y) };
        if cx >= self.plot.width as usize || cy >= self.plot.height as usize {
            return;
        }
        let bit = if self.unicode {
            match (x % 2, y % 4) {
                (0, 3) => 0x40,
                (1, 3) => 0x80,
                (0, r) => 1 << r,
                (_, r) => 8 << r,
            }
        } else {
            1
        };
        let cell = &mut self.cells[cy * self.plot.width as usize + cx];
        cell.0 |= bit;
        cell.1 = Some(color);
    }

    /// A point: a square of two by two dots from `(x, y)`, kept inside the plot; one cell in ASCII.
    pub(super) fn point(&mut self, x: usize, y: usize, color: Rgba) {
        if !self.unicode {
            self.dot(x, y, color);
            return;
        }
        let (w, h) = self.size();
        let (x, y) = (x.min(w.saturating_sub(2)), y.min(h.saturating_sub(2)));
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            self.dot(x + dx, y + dy, color);
        }
    }

    /// A line through `points` (dots across and down, `None` a gap), each joined to the next by
    /// the dots between, as a time series' line is drawn; `dashed` leaves every other pair out.
    pub(super) fn line(&mut self, points: &[Option<(usize, usize)>], color: Rgba, dashed: bool) {
        let mut last: Option<(usize, usize)> = None;
        for p in points {
            let Some((x, y)) = *p else {
                last = None;
                continue;
            };
            let (x0, y0) = last.unwrap_or((x, y));
            for xx in x0.min(x)..=x0.max(x) {
                if dashed && (xx / 2) % 2 == 1 {
                    continue;
                }
                let at = |k: usize| -> usize {
                    if x == x0 {
                        y
                    } else {
                        let f = (k as f64 - x0 as f64) / (x as f64 - x0 as f64);
                        (y0 as f64 + (y as f64 - y0 as f64) * f.clamp(0.0, 1.0)).round() as usize
                    }
                };
                let (a, b) = if xx == x0 || x == x0 {
                    (at(xx), if x == x0 { y0 } else { at(xx) })
                } else {
                    (at(xx - 1), at(xx))
                };
                for yy in a.min(b)..=a.max(b) {
                    self.dot(xx, yy, color);
                }
            }
            last = Some((x, y));
        }
    }

    /// The dots into the buffer. Over a bar's block a cell takes the block's color as its ground,
    /// so the dots read across it (stacked time series, c4); over a shade, a grid dot or nothing,
    /// the panel's ground.
    pub(super) fn draw(&self, buf: &mut Buffer, look: &Look, ground: Rgba) {
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        let blocks: Vec<&str> = glyphs.spark.iter().chain(glyphs.bar_levels.iter()).copied().collect();
        for (k, (bits, color)) in self.cells.iter().enumerate() {
            if *bits == 0 {
                continue;
            }
            let x = self.plot.x + (k % self.plot.width as usize) as u16;
            let y = self.plot.y + (k / self.plot.width as usize) as u16;
            let g = if self.unicode {
                char::from_u32(0x2800 + *bits as u32).unwrap_or(' ').to_string()
            } else {
                glyphs.status_dot.to_string()
            };
            let cell = &mut buf[(x, y)];
            if self.unicode && blocks.contains(&cell.symbol()) && cell.bg != ratatui::style::Color::Reset {
                let under = cell.fg;
                cell.set_bg(under);
            } else {
                cell.set_bg(t(ground));
            }
            cell.modifier.remove(Modifier::REVERSED);
            cell.set_symbol(&g);
            if let Some(c) = color {
                cell.set_fg(t(*c));
            }
        }
    }
}

/// A step a scale rounds to: 1, 2, 2.5 or 5 times a power of ten, the nearest by ratio
/// (sokkel-ui's `niceStep`).
pub(super) fn nice_step(raw: f64) -> f64 {
    if raw.is_nan() || raw <= 0.0 || !raw.is_finite() {
        return 1.0;
    }
    let power = 10f64.powf(raw.log10().floor());
    let near = |f: f64| (raw / power / f).ln().abs();
    let best = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .fold(1.0, |best, f| if near(f) < near(best) { f } else { best });
    best * power
}

/// The least step a value axis takes for figures written to `decimals` places: 1 for none, as
/// counts are, 0.1 for one, so no figure falls between two the chart can write (sokkel-ui's
/// `minStepOf`).
pub(super) fn min_step_of(decimals: usize) -> f64 {
    10f64.powi(-(decimals.min(15) as i32))
}

/// `v` cleared of the float's noise at the places `least` reaches: 0.30000000000000004 is 0.3.
fn on_step(v: f64, least: f64) -> f64 {
    let places = (-least.log10()).ceil().clamp(0.0, 15.0) as i32;
    let f = 10f64.powi(places);
    (v * f).round() / f
}

/// A value axis' ends held to whole steps of `least` (sokkel-ui's `niceExtent` with its least
/// step): the foot down and the top up to a whole step, at least one step apart; an end the chart
/// fixes (`min`, `max`) stays. No least step (0) leaves them as they are.
pub(super) fn held((lo, hi): (f64, f64), least: f64, (fixed_lo, fixed_hi): (bool, bool)) -> (f64, f64) {
    if !(least > 0.0 && least.is_finite()) {
        return (lo, hi);
    }
    let lo = if fixed_lo {
        lo
    } else {
        on_step((lo / least + 1e-9).floor() * least, least)
    };
    let mut hi = if fixed_hi {
        hi
    } else {
        on_step((hi / least - 1e-9).ceil() * least, least)
    };
    if !fixed_hi && hi - lo < least * (1.0 - 1e-9) {
        hi = on_step(lo + least, least);
    }
    (lo, hi)
}

/// The figure a value axis writes between its ends: the middle, or with a least step the whole
/// step nearest it (a tie to the even one, as the figure is written); none where that is an end,
/// so counts from 0 to 1 write 0 and 1 alone.
pub(super) fn middle((lo, hi): (f64, f64), least: f64) -> Option<f64> {
    let mid = (lo + hi) / 2.0;
    if !(least > 0.0 && least.is_finite()) {
        return Some(mid);
    }
    // the steps to the middle, cleared of the float's noise first so a tie is one
    let steps = ((mid / least) * 1e9).round() / 1e9;
    let v = on_step(steps.round_ties_even() * least, least);
    let near = least * 1e-6;
    (v > lo + near && v < hi - near).then_some(v)
}

/// `v` rounded up to a whole number of nice steps (sokkel-ui's `niceCeil`).
pub(super) fn nice_ceil(v: f64) -> f64 {
    if v.is_nan() || v <= 0.0 || !v.is_finite() {
        return 1.0;
    }
    let step = nice_step(v / 5.0);
    (v / step - 1e-9).ceil() * step
}

/// The rows a panel's frame takes around its body at `width` columns.
fn frame_rows(frame: &DashboardPanel, width: u16) -> u16 {
    100u16.saturating_sub(frame.layout(Rect::new(0, 0, width, 100)).body.height)
}

// The kinds.

/// Which of the chart's kinds a [`ChartPanel`] draws (`kind`). The others have no cells reading
/// yet (chart's `cells.note` says why, C36).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartKind {
    /// Bars per category: a bar per series side by side, or stacked ([`ChartPanel::stacked`]);
    /// up, or along ([`ChartPanel::horizontal`]).
    #[default]
    Bar,
    /// One figure on a track from the scale's start to its end, in its step's color: the first
    /// series' values summed.
    Gauge,
    /// A cell per category (along) and series (down), each in the scale's level for its figure.
    Heatmap,
    /// Slices of a whole, one per category of the first series, as a bar of their shares, with
    /// the total over it ([`ChartPanel::total`]).
    Donut,
    /// The donut's bar without the total, as the web leaves the total to the ring.
    Pie,
    /// Stages narrowing by their figure, one per category of the first series.
    Funnel,
    /// A running total across the categories of the first series, then the total.
    Waterfall,
    /// Points, `x` against `y` ([`ChartPanel::points`]), a group a series.
    Scatter,
    /// Each series' figures counted into bins on round edges ([`ChartPanel::bins`]), drawn as
    /// bars, a band a bin.
    Histogram,
    /// The spread of each category's figures ([`ChartPanel::samples`]): quartiles, median,
    /// whiskers and outliers; up, or along ([`ChartPanel::horizontal`]).
    Boxplot,
    /// Each category's figure (the first series) against its target (the second) and the bands
    /// the thresholds draw; along by default, up with `horizontal(false)`.
    Bullet,
    /// A band along the categories per series ([`ChartPanel::bands`]) with the series' figures
    /// a line through it.
    Range,
    /// A forecast: per series its bands from the outermost in, its median the series' line, the
    /// truth ([`ChartPanel::history`], [`ChartPanel::observed`]) in `foreground`.
    Fan,
    /// Each series a band flowing along the categories, stacked about the middle.
    Stream,
    /// Bars on the start's value axis and lines on the end's ([`ChartPanel::layers`]).
    Dual,
    /// A panel a series on one category axis, each with its own value axis
    /// ([`ChartPanel::panels`]).
    Linked,
    /// A candle a category ([`ChartPanel::candles`]), its volume under it and its moving averages.
    Candlestick,
    /// Days on a calendar, each shaded by the first series' figure: the categories are days
    /// (`YYYY-MM-DD`), shown over the whole months they fall in; one month a wall calendar, more
    /// running their weeks across ([`ChartPanel::horizontal`] sets the way).
    Calendar,
}

/// A histogram's bins (`bins`): about `count` of them on round edges, or each `width` wide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bins {
    Count(usize),
    Width(f64),
}

/// A chart of one of [`ChartKind`]'s kinds in the dashboard panel's frame, as chart's cells read
/// it. Build it each frame, draw it, and say [`ChartPanel::say`] in the status line for
/// the category the pointer or the keys are on.
#[derive(Debug, Clone)]
pub struct ChartPanel<'a> {
    frame: DashboardPanel<'a>,
    kind: ChartKind,
    x: Vec<String>,
    series: Vec<Series>,
    colors: Vec<(String, String)>,
    horizontal: Option<bool>,
    stacked: bool,
    thresholds: Vec<Threshold>,
    targets: Vec<ChartLine>,
    unit: Option<String>,
    decimals: usize,
    /// `decimals` left out: `formatValue`'s own places (a heatmap panel's), not 0.
    auto_decimals: bool,
    format: Option<FigureFormat>,
    /// The least step between the value axis' figures (`minStep`); one step of the last place
    /// `decimals` writes when `None`.
    min_step: Option<f64>,
    /// A two-axis chart's end axis' own least step (`axes.right.minStep`).
    right_min_step: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    legend: Legend,
    hidden: Vec<String>,
    legend_focus: Option<usize>,
    scale: Vec<String>,
    show_scale: bool,
    total: Option<String>,
    words: ChartWords,
    points: Vec<Points>,
    samples: Vec<Vec<f64>>,
    bins: Option<Bins>,
    fit: bool,
    axis_names: (Option<String>, Option<String>),
    /// A histogram's bars fill their band, the web's 6 percent gap being under a cell.
    whole_bands: bool,
    bands: Vec<ChartBand>,
    history: Vec<Series>,
    observed: Vec<Series>,
    marks: Vec<ChartLine>,
    layers: Vec<(String, ChartLayer)>,
    right_unit: Option<String>,
    panels: Vec<(String, LinkedPanel)>,
    candles: Vec<Option<Candle>>,
    averages: Vec<usize>,
    ohlc_bars: bool,
    volume: Option<String>,
    zoom: Option<ChartZoom>,
    /// The closes before a zoomed window, which its moving averages start from.
    prior: Vec<Option<f64>>,
    /// The zoom's slider under the last panel, on the chart narrowed to its window.
    slider: Option<zoom::Slider>,
    zoom_focus: Option<ZoomEnd>,
}

/// The part of a linked or candlestick chart's shared category axis in view (`zoom`): by percent
/// of the axis, or by its first and last category.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartZoom {
    /// From and to, each 0 to 100 along the axis: the categories whose places fall inside it, at
    /// least the one nearest its start.
    Percent(f64, f64),
    /// The first and the last category in view, by name.
    Categories(String, String),
    /// The first and the last category in view, by place from 0: what the slider's keys and the
    /// pointer answer with ([`ChartPanel::zoom_key`], [`ChartPanel::zoom_pointer`]).
    Window(usize, usize),
}

/// Where a chart put its plot in its panel's body, and its value axis' ends.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geo {
    body: Rect,
    plot: Rect,
    lo: f64,
    hi: f64,
    label_w: u16,
    legend: Rect,
}

impl<'a> ChartPanel<'a> {
    /// A chart of `kind` in `frame`, over the categories `x`.
    pub fn new(frame: DashboardPanel<'a>, kind: ChartKind, x: impl IntoIterator<Item = impl Into<String>>) -> Self {
        ChartPanel {
            frame,
            kind,
            x: x.into_iter().map(Into::into).collect(),
            series: Vec::new(),
            colors: Vec::new(),
            horizontal: None,
            stacked: false,
            thresholds: Vec::new(),
            targets: Vec::new(),
            unit: None,
            decimals: 0,
            auto_decimals: false,
            format: None,
            min_step: None,
            right_min_step: None,
            min: None,
            max: None,
            legend: Legend::List,
            hidden: Vec::new(),
            legend_focus: None,
            scale: Vec::new(),
            show_scale: false,
            total: None,
            words: ChartWords::default(),
            points: Vec::new(),
            samples: Vec::new(),
            bins: None,
            fit: false,
            axis_names: (None, None),
            whole_bands: false,
            bands: Vec::new(),
            history: Vec::new(),
            observed: Vec::new(),
            marks: Vec::new(),
            layers: Vec::new(),
            right_unit: None,
            panels: Vec::new(),
            candles: Vec::new(),
            averages: Vec::new(),
            ohlc_bars: false,
            volume: None,
            zoom: None,
            prior: Vec::new(),
            slider: None,
            zoom_focus: None,
        }
    }

    /// A range's or a fan's bands, each naming the series it belongs to; a fan's from the
    /// outermost in.
    pub fn bands(mut self, bands: impl IntoIterator<Item = ChartBand>) -> Self {
        self.bands = bands.into_iter().collect();
        self
    }

    /// A fan's truth before the forecast (`history`), a line in `foreground`, each named for its
    /// fan; its median is drawn from the last of it (`bridge`).
    pub fn history(mut self, series: impl IntoIterator<Item = Series>) -> Self {
        self.history = series.into_iter().collect();
        self
    }

    /// A fan's truth as it came (`points`), dots in `foreground`, each named for its fan.
    pub fn observed(mut self, series: impl IntoIterator<Item = Series>) -> Self {
        self.observed = series.into_iter().collect();
        self
    }

    /// Lines down at categories (`marks`: where a forecast starts), dashed, their labels at the
    /// top.
    pub fn marks(mut self, marks: impl IntoIterator<Item = ChartLine>) -> Self {
        self.marks = marks.into_iter().collect();
        self
    }

    /// How a two-axis chart draws each series, by name; by default the first is bars on the start's
    /// axis and the rest lines on the end's.
    pub fn layers(mut self, layers: impl IntoIterator<Item = (impl Into<String>, ChartLayer)>) -> Self {
        self.layers = layers.into_iter().map(|(n, l)| (n.into(), l)).collect();
        self
    }

    /// The unit of a two-axis chart's end axis (`unit`'s second).
    pub fn right_unit(mut self, unit: impl Into<String>) -> Self {
        self.right_unit = Some(unit.into());
        self
    }

    /// A two-axis chart's end axis' least step between its figures (`axes.right.minStep`); the
    /// chart's [`ChartPanel::min_step`] where it sets none.
    pub fn right_min_step(mut self, step: f64) -> Self {
        self.right_min_step = Some(step);
        self
    }

    /// How a linked chart draws each panel, by its series' name; by default a line of weight 1.
    pub fn panels(mut self, panels: impl IntoIterator<Item = (impl Into<String>, LinkedPanel)>) -> Self {
        self.panels = panels.into_iter().map(|(n, p)| (n.into(), p)).collect();
        self
    }

    /// A candlestick's candles, one a category of `x` (`None` where it has none).
    pub fn candles(mut self, candles: impl IntoIterator<Item = Option<Candle>>) -> Self {
        self.candles = candles.into_iter().collect();
        self
    }

    /// A candlestick's moving averages of the closes, one line a span in categories.
    pub fn averages(mut self, spans: impl IntoIterator<Item = usize>) -> Self {
        self.averages = spans.into_iter().collect();
        self
    }

    /// A candlestick's candles drawn as OHLC bars (`ohlc.style` bars).
    pub fn ohlc_bars(mut self, on: bool) -> Self {
        self.ohlc_bars = on;
        self
    }

    /// A candlestick's volume panel under its candles, named (`ohlc.volume`, `fieldNames`).
    pub fn volume(mut self, name: impl Into<String>) -> Self {
        self.volume = Some(name.into());
        self
    }

    /// A scatter's points, a group a series.
    pub fn points(mut self, points: impl IntoIterator<Item = Points>) -> Self {
        self.points = points.into_iter().collect();
        self
    }

    /// A box plot's figures, one list a category of `x`.
    pub fn samples(mut self, samples: impl IntoIterator<Item = Vec<f64>>) -> Self {
        self.samples = samples.into_iter().collect();
        self
    }

    /// A histogram's bins; by default one more than the base-2 log of how many figures there
    /// are, from 5 to 30.
    pub fn bins(mut self, bins: Bins) -> Self {
        self.bins = Some(bins);
        self
    }

    /// A scatter's axes fitted to its points rather than starting at zero (`fit`).
    pub fn fit(mut self, on: bool) -> Self {
        self.fit = on;
        self
    }

    /// A scatter's axes named (`fieldNames` for `x` and `y`): drawn by their axes and said in the
    /// status line.
    pub fn axis_names(mut self, x: Option<&str>, y: Option<&str>) -> Self {
        self.axis_names = (x.map(Into::into), y.map(Into::into));
        self
    }

    /// Whether its bars run along their rows: bars and box plots on `horizontal(true)`, a bullet
    /// unless `horizontal(false)`.
    fn sideways(&self) -> bool {
        self.horizontal.unwrap_or(self.kind == ChartKind::Bullet)
    }

    /// A histogram as the bars it draws: a category a bin, a series its counts.
    fn binned(&self) -> ChartPanel<'a> {
        let all: Vec<f64> = self
            .series
            .iter()
            .flat_map(|s| s.values.iter().flatten().copied())
            .collect();
        let (lo, hi) = all
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let (start, width, count) = if all.is_empty() {
            (0.0, 1.0, 0)
        } else {
            let wanted = match self.bins {
                Some(Bins::Count(n)) => n.max(1) as f64,
                _ => ((all.len() as f64).log2() + 1.0).ceil().clamp(5.0, 30.0),
            };
            let mut width = match self.bins {
                Some(Bins::Width(w)) if w > 0.0 => w,
                _ => nice_step((hi - lo).max(hi.abs()).max(1.0) / wanted),
            };
            while (hi - lo) / width >= 1000.0 {
                width = nice_step(width * 2.0);
            }
            let start = (lo / width + 1e-9).floor() * width;
            (start, width, (((hi - start) / width - 1e-9).ceil() as usize).max(1))
        };
        let decimals = (0..12)
            .find(|d| {
                let scaled = width * 10f64.powi(*d);
                (scaled - scaled.round()).abs() < 1e-6 * scaled.max(1.0)
            })
            .unwrap_or(12) as usize;
        let dash = if self.frame.look.charset() == Charset::Unicode {
            "\u{2013}"
        } else {
            "-"
        };
        let x: Vec<String> = (0..count)
            .map(|i| {
                let from = start + i as f64 * width;
                format!(
                    "{}{dash}{}",
                    format_value(from, decimals),
                    format_value(from + width, decimals)
                )
            })
            .collect();
        let series: Vec<Series> = self
            .series
            .iter()
            .map(|s| {
                let mut counts = vec![0.0; count];
                for v in s.values.iter().flatten() {
                    let i = ((v - start) / width + 1e-9)
                        .floor()
                        .clamp(0.0, count.saturating_sub(1) as f64) as usize;
                    if let Some(c) = counts.get_mut(i) {
                        *c += 1.0;
                    }
                }
                Series {
                    name: s.name.clone(),
                    values: counts.into_iter().map(|c| (c > 0.0).then_some(c)).collect(),
                    color: s.color.clone(),
                    dashed: false,
                }
            })
            .collect();
        let mut bars = self.clone();
        bars.kind = ChartKind::Bar;
        bars.x = x;
        bars.series = series;
        bars.horizontal = Some(false);
        bars.decimals = 0;
        bars.unit = None;
        bars.whole_bands = true;
        bars
    }

    pub fn series(mut self, series: impl IntoIterator<Item = Series>) -> Self {
        self.series = series.into_iter().collect();
        self
    }

    /// A color token per series, category or word (`colors`): a donut's slice, a funnel's stage,
    /// a waterfall's Rise, Fall and Total, over the theme's order.
    pub fn colors(mut self, colors: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        self.colors = colors.into_iter().map(|(n, c)| (n.into(), c.into())).collect();
        self
    }

    /// Bars along their rows rather than up their columns.
    pub fn horizontal(mut self, on: bool) -> Self {
        self.horizontal = Some(on);
        self
    }

    /// Bars stacked, each series over the one before.
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }

    /// A threshold scale (`steps`): a gauge's colors and band; on bars the steps after the first
    /// dashed across.
    pub fn thresholds(mut self, scale: impl IntoIterator<Item = Threshold>) -> Self {
        self.thresholds = scale.into_iter().collect();
        self
    }

    /// Lines across the bars at values (`targets`), the value axis reaching each.
    pub fn targets(mut self, targets: impl IntoIterator<Item = ChartLine>) -> Self {
        self.targets = targets.into_iter().collect();
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Places each figure is written with. The value axis never writes a figure closer than one
    /// step of the last place (1 for 0, 0.1 for 1) unless [`ChartPanel::min_step`] says another.
    /// The app's own writing of each figure, unit and all, in place of `decimals` and `unit`.
    pub fn format(mut self, format: FigureFormat) -> Self {
        self.format = Some(format);
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self.auto_decimals = false;
        self
    }

    /// The least step between the value axis' figures and grid lines (`minStep`): 1 for counts,
    /// so counts from 0 to 1 are written at 0 and 1 and never at a half. A two-axis chart's start
    /// axis takes it, and its end axis too unless [`ChartPanel::right_min_step`] gives its own; a
    /// linked chart's every panel. One step of the last place `decimals` writes by default.
    pub fn min_step(mut self, step: f64) -> Self {
        self.min_step = Some(step);
        self
    }

    /// The value axis' ends (a gauge's scale, a heatmap's), else from the figures, from zero; a
    /// gauge's are 0 and 100.
    pub fn range(mut self, min: Option<f64>, max: Option<f64>) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    pub fn legend(mut self, legend: Legend) -> Self {
        self.legend = legend;
        self
    }

    /// The entries hidden by the legend, by name (`hidden`): not drawn, their entries faded.
    pub fn hidden(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.hidden = names.into_iter().map(Into::into).collect();
        self
    }

    /// Keyboard focus on a legend entry, by its place: its ring is drawn.
    pub fn legend_focus(mut self, entry: Option<usize>) -> Self {
        self.legend_focus = entry;
        self
    }

    /// A heatmap's scale (`scale`): one color token shaded in four, or several stepped through.
    pub fn scale(mut self, tokens: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.scale = tokens.into_iter().map(Into::into).collect();
        self
    }

    /// A heatmap's scale shown under it with its ends (`showScale`).
    pub fn show_scale(mut self, on: bool) -> Self {
        self.show_scale = on;
        self
    }

    /// A donut's total over its bar, with this word after it (`total`). A pie has none.
    pub fn total(mut self, word: impl Into<String>) -> Self {
        self.total = Some(word.into());
        self
    }

    /// The total's word where it is drawn: a donut's, never a pie's.
    fn total_word(&self) -> Option<&str> {
        self.total.as_deref().filter(|_| self.kind == ChartKind::Donut)
    }

    pub fn chart_words(mut self, words: ChartWords) -> Self {
        self.words = words;
        self
    }

    /// The part of a linked or a candlestick chart's shared axis in view (`zoom`): the panels,
    /// their figures, the candles and the volume drawn and said for those categories alone, each
    /// value axis fitting the figures in view and the moving averages read from the closes before
    /// it too, and the zoom's slider in a row under the last panel's categories. The categories
    /// [`ChartPanel::category_at`] gives and [`ChartPanel::say`] takes are counted from the
    /// window's first. The window is the app's: the slider's keys ([`ChartPanel::zoom_key`]) and
    /// the pointer ([`ChartPanel::zoom_pointer`]) answer with a new one, which the app gives back
    /// the next frame. Other kinds draw every category and no slider.
    pub fn zoom(mut self, zoom: ChartZoom) -> Self {
        self.zoom = Some(zoom);
        self
    }

    /// The first and the last category in view, where `zoom` narrows a linked or candlestick
    /// chart; `None` where every category is drawn.
    pub fn window(&self) -> Option<(usize, usize)> {
        let (a, b) = self.span()?;
        (a > 0 || b + 1 < self.x.len()).then_some((a, b))
    }

    /// The window `zoom` gives a linked or candlestick chart, the whole axis included.
    fn span(&self) -> Option<(usize, usize)> {
        if !matches!(self.kind, ChartKind::Linked | ChartKind::Candlestick) || self.x.is_empty() {
            return None;
        }
        let last = self.x.len() - 1;
        let (a, b) = match self.zoom.as_ref()? {
            ChartZoom::Percent(from, to) => {
                let (from, to) = (from.clamp(0.0, 100.0), to.clamp(0.0, 100.0));
                let (from, to) = (from.min(to), from.max(to));
                let at = |p: f64| p / 100.0 * last as f64;
                let a = (at(from) - 1e-9).ceil() as usize;
                let b = (at(to) + 1e-9).floor() as usize;
                let near = at(from).round() as usize;
                if a <= b { (a, b) } else { (near, near) }
            }
            ChartZoom::Categories(from, to) => {
                let a = self.x.iter().position(|c| c == from).unwrap_or(0);
                let b = self.x.iter().position(|c| c == to).unwrap_or(last);
                (a.min(b), a.max(b))
            }
            ChartZoom::Window(a, b) => (*a.min(b), *a.max(b)),
        };
        Some((a.min(last), b.min(last)))
    }

    /// The chart narrowed to its window, with the zoom's slider: its categories, its series'
    /// figures and its candles, with the closes before it kept for the moving averages.
    fn windowed(&self) -> Option<ChartPanel<'a>> {
        let (a, b) = self.span()?;
        let cut = |v: &[Option<f64>]| (a..=b).map(|i| v.get(i).copied().flatten()).collect::<Vec<_>>();
        let mut w = self.clone();
        w.zoom = None;
        w.slider = Some(zoom::Slider { a, b, n: self.x.len() });
        w.x = self.x[a..=b].to_vec();
        for s in &mut w.series {
            s.values = cut(&s.values);
        }
        if !self.candles.is_empty() {
            w.prior = self
                .prior
                .iter()
                .copied()
                .chain(self.candles.iter().take(a).map(|c| c.map(|c| c.close)))
                .collect();
            w.candles = (a..=b).map(|i| self.candles.get(i).copied().flatten()).collect();
        }
        Some(w)
    }

    /// The frame, for its layout and its tools.
    pub fn frame(&self) -> &DashboardPanel<'a> {
        &self.frame
    }

    /// The rows its panel takes at `width` columns for everything it draws to show: a kind whose
    /// pieces are rows (bars along, a gauge, a heatmap, a donut, a funnel) by them, bars up and a
    /// waterfall by a plot of eight rows.
    pub fn height(&self, width: u16) -> u16 {
        if let Some(w) = self.windowed() {
            return w.height(width);
        }
        if self.kind == ChartKind::Calendar {
            return frame_rows(&self.frame, width) + self.calendar_rows();
        }
        if self.kind == ChartKind::Histogram {
            return self.binned().height(width);
        }
        let frame = frame_rows(&self.frame, width);
        let look = self.frame.look;
        let body_w = self.frame.layout(Rect::new(0, 0, width, 100)).body.width;
        let legend = self.legend_rows(look, body_w);
        let n = self.x.len() as u16;
        let body = match self.kind {
            ChartKind::Bar if self.sideways() => {
                let k = if self.stacked {
                    1
                } else {
                    self.series.iter().filter(|s| self.shown(&s.name)).count().max(1) as u16
                };
                n * k + n.saturating_sub(1) + 1 + legend
            }
            ChartKind::Bar | ChartKind::Waterfall => 8 + 2 + legend,
            ChartKind::Gauge => {
                let name = self.series.first().is_some_and(|s| !s.name.is_empty());
                4 + u16::from(name) + u16::from(!self.thresholds.is_empty())
            }
            ChartKind::Heatmap => self.series.len() as u16 + 2 + u16::from(self.show_scale),
            ChartKind::Donut | ChartKind::Pie => 2 * u16::from(self.total_word().is_some()) + 2 + 1 + legend,
            ChartKind::Funnel => self.funnel_rows().len() as u16 + if legend > 0 { legend + 1 } else { 0 },
            ChartKind::Boxplot | ChartKind::Bullet if self.sideways() => {
                n + n.saturating_sub(1) + 1 + legend + u16::from(legend > 0)
            }
            ChartKind::Boxplot | ChartKind::Bullet => 8 + 2 + legend,
            ChartKind::Scatter => {
                let names = u16::from(self.axis_names.0.is_some()) + u16::from(self.axis_names.1.is_some());
                8 + 2 + names + legend
            }
            ChartKind::Histogram => 0,
            ChartKind::Range | ChartKind::Fan | ChartKind::Stream | ChartKind::Dual => 8 + 2 + legend,
            ChartKind::Candlestick => {
                8 + 2 + legend + if self.has_volume() { 4 } else { 0 } + u16::from(self.slider.is_some())
            }
            ChartKind::Linked => {
                let n = self.linked_panels().len() as u16;
                n * 5 + 2 + legend + u16::from(self.slider.is_some())
            }
            ChartKind::Calendar => self.calendar_rows(),
        };
        frame + body
    }

    fn figure(&self, v: f64) -> String {
        match &self.format {
            Some(f) => f.write(v),
            None if self.auto_decimals => format_figure(v, None),
            None => format_value(v, self.decimals),
        }
    }

    /// The value axis' least step (its start's on a two-axis chart): `min_step`, else one step of
    /// the last place `decimals` writes.
    pub(super) fn least(&self) -> f64 {
        self.min_step.unwrap_or_else(|| min_step_of(self.decimals))
    }

    /// A two-axis chart's end axis' least step: its own, else the chart's.
    pub(super) fn right_least(&self) -> f64 {
        self.right_min_step.unwrap_or_else(|| self.least())
    }

    /// Ends held to the value axis' least step, `min` and `max` staying where they fix them.
    pub(super) fn held_ends(&self, ends: (f64, f64)) -> (f64, f64) {
        held(ends, self.least(), (self.min.is_some(), self.max.is_some()))
    }

    fn with_unit(&self, v: f64) -> String {
        if self.format.is_some() {
            return self.figure(v);
        }
        match &self.unit {
            Some(u) => format!("{} {u}", self.figure(v)),
            None => self.figure(v),
        }
    }

    fn color_named(&self, name: &str) -> Option<&str> {
        self.colors.iter().find(|(n, _)| n == name).map(|(_, c)| c.as_str())
    }

    fn shown(&self, name: &str) -> bool {
        !self.hidden.iter().any(|h| h == name)
    }

    /// The first series' figure at each category, a missing one as zero.
    fn firsts(&self) -> Vec<f64> {
        let s = self.series.first();
        (0..self.x.len())
            .map(|i| s.and_then(|s| s.values.get(i).copied().flatten()).unwrap_or(0.0))
            .collect()
    }

    /// The first series' color token: its own, else the theme's first.
    fn first_token(&self) -> &str {
        self.series
            .first()
            .and_then(|s| s.color.as_deref())
            .unwrap_or(SERIES_ORDER[0])
    }

    /// A category's color in a donut: `colors`, else the theme's order at its place.
    fn slice_color(&self, look: &Look, i: usize) -> Rgba {
        series_color(look, self.color_named(&self.x[i]), i)
    }

    /// A funnel stage's color: `colors`, else the series' color (a cell cannot fade it).
    fn stage_color(&self, look: &Look, i: usize) -> Rgba {
        let token = self.color_named(&self.x[i]).unwrap_or(self.first_token());
        token_or(look, token, look.color("foreground"))
    }

    /// A waterfall's rise, fall and total tokens: `colors` for the words, else good, critical and
    /// `chart-2` (sokkel-ui's `legend-waterfall.ts` tones).
    fn tones(&self) -> [(String, String); 3] {
        let w = &self.words;
        [
            (w.rise.clone(), self.color_named(&w.rise).unwrap_or("good").to_string()),
            (
                w.fall.clone(),
                self.color_named(&w.fall).unwrap_or("critical").to_string(),
            ),
            (
                w.total.clone(),
                self.color_named(&w.total).unwrap_or("chart-2").to_string(),
            ),
        ]
    }

    /// Each step of a waterfall: where it starts and ends, and the total.
    fn stretches(&self) -> (Vec<(f64, f64)>, f64) {
        let mut at = 0.0;
        let steps = self
            .firsts()
            .into_iter()
            .map(|v| {
                let from = at;
                at += v;
                (from, at)
            })
            .collect();
        (steps, at)
    }

    /// The legend's entries: the series of bars, a donut's slices, a funnel's stages, a
    /// waterfall's Rise, Fall and Total; none for a gauge or a heatmap.
    fn entries(&self, look: &Look) -> Vec<Entry> {
        let entry = |name: &str, color: Rgba, figure: Option<String>, shade: Option<usize>| Entry {
            name: name.to_string(),
            color,
            shown: self.shown(name),
            figure,
            shade,
            glyph: None,
        };
        match self.kind {
            ChartKind::Bar => self
                .series
                .iter()
                .enumerate()
                .map(|(k, s)| entry(&s.name, series_color(look, s.color.as_deref(), k), None, Some(k)))
                .collect(),
            ChartKind::Donut | ChartKind::Pie => {
                let v = self.firsts();
                (0..self.x.len())
                    .map(|i| entry(&self.x[i], self.slice_color(look, i), Some(self.figure(v[i])), Some(i)))
                    .collect()
            }
            ChartKind::Funnel => (0..self.x.len())
                .map(|i| entry(&self.x[i], self.stage_color(look, i), None, None))
                .collect(),
            ChartKind::Waterfall => self
                .tones()
                .iter()
                .enumerate()
                .map(|(k, (word, token))| entry(word, token_or(look, token, look.color("foreground")), None, Some(k)))
                .collect(),
            ChartKind::Scatter => self
                .points
                .iter()
                .enumerate()
                .map(|(k, p)| entry(&p.name, series_color(look, p.color.as_deref(), k), None, None))
                .collect(),
            ChartKind::Bullet => self.bullet_entries(look),
            ChartKind::Fan => self.fan_entries(look),
            ChartKind::Candlestick => self.candle_entries(look),
            ChartKind::Range | ChartKind::Stream | ChartKind::Dual | ChartKind::Linked => self
                .series
                .iter()
                .enumerate()
                .map(|(k, s)| {
                    // A series drawn in blocks takes its shade without color, as bars do.
                    let blocks = self.kind == ChartKind::Stream || self.blocks(k);
                    entry(
                        &s.name,
                        series_color(look, s.color.as_deref(), k),
                        None,
                        blocks.then_some(k),
                    )
                })
                .collect(),
            ChartKind::Gauge | ChartKind::Heatmap | ChartKind::Boxplot | ChartKind::Histogram | ChartKind::Calendar => {
                Vec::new()
            }
        }
    }

    /// The legend's rows in `room` columns.
    fn legend_rows(&self, look: &Look, room: u16) -> u16 {
        match self.legend {
            Legend::List => {
                let e = self.entries(look);
                if e.is_empty() {
                    0
                } else if matches!(self.kind, ChartKind::Donut | ChartKind::Pie) {
                    legend_rows_in(&e, room).min(3)
                } else {
                    1
                }
            }
            _ => 0,
        }
    }

    /// The value axis' ends from the figures drawn (from zero), the steps and the targets.
    fn bounds(&self) -> (f64, f64) {
        let mut figures: Vec<f64> = Vec::new();
        match self.kind {
            ChartKind::Bar => {
                let shown: Vec<&Series> = self.series.iter().filter(|s| self.shown(&s.name)).collect();
                if self.stacked {
                    for i in 0..self.x.len() {
                        let at = |pos: bool| -> f64 {
                            shown
                                .iter()
                                .filter_map(|s| s.values.get(i).copied().flatten())
                                .filter(|v| (*v >= 0.0) == pos)
                                .sum()
                        };
                        figures.push(at(true));
                        figures.push(at(false));
                    }
                } else {
                    figures.extend(shown.iter().flat_map(|s| s.values.iter().flatten().copied()));
                }
            }
            ChartKind::Waterfall => {
                let (steps, total) = self.stretches();
                figures.extend(steps.iter().flat_map(|(a, b)| [*a, *b]));
                figures.push(total);
            }
            ChartKind::Boxplot => return self.box_bounds(),
            ChartKind::Bullet => return self.bullet_bounds(),
            ChartKind::Scatter => return self.scatter_bounds().1,
            ChartKind::Range | ChartKind::Fan => return self.band_bounds(),
            ChartKind::Dual => return self.side_bounds(false),
            ChartKind::Candlestick => return self.candle_bounds(),
            _ => figures.extend(self.series.iter().flat_map(|s| s.values.iter().flatten().copied())),
        }
        let lines = self
            .thresholds
            .iter()
            .skip(1)
            .filter_map(|t| t.value)
            .chain(self.targets.iter().map(|t| t.at));
        let (lo, hi) = figures
            .into_iter()
            .chain(lines)
            .fold((0.0f64, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let lo = self.min.unwrap_or(lo);
        let hi = self.max.unwrap_or(if hi <= lo { lo + 1.0 } else { hi });
        self.held_ends((lo, hi))
    }

    /// The widest of the categories' labels, at most a third of `room`.
    fn label_column(names: &[String], room: u16) -> u16 {
        let widest = names.iter().map(|n| text::width(n)).max().unwrap_or(0) as u16;
        widest.min(room / 3).max(1)
    }

    /// Where the plot goes in a panel drawn at `area`.
    fn geo(&self, area: Rect) -> Option<Geo> {
        let body = self.frame.layout(area).body;
        if body.width < 12 || body.height < 2 {
            return None;
        }
        let look = self.frame.look;
        if self.kind == ChartKind::Calendar {
            return Some(self.calendar_geo(body));
        }
        let legend_h = self.legend_rows(look, body.width);
        if let Some(g) = self.panel_geo(body, legend_h) {
            return (g.plot.width >= 4 && g.plot.height >= 1).then_some(g);
        }
        let legend_at = |rows_above: u16| {
            Rect::new(
                body.x,
                body.y + rows_above,
                body.width,
                legend_h.min(body.height.saturating_sub(rows_above)),
            )
        };
        let (lo, hi) = self.bounds();
        let vertical = matches!(
            self.kind,
            ChartKind::Bar | ChartKind::Waterfall | ChartKind::Boxplot | ChartKind::Bullet
        ) && !self.sideways()
            || self.kind == ChartKind::Scatter;
        let geo = if vertical {
            // As the time series: the value labels at the start, the axis and its labels under.
            let label_w = [hi, middle((lo, hi), self.least()).unwrap_or(lo), lo]
                .map(|v| text::width(&self.figure(v)))
                .into_iter()
                .max()
                .unwrap_or(0) as u16;
            // A scatter's named axes: the y name over the plot, the x name under its figures.
            let (x_name, y_name) = if self.kind == ChartKind::Scatter {
                (
                    u16::from(self.axis_names.0.is_some()),
                    u16::from(self.axis_names.1.is_some()),
                )
            } else {
                (0, 0)
            };
            let h = body.height.saturating_sub(legend_h + 2 + x_name + y_name);
            let plot = Rect::new(
                body.x + label_w + 1,
                body.y + y_name,
                body.width.saturating_sub(label_w + 1),
                h,
            );
            Geo {
                body,
                plot,
                lo,
                hi,
                label_w,
                legend: legend_at(y_name + h + 2 + x_name),
            }
        } else {
            match self.kind {
                ChartKind::Bar | ChartKind::Boxplot | ChartKind::Bullet => {
                    // The categories at the start, the axis line after them, the values under.
                    let label_w = Self::label_column(&self.x, body.width);
                    let h = body
                        .height
                        .saturating_sub(legend_h + 1 + u16::from(legend_h > 0 && self.kind != ChartKind::Bar));
                    let end = text::width(&self.figure(hi)) as u16 / 2;
                    let plot = Rect::new(
                        body.x + label_w + 2,
                        body.y,
                        body.width.saturating_sub(label_w + 2 + end),
                        h,
                    );
                    let gap = u16::from(legend_h > 0 && self.kind != ChartKind::Bar);
                    Geo {
                        body,
                        plot,
                        lo,
                        hi,
                        label_w,
                        legend: legend_at(h + 1 + gap),
                    }
                }
                ChartKind::Heatmap => {
                    let names: Vec<String> = self.series.iter().map(|s| s.name.clone()).collect();
                    let label_w = Self::label_column(&names, body.width);
                    let scale = u16::from(self.show_scale);
                    let h = (self.series.len() as u16).min(body.height.saturating_sub(2 + scale));
                    let (lo, hi) = self.heat_bounds();
                    let plot = Rect::new(body.x + label_w + 1, body.y, body.width.saturating_sub(label_w + 1), h);
                    Geo {
                        body,
                        plot,
                        lo,
                        hi,
                        label_w,
                        legend: Rect::new(body.x, plot.bottom() + 2, body.width, scale),
                    }
                }
                ChartKind::Funnel => {
                    let label_w = Self::label_column(&self.x, body.width);
                    let fig_w = self.funnel_figures().iter().map(|f| text::width(f)).max().unwrap_or(0) as u16;
                    let h = (self.x.len() as u16).min(body.height.saturating_sub(legend_h + u16::from(legend_h > 0)));
                    let plot = Rect::new(
                        body.x + label_w + 1,
                        body.y,
                        body.width.saturating_sub(label_w + fig_w + 2),
                        h,
                    );
                    Geo {
                        body,
                        plot,
                        lo,
                        hi,
                        label_w,
                        legend: legend_at(h + 1),
                    }
                }
                ChartKind::Donut | ChartKind::Pie => {
                    let total_rows = if self.total_word().is_some() { 2 } else { 0 };
                    let room = body
                        .height
                        .saturating_sub(legend_h + u16::from(legend_h > 0) + total_rows);
                    let bar = if room >= 2 { 2 } else { 1 };
                    let plot = Rect::new(body.x, body.y + total_rows, body.width, bar.min(room));
                    Geo {
                        body,
                        plot,
                        lo,
                        hi,
                        label_w: 0,
                        legend: legend_at(total_rows + bar + 1),
                    }
                }
                _ => Geo {
                    body,
                    plot: body,
                    lo,
                    hi,
                    label_w: 0,
                    legend: Rect::default(),
                },
            }
        };
        (geo.plot.width >= 4 && geo.plot.height >= 1).then_some(geo)
    }

    /// The categories' bands across a vertical plot (or down a horizontal one): each one's start
    /// and its cells.
    fn category_bands(&self, start: u16, cells: u16, n: usize) -> Vec<(u16, u16)> {
        let n = n.max(1) as u32;
        (0..n)
            .map(|i| {
                let a = start as u32 + i * cells as u32 / n;
                let b = start as u32 + (i + 1) * cells as u32 / n;
                (a as u16, (b - a) as u16)
            })
            .collect()
    }

    /// The bars in a band `width` cells wide for `k` bars: each bar's offset and width, centered,
    /// a column apart where there is the room, at most 28 px wide.
    fn bars_in(width: u16, k: usize) -> Vec<(u16, u16)> {
        let k = k.max(1) as u16;
        let inner = if width >= 3 { width - (width / 5).max(1) } else { width };
        let (per, gap) = if k > 1 && inner >= 3 * k - 1 {
            ((inner - (k - 1)) / k, 1)
        } else {
            ((inner / k).max(1), 0)
        };
        let per = per.min(cols(28.0).max(2));
        let used = per * k + gap * (k - 1);
        let off = width.saturating_sub(used) / 2;
        (0..k).map(|j| (off + j * (per + gap), per)).collect()
    }

    /// A histogram's bars in a bin's band: the band shared by its `k` bars, no column apart.
    fn bins_in(width: u16, k: usize) -> Vec<(u16, u16)> {
        let k = k.max(1) as u16;
        let per = (width / k).max(1);
        let off = width.saturating_sub(per * k) / 2;
        (0..k).map(|j| (off + j * per, per)).collect()
    }

    /// A waterfall's bar in a band `width` cells wide: its offset and width, centered, 62 percent
    /// of the band and at most 5 columns (the web's `min(40, 62%)` px).
    fn step_in(width: u16) -> (u16, u16) {
        let bw = ((width as f64 * 0.62).round() as u16).clamp(1, 5).min(width.max(1));
        (width.saturating_sub(bw) / 2, bw)
    }

    /// The categories drawn by bars: a waterfall's and its total.
    fn categories(&self) -> Vec<String> {
        let mut names = self.x.clone();
        if self.kind == ChartKind::Waterfall {
            names.push(self.words.total.clone());
        }
        names
    }

    /// The legend's entries in a panel drawn at `area`, by their place: a press, or Enter or Space
    /// on one, hides or shows what it names (the app keeps [`ChartPanel::hidden`]).
    pub fn legend_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        if let Some(w) = self.windowed() {
            return w.legend_areas(area);
        }
        if self.kind == ChartKind::Histogram {
            return self.binned().legend_areas(area);
        }
        let Some(g) = self.geo(area) else {
            return Vec::new();
        };
        if self.legend != Legend::List || g.legend.height == 0 {
            return Vec::new();
        }
        let entries = self.entries(self.frame.look);
        legend_places(&entries, g.legend.x, g.legend.y, g.legend.right(), g.legend.height)
    }

    /// The category under a pointer at `at` in a panel drawn at `area`: a bar's band, a heatmap's
    /// column, a funnel's stage, a donut's slice.
    pub fn category_at(&self, area: Rect, at: Position) -> Option<usize> {
        if let Some(w) = self.windowed() {
            return w.category_at(area, at);
        }
        if self.kind == ChartKind::Histogram {
            return self.binned().category_at(area, at);
        }
        let g = self.geo(area)?;
        let p = g.plot;
        match self.kind {
            ChartKind::Scatter => self.point_at(g, at),
            ChartKind::Range | ChartKind::Fan | ChartKind::Stream | ChartKind::Linked => {
                let band = Rect {
                    height: self.below_plot(g).saturating_sub(p.y).max(p.height),
                    ..p
                };
                if !band.contains(at) {
                    return None;
                }
                let n = self.x.len();
                let f = (at.x - p.x) as f64 / p.width.saturating_sub(1).max(1) as f64;
                let i = (f * n.saturating_sub(1) as f64).round() as usize;
                (i < n).then_some(i)
            }
            ChartKind::Dual | ChartKind::Candlestick => {
                let band = Rect {
                    height: self.below_plot(g).saturating_sub(p.y).max(p.height),
                    ..p
                };
                if !band.contains(at) {
                    return None;
                }
                self.category_bands(p.x, p.width, self.x.len())
                    .iter()
                    .position(|(a, w)| at.x >= *a && at.x < a + w)
            }
            ChartKind::Waterfall | ChartKind::Bar | ChartKind::Boxplot | ChartKind::Bullet
                if self.kind == ChartKind::Waterfall || !self.sideways() =>
            {
                let band = Rect {
                    height: p.height + 1,
                    ..p
                };
                if !band.contains(at) {
                    return None;
                }
                self.category_bands(p.x, p.width, self.categories().len())
                    .iter()
                    .position(|(a, w)| at.x >= *a && at.x < a + w)
            }
            ChartKind::Bar | ChartKind::Waterfall | ChartKind::Boxplot | ChartKind::Bullet => {
                if !Rect::new(g.body.x, p.y, g.body.width, p.height).contains(at) {
                    return None;
                }
                self.rows_of(p).iter().position(|(y, h)| at.y >= *y && at.y < y + h)
            }
            ChartKind::Histogram => None,
            ChartKind::Heatmap => {
                let cw = (p.width / self.x.len().max(1) as u16).max(1);
                let i = at.x.checked_sub(p.x)? / cw;
                (p.contains(at) && (i as usize) < self.x.len()).then_some(i as usize)
            }
            ChartKind::Funnel => {
                if !Rect::new(g.body.x, p.y, g.body.width, p.height).contains(at) {
                    return None;
                }
                self.funnel_rows().get((at.y - p.y) as usize).copied()
            }
            ChartKind::Donut | ChartKind::Pie => {
                if !p.contains(at) {
                    return None;
                }
                let e = ((at.x - p.x) as f64 + 0.5) * 8.0;
                self.slices(p.width)
                    .into_iter()
                    .find(|(_, a, b)| e >= *a as f64 && e < *b as f64)
                    .map(|(i, _, _)| i)
            }
            ChartKind::Gauge => g.body.contains(at).then_some(0),
            ChartKind::Calendar => self.calendar_category_at(g, at),
        }
    }

    /// A heatmap's cell under a pointer: its category and its series.
    pub fn cell_at(&self, area: Rect, at: Position) -> Option<(usize, usize)> {
        if self.kind != ChartKind::Heatmap {
            return None;
        }
        let g = self.geo(area)?;
        let i = self.category_at(area, at)?;
        Some((i, (at.y - g.plot.y) as usize))
    }

    /// What the status line says for a heatmap's cell (the tooltip, principle 23): the category
    /// and the series, then the figure.
    pub fn say_cell(&self, category: usize, series: usize) -> Option<String> {
        let x = self.x.get(category)?;
        let s = self.series.get(series)?;
        let v = s.values.get(category).copied().flatten()?;
        Some(format!("{x}, {}  {}", s.name, self.with_unit(v)))
    }

    /// What the status line says for a hovered or focused category (the tooltip, principle 23):
    /// bars name the category and each shown series' figure; a waterfall the change and the total
    /// so far; a donut the slice's figure and share; a funnel the stage's figure and its share of
    /// the first; a gauge its figure. A missing figure is left out.
    pub fn say(&self, category: usize) -> Option<String> {
        if let Some(w) = self.windowed() {
            return w.say(category);
        }
        let w = &self.words;
        match self.kind {
            ChartKind::Histogram => self.binned().say(category),
            ChartKind::Scatter => self.say_point(category),
            ChartKind::Boxplot => self.say_box(category),
            ChartKind::Bullet => self.say_bullet(category),
            ChartKind::Range => self.say_range(category),
            ChartKind::Fan => self.say_fan(category),
            ChartKind::Stream | ChartKind::Linked => self.say_series(category),
            ChartKind::Dual => self.say_dual(category),
            ChartKind::Candlestick => self.say_candle(category),
            ChartKind::Calendar => self.say_day(category),
            ChartKind::Bar | ChartKind::Heatmap => {
                let x = self.x.get(category)?;
                let figures: Vec<String> = self
                    .series
                    .iter()
                    .filter(|s| self.kind == ChartKind::Heatmap || self.shown(&s.name))
                    .filter_map(|s| {
                        let v = s.values.get(category).copied().flatten()?;
                        Some(format!("{} {}", s.name, self.with_unit(v)))
                    })
                    .collect();
                Some(format!("{x}  {}", figures.join(", ")))
            }
            ChartKind::Waterfall => {
                let (steps, total) = self.stretches();
                if category == steps.len() {
                    return Some(format!("{}  {}", w.total, self.with_unit(total)));
                }
                let x = self.x.get(category)?;
                let (from, to) = steps[category];
                let change = to - from;
                let sign = if change > 0.0 { "+" } else { "" };
                Some(format!(
                    "{x}  {} {sign}{}, {} {}",
                    w.change,
                    self.with_unit(change),
                    w.total,
                    self.with_unit(to)
                ))
            }
            ChartKind::Donut | ChartKind::Pie => {
                let x = self.x.get(category)?;
                let v = self.series.first()?.values.get(category).copied().flatten()?;
                let whole: f64 = self
                    .firsts()
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| self.shown(&self.x[*i]))
                    .map(|(_, v)| v)
                    .sum();
                let share = if whole == 0.0 { 0.0 } else { v / whole * 100.0 };
                Some(format!("{x}  {} ({share:.1}%)", self.with_unit(v)))
            }
            ChartKind::Funnel => {
                let x = self.x.get(category)?;
                let v = self.series.first()?.values.get(category).copied().flatten()?;
                let share = self.funnel_share(category);
                Some(format!("{x}  {}, {share} {}", self.with_unit(v), w.of_first))
            }
            ChartKind::Gauge => {
                let s = self.series.first()?;
                let figure = self
                    .gauge_value()
                    .map_or(self.frame.look.glyphs().missing.to_string(), |v| self.with_unit(v));
                Some(format!("{}  {figure}", s.name))
            }
        }
    }

    // A gauge.

    fn gauge_value(&self) -> Option<f64> {
        let vals: Vec<f64> = self.series.first()?.values.iter().flatten().copied().collect();
        (!vals.is_empty()).then(|| vals.iter().sum())
    }

    fn gauge_range(&self) -> (f64, f64) {
        let lo = self.min.unwrap_or(0.0);
        let hi = self.max.unwrap_or(100.0);
        (lo, if hi <= lo { lo + 1.0 } else { hi })
    }

    // A heatmap.

    fn heat_bounds(&self) -> (f64, f64) {
        let (lo, hi) = self
            .series
            .iter()
            .flat_map(|s| s.values.iter().flatten().copied())
            .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let (lo, hi) = if lo > hi { (0.0, 1.0) } else { (lo, hi) };
        let lo = self.min.unwrap_or(lo);
        let hi = self.max.unwrap_or(hi);
        (lo, if hi <= lo { lo + 1.0 } else { hi })
    }

    /// A heatmap's levels, lowest first: the glyph and its color.
    fn heat_levels(&self, look: &Look) -> Vec<(&'static str, Rgba)> {
        let shades = look.glyphs().shades;
        let tokens: Vec<&str> = if self.scale.is_empty() {
            vec![self.first_token()]
        } else {
            self.scale.iter().map(String::as_str).collect()
        };
        let color = |t: &str| token_or(look, t, look.color("foreground"));
        if tokens.len() == 1 || look.depth() == Depth::None {
            // One color, or none to step through: four shades of the last.
            let c = color(tokens[tokens.len() - 1]);
            return shades.iter().map(|g| (*g, c)).collect();
        }
        // Several: the first token's two mixes into the card as its light shades, then each token
        // (the first too) a whole block (sokkel-ui's `scaleColors`).
        let first = color(tokens[0]);
        [(shades[0], first), (shades[1], first)]
            .into_iter()
            .chain(tokens.iter().map(|t| (shades[3], color(t))))
            .collect()
    }

    // A funnel.

    /// The stages drawn: those shown, in order.
    fn funnel_rows(&self) -> Vec<usize> {
        (0..self.x.len()).filter(|i| self.shown(&self.x[*i])).collect()
    }

    /// A stage's share of the first stage shown, as the web writes it (`82%`, `4.5%`).
    fn funnel_share(&self, i: usize) -> String {
        let v = self.firsts();
        let first = self.funnel_rows().first().map_or(0.0, |&f| v[f]);
        let share = if first == 0.0 { 0.0 } else { v[i] / first * 100.0 };
        if share >= 10.0 || share == 0.0 {
            format!("{}%", share.round())
        } else {
            format!("{share:.1}%")
        }
    }

    /// Each stage's figure and share, as the bar's end writes it.
    fn funnel_figures(&self) -> Vec<String> {
        let v = self.firsts();
        (0..self.x.len())
            .map(|i| format!("{} {} {}", self.figure(v[i]), self.middle(), self.funnel_share(i)))
            .collect()
    }

    fn middle(&self) -> &'static str {
        if self.frame.look.charset() == Charset::Unicode {
            "·"
        } else {
            "-"
        }
    }

    // A donut.

    /// The slices shown across `width` cells: each one's category and its start and end in
    /// eighths of a cell.
    fn slices(&self, width: u16) -> Vec<(usize, i32, i32)> {
        let v = self.firsts();
        let shown: Vec<usize> = (0..self.x.len())
            .filter(|i| self.shown(&self.x[*i]) && v[*i] > 0.0)
            .collect();
        let whole: f64 = shown.iter().map(|i| v[*i]).sum();
        let span = width as f64 * 8.0;
        let mut at = 0.0;
        shown
            .into_iter()
            .map(|i| {
                let a = (at / whole.max(f64::EPSILON) * span).round() as i32;
                at += v[i];
                let b = (at / whole.max(f64::EPSILON) * span).round() as i32;
                (i, a, b)
            })
            .collect()
    }

    // Bars along.

    /// A horizontal chart's categories down the plot: each one's first row and its rows.
    fn rows_of(&self, plot: Rect) -> Vec<(u16, u16)> {
        let n = self.x.len() as u16;
        let k = if self.stacked || matches!(self.kind, ChartKind::Boxplot | ChartKind::Bullet) {
            1
        } else {
            self.series.iter().filter(|s| self.shown(&s.name)).count().max(1) as u16
        };
        let gap = u16::from(n * k + n.saturating_sub(1) <= plot.height);
        (0..n).map(|i| (plot.y + i * (k + gap), k)).collect()
    }

    /// Each category's bars in eighths up from (or along from) the plot's start: per bar, its
    /// segments.
    fn bar_segments(&self, look: &Look, cells: u16, lo: f64, hi: f64) -> Vec<Vec<Vec<Seg>>> {
        let e = |v: f64| (((v - lo) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0) * cells as f64 * 8.0).round() as i32;
        let base = e(0.0f64.clamp(lo, hi));
        let shown: Vec<(usize, &Series)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| self.shown(&s.name))
            .collect();
        (0..self.x.len())
            .map(|i| {
                let span = |v: f64| (e(v).min(base), e(v).max(base));
                if self.stacked {
                    let (mut up, mut down) = (0.0, 0.0);
                    let mut segs = Vec::new();
                    for (k, s) in &shown {
                        let Some(v) = s.values.get(i).copied().flatten() else {
                            continue;
                        };
                        let c = series_color(look, s.color.as_deref(), *k);
                        if v >= 0.0 {
                            segs.push((e(up), e(up + v), c, *k));
                            up += v;
                        } else {
                            segs.push((e(down + v), e(down), c, *k));
                            down += v;
                        }
                    }
                    segs.sort_by_key(|s| s.0);
                    vec![segs]
                } else {
                    shown
                        .iter()
                        .map(|(k, s)| match s.values.get(i).copied().flatten() {
                            Some(v) => {
                                let (a, b) = span(v);
                                vec![(a, b, series_color(look, s.color.as_deref(), *k), *k)]
                            }
                            None => Vec::new(),
                        })
                        .collect()
                }
            })
            .collect()
    }
}

impl Widget for &ChartPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if let Some(w) = self.windowed() {
            return (&w).render(area, buf);
        }
        if self.kind == ChartKind::Histogram {
            return (&self.binned()).render(area, buf);
        }
        (&self.frame).render(area, buf);
        if self.frame.read != PanelRead::Content {
            return;
        }
        let Some(g) = self.geo(area) else { return };
        if g.body.bottom() > buf.area.bottom() || g.body.right() > buf.area.right() {
            return;
        }
        let look = self.frame.look;
        let inks = Inks::of(&self.frame);
        match self.kind {
            ChartKind::Bar if self.sideways() => self.draw_along(buf, look, &inks, g),
            ChartKind::Bar | ChartKind::Waterfall => self.draw_up(buf, look, &inks, g),
            ChartKind::Scatter => self.draw_scatter(buf, look, &inks, g),
            ChartKind::Boxplot => self.draw_box(buf, look, &inks, g),
            ChartKind::Bullet => self.draw_bullet(buf, look, &inks, g),
            ChartKind::Range | ChartKind::Fan => self.draw_bands(buf, look, &inks, g),
            ChartKind::Stream => self.draw_stream(buf, look, &inks, g),
            ChartKind::Dual => self.draw_dual(buf, look, &inks, g),
            ChartKind::Linked => self.draw_linked(buf, look, &inks, g),
            ChartKind::Candlestick => self.draw_candles(buf, look, &inks, g),
            ChartKind::Calendar => self.draw_calendar(buf, look, &inks, g),
            ChartKind::Histogram => {}
            ChartKind::Gauge => self.draw_gauge(buf, look, &inks, g),
            ChartKind::Heatmap => self.draw_heatmap(buf, look, &inks, g),
            ChartKind::Donut | ChartKind::Pie => self.draw_donut(buf, look, &inks, g),
            ChartKind::Funnel => self.draw_funnel(buf, look, &inks, g),
        }
        self.draw_zoom(buf, look, &inks, g);
        if self.legend == Legend::List && g.legend.height > 0 {
            let entries = self.entries(look);
            let places = legend_places(&entries, g.legend.x, g.legend.y, g.legend.right(), g.legend.height);
            draw_legend(buf, look, &inks, &entries, &places, self.legend_focus, g.body.x);
        }
    }
}

impl ChartPanel<'_> {
    /// Bars up their columns, and a waterfall: the value axis, the grid, the bars, the steps and
    /// targets, the category axis.
    fn draw_up(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let figure = |v: f64| self.figure(v);
        value_axis(
            buf,
            look,
            inks,
            g.body.x,
            g.label_w,
            p,
            (g.lo, g.hi),
            self.least(),
            &figure,
        );
        let names = self.categories();
        let bands = self.category_bands(p.x, p.width, names.len());
        let levels = &look.glyphs().spark;
        let mut column = |x: u16, segs: &[Seg]| {
            bar_run(
                look,
                levels,
                p.height,
                segs,
                inks.ground,
                &mut |c, glyph, fg, bg, rev| {
                    let y = p.bottom() - 1 - c;
                    put_cell(&mut buf[(x, y)], glyph, t(fg), t(bg), rev);
                },
            );
        };
        let e = |v: f64| {
            (((v - g.lo) / (g.hi - g.lo).max(f64::EPSILON)).clamp(0.0, 1.0) * p.height as f64 * 8.0).round() as i32
        };
        let mut ends: Vec<(u16, u16, i32)> = Vec::new();
        if self.kind == ChartKind::Waterfall {
            let (steps, total) = self.stretches();
            let tones = self.tones();
            let color = |k: usize| token_or(look, &tones[k].1, look.color("foreground"));
            for (i, (a, w)) in bands.iter().enumerate() {
                let (from, to, k) = match steps.get(i) {
                    Some(&(from, to)) => (from, to, if to >= from { 0 } else { 1 }),
                    None => (0.0, total, 2),
                };
                let (off, bw) = Self::step_in(*w);
                if self.shown(&tones[k].0) {
                    let (lo8, hi8) = (e(from.min(to)), e(from.max(to)).max(e(from.min(to)) + 1));
                    for x in a + off..a + off + bw {
                        column(x, &[(lo8, hi8, color(k), k)]);
                    }
                }
                ends.push((a + off, a + off + bw, e(to)));
            }
        } else {
            let segments = self.bar_segments(look, p.height, g.lo, g.hi);
            for ((a, w), bars) in bands.iter().zip(segments) {
                let places = if self.whole_bands {
                    Self::bins_in(*w, bars.len())
                } else {
                    Self::bars_in(*w, bars.len())
                };
                for ((off, bw), segs) in places.into_iter().zip(bars) {
                    for x in a + off..a + off + bw {
                        column(x, &segs);
                    }
                }
            }
        }
        // A waterfall's steps joined: a dashed rule from one bar's end to the next bar.
        for pair in ends.windows(2) {
            let ((_, right, level), (left, _, _)) = (pair[0], pair[1]);
            let r = (level.max(1) - 1).clamp(0, p.height as i32 * 8 - 1) as u16 / 8;
            let y = p.bottom() - 1 - r;
            for x in right..left {
                let cell = &mut buf[(x, y)];
                if cell.symbol().trim().is_empty() || cell.symbol() == look.glyphs().dot {
                    cell.set_symbol(look.glyphs().dashed_across).set_fg(t(inks.quiet));
                }
            }
        }
        steps_across(buf, look, inks, p, (g.lo, g.hi), &self.thresholds, &figure);
        targets_across(buf, look, inks, p, (g.lo, g.hi), &self.targets, &figure);
        category_axis(buf, look, inks, p, &names, &|i| bands[i].0 + bands[i].1 / 2);
    }

    /// Bars along their rows: the categories at the start, the axis line after them, the bars,
    /// the grid down at the middle and the end, the values under.
    fn draw_along(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let help = inks.help(look);
        let glyphs = look.glyphs();
        let down = look.box_glyphs("radius-surface").down;
        let col_of = |v: f64| {
            let f = ((v - g.lo) / (g.hi - g.lo).max(f64::EPSILON)).clamp(0.0, 1.0);
            p.x + (f * p.width.saturating_sub(1) as f64).round() as u16
        };
        // The grid down at the middle and the end of the value axis.
        for v in [middle((g.lo, g.hi), self.least()), Some(g.hi)].into_iter().flatten() {
            let x = col_of(v);
            for y in p.y..p.bottom() {
                buf[(x, y)].set_symbol(glyphs.dot).set_fg(t(inks.grid));
            }
        }
        // The category axis' line, down between the labels and the bars.
        for y in p.y..p.bottom() {
            buf[(p.x - 1, y)].set_symbol(down).set_fg(t(inks.border));
        }
        let rows = self.rows_of(p);
        let segments = self.bar_segments(look, p.width, g.lo, g.hi);
        for ((i, (y0, _)), bars) in rows.iter().enumerate().zip(segments) {
            if *y0 >= p.bottom() {
                break;
            }
            let l = text::truncate(&self.x[i], g.label_w as usize, glyphs.ellipsis);
            let lx = g.body.x + g.label_w - text::width(&l) as u16;
            buf.set_string(lx, *y0, l, help.fg(t(inks.quiet)));
            for (j, segs) in bars.iter().enumerate() {
                let y = y0 + j as u16;
                if y >= p.bottom() {
                    break;
                }
                bar_run(
                    look,
                    &glyphs.bar_levels,
                    p.width,
                    segs,
                    inks.ground,
                    &mut |c, glyph, fg, bg, rev| {
                        put_cell(&mut buf[(p.x + c, y)], glyph, t(fg), t(bg), rev);
                    },
                );
            }
        }
        // The targets, dashed down at their values.
        for target in &self.targets {
            let x = col_of(target.at);
            let c = line_color(look, inks, &target.color, "stepLine");
            for y in (p.y..p.bottom()).step_by(2) {
                buf[(x, y)].set_symbol(down).set_fg(t(c));
            }
        }
        self.figures_under(buf, look, inks, g, p.bottom(), self.least(), &col_of);
    }

    /// A value axis along the foot: its start, its middle where it has room and its end, on row
    /// `y` (bars along, a bullet, a box plot along, a scatter's x).
    #[allow(clippy::too_many_arguments)]
    fn figures_under(
        &self,
        buf: &mut Buffer,
        look: &Look,
        inks: &Inks,
        g: Geo,
        y: u16,
        least: f64,
        col_of: &dyn Fn(f64) -> u16,
    ) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let help = inks.help(look);
        let (lo, hi) = (self.figure(g.lo), self.figure(g.hi));
        let hw = text::width(&hi) as u16;
        buf.set_string(p.x, y, &lo, help.fg(t(inks.quiet)));
        let hx = (col_of(g.hi) + 1)
            .saturating_sub(hw.div_ceil(2))
            .min(g.body.right().saturating_sub(hw));
        buf.set_string(hx, y, &hi, help.fg(t(inks.quiet)));
        let Some(at) = middle((g.lo, g.hi), least) else {
            return;
        };
        let mid = self.figure(at);
        let mw = text::width(&mid) as u16;
        let mx = col_of(at).saturating_sub(mw / 2);
        if mx > p.x + text::width(&lo) as u16 + 1 && mx + mw + 1 < hx {
            buf.set_string(mx, y, &mid, help.fg(t(inks.quiet)));
        }
    }

    /// A gauge: the figure in its step's color, the series' name, the track toward the scale's
    /// end, the steps' band and the ends.
    fn draw_gauge(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let b = g.body;
        let glyphs = look.glyphs();
        let help = inks.help(look);
        let (lo, hi) = self.gauge_range();
        let value = self.gauge_value();
        let fallback = token_or(look, self.first_token(), look.color("foreground"));
        let tone = value
            .and_then(|v| threshold_color(&self.thresholds, v))
            .map_or(fallback, |c| token_or(look, c, fallback));
        let name = self.series.first().map(|s| s.name.clone()).unwrap_or_default();
        let band = !self.thresholds.is_empty();
        // The rows it takes, the optional ones dropped first where the body is short.
        let mut rows = vec!["figure", "name", "gap", "track", "band", "ends"];
        if name.is_empty() {
            rows.retain(|r| *r != "name");
        }
        if !band {
            rows.retain(|r| *r != "band");
        }
        for drop in ["gap", "name", "band", "ends"] {
            if rows.len() as u16 > b.height {
                rows.retain(|r| *r != drop);
            }
        }
        let top = b.y + b.height.saturating_sub(rows.len() as u16) / 2;
        let w = b.width;
        let at = |v: f64| (((v - lo) / (hi - lo)).clamp(0.0, 1.0) * w as f64).round() as u16;
        for (y, row) in (top..).zip(rows) {
            match row {
                "figure" => {
                    let (words, ink) = match value {
                        Some(v) => (self.figure(v), tone),
                        None => (glyphs.missing.to_string(), inks.quiet),
                    };
                    let unit = self.unit.clone().unwrap_or_default();
                    let width = text::width(&words) + if unit.is_empty() { 0 } else { text::width(&unit) + 1 };
                    let x = b.x + b.width.saturating_sub(width as u16) / 2;
                    let stat = TextRole::Statistic.style(look).bg(t(inks.ground)).fg(t(ink));
                    buf.set_string(x, y, &words, stat);
                    if !unit.is_empty() && value.is_some() {
                        buf.set_string(x + text::width(&words) as u16 + 1, y, unit, help.fg(t(inks.quiet)));
                    }
                }
                "name" => {
                    let n = text::truncate(&name, w as usize, glyphs.ellipsis);
                    let x = b.x + b.width.saturating_sub(text::width(&n) as u16) / 2;
                    buf.set_string(x, y, n, help.fg(t(inks.quiet)));
                }
                "track" => {
                    let fill = value.map_or(0, at);
                    let track = look
                        .fill_ink("meter.base.rest.track")
                        .unwrap_or_else(|| look.color("muted"));
                    for k in 0..w {
                        let (glyph, c) = if k < fill {
                            (glyphs.heavy_rule, tone)
                        } else if look.depth() == Depth::None {
                            (glyphs.rule, track)
                        } else {
                            (glyphs.heavy_rule, track)
                        };
                        buf[(b.x + k, y)].set_symbol(glyph).set_fg(t(c)).set_bg(t(inks.ground));
                    }
                }
                "band" => {
                    for k in 0..w {
                        let v = lo + (k as f64 + 0.5) / w as f64 * (hi - lo);
                        let c =
                            threshold_color(&self.thresholds, v).map_or(inks.quiet, |c| token_or(look, c, inks.quiet));
                        buf[(b.x + k, y)]
                            .set_symbol(glyphs.rule)
                            .set_fg(t(c))
                            .set_bg(t(inks.ground));
                    }
                }
                "ends" => {
                    let (a, z) = (self.figure(lo), self.figure(hi));
                    buf.set_string(b.x, y, &a, help.fg(t(inks.quiet)));
                    let zw = text::width(&z) as u16;
                    buf.set_string(b.right().saturating_sub(zw), y, z, help.fg(t(inks.quiet)));
                }
                _ => {}
            }
        }
    }

    /// A heatmap: the series' names at the start, a row each, a cell per category in its level,
    /// the category axis under it, the scale under that.
    fn draw_heatmap(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let glyphs = look.glyphs();
        let help = inks.help(look);
        let levels = self.heat_levels(look);
        let n = self.x.len().max(1) as u16;
        let cw = (p.width / n).max(1);
        let drawn = if cw >= 3 { cw - 1 } else { cw };
        let level_of = |v: f64| {
            let f = ((v - g.lo) / (g.hi - g.lo)).clamp(0.0, 1.0);
            ((f * levels.len() as f64) as usize).min(levels.len() - 1)
        };
        for (r, s) in self.series.iter().enumerate().take(p.height as usize) {
            let y = p.y + r as u16;
            let l = text::truncate(&s.name, g.label_w as usize, glyphs.ellipsis);
            let lx = g.body.x + g.label_w - text::width(&l) as u16;
            buf.set_string(lx, y, l, help.fg(t(inks.quiet)));
            for i in 0..self.x.len() {
                let x = p.x + i as u16 * cw;
                if x + drawn > p.right() {
                    break;
                }
                match s.values.get(i).copied().flatten() {
                    Some(v) => {
                        let (glyph, c) = levels[level_of(v)];
                        for dx in 0..drawn {
                            buf[(x + dx, y)].set_symbol(glyph).set_fg(t(c)).set_bg(t(inks.ground));
                        }
                    }
                    None => {
                        buf.set_string(x, y, glyphs.missing, help.fg(t(inks.quiet)));
                    }
                }
            }
        }
        let used = Rect {
            width: (cw * n).min(p.width),
            ..p
        };
        category_axis(buf, look, inks, used, &self.x, &|i| p.x + i as u16 * cw + drawn / 2);
        if self.show_scale && g.legend.height > 0 {
            let y = g.legend.y;
            let (a, z) = (self.figure(g.lo), self.figure(g.hi));
            let mut x = g.body.x;
            buf.set_string(x, y, &a, help.fg(t(inks.quiet)));
            x += text::width(&a) as u16 + 1;
            for (glyph, c) in &levels {
                for _ in 0..2 {
                    buf[(x, y)].set_symbol(glyph).set_fg(t(*c)).set_bg(t(inks.ground));
                    x += 1;
                }
            }
            buf.set_string(x + 1, y, z, help.fg(t(inks.quiet)));
        }
    }

    /// A donut as a bar of its slices: the total over it, the slices in left eighths.
    fn draw_donut(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        if let Some(word) = self.total_word() {
            let v = self.firsts();
            let whole: f64 = (0..self.x.len())
                .filter(|i| self.shown(&self.x[*i]))
                .map(|i| v[i])
                .sum();
            let figure = self.with_unit(whole);
            let stat = TextRole::Statistic
                .style(look)
                .bg(t(inks.ground))
                .fg(t(look.color("foreground")));
            buf.set_string(g.body.x, g.body.y, &figure, stat);
            let x = g.body.x + text::width(&figure) as u16 + 1;
            buf.set_string(x, g.body.y, word, inks.help(look).fg(t(inks.quiet)));
        }
        let segs: Vec<Seg> = self
            .slices(p.width)
            .into_iter()
            .map(|(i, a, b)| (a, b, self.slice_color(look, i), i))
            .collect();
        let levels = &look.glyphs().bar_levels;
        for y in p.y..p.bottom() {
            bar_run(
                look,
                levels,
                p.width,
                &segs,
                inks.ground,
                &mut |c, glyph, fg, bg, rev| {
                    put_cell(&mut buf[(p.x + c, y)], glyph, t(fg), t(bg), rev);
                },
            );
        }
    }

    /// A funnel: a row a stage, its name, its bar centered, its figure and share.
    fn draw_funnel(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let glyphs = look.glyphs();
        let help = inks.help(look);
        let v = self.firsts();
        let rows = self.funnel_rows();
        let widest = rows.iter().map(|&i| v[i]).fold(0.0f64, f64::max).max(f64::EPSILON);
        let figures = self.funnel_figures();
        for (r, &i) in rows.iter().enumerate().take(p.height as usize) {
            let y = p.y + r as u16;
            let l = text::truncate(&self.x[i], g.label_w as usize, glyphs.ellipsis);
            buf.set_string(g.body.x, y, l, help.fg(t(inks.quiet)));
            let mut w = ((v[i] / widest).max(0.08) * p.width as f64).round().max(1.0) as u16;
            if (p.width - w.min(p.width)) % 2 == 1 {
                w += 1;
            }
            let w = w.min(p.width);
            let x0 = p.x + (p.width - w) / 2;
            let c = self.stage_color(look, i);
            for x in x0..x0 + w {
                buf[(x, y)]
                    .set_symbol(glyphs.bar_levels[7])
                    .set_fg(t(c))
                    .set_bg(t(inks.ground));
            }
            let f = &figures[i];
            let fx = g.body.right().saturating_sub(text::width(f) as u16);
            buf.set_string(fx, y, f, help.fg(t(look.color("foreground"))));
        }
    }
}

/// One reading of a [`BarGauge`]: its name and its figure (`None` where it is missing).
#[derive(Debug, Clone, PartialEq)]
pub struct GaugeBar {
    pub name: String,
    pub value: Option<f64>,
}

impl GaugeBar {
    pub fn new(name: impl Into<String>, value: Option<f64>) -> GaugeBar {
        GaugeBar {
            name: name.into(),
            value,
        }
    }
}

/// Readings as bars against one scale in the dashboard panel's frame (sokkel-ui's `BarGauge`), as
/// proposal c36 reads it: a row a reading, its name in `muted-foreground` (at most 96 px), its
/// track in the meter's track paint filled in left eighths in the color its thresholds give it, its figure at the
/// end in that color. The web's gradient fades into the track; a cell does not mix, so the bar is
/// flat.
#[derive(Debug, Clone)]
pub struct BarGauge<'a> {
    frame: DashboardPanel<'a>,
    bars: Vec<GaugeBar>,
    min: f64,
    max: f64,
    thresholds: Vec<Threshold>,
    color: String,
    unit: Option<String>,
    decimals: Option<usize>,
    format: Option<FigureFormat>,
}

impl<'a> BarGauge<'a> {
    pub fn new(frame: DashboardPanel<'a>, bars: impl IntoIterator<Item = GaugeBar>) -> BarGauge<'a> {
        BarGauge {
            frame,
            bars: bars.into_iter().collect(),
            min: 0.0,
            max: 100.0,
            thresholds: Vec::new(),
            color: SERIES_ORDER[0].to_string(),
            unit: None,
            decimals: None,
            format: None,
        }
    }

    /// The scale's ends; 0 and 100 by default.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    pub fn thresholds(mut self, scale: impl IntoIterator<Item = Threshold>) -> Self {
        self.thresholds = scale.into_iter().collect();
        self
    }

    /// The bars' color token without thresholds (`chart-2`).
    pub fn color(mut self, token: impl Into<String>) -> Self {
        self.color = token.into();
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The places each figure is written with; left out, none for a whole figure or one of 100
    /// or more, else one.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// The app's own writing of each figure, unit and all, in place of `decimals` and `unit`.
    pub fn format(mut self, format: FigureFormat) -> Self {
        self.format = Some(format);
        self
    }

    pub fn frame(&self) -> &DashboardPanel<'a> {
        &self.frame
    }

    /// The rows its panel takes at `width` columns: a row a reading.
    pub fn height(&self, width: u16) -> u16 {
        frame_rows(&self.frame, width) + self.bars.len() as u16
    }

    fn written(&self, v: Option<f64>, missing: &str) -> String {
        match (v, &self.format, &self.unit) {
            (Some(v), Some(f), _) => f.write(v),
            (Some(v), None, Some(u)) => format!("{}{u}", format_figure(v, self.decimals)),
            (Some(v), None, None) => format_figure(v, self.decimals),
            (None, _, _) => missing.to_string(),
        }
    }

    /// The reading under a pointer at `at` in a panel drawn at `area`.
    pub fn bar_at(&self, area: Rect, at: Position) -> Option<usize> {
        let body = self.frame.layout(area).body;
        if !body.contains(at) {
            return None;
        }
        let i = (at.y - body.y) as usize;
        (i < self.bars.len()).then_some(i)
    }

    /// What the status line says for a reading: its name and figure.
    pub fn say(&self, bar: usize) -> Option<String> {
        let b = self.bars.get(bar)?;
        let v = b.value?;
        Some(format!("{}  {}", b.name, self.written(Some(v), "")))
    }
}

impl Widget for &BarGauge<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self.frame).render(area, buf);
        if self.frame.read != PanelRead::Content {
            return;
        }
        let body = self.frame.layout(area).body;
        if body.width < 12 || body.bottom() > buf.area.bottom() || body.right() > buf.area.right() {
            return;
        }
        let look = self.frame.look;
        let t = |c: Rgba| look.terminal(c);
        let inks = Inks::of(&self.frame);
        let help = inks.help(look);
        let glyphs = look.glyphs();
        let names: Vec<String> = self.bars.iter().map(|b| b.name.clone()).collect();
        let name_w = ChartPanel::label_column(&names, body.width).min(cols(96.0));
        let figures: Vec<String> = self
            .bars
            .iter()
            .map(|b| self.written(b.value, glyphs.missing))
            .collect();
        // The figure's column: 5 at least (the web's min-w-10), right-aligned.
        let fig_w = figures.iter().map(|f| text::width(f)).max().unwrap_or(0).max(5) as u16;
        let track_x = body.x + name_w + 1;
        let track_w = body.width.saturating_sub(name_w + fig_w + 2);
        // The track in the meter's track paint: blocks, or its rule as the meter draws it where
        // the blocks would not stay dim (sixteen colors), show no color, or are no part of a cell.
        let track = look
            .fill_ink("meter.base.rest.track")
            .unwrap_or_else(|| look.color("muted"));
        let ruled = matches!(look.depth(), Depth::None | Depth::Ansi16) || look.charset() == Charset::Ascii;
        let under = if ruled { inks.ground } else { track };
        let fallback = token_or(look, &self.color, look.color("foreground"));
        for (k, b) in self.bars.iter().enumerate() {
            let y = body.y + k as u16;
            if y >= body.bottom() {
                break;
            }
            let tone = b
                .value
                .and_then(|v| threshold_color(&self.thresholds, v))
                .map_or(fallback, |c| token_or(look, c, fallback));
            let l = text::truncate(&b.name, name_w as usize, glyphs.ellipsis);
            buf.set_string(body.x, y, l, help.fg(t(inks.quiet)));
            for x in track_x..track_x + track_w {
                let cell = &mut buf[(x, y)];
                if ruled {
                    cell.set_symbol(glyphs.rule).set_fg(t(track));
                } else {
                    cell.set_symbol(glyphs.bar_levels[7])
                        .set_fg(t(track))
                        .set_bg(t(inks.ground));
                }
            }
            if let Some(v) = b.value {
                let f = ((v - self.min) / (self.max - self.min).max(f64::EPSILON)).clamp(0.0, 1.0);
                let end = (f * track_w as f64 * 8.0).round() as i32;
                bar_run(
                    look,
                    &glyphs.bar_levels,
                    track_w,
                    &[(0, end, tone, 0)],
                    under,
                    &mut |c, glyph, fg, bg, rev| {
                        put_cell(&mut buf[(track_x + c, y)], glyph, t(fg), t(bg), rev);
                    },
                );
            }
            // A missing reading's dash in the first step's color (noData), else the bars' color.
            let ink = if b.value.is_some() {
                tone
            } else {
                self.thresholds
                    .first()
                    .map_or(fallback, |t| token_or(look, &t.color, fallback))
            };
            let f = &figures[k];
            buf.set_string(
                body.right().saturating_sub(text::width(f) as u16),
                y,
                f,
                help.fg(t(ink)),
            );
        }
    }
}

/// One figure on a scale in the dashboard panel's frame (sokkel-design `parts/gauge-panel`,
/// sokkel-ui's `GaugePanel`), as its `cells` note reads it: no dial for any shape, in its place
/// down the body the figure in the statistic role in its step's color (the unit a column after
/// it), the label in `muted-foreground`, a blank row, the stat tile's meter (`rule-heavy` filled
/// to the figure in its step's color, the meter's track past it), the band (the steps' colors as a
/// row of `rule`, one band in the dial's color without thresholds) and the scale's ends. Where the
/// body is short the blank row goes first, then the label, the band and the ends. A missing
/// figure is the missing glyph in the first step's color over an empty track.
#[derive(Debug, Clone)]
pub struct GaugePanel<'a> {
    frame: DashboardPanel<'a>,
    value: Option<f64>,
    min: f64,
    max: f64,
    thresholds: Vec<Threshold>,
    color: String,
    unit: Option<String>,
    decimals: Option<usize>,
    format: Option<FigureFormat>,
    label: Option<String>,
}

impl<'a> GaugePanel<'a> {
    /// A gauge of `value` (`None` writes the dash over an empty track) in `frame`.
    pub fn new(frame: DashboardPanel<'a>, value: Option<f64>) -> GaugePanel<'a> {
        GaugePanel {
            frame,
            value,
            min: 0.0,
            max: 100.0,
            thresholds: Vec::new(),
            color: SERIES_ORDER[0].to_string(),
            unit: None,
            decimals: None,
            format: None,
            label: None,
        }
    }

    /// Where the scale starts and ends; 0 and 100 by default.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    pub fn thresholds(mut self, scale: impl IntoIterator<Item = Threshold>) -> Self {
        self.thresholds = scale.into_iter().collect();
        self
    }

    /// The figure's and the band's color token without thresholds (`chart-2`).
    pub fn color(mut self, token: impl Into<String>) -> Self {
        self.color = token.into();
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The places the figure is written with; left out, none for a whole figure or one of 100 or
    /// more, else one.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// The app's own writing of the figure, unit and all, in place of `decimals` and `unit`.
    pub fn format(mut self, format: FigureFormat) -> Self {
        self.format = Some(format);
        self
    }

    /// A word under the figure: what it measures or for whom.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    pub fn frame(&self) -> &DashboardPanel<'a> {
        &self.frame
    }

    fn range_held(&self) -> (f64, f64) {
        let (lo, hi) = (self.min, self.max);
        (lo, if hi <= lo { lo + 1.0 } else { hi })
    }

    /// A figure as written: by `format`, else with `decimals`.
    fn figure(&self, v: f64) -> String {
        match &self.format {
            Some(f) => f.write(v),
            None => format_figure(v, self.decimals),
        }
    }

    /// The figure with its unit, as the status line says it.
    fn with_unit(&self, v: f64) -> String {
        match (&self.format, &self.unit) {
            (None, Some(u)) => format!("{} {u}", self.figure(v)),
            _ => self.figure(v),
        }
    }

    fn rows(&self) -> Vec<&'static str> {
        let mut rows = vec!["figure", "label", "gap", "track", "band", "ends"];
        if self.label.as_deref().is_none_or(str::is_empty) {
            rows.retain(|r| *r != "label");
        }
        rows
    }

    /// The rows its panel takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        frame_rows(&self.frame, width) + self.rows().len() as u16
    }

    /// What the status line says for it (the tooltip, principle 23): the label, else the panel's
    /// title, and the figure.
    pub fn say(&self) -> String {
        let name = self.label.clone().unwrap_or_else(|| self.frame.title.clone());
        let figure = self
            .value
            .map_or(self.frame.look.glyphs().missing.to_string(), |v| self.with_unit(v));
        format!("{name}  {figure}")
    }

    /// The color the figure takes: its step's, else the panel's color; a missing figure the first
    /// step's.
    fn tone(&self, look: &Look) -> Rgba {
        let fallback = token_or(look, &self.color, look.color("foreground"));
        let step = match self.value {
            Some(v) => threshold_color(&self.thresholds, v),
            None => self.thresholds.first().map(|t| t.color.as_str()),
        };
        step.map_or(fallback, |c| token_or(look, c, fallback))
    }
}

impl Widget for &GaugePanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self.frame).render(area, buf);
        if self.frame.read != PanelRead::Content {
            return;
        }
        let b = self.frame.layout(area).body;
        if b.width < 4 || b.height == 0 || b.bottom() > buf.area.bottom() || b.right() > buf.area.right() {
            return;
        }
        let look = self.frame.look;
        let t = |c: Rgba| look.terminal(c);
        let inks = Inks::of(&self.frame);
        let help = inks.help(look);
        let glyphs = look.glyphs();
        let (lo, hi) = self.range_held();
        let tone = self.tone(look);
        let band_color = token_or(look, &self.color, inks.quiet);
        let mut rows = self.rows();
        for drop in ["gap", "label", "band", "ends"] {
            if rows.len() as u16 > b.height {
                rows.retain(|r| *r != drop);
            }
        }
        let top = b.y + b.height.saturating_sub(rows.len() as u16) / 2;
        let w = b.width;
        let at = |v: f64| (((v - lo) / (hi - lo)).clamp(0.0, 1.0) * w as f64).round() as u16;
        for (y, row) in (top..).zip(rows) {
            match row {
                "figure" => {
                    let words = self.value.map_or(glyphs.missing.to_string(), |v| self.figure(v));
                    let unit = match (&self.format, &self.unit, self.value) {
                        (None, Some(u), Some(_)) => u.clone(),
                        _ => String::new(),
                    };
                    let width = text::width(&words) + if unit.is_empty() { 0 } else { text::width(&unit) + 1 };
                    let x = b.x + b.width.saturating_sub(width as u16) / 2;
                    let stat = TextRole::Statistic.style(look).bg(t(inks.ground)).fg(t(tone));
                    buf.set_string(x, y, &words, stat);
                    if !unit.is_empty() {
                        buf.set_string(x + text::width(&words) as u16 + 1, y, unit, help.fg(t(inks.quiet)));
                    }
                }
                "label" => {
                    let label = self.label.as_deref().unwrap_or("");
                    let n = text::truncate(label, w as usize, glyphs.ellipsis);
                    let x = b.x + b.width.saturating_sub(text::width(&n) as u16) / 2;
                    let ink = look.paint("gauge-panel.base.rest.label", "ink").unwrap_or(inks.quiet);
                    buf.set_string(x, y, n, help.fg(t(ink)));
                }
                "track" => {
                    let fill = self.value.map_or(0, at);
                    let track = look
                        .fill_ink("meter.base.rest.track")
                        .unwrap_or_else(|| look.color("muted"));
                    for k in 0..w {
                        let (glyph, c) = if k < fill {
                            (glyphs.heavy_rule, tone)
                        } else if look.depth() == Depth::None {
                            (glyphs.rule, track)
                        } else {
                            (glyphs.heavy_rule, track)
                        };
                        buf[(b.x + k, y)].set_symbol(glyph).set_fg(t(c)).set_bg(t(inks.ground));
                    }
                }
                "band" => {
                    for k in 0..w {
                        let v = lo + (k as f64 + 0.5) / w as f64 * (hi - lo);
                        let c =
                            threshold_color(&self.thresholds, v).map_or(band_color, |c| token_or(look, c, inks.quiet));
                        buf[(b.x + k, y)]
                            .set_symbol(glyphs.rule)
                            .set_fg(t(c))
                            .set_bg(t(inks.ground));
                    }
                }
                "ends" => {
                    let (a, z) = (self.figure(lo), self.figure(hi));
                    buf.set_string(b.x, y, &a, help.fg(t(inks.quiet)));
                    let zw = text::width(&z) as u16;
                    buf.set_string(b.right().saturating_sub(zw), y, z, help.fg(t(inks.quiet)));
                }
                _ => {}
            }
        }
    }
}

/// Where a heatmap panel draws the first of its rows (`firstRow`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FirstRow {
    /// At the bottom, as on a value axis.
    #[default]
    Bottom,
    /// At the top, as in a table.
    Top,
}

/// Figures by two categories in the dashboard panel's frame (sokkel-design `parts/heatmap-panel`,
/// sokkel-ui's `HeatmapPanel`): the chart's heatmap kind ([`ChartKind::Heatmap`], as its `cells`
/// note reads it) with the panel's own defaults: the first of `y` at the bottom, the scale shown,
/// in `warning`, from 0 to the largest figure, each figure written with `formatValue`'s places.
#[derive(Debug, Clone)]
pub struct HeatmapPanel<'a> {
    chart: ChartPanel<'a>,
    y: Vec<String>,
    figures: Vec<Vec<Option<f64>>>,
    first_row: FirstRow,
}

impl<'a> HeatmapPanel<'a> {
    /// The figures `cells`, each `(x index, y index, figure)`, over the categories `x` along and
    /// `y` down; several for one pair are summed.
    pub fn new(
        frame: DashboardPanel<'a>,
        x: impl IntoIterator<Item = impl Into<String>>,
        y: impl IntoIterator<Item = impl Into<String>>,
        cells: impl IntoIterator<Item = (usize, usize, f64)>,
    ) -> HeatmapPanel<'a> {
        let x: Vec<String> = x.into_iter().map(Into::into).collect();
        let y: Vec<String> = y.into_iter().map(Into::into).collect();
        let mut figures = vec![vec![None; x.len()]; y.len()];
        for (i, j, v) in cells {
            if let Some(cell) = figures.get_mut(j).and_then(|r| r.get_mut(i)) {
                *cell = Some(cell.unwrap_or(0.0) + v);
            }
        }
        let mut chart = ChartPanel::new(frame, ChartKind::Heatmap, x)
            .show_scale(true)
            .scale(["warning"])
            .range(Some(0.0), None);
        chart.auto_decimals = true;
        let mut panel = HeatmapPanel {
            chart,
            y,
            figures,
            first_row: FirstRow::Bottom,
        };
        panel.relay();
        panel
    }

    /// The chart's series in the order drawn: the first of `y` at the bottom, or at the top.
    fn relay(&mut self) {
        let mut rows: Vec<Series> = self
            .y
            .iter()
            .zip(&self.figures)
            .map(|(name, values)| Series {
                name: name.clone(),
                values: values.clone(),
                color: None,
                dashed: false,
            })
            .collect();
        if self.first_row == FirstRow::Bottom {
            rows.reverse();
        }
        self.chart.series = rows;
    }

    pub fn first_row(mut self, first: FirstRow) -> Self {
        self.first_row = first;
        self.relay();
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.chart = self.chart.unit(unit);
        self
    }

    /// The places each figure is written with; left out, `formatValue`'s own.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.chart = self.chart.decimals(decimals);
        self
    }

    /// The app's own writing of each figure, unit and all.
    pub fn format(mut self, format: FigureFormat) -> Self {
        self.chart = self.chart.format(format);
        self
    }

    /// The scale's color token, or several stepped through; `warning` by default.
    pub fn scale(mut self, tokens: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.chart = self.chart.scale(tokens);
        self
    }

    /// The scale's row under the axis; shown by default.
    pub fn show_scale(mut self, on: bool) -> Self {
        self.chart = self.chart.show_scale(on);
        self
    }

    /// The chart it draws, for what the chart's heatmap kind answers.
    pub fn chart(&self) -> &ChartPanel<'a> {
        &self.chart
    }

    pub fn frame(&self) -> &DashboardPanel<'a> {
        self.chart.frame()
    }

    /// The rows its panel takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        self.chart.height(width)
    }

    /// The cell under a pointer: its index along `x` and its index in `y`.
    pub fn cell_at(&self, area: Rect, at: Position) -> Option<(usize, usize)> {
        let (i, row) = self.chart.cell_at(area, at)?;
        if row >= self.y.len() {
            return None;
        }
        let j = match self.first_row {
            FirstRow::Top => row,
            FirstRow::Bottom => self.y.len() - 1 - row,
        };
        Some((i, j))
    }

    /// What the status line says for a cell, by its indices along `x` and in `y`: the category
    /// and the row, then the figure (`08, Mon  12`).
    pub fn say_cell(&self, x: usize, y: usize) -> Option<String> {
        let row = match self.first_row {
            FirstRow::Top => y,
            FirstRow::Bottom => self.y.len().checked_sub(1 + y)?,
        };
        self.chart.say_cell(x, row)
    }
}

impl Widget for &HeatmapPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self.chart).render(area, buf);
    }
}
