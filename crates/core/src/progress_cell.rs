//! Progress cell, from sokkel-design `parts/progress-cell`.
//!
//! How far a thing with counted steps has come, small enough for a table's cell: a bar on its track
//! and the count after it (`2/3`). As its spec's `cells` note reads it, one row: the track in
//! `rule-heavy` across what the count leaves, the indicator's ground from the start over the share
//! done (whole columns), the track's past it; a column; then `done/total` right-aligned in its room
//! of `countChars` columns. Without color the track past the share is the light `rule`, so the
//! share still reads; in sixteen colors too, where `muted` draws no dim fill.
//!
//! Partial in `primary` (or `good` with [`ProgressTone::Good`]), `good` once every step is done,
//! `critical` when failed; the count in `muted-foreground`, `faint` with nothing done and
//! `critical-ink` when failed. A quiet cell (a row no longer going) draws each piece in its faded
//! form, `faded.quiet`, where the contract resolves one; a piece it resolves none for keeps its
//! color, dimmed (proposal c118). A terminal has no progressbar role: the count is what is read,
//! and [`ProgressCell::say`] gives the value's words (`2 of 3`) for the status line.

use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The indicator's paint while partial (`tone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProgressTone {
    /// As a progress bar fills.
    #[default]
    Primary,
    /// For a table where every step done is a good thing.
    Good,
}

/// How a cell stands for its count: failed wins, then done (every step of at least one), then
/// nothing done, then the tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressState {
    Rest,
    Good,
    Done,
    Zero,
    Failed,
}

impl ProgressState {
    pub fn key(self) -> &'static str {
        match self {
            ProgressState::Rest => "rest",
            ProgressState::Good => "good",
            ProgressState::Done => "done",
            ProgressState::Zero => "zero",
            ProgressState::Failed => "failed",
        }
    }
}

/// The words a progress cell says, with the catalog's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressWords {
    /// Its name (`progressRing.label`).
    pub label: String,
    /// Its value (`downloadButton.progress`): `{count} of {total}`.
    pub value: String,
}

impl Default for ProgressWords {
    fn default() -> ProgressWords {
        ProgressWords {
            label: "Progress".into(),
            value: "{count} of {total}".into(),
        }
    }
}

/// The steps done, whole, from 0 up to the total; a total under 1 has none.
pub fn progress_done(value: i64, max: i64) -> i64 {
    if max <= 0 { 0 } else { value.clamp(0, max) }
}

/// The share of the steps done, 0 to 1, which a column of progress cells sorts by
/// ([`crate::Cell::sort_by`]): 1 of 2 before 7 of 12 before 2 of 3, a thing with no steps as 0.
pub fn progress_share(value: i64, max: i64) -> f64 {
    if max <= 0 {
        0.0
    } else {
        progress_done(value, max) as f64 / max as f64
    }
}

/// The count's room in figures: `max/max` written out, so cells with the same total line their
/// bars up.
pub fn progress_count_chars(max: i64) -> u16 {
    max.max(0).to_string().len() as u16 * 2 + 1
}

/// A progress cell. Build it each frame and draw it into one row.
#[derive(Debug, Clone)]
pub struct ProgressCell<'a> {
    look: &'a Look,
    value: i64,
    max: i64,
    tone: ProgressTone,
    failed: bool,
    quiet: bool,
    count_chars: Option<u16>,
    words: ProgressWords,
}

