//! VectorField, from sokkel-design `parts/vector-field`.
//!
//! Two, three or four numbers in one row, as an inspector writes a position, a rotation or a
//! scale: each axis a bare number field behind a tag in its axis color, which a drag sideways
//! scrubs. An axis emptied keeps its number, written again once the field is left.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c44):
//!
//! - **The row.** The axes share the width given, a column apart (4 px), each a tag and its
//!   field. The tag is three columns, the axis's letter (its word, `X`) centered in the label role
//!   on the axis's ground in its ink (`vector-field.<axis>.rest.container`); 16 px rounds to two
//!   columns, and a letter centered needs an odd width. The field is a bare number field whose start
//!   edge is left out (the web squares it against the tag), its end edge kept.
//! - **Wrapping.** Where an axis would have fewer than 10 columns (the tag and room for a number of
//!   six figures) the axes wrap as the phone's do: two side by side, three one under another, four
//!   two by two. The phone's 28 px tag is not drawn wider: a cell's tag is already a press's size.
//! - **Scrub.** The tag is the axis's scrub handle ([`NumberField`]'s scrub: a step a column);
//!   read only and disabled it does not scrub, and disabled the tag takes its faded paint.

use crate::button::Tip;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::number_field::{FieldSize, NumberEvent, NumberField, NumberFocus, NumberFormat, NumberState, read_number};
use crate::text::TextRole;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::StatefulWidget;

/// The axes' names in the paints, in order.
const AXES: [&str; 4] = ["x", "y", "z", "w"];

/// The columns a tag takes.
pub const TAG_COLUMNS: u16 = 3;

/// The least columns an axis takes before the axes wrap.
pub const AXIS_MIN_COLUMNS: u16 = 10;

/// The words a vector field says: each axis's name, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorWords {
    pub x: String,
    pub y: String,
    pub z: String,
    pub w: String,
}

impl Default for VectorWords {
    fn default() -> VectorWords {
        VectorWords {
            x: "X".into(),
            y: "Y".into(),
            z: "Z".into(),
            w: "W".into(),
        }
    }
}

impl VectorWords {
    fn of(&self, k: usize) -> &str {
        [&self.x, &self.y, &self.z, &self.w][k.min(3)]
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq)]
pub enum VectorEvent {
    /// Not the field's; Tab past the last axis is one.
    Ignored,
    Moved,
    Hovered,
    /// What is typed changed and is no new number yet.
    Edited,
    /// Every axis's number, one of them changed (`onValueChange`).
    ValueChange(Vec<f64>),
    ScrubStarted,
}

/// The focused axis and each axis's field: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct VectorState {
    /// The focused axis, by its place.
    pub focus: Option<usize>,
    axes: [NumberState; 4],
}

impl VectorState {
    pub fn new() -> VectorState {
        VectorState::default()
    }

    pub fn focused(mut self, k: usize) -> VectorState {
        self.focus = Some(k);
        self
    }

    /// An axis's field state.
    pub fn axis(&self, k: usize) -> &NumberState {
        &self.axes[k.min(3)]
    }

    pub fn axis_mut(&mut self, k: usize) -> &mut NumberState {
        &mut self.axes[k.min(3)]
    }
}

/// A vector field. Build it each frame with the app's numbers; draw it with its [`VectorState`].
#[derive(Debug, Clone)]
pub struct VectorField<'a> {
    look: &'a Look,
    label: String,
    values: Vec<f64>,
    step: f64,
    precision: Option<usize>,
    size: FieldSize,
    disabled: bool,
    read_only: bool,
    words: VectorWords,
}

