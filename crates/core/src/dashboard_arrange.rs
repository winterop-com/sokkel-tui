//! Dashboard arrange, from sokkel-design `parts/dashboard-arrange`: what an arranged grid draws
//! beyond each panel's head tools ([`crate::dashboard::Arranged`]), and its edit mode.
//!
//! The spec carries no `cells` note yet; this is sokkel-tui's reading (proposals c124, c125):
//! - **The outline.** While arranging, each place's dashed outline is the panel's own box drawn
//!   dashed (`dashed-across`, `dashed-down`, its corners by `radius-surface`) in the outline's
//!   color, `border-strong` ([`place_outline`]): 2 px outside a panel is no cell, and panels stand
//!   a column and a row apart at regular only. A panel carried by the keyboard has its outline in
//!   `faint`, the cells form of its place at 40 percent.
//! - **The palette.** A wrapping row of widgets over the grid, a column apart, a blank row under it
//!   at regular (12 px) and none at compact ([`WidgetPalette`]). A widget is one row (32 px) on
//!   `card`: `edge-start` and `edge-end` in `border-strong` in its pad columns (10 px), its icon in
//!   `muted-foreground`, a column, its label in the body role. Hover is `hover`'s flat ground;
//!   keyboard focus `focus-ring-start` and `focus-ring-end` in `ring` in the columns beside it.
//!   Enter adds a panel at the end; Space picks it up to carry by the arrows; a press adds it at
//!   the end, a drag carries it onto the grid. The status line says `Add {widget}`.
//! - **The end.** While arranging with a palette, a place after the last panel across the grid:
//!   three rows (56 px), a dashed box in `border-strong` with `plus`, a column, and `Drop here to
//!   add at the end` centered in `muted-foreground` ([`EndZone`]); aimed, its edge in `primary`,
//!   its ground `primary/5`'s flat form and its words in `foreground`.
//! - **The aim.** Where a carried panel or widget lands beside a panel: a heavy line down
//!   (`box.heavy`'s `down`) in `primary` the panel's rows tall, in the column before or after it
//!   (the gap between panels), by which half the pointer is over ([`aim_line`], [`arranged_aim`]).
//! - **The keyboard.** Enter or Space on a grip picks its panel up ([`crate::PanelEvent::Lift`]);
//!   the arrows then move the aim a place, Left and Up earlier, Right and Down later; Space or
//!   Enter puts it down there, `moved` said in the status line; Escape puts it back
//!   ([`ArrangeCarry`]). A pointer drag on a grip still carries the panel over the others live
//!   (C35): the grid moving is its landing.
//! - **Edit mode.** [`DashboardEdit`] holds the edits in a draft; [`DashboardEdit::actions`] gives
//!   the page header's buttons, Edit (outline), and while editing Reset (ghost, shut with
//!   `isDefault` while the layout is the default), Cancel (outline) and Done (default, `check`).
//!   glyphs.json has no pencil and no turning-back arrow: Edit and Reset are their words alone.

use crate::button::{Button, ButtonSize, ButtonVariant, IconPlace};
use crate::cells::{by_density, flow};
use crate::chip::put;
use crate::dashboard::Span;
use crate::keys::{Key, KeyPress};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};

/// The words the palette, the end and the edit buttons say, with sokkel-ui's English defaults
/// (`dashboardArrange.palette`, `.add`, `.end`; `dashboardEdit.*`). The head tools' words are
/// [`crate::ArrangeWords`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangeEditWords {
    /// The palette's name.
    pub palette: String,
    /// A widget's name: `Add {widget}`.
    pub add: String,
    /// The end's words.
    pub end: String,
    pub edit: String,
    pub done: String,
    pub cancel: String,
    pub reset: String,
    /// Why Reset is shut while the layout is the default.
    pub is_default: String,
}

impl Default for ArrangeEditWords {
    fn default() -> Self {
        ArrangeEditWords {
            palette: "Widgets".into(),
            add: "Add {widget}".into(),
            end: "Drop here to add at the end".into(),
            edit: "Edit".into(),
            done: "Done".into(),
            cancel: "Cancel".into(),
            reset: "Reset".into(),
            is_default: "The dashboard is as it comes.".into(),
        }
    }
}

