//! Variables bar, from sokkel-design `parts/variables-bar`.
//!
//! The bar across a dashboard's top: its variables, which filter every panel, as labeled chips (a
//! dropdown of choices or a toggle), and at its end the app's controls (the time range, the
//! refresh). The bar wraps on a narrow screen, the end group keeping to the end of its last line.
//!
//! The spec carries no `cells` note yet; this is sokkel-tui's reading (proposal c123):
//! - A chip is one row (`density.control-sm`; below md a finger's height is still a row). Its
//!   label stands on `secondary` padded a column each side, in `muted-foreground` in the body
//!   role (450 is not bold in a cell), with `edge-start` in `border` in its first pad column; the
//!   label's rule is where the `secondary` ground meets the control's `field` ground, as a cell
//!   has no hairline down.
//! - A select is the bare trigger on the chip's `field` ground: a column, the chosen label, a
//!   column, `chevron-down` in `muted-foreground`, then the chip's end pad column with `edge-end`
//!   in `border`; at least 96 px (12 columns) from its first column to the chip's end. Keyboard
//!   focus is the ring inset (`variables-bar.base.focus.select`): `focus-ring-start` and
//!   `focus-ring-end` in `ring` in the select's first column and the chip's end column. Its
//!   choices are the select's popup, lined up with the select's start under the chip, rather
//!   than over the chosen item (`alignItemWithTrigger` off).
//! - A toggle is a column, the small switch ([`crate::switch::Switch`] at `sm`, 3 columns) and
//!   the end column; its focus is the switch's own ring in those two columns.
//! - The chips stand a column apart (6 px), wrapping onto the next row; the end's controls, the
//!   app's in the columns it asks for, a column apart, take the end of the last line, or a line
//!   of their own where they do not fit after the chips.

use crate::chip::put;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::select::{Select, SelectEvent, SelectOption, SelectState};
use crate::switch::{Switch, SwitchSize};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

/// The select's least width, 96 px, from its first column to the chip's end.
const SELECT_MIN: u16 = 12;

/// One variable of the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Variable {
    /// A dropdown of choices, the chosen one by index.
    Select {
        id: String,
        label: String,
        options: Vec<String>,
        value: usize,
    },
    /// A toggle.
    Toggle { id: String, label: String, on: bool },
}

impl Variable {
    /// A dropdown variable.
    pub fn select(
        id: impl Into<String>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        value: usize,
    ) -> Variable {
        Variable::Select {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            value,
        }
    }

    /// A toggle variable.
    pub fn toggle(id: impl Into<String>, label: impl Into<String>, on: bool) -> Variable {
        Variable::Toggle {
            id: id.into(),
            label: label.into(),
            on,
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Variable::Select { id, .. } | Variable::Toggle { id, .. } => id,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Variable::Select { label, .. } | Variable::Toggle { label, .. } => label,
        }
    }
}

/// Which variable has focus, and the focused select's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VariablesState {
    /// The variable with keyboard focus; `None` while focus is elsewhere.
    pub focus: Option<usize>,
    /// The open list's variable.
    pub open: Option<usize>,
    pub select: SelectState,
}

/// What a key or a press did to the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariablesEvent {
    Ignored,
    /// Focus moved to another variable, or a list opened, moved or closed: draw again.
    Moved,
    /// A select's choice, by the variable's index and the option's (`onValueChange`).
    Chose(usize, usize),
    /// A toggle turned, by the variable's index, to its new state (`onCheckedChange`).
    Turned(usize, bool),
    /// Tab past the last variable (true) or Shift+Tab before the first (false): the app moves
    /// focus to the end's controls, or out of the bar.
    Leave(bool),
}

/// The bar's pieces in its area.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VariablesLayout {
    /// Each variable's chip.
    pub chips: Vec<Rect>,
    /// Each variable's control in its chip: the select from its first column to the chip's end,
    /// or the switch's track.
    pub controls: Vec<Rect>,
    /// Each of the end's controls, in the columns the app asked for.
    pub end: Vec<Rect>,
    /// The rows the bar takes.
    pub rows: u16,
}

