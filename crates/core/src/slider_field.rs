//! SliderField, from sokkel-design `parts/slider-field`.
//!
//! A number chosen on a slider, its value written out beside it or, with `editable`, in a number
//! box that can be typed in; stacked under its name, or inline in a row that names it (a property
//! row, a settings row).
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c44):
//!
//! - **Stacked.** The name (the label role, the text field's label ink) with the value at the
//!   row's end, then the slider's row (its 8 px above is no row), then the help in `help` and
//!   `muted-foreground`. Inline, one row: the slider, a column (12 px, 8 with editable), and the
//!   value right aligned in 8 columns (64 px), or the box, 11 columns at md (96 px) and 8 at sm and
//!   xs (64 px); the slider at least 10 columns (80 px).
//! - **The slider.** A column at each end holds the thumb's focus ring; between them the track:
//!   `rule-heavy` in `primary` up to the thumb, `rule` after it in the slider's ground drawn as an
//!   ink (its `fill_ink`), the thumb `status-dot` in `ring` (the web's thumb is edged in ring) at
//!   the value's column, the first column at `min` and the last at `max`. Keyboard focus is
//!   `focus-ring-start` and `focus-ring-end` in `ring` either side of the thumb; without color the
//!   thumb in reverse video.
//! - **The value.** Written by the format with the unit after a space, in the value's ink.
//! - **The box.** A bare [`NumberField`] at the field's size, the unit as its suffix; a number past
//!   a bound is taken as the bound.

use crate::button::Tip;
use crate::cells;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::number_field::{FieldSize, NumberEvent, NumberField, NumberFocus, NumberFormat, NumberState, step_number};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// Which of the field's stops has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderFocus {
    #[default]
    None,
    Thumb,
    /// The number box, with `editable`.
    Box,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliderEvent {
    /// Not the field's; Tab past the last stop is one.
    Ignored,
    Moved,
    Hovered,
    /// What is typed in the box changed and is no new value yet.
    Edited,
    /// The value to keep (`onValueChange`): dragged, stepped or typed.
    ValueChange(f64),
}

/// The focus, the box and the drag: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct SliderState {
    pub focus: SliderFocus,
    /// The number box's own state.
    pub number: NumberState,
    dragging: bool,
    track_at: Option<Rect>,
    box_at: Option<Rect>,
}

impl SliderState {
    pub fn new() -> SliderState {
        SliderState::default()
    }

    pub fn focused(mut self, focus: SliderFocus) -> SliderState {
        self.focus = focus;
        if focus == SliderFocus::Box {
            self.number.focus = NumberFocus::Input;
        }
        self
    }

    /// Where the track was drawn last frame (the columns from `min` to `max`).
    pub fn track_area(&self) -> Option<Rect> {
        self.track_at
    }

    pub fn box_area(&self) -> Option<Rect> {
        self.box_at
    }
}

/// A slider field. Build it each frame with the app's value; draw it with its [`SliderState`].
#[derive(Debug, Clone)]
pub struct SliderField<'a> {
    look: &'a Look,
    label: String,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    unit: Option<String>,
    format: NumberFormat,
    help: Option<String>,
    inline: bool,
    editable: bool,
    size: FieldSize,
    disabled: bool,
}

