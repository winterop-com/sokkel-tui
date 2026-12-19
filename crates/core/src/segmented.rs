//! Segmented, from sokkel-design `parts/segmented`.
//!
//! A choice from a small fixed set, every option in view as one control: a row of pressed
//! buttons, the chosen one marked by the variant's look. Each labelled option takes an equal
//! share, as wide as the widest labelled face, or with `optionWidth` content its own face's width,
//! every option then growing by the same amount where it stretches; `fill` stretches the control across the width it is
//! given, and where that is narrower than the options they wrap onto more rows, each row shared out
//! evenly, so the control never overflows. An option may carry a dot, an icon and a count, stand as
//! its icon alone, or be off on its own.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c43). One row a line:
//!
//! - **The frame.** A cell at each end and a cell between two options. `track`: the ends are
//!   `edge-start` and `edge-end` in the frame's edge on its ground, the cells between blank on it.
//!   `outline`: the ends and a `down` box glyph between options in the frame's `border-strong`, no
//!   ground. `solid`: the ends in `border`, the cells between blank. `tint`: no ends, a blank
//!   column between options (its 2 px). `sm` and `md` draw the same row.
//! - **An option.** Its face with a column each side (10 and 12 px; 6 px for an icon alone): the
//!   dot (`status-dot` in the app's color, data drawn as given), the icon, the label and the count,
//!   a column apart (6 px). The chosen option on its variant's chosen ground and ink, in reverse
//!   video without color (450 is not bold in a cell); hover on its ground; an off option in
//!   `faint`.
//! - **Focus.** Keyboard focus puts `focus-ring-start` and `focus-ring-end` in `ring` in the cells
//!   either side of the option, over the frame's end or the cell it shares with a neighbor (as a
//!   button group's divider takes it); without color the option in reverse video.
//! - **The hint.** No floating tooltip: [`Segmented::tip`] says the focused option's hint, or an
//!   icon-only option's label, for the status line (principle 23).
//! - **Disabled.** The frame in its faded paint, every option in the disabled ink, no stop.
//! - **md below breakpoint-md** (proposal c77). A part does not know the window's width, so the
//!   app says it ([`Segmented::window`], as a dialog's): `md` in a narrow window is a grid two
//!   options wide across the width it is given, a row each two, an odd last option spanning both,
//!   each row its own frame as a wrapped row is; the options share the row evenly, an icon alone
//!   too, as the web's grid cells do.

use crate::cells::Width;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// The look: a recessed track, loose tinted options, a bordered group, a filled choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SegmentedVariant {
    #[default]
    Track,
    Tint,
    Outline,
    Solid,
}

impl SegmentedVariant {
    /// The variant's name in the paints (`segmented.<variant>.<state>.container`).
    pub fn key(self) -> &'static str {
        match self {
            SegmentedVariant::Track => "track",
            SegmentedVariant::Tint => "tint",
            SegmentedVariant::Outline => "outline",
            SegmentedVariant::Solid => "solid",
        }
    }
}

/// `sm` (a settings row's or a toolbar's) or `md` (beside a form field); one row in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SegmentedSize {
    #[default]
    Sm,
    Md,
}

/// How wide each labelled option is (`optionWidth`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SegmentedOptionWidth {
    /// Every labelled option as wide as the widest labelled face.
    #[default]
    Equal,
    /// Each as wide as its own face, the same column either side of every label: for labels of
    /// very different lengths.
    Content,
}

/// One option: its value and label, and what it may carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub value: String,
    pub label: String,
    /// Shown, but it cannot be chosen; still a stop, so its hint can say why.
    pub disabled: bool,
    pub hint: Option<String>,
    /// Drawn after the label in figures.
    pub count: Option<String>,
    /// A color (`#rrggbb`) drawn as a dot before the label: the state the option filters to.
    pub dot: Option<String>,
    pub icon: Option<String>,
    /// The icon alone, its label said in the status line.
    pub icon_only: bool,
}

impl Segment {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Segment {
        Segment {
            value: value.into(),
            label: label.into(),
            disabled: false,
            hint: None,
            count: None,
            dot: None,
            icon: None,
            icon_only: false,
        }
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.hint = Some(words.into());
        self
    }