impl ArrangeEditWords {
    /// A word by its message id (`dashboardArrange.end`, `dashboardEdit.isDefault`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "dashboardArrange.palette" => &self.palette,
            "dashboardArrange.add" => &self.add,
            "dashboardArrange.end" => &self.end,
            "dashboardEdit.edit" => &self.edit,
            "dashboardEdit.done" => &self.done,
            "dashboardEdit.cancel" => &self.cancel,
            "dashboardEdit.reset" => &self.reset,
            "dashboardEdit.isDefault" => &self.is_default,
            _ => return None,
        })
    }

    /// A widget's name: `Add Table`.
    pub fn add_widget(&self, widget: &str) -> String {
        self.add.replace("{widget}", widget)
    }
}

/// Draw the place's dashed outline over the panel's own box at `area` while arranging: its edge
/// dashed in `border-strong`. While `carried` the whole place is faded, as the asset grid's dragged
/// tile is: every cell in `faint` and dim (the place at 40 percent).
pub fn place_outline(look: &Look, buf: &mut Buffer, area: Rect, carried: bool) {
    let r = area.intersection(buf.area);
    if r.width < 2 || r.height < 2 {
        return;
    }
    let g = look.glyphs();
    let b = look.box_glyphs("radius-surface");
    let color = look
        .ring("dashboard-arrange.base.arranging.place", "outline")
        .unwrap_or_else(|| look.color("border-strong"));
    let fg = look.terminal(color);
    let mut put = |x: u16, y: u16, s: &str| {
        if let Some(c) = buf.cell_mut((x, y)) {
            c.set_symbol(s).set_fg(fg);
        }
    };
    let (right, bottom) = (r.right() - 1, r.bottom() - 1);
    for x in r.x + 1..right {
        put(x, r.y, g.dashed_across);
        put(x, bottom, g.dashed_across);
    }
    for y in r.y + 1..bottom {
        put(r.x, y, g.dashed_down);
        put(right, y, g.dashed_down);
    }
    put(r.x, r.y, b.top_start);
    put(right, r.y, b.top_end);
    put(r.x, bottom, b.bottom_start);
    put(right, bottom, b.bottom_end);
    if carried {
        let faint = look.terminal(look.color("faint"));
        for y in r.top()..r.bottom() {
            for x in r.left()..r.right() {
                buf[(x, y)].set_fg(faint).modifier.insert(ratatui::style::Modifier::DIM);
            }
        }
    }
}

/// Where a carried panel or widget lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    /// Beside a panel, by its place: before it, or `after` it.
    Panel { at: usize, after: bool },
    /// The end, after the last panel.
    End,
}

impl Aim {
    /// The place in the layout it lands at, among `len` panels (where a widget goes in).
    pub fn index(self, len: usize) -> usize {
        match self {
            Aim::Panel { at, after } => (at + usize::from(after)).min(len),
            Aim::End => len,
        }
    }
}

/// Where a thing dragged to `at` would land, the panels drawn at `areas` and the end (while there
/// is one) at `end`: beside the panel under the pointer, by which half it is over, or the end.
pub fn arranged_aim(areas: &[Rect], end: Option<Rect>, at: Position) -> Option<Aim> {
    if let Some(k) = areas.iter().position(|r| r.contains(at)) {
        let r = areas[k];
        return Some(Aim::Panel {
            at: k,
            after: at.x >= r.x + r.width / 2,
        });
    }
    end.filter(|e| e.contains(at)).map(|_| Aim::End)
}

/// Draw the aim's line beside its panel (the end draws its own aimed look, [`EndZone::aimed`]):
/// `box.heavy`'s line down in `primary`, the panel's rows tall, in the column before or after it.
pub fn aim_line(look: &Look, buf: &mut Buffer, areas: &[Rect], aim: Aim) {
    let Aim::Panel { at, after } = aim else { return };
    let Some(r) = areas.get(at) else { return };
    let x = if after {
        r.right()
    } else if r.x > buf.area.x {
        r.x - 1
    } else {
        r.x
    };
    let x = x.min(buf.area.right().saturating_sub(1));
    let ink = look
        .paint("dashboard-arrange.base.aimed.aim", "ground")
        .unwrap_or_else(|| look.color("primary"));
    let st = Style::new().fg(look.terminal(ink));
    for y in r.y..r.bottom() {
        if let Some(c) = buf.cell_mut((x, y)) {
            c.set_symbol(look.glyphs().box_heavy.down).set_style(st);
        }
    }
}

