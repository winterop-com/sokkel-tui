//! Kiosk, from sokkel-design `patterns/kiosk`.
//!
//! The frame of a wall or kiosk view, for a screen on a wall with nobody at a keyboard: no rail and
//! no top bar, only a head (the app's mark, the title, quiet actions and a large clock), a row of
//! counters, the stage with an aside beside it, and a strip along the bottom. It fills the room it
//! is given on `background` in `foreground`, and the stage takes all the room the rest leaves. In a
//! narrow room everything stacks and the frame scrolls down, never sideways. The shell's full
//! screen ([`crate::ShellState::kiosk`]) gives it the whole window less the status line.
//!
//! The frame draws its head and its counters; the mark, the stage, the aside and the foot are the
//! app's, drawn by the closure [`Kiosk::render`] hands each piece's cells to (a status wall, a run
//! timeline, an alert ticker), as a picture's cells are handed to the app.
//!
//! In cells (the pattern's `cells` note, sokkel-design's answer to proposal c39, open question
//! C39):
//! - Wide is the frame's own room from md's 90 columns (768 px, read down as `cells.breakpoints`
//!   reads md), not the window's. Wide, the frame is padded 2 columns across (16 px); stacked, 1
//!   (12 px). Down, its padding and the room between its pieces are a blank row at regular and
//!   none at compact (`cells.rules`: 12 and 16 px alike).
//! - The head is one row: the mark at the width the app gives it, a column (12 px), the title in
//!   the page-title role cut with the ellipsis and taking the room left, then the actions a column
//!   apart (4 px rounds up to the column a focus ring stands in) and the clock, each a column
//!   after what is before it. Where the mark, the actions and the clock do not fit beside each
//!   other with the title given no room, they go onto a second row with no blank row before it
//!   (4 px) in the web's flex-wrap order, the last first: the clock alone, then the actions with
//!   it, both from the row's start a column apart.
//! - The clock is one row in tabular figures (every cell is), never cut and never drawn larger:
//!   the statistic role (bold) when wide, `text.page` at 500 stacked, the page role (plain), as
//!   proposal c11 reads a plain stat's number.
//! - The counters are the app's [`Stat`]s in as many equal columns as fit at 17 columns (144 px)
//!   with a column (12 px) between, one column where the room is narrower; each row's tiles fill
//!   it to its ends and are as tall as the tallest of the row ([`Stat::rows`]); rows of counters a
//!   blank row apart at regular.
//! - The stage takes the rows left, never fewer than [`STAGE_MIN_ROWS`] (288 px is 17 rows, more
//!   than an 80 by 24 terminal can spare). Wide, the aside stands at its end 2 columns after it
//!   (16 px), 30, 38 or 46 columns wide ([`AsideWidth`]) and as tall as the stage; stacked, it is
//!   under the stage at the rows it asks for at the room's width.
//! - The foot is the rows the app asks for (an alert ticker is one), never shrinking. It stays in
//!   sight: where the frame is taller than its room the foot is held at the room's bottom, the
//!   blank row before it and the blank row of padding under it (at regular) drawn with it on the
//!   frame's ground, while the rest scrolls behind it; where the frame fits it stands where it
//!   would anyway.
//! - Taller than its room, the frame scrolls down as [`crate::scroll::Scroll`] does, its scroller
//!   in the room's last column, never sideways: the wheel, and PageUp, PageDown, Home and End
//!   where the focused stop does not take them, which no pointer on a wall can stand in for
//!   ([`Kiosk::handle`]). Beside the stage, an aside taller than the stage scrolls by itself the
//!   same way, its scroller in its own last column. The wheel scrolls what is under the pointer;
//!   the keys scroll the aside while the focus is in it beside the stage, otherwise the frame, and
//!   the aside beside the stage while the frame fits its room.
//! - The actions are the app's buttons, icon buttons as a rule (quiet in `muted-foreground` until
//!   hovered); Tab moves through them, then whatever the stage, the aside and the foot hold, in
//!   the order the app names its stops.

use crate::button::Button;
use crate::cells::{MD_COLS, cols, gap_rows};
use crate::keys::{KeyPress, Pointer, PointerKind};
use crate::look::Look;
use crate::scroll::Scroll;
use crate::stat::Stat;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;

/// The least rows the stage takes, however little the rest leaves (288 px read for a terminal,
/// proposal c39).
pub const STAGE_MIN_ROWS: u16 = 8;

/// The least width of a counter: 144 px.
pub const FIGURE_MIN_PX: f64 = 144.0;

/// The aside's width beside the stage: 256, 320 or 384 px (30, 38 or 46 columns).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AsideWidth {
    Sm,
    #[default]
    Md,
    Lg,
}

impl AsideWidth {
    /// The px the contract gives it.
    pub fn px(self) -> f64 {
        match self {
            AsideWidth::Sm => 256.0,
            AsideWidth::Md => 320.0,
            AsideWidth::Lg => 384.0,
        }
    }

    /// Its columns.
    pub fn cols(self) -> u16 {
        cols(self.px())
    }
}

/// A piece of the frame the app draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KioskPiece {
    /// The app's mark, before the title.
    Mark,
    /// What fills the room left, such as a map.
    Stage,
    /// Beside the stage when wide, under it stacked.
    Aside,
    /// The strip along the bottom, such as an alert ticker.
    Foot,
}

/// Where the frame put its pieces, in its content's rows (the frame's room's when it fits; a
/// scrolled frame's content runs down past its room).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KioskLayout {
    /// The room was narrower than md: everything in one column.
    pub stacked: bool,
    /// The content's rows, padding and all.
    pub rows: u16,
    /// The head's rows, one or two.
    pub head: Rect,
    pub mark: Option<Rect>,
    pub title: Rect,
    pub actions: Vec<Rect>,
    pub clock: Option<Rect>,
    pub figures: Vec<Rect>,
    pub stage: Rect,
    pub aside: Option<Rect>,
    pub foot: Option<Rect>,
}

