//! Playback timeline, from sokkel-design `parts/playback-timeline`.
//!
//! A time to look back at, such as a map's tracks an hour ago: an axis with day and hour ticks on
//! the zone's clock, the live edge marked, a strip of activity over it, and a playhead moved with
//! the keys, a press or a drag. Its axis is the run timeline's (`parts/run-timeline`), drawn here:
//! [`crate::RunTimeline`]'s ruler is laid out with its lanes and is not a part of its own.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c17). Seven rows in a
//! box on `card` in `border`, its corners by `radius-surface`:
//!
//! - The bar, padded a column across: Step back, Play or Pause, Step forward as ghost icon buttons a
//!   column apart (4 px), then the readout (`Live` in `good-ink`, or the time shown in `foreground`),
//!   and the Live button at the end, small, its dot `good` while live and `faint` otherwise, ghost
//!   while live and outline otherwise. Play and Step forward are shut while live.
//! - The bar's rule, teed into the box; the playhead's knob stands on it, a `status-dot` in the
//!   playhead's ground, with keyboard focus the ring in the cell beside each side.
//! - The strip, two rows (32 px is a bar too tall for one; its 8 px below the bar is no row), on
//!   the strip's flat ground, padded a column (12 px) inside the box: the activity as one column per
//!   share of the axis, its count's height in sixteen levels over the two rows (`spark-levels`), in
//!   the played bar's flat ground up to the time shown and the ahead bar's after it; the ticks'
//!   lines `│` in `border` where no bar stands; past the live edge a hatch `╱` in `border`; the live
//!   edge `│` in `primary`; the playhead `┃` in `foreground`, `good` while live.
//! - The ticks, one row: each tick's words in `muted-foreground` at its column, the day's name at
//!   the zone's midnight and the time otherwise, fewer ticks where the words would touch; the live
//!   chip (`LIVE`, the live word in capitals) on `primary`, centered on the live edge.
//!
//! The keys are the spec's. Shift with an arrow (a tick's step) is read where the terminal reports
//! it ([`KeyPress::shift`]); PageUp, PageDown, Home and End are the spec's own keys (ten steps, the
//! start, live), so by index.json's cell rules the tick is Shift with the arrow alone. Dates are
//! written in English (`Nov 20, 12:30:00`) on the zone's clock, given as an offset from UTC.

use crate::button::{Button, ButtonSize, ButtonVariant, IconPlace};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, StatefulWidget, Widget};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];

/// Days since 1970-01-01 as year, month (1 to 12), day.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const DAY_MS: i64 = 86_400_000;

/// The timeline's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackWords {
    pub live: String,
    pub go_live: String,
    pub play: String,
    pub pause: String,
    pub step_back: String,
    pub step_forward: String,
    pub position: String,
}

impl Default for PlaybackWords {
    fn default() -> PlaybackWords {
        PlaybackWords {
            live: "Live".into(),
            go_live: "Back to live".into(),
            play: "Play".into(),
            pause: "Pause".into(),
            step_back: "Step back".into(),
            step_forward: "Step forward".into(),
            position: "Time shown".into(),
        }
    }
}

/// Which of the timeline's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackFocus {
    #[default]
    None,
    StepBack,
    Play,
    StepForward,
    Live,
    Playhead,
}

/// Where a drawn timeline put its pieces, for presses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Geom {
    step_back: Rect,
    play: Rect,
    step_forward: Rect,
    live: Rect,
    strip: Rect,
}

/// The time shown, whether it plays, and the focus: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct PlaybackState {
    /// The time shown in ms, or nothing while live.
    pub value: Option<i64>,
    pub playing: bool,
    pub focus: PlaybackFocus,
    /// A drag on the strip is under way.
    pub dragging: bool,
    carry: f64,
    geom: Option<Geom>,
}

impl PlaybackState {
    pub fn at(value: Option<i64>) -> PlaybackState {
        PlaybackState {
            value,
            ..PlaybackState::default()
        }
    }

    pub fn focused(mut self, focus: PlaybackFocus) -> PlaybackState {
        self.focus = focus;
        self
    }

    pub fn is_live(&self) -> bool {
        self.value.is_none()
    }
}

