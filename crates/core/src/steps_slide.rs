//! StepsSlide, from sokkel-design `parts/steps-slide` (preview).
//!
//! Numbered steps revealed one by one: each step's number in a square tile and its text large
//! beside it, the current step's tile in the accent and the others on a raised ground, the steps
//! done in full and those to come dimmed or hidden. In a deck it follows the slide's step; outside
//! one every step shows. In cells (proposal c110):
//! - A tile is one row, the number centered in it (56 px across, 44 past four steps, and at least
//!   a column each side of the number), its ground and ink `steps-slide.base.rest.tile`, or
//!   `steps-slide.base.current.tile` for the current step: a number cell in reverse of the slide's
//!   ink and ground, the current one in the accent. Without color the current tile is in reverse
//!   video and the steps to come are dim.
//! - The text, 24 px after the tile (20 past four), is a bold line (600) in
//!   `steps-slide.base.rest.text`, wrapped over the rest of the frame, the tile on its middle row.
//! - A step to come is dimmed in the paints' `later` faded forms (the web's 40%, flattened), or
//!   hidden in its place with [`StepsLater::Hidden`], so the list does not move as steps come in.
//! - The items are 16 px apart (12 past four), and with no room for that, none; the list is
//!   centered in the frame under the header, 32 px under it.
//!
//! The current step is marked for a reader in words, not by its tile alone: in a deck the deck's
//! status line says it ([`crate::Deck::tip`], `Step 2 of 4`); a slide given its own step outside
//! one offers the same words ([`StepsSlide::tip`], `deck.stepOf`), which the app says in the status
//! line while what shows the slide has focus.

use crate::look::{Depth, Look, Rgba};
use crate::slide::{self, Canvas, SlideContent, SlideStep};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::widgets::Widget;

/// More steps than this and the steps slide draws them a size down.
pub const ROOMY_STEPS: usize = 4;

/// How the steps after the current one are drawn (`later`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StepsLater {
    /// Dimmed in their places.
    #[default]
    Dimmed,
    /// Hidden in their places until reached.
    Hidden,
}

/// Where a step stands against the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Done,
    Current,
    Later,
}

/// Each of `count` steps' state with `current` (from 0) the current one, or every one done when it
/// is `None`.
pub fn step_states(count: usize, current: Option<usize>) -> Vec<StepState> {
    (0..count)
        .map(|k| match current {
            None => StepState::Done,
            Some(c) if k < c => StepState::Done,
            Some(c) if k == c => StepState::Current,
            Some(_) => StepState::Later,
        })
        .collect()
}

/// Numbered steps revealed one by one.
#[derive(Debug, Clone)]
pub struct StepsSlide {
    look: Look,
    items: Vec<String>,
    headline: Option<String>,
    kicker: Option<String>,
    step: Option<usize>,
    later: StepsLater,
    step_of: String,
}

impl StepsSlide {
    /// The steps' words, in order (`items`), drawn in `look` in the dark scheme. A deck slide
    /// showing it takes as many steps as it has items ([`StepsSlide::steps`]).
    pub fn new(look: &Look, items: impl IntoIterator<Item = impl Into<String>>) -> StepsSlide {
        StepsSlide {
            look: slide::stage_look(look),
            items: items.into_iter().map(Into::into).collect(),
            headline: None,
            kicker: None,
            step: None,
            later: StepsLater::Dimmed,
            step_of: "Step {number} of {count}".into(),
        }
    }

    pub fn headline(mut self, words: impl Into<String>) -> Self {
        self.headline = Some(words.into());
        self
    }

    pub fn kicker(mut self, words: impl Into<String>) -> Self {
        self.kicker = Some(words.into());
        self
    }

    /// The current step, from 0, in place of the deck slide's (`step`).
    pub fn step(mut self, step: usize) -> Self {
        self.step = Some(step);
        self
    }

    pub fn later(mut self, later: StepsLater) -> Self {
        self.later = later;
        self
    }

    /// How many steps a deck slide showing it takes: one per item.
    pub fn steps(&self) -> usize {
        self.items.len().max(1)
    }

    /// The words the current step is said in, `{number}` and `{count}` put in (`deck.stepOf`,
    /// "Step {number} of {count}").
    pub fn step_of(mut self, words: impl Into<String>) -> Self {
        self.step_of = words.into();
        self
    }