/// The frame's state, kept by the app: its scroll, and where it last drew.
#[derive(Debug, Clone, Default)]
pub struct KioskState {
    /// The frame's own scroll, taller than its room.
    pub scroll: Scroll,
    /// The aside's scroll beside the stage, taller than the stage (in the frame's content).
    pub aside: Scroll,
    drawn: KioskLayout,
    /// The foot held at the room's bottom while the frame scrolls, as last drawn.
    held: Option<HeldFoot>,
}

/// The foot held in sight at the bottom of a frame taller than its room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldFoot {
    /// The foot in the frame's content.
    foot: Rect,
    /// The foot on screen.
    screen: Rect,
    /// The rows the foot holds on screen with the blank rows before and under it, on the frame's
    /// ground over what scrolls behind them.
    band: Rect,
}

impl KioskState {
    /// Where it last drew its pieces, in its content's rows.
    pub fn layout(&self) -> &KioskLayout {
        &self.drawn
    }

    /// Where a point on screen falls in the frame's content (to hand a press to a piece drawn in
    /// it): None outside the frame or on its scroller. On the foot held at the room's bottom it
    /// falls in the foot, and on the blank rows around it in nothing.
    pub fn at(&self, at: Position) -> Option<Position> {
        if let Some(h) = self.held {
            if h.screen.contains(at) {
                return Some(Position::new(at.x, at.y - h.screen.y + h.foot.y));
            }
            if h.band.contains(at) {
                return None;
            }
        }
        self.scroll.at(at)
    }

    /// A rect of the content where it shows on screen, cut to the frame's view and to the rows
    /// over a held foot; the foot's own where it is held. None while scrolled out of it.
    pub fn shown(&self, r: Rect) -> Option<Rect> {
        let Some(h) = self.held else {
            return cut(r, &self.scroll);
        };
        if r.y >= h.foot.y && r.bottom() <= h.foot.bottom() {
            let y = r.y - h.foot.y + h.screen.y;
            let bottom = (y + r.height).min(h.screen.bottom());
            return (bottom > y).then(|| Rect::new(r.x, y, r.width, bottom - y));
        }
        let c = cut(r, &self.scroll)?;
        let bottom = c.bottom().min(h.band.y);
        (bottom > c.y).then(|| Rect::new(c.x, c.y, c.width, bottom - c.y))
    }

    /// Where the foot stands on screen as last drawn: held at the room's bottom while the frame
    /// scrolls, else where the frame put it; None without a foot.
    pub fn foot(&self) -> Option<Rect> {
        self.held
            .map(|h| h.screen)
            .or_else(|| self.drawn.foot.and_then(|r| self.shown(r)))
    }

    /// Bring content rows `y..y + height` of the frame (a focused stop) into view, clear of the
    /// foot held at the room's bottom.
    pub fn reveal(&mut self, y: u16, height: u16) {
        let under = match self.held {
            Some(h) if y < h.foot.y => h.band.height,
            _ => 0,
        };
        self.scroll.reveal(y, height + under);
    }

    /// Whether the aside last stood beside the stage (wide), where it scrolls by itself.
    fn aside_beside(&self) -> bool {
        !self.drawn.stacked && self.drawn.aside.is_some()
    }

    /// A rect the app drew in the aside (in the cells [`Kiosk::render`] handed it) where it shows
    /// on screen, cut to the aside's view beside the stage and to the frame's; None while
    /// scrolled out of either. A focused stop in the aside is named at it.
    pub fn shown_in_aside(&self, r: Rect) -> Option<Rect> {
        if self.aside_beside() {
            cut(r, &self.aside).and_then(|r| self.shown(r))
        } else {
            self.shown(r)
        }
    }

    /// Bring a rect the app drew in the aside (a focused stop) into view: the aside's scroll beside
    /// the stage, then the frame's.
    pub fn reveal_in_aside(&mut self, r: Rect) {
        if self.aside_beside() {
            self.aside.reveal(r.y, r.height);
            if let Some(r) = cut(r, &self.aside) {
                self.reveal(r.y, r.height);
            }
        } else {
            self.reveal(r.y, r.height);
        }
    }
}

/// A rect of a scroll's content where it shows in the scroll's view; None while scrolled out.
fn cut(r: Rect, scroll: &Scroll) -> Option<Rect> {
    let view = scroll.view();
    let y = r.y as i32 - scroll.top as i32;
    let top = y.max(view.y as i32);
    let bottom = (y + r.height as i32).min(view.bottom() as i32);
    (bottom > top).then(|| Rect::new(r.x, top as u16, r.width, (bottom - top) as u16))
}

/// What a pointer event on the frame did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KioskEvent {
    None,
    /// The wheel moved the frame.
    Scrolled,
    /// An action was pressed, by its place.
    Action(usize),
}

/// How the page's type is sized while the kiosk is shown (`scale`).
///
/// On the web `room` sizes the root type to the screen (20 px at 1920 by 1080, 40 at 3840 by
/// 2160). A cell's size is the terminal's own: the reader's terminal sets the type, and a wall's
/// terminal takes a larger font for its distance, as the clock's cells note reads it. So `Room` is
/// taken and drawn as `Page`, every piece in the same cells (proposal c41).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KioskScale {
    /// The type as the page has it.
    #[default]
    Page,
    /// The type sized to the screen: the terminal's font in a cell.
    Room,
}

