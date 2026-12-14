//! AlertTicker, from sokkel-design `parts/alert-ticker`.
//!
//! The latest alerts in one strip, one at a time: a dot in the alert's tone, its words cut short,
//! when it happened, and its place among the alerts at the end. It moves on each interval and
//! starts over after the last; it holds still while paused, under the pointer, with focus in it,
//! and with one alert or none. The app drives the clock: it hands [`AlertTicker::tick`] its `now`
//! in ms each frame, and the ticker says when it moved on.
//!
//! In cells (the spec has no `cells` note; sokkel-tui's reading, proposal c15):
//! - One row (40 px is a bar), on `card`, its `border-strong` edge drawn as `edge-start` and
//!   `edge-end` at its ends as a one-row control's is (T3), padded a column (12 px) inside them.
//! - The item: the dot (8 px, one column), a column (8 px), an icon and a column where it has
//!   one, then the words in the sm role, cut with the ellipsis. When (xs, `muted-foreground`) and
//!   the place (`2 of 5`, xs, `faint`) stand at the strip's end a column apart (12 px), never cut;
//!   the words give way first, then when, then the place.
//! - The dot: `status-dot` in the tone's mark; quiet's is hollow (`dot_hollow`) in `faint`. The
//!   critical pulse is not drawn: a cell does not breathe without a blend.
//! - The slide: the next alert does not rise 8 px (a row cannot hold part of a row). For
//!   `motion-base` after it takes the place, its words step in from the start a column at a
//!   time, never blended, as the app's clock moves; the first frame is always at rest. Where
//!   motion is reduced ([`AlertTicker::reduced_motion`]) it still moves on every interval, the
//!   next alert swapped in place whole, with no step (contract 0.41.5).
//! - With an alert that acts ([`AlertTicker::selectable`]), keyboard focus is `focus-ring-start`
//!   and `focus-ring-end` in `ring` in the pad cell before the dot and the cell after the words
//!   (T4), inside the strip; hover inks the words in `foreground`. The whole alert is said in the
//!   status line while it has focus ([`AlertTicker::tip`]).

use crate::freshness::grouped;
use crate::keys::{KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::table::StatusTone;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// One alert in the strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub id: String,
    pub text: String,
    /// Its tone: info when it names none.
    pub tone: StatusTone,
    /// When it happened, as the app writes it (`2 min ago`).
    pub when: Option<String>,
    /// A glyph after the dot.
    pub icon: Option<String>,
}

impl Alert {
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Alert {
        Alert {
            id: id.into(),
            text: text.into(),
            tone: StatusTone::Info,
            when: None,
            icon: None,
        }
    }

    pub fn tone(mut self, tone: StatusTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn when(mut self, when: impl Into<String>) -> Self {
        self.when = Some(when.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// The ticker's words, with sokkel-ui's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickerWords {
    pub empty: String,
    /// `{index}` (the place, from 1) and `{count}` written in.
    pub position: String,
}

impl Default for TickerWords {
    fn default() -> TickerWords {
        TickerWords {
            empty: "No alerts".into(),
            position: "{index} of {count}".into(),
        }
    }
}

/// What lives between frames: the alert shown and since when, focus and the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TickerState {
    /// The alert shown, from zero (`index`, `defaultIndex`).
    pub index: usize,
    /// When it took its place, in the app's ms; none until the ticker first moved, so the first
    /// frame is at rest.
    pub since: Option<u64>,
    /// When the shown alert's interval started counting.
    pub shown_at: Option<u64>,
    /// Keyboard focus on the alert (with `selectable`).
    pub focused: bool,
    /// The pointer over the strip.
    pub hovered: bool,
    area: Rect,
}

impl TickerState {
    /// Where the strip was last drawn.
    pub fn area(&self) -> Rect {
        self.area
    }
}

/// What a key, the pointer or the clock did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TickerEvent {
    Ignored,
    /// The ticker moved on to this alert (`onIndexChange`).
    Moved(usize),
    /// The hover changed.
    Hover,
    /// The alert shown was pressed, by its id (`onSelect`).
    Select(String),
}

/// An alert ticker. Build it each frame; tick it with the app's clock, then draw it.
#[derive(Debug, Clone)]
pub struct AlertTicker<'a> {
    look: &'a Look,
    items: Vec<Alert>,
    label: String,
    interval: i64,
    paused: bool,
    selectable: bool,
    reduced_motion: bool,
    now: u64,
    words: TickerWords,
}

