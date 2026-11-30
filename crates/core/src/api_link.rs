//! ApiLink, from sokkel-design `parts/api-link`.
//!
//! A small chip naming the request behind a screen, its method and path: `GET
//! /api/jobs/nightly-export`. Its copy button copies the request; with `href` the path is a link;
//! with `open` the whole chip is one link. The method is quiet for a read, in the warning ink for a
//! write and in the critical ink for a delete.
//!
//! In cells (sokkel-tui's reading, proposal c11) the chip is one row on `muted/50` flattened, its
//! `border` edge as `edge-start` and `edge-end` in its end cells (8 px in at the start rounds to
//! one); the method in capitals, a column (6 px), the path cut with an ellipsis (its whole text the
//! status line's tip), then a column and the copy button's one cell before the end cell. With
//! `href` the path is followed by a column and the arrow up and right, and underlined under the
//! pointer; with `open` the arrow ends the chip and there is no copy button. Both faces are the code
//! face, which a cell does not change; `text.xs` at 450 is not bold. glyphs.json has no copy icon
//! and no arrow up and right: sokkel-tui draws its own (`⧉` and `↗`, ASCII `c` and `^`) and asks for
//! them. The copy button is quiet (`muted-foreground`) until hovered, and once pressed shows
//! `check` and says words.copied. Keyboard focus on the path or the copy button is the ring in the
//! cells beside it, inside the chip; on an open chip, beside the chip's ends. Without color the
//! ends are typed brackets and focus is reverse video.

use crate::chip::{ends, put, ring};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The words an API link says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiLinkWords {
    pub copy: String,
    pub copied: String,
    pub opens: String,
}

impl Default for ApiLinkWords {
    fn default() -> ApiLinkWords {
        ApiLinkWords {
            copy: "Copy the request".into(),
            copied: "Copied".into(),
            opens: "opens in a new tab".into(),
        }
    }
}

/// An API link's stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiPart {
    /// The path, with `href`.
    Path,
    /// The copy button.
    Copy,
    /// The whole chip, with `open`.
    Chip,
}

/// What a key or a press asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiLinkEvent {
    /// Open this address in a new tab (the browser is the app's).
    Open(String),
    /// Copy this to the clipboard (the app's, for instance by OSC 52).
    Copy(String),
}

/// An API link. Build it each frame, draw it, and hand it keys and presses.
#[derive(Debug, Clone)]
pub struct ApiLink<'a> {
    look: &'a Look,
    method: String,
    path: String,
    href: Option<String>,
    copy_value: Option<String>,
    open: bool,
    copied: bool,
    focused: Option<ApiPart>,
    hovered: Option<ApiPart>,
    words: ApiLinkWords,
    surface: Option<&'a str>,
}