/// A variables bar. Build it each frame with the app's values; draw it with
/// [`VariablesBar::render`], then its open list last with [`VariablesBar::render_list`].
#[derive(Debug, Clone)]
pub struct VariablesBar<'a> {
    look: &'a Look,
    variables: Vec<Variable>,
    end: Vec<u16>,
}

impl<'a> VariablesBar<'a> {
    pub fn new(look: &'a Look, variables: impl IntoIterator<Item = Variable>) -> VariablesBar<'a> {
        VariablesBar {
            look,
            variables: variables.into_iter().collect(),
            end: Vec::new(),
        }
    }

    /// The end's controls, the app's, each the columns it takes ([`VariablesLayout::end`]).
    pub fn end(mut self, widths: impl IntoIterator<Item = u16>) -> Self {
        self.end = widths.into_iter().collect();
        self
    }

    pub fn variables(&self) -> &[Variable] {
        &self.variables
    }

    fn label_width(v: &Variable) -> u16 {
        text::width(v.label()) as u16 + 2
    }

    /// A chip's columns: the label with its pads, then the control.
    fn chip_width(&self, v: &Variable) -> u16 {
        let control = match v {
            Variable::Select { options, .. } => {
                let widest = options.iter().map(|o| text::width(o)).max().unwrap_or(0) as u16;
                (widest + 4).max(SELECT_MIN)
            }
            Variable::Toggle { .. } => self.switch(false, false).width() + 2,
        };
        Self::label_width(v) + control
    }

    fn switch(&self, on: bool, focused: bool) -> Switch<'a> {
        Switch::new(self.look, on, "")
            .size(SwitchSize::Sm)
            .focused(focused)
    }

    /// The chips and the end in `area`, wrapping a row at a time.
    pub fn layout(&self, area: Rect) -> VariablesLayout {
        let mut out = VariablesLayout::default();
        let (mut x, mut y) = (area.x, area.y);
        let right = area.right();
        for v in &self.variables {
            let w = self.chip_width(v).min(area.width);
            if x > area.x && x + w > right {
                (x, y) = (area.x, y + 1);
            }
            let chip = Rect::new(x, y, w, 1);
            let lw = Self::label_width(v).min(w);
            let control = match v {
                Variable::Select { .. } => Rect::new(x + lw, y, w - lw, 1),
                Variable::Toggle { .. } => {
                    let sw = self.switch(false, false).width();
                    Rect::new((x + lw + 1).min(chip.right()), y, sw.min(w.saturating_sub(lw + 1)), 1)
                }
            };
            out.chips.push(chip);
            out.controls.push(control);
            x += w + 1;
        }
        // The end on the last line's end, or a line of its own where it does not fit after.
        if !self.end.is_empty() {
            let ew = self.end.iter().sum::<u16>() + self.end.len() as u16 - 1;
            let start = if x == area.x { area.x } else { x };
            if start + ew > right && x > area.x {
                y += 1;
            }
            let mut ex = right.saturating_sub(ew).max(area.x);
            for &w in &self.end {
                out.end.push(Rect::new(ex, y, w.min(right.saturating_sub(ex)), 1));
                ex += w + 1;
            }
        }
        out.rows = if self.variables.is_empty() && self.end.is_empty() {
            0
        } else {
            y - area.y + 1
        };
        out
    }

    /// The rows it takes at `width`.
    pub fn height(&self, width: u16) -> u16 {
        self.layout(Rect::new(0, 0, width, u16::MAX / 2)).rows
    }

