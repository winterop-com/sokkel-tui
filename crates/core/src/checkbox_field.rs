//! Checkbox field, from sokkel-design `parts/checkbox-field`.
//!
//! A checkbox with its label beside it and, where the label alone does not say enough, a line
//! under it. The whole row is the label, so a press anywhere on it ticks the box. As its spec's
//! `cells` note reads it:
//!
//! - **The row.** A column of padding either side; the box in one column (`checkbox-on` in
//!   `primary` while ticked, `checkbox-mixed` in `primary` while indeterminate, `checkbox-off` in
//!   `muted-foreground` otherwise), a column, then the label in the body role, which wraps under
//!   itself; the description on the rows under the label in the help role and
//!   `muted-foreground`. Under the pointer the row is washed in hover's flat ground.
//! - **The dot.** `status-dot` in the kind color, then a column, before the label.
//! - **Quiet.** The label in `muted-foreground` in the state `quiet` names, crossed out as well
//!   while ticked with [`Quiet::Checked`].
//! - **Critical.** The row in a box of `critical/30`'s flat edge, a column in, on `critical/4`'s
//!   flat ground, with no hover wash.
//! - **Focus.** `focus-ring-start` and `focus-ring-end` in `ring` in the columns either side of
//!   the box.
//! - **Disabled or shut.** The box and the words in `faint`, the cells form of disabled-opacity. A
//!   shut box (a `reason`) stays a stop and its reason is said in the status line while it has
//!   focus ([`CheckboxField::tip`]); a disabled one is passed over.
//!
//! [`CheckboxList`] stacks fields under a title in the label role, with no row between them.
//! [`Checkbox`] is the box alone, for a row or a cell that names it, invalid where a form marks it.

use crate::chip::Kind;
use crate::keys::{KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Widget};

/// Which state sets the label quiet (`quiet`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quiet {
    /// While ticked, struck through too: a step that is done.
    Checked,
    /// While not ticked: a toggle whose thing is hidden while off.
    Unchecked,
}

/// The row's tone (`tone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckboxTone {
    #[default]
    Plain,
    /// An acknowledgement a destructive step waits on: framed in the critical tone.
    Critical,
}

/// The box alone: one column. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct Checkbox<'a> {
    look: &'a Look,
    checked: bool,
    indeterminate: bool,
    invalid: bool,
    focused: bool,
    faded: bool,
}

/// The box's columns: one, or the ASCII form's three (`[x]`).
fn box_width(look: &Look) -> u16 {
    let g = look.glyphs();
    [g.checkbox_on, g.checkbox_off, g.checkbox_mixed]
        .iter()
        .map(|s| text::width(s) as u16)
        .max()
        .unwrap_or(1)
        .max(1)
}

impl<'a> Checkbox<'a> {
    /// Its columns: one, three in ASCII.
    pub fn width(&self) -> u16 {
        box_width(self.look)
    }

    pub fn new(look: &'a Look, checked: bool) -> Checkbox<'a> {
        Checkbox {
            look,
            checked,
            indeterminate: false,
            invalid: false,
            focused: false,
            faded: false,
        }
    }

    /// Some but not all of what it stands for is ticked: the dash.
    pub fn indeterminate(mut self, on: bool) -> Self {
        self.indeterminate = on;
        self
    }

    /// A form marks the box invalid: its edge's critical, a ticked box keeping its primary.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Keyboard focus: the ring's glyphs in the columns either side.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// Disabled or shut: in `faint`.
    pub fn faded(mut self, on: bool) -> Self {
        self.faded = on;
        self
    }

    fn glyph_and_ink(&self) -> (&'static str, Rgba) {
        let look = self.look;
        let g = look.glyphs();
        let key = |s: &str| format!("checkbox-field.base.{s}.box");
        let (glyph, ink) = if self.indeterminate {
            (
                g.checkbox_mixed,
                look.paint(&key("indeterminate"), "ground")
                    .unwrap_or_else(|| look.color("primary")),
            )
        } else if self.checked {
            (
                g.checkbox_on,
                look.paint(&key("checked"), "ground")
                    .unwrap_or_else(|| look.color("primary")),
            )
        } else if self.invalid {
            let state = if self.focused { "invalid+focus" } else { "invalid" };
            (
                g.checkbox_off,
                look.paint(&key(state), "edge")
                    .unwrap_or_else(|| look.color("critical")),
            )
        } else {
            (g.checkbox_off, look.color("muted-foreground"))
        };
        if self.faded {
            (glyph, look.color("faint"))
        } else {
            (glyph, ink)
        }
    }
}

impl Widget for &Checkbox<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let (glyph, ink) = self.glyph_and_ink();
        let bw = self.width();
        buf.set_stringn(
            area.x,
            area.y,
            glyph,
            area.width as usize,
            Style::new().fg(look.terminal(ink)),
        );
        if self.focused {
            let g = look.glyphs();
            let ring = if self.invalid && !self.checked && !self.indeterminate {
                look.ring("checkbox-field.base.invalid+focus.box", "edge")
                    .unwrap_or_else(|| look.color("critical"))
            } else {
                look.color("ring")
            };
            let ring = look.terminal(ring);
            if area.x > buf.area.x {
                buf[(area.x - 1, area.y)].set_symbol(g.ring_start).set_fg(ring);
            }
            if area.x + bw < buf.area.right() {
                buf[(area.x + bw, area.y)].set_symbol(g.ring_end).set_fg(ring);
            }
        }
    }
}