/// The frame. Build it each frame and draw it with [`Kiosk::render`].
pub struct Kiosk<'a> {
    look: &'a Look,
    title: String,
    label: Option<String>,
    clock: Option<String>,
    mark: Option<u16>,
    actions: Vec<Button<'a>>,
    figures: Vec<Stat<'a>>,
    aside: Option<Box<dyn Fn(u16) -> u16 + 'a>>,
    aside_width: AsideWidth,
    foot: Option<u16>,
    scale: KioskScale,
}

impl<'a> Kiosk<'a> {
    /// A frame whose head says `title`: what the wall shows.
    pub fn new(look: &'a Look, title: impl Into<String>) -> Kiosk<'a> {
        Kiosk {
            look,
            title: title.into(),
            label: None,
            clock: None,
            mark: None,
            actions: Vec::new(),
            figures: Vec::new(),
            aside: None,
            aside_width: AsideWidth::Md,
            foot: None,
            scale: KioskScale::Page,
        }
    }

    /// Names the region; without it the title does.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The region's name: the label, else the title.
    pub fn name(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.title)
    }

    /// The time, as the app writes it, at the head's end.
    pub fn clock(mut self, clock: impl Into<String>) -> Self {
        self.clock = Some(clock.into());
        self
    }

    /// Room for the app's mark before the title, `width` columns on the head's row; the app draws
    /// it ([`KioskPiece::Mark`]).
    pub fn mark(mut self, width: u16) -> Self {
        self.mark = Some(width);
        self
    }

