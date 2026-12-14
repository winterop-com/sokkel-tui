//! Rating, from sokkel-design `parts/rating` (preview).
//!
//! A rating in stars: chosen as a radio group, or shown.
//!
//! In cells (its spec's `cells` note, from sokkel-tui's proposal c9) it is
//! one row of `max` stars a column apart (2 px rounds up to one), `sm` and `md` alike. A star given
//! is the star glyph in the star's ink (`warning`); one not given is the empty star in
//! `muted-foreground`, opaque, since a cell cannot draw it at 40 percent. Shown, a fraction is
//! rounded to the nearest whole star (a cell holds no part of a star); its words keep the figure
//! ([`Rating::rated`]). As a choice, keyboard focus on a star is the ring in the gaps beside it (a
//! star is a one-row control; T4), the stars under the pointer the given glyph in `muted-foreground` (no paint holds 70 percent), and its words
//! are said in the status line ([`Rating::tip`]).

use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look};
use crate::text::Plural;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// A rating's words, with sokkel-ui's English defaults: a star's name in a choice, and the shown
/// rating's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatingWords {
    /// `{count}` and `{total}` written in, its form by the total (`1 of 5 stars`, `1 of 1 star`).
    pub star: Plural,
    /// `{stars}` and `{total}` written in.
    pub rated: String,
}

impl Default for RatingWords {
    fn default() -> RatingWords {
        RatingWords {
            star: Plural::new("{count} of {total} star", "{count} of {total} stars"),
            rated: "Rated {stars} of {total}".into(),
        }
    }
}

/// A rating. Build it each frame, draw it, and hand it keys and presses when it is a choice.
#[derive(Debug, Clone)]
pub struct Rating<'a> {
    look: &'a Look,
    label: String,
    value: f64,
    max: u32,
    choice: bool,
    disabled: bool,
    focused: bool,
    hovered: Option<u32>,
    words: RatingWords,
}

impl<'a> Rating<'a> {
    /// `label` says what the stars rate; `value` the stars given, which may be a fraction when
    /// shown.
    pub fn new(look: &'a Look, label: impl Into<String>, value: f64) -> Rating<'a> {
        Rating {
            look,
            label: label.into(),
            value: value.max(0.0),
            max: 5,
            choice: false,
            disabled: false,
            focused: false,
            hovered: None,
            words: RatingWords::default(),
        }
    }

    /// How many stars there are, 5 by default.
    pub fn max(mut self, max: u32) -> Self {
        self.max = max.max(1);
        self
    }

    /// A choice (`onValueChange`): each star a radio button, picked by a press or the arrows.
    pub fn choice(mut self, on: bool) -> Self {
        self.choice = on;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keyboard focus, on the star given or the first.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// The pointer over star `star` (from 1).
    pub fn hovered(mut self, star: Option<u32>) -> Self {
        self.hovered = star;
        self
    }

    pub fn words(mut self, words: RatingWords) -> Self {
        self.words = words;
        self
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// Its width: the stars and the gaps between them.
    pub fn width(&self) -> u16 {
        (2 * self.max - 1) as u16
    }

    /// The stars drawn given: the value, rounded to a whole star.
    pub fn given(&self) -> u32 {
        (self.value.round() as u32).min(self.max)
    }

    /// Whether it takes keys and presses: a choice not turned off.
    pub fn is_choice(&self) -> bool {
        self.choice && !self.disabled
    }

    /// The star keyboard focus stands on, from 1: the one given, or the first.
    fn focus_star(&self) -> u32 {
        self.given().max(1)
    }

    /// A star's name: `3 of 5 stars`, the plural on the total (`1 of 5 stars`, `1 of 1 star`).
    pub fn star_words(&self, count: u32) -> String {
        let star = &self.words.star;
        let form = if self.max == 1 { &star.one } else { &star.other };
        form.replace("{count}", &count.to_string())
            .replace("{total}", &self.max.to_string())
    }

    /// The shown rating's words, its figure kept: `Rated 3.6 of 5`.
    pub fn rated(&self) -> String {
        let stars = if self.value.fract() == 0.0 {
            format!("{}", self.value as u32)
        } else {
            format!("{:.1}", self.value)
        };
        self.words
            .rated
            .replace("{stars}", &stars)
            .replace("{total}", &self.max.to_string())
    }

    /// What the status line says while a star has focus: the group's label and the star's name.
    pub fn tip(&self) -> Option<String> {
        (self.focused && self.is_choice()).then(|| format!("{}, {}", self.label, self.star_words(self.focus_star())))
    }

    /// A key while it has focus: the stars it gives now, where it changed them. Right gives one
    /// more, Left one fewer, as a radio group moves.
    pub fn handle(&self, key: KeyPress) -> Option<u32> {
        if !self.is_choice() || key.ctrl || key.alt {
            return None;
        }
        let given = self.given();
        match key.key {
            Key::Right if given < self.max => Some(given + 1),
            Key::Left if given > 0 => Some(given - 1),
            _ => None,
        }
    }

    /// The star at `at` in `area`, from 1.
    pub fn star_at(&self, area: Rect, at: Position) -> Option<u32> {
        if at.y != area.y || at.x < area.x {
            return None;
        }
        let dx = at.x - area.x;
        // A gap belongs to the star before it, so the row has no dead cells.
        let k = dx as u32 / 2 + 1;
        (dx < self.width() + 1 && k <= self.max).then_some(k)
    }

    /// A pointer event in `area`: the stars picked, or 0 when the count given is pressed again.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<u32> {
        if !self.is_choice() || p.kind != PointerKind::Press {
            return None;
        }
        let k = self.star_at(area, p.at)?;
        Some(if k == self.given() { 0 } else { k })
    }
}

impl Widget for Rating<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let key = "rating.base.rest.star";
        let empty_ink = look.color("muted-foreground");
        // Turned off, a star given has no faded paint of its own: it keeps its glyph in the quiet
        // ink, as the pointer's preview does.
        let given_ink = if self.disabled {
            look.faded(key, "ink").unwrap_or(empty_ink)
        } else {
            look.paint(key, "ink").unwrap_or_else(|| look.color("warning"))
        };
        let preview_ink = empty_ink;
        let given = self.given();
        let hover = if self.is_choice() { self.hovered } else { None };
        let bare = look.depth() == Depth::None;
        let focus = (self.focused && self.is_choice()).then(|| self.focus_star());

        for k in 1..=self.max {
            let x = area.x + 2 * (k - 1) as u16;
            if x >= area.right() {
                break;
            }
            let (g, c) = match hover {
                Some(h) if k <= h && k > given => (glyphs.star, preview_ink),
                _ if k <= given => (glyphs.star, given_ink),
                _ => (glyphs.star_empty, empty_ink),
            };
            let mut st = Style::new().fg(t(c));
            if focus == Some(k) && bare {
                st = st.add_modifier(Modifier::REVERSED);
            }
            buf[(x, area.y)].set_symbol(g).set_style(st);
        }

        // Keyboard focus: the ring in the gap beside the star, each side.
        if let (Some(k), false) = (focus, bare) {
            let ring = look
                .ring("rating.base.focus.star", "outline")
                .or_else(|| look.ring("rating.base.focus.star", "ring"))
                .unwrap_or_else(|| look.color("ring"));
            let x = area.x + 2 * (k - 1) as u16;
            let whole = buf.area;
            if x > whole.x {
                buf[(x - 1, area.y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            }
            if x + 1 < whole.right() {
                buf[(x + 1, area.y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
    }
}
