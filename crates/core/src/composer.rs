//! Composer, from sokkel-design `parts/composer`.
//!
//! Where a message to an assistant is written: a box on the field's ground holding a text that
//! grows with what is typed, the files waiting to go, and the controls: attach, the app's tools and
//! a round Send, which becomes Stop while an answer streams. Stacked, the text is on top and the
//! controls in a row under it; inline, it is one line, a pill, until the text needs a line of its
//! own or files show.
//!
//! In cells (sokkel-tui's reading, proposal c16; the spec's `cells` note has only the mention list,
//! since sokkel-design e5af65b):
//! - The box is drawn in box glyphs in its edge (`border-strong`, `ring` while anything in it has
//!   focus), rounded by `radius-composer`; its ring and shadow are not drawn. Inside it is padded a
//!   column across (12 px; 8 px for the row). Stacked: the files' rows, the text (one row at
//!   least, 240 px read as 13 rows at most, then it scrolls, the caret's line kept in view), then
//!   the controls' row; the pads over and under the text are no rows.
//! - Inline as a pill it is one row inside the box: attach, the text, the tools, Send, a column
//!   apart (6 px). It opens into the stacked box once the text or the placeholder is wider than
//!   the room the controls leave, or breaks a line, or files show; opened, it closes back once the
//!   text fits with a column to spare (`inlineSpare`). The corners' easing is not drawn.
//! - The text wraps between words at the box's width less a column kept for the caret. Grapheme by
//!   grapheme: an emoji typed or pasted takes the columns it measures.
//! - A button is three columns, its glyph padded a column each side: attach a ghost plus (the paper
//!   clip has no cell form; inline the secondary plus), Send the arrow up on `primary`, Stop the
//!   square. Not ready, Send is in its `notReady` faded paint and does nothing. Focus is the ring
//!   in the cell beside each end; without color, reverse video.
//! - A file is a chip one row tall (56 px is one row), its name at most 224 px (27 columns) with its
//!   detail beside it, the two lines of the web in one row: a pad, the
//!   spinner while it uploads, its name in the badge role, its detail or Uploading and its share in
//!   `muted-foreground`, then the remove `x` in the remove's ink, a pad, on the card's ground with its
//!   `border` edge in the pad cells. An image's or a video's picture is the app's (c10): its chip is
//!   a file's. The remove shows always, as on a touch screen: a terminal reports hover rarely.
//!   Files wrap a column apart (8 px), with no blank row between rows.
//!
//! Keys (the spec's `keyboard`): Enter sends while the composer is ready, and does nothing
//! otherwise. A terminal does not report Shift with Enter (only the kitty keyboard protocol does),
//! so the line feed breaks the line: Ctrl+J, the key a terminal sends it by, or a pasted newline.
//! The arrows, Home and End move the caret, Up and Down by drawn lines. Tab and Shift+Tab move
//! through the files, the text, attach, the tools and Send, and hand on past the last
//! ([`ComposerEvent::Ignored`]); Enter, Space, Delete or Backspace on a file removes it (or cancels
//! its upload). The focused control's name is said in the status line ([`Composer::tip`]).
//!
//! With [`Composer::mentions`], the people suggested at the caret as an `@` is typed: the
//! [`crate::mention_list`] both composers share, drawn over everything by
//! [`Composer::render_layer`]. While it is open it takes Down, Up, Home, End, Enter, Tab and
//! Escape; Enter picks and never sends.
//!
//! Left out for now: dictation (the microphone, its strip and failures), the drop overlay and the
//! video dialog.

use crate::chat::{self, Draft, Face, Ring, legible};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::mention_list::{MentionState, Mentions, Took};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, StatefulWidget, Widget};

/// The text's most rows: 240 px at 18 px a row (`textMaxHeight`).
pub const TEXT_MAX_ROWS: u16 = 13;
/// A file chip's name's most columns: 224 px.
const CHIP_MAX_PX: f64 = 224.0;
/// A button's columns.
const BUTTON_COLS: u16 = 3;

