//! Tour, from sokkel-design `parts/tour`.
//!
//! A guided tour of a page: one step at a time, each a card beside the part of the page it is
//! about, that part cut out of a dimmed page and outlined. The app hands each step its target as
//! the area it last drew that part in; a step with none, or one off the window, dims the whole
//! window and stands the card in the middle. The tour is a layer the app draws last.
//!
//! In cells (the spec has no `cells` note; sokkel-tui's reading, proposal c15):
//! - The dim is the layers' scrim ([`Look::scrim`], T2) over the window but the target. The
//!   spotlight is a box by `radius-control` in the spotlight's ring (`primary`) in the cells round
//!   the target (its 4 px room rounds up to a column and a row); its 2 px width is one cell's line.
//! - The card is a box 320 px wide (38 columns, at most the window less 4) in `border` on
//!   `popover`, by `radius-surface`, padded a column. It stands a row (12 px) under the outline
//!   (bottom, the default), over it, or a column before or after it, flipped where there is no
//!   room; in the middle without a target. Its pieces are 12 px apart: a blank row between them at
//!   regular, none at compact.
//! - The head is the title in the head role and, at its end, where the tour is (`2 of 4`) in the
//!   help role in `muted-foreground`; the body the step's words wrapped in the body role; the
//!   actions one row: Skip tour (ghost, sm) at the start, Back (outline, sm) from the second step
//!   and Next (sm), or Done on the last, at the end ([`crate::Button`]).
//! - Keys (the spec's `keyboard`): Enter presses the button with focus, which starts on Next;
//!   Escape ends the tour. Tab and Shift+Tab move focus between the buttons, round, as a dialog's
//!   do; the page under the dim takes no keys and no presses.

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::cells::{cols, gap_rows};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Clear, Widget};

/// The card's width, in px (`sizes.card.width`).
const CARD_PX: f64 = 320.0;

/// Which side of its target a step's card stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TourSide {
    #[default]
    Bottom,
    Top,
    Start,
    End,
}

/// One step of the tour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TourStep {
    pub title: String,
    pub words: String,
    /// Where the part the step is about was last drawn; none centers the card.
    pub target: Option<Rect>,
    pub side: TourSide,
}

impl TourStep {
    pub fn new(title: impl Into<String>, words: impl Into<String>) -> TourStep {
        TourStep {
            title: title.into(),
            words: words.into(),
            target: None,
            side: TourSide::Bottom,
        }
    }

    pub fn target(mut self, target: Rect) -> Self {
        self.target = Some(target);
        self
    }

    pub fn side(mut self, side: TourSide) -> Self {
        self.side = side;
        self
    }
}

/// The tour's words, with sokkel-ui's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TourWords {
    /// `{step}` (from 1) and `{steps}` written in.
    pub progress: String,
    pub back: String,
    pub next: String,
    pub done: String,
    pub skip: String,
}

impl Default for TourWords {
    fn default() -> TourWords {
        TourWords {
            progress: "{step} of {steps}".into(),
            back: "Back".into(),
            next: "Next".into(),
            done: "Done".into(),
            skip: "Skip tour".into(),
        }
    }
}

/// Which button has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TourFocus {
    Skip,
    Back,
    #[default]
    Next,
}

/// What lives between frames: the tour showing or not, the step, focus and where the buttons were
/// drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TourState {
    pub open: bool,
    /// The step shown, from 0.
    pub step: usize,
    pub focus: TourFocus,
    buttons: [Option<Rect>; 3],
    card: Rect,
}

impl TourState {
    /// A tour showing its first step, focus on Next.
    pub fn start() -> TourState {
        TourState {
            open: true,
            ..TourState::default()
        }
    }

    /// Where the card was last drawn.
    pub fn card(&self) -> Rect {
        self.card
    }
}

/// What a key or the pointer did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TourEvent {
    Ignored,
    /// Focus moved.
    Moved,
    /// The tour moved to this step (`onStepChange`).
    Step(usize),
    /// The tour ended: done, skipped or Escape (`onOpenChange(false)`).
    OpenChange(bool),
}

