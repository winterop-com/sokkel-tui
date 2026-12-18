//! The calendar in cells (parts/chart's cells note): a heatmap of days. Each category is a day
//! (`YYYY-MM-DD`, or a time whose first ten characters are one), its figure the first series'
//! (a day given twice adds up), shown over the whole months its days fall in, the week from
//! Monday. A day's figure is a level between the lowest and the highest in `shades`' four glyphs
//! in `colors.value`'s token (`chart-2` unless it names another), lightest lowest, as a
//! one-token heatmap's scale; a day with no figure is the `missing` glyph.
//!
//! - One month is a wall calendar: a row of the weekdays' first letters over seven columns of
//!   days, weeks running down, a day four columns (its date right-aligned in two in `foreground`,
//!   then two columns of its shade) and a column between days, 34 columns in all.
//! - More than one month (or [`ChartPanel::horizontal`]) runs its weeks across: seven rows of
//!   days, Monday at the top, the weekdays' first letters in a column before them, a row of the
//!   months' short names over them each at its first week's column, a day two columns of its shade
//!   where the plot holds every week at two and one where it does not. The web's lines between
//!   months are not drawn: the months' names mark where each starts.
//!
//! The weekdays' and months' names are [`ChartWords::weekdays`] and [`ChartWords::months`],
//! English unless the app gives its locale's: a terminal has no locale library to write them, as
//! ECharts writes the web's. The day under the pointer is said in the status line
//! ([`ChartPanel::category_at`], [`ChartPanel::say`]): its date, then the measure's name and
//! figure (`2026-03-04  runs 12`).
//!
//! [`ChartWords::weekdays`]: crate::ChartWords::weekdays
//! [`ChartWords::months`]: crate::ChartWords::months

use super::{ChartPanel, Geo, Inks, token_or};
use crate::date_field::{Day, days_in};
use crate::look::{Look, Rgba};
use crate::text;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

/// A calendar's days as read from its categories: each day with its figure, in order, and the
/// first and last day of the whole months they fall in.
pub(super) struct Days {
    pub days: Vec<(Day, f64)>,
    pub start: Day,
    pub end: Day,
    pub months: i32,
}

impl Days {
    /// The figure of a day, where it has one.
    fn figure(&self, d: Day) -> Option<f64> {
        self.days
            .binary_search_by_key(&d.number(), |(x, _)| x.number())
            .ok()
            .map(|i| self.days[i].1)
    }

    /// The Monday the first week starts on.
    fn first_monday(&self) -> i64 {
        self.start.number() - i64::from(self.start.weekday())
    }

    /// The weeks from the first Monday to the last day.
    fn weeks(&self) -> u16 {
        ((self.end.number() - self.first_monday()) / 7 + 1) as u16
    }

    /// The lowest and the highest figure.
    fn extent(&self) -> (f64, f64) {
        self.days
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (_, v)| {
                (lo.min(*v), hi.max(*v))
            })
    }
}