/// What is carried by the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried {
    /// A panel picked up by its grip, by its place.
    Panel(usize),
    /// A widget of the palette, by its place in the palette.
    Widget(usize),
}

/// What a key did to a carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeCarryEvent {
    Ignored,
    /// The aim moved: draw again.
    Moved,
    /// Put down: a panel moves to this place (`move_item(from, to)`); a widget's panel goes in at
    /// this place (`onAdd`).
    Drop(usize),
    /// Put back where it was.
    Back,
}

/// A panel or a widget carried by the keyboard: the arrows move where it lands, Space or Enter put
/// it down, Escape puts it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrangeCarry {
    pub what: Carried,
    /// A panel's place it would take, `0..len`; a widget's place it goes in at, `0..=len` (`len`
    /// the end).
    pub to: usize,
}

impl ArrangeCarry {
    /// A panel picked up at `from`: it lands where it is until the arrows move it.
    pub fn panel(from: usize) -> ArrangeCarry {
        ArrangeCarry {
            what: Carried::Panel(from),
            to: from,
        }
    }

    /// A widget picked up: it lands at the end until the arrows move it.
    pub fn widget(k: usize, len: usize) -> ArrangeCarry {
        ArrangeCarry {
            what: Carried::Widget(k),
            to: len,
        }
    }

    /// A key while carrying, among `len` panels.
    pub fn key(&mut self, key: KeyPress, len: usize) -> ArrangeCarryEvent {
        if key.ctrl || key.alt {
            return ArrangeCarryEvent::Ignored;
        }
        let last = match self.what {
            Carried::Panel(_) => len.saturating_sub(1),
            Carried::Widget(_) => len,
        };
        match key.key {
            Key::Left | Key::Up if self.to > 0 => {
                self.to -= 1;
                ArrangeCarryEvent::Moved
            }
            Key::Right | Key::Down if self.to < last => {
                self.to += 1;
                ArrangeCarryEvent::Moved
            }
            Key::Left | Key::Up | Key::Right | Key::Down => ArrangeCarryEvent::Ignored,
            Key::Enter | Key::Char(' ') => ArrangeCarryEvent::Drop(self.to),
            Key::Escape => ArrangeCarryEvent::Back,
            _ => ArrangeCarryEvent::Ignored,
        }
    }

    /// The aim to draw among `len` panels: none for a panel still in its place.
    pub fn aim(&self, len: usize) -> Option<Aim> {
        match self.what {
            Carried::Panel(from) if self.to == from => None,
            Carried::Panel(from) if self.to < from => Some(Aim::Panel {
                at: self.to,
                after: false,
            }),
            Carried::Panel(_) => Some(Aim::Panel {
                at: self.to,
                after: true,
            }),
            Carried::Widget(_) if self.to >= len => Some(Aim::End),
            Carried::Widget(_) => Some(Aim::Panel {
                at: self.to,
                after: false,
            }),
        }
    }
}

/// A kind of panel the palette offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteWidget {
    pub id: String,
    pub label: String,
    /// Its icon, a glyph (glyphs.json's icons).
    pub icon: String,
    /// The span a new panel starts at.
    pub span: Span,
}

impl PaletteWidget {
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: impl Into<String>, span: Span) -> PaletteWidget {
        PaletteWidget {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            span,
        }
    }
}

/// What a key or a press did on the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetPaletteEvent {
    Ignored,
    /// Add a panel of this widget at the end (`onAdd`).
    Add(usize),
    /// Space picked the widget up to carry ([`ArrangeCarry::widget`]).
    Lift(usize),
}