/// A tour. Build it each frame and draw it last with [`Tour::render`].
#[derive(Debug, Clone)]
pub struct Tour<'a> {
    look: &'a Look,
    steps: Vec<TourStep>,
    words: TourWords,
}

impl<'a> Tour<'a> {
    pub fn new(look: &'a Look, steps: impl IntoIterator<Item = TourStep>) -> Tour<'a> {
        Tour {
            look,
            steps: steps.into_iter().collect(),
            words: TourWords::default(),
        }
    }

    pub fn words(mut self, words: TourWords) -> Self {
        self.words = words;
        self
    }

    pub fn steps(&self) -> &[TourStep] {
        &self.steps
    }

    fn last(&self, state: &TourState) -> bool {
        state.step + 1 >= self.steps.len()
    }

    /// Where the tour is: `2 of 4`.
    pub fn progress(&self, state: &TourState) -> String {
        self.words
            .progress
            .replace("{step}", &(state.step + 1).to_string())
            .replace("{steps}", &self.steps.len().to_string())
    }

    /// The buttons shown, in Tab's order.
    fn stops(&self, state: &TourState) -> Vec<TourFocus> {
        let mut s = vec![TourFocus::Skip];
        if state.step > 0 {
            s.push(TourFocus::Back);
        }
        s.push(TourFocus::Next);
        s
    }

    fn press(&self, state: &mut TourState, which: TourFocus) -> TourEvent {
        match which {
            TourFocus::Skip => self.end(state),
            TourFocus::Back if state.step > 0 => {
                state.step -= 1;
                if state.step == 0 {
                    state.focus = TourFocus::Next;
                }
                TourEvent::Step(state.step)
            }
            TourFocus::Back => TourEvent::Ignored,
            TourFocus::Next if self.last(state) => self.end(state),
            TourFocus::Next => {
                state.step += 1;
                state.focus = TourFocus::Next;
                TourEvent::Step(state.step)
            }
        }
    }

    fn end(&self, state: &mut TourState) -> TourEvent {
        state.open = false;
        state.focus = TourFocus::Next;
        TourEvent::OpenChange(false)
    }

    /// Answer a key while the tour shows: Enter or Space presses the button with focus, Escape
    /// ends it, Tab and Shift+Tab move between the buttons.
    pub fn handle(&self, state: &mut TourState, key: KeyPress) -> TourEvent {
        if !state.open || key.ctrl || key.alt || self.steps.is_empty() {
            return TourEvent::Ignored;
        }
        let stops = self.stops(state);
        let at = stops.iter().position(|&f| f == state.focus).unwrap_or(stops.len() - 1);
        match key.key {
            Key::Escape => self.end(state),
            Key::Enter | Key::Char(' ') => self.press(state, stops[at]),
            Key::Tab => {
                state.focus = stops[(at + 1) % stops.len()];
                TourEvent::Moved
            }
            Key::BackTab => {
                state.focus = stops[(at + stops.len() - 1) % stops.len()];
                TourEvent::Moved
            }
            _ => TourEvent::Ignored,
        }
    }

    /// A pointer event: a press on a button presses it; the page under the dim takes none.
    pub fn pointer(&self, state: &mut TourState, p: Pointer) -> TourEvent {
        if !state.open || p.kind != PointerKind::Press {
            return TourEvent::Ignored;
        }
        let which = [TourFocus::Skip, TourFocus::Back, TourFocus::Next];
        for (k, r) in state.buttons.iter().enumerate() {
            if r.is_some_and(|r| r.contains(p.at)) {
                state.focus = which[k];
                return self.press(state, which[k]);
            }
        }
        TourEvent::Ignored
    }

    /// What the status line says: the step's title and where the tour is.
    pub fn tip(&self, state: &TourState) -> Option<String> {
        let s = self.steps.get(state.step).filter(|_| state.open)?;
        Some(format!("{}, {}", s.title, self.progress(state)))
    }

    fn buttons(&self, state: &TourState) -> (Button<'a>, Option<Button<'a>>, Button<'a>) {
        let look = self.look;
        let skip = Button::new(look, self.words.skip.clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Sm)
            .focused(state.focus == TourFocus::Skip);
        let back = (state.step > 0).then(|| {
            Button::new(look, self.words.back.clone())
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Sm)
                .focused(state.focus == TourFocus::Back)
        });
        let next = Button::new(
            look,
            if self.last(state) {
                self.words.done.clone()
            } else {
                self.words.next.clone()
            },
        )
        .size(ButtonSize::Sm)
        .focused(state.focus == TourFocus::Next);
        (skip, back, next)
    }