/// A checkbox with its label. Build it each frame with the app's value and draw it; ask it
/// whether a key or a press ticks it ([`CheckboxField::toggles`], [`CheckboxField::pointer`]).
#[derive(Debug, Clone)]
pub struct CheckboxField<'a> {
    look: &'a Look,
    label: String,
    description: Option<String>,
    checked: bool,
    indeterminate: bool,
    tone: CheckboxTone,
    dot: Option<Kind>,
    quiet: Option<Quiet>,
    disabled: bool,
    reason: Option<String>,
    focused: bool,
    hovered: bool,
}

impl<'a> CheckboxField<'a> {
    pub fn new(look: &'a Look, checked: bool, label: impl Into<String>) -> CheckboxField<'a> {
        CheckboxField {
            look,
            label: label.into(),
            description: None,
            checked,
            indeterminate: false,
            tone: CheckboxTone::Plain,
            dot: None,
            quiet: None,
            disabled: false,
            reason: None,
            focused: false,
            hovered: false,
        }
    }

    /// A line under the label: what ticking it means.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    pub fn indeterminate(mut self, on: bool) -> Self {
        self.indeterminate = on;
        self
    }

    pub fn tone(mut self, tone: CheckboxTone) -> Self {
        self.tone = tone;
        self
    }

    /// A dot in a kind color before the label (a calendar's toggle).
    pub fn dot(mut self, kind: Kind) -> Self {
        self.dot = Some(kind);
        self
    }

    pub fn quiet(mut self, quiet: Quiet) -> Self {
        self.quiet = Some(quiet);
        self
    }

    /// Cannot be ticked or unticked, and out of the tab order.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Why it cannot be ticked or unticked now: shut, still a stop, the reason said in the status
    /// line while it has focus.
    pub fn reason(mut self, words: Option<impl Into<String>>) -> Self {
        self.reason = words.map(Into::into);
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// The pointer over the row: washed hover, unless shut or critical.
    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    fn shut(&self) -> bool {
        self.disabled || self.reason.is_some()
    }

    /// Whether Tab reaches it: every field but a disabled one, a shut one too.
    pub fn is_stop(&self) -> bool {
        !self.disabled
    }

    /// Whether `key` ticks or unticks it: Enter or Space, unless shut. The value it turns to is
    /// `!is_checked()`.
    pub fn toggles(&self, key: KeyPress) -> bool {
        key.is_press() && !self.shut()
    }

    /// Whether a press on its rows (drawn at `area`) ticks or unticks it.
    pub fn pointer(&self, area: Rect, p: Pointer) -> bool {
        let rows = Rect {
            height: self.height(area.width).min(area.height),
            ..area
        };
        p.kind == PointerKind::Press && !self.shut() && rows.contains(p.at)
    }

    /// What the status line says while it has focus: the reason of a shut box.
    pub fn tip(&self) -> Option<String> {
        if self.disabled { None } else { self.reason.clone() }
    }

    /// The columns before the words: the frame's, the padding, the box and its column, the dot.
    fn lead(&self) -> u16 {
        let frame = if self.tone == CheckboxTone::Critical { 1 } else { 0 };
        frame + 2 + box_width(self.look) + if self.dot.is_some() { 2 } else { 0 }
    }

    fn trail(&self) -> u16 {
        1 + if self.tone == CheckboxTone::Critical { 1 } else { 0 }
    }

    fn room(&self, width: u16) -> usize {
        width.saturating_sub(self.lead() + self.trail()).max(1) as usize
    }

    fn lines(&self, width: u16) -> (Vec<String>, Vec<String>) {
        let room = self.room(width);
        let label = text::wrap(&self.label, room);
        let description = self
            .description
            .as_deref()
            .map(|d| text::wrap(d, room))
            .unwrap_or_default();
        (label, description)
    }

    /// Its rows at `width`: the label's, the description's, and the frame's two in the critical tone.
    pub fn height(&self, width: u16) -> u16 {
        let (label, description) = self.lines(width);
        let words = label.len().max(1) as u16 + description.len() as u16;
        words + if self.tone == CheckboxTone::Critical { 2 } else { 0 }
    }

    fn label_quiet(&self) -> bool {
        match self.quiet {
            Some(Quiet::Checked) => self.checked,
            Some(Quiet::Unchecked) => !self.checked,
            None => false,
        }
    }
}

impl Widget for &CheckboxField<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 5 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let glyphs = look.glyphs();
        let shut = self.shut();
        let (label, description) = self.lines(area.width);
        let rows = Rect {
            height: self.height(area.width).min(area.height),
            ..area
        };