    /// Quiet buttons at the head's end before the clock, such as leave the wall: icon buttons as a
    /// rule. The app sets their focus and hover.
    pub fn actions(mut self, actions: impl IntoIterator<Item = Button<'a>>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// The counters under the head, each a stat (tiles as a rule).
    pub fn figures(mut self, figures: impl IntoIterator<Item = Stat<'a>>) -> Self {
        self.figures = figures.into_iter().collect();
        self
    }

    /// An aside: beside the stage when wide, under it stacked at the rows `rows` answers for the
    /// room's width (a status wall's [`crate::StatusWall::height`]).
    pub fn aside(mut self, rows: impl Fn(u16) -> u16 + 'a) -> Self {
        self.aside = Some(Box::new(rows));
        self
    }

    /// The aside's width beside the stage.
    pub fn aside_width(mut self, width: AsideWidth) -> Self {
        self.aside_width = width;
        self
    }

    /// A strip along the bottom, `rows` tall (an alert ticker is one).
    pub fn foot(mut self, rows: u16) -> Self {
        self.foot = Some(rows);
        self
    }

    /// How the type is sized while it is shown: `Room` is the terminal's own font in a cell, so it
    /// draws as `Page` ([`KioskScale`]).
    pub fn scale(mut self, scale: KioskScale) -> Self {
        self.scale = scale;
        self
    }

    /// The scale it was given.
    pub fn scale_of(&self) -> KioskScale {
        self.scale
    }

    /// Whether a room `width` wide stacks it.
    pub fn stacks(width: u16) -> bool {
        width < MD_COLS
    }

    /// The columns of padding across in a room `width` wide: 16 px wide, 12 stacked.
    fn pad_x(width: u16) -> u16 {
        if Kiosk::stacks(width) { cols(12.0) } else { cols(16.0) }
    }

    /// The blank rows of padding down and between pieces.
    fn gap_y(&self) -> u16 {
        gap_rows(self.look, 12.0)
    }

    /// The columns between counters.
    fn figure_gap() -> u16 {
        cols(12.0)
    }

    /// How many counters stand in a row `width` wide: as many as fit at 144 px, at most all.
    pub fn figures_per_row(&self, width: u16) -> usize {
        let min = cols(FIGURE_MIN_PX);
        let gap = Kiosk::figure_gap();
        (((width + gap) / (min + gap)) as usize).clamp(1, self.figures.len().max(1))
    }

    /// The pieces laid out for a room `room_width` wide, drawn `width` wide at `area`'s top
    /// (narrower by the scroller where it scrolls).
    fn layout_in(&self, area: Rect, room_width: u16, width: u16) -> KioskLayout {
        let stacked = Kiosk::stacks(room_width);
        let pad_x = Kiosk::pad_x(room_width);
        let gap_y = self.gap_y();
        let x0 = area.x + pad_x;
        let w = width.saturating_sub(2 * pad_x).max(1);
        let mut y = area.y + gap_y;
        let mut out = KioskLayout {
            stacked,
            ..KioskLayout::default()
        };

        // The head: the mark, the title taking the room left, the actions and the clock.
        let gap = cols(12.0);
        let mark_w = self.mark.unwrap_or(0);
        let mut used = if self.mark.is_some() { mark_w + gap } else { 0 };
        let actions_w: u16 = if self.actions.is_empty() {
            0
        } else {
            self.actions.iter().map(|b| b.width()).sum::<u16>() + (self.actions.len() as u16 - 1) * cols(4.0)
        };
        let clock_w = self.clock.as_deref().map_or(0, |c| text::width(c) as u16);
        let mut ends: Vec<(u16, bool)> = Vec::new();
        if !self.actions.is_empty() {
            ends.push((actions_w, false));
        }
        if self.clock.is_some() {
            ends.push((clock_w, false));
        }
        let mut wrapped = false;
        for end in &mut ends {
            if !wrapped && used + gap + end.0 <= w {
                used += gap + end.0;
            } else {
                wrapped = true;
                end.1 = true;
            }
        }
        let head_rows = if wrapped { 2 } else { 1 };
        out.head = Rect::new(x0, y, w, head_rows);
        let mut x = x0;
        if self.mark.is_some() {
            out.mark = Some(Rect::new(x, y, mark_w.min(w), 1));
            x += mark_w + gap;
        }
        let (actions_end, clock_end) = match (self.actions.is_empty(), self.clock.is_some()) {
            (false, true) => (Some(ends[0].1), Some(ends[1].1)),
            (false, false) => (Some(ends[0].1), None),
            (true, true) => (None, Some(ends[0].1)),
            (true, false) => (None, None),
        };
        let mut end = x0 + w;
        let mut start = x0;
        let mut clock_at = None;
        let mut actions_at = None;
        if clock_end == Some(false) {
            end -= clock_w;
            clock_at = Some((end, y));
            end -= gap;
        }
        if actions_end == Some(false) {
            end -= actions_w;
            actions_at = Some((end, y));
            end -= gap;
        }
        if actions_end == Some(true) {
            actions_at = Some((start, y + 1));
            start += actions_w + gap;
        }
        if clock_end == Some(true) {
            clock_at = Some((start, y + 1));
        }
        out.title = Rect::new(x.min(x0 + w), y, end.saturating_sub(x), 1);
        if let Some((ax, ay)) = actions_at {
            let mut ax = ax;
            for b in &self.actions {
                out.actions.push(Rect::new(ax, ay, b.width(), 1));
                ax += b.width() + cols(4.0);
            }
        }
        out.clock = clock_at.map(|(cx, cy)| Rect::new(cx, cy, clock_w, 1));
        y += head_rows + gap_y;

        // The counters: as many equal columns as fit, each row filled to its ends.
        if !self.figures.is_empty() {
            let per = self.figures_per_row(w);
            let fgap = Kiosk::figure_gap();
            let row_gap = gap_rows(self.look, 12.0);
            let chunks: Vec<&[Stat]> = self.figures.chunks(per).collect();
            for (r, chunk) in chunks.iter().enumerate() {
                let n = chunk.len() as u16;
                let room = w.saturating_sub((n - 1) * fgap);
                let (each, extra) = (room / n, room % n);
                let mut fx = x0;
                let widths: Vec<u16> = (0..n).map(|k| each + u16::from(k < extra)).collect();
                let tall = chunk
                    .iter()
                    .zip(&widths)
                    .map(|(s, &fw)| s.height(fw))
                    .max()
                    .unwrap_or(1);
                for fw in widths {
                    out.figures.push(Rect::new(fx, y, fw, tall));
                    fx += fw + fgap;
                }
                y += tall;
                if r + 1 < chunks.len() {
                    y += row_gap;
                }
            }
            y += gap_y;
        }

        // The stage takes the rows the rest leaves; the aside beside it, or under it.
        let bottom = area.y + area.height;
        let foot_room = self.foot.map_or(0, |h| h + gap_y);
        let aside_rows = match &self.aside {
            Some(rows) if stacked => Some(rows(w)),
            _ => None,
        };
        let aside_room = aside_rows.map_or(0, |h| h + gap_y);
        let stage_h = bottom
            .saturating_sub(y + gap_y + foot_room + aside_room)
            .max(STAGE_MIN_ROWS);
        let side = self.aside_width.cols();
        let between = Kiosk::pad_x(room_width);
        let beside = self.aside.is_some() && !stacked;
        let stage_w = if beside {
            w.saturating_sub(side + between).max(1)
        } else {
            w
        };
        out.stage = Rect::new(x0, y, stage_w, stage_h);
        if beside {
            out.aside = Some(Rect::new(x0 + stage_w + between, y, w - stage_w - between, stage_h));
        }
        y += stage_h + gap_y;
        if let Some(h) = aside_rows {
            out.aside = Some(Rect::new(x0, y, w, h));
            y += h + gap_y;
        }
        if let Some(h) = self.foot {
            out.foot = Some(Rect::new(x0, y, w, h));
            y += h + gap_y;
        }
        out.rows = (y - area.y).max(area.height);
        out
    }

    /// Where the pieces go in `area`, as [`Kiosk::render`] lays them out.
    pub fn layout(&self, area: Rect) -> KioskLayout {
        let first = self.layout_in(area, area.width, area.width);
        if first.rows <= area.height {
            return first;
        }
        self.layout_in(area, area.width, Scroll::content_area(area, first.rows).width)
    }

    /// What the status line says while action `k` has focus (an icon button's name).
    pub fn tip(&self, k: usize) -> Option<String> {
        self.actions.get(k).and_then(|b| b.tip()).map(|t| t.words)
    }

    /// PageUp, PageDown, Home and End, given where the focused stop did not take them: they
    /// scroll the aside while `focus` is in it beside the stage and the aside is taller than the
    /// stage, otherwise a frame taller than its room, and the aside beside the stage while the
    /// frame fits; never sideways. `focus` is the piece the focused stop stands in
    /// ([`KioskPiece::Aside`] for one the app drew in the aside), None for the head's actions or
    /// no focus. True where the key was one of them and something scrolled.
    pub fn handle(&self, state: &mut KioskState, key: KeyPress, focus: Option<KioskPiece>) -> bool {
        let beside = state.aside_beside();
        if beside && focus == Some(KioskPiece::Aside) && state.aside.key(key) {
            return true;
        }
        state.scroll.key(key) || (beside && !state.scroll.overflows() && state.aside.key(key))
    }

    /// The wheel scrolls the aside beside the stage where it is over it and the aside is taller,
    /// else a frame taller than its room; a press on an action is that action.
    pub fn pointer(&self, state: &mut KioskState, p: Pointer) -> KioskEvent {
        let inside = state.at(p.at);
        if p.kind == PointerKind::Press
            && let Some(at) = inside
            && let Some(k) = state.drawn.actions.iter().position(|r| r.contains(at))
        {
            return KioskEvent::Action(k);
        }
        if let Some(at) = inside
            && !state.drawn.stacked
            && state.aside.pointer(Pointer { at, ..p })
        {
            return KioskEvent::Scrolled;
        }
        if state.scroll.pointer(p) {
            KioskEvent::Scrolled
        } else {
            KioskEvent::None
        }
    }

    /// Draw the frame in `area`: its ground, its head and its counters, then each of the app's
    /// pieces through `draw`, which is given the piece, its cells and the buffer to draw them in
    /// (the frame's own content where it scrolls, as [`Scroll::render`] draws it).
    pub fn render(
        &self,
        area: Rect,
        buf: &mut Buffer,
        state: &mut KioskState,
        mut draw: impl FnMut(KioskPiece, Rect, &mut Buffer),
    ) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let ground = Style::new().bg(look.token("background")).fg(look.token("foreground"));
        buf.set_style(area, ground);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                buf[(x, y)].set_symbol(" ");
            }
        }
        let laid = self.layout(area);
        let rows = laid.rows;
        // Beside the stage, the aside is as tall as the stage and scrolls by itself.
        let beside = laid.aside.filter(|_| !laid.stacked);
        let aside_rows = match (&self.aside, beside) {
            (Some(rows), Some(r)) => {
                let all = rows(r.width);
                if all > r.height {
                    rows(Scroll::content_area(r, all).width)
                } else {
                    all
                }
            }
            _ => 0,
        };
        let held = self.held_foot(area, &laid);
        let KioskState { scroll, aside, .. } = state;
        scroll.render(look, buf, area, rows, |b, room| {
            if room.height > area.height {
                b.set_style(room, ground);
            }
            self.draw_head(b, &laid);
            self.draw_figures(b, &laid);
            if let Some(r) = laid.mark {
                draw(KioskPiece::Mark, r, b);
            }
            draw(KioskPiece::Stage, laid.stage, b);
            match (laid.aside, beside) {
                (Some(r), Some(_)) => aside.render(look, b, r, aside_rows, |b, room| draw(KioskPiece::Aside, room, b)),
                (Some(r), None) => draw(KioskPiece::Aside, r, b),
                _ => {}
            }
            if let Some(r) = laid.foot.filter(|_| held.is_none()) {
                draw(KioskPiece::Foot, r, b);
            }
        });
        // Taller than its room, the frame holds its foot at the room's bottom on its ground, over
        // what scrolls behind it.
        if let Some(h) = held {
            buf.set_style(h.band, ground);
            for y in h.band.y..h.band.bottom() {
                for x in h.band.x..h.band.right() {
                    buf[(x, y)].set_symbol(" ");
                }
            }
            draw(KioskPiece::Foot, h.screen, buf);
        }
        state.drawn = laid;
        state.held = held;
    }

    /// The foot held at the room's bottom where the frame is taller than its room: the rows from
    /// its top to the content's end (itself and the padding under it) at the room's last rows,
    /// with the blank row before it, a column narrower than the room beside the scroller.
    fn held_foot(&self, area: Rect, laid: &KioskLayout) -> Option<HeldFoot> {
        let foot = laid.foot?;
        if laid.rows <= area.height || foot.height == 0 {
            return None;
        }
        let room = Scroll::content_area(area, laid.rows);
        let below = laid.rows.saturating_sub(foot.y.saturating_sub(area.y));
        let y = area.bottom().saturating_sub(below).max(area.y);
        let screen = Rect::new(foot.x, y, foot.width, foot.height.min(area.bottom() - y));
        let top = y.saturating_sub(self.gap_y()).max(area.y);
        let band = Rect::new(room.x, top, room.width, area.bottom() - top);
        Some(HeldFoot { foot, screen, band })
    }

    fn draw_head(&self, buf: &mut Buffer, laid: &KioskLayout) {
        let look = self.look;
        let ink = look.token("foreground");
        let t = laid.title;
        if t.width > 0 {
            let words = text::truncate(&self.title, t.width as usize, look.glyphs().ellipsis);
            buf.set_stringn(
                t.x,
                t.y,
                &words,
                t.width as usize,
                TextRole::PageTitle.style(look).fg(ink),
            );
        }
        for (b, r) in self.actions.iter().zip(&laid.actions) {
            ratatui::widgets::Widget::render(b, *r, buf);
        }
        if let (Some(clock), Some(r)) = (&self.clock, laid.clock) {
            // text.statistic when wide; text.page at 500 stacked, the page role.
            let role = if laid.stacked {
                TextRole::Page
            } else {
                TextRole::Statistic
            };
            buf.set_string(r.x, r.y, clock, role.style(look).fg(ink));
        }
    }

    fn draw_figures(&self, buf: &mut Buffer, laid: &KioskLayout) {
        for (s, r) in self.figures.iter().zip(&laid.figures) {
            let s = s.clone().rows(r.height);
            ratatui::widgets::Widget::render(&s, *r, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stat::StatVariant;
    use crate::tokens::{Density, Scheme};

    fn look() -> Look {
        Look::new("tidevann", Scheme::Dark).unwrap()
    }

    fn tiles(look: &Look, n: usize) -> Vec<Stat<'_>> {
        (0..n)
            .map(|k| Stat::new(look, format!("Count {k}"), "12").variant(StatVariant::Tile))
            .collect()
    }

    #[test]
    fn stacks_below_md_measured_on_its_own_room() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann operations").aside(|_| 6).foot(1);
        let narrow = k.layout(Rect::new(0, 0, 89, 60));
        assert!(narrow.stacked);
        let aside = narrow.aside.unwrap();
        assert_eq!(aside.y, narrow.stage.bottom() + 1, "under the stage, a blank row apart");
        assert_eq!(aside.height, 6);
        assert_eq!(narrow.stage.x, 1, "padded a column");
        let wide = k.layout(Rect::new(0, 0, 90, 60));
        assert!(!wide.stacked);
        assert_eq!(wide.stage.x, 2, "padded two columns");
        let aside = wide.aside.unwrap();
        assert_eq!(aside.y, wide.stage.y);
        assert_eq!(aside.height, wide.stage.height);
        assert_eq!(aside.width, 38);
        assert_eq!(aside.x, wide.stage.right() + 2);
        assert_eq!(aside.right(), 88);
    }

    #[test]
    fn room_scale_is_the_terminals_font_and_draws_as_page() {
        let look = look();
        let k = || {
            Kiosk::new(&look, "Tidevann operations")
                .clock("14:30")
                .figures(tiles(&look, 3))
                .foot(1)
        };
        assert_eq!(k().scale_of(), KioskScale::Page);
        let room = k().scale(KioskScale::Room);
        assert_eq!(room.scale_of(), KioskScale::Room);
        let area = Rect::new(0, 0, 120, 30);
        let draw = |k: Kiosk| {
            let mut buf = Buffer::empty(area);
            k.render(area, &mut buf, &mut KioskState::default(), |_, _, _| {});
            buf
        };
        assert_eq!(draw(room), draw(k()), "the same cells: a cell's size is the terminal's");
    }

    #[test]
    fn aside_widths_in_columns() {
        assert_eq!(
            [AsideWidth::Sm.cols(), AsideWidth::Md.cols(), AsideWidth::Lg.cols()],
            [30, 38, 46]
        );
    }

    #[test]
    fn the_stage_takes_the_rows_left_and_the_foot_ends_the_frame() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").clock("14:30").foot(1);
        let l = k.layout(Rect::new(0, 0, 120, 30));
        assert_eq!(l.head.y, 1);
        assert_eq!(l.stage.y, 3);
        let foot = l.foot.unwrap();
        assert_eq!(foot.bottom(), 29, "a blank row of padding under it");
        assert_eq!(l.stage.bottom() + 1, foot.y);
        assert_eq!(l.rows, 30);
    }

    #[test]
    fn compact_drops_the_blank_rows() {
        let look = look().with_density(Density::Compact);
        let k = Kiosk::new(&look, "Tidevann").foot(1);
        let l = k.layout(Rect::new(0, 0, 120, 30));
        assert_eq!(l.head.y, 0);
        assert_eq!(l.stage.y, 1);
        assert_eq!(l.foot.unwrap().bottom(), 30);
    }

    #[test]
    fn the_stage_keeps_its_least_rows_and_the_frame_scrolls() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").figures(tiles(&look, 6)).foot(1);
        let l = k.layout(Rect::new(0, 0, 60, 20));
        assert_eq!(l.stage.height, STAGE_MIN_ROWS);
        assert!(l.rows > 20);
        // The scroller takes the last column: the content is a column narrower.
        assert_eq!(l.head.right(), 58);
    }

    #[test]
    fn counters_fill_each_row_to_its_ends() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").figures(tiles(&look, 6));
        // 78 columns inside: four at 17 with a column between.
        assert_eq!(k.figures_per_row(78), 4);
        assert_eq!(k.figures_per_row(16), 1);
        let l = k.layout(Rect::new(0, 0, 80, 80));
        let f = &l.figures;
        assert_eq!(f.len(), 6);
        assert_eq!(f[0].x, 1);
        assert_eq!(f[3].right(), 79);
        assert_eq!(f[4].y, f[0].bottom() + 1, "rows a blank row apart");
        assert_eq!(f[5].right(), 79, "the last row filled to its end too");
        assert!(f[4].width > f[0].width);
    }

    #[test]
    fn the_head_wraps_its_ends_onto_a_second_row() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann operations")
            .mark(2)
            .actions([Button::icon(&look, "x", "Leave the wall")])
            .clock("14:30:00");
        let l = k.layout(Rect::new(0, 0, 120, 30));
        assert_eq!(l.head.height, 1);
        assert_eq!(l.clock.unwrap().right(), 118);
        assert_eq!(l.actions[0].right() + 1, l.clock.unwrap().x);
        assert_eq!(l.title.x, 5);
        assert_eq!(l.title.right() + 1, l.actions[0].x);
        let l = k.layout(Rect::new(0, 0, 16, 30));
        assert_eq!(l.head.height, 2);
        assert_eq!(l.actions[0].y, l.head.y);
        assert_eq!(l.clock.unwrap().y, l.head.y + 1);
        assert_eq!(l.clock.unwrap().x, 1);
    }

    #[test]
    fn draws_its_head_and_hands_the_app_its_pieces() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann operations")
            .mark(1)
            .clock("14:30")
            .figures(tiles(&look, 3))
            .aside(|_| 3)
            .foot(1);
        let mut buf = Buffer::empty(Rect::new(0, 0, 100, 30));
        let mut state = KioskState::default();
        let mut got = Vec::new();
        k.render(buf.area, &mut buf, &mut state, |piece, r, b| {
            got.push(piece);
            b.set_string(r.x, r.y, "@", Style::new());
        });
        assert_eq!(
            got,
            [KioskPiece::Mark, KioskPiece::Stage, KioskPiece::Aside, KioskPiece::Foot]
        );
        let text = crate::snapshot::text(&buf);
        let first = text.lines().nth(1).unwrap();
        assert!(first.contains("@ Tidevann operations"));
        assert!(first.trim_end().ends_with("14:30"));
        assert!(text.contains("Count 2"));
    }

    #[test]
    fn a_tall_frame_scrolls_by_keys_and_a_press_finds_its_action() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann")
            .actions([Button::icon(&look, "x", "Leave the wall")])
            .figures(tiles(&look, 8))
            .aside(|_| 20)
            .foot(1);
        let mut buf = Buffer::empty(Rect::new(0, 0, 60, 20));
        let mut state = KioskState::default();
        k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
        assert!(state.scroll.overflows());
        let action = state.layout().actions[0];
        let press = Pointer::new(PointerKind::Press, Position::new(action.x + 1, action.y));
        assert_eq!(k.pointer(&mut state, press), KioskEvent::Action(0));
        assert!(k.handle(&mut state, KeyPress::new(crate::keys::Key::End), None));
        assert!(state.scroll.top > 0);
        assert_eq!(state.shown(action), None, "scrolled out of view");
    }

    #[test]
    fn an_aside_taller_than_the_stage_scrolls_by_itself() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").aside(|_| 40).foot(1);
        let mut buf = Buffer::empty(Rect::new(0, 0, 120, 30));
        let mut state = KioskState::default();
        k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
        assert!(!state.scroll.overflows());
        assert!(state.aside.overflows());
        let aside = state.layout().aside.unwrap();
        let wheel = Pointer::new(PointerKind::ScrollDown, Position::new(aside.x + 1, aside.y + 1));
        assert_eq!(k.pointer(&mut state, wheel), KioskEvent::Scrolled);
        assert_eq!(state.aside.top, 3);
        assert!(k.handle(&mut state, KeyPress::new(crate::keys::Key::End), None));
        assert_eq!(state.aside.top, 40 - aside.height);
    }

    fn key(k: crate::keys::Key) -> KeyPress {
        KeyPress::new(k)
    }

    /// A frame taller than its room with an aside beside the stage taller than the stage.
    fn both_scroll(look: &Look) -> Kiosk<'_> {
        Kiosk::new(look, "Tidevann")
            .figures(tiles(look, 12))
            .aside(|_| 40)
            .foot(1)
    }

    #[test]
    fn keys_scroll_the_aside_while_the_focus_is_in_it() {
        use crate::keys::Key;
        let look = look();
        let k = both_scroll(&look);
        let mut buf = Buffer::empty(Rect::new(0, 0, 120, 24));
        let mut state = KioskState::default();
        k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
        assert!(state.scroll.overflows() && state.aside.overflows());
        let page = state.aside.view().height - 1;

        // Focus in the aside: the aside, not the frame.
        assert!(k.handle(&mut state, key(Key::PageDown), Some(KioskPiece::Aside)));
        assert_eq!((state.aside.top, state.scroll.top), (page, 0));
        assert!(k.handle(&mut state, key(Key::End), Some(KioskPiece::Aside)));
        assert_eq!(state.aside.top, 40 - state.aside.view().height);
        assert_eq!(state.scroll.top, 0);
        assert!(k.handle(&mut state, key(Key::Home), Some(KioskPiece::Aside)));
        assert_eq!((state.aside.top, state.scroll.top), (0, 0));

        // Focus elsewhere, or none: the frame.
        for focus in [None, Some(KioskPiece::Stage), Some(KioskPiece::Foot)] {
            state.scroll.top = 0;
            assert!(k.handle(&mut state, key(Key::PageDown), focus));
            assert!(state.scroll.top > 0);
            assert_eq!(state.aside.top, 0);
        }

        // Not a scrolling key, or Ctrl held: nothing.
        assert!(!k.handle(&mut state, key(Key::Down), Some(KioskPiece::Aside)));
        assert!(!k.handle(&mut state, KeyPress::ctrl(Key::PageDown), Some(KioskPiece::Aside)));
    }

    #[test]
    fn an_aside_that_fits_leaves_the_keys_to_the_frame() {
        use crate::keys::Key;
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").figures(tiles(&look, 12)).aside(|_| 2);
        let mut buf = Buffer::empty(Rect::new(0, 0, 120, 24));
        let mut state = KioskState::default();
        k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
        assert!(state.scroll.overflows() && !state.aside.overflows());
        assert!(k.handle(&mut state, key(Key::End), Some(KioskPiece::Aside)));
        assert!(state.scroll.top > 0);
    }

    #[test]
    fn stacked_the_keys_scroll_the_frame_and_never_a_stale_aside() {
        use crate::keys::Key;
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").aside(|_| 40).foot(1);
        let mut state = KioskState::default();
        // Wide first, where the aside scrolls by itself; then narrow, where it stacks.
        let mut buf = Buffer::empty(Rect::new(0, 0, 120, 30));
        k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
        assert!(state.aside.overflows());
        let mut buf = Buffer::empty(Rect::new(0, 0, 60, 30));
        k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
        assert!(state.layout().stacked);
        assert!(k.handle(&mut state, key(Key::End), Some(KioskPiece::Aside)));
        assert!(state.scroll.top > 0, "the stacked aside is the frame's to scroll");
        assert_eq!(state.aside.top, 0);
        // A narrow frame that fits: nothing scrolls.
        let k = Kiosk::new(&look, "Tidevann").aside(|_| 2);
        let mut buf = Buffer::empty(Rect::new(0, 0, 60, 40));
        let mut state = KioskState::default();
        k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
        assert!(!k.handle(&mut state, key(Key::End), Some(KioskPiece::Aside)));
    }

    #[test]
    fn a_stop_in_the_aside_shows_where_both_scrolls_put_it() {
        use crate::keys::Key;
        let look = look();
        let k = both_scroll(&look);
        let mut buf = Buffer::empty(Rect::new(0, 0, 120, 24));
        let mut state = KioskState::default();
        k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
        let aside = state.layout().aside.unwrap();
        let first = Rect::new(aside.x, aside.y, 10, 2);
        let deep = Rect::new(aside.x, aside.y + 30, 10, 2);
        assert_eq!(state.shown_in_aside(first), state.shown(first));
        assert_eq!(state.shown_in_aside(deep), None, "below the aside's view");
        state.reveal_in_aside(deep);
        let shown = state.shown_in_aside(deep).expect("revealed");
        assert_eq!(shown.height, 2);
        assert!(state.aside.top > 0);
        assert!(k.handle(&mut state, key(Key::Home), Some(KioskPiece::Aside)));
        assert_eq!(state.shown_in_aside(deep), None);
    }

    #[test]
    fn the_clock_wraps_first_then_the_actions_with_it() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann operations")
            .mark(2)
            .actions([Button::icon(&look, "x", "Leave the wall")])
            .clock("14:30:00");
        let a = Button::icon(&look, "x", "Leave the wall").width();
        // Padded a column a side below md: the mark, a column, then the actions just fit.
        let w = 1 + 2 + 1 + 1 + a + 1 + 8 + 1 - 1;
        let l = k.layout(Rect::new(0, 0, w, 30));
        assert_eq!(l.head.height, 2);
        assert_eq!(l.actions[0].y, l.head.y, "the actions stay on the first row");
        assert_eq!(l.actions[0].right(), w - 1);
        let clock = l.clock.unwrap();
        assert_eq!((clock.x, clock.y), (1, l.head.y + 1), "the clock alone on the second");
        // Narrower still: the actions go too, from the row's start, the clock a column after.
        let l = k.layout(Rect::new(0, 0, 1 + 2 + 1 + a, 30));
        assert_eq!(l.head.height, 2);
        assert_eq!((l.actions[0].x, l.actions[0].y), (1, l.head.y + 1));
        assert_eq!(l.clock.unwrap().x, l.actions[0].right() + 1);
        assert_eq!(l.clock.unwrap().y, l.head.y + 1);
    }

    #[test]
    fn the_clock_is_the_statistic_role_wide_and_the_page_role_stacked() {
        use ratatui::style::Modifier;
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").clock("14:30");
        for (w, bold) in [(100, true), (60, false)] {
            let mut buf = Buffer::empty(Rect::new(0, 0, w, 30));
            let mut state = KioskState::default();
            k.render(buf.area, &mut buf, &mut state, |_, _, _| {});
            let c = state.layout().clock.unwrap();
            let cell = &buf[(c.x, c.y)];
            assert_eq!(cell.symbol(), "1");
            assert_eq!(cell.modifier.contains(Modifier::BOLD), bold, "{w} columns");
        }
        assert_eq!(TextRole::Page.name(), "page");
        assert!(!TextRole::Page.style(&look).add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn the_foot_is_held_at_the_rooms_bottom_while_the_frame_scrolls_behind_it() {
        let look = look();
        // Stacked with an aside under the stage: taller than a 20-row room.
        let k = Kiosk::new(&look, "Tidevann").aside(|_| 12).foot(1);
        let area = Rect::new(0, 0, 60, 20);
        let mut buf = Buffer::empty(area);
        let mut state = KioskState::default();
        let mut feet = Vec::new();
        k.render(area, &mut buf, &mut state, |piece, r, b| {
            if piece == KioskPiece::Foot {
                feet.push(r);
                b.set_string(r.x, r.y, "ticker", Style::new());
            }
        });
        let laid = state.layout().clone();
        assert!(laid.rows > area.height, "the frame scrolls");
        assert_eq!(feet.len(), 1, "the foot drawn once, held");
        let held = feet[0];
        assert_eq!(held.bottom(), 19, "a blank row of padding under it");
        assert_eq!(held.width, laid.foot.unwrap().width, "a column narrower than the room");
        assert_eq!(state.foot(), Some(held));
        // The blank row before it is the frame's ground over what scrolls behind.
        assert!((0..59).all(|x| buf[(x, 17)].symbol() == " "), "the gap over the stage");
        assert_eq!(buf[(1, 18)].symbol(), "t");
        // A press on it falls in the foot's content cells; one on the blank rows in nothing.
        let foot = laid.foot.unwrap();
        assert_eq!(state.at(Position::new(3, 18)), Some(Position::new(3, foot.y)));
        assert_eq!(state.at(Position::new(3, 17)), None);
        assert_eq!(state.at(Position::new(3, 19)), None);
        // Content under the band is not shown; the foot's own cells are, where it is held.
        assert_eq!(state.shown(foot), Some(held));
        assert_eq!(
            state.shown(laid.stage).map(|r| r.bottom()),
            Some(laid.stage.bottom().min(17))
        );
        // Scrolled to the end, the foot stands where the frame put it: the same cells.
        state.scroll.top = u16::MAX;
        let mut end = Vec::new();
        k.render(area, &mut buf, &mut state, |piece, r, _| {
            if piece == KioskPiece::Foot {
                end.push(r);
            }
        });
        assert_eq!(end, vec![held]);
    }

    #[test]
    fn a_frame_that_fits_draws_its_foot_where_it_stands() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").foot(1);
        let area = Rect::new(0, 0, 120, 30);
        let mut buf = Buffer::empty(area);
        let mut state = KioskState::default();
        let mut feet = Vec::new();
        k.render(area, &mut buf, &mut state, |piece, r, _| {
            if piece == KioskPiece::Foot {
                feet.push(r);
            }
        });
        assert_eq!(feet, vec![state.layout().foot.unwrap()]);
        assert_eq!(state.foot(), state.layout().foot);
    }

    #[test]
    fn a_stop_revealed_comes_into_view_clear_of_the_held_foot() {
        let look = look();
        let k = Kiosk::new(&look, "Tidevann").aside(|_| 12).foot(1);
        let area = Rect::new(0, 0, 60, 20);
        let mut buf = Buffer::empty(area);
        let mut state = KioskState::default();
        k.render(area, &mut buf, &mut state, |_, _, _| {});
        let aside = state.layout().aside.unwrap();
        let last = Rect::new(aside.x, aside.bottom() - 1, aside.width, 1);
        state.reveal_in_aside(last);
        k.render(area, &mut buf, &mut state, |_, _, _| {});
        let shown = state.shown(last).expect("in view");
        assert!(shown.bottom() < state.foot().unwrap().y, "{shown:?} over the band");
    }
}
