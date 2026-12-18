//! The zoom of linked panels and the candlestick in cells (parts/chart's cells note, proposal
//! c101): a slider of two thumbs in a row under the last panel's categories. The whole axis is a
//! `rule` in the axis' ink, the window in view `rule-heavy` in `primary`, each of its ends a
//! `status-dot` in `ring`, as parts/slider-field's thumb. Each end is a Tab stop after the
//! legend's entries (the app moves the focus, [`ChartPanel::zoom_focus`]), focus drawing
//! `focus-ring-start` and `focus-ring-end` in `ring` either side of it (reverse video without
//! color). The arrows move the end with focus a category, PageUp and PageDown the whole window its
//! own width, Home and End the end to the axis's first or last category ([`ChartPanel::zoom_key`]);
//! where the terminal reports the pointer, a drag on an end moves it, a drag on the window or
//! across a panel moves it whole, and Ctrl with the wheel widens or narrows it about the pointer
//! ([`ChartPanel::zoom_pointer`]). The status line says the window ([`ChartPanel::say_window`],
//! `Mon to Fri`). The window stays the app's: each answer is a new one to give back.

use super::{ChartPanel, ChartZoom, Geo, Inks};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};

/// One end of the zoom's window: a thumb of its slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomEnd {
    /// The window's first category.
    Start,
    /// The window's last category.
    End,
}

/// What a press on the zoom took hold of, kept by the app from the press to the release and
/// handed to each drag ([`ChartPanel::zoom_pointer`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomGrab {
    /// A thumb: the drag moves that end.
    End(ZoomEnd),
    /// The window, on the slider or across a panel: the drag moves it whole, the category taken
    /// staying under the pointer.
    Window {
        /// The category taken, by place on the whole axis.
        at: usize,
        /// Taken on a panel rather than on the slider: the panels show the window alone, so the
        /// category under the pointer is counted in it.
        panel: bool,
    },
}

/// The slider on the chart narrowed to its window: the window's ends on the whole axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Slider {
    pub a: usize,
    pub b: usize,
    pub n: usize,
}

/// The window moved to start at `a` with its width kept, inside `n` categories.
fn shifted(a: i64, width: usize, n: usize) -> (usize, usize) {
    let a = a.clamp(0, n.saturating_sub(width) as i64) as usize;
    (a, a + width - 1)
}