    /// The target on the window, where the step has one on it.
    fn target(&self, window: Rect, state: &TourState) -> Option<Rect> {
        let t = self.steps.get(state.step)?.target?;
        let t = t.intersection(window);
        (!t.is_empty()).then_some(t)
    }

    /// Where the card stands for the step shown in `window`.
    pub fn card_area(&self, window: Rect, state: &TourState) -> Rect {
        let Some(step) = self.steps.get(state.step) else {
            return Rect::default();
        };
        let w = cols(CARD_PX)
            .min(window.width.saturating_sub(4))
            .max(12.min(window.width));
        let gap = gap_rows(self.look, 12.0);
        let body = text::wrap(&step.words, w.saturating_sub(4) as usize).len().max(1) as u16;
        let h = (2 + 1 + gap + body + gap + 1).min(window.height);
        let clamp_x = |x: i32| -> u16 { x.clamp(window.x as i32, window.right().saturating_sub(w) as i32) as u16 };
        let clamp_y = |y: i32| -> u16 { y.clamp(window.y as i32, window.bottom().saturating_sub(h) as i32) as u16 };
        let Some(t) = self.target(window, state) else {
            return Rect::new(
                window.x + window.width.saturating_sub(w) / 2,
                window.y + window.height.saturating_sub(h) / 2,
                w,
                h,
            );
        };
        // The outline stands a cell round the target; the card a row or a column past it.
        let (top, bottom) = (t.y as i32 - 2, t.bottom() as i32 + 1);
        let (start, end) = (t.x as i32 - 2, t.right() as i32 + 1);
        let fits_below = bottom + 1 + h as i32 <= window.bottom() as i32;
        let fits_above = top - h as i32 >= window.y as i32;
        let fits_after = end + 1 + w as i32 <= window.right() as i32;
        let fits_before = start - w as i32 >= window.x as i32;
        let side = match step.side {
            TourSide::Bottom if !fits_below && fits_above => TourSide::Top,
            TourSide::Top if !fits_above && fits_below => TourSide::Bottom,
            TourSide::End if !fits_after && fits_before => TourSide::Start,
            TourSide::Start if !fits_before && fits_after => TourSide::End,
            s => s,
        };
        match side {
            TourSide::Bottom => Rect::new(clamp_x(t.x as i32 - 1), clamp_y(bottom + 1), w, h),
            TourSide::Top => Rect::new(clamp_x(t.x as i32 - 1), clamp_y(top - h as i32), w, h),
            TourSide::End => Rect::new(clamp_x(end + 2), clamp_y(t.y as i32 - 1), w, h),
            TourSide::Start => Rect::new(clamp_x(start - 1 - w as i32), clamp_y(t.y as i32 - 1), w, h),
        }
    }