impl<'a> ApiLink<'a> {
    pub fn new(look: &'a Look, path: impl Into<String>) -> ApiLink<'a> {
        ApiLink {
            look,
            method: "GET".into(),
            path: path.into(),
            href: None,
            copy_value: None,
            open: false,
            copied: false,
            focused: None,
            hovered: None,
            words: ApiLinkWords::default(),
            surface: None,
        }
    }

    pub fn method(mut self, method: impl Into<String>) -> Self {
        self.method = method.into();
        self
    }

    /// Makes the path a link to `href`.
    pub fn href(mut self, href: impl Into<String>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// What the copy button copies in place of the method and the path.
    pub fn copy_value(mut self, value: impl Into<String>) -> Self {
        self.copy_value = Some(value.into());
        self
    }

    /// The whole chip one link, in place of the copy button.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The copy button just pressed: it says words.copied.
    pub fn copied(mut self, copied: bool) -> Self {
        self.copied = copied;
        self
    }

    pub fn focused(mut self, part: Option<ApiPart>) -> Self {
        self.focused = part;
        self
    }

    pub fn hovered(mut self, part: Option<ApiPart>) -> Self {
        self.hovered = part;
        self
    }

    pub fn words(mut self, words: ApiLinkWords) -> Self {
        self.words = words;
        self
    }

    /// The surface it stands on, other than the page (`card`, `popover`).
    pub fn on(mut self, surface: &'a str) -> Self {
        self.surface = Some(surface);
        self
    }

    /// The method as drawn, in capitals.
    pub fn method_text(&self) -> String {
        self.method.to_uppercase()
    }

    /// The method's paint state: rest (a read), write or delete.
    pub fn method_state(&self) -> &'static str {
        match self.method_text().as_str() {
            "POST" | "PUT" | "PATCH" => "write",
            "DELETE" => "delete",
            _ => "rest",
        }
    }

    /// What the copy button copies.
    pub fn copy_text(&self) -> String {
        self.copy_value
            .clone()
            .unwrap_or_else(|| format!("{} {}", self.method_text(), self.path))
    }

    fn address(&self) -> String {
        self.href.clone().unwrap_or_else(|| self.path.clone())
    }

    fn arrow(&self) -> bool {
        self.open || self.href.is_some()
    }

    /// Its stops in tab order.
    pub fn stops(&self) -> Vec<ApiPart> {
        if self.open {
            return vec![ApiPart::Chip];
        }
        let mut s = Vec::new();
        if self.href.is_some() {
            s.push(ApiPart::Path);
        }
        s.push(ApiPart::Copy);
        s
    }

    /// Its width as wide as it needs.
    pub fn width(&self) -> u16 {
        let arrow = if self.arrow() { 2 } else { 0 };
        let copy = if self.open { 0 } else { 2 };
        (1 + text::width(&self.method_text()) + 1 + text::width(&self.path) + arrow + copy + 1) as u16
    }

    /// Where its pieces are in `area`: the path's columns and the copy button's cell.
    fn layout(&self, area: Rect) -> (Rect, Option<Rect>) {
        let w = self.width().min(area.width);
        let end = area.x + w - 1;
        let copy = (!self.open && w >= 4).then(|| Rect::new(end - 1, area.y, 1, 1));
        let px = area.x + 1 + text::width(&self.method_text()) as u16 + 1;
        let tail = if self.arrow() { 2 } else { 0 } + if copy.is_some() { 2 } else { 0 };
        let pw = end.saturating_sub(px + tail);
        (Rect::new(px, area.y, pw, 1), copy)
    }

    /// The part at `at` in `area`.
    pub fn part_at(&self, area: Rect, at: Position) -> Option<ApiPart> {
        let w = self.width().min(area.width);
        if at.y != area.y || at.x < area.x || at.x >= area.x + w {
            return None;
        }
        if self.open {
            return Some(ApiPart::Chip);
        }
        let (path, copy) = self.layout(area);
        if copy.is_some_and(|c| c.contains(at)) {
            return Some(ApiPart::Copy);
        }
        (self.href.is_some() && at.x >= path.x && at.x < path.right() + 2).then_some(ApiPart::Path)
    }

    /// A key while `part` has focus.
    pub fn handle(&self, part: ApiPart, key: KeyPress) -> Option<ApiLinkEvent> {
        if key.ctrl || key.alt {
            return None;
        }
        match part {
            ApiPart::Copy if !self.open && matches!(key.key, Key::Enter | Key::Char(' ')) => {
                Some(ApiLinkEvent::Copy(self.copy_text()))
            }
            ApiPart::Path if self.href.is_some() && key.key == Key::Enter => Some(ApiLinkEvent::Open(self.address())),
            ApiPart::Chip if self.open && key.key == Key::Enter => Some(ApiLinkEvent::Open(self.address())),
            _ => None,
        }
    }

    /// A pointer event in `area`.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<ApiLinkEvent> {
        if p.kind != PointerKind::Press {
            return None;
        }
        match self.part_at(area, p.at)? {
            ApiPart::Copy => Some(ApiLinkEvent::Copy(self.copy_text())),
            ApiPart::Path | ApiPart::Chip => Some(ApiLinkEvent::Open(self.address())),
        }
    }