/// The palette of widgets over an arranged grid. Build it each frame; its widgets are stops the
/// app reaches by Tab ([`WidgetPalette::layout`]).
#[derive(Debug, Clone)]
pub struct WidgetPalette<'a> {
    look: &'a Look,
    widgets: Vec<PaletteWidget>,
    focus: Option<usize>,
    hover: Option<usize>,
    words: ArrangeEditWords,
}

impl<'a> WidgetPalette<'a> {
    pub fn new(look: &'a Look, widgets: impl IntoIterator<Item = PaletteWidget>) -> WidgetPalette<'a> {
        WidgetPalette {
            look,
            widgets: widgets.into_iter().collect(),
            focus: None,
            hover: None,
            words: ArrangeEditWords::default(),
        }
    }

    pub fn focus(mut self, widget: Option<usize>) -> Self {
        self.focus = widget;
        self
    }

    pub fn hover(mut self, widget: Option<usize>) -> Self {
        self.hover = widget;
        self
    }

    pub fn words(mut self, words: ArrangeEditWords) -> Self {
        self.words = words;
        self
    }

    pub fn widgets(&self) -> &[PaletteWidget] {
        &self.widgets
    }

    fn width_of(w: &PaletteWidget) -> u16 {
        (text::width(&w.icon) + 1 + text::width(&w.label) + 2) as u16
    }

    /// Each widget's cells in `area`, a column apart, wrapping.
    pub fn layout(&self, area: Rect) -> Vec<Rect> {
        let widths: Vec<u16> = self.widgets.iter().map(|w| Self::width_of(w).min(area.width)).collect();
        flow(widths.iter().copied(), area.width, 1)
            .into_iter()
            .zip(widths)
            .map(|((x, y), w)| Rect::new(area.x + x, area.y + y, w, 1))
            .collect()
    }

    /// The rows the widgets take at `width`.
    pub fn rows(&self, width: u16) -> u16 {
        self.layout(Rect::new(0, 0, width, 0))
            .iter()
            .map(|r| r.bottom())
            .max()
            .unwrap_or(0)
    }

    /// The rows it takes over the grid: its widgets and the blank row under them at regular.
    pub fn height(&self, width: u16) -> u16 {
        match self.rows(width) {
            0 => 0,
            n => n + by_density(self.look, 1, 0),
        }
    }

    /// The widget a press at `at` is on, the palette drawn at `area`.
    pub fn hit(&self, area: Rect, at: Position) -> Option<usize> {
        self.layout(area).iter().position(|r| r.contains(at))
    }

    /// A key on the widget `k`: Enter adds it at the end, Space picks it up.
    pub fn key(&self, k: usize, key: KeyPress) -> WidgetPaletteEvent {
        if k >= self.widgets.len() || key.ctrl || key.alt {
            return WidgetPaletteEvent::Ignored;
        }
        match key.key {
            Key::Enter => WidgetPaletteEvent::Add(k),
            Key::Char(' ') => WidgetPaletteEvent::Lift(k),
            _ => WidgetPaletteEvent::Ignored,
        }
    }

    /// What the status line says while the widget `k` has focus: `Add Table`.
    pub fn tip(&self, k: usize) -> Option<String> {
        self.widgets.get(k).map(|w| self.words.add_widget(&w.label))
    }

    /// Draw the widgets in `area`.
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        for (k, r) in self.layout(area).into_iter().enumerate() {
            let r = r.intersection(buf.area);
            if r.width < 3 || r.height == 0 || !area.contains(r.as_position()) {
                continue;
            }
            let w = &self.widgets[k];
            let key = if self.hover == Some(k) {
                "dashboard-arrange.base.hover.widget"
            } else {
                "dashboard-arrange.base.rest.widget"
            };
            let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("card"));
            let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border-strong"));
            let base = Style::new().bg(t(ground));
            buf.set_style(r, base);
            let y = r.y;
            let end = r.right() - 1;
            buf[(r.x, y)].set_symbol(glyphs.edge_start).set_fg(t(edge));
            buf[(end, y)].set_symbol(glyphs.edge_end).set_fg(t(edge));
            let quiet = look.color("muted-foreground");
            let x = put(buf, r.x + 1, y, end, &w.icon, base.fg(t(quiet)));
            let mut st = TextRole::Body.style(look).patch(base).fg(t(look.color("foreground")));
            if bare && self.focus == Some(k) {
                st = st.add_modifier(Modifier::REVERSED);
            }
            let room = end.saturating_sub(x + 1) as usize;
            put(buf, x + 1, y, end, &text::truncate(&w.label, room, glyphs.ellipsis), st);
            if self.focus == Some(k) {
                let ring = look
                    .ring("dashboard-arrange.base.focus.widget", "outline")
                    .unwrap_or_else(|| look.color("ring"));
                if r.x > buf.area.x {
                    buf[(r.x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                }
                if r.right() < buf.area.right() {
                    buf[(r.right(), y)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                }
            }
        }
    }
}

/// The end: a dashed place after the last panel, across the grid, that takes a drop at the end.
#[derive(Debug, Clone)]
pub struct EndZone<'a> {
    look: &'a Look,
    aimed: bool,
    words: ArrangeEditWords,
}

impl<'a> EndZone<'a> {
    /// Its rows: 56 px at least, in cells the dashed edge's two rows and its words between.
    pub const ROWS: u16 = 3;