impl<'a> AlertTicker<'a> {
    /// The alerts, the latest first.
    pub fn new(look: &'a Look, items: impl IntoIterator<Item = Alert>) -> AlertTicker<'a> {
        AlertTicker {
            look,
            items: items.into_iter().collect(),
            label: String::new(),
            interval: 5000,
            paused: false,
            selectable: false,
            reduced_motion: false,
            now: 0,
            words: TickerWords::default(),
        }
    }

    /// What the strip shows, for the status line's tip.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// How long each alert is shown, in ms; 0 or less holds it.
    pub fn interval(mut self, ms: i64) -> Self {
        self.interval = ms;
        self
    }

    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// The alert shown acts (`onSelect`): a stop, Enter and Space press it.
    pub fn selectable(mut self, on: bool) -> Self {
        self.selectable = on;
        self
    }

    /// Motion reduced, as the app's setting or the reader's says: it still moves on every
    /// interval, the next alert swapped in place without the stepped slide. It holds still only
    /// while paused, under the pointer, with focus in it, or with fewer than two alerts.
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced_motion = on;
        self
    }

    /// The app's clock, in ms: what the slide is drawn at.
    pub fn now(mut self, now: u64) -> Self {
        self.now = now;
        self
    }

    pub fn words(mut self, words: TickerWords) -> Self {
        self.words = words;
        self
    }

    pub fn items(&self) -> &[Alert] {
        &self.items
    }

    /// Whether it holds the alert shown: paused, under the pointer, with focus, with fewer than
    /// two alerts, or an interval of 0 or less.
    pub fn held(&self, state: &TickerState) -> bool {
        self.paused || state.hovered || state.focused || self.items.len() < 2 || self.interval <= 0
    }

    /// The alert shown: the state's, kept within the alerts.
    pub fn shown(&self, state: &TickerState) -> Option<&Alert> {
        if self.items.is_empty() {
            return None;
        }
        self.items.get(state.index % self.items.len())
    }

    /// The place words: `2 of 5`, with two alerts or more.
    pub fn position(&self, state: &TickerState) -> Option<String> {
        let n = self.items.len();
        (n >= 2).then(|| {
            self.words
                .position
                .replace("{index}", &grouped((state.index % n) as u64 + 1))
                .replace("{count}", &grouped(n as u64))
        })
    }

    /// The app's clock moved to `now`: move on to the next alert once the interval has passed,
    /// unless held. A held ticker starts its interval over when it lets go.
    pub fn tick(&self, state: &mut TickerState, now: u64) -> TickerEvent {
        if !self.items.is_empty() && state.index >= self.items.len() {
            state.index %= self.items.len();
        }
        if self.held(state) {
            state.shown_at = None;
            return TickerEvent::Ignored;
        }
        let Some(at) = state.shown_at else {
            state.shown_at = Some(now);
            return TickerEvent::Ignored;
        };
        if now.saturating_sub(at) < self.interval as u64 {
            return TickerEvent::Ignored;
        }
        state.index = (state.index + 1) % self.items.len();
        state.since = Some(now);
        state.shown_at = Some(now);
        TickerEvent::Moved(state.index)
    }

    /// A key while the alert has focus: Enter or Space presses it.
    pub fn handle(&self, state: &TickerState, key: KeyPress) -> TickerEvent {
        if !self.selectable || !state.focused || !key.is_press() {
            return TickerEvent::Ignored;
        }
        self.shown(state)
            .map_or(TickerEvent::Ignored, |a| TickerEvent::Select(a.id.clone()))
    }

    /// A pointer event where the strip was last drawn: over it holds it; a press on it presses
    /// the alert.
    pub fn pointer(&self, state: &mut TickerState, p: Pointer) -> TickerEvent {
        let over = state.area.contains(p.at);
        match p.kind {
            PointerKind::Move if over != state.hovered => {
                state.hovered = over;
                TickerEvent::Hover
            }
            PointerKind::Press if over && self.selectable => self
                .shown(state)
                .map_or(TickerEvent::Ignored, |a| TickerEvent::Select(a.id.clone())),
            _ => TickerEvent::Ignored,
        }
    }

    /// What the status line says while the alert has focus: the label, the whole alert and when.
    pub fn tip(&self, state: &TickerState) -> Option<String> {
        if !state.focused {
            return None;
        }
        let a = self.shown(state)?;
        let mut words = if self.label.is_empty() {
            a.text.clone()
        } else {
            format!("{}: {}", self.label, a.text)
        };
        if let Some(w) = &a.when {
            words += &format!(", {w}");
        }
        Some(words)
    }

    /// The columns of the words shown at `now`: all of them at rest, a column more each step of
    /// the slide.
    fn revealed(&self, state: &TickerState, words: usize) -> usize {
        let Some(since) = state.since else {
            return words;
        };
        let slide = self.look.duration_ms("motion-base").max(1);
        let gone = self.now.saturating_sub(since);
        if gone >= slide || self.held(state) || self.reduced_motion {
            return words;
        }
        ((words as u64 * gone) / slide) as usize
    }

