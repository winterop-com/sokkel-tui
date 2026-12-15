//! DeckPlayer, from sokkel-design `parts/deck-player` (preview).
//!
//! A deck played to a narration: the deck timed by its cues, the narration's position driving the
//! slide and step, a key or a deck button seeking it, and the captions under the slide.
//!
//! A terminal has no audio element (proposal c114). The narration is the app's to play, through a
//! player of its own, or none at all (an explainer read with its captions). The part keeps the
//! narration's clock ([`DeckPlayerState`]): its position, playing or paused, moved on by
//! [`DeckPlayer::advance`] from the app's frame clock, set by the deck's seeks, and read back by an
//! app that plays the sound so its player can follow. In place of the web's audio card, the
//! narration's row under the deck's controls, in the page's look: play or pause as a ghost icon
//! button, the narration's name (`Narration`) in `muted-foreground`, where it stands and how long it
//! is (`0:42 / 3:10`), and a line to the row's end, the app's waveform in glyphs.json's
//! `spark-levels` where it gives one and `rule-heavy` where not, in `primary` up to the position and
//! `border` after it. K plays and pauses, the key a player takes for it, which the deck leaves alone.

use crate::button::{Button, ButtonVariant};
use crate::deck::{Deck, DeckCaption, DeckCue, DeckEvent, DeckSlide, DeckState, DeckWords};
use crate::detections::time_words;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::Look;
use crate::slide::SlideContent;
use crate::text::TextRole;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{StatefulWidget, Widget};

/// The words a deck player says, each with an English default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckPlayerWords {
    /// The narration's name.
    pub narration: String,
    /// The play button's name.
    pub play: String,
    /// The pause button's name.
    pub pause: String,
}

impl Default for DeckPlayerWords {
    fn default() -> DeckPlayerWords {
        DeckPlayerWords {
            narration: "Narration".into(),
            play: "Play".into(),
            pause: "Pause".into(),
        }
    }
}

impl DeckPlayerWords {
    /// A word by its message id (`deckPlayer.narration`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "deckPlayer.narration" => &self.narration,
            _ => return None,
        })
    }
}

/// The deck's state and the narration's clock.
#[derive(Debug, Clone, Default)]
pub struct DeckPlayerState {
    pub deck: DeckState,
    /// The seconds into the narration.
    pub position: f64,
    pub playing: bool,
    play: Rect,
}

impl DeckPlayerState {
    /// The narration at `position`, playing or not.
    pub fn at(position: f64, playing: bool) -> DeckPlayerState {
        DeckPlayerState {
            position,
            playing,
            ..DeckPlayerState::default()
        }
    }
}

/// A deck played to a narration. Build it each frame with the state's position.
pub struct DeckPlayer<'a> {
    look: &'a Look,
    deck: Deck<'a>,
    position: f64,
    duration: Option<f64>,
    waveform: Option<&'a [f64]>,
    words: DeckPlayerWords,
}

impl<'a> DeckPlayer<'a> {
    /// The slides, timed by `cues` at the narration's `position` (the state's).
    pub fn new(look: &'a Look, slides: &'a [DeckSlide<'a>], cues: &'a [DeckCue], position: f64) -> DeckPlayer<'a> {
        DeckPlayer {
            look,
            deck: Deck::new(look, slides).timed(cues, position).seeks(true).foot(1),
            position,
            duration: None,
            waveform: None,
            words: DeckPlayerWords::default(),
        }
    }

    pub fn captions(mut self, captions: &'a [DeckCaption]) -> Self {
        self.deck = self.deck.captions(captions);
        self
    }

    pub fn overlay(mut self, overlay: &'a dyn SlideContent) -> Self {
        self.deck = self.deck.overlay(overlay);
        self
    }

    pub fn fill(mut self, on: bool) -> Self {
        self.deck = self.deck.fill(on);
        self
    }

    pub fn progress(mut self, on: bool) -> Self {
        self.deck = self.deck.progress(on);
        self
    }

    pub fn controls(mut self, on: bool) -> Self {
        self.deck = self.deck.controls(on);
        self
    }

    pub fn deck_words(mut self, words: DeckWords) -> Self {
        self.deck = self.deck.words(words);
        self
    }

    /// The narration's length in seconds.
    pub fn duration(mut self, seconds: f64) -> Self {
        self.duration = Some(seconds);
        self
    }

    /// The narration's levels from start to end, each from 0 to 1.
    pub fn waveform(mut self, levels: &'a [f64]) -> Self {
        self.waveform = Some(levels);
        self
    }

    pub fn words(mut self, words: DeckPlayerWords) -> Self {
        self.words = words;
        self
    }