    pub fn count(mut self, count: impl ToString) -> Self {
        self.count = Some(count.to_string());
        self
    }

    pub fn dot(mut self, color: impl Into<String>) -> Self {
        self.dot = Some(color.into());
        self
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    /// The icon alone (`iconOnly`); needs an icon.
    pub fn icon_only(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self.icon_only = true;
        self
    }

    fn alone(&self) -> bool {
        self.icon_only && self.icon.is_some()
    }

    /// The face's columns: dot, icon, label and count a column apart; an icon alone its icon.
    fn face_width(&self) -> u16 {
        if self.alone() {
            return text::width(self.icon.as_deref().unwrap_or("")) as u16;
        }
        let mut parts = Vec::new();
        if self.dot.is_some() {
            parts.push(1);
        }
        if let Some(i) = &self.icon {
            parts.push(text::width(i));
        }
        parts.push(text::width(&self.label));
        if let Some(c) = &self.count {
            parts.push(text::width(c));
        }
        (parts.iter().sum::<usize>() + parts.len() - 1) as u16
    }
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SegmentedEvent {
    /// Not the control's; Tab past the last option is one.
    Ignored,
    Moved,
    Hovered,
    /// An option chosen (`onValueChange`); the chosen one pressed again tells it again.
    ValueChange(String),
}

/// The focus and the pointer, and where the options landed: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct SegmentedState {
    /// The focused option, by its place.
    pub focus: Option<usize>,
    pub hover: Option<usize>,
    areas: Vec<Rect>,
}

impl SegmentedState {
    pub fn new() -> SegmentedState {
        SegmentedState::default()
    }

    pub fn focused(mut self, k: usize) -> SegmentedState {
        self.focus = Some(k);
        self
    }

    /// Where each option was drawn last frame.
    pub fn areas(&self) -> &[Rect] {
        &self.areas
    }

    /// The option at `at`, from the last frame.
    pub fn option_at(&self, at: Position) -> Option<usize> {
        self.areas.iter().position(|r| r.contains(at))
    }
}

/// A segmented control. Build it each frame with the app's value; draw it with its
/// [`SegmentedState`].
#[derive(Debug, Clone)]
pub struct Segmented<'a> {
    look: &'a Look,
    label: String,
    value: Option<String>,
    options: Vec<Segment>,
    size: SegmentedSize,
    variant: SegmentedVariant,
    fill: bool,
    option_width: SegmentedOptionWidth,
    disabled: bool,
    window: Option<Width>,
}