/// What a file is, which sets how its chip draws it (`kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttachmentKind {
    Image,
    #[default]
    File,
    Audio,
    Video,
}

/// A file waiting to go.
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub kind: AttachmentKind,
    pub detail: Option<String>,
    pub uploading: bool,
    /// Its upload's share, 0 to 1.
    pub progress: Option<f64>,
}

impl Attachment {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Attachment {
        Attachment {
            id: id.into(),
            name: name.into(),
            kind: AttachmentKind::File,
            detail: None,
            uploading: false,
            progress: None,
        }
    }

    pub fn kind(mut self, kind: AttachmentKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// On its way up, `progress` of it (0 to 1) where known.
    pub fn uploading(mut self, progress: Option<f64>) -> Self {
        self.uploading = true;
        self.progress = progress;
        self
    }
}

/// How the composer lays itself out (`layout`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ComposerLayout {
    #[default]
    Stacked,
    Inline,
}

/// The composer's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposerWords {
    pub placeholder: String,
    pub send: String,
    pub stop: String,
    pub attach: String,
    pub remove: String,
    pub drop: String,
    pub cancel: String,
    pub uploading: String,
    pub waiting: String,
    pub close: String,
}

impl Default for ComposerWords {
    fn default() -> ComposerWords {
        ComposerWords {
            placeholder: "Ask anything".into(),
            send: "Send".into(),
            stop: "Stop".into(),
            attach: "Attach files".into(),
            remove: "Remove".into(),
            drop: "Drop files to attach them".into(),
            cancel: "Cancel upload".into(),
            uploading: "Uploading".into(),
            waiting: "Waiting for files to upload".into(),
            close: "Close".into(),
        }
    }
}

/// Which stop of the composer has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ComposerFocus {
    /// A file's chip, by its index: its remove button.
    File(usize),
    #[default]
    Text,
    Attach,
    /// The app's tools: their keys are the app's.
    Tools,
    Send,
}

/// What the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposerHit {
    Text,
    File(usize),
    Remove(usize),
    Attach,
    Send,
}

/// What a key or the pointer did to the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerEvent {
    /// Not the composer's: Tab past its last stop, a key a tool answers.
    Ignored,
    Moved,
    /// The text changed (`onChange`).
    Edited,
    /// Enter or Send while ready (`onSend`), with the text. The app clears it
    /// ([`ComposerState::clear`]) once it has it.
    Send(String),
    /// Stop while busy (`onStop`).
    Stop,
    /// Attach pressed (`onAttach`): the app offers its files.
    Attach,
    /// A file's remove pressed (`onRemove`), by its id.
    Remove(String),
    /// An uploading file's cancel pressed (`onCancel`), by its id.
    Cancel(String),
}

/// What lives between frames: the text, the caret, focus, and where things were drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComposerState {
    draft: Draft,
    pub focus: ComposerFocus,
    pub hover: Option<ComposerHit>,
    /// Focus was reached by the keyboard: the ring shows.
    pub keyboard: bool,
    /// An inline composer has opened into the box.
    opened: bool,
    cursor_at: Option<Position>,
    hits: Vec<(ComposerHit, Rect)>,
    tools: Option<Rect>,
    /// The mention list's query, choice and place.
    pub mentions: MentionState,
}

impl ComposerState {
    pub fn new(value: impl Into<String>) -> ComposerState {
        ComposerState {
            draft: Draft::new(value),
            ..ComposerState::default()
        }
    }

    pub fn value(&self) -> &str {
        &self.draft.value
    }

    pub fn set_value(&mut self, value: impl Into<String>) {
        self.draft.set(value);
    }

    /// The text emptied, as after a send.
    pub fn clear(&mut self) {
        self.draft.set("");
    }

    /// The caret, a byte offset into the text.
    pub fn cursor(&self) -> usize {
        self.draft.cursor
    }

    /// Where the terminal's cursor goes while the text has focus.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// Where the app draws its tools, from the last frame.
    pub fn tools_area(&self) -> Option<Rect> {
        self.tools
    }
}

