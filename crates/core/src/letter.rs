//! Letter, from sokkel-design `parts/letter`.
//!
//! One letter in a thread of mail: a head with the sender's picture, their name, their address
//! while open, the time at the end with an attachment mark before it when files came along, and
//! under the name the recipients while open or the letter's first words while folded. The body
//! follows under the head. The head folds and unfolds the letter; `foldable(false)` keeps it open
//! (the thread's latest) with a head that is no control. A rule under each letter sets the letters
//! of a thread apart.
//!
//! In cells (no `cells` note yet; sokkel-tui's reading, proposal c13): the letter pads two columns
//! across (16 px), three from md (90 columns, the web's 24 from 768), and a blank row above and
//! below at regular (12 px; 20 under an open letter), none at compact. The head is two rows: the
//! picture (32 px, four columns) on the first, the sender's initials on `muted` in `foreground`
//! (PersonAvatar has no paint here), a column (12 px) before the name; the name in the body role
//! (450 is not bold in a cell) in the ink it stands on, the address a column after it in
//! `muted-foreground` while open and the letter is 76 columns or more (640 px), the time at the
//! row's end in `muted-foreground` with the attachment mark a column before it; the second row the
//! recipients or the snippet in `muted-foreground`. The body stands a blank row under the head
//! (12 px, none at compact), its paragraphs a blank row apart (16 px), indented five columns (44
//! px) from 76 columns so it lines up with the name. The rule under the letter is `rule` in its
//! paint's `border` across the whole width. Keyboard focus on a foldable head is
//! `focus-ring-start` and `focus-ring-end` in `ring` beside both head rows, in the padding.
//!
//! glyphs.json has no paperclip: the attachment mark is the `plus` icon until it does, and its
//! name ([`LetterWords::attached`]) is the status line's tip while the head has focus.

use crate::cells::{MD_COLS, gap_rows};
use crate::keys::{KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// From this many columns (640 px) the address shows and the body lines up with the name.
const ADDRESS_FROM: u16 = 76;

/// A letter's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetterWords {
    /// The attachment mark's name.
    pub attached: String,
    /// The recipients' line: `{names}` written in.
    pub to: String,
}

impl Default for LetterWords {
    fn default() -> LetterWords {
        LetterWords {
            attached: "Has attachments".into(),
            to: "to {names}".into(),
        }
    }
}

/// Where a letter's pieces landed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LetterLayout {
    /// The head's two rows, the press target while foldable.
    pub head: Rect,
    /// The room left after the body's paragraphs for the app's own content (its files, its
    /// replies), while open and where it asked for rows.
    pub content: Option<Rect>,
}

/// A letter. Build it each frame and draw it.
#[derive(Debug, Clone)]
pub struct Letter<'a> {
    look: &'a Look,
    name: String,
    address: Option<String>,
    to: Vec<String>,
    time: String,
    attached: bool,
    snippet: String,
    open: bool,
    foldable: bool,
    body: Vec<String>,
    content_rows: u16,
    focused: bool,
    words: LetterWords,
}

impl<'a> Letter<'a> {
    /// A letter from `name`, sent at `time` (as the app writes it). It starts folded.
    pub fn new(look: &'a Look, name: impl Into<String>, time: impl Into<String>) -> Letter<'a> {
        Letter {
            look,
            name: name.into(),
            address: None,
            to: Vec::new(),
            time: time.into(),
            attached: false,
            snippet: String::new(),
            open: false,
            foldable: true,
            body: Vec::new(),
            content_rows: 0,
            focused: false,
            words: LetterWords::default(),
        }
    }

    /// The address it came from, shown beside the name while open.
    pub fn address(mut self, address: impl Into<String>) -> Self {
        self.address = Some(address.into());
        self
    }

    /// The recipients' names, read out under the sender while open.
    pub fn to<S: Into<String>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        self.to = names.into_iter().map(Into::into).collect();
        self
    }

    /// Files came with it: the attachment mark before the time.
    pub fn attached(mut self, on: bool) -> Self {
        self.attached = on;
        self
    }

    /// Its first words, under the sender while folded.
    pub fn snippet(mut self, words: impl Into<String>) -> Self {
        self.snippet = words.into();
        self
    }

    /// Whether it is open (the app holds it).
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Whether a press on the head folds it (true by default); false keeps it open.
    pub fn foldable(mut self, on: bool) -> Self {
        self.foldable = on;
        self
    }

    /// The body's text, a paragraph each, drawn while open.
    pub fn body<S: Into<String>>(mut self, paragraphs: impl IntoIterator<Item = S>) -> Self {
        self.body = paragraphs.into_iter().map(Into::into).collect();
        self
    }