impl<'a> Segmented<'a> {
    /// `label` names the group (said in the status line with the focused option).
    pub fn new(look: &'a Look, label: impl Into<String>, options: impl IntoIterator<Item = Segment>) -> Segmented<'a> {
        Segmented {
            look,
            label: label.into(),
            value: None,
            options: options.into_iter().collect(),
            size: SegmentedSize::Sm,
            variant: SegmentedVariant::Track,
            fill: false,
            option_width: SegmentedOptionWidth::Equal,
            disabled: false,
            window: None,
        }
    }

    pub fn value(mut self, value: Option<impl Into<String>>) -> Self {
        self.value = value.map(Into::into);
        self
    }

    pub fn size(mut self, size: SegmentedSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: SegmentedVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Stretches the control across the width it is given.
    pub fn fill(mut self, on: bool) -> Self {
        self.fill = on;
        self
    }

    /// How wide each labelled option is: `Equal` (the widest label's share) or `Content` (its
    /// own). With `fill`, or where the options wrap, every option grows by the same amount, so the
    /// room around every label stays equal; md's grid cells below breakpoint-md stay equal either
    /// way.
    pub fn option_width(mut self, width: SegmentedOptionWidth) -> Self {
        self.option_width = width;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// The window's width class (`Width::of(window)`): `md` below breakpoint-md is a grid two
    /// options wide. Without it the part reads the window as wide.
    pub fn window(mut self, width: Width) -> Self {
        self.window = Some(width);
        self
    }

    /// Whether it lays its options out as md's two-wide grid: `md`, in a narrow window.
    pub fn is_grid(&self) -> bool {
        self.size == SegmentedSize::Md && self.window == Some(Width::Narrow) && self.options.len() > 1
    }

    pub fn options(&self) -> &[Segment] {
        &self.options
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// The chosen option, by its place.
    pub fn chosen(&self) -> Option<usize> {
        let v = self.value.as_deref()?;
        self.options.iter().position(|o| o.value == v)
    }

    /// The stops Tab makes: every option, an off one too; none while disabled.
    pub fn stops(&self) -> Vec<usize> {
        if self.disabled {
            Vec::new()
        } else {
            (0..self.options.len()).collect()
        }
    }

    /// The cells at the frame's ends: none for tint, one each otherwise.
    fn ends(&self) -> u16 {
        if self.variant == SegmentedVariant::Tint { 0 } else { 1 }
    }

    /// Every labelled option's width: the widest labelled face and a column each side.
    fn share(&self) -> u16 {
        self.options
            .iter()
            .filter(|o| !o.alone())
            .map(Segment::face_width)
            .max()
            .unwrap_or(0)
            + 2
    }

    fn natural(&self, k: usize) -> u16 {
        let o = &self.options[k];
        if o.alone() || self.option_width == SegmentedOptionWidth::Content {
            o.face_width() + 2
        } else {
            self.share()
        }
    }

    /// The control's own width on one row: its ends, the options and a cell between each two.
    pub fn width(&self) -> u16 {
        let n = self.options.len() as u16;
        if n == 0 {
            return 0;
        }
        let opts: u16 = (0..self.options.len()).map(|k| self.natural(k)).sum();
        opts + n - 1 + 2 * self.ends()
    }

    /// The options on each row at `width` columns: as many as fit, the rows then evened out.
    pub fn lines(&self, width: u16) -> Vec<Vec<usize>> {
        let n = self.options.len();
        if n == 0 {
            return Vec::new();
        }
        let fits = |ks: &[usize]| {
            let w: u16 = ks.iter().map(|&k| self.natural(k)).sum::<u16>() + ks.len() as u16 - 1 + 2 * self.ends();
            w <= width
        };
        let all: Vec<usize> = (0..n).collect();
        if self.is_grid() {
            return all.chunks(2).map(<[usize]>::to_vec).collect();
        }
        if fits(&all) {
            return vec![all];
        }
        // The fewest rows that hold every option, each taking an even share of them.
        for rows in 2..=n {
            let per = n.div_ceil(rows);
            let chunks: Vec<Vec<usize>> = all.chunks(per).map(<[usize]>::to_vec).collect();
            if chunks.iter().all(|c| fits(c)) {
                return chunks;
            }
        }
        all.into_iter().map(|k| vec![k]).collect()
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        self.lines(width).len() as u16
    }

    /// What the status line says while an option has focus: the group, the option, its hint.
    pub fn tip(&self, state: &SegmentedState) -> Option<String> {
        let o = self.options.get(state.focus?)?;
        let mut words = format!("{}: {}", self.label, o.label);
        if let Some(h) = &o.hint {
            words.push_str(", ");
            words.push_str(h);
        }
        Some(words)
    }

    /// Tab and Shift+Tab move between the options (past the ends it is the app's); Enter or Space
    /// chooses the focused one, nothing on an off one.
    pub fn handle(&self, state: &mut SegmentedState, key: KeyPress) -> SegmentedEvent {
        if self.disabled || key.alt || key.ctrl || self.options.is_empty() {
            return SegmentedEvent::Ignored;
        }
        let n = self.options.len();
        match key.key {
            Key::Tab => match state.focus {
                Some(k) if k + 1 < n => {
                    state.focus = Some(k + 1);
                    SegmentedEvent::Moved
                }
                None => {
                    state.focus = Some(0);
                    SegmentedEvent::Moved
                }
                _ => SegmentedEvent::Ignored,
            },
            Key::BackTab => match state.focus {
                Some(k) if k > 0 => {
                    state.focus = Some(k - 1);
                    SegmentedEvent::Moved
                }
                _ => SegmentedEvent::Ignored,
            },
            _ if key.is_press() => match state.focus {
                Some(k) => self.choose(k),
                None => SegmentedEvent::Ignored,
            },
            _ => SegmentedEvent::Ignored,
        }
    }

    fn choose(&self, k: usize) -> SegmentedEvent {
        match self.options.get(k) {
            Some(o) if !o.disabled => SegmentedEvent::ValueChange(o.value.clone()),
            _ => SegmentedEvent::Ignored,
        }
    }

    /// A press on an option focuses and chooses it; a move marks the one under the pointer.
    pub fn pointer(&self, state: &mut SegmentedState, p: Pointer) -> SegmentedEvent {
        if self.disabled {
            return SegmentedEvent::Ignored;
        }
        let under = state.option_at(p.at);
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                SegmentedEvent::Hovered
            }
            PointerKind::Press => match under {
                Some(k) => {
                    state.focus = Some(k);
                    self.choose(k)
                }
                None => SegmentedEvent::Ignored,
            },
            _ => SegmentedEvent::Ignored,
        }
    }

    /// The widths of a line's options in `room` columns: their own, or with `fill` (or wrapped)
    /// the room shared out evenly, an icon alone keeping its own.
    fn widths(&self, line: &[usize], room: u16, stretch: bool) -> Vec<u16> {
        if self.is_grid() {
            // The grid's cells share the row evenly, whatever they hold.
            let n = line.len() as u16;
            let inner = room.saturating_sub(n - 1 + 2 * self.ends());
            return (0..n).map(|i| inner / n + u16::from(i < inner % n)).collect();
        }
        let own: Vec<u16> = line.iter().map(|&k| self.natural(k)).collect();
        let used: u16 = own.iter().sum::<u16>() + line.len() as u16 - 1 + 2 * self.ends();
        if !stretch || room <= used {
            return own;
        }
        let shared: Vec<usize> = (0..line.len()).filter(|&i| !self.options[line[i]].alone()).collect();
        if shared.is_empty() {
            return own;
        }
        let extra = room - used;
        let each = extra / shared.len() as u16;
        let mut left = extra % shared.len() as u16;
        let mut out = own;
        for i in shared {
            out[i] += each + u16::from(left > 0);
            left = left.saturating_sub(1);
        }
        out
    }
}

impl StatefulWidget for &Segmented<'_> {
    type State = SegmentedState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut SegmentedState) {
        let area = area.intersection(buf.area);
        state.areas = vec![Rect::default(); self.options.len()];
        if area.width < 3 || area.height == 0 || self.options.is_empty() {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let bare = look.depth() == Depth::None;
        let t = |c: Rgba| look.terminal(c);
        let page = look.color("background");
        let frame_key = if self.disabled {
            "segmented.base.disabled.frame"
        } else {
            "segmented.base.rest.frame"
        };
        let frame_paint = |f: &str| {
            if self.disabled {
                look.faded(frame_key, f).or_else(|| look.paint(frame_key, f))
            } else {
                look.paint(frame_key, f)
            }
        };
        let (frame_ground, frame_edge) = match self.variant {
            SegmentedVariant::Track => (
                frame_paint("ground").unwrap_or(page),
                frame_paint("edge").unwrap_or_else(|| look.color("border")),
            ),
            SegmentedVariant::Outline => (page, look.color("border-strong")),
            SegmentedVariant::Solid => (page, look.color("border")),
            SegmentedVariant::Tint => (page, page),
        };
        let disabled_ink = look
            .faded("text-field.base.disabled.control", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let chosen = self.chosen();
        let lines = self.lines(area.width);
        let wrapped = lines.len() > 1;
        for (row, line) in lines.iter().enumerate() {
            let y = area.y + row as u16;
            if y >= area.bottom() {
                break;
            }
            let widths = self.widths(line, area.width, self.fill || wrapped || self.is_grid());
            let total: u16 = widths.iter().sum::<u16>() + line.len() as u16 - 1 + 2 * self.ends();
            let frame = Rect::new(area.x, y, total.min(area.width), 1);
            let base = Style::new().bg(t(frame_ground));
            let edge = base.fg(t(frame_edge));
            if self.variant != SegmentedVariant::Tint {
                buf.set_style(frame, base);
                buf[(frame.x, y)].set_symbol(glyphs.edge_start).set_style(edge);
                buf[(frame.right() - 1, y)].set_symbol(glyphs.edge_end).set_style(edge);
            }
            let mut x = frame.x + self.ends();
            for (i, (&k, &w)) in line.iter().zip(&widths).enumerate() {
                if i > 0 {
                    if self.variant == SegmentedVariant::Outline {
                        buf[(x, y)]
                            .set_symbol(look.box_glyphs("radius-control").down)
                            .set_style(edge);
                    }
                    x += 1;
                }
                let w = w.min(frame.right().saturating_sub(self.ends()).saturating_sub(x));
                let cell = Rect::new(x, y, w, 1);
                state.areas[k] = cell;
                self.draw_option(buf, cell, k, chosen == Some(k), state, frame_ground, disabled_ink);
                x += w;
            }
            // Keyboard focus: the ring in the cells either side of the focused option.
            if let Some(f) = state.focus.filter(|f| line.contains(f) && !self.disabled) {
                let cell = state.areas[f];
                if bare {
                    for cx in cell.x..cell.right() {
                        buf[(cx, y)].modifier.toggle(Modifier::REVERSED);
                    }
                } else {
                    let ring = look.color("ring");
                    if cell.x > buf.area.x {
                        buf[(cell.x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                    }
                    if cell.right() < buf.area.right() {
                        buf[(cell.right(), y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                    }
                }
            }
        }
    }
}

impl Segmented<'_> {
    #[allow(clippy::too_many_arguments)]
    fn draw_option(
        &self,
        buf: &mut Buffer,
        cell: Rect,
        k: usize,
        chosen: bool,
        state: &SegmentedState,
        frame_ground: Rgba,
        disabled_ink: Rgba,
    ) {
        if cell.width == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let bare = look.depth() == Depth::None;
        let t = |c: Rgba| look.terminal(c);
        let o = &self.options[k];
        let v = self.variant.key();
        let st = if chosen {
            "chosen"
        } else if o.disabled {
            "off"
        } else if state.hover == Some(k) && !self.disabled {
            "hover"
        } else {
            "rest"
        };
        let key = format!("segmented.{v}.{st}.container");
        let ground = if matches!(st, "chosen" | "hover") {
            look.paint(&key, "ground").unwrap_or(frame_ground)
        } else {
            frame_ground
        };
        let ink = if self.disabled {
            disabled_ink
        } else {
            look.paint(&key, "ink")
                .unwrap_or_else(|| look.color("muted-foreground"))
        };
        let count_ink = if self.disabled {
            disabled_ink
        } else {
            look.paint(&format!("segmented.{v}.{st}.count"), "ink").unwrap_or(ink)
        };
        let mut style = TextRole::Body.style(look).bg(t(ground)).fg(t(ink));
        if chosen && bare {
            style = style.add_modifier(Modifier::REVERSED);
        }
        buf.set_style(cell, style);
        let face = o.face_width();
        let room = cell.width.saturating_sub(2);
        let mut x = cell.x + 1 + room.saturating_sub(face) / 2;
        let end = cell.right().saturating_sub(1);
        if o.alone() {
            buf.set_stringn(x, cell.y, o.icon.as_deref().unwrap_or(""), (end - x) as usize, style);
            return;
        }
        if let Some(dot) = o.dot.as_deref().and_then(Rgba::parse) {
            if x < end {
                let ink = if self.disabled { disabled_ink } else { dot };
                buf[(x, cell.y)]
                    .set_symbol(glyphs.status_dot)
                    .set_style(style.fg(t(ink)));
            }
            x += 2;
        }
        if let Some(icon) = &o.icon {
            if x < end {
                buf.set_stringn(x, cell.y, icon, (end - x) as usize, style);
            }
            x += text::width(icon) as u16 + 1;
        }
        if x < end {
            let room = (end - x) as usize;
            let label = text::truncate(&o.label, room, glyphs.ellipsis);
            buf.set_stringn(x, cell.y, &label, room, style);
            x += text::width(&label) as u16 + 1;
        }
        if let Some(c) = &o.count
            && x < end
        {
            buf.set_stringn(x, cell.y, c, (end - x) as usize, style.fg(t(count_ink)));
        }
    }
}