    /// The current step in words for the status line (`Step 2 of 4`), while the slide has its own
    /// step ([`StepsSlide::step`]); in a deck the deck says it ([`crate::Deck::tip`]), and with no
    /// step every step shows and there is none to say.
    pub fn tip(&self) -> Option<String> {
        let count = self.steps();
        let number = self.step?.min(count - 1) + 1;
        Some(
            self.step_of
                .replace("{number}", &number.to_string())
                .replace("{count}", &count.to_string()),
        )
    }
}

impl SlideContent for StepsSlide {
    fn draw(&self, area: Rect, buf: &mut Buffer, at: SlideStep) {
        let area = area.intersection(buf.area);
        let look = &self.look;
        slide::lay_ground(look, area, buf);
        let canvas = Canvas::new(area);
        let frame = canvas.frame();
        let head = slide::draw_header(look, frame, buf, self.kicker.as_deref(), self.headline.as_deref());
        let top = if head > 0 { head + canvas.down(32.0) } else { 0 };
        let room = Rect::new(
            frame.x,
            frame.y + top.min(frame.height),
            frame.width,
            frame.height.saturating_sub(top),
        );
        let roomy = self.items.len() <= ROOMY_STEPS;
        let digits = text::width(&self.items.len().to_string()) as u16;
        let tile = canvas.across(if roomy { 56.0 } else { 44.0 }).max(digits + 2);
        let apart = canvas.across(if roomy { 24.0 } else { 20.0 });
        let words = room.width.saturating_sub(tile + apart).max(1);
        let wrapped: Vec<Vec<String>> = self.items.iter().map(|i| text::wrap(i, words as usize)).collect();
        let mut gap = canvas.down(if roomy { 16.0 } else { 12.0 });
        let rows = |gap: u16| {
            wrapped.iter().map(|w| w.len() as u16).sum::<u16>() + gap * wrapped.len().saturating_sub(1) as u16
        };
        if rows(gap) > room.height {
            gap = 0;
        }
        let mut y = room.y + room.height.saturating_sub(rows(gap)) / 2;
        let states = step_states(self.items.len(), self.step.or(at.step));
        let plain = look.depth() == Depth::None;
        let color = |key: &str, field: &str, later: bool| -> Rgba {
            let c = if later {
                look.faded_as(key, field, "later")
            } else {
                look.paint(key, field)
            };
            c.unwrap_or(Rgba(0, 0, 0, 255))
        };
        for (k, (lines, state)) in wrapped.iter().zip(states).enumerate() {
            let h = lines.len() as u16;
            if y >= room.bottom() {
                break;
            }
            let later = state == StepState::Later;
            if later && self.later == StepsLater::Hidden {
                y += h + gap;
                continue;
            }
            let key = if state == StepState::Current {
                "steps-slide.base.current.tile"
            } else {
                "steps-slide.base.rest.tile"
            };
            let mut tile_style = TextRole::Label
                .style(look)
                .bg(look.terminal(color(key, "ground", later)))
                .fg(look.terminal(color(key, "ink", later)));
            let mut text_style =
                TextRole::Label
                    .style(look)
                    .fg(look.terminal(color("steps-slide.base.rest.text", "ink", later)));
            if plain && state == StepState::Current {
                tile_style = tile_style.add_modifier(Modifier::REVERSED);
            }
            if plain && later {
                tile_style = tile_style.add_modifier(Modifier::DIM);
                text_style = text_style.add_modifier(Modifier::DIM);
            }
            // The tile on the item's middle row, the number centered in it.
            let ty = y + (h - 1) / 2;
            if ty < room.bottom() {
                let number = (k + 1).to_string();
                let n = text::width(&number) as u16;
                let pad = (tile - n) / 2;
                let cell = format!(
                    "{}{}{}",
                    " ".repeat(pad as usize),
                    number,
                    " ".repeat((tile - n - pad) as usize)
                );
                buf.set_stringn(room.x, ty, cell, tile as usize, tile_style);
            }
            let words_at = Rect::new(room.x + tile + apart, y, words, h);
            slide::put_lines(buf, words_at, y, lines, text_style, slide::Align::Start, room.bottom());
            y += h + gap;
        }
    }
}

impl Widget for &StepsSlide {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf, SlideStep::OUTSIDE);
    }
}