    fn dot(&self, tone: StatusTone) -> (&'static str, Rgba) {
        let look = self.look;
        let g = look.glyphs();
        let state = match tone {
            StatusTone::Critical => "critical",
            StatusTone::Warning => "warning",
            StatusTone::Good => "good",
            StatusTone::Quiet => "quiet",
            StatusTone::Info => "rest",
        };
        let key = format!("alert-ticker.base.{state}.dot");
        if tone == StatusTone::Quiet {
            let edge = look.paint(&key, "edge").unwrap_or_else(|| look.color("faint"));
            return (g.dot_hollow, edge);
        }
        let mark = look.paint(&key, "mark").unwrap_or_else(|| look.color(tone.tokens().0));
        (g.status_dot, mark)
    }
}

impl StatefulWidget for &AlertTicker<'_> {
    type State = TickerState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut TickerState) {
        let area = Rect { height: 1, ..area }.intersection(buf.area);
        state.area = area;
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let key = "alert-ticker.base.rest.container";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("card"));
        let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("card-foreground"));
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border-strong"));
        let y = area.y;
        buf.set_style(area, Style::new().bg(t(ground)).fg(t(ink)));
        let (start, stop) = if bare {
            (glyphs.bare_start, glyphs.bare_end)
        } else {
            (glyphs.edge_start, glyphs.edge_end)
        };
        buf[(area.x, y)].set_symbol(start).set_fg(t(edge));
        buf[(area.right() - 1, y)].set_symbol(stop).set_fg(t(edge));
        // Inside the edges and their pad.
        let x0 = area.x + 2;
        let end = area.right().saturating_sub(2);
        let quiet = |piece: &str, or: &str| {
            look.paint(&format!("alert-ticker.base.rest.{piece}"), "ink")
                .unwrap_or_else(|| look.color(or))
        };
        let Some(alert) = self.shown(state) else {
            let words = text::truncate(&self.words.empty, end.saturating_sub(x0) as usize, glyphs.ellipsis);
            buf.set_string(
                x0,
                y,
                words,
                TextRole::Body.style(look).fg(t(quiet("empty", "muted-foreground"))),
            );
            return;
        };

        // The end first: the place, then when before it, each kept whole while it fits.
        let mut room_end = end;
        let place = self.position(state);
        let mut ends: Vec<(String, Rgba)> = Vec::new();
        if let Some(p) = place {
            ends.push((p, quiet("position", "faint")));
        }
        if let Some(w) = &alert.when {
            ends.push((w.clone(), quiet("when", "muted-foreground")));
        }
        for (words, c) in &ends {
            let w = text::width(words) as u16;
            // Keep room for the dot, a gap and a column of words.
            if room_end < x0 + 4 + w + 1 {
                break;
            }
            room_end -= w;
            buf.set_string(room_end, y, words, TextRole::Help.style(look).fg(t(*c)));
            room_end -= 1;
        }

        // The item: the dot, an icon, the words.
        let (g, c) = self.dot(alert.tone);
        buf[(x0, y)].set_symbol(g).set_fg(t(c));
        let mut x = x0 + 2;
        if let Some(icon) = &alert.icon {
            buf.set_string(x, y, icon, Style::new().fg(t(ink)));
            x += text::width(icon) as u16 + 1;
        }
        let hover_ink = look
            .paint("alert-ticker.base.hover.item", "ink")
            .unwrap_or_else(|| look.color("foreground"));
        let word_ink = if state.hovered && self.selectable {
            hover_ink
        } else {
            ink
        };
        let room = room_end.saturating_sub(x + 1) as usize;
        let words = text::truncate(&alert.text, room, glyphs.ellipsis);
        let shown = self.revealed(state, text::width(&words));
        let words: String = {
            let mut out = String::new();
            let mut w = 0;
            for ch in words.chars() {
                let cw = text::char_width(ch);
                if w + cw > shown {
                    break;
                }
                w += cw;
                out.push(ch);
            }
            out
        };
        let mut st = TextRole::Body.style(look).fg(t(word_ink));
        let focused = state.focused && self.selectable;
        if focused && bare {
            st = st.add_modifier(Modifier::REVERSED);
        }
        buf.set_string(x, y, &words, st);
        let words_end = x + text::width(&text::truncate(&alert.text, room, glyphs.ellipsis)) as u16;
        if focused && !bare {
            let ring = look
                .ring("alert-ticker.base.focus.item", "ring")
                .unwrap_or_else(|| look.color("ring"));
            buf[(x0 - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            if words_end < area.right() - 1 {
                buf[(words_end, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
    }
}