impl<'a> VectorField<'a> {
    /// `values` one a axis: two, three or four (`axes` xy, xyz, xyzw); fewer than two are padded
    /// with zeros and more than four cut.
    pub fn new(look: &'a Look, label: impl Into<String>, values: &[f64]) -> VectorField<'a> {
        let mut values: Vec<f64> = values.iter().copied().take(4).collect();
        while values.len() < 2 {
            values.push(0.0);
        }
        VectorField {
            look,
            label: label.into(),
            values,
            step: 0.1,
            precision: None,
            size: FieldSize::Md,
            disabled: false,
            read_only: false,
            words: VectorWords::default(),
        }
    }

    /// How far a key moves an axis, and a column of drag on its tag; 0.1 by default.
    pub fn step(mut self, step: f64) -> Self {
        if step > 0.0 {
            self.step = step;
        }
        self
    }

    /// The decimals each number is written with; as typed without it.
    pub fn precision(mut self, places: usize) -> Self {
        self.precision = Some(places);
        self
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    pub fn words(mut self, words: VectorWords) -> Self {
        self.words = words;
        self
    }

    pub fn values(&self) -> &[f64] {
        &self.values
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn axes(&self) -> usize {
        self.values.len()
    }

    /// An axis's field: bare, named by the label and the axis's word (`Position X`), its tag the
    /// scrub handle.
    pub fn axis_field(&self, k: usize) -> NumberField<'a> {
        let format = match self.precision {
            Some(p) => NumberFormat::new(move |v| format!("{v:.p$}"), read_number),
            None => NumberFormat::plain(),
        };
        NumberField::new(
            self.look,
            format!("{} {}", self.label, self.words.of(k)),
            self.values.get(k).copied(),
        )
        .bare(true)
        .joined(true)
        .keep_on_empty(true)
        .scrub(true)
        .step(self.step)
        .size(self.size)
        .format(format)
        .disabled(self.disabled)
        .read_only(self.read_only)
    }

    /// The axes on each row at `width` columns: one row, or wrapped as the phone's are.
    pub fn rows(&self, width: u16) -> Vec<Vec<usize>> {
        let n = self.values.len() as u16;
        let each = width.saturating_sub(n - 1) / n;
        if each >= AXIS_MIN_COLUMNS {
            return vec![(0..n as usize).collect()];
        }
        match n {
            2 => vec![vec![0, 1]],
            3 => vec![vec![0], vec![1], vec![2]],
            _ => vec![vec![0, 1], vec![2, 3]],
        }
    }

    pub fn height(&self, width: u16) -> u16 {
        self.rows(width).len() as u16
    }

    /// The stops Tab makes: each axis's field.
    pub fn stops(&self) -> Vec<usize> {
        if self.disabled {
            Vec::new()
        } else {
            (0..self.values.len()).collect()
        }
    }

    /// What the status line says while an axis has focus: its name and number.
    pub fn tip(&self, state: &VectorState) -> Option<Tip> {
        let k = state.focus?;
        let f = self.axis_field(k);
        Some(Tip {
            words: format!("{}: {}", f.label(), f.shown(&state.axes[k])),
            shortcut: None,
        })
    }

    fn said_by_axis(&self, k: usize, ev: NumberEvent) -> VectorEvent {
        match ev {
            NumberEvent::ValueChange(Some(v)) => {
                let mut out = self.values.clone();
                out[k] = v;
                VectorEvent::ValueChange(out)
            }
            NumberEvent::ValueChange(None) | NumberEvent::Edited | NumberEvent::Unreadable => VectorEvent::Edited,
            NumberEvent::Ignored => VectorEvent::Ignored,
            NumberEvent::Hovered => VectorEvent::Hovered,
            NumberEvent::ScrubStarted => VectorEvent::ScrubStarted,
            _ => VectorEvent::Moved,
        }
    }

    fn focus_axis(&self, state: &mut VectorState, k: Option<usize>) {
        if let Some(old) = state.focus
            && Some(old) != k
        {
            self.axis_field(old).leave(&mut state.axes[old]);
        }
        state.focus = k;
        for (i, a) in state.axes.iter_mut().enumerate() {
            a.focus = if Some(i) == k {
                NumberFocus::Input
            } else {
                NumberFocus::None
            };
        }
    }

    /// Tab and Shift+Tab move between the axes (past the ends it is the app's); the rest is the
    /// focused axis's: Up and Down step it (ten steps with Shift), PageUp and PageDown ten.
    pub fn handle(&self, state: &mut VectorState, key: KeyPress) -> VectorEvent {
        let Some(k) = state.focus.filter(|_| !self.disabled) else {
            return VectorEvent::Ignored;
        };
        let n = self.values.len();
        match key.key {
            Key::Tab if !key.ctrl && !key.alt => {
                if k + 1 < n {
                    self.focus_axis(state, Some(k + 1));
                    VectorEvent::Moved
                } else {
                    self.axis_field(k).leave(&mut state.axes[k]);
                    VectorEvent::Ignored
                }
            }
            Key::BackTab => {
                if k > 0 {
                    self.focus_axis(state, Some(k - 1));
                    VectorEvent::Moved
                } else {
                    self.axis_field(k).leave(&mut state.axes[k]);
                    VectorEvent::Ignored
                }
            }
            _ => {
                state.axes[k].focus = NumberFocus::Input;
                let ev = self.axis_field(k).handle(&mut state.axes[k], key);
                self.said_by_axis(k, ev)
            }
        }
    }

    /// Text pasted into the focused axis.
    pub fn paste(&self, state: &mut VectorState, text: &str) -> VectorEvent {
        let Some(k) = state.focus else {
            return VectorEvent::Ignored;
        };
        let ev = self.axis_field(k).paste(&mut state.axes[k], text);
        self.said_by_axis(k, ev)
    }

    /// A pointer event: a press on an axis focuses it, on its tag scrubs it.
    pub fn pointer(&self, state: &mut VectorState, p: Pointer) -> VectorEvent {
        if self.disabled {
            return VectorEvent::Ignored;
        }
        let n = self.values.len();
        // A drag and its release go to the axis whose tag was pressed.
        if matches!(p.kind, PointerKind::Drag | PointerKind::Release)
            && let Some(k) = (0..n).find(|&k| state.axes[k].scrub_active())
        {
            let ev = self.axis_field(k).pointer(&mut state.axes[k], p);
            if state.axes[k].focus == NumberFocus::Input {
                self.focus_axis(state, Some(k));
            }
            return self.said_by_axis(k, ev);
        }
        let mut out = VectorEvent::Ignored;
        for k in 0..n {
            let ev = self.axis_field(k).pointer(&mut state.axes[k], p);
            if ev != NumberEvent::Ignored && out == VectorEvent::Ignored {
                if p.kind == PointerKind::Press && state.axes[k].focus == NumberFocus::Input {
                    self.focus_axis(state, Some(k));
                }
                out = self.said_by_axis(k, ev);
            }
        }
        out
    }
}

impl StatefulWidget for &VectorField<'_> {
    type State = VectorState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut VectorState) {
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        for (k, a) in state.axes.iter_mut().enumerate() {
            a.focus = if state.focus == Some(k) && !self.disabled {
                NumberFocus::Input
            } else {
                NumberFocus::None
            };
            a.handle(None);
        }
        for (r, row) in self.rows(area.width).iter().enumerate() {
            let y = area.y + r as u16;
            if y >= area.bottom() {
                break;
            }
            let n = row.len() as u16;
            let each = area.width.saturating_sub(n - 1) / n;
            for (i, &k) in row.iter().enumerate() {
                let x = area.x + i as u16 * (each + 1);
                let tag = Rect::new(x, y, TAG_COLUMNS.min(each), 1);
                let field = Rect::new(tag.right(), y, each.saturating_sub(tag.width), 1);
                let f = self.axis_field(k);
                f.render(field, buf, &mut state.axes[k]);
                let key = format!("vector-field.{}.rest.container", AXES[k]);
                let pick = |fld: &str| {
                    if self.disabled {
                        look.faded(&key, fld).or_else(|| look.paint(&key, fld))
                    } else {
                        look.paint(&key, fld)
                    }
                };
                let ground = pick("ground").unwrap_or_else(|| look.color("muted"));
                let ink = pick("ink").unwrap_or_else(|| look.color("foreground"));
                let style = TextRole::Label.style(look).bg(t(ground)).fg(t(ink));
                buf.set_style(tag, Style::new().bg(t(ground)));
                let letter = self.words.of(k);
                buf.set_stringn(tag.x + tag.width / 2, y, letter, 1, style);
                if !self.disabled && !self.read_only {
                    state.axes[k].handle(Some(tag));
                }
            }
        }
    }
}
