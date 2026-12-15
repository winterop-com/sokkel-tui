//! Countdown, from sokkel-design `parts/countdown` (preview).
//!
//! The time left before a deadline: a bar (or a small ring) that empties from `start` to `end`, and
//! the time left as a clock writes it (`0:42`, `9:05`, `1:02:03`), in the critical tone for its
//! last `critical` seconds and quiet once the time is up, when it says so and is heard once
//! ([`Countdown::expired`], `onExpire`). The app gives the two moments and the moment to draw it at
//! ([`Countdown::now`], its clock's, as the runtime's tick gives it); the part keeps no clock.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c71):
//!
//! - `bar`: two rows with no blank row between them (6 px): the label in the body role in
//!   `muted-foreground` at the start, cut with the ellipsis, and the time at the end, a column at
//!   least between them (12 px); then the bar across the width as the meter's track is drawn
//!   (proposal c9): `rule-heavy` in the fill's ground from the start as far as the share left, in
//!   the track's `muted` past it; without color the track past it is the light `rule`. Ended, the
//!   bar is all track.
//! - `ring`: one row: the ring in one cell, a column (8 px), the label cut, a column, the time. A
//!   16 px ring is two columns of one row; a cell draws it as one glyph by the share left, empty,
//!   a quarter, a half, three quarters or full (sokkel-tui's own glyphs until glyphs.json holds
//!   them, ASCII `o . : + @`), in the fill's ground as its ink, and the track's while empty. A
//!   share above none draws a quarter at least and one below all three quarters at most, so the
//!   ring is full only at the start and empty only at the end.
//! - The time is the body role (500 is not bold in a cell), its ink by the state: `foreground`,
//!   `critical-ink` in the last critical seconds, `muted-foreground` with words.ended once over.
//! - A terminal has no progressbar role: [`Countdown::said`] is the value text (words.left with
//!   the time, or words.ended), for the status line where the app says it.

use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The words a countdown says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountdownWords {
    /// `countdown.left`: the value text while time is left, `{remaining}` written in.
    pub left: String,
    /// `countdown.ended`: in place of the time once it is up.
    pub ended: String,
}

impl Default for CountdownWords {
    fn default() -> CountdownWords {
        CountdownWords {
            left: "{remaining} left".into(),
            ended: "Time is up".into(),
        }
    }
}

impl CountdownWords {
    /// A word by its message id (`countdown.left`), or by its key alone.
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("countdown.").unwrap_or(id) {
            "left" => &self.left,
            "ended" => &self.ended,
            _ => return None,
        })
    }
}

/// Its shape: a bar under the label and the time, or a small ring before them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountdownShape {
    #[default]
    Bar,
    Ring,
}

/// Where it stands: time left, its last critical seconds, or over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownTone {
    Rest,
    Critical,
    Ended,
}

impl CountdownTone {
    fn key(self) -> &'static str {
        match self {
            CountdownTone::Rest => "rest",
            CountdownTone::Critical => "critical",
            CountdownTone::Ended => "ended",
        }
    }
}

/// A moment in milliseconds since the epoch, from milliseconds written out or an ISO 8601 instant
/// (`2026-12-15T10:00:00Z`); None for one that does not read.
pub fn countdown_ms(time: &str) -> Option<i64> {
    let time = time.trim();
    if let Ok(ms) = time.parse::<i64>() {
        return Some(ms);
    }
    time.parse::<jiff::Timestamp>().ok().map(|t| t.as_millisecond())
}

/// Whole seconds as a clock writes a span: `0:42`, `9:05`, `1:02:03`.
pub fn countdown_text(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let rest = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else {
        format!("{minutes}:{rest:02}")
    }
}

/// Where a countdown stands at `now`: the whole seconds left, rounded up, and the share of its span
/// still left, 0 to 1.
pub fn countdown_at(start: i64, end: i64, now: i64) -> (u64, f64) {
    let left = (end - now).max(0);
    let span = end - start;
    let seconds = (left as u64).div_ceil(1000);
    let share = if span > 0 {
        (left as f64 / span as f64).min(1.0)
    } else if left > 0 {
        1.0
    } else {
        0.0
    };
    (seconds, share)
}

/// What a countdown keeps between frames: the end it has said is over, so `onExpire` is heard once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CountdownState {
    told: Option<i64>,
}

impl CountdownState {
    pub fn new() -> CountdownState {
        CountdownState::default()
    }
}

/// A countdown. Build it each frame with the app's clock and draw it.
#[derive(Debug, Clone)]
pub struct Countdown<'a> {
    look: &'a Look,
    start: i64,
    end: i64,
    now: i64,
    critical: u64,
    label: Option<String>,
    shape: CountdownShape,
    words: CountdownWords,
}

impl<'a> Countdown<'a> {
    /// From `start` (the bar full) to `end` (empty), both in milliseconds since the epoch, drawn at
    /// `start` until [`Countdown::now`] says the moment.
    pub fn new(look: &'a Look, start: i64, end: i64) -> Countdown<'a> {
        Countdown {
            look,
            start,
            end,
            now: start,
            critical: 10,
            label: None,
            shape: CountdownShape::Bar,
            words: CountdownWords::default(),
        }
    }

    /// The moment to draw it at, in milliseconds since the epoch: the app's clock this frame.
    pub fn now(mut self, now: i64) -> Self {
        self.now = now;
        self
    }

    /// The seconds before the end from which it is in the critical tone (10 by default).
    pub fn critical(mut self, seconds: u64) -> Self {
        self.critical = seconds;
        self
    }

    /// What it counts down to, before the time (`Offer ends`, `Code works for`).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    pub fn shape(mut self, shape: CountdownShape) -> Self {
        self.shape = shape;
        self
    }

