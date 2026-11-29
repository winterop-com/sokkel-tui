//! Meter, from sokkel-design `parts/meter` (preview).
//!
//! How much of something there is on a known scale, as a bar: a disk filled, a quota used. With
//! bounds the bar takes a tone: good, warning or critical.
//!
//! In cells (the part carries no `cells` note yet; sokkel-tui's reading, in its proposal, c9) it is
//! two rows: the label in the label role at the start and the value at the end, a column at least
//! between them, then the track across the whole width. The track is `rule-heavy`, as the stat
//! tile's meter is: the indicator's ground from the start as far as the value goes, the track's
//! `muted` ground past it. Without color the track past the value is the light `rule`, so the
//! share still shows.

use crate::look::{Depth, Look};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// Which end of the scale is good (`optimum`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Optimum {
    /// A fuller bar reads worse: a disk filling.
    #[default]
    Low,
    /// A fuller bar reads better: a battery left.
    High,
}

/// The tone a value takes against its bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterState {
    /// No bounds: the bar in primary.
    Rest,
    Good,
    Warning,
    Critical,
}

impl MeterState {
    fn key(self) -> &'static str {
        match self {
            MeterState::Rest => "rest",
            MeterState::Good => "good",
            MeterState::Warning => "warning",
            MeterState::Critical => "critical",
        }
    }
}

/// A meter. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct Meter<'a> {
    look: &'a Look,
    label: String,
    value: f64,
    min: f64,
    max: f64,
    low: Option<f64>,
    high: Option<f64>,
    optimum: Optimum,
    format: Option<String>,
}

impl<'a> Meter<'a> {
    /// `label` says what is measured; `value` on the scale 0 to 100 unless [`Meter::range`] says.
    pub fn new(look: &'a Look, label: impl Into<String>, value: f64) -> Meter<'a> {
        Meter {
            look,
            label: label.into(),
            value,
            min: 0.0,
            max: 100.0,
            low: None,
            high: None,
            optimum: Optimum::Low,
            format: None,
        }
    }

    /// The scale's start and end.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// Where the scale stops being good (`low`) and where it turns critical (`high`).
    pub fn bounds(mut self, low: Option<f64>, high: Option<f64>) -> Self {
        self.low = low;
        self.high = high;
        self
    }

    pub fn optimum(mut self, optimum: Optimum) -> Self {
        self.optimum = optimum;
        self
    }

    /// The value as the app writes it (`42 of 64 GB`); a whole percent of the scale by default.
    pub fn value_words(mut self, words: impl Into<String>) -> Self {
        self.format = Some(words.into());
        self
    }

    /// The share of the scale the value covers, 0 to 1.
    pub fn share(&self) -> f64 {
        let span = self.max - self.min;
        if span <= 0.0 {
            return 0.0;
        }
        ((self.value - self.min) / span).clamp(0.0, 1.0)
    }

    /// Its tone: none without bounds; else good up to `low`, warning between, critical past
    /// `high` (turned around with [`Optimum::High`]).
    pub fn state(&self) -> MeterState {
        if self.low.is_none() && self.high.is_none() {
            return MeterState::Rest;
        }
        let v = self.value;
        let (low, high) = (self.low, self.high);
        match self.optimum {
            Optimum::Low => {
                if high.is_some_and(|h| v > h) {
                    MeterState::Critical
                } else if low.is_none_or(|l| v <= l) {
                    MeterState::Good
                } else {
                    MeterState::Warning
                }
            }
            Optimum::High => {
                if low.is_some_and(|l| v < l) {
                    MeterState::Critical
                } else if high.is_none_or(|h| v >= h) {
                    MeterState::Good
                } else {
                    MeterState::Warning
                }
            }
        }
    }

    /// The value's words: the app's, else the share as a whole percent.
    pub fn value_text(&self) -> String {
        self.format
            .clone()
            .unwrap_or_else(|| format!("{}%", (self.share() * 100.0).round() as i64))
    }

    /// Rows it takes: the label line and the track.
    pub fn height(&self) -> u16 {
        2
    }
}

impl Widget for Meter<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let state = self.state();
        let paint =
            |piece: &str, st: MeterState, field: &str| look.paint(&format!("meter.base.{}.{piece}", st.key()), field);

        // The label line: the label at the start, the value at the end, cut short before the value.
        let value = self.value_text();
        let value_ink = paint("value", state, "ink")
            .or_else(|| paint("value", MeterState::Rest, "ink"))
            .unwrap_or_else(|| look.color("muted-foreground"));
        let value_role = if state == MeterState::Critical {
            TextRole::Label
        } else {
            TextRole::Body
        };
        let vw = (text::width(&value) as u16).min(area.width);
        let label_room = area.width.saturating_sub(vw + 1);
        let label = text::truncate(&self.label, label_room as usize, glyphs.ellipsis);
        buf.set_string(
            area.x,
            area.y,
            label,
            TextRole::Label.style(look).fg(look.token("foreground")),
        );
        buf.set_string(
            area.right() - vw,
            area.y,
            &value,
            value_role.style(look).fg(t(value_ink)),
        );

        if area.height < 2 {
            return;
        }
        // The track: the indicator as far as the share goes, the track past it.
        let y = area.y + 1;
        let w = area.width;
        let filled = (self.share() * w as f64).round() as u16;
        let ind = paint("indicator", state, "ground").unwrap_or_else(|| look.color("primary"));
        let track = paint("track", MeterState::Rest, "ground").unwrap_or_else(|| look.color("muted"));
        let bare = look.depth() == Depth::None;
        for k in 0..w {
            let (g, c) = if k < filled {
                (glyphs.heavy_rule, ind)
            } else if bare {
                (glyphs.rule, track)
            } else {
                (glyphs.heavy_rule, track)
            };
            buf[(area.x + k, y)].set_symbol(g).set_style(Style::new().fg(t(c)));
        }
    }
}
