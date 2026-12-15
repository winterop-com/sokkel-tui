//! Deck, from sokkel-design `parts/deck` (preview).
//!
//! A slide deck for a talk someone gives and an explainer that plays to a narration, from one set
//! of slides: each slide on a 16:9 stage fitted to the deck's cells, a step or a slide on at a key,
//! a presenter view with the next slide, the notes and the time, and, played timed, a cue at each
//! second setting the slide and step and captions under the slide. In cells (proposal c113):
//! - The stage is the largest 16:9 the deck's room holds ([`crate::slide::stage_rect`]), on
//!   `deck.base.rest.stage`, wearing the dark scheme in either scheme; its corners are square (the
//!   stage draws no edge). With [`Deck::fill`], and in full screen, the room round it is the
//!   stage's ground, the slide letterboxed in it; otherwise the stage stands at the room's top.
//! - The progress line is the stage's last row in glyphs.json's `rule-heavy` (`━`, `=` in ASCII):
//!   `deck.base.rest.progress`' flat ground as its ink, and its mark as far through the deck's
//!   stops as it stands, to the nearest column.
//! - The caption at the position, while captions are on, is centered over at most 85% of the stage
//!   in `caption-white` (the viewer's default caption ink; the terminal keeps no caption settings),
//!   wrapped to two rows, its last row a row (25.6 px, 2.5% of the canvas) above the progress line;
//!   the cells beside its words keep what the slide drew. The rows the stage holds at its foot (the
//!   progress line, and the captions' rows while they are on) are handed to each slide and overlay
//!   ([`crate::slide::SlideStep::held`]), so a lower third keeps above them.
//! - The controls are a row under the stage (8 px is no row), in the page's look: previous and
//!   next, the counter (`3 / 8`, the number in `foreground`, the rest in `muted-foreground`), and
//!   at the end the captions toggle (with captions), the presenter view toggle and full screen, as
//!   ghost icon buttons a column apart. They are pressed by the pointer; the deck's keys do what
//!   each does. The captions' and the presenter view's glyphs are sokkel-tui's own (`▭`, `◫`; `C`
//!   and `P` in ASCII) until glyphs.json holds them.
//! - Full screen is the app's to give: F toggles [`DeckState::fullscreen`]
//!   ([`DeckEvent::Fullscreen`]) and the app draws the deck over its whole screen, its frame
//!   hidden. There the audience's view is the stage alone, the controls hidden, and a press on the
//!   stage goes on, one in its start third back.
//! - The presenter view: from a deck as wide as `3xl` (768 px, 91 columns) the stage takes two
//!   thirds and an aside the rest, 16 px (two columns) apart; narrower, the aside stands under the
//!   stage, which keeps three fifths of the rows. The aside: `NEXT SLIDE` at the eyebrow role in
//!   capitals, the next stop as a small stage (or a dashed box saying `End of the deck`), a row,
//!   `NOTES` and the slide's notes wrapped in `foreground` (or `No notes` in `muted-foreground`),
//!   cut where they meet the facts; and the facts on the last row: `Slide 3 of 8` in `foreground`,
//!   `Step 1 of 2` and `Elapsed 12:34` (the app's clock, [`Deck::elapsed`]) in
//!   `muted-foreground`, two columns apart.
//! - Keys are matched by the typed character (`f`, `p`, `c` and their capitals). Shift+Space types
//!   the same character as Space in most terminals, so it goes back only where the terminal
//!   reports Shift with it; Left, Up and PageUp always do. The deck is one stop; its focus has no
//!   ring (the stage fills the room the ring would take) and says where it stands in the status
//!   line ([`Deck::tip`]), as a screen reader hears it.
//! - Timed (cues and a position given), the cue in force sets the stop: [`Deck::follow`] tells the
//!   app each stop a cue moves to, and the keys and the buttons ask for a seek
//!   ([`DeckEvent::Seek`]) to the next or the previous cue, the first or the last, off where the
//!   app takes none ([`Deck::seeks`]). The position is the app's clock or player:
//!   [`crate::DeckPlayer`] keeps one.

use crate::button::{Button, ButtonVariant};
use crate::detections::time_words;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look};
use crate::slide::{self, Canvas, SlideContent, SlideStep};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{StatefulWidget, Widget};

/// One slide of a deck.
pub struct DeckSlide<'a> {
    /// What it shows: a slide layout or the app's own drawing, laid out on the stage.
    pub content: &'a dyn SlideContent,
    /// How many steps it reveals one by one, at least one.
    pub steps: usize,
    /// The speaker's notes, shown in the presenter view.
    pub notes: Option<String>,
    /// What it is called, said with where the deck stands.
    pub title: Option<String>,
    /// Drawn over this slide alone.
    pub overlay: Option<&'a dyn SlideContent>,
}

