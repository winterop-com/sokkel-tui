//! Badge, from sokkel-design `parts/badge`.
//!
//! A short value as a chip: a state, a version, a count, a tag. Its variant says how loud it is;
//! a kind draws it in one of the six kind colors, the same for the same value wherever it shows
//! ([`Kind::of`]).
//!
//! In cells (sokkel-tui's reading, proposal c11) a badge is one row: a pad column at each end (6 px
//! rounds to one), the words in the badge role, an icon a column before or after them (4 px rounds
//! up to one). Its ground is the paint's `flat` form (`flatOn` for the surface it stands on,
//! [`Badge::on`]); where the variant or the kind draws an edge (outline, the kinds) it is
//! `edge-start` and `edge-end` in the pad cells. Without color the ends are typed brackets, so a
//! badge still reads as one. A badge drawn as a link ([`Badge::link`]) is a stop: keyboard focus is
//! the ring beside its ends, the pointer over it underlines a link badge and washes a ghost one.

use crate::button::IconPlace;
use crate::chip::{Kind, ends, put, ring};
use crate::keys::{Key, KeyPress};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// How loud a badge is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Destructive,
    Outline,
    Ghost,
    Link,
}

impl BadgeVariant {
    pub fn key(self) -> &'static str {
        match self {
            BadgeVariant::Default => "default",
            BadgeVariant::Secondary => "secondary",
            BadgeVariant::Destructive => "destructive",
            BadgeVariant::Outline => "outline",
            BadgeVariant::Ghost => "ghost",
            BadgeVariant::Link => "link",
        }
    }
}

/// A badge. Build it each frame and draw it; drawn as a link, hand it Enter.
#[derive(Debug, Clone)]
pub struct Badge<'a> {
    look: &'a Look,
    words: String,
    variant: BadgeVariant,
    kind: Option<Kind>,
    icon: Option<(&'a str, IconPlace)>,
    link: bool,
    focused: bool,
    hovered: bool,
    surface: Option<&'a str>,
}

impl<'a> Badge<'a> {
    pub fn new(look: &'a Look, words: impl Into<String>) -> Badge<'a> {
        Badge {
            look,
            words: words.into(),
            variant: BadgeVariant::Default,
            kind: None,
            icon: None,
            link: false,
            focused: false,
            hovered: false,
            surface: None,
        }
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// One of the kind colors, laid over the variant.
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn icon(mut self, glyph: &'a str, place: IconPlace) -> Self {
        self.icon = Some((glyph, place));
        self
    }

    /// Drawn as a link (`render`): a stop, answering the pointer.
    pub fn link(mut self, on: bool) -> Self {
        self.link = on;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// The surface it stands on, other than the page (`card`, `popover`, `sidebar`).
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn text(&self) -> &str {
        &self.words
    }

    pub fn width(&self) -> u16 {
        let icon = self.icon.map_or(0, |(g, _)| text::width(g) + 1);
        (2 + icon + text::width(&self.words)) as u16
    }

    /// Whether it takes focus: drawn as a link.
    pub fn focusable(&self) -> bool {
        self.link
    }

    /// Whether Enter on it follows the link.
    pub fn presses(&self, key: KeyPress) -> bool {
        self.link && key.is(Key::Enter)
    }

    fn state(&self) -> &'static str {
        let answers = self.link || matches!(self.variant, BadgeVariant::Ghost | BadgeVariant::Link);
        if self.hovered && answers { "hover" } else { "rest" }
    }

    /// The paint key of its container in its state.
    pub fn key(&self) -> String {
        let variant = self
            .kind
            .map_or_else(|| self.variant.key().to_string(), |k| format!("kind-{}", k.key()));
        format!("badge.{variant}.{}.container", self.state())
    }

    fn paint(&self, key: &str, field: &str) -> Option<Rgba> {
        match self.surface {
            Some(s) => self.look.paint_on(key, field, s),
            None => self.look.paint(key, field),
        }
    }

    /// Ground, edge and ink, opaque; `None` where the paint draws none.
    pub fn colors(&self) -> (Option<Rgba>, Option<Rgba>, Rgba) {
        let look = self.look;
        let key = self.key();
        let ground = look.shows(&key, "ground").then(|| self.paint(&key, "ground")).flatten();
        let edge = look.shows(&key, "edge").then(|| self.paint(&key, "edge")).flatten();
        let ink = look.paint(&key, "ink").unwrap_or_else(|| look.color("foreground"));
        (ground, edge, ink)
    }
}

impl Widget for Badge<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &Badge<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 3 || area.height == 0 {
            return;
        }
        let look = self.look;
        let t = |c: Rgba| look.terminal(c);
        let rect = Rect::new(area.x, area.y, self.width().min(area.width), 1);
        let (ground, edge, ink) = self.colors();
        let ground = crate::chip::wash(look, ground, ink);
        ends(look, buf, rect, ground, edge);
        let mut base = Style::new();
        if let Some(g) = ground {
            base = base.bg(t(g));
        }
        let mut words_style = TextRole::Badge.style(look).patch(base).fg(t(ink));
        if self.state() == "hover" && (self.variant == BadgeVariant::Link || self.link) {
            words_style = words_style.add_modifier(Modifier::UNDERLINED);
        }
        let icon_style = base.fg(t(ink));
        let end = rect.right() - 1;
        let mut x = rect.x + 1;
        let (lead, trail) = match self.icon {
            Some((g, IconPlace::Start)) => (Some(g), None),
            Some((g, IconPlace::End)) => (None, Some(g)),
            None => (None, None),
        };
        if let Some(g) = lead {
            x = put(buf, x, rect.y, end, g, icon_style) + 1;
        }
        let trail_w = trail.map_or(0, |g| text::width(g) as u16 + 1);
        let room = end.saturating_sub(x + trail_w) as usize;
        let words = text::truncate(&self.words, room, look.glyphs().ellipsis);
        x = put(buf, x, rect.y, end.saturating_sub(trail_w), &words, words_style);
        if let Some(g) = trail {
            put(buf, x + 1, rect.y, end, g, icon_style);
        }
        if self.focused && self.link {
            let key = self.key().replace(".rest.", ".focus.").replace(".hover.", ".focus.");
            let c = look.ring(&key, "outline").unwrap_or_else(|| look.color("ring"));
            ring(look, buf, rect, c);
        }
    }
}