/// What a key, a press or a frame did to the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackEvent {
    Ignored,
    Moved,
    /// The time moved (`onValueChange`): a time, or nothing on returning to live.
    ValueChange(Option<i64>),
    Play,
    Pause,
}

/// A time to look back at, with a playhead and the activity over it.
#[derive(Debug, Clone)]
pub struct PlaybackTimeline<'a> {
    look: &'a Look,
    from: i64,
    to: i64,
    live: Option<i64>,
    rate: f64,
    step: i64,
    activity: &'a [u32],
    label: Option<String>,
    offset_min: i64,
    words: PlaybackWords,
}

impl<'a> PlaybackTimeline<'a> {
    /// The axis from `from` to `to`, in ms since 1970 (UTC).
    pub fn new(look: &'a Look, from: i64, to: i64) -> PlaybackTimeline<'a> {
        PlaybackTimeline {
            look,
            from,
            to: to.max(from + 1),
            live: None,
            rate: 60.0,
            step: 60_000,
            activity: &[],
            label: None,
            offset_min: 0,
            words: PlaybackWords::default(),
        }
    }

    /// The live edge; `to` by default.
    pub fn live(mut self, live: i64) -> Self {
        self.live = Some(live.clamp(self.from, self.to));
        self
    }

    /// How many times real time playing runs (60).
    pub fn rate(mut self, rate: f64) -> Self {
        self.rate = rate.max(0.0);
        self
    }

    /// How far a step moves, in ms (60000).
    pub fn step(mut self, ms: i64) -> Self {
        self.step = ms.max(1);
        self
    }

    /// Counts in bins of one size from `from` to `to`.
    pub fn activity(mut self, bins: &'a [u32]) -> Self {
        self.activity = bins;
        self
    }

    /// What is played back, naming the playhead.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The zone's clock, as minutes east of UTC.
    pub fn zone_offset(mut self, minutes: i64) -> Self {
        self.offset_min = minutes;
        self
    }

    pub fn words(mut self, words: PlaybackWords) -> Self {
        self.words = words;
        self
    }

    /// Its rows: the box's two, the bar, its rule, the strip's two and the ticks.
    pub fn height(&self) -> u16 {
        7
    }

    pub fn live_edge(&self) -> i64 {
        self.live.unwrap_or(self.to)
    }

    fn local(&self, t: i64) -> i64 {
        t + self.offset_min * 60_000
    }

    /// A time as the readout writes it: `Nov 20, 12:30:00`.
    pub fn time_words(&self, t: i64) -> String {
        let l = self.local(t);
        let (_, m, d) = civil(l.div_euclid(DAY_MS));
        let s = l.rem_euclid(DAY_MS) / 1000;
        format!(
            "{} {d}, {:02}:{:02}:{:02}",
            MONTHS[(m - 1) as usize],
            s / 3600,
            s / 60 % 60,
            s % 60
        )
    }

    /// The readout: `Live`, or the time shown.
    pub fn readout(&self, state: &PlaybackState) -> String {
        state
            .value
            .map_or_else(|| self.words.live.clone(), |v| self.time_words(v))
    }

    /// A time moved to, held on the axis; at or past the live edge it is live.
    fn to_value(&self, t: i64) -> Option<i64> {
        (t < self.live_edge()).then(|| t.max(self.from))
    }

    fn seek(&self, state: &mut PlaybackState, t: Option<i64>) -> PlaybackEvent {
        let v = t.and_then(|t| self.to_value(t));
        if v.is_none() {
            state.playing = false;
        }
        state.value = v;
        PlaybackEvent::ValueChange(v)
    }

    fn shown(&self, state: &PlaybackState) -> i64 {
        state.value.unwrap_or_else(|| self.live_edge())
    }

    /// The stops in order, those shut while live left out.
    fn stops(&self, state: &PlaybackState) -> Vec<PlaybackFocus> {
        let live = state.is_live();
        [
            PlaybackFocus::StepBack,
            PlaybackFocus::Play,
            PlaybackFocus::StepForward,
            PlaybackFocus::Live,
            PlaybackFocus::Playhead,
        ]
        .into_iter()
        .filter(|f| !(live && matches!(f, PlaybackFocus::Play | PlaybackFocus::StepForward)))
        .collect()
    }

    fn name(&self, f: PlaybackFocus, state: &PlaybackState) -> Option<String> {
        Some(match f {
            PlaybackFocus::None => return None,
            PlaybackFocus::StepBack => self.words.step_back.clone(),
            PlaybackFocus::Play if state.playing => self.words.pause.clone(),
            PlaybackFocus::Play => self.words.play.clone(),
            PlaybackFocus::StepForward => self.words.step_forward.clone(),
            PlaybackFocus::Live => self.words.go_live.clone(),
            PlaybackFocus::Playhead => {
                let head = match &self.label {
                    Some(l) => format!("{l}, {}", self.words.position),
                    None => self.words.position.clone(),
                };
                format!("{head}: {}", self.readout(state))
            }
        })
    }

    /// What the status line says while a stop has focus: a button's name, or the playhead's
    /// label and the time it shows.
    pub fn tip(&self, state: &PlaybackState) -> Option<String> {
        self.name(state.focus, state)
    }

    /// A key while a stop has focus. Tab moves along the stops; past them it is the app's.
    pub fn handle(&self, state: &mut PlaybackState, key: KeyPress) -> PlaybackEvent {
        if key.ctrl || key.alt {
            return PlaybackEvent::Ignored;
        }
        let stops = self.stops(state);
        if key.is(Key::Tab) || key.is(Key::BackTab) {
            let Some(k) = stops.iter().position(|f| *f == state.focus) else {
                return PlaybackEvent::Ignored;
            };
            let next = if key.is(Key::Tab) {
                k.checked_add(1)
            } else {
                k.checked_sub(1)
            };
            return match next.and_then(|n| stops.get(n)) {
                Some(f) => {
                    state.focus = *f;
                    PlaybackEvent::Moved
                }
                None => PlaybackEvent::Ignored,
            };
        }
        let shown = self.shown(state);
        match state.focus {
            PlaybackFocus::None => PlaybackEvent::Ignored,
            PlaybackFocus::StepBack if key.is_press() => self.seek(state, Some(shown - self.step)),
            PlaybackFocus::Play if key.is_press() && !state.is_live() => {
                state.playing = !state.playing;
                if state.playing {
                    PlaybackEvent::Play
                } else {
                    PlaybackEvent::Pause
                }
            }
            PlaybackFocus::StepForward if key.is_press() && !state.is_live() => {
                self.seek(state, Some(shown + self.step))
            }
            PlaybackFocus::Live if key.is_press() => self.seek(state, None),
            PlaybackFocus::Playhead => match key.key {
                Key::Left | Key::Down => self.seek(state, Some(shown - self.arrow_step(state, key.shift))),
                Key::Right | Key::Up => self.seek(state, Some(shown + self.arrow_step(state, key.shift))),
                Key::PageDown => self.seek(state, Some(shown - 10 * self.step)),
                Key::PageUp => self.seek(state, Some(shown + 10 * self.step)),
                Key::Home => self.seek(state, Some(self.from)),
                Key::End => self.seek(state, None),
                _ => PlaybackEvent::Ignored,
            },
            _ => PlaybackEvent::Ignored,
        }
    }

    /// Time passing while it plays: the time moves on at its rate, and stops at the live edge,
    /// returning to live. The app calls it each frame (`frame`, 250 ms, is enough).
    pub fn advance(&self, state: &mut PlaybackState, elapsed_ms: u64) -> PlaybackEvent {
        if !state.playing || state.is_live() {
            return PlaybackEvent::Ignored;
        }
        state.carry += elapsed_ms as f64 * self.rate;
        let whole = state.carry.floor();
        state.carry -= whole;
        let t = self.shown(state) + whole as i64;
        self.seek(state, Some(t))
    }

    /// The time at a column of the strip, or live within a column (8 px) of the live edge.
    fn time_at(&self, strip: Rect, x: u16) -> Option<i64> {
        let k = x.clamp(strip.x, strip.right().saturating_sub(1)) - strip.x;
        let live_col = self.column(strip, self.live_edge());
        if k + 1 >= live_col.saturating_sub(strip.x) {
            return None;
        }
        let span = (self.to - self.from) as f64;
        Some(self.from + ((k as f64 + 0.5) / strip.width.max(1) as f64 * span) as i64)
    }

    /// The column a time stands at in the strip.
    fn column(&self, strip: Rect, t: i64) -> u16 {
        let f = (t - self.from) as f64 / (self.to - self.from) as f64;
        strip.x + ((f * strip.width as f64).floor() as u16).min(strip.width.saturating_sub(1))
    }

    /// A press or a drag, from where the last frame drew the pieces.
    pub fn pointer(&self, state: &mut PlaybackState, p: Pointer) -> PlaybackEvent {
        let Some(g) = state.geom else {
            return PlaybackEvent::Ignored;
        };
        match p.kind {
            PointerKind::Press => {
                let key = KeyPress::new(Key::Enter);
                let hit = [
                    (g.step_back, PlaybackFocus::StepBack),
                    (g.play, PlaybackFocus::Play),
                    (g.step_forward, PlaybackFocus::StepForward),
                    (g.live, PlaybackFocus::Live),
                ]
                .into_iter()
                .find(|(r, _)| r.contains(p.at));
                if let Some((_, f)) = hit {
                    let was = state.focus;
                    state.focus = f;
                    let e = self.handle(state, key);
                    state.focus = was;
                    return e;
                }
                let strip = Rect::new(
                    g.strip.x,
                    g.strip.y.saturating_sub(1),
                    g.strip.width,
                    g.strip.height + 2,
                );
                if strip.contains(p.at) {
                    state.focus = PlaybackFocus::Playhead;
                    state.dragging = true;
                    let t = self.time_at(g.strip, p.at.x);
                    return self.seek(state, t);
                }
                PlaybackEvent::Ignored
            }
            PointerKind::Drag if state.dragging => {
                let t = self.time_at(g.strip, p.at.x);
                self.seek(state, t)
            }
            PointerKind::Release => {
                state.dragging = false;
                PlaybackEvent::Ignored
            }
            _ => PlaybackEvent::Ignored,
        }
    }

    /// An arrow's step: a step, or with Shift a tick's step on the strip as last drawn.
    fn arrow_step(&self, state: &PlaybackState, shift: bool) -> i64 {
        if !shift {
            return self.step;
        }
        self.tick_step(state.geom.map_or(100, |g| g.strip.width).max(1))
    }

    /// The tick step: the least of the usual steps whose words do not touch.
    fn tick_step(&self, width: u16) -> i64 {
        const STEPS: [i64; 11] = [
            60_000, 300_000, 600_000, 900_000, 1_800_000, 3_600_000, 7_200_000, 10_800_000, 21_600_000, 43_200_000,
            DAY_MS,
        ];
        let per_ms = width as f64 / (self.to - self.from) as f64;
        STEPS.into_iter().find(|s| *s as f64 * per_ms >= 8.0).unwrap_or(DAY_MS)
    }

    fn tick_words(&self, t: i64) -> String {
        let l = self.local(t);
        let ms = l.rem_euclid(DAY_MS);
        if ms == 0 {
            let days = l.div_euclid(DAY_MS);
            let (_, _, d) = civil(days);
            format!("{} {d}", DAYS[days.rem_euclid(7) as usize])
        } else {
            let s = ms / 1000;
            format!("{:02}:{:02}", s / 3600, s / 60 % 60)
        }
    }

    /// The ticks on the axis: each time and its words.
    pub fn ticks(&self, width: u16) -> Vec<(i64, String)> {
        let step = self.tick_step(width);
        let off = self.offset_min * 60_000;
        let first = (self.from + off).div_euclid(step) * step + step - off;
        let mut out = Vec::new();
        let mut t = first;
        while t < self.to {
            out.push((t, self.tick_words(t)));
            t += step;
        }
        out
    }
}

impl StatefulWidget for &PlaybackTimeline<'_> {
    type State = PlaybackState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut PlaybackState) {
        let area = area.intersection(buf.area);
        state.geom = None;
        if area.width < 24 || area.height < 7 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let paint =
            |piece: &str, st: &str, field: &str| look.paint(&format!("playback-timeline.base.{st}.{piece}"), field);
        let card = paint("container", "rest", "ground").unwrap_or_else(|| look.color("card"));
        let edge = paint("container", "rest", "edge").unwrap_or_else(|| look.color("border"));
        let ink = paint("container", "rest", "ink").unwrap_or_else(|| look.color("card-foreground"));
        let border = look.color("border");
        let box_area = Rect::new(area.x, area.y, area.width, 7);
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(look.color("background"))));
        let inner = block.inner(box_area);
        block.render(box_area, buf);
        buf.set_style(inner, Style::new().bg(t(card)).fg(t(ink)));
        for y in inner.y..inner.bottom() {
            for x in inner.x..inner.right() {
                buf[(x, y)].set_symbol(" ");
            }
        }
        let live = state.is_live();

        // The bar.
        let y = inner.y;
        let x0 = inner.x + 1;
        let icon = |glyph: &'static str, label: &str, f: PlaybackFocus, shut: bool| {
            Button::icon(look, glyph, label.to_string())
                .variant(ButtonVariant::Ghost)
                .disabled(shut)
                .focused(state.focus == f)
        };
        let back = icon(g.step_back, &self.words.step_back, PlaybackFocus::StepBack, false);
        let (pg, pl) = if state.playing {
            (g.pause, &self.words.pause)
        } else {
            (g.play, &self.words.play)
        };
        let play = icon(pg, pl, PlaybackFocus::Play, live);
        let fwd = icon(
            g.step_forward,
            &self.words.step_forward,
            PlaybackFocus::StepForward,
            live,
        );
        let geom_back = Rect::new(x0, y, 3, 1);
        let geom_play = Rect::new(x0 + 4, y, 3, 1);
        let geom_fwd = Rect::new(x0 + 8, y, 3, 1);
        back.render(geom_back, buf);
        play.render(geom_play, buf);
        fwd.render(geom_fwd, buf);
        let live_btn = Button::new(look, self.words.live.clone())
            .size(ButtonSize::Sm)
            .with_icon(g.status_dot, IconPlace::Start)
            .variant(if live {
                ButtonVariant::Ghost
            } else {
                ButtonVariant::Outline
            })
            .focused(state.focus == PlaybackFocus::Live);
        let lw = live_btn.width();
        let geom_live = Rect::new(inner.right().saturating_sub(lw + 1), y, lw, 1);
        live_btn.render(geom_live, buf);
        // The dot in `good` while live, `faint` otherwise.
        let dot = t(if live { look.color("good") } else { look.color("faint") });
        buf[(geom_live.x + 1, y)].set_fg(dot);
        let rx = x0 + 13;
        let readout = self.readout(state);
        let rink = paint("readout", if live { "live" } else { "rest" }, "ink").unwrap_or(ink);
        let room = geom_live.x.saturating_sub(rx + 1) as usize;
        if room > 0 {
            let words = text::truncate(&readout, room, g.ellipsis);
            buf.set_string(rx, y, words, TextRole::Help.style(look).fg(t(rink)));
        }

        // The bar's rule, teed into the box.
        let rule_y = y + 1;
        let rule = paint("bar", "rest", "rule").unwrap_or(border);
        let b = look.box_glyphs("radius-surface");
        for x in inner.x..inner.right() {
            buf[(x, rule_y)].set_symbol(b.across).set_fg(t(rule));
        }
        buf[(box_area.x, rule_y)].set_symbol(b.tee_start).set_fg(t(edge));
        buf[(box_area.right() - 1, rule_y)]
            .set_symbol(b.tee_end)
            .set_fg(t(edge));

        // The strip.
        let strip = Rect::new(inner.x + 1, rule_y + 1, inner.width.saturating_sub(2), 2);
        let sground = paint("strip", "rest", "ground").unwrap_or_else(|| look.color("muted"));
        buf.set_style(strip, Style::new().bg(t(sground)));
        let shown = self.shown(state);
        let head_col = self.column(strip, shown);
        let live_col = self.column(strip, self.live_edge());
        // The bars are fills drawn as block glyphs: inks (`colorDepth.ansi16.faintWash`).
        let played = look
            .fill_ink("playback-timeline.base.rest.barPlayed")
            .unwrap_or_else(|| look.color("primary"));
        let ahead = look
            .fill_ink("playback-timeline.base.rest.barAhead")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let mut levels = vec![0u32; strip.width as usize];
        let n = self.activity.len();
        if n > 0 {
            for (k, &c) in self.activity.iter().enumerate() {
                let mid = self.from + ((k as f64 + 0.5) / n as f64 * (self.to - self.from) as f64) as i64;
                let col = (self.column(strip, mid) - strip.x) as usize;
                levels[col] = levels[col].max(c);
            }
        }
        let tallest = levels.iter().copied().max().unwrap_or(0).max(1);
        let ticks = self.ticks(strip.width);
        let tick_cols: Vec<u16> = ticks.iter().map(|(tt, _)| self.column(strip, *tt)).collect();
        for k in 0..strip.width {
            let x = strip.x + k;
            let c = levels[k as usize];
            let level = if c == 0 {
                0
            } else {
                ((c as f64 / tallest as f64) * 16.0).ceil().max(1.0) as usize
            };
            let bar = if x <= head_col { played } else { ahead };
            for (row, base) in [(strip.y + 1, 0usize), (strip.y, 8usize)] {
                let cell = &mut buf[(x, row)];
                if level > base {
                    let l = (level - base).min(8);
                    cell.set_symbol(g.spark[l - 1]).set_fg(t(bar));
                } else if x > live_col {
                    if (x + row).is_multiple_of(2) {
                        cell.set_symbol(g.line_rise).set_fg(t(border));
                    }
                } else if tick_cols.contains(&x) {
                    cell.set_symbol(b.down).set_fg(t(border));
                }
            }
        }
        let primary = look.color("primary");
        for row in [strip.y, strip.y + 1] {
            buf[(live_col, row)].set_symbol(b.down).set_fg(t(primary));
        }
        let head =
            paint("playhead", if live { "live" } else { "rest" }, "ground").unwrap_or_else(|| look.color("foreground"));
        for row in [strip.y, strip.y + 1] {
            buf[(head_col, row)].set_symbol(g.line_heavy_down).set_fg(t(head));
        }
        buf[(head_col, rule_y)].set_symbol(g.status_dot).set_fg(t(head));
        if state.focus == PlaybackFocus::Playhead {
            if look.depth() == Depth::None {
                buf[(head_col, rule_y)]
                    .modifier
                    .insert(ratatui::style::Modifier::REVERSED);
            } else {
                let ring = look
                    .ring("playback-timeline.base.focus.playhead", "outline")
                    .unwrap_or_else(|| look.color("ring"));
                if head_col > inner.x {
                    buf[(head_col - 1, rule_y)].set_symbol(g.ring_start).set_fg(t(ring));
                }
                if head_col + 1 < inner.right() {
                    buf[(head_col + 1, rule_y)].set_symbol(g.ring_end).set_fg(t(ring));
                }
            }
        }

        // The ticks, and the live chip at the live edge.
        let ty = strip.bottom();
        let chip_words = format!(" {} ", self.words.live.to_uppercase());
        let cw = text::width(&chip_words) as u16;
        let chip_x = live_col
            .saturating_sub(cw / 2)
            .clamp(strip.x, strip.right().saturating_sub(cw));
        let chip = Rect::new(chip_x, ty, cw, 1);
        let quiet = look.color("muted-foreground");
        let mut last_end = 0u16;
        for ((_, words), col) in ticks.iter().zip(&tick_cols) {
            let w = text::width(words) as u16;
            let x = (*col).min(strip.right().saturating_sub(w));
            let r = Rect::new(x, ty, w, 1);
            if x < last_end || r.intersects(Rect::new(chip.x.saturating_sub(1), ty, chip.width + 2, 1)) {
                continue;
            }
            buf.set_string(x, ty, words, TextRole::Help.style(look).fg(t(quiet)));
            last_end = x + w + 1;
        }
        let cg = paint("liveChip", "rest", "ground").unwrap_or(primary);
        let ci = paint("liveChip", "rest", "ink").unwrap_or_else(|| look.color("primary-foreground"));
        buf.set_string(chip.x, ty, &chip_words, TextRole::Help.style(look).bg(t(cg)).fg(t(ci)));

        state.geom = Some(Geom {
            step_back: geom_back,
            play: geom_play,
            step_forward: geom_fwd,
            live: geom_live,
            strip,
        });
    }
}
