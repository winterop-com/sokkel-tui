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
//!   a file's. A recording's is a file's too, its duration (m:ss) its detail where it has none
//!   ([`Attachment::duration`]); no waveform, which on the web is the player's scrubber and here
//!   would be a control that does nothing. The remove shows always, as on a touch screen: a terminal reports hover rarely.
//!   Files wrap a column apart (8 px), with no blank row between rows.
//!
//! - A note (`note`, proposal c63) is the help role in `muted-foreground` under the controls'
//!   row, inside the box, wrapping at its width; inline it opens the pill.
//! - Context (`context`, as its cells note reads it from proposal c63): parts/chip's one-row chips
//!   at `sm` in the info tone, the icon before the label, cut with the ellipsis, a column apart and
//!   wrapping, in rows over the files and the text. With `onRemoveContext`
//!   ([`Composer::remove_context`]) each ends in its `x` and is one Tab stop, before the files:
//!   Enter, Space, Delete or Backspace on it, or a press on its `x`, is
//!   [`ComposerEvent::RemoveContext`]; without it the chips take no focus. Inline, any opens the
//!   pill into the box.
//!
//! Keys (the spec's `keyboard`): Enter sends while the composer is ready, and does nothing
//! otherwise. A terminal does not report Shift with Enter (only the kitty keyboard protocol does),
//! so the line feed breaks the line: Ctrl+J, the key a terminal sends it by, or a pasted newline.
//! The arrows, Home and End move the caret, Up and Down by drawn lines. Tab and Shift+Tab move
//! through the files, the text, attach, the tools, the microphone and Send, and hand on past the
//! last ([`ComposerEvent::Ignored`]); Enter, Space, Delete or Backspace on a file removes it (or
//! cancels its upload), Enter and Space on a video play it. The focused control's name is said in
//! the status line ([`Composer::tip`]).
//!
//! With [`Composer::mentions`], the people suggested at the caret as an `@` is typed: the
//! [`crate::mention_list`] both composers share, drawn over everything by
//! [`Composer::render_layer`]. While it is open it takes Down, Up, Home, End, Enter, Tab and
//! Escape; Enter picks and never sends.
//!
//! As proposal c37 reads the rest of the spec in cells:
//! - **The drop.** Files dragged onto a terminal arrive as a paste of their paths. With attach
//!   offered, a paste of nothing but paths to files that exist (one per line or apart by spaces,
//!   shell-escaped, quoted, `file://` or `~/`) is the drop: the files `accept` takes and the rest
//!   it refuses, heard together as [`ComposerEvent::Files`] (`onAttach`, `onRefuse`), never typed.
//!   A terminal reports no drag over it, so the `over` state and the drop overlay are not drawn;
//!   the overlay's words are said in the status line with attach's name instead, where a reader
//!   learns that a drop works.
//! - **Dictation** is the app's ([`Composer::dictation`]): the renderer has no microphone, so the
//!   app hears and says where it stands ([`Dictation`]). The microphone a three-column ghost button
//!   before Send, a secondary check while it hears, shut while it transcribes; attach gives way to
//!   the dictation's cancel; the strip in the tools' place one row (32 px): the `critical` mark,
//!   the voice's level in `spark-levels` in `primary` (the latest at the end) or the words heard in
//!   `muted-foreground` (cut at their start so the latest stay in view), the time at the end in
//!   `muted-foreground`; transcribing, the spinner and its word. A failure is the circled alert and
//!   its words in `critical-ink` at the help role on rows of their own over the controls, wrapping;
//!   the words are the catalog's (`composerDictation.refused`, `missing`, `failed`) or the app's. Escape cancels a dictation that
//!   hears or transcribes, or clears its failure; Send waits while one runs. The mark does not
//!   pulse: an opacity has no cell form.
//! - **The video dialog.** A video's picture is the app's (c10): its chip is a file's with `play`
//!   before its name, `player.play` and the name said on focus; pressed (Enter, Space or the pointer) it opens a `lg` dialog titled by
//!   its name, closed by `close` and Escape, its body a 16:9 room handed back for the app's video
//!   ([`Composer::render_player`]).

use crate::cells::Width;
use crate::chat::{self, Draft, Face, Ring, legible};
use crate::detections::{Picture, Share};
use crate::dialog::{Dialog, DialogEvent, DialogFocus, DialogWidth, DialogWords};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Look, Rgba};
use crate::mention_list::{MentionState, Mentions, Took};
use crate::message_composer::MessageFile;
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

/// What the message is about (`context`): the object chosen, a file open. A chip over the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposerContext {
    pub id: String,
    pub label: String,
    /// A glyph before the label.
    pub icon: Option<String>,
}

impl ComposerContext {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> ComposerContext {
        ComposerContext {
            id: id.into(),
            label: label.into(),
            icon: None,
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }
}

/// A file waiting to go.
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub kind: AttachmentKind,
    pub detail: Option<String>,
    /// A recording's length in seconds: said as m:ss in its detail's place where it has none.
    pub duration: Option<u64>,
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
            duration: None,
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

