//! PhoneNumber, from sokkel-design `parts/phone-number` (preview).
//!
//! A phone number as a value: written as given, never broken across lines, after a phone glyph,
//! and a `tel:` link that calls it, named `Call` and the number. The value of a description list's
//! fact, a table's cell or a card's line; `plain` draws it without the link.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c69):
//!
//! - One row: the glyph in `muted-foreground`, a column (6 px), then the number in `foreground`,
//!   never cut (a number cut short calls no one): narrower than it, the row is left as wide as it
//!   is and the holder clips it.
//! - The rule under the number (dotted, 2 under the baseline, in `muted-foreground`) is the cell's
//!   one underline, in the ink's color: a terminal draws neither a dotted underline nor one in a
//!   color of its own everywhere. Under the pointer the number is in `primary-ink`, still
//!   underlined. `plain` draws neither.
//! - glyphs.json has no phone glyph: sokkel-tui draws its own (`☎`, ASCII `T`) and asks for it.
//! - Keyboard focus is the ring in the cell beside each end, as on a one-row control; without
//!   color, the link in reverse video. Enter follows it: [`PhoneEvent::Follow`] hands the app the
//!   address (`tel:+4722334455`), which a terminal cannot dial itself. While it has focus the
//!   status line says the link's name, `words.call` with the number.
//! - Tabular figures and the finger tall hit area are the web's: a cell's figures are all one
//!   width, and a press is a cell.

use crate::button::Tip;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The words a phone number says, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneNumberWords {
    /// `phoneNumber.call`: the link's name, `{phone}` written in.
    pub call: String,
}

impl Default for PhoneNumberWords {
    fn default() -> PhoneNumberWords {
        PhoneNumberWords {
            call: "Call {phone}".into(),
        }
    }
}

impl PhoneNumberWords {
    /// A word by its message id (`phoneNumber.call`), or by its key alone.
    pub fn by_id(&self, id: &str) -> Option<&str> {
        match id.strip_prefix("phoneNumber.").unwrap_or(id) {
            "call" => Some(&self.call),
            _ => None,
        }
    }
}

/// The `tel:` address of a number written for a reader: its leading plus, its digits and the
/// marks a dialer reads (`*`, `#`, `,` and `;`), the spaces, dashes, dots and parentheses taken
/// out (`+47 22 33 44 55` is `tel:+4722334455`).
pub fn tel_href(number: &str) -> String {
    let trimmed = number.trim();
    let plus = if trimmed.starts_with('+') { "+" } else { "" };
    let kept: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '*' | '#' | ',' | ';'))
        .collect();
    format!("tel:{plus}{kept}")
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhoneEvent {
    Ignored,
    /// The pointer came onto the link or left it.
    Hovered(bool),
    /// Follow the link: the app calls the address, or hands it on.
    Follow(String),
}

/// A phone number. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct PhoneNumber<'a> {
    look: &'a Look,
    value: String,
    href: Option<String>,
    plain: bool,
    focused: bool,
    hovered: bool,
    words: PhoneNumberWords,
}

impl<'a> PhoneNumber<'a> {
    /// The number as it is written for a reader (`+47 22 33 44 55`).
    pub fn new(look: &'a Look, value: impl Into<String>) -> PhoneNumber<'a> {
        PhoneNumber {
            look,
            value: value.into(),
            href: None,
            plain: false,
            focused: false,
            hovered: false,
            words: PhoneNumberWords::default(),
        }
    }

    /// Where a press goes: the number's `tel:` address by default.
    pub fn href(mut self, href: impl Into<String>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Text without the link, for a number that cannot be called from here: no stop.
    pub fn plain(mut self, on: bool) -> Self {
        self.plain = on;
        self
    }

    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn words(mut self, words: PhoneNumberWords) -> Self {
        self.words = words;
        self
    }

    /// The address a press goes to.
    pub fn address(&self) -> String {
        self.href.clone().unwrap_or_else(|| tel_href(&self.value))
    }

    /// Whether it is a stop: a link, not plain.
    pub fn focusable(&self) -> bool {
        !self.plain
    }

    /// The columns it takes: the glyph, a column, the number.
    pub fn width(&self) -> u16 {
        2 + text::width(&self.value) as u16
    }

    /// The link's name, `words.call` with the number.
    pub fn name(&self) -> String {
        self.words.call.replace("{phone}", &self.value)
    }

    /// What the status line says while the link has focus: its name, and Enter.
    pub fn tip(&self) -> Option<Tip> {
        (self.focused && self.focusable()).then(|| Tip {
            words: self.name(),
            shortcut: Some("Enter".into()),
        })
    }

    /// Enter on the focused link follows it.
    pub fn handle(&self, key: KeyPress) -> PhoneEvent {
        if self.focusable() && key.is(Key::Enter) {
            PhoneEvent::Follow(self.address())
        } else {
            PhoneEvent::Ignored
        }
    }

    /// A pointer event where the number was drawn at `area`: a press follows the link, a move on
    /// or off it says so.
    pub fn pointer(&self, area: Rect, p: Pointer) -> PhoneEvent {
        if !self.focusable() {
            return PhoneEvent::Ignored;
        }
        let r = Rect::new(area.x, area.y, self.width().min(area.width), 1.min(area.height));
        let on = r.contains(p.at);
        match p.kind {
            PointerKind::Press if on => PhoneEvent::Follow(self.address()),
            PointerKind::Move if on != self.hovered => PhoneEvent::Hovered(on),
            _ => PhoneEvent::Ignored,
        }
    }
}

impl Widget for PhoneNumber<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &PhoneNumber<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let link = !self.plain;
        let state = if link && self.hovered {
            "hover"
        } else if link && self.focused {
            "focus"
        } else {
            "rest"
        };
        let ink = look
            .paint(&format!("phone-number.base.{state}.link"), "ink")
            .unwrap_or_else(|| look.color(if state == "hover" { "primary-ink" } else { "foreground" }));
        let glyph_ink = look
            .paint("phone-number.base.rest.glyph", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let y = area.y;
        let bare = look.depth() == Depth::None;
        let mut st = TextRole::Body.style(look).fg(t(ink));
        if link {
            st = st.add_modifier(Modifier::UNDERLINED);
        }
        let reverse = link && self.focused && bare;
        let glyph_st = Style::new().fg(t(glyph_ink));
        let glyph_st = if reverse {
            glyph_st.add_modifier(Modifier::REVERSED)
        } else {
            glyph_st
        };
        let st = if reverse {
            st.add_modifier(Modifier::REVERSED)
        } else {
            st
        };
        buf.set_stringn(area.x, y, glyphs.phone, area.width as usize, glyph_st);
        if area.width > 2 {
            if reverse {
                buf[(area.x + 1, y)].set_symbol(" ").set_style(glyph_st);
            }
            buf.set_stringn(area.x + 2, y, &self.value, (area.width - 2) as usize, st);
        }
        if link && self.focused && !bare {
            let ring = look
                .ring("phone-number.base.focus.link", "ring")
                .unwrap_or_else(|| look.color("ring"));
            let rs = Style::new().fg(t(ring));
            if area.x > buf.area.x {
                buf[(area.x - 1, y)].set_symbol(glyphs.ring_start).set_style(rs);
            }
            let end = area.x + self.width();
            if end < buf.area.right() && end < area.right() + 1 {
                buf[(end, y)].set_symbol(glyphs.ring_end).set_style(rs);
            }
        }
    }
}
