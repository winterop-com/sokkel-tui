//! The chart's kinds that read a spread or a point: a scatter and a box plot (proposal c98) and a
//! bullet (proposal c99). A histogram is drawn as bars ([`ChartPanel::binned`] in the parent).

use super::{
    ChartPanel, Dots, Entry, Geo, Inks, Seg, bar_run, category_axis, nice_ceil, put_cell, row_of, series_color,
    token_or, value_axis,
};
use crate::look::{Look, Rgba};
use crate::text;
use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::style::Style;

/// The spread of some figures as a box plot draws it (sokkel-ui's `spreadOf`): the quartiles and
/// the median, the whiskers' ends within one and a half box heights of the box, and the figures
/// beyond them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Spread {
    pub low: f64,
    pub lower: f64,
    pub median: f64,
    pub upper: f64,
    pub high: f64,
    pub outliers: Vec<f64>,
    pub count: usize,
}

fn quantile(sorted: &[f64], at: f64) -> f64 {
    let i = (sorted.len() - 1) as f64 * at;
    let (lo, hi) = (i.floor() as usize, i.ceil() as usize);
    sorted[lo] + (sorted[hi] - sorted[lo]) * (i - lo as f64)
}

fn spread_of(values: &[f64]) -> Option<Spread> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let (lower, median, upper) = (quantile(&sorted, 0.25), quantile(&sorted, 0.5), quantile(&sorted, 0.75));
    let reach = (upper - lower) * 1.5;
    let inside = |v: &&f64| **v >= lower - reach && **v <= upper + reach;
    let within: Vec<f64> = sorted.iter().filter(inside).copied().collect();
    Some(Spread {
        low: within.first().copied().unwrap_or(lower),
        lower,
        median,
        upper,
        high: within.last().copied().unwrap_or(upper),
        outliers: sorted.iter().filter(|v| !inside(v)).copied().collect(),
        count: sorted.len(),
    })
}

