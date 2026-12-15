//! CodeReadout, from sokkel-design `parts/code-readout` (preview).
//!
//! A short code shown to be read out or typed by hand elsewhere, such as a pairing or a pickup
//! code: in the statistic role, with `group` set in groups, its label over it, a button that copies
//! it at the label's end, and a note under it. `expired` draws a code that no longer works quiet,
//! without the copy button, and says so beside the label.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c70):
//!
//! - A column with no blank rows (4 px): the label row, the code's rows, the note's lines.
//! - The label row: the label (plain, the body role in `muted-foreground`; in a tile, the label role
//!   in `foreground`), then words.expired a column after it (8 px) in `muted-foreground`, and the
//!   copy button at the row's end: a ghost icon button, its icon sokkel-tui's own copy glyph (as
//!   the API link's, proposal c11), turning to `check` while the app says it is copied. The label
//!   is cut with the ellipsis before the button rather than wrapped, so the button stays on the
//!   label's row.
//! - The code: the statistic role (bold; `lg`'s statistic-hero draws the same, a cell having one
//!   size) in `foreground`,
//!   `faint` once expired. A letter's widest tracking (0.1 em) is under a column, so the
//!   characters stand side by side; groups half a character apart (7 px) are a column apart, each
//!   kept whole on its row, the groups wrapping between them where the width is narrower.
//! - The note: plain, the body role; in a tile, the help role; in `muted-foreground`, wrapping.
//! - `tile`: a box in the surface's corners (`radius-surface`), its edge `border-strong` on
//!   `card`, padded two columns across (16 px) and a blank row down at regular, none at compact,
//!   as the stat's tile is (proposal c11).
//! - The copy button is the one stop: Enter or Space copies ([`CodeReadoutEvent::Copy`] hands the
//!   app the code, for the clipboard by OSC 52 or its own), and the status line says words.copy,
//!   then words.copied, as its tooltip does. The app holds `copied` for its moment (1500 ms on the
//!   web). A screen reader's one character at a time is [`spoken_code`].

use crate::button::{Button, ButtonSize, ButtonVariant, Tip};
use crate::cells;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// The words a code readout says, with the spec's English defaults; copy and copied are the copy
/// button's own (`copyButton.*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeReadoutWords {
    /// `codeReadout.expired`.
    pub expired: String,
    /// `copyButton.copy`.
    pub copy: String,
    /// `copyButton.copied`.
    pub copied: String,
}

impl Default for CodeReadoutWords {
    fn default() -> CodeReadoutWords {
        CodeReadoutWords {
            expired: "Expired".into(),
            copy: "Copy".into(),
            copied: "Copied".into(),
        }
    }
}

impl CodeReadoutWords {
    /// A word by its message id (`codeReadout.expired`, `copyButton.copy`), or by its key alone.
    pub fn by_id(&self, id: &str) -> Option<&str> {
        let key = id
            .strip_prefix("codeReadout.")
            .or_else(|| id.strip_prefix("copyButton."))
            .unwrap_or(id);
        Some(match key {
            "expired" => &self.expired,
            "copy" => &self.copy,
            "copied" => &self.copied,
            _ => return None,
        })
    }
}

/// `md` draws the code in the statistic role, `lg` in the hero one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CodeSize {
    #[default]
    Md,
    Lg,
}

/// `plain` sits in what holds it; `tile` is a card of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CodeVariant {
    #[default]
    Plain,
    Tile,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeReadoutEvent {
    Ignored,
    /// The pointer came onto the copy button or left it.
    Hovered(bool),
    /// Copy this code: the app puts it on the clipboard and says it is copied.
    Copy(String),
}

/// A code's characters in groups of `size` for reading by eye, or one group without a size, or
/// when it is as long as the code.
pub fn code_chunks(code: &str, size: Option<usize>) -> Vec<String> {
    let chars: Vec<char> = code.chars().collect();
    match size {
        Some(n) if n >= 1 && n < chars.len() => chars.chunks(n).map(|c| c.iter().collect()).collect(),
        _ => vec![code.to_string()],
    }
}

/// A code as a screen reader says it: one character at a time (`481226` as `4 8 1 2 2 6`).
pub fn spoken_code(code: &str) -> String {
    code.chars()
        .filter(|c| !c.is_whitespace())
        .map(String::from)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A code readout. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct CodeReadout<'a> {
    look: &'a Look,
    value: String,
    label: Option<String>,
    note: Option<String>,
    group: Option<usize>,
    expired: bool,
    copy: bool,
    copied: bool,
    size: CodeSize,
    variant: CodeVariant,
    focused: bool,
    hovered: bool,
    words: CodeReadoutWords,
}