impl<'a> DeckSlide<'a> {
    pub fn new(content: &'a dyn SlideContent) -> DeckSlide<'a> {
        DeckSlide {
            content,
            steps: 1,
            notes: None,
            title: None,
            overlay: None,
        }
    }

    pub fn steps(mut self, steps: usize) -> Self {
        self.steps = steps.max(1);
        self
    }

    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = Some(notes.into());
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn overlay(mut self, overlay: &'a dyn SlideContent) -> Self {
        self.overlay = Some(overlay);
        self
    }
}

/// One stop of a deck: a slide, from 0, at one of its steps, from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeckStop {
    pub slide: usize,
    pub step: usize,
}

/// A moment of a narration that moves the deck: from `start`, in seconds, the deck shows `slide`
/// at `step` until the next cue's start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckCue {
    pub start: f64,
    pub slide: usize,
    pub step: usize,
}

impl DeckCue {
    pub fn new(start: f64, slide: usize, step: usize) -> DeckCue {
        DeckCue { start, slide, step }
    }
}

/// A caption: its words, shown from `start` up to, not into, `end`, in seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckCaption {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

impl DeckCaption {
    pub fn new(start: f64, end: f64, text: impl Into<String>) -> DeckCaption {
        DeckCaption {
            start,
            end,
            text: text.into(),
        }
    }
}

/// Which view a deck draws (`view`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeckView {
    /// The slide alone.
    #[default]
    Audience,
    /// The slide, the next one, the notes and the time.
    Presenter,
}

/// Every stop of a deck with these steps per slide, in order.
pub fn deck_stops(steps: &[usize]) -> Vec<DeckStop> {
    steps
        .iter()
        .enumerate()
        .flat_map(|(slide, n)| (0..(*n).max(1)).map(move |step| DeckStop { slide, step }))
        .collect()
}

/// The stop `slide` at `step` falls on, each held within the deck.
pub fn clamp_stop(steps: &[usize], slide: usize, step: usize) -> DeckStop {
    if steps.is_empty() {
        return DeckStop::default();
    }
    let at = slide.min(steps.len() - 1);
    DeckStop {
        slide: at,
        step: step.min(steps[at].max(1) - 1),
    }
}

/// Where a stop stands among a deck's stops, from 0.
pub fn stop_index(steps: &[usize], stop: DeckStop) -> usize {
    steps.iter().take(stop.slide).map(|n| (*n).max(1)).sum::<usize>() + stop.step
}

/// The stop `by` stops on from `stop` (back when negative), held at the first and the last.
pub fn move_stop(steps: &[usize], stop: DeckStop, by: isize) -> DeckStop {
    let stops = deck_stops(steps);
    if stops.is_empty() {
        return DeckStop::default();
    }
    let at = (stop_index(steps, stop) as isize + by).clamp(0, stops.len() as isize - 1);
    stops[at as usize]
}

/// The cue in force at `position`: the last one started by then, or `None` before the first.
pub fn cue_at(cues: &[DeckCue], position: f64) -> Option<usize> {
    let mut found = None;
    for (k, c) in cues.iter().enumerate() {
        if c.start <= position {
            found = Some(k);
        } else {
            break;
        }
    }
    found
}

/// The caption shown at `position`, if any.
pub fn caption_at(captions: &[DeckCaption], position: f64) -> Option<&DeckCaption> {
    captions.iter().find(|c| c.start <= position && position < c.end)
}

/// Where a seek lands to go `by` cues on from the one in force (back when negative), held at the
/// first and the last; `None` with no cues.
pub fn cue_seek(cues: &[DeckCue], position: f64, by: isize) -> Option<f64> {
    if cues.is_empty() {
        return None;
    }
    let now = cue_at(cues, position).map_or(-1, |k| k as isize);
    let at = (now + by).clamp(0, cues.len() as isize - 1);
    Some(cues[at as usize].start)
}

/// The words a deck says, each with an English default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckWords {
    pub deck: String,
    pub slide: String,
    pub previous: String,
    pub next: String,
    pub fullscreen: String,
    pub exit_fullscreen: String,
    pub presenter: String,
    pub audience: String,
    pub captions: String,
    pub notes: String,
    pub no_notes: String,
    pub next_slide: String,
    pub end: String,
    pub elapsed: String,
    /// `{number}` and `{count}` are put in.
    pub slide_of: String,
    /// `{number}` and `{count}` are put in.
    pub step_of: String,
}

impl Default for DeckWords {
    fn default() -> DeckWords {
        DeckWords {
            deck: "Slides".into(),
            slide: "Slide".into(),
            previous: "Previous".into(),
            next: "Next".into(),
            fullscreen: "Fullscreen".into(),
            exit_fullscreen: "Exit fullscreen".into(),
            presenter: "Presenter view".into(),
            audience: "Audience view".into(),
            captions: "Captions".into(),
            notes: "Notes".into(),
            no_notes: "No notes".into(),
            next_slide: "Next slide".into(),
            end: "End of the deck".into(),
            elapsed: "Elapsed".into(),
            slide_of: "Slide {number} of {count}".into(),
            step_of: "Step {number} of {count}".into(),
        }
    }
}