impl<'a> ProgressCell<'a> {
    /// `value` steps done of `max`; past `max` it reads as `max`, under 0 as 0.
    pub fn new(look: &'a Look, value: i64, max: i64) -> ProgressCell<'a> {
        ProgressCell {
            look,
            value,
            max,
            tone: ProgressTone::Primary,
            failed: false,
            quiet: false,
            count_chars: None,
            words: ProgressWords::default(),
        }
    }

    pub fn tone(mut self, tone: ProgressTone) -> Self {
        self.tone = tone;
        self
    }

    /// It stopped where it failed: the indicator in `critical`, the count in `critical-ink`.
    pub fn failed(mut self, on: bool) -> Self {
        self.failed = on;
        self
    }

    /// A row no longer going: every piece in its faded form.
    pub fn quiet(mut self, on: bool) -> Self {
        self.quiet = on;
        self
    }

    /// The count's least width in figures: the widest count the column holds (`12/12` is 5).
    pub fn count_chars(mut self, chars: u16) -> Self {
        self.count_chars = Some(chars);
        self
    }

    pub fn words(mut self, words: ProgressWords) -> Self {
        self.words = words;
        self
    }

    /// The steps done, as the cell reads them.
    pub fn done(&self) -> i64 {
        progress_done(self.value, self.max)
    }

    /// The steps in all, as the cell reads them: none under 1.
    pub fn total(&self) -> i64 {
        self.max.max(0)
    }

    /// The share done, 0 to 1: what a column of them sorts by.
    pub fn share(&self) -> f64 {
        progress_share(self.value, self.max)
    }

    pub fn state(&self) -> ProgressState {
        if self.failed {
            return ProgressState::Failed;
        }
        let (done, total) = (self.done(), self.total());
        if total > 0 && done == total {
            ProgressState::Done
        } else if done == 0 {
            ProgressState::Zero
        } else if self.tone == ProgressTone::Good {
            ProgressState::Good
        } else {
            ProgressState::Rest
        }
    }

    /// The count as drawn: `done/total`.
    pub fn count(&self) -> String {
        format!("{}/{}", self.done(), self.total())
    }

    /// The count's room in columns: `countChars`, else `max/max`'s, never less than the count.
    pub fn count_width(&self) -> u16 {
        let own = text::width(&self.count()) as u16;
        self.count_chars
            .unwrap_or_else(|| progress_count_chars(self.max))
            .max(own)
    }

    /// The least width it takes: the track's least (`trackMinWidth`), a column and the count.
    pub fn least_width(&self) -> u16 {
        crate::cells::cols(48.0) + 1 + self.count_width()
    }

    /// What it says for a reader (the status line): its value's words, `2 of 3`.
    pub fn say(&self) -> String {
        let n = |v: i64| crate::chat::thousands(v as u64);
        self.words
            .value
            .replace("{count}", &n(self.done()))
            .replace("{total}", &n(self.total()))
    }

    /// Its name for a reader (`Progress`).
    pub fn label(&self) -> &str {
        &self.words.label
    }

    /// A piece's color in its state: its `faded.quiet` form while quiet where the contract
    /// resolves one, with whether it must be dimmed (quiet with no faded form).
    fn piece(&self, piece: &str, field: &str, fallback: &str) -> (Rgba, bool) {
        let key = format!("progress-cell.base.{}.{piece}", self.state().key());
        if self.quiet {
            return match self.look.faded_as(&key, field, "quiet") {
                Some(c) => (c, false),
                None => (self.plain(&key, field, fallback), true),
            };
        }
        (self.plain(&key, field, fallback), false)
    }

    fn plain(&self, key: &str, field: &str, fallback: &str) -> Rgba {
        let look = self.look;
        let c = if field == "ground" {
            look.fill_ink(key)
        } else {
            look.paint(key, field)
        };
        c.unwrap_or_else(|| look.color(fallback))
    }
}

impl Widget for &ProgressCell<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let y = area.y;
        let state = self.state();
        let dim = |s: Style, d: bool| if d { s.add_modifier(Modifier::DIM) } else { s };

        // The count at the row's end, right-aligned in its room.
        let count = self.count();
        let cw = self.count_width().min(area.width);
        let count_fallback = match state {
            ProgressState::Zero => "faint",
            ProgressState::Failed => "critical-ink",
            _ => "muted-foreground",
        };
        let (ink, d) = self.piece("count", "ink", count_fallback);
        let own = (text::width(&count) as u16).min(cw);
        let cx = area.right() - own;
        buf.set_stringn(
            cx,
            y,
            &count,
            own as usize,
            dim(TextRole::Body.style(look).fg(t(ink)), d),
        );

        // The track in what the count leaves, a column before it.
        let tw = area.width.saturating_sub(cw + 1);
        if tw == 0 {
            return;
        }
        let filled = if state == ProgressState::Zero {
            0
        } else {
            ((self.share() * tw as f64).round() as u16).min(tw)
        };
        let ind_fallback = match state {
            ProgressState::Good | ProgressState::Done => "good",
            ProgressState::Failed => "critical",
            _ => "primary",
        };
        let (ind, di) = self.piece("indicator", "ground", ind_fallback);
        let (track, dt) = {
            // The track is rest's piece in every state.
            let me = ProgressCell {
                failed: false,
                tone: ProgressTone::Primary,
                value: 1,
                max: 2,
                ..self.clone()
            };
            me.piece("track", "ground", "muted")
        };
        // In sixteen colors `muted` is no dim fill, so the track past the share is its light rule,
        // as the bar gauge's and the stat tile's meter's are.
        let sixteen = look.depth() == Depth::Ansi16;
        let bare = look.depth() == Depth::None || sixteen;
        for k in 0..tw {
            let (g, c, d) = if k < filled {
                (glyphs.heavy_rule, ind, di)
            } else if bare {
                (glyphs.rule, track, dt)
            } else {
                (glyphs.heavy_rule, track, dt)
            };
            buf[(area.x + k, y)]
                .set_symbol(g)
                .set_style(dim(Style::new().fg(t(c)), d));
        }
    }
}
