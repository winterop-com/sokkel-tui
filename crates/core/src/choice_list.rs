//! ChoiceList, from sokkel-design `parts/choice-list`.
//!
//! Pick one of a few choices, each a row with its radio, its name and a line saying what choosing
//! it means. The whole row is pressable and the chosen one is filled.
//!
//! In cells (sokkel-tui's reading, proposal c11) a choice is its label's row and, with a
//! description, a second row under it, padded a column across (10 px rounds to one) and no row down
//! (8 px); the choices stand with no blank row between (2 px). The radio is one cell, a column after
//! the pad and a column before the words (12 px rounds to one): glyphs.json has no radio, so a
//! chosen one is `status-dot` in the chosen radio's ground (`primary`), one not chosen `grid-dot` in
//! the radio's edge (`input`), which keeps the two apart without color too. The chosen row is on
//! `choice-list.base.chosen.row`'s ground (`secondary`), a row under the pointer on the hover
//! ground, across all its rows. The label is the body role (`text.sm` at 450 is not bold in a
//! cell), the description `muted-foreground`. Keyboard focus, on the chosen choice or the first, is
//! the ring in the cells beside its radio; without color, the radio in reverse video. The list is
//! one stop: the arrows move and choose, wrapping, and Space chooses.

use crate::chip::put;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// One choice: its value, its name and what choosing it means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceOption {
    pub value: String,
    pub label: String,
    pub description: Option<String>,
}

impl ChoiceOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> ChoiceOption {
        ChoiceOption {
            value: value.into(),
            label: label.into(),
            description: None,
        }
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// A choice list. Build it each frame with the chosen value, draw it, and hand it keys and presses:
/// they give the choice chosen.
#[derive(Debug, Clone)]
pub struct ChoiceList<'a> {
    look: &'a Look,
    options: Vec<ChoiceOption>,
    value: Option<String>,
    label: Option<String>,
    focused: bool,
    hovered: Option<usize>,
    surface: Option<&'a str>,
}

impl<'a> ChoiceList<'a> {
    pub fn new(look: &'a Look, options: impl IntoIterator<Item = ChoiceOption>) -> ChoiceList<'a> {
        ChoiceList {
            look,
            options: options.into_iter().collect(),
            value: None,
            label: None,
            focused: false,
            hovered: None,
            surface: None,
        }
    }

    /// The chosen value.
    pub fn value(mut self, value: Option<impl Into<String>>) -> Self {
        self.value = value.map(Into::into);
        self
    }

    /// The list's name, said in the status line where no visible heading names it.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// The pointer over choice `k`.
    pub fn hovered(mut self, k: Option<usize>) -> Self {
        self.hovered = k;
        self
    }

    /// The surface it stands on, other than the page (`popover`, `card`).
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn options(&self) -> &[ChoiceOption] {
        &self.options
    }

    /// The chosen choice, by its place.
    pub fn chosen(&self) -> Option<usize> {
        let v = self.value.as_deref()?;
        self.options.iter().position(|o| o.value == v)
    }

    /// The choice keyboard focus stands on: the chosen one, or the first.
    pub fn focus_index(&self) -> usize {
        self.chosen().unwrap_or(0)
    }

    fn rows_of(o: &ChoiceOption) -> u16 {
        1 + u16::from(o.description.is_some())
    }

    pub fn height(&self) -> u16 {
        self.options.iter().map(Self::rows_of).sum()
    }

    /// Each choice's rows in `area`.
    pub fn row_areas(&self, area: Rect) -> Vec<Rect> {
        let mut y = area.y;
        self.options
            .iter()
            .map(|o| {
                let h = Self::rows_of(o);
                let r = Rect::new(area.x, y, area.width, h);
                y += h;
                r
            })
            .collect()
    }

    /// The choice at `at` in `area`.
    pub fn choice_at(&self, area: Rect, at: Position) -> Option<usize> {
        self.row_areas(area).iter().position(|r| r.contains(at))
    }

    /// A key while the list has focus: the choice chosen now, where it changed.
    pub fn handle(&self, key: KeyPress) -> Option<usize> {
        let n = self.options.len();
        if n == 0 || key.ctrl || key.alt {
            return None;
        }
        let k = self.focus_index();
        match key.key {
            Key::Down | Key::Right => Some((k + 1) % n),
            Key::Up | Key::Left => Some((k + n - 1) % n),
            Key::Char(' ') => Some(k),
            _ => None,
        }
        .filter(|&c| Some(c) != self.chosen())
    }

    /// A pointer event in `area`: a press on a row chooses it.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<usize> {
        if p.kind != PointerKind::Press {
            return None;
        }
        self.choice_at(area, p.at).filter(|&c| Some(c) != self.chosen())
    }

