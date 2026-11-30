//! ComputedField, from sokkel-design `parts/computed-field`.
//!
//! An answer a form works out itself: its label with a note that it is worked out, the value read
//! only where an input would stand, and under it why it is what it is, the rule as written on a
//! line of its own. Until the answers it reads are given it says so in the value's place. It is
//! never a stop and has no issues.
//!
//! In cells (the spec's `cells` note) the label, the control and the why are one row each: the
//! hint a column after the label in its own paint; the control on its flat ground with the input
//! edge at its ends, the value and its unit after a space, or the pending words in
//! `muted-foreground`; the calculator and a column before the why, wrapped after it, and the
//! formula under it lined up with it. The terminal has one face: the formula and a numeric value
//! draw as the rest do.

use crate::field_frame::{self, ControlColors, Frame};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// The words a computed field says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedWords {
    pub pending: String,
    pub computed: String,
}

impl Default for ComputedWords {
    fn default() -> ComputedWords {
        ComputedWords {
            pending: "Worked out once the answers it reads are given".into(),
            computed: "worked out".into(),
        }
    }
}

/// A computed field. Build it each frame from the worked-out value.
#[derive(Debug, Clone)]
pub struct ComputedField<'a> {
    look: &'a Look,
    label: String,
    value: Option<String>,
    unit: Option<String>,
    why: String,
    formula: Option<String>,
    description: Option<String>,
    words: ComputedWords,
}

impl<'a> ComputedField<'a> {
    /// `value` is the answer as shown, none until it can be worked out; `why` the rule in a
    /// sentence.
    pub fn new(
        look: &'a Look,
        label: impl Into<String>,
        value: Option<impl Into<String>>,
        why: impl Into<String>,
    ) -> ComputedField<'a> {
        ComputedField {
            look,
            label: label.into(),
            value: value.map(Into::into),
            unit: None,
            why: why.into(),
            formula: None,
            description: None,
            words: ComputedWords::default(),
        }
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The rule as written, on a line of its own under the why.
    pub fn formula(mut self, formula: impl Into<String>) -> Self {
        self.formula = Some(formula.into());
        self
    }

    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    pub fn words(mut self, words: ComputedWords) -> Self {
        self.words = words;
        self
    }

    /// Never a stop: nothing is typed in it.
    pub fn stops(&self) -> usize {
        0
    }

    /// What the control shows: the value and its unit, or none while pending.
    pub fn shown(&self) -> Option<String> {
        let v = self.value.as_ref()?;
        Some(match &self.unit {
            Some(u) => format!("{v} {u}"),
            None => v.clone(),
        })
    }

    fn frame(&self) -> Frame<'a> {
        let mut f = Frame::new(self.look, self.label.clone());
        f.hint = Some(self.words.computed.clone());
        f.hint_ink = self.look.paint("computed-field.base.rest.hint", "ink");
        f.description = self.description.clone();
        f
    }

    fn why_room(width: u16) -> usize {
        width.saturating_sub(2) as usize
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        let room = Self::why_room(width);
        let why = text::wrap(&self.why, room).len() as u16;
        let formula = self.formula.as_ref().map_or(0, |f| text::wrap(f, room).len() as u16);
        self.frame().head_rows(width) + 1 + why + formula
    }
}

impl Widget for &ComputedField<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let frame = self.frame();
        let mut y = frame.draw_head(buf, area);
        if y >= area.bottom() {
            return;
        }
        let key = "computed-field.base.rest.control";
        let page = look.color("background");
        let ground = look.paint(key, "ground").unwrap_or(page);
        let c = ControlColors {
            ground,
            edge: look.paint(key, "edge").unwrap_or(ground),
            ink: look.paint(key, "ink").unwrap_or_else(|| look.color("foreground")),
            quiet: look
                .paint(key, "placeholder")
                .unwrap_or_else(|| look.color("muted-foreground")),
        };
        let row = Rect::new(area.x, y, area.width, 1);
        let base = field_frame::draw_control(look, buf, row, c);
        let room = area.width.saturating_sub(2) as usize;
        let body = TextRole::Body.style(look).patch(base);
        match self.shown() {
            Some(v) => buf.set_stringn(
                row.x + 1,
                y,
                text::truncate(&v, room, glyphs.ellipsis),
                room,
                body.fg(t(c.ink)),
            ),
            None => buf.set_stringn(
                row.x + 1,
                y,
                text::truncate(&self.words.pending, room, glyphs.ellipsis),
                room,
                body.fg(t(c.quiet)),
            ),
        };
        y += 1;

        // The why after the calculator and a column, the formula under it lined up with it.
        let icon_ink = look
            .paint("computed-field.base.rest.whyIcon", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let why_ink = look
            .paint("computed-field.base.rest.why", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let formula_ink = look.paint("computed-field.base.rest.formula", "ink").unwrap_or(why_ink);
        let room = ComputedField::why_room(area.width);
        if y < area.bottom() {
            buf.set_string(
                area.x,
                y,
                field_frame::icon(look, "calculator"),
                TextRole::Help.style(look).fg(t(icon_ink)),
            );
        }
        for line in text::wrap(&self.why, room) {
            if y >= area.bottom() {
                return;
            }
            buf.set_stringn(area.x + 2, y, line, room, TextRole::Help.style(look).fg(t(why_ink)));
            y += 1;
        }
        if let Some(f) = &self.formula {
            for line in text::wrap(f, room) {
                if y >= area.bottom() {
                    return;
                }
                buf.set_stringn(area.x + 2, y, line, room, TextRole::Help.style(look).fg(t(formula_ink)));
                y += 1;
            }
        }
    }
}
