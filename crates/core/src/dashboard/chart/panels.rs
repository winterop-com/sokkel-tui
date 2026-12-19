//! The chart's kinds that read more than one value axis (proposal c101): a two-axis chart, linked
//! panels and a candlestick with its volume.

use super::bands::along;
use super::{
    Candle, ChartKind, ChartLayer, ChartPanel, Dots, Entry, Geo, Inks, LinkedPanel, Seg, bar_run, category_axis, held,
    middle, put_cell, row_of, series_color, token_or, value_axis,
};
use crate::dashboard::{ChartMark, Series};
use crate::look::{Look, Rgba};
use crate::text;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// The mean of each figure and the `span - 1` before it, none until `span` have come or where one
/// of them is missing (sokkel-ui's `movingAverage`).
fn moving_average(values: &[Option<f64>], span: usize) -> Vec<Option<f64>> {
    let span = span.max(1);
    (0..values.len())
        .map(|i| {
            if i + 1 < span {
                return None;
            }
            let window = &values[i + 1 - span..=i];
            let sum = window.iter().copied().sum::<Option<f64>>()?;
            Some(sum / span as f64)
        })
        .collect()
}

/// Bounds from zero over some figures, as a value axis that does not fit starts.
fn from_zero(figures: impl Iterator<Item = f64>) -> (f64, f64) {
    let (lo, hi) = figures.fold((0.0f64, 0.0f64), |(a, b), v| (a.min(v), b.max(v)));
    (lo, if hi <= lo { lo + 1.0 } else { hi })
}