    /// A recording's length in seconds, its detail (m:ss) where it has none.
    pub fn duration(mut self, seconds: u64) -> Self {
        self.duration = Some(seconds);
        self
    }

    /// On its way up, `progress` of it (0 to 1) where known.
    pub fn uploading(mut self, progress: Option<f64>) -> Self {
        self.uploading = true;
        self.progress = progress;
        self
    }

    /// A file a drop brought ([`ComposerEvent::Files`]): its path its id, its kind by its name's
    /// type, its type and size its detail (`PNG, 24 KB`).
    pub fn from_file(file: &MessageFile) -> Attachment {
        let kind = match media_type(&file.name).and_then(|t| t.split('/').next()) {
            Some("image") => AttachmentKind::Image,
            Some("audio") => AttachmentKind::Audio,
            Some("video") => AttachmentKind::Video,
            _ => AttachmentKind::File,
        };
        Attachment::new(
            file.path.clone().unwrap_or_else(|| file.name.clone()),
            file.name.clone(),
        )
        .kind(kind)
        .detail(file.detail())
    }
}

/// The media type a file's name says, for an `accept` list's `type/*` and `type/subtype`: a
/// terminal hands over a path, not a type, so the common types by their names' ends.
fn media_type(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "opus" => "audio/opus",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "txt" | "log" => "text/plain",
        "csv" => "text/csv",
        "md" => "text/markdown",
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        _ => return None,
    })
}

/// Whether a file by `name` is one an `accept` list takes, as the web's accept attribute reads it:
/// `.csv` by its name's end, `image/*` and `text/csv` by the type its name says. An empty list
/// takes every file.
pub fn accepts(name: &str, accept: &str) -> bool {
    let list: Vec<String> = accept
        .split(',')
        .map(|p| p.trim().to_ascii_lowercase())
        .filter(|p| !p.is_empty())
        .collect();
    if list.is_empty() {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    let ty = media_type(name);
    list.iter().any(|p| {
        if p.starts_with('.') {
            lower.ends_with(p.as_str())
        } else if let Some(family) = p.strip_suffix("/*") {
            ty.is_some_and(|t| t.split('/').next() == Some(family))
        } else {
            ty == Some(p.as_str())
        }
    })
}

/// Why a dictation failed (`dictation.refused`, `missing`, `failed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictationProblem {
    /// The microphone was not allowed.
    Refused,
    /// There is no microphone.
    Missing,
    /// What was said could not be turned into text.
    Failed,
}

/// Where the app's dictation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DictationPhase {
    #[default]
    Idle,
    /// Hearing: the strip in the tools' place, the microphone a check that finishes.
    Recording,
    /// Turning what it heard into text: the spinner, the microphone shut.
    Transcribing,
    /// Failed: why, on a line over the controls, until the next press or Escape.
    Failed(DictationProblem),
}

/// The app's dictation as the composer draws it (`dictation`): the renderer has no microphone, so
/// the app hears and turns speech into text, and says here where it stands. It puts what it
/// heard in with [`ComposerState::insert_transcript`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dictation {
    pub phase: DictationPhase,
    /// How long it has heard, in seconds.
    pub seconds: u64,
    /// The words heard so far, where the app's recognition gives them as it hears.
    pub heard: Option<String>,
    /// The voice's level, 0 to 1, oldest first: the latest drawn at the strip's end.
    pub levels: Vec<f64>,
}

impl Dictation {
    /// Offered, waiting for the microphone to be pressed.
    pub fn idle() -> Dictation {
        Dictation::default()
    }

    /// Hearing, for `seconds` so far.
    pub fn recording(seconds: u64) -> Dictation {
        Dictation {
            phase: DictationPhase::Recording,
            seconds,
            ..Dictation::default()
        }
    }

    pub fn transcribing() -> Dictation {
        Dictation {
            phase: DictationPhase::Transcribing,
            ..Dictation::default()
        }
    }

    pub fn failed(problem: DictationProblem) -> Dictation {
        Dictation {
            phase: DictationPhase::Failed(problem),
            ..Dictation::default()
        }
    }

    /// The words heard so far, in the level's place.
    pub fn heard(mut self, words: impl Into<String>) -> Self {
        self.heard = Some(words.into());
        self
    }

    /// The voice's level, 0 to 1, oldest first.
    pub fn levels(mut self, levels: impl IntoIterator<Item = f64>) -> Self {
        self.levels = levels.into_iter().collect();
        self
    }

    /// Hearing or transcribing: Send waits, attach is the cancel.
    fn hearing(&self) -> bool {
        matches!(self.phase, DictationPhase::Recording | DictationPhase::Transcribing)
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
    /// A video's chip, said with the file's name on focus: `player.play`, keyed by the video
    /// player's own message (`videoPlayer.play`).
    pub play: String,
    /// The `dictation.*` words.
    pub dictation: DictationWords,
}

/// The dictation's words (`dictation.*`), with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictationWords {
    pub dictate: String,
    pub finish: String,
    pub cancel: String,
    pub recording: String,
    pub transcribing: String,
    pub level: String,
    pub refused: String,
    pub missing: String,
    pub failed: String,
}