    /// What the status line says: the copy button's name, or the whole request and where it opens.
    pub fn tip(&self) -> Option<String> {
        let part = self.focused.or(self.hovered)?;
        Some(match part {
            ApiPart::Copy if self.copied => self.words.copied.clone(),
            ApiPart::Copy => self.words.copy.clone(),
            ApiPart::Path | ApiPart::Chip => {
                format!("{} {}, {}", self.method_text(), self.path, self.words.opens)
            }
        })
    }

    fn surface_paint(&self, key: &str, field: &str) -> Option<Rgba> {
        match self.surface {
            Some(s) => self.look.paint_on(key, field, s),
            None => self.look.paint(key, field),
        }
    }
}

impl Widget for ApiLink<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &ApiLink<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 6 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let rect = Rect::new(area.x, area.y, self.width().min(area.width), 1);
        let key = if self.open {
            if self.hovered == Some(ApiPart::Chip) {
                "api-link.open.hover.container"
            } else {
                "api-link.open.rest.container"
            }
        } else {
            "api-link.chip.rest.container"
        };
        let ground = self.surface_paint(key, "ground");
        let edge = look.paint(key, "edge");
        ends(look, buf, rect, ground, edge);
        let mut base = Style::new();
        if let Some(g) = ground {
            base = base.bg(t(g));
        }
        let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("foreground"));
        let end = rect.right() - 1;
        let mkey = format!("api-link.base.{}.method", self.method_state());
        let mink = look
            .paint(&mkey, "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let x = put(
            buf,
            rect.x + 1,
            rect.y,
            end,
            &self.method_text(),
            TextRole::Body.style(look).patch(base).fg(t(mink)),
        );
        let (path, copy) = self.layout(rect);
        let mut ps = TextRole::Body.style(look).patch(base).fg(t(ink));
        if self.href.is_some() && self.hovered == Some(ApiPart::Path) {
            ps = ps.add_modifier(Modifier::UNDERLINED);
        }
        if bare && self.focused == Some(ApiPart::Path) {
            ps = ps.add_modifier(Modifier::REVERSED);
        }
        let shown = text::truncate(&self.path, path.width as usize, glyphs.ellipsis);
        let px = put(buf, x + 1, rect.y, path.right(), &shown, ps);
        let quiet = look
            .paint("api-link.base.rest.arrow", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        if self.arrow() {
            put(buf, path.right() + 1, rect.y, end, glyphs.external, base.fg(t(quiet)));
        }
        if let Some(c) = copy {
            let (g, cink) = if self.copied {
                (glyphs.check, look.color("foreground"))
            } else if self.hovered == Some(ApiPart::Copy) {
                (glyphs.copy, look.color("foreground"))
            } else {
                (glyphs.copy, look.color("muted-foreground"))
            };
            let mut cs = base.fg(t(cink));
            if bare && self.focused == Some(ApiPart::Copy) {
                cs = cs.add_modifier(Modifier::REVERSED);
            }
            put(buf, c.x, c.y, end, g, cs);
        }
        let ring_c = |k: &str| look.ring(k, "ring").unwrap_or_else(|| look.color("ring"));
        if !bare {
            let inside = |buf: &mut Buffer, before: u16, after: u16, c: Rgba| {
                buf[(before, rect.y)].set_symbol(glyphs.ring_start).set_fg(t(c));
                if after < buf.area.right() {
                    buf[(after, rect.y)].set_symbol(glyphs.ring_end).set_fg(t(c));
                }
            };
            match self.focused {
                Some(ApiPart::Path) if self.href.is_some() => {
                    inside(
                        buf,
                        path.x - 1,
                        px.min(path.right()),
                        ring_c("api-link.base.focus.path"),
                    );
                }
                Some(ApiPart::Copy) => {
                    if let Some(c) = copy {
                        inside(buf, c.x - 1, c.x + 1, ring_c("api-link.base.focus.path"));
                    }
                }
                _ => {}
            }
        }
        if self.focused == Some(ApiPart::Chip) && self.open {
            ring(look, buf, rect, ring_c("api-link.open.focus.container"));
        }
    }
}