impl ChartPanel<'_> {
    // A scatter.

    /// The groups shown, with their places in the theme's order.
    fn groups(&self) -> impl Iterator<Item = (usize, &super::Points)> {
        self.points.iter().enumerate().filter(|(_, p)| self.shown(&p.name))
    }

    /// A scatter's x and y ends: from zero unless `fit`, else the points' own.
    pub(super) fn scatter_bounds(&self) -> ((f64, f64), (f64, f64)) {
        let ends = |pick: &dyn Fn(&(f64, f64)) -> f64| {
            let (lo, hi) = self
                .groups()
                .flat_map(|(_, p)| p.at.iter().map(pick))
                .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
            let (lo, hi) = if lo > hi { (0.0, 1.0) } else { (lo, hi) };
            let (lo, hi) = if self.fit { (lo, hi) } else { (lo.min(0.0), hi.max(0.0)) };
            (lo, if hi <= lo { lo + 1.0 } else { hi })
        };
        let y = ends(&|p| p.1);
        let y = self.held_ends((self.min.unwrap_or(y.0), self.max.unwrap_or(y.1)));
        (ends(&|p| p.0), y)
    }

    /// Each shown point's dot, across and down, with its place among all the points.
    fn point_dots(&self, dots: &Dots) -> Vec<(usize, usize, usize, Rgba, usize)> {
        let look = self.frame.look;
        let ((xlo, xhi), (ylo, yhi)) = self.scatter_bounds();
        let mut out = Vec::new();
        let mut i = 0;
        for (k, p) in self.points.iter().enumerate() {
            let shown = self.shown(&p.name);
            let color = series_color(look, p.color.as_deref(), k);
            for &(x, y) in &p.at {
                if shown {
                    let px = dots.x_at((x - xlo) / (xhi - xlo).max(f64::EPSILON));
                    out.push((i, px, dots.y_of(ylo, yhi, y), color, k));
                }
                i += 1;
            }
        }
        out
    }

    /// The point under the pointer: the last drawn whose cell it is in.
    pub(super) fn point_at(&self, g: Geo, at: Position) -> Option<usize> {
        if !g.plot.contains(at) {
            return None;
        }
        let dots = Dots::new(self.frame.look, g.plot);
        let (cw, ch) = if dots.unicode { (2, 4) } else { (1, 1) };
        self.point_dots(&dots)
            .into_iter()
            .filter(|(_, x, y, _, _)| {
                g.plot.x as usize + x / cw == at.x as usize && g.plot.y as usize + y / ch == at.y as usize
            })
            .map(|(i, ..)| i)
            .next_back()
    }

    /// What the status line says for a point, by its place among all of them: its group, then its
    /// x and its y by their axes' names.
    pub(super) fn say_point(&self, i: usize) -> Option<String> {
        let mut k = i;
        for p in &self.points {
            if k < p.at.len() {
                let (x, y) = p.at[k];
                let x_name = self.axis_names.0.as_deref().unwrap_or("x");
                let y_name = self.axis_names.1.as_deref().unwrap_or("y");
                return Some(format!(
                    "{}  {x_name} {}, {y_name} {}",
                    p.name,
                    self.figure(x),
                    self.with_unit(y)
                ));
            }
            k -= p.at.len();
        }
        None
    }

    /// A scatter: the y figures down the start, the grid across and down, the points, the x
    /// figures under the plot and the axes' names.
    pub(super) fn draw_scatter(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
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
        let ((xlo, xhi), _) = self.scatter_bounds();
        let col_of = |v: f64| {
            let f = ((v - xlo) / (xhi - xlo).max(f64::EPSILON)).clamp(0.0, 1.0);
            p.x + (f * p.width.saturating_sub(1) as f64).round() as u16
        };
        let dot = look.glyphs().dot;
        // The grid at the foot, and down at the x axis' middle and end.
        for x in p.x..p.right() {
            buf[(x, p.bottom() - 1)].set_symbol(dot).set_fg(t(inks.grid));
        }
        for v in [(xlo + xhi) / 2.0, xhi] {
            let x = col_of(v);
            for y in p.y..p.bottom() {
                buf[(x, y)].set_symbol(dot).set_fg(t(inks.grid));
            }
        }
        let mut dots = Dots::new(look, p);
        for (_, x, y, color, _) in self.point_dots(&dots) {
            dots.point(x, y, color);
        }
        dots.draw(buf, look, inks.ground);
        let along = Geo { lo: xlo, hi: xhi, ..g };
        self.figures_under(buf, look, inks, along, p.bottom(), 0.0, &col_of);
        let help = inks.help(look).fg(t(inks.quiet));
        if let Some(y_name) = &self.axis_names.1 {
            let l = text::truncate(y_name, g.body.width as usize, look.glyphs().ellipsis);
            buf.set_string(g.body.x, g.body.y, l, help);
        }
        if let Some(x_name) = &self.axis_names.0 {
            let l = text::truncate(x_name, p.width as usize, look.glyphs().ellipsis);
            let w = text::width(&l) as u16;
            buf.set_string(p.x + (p.width.saturating_sub(w)) / 2, p.bottom() + 1, l, help);
        }
    }

    // A box plot.

    fn spreads(&self) -> Vec<Option<Spread>> {
        (0..self.x.len())
            .map(|i| self.samples.get(i).and_then(|s| spread_of(s)))
            .collect()
    }

    /// A box plot's value axis fits its figures, outliers too (the web's `scale`).
    pub(super) fn box_bounds(&self) -> (f64, f64) {
        let (lo, hi) = self
            .spreads()
            .iter()
            .flatten()
            .flat_map(|s| [s.low, s.high].into_iter().chain(s.outliers.iter().copied()))
            .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let (lo, hi) = if lo > hi { (0.0, 1.0) } else { (lo, hi) };
        let lo = self.min.unwrap_or(lo);
        let hi = self.max.unwrap_or(hi);
        self.held_ends((lo, if hi <= lo { lo + 1.0 } else { hi }))
    }

    /// The boxes' color: the first series' token, else the theme's first.
    fn box_color(&self, look: &Look) -> Rgba {
        token_or(look, self.first_token(), look.color("foreground"))
    }

    /// What the status line says for a category's box: its spread from the top, as the web's
    /// tooltip lists it.
    pub(super) fn say_box(&self, i: usize) -> Option<String> {
        let x = self.x.get(i)?;
        let s = self.spreads().get(i).cloned().flatten()?;
        let w = &self.words;
        Some(format!(
            "{x}  {} {}, {} {}, {} {}, {} {}, {} {}, {} {}",
            w.high,
            self.with_unit(s.high),
            w.upper,
            self.with_unit(s.upper),
            w.median,
            self.with_unit(s.median),
            w.lower,
            self.with_unit(s.lower),
            w.low,
            self.with_unit(s.low),
            w.count,
            s.count
        ))
    }

    /// A box plot: up, a box a category's band at most 5 columns wide (the web's 40 px), its
    /// cells between the quartiles' rows in the lightest shade (the web's 22 percent fill), the
    /// median a heavy rule across it, the whisker down its middle to a cap at each end, outliers
    /// hollow dots; along, the same on a row a category.
    pub(super) fn draw_box(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let glyphs = look.glyphs();
        let lines = look.box_glyphs("radius-surface");
        let heavy = if look.charset() == crate::glyphs::Charset::Unicode {
            &glyphs.box_heavy
        } else {
            &glyphs.box_ascii
        };
        let color = self.box_color(look);
        let ink = Style::new().fg(t(color)).bg(t(inks.ground));
        // The lightest shade; in ASCII the next, as the lightest (`.`) is the grid's dot there.
        let fill = if look.charset() == crate::glyphs::Charset::Unicode {
            glyphs.shades[0]
        } else {
            glyphs.shades[1]
        };
        let spreads = self.spreads();
        if self.sideways() {
            let help = inks.help(look);
            let col_of = |v: f64| {
                let f = ((v - g.lo) / (g.hi - g.lo).max(f64::EPSILON)).clamp(0.0, 1.0);
                p.x + (f * p.width.saturating_sub(1) as f64).round() as u16
            };
            for y in p.y..p.bottom() {
                buf[(p.x - 1, y)].set_symbol(lines.down).set_fg(t(inks.border));
            }
            for (i, (y, _)) in self.rows_of(p).into_iter().enumerate() {
                if y >= p.bottom() {
                    break;
                }
                let l = text::truncate(&self.x[i], g.label_w as usize, glyphs.ellipsis);
                let lx = g.body.x + g.label_w - text::width(&l) as u16;
                buf.set_string(lx, y, l, help.fg(t(inks.quiet)));
                let Some(s) = &spreads[i] else { continue };
                let (lo, hi) = (col_of(s.low), col_of(s.high));
                for x in lo..=hi {
                    buf.set_string(x, y, lines.across, ink);
                }
                buf.set_string(lo, y, lines.tee_start, ink);
                buf.set_string(hi, y, lines.tee_end, ink);
                for x in col_of(s.lower)..=col_of(s.upper) {
                    buf.set_string(x, y, fill, ink);
                }
                buf.set_string(col_of(s.median), y, heavy.down, ink);
                for o in &s.outliers {
                    buf.set_string(col_of(*o), y, glyphs.dot_hollow, ink);
                }
            }
            self.figures_under(buf, look, inks, g, p.bottom(), self.least(), &col_of);
            return;
        }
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
        let bands = self.category_bands(p.x, p.width, self.x.len());
        let row = |v: f64| row_of(p, g.lo, g.hi, v);
        for (i, &(a, w)) in bands.iter().enumerate() {
            let Some(s) = &spreads[i] else { continue };
            let bw = if w >= 3 { (w - (w / 5).max(1)).min(5) } else { w.max(1) };
            let x0 = a + w.saturating_sub(bw) / 2;
            let mid = x0 + bw / 2;
            let (top, foot) = (row(s.high), row(s.low));
            for y in top..=foot {
                buf.set_string(mid, y, lines.down, ink);
            }
            for x in x0..x0 + bw {
                buf.set_string(x, top, lines.across, ink);
                buf.set_string(x, foot, lines.across, ink);
            }
            buf.set_string(mid, top, lines.tee_top, ink);
            buf.set_string(mid, foot, lines.tee_bottom, ink);
            for y in row(s.upper)..=row(s.lower) {
                for x in x0..x0 + bw {
                    buf.set_string(x, y, fill, ink);
                }
            }
            for x in x0..x0 + bw {
                buf.set_string(x, row(s.median), glyphs.heavy_rule, ink);
            }
            for o in &s.outliers {
                buf.set_string(mid, row(*o), glyphs.dot_hollow, ink);
            }
        }
        category_axis(buf, look, inks, p, &self.x, &|i| bands[i].0 + bands[i].1 / 2);
    }

    // A bullet.

    /// A bullet's scale: from `min` (zero) to `max`, else a round figure over every figure, target
    /// and step (sokkel-ui's `niceCeil`).
    pub(super) fn bullet_bounds(&self) -> (f64, f64) {
        let largest = self
            .series
            .iter()
            .take(2)
            .flat_map(|s| s.values.iter().flatten().copied())
            .chain(self.thresholds.iter().filter_map(|t| t.value))
            .fold(0.0f64, f64::max);
        let lo = self.min.unwrap_or(0.0);
        let hi = self.max.unwrap_or(nice_ceil(largest));
        self.held_ends((lo, if hi <= lo { lo + 1.0 } else { hi }))
    }

    /// The bands: each one's end, its shade (darkest first) and its ink, whether it is shown.
    fn bullet_bands(&self, look: &Look) -> Vec<(f64, &'static str, Rgba, bool)> {
        let (_, hi) = self.bullet_bounds();
        let steps: Vec<super::Threshold> = if self.thresholds.is_empty() {
            vec![super::Threshold::new(None, "muted-foreground")]
        } else {
            self.thresholds.clone()
        };
        let n = steps.len();
        let quiet = look.color("muted-foreground");
        (0..n)
            .map(|i| {
                let end = steps.get(i + 1).and_then(|s| s.value).map_or(hi, |v| v.min(hi));
                let shade = look.glyphs().shades[(n - 1 - i).min(2)];
                let shown = steps[i].label.as_ref().is_none_or(|l| self.shown(l));
                (end, shade, token_or(look, &steps[i].color, quiet), shown)
            })
            .collect()
    }

    fn bullet_tone(&self, look: &Look) -> Rgba {
        series_color(look, self.series.first().and_then(|s| s.color.as_deref()), 0)
    }

    /// The legend: the figure, the target where a second series gives one, each labeled band.
    pub(super) fn bullet_entries(&self, look: &Look) -> Vec<Entry> {
        let mut out = Vec::new();
        let entry = |name: &str, color: Rgba, glyph: Option<&'static str>| Entry {
            name: name.to_string(),
            color,
            shown: self.shown(name),
            figure: None,
            shade: None,
            glyph,
        };
        if let Some(s) = self.series.first() {
            out.push(entry(&s.name, self.bullet_tone(look), None));
        }
        if self.series.len() > 1 {
            out.push(entry(&self.words.target, look.color("foreground"), None));
        }
        for (step, (_, shade, ink, _)) in self.thresholds.iter().zip(self.bullet_bands(look)) {
            if let Some(l) = &step.label {
                out.push(entry(l, ink, Some(shade)));
            }
        }
        out
    }

    /// What the status line says for a category: its figure and its target.
    pub(super) fn say_bullet(&self, i: usize) -> Option<String> {
        let x = self.x.get(i)?;
        let s = self.series.first()?;
        let mut words = vec![];
        if let Some(v) = s.values.get(i).copied().flatten() {
            words.push(format!("{} {}", s.name, self.with_unit(v)));
        }
        if let Some(v) = self.series.get(1).and_then(|t| t.values.get(i).copied().flatten()) {
            words.push(format!("{} {}", self.words.target, self.with_unit(v)));
        }
        Some(format!("{x}  {}", words.join(", ")))
    }

    /// A bullet: along, a row a category of its bands in shades from the scale's start, the last
    /// drawn first so each runs to its end, the figure a bar of left eighths over them and the
    /// target a heavy tick in foreground; up, a strip a category at most 5 columns (44 px), the
    /// bar 2 columns (16 px) in its middle and the target a heavy rule across the strip.
    pub(super) fn draw_bullet(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let glyphs = look.glyphs();
        let lines = look.box_glyphs("radius-surface");
        let heavy = if look.charset() == crate::glyphs::Charset::Unicode {
            &glyphs.box_heavy
        } else {
            &glyphs.box_ascii
        };
        let bands = self.bullet_bands(look);
        let tone = self.bullet_tone(look);
        let figures = self.series.first().filter(|s| self.shown(&s.name));
        let targets = self.series.get(1).filter(|_| self.shown(&self.words.target));
        let target_ink = Style::new().fg(t(look.color("foreground"))).bg(t(inks.ground));
        let sideways = self.sideways();
        let cells = if sideways { p.width } else { p.height };
        let e = |v: f64| {
            (((v - g.lo) / (g.hi - g.lo).max(f64::EPSILON)).clamp(0.0, 1.0) * cells as f64 * 8.0).round() as i32
        };
        // A band's cells from the run's start: whole cells, a half and more taking the cell.
        let band_cells = |end: f64| ((e(end) as f64) / 8.0).round() as u16;
        if sideways {
            let help = inks.help(look);
            let col_of = |v: f64| {
                let f = ((v - g.lo) / (g.hi - g.lo).max(f64::EPSILON)).clamp(0.0, 1.0);
                p.x + (f * p.width.saturating_sub(1) as f64).round() as u16
            };
            for y in p.y..p.bottom() {
                buf[(p.x - 1, y)].set_symbol(lines.down).set_fg(t(inks.border));
            }
            for (i, (y, _)) in self.rows_of(p).into_iter().enumerate() {
                if y >= p.bottom() {
                    break;
                }
                let l = text::truncate(&self.x[i], g.label_w as usize, glyphs.ellipsis);
                let lx = g.body.x + g.label_w - text::width(&l) as u16;
                buf.set_string(lx, y, l, help.fg(t(inks.quiet)));
                for &(end, shade, ink, _) in bands.iter().rev().filter(|b| b.3) {
                    for x in p.x..p.x + band_cells(end).min(p.width) {
                        buf.set_string(x, y, shade, Style::new().fg(t(ink)).bg(t(inks.ground)));
                    }
                }
                if let Some(v) = figures.and_then(|s| s.values.get(i).copied().flatten()) {
                    let segs: Vec<Seg> = vec![(0, e(v), tone, 0)];
                    bar_run(
                        look,
                        &glyphs.bar_levels,
                        p.width,
                        &segs,
                        inks.ground,
                        &mut |c, gl, fg, bg, rev| {
                            put_cell(&mut buf[(p.x + c, y)], gl, t(fg), t(bg), rev);
                        },
                    );
                }
                if let Some(v) = targets.and_then(|s| s.values.get(i).copied().flatten()) {
                    buf.set_string(col_of(v), y, heavy.down, target_ink);
                }
            }
            self.figures_under(buf, look, inks, g, p.bottom(), self.least(), &col_of);
            return;
        }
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
        let places = self.category_bands(p.x, p.width, self.x.len());
        for (i, &(a, w)) in places.iter().enumerate() {
            let sw = if w >= 3 { (w - (w / 5).max(1)).min(5) } else { w.max(1) };
            let x0 = a + w.saturating_sub(sw) / 2;
            for &(end, shade, ink, _) in bands.iter().rev().filter(|b| b.3) {
                for r in 0..band_cells(end).min(p.height) {
                    for x in x0..x0 + sw {
                        buf.set_string(x, p.bottom() - 1 - r, shade, Style::new().fg(t(ink)).bg(t(inks.ground)));
                    }
                }
            }
            // The bar a column of band in from each side, as the web's 16 px in its 44 px strip.
            let bw = if sw >= 3 { sw - 2 } else { 1 };
            let bx = x0 + (sw - bw) / 2;
            if let Some(v) = figures.and_then(|s| s.values.get(i).copied().flatten()) {
                let segs: Vec<Seg> = vec![(0, e(v), tone, 0)];
                for x in bx..bx + bw {
                    bar_run(
                        look,
                        &glyphs.spark,
                        p.height,
                        &segs,
                        inks.ground,
                        &mut |c, gl, fg, bg, rev| {
                            put_cell(&mut buf[(x, p.bottom() - 1 - c)], gl, t(fg), t(bg), rev);
                        },
                    );
                }
            }
            if let Some(v) = targets.and_then(|s| s.values.get(i).copied().flatten()) {
                let y = row_of(p, g.lo, g.hi, v);
                for x in x0..x0 + sw {
                    buf.set_string(x, y, glyphs.heavy_rule, target_ink);
                }
            }
        }
        category_axis(buf, look, inks, p, &self.x, &|i| places[i].0 + places[i].1 / 2);
    }
}