impl DeckWords {
    /// A word by its message id (`deck.slideOf`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "deck.deck" => &self.deck,
            "deck.slide" => &self.slide,
            "deck.previous" => &self.previous,
            "deck.next" => &self.next,
            "deck.fullscreen" => &self.fullscreen,
            "deck.exitFullscreen" => &self.exit_fullscreen,
            "deck.presenter" => &self.presenter,
            "deck.audience" => &self.audience,
            "deck.captions" => &self.captions,
            "deck.notes" => &self.notes,
            "deck.noNotes" => &self.no_notes,
            "deck.nextSlide" => &self.next_slide,
            "deck.end" => &self.end,
            "deck.elapsed" => &self.elapsed,
            "deck.slideOf" => &self.slide_of,
            "deck.stepOf" => &self.step_of,
            _ => return None,
        })
    }

    /// `Slide 3 of 8`.
    pub fn slide_of(&self, number: usize, count: usize) -> String {
        self.slide_of
            .replace("{number}", &number.to_string())
            .replace("{count}", &count.to_string())
    }

    /// `Step 2 of 4`.
    pub fn step_of(&self, number: usize, count: usize) -> String {
        self.step_of
            .replace("{number}", &number.to_string())
            .replace("{count}", &count.to_string())
    }
}

/// The deck's own state: the stop it holds (live), its view, full screen, the captions and focus.
#[derive(Debug, Clone)]
pub struct DeckState {
    /// The slide shown, from 0, while the deck holds it (`slide`, `defaultSlide`).
    pub slide: usize,
    /// The slide's step, from 0 (`step`, `defaultStep`).
    pub step: usize,
    pub view: DeckView,
    /// The app gives the deck the whole screen.
    pub fullscreen: bool,
    /// Captions on, where the deck has them (C; the viewer's choice).
    pub captions: bool,
    pub focused: bool,
    told: Option<DeckStop>,
    areas: Areas,
}

impl Default for DeckState {
    fn default() -> DeckState {
        DeckState {
            slide: 0,
            step: 0,
            view: DeckView::Audience,
            fullscreen: false,
            captions: true,
            focused: false,
            told: None,
            areas: Areas::default(),
        }
    }
}

impl DeckState {
    /// A deck opening at `slide` and `step`.
    pub fn at(slide: usize, step: usize) -> DeckState {
        DeckState {
            slide,
            step,
            ..DeckState::default()
        }
    }

    pub fn view(mut self, view: DeckView) -> Self {
        self.view = view;
        self
    }

    pub fn fullscreen(mut self, on: bool) -> Self {
        self.fullscreen = on;
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// Where the last frame drew the stage.
    pub fn stage(&self) -> Rect {
        self.areas.stage
    }
}

/// Where the last frame drew the stage and the controls.
#[derive(Debug, Clone, Copy, Default)]
struct Areas {
    stage: Rect,
    buttons: [Rect; 5],
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq)]
pub enum DeckEvent {
    Ignored,
    /// The deck went to this stop (`onSlideChange` when the slide changed, `onStepChange`).
    Stop {
        stop: DeckStop,
        slide_changed: bool,
    },
    /// Seek the narration to this second (`onSeek`), timed.
    Seek(f64),
    /// The view changed (`onViewChange`).
    View(DeckView),
    /// The app gives the deck the whole screen, or takes it back.
    Fullscreen(bool),
    /// The captions were turned on or off.
    Captions(bool),
    /// The deck player's narration was played (`true`) or paused: the app starts or stops its audio.
    Playing(bool),
}

/// What a key does in a deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckAction {
    Next,
    Previous,
    First,
    Last,
    Fullscreen,
    Presenter,
    Captions,
}

/// The action of a key, or `None` for a key the deck leaves alone (any with Ctrl or Alt).
pub fn deck_key_action(key: KeyPress) -> Option<DeckAction> {
    if key.ctrl || key.alt {
        return None;
    }
    Some(match key.key {
        Key::Right | Key::Down | Key::PageDown => DeckAction::Next,
        Key::Char(' ') if key.shift => DeckAction::Previous,
        Key::Char(' ') => DeckAction::Next,
        Key::Left | Key::Up | Key::PageUp => DeckAction::Previous,
        Key::Home => DeckAction::First,
        Key::End => DeckAction::Last,
        Key::Char('f' | 'F') => DeckAction::Fullscreen,
        Key::Char('p' | 'P') => DeckAction::Presenter,
        Key::Char('c' | 'C') => DeckAction::Captions,
        _ => return None,
    })
}

/// The controls' buttons, in order.
const PREVIOUS: usize = 0;
const NEXT: usize = 1;
const CAPTIONS: usize = 2;
const PRESENTER: usize = 3;
const FULLSCREEN: usize = 4;