impl<'a> CodeReadout<'a> {
    /// The code, as it is typed (`481226`, `H4RB-7Q2X`).
    pub fn new(look: &'a Look, value: impl Into<String>) -> CodeReadout<'a> {
        CodeReadout {
            look,
            value: value.into(),
            label: None,
            note: None,
            group: None,
            expired: false,
            copy: true,
            copied: false,
            size: CodeSize::Md,
            variant: CodeVariant::Plain,
            focused: false,
            hovered: false,
            words: CodeReadoutWords::default(),
        }
    }

    /// What the code is for.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// A line under the code: what to do with it, or how long it works.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = Some(words.into());
        self
    }

    /// The characters in groups of this many (`481 226`).
    pub fn group(mut self, size: usize) -> Self {
        self.group = Some(size);
        self
    }

    /// The code no longer works: faint, no copy button, words.expired beside the label.
    pub fn expired(mut self, on: bool) -> Self {
        self.expired = on;
        self
    }

    /// A button that copies the code (on by default).
    pub fn copy(mut self, on: bool) -> Self {
        self.copy = on;
        self
    }

    /// The copy button just pressed: it says words.copied, with `check`.
    pub fn copied(mut self, on: bool) -> Self {
        self.copied = on;
        self
    }

    pub fn size(mut self, size: CodeSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: CodeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Keyboard focus on the copy button.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// The pointer over the copy button.
    pub fn hovered(mut self, on: bool) -> Self {
        self.hovered = on;
        self
    }

    pub fn words(mut self, words: CodeReadoutWords) -> Self {
        self.words = words;
        self
    }

    fn tile(&self) -> bool {
        self.variant == CodeVariant::Tile
    }

    /// Whether the copy button is drawn: `copy`, and the code still works.
    pub fn has_copy(&self) -> bool {
        self.copy && !self.expired
    }

    /// Whether it is a stop: its copy button.
    pub fn focusable(&self) -> bool {
        self.has_copy()
    }

    fn copy_button(&self) -> Button<'a> {
        let glyphs = self.look.glyphs();
        let (glyph, word) = if self.copied {
            (glyphs.check, &self.words.copied)
        } else {
            (glyphs.copy, &self.words.copy)
        };
        Button::icon(self.look, glyph, word.clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Xs)
            .focused(self.focused)
            .hovered(self.hovered)
    }

    fn pad_rows(&self) -> u16 {
        if self.tile() {
            cells::gap_rows(self.look, 16.0)
        } else {
            0
        }
    }

    /// The columns inside a tile's edge and padding, or the whole width plain.
    fn inner_width(&self, width: u16) -> u16 {
        if self.tile() {
            width.saturating_sub(2 + 2 * 2)
        } else {
            width
        }
    }

    /// The code's rows at `width` inner columns: groups a column apart, wrapping between them.
    fn code_rows(&self, width: u16) -> Vec<String> {
        let chunks = code_chunks(&self.value, self.group);
        let widths = chunks.iter().map(|c| text::width(c) as u16);
        let mut rows: Vec<String> = Vec::new();
        let mut row_of = None;
        for (k, (_, row)) in cells::flow(widths, width.max(1), 1).into_iter().enumerate() {
            if row_of != Some(row) {
                rows.push(String::new());
                row_of = Some(row);
            } else if let Some(last) = rows.last_mut() {
                last.push(' ');
            }
            if let Some(last) = rows.last_mut() {
                last.push_str(&chunks[k]);
            }
        }
        rows
    }

    fn note_lines(&self, width: u16) -> Vec<String> {
        self.note
            .as_ref()
            .map_or_else(Vec::new, |n| text::wrap(n, width.max(1) as usize))
    }

    /// The rows it takes at `width`.
    pub fn height(&self, width: u16) -> u16 {
        let w = self.inner_width(width);
        let body = 1 + self.code_rows(w).len() as u16 + self.note_lines(w).len() as u16;
        if self.tile() {
            body + 2 + 2 * self.pad_rows()
        } else {
            body
        }
    }

    /// Where the copy button stands when the readout is drawn in `area`.
    pub fn copy_area(&self, area: Rect) -> Option<Rect> {
        if !self.has_copy() {
            return None;
        }
        let (x, y, w) = if self.tile() {
            (area.x + 3, area.y + 1 + self.pad_rows(), self.inner_width(area.width))
        } else {
            (area.x, area.y, area.width)
        };
        let bw = self.copy_button().width();
        (w > bw).then(|| Rect::new(x + w - bw, y, bw, 1))
    }

    /// What the status line says while the copy button has focus: words.copy, or words.copied.
    pub fn tip(&self) -> Option<Tip> {
        (self.focused && self.focusable()).then(|| Tip {
            words: if self.copied {
                self.words.copied.clone()
            } else {
                self.words.copy.clone()
            },
            shortcut: None,
        })
    }

    /// Enter or Space on the copy button copies the code.
    pub fn handle(&self, key: KeyPress) -> CodeReadoutEvent {
        if self.focusable() && (key.is(Key::Enter) || key.is(Key::Char(' '))) {
            CodeReadoutEvent::Copy(self.value.clone())
        } else {
            CodeReadoutEvent::Ignored
        }
    }