impl<'a> SliderField<'a> {
    /// `label` names the slider; `value` between `min` (0) and `max` (100 until given).
    pub fn new(look: &'a Look, label: impl Into<String>, value: f64) -> SliderField<'a> {
        SliderField {
            look,
            label: label.into(),
            value,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            unit: None,
            format: NumberFormat::plain(),
            help: None,
            inline: false,
            editable: false,
            size: FieldSize::Md,
            disabled: false,
        }
    }

    pub fn min(mut self, min: f64) -> Self {
        self.min = min;
        self
    }

    pub fn max(mut self, max: f64) -> Self {
        self.max = max;
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        if step > 0.0 {
            self.step = step;
        }
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn format(mut self, format: NumberFormat) -> Self {
        self.format = format;
        self
    }

    /// A sentence under the slider, stacked only.
    pub fn help(mut self, words: impl Into<String>) -> Self {
        self.help = Some(words.into());
        self
    }

    /// The value beside the slider, the name dropped: a row already says it.
    pub fn inline(mut self, on: bool) -> Self {
        self.inline = on;
        self
    }

    /// The value is a number box that can be typed in.
    pub fn editable(mut self, on: bool) -> Self {
        self.editable = on;
        self
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    /// Not in the spec's options: a schema form's shut field draws it so, faded and no stop.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// The value as written beside the slider: the format, then the unit.
    pub fn written(&self) -> String {
        let v = self.format.write(self.value);
        match &self.unit {
            Some(u) => format!("{v} {u}"),
            None => v,
        }
    }

    /// The number box, at the field's size: bare, named by the label, the unit its suffix.
    pub fn number_box(&self) -> NumberField<'a> {
        let mut n = NumberField::new(self.look, self.label.clone(), Some(self.value))
            .bare(true)
            .size(self.size)
            .min(self.min)
            .max(self.max)
            .step(self.step)
            .format(self.format.clone())
            .disabled(self.disabled);
        if let Some(u) = &self.unit {
            n = n.suffix(u.clone());
        }
        n
    }

    fn box_width(&self) -> u16 {
        match self.size {
            FieldSize::Md => cells::cols(96.0),
            _ => cells::cols(64.0),
        }
    }

    /// The stops Tab makes: the thumb, then the box with `editable`.
    pub fn stops(&self) -> Vec<SliderFocus> {
        if self.disabled {
            Vec::new()
        } else if self.editable {
            vec![SliderFocus::Thumb, SliderFocus::Box]
        } else {
            vec![SliderFocus::Thumb]
        }
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        if self.inline {
            1
        } else {
            2 + self
                .help
                .as_ref()
                .map_or(0, |h| text::wrap(h, width as usize).len() as u16)
        }
    }

    /// What the status line says while the thumb has focus: the name, the value and the keys.
    pub fn tip(&self, state: &SliderState) -> Option<Tip> {
        match state.focus {
            SliderFocus::Thumb => Some(Tip {
                words: format!("{}: {}", self.label, self.written()),
                shortcut: Some("Left Right Home End".into()),
            }),
            SliderFocus::Box => self.number_box().tip(&state.number),
            SliderFocus::None => None,
        }
    }

    fn to(&self, v: f64) -> SliderEvent {
        let v = v.clamp(self.min, self.max.max(self.min));
        if v == self.value {
            SliderEvent::Moved
        } else {
            SliderEvent::ValueChange(v)
        }
    }

    fn by(&self, steps: i64) -> SliderEvent {
        self.to(step_number(
            Some(self.value),
            steps,
            self.step,
            Some(self.min),
            Some(self.max),
        ))
    }

    fn said_by_box(&self, ev: NumberEvent) -> SliderEvent {
        match ev {
            NumberEvent::ValueChange(Some(v)) => self.to(v),
            NumberEvent::ValueChange(None) | NumberEvent::Edited | NumberEvent::Unreadable => SliderEvent::Edited,
            NumberEvent::Ignored => SliderEvent::Ignored,
            NumberEvent::Hovered => SliderEvent::Hovered,
            _ => SliderEvent::Moved,
        }
    }

    /// Answer a key on the focused stop.
    pub fn handle(&self, state: &mut SliderState, key: KeyPress) -> SliderEvent {
        if self.disabled || key.alt || key.ctrl {
            return SliderEvent::Ignored;
        }
        match (state.focus, key.key) {
            (SliderFocus::Thumb, Key::Tab) if self.editable => {
                state.focus = SliderFocus::Box;
                state.number.focus = NumberFocus::Input;
                SliderEvent::Moved
            }
            (SliderFocus::Box, Key::BackTab) => {
                self.number_box().leave(&mut state.number);
                state.number.focus = NumberFocus::None;
                state.focus = SliderFocus::Thumb;
                SliderEvent::Moved
            }
            (SliderFocus::Box, _) => {
                let ev = self.number_box().handle(&mut state.number, key);
                if ev == NumberEvent::Ignored && key.key == Key::Tab {
                    state.number.focus = NumberFocus::None;
                }
                self.said_by_box(ev)
            }
            (SliderFocus::Thumb, k) => match k {
                Key::Left | Key::Down => self.by(-1),
                Key::Right | Key::Up => self.by(1),
                Key::PageDown => self.by(-10),
                Key::PageUp => self.by(10),
                Key::Home => self.to(self.min),
                Key::End => self.to(self.max),
                _ => SliderEvent::Ignored,
            },
            _ => SliderEvent::Ignored,
        }
    }

    /// Text pasted into the box.
    pub fn paste(&self, state: &mut SliderState, text: &str) -> SliderEvent {
        if state.focus != SliderFocus::Box {
            return SliderEvent::Ignored;
        }
        self.said_by_box(self.number_box().paste(&mut state.number, text))
    }

    /// The value at a column of the track, on the step grid.
    fn at_column(&self, track: Rect, x: u16) -> f64 {
        let w = track.width.saturating_sub(1).max(1) as f64;
        let share = (x.clamp(track.x, track.right().saturating_sub(1)) - track.x) as f64 / w;
        let raw = self.min + share * (self.max - self.min);
        let steps = ((raw - self.min) / self.step).round();
        step_number(
            Some(self.min + steps * self.step),
            0,
            self.step,
            Some(self.min),
            Some(self.max),
        )
    }

    /// A pointer event: a press on the track puts the thumb there and a drag carries it; a press
    /// in the box is the box's.
    pub fn pointer(&self, state: &mut SliderState, p: Pointer) -> SliderEvent {
        if self.disabled {
            return SliderEvent::Ignored;
        }
        if let Some(track) = state.track_at {
            let row = Rect::new(track.x.saturating_sub(1), track.y, track.width + 2, 1);
            match p.kind {
                PointerKind::Press if row.contains(p.at) => {
                    state.dragging = true;
                    state.focus = SliderFocus::Thumb;
                    state.number.focus = NumberFocus::None;
                    return self.to(self.at_column(track, p.at.x));
                }
                PointerKind::Drag if state.dragging => return self.to(self.at_column(track, p.at.x)),
                PointerKind::Release if state.dragging => {
                    state.dragging = false;
                    return SliderEvent::Moved;
                }
                _ => {}
            }
        }
        if self.editable {
            let ev = self.number_box().pointer(&mut state.number, p);
            if state.number.focus == NumberFocus::Input {
                state.focus = SliderFocus::Box;
            }
            return self.said_by_box(ev);
        }
        SliderEvent::Ignored
    }

    fn draw_slider(&self, buf: &mut Buffer, row: Rect, state: &mut SliderState) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        if row.width < 3 {
            return;
        }
        let track = Rect::new(row.x + 1, row.y, row.width - 2, 1);
        state.track_at = Some(track);
        let span = (self.max - self.min).max(f64::EPSILON);
        let share = ((self.value - self.min) / span).clamp(0.0, 1.0);
        let at = track.x + (share * track.width.saturating_sub(1) as f64).round() as u16;
        let (fill, thumb) = if self.disabled {
            (look.color("faint"), look.color("faint"))
        } else {
            (look.color("primary"), look.color("ring"))
        };
        let rest = look
            .fill_ink("slider-field.base.rest.slider")
            .unwrap_or_else(|| look.color("muted"));
        for x in track.x..track.right() {
            let (g, ink) = if x < at {
                (glyphs.heavy_rule, fill)
            } else {
                (glyphs.rule, rest)
            };
            buf[(x, row.y)].set_symbol(g).set_style(Style::new().fg(t(ink)));
        }
        let focused = state.focus == SliderFocus::Thumb && !self.disabled;
        let mut st = Style::new().fg(t(thumb));
        if focused && look.depth() == Depth::None {
            st = st.add_modifier(Modifier::REVERSED);
        }
        buf[(at, row.y)].set_symbol(glyphs.status_dot).set_style(st);
        if focused && look.depth() != Depth::None {
            let ring = t(look.color("ring"));
            buf[(at - 1, row.y)].set_symbol(glyphs.ring_start).set_fg(ring);
            buf[(at + 1, row.y)].set_symbol(glyphs.ring_end).set_fg(ring);
        }
    }

    /// The value or the box at `area`'s end, right aligned in `w` columns; the room it leaves.
    fn draw_written(&self, buf: &mut Buffer, area: Rect, w: u16, state: &mut SliderState) -> u16 {
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let w = w.min(area.width);
        let at = Rect::new(area.right() - w, area.y, w, 1);
        if self.editable {
            state.box_at = Some(at);
            if state.focus != SliderFocus::Box {
                state.number.focus = NumberFocus::None;
            }
            self.number_box().render(at, buf, &mut state.number);
        } else {
            let ink = if self.disabled {
                look.faded("slider-field.base.rest.value", "ink")
                    .unwrap_or_else(|| look.color("faint"))
            } else {
                look.paint("slider-field.base.rest.value", "ink")
                    .unwrap_or_else(|| look.color("muted-foreground"))
            };
            let words = text::truncate(&self.written(), w as usize, look.glyphs().ellipsis);
            let ww = text::width(&words) as u16;
            buf.set_string(at.right() - ww, at.y, &words, TextRole::Help.style(look).fg(t(ink)));
        }
        area.width - w
    }
}

impl StatefulWidget for &SliderField<'_> {
    type State = SliderState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut SliderState) {
        let area = area.intersection(buf.area);
        state.track_at = None;
        state.box_at = None;
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let min_slider = cells::cols(80.0);
        if self.inline {
            let want = if self.editable {
                self.box_width()
            } else {
                cells::cols(64.0)
            };
            let w = want.min(area.width.saturating_sub(min_slider + 1));
            let left = if w > 0 {
                self.draw_written(buf, area, w, state) - 1
            } else {
                area.width
            };
            self.draw_slider(buf, Rect::new(area.x, area.y, left, 1), state);
            return;
        }
        let key = "text-field.base.rest.label";
        let ink = if self.disabled {
            look.faded(key, "ink").or_else(|| look.paint(key, "ink"))
        } else {
            look.paint(key, "ink")
        }
        .unwrap_or_else(|| look.color("foreground"));
        let head = Rect::new(area.x, area.y, area.width, 1);
        let want = if self.editable {
            self.box_width()
        } else {
            (text::width(&self.written()) as u16).min(area.width / 2)
        };
        let left = self.draw_written(buf, head, want, state);
        let room = left.saturating_sub(1) as usize;
        let name = text::truncate(&self.label, room, look.glyphs().ellipsis);
        buf.set_stringn(area.x, area.y, &name, room, TextRole::Label.style(look).fg(t(ink)));
        if area.height < 2 {
            return;
        }
        self.draw_slider(buf, Rect::new(area.x, area.y + 1, area.width, 1), state);
        if let Some(help) = &self.help {
            let ink = look.color("muted-foreground");
            for (k, line) in text::wrap(help, area.width as usize).into_iter().enumerate() {
                let y = area.y + 2 + k as u16;
                if y >= area.bottom() {
                    break;
                }
                buf.set_stringn(
                    area.x,
                    y,
                    line,
                    area.width as usize,
                    TextRole::Help.style(look).fg(t(ink)),
                );
            }
        }
    }
}