impl Default for DictationWords {
    fn default() -> DictationWords {
        DictationWords {
            dictate: "Dictate".into(),
            finish: "Finish dictating".into(),
            cancel: "Cancel dictation".into(),
            recording: "Listening".into(),
            transcribing: "Transcribing".into(),
            level: "Voice level".into(),
            refused: "The microphone is not allowed. Allow it to dictate.".into(),
            missing: "No microphone was found.".into(),
            failed: "What was said could not be turned into text. Try again.".into(),
        }
    }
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
            play: "Play".into(),
            dictation: DictationWords::default(),
        }
    }
}

/// Which stop of the composer has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ComposerFocus {
    /// A context chip, by its index: its remove button.
    Context(usize),
    /// A file's chip, by its index: its remove button.
    File(usize),
    #[default]
    Text,
    Attach,
    /// The app's tools: their keys are the app's.
    Tools,
    /// The microphone (`dictate`).
    Dictate,
    Send,
}

/// What the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposerHit {
    Text,
    Context(usize),
    ContextRemove(usize),
    File(usize),
    Remove(usize),
    Attach,
    Dictate,
    Send,
}

/// What a key or the pointer did to the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerEvent {
    /// Not the composer's: Tab past its last stop, a key a tool answers.
    Ignored,
    Moved,
    /// The text changed (`onValueChange`).
    ValueChange,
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
    /// A context chip's remove pressed (`onRemoveContext`), by its id.
    RemoveContext(String),
    /// A paste of nothing but paths to files that exist, the terminal's drop: the files `accept`
    /// takes (`onAttach`; [`Attachment::from_file`] makes each a chip) and the rest (`onRefuse`).
    Files {
        taken: Vec<MessageFile>,
        refused: Vec<MessageFile>,
    },
    /// The microphone pressed: the app starts hearing.
    Dictate,
    /// The check pressed while hearing: the app stops and turns what it heard into text.
    FinishDictating,
    /// The dictation's cancel pressed, or Escape while it hears, transcribes or has failed: the
    /// app drops what it heard, or the failure.
    CancelDictation,
    /// A video's chip pressed, by its id: its dialog opened ([`Composer::render_player`]), the app
    /// plays it there.
    Play(String),
    /// The video's dialog closed, by the video's id: the app stops it.
    ClosePlayer(String),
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
    /// The video playing in its dialog, by its id.
    pub playing: Option<String>,
    /// The dialog's close has focus.
    player_close: bool,
    /// The window the dialog stood in and its box, from the last frame.
    player_at: Option<(Rect, Rect)>,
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

    /// What a dictation heard, put in at the caret with a space kept between it and a word on
    /// either side, the caret after it: trimmed, and nothing where it is empty. Whether it changed.
    pub fn insert_transcript(&mut self, words: &str) -> bool {
        let spoken = words.trim();
        if spoken.is_empty() {
            return false;
        }
        let at = self.draft.cursor.min(self.draft.value.len());
        let (before, after) = self.draft.value.split_at(at);
        let lead = if before.is_empty() || before.ends_with(char::is_whitespace) {
            ""
        } else {
            " "
        };
        let tail = if after.is_empty() || after.starts_with(char::is_whitespace) {
            ""
        } else {
            " "
        };
        let changed = self.draft.insert(&format!("{lead}{spoken}{tail}"));
        self.draft.cursor -= tail.len();
        changed
    }
}