    /// Rows after the body's paragraphs for the app's own content: see [`LetterLayout::content`].
    pub fn content(mut self, rows: u16) -> Self {
        self.content_rows = rows;
        self
    }

    /// Keyboard focus on the head (a foldable one).
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    pub fn words(mut self, words: LetterWords) -> Self {
        self.words = words;
        self
    }

    /// Whether it is drawn open: open, or not foldable.
    pub fn is_open(&self) -> bool {
        self.open || !self.foldable
    }

    /// Whether the head takes keys and presses.
    pub fn is_control(&self) -> bool {
        self.foldable
    }

    /// The recipients' line: `to me, linus, margaret`.
    pub fn to_words(&self) -> String {
        self.words.to.replace("{names}", &self.to.join(", "))
    }

    /// The sender's initials: the first letters of their first two words.
    pub fn initials(&self) -> String {
        self.name
            .split_whitespace()
            .take(2)
            .filter_map(|w| w.chars().next())
            .flat_map(char::to_uppercase)
            .collect()
    }

    fn pad_x(width: u16) -> u16 {
        if width >= MD_COLS { 3 } else { 2 }
    }

    /// The body's indent from the head's start: under the name from 76 columns.
    fn indent(width: u16) -> u16 {
        if width >= ADDRESS_FROM { 5 } else { 0 }
    }

    fn body_room(width: u16) -> usize {
        width
            .saturating_sub(2 * Letter::pad_x(width) + Letter::indent(width))
            .max(1) as usize
    }

    fn body_lines(&self, width: u16) -> Vec<Vec<String>> {
        let room = Letter::body_room(width);
        self.body.iter().map(|p| text::wrap(p, room)).collect()
    }

    /// The rows under the head while open: the gap, the paragraphs a blank row apart, the content.
    fn body_rows(&self, width: u16) -> u16 {
        let look = self.look;
        let para = self.body_lines(width);
        if para.is_empty() && self.content_rows == 0 {
            return 0;
        }
        let gap = gap_rows(look, 16.0);
        let mut h = gap_rows(look, 12.0);
        for (i, p) in para.iter().enumerate() {
            h += p.len() as u16 + if i > 0 { gap } else { 0 };
        }
        if self.content_rows > 0 {
            h += self.content_rows + if para.is_empty() { 0 } else { gap };
        }
        h
    }

    /// The rows it takes at `width` columns, its rule included.
    pub fn height(&self, width: u16) -> u16 {
        let look = self.look;
        let mut h = gap_rows(look, 12.0) + 2;
        if self.is_open() {
            h += self.body_rows(width) + gap_rows(look, 20.0);
        } else {
            h += gap_rows(look, 12.0);
        }
        h + 1
    }

    /// Where its pieces land when drawn at `area`.
    pub fn layout(&self, area: Rect) -> LetterLayout {
        let pad = Letter::pad_x(area.width);
        let y = area.y + gap_rows(self.look, 12.0);
        let head = Rect::new(area.x + pad, y, area.width.saturating_sub(2 * pad), 2).intersection(area);
        let content = (self.is_open() && self.content_rows > 0).then(|| {
            let top = y + 2 + self.body_rows(area.width) - self.content_rows;
            let x = area.x + pad + Letter::indent(area.width);
            Rect::new(
                x,
                top,
                area.right().saturating_sub(pad).saturating_sub(x),
                self.content_rows,
            )
            .intersection(area)
        });
        LetterLayout { head, content }
    }

    /// What the status line says while the head has focus: the attachment mark's name, when files
    /// came along.
    pub fn tip(&self) -> Option<String> {
        (self.focused && self.attached).then(|| self.words.attached.clone())
    }

    /// A key while the head has focus: Enter or Space folds or unfolds a foldable letter, giving
    /// whether it is open now.
    pub fn handle(&self, key: KeyPress) -> Option<bool> {
        (self.foldable && key.is_press() && !key.ctrl && !key.alt).then_some(!self.open)
    }

    /// A press on the head of a foldable letter drawn at `area`: whether it is open now.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<bool> {
        let head = self.layout(area).head;
        (self.foldable && p.kind == PointerKind::Press && head.contains(p.at)).then_some(!self.open)
    }

    /// Whether `at` is on the head drawn at `area`.
    pub fn on_head(&self, area: Rect, at: Position) -> bool {
        self.layout(area).head.contains(at)
    }

    fn ink(&self, piece: &str, or: &str) -> Rgba {
        self.look
            .paint(&format!("letter.base.rest.{piece}"), "ink")
            .unwrap_or_else(|| self.look.color(or))
    }
}