    /// A pointer event where the readout was drawn at `area`.
    pub fn pointer(&self, area: Rect, p: Pointer) -> CodeReadoutEvent {
        let Some(r) = self.copy_area(area) else {
            return CodeReadoutEvent::Ignored;
        };
        let on = r.contains(p.at);
        match p.kind {
            PointerKind::Press if on => CodeReadoutEvent::Copy(self.value.clone()),
            PointerKind::Move if on != self.hovered => CodeReadoutEvent::Hovered(on),
            _ => CodeReadoutEvent::Ignored,
        }
    }

    fn paint(&self, key: &str, field: &str, token: &str) -> Rgba {
        self.look
            .paint(&format!("code-readout.base.{key}"), field)
            .unwrap_or_else(|| self.look.color(token))
    }
}

impl Widget for CodeReadout<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &CodeReadout<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let tile = self.tile();
        let mut base = Style::new();
        let mut inner = area;
        if tile {
            let ground = self.paint("rest.tile", "ground", "card");
            let edge = self.paint("rest.tile", "edge", "border-strong");
            base = base.bg(t(ground));
            let h = self.height(area.width).min(area.height);
            let r = Rect::new(area.x, area.y, area.width, h);
            buf.set_style(r, base);
            let b = look.box_glyphs("radius-surface");
            let es = base.fg(t(edge));
            for x in r.x..r.right() {
                buf[(x, r.y)].set_symbol(b.across).set_style(es);
                buf[(x, r.bottom() - 1)].set_symbol(b.across).set_style(es);
            }
            for y in r.y..r.bottom() {
                buf[(r.x, y)].set_symbol(b.down).set_style(es);
                buf[(r.right() - 1, y)].set_symbol(b.down).set_style(es);
            }
            buf[(r.x, r.y)].set_symbol(b.top_start);
            buf[(r.right() - 1, r.y)].set_symbol(b.top_end);
            buf[(r.x, r.bottom() - 1)].set_symbol(b.bottom_start);
            buf[(r.right() - 1, r.bottom() - 1)].set_symbol(b.bottom_end);
            let pad = self.pad_rows();
            inner = Rect::new(
                r.x + 3,
                r.y + 1 + pad,
                self.inner_width(area.width),
                r.height.saturating_sub(2 + 2 * pad),
            );
        }
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let end = inner.right();
        let mut y = inner.y;

        // The label row: the label, the expired word, the copy button at its end.
        let copy = self.copy_area(area);
        let room_end = copy.map_or(end, |r| r.x.saturating_sub(1));
        let (role, label_ink) = if tile {
            (TextRole::Label, look.color("foreground"))
        } else {
            (TextRole::Body, self.paint("rest.label", "ink", "muted-foreground"))
        };
        let quiet = self.paint("rest.expired", "ink", "muted-foreground");
        let expired_w = if self.expired {
            text::width(&self.words.expired) as u16 + 1
        } else {
            0
        };
        let mut x = inner.x;
        if let Some(label) = &self.label {
            let room = room_end.saturating_sub(x + expired_w) as usize;
            let cut = text::truncate(label, room, glyphs.ellipsis);
            buf.set_string(x, y, &cut, role.style(look).patch(base).fg(t(label_ink)));
            x += text::width(&cut) as u16 + 1;
        }
        if self.expired && x < room_end {
            buf.set_stringn(
                x,
                y,
                &self.words.expired,
                (room_end - x) as usize,
                TextRole::Body.style(look).patch(base).fg(t(quiet)),
            );
        }
        if let Some(r) = copy {
            (&self.copy_button()).render(r, buf);
        }
        y += 1;

        // The code, in groups, wrapping between them.
        let state = if self.expired { "expired" } else { "rest" };
        let code_ink = self.paint(
            &format!("{state}.code"),
            "ink",
            if self.expired { "faint" } else { "foreground" },
        );
        // statistic-hero is the statistic role's look in a cell: one size, bold.
        let code_style = TextRole::Statistic.style(look).patch(base).fg(t(code_ink));
        for row in self.code_rows(inner.width) {
            if y >= inner.bottom() {
                return;
            }
            buf.set_stringn(inner.x, y, &row, inner.width as usize, code_style);
            y += 1;
        }

        // The note.
        let note_ink = self.paint("rest.note", "ink", "muted-foreground");
        let note_role = if tile { TextRole::Help } else { TextRole::Body };
        for line in self.note_lines(inner.width) {
            if y >= inner.bottom() {
                return;
            }
            buf.set_stringn(
                inner.x,
                y,
                &line,
                inner.width as usize,
                note_role.style(look).patch(base).fg(t(note_ink)),
            );
            y += 1;
        }
    }
}