    pub fn new(look: &'a Look) -> EndZone<'a> {
        EndZone {
            look,
            aimed: false,
            words: ArrangeEditWords::default(),
        }
    }

    /// Where a carried thing would land: the edge in `primary`, its words in `foreground`.
    pub fn aimed(mut self, on: bool) -> Self {
        self.aimed = on;
        self
    }

    pub fn words(mut self, words: ArrangeEditWords) -> Self {
        self.words = words;
        self
    }

    /// Draw it in `area`, three rows.
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let r = area.intersection(buf.area);
        if r.width < 4 || r.height < 2 {
            return;
        }
        let look = self.look;
        let g = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let key = if self.aimed {
            "dashboard-arrange.base.aimed.end"
        } else {
            "dashboard-arrange.base.rest.end"
        };
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border-strong"));
        let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("muted-foreground"));
        let mut base = Style::new();
        if self.aimed
            && let Some(gr) = look.paint(key, "ground")
        {
            base = base.bg(t(gr));
            buf.set_style(r, base);
        }
        let b = look.box_glyphs("radius-surface");
        let es = base.fg(t(edge));
        let (right, bottom) = (r.right() - 1, r.bottom() - 1);
        for x in r.x + 1..right {
            buf[(x, r.y)].set_symbol(g.dashed_across).set_style(es);
            buf[(x, bottom)].set_symbol(g.dashed_across).set_style(es);
        }
        for y in r.y + 1..bottom {
            buf[(r.x, y)].set_symbol(g.dashed_down).set_style(es);
            buf[(right, y)].set_symbol(g.dashed_down).set_style(es);
        }
        buf[(r.x, r.y)].set_symbol(b.top_start).set_style(es);
        buf[(right, r.y)].set_symbol(b.top_end).set_style(es);
        buf[(r.x, bottom)].set_symbol(b.bottom_start).set_style(es);
        buf[(right, bottom)].set_symbol(b.bottom_end).set_style(es);
        if r.height < 3 {
            return;
        }
        let room = r.width.saturating_sub(4) as usize;
        let words = text::truncate(&self.words.end, room.saturating_sub(2), g.ellipsis);
        let w = (text::width(g.plus) + 1 + text::width(&words)) as u16;
        let x = r.x + (r.width.saturating_sub(w)) / 2;
        let y = r.y + (r.height - 1) / 2;
        let st = TextRole::Body.style(look).patch(base).fg(t(ink));
        let after = put(buf, x, y, right, g.plus, st);
        put(buf, after + 1, y, right, &words, st);
    }
}

/// One of the edit buttons, as [`DashboardEdit::actions`] gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditAction {
    Edit,
    Reset,
    Cancel,
    Done,
}

/// A dashboard's edit mode (`useDashboardEdit`): while editing, every move, width, removal and
/// addition goes into a draft; Done keeps it, Cancel throws it away, Reset puts the default in the
/// draft. `T` is a layout's item, compared by `PartialEq` (its id and span).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashboardEdit<T> {
    kept: Vec<T>,
    default: Option<Vec<T>>,
    draft: Option<Vec<T>>,
}