/// Where everything stands in a composer drawn at an area.
#[derive(Debug, Clone, Default)]
struct Placed {
    pill: bool,
    files: Vec<Rect>,
    text: Rect,
    attach: Option<Rect>,
    tools: Option<Rect>,
    send: Rect,
}

/// A composer. Build it each frame; draw it with its [`ComposerState`].
#[derive(Debug, Clone)]
pub struct Composer<'a> {
    look: &'a Look,
    attachments: Vec<Attachment>,
    attach: bool,
    tools: u16,
    busy: bool,
    stop: bool,
    cancel: bool,
    layout: ComposerLayout,
    disabled: bool,
    focused: bool,
    spinner_ms: u64,
    words: ComposerWords,
    mentions: Option<Mentions>,
}

impl<'a> Composer<'a> {
    pub fn new(look: &'a Look) -> Composer<'a> {
        Composer {
            look,
            attachments: Vec::new(),
            attach: false,
            tools: 0,
            busy: false,
            stop: false,
            cancel: false,
            layout: ComposerLayout::Stacked,
            disabled: false,
            focused: false,
            spinner_ms: 0,
            words: ComposerWords::default(),
            mentions: None,
        }
    }

    /// Suggests people at the caret as an `@` is typed (`mentions`), drawn by
    /// [`Composer::render_layer`].
    pub fn mentions(mut self, mentions: Mentions) -> Self {
        self.mentions = Some(mentions);
        self
    }

    pub fn attachments(mut self, files: impl IntoIterator<Item = Attachment>) -> Self {
        self.attachments = files.into_iter().collect();
        self
    }

    /// Offers attach (`onAttach`).
    pub fn attach(mut self, on: bool) -> Self {
        self.attach = on;
        self
    }

    /// Room for the app's tools after attach, in columns; it draws them in
    /// [`ComposerState::tools_area`].
    pub fn tools(mut self, columns: u16) -> Self {
        self.tools = columns;
        self
    }

    /// An answer is streaming (`busy`): Send becomes Stop with [`Composer::stop`], or stays shut.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Offers Stop while busy (`onStop`).
    pub fn stop(mut self, on: bool) -> Self {
        self.stop = on;
        self
    }

    /// An uploading file can be cancelled (`onCancel`).
    pub fn cancel(mut self, on: bool) -> Self {
        self.cancel = on;
        self
    }

    pub fn layout(mut self, layout: ComposerLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Focus is inside the box (`within`): its edge in ring.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// The spinner's frame for uploading files, after `elapsed_ms`.
    pub fn elapsed(mut self, elapsed_ms: u64) -> Self {
        self.spinner_ms = elapsed_ms;
        self
    }

    pub fn words(mut self, words: ComposerWords) -> Self {
        self.words = words;
        self
    }

    fn uploading(&self) -> bool {
        self.attachments.iter().any(|a| a.uploading)
    }

    /// Ready to send: something written or a file, none uploading, not busy, not disabled.
    pub fn ready(&self, state: &ComposerState) -> bool {
        (!state.draft.is_blank() || !self.attachments.is_empty()) && !self.uploading() && !self.busy && !self.disabled
    }

    fn shows_stop(&self) -> bool {
        self.busy && self.stop
    }

    /// Send's name: Send, Stop while busy, or Waiting for files to upload.
    pub fn send_words(&self) -> &str {
        if self.shows_stop() {
            &self.words.stop
        } else if self.uploading() {
            &self.words.waiting
        } else {
            &self.words.send
        }
    }

    /// A file's detail as its chip says it: Uploading and its share while it uploads, apart by a
    /// dot (`Uploading · 40%`): the `grid-dot` glyph, `.` in ASCII, until glyphs.json has a
    /// separator of its own.
    fn detail(&self, a: &Attachment) -> Option<String> {
        if a.uploading {
            return Some(match a.progress {
                Some(p) => format!(
                    "{} {} {}%",
                    self.words.uploading,
                    self.look.glyphs().dot,
                    (p.clamp(0.0, 1.0) * 100.0).round()
                ),
                None => self.words.uploading.clone(),
            });
        }
        a.detail.clone()
    }

    /// Whether a file shows its remove: always, unless it uploads with no cancel.
    fn removable(&self, a: &Attachment) -> bool {
        !a.uploading || self.cancel
    }

    /// A chip's columns: the name at most 224 px, its detail beside it (the web's two lines in one
    /// row), the spinner and the remove.
    fn chip_width(&self, a: &Attachment) -> u16 {
        let mut w = 2 + text::width(&a.name).min(crate::cells::cols(CHIP_MAX_PX) as usize);
        if a.uploading {
            w += 2;
        }
        if let Some(d) = self.detail(a) {
            w += 1 + text::width(&d);
        }
        if self.removable(a) {
            w += 2;
        }
        w as u16
    }

    /// The chips' rows and places in `width` columns: each its row, column and width.
    fn place_files(&self, width: u16) -> Vec<(u16, u16, u16)> {
        let (mut row, mut x) = (0u16, 0u16);
        let mut out = Vec::new();
        for a in &self.attachments {
            let w = self.chip_width(a).min(width);
            if x > 0 && x + 1 + w > width {
                row += 1;
                x = 0;
            }
            let at = if x == 0 { 0 } else { x + 1 };
            out.push((row, at, w));
            x = at + w;
        }
        out
    }

    /// The room an inline pill leaves its text in a box `width` wide.
    fn pill_room(&self, width: u16) -> u16 {
        let tools = if self.tools > 0 { self.tools + 1 } else { 0 };
        let attach = if self.attach { BUTTON_COLS + 1 } else { 0 };
        width.saturating_sub(4 + attach + tools + 1 + BUTTON_COLS)
    }

    /// Whether an inline composer stands as a pill at `width`.
    fn pill(&self, state: &ComposerState, width: u16) -> bool {
        if self.layout != ComposerLayout::Inline || !self.attachments.is_empty() || state.draft.value.contains('\n') {
            return false;
        }
        let shown = if state.draft.value.is_empty() {
            &self.words.placeholder
        } else {
            &state.draft.value
        };
        let spare = u16::from(state.opened);
        (text::width(shown) as u16) + spare < self.pill_room(width)
    }

    fn place(&self, area: Rect, state: &ComposerState) -> Placed {
        let inner_x = area.x + 2;
        let inner_w = area.width.saturating_sub(4);
        let mut p = Placed {
            pill: self.pill(state, area.width),
            ..Placed::default()
        };
        if p.pill {
            let y = area.y + 1;
            let mut x = inner_x;
            if self.attach {
                p.attach = Some(Rect::new(x, y, BUTTON_COLS, 1));
                x += BUTTON_COLS + 1;
            }
            let room = self.pill_room(area.width);
            p.text = Rect::new(x, y, room, 1);
            x += room + 1;
            if self.tools > 0 {
                p.tools = Some(Rect::new(x, y, self.tools, 1));
            }
            p.send = Rect::new(area.right().saturating_sub(2 + BUTTON_COLS), y, BUTTON_COLS, 1);
            return p;
        }
        let mut y = area.y + 1;
        let files = self.place_files(inner_w);
        for &(row, at, w) in &files {
            p.files.push(Rect::new(inner_x + at, y + row, w, 1));
        }
        y += files.last().map_or(0, |&(r, _, _)| r + 1);
        let rows = state.draft.rows(inner_w, 1, TEXT_MAX_ROWS);
        p.text = Rect::new(inner_x, y, inner_w, rows);
        y += rows;
        let mut x = area.x + 2;
        if self.attach {
            p.attach = Some(Rect::new(x, y, BUTTON_COLS, 1));
            x += BUTTON_COLS + 1;
        }
        if self.tools > 0 {
            p.tools = Some(Rect::new(x, y, self.tools.min(inner_w), 1));
        }
        p.send = Rect::new(area.right().saturating_sub(2 + BUTTON_COLS), y, BUTTON_COLS, 1);
        p
    }

    /// Its rows at `width` columns: the box's edges, the files, the text and the row; a pill's
    /// three.
    pub fn height(&self, width: u16, state: &ComposerState) -> u16 {
        if self.pill(state, width) {
            return 3;
        }
        let inner_w = width.saturating_sub(4);
        let files = self.place_files(inner_w).last().map_or(0, |&(r, _, _)| r + 1);
        2 + files + state.draft.rows(inner_w, 1, TEXT_MAX_ROWS) + 1
    }

    /// The stops in Tab's order.
    fn stops(&self) -> Vec<ComposerFocus> {
        let mut s: Vec<ComposerFocus> = (0..self.attachments.len())
            .filter(|&k| self.removable(&self.attachments[k]))
            .map(ComposerFocus::File)
            .collect();
        s.push(ComposerFocus::Text);
        if self.attach {
            s.push(ComposerFocus::Attach);
        }
        if self.tools > 0 {
            s.push(ComposerFocus::Tools);
        }
        s.push(ComposerFocus::Send);
        s
    }

    fn remove(&self, k: usize) -> ComposerEvent {
        match self.attachments.get(k) {
            Some(a) if a.uploading && self.cancel => ComposerEvent::Cancel(a.id.clone()),
            Some(a) if !a.uploading => ComposerEvent::Remove(a.id.clone()),
            _ => ComposerEvent::Ignored,
        }
    }

    fn send(&self, state: &ComposerState) -> ComposerEvent {
        if self.shows_stop() {
            ComposerEvent::Stop
        } else if self.ready(state) {
            ComposerEvent::Send(state.draft.value.clone())
        } else {
            ComposerEvent::Ignored
        }
    }

    /// Answer a key while focus is in the composer.
    pub fn handle(&self, state: &mut ComposerState, key: KeyPress) -> ComposerEvent {
        if key.alt || self.disabled {
            return ComposerEvent::Ignored;
        }
        state.keyboard = true;
        if state.focus == ComposerFocus::Text
            && let Some(m) = &self.mentions
        {
            match m.key(&mut state.mentions, &mut state.draft, key) {
                Took::No => {}
                Took::Edited => return ComposerEvent::Edited,
                _ => return ComposerEvent::Moved,
            }
        }
        if let Key::Tab | Key::BackTab = key.key
            && !key.ctrl
        {
            let stops = self.stops();
            let at = stops.iter().position(|&s| s == state.focus);
            let to = match (at, key.key) {
                (Some(a), Key::Tab) => stops.get(a + 1),
                (Some(a), _) => a.checked_sub(1).and_then(|a| stops.get(a)),
                (None, _) => stops.iter().find(|&&s| s == ComposerFocus::Text),
            };
            return match to {
                Some(&s) => {
                    state.focus = s;
                    ComposerEvent::Moved
                }
                None => ComposerEvent::Ignored,
            };
        }
        match state.focus {
            ComposerFocus::File(k) => match key.key {
                Key::Enter | Key::Char(' ') | Key::Delete | Key::Backspace if !key.ctrl => self.remove(k),
                _ => ComposerEvent::Ignored,
            },
            ComposerFocus::Attach if key.is_press() => ComposerEvent::Attach,
            ComposerFocus::Send if key.is_press() => self.send(state),
            ComposerFocus::Attach | ComposerFocus::Send | ComposerFocus::Tools => ComposerEvent::Ignored,
            ComposerFocus::Text => {
                let ev = self.edit(state, key);
                self.follow(state);
                ev
            }
        }
    }

    /// The mention list follows the text and the caret.
    fn follow(&self, state: &mut ComposerState) {
        if let Some(m) = &self.mentions {
            m.follow(&mut state.mentions, &state.draft);
        }
    }

    fn edit(&self, state: &mut ComposerState, key: KeyPress) -> ComposerEvent {
        if key.is(Key::Enter) {
            return self.send_text(state);
        }
        let d = &mut state.draft;
        let edited = |on: bool| {
            if on {
                ComposerEvent::Edited
            } else {
                ComposerEvent::Ignored
            }
        };
        let moved = |on: bool| {
            if on {
                ComposerEvent::Moved
            } else {
                ComposerEvent::Ignored
            }
        };
        if key.ctrl {
            // The line feed: what a terminal sends for Ctrl+J.
            return match key.key {
                Key::Char('j') | Key::Enter => edited(d.insert("\n")),
                _ => ComposerEvent::Ignored,
            };
        }
        match key.key {
            Key::Char('\n') => edited(d.insert("\n")),
            Key::Char(c) => {
                let mut b = [0u8; 4];
                edited(d.insert(c.encode_utf8(&mut b)))
            }
            Key::Backspace => edited(d.backspace()),
            Key::Delete => edited(d.delete()),
            Key::Left => moved(d.left()),
            Key::Right => moved(d.right()),
            Key::Up => moved(d.vertical(-1)),
            Key::Down => moved(d.vertical(1)),
            Key::Home => moved(d.line_end(false)),
            Key::End => moved(d.line_end(true)),
            _ => ComposerEvent::Ignored,
        }
    }

    fn send_text(&self, state: &ComposerState) -> ComposerEvent {
        if self.ready(state) {
            ComposerEvent::Send(state.draft.value.clone())
        } else {
            ComposerEvent::Ignored
        }
    }

    /// Text pasted at the caret, its newlines kept.
    pub fn paste(&self, state: &mut ComposerState, words: &str) -> ComposerEvent {
        if self.disabled || state.focus != ComposerFocus::Text {
            return ComposerEvent::Ignored;
        }
        if state.draft.insert(words) {
            self.follow(state);
            ComposerEvent::Edited
        } else {
            ComposerEvent::Ignored
        }
    }

    /// A pointer event, where the composer was last drawn.
    pub fn pointer(&self, state: &mut ComposerState, p: Pointer) -> ComposerEvent {
        if self.disabled {
            return ComposerEvent::Ignored;
        }
        if let Some(m) = &self.mentions {
            match m.pointer(&mut state.mentions, &mut state.draft, p) {
                Took::No => {}
                Took::Edited => {
                    state.focus = ComposerFocus::Text;
                    return ComposerEvent::Edited;
                }
                Took::Moved => return ComposerEvent::Moved,
                _ => return ComposerEvent::Ignored,
            }
        }
        let hit = state.hits.iter().rev().find(|(_, r)| r.contains(p.at)).map(|(h, _)| *h);
        match p.kind {
            PointerKind::Move => {
                if state.hover == hit {
                    return ComposerEvent::Ignored;
                }
                state.hover = hit;
                ComposerEvent::Moved
            }
            PointerKind::Press => {
                state.keyboard = false;
                match hit {
                    Some(ComposerHit::Text) | Some(ComposerHit::File(_)) => {
                        state.focus = ComposerFocus::Text;
                        ComposerEvent::Moved
                    }
                    Some(ComposerHit::Remove(k)) => self.remove(k),
                    Some(ComposerHit::Attach) => {
                        state.focus = ComposerFocus::Attach;
                        ComposerEvent::Attach
                    }
                    Some(ComposerHit::Send) => {
                        state.focus = ComposerFocus::Send;
                        self.send(state)
                    }
                    None => ComposerEvent::Ignored,
                }
            }
            _ => ComposerEvent::Ignored,
        }
    }

    /// What the status line says for the control with focus: its name; a file's remove or cancel
    /// and its name.
    pub fn tip(&self, state: &ComposerState) -> Option<String> {
        if !self.focused {
            return None;
        }
        match state.focus {
            ComposerFocus::File(k) => self.attachments.get(k).map(|a| {
                let verb = if a.uploading {
                    &self.words.cancel
                } else {
                    &self.words.remove
                };
                match self.detail(a) {
                    Some(d) => format!("{verb} {}  {d}", a.name),
                    None => format!("{verb} {}", a.name),
                }
            }),
            ComposerFocus::Attach => Some(self.words.attach.clone()),
            ComposerFocus::Send => Some(self.send_words().to_string()),
            ComposerFocus::Text => self.mentions.as_ref().and_then(|m| m.tip(&state.mentions)),
            _ => None,
        }
    }

    /// Draw the mention list over everything, last, at the caret where the composer was drawn
    /// this frame, inside `window`.
    pub fn render_layer(&self, window: Rect, buf: &mut Buffer, state: &mut ComposerState) {
        if let Some(m) = &self.mentions {
            m.render(self.look, window, buf, &mut state.mentions, &state.draft);
        }
    }

    /// A button's face: attach, Send or Stop.
    fn button_face(&self, which: ComposerHit, state: &ComposerState, pill: bool) -> Face {
        let look = self.look;
        let hovered = state.hover == Some(which) && !self.disabled;
        let fg = look.color("foreground");
        match which {
            ComposerHit::Attach => {
                let key = if pill {
                    format!("button.secondary.{}.container", if hovered { "hover" } else { "rest" })
                } else if hovered {
                    "composer.base.hover.attach".into()
                } else {
                    "button.ghost.rest.container".into()
                };
                if self.disabled {
                    return Face {
                        ground: look.faded(&key, "ground").filter(|_| pill),
                        ink: look.faded(&key, "ink").unwrap_or(fg),
                        edge: None,
                    };
                }
                Face {
                    ground: if pill || hovered {
                        look.paint(&key, "ground")
                    } else {
                        None
                    },
                    ink: look.paint(&key, "ink").unwrap_or(fg),
                    edge: None,
                }
            }
            _ => {
                if self.shows_stop() && !pill {
                    let key = "composer.base.rest.stop";
                    return Face {
                        ground: look.paint(key, "ground"),
                        ink: look.paint(key, "ink").unwrap_or(fg),
                        edge: None,
                    };
                }
                let key = if hovered && (self.ready(state) || self.shows_stop()) {
                    "composer.base.hover.send"
                } else {
                    "composer.base.rest.send"
                };
                if !self.ready(state) && !self.shows_stop() {
                    return Face {
                        ground: look.faded_as(key, "ground", "notReady"),
                        ink: look.faded_as(key, "ink", "notReady").unwrap_or(fg),
                        edge: None,
                    };
                }
                Face {
                    ground: look.paint(key, "ground"),
                    ink: look.paint(key, "ink").unwrap_or(fg),
                    edge: None,
                }
            }
        }
    }
}

impl StatefulWidget for &Composer<'_> {
    type State = ComposerState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ComposerState) {
        let area = area.intersection(buf.area);
        state.hits.clear();
        state.cursor_at = None;
        state.tools = None;
        state.mentions.place(Rect::default(), Rect::default(), false);
        if area.width < 12 || area.height < 3 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let h = self.height(area.width, state).min(area.height);
        let area = Rect::new(area.x, area.y, area.width, h);
        let p = self.place(area, state);
        state.opened = self.layout == ComposerLayout::Inline && !p.pill;

        // The box.
        let key = if self.focused && !self.disabled {
            "composer.base.within.box"
        } else {
            "composer.base.rest.box"
        };
        let get = |f: &str| {
            if self.disabled {
                look.faded(key, f).or_else(|| look.paint(key, f))
            } else {
                look.paint(key, f)
            }
        };
        let field = get("ground").unwrap_or_else(|| look.color("background"));
        let edge = get("edge").unwrap_or_else(|| look.color("border-strong"));
        let block = Block::new()
            .borders(Borders::ALL)
            .border_set(look.border_set("radius-composer"))
            .border_style(Style::new().fg(t(edge)).bg(t(look.color("background"))));
        let inner = block.inner(area);
        block.render(area, buf);
        buf.set_style(inner, Style::new().bg(t(field)));
        for y in inner.top()..inner.bottom() {
            for x in inner.left()..inner.right() {
                buf[(x, y)].set_symbol(" ");
            }
        }

        // The files.
        let card = look.paint("composer.base.rest.fileChip", "ground").unwrap_or(field);
        let card_edge = look.paint("composer.base.rest.fileChip", "edge");
        let quiet = look.color("muted-foreground");
        let ink = look.color("foreground");
        for (k, (a, &r)) in self.attachments.iter().zip(&p.files).enumerate() {
            if r.y >= inner.bottom() {
                break;
            }
            let focused = state.focus == ComposerFocus::File(k) && state.keyboard && self.focused;
            let ring = focused.then(|| Ring::Outside(look.color("ring")));
            let face = Face {
                ground: Some(card),
                ink,
                edge: card_edge,
            };
            chat::control(look, buf, r.x, r.y, r.width, "", Style::new(), face, ring);
            let mut x = r.x + 1;
            let end = r.right().saturating_sub(1);
            let rm = self.removable(a);
            let words_end = end.saturating_sub(if rm { 2 } else { 0 });
            if a.uploading {
                buf[(x, r.y)]
                    .set_symbol(look.spinner_frame(self.spinner_ms))
                    .set_style(legible(look, Some(card), quiet));
                x += 2;
            }
            let detail = self.detail(a);
            let detail_w = detail.as_ref().map_or(0, |d| text::width(d) as u16 + 1);
            let name_room = words_end.saturating_sub(x + detail_w.min(words_end.saturating_sub(x) / 2));
            let name = text::truncate(&a.name, name_room as usize, glyphs.ellipsis);
            let st = TextRole::Badge.style(look).patch(legible(look, Some(card), ink));
            x += chat::put(buf, x, r.y, &name, name_room, st);
            if let Some(d) = detail {
                let room = words_end.saturating_sub(x + 1);
                let d = text::truncate(&d, room as usize, glyphs.ellipsis);
                let st = TextRole::Help.style(look).patch(legible(look, Some(card), quiet));
                chat::put(buf, x + 1, r.y, &d, room, st);
            }
            if rm {
                let rk = if state.hover == Some(ComposerHit::Remove(k)) {
                    "composer.base.hover.remove"
                } else {
                    "composer.base.rest.remove"
                };
                let rink = look.paint(rk, "ink").unwrap_or(quiet);
                let rx = end.saturating_sub(1);
                buf[(rx, r.y)]
                    .set_symbol(glyphs.close)
                    .set_style(legible(look, Some(card), rink));
                state.hits.push((ComposerHit::Remove(k), Rect::new(rx, r.y, 1, 1)));
            }
            state.hits.push((ComposerHit::File(k), r));
        }

        // The text.
        let placeholder_ink = look.paint("composer.base.rest.text", "placeholder").unwrap_or(quiet);
        let body = TextRole::Body.style(look);
        let text_focus = state.focus == ComposerFocus::Text && self.focused && !self.disabled;
        let text_ink = if self.disabled { placeholder_ink } else { ink };
        let at = state.draft.render(
            buf,
            p.text,
            body.patch(legible(look, Some(field), text_ink)),
            Some((
                &self.words.placeholder,
                body.patch(legible(look, Some(field), placeholder_ink)),
            )),
            text_focus,
        );
        state.cursor_at = at;
        state.mentions.place(area, p.text, text_focus);
        state.hits.push((ComposerHit::Text, p.text));

        // The controls.
        let ring = |on: bool| {
            on.then(|| {
                Ring::Outside(
                    look.ring("button.default.focus.container", "outline")
                        .unwrap_or_else(|| look.color("ring")),
                )
            })
        };
        let kb = state.keyboard && self.focused;
        if let Some(r) = p.attach {
            let glyph = glyphs.plus;
            let face = self.button_face(ComposerHit::Attach, state, p.pill);
            let focus = ring(kb && state.focus == ComposerFocus::Attach);
            chat::control(look, buf, r.x, r.y, r.width, glyph, Style::new(), face, focus);
            state.hits.push((ComposerHit::Attach, r));
        }
        state.tools = p.tools;
        let glyph = if self.shows_stop() {
            glyphs.stop
        } else {
            glyphs.arrow_up
        };
        let face = self.button_face(ComposerHit::Send, state, p.pill);
        let focus = ring(kb && state.focus == ComposerFocus::Send);
        chat::control(
            look,
            buf,
            p.send.x,
            p.send.y,
            p.send.width,
            glyph,
            Style::new(),
            face,
            focus,
        );
        state.hits.push((ComposerHit::Send, p.send));
    }
}