    fn select_of(&self, k: usize, focused: bool) -> Option<Select<'a>> {
        match self.variables.get(k)? {
            Variable::Select { options, value, .. } => Some(
                Select::new(self.look, options.iter().map(SelectOption::new))
                    .value(Some(*value))
                    .align_item_with_trigger(false)
                    .focused(focused),
            ),
            Variable::Toggle { .. } => None,
        }
    }

    /// A key while a variable has focus.
    pub fn handle(&self, state: &mut VariablesState, key: KeyPress) -> VariablesEvent {
        let Some(k) = state.focus.filter(|&k| k < self.variables.len()) else {
            return VariablesEvent::Ignored;
        };
        if state.open == Some(k)
            && let Some(sel) = self.select_of(k, true)
        {
            return match sel.handle(&mut state.select, key) {
                SelectEvent::ValueChange(o) => {
                    state.open = None;
                    VariablesEvent::Chose(k, o)
                }
                SelectEvent::Closed => {
                    state.open = None;
                    VariablesEvent::Moved
                }
                SelectEvent::Ignored => VariablesEvent::Ignored,
                _ => VariablesEvent::Moved,
            };
        }
        match key.key {
            Key::Tab if !key.ctrl => {
                if k + 1 < self.variables.len() {
                    state.focus = Some(k + 1);
                    VariablesEvent::Moved
                } else {
                    state.focus = None;
                    VariablesEvent::Leave(true)
                }
            }
            Key::BackTab if !key.ctrl => {
                if k > 0 {
                    state.focus = Some(k - 1);
                    VariablesEvent::Moved
                } else {
                    state.focus = None;
                    VariablesEvent::Leave(false)
                }
            }
            _ => match &self.variables[k] {
                Variable::Toggle { on, .. } => {
                    // Space turns a switch; Enter too, as the switch's own keys do.
                    if self.switch(*on, true).turns(key) {
                        VariablesEvent::Turned(k, !on)
                    } else {
                        VariablesEvent::Ignored
                    }
                }
                Variable::Select { .. } => {
                    let sel = self.select_of(k, true).expect("a select");
                    // Enter, Space and Down open the choices; a character chooses as it types.
                    if key.is(Key::Up) {
                        return VariablesEvent::Ignored;
                    }
                    match sel.handle(&mut state.select, key) {
                        SelectEvent::Opened => {
                            state.open = Some(k);
                            VariablesEvent::Moved
                        }
                        SelectEvent::ValueChange(o) => VariablesEvent::Chose(k, o),
                        _ => VariablesEvent::Ignored,
                    }
                }
            },
        }
    }

    /// A pointer event on the bar drawn at `area` in `window`. A press on a select opens or
    /// closes its choices and focuses it; on a choice, chooses it; on a toggle's chip, anywhere,
    /// turns it (its label is the switch's). A press outside an open list closes it.
    pub fn pointer(&self, state: &mut VariablesState, window: Rect, area: Rect, p: Pointer) -> VariablesEvent {
        let l = self.layout(area);
        if let Some(k) = state.open
            && let Some(sel) = self.select_of(k, state.focus == Some(k))
        {
            let anchor = l.controls[k];
            return match sel.pointer(&mut state.select, window, anchor, p) {
                SelectEvent::ValueChange(o) => {
                    state.open = None;
                    VariablesEvent::Chose(k, o)
                }
                SelectEvent::Closed => {
                    state.open = None;
                    VariablesEvent::Moved
                }
                SelectEvent::Moved => VariablesEvent::Moved,
                _ => VariablesEvent::Ignored,
            };
        }
        if p.kind != PointerKind::Press {
            return VariablesEvent::Ignored;
        }
        let Some(k) = l.chips.iter().position(|c| c.contains(p.at)) else {
            return VariablesEvent::Ignored;
        };
        match &self.variables[k] {
            Variable::Toggle { on, .. } => {
                state.focus = Some(k);
                VariablesEvent::Turned(k, !on)
            }
            Variable::Select { .. } => {
                // The label is the select's: a press on it opens the choices too.
                let sel = self.select_of(k, true).expect("a select");
                state.focus = Some(k);
                state.select.by_pointer = true;
                match sel.press(&mut state.select, None) {
                    SelectEvent::Opened => {
                        state.open = Some(k);
                        VariablesEvent::Moved
                    }
                    _ => VariablesEvent::Ignored,
                }
            }
        }
    }

    /// What the status line says while a variable has focus: its label and its value.
    pub fn tip(&self, state: &VariablesState) -> Option<String> {
        let v = self.variables.get(state.focus?)?;
        Some(match v {
            Variable::Select {
                label, options, value, ..
            } => format!("{label}: {}", options.get(*value).map_or("", String::as_str)),
            Variable::Toggle { label, .. } => label.clone(),
        })
    }

    /// Draw the bar in `area`.
    pub fn render(&self, area: Rect, buf: &mut Buffer, state: &VariablesState) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let l = self.layout(area);
        let chip_ground = look
            .paint("variables-bar.base.rest.variable", "ground")
            .unwrap_or_else(|| look.color("field"));
        let edge = look
            .paint("variables-bar.base.rest.variable", "edge")
            .unwrap_or_else(|| look.color("border"));
        let label_ground = look
            .paint("variables-bar.base.rest.label", "ground")
            .unwrap_or_else(|| look.color("secondary"));
        let label_ink = look
            .paint("variables-bar.base.rest.label", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let control_ground = look
            .paint("variables-bar.base.rest.select", "ground")
            .unwrap_or(chip_ground);
        let quiet = look
            .paint("select.base.rest.chevron", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let ink = look.color("foreground");
        for (k, v) in self.variables.iter().enumerate() {
            let chip = l.chips[k];
            if chip.bottom() > area.bottom() || chip.width < 3 {
                continue;
            }
            let focused = state.focus == Some(k);
            let y = chip.y;
            let lw = Self::label_width(v).min(chip.width);
            let label = Rect::new(chip.x, y, lw, 1);
            let rest = Rect::new(chip.x + lw, y, chip.width - lw, 1);
            let on_label = Style::new().bg(t(label_ground));
            let on_field = Style::new().bg(t(control_ground));
            buf.set_style(label, on_label);
            buf.set_style(rest, on_field);
            buf[(chip.x, y)].set_symbol(glyphs.edge_start).set_fg(t(edge));
            let end = chip.right() - 1;
            buf[(end, y)].set_symbol(glyphs.edge_end).set_fg(t(edge));
            let words = text::truncate(v.label(), lw.saturating_sub(2) as usize, glyphs.ellipsis);
            put(
                buf,
                chip.x + 1,
                y,
                label.right().saturating_sub(1),
                &words,
                TextRole::Body.style(look).patch(on_label).fg(t(label_ink)),
            );
            match v {
                Variable::Select { options, value, .. } => {
                    let chosen = options.get(*value).map_or("", String::as_str);
                    let x = rest.x + 1;
                    let chevron_x = end.saturating_sub(1);
                    let room = chevron_x.saturating_sub(x + 1) as usize;
                    let mut st = TextRole::Body.style(look).patch(on_field).fg(t(ink));
                    if bare && focused {
                        st = st.add_modifier(Modifier::REVERSED);
                    }
                    put(buf, x, y, chevron_x, &text::truncate(chosen, room, glyphs.ellipsis), st);
                    if chevron_x > x {
                        buf[(chevron_x, y)]
                            .set_symbol(glyphs.chevron_down)
                            .set_style(on_field.fg(t(quiet)));
                    }
                    if focused {
                        let ring = look
                            .ring("variables-bar.base.focus.select", "ring")
                            .unwrap_or_else(|| look.color("ring"));
                        buf[(rest.x, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                        buf[(end, y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                    }
                }
                Variable::Toggle { on, .. } => {
                    let sw = self.switch(*on, focused);
                    ratatui::widgets::Widget::render(&sw, l.controls[k], buf);
                }
            }
        }
    }

    /// Draw the open list, last, over what is under it.
    pub fn render_list(&self, window: Rect, area: Rect, buf: &mut Buffer, state: &VariablesState) {
        let Some(k) = state.open else { return };
        let Some(sel) = self.select_of(k, state.focus == Some(k)) else {
            return;
        };
        let l = self.layout(area);
        sel.render_list(window, l.controls[k], buf, &state.select);
    }
}
