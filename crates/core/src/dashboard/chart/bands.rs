//! The chart's kinds that read a band along the categories (proposal c100): a range, a fan and a
//! stream.

use super::{
    ChartPanel, Dots, Entry, Geo, Inks, Seg, bar_run, category_axis, marks_down, put_cell, row_of, series_color,
    value_axis,
};
use crate::look::{Look, Rgba};
use ratatui::buffer::Buffer;
use ratatui::style::Style;

/// A figure at `f` categories along, joined straight from its neighbours; none where either is
/// missing.
pub(super) fn along(values: &[Option<f64>], f: f64) -> Option<f64> {
    let a = f.floor().max(0.0) as usize;
    let b = f.ceil().max(0.0) as usize;
    let va = values.get(a).copied().flatten()?;
    let vb = values.get(b).copied().flatten()?;
    Some(va + (vb - va) * (f - a as f64))
}

impl ChartPanel<'_> {
    /// The value axis' ends of a range or a fan: fitted to every figure drawn (the web's `scale`).
    pub(super) fn band_bounds(&self) -> (f64, f64) {
        let lines = self.series.iter().chain(&self.history).chain(&self.observed);
        let (lo, hi) = lines
            .flat_map(|s| s.values.iter().flatten().copied())
            .chain(
                self.bands
                    .iter()
                    .flat_map(|b| b.low.iter().chain(&b.high).flatten().copied()),
            )
            .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let (lo, hi) = if lo > hi { (0.0, 1.0) } else { (lo, hi) };
        let lo = self.min.unwrap_or(lo);
        let hi = self.max.unwrap_or(hi);
        self.held_ends((lo, if hi <= lo { lo + 1.0 } else { hi }))
    }

    /// Whether the chart is one fan, whose parts the legend names apart (median, bands, truth).
    fn one_fan(&self) -> bool {
        self.kind == super::ChartKind::Fan && self.series.len() <= 1
    }

    /// A series' place and color by its name.
    fn series_named(&self, look: &Look, name: &str) -> Option<(usize, Rgba)> {
        let k = self.series.iter().position(|s| s.name == name)?;
        Some((k, series_color(look, self.series[k].color.as_deref(), k)))
    }

    /// The bands of a series, from the outermost in.
    fn bands_of<'b>(&'b self, name: &'b str) -> impl Iterator<Item = &'b super::ChartBand> + 'b {
        self.bands.iter().filter(move |b| b.of == name)
    }

    /// A band's shade, deepening inward: `░`, `▒`, then `▓` for the third and on; in ASCII from
    /// `:`, as the lightest (`.`) is the grid's dot there.
    fn band_shade(look: &Look, at: usize) -> &'static str {
        let first = usize::from(look.charset() != crate::glyphs::Charset::Unicode);
        look.glyphs().shades[(at + first).min(2)]
    }

    /// Whether a part of a fan is shown: one fan's by its own name, several fans' by the fan's.
    fn part_shown(&self, fan: &str, part: &str) -> bool {
        if self.one_fan() {
            self.shown(part)
        } else {
            self.shown(fan)
        }
    }

    /// The legend of a fan: one fan's median, bands and truth, or each fan and the truth once.
    pub(super) fn fan_entries(&self, look: &Look) -> Vec<Entry> {
        let entry = |name: &str, color: Rgba, glyph: Option<&'static str>| Entry {
            name: name.to_string(),
            color,
            shown: self.shown(name),
            figure: None,
            shade: None,
            glyph,
        };
        let truth = !(self.history.is_empty() && self.observed.is_empty());
        let mut out = Vec::new();
        if self.one_fan() {
            if let Some(s) = self.series.first() {
                let color = series_color(look, s.color.as_deref(), 0);
                out.push(entry(&self.words.median, color, None));
                for (at, b) in self.bands_of(&s.name).enumerate() {
                    out.push(entry(&b.label, color, Some(Self::band_shade(look, at))));
                }
            }
        } else {
            for (k, s) in self.series.iter().enumerate() {
                out.push(entry(&s.name, series_color(look, s.color.as_deref(), k), None));
            }
        }
        if truth {
            out.push(entry(&self.words.observed, look.color("foreground"), None));
        }
        out
    }

    /// The median as a fan draws it: from the last figure of its history where the forecast
    /// starts, so the two read as one line (`bridge`).
    fn fan_line(&self, s: &super::Series) -> Vec<Option<f64>> {
        let mut line = s.values.clone();
        let Some(h) = self.history.iter().find(|h| h.name == s.name) else {
            return line;
        };
        let start = (0..self.x.len()).find(|&i| {
            s.values.get(i).copied().flatten().is_some()
                || self
                    .bands_of(&s.name)
                    .any(|b| b.low.get(i).copied().flatten().is_some())
        });
        if let Some(start) = start.filter(|&s| s > 0)
            && let Some(joint) = h.values.get(start - 1).copied().flatten()
            && line.get(start).copied().flatten().is_some()
        {
            line[start - 1] = Some(joint);
        }
        line
    }

    /// A range or a fan: the value axis, each band in its shade cell by cell (a column a step of
    /// the categories, joined straight), the line through them in braille, the truth in
    /// `foreground`, the marks down and the category axis.
    pub(super) fn draw_bands(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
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
        let n = self.x.len();
        let steps = n.saturating_sub(1).max(1) as f64;
        let fan = self.kind == super::ChartKind::Fan;
        for s in &self.series {
            let Some((_, color)) = self.series_named(look, &s.name) else {
                continue;
            };
            for (at, b) in self.bands_of(&s.name).enumerate() {
                let shown = if fan {
                    self.part_shown(&s.name, &b.label)
                } else {
                    self.shown(&s.name)
                };
                if !shown {
                    continue;
                }
                let shade = Self::band_shade(look, if fan { at } else { 0 });
                for cx in 0..p.width {
                    let f = cx as f64 / p.width.saturating_sub(1).max(1) as f64 * steps;
                    let (Some(lo), Some(hi)) = (along(&b.low, f), along(&b.high, f)) else {
                        continue;
                    };
                    for y in row_of(p, g.lo, g.hi, hi)..=row_of(p, g.lo, g.hi, lo) {
                        buf.set_string(p.x + cx, y, shade, Style::new().fg(t(color)).bg(t(inks.ground)));
                    }
                }
            }
        }
        let mut dots = Dots::new(look, p);
        let place = |dots: &Dots, values: &[Option<f64>]| -> Vec<Option<(usize, usize)>> {
            values
                .iter()
                .enumerate()
                .map(|(i, v)| v.map(|v| (dots.x_at(i as f64 / steps), dots.y_of(g.lo, g.hi, v))))
                .collect()
        };
        let truth = look.color("foreground");
        let observed = self.words.observed.as_str();
        for s in &self.series {
            let Some((_, color)) = self.series_named(look, &s.name) else {
                continue;
            };
            if fan {
                if let Some(h) = self.history.iter().find(|h| h.name == s.name)
                    && self.part_shown(&s.name, observed)
                {
                    let pts = place(&dots, &h.values);
                    dots.line(&pts, truth, false);
                }
                if self.part_shown(&s.name, &self.words.median) {
                    let pts = place(&dots, &self.fan_line(s));
                    dots.line(&pts, color, false);
                }
            } else if self.shown(&s.name) {
                let pts = place(&dots, &s.values);
                dots.line(&pts, color, s.dashed);
            }
        }
        for o in &self.observed {
            if !fan || !self.part_shown(&o.name, observed) {
                continue;
            }
            for (x, y) in place(&dots, &o.values).into_iter().flatten() {
                dots.point(x.saturating_sub(1), y.saturating_sub(1), truth);
            }
        }
        dots.draw(buf, look, inks.ground);
        let x_of = |i: f64| p.x + ((i / steps) * p.width.saturating_sub(1) as f64).round() as u16;
        marks_down(buf, look, inks, p, &self.marks, &x_of);
        category_axis(buf, look, inks, p, &self.x, &|i| x_of(i as f64));
    }

    /// What the status line says for a range's category: each shown series' middle and its band's
    /// ends (`harbor  30 (12 to 41)`).
    pub(super) fn say_range(&self, i: usize) -> Option<String> {
        let x = self.x.get(i)?;
        let to = &self.words.to;
        let rows: Vec<String> = self
            .series
            .iter()
            .filter(|s| self.shown(&s.name))
            .filter_map(|s| {
                let mid = s.values.get(i).copied().flatten()?;
                let b = self.bands_of(&s.name).next();
                let ends = b.and_then(|b| Some((b.low.get(i).copied().flatten()?, b.high.get(i).copied().flatten()?)));
                Some(match ends {
                    Some((lo, hi)) => format!(
                        "{} {} ({} {to} {})",
                        s.name,
                        self.with_unit(mid),
                        self.figure(lo),
                        self.with_unit(hi)
                    ),
                    None => format!("{} {}", s.name, self.with_unit(mid)),
                })
            })
            .collect();
        Some(format!("{x}  {}", rows.join(", ")))
    }

    /// What the status line says for a fan's category: each fan's median, its bands' ranges and
    /// the truth, leaving out what the legend hides.
    pub(super) fn say_fan(&self, i: usize) -> Option<String> {
        let x = self.x.get(i)?;
        let (to, observed) = (&self.words.to, &self.words.observed);
        let mut rows = Vec::new();
        for s in &self.series {
            let median = s.values.get(i).copied().flatten();
            let label = if self.one_fan() { &self.words.median } else { &s.name };
            if let Some(m) = median
                && self.part_shown(&s.name, label)
            {
                rows.push(format!("{label} {}", self.with_unit(m)));
            }
            for b in self.bands_of(&s.name) {
                if let (Some(lo), Some(hi)) = (b.low.get(i).copied().flatten(), b.high.get(i).copied().flatten())
                    && self.part_shown(&s.name, &b.label)
                {
                    rows.push(format!("{} {} {to} {}", b.label, self.figure(lo), self.with_unit(hi)));
                }
            }
            let truth = [&self.history, &self.observed]
                .into_iter()
                .flatten()
                .filter(|h| h.name == s.name)
                .find_map(|h| h.values.get(i).copied().flatten());
            if let Some(v) = truth
                && self.part_shown(&s.name, observed)
            {
                rows.push(format!("{observed} {}", self.with_unit(v)));
            }
        }
        Some(format!("{x}  {}", rows.join(", ")))
    }

    /// What the status line says for a category of a stream or linked panels: each shown series'
    /// figure.
    pub(super) fn say_series(&self, i: usize) -> Option<String> {
        let x = self.x.get(i)?;
        let rows: Vec<String> = self
            .series
            .iter()
            .filter(|s| self.shown(&s.name))
            .filter_map(|s| {
                Some(format!(
                    "{} {}",
                    s.name,
                    self.with_unit(s.values.get(i).copied().flatten()?)
                ))
            })
            .collect();
        Some(format!("{x}  {}", rows.join(", ")))
    }

    /// A stream: each column a step of the categories joined straight, the shown series' figures
    /// stacked as segments of eighths about the plot's middle, the widest column filling the
    /// plot; the category axis under it.
    pub(super) fn draw_stream(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let t = |c: Rgba| look.terminal(c);
        let p = g.plot;
        let n = self.x.len();
        let steps = n.saturating_sub(1).max(1) as f64;
        let shown: Vec<(usize, &super::Series)> = self
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| self.shown(&s.name))
            .collect();
        let at = |s: &super::Series, f: f64| along(&s.values, f).unwrap_or(0.0).max(0.0);
        let columns: Vec<Vec<f64>> = (0..p.width)
            .map(|cx| {
                let f = cx as f64 / p.width.saturating_sub(1).max(1) as f64 * steps;
                shown.iter().map(|(_, s)| at(s, f)).collect()
            })
            .collect();
        let widest = columns
            .iter()
            .map(|c| c.iter().sum::<f64>())
            .fold(0.0f64, f64::max)
            .max(f64::EPSILON);
        let span = p.height as f64 * 8.0;
        for (cx, figures) in columns.iter().enumerate() {
            let total: f64 = figures.iter().sum();
            let mut from = (span - total / widest * span) / 2.0;
            let segs: Vec<Seg> = figures
                .iter()
                .zip(&shown)
                .map(|(v, (k, s))| {
                    let a = from.round() as i32;
                    from += v / widest * span;
                    (a, from.round() as i32, series_color(look, s.color.as_deref(), *k), *k)
                })
                .filter(|s| s.1 > s.0)
                .collect();
            let x = p.x + cx as u16;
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
        let x_of = |i: usize| p.x + ((i as f64 / steps) * p.width.saturating_sub(1) as f64).round() as u16;
        category_axis(buf, look, inks, p, &self.x, &x_of);
    }
}