impl Widget for &Letter<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 12 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let open = self.is_open();
        let lay = self.layout(area);
        let head = lay.head;
        let (x, right) = (head.x, head.right());
        let put = |buf: &mut Buffer, x: u16, y: u16, s: &str, st: Style| {
            if y < area.bottom() && x < right {
                buf.set_stringn(x, y, s, (right - x) as usize, st);
            }
        };
        let quiet = |piece: &str| TextRole::Help.style(look).fg(t(self.ink(piece, "muted-foreground")));
        let y = head.y;

        // The picture: the initials on muted, four columns.
        let tile = Style::new().bg(t(look.color("muted"))).fg(t(look.color("foreground")));
        if y < area.bottom() {
            let initials = text::truncate(&self.initials(), 2, "");
            let w = text::width(&initials) as u16;
            buf.set_stringn(x, y, "    ", 4, tile);
            put(buf, x + (4 - w) / 2, y, &initials, tile.add_modifier(Modifier::BOLD));
        }
        let nx = x + 5;
        let room = right.saturating_sub(nx);

        // The name line: the time at its end, the attachment mark a column before it.
        let time_w = text::width(&self.time) as u16;
        let mark_w = if self.attached {
            text::width(glyphs.plus) as u16 + 1
        } else {
            0
        };
        let end_w = (time_w + mark_w).min(room);
        let time_x = right.saturating_sub(time_w);
        put(buf, time_x, y, &self.time, quiet("time"));
        if self.attached {
            put(buf, time_x.saturating_sub(mark_w), y, glyphs.plus, quiet("time"));
        }
        let name_room = room.saturating_sub(end_w + 1) as usize;
        let name = text::truncate(&self.name, name_room, glyphs.ellipsis);
        let name_ink = look
            .paint("letter.base.rest.name", "ink")
            .unwrap_or_else(|| look.color("foreground"));
        put(buf, nx, y, &name, TextRole::Body.style(look).fg(t(name_ink)));
        if open
            && area.width >= ADDRESS_FROM
            && let Some(addr) = &self.address
        {
            let ax = nx + text::width(&name) as u16 + 1;
            let left = (nx + name_room as u16).saturating_sub(ax) as usize;
            if left > 3 {
                put(
                    buf,
                    ax,
                    y,
                    &text::truncate(addr, left, glyphs.ellipsis),
                    quiet("address"),
                );
            }
        }

        // The line under the name: the recipients while open, the snippet while folded.
        let line = if open { self.to_words() } else { self.snippet.clone() };
        if !(open && self.to.is_empty()) {
            put(
                buf,
                nx,
                y + 1,
                &text::truncate(&line, room as usize, glyphs.ellipsis),
                TextRole::Body.style(look).fg(t(self.ink("line", "muted-foreground"))),
            );
        }

        // Keyboard focus on a foldable head: the ring beside both rows, in the padding.
        if self.focused && self.foldable {
            if look.depth() == Depth::None {
                buf.set_style(head, Style::new().add_modifier(Modifier::REVERSED));
            } else {
                let ring = look
                    .ring("letter.base.focus.head", "ring")
                    .unwrap_or_else(|| look.color("ring"));
                for ry in head.y..head.bottom() {
                    if x > area.x {
                        buf[(x - 1, ry)].set_symbol(glyphs.ring_start).set_fg(t(ring));
                    }
                    if right < area.right() {
                        buf[(right, ry)].set_symbol(glyphs.ring_end).set_fg(t(ring));
                    }
                }
            }
        }

        // The body, under the name from 76 columns.
        if open {
            let bx = x + Letter::indent(area.width);
            let body = TextRole::Body.style(look).fg(t(look.color("foreground")));
            let mut by = y + 2 + gap_rows(look, 12.0);
            for (i, para) in self.body_lines(area.width).iter().enumerate() {
                if i > 0 {
                    by += gap_rows(look, 16.0);
                }
                for l in para {
                    put(buf, bx, by, l, body);
                    by += 1;
                }
            }
        }

        // The rule under the letter.
        let ry = area.y + self.height(area.width) - 1;
        if ry < area.bottom() {
            let rule = look
                .paint("letter.base.rest.letter", "rule")
                .unwrap_or_else(|| look.color("border"));
            for rx in area.x..area.right() {
                buf[(rx, ry)].set_symbol(glyphs.rule).set_fg(t(rule));
            }
        }
    }
}