impl ChartPanel<'_> {
    /// The categories read as days, with the whole months they fall in; `None` where none is one.
    pub(super) fn calendar_days(&self) -> Option<Days> {
        let mut days: Vec<(Day, f64)> = Vec::new();
        let values = self.series.first().map(|s| s.values.as_slice()).unwrap_or(&[]);
        for (i, x) in self.x.iter().enumerate() {
            let Some(d) = x.get(..10).and_then(Day::parse) else {
                continue;
            };
            let Some(v) = values.get(i).copied().flatten() else {
                continue;
            };
            match days.iter_mut().find(|(e, _)| *e == d) {
                Some(e) => e.1 += v,
                None => days.push((d, v)),
            }
        }
        // Days named without a figure still hold the range: the web shows their months.
        let named: Vec<Day> = self.x.iter().filter_map(|x| x.get(..10).and_then(Day::parse)).collect();
        let first = *named.iter().min_by_key(|d| d.number())?;
        let last = *named.iter().max_by_key(|d| d.number())?;
        days.sort_by_key(|(d, _)| d.number());
        let start = Day::new(first.year, first.month, 1)?;
        let end = Day::new(last.year, last.month, days_in(last.year, last.month))?;
        let months = (last.year - first.year) * 12 + last.month as i32 - first.month as i32 + 1;
        Some(Days {
            days,
            start,
            end,
            months,
        })
    }

    /// Whether the calendar runs its weeks across: more than one month, unless `horizontal` says.
    fn across(&self, d: &Days) -> bool {
        self.horizontal.unwrap_or(d.months > 1)
    }

    /// The rows the calendar takes: a wall calendar's weekday row and its weeks, or the months'
    /// row and seven days across.
    pub(super) fn calendar_rows(&self) -> u16 {
        match self.calendar_days() {
            Some(d) if self.across(&d) => 8,
            Some(d) => 1 + d.weeks(),
            None => 1,
        }
    }

    /// Where the calendar's days stand in a body: the plot from the body's start.
    pub(super) fn calendar_geo(&self, body: Rect) -> Geo {
        let rows = self.calendar_rows().min(body.height);
        let label_w = match self.calendar_days() {
            Some(d) if self.across(&d) => 1,
            _ => 0,
        };
        let plot = Rect::new(
            body.x + label_w + u16::from(label_w > 0),
            body.y,
            body.width.saturating_sub(label_w + u16::from(label_w > 0)),
            rows,
        );
        let (lo, hi) = self.calendar_days().map_or((0.0, 1.0), |d| d.extent());
        Geo {
            body,
            plot,
            lo,
            hi,
            label_w,
            legend: Rect::new(body.x, body.y + rows, body.width, 0),
        }
    }

    /// A day's columns across: two where the plot holds every week at two, else one.
    fn day_width(&self, d: &Days, plot: Rect) -> u16 {
        if d.weeks() * 2 <= plot.width { 2 } else { 1 }
    }

    /// Where a day stands: its cell's first column and its row, and how many columns it takes
    /// (its shade's; a wall calendar's date stands in the two before).
    fn day_cell(&self, d: &Days, g: Geo, day: Day) -> Option<(u16, u16, u16)> {
        let p = g.plot;
        let since = day.number() - d.first_monday();
        let (week, weekday) = ((since / 7) as u16, day.weekday() as u16);
        let (x, y, w) = if self.across(d) {
            let dw = self.day_width(d, p);
            (p.x + week * dw, p.y + 1 + weekday, dw)
        } else {
            (p.x + weekday * 5 + 2, p.y + 1 + week, 2)
        };
        (x + w <= p.right() && y < p.bottom()).then_some((x, y, w))
    }

    /// The day at a cell of the calendar, in its months.
    fn day_at(&self, d: &Days, g: Geo, at: Position) -> Option<Day> {
        let p = g.plot;
        if !p.contains(at) || at.y == p.y {
            return None;
        }
        let row = at.y - p.y - 1;
        let n = if self.across(d) {
            let dw = self.day_width(d, p);
            d.first_monday() + i64::from((at.x - p.x) / dw) * 7 + i64::from(row)
        } else {
            let col = (at.x - p.x) / 5;
            if col >= 7 {
                return None;
            }
            d.first_monday() + i64::from(row) * 7 + i64::from(col)
        };
        (n >= d.start.number() && n <= d.end.number()).then(|| Day::from_number(n))
    }

    /// The category of the day under a pointer: the first naming it that has a figure.
    pub(super) fn calendar_category_at(&self, g: Geo, at: Position) -> Option<usize> {
        let d = self.calendar_days()?;
        let day = self.day_at(&d, g, at)?;
        d.figure(day)?;
        self.x
            .iter()
            .position(|x| x.get(..10).and_then(Day::parse) == Some(day))
    }

    /// What the status line says of a day: its date, then the measure's name and figure.
    pub(super) fn say_day(&self, category: usize) -> Option<String> {
        let d = self.calendar_days()?;
        let day = self.x.get(category)?.get(..10).and_then(Day::parse)?;
        let v = d.figure(day)?;
        let name = self.series.first().map(|s| s.name.as_str()).unwrap_or_default();
        Some(if name.is_empty() {
            format!("{}  {}", day.iso(), self.with_unit(v))
        } else {
            format!("{}  {name} {}", day.iso(), self.with_unit(v))
        })
    }

    /// Draws the calendar: the weekdays' letters and the months' names, then each day's shade.
    pub(super) fn draw_calendar(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let Some(d) = self.calendar_days() else { return };
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        let help = inks.help(look);
        let quiet = help.fg(t(inks.quiet));
        let p = g.plot;
        let token = self.color_named("value").unwrap_or("chart-2");
        let color = token_or(look, token, look.color("foreground"));
        let shades = glyphs.shades;
        let (lo, hi) = (g.lo, g.hi);
        let level = |v: f64| {
            let f = ((v - lo) / (hi - lo).max(f64::EPSILON)).clamp(0.0, 1.0);
            ((f * shades.len() as f64) as usize).min(shades.len() - 1)
        };
        let letter = |k: usize| {
            let w = &self.words.weekdays[k];
            w.chars().next().map(String::from).unwrap_or_default()
        };
        let across = self.across(&d);
        if across {
            for k in 0..7u16 {
                if p.y + 1 + k < p.bottom() {
                    buf.set_string(g.body.x, p.y + 1 + k, letter(k as usize), quiet);
                }
            }
            // Each month's short name over its first week's column, where it does not crowd the
            // name before it.
            let mut free = p.x;
            let mut m = d.start;
            while m.number() <= d.end.number() {
                if let Some((x, _, _)) = self.day_cell(&d, g, m)
                    && x >= free
                {
                    let name = &self.words.months[(m.month - 1) as usize];
                    let name = text::truncate(name, (p.right() - x) as usize, glyphs.ellipsis);
                    buf.set_string(x, p.y, &name, quiet);
                    free = x + text::width(&name) as u16 + 1;
                }
                m = m.plus_months(1);
            }
        } else {
            for k in 0..7u16 {
                let x = p.x + k * 5 + 1;
                if x < p.right() {
                    buf.set_string(x, p.y, letter(k as usize), quiet);
                }
            }
        }
        let ink = inks.help(look).fg(look.token("foreground"));
        for n in d.start.number()..=d.end.number() {
            let day = Day::from_number(n);
            let Some((x, y, w)) = self.day_cell(&d, g, day) else {
                continue;
            };
            if !across {
                buf.set_string(x - 2, y, format!("{:>2}", day.day), ink);
            }
            match d.figure(day) {
                Some(v) => {
                    let glyph = shades[level(v)];
                    for dx in 0..w {
                        buf[(x + dx, y)]
                            .set_symbol(glyph)
                            .set_fg(t(color))
                            .set_bg(t(inks.ground));
                    }
                }
                None => {
                    buf.set_string(x, y, glyphs.missing, quiet);
                }
            }
        }
    }
}