    /// The deck it plays.
    pub fn deck(&self) -> &Deck<'a> {
        &self.deck
    }

    fn seek(&self, state: &mut DeckPlayerState, seconds: f64) {
        state.position = match self.duration {
            Some(d) => seconds.clamp(0.0, d),
            None => seconds.max(0.0),
        };
    }

    /// The frame clock moved on `elapsed_ms`: the narration with it while it plays, stopping at its
    /// end. What a cue moved the deck to is told as the deck's [`Deck::follow`] tells it.
    pub fn advance(&self, state: &mut DeckPlayerState, elapsed_ms: u64) -> DeckEvent {
        if state.playing {
            let to = state.position + elapsed_ms as f64 / 1000.0;
            self.seek(state, to);
            if self.duration.is_some_and(|d| state.position >= d) {
                state.playing = false;
            }
        }
        self.deck.follow(&mut state.deck)
    }

    /// A key: K plays and pauses; the deck's keys move it, a seek setting the narration's position.
    pub fn handle(&self, state: &mut DeckPlayerState, key: KeyPress) -> DeckEvent {
        if key.is(Key::Char('k')) || key.is(Key::Char('K')) {
            state.playing = !state.playing;
            return DeckEvent::Playing(state.playing);
        }
        let e = self.deck.handle(&mut state.deck, key);
        if let DeckEvent::Seek(s) = e {
            self.seek(state, s);
        }
        e
    }

    /// The pointer: the play button, else the deck's.
    pub fn pointer(&self, state: &mut DeckPlayerState, p: Pointer) -> DeckEvent {
        if p.kind == PointerKind::Press && state.play.contains(p.at) {
            state.playing = !state.playing;
            return DeckEvent::Playing(state.playing);
        }
        let e = self.deck.pointer(&mut state.deck, p);
        if let DeckEvent::Seek(s) = e {
            self.seek(state, s);
        }
        e
    }

    /// What the status line says while the deck has focus.
    pub fn tip(&self, state: &DeckPlayerState) -> Option<String> {
        self.deck.tip(&state.deck)
    }

    fn draw_row(&self, buf: &mut Buffer, row: Rect, state: &mut DeckPlayerState) {
        let look = self.look;
        let g = look.glyphs();
        let (glyph, label) = if state.playing {
            (g.pause, &self.words.pause)
        } else {
            (g.play, &self.words.play)
        };
        let b = Button::icon(look, glyph, label.clone()).variant(ButtonVariant::Ghost);
        let r = Rect::new(row.x, row.y, b.width(), 1).intersection(row);
        (&b).render(r, buf);
        state.play = r;
        let quiet = TextRole::Body.style(look).fg(look.token("muted-foreground"));
        let plain = TextRole::Body.style(look).fg(look.token("foreground"));
        let mut x = r.right() + 1;
        let mut put = |x: &mut u16, words: &str, style: Style| {
            if *x < row.right() {
                let (nx, _) = buf.set_stringn(*x, row.y, words, (row.right() - *x) as usize, style);
                *x = nx;
            }
        };
        put(&mut x, &self.words.narration, quiet);
        x += 2;
        let time = match self.duration {
            Some(d) => format!("{} / {}", time_words(self.position), time_words(d)),
            None => time_words(self.position),
        };
        put(&mut x, &time, plain);
        x += 2;
        if x >= row.right() {
            return;
        }
        let w = row.right() - x;
        let share = self
            .duration
            .filter(|d| *d > 0.0)
            .map_or(0.0, |d| (self.position / d).clamp(0.0, 1.0));
        let played = (share * w as f64).round() as u16;
        let (on, off) = (look.token("primary"), look.token("border"));
        for k in 0..w {
            let glyph = match self.waveform.filter(|l| !l.is_empty()) {
                Some(levels) => {
                    let at = (k as usize * levels.len()) / w as usize;
                    let level = (levels[at].clamp(0.0, 1.0) * 7.0).round() as usize;
                    g.spark[level]
                }
                None => g.heavy_rule,
            };
            if let Some(c) = buf.cell_mut((x + k, row.y)) {
                c.set_symbol(glyph)
                    .set_style(Style::new().fg(if k < played { on } else { off }));
            }
        }
    }
}

impl StatefulWidget for &DeckPlayer<'_> {
    type State = DeckPlayerState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut DeckPlayerState) {
        let area = area.intersection(buf.area);
        self.deck.render(area, buf, &mut state.deck);
        let foot = self.deck.foot_area(area);
        if foot.height > 0 {
            self.draw_row(buf, Rect::new(foot.x, foot.y, foot.width, 1), state);
        }
    }
}