impl ChartPanel<'_> {
    /// Where the kinds of this module and of the bands put their plot; none for the others.
    pub(super) fn panel_geo(&self, body: Rect, legend_h: u16) -> Option<Geo> {
        let legend_at = |rows: u16| {
            Rect::new(
                body.x,
                body.y + rows,
                body.width,
                legend_h.min(body.height.saturating_sub(rows)),
            )
        };
        // The zoom's slider takes a row under the category axis, over the legend.
        let zr = u16::from(self.slider.is_some());
        let h = body.height.saturating_sub(legend_h + 2 + zr);
        let widest = |ends: (f64, f64), least: f64| {
            [ends.1, middle(ends, least).unwrap_or(ends.0), ends.0]
                .map(|v| text::width(&self.figure(v)))
                .into_iter()
                .max()
                .unwrap_or(0) as u16
        };
        let (lo, hi) = match self.kind {
            ChartKind::Range | ChartKind::Fan | ChartKind::Dual | ChartKind::Candlestick => self.bounds(),
            ChartKind::Stream | ChartKind::Linked => (0.0, 1.0),
            _ => return None,
        };
        let (label_w, end_w) = match self.kind {
            ChartKind::Stream => {
                let plot = Rect::new(body.x, body.y, body.width, h);
                return Some(Geo {
                    body,
                    plot,
                    lo,
                    hi,
                    label_w: 0,
                    legend: legend_at(h + 2),
                });
            }
            ChartKind::Linked => (
                self.linked_panels()
                    .iter()
                    .map(|(_, s, _)| widest(self.panel_bounds(s), self.least()))
                    .max()
                    .unwrap_or(1),
                0,
            ),
            ChartKind::Dual if self.two_axes() => (
                widest((lo, hi), self.least()),
                widest(self.side_bounds(true), self.right_least()) + 1,
            ),
            ChartKind::Candlestick if self.has_volume() => (
                widest((lo, hi), self.least()).max(widest(self.volume_bounds(), self.least())),
                0,
            ),
            _ => (widest((lo, hi), self.least()), 0),
        };
        let plot = Rect::new(
            body.x + label_w + 1,
            body.y,
            body.width.saturating_sub(label_w + 1 + end_w),
            h,
        );
        Some(Geo {
            body,
            plot,
            lo,
            hi,
            label_w,
            legend: legend_at(h + 2 + zr),
        })
    }

    // A two-axis chart.

    /// How a series is drawn: as `layers` names it, else the first as bars on the start's axis
    /// and the rest as a line on the end's.
    fn layer_of(&self, k: usize) -> ChartLayer {
        let name = &self.series[k].name;
        self.layers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, l)| *l)
            .unwrap_or(ChartLayer {
                mark: if k == 0 { ChartMark::Bar } else { ChartMark::Line },
                right: k != 0,
            })
    }

    /// Whether a two-axis chart's or a linked chart's series is drawn in blocks (bars, an area).
    pub(super) fn blocks(&self, k: usize) -> bool {
        match self.kind {
            ChartKind::Dual => self.layer_of(k).mark == ChartMark::Bar,
            ChartKind::Linked => {
                let name = &self.series[k].name;
                let style = self.panels.iter().find(|(n, _)| n == name).map(|(_, p)| *p);
                style.unwrap_or_default().mark != ChartMark::Line
            }
            _ => false,
        }
    }

    fn two_axes(&self) -> bool {
        (0..self.series.len()).any(|k| self.layer_of(k).right)
    }

    /// Whether a series reads the end's axis.
    fn on_right(&self, k: usize) -> bool {
        self.two_axes() && self.layer_of(k).right
    }

    /// The ends of one side's value axis, from zero over its shown series.
    pub(super) fn side_bounds(&self, right: bool) -> (f64, f64) {
        let (lo, hi) = from_zero(
            self.series
                .iter()
                .enumerate()
                .filter(|(k, s)| self.on_right(*k) == right && self.shown(&s.name))
                .flat_map(|(_, s)| s.values.iter().flatten().copied()),
        );
        if right {
            held((lo, hi), self.right_least(), (false, false))
        } else {
            self.held_ends((self.min.unwrap_or(lo), self.max.unwrap_or(hi)))
        }
    }

    /// A figure with its side's unit.
    fn side_figure(&self, k: usize, v: f64) -> String {
        if self.on_right(k) {
            match &self.right_unit {
                Some(u) => format!("{} {u}", self.figure(v)),
                None => self.figure(v),
            }
        } else {
            self.with_unit(v)
        }
    }

    /// What the status line says for a category of a two-axis chart: each shown series' figure
    /// with its side's unit.
    pub(super) fn say_dual(&self, i: usize) -> Option<String> {
        let x = self.x.get(i)?;
        let rows: Vec<String> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| self.shown(&s.name))
            .filter_map(|(k, s)| {
                Some(format!(
                    "{} {}",
                    s.name,
                    self.side_figure(k, s.values.get(i).copied().flatten()?)
                ))
            })
            .collect();
        Some(format!("{x}  {}", rows.join(", ")))
    }

    /// The dot across at a column's middle.
    fn dot_x(dots: &Dots, plot: Rect, x: u16) -> usize {
        let c = x.saturating_sub(plot.x) as usize;
        if dots.unicode { 2 * c + 1 } else { c }
    }

    /// A two-axis chart: the start's figures and grid, the end's figures without a grid (the web
    /// keeps the start's), the bars side by side in their band, the lines through the bands'
    /// middles in braille, a dashed series dashed, the category axis.
    pub(super) fn draw_dual(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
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
        let right = self.side_bounds(true);
        if self.two_axes() {
            let help = inks.help(look).fg(t(inks.quiet));
            let at = [Some(right.1), middle(right, self.right_least()), Some(right.0)];
            for (k, v) in at.into_iter().enumerate() {
                let Some(v) = v else { continue };
                let y = row_of(p, right.0, right.1, v);
                if k == 1 && (y <= p.y + 1 || y + 2 >= p.bottom()) {
                    continue;
                }
                buf.set_string(p.right() + 1, y, self.figure(v), help);
            }
        }
        let bands = self.category_bands(p.x, p.width, self.x.len());
        let bars: Vec<usize> = (0..self.series.len())
            .filter(|&k| self.layer_of(k).mark == ChartMark::Bar && self.shown(&self.series[k].name))
            .collect();
        let e = |(lo, hi): (f64, f64), v: f64| {
            (((v - lo) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0) * p.height as f64 * 8.0).round() as i32
        };
        for (i, &(a, w)) in bands.iter().enumerate() {
            for ((off, bw), &k) in Self::bars_in(w, bars.len()).into_iter().zip(&bars) {
                let s = &self.series[k];
                let Some(v) = s.values.get(i).copied().flatten() else {
                    continue;
                };
                let ends = self.side_bounds(self.on_right(k));
                let (z, ev) = (e(ends, 0.0f64.clamp(ends.0, ends.1)), e(ends, v));
                let segs: Vec<Seg> = vec![(z.min(ev), z.max(ev), series_color(look, s.color.as_deref(), k), k)];
                for x in a + off..a + off + bw {
                    bar_run(
                        look,
                        &look.glyphs().spark,
                        p.height,
                        &segs,
                        inks.ground,
                        &mut |c, gl, fg, bg, rev| {
                            put_cell(&mut buf[(x, p.bottom() - 1 - c)], gl, t(fg), t(bg), rev);
                        },
                    );
                }
            }
        }
        let mut dots = Dots::new(look, p);
        for (k, s) in self.series.iter().enumerate() {
            if self.layer_of(k).mark == ChartMark::Bar || !self.shown(&s.name) {
                continue;
            }
            let (lo, hi) = self.side_bounds(self.on_right(k));
            let pts: Vec<Option<(usize, usize)>> = (0..self.x.len())
                .map(|i| {
                    let v = s.values.get(i).copied().flatten()?;
                    let x = bands[i].0 + bands[i].1 / 2;
                    Some((Self::dot_x(&dots, p, x), dots.y_of(lo, hi, v)))
                })
                .collect();
            dots.line(&pts, series_color(look, s.color.as_deref(), k), s.dashed);
        }
        dots.draw(buf, look, inks.ground);
        category_axis(buf, look, inks, p, &self.x, &|i| bands[i].0 + bands[i].1 / 2);
    }

    // Linked panels.

    /// The panels drawn: each shown series, its place and how it is drawn.
    pub(super) fn linked_panels(&self) -> Vec<(usize, &Series, LinkedPanel)> {
        self.series
            .iter()
            .enumerate()
            .filter(|(_, s)| self.shown(&s.name))
            .map(|(k, s)| {
                let style = self.panels.iter().find(|(n, _)| *n == s.name).map(|(_, p)| *p);
                (k, s, style.unwrap_or_default())
            })
            .collect()
    }

    /// A panel's value axis: from zero over its figures, held to the chart's least step.
    fn panel_bounds(&self, s: &Series) -> (f64, f64) {
        held(
            from_zero(s.values.iter().flatten().copied()),
            self.least(),
            (false, false),
        )
    }

    /// Linked panels: each its name in a row over it, its own value axis (top and foot), its
    /// share of the rows by its weight (at least two), drawn as a line in braille, an area of
    /// eighths or bars in their band; a hanging panel's axis running down from zero at its top;
    /// the shared category axis under the last.
    pub(super) fn draw_linked(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let panels = self.linked_panels();
        if panels.is_empty() {
            return;
        }
        let n = panels.len() as u16;
        let room = p.height.saturating_sub(n);
        let total: f64 = panels
            .iter()
            .map(|(_, _, s)| s.weight.max(0.0))
            .sum::<f64>()
            .max(f64::EPSILON);
        let mut rows: Vec<u16> = panels
            .iter()
            .map(|(_, _, s)| ((room as f64 * s.weight.max(0.0) / total).floor() as u16).max(2))
            .collect();
        let used: u16 = rows.iter().sum();
        if let Some(last) = rows.last_mut() {
            *last = (*last + room.saturating_sub(used)).max(2);
        }
        let bars = panels.iter().any(|(_, _, s)| s.mark == ChartMark::Bar);
        let nx = self.x.len();
        let bands = self.category_bands(p.x, p.width, nx);
        let steps = nx.saturating_sub(1).max(1) as f64;
        let x_of = |i: usize| {
            if bars {
                bands[i].0 + bands[i].1 / 2
            } else {
                p.x + ((i as f64 / steps) * p.width.saturating_sub(1) as f64).round() as u16
            }
        };
        let help = inks.help(look).fg(t(inks.quiet));
        let dot = look.glyphs().dot;
        let mut y = p.y;
        for ((k, s, style), h) in panels.into_iter().zip(rows) {
            if y + 1 + h > p.bottom() {
                break;
            }
            let color = series_color(look, s.color.as_deref(), k);
            buf.set_string(
                p.x,
                y,
                text::truncate(&s.name, p.width as usize, look.glyphs().ellipsis),
                help,
            );
            let pp = Rect::new(p.x, y + 1, p.width, h);
            let (lo, hi) = self.panel_bounds(s);
            // Its figures at its top and foot, the grid across at its top; a hanging one from zero.
            let (top, foot) = if style.hang { (lo, hi) } else { (hi, lo) };
            for (v, row) in [(top, pp.y), (foot, pp.bottom() - 1)] {
                let f = self.figure(v);
                let fx = g.body.x + g.label_w.saturating_sub(text::width(&f) as u16);
                buf.set_string(fx, row, f, help);
            }
            for x in pp.x..pp.right() {
                buf[(x, pp.y)].set_symbol(dot).set_fg(t(inks.grid));
            }
            let span = h as f64 * 8.0;
            let e = |v: f64| (((v - lo) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0) * span).round() as i32;
            let z = e(0.0f64.clamp(lo, hi));
            // A run up the column: standing from zero, hanging from the top.
            let seg = |v: f64| -> Seg {
                let ev = e(v);
                if style.hang {
                    let full = span as i32;
                    (full - ev.max(z), full - ev.min(z), color, k)
                } else {
                    (z.min(ev), z.max(ev), color, k)
                }
            };
            let mut column = |x: u16, segs: &[Seg]| {
                bar_run(
                    look,
                    &look.glyphs().spark,
                    h,
                    segs,
                    inks.ground,
                    &mut |c, gl, fg, bg, rev| {
                        put_cell(&mut buf[(x, pp.bottom() - 1 - c)], gl, t(fg), t(bg), rev);
                    },
                );
            };
            match style.mark {
                ChartMark::Bar => {
                    for (i, &(a, w)) in bands.iter().enumerate() {
                        let Some(v) = s.values.get(i).copied().flatten() else {
                            continue;
                        };
                        for (off, bw) in Self::bars_in(w, 1) {
                            for x in a + off..a + off + bw {
                                column(x, &[seg(v)]);
                            }
                        }
                    }
                }
                ChartMark::Area => {
                    for cx in 0..pp.width {
                        let f = if bars {
                            let c = pp.x + cx;
                            bands.iter().position(|(a, w)| c >= *a && c < a + w).unwrap_or(0) as f64
                        } else {
                            cx as f64 / pp.width.saturating_sub(1).max(1) as f64 * steps
                        };
                        if let Some(v) = along(&s.values, f) {
                            column(pp.x + cx, &[seg(v)]);
                        }
                    }
                }
                ChartMark::Line => {
                    let mut dots = Dots::new(look, pp);
                    let pts: Vec<Option<(usize, usize)>> = (0..nx)
                        .map(|i| {
                            let v = s.values.get(i).copied().flatten()?;
                            let yy = if style.hang {
                                dots.y_of(hi, lo, v)
                            } else {
                                dots.y_of(lo, hi, v)
                            };
                            Some((Self::dot_x(&dots, pp, x_of(i)), yy))
                        })
                        .collect();
                    dots.line(&pts, color, s.dashed);
                    dots.draw(buf, look, inks.ground);
                }
            }
            y += 1 + h;
        }
        let shared = Rect::new(p.x, p.y, p.width, y.saturating_sub(p.y));
        category_axis(buf, look, inks, shared, &self.x, &x_of);
    }

    // A candlestick.

    pub(super) fn has_volume(&self) -> bool {
        self.volume.is_some() && self.candles.iter().flatten().any(|c| c.volume.is_some())
    }

    fn volume_bounds(&self) -> (f64, f64) {
        held(
            from_zero(self.candles.iter().flatten().filter_map(|c| c.volume)),
            self.least(),
            (false, false),
        )
    }

    /// The candles' moving averages: each its name (`Average 5`) and its figures.
    fn moving(&self) -> Vec<(String, Vec<Option<f64>>)> {
        // A zoomed window's averages start from the closes before it, as the web's run over them all.
        let closes: Vec<Option<f64>> = self
            .prior
            .iter()
            .copied()
            .chain(self.candles.iter().map(|c| c.map(|c| c.close)))
            .collect();
        let skip = self.prior.len();
        self.averages
            .iter()
            .map(|&span| {
                let all = moving_average(&closes, span);
                (format!("{} {span}", self.words.average), all[skip..].to_vec())
            })
            .collect()
    }

    /// A candle's color and whether its kind is shown: the rise's or the fall's tone (`colors`
    /// for the words, else good and critical, as a waterfall's).
    fn candle_tone(&self, look: &Look, c: &Candle) -> (Rgba, bool) {
        let tones = self.tones();
        let (word, token) = if c.rose() { &tones[0] } else { &tones[1] };
        (token_or(look, token, look.color("foreground")), self.shown(word))
    }

    /// The value axis fits the candles shown and the averages, as the web's `scale` does.
    pub(super) fn candle_bounds(&self) -> (f64, f64) {
        let look = self.frame.look;
        let (lo, hi) = self
            .candles
            .iter()
            .flatten()
            .filter(|c| self.candle_tone(look, c).1)
            .flat_map(|c| [c.low, c.high])
            .chain(
                self.moving()
                    .into_iter()
                    .filter(|(n, _)| self.shown(n))
                    .flat_map(|(_, v)| v.into_iter().flatten()),
            )
            .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let (lo, hi) = if lo > hi { (0.0, 1.0) } else { (lo, hi) };
        let lo = self.min.unwrap_or(lo);
        let hi = self.max.unwrap_or(hi);
        self.held_ends((lo, if hi <= lo { lo + 1.0 } else { hi }))
    }

    /// The legend: Rise and Fall, then each average.
    pub(super) fn candle_entries(&self, look: &Look) -> Vec<Entry> {
        let entry = |name: &str, color: Rgba, shade: Option<usize>| Entry {
            name: name.to_string(),
            color,
            shown: self.shown(name),
            figure: None,
            shade,
            glyph: None,
        };
        let tones = self.tones();
        // Without color the rise and the fall are told apart by their shades, as the bodies are.
        let mut out: Vec<Entry> = tones[..2]
            .iter()
            .enumerate()
            .map(|(k, (w, token))| entry(w, token_or(look, token, look.color("foreground")), Some(k)))
            .collect();
        for (k, (name, _)) in self.moving().iter().enumerate() {
            out.push(entry(name, series_color(look, self.color_named(name), k), None));
        }
        out
    }

    /// What the status line says for a category: its open, high, low and close, each average,
    /// its volume.
    pub(super) fn say_candle(&self, i: usize) -> Option<String> {
        let x = self.x.get(i)?;
        let w = &self.words;
        let mut rows = Vec::new();
        let look = self.frame.look;
        if let Some(c) = self.candles.get(i).copied().flatten()
            && self.candle_tone(look, &c).1
        {
            for (word, v) in [
                (&w.open, c.open),
                (&w.high, c.high),
                (&w.low, c.low),
                (&w.close, c.close),
            ] {
                rows.push(format!("{word} {}", self.with_unit(v)));
            }
        }
        for (name, values) in self.moving() {
            if let Some(v) = values.get(i).copied().flatten()
                && self.shown(&name)
            {
                rows.push(format!("{name} {}", self.with_unit(v)));
            }
        }
        if let (Some(name), Some(v)) = (
            &self.volume,
            self.candles.get(i).copied().flatten().and_then(|c| c.volume),
        ) {
            rows.push(format!("{name} {}", self.figure(v)));
        }
        (!rows.is_empty()).then(|| format!("{x}  {}", rows.join(", ")))
    }

    /// A candlestick: a column a category's band, its wick the box's `down` from the high's row
    /// to the low's, its body from the open to the close in eighths over it in the rise's or the
    /// fall's tone; as OHLC bars, the wick with the open's tick a column before and the close's a
    /// column after; the averages braille lines; the volume a panel of bars under it, a quarter
    /// of the rows, its name in the row over it; the category axis under the last.
    pub(super) fn draw_candles(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let volume = self.has_volume();
        let vol_h = if volume { (p.height / 4).max(2) } else { 0 };
        let price = Rect::new(p.x, p.y, p.width, p.height.saturating_sub(vol_h + u16::from(volume)));
        let figure = |v: f64| self.figure(v);
        value_axis(
            buf,
            look,
            inks,
            g.body.x,
            g.label_w,
            price,
            (g.lo, g.hi),
            self.least(),
            &figure,
        );
        let bands = self.category_bands(p.x, p.width, self.x.len());
        let lines = look.box_glyphs("radius-surface");
        let e = |v: f64| {
            (((v - g.lo) / (g.hi - g.lo).max(f64::EPSILON)).clamp(0.0, 1.0) * price.height as f64 * 8.0).round() as i32
        };
        let row = |v: f64| row_of(price, g.lo, g.hi, v);
        for (i, &(a, w)) in bands.iter().enumerate() {
            let Some(c) = self.candles.get(i).copied().flatten() else {
                continue;
            };
            let (color, shown) = self.candle_tone(look, &c);
            if !shown {
                continue;
            }
            let mid = a + w / 2;
            let ink = Style::new().fg(t(color)).bg(t(inks.ground));
            for y in row(c.high)..=row(c.low) {
                buf.set_string(mid, y, lines.down, ink);
            }
            if self.ohlc_bars {
                if w >= 3 {
                    buf.set_string(mid - 1, row(c.open), lines.across, ink);
                    buf.set_string(mid + 1, row(c.close), lines.across, ink);
                }
                continue;
            }
            let (lo8, hi8) = (e(c.open.min(c.close)), e(c.open.max(c.close)));
            // Without color a fall takes the second shade, so the two still part.
            let segs: Vec<Seg> = vec![(lo8, hi8.max(lo8 + 1), color, usize::from(!c.rose()))];
            bar_run(
                look,
                &look.glyphs().spark,
                price.height,
                &segs,
                inks.ground,
                &mut |r, gl, fg, bg, rev| {
                    put_cell(&mut buf[(mid, price.bottom() - 1 - r)], gl, t(fg), t(bg), rev);
                },
            );
        }
        let mut dots = Dots::new(look, price);
        for (k, (name, values)) in self.moving().into_iter().enumerate() {
            if !self.shown(&name) {
                continue;
            }
            let pts: Vec<Option<(usize, usize)>> = values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let v = (*v)?;
                    let x = bands[i].0 + bands[i].1 / 2;
                    Some((Self::dot_x(&dots, price, x), dots.y_of(g.lo, g.hi, v)))
                })
                .collect();
            dots.line(&pts, series_color(look, self.color_named(&name), k), false);
        }
        dots.draw(buf, look, inks.ground);
        if volume {
            let help = inks.help(look).fg(t(inks.quiet));
            let name = self.volume.as_deref().unwrap_or_default();
            buf.set_string(
                p.x,
                price.bottom(),
                text::truncate(name, p.width as usize, look.glyphs().ellipsis),
                help,
            );
            let vp = Rect::new(p.x, price.bottom() + 1, p.width, vol_h);
            let (vlo, vhi) = self.volume_bounds();
            for (v, y) in [(vhi, vp.y), (vlo, vp.bottom() - 1)] {
                let f = self.figure(v);
                buf.set_string(g.body.x + g.label_w.saturating_sub(text::width(&f) as u16), y, f, help);
            }
            for x in vp.x..vp.right() {
                buf[(x, vp.y)].set_symbol(look.glyphs().dot).set_fg(t(inks.grid));
            }
            for (i, &(a, w)) in bands.iter().enumerate() {
                let Some(c) = self.candles.get(i).copied().flatten() else {
                    continue;
                };
                let (Some(v), (color, true)) = (c.volume, self.candle_tone(look, &c)) else {
                    continue;
                };
                let ev =
                    (((v - vlo) / (vhi - vlo).max(f64::EPSILON)).clamp(0.0, 1.0) * vol_h as f64 * 8.0).round() as i32;
                let segs: Vec<Seg> = vec![(0, ev, color, usize::from(!c.rose()))];
                bar_run(
                    look,
                    &look.glyphs().spark,
                    vol_h,
                    &segs,
                    inks.ground,
                    &mut |r, gl, fg, bg, rev| {
                        put_cell(&mut buf[(a + w / 2, vp.bottom() - 1 - r)], gl, t(fg), t(bg), rev);
                    },
                );
            }
        }
        category_axis(buf, look, inks, p, &self.x, &|i| bands[i].0 + bands[i].1 / 2);
    }
}