    pub fn words(mut self, words: CountdownWords) -> Self {
        self.words = words;
        self
    }

    /// The whole seconds left and the share of the span left.
    pub fn at(&self) -> (u64, f64) {
        countdown_at(self.start, self.end.max(self.start), self.now)
    }

    pub fn tone(&self) -> CountdownTone {
        let (seconds, _) = self.at();
        if seconds == 0 {
            CountdownTone::Ended
        } else if seconds <= self.critical {
            CountdownTone::Critical
        } else {
            CountdownTone::Rest
        }
    }

    /// The time as it is drawn: the clock's, or words.ended once over.
    pub fn time_text(&self) -> String {
        match self.tone() {
            CountdownTone::Ended => self.words.ended.clone(),
            _ => countdown_text(self.at().0),
        }
    }

    /// The value text a progressbar says: words.left with the time, or words.ended.
    pub fn said(&self) -> String {
        match self.tone() {
            CountdownTone::Ended => self.words.ended.clone(),
            _ => self.words.left.replace("{remaining}", &countdown_text(self.at().0)),
        }
    }

    /// `onExpire`: true once when the time has run out (at once when it has already), for each
    /// end it is given.
    pub fn expired(&self, state: &mut CountdownState) -> bool {
        if self.tone() != CountdownTone::Ended || state.told == Some(self.end) {
            return false;
        }
        state.told = Some(self.end);
        true
    }

    /// The rows it takes: two as a bar, one as a ring.
    pub fn height(&self) -> u16 {
        match self.shape {
            CountdownShape::Bar => 2,
            CountdownShape::Ring => 1,
        }
    }

    fn ink(&self, piece: &str, field: &str, tone: CountdownTone, token: &str) -> Rgba {
        self.look
            .paint(&format!("countdown.base.{}.{piece}", tone.key()), field)
            .unwrap_or_else(|| self.look.color(token))
    }
}

impl Widget for Countdown<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &Countdown<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let tone = self.tone();
        let (_, share) = self.at();
        let time = self.time_text();
        let time_ink = match tone {
            CountdownTone::Rest => self.ink("time", "ink", tone, "foreground"),
            CountdownTone::Critical => self.ink("time", "ink", tone, "critical-ink"),
            CountdownTone::Ended => self.ink("time", "ink", tone, "muted-foreground"),
        };
        let time_style = TextRole::Body.style(look).fg(t(time_ink));
        let label_ink = self.ink("label", "ink", CountdownTone::Rest, "muted-foreground");
        let label_style = TextRole::Body.style(look).fg(t(label_ink));
        let fill = if tone == CountdownTone::Critical {
            self.ink("fill", "ground", tone, "critical")
        } else {
            self.ink("fill", "ground", CountdownTone::Rest, "primary")
        };
        let track = self.ink("track", "ground", CountdownTone::Rest, "muted");
        let tw = text::width(&time) as u16;
        match self.shape {
            CountdownShape::Bar => {
                let y = area.y;
                let tw = tw.min(area.width);
                buf.set_stringn(area.right() - tw, y, &time, tw as usize, time_style);
                if let Some(label) = &self.label {
                    let room = area.width.saturating_sub(tw + 1) as usize;
                    buf.set_string(area.x, y, text::truncate(label, room, glyphs.ellipsis), label_style);
                }
                if area.height < 2 {
                    return;
                }
                let y = area.y + 1;
                let filled = if tone == CountdownTone::Ended {
                    0
                } else {
                    (share * area.width as f64).round() as u16
                };
                let bare = look.depth() == Depth::None;
                for k in 0..area.width {
                    let (g, c) = if k < filled {
                        (glyphs.heavy_rule, fill)
                    } else if bare {
                        (glyphs.rule, track)
                    } else {
                        (glyphs.heavy_rule, track)
                    };
                    buf[(area.x + k, y)].set_symbol(g).set_style(Style::new().fg(t(c)));
                }
            }
            CountdownShape::Ring => {
                let level = if tone == CountdownTone::Ended || share <= 0.0 {
                    0
                } else if share >= 1.0 {
                    4
                } else {
                    ((share * 4.0).round() as usize).clamp(1, 3)
                };
                let ink = if level == 0 { track } else { fill };
                let y = area.y;
                buf[(area.x, y)]
                    .set_symbol(glyphs.ring_levels[level])
                    .set_style(Style::new().fg(t(ink)));
                let mut x = area.x + 2;
                if let Some(label) = &self.label {
                    let room = area.right().saturating_sub(x + tw + 1) as usize;
                    if room > 0 {
                        let cut = text::truncate(label, room, glyphs.ellipsis);
                        buf.set_string(x, y, &cut, label_style);
                        x += text::width(&cut) as u16 + 1;
                    }
                }
                if x < area.right() {
                    buf.set_stringn(x, y, &time, (area.right() - x) as usize, time_style);
                }
            }
        }
    }
}
