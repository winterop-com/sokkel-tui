//! ViewportOverlay, from sokkel-design `parts/viewport-overlay`.
//!
//! Pieces pinned to a corner or the middle of an edge of the box they stand in (a scene canvas's
//! scene, or any box): a tool bar, the axis gizmo, a view bar. Bare, or as one floating bar on the
//! popover's ground. It takes no focus and draws no piece itself: it says where each piece goes
//! ([`ViewportOverlay::layout`]) and draws the bar under them.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c54):
//!
//! - **The inset.** A column from the box's start and end edges (8 px), and no row from its top
//!   and foot (8 px is under 12): a corner's overlay stands in the box's first or last row. Never
//!   more than the box less those columns.
//! - **The bar.** A box in the box glyphs (`radius-control` is above 0: rounded corners) in the
//!   bar's `edge` (`border`), its inside on the bar's flat ground (`popover`, the 95 percent has no
//!   cell form), a column of padding at each side inside it, which holds a piece's focus ring
//!   (2 px is less than a column, but the ring has an offset), and no padding row; pieces with no
//!   row between them down the bar and a column apart across it (2 px). The surface shadow has no
//!   cell form.
//! - **Bare.** The pieces on whatever is under them, a column apart across (6 px), no row apart
//!   down.
//! - **The way they run.** Down in a corner and on a side edge, across on the top and the foot, as
//!   the spec's; across they wrap onto further rows where the room is narrower. They line up with
//!   the edge they stand at: at the start on the left, at the end on the right, centered
//!   otherwise.
//! - **The label.** A bar's label names the toolbar: a terminal has no screen reader's role to
//!   give it, so it is the app's to say with a piece's tip.

use crate::transform_tools::Orientation;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use sokkel_tui::look::{Look, Rgba};

/// The corner or the edge's middle an overlay is pinned to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Placement {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Placement {
    pub const ALL: [Placement; 8] = [
        Placement::TopLeft,
        Placement::Top,
        Placement::TopRight,
        Placement::Right,
        Placement::BottomRight,
        Placement::Bottom,
        Placement::BottomLeft,
        Placement::Left,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Placement::TopLeft => "top-left",
            Placement::Top => "top",
            Placement::TopRight => "top-right",
            Placement::Right => "right",
            Placement::BottomRight => "bottom-right",
            Placement::Bottom => "bottom",
            Placement::BottomLeft => "bottom-left",
            Placement::Left => "left",
        }
    }

    /// Across: -1 at the start, 0 in the middle, 1 at the end.
    fn across(self) -> i8 {
        match self {
            Placement::TopLeft | Placement::Left | Placement::BottomLeft => -1,
            Placement::Top | Placement::Bottom => 0,
            _ => 1,
        }
    }

    /// Down: -1 at the top, 0 in the middle, 1 at the foot.
    fn down(self) -> i8 {
        match self {
            Placement::TopLeft | Placement::Top | Placement::TopRight => -1,
            Placement::Left | Placement::Right => 0,
            _ => 1,
        }
    }
}

/// Where an overlay's pieces landed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayLayout {
    /// The overlay's box: the bar with its edge, or the pieces' bounds bare.
    pub frame: Rect,
    /// Each piece's room, in the order given.
    pub pieces: Vec<Rect>,
}

/// A viewport overlay. Build it with where it is pinned; [`ViewportOverlay::layout`] places pieces
/// of given sizes in a box, and rendering the layout draws the bar under them.
#[derive(Debug, Clone)]
pub struct ViewportOverlay<'a> {
    look: &'a Look,
    placement: Placement,
    bar: bool,
    orientation: Option<Orientation>,
    label: String,
}