impl ChartPanel<'_> {
    /// Keyboard focus on one of the zoom slider's thumbs: its focus ring is drawn. The thumbs are
    /// Tab stops after the legend's entries; the app moves the focus to them.
    pub fn zoom_focus(mut self, end: Option<ZoomEnd>) -> Self {
        self.zoom_focus = end;
        self
    }

    /// The window as the status line says it while a thumb has focus and after a move until the
    /// next key: its first and last category joined by `words.to` (`Mon to Fri`), one alone where
    /// the window is one. `None` without a zoom.
    pub fn say_window(&self) -> Option<String> {
        let (a, b) = self.span()?;
        if a == b {
            return Some(self.x[a].clone());
        }
        Some(format!("{} {} {}", self.x[a], self.words.to, self.x[b]))
    }

    /// The row the slider stands in and its thumbs' cells, in a panel drawn at `area`.
    pub fn zoom_slider(&self, area: Rect) -> Option<(Rect, Position, Position)> {
        let w = self.windowed()?;
        let g = w.geo(area)?;
        w.thumbs(g)
    }

    /// The slider's row, and where its thumbs stand, on the chart narrowed to its window.
    fn thumbs(&self, g: Geo) -> Option<(Rect, Position, Position)> {
        let s = self.slider?;
        let p = g.plot;
        let y = p.bottom() + 2;
        if p.width < 2 || y >= g.body.bottom() {
            return None;
        }
        let col = |i: usize| p.x + (((i as f64 + 0.5) * p.width as f64 / s.n as f64).floor() as u16).min(p.width - 1);
        let (xa, mut xb) = (col(s.a), col(s.b));
        if xb <= xa {
            xb = (xa + 1).min(p.right() - 1);
        }
        let xa = if xb <= xa { xa - 1 } else { xa };
        Some((
            Rect::new(p.x, y, p.width, 1),
            Position::new(xa, y),
            Position::new(xb, y),
        ))
    }

    /// The row below the plot the categories' band ends at: the slider's, else the legend's.
    pub(super) fn below_plot(&self, g: Geo) -> u16 {
        match self.thumbs(g) {
            Some((row, _, _)) => row.y,
            None => g.legend.y,
        }
    }

    /// The category of the whole axis at column `x` of the slider's row.
    fn slider_category(&self, row: Rect, x: u16) -> usize {
        let n = self.slider.map_or(1, |s| s.n);
        let f = (x.saturating_sub(row.x) as f64 + 0.5) / row.width.max(1) as f64;
        ((f * n as f64).floor() as usize).min(n - 1)
    }

    /// Draws the slider under the last panel's categories where the chart has a zoom.
    pub(super) fn draw_zoom(&self, buf: &mut Buffer, look: &Look, inks: &Inks, g: Geo) {
        let Some((row, ta, tb)) = self.thumbs(g) else { return };
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        for x in row.x..row.right() {
            let (glyph, ink) = if x >= ta.x && x <= tb.x {
                (glyphs.heavy_rule, look.color("primary"))
            } else {
                (glyphs.rule, inks.border)
            };
            buf[(x, row.y)].set_symbol(glyph).set_style(Style::new().fg(t(ink)));
        }
        let ring = look.color("ring");
        let bare = look.depth() == Depth::None;
        for (end, at, other) in [(ZoomEnd::Start, ta, tb), (ZoomEnd::End, tb, ta)] {
            let focused = self.zoom_focus == Some(end);
            let mut st = Style::new().fg(t(ring));
            if focused && bare {
                st = st.add_modifier(Modifier::REVERSED);
            }
            buf[(at.x, at.y)].set_symbol(glyphs.status_dot).set_style(st);
            if focused && !bare {
                for (x, glyph) in [
                    (at.x.checked_sub(1), glyphs.ring_start),
                    (Some(at.x + 1), glyphs.ring_end),
                ] {
                    let Some(x) = x.filter(|&x| x != other.x && x >= g.body.x && x < g.body.right()) else {
                        continue;
                    };
                    buf[(x, at.y)].set_symbol(glyph).set_fg(t(ring));
                }
            }
        }
    }

    /// A key on the thumb `end`: the window it moves to, as the app gives it back, or `None` for a
    /// key the slider does not take. The arrows move the end a category (Left and Down earlier,
    /// Right and Up later), never past the other end; PageUp and PageDown move the whole window
    /// its own width earlier or later, to the axis's ends at most; Home and End take the end to the
    /// first or the last category, as far as the other end.
    pub fn zoom_key(&self, end: ZoomEnd, key: KeyPress) -> Option<ChartZoom> {
        let (a, b) = self.span()?;
        if key.alt || key.ctrl {
            return None;
        }
        let n = self.x.len();
        let width = b - a + 1;
        let (a, b) = match (key.key, end) {
            (Key::Left | Key::Down, ZoomEnd::Start) => (a.saturating_sub(1), b),
            (Key::Right | Key::Up, ZoomEnd::Start) => ((a + 1).min(b), b),
            (Key::Left | Key::Down, ZoomEnd::End) => (a, b.saturating_sub(1).max(a)),
            (Key::Right | Key::Up, ZoomEnd::End) => (a, (b + 1).min(n - 1)),
            (Key::PageUp, _) => shifted(a as i64 - width as i64, width, n),
            (Key::PageDown, _) => shifted(a as i64 + width as i64, width, n),
            (Key::Home, ZoomEnd::Start) => (0, b),
            (Key::Home, ZoomEnd::End) => (a, a),
            (Key::End, ZoomEnd::Start) => (b, b),
            (Key::End, ZoomEnd::End) => (a, n - 1),
            _ => return None,
        };
        Some(ChartZoom::Window(a, b))
    }

    /// The pointer on a panel drawn at `area`, where the terminal reports it: a press on a thumb
    /// or on the window between them (or across a panel) takes hold of it in `grab`, a drag moves
    /// what was taken, the release lets go; Ctrl with the wheel over the panels or the slider
    /// widens or narrows the window about the category under the pointer. The window it moves to,
    /// as the app gives it back, or `None` where the zoom does not answer.
    pub fn zoom_pointer(&self, area: Rect, p: Pointer, grab: &mut Option<ZoomGrab>) -> Option<ChartZoom> {
        let (a, b) = self.span()?;
        let w = self.windowed()?;
        let g = w.geo(area)?;
        let (row, ta, tb) = w.thumbs(g)?;
        let n = self.x.len();
        let width = b - a + 1;
        let plot = Rect {
            height: row.y.saturating_sub(g.plot.y),
            ..g.plot
        };
        // The category of the whole axis under a column of the panels, which show the window.
        let in_panel = |x: u16| a + w.category_at(area, Position::new(x, g.plot.y)).unwrap_or(0);
        match p.kind {
            PointerKind::Press => {
                *grab = if p.at == ta {
                    Some(ZoomGrab::End(ZoomEnd::Start))
                } else if p.at == tb {
                    Some(ZoomGrab::End(ZoomEnd::End))
                } else if row.contains(p.at) && p.at.x > ta.x && p.at.x < tb.x {
                    Some(ZoomGrab::Window {
                        at: self.slider_category(row, p.at.x),
                        panel: false,
                    })
                } else if plot.contains(p.at) {
                    Some(ZoomGrab::Window {
                        at: in_panel(p.at.x),
                        panel: true,
                    })
                } else {
                    None
                };
                grab.map(|_| ChartZoom::Window(a, b))
            }
            PointerKind::Drag => {
                let to = match (*grab)? {
                    ZoomGrab::End(end) => {
                        let i = w.slider_category(row, p.at.x.clamp(row.x, row.right() - 1));
                        match end {
                            ZoomEnd::Start => (i.min(b), b),
                            ZoomEnd::End => (a, i.max(a)),
                        }
                    }
                    ZoomGrab::Window { at, panel: false } => {
                        let i = w.slider_category(row, p.at.x.clamp(row.x, row.right() - 1));
                        let to = shifted(a as i64 + i as i64 - at as i64, width, n);
                        *grab = Some(ZoomGrab::Window {
                            at: at + to.0 - a,
                            panel: false,
                        });
                        to
                    }
                    ZoomGrab::Window { at, panel: true } => {
                        // The category taken stays under the pointer: the window moves the other way.
                        let x = p.at.x.clamp(g.plot.x, g.plot.right() - 1);
                        let under = in_panel(x);
                        shifted(a as i64 + at as i64 - under as i64, width, n)
                    }
                };
                Some(ChartZoom::Window(to.0, to.1))
            }
            PointerKind::Release => grab.take().map(|_| ChartZoom::Window(a, b)),
            PointerKind::ScrollUp | PointerKind::ScrollDown if p.ctrl => {
                let at = if plot.contains(p.at) {
                    in_panel(p.at.x)
                } else if row.contains(p.at) {
                    w.slider_category(row, p.at.x)
                } else {
                    return None;
                };
                // The wheel up narrows by a fifth, down widens by a quarter, a category at least,
                // the category under the pointer keeping its place in the window.
                let new = if p.kind == PointerKind::ScrollUp {
                    width.saturating_sub((width / 5).max(1)).max(1)
                } else {
                    (width + (width / 4).max(1)).min(n)
                };
                let share = (at - a) as f64 / width as f64;
                let start = at as i64 - (share * new as f64).round() as i64;
                let to = shifted(start, new, n);
                Some(ChartZoom::Window(to.0, to.1))
            }
            _ => None,
        }
    }
}