    /// What the status line says while the list has focus: its name and the focused choice's.
    pub fn tip(&self) -> Option<String> {
        if !self.focused {
            return None;
        }
        let o = self.options.get(self.focus_index())?;
        Some(match &self.label {
            Some(l) => format!("{l}, {}", o.label),
            None => o.label.clone(),
        })
    }

    fn surface_paint(&self, key: &str, field: &str) -> Option<Rgba> {
        match self.surface {
            Some(s) => self.look.paint_on(key, field, s),
            None => self.look.paint(key, field),
        }
    }
}

impl Widget for ChoiceList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &ChoiceList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 5 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let chosen = self.chosen();
        let focus = self.focused.then(|| self.focus_index());
        for (k, (o, r)) in self.options.iter().zip(self.row_areas(area)).enumerate() {
            if r.y >= area.bottom() {
                break;
            }
            let r = r.intersection(area);
            let mut base = Style::new();
            let ground = if chosen == Some(k) {
                self.surface_paint("choice-list.base.chosen.row", "ground")
            } else if self.hovered == Some(k) {
                self.surface_paint("choice-list.base.hover.row", "ground")
            } else {
                None
            };
            if let Some(g) = ground {
                base = base.bg(t(g));
                buf.set_style(r, base);
            }
            let (g, ink) = if chosen == Some(k) {
                (
                    glyphs.status_dot,
                    look.paint("choice-list.base.chosen.radio", "ground")
                        .unwrap_or_else(|| look.color("primary")),
                )
            } else {
                (
                    glyphs.dot,
                    look.paint("choice-list.base.rest.radio", "edge")
                        .unwrap_or_else(|| look.color("input")),
                )
            };
            let mut rs = base.fg(t(ink));
            if bare && focus == Some(k) {
                rs = rs.add_modifier(Modifier::REVERSED);
            }
            put(buf, r.x + 1, r.y, r.right(), g, rs);
            let end = r.right() - 1;
            let room = end.saturating_sub(r.x + 3) as usize;
            let label_ink = look
                .paint("choice-list.base.rest.label", "ink")
                .unwrap_or_else(|| look.color("foreground"));
            put(
                buf,
                r.x + 3,
                r.y,
                end,
                &text::truncate(&o.label, room, glyphs.ellipsis),
                TextRole::Body.style(look).patch(base).fg(t(label_ink)),
            );
            if let Some(d) = &o.description
                && r.height > 1
            {
                let ink = look
                    .paint("choice-list.base.rest.description", "ink")
                    .unwrap_or_else(|| look.color("muted-foreground"));
                put(
                    buf,
                    r.x + 3,
                    r.y + 1,
                    end,
                    &text::truncate(d, room, glyphs.ellipsis),
                    TextRole::Body.style(look).patch(base).fg(t(ink)),
                );
            }
            if focus == Some(k) && !bare {
                let ring = look
                    .ring("choice-list.base.focus.radio", "outline")
                    .unwrap_or_else(|| look.color("ring"));
                buf[(r.x, r.y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                buf[(r.x + 2, r.y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
            }
        }
    }
}