impl<'a> ViewportOverlay<'a> {
    pub fn new(look: &'a Look) -> ViewportOverlay<'a> {
        ViewportOverlay {
            look,
            placement: Placement::TopLeft,
            bar: false,
            orientation: None,
            label: String::new(),
        }
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// Draws a floating bar round its pieces.
    pub fn bar(mut self, on: bool) -> Self {
        self.bar = on;
        self
    }

    /// The way its pieces run; down in a corner and on a side edge, across on the top and the foot
    /// by default.
    pub fn orientation(mut self, o: Orientation) -> Self {
        self.orientation = Some(o);
        self
    }

    /// What the bar is called (a toolbar).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = words.into();
        self
    }

    pub fn get_label(&self) -> &str {
        &self.label
    }

    /// The way its pieces run.
    pub fn runs(&self) -> Orientation {
        self.orientation.unwrap_or(match self.placement {
            Placement::Top | Placement::Bottom => Orientation::Horizontal,
            _ => Orientation::Vertical,
        })
    }

    /// The side facing into the viewport: where a piece's own popup would open.
    pub fn inward(&self) -> Placement {
        match self.placement {
            Placement::TopLeft | Placement::Top | Placement::TopRight => Placement::Bottom,
            Placement::BottomLeft | Placement::Bottom | Placement::BottomRight => Placement::Top,
            Placement::Left => Placement::Right,
            Placement::Right => Placement::Left,
        }
    }

    /// The gap between pieces in cells: across, then down.
    fn gaps(&self) -> (u16, u16) {
        (1, 0)
    }

    /// Pieces `sizes` (columns, rows) wide and tall placed in `area`, the bar's frame round them.
    pub fn layout(&self, area: Rect, sizes: &[(u16, u16)]) -> OverlayLayout {
        // The room: a column in from each side, the bar's edges and padding inside that.
        let (pad_x, pad_y) = if self.bar { (2, 1) } else { (0, 0) };
        let room = Rect::new(
            area.x + 1,
            area.y,
            area.width.saturating_sub(2 + 2 * pad_x),
            area.height.saturating_sub(2 * pad_y),
        );
        let (gx, gy) = self.gaps();
        // Lines of pieces: across, wrapping at the room's width; down, wrapping at its height.
        let mut lines: Vec<Vec<usize>> = vec![Vec::new()];
        let mut used = 0u16;
        for (k, &(w, h)) in sizes.iter().enumerate() {
            let (len, limit) = match self.runs() {
                Orientation::Horizontal => (w, room.width),
                Orientation::Vertical => (h, room.height),
            };
            let gap = match self.runs() {
                Orientation::Horizontal => gx,
                Orientation::Vertical => gy,
            };
            let cur = lines.last_mut().expect("a line");
            if !cur.is_empty() && used + gap + len > limit {
                lines.push(vec![k]);
                used = len;
            } else {
                used += if cur.is_empty() { len } else { gap + len };
                cur.push(k);
            }
        }
        // Each line's length along and its thickness across.
        let along = |line: &[usize]| -> u16 {
            let n = line.len() as u16;
            match self.runs() {
                Orientation::Horizontal => line.iter().map(|&k| sizes[k].0).sum::<u16>() + gx * n.saturating_sub(1),
                Orientation::Vertical => line.iter().map(|&k| sizes[k].1).sum::<u16>() + gy * n.saturating_sub(1),
            }
        };
        let thick = |line: &[usize]| -> u16 {
            line.iter()
                .map(|&k| match self.runs() {
                    Orientation::Horizontal => sizes[k].1,
                    Orientation::Vertical => sizes[k].0,
                })
                .max()
                .unwrap_or(0)
        };
        let lengths: Vec<u16> = lines.iter().map(|l| along(l)).collect();
        let thicks: Vec<u16> = lines.iter().map(|l| thick(l)).collect();
        let longest = lengths.iter().copied().max().unwrap_or(0);
        let between = match self.runs() {
            Orientation::Horizontal => gy,
            Orientation::Vertical => gx,
        };
        let total = thicks.iter().sum::<u16>() + between * (lines.len() as u16).saturating_sub(1);
        let (w, h) = match self.runs() {
            Orientation::Horizontal => (longest, total),
            Orientation::Vertical => (total, longest),
        };
        let (w, h) = (w.min(room.width), h.min(room.height));
        let place = |start: u16, room_len: u16, len: u16, at: i8| -> u16 {
            match at {
                -1 => start,
                0 => start + room_len.saturating_sub(len) / 2,
                _ => start + room_len.saturating_sub(len),
            }
        };
        let inner = Rect::new(
            place(room.x + pad_x, room.width, w, self.placement.across()),
            place(room.y + pad_y, room.height, h, self.placement.down()),
            w,
            h,
        );
        // Each piece: lines one after another, the pieces in a line lined up with the edge.
        let mut pieces = vec![Rect::default(); sizes.len()];
        let mut at_line = 0u16;
        for (li, line) in lines.iter().enumerate() {
            let mut at = 0u16;
            for &k in line {
                let (pw, ph) = sizes[k];
                let r = match self.runs() {
                    Orientation::Horizontal => {
                        let x0 = place(inner.x, inner.width, lengths[li], self.placement.across());
                        Rect::new(x0 + at, inner.y + at_line, pw, ph)
                    }
                    Orientation::Vertical => {
                        let x = place(inner.x + at_line, thicks[li], pw, self.placement.across());
                        Rect::new(x, inner.y + at, pw, ph)
                    }
                };
                pieces[k] = r.intersection(inner);
                at += match self.runs() {
                    Orientation::Horizontal => pw + gx,
                    Orientation::Vertical => ph + gy,
                };
            }
            at_line += thicks[li] + between;
        }
        let frame = if self.bar {
            Rect::new(
                inner.x.saturating_sub(pad_x),
                inner.y.saturating_sub(pad_y),
                inner.width + 2 * pad_x,
                inner.height + 2 * pad_y,
            )
        } else {
            inner
        };
        OverlayLayout { frame, pieces }
    }

    /// Draw the bar under the pieces of a layout (nothing bare); then draw the pieces in their
    /// rooms.
    pub fn render(&self, layout: &OverlayLayout, buf: &mut Buffer) {
        if !self.bar {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let r = layout.frame.intersection(buf.area);
        if r.width < 2 || r.height < 2 {
            return;
        }
        let key = "viewport-overlay.base.rest.bar";
        let ground = look.paint(key, "ground").unwrap_or_else(|| look.color("popover"));
        let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border"));
        let ink = look
            .paint(key, "ink")
            .unwrap_or_else(|| look.color("popover-foreground"));
        for y in r.top() + 1..r.bottom() - 1 {
            for x in r.left() + 1..r.right() - 1 {
                buf[(x, y)].reset();
                buf[(x, y)].set_style(Style::new().bg(t(ground)).fg(t(ink)));
            }
        }
        let b = look.box_glyphs("radius-control");
        let es = Style::new().fg(t(edge));
        let (x0, x1, y0, y1) = (r.x, r.right() - 1, r.y, r.bottom() - 1);
        for x in x0..=x1 {
            let (top, foot) = if x == x0 {
                (b.top_start, b.bottom_start)
            } else if x == x1 {
                (b.top_end, b.bottom_end)
            } else {
                (b.across, b.across)
            };
            buf[(x, y0)].set_symbol(top).set_style(es);
            buf[(x, y1)].set_symbol(foot).set_style(es);
        }
        for y in y0 + 1..y1 {
            buf[(x0, y)].set_symbol(b.down).set_style(es);
            buf[(x1, y)].set_symbol(b.down).set_style(es);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sokkel_tui::Scheme;

    #[test]
    fn a_corner_bar_runs_down_a_column_in() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let o = ViewportOverlay::new(&look).bar(true);
        let l = o.layout(Rect::new(10, 5, 60, 20), &[(3, 5)]);
        // The bar's edge a column in, its padding a column, the piece inside.
        assert_eq!(l.frame, Rect::new(11, 5, 7, 7));
        assert_eq!(l.pieces[0], Rect::new(13, 6, 3, 5));
    }

    #[test]
    fn the_foot_runs_across_centered_and_wraps() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let o = ViewportOverlay::new(&look).placement(Placement::Bottom);
        assert_eq!(o.runs(), Orientation::Horizontal);
        let l = o.layout(Rect::new(0, 0, 40, 10), &[(10, 1), (10, 1)]);
        assert_eq!(l.frame, Rect::new(9, 9, 21, 1));
        assert_eq!(l.pieces[1].x, 20);
        // Narrower than both: the second wraps under the first.
        let l = o.layout(Rect::new(0, 0, 16, 10), &[(10, 1), (10, 1)]);
        assert_eq!(l.frame.height, 2);
        assert_eq!(l.pieces[1].y, l.pieces[0].y + 1);
    }

    #[test]
    fn the_right_edge_lines_up_at_its_end() {
        let look = Look::new("tidevann", Scheme::Dark).unwrap();
        let o = ViewportOverlay::new(&look).placement(Placement::Right);
        let l = o.layout(Rect::new(0, 0, 40, 11), &[(9, 6), (5, 1)]);
        assert_eq!(l.pieces[0].right(), 39);
        assert_eq!(l.pieces[1].right(), 39);
        assert_eq!(l.frame.y, 2);
        assert_eq!(o.inward(), Placement::Left);
    }
}
