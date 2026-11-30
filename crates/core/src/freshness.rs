//! Freshness, from sokkel-design `parts/freshness`.
//!
//! How fresh a reading is: Live while it is just in, then `3 s ago`, `2 min ago`, quieter once
//! stale and in the warning tone once lost. The app hands it the reading's time and the moment to
//! count from, both in milliseconds since the epoch, and draws it again as its clock moves
//! ([`Freshness::period`] says how often).
//!
//! In cells (the spec has no `cells` note; sokkel-tui's reading, proposal c15) it is one row: the
//! dot in one column (6 px rounds up to one), a column (6 px), then the words in the help role.
//! Live's dot is `status-dot` in `good`; lost's in `warning`; stale's is hollow (`dot_hollow`) in
//! `faint`, its edge; recent has none, so its words start where the dot would stand. The live
//! pulse is not drawn: a cell does not breathe without a blend. The tooltip, `Updated` and the
//! reading's time, is the status line's ([`Freshness::tip`]), from the time the app writes.

use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// A number with its thousands grouped, as the spec's samples write one (`1,200`).
pub(crate) fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (k, c) in s.chars().enumerate() {
        if k > 0 && (s.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How old a reading is, against the thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreshnessState {
    /// Younger than the live threshold.
    Live,
    /// Heard from a while ago.
    Recent,
    /// Getting old: quieter.
    Stale,
    /// Too old to trust, or never heard from: the warning tone.
    Lost,
}

impl FreshnessState {
    fn key(self) -> &'static str {
        match self {
            FreshnessState::Live => "live",
            FreshnessState::Recent => "rest",
            FreshnessState::Stale => "stale",
            FreshnessState::Lost => "lost",
        }
    }
}

/// Freshness's words, with sokkel-ui's English defaults; `{count}` and `{time}` written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshnessWords {
    pub live: String,
    pub never: String,
    pub seconds: String,
    pub minutes: String,
    pub hours: String,
    pub days: String,
    pub updated: String,
}

impl Default for FreshnessWords {
    fn default() -> FreshnessWords {
        FreshnessWords {
            live: "Live".into(),
            never: "No data".into(),
            seconds: "{count} s ago".into(),
            minutes: "{count} min ago".into(),
            hours: "{count} h ago".into(),
            days: "{count} d ago".into(),
            updated: "Updated {time}".into(),
        }
    }
}

/// A freshness mark. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct Freshness<'a> {
    look: &'a Look,
    at: Option<u64>,
    now: u64,
    thresholds: (u64, u64, u64),
    dot: bool,
    time: Option<String>,
    words: FreshnessWords,
}

impl<'a> Freshness<'a> {
    /// A reading that came at `at` (none for no reading), counted from `now`, both in ms since the
    /// epoch.
    pub fn new(look: &'a Look, at: Option<u64>, now: u64) -> Freshness<'a> {
        Freshness {
            look,
            at,
            now,
            thresholds: (5_000, 60_000, 300_000),
            dot: true,
            time: None,
            words: FreshnessWords::default(),
        }
    }

    /// The live, stale and lost thresholds, in ms of age.
    pub fn thresholds(mut self, live: u64, stale: u64, lost: u64) -> Self {
        self.thresholds = (live, stale, lost);
        self
    }

    /// The dot before the words, on by default.
    pub fn dot(mut self, on: bool) -> Self {
        self.dot = on;
        self
    }

    /// The reading's time as the app writes it (`12:44:11`, its date too once a day old), for
    /// the tip.
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = Some(time.into());
        self
    }

    pub fn words(mut self, words: FreshnessWords) -> Self {
        self.words = words;
        self
    }

    /// The reading's age in ms; none with no reading. A reading from the future is just in.
    pub fn age(&self) -> Option<u64> {
        self.at.map(|at| self.now.saturating_sub(at))
    }

    pub fn state(&self) -> FreshnessState {
        let (live, stale, lost) = self.thresholds;
        match self.age() {
            None => FreshnessState::Lost,
            Some(a) if a < live => FreshnessState::Live,
            Some(a) if a < stale => FreshnessState::Recent,
            Some(a) if a < lost => FreshnessState::Stale,
            Some(_) => FreshnessState::Lost,
        }
    }

    /// Its words: Live, the largest whole unit with ago, or No data.
    pub fn text(&self) -> String {
        let Some(age) = self.age() else {
            return self.words.never.clone();
        };
        if self.state() == FreshnessState::Live {
            return self.words.live.clone();
        }
        let s = age / 1000;
        let (count, form) = if s < 60 {
            (s, &self.words.seconds)
        } else if s < 3600 {
            (s / 60, &self.words.minutes)
        } else if s < 86_400 {
            (s / 3600, &self.words.hours)
        } else {
            (s / 86_400, &self.words.days)
        };
        form.replace("{count}", &grouped(count))
    }

    /// How often the app should draw it again, in ms (`layout.clockLive`): each second under a
    /// minute old, each 5 s under an hour, each minute after.
    pub fn period(&self) -> u64 {
        match self.age() {
            Some(a) if a < 60_000 => 1_000,
            Some(a) if a < 3_600_000 => 5_000,
            _ => 60_000,
        }
    }

    fn shows_dot(&self) -> bool {
        self.dot && self.state() != FreshnessState::Recent
    }

    /// Its columns: the dot and its gap where it shows, and the words.
    pub fn width(&self) -> u16 {
        text::width(&self.text()) as u16 + if self.shows_dot() { 2 } else { 0 }
    }

    /// What its tooltip says, for the status line: `Updated` and the reading's time, where the app
    /// wrote one.
    pub fn tip(&self) -> Option<String> {
        let time = self.time.as_ref()?;
        self.at?;
        Some(self.words.updated.replace("{time}", time))
    }

    /// The words' ink and the dot (its glyph and color), as the paints give them.
    fn colors(&self) -> (Rgba, Option<(&'static str, Rgba)>) {
        let look = self.look;
        let state = self.state();
        let words = format!("freshness.base.{}.words", state.key());
        let ink = look
            .paint(&words, "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let g = look.glyphs();
        let dot_key = format!("freshness.base.{}.dot", state.key());
        let dot = match state {
            FreshnessState::Recent => None,
            FreshnessState::Stale => Some((
                g.dot_hollow,
                look.paint(&dot_key, "edge").unwrap_or_else(|| look.color("faint")),
            )),
            FreshnessState::Live => Some((
                g.status_dot,
                look.paint(&dot_key, "ground").unwrap_or_else(|| look.color("good")),
            )),
            FreshnessState::Lost => Some((
                g.status_dot,
                look.paint(&dot_key, "ground").unwrap_or_else(|| look.color("warning")),
            )),
        };
        (ink, dot)
    }
}

impl Widget for &Freshness<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let (ink, dot) = self.colors();
        let mut x = area.x;
        if let (true, Some((g, c))) = (self.shows_dot(), dot) {
            buf[(x, area.y)].set_symbol(g).set_fg(t(c));
            x += 2;
        }
        let room = area.right().saturating_sub(x) as usize;
        buf.set_stringn(x, area.y, self.text(), room, TextRole::Help.style(look).fg(t(ink)));
    }
}

impl Widget for Freshness<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}