/// Where everything stands in a composer drawn at an area.
#[derive(Debug, Clone, Default)]
struct Placed {
    pill: bool,
    context: Vec<Rect>,
    files: Vec<Rect>,
    text: Rect,
    attach: Option<Rect>,
    tools: Option<Rect>,
    /// The dictation's strip, in the tools' place while it hears.
    strip: Option<Rect>,
    failure: Option<Rect>,
    dictate: Option<Rect>,
    send: Rect,
    note: Option<Rect>,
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
    accept: String,
    dictation: Option<Dictation>,
    note: Option<String>,
    context: Vec<ComposerContext>,
    remove_context: bool,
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
            accept: String::new(),
            dictation: None,
            note: None,
            context: Vec::new(),
            remove_context: false,
        }
    }

    /// What the message is about (`context`): chips over the text. Inline, any opens the pill.
    pub fn context(mut self, items: impl IntoIterator<Item = ComposerContext>) -> Self {
        self.context = items.into_iter().collect();
        self
    }

    /// The context chips can be removed (`onRemoveContext`): each ends in its `x` and is a stop.
    pub fn remove_context(mut self, on: bool) -> Self {
        self.remove_context = on;
        self
    }

    /// A context chip as drawn, its focus and the pointer on its remove.
    fn context_chip<'s>(&'s self, k: usize, state: &ComposerState) -> Option<crate::chip::Chip<'s>> {
        use crate::chip::{Chip, ChipPart, ChipSize, ChipTone};
        let c = self.context.get(k)?;
        let mut chip = Chip::new(self.look, c.label.clone())
            .size(ChipSize::Sm)
            .tone(ChipTone::Info)
            .removable(self.remove_context && !self.disabled);
        if let Some(g) = &c.icon {
            chip = chip.icon(g);
        }
        if self.focused && state.keyboard && state.focus == ComposerFocus::Context(k) {
            chip = chip.focused(Some(ChipPart::Remove));
        }
        if state.hover == Some(ComposerHit::ContextRemove(k)) {
            chip = chip.hovered(Some(ChipPart::Remove));
        }
        Some(chip)
    }

    /// The context chips' rows and places in `width` columns: each its row, column and width.
    fn place_context(&self, width: u16) -> Vec<(u16, u16, u16)> {
        let state = ComposerState::default();
        let widths = (0..self.context.len()).map(|k| self.context_chip(k, &state).map_or(0, |c| c.width()));
        wrap_row(widths, width)
    }

    fn context_rows(&self, inner_w: u16) -> u16 {
        self.place_context(inner_w).last().map_or(0, |&(r, _, _)| r + 1)
    }

    /// A short line under the controls (`note`), such as where the message's changes apply: in
    /// the help role in `muted-foreground`, wrapping, inside the box. Inline, it opens the pill.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = Some(words.into());
        self
    }

    fn note_rows(&self, inner_w: u16) -> u16 {
        self.note
            .as_ref()
            .map_or(0, |n| text::wrap(n, inner_w as usize).len() as u16)
    }

    /// The file types a drop takes (`accept`), as an accept attribute: `.csv`, `image/*`,
    /// `text/plain`, apart by commas. Empty takes every file.
    pub fn accept(mut self, accept: impl Into<String>) -> Self {
        self.accept = accept.into();
        self
    }

    /// Offers the microphone (`dictation`), the app's dictation where it stands.
    pub fn dictation(mut self, dictation: Dictation) -> Self {
        self.dictation = Some(dictation);
        self
    }

    fn hearing(&self) -> bool {
        self.dictation.as_ref().is_some_and(Dictation::hearing)
    }

    /// Why the dictation failed, while it shows.
    fn failure(&self) -> Option<&str> {
        let w = &self.words.dictation;
        match self.dictation.as_ref()?.phase {
            DictationPhase::Failed(DictationProblem::Refused) => Some(&w.refused),
            DictationPhase::Failed(DictationProblem::Missing) => Some(&w.missing),
            DictationPhase::Failed(DictationProblem::Failed) => Some(&w.failed),
            _ => None,
        }
    }

    /// The failure's rows at the box's inner width: its words wrapped after the mark.
    fn failure_rows(&self, inner_w: u16) -> u16 {
        self.failure()
            .map_or(0, |f| text::wrap(f, inner_w.saturating_sub(2) as usize).len() as u16)
    }

    /// A video that plays in its dialog: one not uploading.
    fn playable(a: &Attachment) -> bool {
        a.kind == AttachmentKind::Video && !a.uploading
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

    /// Ready to send: something written or a file, none uploading, no dictation running, not
    /// busy, not disabled.
    pub fn ready(&self, state: &ComposerState) -> bool {
        (!state.draft.is_blank() || !self.attachments.is_empty())
            && !self.uploading()
            && !self.hearing()
            && !self.busy
            && !self.disabled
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
        a.detail
            .clone()
            .or_else(|| a.duration.map(|s| format!("{}:{:02}", s / 60, s % 60)))
    }

    /// Whether a file shows its remove: always, unless it uploads with no cancel.
    fn removable(&self, a: &Attachment) -> bool {
        !a.uploading || self.cancel
    }

    /// A chip's columns: the name at most 224 px, its detail beside it (the web's two lines in one
    /// row), the spinner and the remove.
    fn chip_width(&self, a: &Attachment) -> u16 {
        let mut w = 2 + text::width(&a.name).min(crate::cells::cols(CHIP_MAX_PX) as usize);
        if a.uploading || Self::playable(a) {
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
        wrap_row(self.attachments.iter().map(|a| self.chip_width(a)), width)
    }

    /// The room an inline pill leaves its text in a box `width` wide.
    fn pill_room(&self, width: u16) -> u16 {
        let tools = if self.tools > 0 { self.tools + 1 } else { 0 };
        let attach = if self.attach { BUTTON_COLS + 1 } else { 0 };
        let dictate = if self.dictation.is_some() { BUTTON_COLS + 1 } else { 0 };
        width.saturating_sub(4 + attach + tools + dictate + 1 + BUTTON_COLS)
    }

    /// Whether an inline composer stands as a pill at `width`.
    fn pill(&self, state: &ComposerState, width: u16) -> bool {
        if self.layout != ComposerLayout::Inline
            || !self.attachments.is_empty()
            || !self.context.is_empty()
            || self.hearing()
            || self.failure().is_some()
            || self.note.is_some()
            || state.draft.value.contains('\n')
        {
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
            if self.dictation.is_some() {
                p.dictate = Some(Rect::new(p.send.x.saturating_sub(BUTTON_COLS + 1), y, BUTTON_COLS, 1));
            }
            return p;
        }
        let mut y = area.y + 1;
        let context = self.place_context(inner_w);
        for &(row, at, w) in &context {
            p.context.push(Rect::new(inner_x + at, y + row, w, 1));
        }
        y += context.last().map_or(0, |&(r, _, _)| r + 1);
        let files = self.place_files(inner_w);
        for &(row, at, w) in &files {
            p.files.push(Rect::new(inner_x + at, y + row, w, 1));
        }
        y += files.last().map_or(0, |&(r, _, _)| r + 1);
        let rows = state.draft.rows(inner_w, 1, TEXT_MAX_ROWS);
        p.text = Rect::new(inner_x, y, inner_w, rows);
        y += rows;
        let failure = self.failure_rows(inner_w);
        if failure > 0 {
            p.failure = Some(Rect::new(inner_x, y, inner_w, failure));
            y += failure;
        }
        let mut x = area.x + 2;
        // While a dictation hears, its cancel stands in attach's place.
        if self.attach || self.hearing() {
            p.attach = Some(Rect::new(x, y, BUTTON_COLS, 1));
            x += BUTTON_COLS + 1;
        }
        p.send = Rect::new(area.right().saturating_sub(2 + BUTTON_COLS), y, BUTTON_COLS, 1);
        let mut end = p.send.x;
        if self.dictation.is_some() {
            let d = Rect::new(p.send.x.saturating_sub(BUTTON_COLS + 1), y, BUTTON_COLS, 1);
            end = d.x;
            p.dictate = Some(d);
        }
        if self.hearing() {
            p.strip = Some(Rect::new(x, y, end.saturating_sub(x + 2), 1));
        } else if self.tools > 0 {
            p.tools = Some(Rect::new(x, y, self.tools.min(inner_w), 1));
        }
        let note = self.note_rows(inner_w);
        if note > 0 {
            p.note = Some(Rect::new(inner_x, y + 1, inner_w, note));
        }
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
        2 + self.context_rows(inner_w)
            + files
            + state.draft.rows(inner_w, 1, TEXT_MAX_ROWS)
            + self.failure_rows(inner_w)
            + 1
            + self.note_rows(inner_w)
    }

    /// The stops in Tab's order.
    fn stops(&self) -> Vec<ComposerFocus> {
        let mut s: Vec<ComposerFocus> = if self.remove_context {
            (0..self.context.len()).map(ComposerFocus::Context).collect()
        } else {
            Vec::new()
        };
        s.extend(
            (0..self.attachments.len())
                .filter(|&k| self.removable(&self.attachments[k]))
                .map(ComposerFocus::File),
        );
        s.push(ComposerFocus::Text);
        if self.attach || self.hearing() {
            s.push(ComposerFocus::Attach);
        }
        if self.tools > 0 && !self.hearing() {
            s.push(ComposerFocus::Tools);
        }
        if self.dictation.is_some() {
            s.push(ComposerFocus::Dictate);
        }
        s.push(ComposerFocus::Send);
        s
    }

    /// The microphone pressed: start, finish while it hears, nothing while it transcribes.
    fn dictate(&self) -> ComposerEvent {
        match self.dictation.as_ref().map(|d| d.phase) {
            Some(DictationPhase::Recording) => ComposerEvent::FinishDictating,
            Some(DictationPhase::Transcribing) | None => ComposerEvent::Ignored,
            Some(_) if self.disabled => ComposerEvent::Ignored,
            Some(_) => ComposerEvent::Dictate,
        }
    }

    /// Attach pressed: the dictation's cancel while it hears.
    fn attach_pressed(&self) -> ComposerEvent {
        if self.hearing() {
            ComposerEvent::CancelDictation
        } else if self.attach {
            ComposerEvent::Attach
        } else {
            ComposerEvent::Ignored
        }
    }

    /// A video's chip pressed: its dialog opened.
    fn play(&self, state: &mut ComposerState, k: usize) -> ComposerEvent {
        match self.attachments.get(k) {
            Some(a) if Self::playable(a) => {
                state.playing = Some(a.id.clone());
                state.player_close = false;
                ComposerEvent::Play(a.id.clone())
            }
            _ => ComposerEvent::Ignored,
        }
    }

    fn close_player(state: &mut ComposerState) -> ComposerEvent {
        state.player_close = false;
        state.player_at = None;
        match state.playing.take() {
            Some(id) => ComposerEvent::ClosePlayer(id),
            None => ComposerEvent::Ignored,
        }
    }

    /// The video's dialog: titled by the file, `lg`, a sheet below md, its corner close.
    fn player(&self, state: &ComposerState, window: Rect) -> Option<Dialog<'a>> {
        let id = state.playing.as_ref()?;
        let a = self.attachments.iter().find(|a| &a.id == id)?;
        let words = DialogWords {
            close: self.words.close.clone(),
            ..DialogWords::default()
        };
        let focus = if state.player_close {
            DialogFocus::Close
        } else {
            DialogFocus::None
        };
        Some(
            Dialog::new(self.look, a.name.clone())
                .width(DialogWidth::Lg)
                .window(Width::of(window))
                .words(words)
                .focus(focus),
        )
    }

    /// A context chip's remove pressed.
    fn unset(&self, k: usize) -> ComposerEvent {
        match self.context.get(k) {
            Some(c) if self.remove_context => ComposerEvent::RemoveContext(c.id.clone()),
            _ => ComposerEvent::Ignored,
        }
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
        if state.playing.is_some() {
            if let Key::Tab | Key::BackTab = key.key {
                state.player_close = !state.player_close;
                return ComposerEvent::Moved;
            }
            let dialog = self.player(state, Rect::default());
            return match dialog.map(|d| d.handle(key)) {
                Some(DialogEvent::Close) | None => Self::close_player(state),
                _ => ComposerEvent::Ignored,
            };
        }
        if state.focus == ComposerFocus::Text
            && let Some(m) = &self.mentions
        {
            match m.key(&mut state.mentions, &mut state.draft, key) {
                Took::No => {}
                Took::Edited => return ComposerEvent::ValueChange,
                _ => return ComposerEvent::Moved,
            }
        }
        if key.is(Key::Escape) && self.dictation.as_ref().is_some_and(|d| d.phase != DictationPhase::Idle) {
            return ComposerEvent::CancelDictation;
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
            ComposerFocus::File(k) if key.is_press() && self.attachments.get(k).is_some_and(Self::playable) => {
                self.play(state, k)
            }
            ComposerFocus::File(k) => match key.key {
                Key::Enter | Key::Char(' ') | Key::Delete | Key::Backspace if !key.ctrl => self.remove(k),
                _ => ComposerEvent::Ignored,
            },
            ComposerFocus::Context(k) => match key.key {
                Key::Enter | Key::Char(' ') | Key::Delete | Key::Backspace if !key.ctrl => self.unset(k),
                _ => ComposerEvent::Ignored,
            },
            ComposerFocus::Attach if key.is_press() => self.attach_pressed(),
            ComposerFocus::Dictate if key.is_press() => self.dictate(),
            ComposerFocus::Send if key.is_press() => self.send(state),
            ComposerFocus::Attach | ComposerFocus::Dictate | ComposerFocus::Send | ComposerFocus::Tools => {
                ComposerEvent::Ignored
            }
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
                ComposerEvent::ValueChange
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

    /// Text pasted at the caret, its newlines kept. With attach offered, a paste of nothing but
    /// paths to files that exist is the terminal's drop: the files, taken or refused by `accept`,
    /// wherever focus is in the composer.
    pub fn paste(&self, state: &mut ComposerState, words: &str) -> ComposerEvent {
        if self.disabled || state.playing.is_some() {
            return ComposerEvent::Ignored;
        }
        if self.attach
            && let Some(files) = MessageFile::from_paste(words)
        {
            let (taken, refused) = files.into_iter().partition(|f| accepts(&f.name, &self.accept));
            return ComposerEvent::Files { taken, refused };
        }
        if state.focus != ComposerFocus::Text {
            return ComposerEvent::Ignored;
        }
        if state.draft.insert(words) {
            self.follow(state);
            ComposerEvent::ValueChange
        } else {
            ComposerEvent::Ignored
        }
    }

    /// A pointer event, where the composer was last drawn.
    pub fn pointer(&self, state: &mut ComposerState, p: Pointer) -> ComposerEvent {
        if self.disabled {
            return ComposerEvent::Ignored;
        }
        if state.playing.is_some() {
            if p.kind != PointerKind::Press {
                return ComposerEvent::Ignored;
            }
            let Some((window, at)) = state.player_at else {
                return ComposerEvent::Ignored;
            };
            let Some(d) = self.player(state, window) else {
                return Self::close_player(state);
            };
            return match d.press(at, p.at) {
                DialogEvent::Close => Self::close_player(state),
                _ => ComposerEvent::Ignored,
            };
        }
        if let Some(m) = &self.mentions {
            match m.pointer(&mut state.mentions, &mut state.draft, p) {
                Took::No => {}
                Took::Edited => {
                    state.focus = ComposerFocus::Text;
                    return ComposerEvent::ValueChange;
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
                    Some(ComposerHit::File(k)) if self.attachments.get(k).is_some_and(Self::playable) => {
                        state.focus = ComposerFocus::File(k);
                        self.play(state, k)
                    }
                    Some(ComposerHit::Text) | Some(ComposerHit::File(_)) | Some(ComposerHit::Context(_)) => {
                        state.focus = ComposerFocus::Text;
                        ComposerEvent::Moved
                    }
                    Some(ComposerHit::Remove(k)) => self.remove(k),
                    Some(ComposerHit::ContextRemove(k)) => self.unset(k),
                    Some(ComposerHit::Attach) => {
                        state.focus = ComposerFocus::Attach;
                        self.attach_pressed()
                    }
                    Some(ComposerHit::Dictate) => {
                        state.focus = ComposerFocus::Dictate;
                        self.dictate()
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
    /// Attach's says the drop overlay's words after its name, since a terminal draws no overlay.
    /// A video's chip says play.
    pub fn tip(&self, state: &ComposerState) -> Option<String> {
        if !self.focused {
            return None;
        }
        if state.playing.is_some() {
            return state.player_close.then(|| self.words.close.clone());
        }
        let said = &self.words.dictation;
        match state.focus {
            ComposerFocus::File(k) => self.attachments.get(k).map(|a| {
                let verb = if a.uploading {
                    &self.words.cancel
                } else if Composer::playable(a) {
                    &self.words.play
                } else {
                    &self.words.remove
                };
                match self.detail(a) {
                    Some(d) => format!("{verb} {}  {d}", a.name),
                    None => format!("{verb} {}", a.name),
                }
            }),
            ComposerFocus::Context(k) => self
                .context
                .get(k)
                .map(|c| format!("{} {}", self.words.remove, c.label)),
            ComposerFocus::Attach if self.hearing() => Some(said.cancel.clone()),
            ComposerFocus::Attach => Some(format!("{}  {}", self.words.attach, self.words.drop)),
            ComposerFocus::Dictate => self.dictation.as_ref().map(|d| match d.phase {
                DictationPhase::Recording => said.finish.clone(),
                DictationPhase::Transcribing => said.transcribing.clone(),
                _ => said.dictate.clone(),
            }),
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

    /// Draw a video's dialog while one plays, over everything in `window` under the scrim: titled
    /// by its name, `lg` (a sheet below md), its corner close. Gives back the 16:9 room in its body
    /// where the app draws the video (principle 21), on the `terminal` ground until it does. Keys
    /// and presses go to it through [`Composer::handle`] and [`Composer::pointer`] while it is open.
    pub fn render_player(&self, window: Rect, buf: &mut Buffer, state: &mut ComposerState) -> Option<Picture> {
        let window = window.intersection(buf.area);
        let Some(dialog) = self.player(state, window) else {
            state.player_at = None;
            return None;
        };
        let probe = dialog.layout(dialog.area(window, 1)).body;
        let rows = ((f64::from(probe.width) * 9.0 / 32.0).round() as u16).max(1);
        let area = dialog.area(window, rows);
        self.look.scrim(buf, window);
        (&dialog).render(area, buf);
        let body = dialog.layout(area).body;
        let body = Rect {
            height: body.height.min(rows),
            ..body
        };
        buf.set_style(body, Style::new().bg(self.look.terminal(self.look.color("terminal"))));
        state.player_at = Some((window, area));
        Some(Picture {
            cells: body,
            view: Share::WHOLE,
        })
    }

    /// The dictation's strip in the tools' place: the critical mark, the level or the words heard,
    /// the time at the end; transcribing, the spinner and its word.
    fn render_strip(&self, buf: &mut Buffer, r: Rect, d: &Dictation, field: Rgba) {
        let look = self.look;
        let glyphs = look.glyphs();
        let quiet = legible(look, Some(field), look.color("muted-foreground"));
        let said = &self.words.dictation;
        if r.width < 3 {
            return;
        }
        if d.phase == DictationPhase::Transcribing {
            chat::put(buf, r.x, r.y, look.spinner_frame(self.spinner_ms), 1, quiet);
            chat::put(buf, r.x + 2, r.y, &said.transcribing, r.width.saturating_sub(2), quiet);
            return;
        }
        let mark = legible(look, Some(field), look.color("critical"));
        chat::put(buf, r.x, r.y, glyphs.status_dot, 1, mark);
        let time = format!("{}:{:02}", d.seconds / 60, d.seconds % 60);
        let tw = text::width(&time) as u16;
        let x = r.x + 2;
        let time_x = r.right().saturating_sub(tw);
        if time_x >= x {
            chat::put(buf, time_x, r.y, &time, tw, quiet);
        }
        let room = time_x.saturating_sub(x + 1);
        if room == 0 {
            return;
        }
        match d.heard.as_deref().filter(|h| !h.trim().is_empty()) {
            Some(heard) => {
                let words = keep_end(heard.trim(), room as usize, glyphs.ellipsis);
                let w = text::width(&words) as u16;
                // Pinned to the end, so the latest words stay in view.
                chat::put(buf, x + room - w.min(room), r.y, &words, room, quiet);
            }
            None if !d.levels.is_empty() => {
                // In primary, the web's bars while listening.
                let ink = legible(look, Some(field), look.color("primary"));
                let shown = d.levels.len().min(room as usize);
                let from = x + room - shown as u16;
                for (k, l) in d.levels[d.levels.len() - shown..].iter().enumerate() {
                    let step = (l.clamp(0.0, 1.0) * 7.0).round() as usize;
                    chat::put(buf, from + k as u16, r.y, glyphs.spark[step], 1, ink);
                }
            }
            None => {
                chat::put(buf, x, r.y, &said.recording, room, quiet);
            }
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
            ComposerHit::Dictate => {
                let phase = self.dictation.as_ref().map(|d| d.phase).unwrap_or_default();
                let recording = phase == DictationPhase::Recording;
                let shut = phase == DictationPhase::Transcribing || (self.disabled && !self.hearing());
                let variant = if recording { "secondary" } else { "ghost" };
                let at = if hovered && !shut { "hover" } else { "rest" };
                let key = format!("button.{variant}.{at}.container");
                if shut {
                    return Face {
                        ground: look.faded(&key, "ground").filter(|_| recording),
                        ink: look.faded(&key, "ink").unwrap_or(fg),
                        edge: None,
                    };
                }
                Face {
                    ground: if recording || hovered {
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

        // The context chips, over the files.
        for (k, &r) in p.context.iter().enumerate() {
            if r.y >= inner.bottom() {
                break;
            }
            if let Some(chip) = self.context_chip(k, state) {
                (&chip).render(r, buf);
                // The remove after the chip: the pointer finds the last drawn first.
                state.hits.push((ComposerHit::Context(k), r));
                if let Some(x) = chip.remove_area(r) {
                    state.hits.push((ComposerHit::ContextRemove(k), x));
                }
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
            } else if Composer::playable(a) {
                // The play mark the web lays over the video's first frame.
                buf[(x, r.y)]
                    .set_symbol(glyphs.play)
                    .set_style(legible(look, Some(card), ink));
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
            // The chip before its remove: the pointer finds the last drawn first.
            state.hits.push((ComposerHit::File(k), r));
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

        // The dictation's failure, on rows of its own over the controls.
        if let (Some(r), Some(why)) = (p.failure, self.failure()) {
            let fink = look
                .paint("composer.base.rest.failure", "ink")
                .unwrap_or_else(|| look.color("critical-ink"));
            let st = TextRole::Help.style(look).patch(legible(look, Some(field), fink));
            chat::put(buf, r.x, r.y, glyphs.issue_critical, 1, st);
            for (k, line) in text::wrap(why, r.width.saturating_sub(2) as usize).iter().enumerate() {
                chat::put(buf, r.x + 2, r.y + k as u16, line, r.width.saturating_sub(2), st);
            }
        }
        if let (Some(r), Some(d)) = (p.strip, &self.dictation) {
            self.render_strip(buf, r, d, field);
        }
        // The note under the controls.
        if let (Some(r), Some(note)) = (p.note, &self.note) {
            let st = TextRole::Help
                .style(look)
                .patch(legible(look, Some(field), look.color("muted-foreground")));
            for (k, line) in text::wrap(note, r.width as usize).iter().enumerate() {
                chat::put(buf, r.x, r.y + k as u16, line, r.width, st);
            }
        }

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
            let glyph = if self.hearing() { glyphs.close } else { glyphs.plus };
            let face = self.button_face(ComposerHit::Attach, state, p.pill);
            let focus = ring(kb && state.focus == ComposerFocus::Attach);
            chat::control(look, buf, r.x, r.y, r.width, glyph, Style::new(), face, focus);
            state.hits.push((ComposerHit::Attach, r));
        }
        state.tools = p.tools;
        if let Some(r) = p.dictate {
            let recording = self
                .dictation
                .as_ref()
                .is_some_and(|d| d.phase == DictationPhase::Recording);
            let glyph = if recording { glyphs.check } else { glyphs.microphone };
            let face = self.button_face(ComposerHit::Dictate, state, p.pill);
            let focus = ring(kb && state.focus == ComposerFocus::Dictate);
            chat::control(look, buf, r.x, r.y, r.width, glyph, Style::new(), face, focus);
            state.hits.push((ComposerHit::Dictate, r));
        }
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

/// `s` cut at its start to `max` cells, the `ellipsis` where it was cut: its end kept.
/// Places a row of one-row chips `width` columns wide, a column apart, wrapping: each its row,
/// column and width.
fn wrap_row(widths: impl Iterator<Item = u16>, width: u16) -> Vec<(u16, u16, u16)> {
    let (mut row, mut x) = (0u16, 0u16);
    let mut out = Vec::new();
    for w in widths {
        let w = w.min(width);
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

fn keep_end(s: &str, max: usize, ellipsis: &str) -> String {
    if text::width(s) <= max {
        return s.to_string();
    }
    let room = max.saturating_sub(text::width(ellipsis));
    let mut kept: Vec<char> = Vec::new();
    let mut used = 0;
    for c in s.chars().rev() {
        let w = text::char_width(c);
        if used + w > room {
            break;
        }
        kept.push(c);
        used += w;
    }
    let tail: String = kept.into_iter().rev().collect();
    format!("{ellipsis}{}", tail.trim_start())
}