impl<T: Clone + PartialEq> DashboardEdit<T> {
    /// Not editing, the layout as kept.
    pub fn new(kept: impl IntoIterator<Item = T>) -> DashboardEdit<T> {
        DashboardEdit {
            kept: kept.into_iter().collect(),
            default: None,
            draft: None,
        }
    }

    /// The layout Reset puts back; no Reset without it.
    pub fn default_layout(mut self, layout: impl IntoIterator<Item = T>) -> Self {
        self.default = Some(layout.into_iter().collect());
        self
    }

    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }

    /// The layout to draw: the edits while editing, else the kept one.
    pub fn layout(&self) -> &[T] {
        self.draft.as_deref().unwrap_or(&self.kept)
    }

    /// The layout as kept.
    pub fn kept(&self) -> &[T] {
        &self.kept
    }

    /// A change to the layout (the arranged grid's `onLayoutChange`): into the draft while
    /// editing, else kept at once.
    pub fn change(&mut self, layout: Vec<T>) {
        match &mut self.draft {
            Some(d) => *d = layout,
            None => self.kept = layout,
        }
    }

    /// The layout drawn, to change in place: the draft while editing, else the kept one.
    pub fn layout_mut(&mut self) -> &mut Vec<T> {
        self.draft.as_mut().unwrap_or(&mut self.kept)
    }

    /// Edit pressed: a draft of the kept layout.
    pub fn edit(&mut self) {
        self.draft = Some(self.kept.clone());
    }

    /// Done: the edits kept, and handed back to save where they differ from the kept layout.
    pub fn done(&mut self) -> Option<Vec<T>> {
        let draft = self.draft.take()?;
        if draft == self.kept {
            return None;
        }
        self.kept = draft.clone();
        Some(draft)
    }

    /// Cancel: the edits thrown away.
    pub fn cancel(&mut self) {
        self.draft = None;
    }

    /// Reset: the default in the draft, kept once Done is pressed. Nothing without a default.
    pub fn reset(&mut self) {
        if let (Some(d), Some(draft)) = (&self.default, &mut self.draft) {
            *draft = d.clone();
        }
    }

    /// Whether the edits differ from the kept layout.
    pub fn changed(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| *d != self.kept)
    }

    /// Whether the layout drawn is the default.
    pub fn is_default(&self) -> bool {
        self.default.as_deref().is_some_and(|d| d == self.layout())
    }

    /// Do what a button pressed asks.
    pub fn press(&mut self, action: EditAction) -> Option<Vec<T>> {
        match action {
            EditAction::Edit => self.edit(),
            EditAction::Reset if !self.is_default() => self.reset(),
            EditAction::Reset => {}
            EditAction::Cancel => self.cancel(),
            EditAction::Done => return self.done(),
        }
        None
    }

    /// The page header's edit buttons at `size` (sm, or md beside a page's own md actions): Edit,
    /// or while editing Reset (with a default; shut with `isDefault` while the layout is it),
    /// Cancel and Done. The page's other actions are the app's, hidden while editing.
    pub fn actions<'a>(
        &self,
        look: &'a Look,
        size: ButtonSize,
        words: &ArrangeEditWords,
    ) -> Vec<(EditAction, Button<'a>)> {
        if !self.editing() {
            return vec![(
                EditAction::Edit,
                Button::new(look, words.edit.clone())
                    .variant(ButtonVariant::Outline)
                    .size(size),
            )];
        }
        let mut out = Vec::new();
        if self.default.is_some() {
            let reason = self.is_default().then(|| words.is_default.clone());
            out.push((
                EditAction::Reset,
                Button::new(look, words.reset.clone())
                    .variant(ButtonVariant::Ghost)
                    .size(size)
                    .reason(reason),
            ));
        }
        out.push((
            EditAction::Cancel,
            Button::new(look, words.cancel.clone())
                .variant(ButtonVariant::Outline)
                .size(size),
        ));
        out.push((
            EditAction::Done,
            Button::new(look, words.done.clone())
                .size(size)
                .with_icon(look.glyphs().check, IconPlace::Start),
        ));
        out
    }
}