        // The row's ground: hover's wash, or the critical tone's box.
        let mut inner = rows;
        if self.tone == CheckboxTone::Critical {
            let key = "checkbox-field.critical.rest.container";
            let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("background"));
            let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("critical"));
            let block = Block::new()
                .borders(Borders::ALL)
                .border_set(look.border_set("radius-control"))
                .border_style(Style::new().fg(t(edge)));
            inner = block.inner(rows);
            block.render(rows, buf);
            buf.set_style(inner, Style::new().bg(t(ground)));
        } else if self.hovered
            && !shut
            && let Some(ground) = look.paint("checkbox-field.plain.hover.container", "ground")
        {
            buf.set_style(rows, Style::new().bg(t(ground)));
        }
        if inner.width < 4 || inner.height == 0 {
            return;
        }

        // The box, a column in, the ring's columns either side of it.
        let bx = inner.x + 1;
        let y = inner.y;
        let boxed = Checkbox::new(look, self.checked)
            .indeterminate(self.indeterminate)
            .focused(self.focused && !self.disabled)
            .faded(shut);
        let bw = boxed.width();
        (&boxed).render(Rect::new(bx, y, bw, 1), buf);

        // The dot, then the words.
        let mut x = bx + bw + 1;
        if let Some(kind) = self.dot {
            let ink = if shut {
                look.color("faint")
            } else {
                look.color(&format!("kind-{}", kind.key()))
            };
            if x < inner.right() {
                buf[(x, y)].set_symbol(glyphs.status_dot).set_fg(t(ink));
            }
            x += 2;
        }
        let room = inner.right().saturating_sub(x + 1);
        if room == 0 {
            return;
        }
        let quiet = self.label_quiet();
        let ink = if shut {
            look.color("faint")
        } else if quiet {
            look.paint("checkbox-field.base.quiet.label", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"))
        } else {
            look.color("foreground")
        };
        let mut style = TextRole::Body.style(look).fg(t(ink));
        if quiet && self.quiet == Some(Quiet::Checked) {
            style = style.add_modifier(Modifier::CROSSED_OUT);
        }
        let mut row = y;
        for line in &label {
            if row >= inner.bottom() {
                return;
            }
            buf.set_stringn(x, row, line, room as usize, style);
            row += 1;
        }
        if label.is_empty() {
            row += 1;
        }
        let dink = if shut {
            look.color("faint")
        } else {
            look.paint("checkbox-field.base.rest.description", "ink")
                .unwrap_or_else(|| look.color("muted-foreground"))
        };
        for line in &description {
            if row >= inner.bottom() {
                return;
            }
            buf.set_stringn(x, row, line, room as usize, TextRole::Help.style(look).fg(t(dink)));
            row += 1;
        }
    }
}

/// A titled list of checkbox fields, one under the other with no row between them.
#[derive(Debug, Clone)]
pub struct CheckboxList<'a> {
    look: &'a Look,
    title: Option<String>,
    fields: Vec<CheckboxField<'a>>,
}

impl<'a> CheckboxList<'a> {
    pub fn new(look: &'a Look, fields: impl IntoIterator<Item = CheckboxField<'a>>) -> CheckboxList<'a> {
        CheckboxList {
            look,
            title: None,
            fields: fields.into_iter().collect(),
        }
    }

    /// The list's title (`listLabel`), naming what the boxes choose among.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = Some(words.into());
        self
    }

    pub fn fields(&self) -> &[CheckboxField<'a>] {
        &self.fields
    }

    /// Its rows at `width`: the title's one and each field's.
    pub fn height(&self, width: u16) -> u16 {
        u16::from(self.title.is_some()) + self.fields.iter().map(|f| f.height(width)).sum::<u16>()
    }

    /// Each field's cells in `area`, in order.
    pub fn areas(&self, area: Rect) -> Vec<Rect> {
        let mut y = area.y + u16::from(self.title.is_some());
        self.fields
            .iter()
            .map(|f| {
                let h = f.height(area.width);
                let r = Rect::new(area.x, y, area.width, h).intersection(area);
                y += h;
                r
            })
            .collect()
    }

    /// The field a press at the pointer ticks or unticks, by its index.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<usize> {
        self.areas(area)
            .into_iter()
            .enumerate()
            .find(|(k, a)| self.fields[*k].pointer(*a, p))
            .map(|(k, _)| k)
    }
}

impl Widget for &CheckboxList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        if let Some(title) = &self.title {
            let w = text::truncate(title, area.width as usize, look.glyphs().ellipsis);
            buf.set_string(
                area.x,
                area.y,
                w,
                TextRole::Label.style(look).fg(look.token("foreground")),
            );
        }
        for (f, a) in self.fields.iter().zip(self.areas(area)) {
            f.render(a, buf);
        }
    }
}