    /// Draw the tour over `window`: last, over the page.
    pub fn render(&self, window: Rect, buf: &mut Buffer, state: &mut TourState) {
        state.buttons = [None; 3];
        let window = window.intersection(buf.area);
        if !state.open || self.steps.is_empty() || window.width < 16 || window.height < 6 {
            return;
        }
        if state.step >= self.steps.len() {
            state.step = self.steps.len() - 1;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);

        // The dim, the target cut out of it, and the outline round it.
        match self.target(window, state) {
            None => look.scrim(buf, window),
            Some(tg) => {
                let above = Rect::new(window.x, window.y, window.width, tg.y - window.y);
                let below = Rect::new(window.x, tg.bottom(), window.width, window.bottom() - tg.bottom());
                let before = Rect::new(window.x, tg.y, tg.x - window.x, tg.height);
                let after = Rect::new(tg.right(), tg.y, window.right() - tg.right(), tg.height);
                for r in [above, below, before, after] {
                    look.scrim(buf, r);
                }
                let ring = look
                    .ring("tour.base.rest.spotlight", "ring")
                    .unwrap_or_else(|| look.color("primary"));
                let bx = look.box_glyphs("radius-control");
                let st = Style::new().fg(t(ring));
                let (x0, y0) = (tg.x as i32 - 1, tg.y as i32 - 1);
                let (x1, y1) = (tg.right() as i32, tg.bottom() as i32);
                let mut put = |x: i32, y: i32, g: &str| {
                    if x >= window.x as i32
                        && x < window.right() as i32
                        && y >= window.y as i32
                        && y < window.bottom() as i32
                    {
                        buf[(x as u16, y as u16)].set_symbol(g).set_style(st);
                    }
                };
                for x in x0 + 1..x1 {
                    put(x, y0, bx.across);
                    put(x, y1, bx.across);
                }
                for y in y0 + 1..y1 {
                    put(x0, y, bx.down);
                    put(x1, y, bx.down);
                }
                put(x0, y0, bx.top_start);
                put(x1, y0, bx.top_end);
                put(x0, y1, bx.bottom_start);
                put(x1, y1, bx.bottom_end);
            }
        }

        // The card.
        let area = self.card_area(window, state).intersection(window);
        state.card = area;
        if area.width < 12 || area.height < 4 {
            return;
        }
        let step = &self.steps[state.step];
        let ground = look.color("popover");
        let ink = look.color("popover-foreground");
        let edge = look.color("border");
        let quiet = look.color("muted-foreground");
        let page = look.color("background");
        Clear.render(area, buf);
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-surface"))
            .border_style(Style::new().fg(t(edge)).bg(t(page)));
        let inner = block.inner(area);
        block.render(area, buf);
        buf.set_style(inner, Style::new().bg(t(ground)).fg(t(ink)));
        let x = inner.x + 1;
        let room = inner.width.saturating_sub(2);
        let gap = gap_rows(look, 12.0);
        let mut y = inner.y;

        let progress = self.progress(state);
        let pw = text::width(&progress) as u16;
        let title_room = room.saturating_sub(pw + 1) as usize;
        buf.set_string(
            x,
            y,
            text::truncate(&step.title, title_room, glyphs.ellipsis),
            TextRole::Head.style(look).fg(t(ink)),
        );
        if pw < room {
            buf.set_string(x + room - pw, y, &progress, TextRole::Help.style(look).fg(t(quiet)));
        }
        y += 1 + gap;
        let actions_y = inner.bottom().saturating_sub(1);
        for line in text::wrap(&step.words, room as usize) {
            if y + gap >= actions_y {
                break;
            }
            buf.set_string(x, y, line, TextRole::Body.style(look).fg(t(ink)));
            y += 1;
        }

        let (skip, back, next) = self.buttons(state);
        let sw = skip.width().min(room.saturating_sub(2));
        // A column between each end's focus ring and the box.
        let sr = Rect::new(x + 1, actions_y, sw, 1);
        skip.render(sr, buf);
        state.buttons[0] = Some(sr);
        let nw = next.width();
        let nr = Rect::new((x + room).saturating_sub(nw + 1), actions_y, nw, 1);
        if let Some(b) = back {
            let bw = b.width();
            let br = Rect::new(nr.x.saturating_sub(bw + 1), actions_y, bw, 1);
            if br.x > sr.right() + 1 {
                b.render(br, buf);
                state.buttons[1] = Some(br);
            }
        }
        if nr.x > sr.right() {
            next.render(nr, buf);
            state.buttons[2] = Some(nr);
        }
    }
}