/// The captions' and the presenter view's glyphs: sokkel-tui's own until glyphs.json holds them.
fn own_glyph(look: &Look, unicode: &'static str, ascii: &'static str) -> &'static str {
    if slide::unicode(look) { unicode } else { ascii }
}

/// A slide deck. Build it each frame from the app's slides and draw it with its state.
pub struct Deck<'a> {
    look: &'a Look,
    dark: Look,
    slides: &'a [DeckSlide<'a>],
    cues: Option<&'a [DeckCue]>,
    position: Option<f64>,
    seeks: bool,
    captions: &'a [DeckCaption],
    overlay: Option<&'a dyn SlideContent>,
    elapsed: Option<f64>,
    progress: bool,
    controls: bool,
    fill: bool,
    foot: u16,
    words: DeckWords,
}

impl<'a> Deck<'a> {
    /// A deck of `slides`, in the page's `look`; its stage wears the dark scheme.
    pub fn new(look: &'a Look, slides: &'a [DeckSlide<'a>]) -> Deck<'a> {
        Deck {
            look,
            dark: slide::stage_look(look),
            slides,
            cues: None,
            position: None,
            seeks: false,
            captions: &[],
            overlay: None,
            elapsed: None,
            progress: true,
            controls: true,
            fill: false,
            foot: 0,
            words: DeckWords::default(),
        }
    }

    /// Timed playback: the cues, and the seconds into the narration from the app's clock or player.
    pub fn timed(mut self, cues: &'a [DeckCue], position: f64) -> Self {
        self.cues = Some(cues);
        self.position = Some(position);
        self
    }

    /// The app takes seeks (`onSeek`): timed, the keys and the buttons ask for one.
    pub fn seeks(mut self, on: bool) -> Self {
        self.seeks = on;
        self
    }

    /// The narration's captions.
    pub fn captions(mut self, captions: &'a [DeckCaption]) -> Self {
        self.captions = captions;
        self
    }

    /// Drawn over every slide (`overlay`), such as a chapter badge.
    pub fn overlay(mut self, overlay: &'a dyn SlideContent) -> Self {
        self.overlay = Some(overlay);
        self
    }

    /// The seconds since the talk began, from the app's clock (`elapsed`).
    pub fn elapsed(mut self, seconds: f64) -> Self {
        self.elapsed = Some(seconds);
        self
    }

    pub fn progress(mut self, on: bool) -> Self {
        self.progress = on;
        self
    }

    pub fn controls(mut self, on: bool) -> Self {
        self.controls = on;
        self
    }

    /// The stage fills the deck's room, the slide letterboxed in it (`fill`).
    pub fn fill(mut self, on: bool) -> Self {
        self.fill = on;
        self
    }

    /// Rows kept under the controls for the app (`foot`), such as a narration's row.
    pub fn foot(mut self, rows: u16) -> Self {
        self.foot = rows;
        self
    }

    pub fn words(mut self, words: DeckWords) -> Self {
        self.words = words;
        self
    }

    /// The look the stage wears.
    pub fn stage_look(&self) -> &Look {
        &self.dark
    }

    fn counts(&self) -> Vec<usize> {
        self.slides.iter().map(|s| s.steps.max(1)).collect()
    }

    /// Whether a cue and a position drive it.
    pub fn is_timed(&self) -> bool {
        self.cues.is_some() && self.position.is_some()
    }

    /// The stop shown: the cue's in force, timed, else the state's, held within the deck.
    pub fn stop(&self, state: &DeckState) -> DeckStop {
        let counts = self.counts();
        match (self.cues, self.position) {
            (Some(cues), Some(p)) => match cue_at(cues, p) {
                Some(k) => clamp_stop(&counts, cues[k].slide, cues[k].step),
                None => clamp_stop(&counts, 0, 0),
            },
            _ => clamp_stop(&counts, state.slide, state.step),
        }
    }

    fn captioned(&self) -> bool {
        !self.captions.is_empty()
    }

    fn can_move(&self) -> bool {
        !self.is_timed() || self.seeks
    }

    /// Where the deck stands, as the status line says it while it has focus: `Slide 3 of 8: The
    /// plan. Step 2 of 4`.
    pub fn tip(&self, state: &DeckState) -> Option<String> {
        if !state.focused || self.slides.is_empty() {
            return None;
        }
        let stop = self.stop(state);
        let where_ = self.words.slide_of(stop.slide + 1, self.slides.len());
        let mut said = match &self.slides[stop.slide].title {
            Some(t) => format!("{where_}: {t}"),
            None => where_,
        };
        let steps = self.slides[stop.slide].steps.max(1);
        if steps > 1 {
            said = format!("{said}. {}", self.words.step_of(stop.step + 1, steps));
        }
        Some(said)
    }

    /// Timed, the stop a cue moved the deck to since the last call (`onSlideChange` and
    /// `onStepChange` from a cue): call it each frame.
    pub fn follow(&self, state: &mut DeckState) -> DeckEvent {
        let stop = self.stop(state);
        let before = state.told.replace(stop);
        if !self.is_timed() {
            return DeckEvent::Ignored;
        }
        match before {
            Some(b) if b == stop => DeckEvent::Ignored,
            b => DeckEvent::Stop {
                stop,
                slide_changed: b.is_none_or(|b| b.slide != stop.slide),
            },
        }
    }

    fn go_to(&self, state: &mut DeckState, target: DeckStop) -> DeckEvent {
        let now = self.stop(state);
        if target == now {
            return DeckEvent::Ignored;
        }
        state.slide = target.slide;
        state.step = target.step;
        state.told = Some(target);
        DeckEvent::Stop {
            stop: target,
            slide_changed: target.slide != now.slide,
        }
    }

    fn act(&self, state: &mut DeckState, action: DeckAction) -> DeckEvent {
        let counts = self.counts();
        let stop = self.stop(state);
        match action {
            DeckAction::Next | DeckAction::Previous | DeckAction::First | DeckAction::Last => {
                if let (Some(cues), Some(p)) = (self.cues, self.position) {
                    if !self.seeks || cues.is_empty() {
                        return DeckEvent::Ignored;
                    }
                    let at = match action {
                        DeckAction::Next => cue_seek(cues, p, 1),
                        DeckAction::Previous => cue_seek(cues, p, -1),
                        DeckAction::First => Some(cues[0].start),
                        _ => Some(cues[cues.len() - 1].start),
                    };
                    return at.map_or(DeckEvent::Ignored, DeckEvent::Seek);
                }
                let total = deck_stops(&counts).len() as isize;
                let target = match action {
                    DeckAction::Next => move_stop(&counts, stop, 1),
                    DeckAction::Previous => move_stop(&counts, stop, -1),
                    DeckAction::First => DeckStop::default(),
                    _ => move_stop(&counts, stop, total),
                };
                self.go_to(state, target)
            }
            DeckAction::Fullscreen => {
                state.fullscreen = !state.fullscreen;
                DeckEvent::Fullscreen(state.fullscreen)
            }
            DeckAction::Presenter => {
                state.view = match state.view {
                    DeckView::Audience => DeckView::Presenter,
                    DeckView::Presenter => DeckView::Audience,
                };
                DeckEvent::View(state.view)
            }
            DeckAction::Captions => {
                if !self.captioned() {
                    return DeckEvent::Ignored;
                }
                state.captions = !state.captions;
                DeckEvent::Captions(state.captions)
            }
        }
    }

    /// A key, while the deck has focus: the spec's keys.
    pub fn handle(&self, state: &mut DeckState, key: KeyPress) -> DeckEvent {
        match deck_key_action(key) {
            Some(action) => self.act(state, action),
            None => DeckEvent::Ignored,
        }
    }

    /// The pointer: a press on a control presses it; in the audience's full screen a press on the
    /// stage goes on, one in its start third back.
    pub fn pointer(&self, state: &mut DeckState, p: Pointer) -> DeckEvent {
        if p.kind != PointerKind::Press {
            return DeckEvent::Ignored;
        }
        let areas = state.areas;
        let shown_controls = self.controls && !(state.fullscreen && state.view == DeckView::Audience);
        if shown_controls {
            let actions = [
                DeckAction::Previous,
                DeckAction::Next,
                DeckAction::Captions,
                DeckAction::Presenter,
                DeckAction::Fullscreen,
            ];
            for (k, r) in areas.buttons.iter().enumerate() {
                if r.contains(p.at) {
                    state.focused = true;
                    return self.act(state, actions[k]);
                }
            }
        }
        if state.fullscreen && state.view == DeckView::Audience && areas.stage.contains(p.at) {
            state.focused = true;
            let back = (p.at.x - areas.stage.x) * 3 < areas.stage.width;
            return self.act(state, if back { DeckAction::Previous } else { DeckAction::Next });
        }
        DeckEvent::Ignored
    }

    /// The rows the stage holds at its foot: the progress line, and the captions' rows while they
    /// are on.
    fn held(&self, state: &DeckState, canvas: &Canvas) -> u16 {
        let progress = u16::from(self.progress);
        let captions = if self.captioned() && state.captions {
            2 + canvas.down(25.6)
        } else {
            0
        };
        progress + captions
    }

    /// Draws a slide at `stop` on a stage at `stage`: its content, its overlay and the deck's.
    fn draw_stage(&self, buf: &mut Buffer, stage: Rect, stop: DeckStop, held: u16) {
        let look = &self.dark;
        slide::lay_ground(look, stage, buf);
        let Some(one) = self.slides.get(stop.slide) else {
            return;
        };
        let at = SlideStep::at(stop.step, one.steps).held(held);
        one.content.draw(stage, buf, at);
        if let Some(o) = one.overlay {
            o.draw(stage, buf, at);
        }
        if let Some(o) = self.overlay {
            o.draw(stage, buf, at);
        }
    }

    fn draw_caption(&self, buf: &mut Buffer, stage: Rect, state: &DeckState) {
        if !(self.captioned() && state.captions) {
            return;
        }
        let Some(c) = caption_at(self.captions, self.position.unwrap_or(0.0)) else {
            return;
        };
        if c.text.is_empty() {
            return;
        }
        let canvas = Canvas::new(stage);
        let most = ((stage.width as f64) * 0.85).floor().max(1.0) as usize;
        let mut lines: Vec<String> = c.text.lines().flat_map(|l| text::wrap(l, most)).collect();
        lines.truncate(2);
        let last = stage
            .bottom()
            .saturating_sub(u16::from(self.progress) + canvas.down(25.6) + 1);
        let first = (last + 1).saturating_sub(lines.len() as u16).max(stage.y);
        let style = TextRole::Body.style(&self.dark).fg(self.dark.token("caption-white"));
        for (k, line) in lines.iter().enumerate() {
            let y = first + k as u16;
            if y > last {
                break;
            }
            let w = text::width(line) as u16;
            let x = stage.x + stage.width.saturating_sub(w) / 2;
            buf.set_stringn(x, y, line, stage.width as usize, style);
        }
    }

    fn draw_progress(&self, buf: &mut Buffer, stage: Rect, stop: DeckStop) {
        if !self.progress || stage.height == 0 {
            return;
        }
        let counts = self.counts();
        let total = deck_stops(&counts).len();
        let share = if total <= 1 {
            1.0
        } else {
            stop_index(&counts, stop) as f64 / (total - 1) as f64
        };
        let filled = (share * stage.width as f64).round() as u16;
        let look = &self.dark;
        // Without color the way still to go is a light rule, the way come a heavy one.
        let (g, rest) = if look.depth() == Depth::None {
            (look.glyphs().heavy_rule, look.glyphs().rule)
        } else {
            (look.glyphs().heavy_rule, look.glyphs().heavy_rule)
        };
        let (track, mark) = (
            slide::paint(look, "deck.base.rest.progress", "ground"),
            slide::paint(look, "deck.base.rest.progress", "mark"),
        );
        let y = stage.bottom() - 1;
        for x in stage.left()..stage.right() {
            let (ink, g) = if x - stage.x < filled { (mark, g) } else { (track, rest) };
            if let Some(c) = buf.cell_mut((x, y)) {
                c.set_symbol(g).set_style(Style::new().fg(ink));
            }
        }
    }

    /// The stage and its foot, as the audience sees it, at `room`: where the stage went.
    fn draw_main(&self, buf: &mut Buffer, room: Rect, state: &DeckState, letterbox: bool) -> Rect {
        let mut stage = slide::stage_rect(room);
        if letterbox {
            slide::lay_ground(&self.dark, room, buf);
        } else {
            stage.y = room.y;
        }
        let stop = self.stop(state);
        let held = self.held(state, &Canvas::new(stage));
        self.draw_stage(buf, stage, stop, held);
        self.draw_caption(buf, stage, state);
        self.draw_progress(buf, stage, stop);
        stage
    }

    /// The presenter's aside at `area`.
    fn draw_aside(&self, buf: &mut Buffer, area: Rect, state: &DeckState) {
        let look = self.look;
        let counts = self.counts();
        let stop = self.stop(state);
        let total = deck_stops(&counts).len();
        let last = stop_index(&counts, stop) + 1 >= total;
        let head = TextRole::Eyebrow.style(look).fg(look.token("muted-foreground"));
        let quiet = TextRole::Body.style(look).fg(look.token("muted-foreground"));
        let plain = TextRole::Body.style(look).fg(look.token("foreground"));
        // The facts at the foot, wrapping as a row of pieces two columns apart.
        let steps = self.slides.get(stop.slide).map_or(1, |s| s.steps.max(1));
        let mut facts: Vec<Vec<(String, Style)>> =
            vec![vec![(self.words.slide_of(stop.slide + 1, self.slides.len()), plain)]];
        if steps > 1 {
            facts.push(vec![(self.words.step_of(stop.step + 1, steps), quiet)]);
        }
        if let Some(e) = self.elapsed {
            facts.push(vec![
                (format!("{} ", self.words.elapsed), quiet),
                (time_words(e), plain),
            ]);
        }
        let widths: Vec<u16> = facts
            .iter()
            .map(|p| p.iter().map(|(w, _)| text::width(w) as u16).sum())
            .collect();
        let placed = crate::cells::flow(widths, area.width, 2);
        let fact_rows = placed.iter().map(|(_, r)| r + 1).max().unwrap_or(1);
        let facts_y = area.bottom().saturating_sub(fact_rows);
        let mut y = area.y;
        buf.set_stringn(
            area.x,
            y,
            self.words.next_slide.to_uppercase(),
            area.width as usize,
            head,
        );
        y += 1;
        // The next stop as a small stage, in at most half the rows left above the notes' head.
        let room = facts_y.saturating_sub(y + 3) / 2 + 1;
        let small = slide::stage_rect(Rect::new(area.x, y, area.width, room.max(2)));
        let small = Rect::new(area.x, y, small.width, small.height);
        if last {
            let w = small.width.max(area.width.min(24));
            dashed(look, buf, Rect::new(area.x, y, w, small.height.max(3)), &self.words.end);
        } else if small.height > 0 {
            let next = move_stop(&counts, stop, 1);
            self.draw_stage(buf, small, next, 0);
        }
        y += small.height.max(u16::from(last) * 3) + 1;
        if y < facts_y {
            buf.set_stringn(area.x, y, self.words.notes.to_uppercase(), area.width as usize, head);
            y += 1;
        }
        let notes = self.slides.get(stop.slide).and_then(|s| s.notes.as_deref());
        let (lines, style) = match notes {
            Some(n) => (
                n.lines().flat_map(|l| text::wrap(l, area.width as usize)).collect(),
                plain,
            ),
            None => (vec![self.words.no_notes.clone()], quiet),
        };
        for line in lines {
            if y + 1 > facts_y.saturating_sub(1) {
                break;
            }
            buf.set_stringn(area.x, y, line, area.width as usize, style);
            y += 1;
        }
        for (pieces, (col, row)) in facts.iter().zip(placed) {
            let fy = facts_y + row;
            if fy >= area.bottom() || fy >= buf.area.bottom() {
                continue;
            }
            let mut x = area.x + col;
            for (words, style) in pieces {
                if x < area.right() {
                    let (nx, _) = buf.set_stringn(x, fy, words, (area.right() - x) as usize, *style);
                    x = nx;
                }
            }
        }
    }

    /// The controls' row at `row`; the buttons' cells.
    fn draw_controls(&self, buf: &mut Buffer, row: Rect, state: &DeckState) -> [Rect; 5] {
        let look = self.look;
        let g = look.glyphs();
        let stop = self.stop(state);
        let counts = self.counts();
        let total = deck_stops(&counts).len();
        let at = stop_index(&counts, stop);
        let can = self.can_move();
        let mut areas = [Rect::default(); 5];
        let ghost = |glyph: &'a str, label: &str| Button::icon(look, glyph, label).variant(ButtonVariant::Ghost);
        let prev = ghost(g.back, &self.words.previous).disabled(!can || at == 0);
        let next = ghost(g.chevron, &self.words.next).disabled(!can || at + 1 >= total);
        let mut x = row.x;
        for (k, b) in [(PREVIOUS, prev), (NEXT, next)] {
            let r = Rect::new(x, row.y, b.width(), 1).intersection(row);
            (&b).render(r, buf);
            areas[k] = r;
            x += b.width() + 1;
        }
        // The counter: the number in the page's ink, the rest muted.
        let number = format!("{}", stop.slide + 1);
        let strong = TextRole::Body.style(look).fg(look.token("foreground"));
        let quiet = TextRole::Body.style(look).fg(look.token("muted-foreground"));
        if x < row.right() {
            let (nx, _) = buf.set_stringn(x, row.y, &number, (row.right() - x) as usize, strong);
            let rest = format!(" / {}", self.slides.len());
            buf.set_stringn(nx, row.y, rest, row.right().saturating_sub(nx) as usize, quiet);
        }
        let full = state.fullscreen;
        let mut end: Vec<(usize, Button)> = Vec::new();
        if self.captioned() {
            let b = ghost(own_glyph(look, "\u{25ad}", "C"), &self.words.captions).pressed(state.captions);
            end.push((CAPTIONS, b));
        }
        let presenting = state.view == DeckView::Presenter;
        let label = if presenting {
            &self.words.audience
        } else {
            &self.words.presenter
        };
        end.push((
            PRESENTER,
            ghost(own_glyph(look, "\u{25eb}", "P"), label).pressed(presenting),
        ));
        let (glyph, label) = if full {
            (g.minimize_2, &self.words.exit_fullscreen)
        } else {
            (g.maximize_2, &self.words.fullscreen)
        };
        end.push((FULLSCREEN, ghost(glyph, label)));
        let width: u16 = end.iter().map(|(_, b)| b.width() + 1).sum::<u16>().saturating_sub(1);
        let mut x = row.right().saturating_sub(width);
        for (k, b) in end {
            let r = Rect::new(x, row.y, b.width(), 1).intersection(row);
            (&b).render(r, buf);
            areas[k] = r;
            x += b.width() + 1;
        }
        areas
    }

    /// The rows under the controls the app's foot fills, in a deck drawn at `area`.
    pub fn foot_area(&self, area: Rect) -> Rect {
        let h = self.foot.min(area.height);
        Rect::new(area.x, area.bottom() - h, area.width, h)
    }
}

/// A dashed box at `r` with `words` centered in it: the presenter's next stop at the deck's end.
fn dashed(look: &Look, buf: &mut Buffer, r: Rect, words: &str) {
    if r.width < 3 || r.height < 2 {
        return;
    }
    let g = look.glyphs();
    let b = look.box_glyphs("radius-surface");
    let edge = Style::new().fg(look.token("border"));
    for x in r.left() + 1..r.right() - 1 {
        if let Some(c) = buf.cell_mut((x, r.y)) {
            c.set_symbol(g.dashed_across).set_style(edge);
        }
        if let Some(c) = buf.cell_mut((x, r.bottom() - 1)) {
            c.set_symbol(g.dashed_across).set_style(edge);
        }
    }
    for y in r.top() + 1..r.bottom() - 1 {
        if let Some(c) = buf.cell_mut((r.x, y)) {
            c.set_symbol(g.dashed_down).set_style(edge);
        }
        if let Some(c) = buf.cell_mut((r.right() - 1, y)) {
            c.set_symbol(g.dashed_down).set_style(edge);
        }
    }
    if let Some(c) = buf.cell_mut((r.x, r.y)) {
        c.set_symbol(b.top_start).set_style(edge);
    }
    if let Some(c) = buf.cell_mut((r.right() - 1, r.y)) {
        c.set_symbol(b.top_end).set_style(edge);
    }
    if let Some(c) = buf.cell_mut((r.x, r.bottom() - 1)) {
        c.set_symbol(b.bottom_start).set_style(edge);
    }
    if let Some(c) = buf.cell_mut((r.right() - 1, r.bottom() - 1)) {
        c.set_symbol(b.bottom_end).set_style(edge);
    }
    let inner = r.width.saturating_sub(4) as usize;
    let words = text::truncate(words, inner, g.ellipsis);
    let w = text::width(&words) as u16;
    let style = TextRole::Body.style(look).fg(look.token("muted-foreground"));
    buf.set_stringn(r.x + (r.width - w) / 2, r.y + (r.height - 1) / 2, words, inner, style);
}

impl StatefulWidget for &Deck<'_> {
    type State = DeckState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut DeckState) {
        let area = area.intersection(buf.area);
        state.areas = Areas::default();
        if area.width < 4 || area.height < 3 {
            return;
        }
        let audience_full = state.fullscreen && state.view == DeckView::Audience;
        let controls = self.controls && !audience_full;
        let foot = self.foot.min(area.height.saturating_sub(2));
        let mut room = Rect::new(area.x, area.y, area.width, area.height - foot);
        if state.fullscreen && state.view == DeckView::Presenter {
            // The presenter's full screen on the page's ground, padded 16 px.
            buf.set_style(room, Style::new().bg(self.look.token("background")));
            room = Rect::new(
                room.x + 2,
                room.y + 1,
                room.width.saturating_sub(4),
                room.height.saturating_sub(2),
            );
        }
        let control_row = if controls && room.height > 2 {
            let r = Rect::new(room.x, room.bottom() - 1, room.width, 1);
            room.height -= 1;
            Some(r)
        } else {
            None
        };
        let letterbox = self.fill || state.fullscreen;
        let stage = match state.view {
            DeckView::Audience => self.draw_main(buf, room, state, letterbox),
            DeckView::Presenter => {
                let wide = room.width >= crate::cells::cols(768.0);
                if wide {
                    let main_w = room.width * 2 / 3;
                    let main = Rect::new(room.x, room.y, main_w.saturating_sub(1), room.height);
                    let aside = Rect::new(room.x + main_w + 1, room.y, room.width - main_w - 1, room.height);
                    let s = self.draw_main(buf, main, state, false);
                    self.draw_aside(buf, aside, state);
                    s
                } else {
                    let main_h = (room.height * 3 / 5).max(3).min(room.height);
                    let main = Rect::new(room.x, room.y, room.width, main_h);
                    let s = self.draw_main(buf, main, state, false);
                    let aside_y = s.bottom() + 1;
                    let aside = Rect::new(room.x, aside_y, room.width, room.bottom().saturating_sub(aside_y));
                    if aside.height >= 2 {
                        self.draw_aside(buf, aside, state);
                    }
                    s
                }
            }
        };
        state.areas.stage = stage;
        if let Some(row) = control_row {
            // The controls under the stage where it stands at the room's top, else at the room's foot.
            let y = if letterbox || state.view == DeckView::Presenter {
                row.y
            } else {
                stage.bottom().min(row.y)
            };
            state.areas.buttons = self.draw_controls(buf, Rect::new(row.x, y, row.width, 1), state);
        }
    }
}
