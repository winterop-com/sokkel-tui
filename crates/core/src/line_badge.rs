//! LineBadge, from sokkel-design `parts/line-badge` (preview).
//!
//! A transit line's code in its color: a small solid block, as a departure board, a timetable or a
//! notice names a line. In a theme's hue ([`ChipHue`], as a chip's) the code is drawn in the page's
//! own ground on the color, which stands out in either scheme; without one the block is the
//! foreground. A line's own color ([`LineBadge::color`], the app's, such as its operator's) fills it
//! instead, the same in either scheme, its code in `on-fill` or the ink the app gives.
//!
//! In cells (its `cells` note, contract 0.38.5) a badge is one row at every size, a pad column at
//! each end, the code centered in the badge role (semibold at every size), at least its size's
//! least width (`minWidth` 28, 36 and 56 px: 3, 4 and 7 columns), so codes of a few characters line
//! up in a column; a board or a notice sets every badge in a column as wide as the widest.
//! `radius-mini` draws no corner in a one-row block. The ground is the paint's own (it is opaque);
//! a line's own color is the app's, drawn as given, and in sixteen colors as
//! `colorDepth.ansi16.appColor` says: it has no index, so its ground is reverse video on the
//! terminal's own colors and an ink the app gives is the default. So is the foreground of a badge
//! without a hue, which has no index either. Without color typed brackets mark the ends. The name
//! is said in the status line while the pointer is over it ([`LineBadge::tip`]).

use crate::chip::{ChipHue, ends, put};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;

/// Small in a dense list, medium in a page, large on a board read across a hall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl LineSize {
    /// The least width in columns: the size's `minWidth` (28, 36 and 56 px), as its `cells`
    /// sizes say (3, 4 and 7 columns).
    pub fn min_width(self) -> u16 {
        match self {
            LineSize::Sm => 3,
            LineSize::Md => 4,
            LineSize::Lg => 7,
        }
    }
}

/// A line as the transit parts name it: its code, its hue and where it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitLine {
    pub code: String,
    pub hue: Option<ChipHue>,
    pub name: Option<String>,
}

impl TransitLine {
    pub fn new(code: impl Into<String>) -> TransitLine {
        TransitLine {
            code: code.into(),
            hue: None,
            name: None,
        }
    }

    pub fn hue(mut self, hue: ChipHue) -> Self {
        self.hue = Some(hue);
        self
    }

    /// Where it runs.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Its badge at `size`.
    pub fn badge<'a>(&self, look: &'a Look, size: LineSize) -> LineBadge<'a> {
        let mut b = LineBadge::new(look, self.code.clone()).size(size);
        if let Some(h) = self.hue {
            b = b.hue(h);
        }
        if let Some(n) = &self.name {
            b = b.name(n.clone());
        }
        b
    }
}

/// A line badge. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct LineBadge<'a> {
    look: &'a Look,
    code: String,
    hue: Option<ChipHue>,
    color: Option<Rgba>,
    ink: Option<Rgba>,
    name: Option<String>,
    size: LineSize,
    min_width: u16,
    hovered: bool,
}

impl<'a> LineBadge<'a> {
    pub fn new(look: &'a Look, code: impl Into<String>) -> LineBadge<'a> {
        LineBadge {
            look,
            code: code.into(),
            hue: None,
            color: None,
            ink: None,
            name: None,
            size: LineSize::Md,
            min_width: 0,
            hovered: false,
        }
    }

    /// The line's color from the theme: one of the chart palette's five, or a kind color.
    pub fn hue(mut self, hue: ChipHue) -> Self {
        self.hue = Some(hue);
        self
    }

    /// The line's own color, the app's (an operator's): it takes the place of the hue and stays
    /// the same in either scheme. Opaque; its alpha is not read.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    /// The code's color on the line's own color; `on-fill` by default.
    pub fn ink(mut self, ink: Rgba) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Where the line runs: said in the status line while hovered.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn size(mut self, size: LineSize) -> Self {
        self.size = size;
        self
    }

    /// A width to stand at, the code centered in it: badges in a column, as wide as the widest.
    pub fn min_width(mut self, width: u16) -> Self {
        self.min_width = width;
        self
    }

    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn width(&self) -> u16 {
        (text::width(&self.code) as u16 + 2)
            .max(self.size.min_width())
            .max(self.min_width)
    }

    /// The paint key of its block.
    pub fn key(&self) -> String {
        match self.hue {
            Some(h) => format!("line-badge.{}.rest.container", h.key()),
            None => "line-badge.none.rest.container".into(),
        }
    }

    /// Ground and ink, opaque.
    pub fn colors(&self) -> (Rgba, Rgba) {
        let look = self.look;
        if let Some(c) = self.color {
            let c = Rgba(c.0, c.1, c.2, 255);
            return (c, self.ink.unwrap_or_else(|| look.color("on-fill")));
        }
        let key = self.key();
        let ground = look.paint(&key, "ground").unwrap_or_else(|| look.color("foreground"));
        let ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("background"));
        (ground, ink)
    }

    /// What the status line says while the pointer is over it: the code and where it runs.
    pub fn tip(&self) -> Option<String> {
        let name = self.name.as_ref()?;
        self.hovered.then(|| format!("{} {name}", self.code))
    }
}

impl Widget for LineBadge<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &LineBadge<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 3 || area.height == 0 {
            return;
        }
        let look = self.look;
        let rect = Rect::new(area.x, area.y, self.width().min(area.width), 1);
        let (ground, ink) = self.colors();
        ends(look, buf, rect, Some(ground), None);
        let mut st = TextRole::Badge.style(look);
        if self.color.is_some() {
            // The app's own color has no index (`colorDepth.ansi16.appColor`).
            st = st.bg(look.app_ground(ground)).fg(match self.ink {
                Some(i) => look.app_ink(i),
                None => look.terminal(ink),
            });
        } else {
            st = st.bg(look.terminal(ground)).fg(look.terminal(ink));
        }
        if look.depth() == Depth::Ansi16 && (self.color.is_some() || look.terminal(ground) == Color::Reset) {
            // No index for this ground: the block in reverse video on the terminal's own colors.
            st = st.bg(Color::Reset).fg(Color::Reset).add_modifier(Modifier::REVERSED);
            for x in rect.x..rect.right() {
                buf[(x, rect.y)].set_style(Style::new().bg(Color::Reset).add_modifier(Modifier::REVERSED));
            }
        }
        let inner = rect.width.saturating_sub(2) as usize;
        let code = text::truncate(&self.code, inner, look.glyphs().ellipsis);
        let lead = (inner - text::width(&code).min(inner)) / 2;
        put(buf, rect.x + 1 + lead as u16, rect.y, rect.right() - 1, &code, st);
    }
}
